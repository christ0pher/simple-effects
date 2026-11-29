// Self-shadowing particles (spec docs/spec.md SFX-210, SFX-211): the compute pass that fills a
// draw's shadow buffer with each particle's transmittance toward its light. It mirrors
// simple_effects::self_shadow (the grid, the splat, the march and the read), entry by entry:
// `clear`, `bounds`, `splat`, `march`, `apply`, dispatched in that order.

struct ShadowParams {
    // The light in the world: xyz, w 1 a point, 0 a direction toward it (unit length).
    light: vec4<f32>,
    density: f32,
    cells: u32,
    // vec4s per particle.
    stride: u32,
    // The draw's particle slots (the shadow buffer's length).
    capacity: u32,
    // simple_effects::self_shadow::max_steps(cells).
    steps: u32,
}

@group(0) @binding(0) var<uniform> params: ShadowParams;
// The draw's particles: vec4 0 the header (live count bits), then `stride` vec4s each.
@group(0) @binding(1) var<storage, read> particles: array<vec4<f32>>;
// The box's ordered bits (min xyz, max xyz), the largest size's, then the cells' masses in
// fixed point.
@group(0) @binding(2) var<storage, read_write> work: array<atomic<u32>>;
// The cells' transmittances.
@group(0) @binding(3) var<storage, read_write> cells_t: array<f32>;
// The draw's shadow buffer: one transmittance per slot.
@group(0) @binding(4) var<storage, read_write> shadow: array<f32>;

// simple_effects::self_shadow::{FIXED, MAX_MASS, MIN_CELL}.
const FIXED: f32 = 256.0;
const MAX_MASS: f32 = 4096.0;
const MIN_CELL: f32 = 1e-3;
const MAX_SPAN: f32 = 4.0;
const BOX: u32 = 7u;

fn live() -> u32 {
    return min(bitcast<u32>(particles[0].x), params.capacity);
}

fn at(i: u32, k: u32) -> vec4<f32> {
    return particles[1u + i * params.stride + k];
}

// simple_effects::self_shadow::ShadowParticle::live: a positive lifetime and a finite place
// (an empty slot of a GPU draw holds zeros).
fn is_live(i: u32) -> bool {
    let p = at(i, 0u).xyz;
    let finite = all(abs(p) <= vec3(3.4028235e38));
    return at(i, 3u).z > 0.0 && finite;
}

// A float's bits ordered as unsigned integers (smaller floats, smaller integers).
fn ordered(f: f32) -> u32 {
    let b = bitcast<u32>(f);
    return select(b ^ 0x80000000u, ~b, (b & 0x80000000u) != 0u);
}

fn unordered(u: u32) -> f32 {
    return bitcast<f32>(select(~u, u ^ 0x80000000u, (u & 0x80000000u) != 0u));
}

struct Grid {
    origin: vec3<f32>,
    cell: f32,
}

// simple_effects::self_shadow::grid_of over the box and the largest size `bounds` found.
fn grid() -> Grid {
    let lo = vec3(unordered(atomicLoad(&work[0])), unordered(atomicLoad(&work[1])), unordered(atomicLoad(&work[2])));
    let hi = vec3(unordered(atomicLoad(&work[3])), unordered(atomicLoad(&work[4])), unordered(atomicLoad(&work[5])));
    let largest = max(unordered(atomicLoad(&work[6])), 0.0);
    let e = hi - lo;
    let extent = max(max(e.x, e.y), e.z) + largest;
    let n = params.cells;
    let cell = max(max(extent / f32(n - 2u), largest / MAX_SPAN), MIN_CELL);
    let centre = (lo + hi) * 0.5;
    var g: Grid;
    g.origin = centre - vec3(cell * f32(n) * 0.5);
    g.cell = cell;
    return g;
}

fn cell_index(x: i32, y: i32, z: i32) -> u32 {
    let n = params.cells;
    return (u32(z) * n + u32(y)) * n + u32(x);
}

fn inside(x: i32, y: i32, z: i32) -> bool {
    let n = i32(params.cells);
    return x >= 0 && y >= 0 && z >= 0 && x < n && y < n && z < n;
}

fn coords(g: Grid, p: vec3<f32>) -> vec3<f32> {
    return (p - g.origin) / g.cell - vec3(0.5);
}

// The box starts empty, the cells' masses at 0.
@compute @workgroup_size(64)
fn clear(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    let n = params.cells;
    if i >= BOX + n * n * n {
        return;
    }
    if i < 3u {
        atomicStore(&work[i], 0xffffffffu);
    } else if i == 6u {
        // The largest size starts at 0.
        atomicStore(&work[i], 0x80000000u);
    } else {
        atomicStore(&work[i], 0u);
    }
}

// The box of the live particles' centres and their largest size (NaN sizes left out; empty
// slots left out).
@compute @workgroup_size(64)
fn bounds(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= live() || !is_live(i) {
        return;
    }
    let p = at(i, 0u).xyz;
    for (var a = 0u; a < 3u; a += 1u) {
        atomicMin(&work[a], ordered(p[a]));
        atomicMax(&work[3u + a], ordered(p[a]));
    }
    let size = at(i, 1u).w;
    if size == size {
        atomicMax(&work[6], ordered(size));
    }
}

// simple_effects::self_shadow::overlap.
fn overlap(a: f32, w: f32, i: i32) -> f32 {
    let lo = max(a, f32(i));
    let hi = min(a + w, f32(i) + 1.0);
    return max((hi - lo) / w, 0.0);
}

// simple_effects::self_shadow::splat: the mass over the cells the footprint covers.
@compute @workgroup_size(64)
fn splat(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= live() || !is_live(i) {
        return;
    }
    let g = grid();
    let alpha = at(i, 2u).w;
    let size = at(i, 1u).w;
    let r = size / g.cell;
    var m = alpha * r * r;
    if m != m {
        m = 0.0;
    }
    m = clamp(m, 0.0, MAX_MASS);
    if m <= 0.0 {
        return;
    }
    var w = size / g.cell;
    if w != w {
        w = 1.0;
    }
    w = clamp(w, 1.0, MAX_SPAN + 1.0);
    let a = (at(i, 0u).xyz - g.origin) / g.cell - vec3(w * 0.5);
    let lo = vec3<i32>(floor(a));
    let span = i32(ceil(w)) + 1;
    let n = i32(params.cells);
    for (var dz = 0; dz < span; dz += 1) {
        let z = lo.z + dz;
        let wz = overlap(a.z, w, z);
        if z < 0 || z >= n || wz <= 0.0 {
            continue;
        }
        for (var dy = 0; dy < span; dy += 1) {
            let y = lo.y + dy;
            let wy = overlap(a.y, w, y);
            if y < 0 || y >= n || wy <= 0.0 {
                continue;
            }
            for (var dx = 0; dx < span; dx += 1) {
                let x = lo.x + dx;
                let wx = overlap(a.x, w, x);
                if x < 0 || x >= n || wx <= 0.0 {
                    continue;
                }
                atomicAdd(&work[BOX + cell_index(x, y, z)], u32(floor(wx * wy * wz * m * FIXED + 0.5)));
            }
        }
    }
}

// `a + (b − a)·f`: exactly `a` when `b == a` (simple_effects::self_shadow's lerp).
fn lerp(a: f32, b: f32, f: f32) -> f32 {
    return a + (b - a) * f;
}

fn mass_cell(x: i32, y: i32, z: i32) -> f32 {
    if inside(x, y, z) {
        return f32(atomicLoad(&work[BOX + cell_index(x, y, z)]));
    }
    return 0.0;
}

fn t_cell(x: i32, y: i32, z: i32) -> f32 {
    if inside(x, y, z) {
        return cells_t[cell_index(x, y, z)];
    }
    return 1.0;
}

// simple_effects::self_shadow::trilinear of the masses (outside 0): along x, then y, then z.
fn mass_at(c: vec3<f32>) -> f32 {
    let b = vec3<i32>(floor(c));
    let f = c - floor(c);
    let r00 = lerp(mass_cell(b.x, b.y, b.z), mass_cell(b.x + 1, b.y, b.z), f.x);
    let r10 = lerp(mass_cell(b.x, b.y + 1, b.z), mass_cell(b.x + 1, b.y + 1, b.z), f.x);
    let r01 = lerp(mass_cell(b.x, b.y, b.z + 1), mass_cell(b.x + 1, b.y, b.z + 1), f.x);
    let r11 = lerp(mass_cell(b.x, b.y + 1, b.z + 1), mass_cell(b.x + 1, b.y + 1, b.z + 1), f.x);
    return lerp(lerp(r00, r10, f.y), lerp(r01, r11, f.y), f.z);
}

// The same of the transmittances (outside 1).
fn t_at(c: vec3<f32>) -> f32 {
    let b = vec3<i32>(floor(c));
    let f = c - floor(c);
    let r00 = lerp(t_cell(b.x, b.y, b.z), t_cell(b.x + 1, b.y, b.z), f.x);
    let r10 = lerp(t_cell(b.x, b.y + 1, b.z), t_cell(b.x + 1, b.y + 1, b.z), f.x);
    let r01 = lerp(t_cell(b.x, b.y, b.z + 1), t_cell(b.x + 1, b.y, b.z + 1), f.x);
    let r11 = lerp(t_cell(b.x, b.y + 1, b.z + 1), t_cell(b.x + 1, b.y + 1, b.z + 1), f.x);
    return lerp(lerp(r00, r10, f.y), lerp(r01, r11, f.y), f.z);
}

fn contains(g: Grid, p: vec3<f32>) -> bool {
    let q = (p - g.origin) / g.cell;
    let n = f32(params.cells);
    return all(q >= vec3(0.0)) && all(q <= vec3(n));
}

// simple_effects::self_shadow::march_from, one cell each.
@compute @workgroup_size(64)
fn march(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    let n = params.cells;
    if i >= n * n * n {
        return;
    }
    let g = grid();
    let x = i % n;
    let y = (i / n) % n;
    let z = i / (n * n);
    let start = g.origin + (vec3(f32(x), f32(y), f32(z)) + vec3(0.5)) * g.cell;
    let half = 0.5 * g.cell;
    var dir = params.light.xyz;
    var reach = 3.0e38;
    if params.light.w > 0.5 {
        let to = params.light.xyz - start;
        let l = length(to);
        if !(l > 1e-6) {
            cells_t[i] = 1.0;
            return;
        }
        dir = to / l;
        reach = l;
    }
    var tau = 0.0;
    for (var k = 0u; k < params.steps; k += 1u) {
        let t = (f32(k) + 0.5) * half;
        if t >= reach {
            break;
        }
        let p = start + dir * t;
        if !contains(g, p) {
            break;
        }
        tau += 0.5 * params.density * (mass_at(coords(g, p)) / FIXED);
    }
    cells_t[i] = exp(-tau);
}

// simple_effects::self_shadow::transmittance at each live particle; 1 for the other slots
// (empty ones and those past the count).
@compute @workgroup_size(64)
fn apply(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= params.capacity {
        return;
    }
    if i >= live() || !is_live(i) {
        shadow[i] = 1.0;
        return;
    }
    let g = grid();
    let hi = f32(params.cells - 1u);
    let c = clamp(coords(g, at(i, 0u).xyz), vec3(0.0), vec3(hi));
    shadow[i] = clamp(t_at(c), 0.0, 1.0);
}

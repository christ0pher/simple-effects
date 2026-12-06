// bevy_simple_effects' compute step (spec docs/spec.md SFX-151): the particles of an emitter
// simulated on the GPU. Every function here repeats one of simple_effects (named above it); the
// core is the definition, and crates/bevy_simple_effects/tests/it/gpu_sim.rs compares what this
// writes with a CPU instance of the same effect.
//
// state: per slot four vec4s (simple_effects::gpu::STATE_VEC4S): position + age,
// velocity + lifetime, (rotation, spin, the seed's bits, 0), axis + 0. A slot holds a particle
// while age < lifetime (a lifetime of 0: never held).
// particles: the draw's buffer in simple_effects' batch layout (particle.wesl reads it).
// spawn_records: per record four vec4s: position + age, velocity + lifetime, (rotation, spin,
// the seed's bits, the slot as a number), axis + the replay count (SFX-229: 0, or one more than
// the prewarm's steps the particle is played before the update's own).
// tables: rows of 1 + 128 floats (the row's kind, then its samples), simple_effects::gpu.

struct Field {
    // 1 gravity, 2 linear drag, 3 air, 4 radial, 5 vortex, 6 noise, 7 jitter, 8 plane, 9 kill,
    // 10 orbit (SFX-266).
    kind: u32,
    // 0 everywhere, 1 a sphere, 2 a box.
    bounds: u32,
    // The first of the field's table rows.
    row: u32,
    seed: u32,
    flag: u32,
    a: vec4<f32>,
    b: vec4<f32>,
    c: vec4<f32>,
    bounds_a: vec4<f32>,
    bounds_b: vec4<f32>,
}

// SFX-215: a moving obstacle: its segment a–b (a sphere's both its centre), radius a.w, its
// velocity.
struct Obstacle {
    a: vec4<f32>,
    b: vec4<f32>,
    velocity: vec4<f32>,
}

struct Step {
    // The field frame and its inverse.
    transform: mat4x4<f32>,
    inverse: mat4x4<f32>,
    // What packing writes positions and velocities through.
    pack: mat4x4<f32>,
    // An axis facing's plane normal in the world (the header's).
    plane: vec4<f32>,
    // SFX-182: a closed emitter's gravity (xyz) and K (w); its sum of rate·wind (xyz).
    closed: vec4<f32>,
    closed_wind: vec4<f32>,
    speed_range: vec2<f32>,
    dt: f32,
    time: f32,
    seed: u32,
    // The slots the step visits; the slots drawn; the spawn records.
    slots: u32,
    count: u32,
    spawns: u32,
    // 1: every slot is emptied; 2: a perp facing (the axis is kept and packed); 4: closed motion.
    flags: u32,
    // vec4s per packed particle; custom channels.
    stride: u32,
    custom: u32,
    field_count: u32,
    response_jitter: f32,
    fields: array<Field, 8>,
    // SFX-215: the obstacles acting and the response (push, drag, reach).
    obstacle_count: u32,
    obstacle_response: vec4<f32>,
    obstacles: array<Obstacle, 8>,
    // SFX-229: for the spawn records with a replay count: a prewarm's step, the effect's age
    // after its last step, and the step and age of the update after it. Zero without.
    replay: vec4<f32>,
}

@group(0) @binding(0) var<uniform> step_data: Step;
@group(0) @binding(1) var<storage, read_write> state: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> particles: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read> spawn_records: array<vec4<f32>>;
@group(0) @binding(4) var<storage, read> tables: array<f32>;

const SAMPLES: u32 = 128u;
const ROW: u32 = 129u;
// The first row of the custom channels (size, then colour's four).
const ROW_CUSTOM: u32 = 5u;

// simple_effects::rng::hash_u32.
fn hash_u32(x: u32) -> u32 {
    let s = x * 747796405u + 2891336453u;
    let word = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (word >> 22u) ^ word;
}

// The top 24 bits of `h` as a float in [0, 1).
fn unit(h: u32) -> f32 {
    return f32(h >> 8u) * (1.0 / 16777216.0);
}

// simple_effects::gpu::lookup over row `r`.
fn table_at(r: u32, x: f32) -> f32 {
    let base = r * ROW + 1u;
    if !(x == x) {
        return tables[base];
    }
    let t = clamp(x, 0.0, 1.0) * f32(SAMPLES - 1u);
    let i = min(u32(floor(t)), SAMPLES - 2u);
    let f = t - f32(i);
    return tables[base + i] + (tables[base + i + 1u] - tables[base + i]) * f;
}

// A property's value for a particle: its row over the particle's age (kind 1) or speed (kind
// 2), else its one value.
fn row_value(r: u32, age_norm: f32, speed: f32) -> f32 {
    let kind = u32(tables[r * ROW]);
    if kind == 1u {
        return table_at(r, age_norm);
    }
    if kind == 2u {
        return table_at(r, speed);
    }
    return tables[r * ROW + 1u];
}

// simple_effects::Ctx::speed_fraction.
fn speed_fraction(speed: f32) -> f32 {
    let lo = step_data.speed_range.x;
    let hi = step_data.speed_range.y;
    var f = 0.0;
    if hi > lo {
        f = (speed - lo) / (hi - lo);
    } else if speed >= lo {
        f = 1.0;
    }
    if !(f == f) {
        return 0.0;
    }
    return clamp(f, 0.0, 1.0);
}

// glam's normalize_or_zero.
fn normalize_or_zero(v: vec3<f32>) -> vec3<f32> {
    let l = length(v);
    if l > 0.0 && l < 3.0e38 {
        let r = 1.0 / l;
        if r < 3.0e38 {
            return v * r;
        }
    }
    return vec3(0.0);
}

// simple_effects::field::Bounds::contains of the field's bounds at the world point `p`.
fn inside(f: Field, p: vec3<f32>) -> bool {
    if f.bounds == 0u {
        return true;
    }
    let q = (step_data.inverse * vec4(p, 1.0)).xyz;
    if f.bounds == 1u {
        let d = q - f.bounds_a.xyz;
        return dot(d, d) <= f.bounds_a.w * f.bounds_a.w;
    }
    return all(abs(q - f.bounds_a.xyz) <= f.bounds_b.xyz);
}

// simple_effects::field::approach_blend.
fn approach_blend(rate: f32, dt: f32) -> f32 {
    let b = rate * dt;
    if !(b == b) {
        return 0.0;
    }
    return clamp(b, 0.0, 1.0);
}

// simple_effects::field::distance_fraction.
fn distance_fraction(distance: f32, radius: f32) -> f32 {
    var r = radius;
    if !(r >= 0.001) {
        r = 0.001;
    }
    let f = distance / r;
    if !(f == f) {
        return 0.0;
    }
    return min(f, 1.0);
}

// simple_effects::field::radial_velocity; the falloff is row `falloff`.
fn radial_velocity(v: vec3<f32>, d: vec3<f32>, strength: f32, radius: f32, falloff: u32, rate: f32, dt: f32) -> vec3<f32> {
    let f = table_at(falloff, distance_fraction(length(d), radius));
    if rate > 0.0 {
        return v + (d * (strength * f) - v) * approach_blend(rate, dt);
    }
    return v + normalize_or_zero(d) * (strength * f * dt);
}

// simple_effects::field::vortex_accel; the falloff is row `falloff`.
fn vortex_accel(p: vec3<f32>, center: vec3<f32>, axis: vec3<f32>, strength: f32, pull: f32, radius: f32, falloff: u32) -> vec3<f32> {
    let a = normalize_or_zero(axis);
    let rel = p - center;
    let perp = rel - a * dot(rel, a);
    let l = length(perp);
    if !(l > 0.0 && l < 3.0e38 && 1.0 / l < 3.0e38) {
        return vec3(0.0);
    }
    let r_hat = perp / l;
    let f = table_at(falloff, distance_fraction(l, radius));
    return (cross(a, r_hat) * strength - r_hat * pull) * f;
}

// simple_effects::field::orbit_basis: two unit vectors across the unit vector `a`.
fn orbit_basis_u(a: vec3<f32>) -> vec3<f32> {
    if abs(a.x) < 0.995 {
        return normalize_or_zero(cross(a, vec3(1.0, 0.0, 0.0)));
    }
    return normalize_or_zero(cross(a, vec3(0.0, 0.0, 1.0)));
}

// simple_effects::field::orbit_velocity (SFX-264): the field's centre `f.a.xyz`, pull `f.a.w`,
// axis `f.b.xyz`, band `f.c.xy` when `f.flag` is 1; its rows radius and speed.
fn orbit_velocity(f: Field, p: vec3<f32>, v: vec3<f32>, dt: f32, radius: f32, speed: f32, seed: u32) -> vec3<f32> {
    if !(dt > 0.0) {
        return v;
    }
    let a = normalize_or_zero(f.b.xyz);
    if all(a == vec3(0.0)) {
        return v;
    }
    let rel = p - f.a.xyz;
    let h = dot(rel, a);
    let perp = rel - a * h;
    let rho = length(perp);
    var r_hat: vec3<f32>;
    if rho > 0.0 && rho < 3.0e38 && 1.0 / rho < 3.0e38 {
        r_hat = perp / rho;
    } else {
        let u = orbit_basis_u(a);
        let w = cross(a, u);
        let phi = 6.2831855 * unit(hash_u32(seed ^ 0x2f6b1a37u));
        r_hat = u * cos(phi) + w * sin(phi);
    }
    var r = 0.0;
    if radius > 0.0 {
        r = radius;
    }
    var k = 0.0;
    if f.a.w > 0.0 {
        k = f.a.w;
    }
    let e = exp(-k * dt);
    let rho2 = r + (rho - r) * e;
    let turn = speed * dt;
    let turned = r_hat * cos(turn) + cross(a, r_hat) * sin(turn);
    let across0 = (turned * rho2 - perp) / dt;
    let across = across0 - a * dot(across0, a);
    var along = dot(v, a);
    if f.flag == 1u {
        let lo = min(f.c.x, f.c.y);
        let hi = max(f.c.x, f.c.y);
        let hb = min(max(h, lo), hi);
        along = ((hb + (h - hb) * e) - h) / dt;
    }
    return across + a * along;
}

// simple_effects::noise's gradient of a lattice point.
fn lattice_gradient(ix: i32, iy: i32, iz: i32, seed: u32) -> vec3<f32> {
    let h = hash_u32((bitcast<u32>(ix) * 0x8da6b343u) ^ (bitcast<u32>(iy) * 0xd8163841u) ^ (bitcast<u32>(iz) * 0xcb1ab31fu) ^ seed);
    switch h % 12u {
        case 0u { return vec3(1.0, 1.0, 0.0); }
        case 1u { return vec3(-1.0, 1.0, 0.0); }
        case 2u { return vec3(1.0, -1.0, 0.0); }
        case 3u { return vec3(-1.0, -1.0, 0.0); }
        case 4u { return vec3(1.0, 0.0, 1.0); }
        case 5u { return vec3(-1.0, 0.0, 1.0); }
        case 6u { return vec3(1.0, 0.0, -1.0); }
        case 7u { return vec3(-1.0, 0.0, -1.0); }
        case 8u { return vec3(0.0, 1.0, 1.0); }
        case 9u { return vec3(0.0, -1.0, 1.0); }
        case 10u { return vec3(0.0, 1.0, -1.0); }
        default { return vec3(0.0, -1.0, -1.0); }
    }
}

// simple_effects::noise::gradient_noise's gradient at `p`.
fn noise_gradient(p: vec3<f32>, seed: u32) -> vec3<f32> {
    let cell = floor(p);
    let ix = i32(cell.x);
    let iy = i32(cell.y);
    let iz = i32(cell.z);
    let f = p - cell;
    // Perlin's quintic fade and its derivative.
    let fade = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let dfade = 30.0 * f * f * (f * (f - 2.0) + 1.0);
    let u = fade.x;
    let v = fade.y;
    let w = fade.z;
    let g000 = lattice_gradient(ix, iy, iz, seed);
    let g100 = lattice_gradient(ix + 1, iy, iz, seed);
    let g010 = lattice_gradient(ix, iy + 1, iz, seed);
    let g110 = lattice_gradient(ix + 1, iy + 1, iz, seed);
    let g001 = lattice_gradient(ix, iy, iz + 1, seed);
    let g101 = lattice_gradient(ix + 1, iy, iz + 1, seed);
    let g011 = lattice_gradient(ix, iy + 1, iz + 1, seed);
    let g111 = lattice_gradient(ix + 1, iy + 1, iz + 1, seed);
    let n000 = dot(g000, f);
    let n100 = dot(g100, f - vec3(1.0, 0.0, 0.0));
    let n010 = dot(g010, f - vec3(0.0, 1.0, 0.0));
    let n110 = dot(g110, f - vec3(1.0, 1.0, 0.0));
    let n001 = dot(g001, f - vec3(0.0, 0.0, 1.0));
    let n101 = dot(g101, f - vec3(1.0, 0.0, 1.0));
    let n011 = dot(g011, f - vec3(0.0, 1.0, 1.0));
    let n111 = dot(g111, f - vec3(1.0, 1.0, 1.0));
    let k1 = n100 - n000;
    let k2 = n010 - n000;
    let k3 = n001 - n000;
    let k4 = n000 - n100 - n010 + n110;
    let k5 = n000 - n010 - n001 + n011;
    let k6 = n000 - n100 - n001 + n101;
    let k7 = -n000 + n100 + n010 - n110 + n001 - n101 - n011 + n111;
    let g1 = g100 - g000;
    let g2 = g010 - g000;
    let g3 = g001 - g000;
    let g4 = g000 - g100 - g010 + g110;
    let g5 = g000 - g010 - g001 + g011;
    let g6 = g000 - g100 - g001 + g101;
    let g7 = -g000 + g100 + g010 - g110 + g001 - g101 - g011 + g111;
    let blended = g000 + g1 * u + g2 * v + g3 * w + g4 * (u * v) + g5 * (v * w) + g6 * (w * u) + g7 * (u * v * w);
    let fade_terms = vec3(
        dfade.x * (k1 + k4 * v + k6 * w + k7 * v * w),
        dfade.y * (k2 + k5 * w + k4 * u + k7 * w * u),
        dfade.z * (k3 + k6 * u + k5 * v + k7 * u * v),
    );
    return blended + fade_terms;
}

// simple_effects::noise::curl_noise.
fn curl_noise(p: vec3<f32>, seed: u32) -> vec3<f32> {
    let a = noise_gradient(p, hash_u32(seed ^ 0x1b873593u));
    let b = noise_gradient(p, hash_u32(seed ^ 0x6b43a9b5u));
    let c = noise_gradient(p, hash_u32(seed ^ 0x9e3779b9u));
    return vec3(c.y - b.z, a.z - c.x, b.x - a.y);
}

// simple_effects::field::jitter_target of particle_draws(seed, age).
fn jitter_target(seed: u32, age: f32, strength: f32) -> vec3<f32> {
    var h = hash_u32(seed ^ hash_u32(bitcast<u32>(age)));
    h = hash_u32(h);
    let d0 = unit(h);
    h = hash_u32(h);
    let d1 = unit(h);
    h = hash_u32(h);
    let d2 = unit(h);
    h = hash_u32(h);
    let d3 = unit(h);
    return normalize_or_zero(vec3(d0, d1, d2) * 2.0 - vec3(1.0)) * (strength * d3);
}

// simple_effects::closed::flow (SFX-180): the position and velocity after t under
// dv/dt = a − k·v, with φ and h by their series below x = 0.1 (closed::phi_h).
fn closed_flow(p: vec3<f32>, v: vec3<f32>, t: f32, k: f32, a: vec3<f32>) -> array<vec3<f32>, 2> {
    let x = max(k * t, 0.0);
    var phi: f32;
    var h: f32;
    if x < 0.1 {
        phi = 1.0 - x * (1.0 / 2.0 - x * (1.0 / 6.0 - x * (1.0 / 24.0 - x * (1.0 / 120.0 - x * (1.0 / 720.0 - x / 5040.0)))));
        h = 0.5 - x * (1.0 / 6.0 - x * (1.0 / 24.0 - x * (1.0 / 120.0 - x * (1.0 / 720.0 - x * (1.0 / 5040.0 - x / 40320.0)))));
    } else {
        let e = exp(-x) - 1.0;
        phi = -e / x;
        h = (x + e) / (x * x);
    }
    return array<vec3<f32>, 2>(p + v * (t * phi) + a * (t * t * h), v * exp(-x) + a * (t * phi));
}

// simple_effects::field::response.
fn response(seed: u32) -> f32 {
    let j = clamp(step_data.response_jitter, 0.0, 1.0);
    if !(j > 0.0) {
        return 1.0;
    }
    return 1.0 + j * (2.0 * unit(hash_u32(seed ^ 0x85ebca6bu)) - 1.0);
}

// simple_effects::field::responds: the pushes (gravity, radial, vortex, noise).
fn responds(kind: u32) -> bool {
    return kind == 1u || kind == 4u || kind == 5u || kind == 6u;
}

// simple_effects::field::act: the velocity after one velocity field.
// `time`: the effect's age after the step.
fn act(f: Field, p: vec3<f32>, v: vec3<f32>, dt: f32, time: f32, age_norm: f32, speed: f32, age: f32, seed: u32) -> vec3<f32> {
    switch f.kind {
        case 1u {
            return v + f.a.xyz * dt;
        }
        case 2u {
            return v * exp(-f.a.x * dt);
        }
        case 3u {
            return v + (f.a.xyz - v) * approach_blend(row_value(f.row, age_norm, speed), dt);
        }
        case 4u {
            if inside(f, p) {
                return radial_velocity(v, p - f.a.xyz, row_value(f.row, age_norm, speed), f.a.w, f.row + 1u, f.b.x, dt);
            }
            return v;
        }
        case 5u {
            if inside(f, p) {
                let strength = row_value(f.row, age_norm, speed);
                let pull = row_value(f.row + 1u, age_norm, speed);
                return v + vortex_accel(p, f.a.xyz, f.b.xyz, strength, pull, f.a.w, f.row + 2u) * dt;
            }
            return v;
        }
        case 6u {
            if inside(f, p) {
                let q = p * f.a.x + f.b.xyz * time;
                return v + curl_noise(q, f.seed) * (row_value(f.row, age_norm, speed) * dt);
            }
            return v;
        }
        case 7u {
            let target_v = jitter_target(seed, age, row_value(f.row, age_norm, speed));
            return v + (target_v - v) * approach_blend(row_value(f.row + 1u, age_norm, speed), dt);
        }
        case 10u {
            if inside(f, p) {
                let radius = row_value(f.row, age_norm, speed);
                let turn_speed = row_value(f.row + 1u, age_norm, speed);
                return orbit_velocity(f, p, v, dt, radius, turn_speed, seed);
            }
            return v;
        }
        default {
            return v;
        }
    }
}

struct Moved {
    p: vec3<f32>,
    v: vec3<f32>,
    alive: bool,
}

// simple_effects::field::plane_move's bounce.
fn bounce(v: vec3<f32>, n: vec3<f32>, restitution: f32, friction: f32) -> vec3<f32> {
    let vn = dot(v, n);
    let vt = (v - n * vn) * (1.0 - friction);
    if vn < 0.0 {
        return vt - n * (vn * restitution);
    }
    return vt + n * vn;
}

// simple_effects::field::plane_move: a plane through `q` facing `n` on the move p0 → p1.
fn plane_move(f: Field, p0: vec3<f32>, p1: vec3<f32>, v: vec3<f32>, dt: f32) -> Moved {
    let q = f.a.xyz;
    let n = f.b.xyz;
    let d1 = dot(p1 - q, n);
    if d1 >= 0.0 || !(d1 == d1) {
        return Moved(p1, v, true);
    }
    if f.flag != 0u {
        return Moved(p1, v, false);
    }
    let v2 = bounce(v, n, f.c.x, f.c.y);
    let d0 = dot(p0 - q, n);
    var p = p1 - n * d1;
    if d0 >= 0.0 {
        let s = d0 / (d0 - d1);
        p = p0 + (p1 - p0) * s + v2 * (dt * (1.0 - s));
    }
    let d = dot(p - q, n);
    if d < 0.0 {
        p -= n * d;
    }
    return Moved(p, v2, true);
}

// simple_effects::perp_normal.
fn perp_normal(v: vec3<f32>) -> vec3<f32> {
    let l = length(v);
    if l > 1e-6 && l < 3.0e38 {
        return v / l;
    }
    return vec3(0.0, 1.0, 0.0);
}

// simple_effects::perp_axis.
fn perp_axis(n: vec3<f32>, prev: vec3<f32>) -> vec3<f32> {
    let a = prev - n * dot(prev, n);
    if dot(a, a) > 1e-6 {
        return normalize(a);
    }
    var r = vec3(0.0, 1.0, 0.0);
    if abs(n.y) > 0.999 {
        r = vec3(0.0, 0.0, 1.0);
    }
    return normalize(r - n * dot(r, n));
}

// A slot that holds nothing: a quad of no area.
fn pack_empty(slot: u32) {
    let base = 1u + slot * step_data.stride;
    for (var k = 0u; k < step_data.stride; k++) {
        particles[base + k] = vec4(0.0);
    }
}

// EffectInstance::pack of one particle (SFX-014) into the draw's buffer.
fn pack(slot: u32, p: vec3<f32>, v: vec3<f32>, age: f32, lifetime: f32, rotation: f32, spin: f32, seed_bits: f32, axis: vec3<f32>) {
    let age_norm = clamp(age / lifetime, 0.0, 1.0);
    let speed = speed_fraction(length(v));
    let size = row_value(0u, age_norm, speed);
    let color = vec4(
        row_value(1u, age_norm, speed),
        row_value(2u, age_norm, speed),
        row_value(3u, age_norm, speed),
        row_value(4u, age_norm, speed),
    );
    let pw = (step_data.pack * vec4(p, 1.0)).xyz;
    let vw = (step_data.pack * vec4(v, 0.0)).xyz;
    let base = 1u + slot * step_data.stride;
    particles[base] = vec4(pw, age_norm);
    particles[base + 1u] = vec4(vw, size);
    particles[base + 2u] = color;
    particles[base + 3u] = vec4(rotation + spin * age, age, lifetime, seed_bits);
    for (var c = 0u; c < step_data.custom; c++) {
        let r = ROW_CUSTOM + c * 4u;
        particles[base + 4u + c] = vec4(
            row_value(r, age_norm, speed),
            row_value(r + 1u, age_norm, speed),
            row_value(r + 2u, age_norm, speed),
            row_value(r + 3u, age_norm, speed),
        );
    }
    if (step_data.flags & 2u) != 0u {
        let aw = (step_data.pack * vec4(axis, 0.0)).xyz;
        particles[base + 4u + step_data.custom] = vec4(perp_axis(perp_normal(vw), aw), 0.0);
    }
}

// simple_effects::obstacle::obstacle_move (SFX-215): returns the place and velocity.
fn obstacle_move(o: Obstacle, p: vec3<f32>, v: vec3<f32>, dt: f32) -> array<vec3<f32>, 2> {
    let a = o.a.xyz;
    let ab = o.b.xyz - a;
    let len2 = dot(ab, ab);
    var t = 0.0;
    if len2 > 0.0 {
        t = clamp(dot(p - a, ab) / len2, 0.0, 1.0);
    }
    let q = a + ab * t;
    let dv = p - q;
    let l = length(dv);
    var n = vec3(0.0, 1.0, 0.0);
    if l > 1e-6 {
        n = dv / l;
    }
    let d = l - o.a.w;
    var out = array<vec3<f32>, 2>(p, v);
    if !(abs(d) <= 3.4028235e38) {
        return out;
    }
    let push = clamp(step_data.obstacle_response.x, 0.0, 1.0);
    if d < 0.0 && push > 0.0 {
        out[0] = out[0] + n * (-d * push);
        let into = dot(out[1] - o.velocity.xyz, n);
        if into < 0.0 {
            out[1] = out[1] - n * (into * push);
        }
    }
    let drag = step_data.obstacle_response.y;
    let reach = max(step_data.obstacle_response.z, 0.0);
    if drag > 0.0 && (d < reach || d <= 0.0) {
        var w = 1.0;
        if d > 0.0 && reach > 0.0 {
            w = 1.0 - d / reach;
        }
        out[1] = out[1] + (o.velocity.xyz - out[1]) * (1.0 - exp(-drag * w * dt));
    }
    return out;
}

// A particle on its way through a step.
struct Body {
    p: vec3<f32>,
    v: vec3<f32>,
    age: f32,
    axis: vec3<f32>,
}

// simple_effects' step_particles for one particle: the velocity fields as they are when the
// effect is `time` old, the move, the planes and kill regions, the moving obstacles (left out
// of a prewarm's steps, SFX-228), the kept axis, the age; a removed particle's age becomes its
// lifetime. `dt` is positive.
fn advance(b: Body, lifetime: f32, seed: u32, dt: f32, time: f32, obstacles: bool) -> Body {
    let p0 = b.p;
    var p = p0;
    var v = b.v;
    var age = b.age;
    var axis = b.axis;
    let age_norm = clamp(age / lifetime, 0.0, 1.0);
    let speed = speed_fraction(length(v));
    let k = response(seed);
    if (step_data.flags & 4u) != 0u {
        // SFX-182: simple_effects::closed::flow.
        let moved = closed_flow(p0, v, dt, step_data.closed.w, step_data.closed.xyz * k + step_data.closed_wind.xyz);
        p = moved[0];
        v = moved[1];
    } else {
        for (var j = 0u; j < step_data.field_count; j++) {
            let f = step_data.fields[j];
            let after = act(f, p0, v, dt, time, age_norm, speed, age, seed);
            if k != 1.0 && responds(f.kind) {
                v = v + (after - v) * k;
            } else {
                v = after;
            }
        }
        p = p0 + v * dt;
    }
    var alive = true;
    for (var j = 0u; j < step_data.field_count; j++) {
        let f = step_data.fields[j];
        if f.kind == 8u {
            let m = plane_move(f, p0, p, v, dt);
            if m.alive {
                p = m.p;
                v = m.v;
            } else {
                alive = false;
            }
        } else if f.kind == 9u {
            alive = alive && (inside(f, p) != (f.flag != 0u));
        }
    }
    // SFX-215: the moving obstacles, after the planes and kill regions.
    if obstacles {
        for (var j = 0u; j < step_data.obstacle_count; j++) {
            let moved = obstacle_move(step_data.obstacles[j], p, v, dt);
            p = moved[0];
            v = moved[1];
        }
    }
    if (step_data.flags & 2u) != 0u {
        axis = perp_axis(perp_normal(v), axis);
    }
    if alive {
        age = age + dt;
    } else {
        age = max(lifetime, age + dt);
    }
    return Body(p, v, age, axis);
}

// The step (simple_effects' step_particles, then the packing): one slot per invocation.
@compute @workgroup_size(64)
fn step(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i == 0u {
        // The header: the slots drawn, and an axis facing's plane.
        particles[0] = vec4(bitcast<f32>(step_data.count), step_data.plane.xyz);
    }
    let s = i * 4u;
    if i >= step_data.slots || s + 3u >= arrayLength(&state) {
        return;
    }
    if (step_data.flags & 1u) != 0u {
        state[s] = vec4(0.0);
        state[s + 1u] = vec4(0.0);
        state[s + 2u] = vec4(0.0);
        state[s + 3u] = vec4(0.0);
        pack_empty(i);
        return;
    }
    let s0 = state[s];
    let s1 = state[s + 1u];
    let s2 = state[s + 2u];
    let lifetime = s1.w;
    if !(lifetime > 0.0) || s0.w >= lifetime {
        pack_empty(i);
        return;
    }
    var body = Body(s0.xyz, s1.xyz, s0.w, state[s + 3u].xyz);
    let dt = step_data.dt;
    if dt > 0.0 {
        body = advance(body, lifetime, bitcast<u32>(s2.z), dt, step_data.time, true);
        state[s] = vec4(body.p, body.age);
        state[s + 1u] = vec4(body.v, lifetime);
        state[s + 3u] = vec4(body.axis, 0.0);
        if body.age >= lifetime {
            pack_empty(i);
            return;
        }
    }
    pack(i, body.p, body.v, body.age, lifetime, s2.x, s2.y, s2.z, body.axis);
}

// The spawns: each record into its slot, packed, not stepped. SFX-229: a record with a replay
// count r is a particle born in a prewarm, as it was at the end of the step it was born in:
// it is first played the prewarm's r - 1 later steps (the last of them ends at the age
// replay.y) and then the step of the update after the prewarm, as its CPU twin was.
@compute @workgroup_size(64)
fn spawn(@builtin(global_invocation_id) id: vec3<u32>) {
    let k = id.x;
    let r = k * 4u;
    if k >= step_data.spawns || r + 3u >= arrayLength(&spawn_records) {
        return;
    }
    let a = spawn_records[r];
    let b = spawn_records[r + 1u];
    let c = spawn_records[r + 2u];
    let d = spawn_records[r + 3u];
    let slot = u32(c.w);
    let s = slot * 4u;
    if s + 3u >= arrayLength(&state) {
        return;
    }
    let lifetime = b.w;
    var body = Body(a.xyz, b.xyz, a.w, d.xyz);
    let replay = u32(d.w);
    if replay > 0u {
        let seed = bitcast<u32>(c.z);
        let steps = replay - 1u;
        let h = step_data.replay.x;
        for (var j = 0u; j < steps; j++) {
            if body.age >= lifetime || !(h > 0.0) {
                break;
            }
            // simple_effects::gpu::replay_step_time.
            let time = step_data.replay.y - f32(steps - 1u - j) * h;
            body = advance(body, lifetime, seed, h, time, false);
        }
        if step_data.replay.z > 0.0 && body.age < lifetime {
            body = advance(body, lifetime, seed, step_data.replay.z, step_data.replay.w, true);
        }
    }
    state[s] = vec4(body.p, body.age);
    state[s + 1u] = vec4(body.v, lifetime);
    state[s + 2u] = vec4(c.xyz, 0.0);
    state[s + 3u] = vec4(body.axis, 0.0);
    // Only a record that died in its replay is empty (SFX-229). A record without a replay is
    // packed as before: the core hands over no newborn past its lifetime.
    if replay > 0u && body.age >= lifetime {
        pack_empty(slot);
        return;
    }
    pack(slot, body.p, body.v, body.age, lifetime, c.x, c.y, c.z, body.axis);
}

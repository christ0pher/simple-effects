// The GPU emitters' back-to-front sort (spec docs/spec.md SFX-188). Every function here repeats
// one of simple_effects::sort (named above it); crates/bevy_simple_effects/tests/it/gpu_sim.rs
// reads the result back.
//
// scratch: what the step and spawn passes packed, in simple_effects' batch layout, by slot.
// entries: (key bits, slot) per entry, n of them (a power of two).
// particles: the draw's buffer, filled by the gather in the sorted order.

struct SortParams {
    // The view: a perspective camera's eye or an orthographic one's forward (xyz).
    view: vec4<f32>,
    // 1: orthographic.
    ortho: u32,
    // The slots drawn; the entries (a power of two); vec4s per particle.
    drawn: u32,
    n: u32,
    stride: u32,
}

struct Stage {
    j: u32,
    k: u32,
    pad0: u32,
    pad1: u32,
}

@group(0) @binding(0) var<uniform> params: SortParams;
@group(0) @binding(1) var<uniform> stage: Stage;
@group(0) @binding(2) var<storage, read> scratch: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> entries: array<vec2<u32>>;
@group(0) @binding(4) var<storage, read_write> particles: array<vec4<f32>>;

// simple_effects::sort::key_bits: every NaN the positive NaN, then ordered as total_cmp.
fn key_bits(key: f32) -> u32 {
    var b = bitcast<u32>(key);
    if (b & 0x7fffffffu) > 0x7f800000u {
        b = 0x7fc00000u;
    }
    if (b & 0x80000000u) != 0u {
        return ~b;
    }
    return b | 0x80000000u;
}

// simple_effects::sort::SortView::key.
fn view_key(p: vec3<f32>) -> f32 {
    if params.ortho != 0u {
        return dot(p, params.view.xyz);
    }
    let d = p - params.view.xyz;
    return dot(d, d);
}

// simple_effects::sort::DEAD_KEY_BITS, PAD_KEY_BITS: a dead slot below every key (−∞ is
// 0x007fffff), padding below that.
const DEAD: u32 = 1u;
const PAD: u32 = 0u;

// Each entry: a drawn slot's key, a dead slot's DEAD, padding PAD.
@compute @workgroup_size(64)
fn keys(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= params.n {
        return;
    }
    if i >= params.drawn {
        entries[i] = vec2(PAD, i);
        return;
    }
    let base = 1u + i * params.stride;
    let lifetime = scratch[base + 3u].z;
    if !(lifetime > 0.0) {
        entries[i] = vec2(DEAD, i);
        return;
    }
    entries[i] = vec2(key_bits(view_key(scratch[base].xyz)), i);
}

// simple_effects::sort's `before`: bits descending, then slot ascending.
fn before(a: vec2<u32>, b: vec2<u32>) -> bool {
    return a.x > b.x || (a.x == b.x && a.y < b.y);
}

// simple_effects::sort::bitonic_pass: one stage, thread t < n/2.
@compute @workgroup_size(64)
fn bitonic(@builtin(global_invocation_id) id: vec3<u32>) {
    let t = id.x;
    if t >= params.n / 2u {
        return;
    }
    let j = stage.j;
    let lo = 2u * j * (t / j) + t % j;
    let hi = lo + j;
    let a = entries[lo];
    let b = entries[hi];
    let forward = (lo & stage.k) == 0u;
    if before(b, a) == forward && any(a != b) {
        entries[lo] = b;
        entries[hi] = a;
    }
}

// The header and each drawn slot's particle, in the entries' order.
@compute @workgroup_size(64)
fn gather(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i == 0u {
        particles[0] = scratch[0];
    }
    if i >= params.drawn {
        return;
    }
    let src = 1u + entries[i].y * params.stride;
    let dst = 1u + i * params.stride;
    for (var k = 0u; k < params.stride; k++) {
        particles[dst + k] = scratch[src + k];
    }
}

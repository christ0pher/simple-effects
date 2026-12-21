// bevy_simple_effects' pass over birth records (spec docs/spec.md SFX-355): every particle of
// every recorded emitter, worked out from what it was born with and its age and written in
// simple_effects' batch layout (particle.wesl reads it). `particle` repeats
// simple_effects::record::particle, the definition; tests/it/records.rs compares them.
//
// frame: the frame's jobs, births and chunks, one after another; tables: each definition's
// numbers and rows (simple_effects::record::Table). Words, not floats: a seed's bits stay as
// they are.

struct Run {
    // The vec4 the chunks and the births start at; how many chunks.
    chunks_at: u32,
    births_at: u32,
    chunks: u32,
    // Workgroups in a row of the dispatch.
    columns: u32,
}

@group(0) @binding(0) var<uniform> run: Run;
@group(0) @binding(1) var<storage, read> frame: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read> tables: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> particles: array<vec4<u32>>;

// A row of a table: its samples' places, four in a vec4, then their values.
const SAMPLES: u32 = 128u;
const ROW: u32 = 160u;
// vec4s before a table's rows, before a job's properties.
const TABLE_HEAD: u32 = 4u;
const JOB_HEAD: u32 = 6u;
const HEADER: u32 = 0xffffffffu;

fn floats(at: u32) -> vec4<f32> {
    return bitcast<vec4<f32>>(frame[at]);
}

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

// simple_effects::record::turn: `lo..hi` by the seed's number `k`.
fn pick(lo: f32, hi: f32, seed: u32, k: u32) -> f32 {
    if hi <= lo {
        return lo;
    }
    return lo + (hi - lo) * unit(hash_u32(seed ^ k));
}

// simple_effects::record::unpack_direction.
fn direction(v: u32) -> vec3<f32> {
    let x = f32(v & 0xffffu) / 65535.0 * 2.0 - 1.0;
    let y = f32(v >> 16u) / 65535.0 * 2.0 - 1.0;
    let z = 1.0 - abs(x) - abs(y);
    let t = max(-z, 0.0);
    return normalize(vec3(x - t * select(-1.0, 1.0, x >= 0.0), y - t * select(-1.0, 1.0, y >= 0.0), z));
}

// simple_effects::closed::flow: place and velocity after t under dv/dt = a − k·v.
fn flow(p: vec3<f32>, v: vec3<f32>, t: f32, k: f32, a: vec3<f32>) -> array<vec3<f32>, 2> {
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

// simple_effects::Ctx::speed_fraction.
fn speed_fraction(speed: f32, lo: f32, hi: f32) -> f32 {
    if hi > lo {
        return clamp((speed - lo) / (hi - lo), 0.0, 1.0);
    }
    return select(0.0, 1.0, speed >= lo);
}

// Row `r` of the table at `at`, at `x`: between the two samples around it
// (simple_effects::record::Table::row).
fn row(at: u32, r: u32, x: f32) -> vec4<f32> {
    let o = at + TABLE_HEAD + r * ROW;
    let t = clamp(x, 0.0, 1.0);
    var i = 0u;
    for (var s = SAMPLES / 2u; s > 0u; s >>= 1u) {
        let j = i + s;
        if tables[o + j / 4u][j % 4u] <= t {
            i = j;
        }
    }
    i = min(i, SAMPLES - 2u);
    let j = i + 1u;
    let a = tables[o + i / 4u][i % 4u];
    let b = tables[o + j / 4u][j % 4u];
    let p = tables[o + SAMPLES / 4u + i];
    return p + (tables[o + SAMPLES / 4u + j] - p) * ((t - a) / (b - a));
}

// Property `k` of the job at `job` (simple_effects::record::Read).
fn property(job: u32, k: u32, at: u32, age: f32, speed: f32) -> vec4<f32> {
    let o = job + JOB_HEAD + k * 2u;
    let read = frame[o];
    if read.x == 0u {
        return floats(o + 1u);
    }
    let x = select(age, speed, read.x == 2u);
    let a = row(at, read.y, x);
    if read.y == read.z {
        return a;
    }
    return a + (row(at, read.z, x) - a) * bitcast<f32>(read.w);
}

fn put(at: u32, v: vec4<f32>) {
    particles[at] = bitcast<vec4<u32>>(v);
}

fn particle(job: u32, i: u32) {
    let head = frame[job];
    let more = frame[job + 1u];
    let now = bitcast<f32>(more.x);
    let at = more.y;
    let birth = run.births_at + (head.x + i) * 2u;
    let start = floats(birth);
    let b = frame[birth + 1u];
    let seed = b.w;
    let lifetime = bitcast<f32>(b.z);
    let age = max(now - start.w, 0.0);
    let norm = clamp(age / lifetime, 0.0, 1.0);
    let pulls = tables[at];
    let jitter = clamp(pulls.y, 0.0, 1.0);
    // simple_effects::field::response.
    let response = 1.0 + jitter * (2.0 * unit(hash_u32(seed ^ 0x85ebca6bu)) - 1.0);
    let a = tables[at + 1u].xyz * response + tables[at + 2u].xyz;
    let moved = flow(start.xyz, direction(b.x) * bitcast<f32>(b.y), age, pulls.x, a);
    let speed = speed_fraction(length(moved[1]), pulls.z, pulls.w);
    let p = vec4(moved[0], 1.0);
    let v = vec4(moved[1], 0.0);
    let mx = floats(job + 2u);
    let my = floats(job + 3u);
    let mz = floats(job + 4u);
    let turns = tables[at + 3u];
    let rotation = pick(turns.x, turns.y, seed, 0x9e3779b9u) + pick(turns.z, turns.w, seed, 0x7f4a7c15u) * age;
    let out = head.y + i * head.z;
    put(out, vec4(dot(mx, p), dot(my, p), dot(mz, p), norm));
    put(out + 1u, vec4(dot(mx, v), dot(my, v), dot(mz, v), property(job, 0u, at, norm, speed).x));
    put(out + 2u, property(job, 1u, at, norm, speed));
    particles[out + 3u] = vec4(bitcast<u32>(rotation), bitcast<u32>(age), b.z, seed);
    for (var k = 0u; k < head.w; k++) {
        put(out + 4u + k, property(job, 2u + k, at, norm, speed));
    }
    if more.z != 0u {
        // SFX-352: an axis facing's plane is each particle's last.
        particles[out + 4u + head.w] = frame[job + 5u];
    }
}

// A chunk a workgroup: (the job's vec4, its first particle, how many) or (HEADER, the vec4 of a
// draw's header, its particles).
@compute @workgroup_size(64)
fn records(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) i: u32) {
    let c = group.y * run.columns + group.x;
    if c >= run.chunks {
        return;
    }
    let chunk = frame[run.chunks_at + c];
    if chunk.x == HEADER {
        if i == 0u {
            particles[chunk.y] = vec4(chunk.z, 0u, 0u, 0u);
        }
        return;
    }
    if i < chunk.z {
        particle(chunk.x, chunk.y + i);
    }
}

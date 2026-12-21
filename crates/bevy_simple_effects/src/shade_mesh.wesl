// Shaded mesh particles (spec docs/spec.md SFX-326): each copy placed by the mesh particles'
// vertex stage, drawn unlit by the shade stack at the mesh's UV, its fresnel facing from the
// interpolated normal, the depth gap from the prepass; simple_effects::shade::evaluate_packed.
// With a volume (SFX-338), a ball of noise density marched along the view ray and coloured by
// the stack's ramp instead; simple_effects::volume::march.
// Module `bevy_simple_effects::shade_mesh`.

import bevy_simple_effects::mesh_particle::{MeshParticleOutput, gradient_noise, hash_unit, mesh_params, mesh_variation};
import bevy_simple_effects::looks::shade::{shade, shade_evaluate, shade_ramp};
import bevy_simple_effects::particle::{particle_adds, particle_custom, particle_gap, particle_hash, particle_output, particle_vec4};
import bevy_pbr::render::mesh_view_bindings::view;

const VOLUME_SEED: u32 = 0x564f4c55u;
const OPAQUE_T: f32 = 0.001953125;

// simple_effects::volume::volume_offset.
fn volume_offset(seed: u32) -> vec3<f32> {
    let h0 = particle_hash(seed ^ 0x2c1b3c6du);
    let h1 = particle_hash(h0);
    let h2 = particle_hash(h1);
    return vec3(hash_unit(h0), hash_unit(h1), hash_unit(h2)) * 64.0;
}

// simple_effects::volume::coverage_at.
fn volume_coverage(age_norm: f32) -> f32 {
    let c = mesh_params.volume_coverage * (1.0 + (mesh_params.volume_end - 1.0) * age_norm);
    if !(abs(c) <= 3.40282347e38) {
        return 0.0;
    }
    return clamp(c, 0.0, 1.0);
}

fn volume_smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

// simple_effects::volume::density.
fn volume_density(q: vec3<f32>, age: f32, age_norm: f32, seed: u32) -> f32 {
    let r = length(q);
    var w = 0.0;
    if mesh_params.volume_edge > 0.0 {
        w = volume_smoothstep(0.0, mesh_params.volume_edge, 1.0 - r);
    } else if r <= 1.0 {
        w = 1.0;
    }
    let c = volume_coverage(age_norm);
    if w <= 0.0 || c <= 0.0 {
        return 0.0;
    }
    var offset = vec3(0.0);
    if mesh_params.volume_seeded != 0u {
        offset = volume_offset(seed);
    }
    let p = q * mesh_params.volume_scale - mesh_params.volume_pan * age + offset;
    var f = 0.0;
    var weights = 0.0;
    var freq = 1.0;
    var weight = 1.0;
    for (var k = 0u; k < clamp(mesh_params.volume_octaves, 1u, 4u); k++) {
        f += weight * gradient_noise(p * freq, VOLUME_SEED).x;
        weights += weight;
        freq *= 2.0;
        weight *= 0.5;
    }
    let n = 0.5 + 0.5 * clamp(f / weights, -1.0, 1.0);
    return clamp((n - (1.0 - c)) / c, 0.0, 1.0) * w;
}

// simple_effects::volume::chord: (t0, t1, met: 1 or 0).
fn volume_chord(origin: vec3<f32>, dir: vec3<f32>, centre: vec3<f32>, r: f32) -> vec3<f32> {
    let o = origin - centre;
    let b = dot(o, dir);
    let c = dot(o, o) - r * r;
    let disc = b * b - c;
    if !(disc > 0.0) || !(r > 0.0) {
        return vec3(0.0);
    }
    let s = sqrt(disc);
    let t1 = -b + s;
    if !(t1 > 0.0) {
        return vec3(0.0);
    }
    return vec3(-b - s, t1, 1.0);
}

// simple_effects::volume::steps.
fn volume_steps(distance: f32) -> u32 {
    let n = clamp(mesh_params.volume_steps, 1u, 64u);
    let lod = mesh_params.volume_lod;
    if lod > 0.0 && distance > lod {
        let far = u32(floor(f32(n) * lod / distance + 0.5));
        return min(max(far, min(n, 4u)), n);
    }
    return n;
}

// simple_effects::volume::march: the premultiplied colour and the alpha.
fn volume_march(origin: vec3<f32>, dir: vec3<f32>, centre: vec3<f32>, radius: f32, age: f32, age_norm: f32, seed: u32, color: vec4<f32>, distance: f32) -> vec4<f32> {
    let ch = volume_chord(origin, dir, centre, radius);
    if ch.z == 0.0 {
        return vec4(0.0);
    }
    let a = max(ch.x, 0.0);
    let n = volume_steps(distance);
    let dt = (ch.y - a) / f32(n);
    let du = dt / radius;
    var t_left = 1.0;
    var rgb = vec3(0.0);
    for (var k = 0u; k < n; k++) {
        let t = a + (f32(k) + 0.5) * dt;
        let q = (origin + dir * t - centre) / radius;
        let d = volume_density(q, age, age_norm, seed);
        if d <= 0.0 {
            continue;
        }
        let c = shade_ramp(d, age_norm);
        let alpha = (1.0 - exp(-mesh_params.volume_density * d * du)) * c.a;
        rgb += c.rgb * (t_left * alpha);
        t_left *= 1.0 - alpha;
        if t_left < OPAQUE_T {
            break;
        }
    }
    return vec4(color.rgb * rgb * color.a, (1.0 - t_left) * color.a);
}

// SFX-338: the volume seen through this fragment of the mesh, or nothing (w < 0) on a face
// turned toward the camera (simple_effects::volume::draws: the back face draws it).
fn volume_fragment(in: MeshParticleOutput, ortho: bool, front: bool) -> vec4<f32> {
    if front {
        return vec4(0.0, 0.0, 0.0, -1.0);
    }
    let v0 = particle_vec4(in.index, 0u);
    let v1 = particle_vec4(in.index, 1u);
    let variation = mesh_variation(in.seed);
    let s = mesh_params.scale * variation.xyz;
    let radius = v1.w * min(s.x, min(s.y, s.z)) * 0.5 * mesh_params.volume_hold;
    let centre = v0.xyz;
    let distance = length(centre - view.world_position);
    var dir: vec3<f32>;
    var origin: vec3<f32>;
    if ortho {
        dir = -bevy_pbr::render::pbr_functions::calculate_view(vec4(in.world_position, 1.0), true);
        origin = in.world_position - dir * (length(in.world_position - centre) + 2.0 * radius);
    } else {
        origin = view.world_position;
        dir = normalize(in.world_position - origin);
    }
    return volume_march(origin, dir, centre, radius, in.age.x, in.age.y, in.seed, in.color, distance);
}

@fragment
fn fragment(in: MeshParticleOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let channel = shade.v[2].z;
    var erode = 0.0;
    if channel >= 0.0 {
        erode = particle_custom(in.index, u32(channel)).x;
    }
    // How squarely the surface faces the camera, |n · v| (v toward the eye, or along the view
    // for an orthographic camera).
    let ortho = view.clip_from_view[3].w == 1.0;
    if mesh_params.volume != 0u {
        let pa = volume_fragment(in, ortho, front);
        if pa.a <= 0.0 {
            discard;
        }
        let out = particle_output(pa.rgb / max(pa.a, 1e-6), pa.a);
        if !particle_adds(out) {
            discard;
        }
        return out;
    }
    let v = bevy_pbr::render::pbr_functions::calculate_view(vec4(in.world_position, 1.0), ortho);
    let facing = abs(dot(normalize(in.world_normal), v));
    let pa = shade_evaluate(in.uv, in.age.x, in.age.y, in.seed, erode, particle_gap(in.position), facing, in.color);
    let out = particle_output(pa.rgb / max(pa.a, 1e-6), pa.a);
    if !particle_adds(out) {
        discard;
    }
    return out;
}

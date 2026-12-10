// Mesh particles (spec docs/spec.md SFX-194, SFX-195): each copy of the draw's mesh is one
// particle's mesh, placed as simple_effects::mesh_particle::mesh_vertex places it, and lit with
// Bevy's PBR lighting in the particle's colour.
// Module `bevy_simple_effects::mesh_particle`.

import bevy_simple_effects::particle::{particle_count, particle_hash, particle_output, particle_vec4};
import bevy_pbr::render::mesh_view_bindings::view;

struct MeshParams {
    // The mesh's scale on its own axes.
    scale: vec3<f32>,
    // 0 tumble, 1 along the velocity, 2 upright, 3 toward the camera.
    orient: u32,
    roughness: f32,
    metallic: f32,
    // The light given off: the colour times this.
    emissive: f32,
    // 1: opaque (the colour's alpha ignored).
    opaque: u32,
    // SFX-197: each particle's own proportions and shade.
    scale_jitter: f32,
    shade_jitter: f32,
    // SFX-198: 1 with a rock surface, its grain, contrast and bumps.
    rock: u32,
    rock_scale: f32,
    rock_contrast: f32,
    rock_bumps: f32,
    // SFX-332: 1 with a displacement, its numbers.
    displace: u32,
    displace_amount: f32,
    displace_end: f32,
    displace_scale: f32,
    displace_pan: vec3<f32>,
    displace_octaves: u32,
    // 1: each particle its own pattern.
    displace_seeded: u32,
    // SFX-338: 1 with a volume (drawn by a shaded mesh), its numbers.
    volume: u32,
    volume_steps: u32,
    volume_density: f32,
    volume_scale: f32,
    volume_pan: vec3<f32>,
    volume_octaves: u32,
    volume_coverage: f32,
    volume_end: f32,
    volume_edge: f32,
    volume_lod: f32,
    // 1: each particle its own pattern.
    volume_seeded: u32,
    // simple_effects::volume::hold: the share of half the narrowest axis the ball fills.
    volume_hold: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(92) var<uniform> mesh_params: MeshParams;

struct MeshVertex {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // The copy's (the particle's) index.
    @location(2) index: u32,
    // SFX-326: the mesh's UV (zeros for a mesh without UVs).
    @location(3) uv: vec2<f32>,
}

struct MeshParticleOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    // SFX-198: the point in the mesh's own frame (after its scale and variation), its normal
    // there, the particle's rotation and seed.
    @location(3) local_position: vec3<f32>,
    @location(4) local_normal: vec3<f32>,
    @location(5) @interpolate(flat) rotation: vec4<f32>,
    @location(6) @interpolate(flat) seed: u32,
    // SFX-326: the mesh's UV, the particle's age and age over its lifetime, and its index.
    @location(7) uv: vec2<f32>,
    @location(8) @interpolate(flat) age: vec2<f32>,
    @location(9) @interpolate(flat) index: u32,
}

const PI: f32 = 3.14159265358979;

// glam's Quat::from_axis_angle as (x, y, z, w).
fn quat_axis_angle(axis: vec3<f32>, angle: f32) -> vec4<f32> {
    let h = angle * 0.5;
    return vec4(axis * sin(h), cos(h));
}

// The product a·b (b first, then a).
fn quat_mul(a: vec4<f32>, b: vec4<f32>) -> vec4<f32> {
    return vec4(a.w * b.xyz + b.w * a.xyz + cross(a.xyz, b.xyz), a.w * b.w - dot(a.xyz, b.xyz));
}

fn quat_rotate(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

// glam's Quat::from_rotation_arc(+Y, to) for a unit `to` (+Y's any_orthonormal_vector is −Z).
fn quat_arc_from_y(to: vec3<f32>) -> vec4<f32> {
    let d = to.y;
    let eps = 1.0 - 2.0 * 1.1920929e-7;
    if d > eps {
        return vec4(0.0, 0.0, 0.0, 1.0);
    }
    if d < -eps {
        return quat_axis_angle(vec3(0.0, 0.0, -1.0), PI);
    }
    let c = cross(vec3(0.0, 1.0, 0.0), to);
    return normalize(vec4(c, 1.0 + d));
}

// simple_effects::emitter::unit_or_up.
fn unit_or_up(v: vec3<f32>) -> vec3<f32> {
    let l = length(v);
    if l > 1e-6 && l < 3.0e38 {
        return v / l;
    }
    return vec3(0.0, 1.0, 0.0);
}

// `(h >> 8) / 2²⁴`.
fn hash_unit(h: u32) -> f32 {
    return f32(h >> 8u) * (1.0 / 16777216.0);
}

// simple_effects::mesh_particle::tumble_axis.
fn tumble_axis(seed: u32) -> vec3<f32> {
    let h1 = particle_hash(seed);
    let h2 = particle_hash(h1);
    let z = 1.0 - 2.0 * hash_unit(h1);
    let phi = 2.0 * PI * hash_unit(h2);
    let r = sqrt(max(1.0 - z * z, 0.0));
    return vec3(r * cos(phi), r * sin(phi), z);
}

// simple_effects::mesh_particle::velocity_frame: +Y onto `d`, +X kept level.
fn velocity_frame(d: vec3<f32>) -> vec4<f32> {
    var yaw = 0.0;
    if d.x * d.x + d.z * d.z > 1e-12 {
        yaw = atan2(d.x, d.z);
    }
    let pitch = acos(clamp(d.y, -1.0, 1.0));
    return quat_mul(quat_axis_angle(vec3(0.0, 1.0, 0.0), yaw), quat_axis_angle(vec3(1.0, 0.0, 0.0), pitch));
}

// simple_effects::mesh_particle::mesh_rotation_seen.
fn mesh_rotation(rotation: f32, velocity: vec3<f32>, seed: u32, to_eye: vec3<f32>) -> vec4<f32> {
    if mesh_params.orient == 3u {
        return quat_mul(quat_arc_from_y(unit_or_up(to_eye)), quat_axis_angle(vec3(0.0, 1.0, 0.0), rotation));
    }
    if mesh_params.orient == 2u {
        return quat_axis_angle(vec3(0.0, 1.0, 0.0), rotation);
    }
    if mesh_params.orient == 1u {
        return quat_mul(velocity_frame(unit_or_up(velocity)), quat_axis_angle(vec3(0.0, 1.0, 0.0), rotation));
    }
    return quat_axis_angle(tumble_axis(seed), rotation);
}

// simple_effects::mesh_particle::mesh_variation: the axis factors (xyz) and the shade (w).
fn mesh_variation(seed: u32) -> vec4<f32> {
    let h0 = particle_hash(seed ^ 0x6d2b79f5u);
    let h1 = particle_hash(h0);
    let h2 = particle_hash(h1);
    let h3 = particle_hash(h2);
    let j = clamp(mesh_params.scale_jitter, 0.0, 1.0);
    let s = clamp(mesh_params.shade_jitter, 0.0, 1.0);
    return vec4(
        1.0 + j * (2.0 * hash_unit(h0) - 1.0),
        1.0 + j * (2.0 * hash_unit(h1) - 1.0),
        1.0 + j * (2.0 * hash_unit(h2) - 1.0),
        1.0 + s * (2.0 * hash_unit(h3) - 1.0),
    );
}

// simple_effects::mesh_particle::rock_offset.
fn rock_offset(seed: u32) -> vec3<f32> {
    let h0 = particle_hash(seed ^ 0x2545f491u);
    let h1 = particle_hash(h0);
    let h2 = particle_hash(h1);
    return vec3(hash_unit(h0), hash_unit(h1), hash_unit(h2)) * 64.0;
}

// simple_effects::noise's gradient of a lattice point.
fn lattice_gradient(ix: i32, iy: i32, iz: i32, seed: u32) -> vec3<f32> {
    let h = particle_hash((bitcast<u32>(ix) * 0x8da6b343u) ^ (bitcast<u32>(iy) * 0xd8163841u) ^ (bitcast<u32>(iz) * 0xcb1ab31fu) ^ seed);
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

// simple_effects::noise::gradient_noise: the value (x) and its gradient (yzw).
fn gradient_noise(p: vec3<f32>, seed: u32) -> vec4<f32> {
    let cell = floor(p);
    let ix = i32(cell.x);
    let iy = i32(cell.y);
    let iz = i32(cell.z);
    let f = p - cell;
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
    let value = n000 + k1 * u + k2 * v + k3 * w + k4 * u * v + k5 * v * w + k6 * w * u + k7 * u * v * w;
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
    return vec4(value, blended + fade_terms);
}

const ROCK_SEED: u32 = 0x524f434bu;

// simple_effects::mesh_particle::rock_surface: the shade (x) and the bumped normal (yzw), in
// the mesh's own frame.
fn rock_surface(local: vec3<f32>, normal: vec3<f32>, seed: u32) -> vec4<f32> {
    let q = local * mesh_params.rock_scale + rock_offset(seed);
    let a = gradient_noise(q, ROCK_SEED);
    let b = gradient_noise(q * 2.0, ROCK_SEED);
    let n = a.x + 0.5 * b.x;
    let g = a.yzw + b.yzw;
    let shade = clamp(1.0 + mesh_params.rock_contrast * n, 0.1, 2.0);
    let tangential = g - normal * dot(g, normal);
    var bumped = normal - mesh_params.rock_bumps * 0.5 * tangential;
    let l = length(bumped);
    if l > 0.0 {
        bumped = bumped / l;
    }
    return vec4(shade, bumped);
}

const DISPLACE_SEED: u32 = 0x44495350u;

// simple_effects::mesh_particle::displace_offset.
fn displace_offset(seed: u32) -> vec3<f32> {
    let h0 = particle_hash(seed ^ 0x7f4a7c15u);
    let h1 = particle_hash(h0);
    let h2 = particle_hash(h1);
    return vec3(hash_unit(h0), hash_unit(h1), hash_unit(h2)) * 64.0;
}

struct Displaced {
    local: vec3<f32>,
    normal: vec3<f32>,
}

// simple_effects::mesh_particle::displace (SFX-332): the point moved along its unit normal by
// the noise, and the moved surface's normal.
fn displace(local: vec3<f32>, normal: vec3<f32>, age: f32, age_norm: f32, seed: u32) -> Displaced {
    var out: Displaced;
    out.local = local;
    out.normal = normal;
    let a = mesh_params.displace_amount * (1.0 + (mesh_params.displace_end - 1.0) * age_norm);
    // None, or not a finite number (the core's `is_finite`).
    if a == 0.0 || !(abs(a) <= 3.40282347e38) {
        return out;
    }
    var offset = vec3(0.0);
    if mesh_params.displace_seeded != 0u {
        offset = displace_offset(seed);
    }
    let q = local * mesh_params.displace_scale - mesh_params.displace_pan * age + offset;
    var f = 0.0;
    var g = vec3(0.0);
    var weights = 0.0;
    var freq = 1.0;
    var weight = 1.0;
    for (var k = 0u; k < clamp(mesh_params.displace_octaves, 1u, 4u); k++) {
        let n = gradient_noise(q * freq, DISPLACE_SEED);
        f += weight * n.x;
        g += n.yzw * (weight * freq);
        weights += weight;
        freq *= 2.0;
        weight *= 0.5;
    }
    f = f / weights;
    g = g * (mesh_params.displace_scale / weights);
    if abs(f) >= 1.0 {
        f = clamp(f, -1.0, 1.0);
        g = vec3(0.0);
    }
    out.local = local + normal * (a * f);
    let tangential = g - normal * dot(g, normal);
    let bent = normal - a * tangential;
    let l = length(bent);
    if l > 0.0 {
        out.normal = bent / l;
    } else {
        out.normal = vec3(0.0);
    }
    return out;
}

// A copy past the live count, or of an empty slot: nothing drawn.
fn nothing() -> MeshParticleOutput {
    var out: MeshParticleOutput;
    out.position = vec4(0.0, 0.0, 0.0, 1.0);
    out.color = vec4(0.0);
    return out;
}

@vertex
fn vertex(in: MeshVertex) -> MeshParticleOutput {
    let i = in.index;
    if i >= particle_count() {
        return nothing();
    }
    let v0 = particle_vec4(i, 0u);
    let v1 = particle_vec4(i, 1u);
    let v3 = particle_vec4(i, 3u);
    // An empty slot of a GPU emitter (all zeros): no lifetime.
    if !(v3.z > 0.0) {
        return nothing();
    }
    // simple_effects::mesh_particle::mesh_vertex.
    let seed = bitcast<u32>(v3.w);
    let q = mesh_rotation(v3.x, v1.xyz, seed, view.world_position - v0.xyz);
    // SFX-197: the particle's own proportions and shade.
    let variation = mesh_variation(seed);
    let scale = mesh_params.scale * variation.xyz;
    var local = in.position * scale;
    var local_normal = in.normal / scale;
    // SFX-332: moved along the normal by the displacement's noise.
    if mesh_params.displace != 0u {
        let len = length(local_normal);
        var unit = vec3(0.0);
        if len > 0.0 {
            unit = local_normal / len;
        }
        let d = displace(local, unit, v3.y, v0.w, seed);
        local = d.local;
        local_normal = d.normal;
    }
    let world = v0.xyz + quat_rotate(q, local) * v1.w;
    var out: MeshParticleOutput;
    out.world_position = world;
    out.world_normal = quat_rotate(q, local_normal);
    out.position = view.clip_from_world * vec4(world, 1.0);
    out.color = particle_vec4(i, 2u);
    out.color = vec4(out.color.rgb * variation.w, out.color.a);
    out.local_position = local;
    out.local_normal = local_normal;
    out.rotation = q;
    out.seed = seed;
    out.uv = in.uv;
    out.age = vec2(v3.y, v0.w);
    out.index = i;
    return out;
}

// SFX-195: Bevy's PBR lighting of a surface in the particle's colour, then its fog and tone
// mapping; opaque, or blended as the emitter's blend.
@fragment
fn fragment(in: MeshParticleOutput) -> @location(0) vec4<f32> {
    var pbr = bevy_pbr::render::pbr_types::pbr_input_new();
    var alpha = in.color.a;
    // SFX-198: the rock surface's shade and bumped normal.
    var rgb = in.color.rgb;
    var n = normalize(in.world_normal);
    if mesh_params.rock != 0u {
        let rock = rock_surface(in.local_position, normalize(in.local_normal), in.seed);
        rgb = rgb * rock.x;
        n = normalize(quat_rotate(in.rotation, rock.yzw));
    }
    if mesh_params.opaque != 0u {
        alpha = 1.0;
    }
    pbr.material.base_color = vec4(rgb, alpha);
    pbr.material.perceptual_roughness = clamp(mesh_params.roughness, 0.089, 1.0);
    pbr.material.metallic = clamp(mesh_params.metallic, 0.0, 1.0);
    // Bevy's lighting scales the emissive light by the alpha; the blend below scales it once
    // more, so it is given divided by the alpha: the glow fades with the alpha once, as the lit
    // light does.
    pbr.material.emissive = vec4(rgb * max(mesh_params.emissive, 0.0) / max(alpha, 1e-4), 0.0);
    // Fog on; the alpha left as it is (the blend is applied below).
    pbr.material.flags = bevy_pbr::render::pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT
        | bevy_pbr::render::pbr_types::STANDARD_MATERIAL_FLAGS_ALPHA_MODE_PREMULTIPLIED;
    pbr.frag_coord = in.position;
    pbr.world_position = vec4(in.world_position, 1.0);
    pbr.is_orthographic = view.clip_from_view[3].w == 1.0;
    pbr.world_normal = n;
    pbr.N = n;
    pbr.V = bevy_pbr::render::pbr_functions::calculate_view(pbr.world_position, pbr.is_orthographic);
    pbr.flags = bevy_pbr::render::mesh_types::MESH_FLAGS_SHADOW_RECEIVER_BIT;
    var color = bevy_pbr::render::pbr_functions::apply_pbr_lighting(pbr);
    color = bevy_pbr::render::pbr_functions::main_pass_post_lighting_processing(pbr, color);
    if mesh_params.opaque != 0u {
        return vec4(color.rgb, 1.0);
    }
    return particle_output(color.rgb, alpha);
}

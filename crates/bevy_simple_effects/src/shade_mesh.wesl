// Shaded mesh particles (spec docs/spec.md SFX-326): each copy placed by the mesh particles'
// vertex stage, drawn unlit by the shade stack at the mesh's UV, its fresnel facing from the
// interpolated normal, the depth gap from the prepass; simple_effects::shade::evaluate_packed.
// Module `bevy_simple_effects::shade_mesh`.

import bevy_simple_effects::mesh_particle::MeshParticleOutput;
import bevy_simple_effects::looks::shade::{shade, shade_evaluate};
import bevy_simple_effects::particle::{particle_adds, particle_custom, particle_gap, particle_output};
import bevy_pbr::render::mesh_view_bindings::view;

@fragment
fn fragment(in: MeshParticleOutput) -> @location(0) vec4<f32> {
    let channel = shade.v[2].z;
    var erode = 0.0;
    if channel >= 0.0 {
        erode = particle_custom(in.index, u32(channel)).x;
    }
    // How squarely the surface faces the camera, |n · v| (v toward the eye, or along the view
    // for an orthographic camera).
    let ortho = view.clip_from_view[3].w == 1.0;
    let v = bevy_pbr::render::pbr_functions::calculate_view(vec4(in.world_position, 1.0), ortho);
    let facing = abs(dot(normalize(in.world_normal), v));
    let pa = shade_evaluate(in.uv, in.age.x, in.age.y, in.seed, erode, particle_gap(in.position), facing, in.color);
    let out = particle_output(pa.rgb / max(pa.a, 1e-6), pa.a);
    if !particle_adds(out) {
        discard;
    }
    return out;
}

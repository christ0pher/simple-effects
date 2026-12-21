// bevy_simple_effects' particle base (spec docs/spec.md SFX-019, SFX-020).
// Module `bevy_simple_effects::particle`: custom fragment shaders import it.
//
// Bindings 90, 91 and 93 of the material group are the base's; an extension owns 0..=89.
// Binding 90 holds every draw's particles (SFX-351), read through `particle_base` and the functions
// below it: a draw's header (bitcast<f32>(live count), the axis facing's plane normal), then its
// particles as simple_effects' batch layout: `stride` vec4s each (position + age_norm, velocity + size,
// colour, rotation + age + lifetime + seed bits, then the custom channels, then a perp facing's
// axis (SFX-145) or a ribbon's (s, d, cut, 0): its length along the band, the joint's distance,
// and 1 where no band joins the previous joint (a jittered beam's branches, SFX-225)).

import bevy_pbr::render::mesh_view_bindings::view;

struct ParticleParams {
    // vec4s per particle (4 + custom channels).
    stride: u32,
    // 0: camera-facing square; 1: stretched along the velocity; 2: a ribbon (SFX-123); 3: lying
    // in a plane (SFX-142), its normal in the header; 4: across the velocity (SFX-145), its axis
    // the particle's last vec4.
    facing: u32,
    // 0: additive; 1: premultiplied alpha; 2: alpha blend.
    blend: u32,
    // Facing 1: the length is size · (1 + stretch · |v|), or velocity_mode's bit 3. Facing 2: the longest link. Facing 4:
    // the edge-on fade (0 off).
    stretch: f32,
    // Soft particles' fade distance (SFX-124); 0 off.
    soft: f32,
    // How much the scene's lights light the particles (SFX-130); 0 unlit.
    lit: f32,
    // How round lit particles are lit (SFX-131); 0 flat.
    rounded: f32,
    // 1: sizes in pixels on the screen (SFX-143).
    screen_size: u32,
    // The near-camera fade (SFX-152) in particle sizes: its start and length; length 0 off.
    near_start: f32,
    near_length: f32,
    // The velocity facing's axis (SFX-156..SFX-158): bit 0 along the world velocity, bit 1
    // anchored at the tail, bit 2 the end-on fade with its cull, fade and scale, bit 3 a length of
    // its own (SFX-356): size · length_ratio · x + stretch · |v|, bit 4 stretched backward only
    // (SFX-357).
    velocity_mode: u32,
    end_cull: f32,
    end_fade: f32,
    end_scale: f32,
    // A ribbon's texture along its band (SFX-185): 0 profile, 1 stretch, 2 tile (ribbon_tile units
    // a repeat).
    ribbon_uv: u32,
    ribbon_tile: f32,
    // SFX-211: 1 when the particles shadow each other (binding 93 holds their transmittances).
    self_shadow: u32,
    // SFX-351: the draw's slot in the shared particle buffer; 0: the buffer is the draw's own.
    slot: u32,
    // SFX-352: 1 when the draw holds many emitters' particles; facing 3's normal is then each
    // particle's last vec4.
    merged: u32,
    length_ratio: f32,
    // The particle's vec4 whose x scales the length; 0: none.
    length_vec4: u32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(90) var<storage, read> particles: array<vec4<f32>>;
@group(constants::MATERIAL_BIND_GROUP) @binding(91) var<uniform> particle_params: ParticleParams;
// SFX-211: each slot's transmittance toward the self-shadow's light (ones when not shadowed).
@group(constants::MATERIAL_BIND_GROUP) @binding(93) var<storage, read> particle_shadows: array<f32>;

struct Vertex {
    // xy: the quad corner in [-0.5, 0.5]; z: the particle index.
    @location(0) corner: vec3<f32>,
}

struct ParticleVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec3<f32>,
    // [0, 1] across the quad.
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) age_norm: f32,
    @location(4) @interpolate(flat) index: u32,
    // SFX-211: the particle's transmittance toward its self-shadow's light (1 unshadowed).
    @location(5) shadow: f32,
}

// simple_effects::shared (SFX-350): the vec4 of the draw's header, its particles after it. In the
// shared buffer the table at its start says where (0, a live count of 0, when the draw has
// nothing this frame); a draw's own buffer starts with it.
fn particle_base() -> u32 {
    let slot = particle_params.slot;
    if slot == 0u {
        return 0u;
    }
    return bitcast<u32>(particles[slot / 4u][slot % 4u]);
}

// The live particles this frame.
fn particle_count() -> u32 {
    return bitcast<u32>(particles[particle_base()].x);
}

// An axis facing's plane normal in the world (SFX-142).
fn particle_plane() -> vec3<f32> {
    return particles[particle_base()].yzw;
}

// The plane normal of particle `i` (SFX-352): its own in a merged draw, else the header's.
fn particle_plane_of(i: u32) -> vec3<f32> {
    if particle_params.merged == 0u {
        return particle_plane();
    }
    return particle_vec4(i, particle_params.stride - 1u).xyz;
}

// simple_effects::axis_basis: an axis quad's right and up for its plane's normal.
fn particle_axis_basis(normal: vec3<f32>) -> mat2x3<f32> {
    var n = vec3(0.0, 1.0, 0.0);
    let l = length(normal);
    if l > 0.0 && l == l && l < 3.0e38 {
        n = normal / l;
    }
    var r = vec3(0.0, -1.0, 0.0);
    if abs(n.y) > 0.999 {
        r = vec3(0.0, 0.0, 1.0);
    }
    let right = normalize(cross(n, r));
    return mat2x3(right, cross(n, right));
}

// simple_effects::perp_normal: a perp quad's normal for a velocity.
fn particle_perp_normal(v: vec3<f32>) -> vec3<f32> {
    let l = length(v);
    if l > 1e-6 && l < 3.0e38 {
        return v / l;
    }
    return vec3(0.0, 1.0, 0.0);
}

// simple_effects::perp_axis: `prev` across `n`, or the reference axis so projected.
fn particle_perp_axis(n: vec3<f32>, prev: vec3<f32>) -> vec3<f32> {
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

// simple_effects::perp_basis: particle i's perp quad's right and up from its velocity and kept
// axis (the particle's last vec4).
fn particle_perp_basis(i: u32) -> mat2x3<f32> {
    let n = particle_perp_normal(particle_vec4(i, 1u).xyz);
    let right = particle_perp_axis(n, particle_vec4(i, particle_params.stride - 1u).xyz);
    return mat2x3(right, cross(n, right));
}

// simple_effects::velocity_quad's unit vector: `v / |v|`, `+Y` when not longer than
// VELOCITY_TINY.
fn particle_unit_or_up(v: vec3<f32>) -> vec3<f32> {
    let l = length(v);
    if l > 1e-6 && l < 3.0e38 {
        return v / l;
    }
    return vec3(0.0, 1.0, 0.0);
}

// simple_effects::viewing_fade: a perp quad's fade as it turns edge-on.
fn particle_viewing_fade(n: vec3<f32>, to_camera: vec3<f32>, w: f32) -> f32 {
    if !(w > 0.0) {
        return 1.0;
    }
    let l = length(to_camera);
    if !(l > 0.0) {
        return 1.0;
    }
    let t = clamp(abs(dot(n, to_camera / l)) / w, 0.0, 1.0);
    return t * t;
}

// A particle's size at `center` (SFX-143): simple_effects::pixel_world_size of it in pixels with
// screen sizes on, else as it is.
fn particle_size(size: f32, center: vec3<f32>) -> f32 {
    if particle_params.screen_size == 0u {
        return size;
    }
    let proj_y = view.clip_from_view[1][1];
    let per_unit_depth = 2.0 / (proj_y * view.viewport.w);
    if view.clip_from_view[3][3] == 1.0 {
        return size * per_unit_depth;
    }
    let depth = -(view.view_from_world * vec4(center, 1.0)).z;
    return size * per_unit_depth * depth;
}

// simple_effects::near_fade (SFX-152) of a particle at `center` drawn `size` wide in the world:
// 0 within near_start sizes of view depth, 1 from near_start + near_length sizes on.
fn particle_near_fade(center: vec3<f32>, size: f32) -> f32 {
    let s = abs(size);
    let len = particle_params.near_length * s;
    let depth = -(view.view_from_world * vec4(center, 1.0)).z;
    if !(len > 0.0) || depth != depth || particle_params.near_start != particle_params.near_start {
        return 1.0;
    }
    return clamp((depth - particle_params.near_start * s) / len, 0.0, 1.0);
}

// simple_effects::fragment_adds (SFX-153): whether a fragment's output adds anything to the
// target as the emitter's blend takes it; a fragment shader discards it otherwise.
fn particle_adds(out: vec4<f32>) -> bool {
    let rgb = max(out.r, max(out.g, out.b));
    var m = out.a;
    if particle_params.blend == 0u {
        m = rgb;
    } else if particle_params.blend == 1u {
        m = max(rgb, out.a);
    }
    return !(m <= 1.0 / 65536.0);
}

// vec4 `k` of particle `i` (0..3 the standard fields, 4.. the custom channels).
fn particle_vec4(i: u32, k: u32) -> vec4<f32> {
    return particles[particle_base() + 1u + i * particle_params.stride + k];
}

// Custom channel `c` of particle `i`.
fn particle_custom(i: u32, c: u32) -> vec4<f32> {
    return particle_vec4(i, 4u + c);
}

// The particle's random seed (simple_effects' `Particle::seed`).
fn particle_seed(i: u32) -> u32 {
    return bitcast<u32>(particle_vec4(i, 3u).w);
}

// simple_effects::rng::hash_u32.
fn particle_hash(x: u32) -> u32 {
    let state = x * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

// A hash of `x` in [0, 1).
fn particle_hash01(x: u32) -> f32 {
    return f32(particle_hash(x) >> 8u) * (1.0 / 16777216.0);
}

// The fragment's colour as the emitter's blend mode wants it: additive (rgb·a, 0),
// premultiplied (rgb·a, a), alpha blend (rgb, a).
fn particle_output(rgb: vec3<f32>, a: f32) -> vec4<f32> {
    if particle_params.blend == 0u {
        return vec4(rgb * a, 0.0);
    }
    if particle_params.blend == 1u {
        return vec4(rgb * a, a);
    }
    return vec4(rgb, a);
}

// SFX-179: the fragment's place in the camera's full-size image (from its world position), so a
// draw rendered at a lower resolution reads the scene's depth and lights at the right pixel; the
// same pixel as `in.position` at full size.
fn particle_frag(in: ParticleVertexOutput) -> vec4<f32> {
    let clip = view.clip_from_world * vec4(in.world_position, 1.0);
    let uv = clip.xy / clip.w * vec2(0.5, -0.5) + vec2(0.5);
    return vec4(view.viewport.xy + uv * view.viewport.zw, in.position.z, in.position.w);
}

// Soft particles (SFX-124): simple_effects::soft_fade of how far the scene lies behind the
// fragment, from the view's depth prepass; 1 without one (or with `soft` 0).
fn particle_soft(frag: vec4<f32>) -> f32 {
    var k = 1.0;
    @if(DEPTH_PREPASS) {
        if particle_params.soft > 0.0 {
            let scene = bevy_pbr::render::view_transformations::depth_ndc_to_view_z(bevy_pbr::prepass::utils::prepass_depth(frag, 0u));
            let here = bevy_pbr::render::view_transformations::depth_ndc_to_view_z(frag.z);
            k = clamp((here - scene) / particle_params.soft, 0.0, 1.0);
        }
    }
    return k;
}

// SFX-322: how far the scene lies behind the fragment (view depth, world units) from the view's
// depth prepass, as simple_effects::shade::ShadeInput::gap; 1e38 (none) without one.
fn particle_gap(frag: vec4<f32>) -> f32 {
    var g = 1e38;
    @if(DEPTH_PREPASS) {
        let scene = bevy_pbr::render::view_transformations::depth_ndc_to_view_z(bevy_pbr::prepass::utils::prepass_depth(frag, 0u));
        let here = bevy_pbr::render::view_transformations::depth_ndc_to_view_z(frag.z);
        g = here - scene;
    }
    return g;
}

// Bevy's PBR lighting (apply_pbr_lighting) of a white, fully rough, non-metallic surface
// without reflectance at the fragment with normal `n`, seen along `n`; `indirect` 0 leaves out the ambient and
// environment light (Bevy's diffuse occlusion), 1 takes them in.
fn particle_light_along(frag: vec4<f32>, world: vec3<f32>, n: vec3<f32>, indirect: f32) -> vec3<f32> {
    var pbr = bevy_pbr::render::pbr_types::pbr_input_new();
    pbr.material.base_color = vec4(1.0);
    pbr.material.perceptual_roughness = 1.0;
    pbr.material.metallic = 0.0;
    pbr.material.reflectance = vec3(0.0);
    pbr.diffuse_occlusion = vec3(indirect);
    pbr.frag_coord = frag;
    pbr.world_position = vec4(world, 1.0);
    // Seen along its normal: Bevy's diffuse (Burley) then does not depend on where the camera
    // is, so a side facing away from it is lit as one facing it.
    pbr.V = n;
    pbr.is_orthographic = view.clip_from_view[3].w == 1.0;
    pbr.flags = 0u;
    pbr.N = n;
    pbr.world_normal = n;
    return bevy_pbr::render::pbr_functions::apply_pbr_lighting(pbr).rgb;
}

// The world axes of particle `i`'s quad at a fragment: its right and up (the camera's, or an
// axis facing's plane's, turned by the particle's rotation, as the vertex shader turns them) and
// toward the camera (an axis facing: the plane's normal on the camera's side).
fn particle_axes(i: u32, world: vec3<f32>) -> mat3x3<f32> {
    let r = particle_vec4(i, 3u).x;
    var right = view.world_from_view[0].xyz;
    var up = view.world_from_view[1].xyz;
    var toward = normalize(view.world_position - world);
    if particle_params.facing == 3u {
        // SFX-142: the plane's axes, its normal on the camera's side.
        let basis = particle_axis_basis(particle_plane_of(i));
        right = basis[0];
        up = basis[1];
        let n = cross(right, up);
        toward = n * select(-1.0, 1.0, dot(n, toward) >= 0.0);
    } else if particle_params.facing == 4u {
        // SFX-145: the perp quad's axes, its normal (the velocity) on the camera's side.
        let basis = particle_perp_basis(i);
        right = basis[0];
        up = basis[1];
        let n = cross(right, up);
        toward = n * select(-1.0, 1.0, dot(n, toward) >= 0.0);
    }
    let c = cos(r);
    let s = sin(r);
    return mat3x3(right * c + up * s, up * c - right * s, toward);
}

// simple_effects::lit_normals: the front and back normals at `uv`, in the quad's frame.
fn particle_lit_normal(uv: vec2<f32>, side: f32) -> vec3<f32> {
    let k = clamp(particle_params.rounded, 0.0, 1.0);
    var xy = uv * 2.0 - 1.0;
    let r2 = dot(xy, xy);
    if r2 > 1.0 {
        xy = xy / sqrt(r2);
    }
    let z = sqrt(max(1.0 - dot(xy, xy), 0.0));
    return normalize(vec3(xy * k, side + (side * z - side) * k));
}

// The light a lit particle's fragment receives (SFX-130, SFX-131): particle_light_along with
// simple_effects::lit_normals' front and back normals (toward the camera and away from it
// when flat), averaged (a thin sheet lit from either side), environment light included.
// SFX-211: a self-shadowed particle receives `full − (1 − T)·direct`, its lights' direct part
// times its transmittance T, the ambient and environment light unchanged.
fn particle_light(in: ParticleVertexOutput) -> vec3<f32> {
    let axes = particle_axes(in.index, in.world_position);
    let frag = particle_frag(in);
    let nf = normalize(axes * particle_lit_normal(in.uv, 1.0));
    let nb = normalize(axes * particle_lit_normal(in.uv, -1.0));
    let full = 0.5 * (particle_light_along(frag, in.world_position, nf, 1.0) + particle_light_along(frag, in.world_position, nb, 1.0));
    if particle_params.self_shadow == 0u || in.shadow >= 1.0 {
        return full;
    }
    let direct = 0.5 * (particle_light_along(frag, in.world_position, nf, 0.0) + particle_light_along(frag, in.world_position, nb, 0.0));
    return full - (1.0 - clamp(in.shadow, 0.0, 1.0)) * direct;
}

// SFX-211: slot `i`'s transmittance toward its self-shadow's light; 1 when not shadowed.
fn particle_shadow(i: u32) -> f32 {
    if particle_params.self_shadow == 0u {
        return 1.0;
    }
    return particle_shadows[i];
}

// A fragment's output lit (SFX-130): its colour times simple_effects::lit_factor of the light it
// receives; as it is when unlit.
fn particle_lit(out: vec4<f32>, in: ParticleVertexOutput) -> vec4<f32> {
    if particle_params.lit <= 0.0 {
        return out;
    }
    let k = clamp(particle_params.lit, 0.0, 1.0);
    let light = particle_light(in);
    return vec4(out.rgb * (vec3(1.0) + (light - vec3(1.0)) * k), out.a);
}

// A fragment's output `out` faded by `k` as its blend mode wants it: all of it when added or
// premultiplied, only the alpha when alpha blended.
fn particle_faded(out: vec4<f32>, k: f32) -> vec4<f32> {
    if particle_params.blend == 2u {
        return vec4(out.rgb, out.a * k);
    }
    return out * k;
}

// A colour's brightest channel (its peak, HSV's value): the looks whiten toward it.
fn particle_peak(c: vec3<f32>) -> f32 {
    return max(c.r, max(c.g, c.b));
}

// The soft glow's falloff at a quad's `uv`: 1 at the centre, 0 at its inscribed circle (a
// smoothstep, squared).
fn particle_soft_glow(uv: vec2<f32>) -> f32 {
    let d = length(uv * 2.0 - 1.0);
    let falloff = 1.0 - smoothstep(0.0, 1.0, d);
    return falloff * falloff;
}

// Facing 2 (SFX-123): particle i's segment to i + 1, simple_effects::ribbon::corner. Each end
// takes its particle's colour and age; the uv runs across the band only (y at 0.5), so a
// round look draws a band's profile.
fn ribbon_vertex(in: Vertex, i: u32) -> ParticleVertexOutput {
    var out: ParticleVertexOutput;
    out.index = i;
    out.uv = vec2(in.corner.x + 0.5, 0.5);
    let n = particle_count();
    if !ribbon_linked(i, n) {
        out.position = vec4(0.0, 0.0, 0.0, 1.0);
        out.color = vec4(0.0);
        return out;
    }
    var e = i;
    if in.corner.y > 0.0 {
        e = i + 1u;
    }
    // SFX-185: simple_effects::ribbon::uv_v of the joint's place along its band (its last vec4).
    let place = particle_vec4(e, particle_params.stride - 1u);
    if particle_params.ribbon_uv == 2u && particle_params.ribbon_tile > 0.0 {
        out.uv.y = place.y / particle_params.ribbon_tile;
    } else if particle_params.ribbon_uv != 0u {
        out.uv.y = place.x;
    }
    let pe = particle_vec4(e, 0u).xyz;
    var prev = pe;
    if e > 0u && ribbon_linked(e - 1u, n) {
        prev = particle_vec4(e - 1u, 0u).xyz;
    }
    var next = pe;
    if ribbon_linked(e, n) {
        next = particle_vec4(e + 1u, 0u).xyz;
    }
    let d = next - prev;
    var along = vec3(0.0);
    if dot(d, d) > 0.0 {
        along = normalize(d);
    }
    let to_eye = view.world_position - pe;
    var side = cross(along, to_eye);
    if dot(side, side) > 0.0 {
        side = normalize(side);
    }
    let size = particle_size(particle_vec4(e, 1u).w, pe);
    let world = pe + side * size * in.corner.x;
    out.world_position = world;
    out.position = view.clip_from_world * vec4(world, 1.0);
    out.color = particle_vec4(e, 2u);
    // SFX-152: each end faded by its own depth and size.
    out.color.a = out.color.a * particle_near_fade(pe, size);
    out.age_norm = particle_vec4(e, 0u).w;
    return out;
}

@vertex
fn vertex(in: Vertex) -> ParticleVertexOutput {
    var out: ParticleVertexOutput;
    let i = u32(in.corner.z + 0.5);
    out.index = i;
    out.uv = in.corner.xy + vec2(0.5);
    out.shadow = 1.0;
    if i >= particle_count() {
        // A dead slot: every corner at one point, a quad of no area.
        out.position = vec4(0.0, 0.0, 0.0, 1.0);
        out.color = vec4(0.0);
        return out;
    }
    if particle_params.facing == 2u {
        var ribbon = ribbon_vertex(in, i);
        ribbon.shadow = particle_shadow(i);
        return ribbon;
    }
    let v0 = particle_vec4(i, 0u);
    let v1 = particle_vec4(i, 1u);
    let v3 = particle_vec4(i, 3u);
    let center = v0.xyz;
    let size = particle_size(v1.w, center);
    // SFX-152: a particle faded out near the camera draws nothing at all.
    let near = particle_near_fade(center, size);
    if near <= 0.0 {
        out.position = vec4(0.0, 0.0, 0.0, 1.0);
        out.color = vec4(0.0);
        return out;
    }
    var right = view.world_from_view[0].xyz;
    var up = view.world_from_view[1].xyz;
    var fade = 1.0;
    if particle_params.facing == 3u {
        let basis = particle_axis_basis(particle_plane_of(i));
        right = basis[0];
        up = basis[1];
    } else if particle_params.facing == 4u {
        let basis = particle_perp_basis(i);
        right = basis[0];
        up = basis[1];
        fade = particle_viewing_fade(cross(right, up), view.world_position - center, particle_params.stretch);
    }
    let c = cos(v3.x);
    let s = sin(v3.x);
    var axis_x = (right * c + up * s) * size;
    var axis_y = (up * c - right * s) * size;
    var middle = center;
    if particle_params.facing == 1u {
        // simple_effects::velocity_quad (SFX-156..SFX-158).
        let mode = particle_params.velocity_mode;
        if (mode & 4u) != 0u {
            let c = abs(dot(particle_unit_or_up(v1.xyz), particle_unit_or_up(center - view.world_position)));
            if c > particle_params.end_cull {
                out.position = vec4(0.0, 0.0, 0.0, 1.0);
                out.color = vec4(0.0);
                return out;
            }
            if c > particle_params.end_fade {
                let k = (particle_params.end_cull - c) * particle_params.end_scale;
                fade = fade * k * k;
            }
        }
        var len = size * (1.0 + particle_params.stretch * length(v1.xyz));
        if (mode & 8u) != 0u {
            var x = 1.0;
            if particle_params.length_vec4 != 0u {
                x = particle_vec4(i, particle_params.length_vec4).x;
            }
            len = size * particle_params.length_ratio * x;
        }
        var dir = vec3(0.0);
        var side = vec3(0.0);
        var quad = false;
        if (mode & 1u) != 0u {
            dir = particle_unit_or_up(v1.xyz);
            let cr = cross(dir, view.world_position - center);
            let l = length(cr);
            if !(l > 1e-6) {
                out.position = vec4(0.0, 0.0, 0.0, 1.0);
                out.color = vec4(0.0);
                return out;
            }
            side = cr / l;
            quad = true;
            if (mode & 8u) != 0u {
                len += particle_params.stretch * length(v1.xyz);
            }
        } else {
            let to_camera = normalize(view.world_position - center);
            let v = v1.xyz - to_camera * dot(v1.xyz, to_camera);
            let speed = length(v);
            if speed > 1e-5 {
                dir = v / speed;
                side = normalize(cross(dir, to_camera));
                quad = true;
                if (mode & 8u) != 0u {
                    len += particle_params.stretch * speed;
                }
            }
        }
        if quad {
            axis_y = dir * len;
            axis_x = side * size;
            if (mode & 2u) != 0u {
                middle = center + axis_y * 0.5;
            } else if (mode & 16u) != 0u {
                middle = center + (dir * size - axis_y) * 0.5;
            }
        }
    }
    let world = middle + axis_x * in.corner.x + axis_y * in.corner.y;
    out.world_position = world;
    out.position = view.clip_from_world * vec4(world, 1.0);
    out.color = particle_vec4(i, 2u);
    out.color.a = out.color.a * fade * near;
    out.age_norm = v0.w;
    out.shadow = particle_shadow(i);
    return out;
}

// simple_effects::ribbon::linked_cut: particle j is joined to j + 1.
fn ribbon_linked(j: u32, n: u32) -> bool {
    if j + 1u >= n {
        return false;
    }
    // SFX-225: a cut after joint j (the third number of its place along the band) ends the
    // band there: a jittered beam's branches are bands of their own in one draw.
    if particle_vec4(j, particle_params.stride - 1u).z > 0.5 {
        return false;
    }
    let max_link = particle_params.stretch;
    return max_link <= 0.0 || distance(particle_vec4(j, 0u).xyz, particle_vec4(j + 1u, 0u).xyz) <= max_link;
}

// The default look: a soft round sprite in the particle's colour; SFX-153: a fragment that adds
// nothing is discarded.
@fragment
fn fragment(in: ParticleVertexOutput) -> @location(0) vec4<f32> {
    let out = particle_output(in.color.rgb, in.color.a * particle_soft_glow(in.uv));
    let faded = particle_faded(particle_lit(out, in), particle_soft(particle_frag(in)));
    if !particle_adds(faded) {
        discard;
    }
    return faded;
}

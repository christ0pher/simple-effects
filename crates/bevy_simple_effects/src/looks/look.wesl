// bevy_simple_effects' built-in looks (spec docs/spec.md SFX-075, SFX-079):
// one fragment shader for every look but the soft glow (which is the particle material alone).
// The look's id, the custom channel it reads and its numbers come from the emitter's
// definition (`Appearance::look` and `Appearance::params`) through `LookParams`, binding 0 of
// the extension. Module `bevy_simple_effects::looks::look`.

import bevy_simple_effects::particle::{ParticleVertexOutput, particle_adds, particle_custom, particle_faded, particle_frag, particle_lit, particle_soft};
import bevy_simple_effects::looks::streak::streak;
import bevy_simple_effects::looks::star::star;
import bevy_simple_effects::looks::beam::beam;
import bevy_simple_effects::looks::flame::flame;
import bevy_simple_effects::looks::twinkle::twinkle;
import bevy_simple_effects::looks::glow::glow;
import bevy_simple_effects::looks::spikes::spikes;
import bevy_simple_effects::looks::wisp::wisp;
import bevy_simple_effects::looks::sprite::sprite;
import bevy_simple_effects::looks::six_way::six_way;
import bevy_simple_effects::looks::shape::shape;

struct LookParams {
    // The look: 1 streak, 2 star, 3 beam, 4 flame, 5 twinkle, 6 glow, 7 spikes, 8 wisp, 9 sprite, 10 six_way, 12 shape (simple_effects::look::LOOKS' order; 11 distortion has its own material).
    look: u32,
    // The custom channel the look reads (its index in the emitter's channels); none: 0xffffffff.
    channel: u32,
    // The look's numbers in its catalogue's order (simple_effects::look): a.x, a.y, a.z, a.w,
    // b.x, ….
    a: vec4<f32>,
    b: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> look: LookParams;

// The look's channel of particle `i`, zero when the emitter has none.
fn look_channel(i: u32) -> vec4<f32> {
    if look.channel == 0xffffffffu {
        return vec4(0.0);
    }
    return particle_custom(i, look.channel);
}

// SFX-130, SFX-124: every look lit by the scene, then faded where it meets it; SFX-153: a
// fragment that adds nothing is discarded.
@fragment
fn fragment(in: ParticleVertexOutput) -> @location(0) vec4<f32> {
    let lit = particle_lit(look_color(in), in);
    let out = particle_faded(lit, particle_soft(particle_frag(in)));
    if !particle_adds(out) {
        discard;
    }
    return out;
}

fn look_color(in: ParticleVertexOutput) -> vec4<f32> {
    let ch = look_channel(in.index);
    switch look.look {
        case 1u: {
            return streak(in, look.a, look.b);
        }
        case 2u: {
            return star(in, look.a);
        }
        case 3u: {
            return beam(in, look.a, ch);
        }
        case 4u: {
            return flame(in, look.a, ch);
        }
        case 5u: {
            return twinkle(in, look.a, look.b);
        }
        case 6u: {
            return glow(in, look.a, look.b);
        }
        case 7u: {
            return spikes(in, look.a, look.b);
        }
        case 8u: {
            return wisp(in, look.a, look.b);
        }
        case 9u: {
            return sprite(in, look.a, look.b);
        }
        // SFX-269: the shape look (11, distortion, has its own material).
        case 12u: {
            return shape(in, look.a, look.b, ch);
        }
        // The look ids are 1..=10 and 12 (the soft glow is the particle material alone); WGSL
        // wants a default, six_way's.
        case 10u, default: {
            return six_way(in, look.a, look.b);
        }
    }
}

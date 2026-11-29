//! The SE1c definition of the preset, frozen (spec SFX-082): the `.rs` file it was before its
//! `*.effect.ron` file, kept so the file is checked against it.
//!
//! `laser_beam`: laser bolts fired again and again (a test preset, SE1b; spec
//! `simple_effects.md` SFX-060).
//!
//! - kind: original
//! - inspired by: Freelancer's laser munition effects (a long, thin additive streak with a
//!   white-hot head, a coloured glow and a tail fading behind it, growing out of the muzzle,
//!   with a flash at the gun); no retail data copied: every number here is tuned by eye.
//!
//! `EffectInputs::intensity` is the trigger: `0` holds fire, `1` fires at the full rate of the
//! `bolt` and `flare` rate curves (6 shots/s). Each shot is one `bolt` particle flying along the
//! emitter's `-Z`, drawn as a quad stretched along its velocity (`Facing::Velocity`: its length
//! is `size × (1 + stretch × speed)`, its width `size`), whose fragment shader
//! (`laser_beam.wesl`) draws a narrow HDR core that whitens toward the head, a soft coloured
//! glow around it and a tail fading behind; the `beam` channel grows the tail out of the muzzle
//! over the first tenth of a bolt's life and fades it at the end. A `flare` at the muzzle per
//! shot, and a light that travels with each bolt (a per-particle light layer, SFX-043).
//!
//! The editor's parameters: colour `bolt.color` (and `flare.color`), width `bolt.size`, length
//! `bolt.appearance.stretch`, speed `bolt.speed`, fire rate the intensity (the top rate: the
//! `rate` curves' last keys of `bolt` and `flare`, kept equal). The editor's motion option
//! moves the gun; bolts inherit its velocity.
//!
//! What SE3 (ribbons) would improve: a bolt is one camera-facing quad, so seen nearly along its
//! flight it shrinks to its width; a ribbon or crossed quads (retail draws two crossed planes)
//! would keep its body from every angle.

use bevy_simple_effects::simple_effects::glam::{Vec3, Vec4};
use bevy_simple_effects::simple_effects::{
    Control, ControlTarget, Curve, EffectDef, EmitterDef, Facing, Input, Interp, LightDef,
    LightSpread, Prop, Shape,
};

/// The effect's name in the registry.
pub const NAME: &str = "laser_beam";
/// The bolt's material.
pub const MATERIAL: &str = "laser_beam";
/// The custom channel the bolt declares: `beam.x` brightness, `beam.y` the grown share of the
/// tail.
pub const CUSTOM: [&str; 1] = ["beam"];
/// Shots per second at full intensity.
pub const FIRE_RATE: f32 = 6.0;

/// The fire rate: `0` shots/s at intensity 0 to [`FIRE_RATE`] at 1.
fn trigger() -> Prop<f32> {
    Prop::curve(
        Input::Intensity,
        Curve::linear(&[(0.0, 0.0), (1.0, FIRE_RATE)]),
    )
}

/// The effect's definition.
pub fn def() -> EffectDef {
    let bolt = EmitterDef::new("bolt")
        .shape(Shape::cone(0.0, 0.0))
        .capacity(16)
        .rate(trigger())
        .lifetime(0.6, 0.0)
        .speed(70.0, 0.0)
        .inherit_velocity(1.0)
        .size(0.45)
        .color(Vec4::new(0.5, 1.6, 6.0, 1.0))
        .custom(
            CUSTOM[0],
            Prop::curve(
                Input::ParticleAgeNorm,
                Curve::new(vec![
                    bevy_simple_effects::simple_effects::Key::with(
                        0.0,
                        Vec4::new(1.0, 0.12, 0.0, 0.0),
                        Interp::EaseOut,
                    ),
                    bevy_simple_effects::simple_effects::Key::with(
                        0.12,
                        Vec4::new(1.0, 1.0, 0.0, 0.0),
                        Interp::Linear,
                    ),
                    bevy_simple_effects::simple_effects::Key::with(
                        0.85,
                        Vec4::new(1.0, 1.0, 0.0, 0.0),
                        Interp::Smooth,
                    ),
                    bevy_simple_effects::simple_effects::Key::new(
                        1.0,
                        Vec4::new(0.0, 1.0, 0.0, 0.0),
                    ),
                ]),
            ),
        )
        .describe_channel(
            CUSTOM[0],
            "beam.x is the bolt's brightness (1, fading to 0 over the last part of its life); \
             beam.y the share of the quad's length the tail has grown to (from the head back), \
             so a new bolt grows out of the muzzle. z, w unused. laser_beam.wesl reads both.",
        )
        .describe(
            "The bolts: one per shot (the rate is shots per second), flying straight along -Z. \
             Each is a quad stretched along its velocity: width = size, length = size × (1 + \
             stretch × speed). Its shader draws a narrow HDR core whitening toward the head, \
             a soft glow in the colour around it, and a tail fading behind (LaserParams).",
        )
        .appearance(MATERIAL, Facing::Velocity { stretch: 0.13 });
    let flare = EmitterDef::new("flare")
        .shape(Shape::Point)
        .capacity(8)
        .rate(trigger())
        .lifetime(0.06, 0.0)
        .speed(0.0, 0.0)
        .inherit_velocity(1.0)
        .size(Prop::curve(
            Input::ParticleAgeNorm,
            Curve::from_points(Interp::EaseOut, &[(0.0, 0.9), (1.0, 0.35)]),
        ))
        .color(Prop::curve(
            Input::ParticleAgeNorm,
            Curve::linear(&[
                (0.0, Vec4::new(2.5, 4.5, 9.0, 1.0)),
                (1.0, Vec4::new(0.3, 0.8, 3.0, 0.0)),
            ]),
        ))
        .describe(
            "A short flash at the muzzle per shot (the same rate as the bolts: keep the two \
             rate curves equal).",
        )
        .appearance("default", Facing::Camera);
    // A light on each bolt in flight (at most four), as bright as the bolt.
    let travelling = LightDef {
        offset: Vec3::ZERO,
        color: Prop::Const(Vec3::ONE),
        intensity: Prop::Const(140_000.0),
        range: Prop::Const(6.0),
        count: 4,
        spread: LightSpread::PerParticle {
            emitter: 0,
            every: 1,
            radius_scale: 0.2,
        },
        radius: Prop::Const(0.05),
        smoothing: 0.0,
    };
    EffectDef::new(NAME)
        .describe(
            "Laser bolts: intensity is the trigger (0 holds fire, 1 fires 6 shots/s). Each \
             bolt is a long, thin additive streak along -Z with a white-hot head, a soft \
             coloured glow and a tail fading behind, growing out of the muzzle; a flash at \
             the gun per shot; a light travels with each bolt. Test preset: an original \
             effect inspired by Freelancer's laser munition effects; no retail data copied.",
        )
        .emitter(bolt)
        .emitter(flare)
        .light(travelling)
        // The simple controls (SFX-066): colour, bolt length and width, fire rate.
        .control(
            Control::color("color", "Laser colour", Vec3::new(0.3, 0.6, 1.0))
                .describe(
                    "Recolours the bolts, the muzzle flash and the travelling lights (which \
                     follow the bolts), keeping each colour's peak and alpha. It sets the bolt's \
                     and flare's colour modifiers (bolt.quick.color, flare.quick.color); the \
                     Whole effect colour applies over it. At the default (the laser's own blue) \
                     the laser keeps its colours.",
                )
                .target(ControlTarget::set("bolt.quick.color"))
                .target(ControlTarget::set("flare.quick.color")),
        )
        .control(
            Control::slider("length", "Bolt length", (0.25, 4.0), 1.0)
                .describe(
                    "How long each bolt is drawn: multiplies the bolt's velocity stretch \
                     (bolt.facing.stretch), so the streak grows without changing its speed.",
                )
                .unit("×")
                .target(ControlTarget::multiply("bolt.facing.stretch")),
        )
        .control(
            Control::slider("width", "Bolt width", (0.25, 4.0), 1.0)
                .describe(
                    "How thick each bolt is: multiplies the bolt's size (its quad's width; the \
                     length grows with it, as length = size × (1 + stretch × speed)).",
                )
                .unit("×")
                .target(ControlTarget::multiply("bolt.quick.size")),
        )
        .control(
            Control::slider("fire_rate", "Fire rate", (1.0, 20.0), FIRE_RATE)
                .describe(
                    "Shots per second at full trigger: the bolts' and the muzzle flashes' \
                     density, so both stay one per shot.",
                )
                .unit("shots/s")
                .target(ControlTarget::multiply("bolt.quick.density").scaled(1.0 / FIRE_RATE, 0.0))
                .target(
                    ControlTarget::multiply("flare.quick.density").scaled(1.0 / FIRE_RATE, 0.0),
                ),
        )
}

//! The SE1c definition of the preset, frozen (spec SFX-082): the `.rs` file it was before its
//! `*.effect.ron` file, kept so the file is checked against it.
//!
//! `dust_motes`: dust drifting in the air (a test preset, SE1b; spec `simple_effects.md`
//! SFX-061).
//!
//! - kind: original
//! - inspired by: dust caught in a light beam; no data or numbers copied from anywhere.
//!
//! Soft, faint particles fill a ball around the emitter (a burst fills it at once, a slow rate
//! keeps it full), drift slowly in random directions with a little lift, fade in and out over a
//! long life, and are alpha-blended (they can darken as well as lighten). Drawn with the default
//! material in `Blend::Alpha`. Alpha-blended particles want back-to-front sorting, which SE5
//! adds; until then overlapping motes may blend in the wrong order (faint at this density).

use bevy_simple_effects::simple_effects::glam::{Vec3, Vec4};
use bevy_simple_effects::simple_effects::{
    Blend, Burst, Control, ControlTarget, Curve, EffectDef, EmitterDef, Facing, Field, Input,
    Interp, Prop, Shape,
};

/// The effect's name in the registry.
pub const NAME: &str = "dust_motes";

/// The effect's definition.
pub fn def() -> EffectDef {
    let motes = EmitterDef::new("motes")
        .shape(Shape::sphere(2.5, false))
        .capacity(512)
        .burst(Burst {
            time: 0.0,
            count: 160,
            repeat: None,
            ..Default::default()
        })
        .rate(Prop::curve(
            Input::Intensity,
            Curve::linear(&[(0.0, 8.0), (1.0, 30.0)]),
        ))
        .lifetime(7.0, 0.4)
        .speed(0.06, 0.8)
        .field(Field::Gravity(Vec3::new(0.0, 0.015, 0.0)))
        .field(Field::LinearDrag(0.05))
        .rotation(0.0, std::f32::consts::TAU)
        .spin(-0.3, 0.3)
        .size(Prop::curve(
            Input::ParticleAgeNorm,
            Curve::hermite(&[(0.0, 0.05), (0.5, 0.085), (1.0, 0.06)]),
        ))
        .color(Prop::curve(
            Input::ParticleAgeNorm,
            Curve::from_points(
                Interp::Smooth,
                &[
                    (0.0, Vec4::new(0.95, 0.9, 0.8, 0.0)),
                    (0.2, Vec4::new(0.95, 0.9, 0.8, 0.55)),
                    (0.8, Vec4::new(0.9, 0.85, 0.75, 0.55)),
                    (1.0, Vec4::new(0.9, 0.85, 0.75, 0.0)),
                ],
            ),
        ))
        .describe(
            "The motes: a ball of radius 2.5 filled by a first burst and kept full by a slow \
             rate (more with the intensity), drifting at a few centimetres a second with a \
             little lift, fading in and out over about 7 s; alpha-blended. Each mote is a \
             physics body of its own (with the avian feature and Avian's physics in the app): \
             something moving through knocks the motes away one by one, and they bounce off the \
             floor and each other.",
        )
        .appearance("default", Facing::Camera)
        .blend(Blend::Alpha)
        // SE4d-c (the user, 2026-11-24: "yes turn them on"): each mote a physics body.
        .bodies(bevy_simple_effects::simple_effects::ParticleBodies::default());
    EffectDef::new(NAME)
        .describe(
            "Dust drifting in the air: faint soft motes in a ball around the effect, slowly \
             wandering and fading in and out, alpha-blended. Intensity 0..1 thickens it. It \
             starts full, with motes of every age (a prewarm of 10 s). With Avian's physics \
             each mote is a body of its own that a passing object knocks away. \
             Test preset: an original effect, no external data.",
        )
        .emitter(motes)
        // SE21: the air is already full of motes of every age when the effect starts (10 s:
        // past the longest life, so the first burst's motes have gone and the rate's remain).
        .prewarm(10.0)
        // The simple controls (SFX-066): how thick the dust is and how fast it drifts.
        .control(
            Control::slider("density", "Density", (0.0, 4.0), 1.0)
                .describe(
                    "How many motes: multiplies the first fill and the rate that keeps the ball \
                     full (motes.quick.density).",
                )
                .unit("×")
                .target(ControlTarget::multiply("motes.quick.density")),
        )
        .control(
            Control::slider("drift", "Drift", (0.0, 5.0), 1.0)
                .describe(
                    "How fast the motes wander: multiplies their start speed and their slow \
                     lift (the gravity field's upward pull).",
                )
                .unit("×")
                .target(ControlTarget::multiply("motes.quick.length"))
                .target(ControlTarget::multiply("motes.fields[0].y")),
        )
}

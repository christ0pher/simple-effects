//! The SE1c definition of the preset, frozen (spec SFX-082): the `.rs` file it was before its
//! `*.effect.ron` file, kept so the file is checked against it.
//!
//! `sparks`: hot metal sparks (a test preset, SE1b; spec `simple_effects.md` SFX-058).
//!
//! - kind: original
//! - inspired by: grinder and weld sparks, the usual particle-system showcase; no data or
//!   numbers copied from anywhere.
//!
//! A burst of sparks every 1.5 s plus a continuous spray (`EffectInputs::intensity` scales the
//! spray's rate, `0` bursts only), thrown out of a cone along the emitter's `-Z`, falling under
//! gravity and slowed by drag. Each spark is a velocity-stretched streak, white-hot at birth,
//! then orange, then dull red as it cools, in HDR colours that feed bloom. A few of the sparks
//! carry a small warm light (a per-particle light layer, SFX-043). Drawn with the default
//! additive material.

use bevy_simple_effects::simple_effects::glam::{Vec3, Vec4};
use bevy_simple_effects::simple_effects::{
    Burst, Control, ControlTarget, Curve, EffectDef, EmitterDef, Facing, Field, Input, Interp,
    LightDef, LightSpread, Prop, Shape,
};

/// The effect's name in the registry.
pub const NAME: &str = "sparks";

/// The effect's definition.
pub fn def() -> EffectDef {
    let cooling = Curve::from_points(
        Interp::Smooth,
        &[
            (0.0, Vec4::new(9.0, 8.0, 6.0, 1.0)),
            (0.25, Vec4::new(7.0, 2.6, 0.6, 1.0)),
            (0.65, Vec4::new(2.6, 0.45, 0.06, 0.85)),
            (1.0, Vec4::new(0.5, 0.04, 0.0, 0.0)),
        ],
    );
    let sparks = EmitterDef::new("sparks")
        .shape(Shape::cone(0.55, 0.04))
        .capacity(1024)
        .burst(Burst {
            time: 0.0,
            count: 90,
            repeat: Some(1.5),
            ..Default::default()
        })
        .rate(Prop::curve(
            Input::Intensity,
            Curve::linear(&[(0.0, 0.0), (1.0, 70.0)]),
        ))
        .lifetime(1.1, 0.45)
        .speed(6.5, 0.45)
        .inherit_velocity(0.6)
        .field(Field::Gravity(Vec3::new(0.0, -9.81, 0.0)))
        .field(Field::LinearDrag(0.9))
        .size(Prop::curve(
            Input::ParticleAgeNorm,
            Curve::linear(&[(0.0, 0.03), (1.0, 0.015)]),
        ))
        .color(Prop::curve(Input::ParticleAgeNorm, cooling))
        .describe(
            "The sparks: a burst every 1.5 s and a spray scaled by the intensity, out of a cone \
             along -Z, falling and slowing. Velocity-stretched streaks (stretch: the streak's \
             length per unit of speed) cooling from white through orange to red.",
        )
        .appearance("default", Facing::Velocity { stretch: 1.2 });
    // A small warm light on about one spark in six, at most five, fading as the spark cools.
    let glints = LightDef {
        offset: Vec3::ZERO,
        color: Prop::Const(Vec3::new(1.0, 0.55, 0.2)),
        intensity: Prop::curve(
            Input::ParticleAgeNorm,
            Curve::linear(&[(0.0, 9_000.0), (0.6, 2_500.0), (1.0, 0.0)]),
        ),
        range: Prop::Const(3.0),
        count: 5,
        spread: LightSpread::PerParticle {
            emitter: 0,
            every: 6,
            radius_scale: 0.0,
        },
        radius: Prop::Const(0.02),
        smoothing: 0.0,
    };
    EffectDef::new(NAME)
        .describe(
            "Hot metal sparks: a burst every 1.5 s plus a continuous spray along -Z (intensity \
             0..1 scales the spray, 0 bursts only), falling under gravity with drag, \
             white-hot to orange to red over their life in HDR (bloom). Five small warm \
             lights ride on a few sparks and light the floor around them. Test preset: an \
             original effect, no external data.",
        )
        .emitter(sparks)
        .light(glints)
        // The simple controls (SFX-066): how many sparks, how fast they cool.
        .control(
            Control::slider("amount", "Amount", (0.0, 4.0), 1.0)
                .describe(
                    "How many sparks: multiplies the spray's rate and the burst's count \
                     (sparks.quick.density; at most the capacity of 1024 live).",
                )
                .unit("×")
                .target(ControlTarget::multiply("sparks.quick.density")),
        )
        .control(
            Control::slider("cooling", "Cooling speed", (0.5, 3.0), 1.0)
                .describe(
                    "How fast a spark cools: its colour reaches orange and red this many times \
                     sooner in its life (the colour curve's middle keys and the glints' fade \
                     move earlier), 1 as authored.",
                )
                .unit("×")
                .target(ControlTarget::divide("sparks.color.keys[1].t"))
                .target(ControlTarget::divide("sparks.color.keys[2].t"))
                .target(ControlTarget::divide("lights[0].intensity.keys[1].t")),
        )
}

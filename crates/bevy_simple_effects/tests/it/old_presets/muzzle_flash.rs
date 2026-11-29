//! The SE1c definition of the preset, frozen (spec SFX-082): the `.rs` file it was before its
//! `*.effect.ron` file, kept so the file is checked against it.
//!
//! `muzzle_flash`: a gun's muzzle flash (a test preset, SE1b; spec `simple_effects.md`
//! SFX-059).
//!
//! - kind: original
//! - inspired by: muzzle flashes in space shooters (a star-shaped flare with a hot core and a
//!   few embers); no data or numbers copied from anywhere.
//!
//! Every 0.5 s (a repeating burst, so the editor shows it again and again; set the bursts'
//! repeat to none for one shot) one flare particle at the muzzle draws a star with a white-hot
//! core and a soft halo from signed distances in its fragment shader (`muzzle_flash.wesl`, with
//! the crate's `sdf.wesl`), growing and fading in a few hundredths of a second, each flash
//! turned at random. A handful of embers shoot out along `-Z`. The flare carries a bright light
//! that pulses with it (a per-particle light layer on the flare, its intensity falling over the
//! flare's life, SFX-043).

use bevy_simple_effects::simple_effects::glam::{Vec3, Vec4};
use bevy_simple_effects::simple_effects::{
    Burst, Control, ControlTarget, Curve, EffectDef, EmitterDef, Facing, Field, Input, Interp,
    LightDef, LightSpread, Prop, Shape,
};

/// The effect's name in the registry.
pub const NAME: &str = "muzzle_flash";
/// The flare's material.
pub const MATERIAL: &str = "muzzle_flash";

/// The effect's definition.
pub fn def() -> EffectDef {
    let flare = EmitterDef::new("flare")
        .shape(Shape::Point)
        .capacity(4)
        .burst(Burst {
            time: 0.0,
            count: 1,
            repeat: Some(0.5),
            ..Default::default()
        })
        .rate(0.0)
        .lifetime(0.07, 0.15)
        .speed(0.0, 0.0)
        .inherit_velocity(1.0)
        .rotation(0.0, std::f32::consts::TAU)
        .size(Prop::curve(
            Input::ParticleAgeNorm,
            Curve::from_points(Interp::EaseOut, &[(0.0, 0.5), (1.0, 1.25)]),
        ))
        .color(Prop::curve(
            Input::ParticleAgeNorm,
            Curve::from_points(
                Interp::EaseIn,
                &[
                    (0.0, Vec4::new(6.0, 4.6, 2.8, 1.0)),
                    (0.5, Vec4::new(4.0, 2.0, 0.7, 0.7)),
                    (1.0, Vec4::new(2.0, 0.6, 0.1, 0.0)),
                ],
            ),
        ))
        .describe(
            "The flare: one star-shaped particle per shot at the muzzle (a burst repeating \
             every 0.5 s), growing and fading within its life, turned at random. Its look \
             (points, sharpness, core, halo) is the material's FlashParams.",
        )
        .appearance(MATERIAL, Facing::Camera);
    let embers = EmitterDef::new("embers")
        .shape(Shape::cone(0.3, 0.02))
        .capacity(64)
        .burst(Burst {
            time: 0.0,
            count: 8,
            repeat: Some(0.5),
            ..Default::default()
        })
        .rate(0.0)
        .lifetime(0.16, 0.4)
        .speed(14.0, 0.35)
        .inherit_velocity(1.0)
        .field(Field::LinearDrag(4.0))
        .size(Prop::curve(
            Input::ParticleAgeNorm,
            Curve::linear(&[(0.0, 0.05), (1.0, 0.015)]),
        ))
        .color(Prop::curve(
            Input::ParticleAgeNorm,
            Curve::linear(&[
                (0.0, Vec4::new(8.0, 5.0, 2.0, 1.0)),
                (1.0, Vec4::new(2.0, 0.4, 0.05, 0.0)),
            ]),
        ))
        .describe(
            "A few hot embers per shot thrown forward along -Z, slowed by drag: short \
             velocity-stretched streaks.",
        )
        .appearance("default", Facing::Velocity { stretch: 0.03 });
    // The flash's light: on the flare, dying with it.
    let pulse = LightDef {
        offset: Vec3::ZERO,
        color: Prop::Const(Vec3::new(1.0, 0.72, 0.42)),
        intensity: Prop::curve(
            Input::ParticleAgeNorm,
            Curve::from_points(Interp::EaseOut, &[(0.0, 60_000.0), (1.0, 0.0)]),
        ),
        range: Prop::Const(7.0),
        count: 1,
        spread: LightSpread::PerParticle {
            emitter: 0,
            every: 1,
            radius_scale: 0.1,
        },
        radius: Prop::Const(0.05),
        smoothing: 0.0,
    };
    EffectDef::new(NAME)
        .describe(
            "A gun's muzzle flash every 0.5 s: a star-shaped flare with a white-hot core drawn \
             from signed distances (muzzle_flash.wesl), a few embers along -Z, and a bright \
             warm light that pulses with the flare. Point -Z out of the barrel. Test preset: \
             an original effect, no external data.",
        )
        .emitter(flare)
        .emitter(embers)
        .light(pulse)
        // The simple controls (SFX-066): the flash's size and colour.
        .control(
            Control::slider("size", "Flash size", (0.25, 4.0), 1.0)
                .describe("How big the flash is: multiplies the flare's and embers' size.")
                .unit("×")
                .target(ControlTarget::multiply("effect.quick.size")),
        )
        .control(
            Control::color("color", "Flash colour", Vec3::new(1.0, 0.72, 0.42))
                .describe(
                    "Recolours the flare, the embers and the light pulse (which follows the \
                     flare), keeping each colour's peak and alpha. It sets the flare's and \
                     embers' colour modifiers (flare.quick.color, embers.quick.color); the Whole \
                     effect colour applies over it. At the default (the flash's own warm \
                     orange) it keeps its colours.",
                )
                .target(ControlTarget::set("flare.quick.color"))
                .target(ControlTarget::set("embers.quick.color")),
        )
}

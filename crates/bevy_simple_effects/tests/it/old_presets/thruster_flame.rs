//! The SE1c definition of the preset, frozen (spec SFX-082): the `.rs` file it was before its
//! `*.effect.ron` file, kept so the file is checked against it.
//!
//! `thruster_flame` (spec `simple_effects.md` SFX-022): a ship's engine flame. A bright additive
//! core plume and softer glow particles stream back along the emitter's `-Z` (point the
//! emitter's forward out of the nozzle) and inherit the ship's velocity. `EffectInputs::intensity`
//! is the throttle, `0..=1`: rate, speed, lifetime (so length), size and brightness rise with it
//! through curves of curves (intensity outer, particle age inner). Colour: hot white-blue at the
//! nozzle, orange, then transparent at the tail. Drawn with its own fragment shader
//! (`thruster_flame.wesl`, a `MaterialExtension` over `ParticleBase`). Its light (SFX-027) is a
//! soft spot light at the nozzle along the plume (SFX-041) plus four diffuse lights that follow
//! the core's particles down the plume (SFX-042, SFX-047), brighter and bluer with the throttle. The definition explains itself, its emitters
//! and its `heat` channel (SFX-033).

use bevy_simple_effects::simple_effects::glam::{Vec3, Vec4};
use bevy_simple_effects::simple_effects::{
    BinWeight, Binning, Burst, Control, ControlTarget, Curve, EffectDef, EmitterDef, Facing, Input,
    LightDef, LightShape, LightSpread, Prop, Shape,
};

/// The effect's name in the registry.
pub const NAME: &str = "thruster_flame";
/// Its material's name (both emitters).
pub const MATERIAL: &str = "thruster_flame";
/// The custom channel both emitters declare: `heat.x` in `0..=1`.
pub const CUSTOM: [&str; 1] = ["heat"];

fn rgba(r: f32, g: f32, b: f32, a: f32) -> Vec4 {
    Vec4::new(r, g, b, a)
}

/// A property rising with the intensity from `low` to `high`.
fn by_intensity(low: f32, high: f32) -> Prop<f32> {
    Prop::curve(Input::Intensity, Curve::linear(&[(0.0, low), (1.0, high)]))
}

/// A colour rising with the intensity from `low` to `high`.
fn by_intensity_rgb(low: Vec3, high: Vec3) -> Prop<Vec3> {
    Prop::curve(Input::Intensity, Curve::linear(&[(0.0, low), (1.0, high)]))
}

/// A life curve per intensity: `(intensity, [(age_norm, value)])`.
fn life<T: bevy_simple_effects::simple_effects::Lerp>(
    per_intensity: &[(f32, &[(f32, T)])],
) -> Prop<T> {
    Prop::curve2(
        Input::Intensity,
        Input::ParticleAgeNorm,
        per_intensity
            .iter()
            .map(|(i, points)| (*i, Curve::linear(points)))
            .collect(),
    )
}

/// The effect's definition.
pub fn def() -> EffectDef {
    let heat = |start: f32| {
        Prop::curve(
            Input::ParticleAgeNorm,
            Curve::linear(&[(0.0, rgba(start, 0.0, 0.0, 0.0)), (1.0, Vec4::ZERO)]),
        )
    };
    let core = EmitterDef::new("core")
        .shape(Shape::cone(0.05, 0.16))
        .capacity(512)
        .rate(by_intensity(70.0, 900.0))
        .lifetime(by_intensity(0.07, 0.30), 0.25)
        .speed(by_intensity(6.0, 22.0), 0.1)
        .inherit_velocity(1.0)
        .size(life(&[
            (0.0, &[(0.0, 0.26), (1.0, 0.14)]),
            (1.0, &[(0.0, 0.48), (0.35, 0.46), (1.0, 0.22)]),
        ]))
        .color(life(&[
            (
                0.0,
                &[
                    (0.0, rgba(0.7, 0.9, 2.0, 0.7)),
                    (0.5, rgba(1.2, 0.5, 0.12, 0.35)),
                    (1.0, rgba(0.5, 0.1, 0.0, 0.0)),
                ],
            ),
            (
                1.0,
                &[
                    (0.0, rgba(3.2, 3.6, 5.5, 1.0)),
                    (0.25, rgba(1.8, 2.1, 4.5, 0.9)),
                    (0.6, rgba(3.2, 1.1, 0.22, 0.45)),
                    (1.0, rgba(1.0, 0.2, 0.0, 0.0)),
                ],
            ),
        ]))
        .custom(CUSTOM[0], heat(1.0))
        .describe_channel(
            CUSTOM[0],
            "heat.x (0..1, from 1 at birth to 0 at death; y, z, w unused) is how hot a particle \
             is. In thruster_flame.wesl it sharpens the particle's radial falloff \
             (FlameParams::core) and whitens its centre (FlameParams::white), so young core \
             particles read as the white-hot jet at the nozzle and old ones as soft orange.",
        )
        .describe(
            "The plume's hot core: many small, fast particles stretched along their velocity, \
             white-blue at the nozzle to orange and transparent at the tail. It carries most \
             of the flame's brightness and its length (speed × lifetime).",
        )
        .appearance(MATERIAL, Facing::Velocity { stretch: 0.03 });
    let glow = EmitterDef::new("glow")
        .shape(Shape::cone(0.18, 0.24))
        .capacity(256)
        .rate(by_intensity(20.0, 180.0))
        .lifetime(by_intensity(0.14, 0.5), 0.3)
        .speed(by_intensity(3.0, 13.0), 0.2)
        .inherit_velocity(1.0)
        .rotation(0.0, std::f32::consts::TAU)
        .spin(-1.5, 1.5)
        .size(life(&[
            (0.0, &[(0.0, 0.5), (1.0, 0.9)]),
            (1.0, &[(0.0, 0.9), (1.0, 1.9)]),
        ]))
        .color(life(&[
            (
                0.0,
                &[
                    (0.0, rgba(0.15, 0.22, 0.6, 0.25)),
                    (1.0, rgba(0.2, 0.05, 0.0, 0.0)),
                ],
            ),
            (
                1.0,
                &[
                    (0.0, rgba(0.55, 0.7, 1.8, 0.4)),
                    (0.5, rgba(1.0, 0.38, 0.08, 0.25)),
                    (1.0, rgba(0.3, 0.05, 0.0, 0.0)),
                ],
            ),
        ]))
        .custom(CUSTOM[0], heat(0.35))
        .describe_channel(
            CUSTOM[0],
            "heat.x starts at 0.35 and falls to 0: the glow stays soft, with only a faint \
             white centre while young (thruster_flame.wesl's falloff and whitening).",
        )
        .describe(
            "A soft halo around the core: fewer, larger, slower camera-facing particles that \
             spin, bluish at the nozzle turning orange. It gives the flame its body and most \
             of its bloom.",
        )
        .appearance(MATERIAL, Facing::Camera);
    // SFX-245 (SE18): the hot exhaust bends the picture behind the plume. Wobbling particles of
    // the `distortion` look carried down the plume, more and further with the throttle, fading
    // in and out; far below the look's default strength. One at the start and lives longer
    // than the gaps between births, so the emitter never runs empty and gets a first particle
    // again (a flash, SFX-101: a reflection probe would render its whole cube each time).
    let haze = EmitterDef::new("haze")
        .shape(Shape::cone(0.14, 0.2))
        .capacity(48)
        .rate(by_intensity(8.0, 24.0))
        .burst(Burst {
            time: 0.0,
            count: 1,
            ..Default::default()
        })
        .lifetime(by_intensity(0.35, 0.7), 0.2)
        .speed(by_intensity(3.0, 12.0), 0.2)
        .inherit_velocity(1.0)
        .rotation(0.0, std::f32::consts::TAU)
        .size(life(&[
            (0.0, &[(0.0, 0.5), (1.0, 1.1)]),
            (1.0, &[(0.0, 0.8), (1.0, 2.4)]),
        ]))
        .color(life(&[
            (
                0.0,
                &[
                    (0.0, rgba(1.0, 0.9, 0.8, 0.0)),
                    (0.3, rgba(1.0, 0.9, 0.8, 0.5)),
                    (1.0, rgba(1.0, 0.9, 0.8, 0.0)),
                ],
            ),
            (
                1.0,
                &[
                    (0.0, rgba(1.0, 0.9, 0.8, 0.0)),
                    (0.3, rgba(1.0, 0.9, 0.8, 1.0)),
                    (1.0, rgba(1.0, 0.9, 0.8, 0.0)),
                ],
            ),
        ]))
        .describe(
            "The heat haze: a few large, unseen particles carried down the plume that bend the \
             picture behind them (the distortion look: a drifting wobble, no colour of their \
             own). Their alpha is how strongly they bend, rising and falling over each \
             particle's life and with the throttle (their colour is not drawn); \
             haze.look.strength is the most they shift the picture, in their half sizes. The \
             control `haze` scales it, down to none.",
        )
        .appearance("distortion", Facing::Camera)
        .look_param("strength", 0.035)
        .look_param("radial", 0.0)
        .look_param("noise", 1.0)
        .look_param("scale", 2.5)
        .look_param("speed", 2.0);
    // The flame's light (SFX-041, SFX-042): a soft spot at the nozzle along the plume (the
    // glow's cone, widened), reaching as far as the particles do, and four diffuse lights that
    // follow the core's particles down the plume (equal-count groups, each at its group's
    // centroid with its hue and mean brightness, as wide as the group), which light the hull
    // and the metal around it. Both bluer and brighter with the throttle; the followers dim
    // toward the tail.
    let spot = LightDef {
        offset: Vec3::new(0.0, 0.0, -0.1),
        color: by_intensity_rgb(Vec3::new(1.0, 0.55, 0.25), Vec3::new(0.7, 0.8, 1.0)),
        intensity: by_intensity(6_000.0, 160_000.0),
        range: by_intensity(1.0, 2.0),
        count: 1,
        spread: LightSpread::Emitter {
            emitter: 1,
            shape: LightShape::Cone,
            softness: Prop::Const(0.55),
            falloff: Prop::Const(0.45),
            reach: true,
        },
        radius: Prop::Const(0.3),
        smoothing: 0.05,
    };
    let followers = LightDef {
        offset: Vec3::ZERO,
        color: life(&[
            (
                0.0,
                &[
                    (0.0, Vec3::new(1.0, 0.5, 0.18)),
                    (1.0, Vec3::new(1.0, 0.35, 0.08)),
                ],
            ),
            (
                1.0,
                &[
                    (0.0, Vec3::new(0.8, 0.85, 1.0)),
                    (1.0, Vec3::new(1.0, 0.5, 0.15)),
                ],
            ),
        ]),
        intensity: life(&[
            (0.0, &[(0.0, 9_000.0), (1.0, 3_000.0)]),
            (1.0, &[(0.0, 200_000.0), (1.0, 50_000.0)]),
        ]),
        range: by_intensity(4.0, 12.0),
        count: 4,
        spread: LightSpread::Bins {
            emitter: 0,
            binning: Binning::EqualCount,
            weight: BinWeight::Mean,
            radius_scale: 0.45,
        },
        radius: Prop::Const(0.06),
        smoothing: 0.06,
    };
    EffectDef::new(NAME)
        .describe(
            "A ship's engine flame. Point the effect's -Z out of the nozzle; EffectInputs::\
             intensity is the throttle (0..1): rate, speed, lifetime (so the plume's length), \
             size and brightness rise with it. Three emitters: `core` (the white-hot jet), \
             `glow` (the soft halo) and `haze` (the hot exhaust bending the picture behind the \
             plume: the distortion look, turned down to none by the control `haze`). Two light \
             layers: a soft spot light at the nozzle along \
             the plume, and four diffuse point lights that follow the core's particles down \
             the plume and light the hull and nearby metal; a reflection probe \
             (EffectReflectionProbe) makes metal reflect it.",
        )
        .emitter(core)
        .emitter(glow)
        .emitter(haze)
        .light(spot)
        .light(followers)
        // The simple controls (SFX-066): the flame's colour and its plume's length.
        .control(
            Control::color("color", "Flame colour", Vec3::new(0.55, 0.7, 1.0))
                .describe(
                    "Recolours the whole flame (core, glow and both light layers, which \
                     follow them) to this colour, keeping each colour key's peak and alpha, so \
                     the nozzle stays brightest and the tail fades as authored. It sets the \
                     core's and glow's colour modifiers (core.quick.color, glow.quick.color); \
                     the Whole effect colour applies over it. At the default (the flame's own \
                     hot blue-white) the flame keeps its own colours.",
                )
                .target(ControlTarget::set("core.quick.color"))
                .target(ControlTarget::set("glow.quick.color")),
        )
        .control(
            Control::slider("length", "Plume length", (0.25, 3.0), 1.0)
                .describe(
                    "How long the plume is: the core's and glow's particles (and the haze's) \
                     fly this many times as fast (the spot's reach follows). 1 is the flame as \
                     authored.",
                )
                .unit("×")
                .target(ControlTarget::multiply("core.quick.length"))
                .target(ControlTarget::multiply("glow.quick.length"))
                .target(ControlTarget::multiply("haze.quick.length")),
        )
        // SFX-245: the heat haze's strength, down to none.
        .control(
            Control::slider("haze", "Heat haze", (0.0, 2.0), 1.0)
                .describe(
                    "How strongly the hot exhaust bends the picture behind the plume: the \
                     haze's strength (haze.look.strength) times this. 0 turns it off: the \
                     flame then draws exactly as it does without the haze.",
                )
                .unit("×")
                .target(ControlTarget::multiply("haze.look.strength")),
        )
}

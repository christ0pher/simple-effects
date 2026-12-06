//! Simple controls: the modifiers, their composition and baking, the named controls, their
//! files and the curve of curves' weights (spec simple_effects.md SFX-062..SFX-070).

use proptest::prelude::*;
use simple_effects::glam::{Affine3A, Vec3, Vec4};
use simple_effects::io::{from_ron, to_ron};
use simple_effects::param::{self, ParamKind};
use simple_effects::quick::{self, LUMINANCE, luminance, recolor, recolor_slope};
use simple_effects::*;
use std::sync::Arc;

/// A flame-like effect: a curve-of-curves colour and size (intensity outer, age inner), a burst,
/// a constant colour emitter, a light following the first emitter's particles and a point light.
fn flame() -> EffectDef {
    let life = |a: &[(f32, Vec4)], b: &[(f32, Vec4)]| {
        Prop::curve2(
            Input::Intensity,
            Input::ParticleAgeNorm,
            vec![(0.0, Curve::linear(a)), (1.0, Curve::linear(b))],
        )
    };
    EffectDef::new("flame")
        .emitter(
            EmitterDef::new("core")
                .shape(Shape::cone(0.1, 0.1))
                .capacity(512)
                .rate(Prop::curve(
                    Input::Intensity,
                    Curve::linear(&[(0.0, 50.0), (1.0, 600.0)]),
                ))
                .burst(Burst {
                    time: 0.0,
                    count: 40,
                    repeat: Some(0.25),
                    ..Default::default()
                })
                .lifetime(0.3, 0.2)
                .speed(10.0, 0.1)
                .size(Prop::curve(
                    Input::ParticleAgeNorm,
                    Curve::hermite(&[(0.0, 0.4), (0.5, 0.5), (1.0, 0.2)]),
                ))
                .color(life(
                    &[
                        (0.0, Vec4::new(0.7, 0.9, 2.0, 0.7)),
                        (0.5, Vec4::new(1.2, 0.5, 0.12, 0.35)),
                        (1.0, Vec4::new(0.5, 0.1, 0.0, 0.0)),
                    ],
                    &[
                        (0.0, Vec4::new(3.2, 3.6, 5.5, 1.0)),
                        (0.25, Vec4::new(1.8, 2.1, 4.5, 0.9)),
                        (0.6, Vec4::new(3.2, 1.1, 0.22, 0.45)),
                        (1.0, Vec4::new(1.0, 0.2, 0.0, 0.0)),
                    ],
                )),
        )
        .emitter(
            EmitterDef::new("glow")
                .capacity(128)
                .rate(80.0)
                .lifetime(0.5, 0.0)
                .speed(4.0, 0.0)
                .size(0.8)
                .color(Vec4::new(1.0, 0.4, 0.1, 0.3)),
        )
        .light(LightDef {
            color: Prop::Const(Vec3::new(1.0, 0.55, 0.25)),
            intensity: Prop::Const(10_000.0),
            count: 3,
            spread: LightSpread::Bins {
                emitter: 0,
                binning: Binning::EqualCount,
                weight: BinWeight::Mean,
                radius_scale: 0.5,
            },
            ..LightDef::default()
        })
        .light(LightDef {
            color: Prop::curve(
                Input::Intensity,
                Curve::linear(&[
                    (0.0, Vec3::new(1.0, 0.5, 0.2)),
                    (1.0, Vec3::new(0.7, 0.8, 1.0)),
                ]),
            ),
            ..LightDef::default()
        })
}

/// The instance's batches' data and lights after `n` updates, as bits.
fn run(def: EffectDef, n: usize) -> (Vec<Vec<u32>>, Vec<u32>) {
    let mut fx = EffectInstance::new(Arc::new(def), 7);
    let mut t = Affine3A::IDENTITY;
    for i in 0..n {
        t.translation.x = i as f32 * 0.01;
        fx.update(1.0 / 60.0, &Inputs::default(), t);
    }
    let batches = fx
        .batches()
        .iter()
        .map(|b| b.data.iter().map(|x| x.to_bits()).collect())
        .collect();
    let lights = fx
        .lights()
        .iter()
        .flat_map(|l| {
            [
                l.position.x,
                l.position.y,
                l.position.z,
                l.color.x,
                l.color.y,
                l.color.z,
                l.intensity,
                l.range,
                l.radius,
            ]
        })
        .map(f32::to_bits)
        .collect();
    (batches, lights)
}

/// Every key value of a colour property, every inner curve's.
fn colors(p: &Prop<Vec4>) -> Vec<Vec4> {
    match p {
        Prop::Const(v) => vec![*v],
        Prop::Curve { curve, .. } => curve.keys().iter().map(|k| k.value).collect(),
        Prop::Curve2 { curves, .. } => curves
            .curves()
            .iter()
            .flat_map(|(_, c)| c.keys().iter().map(|k| k.value))
            .collect(),
    }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-4 * a.abs().max(b.abs()).max(1.0)
}

// spec: SFX-067
#[test]
fn neutral_modifiers_and_default_controls_change_nothing_bit_for_bit() {
    let plain = flame();
    let mut neutral = flame();
    // Neutral in effect, though not in its fields: a colour without strength.
    neutral.quick.color = Vec3::new(0.0, 1.0, 0.0);
    neutral.emitters[1].quick.color = Vec3::new(1.0, 0.0, 0.0);
    neutral = neutral.control(
        Control::slider("length", "Length", (0.25, 4.0), 1.0)
            .target(ControlTarget::multiply("core.quick.length")),
    );
    neutral = neutral.control(
        Control::color("color", "Colour", Vec3::ONE)
            .target(ControlTarget::multiply("effect.quick.color")),
    );
    assert!(quick::is_plain(&neutral));
    assert_eq!(run(plain.clone(), 90), run(neutral.clone(), 90));
    // Baking a neutral definition gives the definition back (its controls dropped).
    let mut expected = neutral.clone();
    expected.controls.clear();
    expected.quick = Quick::NEUTRAL;
    expected.emitters[1].quick = Quick::NEUTRAL;
    let baked = quick::bake(&neutral);
    assert_eq!(to_ron(&baked.def).unwrap(), to_ron(&expected).unwrap());
    assert_eq!(baked.burst_scale, vec![1.0, 1.0]);
    // The modifiers on the real objects are neutral by default.
    assert!(EffectDef::new("x").quick.is_neutral());
    assert!(EmitterDef::new("x").quick.is_neutral());
    assert!(Quick::default().is_neutral() && Quick::default().is_identity());
}

proptest! {
    // spec: SFX-063
    #[test]
    fn recolouring_keeps_each_keys_peak_and_alpha(
        r in 0.0f32..8.0, g in 0.0f32..8.0, b in 0.0f32..8.0, a in 0.0f32..1.0,
        tr in 0.0f32..1.0, tg in 0.0f32..1.0, tb in 0.0f32..1.0,
    ) {
        let target = Vec3::new(tr, tg, tb);
        prop_assume!(target.max_element() > 0.01);
        let c = Vec3::new(r, g, b);
        let out = recolor(c, target);
        // The peak (HSV value) is the key's: no channel above the key's brightest.
        prop_assert!(close(out.max_element(), c.max_element()), "{out} vs {c}");
        // The hue is the target's: the result is a multiple of it.
        let k = c.max_element() / target.max_element();
        prop_assert!((out - target * k).abs().max_element() <= 1e-4 * k.max(1.0));
        // The slope is the derivative of the map: a small step along it moves the value so.
        let d = Vec3::new(b - r, g * 0.5, -a);
        let i = if c.x >= c.y && c.x >= c.z { 0 } else if c.y >= c.z { 1 } else { 2 };
        let ds = recolor_slope(c, d, target);
        prop_assert!((ds - target / target.max_element() * d[i]).abs().max_element() < 1e-5);
        // Through a modifier on a definition: peak and alpha of every key kept.
        let mut def = EffectDef::new("p").emitter(
            EmitterDef::new("e").color(color_over_life(&[
                (0.0, Vec4::new(r, g, b, a)),
                (1.0, Vec4::new(b, r, g, 1.0 - a)),
            ])),
        );
        let before = colors(&def.emitters[0].color);
        def.quick.color = target;
        def.quick.color_strength = 1.0;
        let after = colors(&quick::bake(&def).def.emitters[0].color);
        for (x, y) in before.iter().zip(&after) {
            prop_assert!(close(x.truncate().max_element(), y.truncate().max_element()));
            prop_assert_eq!(x.w.to_bits(), y.w.to_bits());
        }
    }

    // spec: SFX-063
    #[test]
    fn the_hue_turn_and_saturation_keep_luminance(
        r in 0.0f32..4.0, g in 0.0f32..4.0, b in 0.0f32..4.0,
        hue in -360.0f32..360.0, sat in 0.0f32..3.0,
    ) {
        let q = Quick { hue, saturation: sat, ..Quick::NEUTRAL };
        let c = Vec3::new(r, g, b);
        // Unclamped (as a slope takes them) the operations are luminance-preserving and linear.
        let out = q.apply_rgb_slope(Vec3::ZERO, c, false).1;
        prop_assert!(close(luminance(out), luminance(c)), "{out} vs {c}");
        let twice = q.apply_rgb_slope(Vec3::ZERO, c * 2.0, false).1;
        prop_assert!((twice - out * 2.0).abs().max_element() <= 1e-3 * out.abs().max_element().max(1.0));
    }

    // spec: SFX-065
    #[test]
    fn the_effects_and_emitters_factors_multiply(
        a in 0.1f32..4.0, b in 0.1f32..4.0, d1 in 0.1f32..4.0, d2 in 0.1f32..4.0,
    ) {
        let mut def = flame();
        def.quick.size = a;
        def.emitters[1].quick.size = b;
        def.quick.density = d1;
        def.emitters[1].quick.density = d2;
        let baked = quick::bake(&def);
        let size = |d: &EffectDef| d.emitters[1].size.eval(&Ctx {
            intensity: 1.0, lod: 1.0, node_age: 0.0, particle_age_norm: 0.0, particle_speed: 0.0, params: [0.0; 8],
            strip: 0.0,
        });
        prop_assert!(close(size(&baked.def), 0.8 * (b * a)));
        prop_assert!(close(baked.burst_scale[1], d2 * d1));
        prop_assert!(close(baked.burst_scale[0], d1));
        prop_assert!(baked.def.quick.is_neutral() && baked.def.emitters.iter().all(|e| e.quick.is_neutral()));
    }
}

// spec: SFX-063, SFX-065
#[test]
fn the_effects_colour_goes_over_the_emitters_and_the_lights_follow_it() {
    let mut def = flame();
    // The emitter goes red, the effect green over it: green wins.
    def.emitters[0].quick.color = Vec3::new(1.0, 0.0, 0.0);
    def.emitters[0].quick.color_strength = 1.0;
    def.quick.color = Vec3::new(0.0, 1.0, 0.0);
    def.quick.color_strength = 1.0;
    let baked = quick::bake(&def).def;
    for c in colors(&baked.emitters[0].color) {
        assert!(c.x.abs() < 1e-6 && c.z.abs() < 1e-6, "green only: {c}");
    }
    // Both light layers green: the one following `core` and the point light.
    for l in &baked.lights {
        let ctx = Ctx {
            intensity: 1.0,
            lod: 1.0,
            node_age: 0.0,
            particle_age_norm: 0.0,
            particle_speed: 0.0,
            params: [0.0; 8],
            strip: 0.0,
        };
        let c = l.color.eval(&ctx);
        assert!(
            c.y > 0.1 && c.x.abs() < 1e-6 && c.z.abs() < 1e-6,
            "green light: {c}"
        );
    }
    // The instance's lights are green too (the bins' hue from green particles).
    let mut fx = EffectInstance::new(Arc::new(def), 1);
    for _ in 0..30 {
        fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
    }
    assert!(!fx.lights().is_empty());
    for l in fx.lights() {
        assert!(
            l.color.x.abs() < 1e-5 && l.color.z.abs() < 1e-5,
            "a green light: {}",
            l.color
        );
    }
    // Half strength is halfway between the key and its recoloured value.
    let c = Vec3::new(2.0, 1.0, 0.5);
    let q = Quick {
        color: Vec3::new(0.0, 0.0, 1.0),
        color_strength: 0.5,
        ..Quick::NEUTRAL
    };
    let half = q.apply_rgb(c, true);
    let full = recolor(c, Vec3::Z);
    assert_eq!(full, Vec3::new(0.0, 0.0, 2.0));
    assert!((half - (c + full) * 0.5).abs().max_element() < 1e-5);
    assert_eq!(LUMINANCE, Vec3::new(0.2126, 0.7152, 0.0722));
}

// spec: SFX-063, SFX-065
#[test]
fn a_red_emitter_under_a_magenta_effect_is_magenta_and_half_strength_lies_between() {
    let red = Vec3::new(1.0, 0.0, 0.0);
    let magenta = Vec3::new(1.0, 0.0, 1.0);
    let mut def = flame();
    let before = colors(&def.emitters[0].color);
    def.emitters[0].quick.color = red;
    def.emitters[0].quick.color_strength = 1.0;
    // Red keeps each key's peak and has no green or blue (HDR keys up to 5.5 stay 5.5).
    let reds = colors(&quick::bake(&def).def.emitters[0].color);
    for (b, r) in before.iter().zip(&reds) {
        assert_eq!(r.y, 0.0, "{r}");
        assert_eq!(r.z, 0.0, "{r}");
        assert!(close(r.x, b.truncate().max_element()), "{r} from {b}");
        assert_eq!(r.w, b.w);
    }
    // The effect's magenta over it at strength 1: magenta at the same peak.
    def.quick.color = magenta;
    def.quick.color_strength = 1.0;
    let mags = colors(&quick::bake(&def).def.emitters[0].color);
    for (r, m) in reds.iter().zip(&mags) {
        assert_eq!(m.y, 0.0, "{m}");
        assert!(close(m.x, r.x) && close(m.z, r.x), "{m} from {r}");
    }
    // At strength 0.5: halfway between the red and the magenta, key by key.
    def.quick.color_strength = 0.5;
    let half = colors(&quick::bake(&def).def.emitters[0].color);
    for ((r, m), h) in reds.iter().zip(&mags).zip(&half) {
        let mid = (*r + *m) * 0.5;
        assert!((*h - mid).abs().max_element() < 1e-5, "{h} vs {mid}");
        assert!(h.z > 0.0 || r.x == 0.0, "some blue: {h}");
    }
    // A black key stays black whatever the target.
    assert_eq!(recolor(Vec3::ZERO, magenta), Vec3::ZERO);
    assert_eq!(recolor(Vec3::ONE, Vec3::ZERO), Vec3::ZERO);
    assert_eq!(
        recolor(Vec3::ONE, Vec3::new(f32::NAN, 1.0, 0.0)),
        Vec3::ZERO
    );
}

// spec: SFX-064
#[test]
fn brightness_size_length_density_lifetime_and_light_scale_their_values() {
    let ctx = Ctx {
        intensity: 1.0,
        lod: 1.0,
        node_age: 0.0,
        particle_age_norm: 0.0,
        particle_speed: 0.0,
        params: [0.0; 8],
        strip: 0.0,
    };
    let mut def = flame();
    def.quick = Quick {
        brightness: 2.0,
        size: 3.0,
        length: 4.0,
        length_lifetime: 0.5,
        density: 0.5,
        lifetime: 1.5,
        light: 0.25,
        ..Quick::NEUTRAL
    };
    let b = quick::bake(&def).def;
    let (e0, f0) = (&def.emitters[1], &b.emitters[1]);
    assert_eq!(f0.color.eval(&ctx).w, e0.color.eval(&ctx).w, "alpha kept");
    assert!(close(f0.color.eval(&ctx).x, e0.color.eval(&ctx).x * 2.0));
    assert!(close(f0.size.eval(&ctx), e0.size.eval(&ctx) * 3.0));
    // Length 4 with half by lifetime: speed × 2, lifetime × 1.5 × 2.
    assert!(close(f0.speed.eval(&ctx), e0.speed.eval(&ctx) * 2.0));
    assert!(close(f0.lifetime.eval(&ctx), e0.lifetime.eval(&ctx) * 3.0));
    assert!(close(f0.rate.eval(&ctx), e0.rate.eval(&ctx) * 0.5));
    assert!(close(b.lights[0].intensity.eval(&ctx), 2_500.0));
    // A Hermite curve's explicit tangents scale with it.
    let mut h = EffectDef::new("h").emitter(EmitterDef::new("e").size(Prop::curve(
        Input::ParticleAgeNorm,
        Curve::new(vec![Key::hermite(0.0, 1.0, 0.5, 0.5), Key::new(1.0, 2.0)]),
    )));
    h.emitters[0].quick.size = 2.0;
    let Prop::Curve { curve, .. } = &quick::bake(&h).def.emitters[0].size else {
        panic!()
    };
    assert_eq!(curve.keys()[0].tangents.unwrap().out_slope, 1.0);
    // Density doubles the burst: 40 → 80 particles at the first update.
    let mut dense = flame();
    dense.emitters[0].rate = Prop::Const(0.0);
    let mut double = dense.clone();
    double.emitters[0].quick.density = 2.0;
    let count = |d: EffectDef| {
        let mut fx = EffectInstance::new(Arc::new(d), 3);
        fx.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
        fx.pool(0).len()
    };
    assert_eq!(count(dense), 40);
    assert_eq!(count(double), 80);
}

// spec: SFX-062
#[test]
fn the_modifiers_are_parameters_explained_and_bounded() {
    let def = flame();
    let list = param::params(&def);
    let names = [
        "color.r",
        "color.g",
        "color.b",
        "color_strength",
        "hue",
        "saturation",
        "brightness",
        "size",
        "length",
        "length_lifetime",
        "density",
        "lifetime",
        "light",
    ];
    for at in ["effect", "core", "glow"] {
        for n in names {
            let path = format!("{at}.quick.{n}");
            let p = list
                .iter()
                .find(|p| p.path == path)
                .unwrap_or_else(|| panic!("{path}"));
            assert_eq!(p.group, "quick", "{path}");
            assert!(matches!(p.kind, ParamKind::Float { .. }), "{path}");
            assert!(!p.title.is_empty() && p.title != "Value", "{path}");
            assert!(p.description.len() > 20, "{path}: {}", p.description);
            assert!(!p.unit.is_empty(), "{path}");
            assert!(p.typical.is_some(), "{path}");
        }
    }
    // Outside the hard bounds: refused, nothing changed.
    let mut d = def.clone();
    for (path, v) in [
        ("effect.quick.size", -1.0),
        ("core.quick.color_strength", 1.5),
        ("effect.quick.length_lifetime", 2.0),
        ("glow.quick.brightness", 101.0),
        ("effect.quick.hue", f32::NAN),
    ] {
        assert!(param::set(&mut d, path, v).is_err(), "{path}={v}");
    }
    assert_eq!(d, def);
    // Picking a colour turns a zero strength to 1 (and leaves another alone).
    param::set(&mut d, "effect.quick.color.r", 0.0).unwrap();
    assert_eq!(d.quick.color_strength, 1.0);
    param::set(&mut d, "effect.quick.color_strength", 0.3).unwrap();
    param::set(&mut d, "effect.quick.color.g", 0.5).unwrap();
    assert_eq!(d.quick.color_strength, 0.3);
    // validate reports a modifier out of bounds read from a file.
    let mut bad = def.clone();
    bad.emitters[0].quick.size = -2.0;
    let errors = param::validate(&bad).unwrap_err();
    assert!(
        errors.iter().any(|e| e.path == "core.quick.size"),
        "{errors:?}"
    );
}

/// [`flame`] with a control of each kind and mode.
fn with_controls() -> EffectDef {
    flame()
        .control(
            Control::color("color", "Colour", Vec3::new(1.0, 0.5, 0.2))
                .describe("The flame's colour.")
                .target(ControlTarget::multiply("effect.quick.color")),
        )
        .control(
            Control::slider("length", "Length", (0.25, 4.0), 1.0)
                .describe("The plume's length.")
                .unit("×")
                .target(ControlTarget::multiply("core.quick.length"))
                .target(ControlTarget::multiply("glow.quick.length")),
        )
        .control(
            Control::slider("rate", "Rate", (1.0, 12.0), 6.0)
                .unit("shots/s")
                .target(ControlTarget::multiply("glow.quick.density").scaled(1.0 / 6.0, 0.0)),
        )
        .control(
            Control::slider("cool", "Cooling", (0.5, 3.0), 1.0)
                .target(ControlTarget::divide("glow.lifetime")),
        )
        .control(
            Control::slider("speed", "Speed", (0.0, 20.0), 4.0)
                .target(ControlTarget::set("glow.speed").scaled(2.0, 1.0)),
        )
}

// spec: SFX-066
#[test]
fn named_controls_map_onto_their_targets() {
    let def = with_controls();
    param::validate(&def).unwrap();
    let list = param::params(&def);
    let p = list.iter().find(|p| p.path == "control.length").unwrap();
    assert_eq!(p.group, "controls");
    assert_eq!(p.title, "Length");
    assert_eq!(p.description, "The plume's length.");
    assert_eq!(p.unit, "×");
    assert_eq!(
        p.kind,
        ParamKind::Float {
            min: 0.25,
            max: 4.0
        }
    );
    assert!(list.iter().any(|p| p.path == "control.color.g"));
    // At their defaults nothing moves.
    assert!(quick::is_plain(&def));
    let mut d = def.clone();
    for (path, v) in [
        ("control.length", 2.0),
        ("control.rate", 12.0),
        ("control.cool", 2.0),
        ("control.speed", 3.0),
        ("control.color.r", 0.0),
        ("control.color.g", 1.0),
        ("control.color.b", 0.0),
    ] {
        param::set(&mut d, path, v).unwrap();
    }
    // Outside its range a slider is refused.
    assert!(param::set(&mut d.clone(), "control.length", 5.0).is_err());
    let b = quick::bake(&d).def;
    let ctx = Ctx {
        intensity: 1.0,
        lod: 1.0,
        node_age: 0.0,
        particle_age_norm: 0.0,
        particle_speed: 0.0,
        params: [0.0; 8],
        strip: 0.0,
    };
    assert!(b.controls.is_empty());
    // Length 2 on both emitters' speed; the glow's rate ×2 (12/6); its lifetime ÷2; its speed
    // set to 2 × 3 + 1.
    assert!(close(
        b.emitters[0].speed.eval(&ctx),
        def.emitters[0].speed.eval(&ctx) * 2.0
    ));
    assert!(close(b.emitters[1].rate.eval(&ctx), 160.0));
    assert!(close(b.emitters[1].lifetime.eval(&ctx), 0.25));
    // `glow.speed` was set to 7, then length 2 doubled it.
    assert!(close(b.emitters[1].speed.eval(&ctx), 14.0));
    // The colour control set effect.quick.color green at strength 1.
    for c in colors(&b.emitters[0].color) {
        assert!(c.x.abs() < 1e-6 && c.z.abs() < 1e-6, "{c}");
    }
    // Reset: back to plain.
    for c in d.controls.iter_mut() {
        c.reset();
    }
    assert!(quick::is_plain(&d));
}

// spec: SFX-066
#[test]
fn a_control_with_a_bad_target_or_range_is_refused() {
    for (bad, path) in [
        (
            Control::slider("a", "A", (0.0, 1.0), 0.5).target(ControlTarget::multiply("core.nope")),
            "controls[0].targets[0]",
        ),
        (
            Control::slider("b", "B", (0.0, 1.0), 0.5)
                .target(ControlTarget::multiply("core.shape")),
            "controls[0].targets[0]",
        ),
        (
            Control::color("c", "C", Vec3::ONE).target(ControlTarget::multiply("core.speed")),
            "controls[0].targets[0]",
        ),
        (
            Control::slider("d", "D", (1.0, 0.0), 0.5)
                .target(ControlTarget::multiply("core.speed")),
            "controls[0]",
        ),
        (Control::slider("e e", "E", (0.0, 1.0), 0.5), "controls[0]"),
    ] {
        let def = flame().control(bad);
        let errors = param::validate(&def).unwrap_err();
        assert!(errors.iter().any(|e| e.path == path), "{errors:?}");
    }
}

// spec: SFX-066, SFX-072
#[test]
fn an_emitter_may_not_take_the_quick_or_control_prefix() {
    // `quick.X` is `effect.quick.X` and `control.NAME` a named control: an emitter named
    // `quick` or `control` would shadow them, so the names are reserved.
    for name in ["quick", "control"] {
        let def = flame().emitter(EmitterDef::new(name));
        let errors = param::validate(&def).unwrap_err();
        assert!(
            errors.iter().any(|e| e.message.contains("reserved")),
            "{name}: {errors:?}"
        );
    }
}

// spec: SFX-070
#[test]
fn modifiers_and_controls_round_trip_through_ron() {
    let mut def = with_controls();
    def.quick.brightness = 2.5;
    def.quick.color = Vec3::new(0.1, 0.9, 0.2);
    def.emitters[1].quick.size = 0.75;
    param::set(&mut def, "control.length", 1.75).unwrap();
    let text = to_ron(&def).unwrap();
    assert!(text.contains("brightness: 2.5"), "{text}");
    assert!(
        !text.contains("saturation"),
        "neutral fields left out: {text}"
    );
    let read = from_ron(&text).unwrap();
    assert_eq!(read, def);
    assert_eq!(to_ron(&read).unwrap(), text);
    // A neutral definition writes neither (old files stay byte-identical).
    let plain = to_ron(&flame()).unwrap();
    assert!(
        !plain.contains("quick") && !plain.contains("controls"),
        "{plain}"
    );
    let back = from_ron(&plain).unwrap();
    assert_eq!(back, flame());
    assert_eq!(to_ron(&back).unwrap(), plain);
}

/// The checked-in snippet of [`snippet_def`], written by `codegen::to_rust`. Regenerate with
/// `SIMPLE_EFFECTS_BLESS=1`.
const SNIPPET: &str = include_str!("snippets/quick.rs.txt");
const SNIPPET_PATH: &str = "tests/it/snippets/quick.rs.txt";

mod snippet {
    use simple_effects::glam::{Vec3, Vec4};
    use simple_effects::*;
    include!("snippets/quick.rs.txt");
}

fn snippet_def() -> EffectDef {
    let mut def = with_controls();
    def.quick.hue = -30.0;
    def.quick.light = 1.5;
    def.emitters[0].quick.density = 0.5;
    def
}

// spec: SFX-070
#[test]
fn modifiers_and_controls_round_trip_through_the_rust_snippet() {
    let def = snippet_def();
    let text = codegen::to_rust(&def);
    if std::env::var_os("SIMPLE_EFFECTS_BLESS").is_some() {
        std::fs::write(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(SNIPPET_PATH),
            &text,
        )
        .unwrap();
        return;
    }
    assert_eq!(
        text, SNIPPET,
        "the snippet is stale: run with SIMPLE_EFFECTS_BLESS=1"
    );
    assert_eq!(snippet::def(), def);
    // A neutral emitter and no-control effect take the rest from Default (the effect, its two
    // emitters, their two appearances without look numbers, SFX-075, and the burst without
    // jitters, SFX-115).
    let plain = codegen::to_rust(&flame());
    assert!(!plain.contains("quick") && !plain.contains("Control"));
    assert_eq!(plain.matches("..Default::default()").count(), 6);
}

// spec: SFX-069
#[test]
fn a_curve_of_curves_tells_each_inner_curves_weight() {
    let c = Curve2::new(vec![
        (0.0, Curve::constant(0.0f32)),
        (0.5, Curve::constant(1.0)),
        (1.0, Curve::constant(2.0)),
    ]);
    assert_eq!(c.weights(-1.0), vec![1.0, 0.0, 0.0]);
    assert_eq!(c.weights(1.0), vec![0.0, 0.0, 1.0]);
    assert_eq!(c.weights(0.75), vec![0.0, 0.5, 0.5]);
    for x in [0.1f32, 0.3, 0.6, 0.9] {
        let w = c.weights(x);
        assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-6);
        // Linear blend of constants: the value is the weighted sum.
        let v: f32 = w.iter().zip([0.0, 1.0, 2.0]).map(|(w, v)| w * v).sum();
        assert!(close(v, c.eval(x, 0.0)));
    }
    assert_eq!(c.nearest(0.9), 2);
    assert_eq!(c.nearest(0.2), 0);
    assert_eq!(c.nearest(f32::NAN), 0);
}

// spec: SFX-068
#[test]
fn recolouring_a_property_moves_every_inner_curves_keys() {
    let mut def = flame();
    let before = colors(&def.emitters[0].color);
    quick::recolor_prop(&mut def.emitters[0].color, Vec3::new(0.0, 1.0, 0.0));
    let after = colors(&def.emitters[0].color);
    assert_eq!(before.len(), 7);
    for (b, a) in before.iter().zip(&after) {
        assert!(a.x == 0.0 && a.z == 0.0);
        assert!(close(a.y, b.truncate().max_element()));
        assert_eq!(a.w, b.w);
    }
}

// spec: SFX-064
#[test]
fn density_scales_a_trails_particles_per_unit_travelled() {
    // A trail of 20 particles per unit (no rate, no bursts), moved 0.1 units a frame for a
    // second: 20 particles at density 1, about 40 at 2, none at 0.
    let trail = |density: f32| {
        let mut e = EmitterDef::new("t")
            .rate(0.0)
            .per_distance(20.0)
            .lifetime(10.0, 0.0)
            .capacity(256);
        e.quick.density = density;
        let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), 3);
        for k in 0..=10 {
            let at = Affine3A::from_translation(Vec3::new(0.1 * k as f32, 0.0, 0.0));
            fx.update(1.0 / 60.0, &Inputs::default(), at);
        }
        fx.live_of(0)
    };
    let one = trail(1.0);
    assert!((19..=21).contains(&one), "{one}");
    let two = trail(2.0);
    assert!((38..=42).contains(&two), "{two}");
    assert_eq!(trail(0.0), 0);
}

/// A burst of `count` once at the start on a still emitter, with a child at each of its
/// particles' deaths and a beam with branches: whole-number parameters for controls.
fn counted() -> EffectDef {
    EffectDef::new("counted")
        .emitter(
            EmitterDef::new("streaks")
                .rate(0.0)
                .burst(Burst {
                    time: 0.0,
                    count: 14,
                    ..Default::default()
                })
                .capacity(64)
                .lifetime(0.5, 0.0)
                .speed(1.0, 0.0),
        )
        .emitter(
            EmitterDef::new("puffs")
                .rate(0.0)
                .capacity(256)
                .lifetime(10.0, 0.0)
                .trigger("streaks", TriggerEvent::Death, 1),
        )
}

fn count_slider(target: ControlTarget) -> Control {
    Control::slider("count", "Count", (0.0, 32.0), 14.0).target(target)
}

fn live_after(def: EffectDef, values: ControlValues, n: usize) -> Vec<usize> {
    let mut fx = EffectInstance::with_controls(Arc::new(def), 7, values);
    for _ in 0..n {
        fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
    }
    (0..fx.batches().len())
        .map(|e| fx.batches()[e].count as usize)
        .collect()
}

// spec: SFX-271
#[test]
fn a_slider_sets_a_bursts_count_exactly() {
    let def = counted().control(count_slider(
        ControlTarget::set("streaks.bursts[0].count").scaled(1.0, 0.0),
    ));
    param::validate(&def).unwrap();
    for (value, want) in [
        (0.0, 0),
        (1.0, 1),
        (5.0, 5),
        (14.0, 14),
        (2.5, 3),
        (2.49, 2),
        (32.0, 32),
    ] {
        let values = ControlValues::new().slider("count", value);
        let run = quick::running(&Arc::new(def.clone()), &values).0;
        assert_eq!(run.emitters[0].bursts[0].count, want, "at {value}");
        assert_eq!(
            live_after(def.clone(), values, 2)[0],
            want as usize,
            "at {value}"
        );
    }
    // A scaled value that `f32` holds a hair below the whole number still sets it.
    let tenth = counted().control(
        Control::slider("count", "Count", (0.0, 100.0), 140.0)
            .target(ControlTarget::set("streaks.bursts[0].count").scaled(0.1, 0.0)),
    );
    for v in 0..=100u32 {
        let run = quick::running(
            &Arc::new(tenth.clone()),
            &ControlValues::new().slider("count", v as f32),
        )
        .0;
        let want = (v as f32 * 0.1).round() as u32;
        assert_eq!(run.emitters[0].bursts[0].count, want, "at {v}");
    }
    let run = quick::running(
        &Arc::new(tenth),
        &ControlValues::new().slider("count", 30.0),
    )
    .0;
    assert_eq!(run.emitters[0].bursts[0].count, 3, "0.1 × 30 is 3, not 2");
    // Multiply and divide on a whole number: 14 × 0.5 = 7, 14 / 4 = 3.5 → 4.
    let path = "streaks.bursts[0].count";
    for (target, value, want) in [
        (ControlTarget::multiply(path), 0.5, 7),
        (ControlTarget::multiply(path), 3.0, 42),
        (ControlTarget::divide(path), 4.0, 4),
    ] {
        let d =
            counted().control(Control::slider("count", "Count", (0.0, 8.0), 1.0).target(target));
        let run = quick::running(&Arc::new(d), &ControlValues::new().slider("count", value)).0;
        assert_eq!(run.emitters[0].bursts[0].count, want, "{value}");
    }
}

// spec: SFX-271
#[test]
fn a_counted_burst_thins_with_the_level_of_detail_unless_its_scale_holds() {
    let def = counted().control(count_slider(
        ControlTarget::set("streaks.bursts[0].count").scaled(1.0, 0.0),
    ));
    let values = ControlValues::new().slider("count", 9.0);
    let at = |def: &EffectDef, lod: f32| {
        let mut fx = EffectInstance::with_controls(Arc::new(def.clone()), 7, values.clone());
        let inputs = Inputs {
            lod,
            ..Inputs::default()
        };
        fx.update(1.0 / 60.0, &inputs, Affine3A::IDENTITY);
        fx.batches()[0].count
    };
    assert_eq!((at(&def, 1.0), at(&def, 0.5)), (9, 4), "floor(9 × 0.5)");
    let mut held = def.clone();
    held.emitters[0].lod_scale = Some(Prop::Const(1.0));
    assert_eq!((at(&held, 1.0), at(&held, 0.5)), (9, 9));
    // The density still multiplies at emission.
    let mut dense = def.clone();
    dense.emitters[0].quick.density = 0.5;
    assert_eq!(at(&dense, 1.0), 4);
}

// spec: SFX-271
#[test]
fn an_instance_with_a_count_runs_as_the_definition_holding_it() {
    let def = counted().control(count_slider(
        ControlTarget::set("streaks.bursts[0].count").scaled(1.0, 0.0),
    ));
    let mut direct = counted();
    param::set(&mut direct, "streaks.bursts[0].count", 6.0).unwrap();
    let values = ControlValues::new().slider("count", 5.6);
    let mut a = EffectInstance::with_controls(Arc::new(def), 3, values);
    let mut b = EffectInstance::new(Arc::new(direct), 3);
    for _ in 0..60 {
        a.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
        b.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
        let bits = |fx: &EffectInstance| -> Vec<Vec<u32>> {
            fx.batches()
                .iter()
                .map(|b| b.data.iter().map(|x| x.to_bits()).collect())
                .collect()
        };
        assert_eq!(bits(&a), bits(&b));
    }
}

// spec: SFX-271
#[test]
fn whole_number_targets_other_than_a_capacity_or_a_length() {
    let ok = [
        "streaks.bursts[0].count",
        "puffs.trigger.count",
        "puffs.trigger.every",
    ];
    for path in ok {
        let def = counted().control(count_slider(ControlTarget::set(path)));
        assert_eq!(param::validate(&def), Ok(()), "{path}");
    }
    // A trigger's every.
    let def = counted().control(count_slider(
        ControlTarget::set("puffs.trigger.every").scaled(0.25, 0.0),
    ));
    let run = quick::running(&Arc::new(def), &ControlValues::new().slider("count", 10.0)).0;
    assert_eq!(
        run.emitters[1].trigger.as_ref().unwrap().every,
        3,
        "2.5 → 3"
    );
    // Not a capacity, a list's length, a control, nor an integer with a hard maximum (an
    // index, a light count: the adapter makes its lights from the given definition).
    let lit = |path: &str| {
        let mut d = counted().control(count_slider(ControlTarget::set(path)));
        d.lights.push(LightDef {
            spread: LightSpread::PerParticle {
                emitter: 0,
                every: 2,
                radius_scale: 1.0,
            },
            ..LightDef::default()
        });
        d
    };
    assert_eq!(param::validate(&lit("lights[0].spread.every")), Ok(()));
    for path in ["lights[0].count", "effect.light_budget"] {
        let errors = param::validate(&lit(path)).unwrap_err();
        assert!(
            errors.iter().any(|e| e.path == "controls[0].targets[0]"),
            "{path}: {errors:?}"
        );
    }
    for path in [
        "streaks.capacity",
        "streaks.bursts",
        "control.count",
        "puffs.trigger.parent",
    ] {
        let def = counted().control(count_slider(ControlTarget::set(path)));
        let errors = param::validate(&def).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|e| e.path == "controls[0].targets[0]" && e.message.contains("whole-number")),
            "{path}: {errors:?}"
        );
    }
    // A non-finite value is refused for an integer as for a float: the target is skipped.
    let mut d = counted();
    assert!(param::set(&mut d, "streaks.bursts[0].count", f32::NAN).is_err());
    assert!(param::set(&mut d, "streaks.bursts[0].count", f32::INFINITY).is_err());
    assert_eq!(d, counted());
    let div0 = counted().control(
        Control::slider("count", "Count", (0.0, 2.0), 1.0)
            .target(ControlTarget::divide("streaks.bursts[0].count")),
    );
    let run = quick::running(&Arc::new(div0), &ControlValues::new().slider("count", 0.0)).0;
    assert_eq!(run.emitters[0].bursts[0].count, 14, "14 / 0 skipped");
    // A negative value is the minimum.
    let neg = counted().control(
        Control::slider("count", "Count", (-5.0, 5.0), 1.0)
            .target(ControlTarget::set("streaks.bursts[0].count")),
    );
    let run = quick::running(&Arc::new(neg), &ControlValues::new().slider("count", -0.4)).0;
    assert_eq!(run.emitters[0].bursts[0].count, 0);
}

proptest! {
    // spec: SFX-271
    #[test]
    fn a_set_count_is_the_value_rounded_half_away_from_zero(v in 0.0f32..32.0, scale in proptest::sample::select(vec![1.0f32, 0.5, 0.1, 3.0])) {
        let def = counted().control(
            Control::slider("count", "Count", (0.0, 32.0), 14.0)
                .target(ControlTarget::set("streaks.bursts[0].count").scaled(scale, 0.0)),
        );
        let run = quick::running(&Arc::new(def), &ControlValues::new().slider("count", v)).0;
        prop_assert_eq!(run.emitters[0].bursts[0].count, (scale * v).round() as u32);
    }
}

// spec: SFX-272
#[test]
fn a_whole_slider_holds_whole_numbers_wherever_it_is_set() {
    let control =
        count_slider(ControlTarget::set("streaks.bursts[0].count").scaled(1.0, 0.0)).whole();
    let mut def = counted().control(control);
    param::validate(&def).unwrap();
    // param::set: refused outside the range, rounded inside it.
    param::set(&mut def, "control.count", 2.6).unwrap();
    assert_eq!(param::get(&def, "control.count"), Some(3.0));
    param::set(&mut def, "control.count", 2.5).unwrap();
    assert_eq!(param::get(&def, "control.count"), Some(3.0));
    param::set(&mut def, "control.count", 31.7).unwrap();
    assert_eq!(param::get(&def, "control.count"), Some(32.0));
    assert!(param::set(&mut def, "control.count", 32.4).is_err());
    assert!(param::set(&mut def, "control.count", -0.2).is_err());
    // An instance's value: clamped, then rounded.
    let def = counted().control(
        count_slider(ControlTarget::set("streaks.bursts[0].count").scaled(0.5, 0.0)).whole(),
    );
    for (v, held, count) in [
        (4.4, 4.0, 2),
        (4.5, 5.0, 3),
        (99.0, 32.0, 16),
        (-3.0, 0.0, 0),
    ] {
        let with = quick::with_values(&def, &ControlValues::new().slider("count", v)).unwrap();
        let ControlKind::Slider { value, .. } = with.controls[0].kind else {
            unreachable!()
        };
        assert_eq!(value, held, "{v}");
        let run = quick::running(
            &Arc::new(def.clone()),
            &ControlValues::new().slider("count", v),
        )
        .0;
        assert_eq!(run.emitters[0].bursts[0].count, count, "{v}");
    }
    // A slider that is not whole is as before.
    let plain = count_slider(ControlTarget::set("streaks.bursts[0].count").scaled(1.0, 0.0));
    assert_eq!(plain.held(2.6), 2.6);
    let mut d = counted().control(plain);
    param::set(&mut d, "control.count", 2.6).unwrap();
    assert_eq!(param::get(&d, "control.count"), Some(2.6));
}

// spec: SFX-272
#[test]
fn a_whole_slider_has_whole_numbers_and_is_data() {
    let bad = |c: Control| {
        let errors = param::validate(&counted().control(c)).unwrap_err();
        assert!(errors.iter().any(|e| e.path == "controls[0]"), "{errors:?}");
    };
    let t = || ControlTarget::set("streaks.bursts[0].count");
    bad(Control::slider("c", "C", (0.5, 4.0), 1.0)
        .target(t())
        .whole());
    bad(Control::slider("c", "C", (0.0, 4.5), 1.0)
        .target(t())
        .whole());
    bad(Control::slider("c", "C", (0.0, 4.0), 1.5)
        .target(t())
        .whole());
    bad(Control::color("c", "C", Vec3::ONE)
        .target(ControlTarget::set("effect.quick.color"))
        .whole());
    let mut off_value = Control::slider("c", "C", (0.0, 4.0), 1.0)
        .target(t())
        .whole();
    off_value.kind = ControlKind::Slider {
        min: 0.0,
        max: 4.0,
        default: 1.0,
        value: 2.25,
    };
    bad(off_value);
    // RON: left out when false, read back; Rust: always written.
    let plain = counted().control(count_slider(
        ControlTarget::set("streaks.bursts[0].count").scaled(1.0, 0.0),
    ));
    assert!(!to_ron(&plain).unwrap().contains("whole"));
    let whole = counted().control(
        count_slider(ControlTarget::set("streaks.bursts[0].count").scaled(1.0, 0.0)).whole(),
    );
    let ron = to_ron(&whole).unwrap();
    assert!(ron.contains("whole: true"), "{ron}");
    assert_eq!(from_ron(&ron).unwrap(), whole);
    assert!(simple_effects::codegen::to_rust(&whole).contains("whole: true,"));
    assert!(simple_effects::codegen::to_rust(&plain).contains("whole: false,"));
}

// spec: SFX-272
#[test]
fn turning_whole_on_rounds_a_sliders_numbers() {
    let c = Control::slider("c", "C", (0.4, 7.6), 2.5).with_whole(true);
    assert!(c.whole);
    assert_eq!(
        c.kind,
        ControlKind::Slider {
            min: 0.0,
            max: 8.0,
            default: 3.0,
            value: 3.0
        }
    );
    let off = c.with_whole(false);
    assert!(!off.whole);
    assert_eq!(off.kind, c.kind, "turned off, the numbers stay");
    let colour = Control::color("k", "K", Vec3::new(0.25, 0.5, 1.0));
    assert_eq!(colour.with_whole(true).kind, colour.kind);
}

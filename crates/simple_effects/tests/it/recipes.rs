//! Colour ramps, curve shapes, intent verbs, recipes and archetypes (spec docs/spec.md
//! SFX-312..SFX-315).

use simple_effects::glam::{Vec3, Vec4};
use simple_effects::recipe::{self, KnobValue};
use simple_effects::{
    Blend, Burst, EffectDef, EmitterDef, Field, Input, Prop, Shape, Trigger, TriggerEvent, intent,
    param, ramp,
};

// spec: SFX-312
#[test]
fn ramps_and_shapes_span_a_life() {
    let mut names: Vec<&str> = ramp::PALETTES
        .iter()
        .map(|p| p.name)
        .chain(ramp::PROFILES.iter().map(|p| p.name))
        .collect();
    let n = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), n, "names unique");
    for p in ramp::PALETTES {
        let t: Vec<f32> = p.keys.iter().map(|k| k.0).collect();
        assert_eq!((t[0], *t.last().unwrap()), (0.0, 1.0), "{}", p.name);
        assert!(t.windows(2).all(|w| w[0] < w[1]), "{}", p.name);
        assert!(
            p.keys
                .iter()
                .all(|(_, c)| (0.0..=1.0).contains(&c[3]) && c[..3].iter().all(|x| *x >= 0.0))
        );
        assert!(!p.description.is_empty());
    }
    for p in ramp::PROFILES {
        let t: Vec<f32> = p.keys.iter().map(|k| k.0).collect();
        assert_eq!((t[0], *t.last().unwrap()), (0.0, 1.0), "{}", p.name);
        assert!(t.windows(2).all(|w| w[0] < w[1]), "{}", p.name);
        assert!(p.keys.iter().all(|(_, v)| (0.0..=1.0).contains(v)));
    }
    let fire = ramp::palette("fire_cooling").unwrap();
    let Prop::Curve { input, curve } = fire.prop(0.5) else {
        panic!()
    };
    assert_eq!(input, Input::ParticleAgeNorm);
    assert_eq!(
        curve.keys()[0].value,
        Vec4::new(4.0, 2.5, 1.0, 1.0),
        "RGB halved, alpha kept"
    );
    let Prop::Curve { curve, .. } = ramp::profile("fade_out").unwrap().prop(3.0) else {
        panic!()
    };
    assert_eq!((curve.keys()[0].value, curve.keys()[1].value), (3.0, 0.0));
    assert!(ramp::palette("nope").is_none() && ramp::profile("nope").is_none());
}

fn sample() -> EffectDef {
    let mut e = EmitterDef::new("e");
    e.shape = Shape::sphere(0.5, false);
    e.speed = Prop::Const(2.0);
    e.lifetime = Prop::Const(1.5);
    e.per_distance = Prop::Const(4.0);
    e.fields.push(Field::Gravity(Vec3::new(0.0, -8.0, 0.0)));
    e.bursts.push(Burst {
        time: 0.25,
        count: 5,
        repeat: None,
        repeat_jitter: 0.0,
        count_jitter: 0.0,
    });
    let mut d = EffectDef::new("t");
    d.duration = Some(2.0);
    d.emitters.push(e);
    d
}

fn get(d: &EffectDef, path: &str) -> f32 {
    param::get(d, path).unwrap_or_else(|| panic!("{path}"))
}

// spec: SFX-313
#[test]
fn rescale_scales_lengths_only() {
    let d = sample();
    let r = intent::rescale(&d, 2.0).unwrap();
    assert_eq!(get(&r, "e.shape.radius"), 1.0);
    assert_eq!(get(&r, "e.speed"), 4.0);
    assert_eq!(get(&r, "e.fields[0].y"), -16.0);
    assert_eq!(get(&r, "e.per_distance"), 2.0);
    assert_eq!(get(&r, "e.size"), 2.0);
    // Times and counts stay.
    assert_eq!(get(&r, "e.lifetime"), 1.5);
    assert_eq!(get(&r, "effect.duration"), 2.0);
    assert_eq!(get(&r, "e.bursts[0].count"), 5.0);
    // Back again.
    let back = intent::rescale(&r, 0.5).unwrap();
    assert_eq!(get(&back, "e.shape.radius"), 0.5);
    assert!(intent::rescale(&d, 0.0).is_err());
    assert!(intent::rescale(&d, f32::NAN).is_err());
    assert_eq!(intent::length_power("lm"), Some(2));
    assert_eq!(intent::length_power("s"), None);
}

// spec: SFX-313
#[test]
fn retime_stretches_times_and_slows_rates() {
    let d = sample();
    let r = intent::retime(&d, 2.0).unwrap();
    assert_eq!(get(&r, "e.lifetime"), 3.0);
    assert_eq!(get(&r, "effect.duration"), 4.0);
    assert_eq!(get(&r, "e.bursts[0].time"), 0.5);
    assert_eq!(get(&r, "e.speed"), 1.0);
    assert_eq!(get(&r, "e.rate"), 5.0);
    assert_eq!(get(&r, "e.fields[0].y"), -2.0);
    // Lengths stay: the particles reach as far.
    assert_eq!(get(&r, "e.shape.radius"), 0.5);
    assert_eq!(get(&r, "e.per_distance"), 4.0);
    assert_eq!(intent::time_power("units/s²"), Some(-2));
    assert!(intent::retime(&d, -1.0).is_err());
}

/// `sample` with what a unit alone does not say: a size curve over seconds with slopes, a
/// radial field with and without an approach, a scrolling noise, an animated radius, a pixel
/// sized emitter and sliders of each mapping.
fn rich() -> EffectDef {
    use simple_effects::quick::{Control, ControlTarget};
    use simple_effects::{Animate, Curve, Key};
    let mut d = sample();
    let e = &mut d.emitters[0];
    e.size = Prop::Curve {
        input: Input::NodeAge,
        curve: Curve::new(vec![
            Key::hermite(0.0, 1.0, 0.0, 2.0),
            Key::hermite(0.1, 1.2, 2.0, 2.0),
            Key::hermite(0.3, 1.5, 1.0, 1.0),
            Key::hermite(1.0, 2.0, 0.0, 0.0),
        ]),
    };
    e.fields.push(Field::radial(Vec3::ZERO, 3.0, 2.0));
    let mut approach = Field::radial(Vec3::ZERO, 3.0, 2.0);
    if let Field::Radial { approach: a, .. } = &mut approach {
        *a = 2.0;
    }
    e.fields.push(approach);
    let mut noise = Field::noise(1.0, 2.0);
    if let Field::Noise { scroll, .. } = &mut noise {
        *scroll = Vec3::new(0.5, 0.0, 0.0);
    }
    e.fields.push(noise);
    e.animate.push(Animate {
        path: "shape.radius".into(),
        value: Prop::Const(0.8),
    });
    let mut px = EmitterDef::new("px");
    px.appearance.screen_size = true;
    px.size = Prop::Const(6.0);
    px.speed = Prop::Const(1.0);
    d.emitters.push(px);
    let mut reach = Control::slider("reach", "Reach", (1.0, 6.0), 2.0);
    reach.unit = "units".into();
    let mut t = ControlTarget::multiply("e.quick.size");
    t.scale = 0.5;
    reach.targets.push(t);
    let mut radius = Control::slider("radius", "Radius", (0.5, 3.0), 1.0);
    radius.unit = "units".into();
    let mut t = ControlTarget::set("e.shape.radius");
    t.offset = 0.1;
    radius.targets.push(t);
    let mut spin = Control::slider("spin", "Spin", (0.0, 2.0), 1.0);
    spin.unit = "turns/s".into();
    let mut t = ControlTarget::set("e.speed");
    t.scale = 2.0;
    spin.targets.push(t);
    let mut pace = Control::slider("pace", "Pace", (0.5, 2.0), 1.0);
    pace.targets.push(ControlTarget::divide("e.lifetime"));
    d.controls = vec![reach, radius, spin, pace];
    d
}

fn konst(p: &Prop<f32>) -> Option<f32> {
    match p {
        Prop::Const(v) => Some(*v),
        _ => None,
    }
}

// spec: SFX-313
#[test]
fn rescale_and_retime_follow_each_unit() {
    let d = rich();
    // Keys in seconds, stretched in order (a later key never holds an earlier one back).
    let r = intent::retime(&d, 4.0).unwrap();
    let Prop::Curve { curve, .. } = &r.emitters[0].size else {
        panic!()
    };
    let t: Vec<f32> = curve.keys().iter().map(|k| k.t).collect();
    assert_eq!(t, [0.0, 0.4, 1.2, 4.0]);
    // Slopes in units per second: a quarter as steep, the values kept.
    let slope = curve.keys()[1].tangents.unwrap();
    assert_eq!((slope.in_slope, slope.out_slope), (0.5, 0.5));
    assert_eq!(curve.keys()[1].value, 1.2);
    let r = intent::rescale(&d, 2.0).unwrap();
    let Prop::Curve { curve, .. } = &r.emitters[0].size else {
        panic!()
    };
    assert_eq!(curve.keys()[1].value, 2.4);
    assert_eq!(curve.keys()[1].tangents.unwrap().out_slope, 4.0);
    assert_eq!(curve.keys()[3].t, 1.0);
    // A radial field: an acceleration without an approach, a rate with one.
    let strength = |d: &EffectDef, i: usize| match &d.emitters[0].fields[i] {
        Field::Radial { strength, .. } => konst(strength).unwrap(),
        _ => panic!(),
    };
    assert_eq!((strength(&r, 1), strength(&r, 2)), (6.0, 3.0));
    let t = intent::retime(&d, 2.0).unwrap();
    assert_eq!((strength(&t, 1), strength(&t, 2)), (0.75, 1.5));
    // A noise's scroll is in its own units: kept by a rescale, slowed by a retime.
    let scroll = |d: &EffectDef| match &d.emitters[0].fields[3] {
        Field::Noise { scroll, .. } => scroll.x,
        _ => panic!(),
    };
    assert_eq!((scroll(&r), scroll(&t)), (0.5, 0.25));
    // An animated number in its number's unit.
    assert_eq!(konst(&r.emitters[0].animate[0].value), Some(1.6));
    assert_eq!(konst(&t.emitters[0].animate[0].value), Some(0.8));
    // A size in pixels is not a length of the world.
    assert_eq!(konst(&r.emitters[1].size), Some(6.0));
    assert_eq!(intent::length_power("per unit"), None);
    assert_eq!(intent::length_power("noise units/s"), None);
    assert_eq!(intent::time_power("turns/s"), Some(-1));
    assert_eq!(intent::time_power("s (0 = forever)"), Some(1));
}

// spec: SFX-313
#[test]
fn controls_follow_a_rescale_and_a_retime() {
    use simple_effects::quick::{self, ControlKind, ControlValues};
    let d = rich();
    let slider = |d: &EffectDef, name: &str| {
        let c = d.controls.iter().find(|c| c.name == name).unwrap();
        match c.kind {
            ControlKind::Slider { min, max, .. } => (min, max),
            _ => panic!(),
        }
    };
    let baked = |d: &EffectDef, name: &str, v: f32| {
        let with = quick::with_values(d, &ControlValues::new().slider(name, v))
            .unwrap_or_else(|| d.clone());
        quick::bake(&with).def
    };
    // Each target at any slider value is the old one at the same place of the slider, scaled
    // as its own unit says: a control applied after the change is the change applied after it.
    for (verb, f) in [
        ("rescale", 0.25f32),
        ("rescale", 4.0),
        ("retime", 0.5),
        ("retime", 3.0),
    ] {
        let go = |d: &EffectDef| match verb {
            "rescale" => intent::rescale(d, f),
            _ => intent::retime(d, f),
        };
        let new = go(&d).unwrap_or_else(|e| panic!("{verb} {f}: {e}"));
        for name in ["reach", "radius", "spin", "pace"] {
            let (lo, hi) = slider(&d, name);
            let (nlo, nhi) = slider(&new, name);
            for share in [0.0, 0.3, 1.0] {
                let want = go(&baked(&d, name, lo + share * (hi - lo))).unwrap();
                let got = baked(&new, name, nlo + share * (nhi - nlo));
                let (w, g) = (param::params(&want), param::params(&got));
                assert_eq!(w.len(), g.len());
                for (w, g) in w.iter().zip(&g) {
                    assert_eq!(w.path, g.path);
                    assert!(
                        (w.value - g.value).abs() <= 1e-4 * w.value.abs().max(1.0),
                        "{verb} {f} {name} at {share}: {} {} vs {}",
                        w.path,
                        g.value,
                        w.value
                    );
                }
            }
        }
    }
    // A slider in units reads in units: twice as big, twice the numbers.
    let r = intent::rescale(&d, 2.0).unwrap();
    assert_eq!(slider(&r, "reach"), (2.0, 12.0));
    assert_eq!(slider(&r, "pace"), (0.5, 2.0));
}

// spec: SFX-313
#[test]
fn loops_and_one_shots() {
    let d = sample();
    let l = intent::make_loop(&d);
    assert_eq!(l.duration, None);
    assert_eq!(
        l.emitters[0].bursts[0].repeat,
        Some(2.0),
        "the old duration"
    );
    let mut no_duration = d.clone();
    no_duration.duration = None;
    let l = intent::make_loop(&no_duration);
    assert_eq!(
        l.emitters[0].bursts[0].repeat,
        Some(1.5 + 0.25),
        "longest life and latest burst"
    );
    let mut kept = d.clone();
    kept.emitters[0].bursts[0].repeat = Some(0.3);
    assert_eq!(
        intent::make_loop(&kept).emitters[0].bursts[0].repeat,
        Some(0.3)
    );
    let o = intent::make_one_shot(&l, 3.0).unwrap();
    assert_eq!(o.duration, Some(3.0));
    assert!(intent::make_one_shot(&l, 0.0).is_err());
}

// spec: SFX-314
#[test]
fn a_recipe_with_knobs() {
    let mut base = EmitterDef::new("embers");
    base.trigger = Some(Trigger {
        parent: "x".into(),
        event: TriggerEvent::Birth,
        count: 1,
        every: 1,
    });
    let e = recipe::instantiate(
        &base,
        "motes",
        &[
            ("size".into(), KnobValue::Number(2.0)),
            ("density".into(), KnobValue::Number(0.5)),
            ("hue".into(), KnobValue::Number(30.0)),
            ("color".into(), KnobValue::Vec3(Vec3::new(0.2, 1.0, 0.4))),
            ("at".into(), KnobValue::Vec3(Vec3::Y)),
        ],
    )
    .unwrap();
    assert_eq!(e.name, "motes");
    assert!(e.trigger.is_none());
    assert_eq!(
        (e.quick.size, e.quick.density, e.quick.hue),
        (2.0, 0.5, 30.0)
    );
    assert_eq!(
        (e.quick.color, e.quick.color_strength),
        (Vec3::new(0.2, 1.0, 0.4), 1.0)
    );
    assert_eq!(e.offset, Vec3::Y);
    // Knobs multiply what the recipe has.
    let twice = recipe::instantiate(&e, "m", &[("size".into(), KnobValue::Number(2.0))]).unwrap();
    assert_eq!(twice.quick.size, 4.0);
    assert!(recipe::instantiate(&base, "m", &[("sise".into(), KnobValue::Number(2.0))]).is_err());
    assert!(
        recipe::instantiate(&base, "m", &[("size".into(), KnobValue::Vec3(Vec3::ONE))]).is_err()
    );
    assert!(recipe::instantiate(&base, "m", &[("at".into(), KnobValue::Number(1.0))]).is_err());
    let known: Vec<&str> = recipe::KNOBS.iter().map(|k| k.0).collect();
    assert_eq!(
        known,
        [
            "size",
            "density",
            "lifetime",
            "length",
            "brightness",
            "hue",
            "color",
            "at"
        ]
    );
}

fn fake(name: &str) -> Option<EmitterDef> {
    let mut e = EmitterDef::new(name);
    e.description = format!("the {name} recipe");
    if name.contains("smoke") {
        e.appearance.blend = Blend::Alpha;
    }
    e.bursts.push(Burst {
        time: 0.0,
        count: 3,
        repeat: None,
        repeat_jitter: 0.0,
        count_jitter: 0.0,
    });
    Some(e)
}

// spec: SFX-315
#[test]
fn archetypes_are_made_of_recipes_with_controls() {
    let impact = recipe::archetype("impact").unwrap();
    let d = recipe::build(impact, "hit", &fake, 1.0, None, None).unwrap();
    assert_eq!(d.name, "hit");
    assert_eq!(d.duration, Some(1.5));
    let names: Vec<&str> = d.emitters.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, impact.parts.iter().map(|p| p.1).collect::<Vec<_>>());
    let controls: Vec<&str> = d.controls.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(controls, ["color", "size", "amount"]);
    assert!(param::validate(&d).is_ok(), "{:?}", param::validate(&d));
    assert!(!d.description.is_empty() && !d.provenance.is_empty());
    assert_eq!(d.quick.color_strength, 0.0);
    // Coloured, bigger, longer.
    let d2 = recipe::build(
        impact,
        "hit",
        &fake,
        2.0,
        Some(3.0),
        Some(Vec3::new(1.0, 0.2, 0.1)),
    )
    .unwrap();
    assert_eq!(d2.duration, Some(3.0));
    assert_eq!(
        (d2.quick.color, d2.quick.color_strength),
        (Vec3::new(1.0, 0.2, 0.1), 1.0)
    );
    assert_eq!(get(&d2, "flash.size"), 2.0);
    // A loop: no duration, the bursts repeat.
    let aura = recipe::archetype("aura").unwrap();
    let a = recipe::build(aura, "a", &fake, 1.0, None, None).unwrap();
    assert_eq!(a.duration, None);
    assert!(
        a.emitters
            .iter()
            .all(|e| e.bursts.iter().all(|b| b.repeat == Some(1.5)))
    );
    assert_eq!(a.emitters[1].offset, Vec3::new(0.0, 0.8, 0.0));
    // A missing recipe.
    assert!(recipe::build(impact, "x", &|_| None, 1.0, None, None).is_err());
    assert!(recipe::archetype("nope").is_none());
    let mut names: Vec<&str> = recipe::ARCHETYPES.iter().map(|a| a.name).collect();
    names.sort();
    assert_eq!(
        names,
        [
            "area",
            "aura",
            "beam",
            "impact",
            "loop",
            "projectile",
            "trail"
        ]
    );
}

// spec: SFX-315
#[test]
fn paint_colours_what_glows() {
    let impact = recipe::archetype("impact").unwrap();
    let mut d = recipe::build(impact, "hit", &fake, 1.0, None, None).unwrap();
    let smoke_before = d.emitters[2].color.clone();
    recipe::paint(&mut d, ramp::palette("ice").unwrap());
    let Prop::Curve { input, curve } = &d.emitters[0].color else {
        panic!()
    };
    assert_eq!(*input, Input::ParticleAgeNorm);
    // The fake's colour peaks at 1, the ramp at 4.5: scaled to 1.
    let top = curve.keys()[0].value;
    assert!((top.x.max(top.y).max(top.z) - 1.0).abs() < 1e-6, "{top}");
    assert_eq!(
        d.emitters[2].color, smoke_before,
        "alpha-blended smoke kept"
    );
}

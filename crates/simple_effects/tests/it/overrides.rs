//! Per-instance control values (spec docs/spec.md SFX-232..SFX-234): an instance's own values
//! for its definition's controls against the definition that holds them, bit for bit; what a
//! change keeps and what starts afresh; the bakes instances share.

use proptest::prelude::*;
use simple_effects::glam::{Affine3A, Quat, Vec3, Vec4};
use simple_effects::quick::{self, bounds};
use simple_effects::{
    BakeCache, Burst, Control, ControlIssue, ControlIssueKind, ControlKind, ControlTarget,
    ControlValue, ControlValues, Curve, EffectDef, EffectInstance, EffectSpawn, EmitterDef,
    EmitterEvents, Field, Input, Inputs, LightDef, LightSpread, MAX_IDLE_BAKES, Prop, Shape,
    Simulation, SpawnOn, TriggerEvent, param,
};
use std::sync::Arc;

const STEP: f32 = 1.0 / 60.0;

/// Somewhere that is not the origin, turned and scaled, moving with `k`.
fn place(k: u32) -> Affine3A {
    Affine3A::from_scale_rotation_translation(
        Vec3::splat(1.5),
        Quat::from_rotation_y(0.7 + 0.01 * k as f32),
        Vec3::new(2.0 + 0.02 * k as f32, 1.0, -3.0),
    )
}

fn inputs() -> Inputs {
    Inputs {
        intensity: 0.7,
        lod: 0.9,
        ..Inputs::default()
    }
}

/// An impact-like effect with a bit of everything a control reaches: sparks with a rate over
/// the intensity, bursts, gravity and drag; a child that spawns where they die; a light on
/// them; events and a spawn rule. Controls: `power` (rate, speed, the bursts through the
/// density, the light), `tint` (the effect's colour), `size`.
fn impact() -> EffectDef {
    let mut sparks = EmitterDef::new("sparks")
        .shape(Shape::cone(0.4, 0.1))
        .rate(Prop::curve(
            Input::Intensity,
            Curve::linear(&[(0.0, 30.0), (1.0, 90.0)]),
        ))
        .capacity(500)
        .lifetime(0.9, 0.3)
        .speed(3.0, 0.4)
        .size(Prop::curve(
            Input::ParticleAgeNorm,
            Curve::linear(&[(0.0, 0.2), (1.0, 0.05)]),
        ))
        .color(Vec4::new(2.0, 1.0, 0.25, 1.0))
        .field(Field::Gravity(Vec3::new(0.0, -4.0, 0.0)))
        .field(Field::LinearDrag(0.4))
        .burst(Burst {
            time: 0.0,
            count: 9,
            ..Burst::default()
        })
        .burst(Burst {
            time: 0.2,
            count: 4,
            repeat: Some(0.3),
            ..Burst::default()
        });
    sparks.events = EmitterEvents {
        birth: false,
        death: true,
        burst: true,
    };
    sparks.spawn_effects = vec![EffectSpawn {
        on: SpawnOn::Death,
        effect: "puff".into(),
        every: 3,
        limit: 4,
    }];
    EffectDef::new("impact")
        .emitter(sparks)
        .emitter(
            EmitterDef::new("dust")
                .rate(0.0)
                .capacity(300)
                .lifetime(0.5, 0.2)
                .speed(0.3, 0.5)
                .color(Vec4::new(0.6, 0.5, 0.4, 0.5))
                .trigger("sparks", TriggerEvent::Death, 2),
        )
        .light(LightDef {
            spread: LightSpread::Particles { emitter: 0 },
            ..LightDef::default()
        })
        .control(
            Control::slider("power", "Power", (0.25, 4.0), 1.0)
                .target(ControlTarget::multiply("sparks.speed"))
                .target(ControlTarget::multiply("sparks.quick.density"))
                .target(ControlTarget::multiply("effect.quick.light")),
        )
        .control(
            Control::color("tint", "Tint", Vec3::ONE)
                .target(ControlTarget::set("effect.quick.color")),
        )
        .control(
            Control::slider("size", "Size", (0.1, 10.0), 1.0)
                .target(ControlTarget::multiply("effect.quick.size")),
        )
}

/// `impact` with those values set into its controls as an edit of the definition does.
fn holding(def: &EffectDef, power: f32, tint: Option<Vec3>) -> EffectDef {
    let mut def = def.clone();
    param::set(&mut def, "control.power", power).unwrap();
    if let Some(t) = tint {
        for (c, x) in ["r", "g", "b"].iter().zip(t.to_array()) {
            param::set(&mut def, &format!("control.tint.{c}"), x).unwrap();
        }
    }
    def
}

/// Everything an instance shows and keeps that a test can read, as bits: each batch's count
/// and floats, each pool, the lights, the events, the effect spawns, the ages.
fn bits(fx: &EffectInstance) -> Vec<Vec<u32>> {
    let f = |x: f32| x.to_bits();
    let v = |p: Vec3| [f(p.x), f(p.y), f(p.z)];
    let mut out = Vec::new();
    for (e, b) in fx.batches().iter().enumerate() {
        let mut row = vec![b.count];
        row.extend(b.data.iter().map(|x| x.to_bits()));
        let pool = fx.pool(e);
        for i in 0..pool.len() {
            row.extend([f(pool.age[i]), f(pool.lifetime[i]), pool.seed[i]]);
            row.extend([f(pool.rotation[i]), f(pool.spin[i]), pool.id[i] as u32]);
            row.extend(v(pool.position[i]));
            row.extend(v(pool.velocity[i]));
        }
        out.push(row);
    }
    out.push(
        fx.lights()
            .iter()
            .flat_map(|l| {
                let mut x = vec![f(l.intensity), f(l.range), f(l.radius)];
                x.extend(v(l.position));
                x.extend(v(l.color));
                x
            })
            .collect(),
    );
    out.push(
        fx.events()
            .iter()
            .flat_map(|ev| {
                let mut x = vec![ev.emitter as u32, ev.seed];
                x.extend(v(ev.position));
                x.extend(v(ev.velocity));
                x
            })
            .collect(),
    );
    out.push(
        fx.effect_spawns()
            .iter()
            .flat_map(|s| {
                let mut x = vec![s.emitter as u32, s.rule as u32, s.seed];
                x.extend(v(s.position));
                x
            })
            .collect(),
    );
    out.push(vec![
        f(fx.age()),
        f(fx.elapsed()),
        u32::from(fx.flashed()),
        fx.live() as u32,
    ]);
    out
}

/// Two instances are the same in all a test can read (not `==`: a batch packs each seed's
/// bits as a float, which may be a NaN's): their bits, what they run, their values and epoch.
#[track_caller]
fn assert_same(a: &EffectInstance, b: &EffectInstance) {
    assert_eq!(bits(a), bits(b));
    assert_eq!(a.running(), b.running());
    assert_eq!(a.def(), b.def());
    assert_eq!(a.controls(), b.controls());
    assert_eq!(a.targets(), b.targets());
    assert_eq!(
        (a.epoch(), a.seed(), a.gpu()),
        (b.epoch(), b.seed(), b.gpu())
    );
}

fn play(fx: &mut EffectInstance, from: u32, steps: u32) {
    for k in from..from + steps {
        fx.update(STEP, &inputs(), place(k));
    }
}

// spec: SFX-232
#[test]
fn values_are_kept_by_name_and_compared_by_their_bits() {
    let mut v = ControlValues::new();
    assert!(v.is_empty());
    assert_eq!(v, ControlValues::default());
    v.set("size", ControlValue::Slider(2.0));
    v.set("color", ControlValue::Color(Vec3::new(1.0, 0.5, 0.0)));
    v.set("amount", ControlValue::Slider(0.5));
    assert_eq!(v.len(), 3);
    // In name order, whatever the order they were set in.
    let names: Vec<&str> = v.iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["amount", "color", "size"]);
    assert_eq!(v.get("size"), Some(ControlValue::Slider(2.0)));
    assert_eq!(v.get("none"), None);
    // The builders set the same, a second value of a name replaces the first.
    let built = ControlValues::new()
        .slider("size", 7.0)
        .color("color", Vec3::new(1.0, 0.5, 0.0))
        .slider("amount", 0.5)
        .slider("size", 2.0);
    assert_eq!(built, v);
    assert_eq!(
        ControlValues::from_iter([("size", ControlValue::Slider(2.0))]),
        ControlValues::new().slider("size", 2.0)
    );
    assert_eq!(
        v.remove("color"),
        Some(ControlValue::Color(Vec3::new(1.0, 0.5, 0.0)))
    );
    assert_eq!(v.remove("color"), None);
    assert_eq!(v.len(), 2);
    // By bits: a NaN is itself, the two zeros differ, a number is no colour.
    assert_eq!(
        ControlValue::Slider(f32::NAN),
        ControlValue::Slider(f32::NAN)
    );
    assert_ne!(ControlValue::Slider(0.0), ControlValue::Slider(-0.0));
    assert_ne!(
        ControlValue::Slider(1.0),
        ControlValue::Color(Vec3::new(1.0, 0.0, 0.0))
    );
    assert_eq!(
        ControlValues::new().slider("x", f32::NAN),
        ControlValues::new().slider("x", f32::NAN)
    );
    assert_ne!(
        ControlValues::new().slider("x", 1.0),
        ControlValues::new().slider("x", 1.5)
    );
}

fn slider_value(def: &EffectDef, name: &str) -> f32 {
    match def.controls.iter().find(|c| c.name == name).unwrap().kind {
        ControlKind::Slider { value, .. } => value,
        ControlKind::Color { .. } => panic!("{name} is a colour"),
    }
}

fn color_value(def: &EffectDef, name: &str) -> Vec3 {
    match def.controls.iter().find(|c| c.name == name).unwrap().kind {
        ControlKind::Color { value, .. } => value,
        ControlKind::Slider { .. } => panic!("{name} is a slider"),
    }
}

// spec: SFX-232
#[test]
fn with_values_sets_clamps_and_leaves_the_rest() {
    let def = impact();
    // A value in the range, as given.
    let out = quick::with_values(&def, &ControlValues::new().slider("power", 2.5)).unwrap();
    assert_eq!(slider_value(&out, "power"), 2.5);
    // Everything else is the definition's: the other controls, the default, range and targets.
    let mut expect = def.clone();
    expect.controls[0].kind = ControlKind::Slider {
        min: 0.25,
        max: 4.0,
        default: 1.0,
        value: 2.5,
    };
    assert_eq!(out, expect);
    // Outside the range: clamped into it (power is 0.25..=4).
    for (given, held) in [
        (9.0, 4.0),
        (-1.0, 0.25),
        (0.25, 0.25),
        (4.0, 4.0),
        (f32::MAX, 4.0),
    ] {
        let out = quick::with_values(&def, &ControlValues::new().slider("power", given)).unwrap();
        assert_eq!(slider_value(&out, "power"), held, "{given}");
    }
    // A colour: each component into the colour modifier's bounds.
    assert_eq!(bounds::COLOR, (0.0, 100.0));
    let out = quick::with_values(
        &def,
        &ControlValues::new().color("tint", Vec3::new(-0.5, 0.25, 250.0)),
    )
    .unwrap();
    assert_eq!(color_value(&out, "tint"), Vec3::new(0.0, 0.25, 100.0));
    // Several at once.
    let out = quick::with_values(
        &def,
        &ControlValues::new()
            .slider("power", 3.0)
            .slider("size", 0.5)
            .color("tint", Vec3::new(0.0, 1.0, 0.0)),
    )
    .unwrap();
    assert_eq!(slider_value(&out, "power"), 3.0);
    assert_eq!(slider_value(&out, "size"), 0.5);
    assert_eq!(color_value(&out, "tint"), Vec3::new(0.0, 1.0, 0.0));
}

// spec: SFX-232
#[test]
fn a_value_that_does_nothing_is_reported_and_changes_nothing() {
    let def = impact();
    let issue = |name: &str, kind| ControlIssue {
        name: name.to_string(),
        kind,
    };
    // Nothing to report, nothing changed.
    assert_eq!(quick::with_values(&def, &ControlValues::new()), None);
    assert!(quick::value_issues(&def, &ControlValues::new()).is_empty());
    // The definition's own values, bit for bit: nothing changes.
    let own = ControlValues::new()
        .slider("power", 1.0)
        .color("tint", Vec3::ONE);
    assert_eq!(quick::with_values(&def, &own), None);
    assert!(quick::value_issues(&def, &own).is_empty());
    // Unknown, of the other kind, not finite: each reported, in name order, none applied.
    let bad = ControlValues::new()
        .slider("surface", 1.0)
        .color("power", Vec3::ONE)
        .slider("tint", 0.5)
        .slider("size", f32::NAN)
        .color("zz", Vec3::splat(f32::INFINITY));
    assert_eq!(quick::with_values(&def, &bad), None);
    assert_eq!(
        quick::value_issues(&def, &bad),
        vec![
            issue("power", ControlIssueKind::WrongKind),
            issue("size", ControlIssueKind::NotFinite),
            issue("surface", ControlIssueKind::Unknown),
            issue("tint", ControlIssueKind::WrongKind),
            issue("zz", ControlIssueKind::Unknown),
        ]
    );
    // A colour with one component not finite is not finite.
    let nan = ControlValues::new().color("tint", Vec3::new(1.0, f32::NAN, 0.0));
    assert_eq!(quick::with_values(&def, &nan), None);
    assert_eq!(
        quick::value_issues(&def, &nan),
        vec![issue("tint", ControlIssueKind::NotFinite)]
    );
    // The good values among bad ones apply.
    let mixed = ControlValues::new()
        .slider("power", 2.0)
        .slider("surface", 1.0)
        .slider("size", f32::NAN);
    let out = quick::with_values(&def, &mixed).unwrap();
    assert_eq!(slider_value(&out, "power"), 2.0);
    assert_eq!(slider_value(&out, "size"), 1.0);
    assert_eq!(quick::value_issues(&def, &mixed).len(), 2);
    // Each says what is wrong, naming the control.
    for i in quick::value_issues(&def, &bad) {
        assert!(i.to_string().contains(&format!("`{}`", i.name)), "{i}");
    }
    // A definition whose range does not rise (validate reports it) does not panic.
    let mut odd = def.clone();
    odd.controls[0].kind = ControlKind::Slider {
        min: 4.0,
        max: 0.25,
        default: 1.0,
        value: 1.0,
    };
    let _ = quick::with_values(&odd, &ControlValues::new().slider("power", 2.0));
}

// spec: SFX-232, SFX-012
#[test]
fn an_instance_with_values_is_the_instance_of_the_definition_holding_them() {
    let def = Arc::new(impact());
    let tint = Vec3::new(0.2, 1.0, 0.3);
    for (seed, power) in [(1u64, 2.5f32), (7, 0.25), (99, 4.0)] {
        let values = ControlValues::new()
            .slider("power", power)
            .color("tint", tint);
        let mut fx = EffectInstance::with_controls(def.clone(), seed, values.clone());
        let mut twin = EffectInstance::new(Arc::new(holding(&def, power, Some(tint))), seed);
        // The definition as given is the shared one; the values are kept; it runs the twin's.
        assert!(Arc::ptr_eq(fx.def(), &def));
        assert_eq!(fx.controls(), &values);
        assert_eq!(fx.running(), twin.running());
        assert!(fx.running().controls.is_empty(), "baked");
        let mut seen = (0, 0);
        for k in 0..150 {
            fx.update(STEP, &inputs(), place(k));
            twin.update(STEP, &inputs(), place(k));
            assert_eq!(
                bits(&fx),
                bits(&twin),
                "seed {seed} power {power} update {k}"
            );
            seen.0 += fx.events().len();
            seen.1 += fx.effect_spawns().len();
        }
        assert!(fx.live() > 20, "something ran");
        assert!(!fx.lights().is_empty());
        assert!(
            seen.0 > 0 && seen.1 > 0,
            "events and effect spawns were compared: {seen:?}"
        );
    }
    // The values do something: another power is another run.
    let mut a =
        EffectInstance::with_controls(def.clone(), 1, ControlValues::new().slider("power", 3.0));
    let mut b = EffectInstance::new(def.clone(), 1);
    play(&mut a, 0, 60);
    play(&mut b, 0, 60);
    assert_ne!(bits(&a), bits(&b));
}

// spec: SFX-232
#[test]
fn a_value_outside_its_range_runs_as_the_clamped_one() {
    let def = Arc::new(impact());
    let mut fx =
        EffectInstance::with_controls(def.clone(), 5, ControlValues::new().slider("power", 50.0));
    let mut twin = EffectInstance::new(Arc::new(holding(&def, 4.0, None)), 5);
    for k in 0..60 {
        fx.update(STEP, &inputs(), place(k));
        twin.update(STEP, &inputs(), place(k));
        assert_eq!(bits(&fx), bits(&twin), "update {k}");
    }
    // The values are kept as given.
    assert_eq!(fx.controls().get("power"), Some(ControlValue::Slider(50.0)));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    // spec: SFX-232, SFX-012
    #[test]
    fn any_values_run_as_the_definition_holding_them(
        power in 0.25f32..4.0,
        r in 0.0f32..2.0,
        g in 0.0f32..2.0,
        b in 0.0f32..2.0,
        seed in 0u64..1000,
        steps in 1u32..80,
    ) {
        let def = Arc::new(impact());
        let tint = Vec3::new(r, g, b);
        let values = ControlValues::new().slider("power", power).color("tint", tint);
        let mut fx = EffectInstance::with_controls(def.clone(), seed, values);
        let mut twin = EffectInstance::new(Arc::new(holding(&def, power, Some(tint))), seed);
        play(&mut fx, 0, steps);
        play(&mut twin, 0, steps);
        prop_assert_eq!(bits(&fx), bits(&twin));
    }
}

// spec: SFX-232
#[test]
fn without_values_it_is_the_instance_of_before() {
    // A plain definition (its controls at their defaults): it runs the definition itself.
    let def = Arc::new(impact());
    let mut plain = EffectInstance::new(def.clone(), 3);
    let mut none = EffectInstance::with_controls(def.clone(), 3, ControlValues::new());
    assert_same(&plain, &none);
    assert!(Arc::ptr_eq(none.running(), &def));
    assert!(none.controls().is_empty());
    // Values that do nothing (the definition's own, unknown ones): the same run.
    let idle = ControlValues::new()
        .slider("power", 1.0)
        .slider("surface", 2.0)
        .color("size", Vec3::ONE);
    let mut same = EffectInstance::with_controls(def.clone(), 3, idle);
    assert!(Arc::ptr_eq(same.running(), &def));
    for k in 0..90 {
        plain.update(STEP, &inputs(), place(k));
        none.update(STEP, &inputs(), place(k));
        same.update(STEP, &inputs(), place(k));
        assert_same(&plain, &none);
        assert_eq!(bits(&plain), bits(&same), "update {k}");
    }
    // A definition with a control off its default: `new` runs its bake, as before.
    let held = Arc::new(holding(&def, 2.0, None));
    let a = EffectInstance::new(held.clone(), 3);
    let b = EffectInstance::with_controls(held.clone(), 3, ControlValues::new());
    assert_same(&a, &b);
    assert_eq!(**a.running(), quick::bake(&held).def);
}

// spec: SFX-232
#[test]
fn two_instances_of_one_definition_run_with_different_values_at_once() {
    let def = Arc::new(impact());
    let red = Vec3::new(1.0, 0.1, 0.1);
    let blue = Vec3::new(0.1, 0.2, 1.0);
    let mut a = EffectInstance::with_controls(
        def.clone(),
        4,
        ControlValues::new().color("tint", red).slider("power", 0.5),
    );
    let mut b = EffectInstance::with_controls(
        def.clone(),
        4,
        ControlValues::new()
            .color("tint", blue)
            .slider("power", 3.0),
    );
    let mut twin_a = EffectInstance::new(Arc::new(holding(&def, 0.5, Some(red))), 4);
    let mut twin_b = EffectInstance::new(Arc::new(holding(&def, 3.0, Some(blue))), 4);
    assert!(Arc::ptr_eq(a.def(), b.def()), "one shared definition");
    for k in 0..90 {
        // Interleaved: neither reads the other.
        a.update(STEP, &inputs(), place(k));
        b.update(STEP, &inputs(), place(k));
        twin_b.update(STEP, &inputs(), place(k));
        twin_a.update(STEP, &inputs(), place(k));
        assert_eq!(bits(&a), bits(&twin_a), "update {k}");
        assert_eq!(bits(&b), bits(&twin_b), "update {k}");
    }
    // Each in its colour: the sparks' packed colour has the tint's hue at the key's peak
    // (SFX-063: 2.0, the authored colour's largest channel).
    let colour = |fx: &EffectInstance| {
        let p = fx.batches()[0].particle(0);
        Vec3::new(p[8], p[9], p[10])
    };
    assert_eq!(colour(&a), red * 2.0);
    assert_eq!(colour(&b), blue * 2.0);
    // The definition is untouched.
    assert_eq!(*def, impact());
}

// spec: SFX-233
#[test]
fn other_values_are_taken_as_a_definition_of_the_same_layout() {
    let def = Arc::new(impact());
    let green = Vec3::new(0.1, 1.0, 0.2);
    let mut fx = EffectInstance::new(def.clone(), 11);
    let mut twin = EffectInstance::new(def.clone(), 11);
    play(&mut fx, 0, 40);
    play(&mut twin, 0, 40);
    let before = fx.clone();
    let values = ControlValues::new()
        .slider("power", 3.0)
        .color("tint", green);
    assert!(fx.set_controls(values.clone()), "kept");
    assert!(twin.set_def(Arc::new(holding(&def, 3.0, Some(green)))));
    // The particles, generators, age and last frame stay.
    assert_eq!(fx.controls(), &values);
    assert_eq!(fx.epoch(), before.epoch());
    assert_eq!(fx.age(), before.age());
    for e in 0..2 {
        assert_eq!(fx.pool(e), before.pool(e), "emitter {e}");
    }
    assert!(fx.live() > 20);
    assert!(Arc::ptr_eq(fx.def(), &def));
    assert_eq!(fx.running(), twin.running());
    // From the next update on: exactly the instance that took that definition.
    let old: Vec<u32> = (0..before.pool(0).len())
        .map(|i| before.pool(0).seed[i])
        .collect();
    for k in 40..130 {
        fx.update(STEP, &inputs(), place(k));
        twin.update(STEP, &inputs(), place(k));
        assert_eq!(bits(&fx), bits(&twin), "update {k}");
        if k == 40 {
            // That update flashes, and a particle born before the change is drawn in the
            // new colour at once (its seed says it is an old one).
            assert!(fx.flashed());
            let p = fx.batches()[0].particle(0);
            assert!(old.contains(&p[15].to_bits()));
            assert_eq!(Vec3::new(p[8], p[9], p[10]), green * 2.0);
        }
    }
    // What a particle drew at its birth stays its own: the old particles kept their
    // lifetimes and seeds through the change (the pools above), while the unchanged
    // instance runs on differently.
    let mut plain = before.clone();
    play(&mut plain, 40, 90);
    assert_ne!(bits(&plain), bits(&fx));
}

// spec: SFX-233
#[test]
fn the_values_it_has_change_nothing() {
    let def = Arc::new(impact());
    let values = ControlValues::new().slider("power", 2.0);
    let mut fx = EffectInstance::with_controls(def.clone(), 2, values.clone());
    play(&mut fx, 0, 30);
    let mut same = fx.clone();
    assert!(same.set_controls(values.clone()));
    assert_same(&same, &fx);
    assert!(Arc::ptr_eq(same.running(), fx.running()), "no bake");
    // The next update does not flash for it: it is the update of the instance left alone.
    let mut alone = fx.clone();
    for k in 30..40 {
        same.update(STEP, &inputs(), place(k));
        alone.update(STEP, &inputs(), place(k));
        assert_same(&same, &alone);
        assert_eq!(same.flashed(), alone.flashed());
    }
    // No values on an instance without: the same.
    let mut none = EffectInstance::new(def.clone(), 2);
    play(&mut none, 0, 10);
    let kept = none.clone();
    assert!(none.set_controls(ControlValues::new()));
    assert_same(&none, &kept);
    // Other values that amount to the same (an unknown name) are still taken as a change.
    assert!(none.set_controls(ControlValues::new().slider("surface", 1.0)));
    assert!(
        Arc::ptr_eq(none.running(), &def),
        "still the definition itself"
    );
}

/// A GPU emitter whose `tinted` control turns on its palette, which only the CPU draws.
fn gpu_or_not() -> EffectDef {
    let mut e = EmitterDef::new("motes")
        .rate(60.0)
        .capacity(200)
        .lifetime(1.0, 0.0)
        .simulation(Simulation::Gpu);
    e.palette.amount = 0.0;
    EffectDef::new("gpu_or_not").emitter(e).control(
        Control::slider("tinted", "Tinted", (0.0, 1.0), 0.0)
            .target(ControlTarget::set("motes.palette.amount")),
    )
}

// spec: SFX-233
#[test]
fn values_that_move_an_emitter_between_the_gpu_and_the_cpu_start_afresh() {
    let def = Arc::new(gpu_or_not());
    assert!(simple_effects::gpu::effective(&def, 0));
    let mut fx = EffectInstance::new(def.clone(), 8);
    fx.set_gpu(true);
    fx.set_targets([Some(Vec3::X), None, None, None]);
    play(&mut fx, 0, 30);
    assert!(fx.on_gpu(0));
    assert!(fx.live() > 0);
    let epoch = fx.epoch();
    // A value that keeps it on the GPU: kept.
    assert!(fx.set_controls(ControlValues::new().slider("tinted", 0.0)));
    assert!(fx.live() > 0);
    // The palette on: only the CPU draws it, so the instance starts afresh.
    let values = ControlValues::new().slider("tinted", 1.0);
    assert!(!fx.set_controls(values.clone()), "afresh");
    assert_eq!(fx.live(), 0);
    assert_eq!(fx.age(), 0.0);
    assert_eq!(fx.epoch(), epoch + 1);
    assert!(!fx.on_gpu(0));
    // What stays through a new start: the seed, the backend, the values, the targets.
    assert_eq!(fx.seed(), 8);
    assert!(fx.gpu());
    assert_eq!(fx.controls(), &values);
    assert_eq!(fx.targets()[0], Some(Vec3::X));
    // It is the fresh instance with those values.
    let mut fresh = EffectInstance::with_controls(def.clone(), 8, values);
    fresh.set_gpu(true);
    fresh.set_targets([Some(Vec3::X), None, None, None]);
    play(&mut fx, 0, 20);
    play(&mut fresh, 0, 20);
    assert_eq!(bits(&fx), bits(&fresh));
    assert!(!fx.pool(0).is_empty(), "on the CPU now");
    // And back.
    assert!(!fx.set_controls(ControlValues::new()));
    assert_eq!(fx.epoch(), epoch + 2);
}

// spec: SFX-233
#[test]
fn the_values_stay_through_a_restart_and_a_new_definition() {
    let def = Arc::new(impact());
    let values = ControlValues::new()
        .slider("power", 2.0)
        .slider("size", 3.0);
    let mut fx = EffectInstance::with_controls(def.clone(), 6, values.clone());
    play(&mut fx, 0, 30);
    let run = fx.running().clone();
    // A restart: the fresh instance with the values, running the same bake.
    fx.restart();
    assert_eq!(fx.controls(), &values);
    assert!(Arc::ptr_eq(fx.running(), &run));
    let mut fresh = EffectInstance::with_controls(def.clone(), 6, values.clone());
    play(&mut fx, 0, 30);
    play(&mut fresh, 0, 30);
    assert_eq!(bits(&fx), bits(&fresh));
    assert_eq!(fx.epoch(), 1);
    // A new definition of the same layout (a faster rate): taken with the values.
    let mut edited = impact();
    edited.emitters[0].lifetime = Prop::Const(0.4);
    let edited = Arc::new(edited);
    assert!(fx.set_def(edited.clone()));
    assert_eq!(fx.controls(), &values);
    let mut held = (*edited).clone();
    param::set(&mut held, "control.power", 2.0).unwrap();
    param::set(&mut held, "control.size", 3.0).unwrap();
    assert_eq!(**fx.running(), quick::bake(&held).def);
    // A definition without the `size` control: that value does nothing while it lacks it.
    let mut fewer = impact();
    fewer.controls.retain(|c| c.name != "size");
    let fewer = Arc::new(fewer);
    assert!(fx.set_def(fewer.clone()));
    assert_eq!(fx.controls(), &values, "kept all the same");
    let mut held = (*fewer).clone();
    param::set(&mut held, "control.power", 2.0).unwrap();
    assert_eq!(**fx.running(), quick::bake(&held).def);
    // A definition that has it again: it applies again.
    assert!(fx.set_def(def.clone()));
    assert!(Arc::ptr_eq(fx.running(), &run) || **fx.running() == *run);
    // A definition of another layout: afresh, with the values.
    let mut bigger = impact();
    bigger.emitters[0].capacity = 900;
    let bigger = Arc::new(bigger);
    assert!(!fx.set_def(bigger.clone()));
    assert_eq!(fx.controls(), &values);
    let fresh = EffectInstance::with_controls(bigger, 6, values);
    assert_eq!(fx.running(), fresh.running());
    assert_eq!(fx.live(), 0);
}

// spec: SFX-234
#[test]
fn equal_values_of_one_definition_share_one_bake() {
    let def = Arc::new(impact());
    let mut cache = BakeCache::new();
    assert!(cache.is_empty());
    let hot = ControlValues::new().slider("power", 3.0);
    let cold = ControlValues::new().slider("power", 0.5);
    let (a, scale_a) = cache.get(&def, &hot);
    let (b, scale_b) = cache.get(&def, &hot.clone());
    let (c, _) = cache.get(&def, &cold);
    assert!(Arc::ptr_eq(&a, &b), "one bake for equal values");
    assert!(!Arc::ptr_eq(&a, &c));
    assert_eq!(scale_a, scale_b);
    assert_eq!((cache.len(), cache.bakes()), (2, 2));
    // What it hands out is what an instance bakes for itself.
    let (run, scale) = quick::running(&def, &hot);
    assert_eq!((&*a, &scale_a), (&*run, &scale));
    assert_eq!(scale_a, vec![3.0, 1.0], "the density on the sparks' bursts");
    // Nothing to bake: the definition's own Arc, no entry.
    let (d, ones) = cache.get(&def, &ControlValues::new());
    assert!(Arc::ptr_eq(&d, &def));
    assert_eq!(ones, vec![1.0, 1.0]);
    let (d, _) = cache.get(&def, &ControlValues::new().slider("nothing", 1.0));
    assert!(Arc::ptr_eq(&d, &def));
    let (d, _) = cache.get(&def, &ControlValues::new().slider("power", 1.0));
    assert!(Arc::ptr_eq(&d, &def));
    assert_eq!((cache.len(), cache.bakes()), (2, 2));
    // A definition that bakes without values (a control off its default) is shared too, and
    // values that change nothing find that bake.
    let held = Arc::new(holding(&def, 2.0, None));
    let (e, _) = cache.get(&held, &ControlValues::new());
    let (f, _) = cache.get(&held, &ControlValues::new());
    let (g, _) = cache.get(&held, &ControlValues::new().slider("nothing", 1.0));
    assert!(Arc::ptr_eq(&e, &f) && Arc::ptr_eq(&e, &g));
    assert_eq!(*e, quick::bake(&held).def);
    assert_eq!((cache.len(), cache.bakes()), (3, 3));
    // The same content under another Arc is another definition (a reloaded file).
    let again = Arc::new(impact());
    let (h, _) = cache.get(&again, &hot);
    assert!(!Arc::ptr_eq(&h, &a));
    assert_eq!(*h, *a);
    assert_eq!(cache.bakes(), 4);
}

// spec: SFX-234
#[test]
fn an_instance_made_through_the_cache_is_the_instance_made_without() {
    let def = Arc::new(impact());
    let mut cache = BakeCache::new();
    let values = ControlValues::new()
        .slider("power", 2.0)
        .color("tint", Vec3::new(1.0, 0.2, 0.2));
    let mut own = EffectInstance::with_controls(def.clone(), 9, values.clone());
    let mut shared = EffectInstance::with_controls_in(def.clone(), 9, values.clone(), &mut cache);
    let other = EffectInstance::with_controls_in(def.clone(), 10, values.clone(), &mut cache);
    assert_same(&own, &shared);
    assert!(Arc::ptr_eq(shared.running(), other.running()), "shared");
    assert!(!Arc::ptr_eq(shared.running(), own.running()));
    assert_eq!(cache.bakes(), 1);
    play(&mut own, 0, 40);
    play(&mut shared, 0, 40);
    assert_same(&own, &shared);
    // Other values.
    let next = ControlValues::new().slider("power", 0.5);
    assert_eq!(
        own.set_controls(next.clone()),
        shared.set_controls_in(next.clone(), &mut cache)
    );
    play(&mut own, 40, 40);
    play(&mut shared, 40, 40);
    assert_same(&own, &shared);
    // The values it has: no bake asked for.
    let bakes = cache.bakes();
    assert!(shared.set_controls_in(next.clone(), &mut cache));
    assert_eq!(cache.bakes(), bakes);
    // Another definition.
    let mut edited = impact();
    edited.emitters[0].lifetime = Prop::Const(0.4);
    let edited = Arc::new(edited);
    assert_eq!(
        own.set_def(edited.clone()),
        shared.set_def_in(edited.clone(), &mut cache)
    );
    play(&mut own, 80, 40);
    play(&mut shared, 80, 40);
    assert_same(&own, &shared);
    // And a restart runs the bake it has.
    let run = shared.running().clone();
    shared.restart();
    own.restart();
    assert!(Arc::ptr_eq(shared.running(), &run));
    assert_same(&own, &shared);
}

// spec: SFX-234
#[test]
fn the_cache_keeps_what_runs_and_a_few_that_just_ran() {
    assert_eq!(MAX_IDLE_BAKES, 64);
    let def = Arc::new(impact());
    let mut cache = BakeCache::new();
    let values = |k: usize| ControlValues::new().slider("power", 1.5 + 0.01 * k as f32);
    // A hundred running instances, each with its own values: every bake stays.
    let running: Vec<EffectInstance> = (0..100)
        .map(|k| EffectInstance::with_controls_in(def.clone(), k as u64, values(k), &mut cache))
        .collect();
    assert_eq!((cache.len(), cache.bakes()), (100, 100));
    for (k, fx) in running.iter().enumerate() {
        let (run, _) = cache.get(&def, &values(k));
        assert!(Arc::ptr_eq(&run, fx.running()), "{k}");
    }
    assert_eq!(cache.bakes(), 100, "all found");
    // They end: nothing runs those bakes any more. The next misses keep the 64 used last.
    drop(running);
    assert_eq!(cache.len(), 100, "dropped at a miss, not before");
    let _ = cache.get(&def, &values(1000));
    assert_eq!(cache.len(), MAX_IDLE_BAKES + 1);
    assert_eq!(cache.bakes(), 101);
    // The ones used last are still there (no new bake), the oldest are made again.
    let _ = cache.get(&def, &values(99));
    let _ = cache.get(&def, &values(70));
    assert_eq!(cache.bakes(), 101);
    let _ = cache.get(&def, &values(0));
    assert_eq!(cache.bakes(), 102);
    // A bake that an instance runs is never dropped, however many idle ones come after.
    let keeper = EffectInstance::with_controls_in(def.clone(), 1, values(2000), &mut cache);
    for k in 3000..3100 {
        let _ = cache.get(&def, &values(k));
    }
    let bakes = cache.bakes();
    let (run, _) = cache.get(&def, &values(2000));
    assert!(Arc::ptr_eq(&run, keeper.running()));
    assert_eq!(cache.bakes(), bakes);
    assert!(cache.len() <= MAX_IDLE_BAKES + 2);
}

// spec: SFX-234
#[test]
fn a_replaced_definition_is_let_go() {
    let mut cache = BakeCache::new();
    let old = Arc::new(impact());
    let watch = Arc::downgrade(&old);
    let hot = ControlValues::new().slider("power", 3.0);
    let fx = EffectInstance::with_controls_in(old.clone(), 1, hot.clone(), &mut cache);
    drop(old);
    assert!(watch.upgrade().is_some(), "the instance runs it");
    drop(fx);
    // Its entry goes once enough newer ones were asked for.
    let new = Arc::new(impact());
    for k in 0..=MAX_IDLE_BAKES + 1 {
        let _ = cache.get(
            &new,
            &ControlValues::new().slider("power", 2.0 + 0.01 * k as f32),
        );
    }
    assert!(watch.upgrade().is_none(), "let go");
}

// spec: SFX-233
#[test]
fn other_values_build_a_gpu_emitter_s_tables_anew_and_play_no_prewarm_again() {
    // A GPU emitter with a control on its size (a table row), prewarmed half a second.
    let e = EmitterDef::new("motes")
        .rate(60.0)
        .capacity(200)
        .lifetime(1.0, 0.0)
        .size(Prop::curve(
            Input::ParticleAgeNorm,
            Curve::linear(&[(0.0, 0.2), (1.0, 0.05)]),
        ))
        .simulation(Simulation::Gpu);
    let mut def = EffectDef::new("motes").emitter(e).control(
        Control::slider("size", "Size", (0.1, 10.0), 1.0)
            .target(ControlTarget::multiply("effect.quick.size")),
    );
    def.prewarm = 0.5;
    let def = Arc::new(def);
    let mut fx = EffectInstance::new(def.clone(), 3);
    fx.set_gpu(true);
    play(&mut fx, 0, 20);
    let (age, live) = (fx.age(), fx.live());
    assert!(age > 0.5 + 19.0 * STEP, "prewarmed once: {age}");
    let frame = fx.gpu_frame(0).unwrap();
    let (version, tables) = (frame.tables_version, frame.tables.clone());
    assert!(
        fx.set_controls(ControlValues::new().slider("size", 3.0)),
        "kept"
    );
    fx.update(STEP, &inputs(), place(20));
    // The tables of the new values (the size row three times as large), the slots kept.
    let frame = fx.gpu_frame(0).unwrap();
    assert_eq!(frame.tables_version, version + 1);
    assert_ne!(*frame.tables, tables);
    assert!(!frame.reset, "the particles stay");
    assert!(fx.live() + 2 > live);
    // No prewarm again: the age went on by one step.
    assert!(
        (fx.age() - age - STEP).abs() < 1e-5,
        "{} after {age}",
        fx.age()
    );
    // The values it has: no new tables.
    assert!(fx.set_controls(ControlValues::new().slider("size", 3.0)));
    fx.update(STEP, &inputs(), place(21));
    assert_eq!(fx.gpu_frame(0).unwrap().tables_version, version + 1);
}

// spec: SFX-232
#[test]
fn a_value_is_kept_bit_for_bit_inside_its_range() {
    // A negative zero inside a range that starts at zero stays one (it is not below 0).
    let def = EffectDef::new("z").emitter(EmitterDef::new("e")).control(
        Control::slider("x", "X", (0.0, 1.0), 0.5).target(ControlTarget::set("e.offset.x")),
    );
    let out = quick::with_values(&def, &ControlValues::new().slider("x", -0.0)).unwrap();
    assert_eq!(slider_value(&out, "x").to_bits(), (-0.0f32).to_bits());
    let out = quick::with_values(&def, &ControlValues::new().slider("x", 0.0)).unwrap();
    assert_eq!(slider_value(&out, "x").to_bits(), 0.0f32.to_bits());
    // A colour's components likewise.
    let tinted = def.clone().control(
        Control::color("c", "C", Vec3::ONE).target(ControlTarget::set("effect.quick.color")),
    );
    let out = quick::with_values(
        &tinted,
        &ControlValues::new().color("c", Vec3::new(-0.0, 0.25, 100.0)),
    )
    .unwrap();
    let c = color_value(&out, "c");
    assert_eq!(c.x.to_bits(), (-0.0f32).to_bits());
    assert_eq!((c.y, c.z), (0.25, 100.0));
}

// spec: SFX-234, SFX-066
#[test]
fn a_target_set_in_one_walk_is_get_then_set() {
    let def = impact();
    for (path, map) in [
        ("sparks.speed", ControlTarget::multiply("sparks.speed")),
        (
            "sparks.lifetime_jitter",
            ControlTarget::divide("sparks.lifetime_jitter"),
        ),
        (
            "effect.quick.size",
            ControlTarget::set("effect.quick.size").scaled(2.0, 0.5),
        ),
    ] {
        let mut one = def.clone();
        let mut two = def.clone();
        let current = param::get(&two, path).unwrap();
        // `get` is what `params` lists there.
        let listed = param::params(&two)
            .into_iter()
            .find(|p| p.path == path)
            .unwrap();
        assert_eq!(current.to_bits(), listed.value.to_bits(), "{path}");
        let a = param::set_by(&mut one, path, &|x| map.map(x, 1.75));
        let b = param::set(&mut two, path, map.map(current, 1.75));
        assert_eq!(a, b, "{path}");
        assert_eq!(one, two, "{path}");
        assert_ne!(one, def, "{path}");
    }
    // An unknown path: an error, nothing called, nothing changed; a refused value likewise.
    let mut same = def.clone();
    assert!(param::set_by(&mut same, "sparks.nope", &|_| panic!("not called")).is_err());
    assert!(param::set_by(&mut same, "effect.quick.size", &|_| f32::NAN).is_err());
    assert_eq!(same, def);
    assert_eq!(param::get(&def, "sparks.nope"), None);
}

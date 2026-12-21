//! Authoring: the parameter list, curve edits, validation, RON files, the Rust snippet, live
//! definition swaps and the effect's light (spec simple_effects.md SFX-023..SFX-028).

use proptest::prelude::*;
use simple_effects::glam::{Affine3A, Vec3, Vec4};
use simple_effects::io::{IoError, from_ron, to_ron};
use simple_effects::param::{self, ParamKind, props_mut, validate};
use simple_effects::*;
use std::collections::BTreeSet;
use std::sync::Arc;

/// A definition with every kind of value: each property kind, each shape, bursts, fields,
/// custom channels, both facings, a duration and a light.
fn sample() -> EffectDef {
    let life = Prop::curve2(
        Input::Intensity,
        Input::ParticleAgeNorm,
        vec![
            (0.0, Curve::linear(&[(0.0, 0.2), (1.0, 0.1)])),
            (
                1.0,
                Curve::new(vec![
                    Key::with(0.0, 0.5, Interp::EaseOut),
                    Key::with(0.4, 0.45, Interp::Smooth),
                    Key::new(1.0, 0.2),
                ]),
            ),
        ],
    );
    EffectDef::new("sample")
        .duration(3.0)
        .light(LightDef {
            offset: Vec3::new(0.0, 0.0, 0.5),
            color: Prop::Const(Vec3::new(1.0, 0.6, 0.3)),
            intensity: Prop::curve(
                Input::Intensity,
                Curve::linear(&[(0.0, 1000.0), (1.0, 80_000.0)]),
            ),
            range: Prop::Const(12.0),
            ..LightDef::default()
        })
        .describe("A sample with every kind of value.")
        .emitter(
            EmitterDef::new("core")
                .describe("The core, with a \"quoted\" note.")
                .shape(Shape::cone(0.1, 0.2))
                .rate(Prop::curve(
                    Input::Intensity,
                    Curve::linear(&[(0.0, 50.0), (1.0, 900.0)]),
                ))
                .burst(Burst {
                    time: 0.0,
                    count: 20,
                    repeat: Some(0.5),
                    ..Default::default()
                })
                .capacity(256)
                .lifetime(0.4, 0.2)
                .speed(10.0, 0.1)
                .inherit_velocity(1.0)
                .size(life)
                .color(color_over_life(&[
                    (0.0, Vec4::new(3.0, 3.0, 5.0, 1.0)),
                    (1.0, Vec4::new(1.0, 0.2, 0.0, 0.0)),
                ]))
                .field(Field::Gravity(Vec3::new(0.0, -2.0, 0.0)))
                .field(Field::LinearDrag(0.5))
                .custom(
                    "heat",
                    Prop::curve(
                        Input::ParticleAgeNorm,
                        Curve::linear(&[(0.0, Vec4::X), (1.0, Vec4::ZERO)]),
                    ),
                )
                .describe_channel("heat", "Drives the shader's heat.")
                .appearance("default", Facing::Velocity { stretch: 0.03 })
                .blend(Blend::Premultiplied),
        )
        .emitter(
            EmitterDef::new("glow")
                .shape(Shape::sphere(0.5, true))
                .rotation(0.0, 6.0)
                .spin(-1.0, 1.0),
        )
}

// spec: SFX-023
#[test]
fn the_parameter_list_names_every_value_once_in_a_fixed_order() {
    let def = sample();
    let list = param::params(&def);
    let paths: Vec<&str> = list.iter().map(|p| p.path.as_str()).collect();
    let unique: BTreeSet<&str> = paths.iter().copied().collect();
    assert_eq!(unique.len(), paths.len(), "paths repeat: {paths:?}");
    assert_eq!(list, param::params(&def), "the order is fixed");
    for want in [
        "effect.duration",
        "effect.lights",
        "effect.light_budget",
        "lights[0].offset.z",
        "lights[0].intensity.keys[1].value",
        "core.shape",
        "core.shape.half_angle",
        "core.rate.kind",
        "core.rate.input",
        "core.rate.keys[1].value",
        "core.bursts",
        "core.bursts[0].repeat",
        "core.capacity",
        "core.size.outer",
        "core.size.curves[1].at",
        "core.size.curves[1].keys[1].interp",
        "core.color.keys[0].value.b",
        "core.fields[0].kind",
        "core.fields[0].y",
        "core.fields[1].k",
        "core.custom.heat.keys[0].value.r",
        "core.facing",
        "core.facing.stretch",
        "core.blend",
        "glow.shape.surface",
        "glow.rate",
        "glow.rotation.max",
    ] {
        assert!(unique.contains(want), "missing {want}");
    }
    let get = |p: &str| param::get(&def, p).unwrap();
    assert_eq!(get("core.rate.keys[1].value"), 900.0);
    assert_eq!(get("core.size.curves[1].keys[1].interp"), 4.0); // smooth
    assert_eq!(get("core.blend"), 1.0); // premultiplied
    assert_eq!(get("effect.duration"), 3.0);
    assert_eq!(get("core.bursts[0].repeat"), 0.5);
    assert_eq!(get("glow.shape.surface"), 1.0);
    let p = list
        .iter()
        .find(|p| p.path == "core.rate.keys[1].value")
        .unwrap();
    assert_eq!(p.emitter, Some(0));
    assert_eq!(p.group, "rate");
    assert_eq!(p.label, "rate.keys[1].value");
    assert!(matches!(p.kind, ParamKind::Float { .. }));
    assert!(
        list.iter()
            .find(|p| p.path == "core.rate.kind")
            .unwrap()
            .structural
    );
}

// spec: SFX-023
#[test]
fn setting_a_parameter_changes_that_value_alone() {
    let def = sample();
    for p in param::params(&def) {
        if p.structural {
            continue;
        }
        let new = match p.kind {
            ParamKind::Float { .. } => p.value + 0.25,
            // A table takes 2 samples or more (SFX-055).
            ParamKind::Int { .. } if p.path.ends_with(".bake") && p.value == 0.0 => 2.0,
            ParamKind::Int { min, .. } => (p.value + 1.0).max(min as f32),
            ParamKind::Toggle => 1.0 - p.value,
            ParamKind::Choice(names) => ((p.value as usize + 1) % names.len()) as f32,
        };
        let mut edited = def.clone();
        let structural = param::set(&mut edited, &p.path, new).unwrap();
        assert!(!structural, "{}", p.path);
        let before = param::params(&def);
        let after = param::params(&edited);
        assert_eq!(before.len(), after.len(), "{}", p.path);
        for (a, b) in before.iter().zip(&after) {
            assert_eq!(a.path, b.path);
            if a.path == p.path {
                // A key time or outer key is clamped between its neighbours'.
                let clamped = p.label.ends_with(".t") || p.label.ends_with(".at");
                if !clamped {
                    assert_eq!(b.value, new, "{}", p.path);
                }
            } else if p.path.contains(".quick.color.")
                && a.path == format!("{}_strength", p.path.rsplit_once('.').unwrap().0)
            {
                // SFX-063: picking a modifier colour turns its zero strength to 1.
                assert_eq!(b.value, if a.value == 0.0 { 1.0 } else { a.value });
            } else {
                assert_eq!(a.value, b.value, "{} changed with {}", a.path, p.path);
            }
        }
    }
}

// spec: SFX-023
#[test]
fn a_refused_set_changes_nothing() {
    let def = sample();
    let mut edited = def.clone();
    assert!(matches!(
        param::set(&mut edited, "core.nope", 1.0),
        Err(ParamError::Unknown(_))
    ));
    assert!(matches!(
        param::set(&mut edited, "core.blend", 7.0),
        Err(ParamError::Invalid { .. })
    ));
    assert!(matches!(
        param::set(&mut edited, "core.speed_jitter", f32::NAN),
        Err(ParamError::Invalid { .. })
    ));
    assert!(matches!(
        param::set(&mut edited, "core.fields[0].kind", 9.0),
        Err(ParamError::Invalid { .. })
    ));
    assert_eq!(edited, def);
}

// spec: SFX-023
#[test]
fn structural_parameters_reshape_the_definition() {
    let mut def = sample();
    // A constant becomes a curve of two equal keys over its default input.
    assert!(param::set(&mut def, "core.speed.kind", 1.0).unwrap());
    assert_eq!(
        def.emitters[0].speed,
        Prop::curve(Input::Intensity, Curve::linear(&[(0.0, 10.0), (1.0, 10.0)]))
    );
    // And back: the first key's value.
    param::set(&mut def, "core.speed.kind", 0.0).unwrap();
    assert_eq!(def.emitters[0].speed, Prop::Const(10.0));
    // A curve of curves to a curve: its first inner curve over the inner input.
    param::set(&mut def, "core.size.kind", 1.0).unwrap();
    assert_eq!(
        def.emitters[0].size,
        Prop::curve(
            Input::ParticleAgeNorm,
            Curve::linear(&[(0.0, 0.2), (1.0, 0.1)])
        )
    );
    // A third key at the middle of the last segment, on the curve.
    param::set(&mut def, "core.rate.keys", 3.0).unwrap();
    let Prop::Curve { curve, .. } = &def.emitters[0].rate else {
        panic!()
    };
    let keys: Vec<(f32, f32)> = curve.keys().iter().map(|k| (k.t, k.value)).collect();
    assert_eq!(keys, vec![(0.0, 50.0), (0.5, 475.0), (1.0, 900.0)]);
    // Never fewer than one key.
    param::set(&mut def, "core.rate.keys", 0.0).unwrap();
    assert_eq!(param::get(&def, "core.rate.keys"), Some(1.0));
    // A key time is held between its neighbours'.
    param::set(&mut def, "core.color.keys[0].t", 5.0).unwrap();
    assert_eq!(param::get(&def, "core.color.keys[0].t"), Some(1.0));
    // Lists grow with defaults, a shape and a light come and go.
    param::set(&mut def, "glow.bursts", 2.0).unwrap();
    assert_eq!(def.emitters[1].bursts.len(), 2);
    param::set(&mut def, "glow.fields", 1.0).unwrap();
    assert_eq!(def.emitters[1].fields, vec![Field::Gravity(Vec3::ZERO)]);
    param::set(&mut def, "glow.shape", 0.0).unwrap();
    assert_eq!(def.emitters[1].shape, Shape::Point);
    assert_eq!(param::get(&def, "glow.shape.radius"), None);
    param::set(&mut def, "effect.lights", 0.0).unwrap();
    assert!(def.lights.is_empty());
    param::set(&mut def, "effect.lights", 1.0).unwrap();
    assert_eq!(def.lights, vec![LightDef::default()]);
    // An optional time: 0 is none.
    param::set(&mut def, "core.bursts[0].repeat", 0.0).unwrap();
    assert_eq!(def.emitters[0].bursts[0].repeat, None);
    assert!(validate(&def).is_ok());
}

// spec: SFX-025
#[test]
fn curve_edits_add_remove_and_move_keys_sorted() {
    let mut c = Curve::linear(&[(0.0, 0.0), (1.0, 10.0)]);
    // Added on the curve between its neighbours.
    assert_eq!(c.insert_key_on_curve(0.25), Some(1));
    assert_eq!(c.keys()[1].value, 2.5);
    // An equal time goes after the existing key.
    assert_eq!(c.insert_key(0.25, 7.0, Interp::Step), Some(2));
    assert_eq!(c.keys()[2].value, 7.0);
    // Dragged past a neighbour: it swaps, and its new index comes back.
    assert_eq!(c.move_key(2, 0.9, 8.0), Some(2));
    assert_eq!(c.move_key(2, 0.1, 8.0), Some(1));
    assert_eq!(
        c.keys().iter().map(|k| k.t).collect::<Vec<_>>(),
        vec![0.0, 0.1, 0.25, 1.0]
    );
    // A non-finite time keeps the old one.
    assert_eq!(c.move_key(1, f32::NAN, 9.0), Some(1));
    assert_eq!((c.keys()[1].t, c.keys()[1].value), (0.1, 9.0));
    assert!(c.set_interp(1, Interp::EaseIn));
    assert_eq!(c.keys()[1].interp, Interp::EaseIn);
    assert_eq!(c.insert_key(f32::INFINITY, 1.0, Interp::Linear), None);
    assert!(c.remove_key(0).is_some());
    assert!(c.remove_key(0).is_some());
    assert!(c.remove_key(0).is_some());
    // The last key stays.
    assert!(c.remove_key(0).is_none());
    assert_eq!(c.keys().len(), 1);
    assert!(c.remove_key(5).is_none());

    let mut c2 = Curve2::new(vec![
        (0.0, Curve::constant(1.0)),
        (1.0, Curve::constant(2.0)),
    ]);
    assert_eq!(c2.insert_curve(0.5, Curve::constant(3.0)), Some(1));
    assert_eq!(c2.move_curve(1, 2.0), Some(2));
    assert_eq!(
        c2.curves().iter().map(|c| c.0).collect::<Vec<_>>(),
        vec![0.0, 1.0, 2.0]
    );
    c2.curve_mut(0)
        .unwrap()
        .insert_key(1.0, 5.0, Interp::Linear);
    assert_eq!(c2.eval(0.0, 1.0), 5.0);
    assert!(c2.remove_curve(0).is_some());
    assert!(c2.remove_curve(0).is_some());
    assert!(c2.remove_curve(0).is_none());
}

proptest! {
    // spec: SFX-025
    #[test]
    fn any_curve_edits_keep_the_keys_sorted(
        ops in proptest::collection::vec((0u8..4, 0usize..8, -2.0f32..3.0, -5.0f32..5.0), 1..40)
    ) {
        let mut c = Curve::linear(&[(0.0, 1.0)]);
        for (op, i, t, v) in ops {
            match op {
                0 => { c.insert_key(t, v, Interp::Linear); }
                1 => { c.remove_key(i); }
                2 => { c.move_key(i, t, v); }
                _ => { c.insert_key_on_curve(t); }
            }
            prop_assert!(!c.keys().is_empty());
            prop_assert!(c.keys().windows(2).all(|w| w[0].t <= w[1].t));
        }
    }
}

// spec: SFX-023
#[test]
fn props_mut_edits_every_property_in_place() {
    let mut def = sample();
    let paths: Vec<String> = props_mut(&mut def).into_iter().map(|e| e.path).collect();
    assert_eq!(
        paths,
        [
            "lights[0].color",
            "lights[0].intensity",
            "lights[0].range",
            "lights[0].radius",
            "core.rate",
            "core.per_distance",
            "core.lifetime",
            "core.speed",
            "core.size",
            "core.color",
            "core.custom.heat",
            "glow.rate",
            "glow.per_distance",
            "glow.lifetime",
            "glow.speed",
            "glow.size",
            "glow.color",
        ]
    );
    for e in props_mut(&mut def) {
        if e.path == "core.color" {
            assert!(e.color);
            if let param::PropMut::Vec4(Prop::Curve { curve, .. }) = e.prop {
                curve.insert_key_on_curve(0.5);
            }
        }
    }
    assert_eq!(param::get(&def, "core.color.keys"), Some(3.0));
}

// spec: SFX-024
#[test]
fn curves_are_checked_when_built_or_read() {
    assert_eq!(Curve::<f32>::try_new(Vec::new()), Err(CurveError::Empty));
    assert_eq!(
        Curve::try_new(vec![Key::new(0.0, 1.0), Key::new(f32::NAN, 2.0)]),
        Err(CurveError::NonFiniteTime { index: 1 })
    );
    assert_eq!(
        Curve2::<f32>::try_new(vec![(f32::INFINITY, Curve::constant(1.0))]),
        Err(CurveError::NonFiniteTime { index: 0 })
    );
    // Unsorted keys are sorted (stable), as `new` does.
    let c = Curve::try_new(vec![Key::new(1.0, 2.0), Key::new(0.0, 1.0)]).unwrap();
    assert_eq!(c, Curve::linear(&[(0.0, 1.0), (1.0, 2.0)]));

    let bad = r#"EffectDef(name: "x", emitters: [EmitterDef(name: "e", offset: (0.0, 0.0, 0.0),
        shape: Point, rate: Curve(input: Intensity, curve: []), bursts: [], capacity: 4,
        lifetime: Const(1.0), lifetime_jitter: 0.0, speed: Const(1.0), speed_jitter: 0.0,
        inherit_velocity: 0.0, size: Const(1.0), color: Const((1.0, 1.0, 1.0, 1.0)),
        rotation: (0.0, 0.0), spin: (0.0, 0.0), fields: [], custom: [],
        appearance: Appearance(material: "default", facing: Camera))])"#;
    match from_ron(bad) {
        Err(IoError::Parse(e)) => assert!(e.contains("at least one key"), "{e}"),
        other => panic!("{other:?}"),
    }
    let nan_time = bad.replace("curve: []", "curve: [(t: NaN, value: 1.0)]");
    match from_ron(&nan_time) {
        Err(IoError::Parse(e)) => assert!(e.contains("non-finite"), "{e}"),
        other => panic!("{other:?}"),
    }
    // Left out: a key's interpolation (linear), the blend (add), duration and light (none).
    let ok = bad.replace(
        "curve: []",
        "curve: [(t: 1.0, value: 9.0), (t: 0.0, value: 1.0, interp: Step)]",
    );
    let def = from_ron(&ok).unwrap();
    let Prop::Curve { curve, .. } = &def.emitters[0].rate else {
        panic!()
    };
    assert_eq!(
        curve.keys(),
        &[Key::with(0.0, 1.0, Interp::Step), Key::new(1.0, 9.0)]
    );
    assert_eq!(def.emitters[0].appearance.blend, Blend::Add);
    assert_eq!((def.duration, def.lights.clone()), (None, vec![]));
    assert_eq!(def.light_budget, DEFAULT_LIGHT_BUDGET);
}

// spec: SFX-024
#[test]
fn validation_lists_every_problem() {
    let mut def = sample();
    def.emitters[1].name = "core".into();
    def.emitters[0].capacity = 0;
    def.emitters[0].speed_jitter = f32::NAN;
    def.emitters[0].bursts[0].repeat = Some(-1.0);
    let errors = validate(&def).unwrap_err();
    let paths: Vec<&str> = errors.iter().map(|e| e.path.as_str()).collect();
    for want in [
        "core.speed_jitter",
        "core.capacity",
        "core.bursts[0].repeat",
        "emitters[1]",
    ] {
        assert!(paths.contains(&want), "{want} not in {paths:?}");
    }
    assert!(validate(&sample()).is_ok());
    // A file that reads but does not validate.
    let text = to_ron(&def).unwrap().replace("NaN", "-1.0");
    assert!(matches!(from_ron(&text), Err(IoError::Invalid(_))));
}

// spec: SFX-028
#[test]
fn a_definition_written_as_ron_reads_back_identical() {
    let def = sample();
    let text = to_ron(&def).unwrap();
    assert_eq!(from_ron(&text).unwrap(), def);
    // A custom field cannot be written.
    fn noop(_: Vec4, _: &mut FieldParticle<'_>, _: f32) {}
    let mut custom = def.clone();
    custom.emitters[0].fields.push(Field::Custom(CustomField {
        name: "noop",
        params: Vec4::ZERO,
        apply: noop,
    }));
    assert!(matches!(to_ron(&custom), Err(IoError::Write(_))));
}

// spec: SFX-028
#[test]
fn a_saved_file_has_the_same_line_ends_on_every_platform() {
    // The writer is told its line end: on Windows its default is `\r\n` (this test is what
    // fails there without it).
    let def = sample();
    for text in [
        to_ron(&def).unwrap(),
        simple_effects::io::emitter_to_ron(&def.emitters[0]).unwrap(),
    ] {
        assert!(!text.contains('\r'), "a carriage return in {text:?}");
        assert!(text.lines().count() > 10 && text.contains(",\n"));
    }
    // Written, read and written again: the same bytes.
    let text = to_ron(&def).unwrap();
    assert_eq!(to_ron(&from_ron(&text).unwrap()).unwrap(), text);
}

proptest! {
    // spec: SFX-028
    #[test]
    fn edited_definitions_round_trip_through_ron(
        edits in proptest::collection::vec((0usize..400, -100.0f32..100.0), 0..20)
    ) {
        let mut def = sample();
        for (i, v) in edits {
            let list = param::params(&def);
            let p = &list[i % list.len()];
            let _ = param::set(&mut def, &p.path, v);
        }
        if validate(&def).is_ok() {
            let text = to_ron(&def).unwrap();
            prop_assert_eq!(from_ron(&text).unwrap(), def);
        }
    }

    // spec: SFX-028
    #[test]
    fn snippet_floats_read_back_to_the_same_bits(bits in any::<u32>()) {
        let x = f32::from_bits(bits);
        let text = simple_effects::codegen::f(x);
        if x.is_nan() {
            prop_assert_eq!(text, "f32::NAN");
        } else if x.is_infinite() {
            prop_assert!(text.contains("INFINITY"));
        } else {
            prop_assert_eq!(text.parse::<f32>().unwrap().to_bits(), bits);
        }
    }
}

// spec: SFX-028
#[test]
fn the_snippet_writes_every_value() {
    let text = simple_effects::codegen::to_rust(&sample());
    assert!(text.starts_with("/// `sample`"));
    assert!(text.contains("pub fn def() -> EffectDef {"));
    for want in [
        "Key::with(0.4, 0.45, Interp::Smooth),",
        "shape: Shape::cone(0.1, 0.2),",
        "Burst { time: 0.0, count: 20, repeat: Some(0.5), ..Default::default() },",
        "Field::LinearDrag(0.5),",
        "facing: Facing::Velocity { stretch: 0.03 },",
        "blend: Blend::Premultiplied,",
        "duration: Some(3.0),",
        "lights: vec![",
        "LightDef {",
        "light_budget: 32,",
        "outer: Input::Intensity,",
        "intensity: Prop::Curve {",
    ] {
        assert!(text.contains(want), "{want} not in\n{text}");
    }
}

// spec: SFX-026
#[test]
fn a_new_definition_of_the_same_layout_keeps_the_particles() {
    let def = Arc::new(sample());
    let mut fx = EffectInstance::new(def.clone(), 3);
    for _ in 0..20 {
        fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
    }
    let live = fx.live();
    assert!(live > 0);
    let mut faster = (*def).clone();
    param::set(&mut faster, "core.speed", 40.0).unwrap();
    assert!(fx.set_def(Arc::new(faster.clone())));
    assert_eq!(fx.live(), live);
    assert_eq!(fx.def().emitters[0].speed, Prop::Const(40.0));
    // The next update emits with the new speed: the newest core particle at 40 · (1 ± 0.1).
    fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
    let pool = fx.pool(0);
    let speed = pool.velocity[pool.len() - 1].length();
    assert!((36.0..=44.0).contains(&speed), "{speed}");
    // Another capacity: a fresh start.
    param::set(&mut faster, "core.capacity", 64.0).unwrap();
    assert!(!fx.set_def(Arc::new(faster)));
    assert_eq!((fx.live(), fx.age()), (0, 0.0));
    assert_eq!(fx.seed(), 3);
}

// spec: SFX-027
#[test]
fn the_light_follows_the_instance_and_its_intensity() {
    let def = Arc::new(sample());
    let mut fx = EffectInstance::new(def.clone(), 0);
    assert_eq!(fx.light(), None);
    let at = Affine3A::from_translation(Vec3::new(1.0, 2.0, 3.0));
    let inputs = Inputs {
        intensity: 0.5,
        ..Inputs::default()
    };
    fx.update(1.0 / 60.0, &inputs, at);
    let light = fx.light().unwrap();
    assert_eq!(light.position, Vec3::new(1.0, 2.0, 3.5));
    assert_eq!(light.intensity, 40_500.0);
    assert_eq!(light.color, Vec3::new(1.0, 0.6, 0.3));
    assert_eq!(light.range, 12.0);
    // After the duration, with every particle gone: dark.
    for _ in 0..400 {
        fx.update(1.0 / 60.0, &inputs, at);
    }
    assert!(fx.is_finished());
    assert_eq!(fx.light().unwrap().intensity, 0.0);
    // No light without a definition.
    let mut plain = EffectInstance::new(Arc::new(EffectDef::new("x")), 0);
    plain.update(1.0, &inputs, at);
    assert_eq!(plain.light(), None);
}

// spec: SFX-055
#[test]
fn a_table_of_one_sample_is_refused() {
    let def = sample();
    let bakes: Vec<String> = param::params(&def)
        .into_iter()
        .filter(|p| p.path.ends_with(".bake"))
        .map(|p| p.path)
        .collect();
    assert!(!bakes.is_empty());
    for path in bakes {
        let mut d = def.clone();
        let err = param::set(&mut d, &path, 1.0).unwrap_err();
        assert!(err.to_string().contains("2 samples"), "{path}: {err}");
        assert_eq!(d, def, "{path}: a refusal changes nothing");
        param::set(&mut d, &path, 2.0).unwrap();
        param::set(&mut d, &path, 0.0).unwrap();
    }
}

// spec: SFX-115
#[test]
fn a_bursts_jitters_are_parameters_left_out_when_zero() {
    let mut def = EffectDef::new("j").emitter(EmitterDef::new("e").burst(Burst {
        time: 0.0,
        count: 8,
        repeat: Some(0.5),
        ..Default::default()
    }));
    let text = simple_effects::io::to_ron(&def).unwrap();
    assert!(
        !text.contains("repeat_jitter") && !text.contains("count_jitter"),
        "{text}"
    );
    assert!(simple_effects::codegen::to_rust(&def).contains("..Default::default() },"));
    param::set(&mut def, "e.bursts[0].repeat_jitter", 0.6).unwrap();
    param::set(&mut def, "e.bursts[0].count_jitter", 0.3).unwrap();
    assert_eq!(def.emitters[0].bursts[0].repeat_jitter, 0.6);
    assert_eq!(param::get(&def, "e.bursts[0].count_jitter"), Some(0.3));
    let doc = param::params(&def)
        .into_iter()
        .find(|p| p.path == "e.bursts[0].repeat_jitter")
        .unwrap();
    assert!(doc.description.contains("at random"), "{}", doc.description);
    let text = simple_effects::io::to_ron(&def).unwrap();
    assert!(
        text.contains("repeat_jitter: 0.6") && text.contains("count_jitter: 0.3"),
        "{text}"
    );
    assert_eq!(simple_effects::io::from_ron(&text).unwrap(), def);
    assert!(simple_effects::codegen::to_rust(&def).contains("repeat_jitter: 0.6"));
    // Outside 0..1: refused.
    def.emitters[0].bursts[0].count_jitter = 1.5;
    assert!(
        validate(&def)
            .unwrap_err()
            .iter()
            .any(|e| e.path == "e.bursts[0].count_jitter")
    );
}

// spec: SFX-116
#[test]
fn the_response_jitter_is_a_parameter_left_out_when_zero() {
    let mut def = EffectDef::new("r").emitter(EmitterDef::new("e"));
    let text = simple_effects::io::to_ron(&def).unwrap();
    assert!(!text.contains("response_jitter"), "{text}");
    assert!(!simple_effects::codegen::to_rust(&def).contains("response_jitter"));
    param::set(&mut def, "e.response_jitter", 0.4).unwrap();
    assert_eq!(def.emitters[0].response_jitter, 0.4);
    let doc = param::params(&def)
        .into_iter()
        .find(|p| p.path == "e.response_jitter")
        .unwrap();
    assert!(doc.description.contains("push"), "{}", doc.description);
    let text = simple_effects::io::to_ron(&def).unwrap();
    assert!(text.contains("response_jitter: 0.4"), "{text}");
    assert_eq!(simple_effects::io::from_ron(&text).unwrap(), def);
    assert!(simple_effects::codegen::to_rust(&def).contains("response_jitter: 0.4"));
    def.emitters[0].response_jitter = -0.2;
    assert!(
        validate(&def)
            .unwrap_err()
            .iter()
            .any(|e| e.path == "e.response_jitter")
    );
}

// spec: SFX-117
#[test]
fn the_glow_wave_is_parameters_left_out_while_off() {
    let mut def = EffectDef::new("w").emitter(EmitterDef::new("e"));
    assert!(!simple_effects::io::to_ron(&def).unwrap().contains("wave"));
    assert!(!simple_effects::codegen::to_rust(&def).contains("GlowWave"));
    param::set(&mut def, "e.wave.depth", 0.7).unwrap();
    param::set(&mut def, "e.wave.turns", 2.0).unwrap();
    param::set(&mut def, "e.wave.axis.y", 1.0).unwrap();
    assert_eq!(def.emitters[0].wave.depth, 0.7);
    assert_eq!(param::get(&def, "e.wave.turns"), Some(2.0));
    for path in ["e.wave.depth", "e.wave.radial", "e.wave.center.x"] {
        let doc = param::params(&def)
            .into_iter()
            .find(|p| p.path == path)
            .unwrap_or_else(|| panic!("{path}"));
        assert!(
            doc.description.contains("Glow waves"),
            "{path}: {}",
            doc.description
        );
    }
    let text = simple_effects::io::to_ron(&def).unwrap();
    assert!(
        text.contains("depth: 0.7") && text.contains("turns: 2.0"),
        "{text}"
    );
    assert_eq!(simple_effects::io::from_ron(&text).unwrap(), def);
    assert!(simple_effects::codegen::to_rust(&def).contains("wave: GlowWave { depth: 0.7"));
}

// spec: SFX-120, SFX-121
#[test]
fn palette_and_blackbody_are_parameters_left_out_while_default() {
    let mut def = EffectDef::new("t").emitter(EmitterDef::new("e"));
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(
        !ron.contains("palette") && !ron.contains("blackbody"),
        "{ron}"
    );
    let rust = simple_effects::codegen::to_rust(&def);
    assert!(!rust.contains("Palette") && !rust.contains("Blackbody"));
    param::set(&mut def, "e.palette.amount", 0.8).unwrap();
    param::set(&mut def, "e.palette.phase.y", 0.5).unwrap();
    param::set(&mut def, "e.blackbody.amount", 1.0).unwrap();
    param::set(&mut def, "e.blackbody.temperature", 3200.0).unwrap();
    assert_eq!(def.emitters[0].palette.phase.y, 0.5);
    for (path, word) in [
        ("e.palette.amount", "cosine palette"),
        ("e.palette.phase.x", "cycle starts"),
        ("e.blackbody.temperature", "K"),
    ] {
        let doc = param::params(&def)
            .into_iter()
            .find(|p| p.path == path)
            .unwrap_or_else(|| panic!("{path}"));
        assert!(
            doc.description.contains(word) || doc.unit.contains(word),
            "{path}: {}",
            doc.description
        );
    }
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(ron.contains("palette") && ron.contains("3200"), "{ron}");
    assert_eq!(simple_effects::io::from_ron(&ron).unwrap(), def);
    let rust = simple_effects::codegen::to_rust(&def);
    assert!(rust.contains("palette: Palette { amount: 0.8"), "{rust}");
    assert!(
        rust.contains("blackbody: Blackbody {") && rust.contains("3200"),
        "{rust}"
    );
}

// spec: SFX-123
#[test]
fn a_ribbon_is_a_facing_with_its_longest_link() {
    let mut def = EffectDef::new("r").emitter(EmitterDef::new("e"));
    param::set(&mut def, "e.facing", 2.0).unwrap();
    assert_eq!(
        def.emitters[0].appearance.facing,
        simple_effects::Facing::Ribbon { max_link: 0.0 }
    );
    param::set(&mut def, "e.facing.max_link", 0.75).unwrap();
    let doc = param::params(&def)
        .into_iter()
        .find(|p| p.path == "e.facing.max_link")
        .unwrap();
    assert!(doc.description.contains("breaks"), "{}", doc.description);
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(
        ron.contains("Ribbon") && ron.contains("max_link: 0.75"),
        "{ron}"
    );
    assert_eq!(simple_effects::io::from_ron(&ron).unwrap(), def);
    assert!(simple_effects::codegen::to_rust(&def).contains("Facing::Ribbon { max_link: 0.75 }"));
}

// spec: SFX-124
#[test]
fn soft_particles_fade_by_distance_and_are_a_parameter_left_out_when_off() {
    use simple_effects::soft_fade;
    assert_eq!(soft_fade(0.25, 0.5), 0.5);
    assert_eq!(soft_fade(2.0, 0.5), 1.0);
    assert_eq!(soft_fade(-1.0, 0.5), 0.0);
    assert_eq!(soft_fade(0.1, 0.0), 1.0);
    assert_eq!(soft_fade(f32::NAN, 0.5), 1.0);
    let mut def = EffectDef::new("s").emitter(
        EmitterDef::new("e")
            .appearance("streak", simple_effects::Facing::Camera)
            .look_param("width", 4.0),
    );
    assert!(!simple_effects::io::to_ron(&def).unwrap().contains("soft:"));
    param::set(&mut def, "e.soft", 0.4).unwrap();
    assert_eq!(def.emitters[0].appearance.soft, 0.4);
    let doc = param::params(&def)
        .into_iter()
        .find(|p| p.path == "e.soft")
        .unwrap();
    assert!(
        doc.description.contains("depth prepass"),
        "{}",
        doc.description
    );
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(ron.contains("soft: 0.4"), "{ron}");
    assert_eq!(simple_effects::io::from_ron(&ron).unwrap(), def);
    let rust = simple_effects::codegen::to_rust(&def);
    assert!(rust.contains("soft: 0.4"), "{rust}");
}

// spec: SFX-125
#[test]
fn an_appearances_texture_is_kept_and_left_out_when_empty() {
    let mut def = EffectDef::new("t").emitter(
        EmitterDef::new("e")
            .appearance("sprite", simple_effects::Facing::Camera)
            .look_param("columns", 4.0),
    );
    assert!(
        !simple_effects::io::to_ron(&def)
            .unwrap()
            .contains("texture")
    );
    def.emitters[0].appearance.texture = "effects://smoke.png".into();
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(ron.contains("texture: \"effects://smoke.png\""), "{ron}");
    assert_eq!(simple_effects::io::from_ron(&ron).unwrap(), def);
    let rust = simple_effects::codegen::to_rust(&def);
    assert!(
        rust.contains("texture: \"effects://smoke.png\".into()"),
        "{rust}"
    );
    assert_eq!(param::get(&def, "e.look.columns"), Some(4.0));
}

// spec: SFX-130
#[test]
fn lit_particles_mix_in_their_light_and_are_a_parameter_left_out_when_off() {
    use simple_effects::lit_factor;
    assert_eq!(lit_factor([0.25, 3.0, 1.0], 0.0), [1.0, 1.0, 1.0]);
    assert_eq!(lit_factor([0.25, 3.0, 1.0], 1.0), [0.25, 3.0, 1.0]);
    assert_eq!(lit_factor([0.0, 2.0, 1.0], 0.5), [0.5, 1.5, 1.0]);
    assert_eq!(lit_factor([0.0, 2.0, 1.0], 7.0), [0.0, 2.0, 1.0]);
    let mut def = EffectDef::new("l").emitter(EmitterDef::new("e"));
    assert!(!simple_effects::io::to_ron(&def).unwrap().contains("lit:"));
    param::set(&mut def, "e.lit", 0.7).unwrap();
    let doc = param::params(&def)
        .into_iter()
        .find(|p| p.path == "e.lit")
        .unwrap();
    assert!(doc.description.contains("lights"), "{}", doc.description);
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(ron.contains("lit: 0.7"), "{ron}");
    assert_eq!(simple_effects::io::from_ron(&ron).unwrap(), def);
    assert!(simple_effects::codegen::to_rust(&def).contains("lit: 0.7"));
}

// spec: SFX-131
#[test]
fn rounded_lighting_bends_the_normals_toward_a_ball_and_is_a_parameter_left_out_when_off() {
    use simple_effects::lit_normals;
    // Flat: toward the camera and away from it, everywhere.
    for uv in [[0.5, 0.5], [0.0, 0.0], [0.9, 0.2]] {
        assert_eq!(lit_normals(uv, 0.0), ([0.0, 0.0, 1.0], [0.0, 0.0, -1.0]));
    }
    // A ball: the centre faces the camera, the right edge the right, outside the circle too.
    assert_eq!(
        lit_normals([0.5, 0.5], 1.0),
        ([0.0, 0.0, 1.0], [0.0, 0.0, -1.0])
    );
    assert_eq!(
        lit_normals([1.0, 0.5], 1.0),
        ([1.0, 0.0, 0.0], [1.0, 0.0, 0.0])
    );
    // (The corner's normalized (x, y) leave a rounding's worth of z.)
    assert!(lit_normals([1.0, 1.0], 1.0).0[2] < 1e-3);
    let (f, b) = lit_normals([0.75, 0.5], 1.0);
    assert!(
        (f[0] - 0.5).abs() < 1e-6 && (f[2] - 0.75f32.sqrt()).abs() < 1e-6,
        "{f:?}"
    );
    assert_eq!([b[0], b[1], -b[2]], f, "the back mirrors the front");
    // Halfway: unit length, between the two.
    let (f, _) = lit_normals([1.0, 0.5], 0.5);
    let l = (f[0] * f[0] + f[1] * f[1] + f[2] * f[2]).sqrt();
    assert!((l - 1.0).abs() < 1e-6 && f[0] > 0.0 && f[2] > 0.0, "{f:?}");
    assert_eq!(lit_normals([1.0, 0.5], 7.0), lit_normals([1.0, 0.5], 1.0));
    let mut def = EffectDef::new("l").emitter(EmitterDef::new("e"));
    assert!(
        !simple_effects::io::to_ron(&def)
            .unwrap()
            .contains("rounded:")
    );
    param::set(&mut def, "e.rounded", 0.6).unwrap();
    let doc = param::params(&def)
        .into_iter()
        .find(|p| p.path == "e.rounded")
        .unwrap();
    assert!(doc.description.contains("ball"), "{}", doc.description);
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(ron.contains("rounded: 0.6"), "{ron}");
    assert_eq!(simple_effects::io::from_ron(&ron).unwrap(), def);
    assert!(simple_effects::codegen::to_rust(&def).contains("rounded: 0.6"));
}

// spec: SFX-132
#[test]
fn a_second_texture_is_left_out_when_empty_and_kept_when_set() {
    let mut def = EffectDef::new("t").emitter(
        EmitterDef::new("e")
            .appearance("six_way", simple_effects::Facing::Camera)
            .texture("smoke_pos.png"),
    );
    assert!(
        !simple_effects::io::to_ron(&def)
            .unwrap()
            .contains("texture2")
    );
    def.emitters[0].appearance.texture2 = "smoke_neg.png".into();
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(ron.contains("texture2: \"smoke_neg.png\""), "{ron}");
    assert_eq!(simple_effects::io::from_ron(&ron).unwrap(), def);
    let rust = simple_effects::codegen::to_rust(&def);
    assert!(
        rust.contains("texture2: \"smoke_neg.png\".into()"),
        "{rust}"
    );
    assert_eq!(param::get(&def, "e.look.emissive"), Some(1.0));
}

// spec: SFX-142
#[test]
fn axis_facing_lies_in_its_plane_and_is_a_facing_choice() {
    use simple_effects::glam::{Quat, Vec3};
    use simple_effects::{Facing, axis_basis, facing_normal};
    let close = |a: Vec3, b: Vec3| a.distance(b) < 1e-6;
    // A floor: right +X, up −Z... as the rule says: up = n × right.
    let (r, u) = axis_basis(Vec3::Y);
    assert!(
        close(r, Vec3::X) && close(u, Vec3::Y.cross(Vec3::X)),
        "{r} {u}"
    );
    // A wall facing +Z reads upright.
    let (r, u) = axis_basis(Vec3::Z);
    assert!(close(r, Vec3::X) && close(u, Vec3::Y), "{r} {u}");
    let (r, u) = axis_basis(Vec3::new(3.0, 0.0, 0.0));
    assert!(close(r, Vec3::NEG_Z) && close(u, Vec3::Y), "{r} {u}");
    // Unit, at right angles to the normal, for any normal; a zero normal is +Y.
    for n in [
        Vec3::new(0.3, -0.8, 0.5),
        Vec3::new(-1.0, 2.0, 0.1),
        Vec3::NEG_Y,
    ] {
        let (r, u) = axis_basis(n);
        let n = n.normalize();
        assert!((r.length() - 1.0).abs() < 1e-5 && (u.length() - 1.0).abs() < 1e-5);
        assert!(r.dot(n).abs() < 1e-5 && u.dot(n).abs() < 1e-5 && r.dot(u).abs() < 1e-5);
    }
    assert_eq!(axis_basis(Vec3::ZERO), axis_basis(Vec3::Y));
    assert_eq!(axis_basis(Vec3::splat(f32::NAN)), axis_basis(Vec3::Y));
    // Local normals turn with the effect; world ones do not; other facings have none.
    let turn = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let local = Facing::Axis {
        normal: Vec3::Y,
        local: true,
    };
    let world = Facing::Axis {
        normal: Vec3::Y,
        local: false,
    };
    assert!(close(facing_normal(local, turn).unwrap(), Vec3::Z));
    assert_eq!(facing_normal(world, turn), Some(Vec3::Y));
    assert_eq!(facing_normal(Facing::Camera, turn), None);
    // The facing choice, its parameters, the files and the snippet.
    let mut def = EffectDef::new("a").emitter(EmitterDef::new("e"));
    param::set(&mut def, "e.facing", 3.0).unwrap();
    assert_eq!(def.emitters[0].appearance.facing, world);
    param::set(&mut def, "e.facing.normal.z", 1.0).unwrap();
    param::set(&mut def, "e.facing.local", 1.0).unwrap();
    assert_eq!(
        def.emitters[0].appearance.facing,
        Facing::Axis {
            normal: Vec3::new(0.0, 1.0, 1.0),
            local: true
        }
    );
    let doc = param::params(&def)
        .into_iter()
        .find(|p| p.path == "e.facing.normal.x")
        .unwrap();
    assert!(doc.description.contains("plane"), "{}", doc.description);
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert_eq!(simple_effects::io::from_ron(&ron).unwrap(), def);
    let rust = simple_effects::codegen::to_rust(&def);
    assert!(
        rust.contains("Facing::Axis { normal: Vec3::new(0.0, 1.0, 1.0), local: true }"),
        "{rust}"
    );
}

// spec: SFX-143
#[test]
fn screen_sizes_are_pixels_at_any_depth_and_a_toggle_left_out_when_off() {
    use simple_effects::pixel_world_size;
    // A 90° field of view (proj_y 1) on 720 pixels: 36 px at depth 10 is 1 unit.
    assert!((pixel_world_size(36.0, 10.0, 1.0, 720.0, false) - 1.0).abs() < 1e-6);
    assert!((pixel_world_size(36.0, 20.0, 1.0, 720.0, false) - 2.0).abs() < 1e-6);
    // Orthographic: the depth does not matter.
    assert_eq!(
        pixel_world_size(36.0, 10.0, 0.1, 720.0, true),
        pixel_world_size(36.0, 99.0, 0.1, 720.0, true)
    );
    let mut def = EffectDef::new("s").emitter(EmitterDef::new("e"));
    assert!(
        !simple_effects::io::to_ron(&def)
            .unwrap()
            .contains("screen_size")
    );
    param::set(&mut def, "e.screen_size", 1.0).unwrap();
    assert!(def.emitters[0].appearance.screen_size);
    let doc = param::params(&def)
        .into_iter()
        .find(|p| p.path == "e.screen_size")
        .unwrap();
    assert!(doc.description.contains("pixels"), "{}", doc.description);
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(ron.contains("screen_size: true"), "{ron}");
    assert_eq!(simple_effects::io::from_ron(&ron).unwrap(), def);
    assert!(simple_effects::codegen::to_rust(&def).contains("screen_size: true"));
}

// spec: SFX-152
#[test]
fn the_near_fade_is_linear_in_sizes_of_view_depth_and_a_parameter_left_out_when_off() {
    use simple_effects::{NearFade, near_fade};
    let fade = NearFade::new(1.0, 2.0);
    // A 30-unit puff: gone within 30 units, fully drawn from 90.
    assert_eq!(near_fade(10.0, 30.0, fade), 0.0);
    assert_eq!(near_fade(30.0, 30.0, fade), 0.0);
    assert_eq!(near_fade(60.0, 30.0, fade), 0.5);
    assert_eq!(near_fade(90.0, 30.0, fade), 1.0);
    assert_eq!(near_fade(1e6, 30.0, fade), 1.0);
    // Behind the camera: gone. A negative size is its magnitude.
    assert_eq!(near_fade(-5.0, 30.0, fade), 0.0);
    assert_eq!(near_fade(60.0, -30.0, fade), 0.5);
    // Off, a zero size and NaNs change nothing.
    assert!(NearFade::default().is_off());
    assert_eq!(near_fade(0.0, 30.0, NearFade::default()), 1.0);
    assert_eq!(near_fade(0.0, 30.0, NearFade::new(1.0, -1.0)), 1.0);
    assert_eq!(near_fade(0.0, 0.0, fade), 1.0);
    assert_eq!(near_fade(f32::NAN, 30.0, fade), 1.0);
    assert_eq!(near_fade(10.0, f32::NAN, fade), 1.0);
    assert_eq!(near_fade(10.0, 30.0, NearFade::new(f32::NAN, 2.0)), 1.0);
    assert_eq!(near_fade(10.0, 30.0, NearFade::new(1.0, f32::NAN)), 1.0);
    // Start 0: a fade-in from the camera.
    assert_eq!(near_fade(15.0, 30.0, NearFade::new(0.0, 1.0)), 0.5);

    let mut def = EffectDef::new("n").emitter(EmitterDef::new("e"));
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(!ron.contains("near_fade"), "{ron}");
    assert!(!simple_effects::codegen::to_rust(&def).contains("near_fade"));
    param::set(&mut def, "e.near_fade.start", 0.5).unwrap();
    param::set(&mut def, "e.near_fade.length", 1.5).unwrap();
    assert_eq!(
        def.emitters[0].appearance.near_fade,
        NearFade::new(0.5, 1.5)
    );
    for path in ["e.near_fade.start", "e.near_fade.length"] {
        let p = param::params(&def)
            .into_iter()
            .find(|p| p.path == path)
            .unwrap();
        assert!(
            p.description.contains("camera"),
            "{path}: {}",
            p.description
        );
        assert_eq!(p.unit, "sizes");
    }
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(
        ron.contains("near_fade: NearFade(")
            && ron.contains("start: 0.5")
            && ron.contains("length: 1.5"),
        "{ron}"
    );
    assert_eq!(simple_effects::io::from_ron(&ron).unwrap(), def);
    // The short form reads too, a left-out number its default.
    let short = ron.replace("near_fade: NearFade(", "near_fade: (");
    assert_eq!(simple_effects::io::from_ron(&short).unwrap(), def);
    let rust = simple_effects::codegen::to_rust(&def);
    assert!(
        rust.contains("near_fade: NearFade { start: 0.5, length: 1.5 }"),
        "{rust}"
    );
}

// spec: SFX-153
#[test]
fn a_fragment_adds_when_what_its_blend_takes_is_above_the_threshold() {
    use simple_effects::{Blend, DISCARD_BELOW, fragment_adds};
    let tiny = DISCARD_BELOW;
    let more = DISCARD_BELOW * 2.0;
    // Added: the colour only (the alpha written is 0).
    assert!(!fragment_adds([0.0, 0.0, 0.0, 0.0], Blend::Add));
    assert!(!fragment_adds([tiny, tiny, 0.0, 1.0], Blend::Add));
    assert!(fragment_adds([0.0, more, 0.0, 0.0], Blend::Add));
    // Premultiplied: the colour or the alpha (a black puff darkens).
    assert!(!fragment_adds([0.0, 0.0, tiny, tiny], Blend::Premultiplied));
    assert!(fragment_adds([0.0, 0.0, 0.0, more], Blend::Premultiplied));
    // Alpha blended: the alpha only.
    assert!(!fragment_adds([1.0, 1.0, 1.0, 0.0], Blend::Alpha));
    assert!(fragment_adds([0.0, 0.0, 0.0, more], Blend::Alpha));
    // NaN is kept.
    assert!(fragment_adds([f32::NAN; 4], Blend::Alpha));
}

// spec: SFX-154
#[test]
fn a_draws_quads_follow_its_live_particles_by_powers_of_two_with_a_margin() {
    use simple_effects::{MIN_QUADS, drawn_quads};
    // A new draw: the fewest, or its capacity's when that is less.
    assert_eq!(drawn_quads(0, 0, 10000), MIN_QUADS);
    assert_eq!(drawn_quads(0, 0, 20), 32);
    assert_eq!(drawn_quads(0, 0, 0), 1);
    // 30 live of 10000: 64 quads, not 16384.
    assert_eq!(drawn_quads(64, 30, 10000), 64);
    // Grows at once to the next power of two.
    assert_eq!(drawn_quads(64, 65, 10000), 128);
    assert_eq!(drawn_quads(64, 3000, 10000), 4096);
    assert_eq!(drawn_quads(4096, 9999, 10000), 16384);
    // Never above the capacity's power of two.
    assert_eq!(drawn_quads(64, 5000, 100), 128);
    // Shrinks only below a quarter, then to fit.
    assert_eq!(drawn_quads(4096, 1025, 10000), 4096);
    assert_eq!(drawn_quads(4096, 1024, 10000), 1024);
    assert_eq!(drawn_quads(4096, 0, 10000), MIN_QUADS);
    // Holds every particle drawn, whatever came before.
    for prev in [0, 1, 64, 100, 4096, 16384] {
        for want in [0, 1, 63, 64, 65, 1000, 10000] {
            let q = drawn_quads(prev, want, 10000);
            assert!(
                q >= want && q.is_power_of_two() && q <= 16384,
                "{prev} {want}: {q}"
            );
        }
    }
}

// spec: SFX-156, SFX-157
#[test]
fn a_velocity_quad_along_the_world_velocity_shortens_end_on_and_sits_where_anchored() {
    use simple_effects::glam::Vec3;
    use simple_effects::{VelocityAnchor, VelocityAxis, VelocityQuad, velocity_quad};
    let pos = Vec3::ZERO;
    let vel = Vec3::new(0.0, 0.0, -10.0);
    let world = VelocityAxis {
        world: true,
        ..Default::default()
    };
    // Length size · (1 + stretch·|v|) = 2 · (1 + 0.5 · 10) = 12, width 2.
    let quad = |camera: Vec3, axis: VelocityAxis| velocity_quad(pos, vel, 2.0, 0.5, camera, axis);
    // Side-on: full length along the velocity, the side across it and the view.
    let VelocityQuad::Quad {
        centre,
        side,
        along,
        alpha,
    } = quad(Vec3::new(50.0, 0.0, 0.0), world)
    else {
        panic!("side-on draws a quad");
    };
    assert_eq!(centre, pos);
    assert_eq!(along, Vec3::new(0.0, 0.0, -12.0));
    assert!((side.length() - 2.0).abs() < 1e-6 && side.dot(along).abs() < 1e-6);
    assert_eq!(alpha, 1.0);
    // At 30° to the velocity its drawn length (across the view) is 12 · sin 30° = 6.
    let camera = Vec3::new(50.0 * 0.5, 0.0, -50.0 * 0.866_025_4);
    let VelocityQuad::Quad { along, .. } = quad(camera, world) else {
        panic!("at an angle");
    };
    let view = (pos - camera).normalize();
    let across = (along - view * along.dot(view)).length();
    assert!((across - 6.0).abs() < 1e-3, "{across}");
    // Exactly end-on (the camera on the velocity's line): nothing.
    assert_eq!(
        quad(Vec3::new(0.0, 0.0, -50.0), world),
        VelocityQuad::Nothing
    );
    assert_eq!(
        quad(Vec3::new(0.0, 0.0, 50.0), world),
        VelocityQuad::Nothing
    );
    // The projected axis (the default) end-on is the camera square, side-on the same quad.
    assert_eq!(
        quad(Vec3::new(0.0, 0.0, -50.0), VelocityAxis::default()),
        VelocityQuad::Square { alpha: 1.0 }
    );
    let VelocityQuad::Quad { along, centre, .. } =
        quad(Vec3::new(50.0, 0.0, 0.0), VelocityAxis::default())
    else {
        panic!("side-on");
    };
    assert_eq!((along, centre), (Vec3::new(0.0, 0.0, -12.0), pos));
    // At an angle the projected axis keeps its full length.
    let VelocityQuad::Quad { along, .. } = quad(camera, VelocityAxis::default()) else {
        panic!("at an angle");
    };
    assert!((along.length() - 12.0).abs() < 1e-4);
    // Too slow: the world axis takes +Y.
    let VelocityQuad::Quad { along, .. } =
        velocity_quad(pos, Vec3::ZERO, 2.0, 0.5, Vec3::new(50.0, 0.0, 0.0), world)
    else {
        panic!("a still particle");
    };
    assert_eq!(along, Vec3::new(0.0, 2.0, 0.0));
    // SFX-157: anchored at the tail, the particle sits at the quad's back end.
    let tail = VelocityAxis {
        anchor: VelocityAnchor::Tail,
        ..world
    };
    let VelocityQuad::Quad { centre, along, .. } = quad(Vec3::new(50.0, 0.0, 0.0), tail) else {
        panic!("tail");
    };
    assert_eq!(centre, Vec3::new(0.0, 0.0, -6.0));
    assert_eq!(centre - along * 0.5, pos);
}

// spec: SFX-158
#[test]
fn a_velocity_quad_fades_as_it_turns_end_on_and_is_culled_within_the_cull_angle() {
    use simple_effects::glam::Vec3;
    use simple_effects::{EndOnFade, VelocityAxis, VelocityQuad, velocity_quad};
    let f = EndOnFade::default();
    assert!((f.cull - 10f32.to_radians().cos()).abs() < 1e-6);
    assert!((f.fade - 30f32.to_radians().cos()).abs() < 1e-6);
    assert!(((f.cull - f.fade) * f.scale - 1.0).abs() < 1e-5);
    let axis = VelocityAxis {
        world: true,
        end_on_fade: Some(f),
        ..Default::default()
    };
    let vel = Vec3::new(0.0, 0.0, -10.0);
    // The camera at `deg` from the velocity's line, 100 units away.
    let at = |deg: f32| {
        let r = deg.to_radians();
        let camera = Vec3::new(100.0 * r.sin(), 0.0, 100.0 * r.cos());
        velocity_quad(Vec3::ZERO, vel, 1.0, 0.0, camera, axis)
    };
    let alpha = |q: VelocityQuad| match q {
        VelocityQuad::Quad { alpha, .. } => alpha,
        other => panic!("{other:?}"),
    };
    assert_eq!(alpha(at(60.0)), 1.0);
    assert_eq!(alpha(at(90.0)), 1.0);
    // Between 30° and 10°: ((cull − c) · scale)², c = |cos|.
    let c = 20f32.to_radians().cos();
    let k = (f.cull - c) * f.scale;
    assert!((alpha(at(20.0)) - k * k).abs() < 1e-4);
    assert!(alpha(at(29.0)) > 0.8 && alpha(at(11.0)) < 0.01);
    // Within 10° either way: nothing.
    assert_eq!(at(5.0), VelocityQuad::Nothing);
    assert_eq!(at(175.0), VelocityQuad::Nothing);
    // The fade works on the projected axis too.
    let projected = VelocityAxis {
        world: false,
        ..axis
    };
    let camera = Vec3::new(0.0, 0.0, 100.0);
    assert_eq!(
        velocity_quad(Vec3::ZERO, vel, 1.0, 0.0, camera, projected),
        VelocityQuad::Nothing
    );
}

// spec: SFX-156, SFX-157, SFX-158
#[test]
fn the_velocity_axis_is_left_out_of_files_when_default_and_reads_its_ron_form() {
    use simple_effects::{EndOnFade, Facing, VelocityAnchor, VelocityAxis};
    let mut def = EffectDef::new("v")
        .emitter(EmitterDef::new("e").appearance("streak", Facing::Velocity { stretch: 0.1 }));
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(!ron.contains("velocity_axis"), "{ron}");
    assert!(!simple_effects::codegen::to_rust(&def).contains("velocity_axis"));
    param::set(&mut def, "e.velocity_axis.world", 1.0).unwrap();
    param::set(&mut def, "e.velocity_axis.anchor", 1.0).unwrap();
    param::set(&mut def, "e.velocity_axis.end_on_fade", 1.0).unwrap();
    param::set(&mut def, "e.velocity_axis.end_on_fade.scale", 8.0).unwrap();
    let want = VelocityAxis {
        world: true,
        anchor: VelocityAnchor::Tail,
        end_on_fade: Some(EndOnFade {
            scale: 8.0,
            ..EndOnFade::default()
        }),
        length: None,
    };
    assert_eq!(def.emitters[0].appearance.velocity_axis, want);
    for path in [
        "e.velocity_axis.world",
        "e.velocity_axis.anchor",
        "e.velocity_axis.end_on_fade",
        "e.velocity_axis.end_on_fade.cull",
        "e.velocity_axis.end_on_fade.fade",
        "e.velocity_axis.end_on_fade.scale",
    ] {
        let p = param::params(&def)
            .into_iter()
            .find(|p| p.path == path)
            .unwrap_or_else(|| panic!("{path}"));
        assert!(!p.description.is_empty(), "{path}");
    }
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(ron.contains("velocity_axis:"), "{ron}");
    assert_eq!(simple_effects::io::from_ron(&ron).unwrap(), def);
    // The short form a file writes by hand.
    let mut hand = def.clone();
    hand.emitters[0].appearance.velocity_axis = VelocityAxis {
        world: true,
        anchor: VelocityAnchor::Tail,
        end_on_fade: Some(EndOnFade {
            cull: f32::from_bits(0x3f7c_1c5c),
            fade: f32::from_bits(0x3f5d_b3d7),
            scale: f32::from_bits(0x4106_b33d),
        }),
        length: None,
    };
    // The plain file without it, the short form put before its facing.
    let plain = {
        let mut d = def.clone();
        d.emitters[0].appearance.velocity_axis = VelocityAxis::default();
        simple_effects::io::to_ron(&d).unwrap()
    };
    let at = plain.find("facing:").unwrap();
    let short = format!(
        "{}velocity_axis: (world: true, anchor: Tail, end_on_fade: Some((cull: 0.98480773, \
         fade: 0.8660254, scale: 8.418759))),\n{}",
        &plain[..at],
        &plain[at..]
    );
    assert_eq!(
        simple_effects::io::from_ron(&short).unwrap(),
        hand,
        "{short}"
    );
    let rust = simple_effects::codegen::to_rust(&def);
    assert!(
        rust.contains("velocity_axis: VelocityAxis { world: true, anchor: VelocityAnchor::Tail"),
        "{rust}"
    );
    // Switched off, the fade is gone.
    param::set(&mut def, "e.velocity_axis.end_on_fade", 0.0).unwrap();
    assert_eq!(def.emitters[0].appearance.velocity_axis.end_on_fade, None);
}

// spec: SFX-356, SFX-357
#[test]
fn a_head_anchored_streak_is_a_round_sprite_stretched_backward_by_its_speed_across_the_view() {
    use simple_effects::glam::Vec3;
    use simple_effects::{
        Facing, QuadLength, VelocityAnchor, VelocityAxis, VelocityQuad, quad_reach_long,
        velocity_quad,
    };
    let axis = VelocityAxis {
        anchor: VelocityAnchor::Head,
        length: Some(QuadLength::of(1.0)),
        ..Default::default()
    };
    let (pos, size, stretch) = (Vec3::new(1.0, 2.0, 3.0), 2.0, 0.1);
    for (vel, across) in [
        (Vec3::new(30.0, 0.0, 0.0), 30.0),
        // 30 of its 50 across the view, the rest toward the camera.
        (Vec3::new(30.0, 0.0, 40.0), 30.0),
    ] {
        let camera = pos + Vec3::Z * 100.0;
        let VelocityQuad::Quad {
            centre,
            side,
            along,
            ..
        } = velocity_quad(pos, vel, size, stretch, camera, axis)
        else {
            panic!("no quad");
        };
        let front = (centre + along * 0.5 - pos).x;
        let back = (centre - along * 0.5 - pos).x;
        assert!((side.length() - size).abs() < 1e-5);
        assert!((front - size / 2.0).abs() < 1e-5, "{front}");
        assert!(
            (back + size / 2.0 + stretch * across).abs() < 1e-5,
            "{back}"
        );
        let reach = quad_reach_long(Facing::Velocity { stretch }, Some(1.0), size, vel.length());
        assert!(reach >= -back);
    }
    let mut def = EffectDef::new("v")
        .emitter(EmitterDef::new("e").appearance("streak", Facing::Velocity { stretch }));
    param::set(&mut def, "e.velocity_axis.anchor", 2.0).unwrap();
    assert_eq!(
        def.emitters[0].appearance.velocity_axis.anchor,
        VelocityAnchor::Head
    );
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert_eq!(simple_effects::io::from_ron(&ron).unwrap(), def);
    assert!(simple_effects::codegen::to_rust(&def).contains("VelocityAnchor::Head"));
}

// spec: SFX-356
#[test]
fn a_velocity_quads_own_length_follows_its_ratio_and_not_its_speed_times_its_size() {
    use simple_effects::glam::Vec3;
    use simple_effects::{
        Facing, QuadLength, VelocityAxis, VelocityQuad, quad_reach_long, velocity_quad,
    };
    let axis = VelocityAxis {
        world: true,
        length: Some(QuadLength::of(3.0)),
        ..Default::default()
    };
    let long = |size: f32, speed: f32, stretch: f32| {
        let vel = Vec3::new(0.0, 0.0, -speed);
        let camera = Vec3::new(50.0, 0.0, 0.0);
        match velocity_quad(Vec3::ZERO, vel, size, stretch, camera, axis) {
            VelocityQuad::Quad { along, side, .. } => {
                assert!((side.length() - size).abs() < 1e-6);
                along.length()
            }
            q => panic!("{q:?}"),
        }
    };
    // Three sizes long at any speed; the stretch adds length per unit of speed.
    assert_eq!((long(2.0, 1.0, 0.0), long(2.0, 40.0, 0.0)), (6.0, 6.0));
    assert_eq!(long(2.0, 4.0, 0.5), 8.0);
    // The bound holds the tail-anchored quad's far corner, and is the old one without a length.
    let f = Facing::Velocity { stretch: 0.5 };
    assert_eq!(quad_reach_long(f, Some(3.0), 2.0, 4.0), 9.0);
    assert_eq!(
        quad_reach_long(f, None, 2.0, 4.0),
        simple_effects::quad_reach(f, 2.0, 4.0)
    );
    // Its parameters, file and snippet.
    let mut def = EffectDef::new("v").emitter(EmitterDef::new("e").appearance("streak", f));
    param::set(&mut def, "e.velocity_axis.length", 1.0).unwrap();
    param::set(&mut def, "e.velocity_axis.length.ratio", 3.0).unwrap();
    let l = &mut def.emitters[0].appearance.velocity_axis.length;
    assert_eq!(*l, Some(QuadLength::of(3.0)));
    l.as_mut().unwrap().channel = Some(1);
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert_eq!(simple_effects::io::from_ron(&ron).unwrap(), def);
    let rust = simple_effects::codegen::to_rust(&def);
    assert!(
        rust.contains("length: Some(QuadLength { ratio: 3.0, channel: Some(1) })"),
        "{rust}"
    );
    param::set(&mut def, "e.velocity_axis.length", 0.0).unwrap();
    assert!(def.emitters[0].appearance.velocity_axis.is_default());
}

// spec: SFX-192, SFX-066
#[test]
fn an_effect_finishes_by_the_duration_its_controls_set() {
    // A one-shot of 0.5 s whose `forever` control multiplies the duration by 0 (no duration:
    // it never finishes) and whose `longer` control doubles it.
    let mut def = EffectDef::new("t").duration(0.5);
    def.controls = vec![
        Control::slider("forever", "Forever", (0.0, 1.0), 1.0)
            .target(ControlTarget::multiply("effect.duration")),
        Control::slider("longer", "Longer", (1.0, 2.0), 1.0)
            .target(ControlTarget::multiply("effect.duration")),
    ];
    let run = |def: &EffectDef, seconds: f32| {
        let mut fx = EffectInstance::new(Arc::new(def.clone()), 0);
        for _ in 0..(seconds * 60.0) as usize {
            fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
        }
        fx.is_finished()
    };
    assert!(run(&def, 0.6), "the authored duration");
    let mut longer = def.clone();
    param::set(&mut longer, "control.longer", 2.0).unwrap();
    assert!(!run(&longer, 0.6), "doubled: not yet at 0.6 s");
    assert!(run(&longer, 1.1));
    let mut forever = def.clone();
    param::set(&mut forever, "control.forever", 0.0).unwrap();
    assert!(!run(&forever, 5.0), "no duration: never finished");
}

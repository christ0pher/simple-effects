//! The FX2 units: what the Freelancer port's conversion of alchemy's effects needs, each an
//! opt-in field of the definition (spec simple_effects.md SFX-163..): its parameters, files and
//! Rust. The behaviour is tested against alchemy's transcriptions in `alchemy.rs`.

use simple_effects::*;

fn at<'a>(list: &'a [param::Param], path: &str) -> Option<&'a param::Param> {
    list.iter().find(|p| p.path == path)
}

/// An effect using every FX2 field.
fn every_fx2() -> EffectDef {
    EffectDef::new("fx2")
        .emitter(
            EmitterDef::new("e")
                .lod_scale(Prop::curve(
                    Input::Lod,
                    Curve::from_points(Interp::Linear, &[(0.0, 0.0), (0.5, 0.25), (1.0, 1.0)]),
                ))
                .max_live(Prop::curve(
                    Input::NodeAge,
                    Curve::from_points(Interp::Linear, &[(0.0, 4.0), (2.0, 32.0)]),
                )),
        )
        .emitter(
            EmitterDef::new("k")
                .lod_scale(Prop::Const(0.5))
                .max_live(Prop::Const(12.0)),
        )
}

// spec: SFX-163, SFX-164
#[test]
fn the_lod_curve_and_the_live_cap_are_switched_set_and_explained() {
    let mut def = EffectDef::new("t").emitter(EmitterDef::new("e").capacity(100));
    let list = param::params(&def);
    for p in ["e.lod_scale", "e.max_live"] {
        let q = at(&list, p).unwrap_or_else(|| panic!("{p}"));
        assert_eq!(q.value, 0.0, "{p} off by default");
        assert!(!q.title.is_empty() && !q.description.is_empty(), "{p}");
    }
    assert!(at(&list, "e.lod_scale.value.kind").is_none());
    // On: a linear curve over the LOD (counts as without), the capacity as the cap.
    assert!(param::set(&mut def, "e.lod_scale", 1.0).unwrap());
    assert!(param::set(&mut def, "e.max_live", 1.0).unwrap());
    let e = &def.emitters[0];
    let ctx = |lod: f32| Ctx {
        intensity: 0.0,
        lod,
        node_age: 0.0,
        particle_age_norm: 0.0,
        particle_speed: 0.0,
        params: [0.0; MAX_PARAMS],
        strip: 0.0,
    };
    for lod in [0.0, 0.3, 1.0] {
        assert_eq!(e.count_factor(lod, &ctx(lod)), lod);
    }
    assert_eq!(e.live_room(40, &ctx(1.0)), 60);
    let list = param::params(&def);
    for p in [
        "e.lod_scale.value.kind",
        "e.lod_scale.value.keys[1].value",
        "e.max_live.value",
    ] {
        let q = at(&list, p).unwrap_or_else(|| panic!("{p}"));
        assert!(!q.title.is_empty() && !q.description.is_empty(), "{p}");
    }
    // The curve editor lists them.
    let mut d = def.clone();
    let paths: Vec<String> = param::props_mut(&mut d)
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert!(
        paths.contains(&"e.lod_scale.value".to_string()),
        "{paths:?}"
    );
    assert!(paths.contains(&"e.max_live.value".to_string()), "{paths:?}");
    param::set(&mut def, "e.max_live.value", 12.0).unwrap();
    assert_eq!(def.emitters[0].max_live, Some(Prop::Const(12.0)));
    // Off again: none.
    param::set(&mut def, "e.lod_scale", 0.0).unwrap();
    assert_eq!(def.emitters[0].lod_scale, None);
}

// spec: SFX-163, SFX-164
#[test]
fn fx2_fields_round_trip_through_ron_and_old_files_read_none() {
    let def = every_fx2();
    let text = io::to_ron(&def).unwrap();
    assert!(
        text.contains("lod_scale: Some(") && text.contains("max_live: Some("),
        "{text}"
    );
    assert_eq!(io::from_ron(&text).unwrap(), def);
    let plain = io::to_ron(&EffectDef::new("p").emitter(EmitterDef::new("e"))).unwrap();
    assert!(
        !plain.contains("lod_scale") && !plain.contains("max_live"),
        "{plain}"
    );
    let back = io::from_ron(&plain).unwrap();
    assert_eq!(back.emitters[0].lod_scale, None);
    assert_eq!(back.emitters[0].max_live, None);
}

/// The checked-in snippet of [`every_fx2`]. Regenerate it with `SIMPLE_EFFECTS_BLESS=1`.
const SNIPPET: &str = include_str!("snippets/fx2.rs.txt");
const SNIPPET_PATH: &str = "tests/it/snippets/fx2.rs.txt";

mod snippet {
    #[allow(unused_imports)]
    use simple_effects::glam::{Vec3, Vec4};
    use simple_effects::*;
    include!("snippets/fx2.rs.txt");
}

// spec: SFX-163, SFX-164
#[test]
fn fx2_fields_round_trip_through_the_rust_snippet() {
    let def = every_fx2();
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
}

fn cone() -> EmitterDef {
    EmitterDef::new("e")
        .shape(Shape::Cone {
            half_angle: 0.3,
            radius: 0.5,
            inner_angle: 0.0,
            min_distance: 0.0,
            max_distance: 0.0,
            sampling: Sampling::Uniform,
        })
        .field(Field::noise(1.0, 0.5))
        .field(Field::LinearDrag(0.5))
}

fn at_age(node_age: f32) -> Ctx {
    Ctx {
        intensity: 0.0,
        lod: 1.0,
        node_age,
        particle_age_norm: 0.0,
        particle_speed: 0.0,
        params: [0.0; MAX_PARAMS],
        strip: 0.0,
    }
}

// spec: SFX-165
#[test]
fn animatable_numbers_are_the_shapes_and_fields_own() {
    let paths = animate::animatable_paths(&cone());
    for p in [
        "shape.radius",
        "shape.half_angle",
        "fields[0].frequency",
        "fields[0].scroll.y",
        "fields[1].k",
    ] {
        assert!(paths.contains(&p.to_string()), "{p} in {paths:?}");
        assert!(animate::animatable(&cone(), p));
    }
    for p in [
        "rate",
        "lifetime",
        "shape.sampling",
        "shape.kind",
        "",
        "fields[9].k",
    ] {
        assert!(!animate::animatable(&cone(), p), "{p}");
    }
}

// spec: SFX-165
#[test]
fn an_animation_sets_its_number_in_a_copy_each_update() {
    let grow = Curve::from_points(Interp::Linear, &[(0.0, 1.0), (2.0, 3.0)]);
    let e = cone()
        .animate("shape.radius", Prop::curve(Input::NodeAge, grow))
        .animate("fields[1].k", Prop::Const(2.0))
        .animate("fields[1].k", Prop::Const(4.0));
    let copy = animate::apply(&e, &at_age(1.0));
    let Shape::Cone { radius, .. } = copy.shape else {
        panic!()
    };
    assert_eq!(radius, 2.0);
    assert_eq!(copy.fields[1], Field::LinearDrag(4.0), "a later one wins");
    // The definition itself is unchanged; without animations no copy.
    let Shape::Cone { radius, .. } = e.shape else {
        panic!()
    };
    assert_eq!(radius, 0.5);
    let plain = cone();
    assert!(matches!(
        animate::apply(&plain, &at_age(1.0)),
        std::borrow::Cow::Borrowed(_)
    ));
}

// spec: SFX-165
#[test]
fn particles_are_born_from_the_animated_shape() {
    // A sphere's surface growing from radius 1 at the start to 5 after 2 s, no speed: each
    // burst's particles lie at the radius of its moment.
    let e = EmitterDef::new("e")
        .shape(Shape::Sphere {
            radius: 1.0,
            surface: true,
            inner_radius: 0.0,
            sampling: Sampling::Uniform,
        })
        .rate(Prop::Const(0.0))
        .speed(Prop::Const(0.0), 0.0)
        .lifetime(Prop::Const(100.0), 0.0)
        .capacity(64)
        .burst(Burst {
            time: 0.0,
            count: 4,
            ..Burst::default()
        })
        .burst(Burst {
            time: 2.0,
            count: 4,
            ..Burst::default()
        })
        .animate(
            "shape.radius",
            Prop::curve(
                Input::NodeAge,
                Curve::from_points(Interp::Linear, &[(0.0, 1.0), (2.0, 5.0)]),
            ),
        );
    let mut fx = EffectInstance::new(std::sync::Arc::new(EffectDef::new("t").emitter(e)), 9);
    let still = glam::Affine3A::IDENTITY;
    fx.update(0.0, &Inputs::default(), still);
    fx.update(2.0, &Inputs::default(), still);
    let b = &fx.batches()[0];
    let mut radii: Vec<f32> = (0..b.count as usize)
        .map(|i| glam::Vec3::from_slice(&b.particle(i)[0..3]).length())
        .collect();
    radii.sort_by(f32::total_cmp);
    for r in &radii[..4] {
        assert!((r - 1.0).abs() < 1e-4, "{radii:?}");
    }
    for r in &radii[4..] {
        assert!((r - 5.0).abs() < 1e-4, "{radii:?}");
    }
}

// spec: SFX-165
#[test]
fn a_path_that_is_not_a_shape_or_field_number_is_refused() {
    let def = EffectDef::new("t").emitter(cone().animate("rate", Prop::Const(1.0)));
    let errors = param::validate(&def).unwrap_err();
    assert!(
        errors.iter().any(|e| e.path == "e.animate[0].path"),
        "{errors:?}"
    );
    // A new animation through the parameter list drives the first number at its value.
    let mut def = EffectDef::new("t").emitter(cone());
    param::set(&mut def, "e.animate", 1.0).unwrap();
    // (The first number in the parameter list's order: the offset's x, SFX-167.)
    assert_eq!(
        def.emitters[0].animate,
        [Animate {
            path: "offset.x".into(),
            value: Prop::Const(0.0)
        }]
    );
    param::validate(&def).unwrap();
    let list = param::params(&def);
    for p in ["e.animate", "e.animate[0].value", "e.animate[0].value.kind"] {
        let q = at(&list, p).unwrap_or_else(|| panic!("{p}"));
        assert!(!q.title.is_empty() && !q.description.is_empty(), "{p}");
    }
    let mut d = def.clone();
    let paths: Vec<String> = param::props_mut(&mut d)
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert!(paths.contains(&"e.animate[0].value".to_string()));
    // Every emitter has its offset and orientation to drive: a bare point emitter too.
    let mut bare = EffectDef::new("t").emitter(EmitterDef::new("p"));
    param::set(&mut bare, "p.animate", 1.0).unwrap();
    assert_eq!(bare.emitters[0].animate[0].path, "offset.x");
}

// spec: SFX-165
#[test]
fn the_gpu_step_takes_the_animated_fields() {
    let animated = cone().simulation(Simulation::Gpu).animate(
        "fields[1].k",
        Prop::curve(
            Input::NodeAge,
            Curve::from_points(Interp::Linear, &[(0.0, 0.0), (1.0, 2.0)]),
        ),
    );
    let mut fixed = cone().simulation(Simulation::Gpu);
    fixed.fields[1] = Field::LinearDrag(1.0);
    let run = |e: EmitterDef| {
        let mut fx = EffectInstance::new(std::sync::Arc::new(EffectDef::new("t").emitter(e)), 2);
        fx.set_gpu(true);
        fx.update(0.25, &Inputs::default(), glam::Affine3A::IDENTITY);
        fx.update(0.25, &Inputs::default(), glam::Affine3A::IDENTITY);
        fx.gpu_frame(0).unwrap().step.fields.clone()
    };
    // At the age 0.5 the animated drag is 1, the fixed one's.
    assert_eq!(run(animated), run(fixed));
}

// spec: SFX-165
#[test]
fn animations_round_trip_through_ron_and_rust() {
    let def = EffectDef::new("t").emitter(cone().animate(
        "shape.radius",
        Prop::curve(
            Input::NodeAge,
            Curve::from_points(Interp::Linear, &[(0.0, 1.0), (2.0, 3.0)]),
        ),
    ));
    let text = io::to_ron(&def).unwrap();
    assert!(
        text.contains("animate: [") && text.contains("\"shape.radius\""),
        "{text}"
    );
    assert_eq!(io::from_ron(&text).unwrap(), def);
    assert!(
        !io::to_ron(&EffectDef::new("t").emitter(cone()))
            .unwrap()
            .contains("animate")
    );
    let rust = codegen::to_rust(&def);
    assert!(
        rust.contains("animate: vec![") && rust.contains("path: \"shape.radius\".into()"),
        "{rust}"
    );
}

// spec: SFX-165
#[test]
fn the_gpu_tables_follow_an_animated_field_strength() {
    let radial = |strength: f32| {
        EmitterDef::new("e")
            .simulation(Simulation::Gpu)
            .rate(Prop::Const(20.0))
            .lifetime(Prop::Const(10.0), 0.0)
            .field(Field::radial(glam::Vec3::ZERO, strength, 5.0))
    };
    let animated = radial(1.0).animate(
        "fields[0].strength",
        Prop::curve(
            Input::NodeAge,
            Curve::from_points(Interp::Linear, &[(0.0, 0.0), (1.0, 4.0)]),
        ),
    );
    let run = |e: EmitterDef, steps: usize| {
        let mut fx = EffectInstance::new(std::sync::Arc::new(EffectDef::new("t").emitter(e)), 2);
        fx.set_gpu(true);
        for _ in 0..steps {
            fx.update(0.25, &Inputs::default(), glam::Affine3A::IDENTITY);
        }
        fx.gpu_frame(0).unwrap().tables.as_ref().clone()
    };
    // At 0.5 s the animated strength is 2, at 0.75 s 3: the tables are those of constant fields.
    assert_eq!(run(animated.clone(), 2), run(radial(2.0), 2));
    assert_eq!(run(animated, 3), run(radial(3.0), 3));
}

// spec: SFX-165
#[test]
fn an_edit_that_takes_a_number_away_drops_its_animations() {
    let mut def = EffectDef::new("t").emitter(
        cone()
            .animate("fields[1].k", Prop::Const(2.0))
            .animate("shape.radius", Prop::Const(1.0)),
    );
    // One field fewer: the drag the first one drove is gone.
    param::set(&mut def, "e.fields", 1.0).unwrap();
    assert_eq!(def.emitters[0].animate.len(), 1);
    assert_eq!(def.emitters[0].animate[0].path, "shape.radius");
    param::validate(&def).unwrap();
    // A sphere has a radius too; a box has none: its animation goes.
    let sphere = param::SHAPES.iter().position(|s| *s == "sphere").unwrap() as f32;
    let cube = param::SHAPES.iter().position(|s| *s == "box").unwrap() as f32;
    param::set(&mut def, "e.shape", sphere).unwrap();
    assert_eq!(def.emitters[0].animate.len(), 1);
    param::set(&mut def, "e.shape", cube).unwrap();
    assert!(def.emitters[0].animate.is_empty());
    param::validate(&def).unwrap();
}

/// A narrow cone of fast particles, no fields.
fn jet() -> EmitterDef {
    EmitterDef::new("e")
        .shape(Shape::Cone {
            half_angle: 0.05,
            radius: 0.0,
            inner_angle: 0.0,
            min_distance: 0.0,
            max_distance: 0.0,
            sampling: Sampling::Uniform,
        })
        .rate(Prop::Const(40.0))
        .speed(Prop::Const(5.0), 0.0)
        .lifetime(Prop::Const(10.0), 0.0)
        .capacity(256)
}

/// The particles' velocities after `n` updates of 0.1 s at `at`.
fn velocities(e: EmitterDef, at: glam::Affine3A, n: usize, gpu: bool) -> Vec<glam::Vec3> {
    let mut fx = EffectInstance::new(std::sync::Arc::new(EffectDef::new("t").emitter(e)), 4);
    fx.set_gpu(gpu);
    for _ in 0..n {
        fx.update(0.1, &Inputs::default(), at);
    }
    let b = &fx.batches()[0];
    (0..b.count as usize)
        .map(|i| glam::Vec3::from_slice(&b.particle(i)[4..7]))
        .collect()
}

// spec: SFX-167
#[test]
fn an_orientation_turns_the_shape() {
    let still = glam::Affine3A::IDENTITY;
    // Unturned: around -Z; turned 90° about y: around -X.
    for v in velocities(jet(), still, 3, false) {
        assert!(v.normalize().dot(glam::Vec3::NEG_Z) > 0.99, "{v}");
    }
    let turned = jet().orientation(glam::Vec3::new(0.0, 90.0, 0.0));
    for v in velocities(turned, still, 3, false) {
        assert!(v.normalize().dot(glam::Vec3::NEG_X) > 0.99, "{v}");
    }
    // Zero is exactly as before (the same samples, bit for bit).
    let zero = jet().orientation(glam::Vec3::ZERO);
    let bits = |v: Vec<glam::Vec3>| -> Vec<[u32; 3]> {
        v.iter().map(|x| x.to_array().map(f32::to_bits)).collect()
    };
    assert_eq!(
        bits(velocities(zero, still, 3, false)),
        bits(velocities(jet(), still, 3, false))
    );
    // Its numbers and the offset's are animatable; an animation turns it over time.
    for p in ["orientation.x", "orientation.y", "offset.x"] {
        assert!(animate::animatable(&jet(), p), "{p}");
    }
    let swing = jet().animate(
        "orientation.y",
        Prop::curve(
            Input::NodeAge,
            Curve::from_points(Interp::Linear, &[(0.0, 0.0), (1.0, 90.0)]),
        ),
    );
    let late = velocities(swing, still, 10, false);
    let last = late.last().unwrap().normalize();
    assert!(
        last.dot(glam::Vec3::NEG_X) > 0.99,
        "the newest at 90°: {last}"
    );
    // Listed, explained, written.
    let def = EffectDef::new("t").emitter(jet().orientation(glam::Vec3::new(10.0, 20.0, 30.0)));
    let list = param::params(&def);
    let q = at(&list, "e.orientation.y").unwrap();
    assert_eq!(q.value, 20.0);
    assert!(!q.title.is_empty() && !q.description.is_empty() && q.unit == "degrees");
    let text = io::to_ron(&def).unwrap();
    assert!(
        text.contains("orientation: Vec3(10.0, 20.0, 30.0)"),
        "{text}"
    );
    assert_eq!(io::from_ron(&text).unwrap(), def);
    assert!(
        !io::to_ron(&EffectDef::new("t").emitter(jet()))
            .unwrap()
            .contains("orientation")
    );
    assert!(codegen::to_rust(&def).contains("orientation: Vec3::new(10.0, 20.0, 30.0)"));
}

// spec: SFX-168
#[test]
fn fields_in_the_effects_frame_turn_with_it() {
    // Gravity down, the effect upside down (turned 180° about z), no speed.
    let fall = |space: FieldSpace| {
        jet()
            .speed(Prop::Const(0.0), 0.0)
            .field(Field::Gravity(glam::Vec3::new(0.0, -10.0, 0.0)))
            .field_space(space)
    };
    let flipped = glam::Affine3A::from_rotation_z(std::f32::consts::PI);
    let world = velocities(fall(FieldSpace::World), flipped, 3, false);
    let effect = velocities(fall(FieldSpace::Effect), flipped, 3, false);
    // (The newest particle, born at the end of the update, has not moved yet.)
    assert!(
        world.iter().all(|v| v.y <= 0.0) && world.iter().any(|v| v.y < 0.0),
        "world gravity falls"
    );
    assert!(
        effect.iter().all(|v| v.y >= 0.0) && effect.iter().any(|v| v.y > 0.0),
        "the effect's falls toward its own floor"
    );
    // The GPU step gets the same turned vector as a world gravity turned by hand.
    let step = |e: EmitterDef| {
        let mut fx = EffectInstance::new(std::sync::Arc::new(EffectDef::new("t").emitter(e)), 4);
        fx.set_gpu(true);
        fx.update(0.1, &Inputs::default(), flipped);
        fx.update(0.1, &Inputs::default(), flipped);
        fx.gpu_frame(0).unwrap().step.fields.clone()
    };
    let by_hand = jet()
        .speed(Prop::Const(0.0), 0.0)
        .field(Field::Gravity(
            glam::Quat::from_rotation_z(std::f32::consts::PI) * glam::Vec3::new(0.0, -10.0, 0.0),
        ))
        .simulation(Simulation::Gpu);
    assert_eq!(
        step(fall(FieldSpace::Effect).simulation(Simulation::Gpu)),
        step(by_hand)
    );
    // A local emitter's fields are in the instance's frame already: no copy.
    let mut local = fall(FieldSpace::Effect);
    local.space = Space::Local;
    assert!(animate::for_update(&local, &at_age(0.0), glam::Quat::IDENTITY).is_none());
    // Listed, explained, written.
    let def = EffectDef::new("t").emitter(fall(FieldSpace::Effect));
    let q = at(&param::params(&def), "e.field_space").unwrap().clone();
    assert_eq!(q.value, 1.0);
    assert!(!q.title.is_empty() && !q.description.is_empty());
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("field_space: Effect"), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    assert!(codegen::to_rust(&def).contains("field_space: FieldSpace::Effect"));
}

// spec: SFX-167
#[test]
fn the_orientation_turns_about_x_then_the_turned_y() {
    // Rx(90°)·Ry(90°): -Z turned 90° about y is -X, then about x stays -X; a sample along +Y
    // turned about y stays +Y, then 90° about x is +Z.
    let e = jet().orientation(glam::Vec3::new(90.0, 90.0, 0.0));
    let q = e.orientation_quat();
    assert!((q * glam::Vec3::NEG_Z - glam::Vec3::NEG_X).length() < 1e-5);
    assert!((q * glam::Vec3::Y - glam::Vec3::Z).length() < 1e-5);
    for v in velocities(e, glam::Affine3A::IDENTITY, 3, false) {
        assert!(v.normalize().dot(glam::Vec3::NEG_X) > 0.99, "{v}");
    }
}

// spec: SFX-165, SFX-168
#[test]
fn an_animated_gravity_in_the_effects_frame_is_turned_after_it_is_set() {
    let flipped = glam::Quat::from_rotation_z(std::f32::consts::PI);
    let e = jet()
        .field(Field::Gravity(glam::Vec3::ZERO))
        .field_space(FieldSpace::Effect)
        .animate("fields[0].y", Prop::Const(-10.0));
    let copy = animate::for_update(&e, &at_age(0.0), flipped).unwrap();
    // Set to (0, -10, 0) in the effect's frame, then turned upside down: (0, 10, 0).
    let Field::Gravity(g) = copy.fields[0] else {
        panic!()
    };
    assert!((g - glam::Vec3::new(0.0, 10.0, 0.0)).length() < 1e-4, "{g}");
}

// spec: SFX-169
#[test]
fn the_emission_mode_is_listed_explained_and_written() {
    let def = EffectDef::new("t").emitter(jet().emission(Emission::Alchemy));
    let q = at(&param::params(&def), "e.emission").unwrap().clone();
    assert_eq!(q.value, 1.0);
    assert!(!q.title.is_empty() && !q.description.is_empty());
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("emission: Alchemy"), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    assert!(
        !io::to_ron(&EffectDef::new("t").emitter(jet()))
            .unwrap()
            .contains("emission")
    );
    assert!(codegen::to_rust(&def).contains("emission: Emission::Alchemy"));
}

// spec: SFX-171
#[test]
fn the_dust_field_is_a_field_kind_on_the_cpu_and_written() {
    let mut def = EffectDef::new("t").emitter(jet().field(Field::LinearDrag(1.0)));
    let dust = param::FIELDS.iter().position(|k| *k == "dust").unwrap() as f32;
    assert!(param::set(&mut def, "e.fields[0].kind", dust).unwrap());
    assert_eq!(
        def.emitters[0].fields[0],
        Field::Dust {
            center: glam::Vec3::ZERO,
            radius: 5.0
        }
    );
    let list = param::params(&def);
    for p in [
        "e.fields[0].radius",
        "e.fields[0].center.z",
        "e.fields[0].kind",
    ] {
        let q = at(&list, p).unwrap_or_else(|| panic!("{p}"));
        assert!(!q.title.is_empty() && !q.description.is_empty(), "{p}");
    }
    assert!(
        at(&list, "e.fields[0].radius")
            .unwrap()
            .title
            .contains("Dust")
    );
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("Dust("), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    assert!(
        codegen::to_rust(&def)
            .contains("Field::Dust { center: Vec3::new(0.0, 0.0, 0.0), radius: 5.0 }")
    );
    let on_gpu = EffectDef::new("t").emitter(def.emitters[0].clone().simulation(Simulation::Gpu));
    assert!(gpu::unsupported(&on_gpu, 0).contains(&gpu::Unsupported::DustField));
}

// spec: SFX-172
#[test]
fn alchemy_emission_does_not_spawn_what_would_die_at_once() {
    let count = |e: EmitterDef| {
        let mut fx = EffectInstance::new(std::sync::Arc::new(EffectDef::new("t").emitter(e)), 6);
        fx.update(0.25, &Inputs::default(), glam::Affine3A::IDENTITY);
        fx.batches()[0].rows()
    };
    // A life below 0.01 s: alchemy spawns none, carry spawns them.
    let brief = jet().lifetime(Prop::Const(0.005), 0.0);
    assert!(count(brief.clone().emission(Emission::Alchemy)).is_empty());
    assert!(!count(brief.lifetime(Prop::Const(0.5), 0.0)).is_empty());
    // A box of starts with a kill region removing the half above y = 0: alchemy spawns only the
    // lower half, with the same random draws as without the region.
    let cube = jet()
        .shape(Shape::Box {
            half_extents: glam::Vec3::splat(1.0),
            surface: false,
            aim: Aim::Outward,
        })
        .speed(Prop::Const(0.0), 0.0)
        .emission(Emission::Alchemy);
    let region = Field::Kill {
        bounds: Bounds::Box {
            center: glam::Vec3::new(0.0, 1.0, 0.0),
            half_extents: glam::Vec3::new(2.0, 1.0, 2.0),
        },
        inside: true,
    };
    let all = count(cube.clone());
    let kept = count(cube.field(region));
    assert!(!kept.is_empty() && kept.len() < all.len());
    assert!(kept.iter().all(|r| r.position.y <= 0.0));
    let below: Vec<u32> = all
        .iter()
        .filter(|r| r.position.y <= 0.0)
        .map(|r| r.seed)
        .collect();
    let kept_seeds: Vec<u32> = kept.iter().map(|r| r.seed).collect();
    assert_eq!(kept_seeds, below, "the draws are taken all the same");
}

/// A resting box of starts, half extent `h`.
fn dusty(h: f32, lifetime: f32) -> EmitterDef {
    EmitterDef::new("e")
        .shape(Shape::Box {
            half_extents: glam::Vec3::splat(h),
            surface: false,
            aim: Aim::Outward,
        })
        .rate(Prop::Const(400.0))
        .speed(Prop::Const(0.0), 0.0)
        .lifetime(Prop::Const(lifetime), 0.0)
        .capacity(1024)
}

fn rows_after(
    def: EffectDef,
    at: glam::Affine3A,
    n: usize,
) -> Vec<simple_effects::batch::ParticleRow> {
    let mut fx = EffectInstance::new(std::sync::Arc::new(def), 6);
    for _ in 0..n {
        fx.update(0.25, &Inputs::default(), at);
    }
    fx.batches()[0].rows()
}

// spec: SFX-172
#[test]
fn alchemy_spawns_nothing_the_dust_field_kills_or_ages_past_its_life() {
    let dust = Field::Dust {
        center: glam::Vec3::ZERO,
        radius: 2.0,
    };
    let one = |lifetime: f32| {
        let e = dusty(3.0, lifetime)
            .field(dust.clone())
            .emission(Emission::Alchemy);
        rows_after(EffectDef::new("t").emitter(e), glam::Affine3A::IDENTITY, 1)
    };
    // A long life: only the starts inside the sphere, each with its own age (not the dust's).
    let all = one(100.0);
    assert!(!all.is_empty());
    for r in &all {
        assert!(r.position.length() <= 2.0, "{}", r.position);
        assert!(r.age < 0.25 + 1e-5, "{}", r.age);
    }
    // A life of 4 s: nothing whose dust age (up to 10) is past it.
    let short = one(4.0);
    assert!(!short.is_empty() && short.len() < all.len());
    for r in &short {
        let a = simple_effects::field::dust_age(r.position, 2.0).unwrap();
        assert!(a <= 4.0, "{} {a}", r.position);
    }
    // Carry spawns them all; the next step removes what is outside.
    let carry = rows_after(
        EffectDef::new("t").emitter(dusty(3.0, 100.0).field(dust)),
        glam::Affine3A::IDENTITY,
        1,
    );
    assert!(carry.iter().any(|r| r.position.length() > 2.0));
}

// spec: SFX-172
#[test]
fn the_shortest_alchemy_life_is_compared_as_alchemy_does() {
    let n = |lifetime: f32| {
        let e = dusty(1.0, lifetime).emission(Emission::Alchemy);
        let mut fx = EffectInstance::new(std::sync::Arc::new(EffectDef::new("t").emitter(e)), 6);
        // 400 a second for 5 ms (0.005f32, just under): one to spawn, at age 0.
        fx.update(0.005, &Inputs::default(), glam::Affine3A::IDENTITY);
        fx.live()
    };
    // 0.01f32 is just under 0.01: refused; a little more is spawned.
    assert_eq!(n(0.01), 0);
    assert_eq!(n(0.0101), 1);
}

// spec: SFX-172
#[test]
fn a_singular_transform_does_not_block_every_spawn() {
    let e = dusty(1.0, 10.0)
        .emission(Emission::Alchemy)
        .field(Field::Kill {
            bounds: Bounds::Sphere {
                center: glam::Vec3::ZERO,
                radius: 5.0,
            },
            inside: false,
        });
    let flat = glam::Affine3A::from_scale_rotation_translation(
        glam::Vec3::ZERO,
        glam::Quat::IDENTITY,
        glam::Vec3::new(1.0, 2.0, 3.0),
    );
    assert!(!rows_after(EffectDef::new("t").emitter(e), flat, 1).is_empty());
}

// spec: SFX-171
#[test]
fn the_last_dust_field_decides() {
    let small = Field::Dust {
        center: glam::Vec3::ZERO,
        radius: 1.0,
    };
    let big = Field::Dust {
        center: glam::Vec3::ZERO,
        radius: 2.0,
    };
    let rest = |fields: [Field; 2]| {
        let e = dusty(1.5, 100.0)
            .field(fields[0].clone())
            .field(fields[1].clone());
        rows_after(EffectDef::new("t").emitter(e), glam::Affine3A::IDENTITY, 2)
    };
    let between = |rows: &[simple_effects::batch::ParticleRow]| {
        rows.iter()
            .filter(|r| r.age > 0.3 && (1.0..=2.0).contains(&r.position.length()))
            .count()
    };
    // Killed by the small sphere, then given an age by the big one: alive.
    assert!(between(&rest([small.clone(), big.clone()])) > 0);
    // The other way round the small one decides: none between the spheres survive.
    assert_eq!(between(&rest([big, small])), 0);
}

// spec: SFX-171
#[test]
fn the_dust_field_follows_the_instance_and_its_kills_are_deaths() {
    let turned = glam::Affine3A::from_rotation_translation(
        glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        glam::Vec3::new(10.0, 0.0, 0.0),
    );
    let centre = glam::Vec3::new(0.0, 0.0, 1.0);
    let def = EffectDef::new("t")
        .emitter(dusty(3.0, 100.0).field(Field::Dust {
            center: centre,
            radius: 2.0,
        }))
        .emitter(
            EmitterDef::new("c")
                .rate(Prop::Const(0.0))
                .lifetime(Prop::Const(100.0), 0.0)
                .capacity(4096)
                .trigger("e", TriggerEvent::Death, 1),
        );
    let mut fx = EffectInstance::new(std::sync::Arc::new(def), 6);
    fx.update(0.25, &Inputs::default(), turned);
    fx.update(0.25, &Inputs::default(), turned);
    let inverse = turned.inverse();
    let olds: Vec<_> = fx.batches()[0]
        .rows()
        .into_iter()
        .filter(|r| r.age > 0.3)
        .collect();
    assert!(!olds.is_empty());
    for r in &olds {
        let local = inverse.transform_point3(r.position) - centre;
        let a = simple_effects::field::dust_age(local, 2.0).expect("inside");
        assert!((r.age - (a + 0.25)).abs() < 1e-4, "{local} {} {a}", r.age);
    }
    // The particles the field removed spawned a child each.
    assert!(fx.batches()[1].count > 0);
}

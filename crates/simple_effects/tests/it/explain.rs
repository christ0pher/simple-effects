//! Several lights spread along an axis or over particles, the parameters' explanations and the
//! definitions' own notes (spec simple_effects.md SFX-031..SFX-033).

use proptest::prelude::*;
use simple_effects::glam::{Affine3A, Vec3, Vec4};
use simple_effects::io::{from_ron, to_ron};
use simple_effects::param::{self, validate};
use simple_effects::*;
use std::sync::Arc;

fn jet(light: LightDef) -> EffectDef {
    EffectDef::new("jet").light(light).emitter(
        EmitterDef::new("e")
            .shape(Shape::cone(0.0, 0.0))
            .rate(600.0)
            .capacity(256)
            .lifetime(0.5, 0.0)
            .speed(4.0, 0.0)
            .color(color_over_life(&[
                (0.0, Vec4::new(0.0, 0.0, 4.0, 1.0)),
                (1.0, Vec4::new(2.0, 1.0, 0.0, 0.0)),
            ])),
    )
}

fn axis_light(count: u32) -> LightDef {
    LightDef {
        offset: Vec3::new(0.0, 0.0, -1.0),
        color: Prop::curve(
            Input::ParticleAgeNorm,
            Curve::linear(&[(0.0, Vec3::new(0.0, 0.0, 1.0)), (1.0, Vec3::X)]),
        ),
        intensity: Prop::Const(8000.0),
        range: Prop::Const(5.0),
        count,
        radius: Prop::Const(0.0),
        smoothing: 0.0,
        spread: LightSpread::Axis {
            length: Prop::curve(Input::Intensity, Curve::linear(&[(0.0, 0.0), (1.0, 6.0)])),
        },
    }
}

// spec: SFX-031
#[test]
fn axis_lights_stand_along_minus_z_and_share_the_intensity() {
    let mut fx = EffectInstance::new(Arc::new(jet(axis_light(4))), 0);
    let at = Affine3A::from_translation(Vec3::new(10.0, 0.0, 0.0));
    let inputs = Inputs {
        intensity: 0.5,
        ..Inputs::default()
    };
    fx.update(1.0 / 60.0, &inputs, at);
    let lights = fx.lights();
    assert_eq!(lights.len(), 4);
    // Length 3 at intensity 0.5: from z = -1 to z = -4, evenly.
    for (k, l) in lights.iter().enumerate() {
        let u = k as f32 / 3.0;
        assert_eq!(l.position, Vec3::new(10.0, 0.0, -1.0 - 3.0 * u));
        assert_eq!(l.intensity, 2000.0, "each gets a quarter");
        assert_eq!(l.range, 5.0);
        // Coloured by the light's curve at its place along the axis.
        assert_eq!(l.color, Vec3::new(u, 0.0, 1.0 - u));
    }
    assert_eq!(fx.light(), Some(lights[0]));
    // One light on an axis stands at the offset with all of it.
    let mut one = EffectInstance::new(Arc::new(jet(axis_light(1))), 0);
    one.update(1.0 / 60.0, &inputs, at);
    assert_eq!(one.lights().len(), 1);
    assert_eq!(one.lights()[0].position, Vec3::new(10.0, 0.0, -1.0));
    assert_eq!(one.lights()[0].intensity, 8000.0);
    // A count past the maximum makes MAX_LIGHTS lights.
    let mut many = EffectInstance::new(Arc::new(jet(axis_light(100))), 0);
    many.update(1.0 / 60.0, &inputs, at);
    assert_eq!(many.lights().len(), MAX_LIGHTS as usize);
    assert_eq!(jet(axis_light(100)).light_count(), MAX_LIGHTS as usize);
}

// spec: SFX-031
#[test]
fn point_lights_share_the_offset() {
    let light = LightDef {
        count: 2,
        ..LightDef::default()
    };
    let mut fx = EffectInstance::new(Arc::new(jet(light)), 0);
    fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(fx.lights().len(), 2);
    for l in fx.lights() {
        assert_eq!(l.position, Vec3::ZERO);
        assert_eq!(l.intensity, 25_000.0);
    }
}

// spec: SFX-031
#[test]
fn particle_lights_sit_on_live_particles_with_their_hue_and_alpha() {
    let light = LightDef {
        offset: Vec3::ZERO,
        color: Prop::Const(Vec3::ONE),
        intensity: Prop::Const(9000.0),
        range: Prop::Const(3.0),
        count: 3,
        spread: LightSpread::Particles { emitter: 0 },
        ..LightDef::default()
    };
    let mut fx = EffectInstance::new(Arc::new(jet(light)), 7);
    // Before any particle: three dark lights at the offset.
    fx.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(fx.lights().len(), 3);
    assert!(fx.lights().iter().all(|l| l.intensity == 0.0));
    for _ in 0..20 {
        fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
    }
    let pool = fx.pool(0);
    let live = pool.len();
    assert!(live > 30);
    for (k, l) in fx.lights().iter().enumerate() {
        let i = (((k as f32 + 0.5) * live as f32 / 3.0) as usize).min(live - 1);
        assert_eq!(l.position, pool.position[i]);
        let a = (pool.age[i] / pool.lifetime[i]).clamp(0.0, 1.0);
        let c = Vec4::new(0.0, 0.0, 4.0, 1.0).lerp(Vec4::new(2.0, 1.0, 0.0, 0.0), a);
        let rgb = c.truncate();
        let hue = rgb / rgb.max_element();
        assert!((l.color - hue).abs().max_element() < 1e-5, "{:?}", l.color);
        assert!((l.intensity - 3000.0 * c.w).abs() < 1e-2);
    }
}

// spec: SFX-031
#[test]
fn the_lights_count_and_spread_are_parameters() {
    let mut def = jet(LightDef::default());
    assert_eq!(param::get(&def, "lights[0].count"), Some(1.0));
    assert_eq!(param::get(&def, "lights[0].spread"), Some(0.0));
    param::set(&mut def, "lights[0].count", 5.0).unwrap();
    assert!(
        param::set(&mut def, "lights[0].spread", 1.0).unwrap(),
        "structural"
    );
    let l = &def.lights[0];
    assert_eq!(l.count, 5);
    assert_eq!(
        l.spread,
        LightSpread::Axis {
            length: Prop::Const(2.0)
        }
    );
    param::set(&mut def, "lights[0].spread.length.kind", 1.0).unwrap();
    assert!(param::get(&def, "lights[0].spread.length.keys[1].value").is_some());
    param::set(&mut def, "lights[0].count", 99.0).unwrap();
    assert_eq!(def.lights[0].count, MAX_LIGHTS);
    param::set(&mut def, "lights[0].spread", 2.0).unwrap();
    assert_eq!(param::get(&def, "lights[0].spread.emitter"), Some(0.0));
    param::set(&mut def, "lights[0].spread.emitter", 3.0).unwrap();
    assert_eq!(
        def.lights[0].spread,
        LightSpread::Particles { emitter: 0 },
        "only emitter 0 exists"
    );
    assert_eq!(validate(&def), Ok(()));
    let mut bad = def.clone();
    bad.lights[0].spread = LightSpread::Particles { emitter: 4 };
    bad.lights[0].count = 0;
    let errors = validate(&bad).unwrap_err();
    assert!(errors.iter().any(|e| e.path == "lights[0].count"));
    assert!(errors.iter().any(|e| e.path == "lights[0].spread.emitter"));
    // Round trips with its lights; an older file without `count`/`spread` reads one point.
    assert_eq!(from_ron(&to_ron(&def).unwrap()).unwrap(), def);
    let old = to_ron(&jet(LightDef::default()))
        .unwrap()
        .replace("count: 1,", "")
        .replace("spread: Point,", "");
    assert!(!old.contains("spread"));
    assert_eq!(from_ron(&old).unwrap().lights, vec![LightDef::default()]);
}

// spec: SFX-032
#[test]
fn every_parameter_is_explained() {
    let def = jet(axis_light(3))
        .emitter(
            EmitterDef::new("b")
                .shape(Shape::sphere(1.0, true))
                .burst(Burst {
                    time: 0.0,
                    count: 4,
                    repeat: Some(1.0),
                    ..Default::default()
                })
                .field(Field::Gravity(Vec3::NEG_Y))
                .field(Field::LinearDrag(1.0))
                .custom("tint", Prop::Const(Vec4::ONE))
                .appearance("default", Facing::Velocity { stretch: 0.1 }),
        )
        .duration(2.0);
    let list = param::params(&def);
    for p in &list {
        assert!(!p.title.is_empty(), "{} has no title", p.path);
        assert!(!p.description.is_empty(), "{} has no description", p.path);
        assert!(!p.title.contains('['), "{}: {}", p.path, p.title);
        match p.kind {
            param::ParamKind::Float { .. } | param::ParamKind::Int { .. } => {
                assert!(p.typical.is_some(), "{}", p.path)
            }
            _ => assert!(p.typical.is_none(), "{}", p.path),
        }
    }
    let at = |path: &str| list.iter().find(|p| p.path == path).unwrap();
    assert_eq!(at("e.rate").unit, "particles/s");
    assert_eq!(at("e.rate").title, "Rate");
    assert_eq!(at("e.lifetime").unit, "s");
    assert_eq!(at("e.shape.half_angle").unit, "rad");
    assert_eq!(
        at("e.color.keys[1].value.a").title,
        "Colour · key 1 (alpha)"
    );
    assert_eq!(at("e.color.keys[1].value.a").unit, "linear RGBA");
    // A key's time is in its input's unit.
    assert_eq!(at("e.color.keys[1].t").unit, "fraction of life");
    assert_eq!(at("lights[0].spread.length.keys[1].t").unit, "0..1");
    assert_eq!(at("lights[0].intensity").unit, "lm");
    assert_eq!(at("lights[0].count").unit, "lights");
    assert_eq!(at("b.bursts[0].repeat").title, "Burst repeat");
    assert_eq!(at("b.fields[0].y").unit, "units/s²");
    assert_eq!(at("b.fields[1].k").unit, "1/s");
    assert_eq!(at("b.custom.tint.r").title, "Custom `tint` (red)");
    assert_eq!(at("effect.duration").unit, "s (0 = forever)");
    assert!(at("e.rate.kind").description.contains("curve2"));
    assert_eq!(at("e.speed").typical, Some((0.0, 50.0)));
    // The inputs a curve can read are explained too.
    assert_eq!(doc::input(Input::Intensity).unit, "0..1");
    assert_eq!(doc::input(Input::NodeAge).unit, "s");
}

// spec: SFX-033
#[test]
fn a_definitions_notes_reach_its_parameters_and_round_trip() {
    let def = jet(LightDef::default()).describe("A jet.").emitter(
        EmitterDef::new("hot")
            .custom("heat", Prop::Const(Vec4::X))
            .describe_channel("heat", "heat.x whitens the centre")
            .describe("The hot part."),
    );
    assert_eq!(def.description, "A jet.");
    assert_eq!(def.emitters[1].description, "The hot part.");
    let list = param::params(&def);
    let heat = list.iter().find(|p| p.path == "hot.custom.heat.r").unwrap();
    assert_eq!(heat.note.as_deref(), Some("heat.x whitens the centre"));
    assert!(
        list.iter()
            .filter(|p| p.path.starts_with("e."))
            .all(|p| p.note.is_none())
    );
    let text = to_ron(&def).unwrap();
    assert!(text.contains("description: \"The hot part.\""));
    assert_eq!(from_ron(&text).unwrap(), def);
    // Empty notes are left out of the file, and a file without them reads empty ones.
    let plain = jet(LightDef::default());
    assert!(!to_ron(&plain).unwrap().contains("description"));
    let rust = codegen::to_rust(&def);
    assert!(rust.contains("description: \"A jet.\".into(),"));
    assert!(rust.contains("description: \"heat.x whitens the centre\".into(),"));
    assert!(rust.contains("description: String::new(),"));
}

proptest! {
    // spec: SFX-033
    #[test]
    fn any_notes_round_trip_through_ron(a in ".{0,40}", b in ".{0,40}", c in ".{0,40}") {
        let def = jet(LightDef::default())
            .describe(a)
            .emitter(
                EmitterDef::new("x")
                    .custom("k", Prop::Const(Vec4::ONE))
                    .describe_channel("k", c)
                    .describe(b),
            );
        prop_assert_eq!(from_ron(&to_ron(&def).unwrap()).unwrap(), def);
    }
}

// spec: SFX-031, SFX-121
#[test]
fn particle_lights_take_the_tinted_colour() {
    let light = LightDef {
        offset: Vec3::ZERO,
        color: Prop::Const(Vec3::ONE),
        intensity: Prop::Const(9000.0),
        range: Prop::Const(3.0),
        count: 3,
        spread: LightSpread::Particles { emitter: 0 },
        ..LightDef::default()
    };
    let mut def = jet(light);
    def.emitters[0].blackbody = simple_effects::Blackbody {
        amount: 1.0,
        temperature: Prop::Const(1500.0),
    };
    let mut fx = EffectInstance::new(Arc::new(def), 7);
    for _ in 0..20 {
        fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
    }
    let want = simple_effects::tint::blackbody(1500.0);
    for l in fx.lights() {
        if l.intensity > 0.0 {
            assert!(
                (l.color - want).abs().max_element() < 1e-4,
                "{:?} vs {want}",
                l.color
            );
        }
    }
    assert!(fx.lights().iter().any(|l| l.intensity > 0.0));
}

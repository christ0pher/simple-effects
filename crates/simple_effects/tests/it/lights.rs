//! Light layers: emitter-shaped spots and spheres, lights following the particles in bins,
//! a light on every Nth particle, smoothing, the budget, their parameters, validation and
//! files (spec simple_effects.md SFX-040..SFX-046).

use proptest::prelude::*;
use simple_effects::glam::{Affine3A, Quat, Vec3, Vec4};
use simple_effects::io::{from_ron, to_ron};
use simple_effects::light::{AUTO_CONE_MAX, MAX_SPOT_ANGLE, bin};
use simple_effects::param::{self, validate};
use simple_effects::*;
use std::sync::Arc;

/// A straight jet along -Z: cone `half`, 400 particles/s for 0.5 s at speed 4 (reach 2).
fn jet_emitter(half: f32) -> EmitterDef {
    EmitterDef::new("e")
        .shape(Shape::cone(half, 0.1))
        .rate(400.0)
        .capacity(256)
        .lifetime(0.5, 0.2)
        .speed(4.0, 0.1)
        .size(0.5)
        .color(color_over_life(&[
            (0.0, Vec4::new(0.0, 0.0, 4.0, 1.0)),
            (1.0, Vec4::new(2.0, 1.0, 0.0, 0.2)),
        ]))
}

fn layer(spread: LightSpread, count: u32) -> LightDef {
    LightDef {
        color: Prop::Const(Vec3::ONE),
        intensity: Prop::Const(10_000.0),
        range: Prop::Const(3.0),
        count,
        spread,
        ..LightDef::default()
    }
}

fn bins(count: u32, binning: Binning, weight: BinWeight) -> LightDef {
    layer(
        LightSpread::Bins {
            emitter: 0,
            binning,
            weight,
            radius_scale: 1.0,
        },
        count,
    )
}

fn emitter_light(shape: LightShape) -> LightDef {
    layer(
        LightSpread::Emitter {
            emitter: 0,
            shape,
            softness: Prop::Const(0.2),
            falloff: Prop::Const(0.1),
            reach: true,
        },
        3,
    )
}

fn run(def: EffectDef, frames: usize, t: Affine3A) -> EffectInstance {
    let mut fx = EffectInstance::new(Arc::new(def), 5);
    for _ in 0..frames {
        fx.update(1.0 / 60.0, &Inputs::default(), t);
    }
    fx
}

/// A batch of particles at `positions` (size 1, white, opaque).
fn batch_of(positions: &[Vec3]) -> RenderBatch {
    let mut data = Vec::new();
    for p in positions {
        data.extend_from_slice(&[
            p.x, p.y, p.z, 0.5, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0,
        ]);
    }
    RenderBatch {
        emitter: 0,
        custom: 0,
        axis: false,
        capacity: positions.len() as u32,
        count: positions.len() as u32,
        data,
        bounds: None,
        unbounded: false,
    }
}

// spec: SFX-041
#[test]
fn a_cone_emitter_gets_a_spot_along_its_axis() {
    let def = EffectDef::new("x")
        .emitter(jet_emitter(0.3))
        .light(emitter_light(LightShape::Auto));
    assert_eq!(def.light_kinds(), vec![LightKind::Spot]);
    // The effect turned to stream along +X, at (1, 2, 3).
    let t = Affine3A::from_rotation_translation(
        Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
        Vec3::new(1.0, 2.0, 3.0),
    );
    let fx = run(def, 3, t);
    let l = fx.lights()[0];
    let spot = l.spot.expect("a spot");
    assert!((spot.direction - Vec3::X).length() < 1e-5, "{spot:?}");
    assert!((spot.outer - 0.5).abs() < 1e-6, "half angle + softness");
    assert!((spot.inner - 0.4).abs() < 1e-6, "outer - falloff");
    assert_eq!(l.position, Vec3::new(1.0, 2.0, 3.0));
    // Range: the set 3 plus the reach, speed × lifetime = 2; radius: the cone's disc.
    assert!((l.range - 5.0).abs() < 1e-5, "{}", l.range);
    assert!((l.radius - 0.1).abs() < 1e-6);
    assert_eq!(l.intensity, 10_000.0);
    // A cone too wide for a spot is clamped below π/2; Auto makes it a sphere.
    let wide = EffectDef::new("w")
        .emitter(jet_emitter(1.5))
        .light(emitter_light(LightShape::Cone));
    let s = run(wide, 2, Affine3A::IDENTITY).lights()[0].spot.unwrap();
    assert!(s.outer < std::f32::consts::FRAC_PI_2 && s.outer == MAX_SPOT_ANGLE);
    let auto = EffectDef::new("a")
        .emitter(jet_emitter(AUTO_CONE_MAX + 0.1))
        .light(emitter_light(LightShape::Auto));
    assert_eq!(auto.light_kinds(), vec![LightKind::Point]);
    let p = run(auto, 2, Affine3A::IDENTITY).lights()[0];
    assert!(p.spot.is_none());
    // A point emitter: a sphere at its origin.
    let point = EffectDef::new("p")
        .emitter(EmitterDef::new("e").offset(Vec3::new(0.0, 1.0, 0.0)))
        .light(emitter_light(LightShape::Auto));
    let fx = run(point, 1, Affine3A::IDENTITY);
    assert_eq!(fx.lights()[0].position, Vec3::Y);
    assert!(fx.lights()[0].spot.is_none());
}

// spec: SFX-041
#[test]
fn a_tube_and_a_disc_share_their_intensity() {
    let def = EffectDef::new("x")
        .emitter(jet_emitter(0.2))
        .light(emitter_light(LightShape::Tube));
    let fx = run(def, 2, Affine3A::IDENTITY);
    let lights = fx.lights();
    assert_eq!(lights.len(), 3);
    // Along -Z over the reach (2): the middles of three equal parts.
    for (k, l) in lights.iter().enumerate() {
        let z = -2.0 * (k as f32 + 0.5) / 3.0;
        assert!((l.position - Vec3::new(0.0, 0.0, z)).length() < 1e-5);
        assert!((l.intensity - 10_000.0 / 3.0).abs() < 1e-2);
    }
    let disc = EffectDef::new("d")
        .emitter(jet_emitter(0.2))
        .light(emitter_light(LightShape::Disc));
    let fx = run(disc, 2, Affine3A::IDENTITY);
    for l in fx.lights() {
        assert!((l.position.truncate().length() - 0.05).abs() < 1e-5);
        assert_eq!(l.position.z, 0.0);
    }
}

// spec: SFX-042
#[test]
fn bins_follow_the_particles_with_a_stable_count() {
    let def = EffectDef::new("x").emitter(jet_emitter(0.1)).light(bins(
        4,
        Binning::EqualCount,
        BinWeight::Mean,
    ));
    let mut fx = EffectInstance::new(Arc::new(def), 3);
    // Before any particle: four dark lights on the axis.
    fx.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(fx.lights().len(), 4);
    for (k, l) in fx.lights().iter().enumerate() {
        assert_eq!(l.intensity, 0.0);
        let z = -2.0 * (k as f32 + 0.5) / 4.0;
        assert!((l.position - Vec3::new(0.0, 0.0, z)).length() < 1e-5);
    }
    for _ in 0..40 {
        fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
    }
    let pool = fx.pool(0);
    let (lo, hi) = pool.position[..pool.len()]
        .iter()
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(*p), hi.max(*p))
        });
    let lights = fx.lights();
    assert_eq!(lights.len(), 4);
    for l in lights {
        assert!(l.intensity > 0.0);
        assert!(
            l.position.cmpge(lo - 1e-4).all() && l.position.cmple(hi + 1e-4).all(),
            "the centroid {:?} is inside the particles' bounds {lo:?}..{hi:?}",
            l.position
        );
        // Diffuse: its radius is the group's spread.
        assert!(l.radius > 0.0);
    }
    // Ordered down the plume: the first nearest the nozzle.
    assert!(lights.windows(2).all(|w| w[0].position.z > w[1].position.z));
    // Blue-white at the nozzle, warmer at the tail (the particles' hue).
    assert!(lights[0].color.z >= lights[3].color.z);
    assert!(lights[3].color.x > lights[0].color.x);
}

// spec: SFX-042
#[test]
fn bins_move_with_the_emitter() {
    let def = Arc::new(EffectDef::new("x").emitter(jet_emitter(0.1)).light(bins(
        3,
        Binning::EqualLength,
        BinWeight::Sum,
    )));
    let at = |x: f32| Affine3A::from_translation(Vec3::new(x, 0.0, 0.0));
    let mut here = EffectInstance::new(def.clone(), 1);
    let mut there = EffectInstance::new(def, 1);
    for _ in 0..40 {
        here.update(1.0 / 60.0, &Inputs::default(), at(0.0));
        there.update(1.0 / 60.0, &Inputs::default(), at(5.0));
    }
    for (a, b) in here.lights().iter().zip(there.lights()) {
        assert!((b.position - a.position - Vec3::new(5.0, 0.0, 0.0)).length() < 1e-3);
        assert!((a.intensity - b.intensity).abs() <= a.intensity * 1e-5);
    }
}

// spec: SFX-042
#[test]
fn sum_bins_light_by_their_particles_brightness() {
    // Two particles at z = 0 and z = -1: one bin each; brightness max(rgb)·alpha·size.
    let batch = batch_of(&[Vec3::ZERO, Vec3::new(0.0, 0.0, -1.0)]);
    let groups = bin(&batch, Vec3::ZERO, Vec3::NEG_Z, 2, Binning::EqualLength);
    assert_eq!(groups, vec![vec![0], vec![1]]);
    let groups = bin(&batch, Vec3::ZERO, Vec3::NEG_Z, 2, Binning::EqualCount);
    assert_eq!(groups, vec![vec![0], vec![1]]);
    // Five bins over one particle: one lit, four empty.
    let one = batch_of(&[Vec3::ONE]);
    let groups = bin(&one, Vec3::ZERO, Vec3::NEG_Z, 5, Binning::EqualCount);
    assert_eq!(groups.iter().filter(|g| !g.is_empty()).count(), 1);
    assert_eq!(groups.len(), 5);
    // In an instance: Sum lights brighter as the particles get denser, Mean does not.
    let with = |rate: f32, weight: BinWeight| {
        let def = EffectDef::new("x")
            .emitter(
                jet_emitter(0.1)
                    .rate(rate)
                    .lifetime(0.5, 0.0)
                    .speed(4.0, 0.0),
            )
            .light(bins(2, Binning::EqualCount, weight));
        let fx = run(def, 40, Affine3A::IDENTITY);
        fx.lights().iter().map(|l| l.intensity).sum::<f32>()
    };
    assert!(with(400.0, BinWeight::Sum) > 1.5 * with(100.0, BinWeight::Sum));
    let (a, b) = (with(400.0, BinWeight::Mean), with(100.0, BinWeight::Mean));
    assert!((a - b).abs() < 0.2 * a, "{a} vs {b}");
}

fn positions() -> impl Strategy<Value = Vec<(f32, f32, f32)>> {
    proptest::collection::vec((-10.0f32..10.0, -10.0f32..10.0, -10.0f32..10.0), 0..80)
}

proptest! {
    // spec: SFX-042
    #[test]
    fn binning_partitions_the_particles_in_order(
        pts in positions(),
        k in 1usize..12,
        equal_count in any::<bool>(),
    ) {
        let ps: Vec<Vec3> = pts.iter().map(|&(x, y, z)| Vec3::new(x, y, z)).collect();
        let batch = batch_of(&ps);
        let binning = if equal_count { Binning::EqualCount } else { Binning::EqualLength };
        let groups = bin(&batch, Vec3::ZERO, Vec3::NEG_Z, k, binning);
        prop_assert_eq!(groups.len(), k);
        let mut all: Vec<usize> = groups.iter().flatten().copied().collect();
        all.sort_unstable();
        prop_assert_eq!(all, (0..ps.len()).collect::<Vec<_>>());
        let along = |i: usize| -ps[i].z;
        for w in groups.windows(2) {
            if let (Some(a), Some(b)) = (
                w[0].iter().map(|&i| along(i)).reduce(f32::max),
                w[1].iter().map(|&i| along(i)).reduce(f32::min),
            ) {
                prop_assert!(a <= b, "groups in order along the axis");
            }
        }
        if equal_count {
            for (g, group) in groups.iter().enumerate() {
                let want = (g + 1) * ps.len() / k - g * ps.len() / k;
                prop_assert_eq!(group.len(), want);
            }
        }
    }

    // spec: SFX-042, SFX-043
    #[test]
    fn the_light_count_never_depends_on_the_particles(
        frames in 0usize..30,
        k in 1u32..9,
        every in 1u32..6,
        seed in any::<u64>(),
    ) {
        let def = EffectDef::new("x")
            .emitter(jet_emitter(0.2))
            .light(bins(k, Binning::EqualLength, BinWeight::Mean))
            .light(layer(LightSpread::PerParticle { emitter: 0, every, radius_scale: 0.5 }, 4));
        let n = def.light_count();
        prop_assert_eq!(n, k as usize + 4);
        let mut fx = EffectInstance::new(Arc::new(def), seed);
        for _ in 0..frames {
            fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
            prop_assert_eq!(fx.lights().len(), n);
            prop_assert!(fx.lights().iter().all(|l| l.intensity >= 0.0 && l.position.is_finite()));
        }
    }
}

// spec: SFX-043
#[test]
fn a_light_on_every_nth_particle_up_to_its_cap() {
    let per = |every: u32, cap: u32| {
        EffectDef::new("x").emitter(jet_emitter(0.2)).light(layer(
            LightSpread::PerParticle {
                emitter: 0,
                every,
                radius_scale: 0.5,
            },
            cap,
        ))
    };
    let fx = run(per(4, 16), 30, Affine3A::IDENTITY);
    let pool = fx.pool(0);
    let picked: Vec<usize> = (0..pool.len())
        .filter(|&i| pool.seed[i].is_multiple_of(4))
        .take(16)
        .collect();
    assert!(!picked.is_empty() && picked.len() < pool.len());
    let lights = fx.lights();
    assert_eq!(lights.len(), 16, "the pool stays at the cap");
    for (k, l) in lights.iter().enumerate() {
        match picked.get(k) {
            Some(&i) => {
                assert_eq!(l.position, pool.position[i]);
                assert!((l.radius - 0.25).abs() < 1e-6, "size 0.5 × 0.5");
            }
            None => assert_eq!(l.intensity, 0.0),
        }
    }
    // A cap below the picked particles: every light lit.
    let fx = run(per(1, 3), 30, Affine3A::IDENTITY);
    assert!(fx.lights().iter().all(|l| l.intensity > 0.0));
    assert_eq!(fx.lights().len(), 3);
}

// spec: SFX-045
#[test]
fn smoothing_follows_the_target_with_its_time_constant() {
    let step = |smoothing: f32| {
        let mut l = layer(LightSpread::Point, 1);
        l.intensity = Prop::curve(
            Input::NodeAge,
            Curve::new(vec![
                Key::with(0.0, 0.0, Interp::Step),
                Key::new(0.1, 1000.0),
            ]),
        );
        l.smoothing = smoothing;
        EffectInstance::new(Arc::new(EffectDef::new("x").light(l)), 0)
    };
    let dt = 1.0 / 60.0;
    let mut sharp = step(0.0);
    let mut smooth = step(0.2);
    let mut prev = 0.0;
    for frame in 0..30 {
        sharp.update(dt, &Inputs::default(), Affine3A::IDENTITY);
        smooth.update(dt, &Inputs::default(), Affine3A::IDENTITY);
        let target = sharp.lights()[0].intensity;
        let got = smooth.lights()[0].intensity;
        if frame == 0 {
            assert_eq!(got, target, "the first update takes the target");
        } else {
            let want = prev + (target - prev) * (1.0 - (-dt / 0.2f32).exp());
            assert!((got - want).abs() < 1e-2, "frame {frame}: {got} vs {want}");
        }
        prev = got;
    }
    assert!(prev < 1000.0 && prev > 500.0);
    // A moving light lags behind.
    let mut moving = step(0.2);
    moving.update(dt, &Inputs::default(), Affine3A::IDENTITY);
    moving.update(dt, &Inputs::default(), Affine3A::from_translation(Vec3::X));
    let x = moving.lights()[0].position.x;
    assert!(x > 0.0 && x < 0.2, "{x}");
}

// spec: SFX-044
#[test]
fn the_budget_caps_the_lights_and_refuses_edits_past_it() {
    let def = EffectDef::new("x")
        .emitter(jet_emitter(0.2))
        .light(bins(10, Binning::EqualCount, BinWeight::Mean))
        .light(layer(LightSpread::Point, 10))
        .light_budget(12);
    assert_eq!(def.lights_requested(), 20);
    assert_eq!(def.light_count(), 12, "cut at the budget");
    let fx = run(def.clone(), 5, Affine3A::IDENTITY);
    assert_eq!(fx.lights().len(), 12);
    let errors = validate(&def).unwrap_err();
    assert!(errors.iter().any(|e| e.path == "effect.light_budget"));
    // Edits: within the budget fine, past it refused and nothing changes.
    let mut ok = EffectDef::new("y")
        .emitter(jet_emitter(0.2))
        .light(layer(LightSpread::Point, 2))
        .light_budget(4);
    param::set(&mut ok, "lights[0].count", 4.0).unwrap();
    let before = ok.clone();
    let err = param::set(&mut ok, "lights[0].count", 5.0).unwrap_err();
    assert!(err.to_string().contains("budget"), "{err}");
    assert!(param::set(&mut ok, "effect.lights", 2.0).is_err());
    assert!(param::set(&mut ok, "effect.light_budget", 3.0).is_err());
    assert_eq!(ok, before);
    param::set(&mut ok, "effect.light_budget", 5.0).unwrap();
    param::set(&mut ok, "effect.lights", 2.0).unwrap();
    assert_eq!(ok.light_count(), 5);
    // The budget's bounds.
    param::set(&mut ok, "effect.light_budget", 1000.0).unwrap();
    assert_eq!(ok.light_budget, MAX_LIGHT_BUDGET);
}

// spec: SFX-040, SFX-044
#[test]
fn validation_checks_every_layer() {
    let mut def = EffectDef::new("x").emitter(jet_emitter(0.2));
    for _ in 0..9 {
        def = def.light(layer(LightSpread::Point, 1));
    }
    def.lights[1].spread = LightSpread::Bins {
        emitter: 3,
        binning: Binning::EqualCount,
        weight: BinWeight::Sum,
        radius_scale: 1.0,
    };
    def.lights[2].spread = LightSpread::PerParticle {
        emitter: 0,
        every: 0,
        radius_scale: 1.0,
    };
    def.lights[3].smoothing = -1.0;
    def.light_budget = 0;
    let errors = validate(&def).unwrap_err();
    let has = |p: &str| errors.iter().any(|e| e.path == p);
    assert!(has("effect.lights"));
    assert!(has("effect.light_budget"));
    assert!(has("lights[1].spread.emitter"));
    assert!(has("lights[2].spread.every"));
    assert!(has("lights[3].smoothing"));
    // An emitter may not take a light layer's prefix.
    let bad = EffectDef::new("y").emitter(EmitterDef::new("lights"));
    assert!(validate(&bad).is_err());
}

/// A definition with every spread.
fn every_spread() -> EffectDef {
    let mut def = EffectDef::new("lit")
        .emitter(jet_emitter(0.2))
        .light_budget(40);
    def = def
        .light(layer(LightSpread::Point, 1))
        .light(layer(
            LightSpread::Axis {
                length: Prop::Const(2.0),
            },
            3,
        ))
        .light(layer(LightSpread::Particles { emitter: 0 }, 2))
        .light(emitter_light(LightShape::Cone))
        .light(emitter_light(LightShape::Tube))
        .light(bins(4, Binning::EqualLength, BinWeight::Sum))
        .light(layer(
            LightSpread::PerParticle {
                emitter: 0,
                every: 3,
                radius_scale: 0.25,
            },
            5,
        ));
    def.lights[5].smoothing = 0.08;
    def.lights[5].radius = Prop::curve(Input::Intensity, Curve::linear(&[(0.0, 0.1), (1.0, 0.4)]));
    def
}

// spec: SFX-046
#[test]
fn layers_round_trip_through_ron_and_old_files_read_one_layer() {
    let def = every_spread();
    assert_eq!(validate(&def), Ok(()));
    let text = to_ron(&def).unwrap();
    assert_eq!(from_ron(&text).unwrap(), def);
    // An SE0b..SE0d file: one `light: Some(…)`, no budget.
    let old = r#"EffectDef(
        name: "old",
        emitters: [],
        light: Some(LightDef(
            offset: (0.0, 0.0, -1.0),
            color: Const((1.0, 0.5, 0.25)),
            intensity: Const(5000.0),
            range: Const(4.0),
            count: 2,
            spread: Axis(length: Const(1.0)),
        )),
    )"#;
    let read = from_ron(old).unwrap();
    assert_eq!(read.lights.len(), 1);
    assert_eq!(read.lights[0].count, 2);
    assert_eq!(read.lights[0].radius, Prop::Const(0.0));
    assert_eq!(read.lights[0].smoothing, 0.0);
    assert_eq!(read.light_budget, DEFAULT_LIGHT_BUDGET);
}

/// The checked-in snippet of [`every_spread`], written by `codegen::to_rust`. Regenerate it
/// with `SIMPLE_EFFECTS_BLESS=1`.
const SNIPPET: &str = include_str!("snippets/lights.rs.txt");
const SNIPPET_PATH: &str = "tests/it/snippets/lights.rs.txt";

mod snippet {
    use simple_effects::glam::{Vec3, Vec4};
    use simple_effects::*;
    include!("snippets/lights.rs.txt");
}

// spec: SFX-046
#[test]
fn layers_round_trip_through_the_rust_snippet() {
    let def = every_spread();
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

// spec: SFX-040
#[test]
fn every_layer_parameter_is_listed_and_explained() {
    let def = every_spread();
    let list = param::params(&def);
    let at = |p: &str| {
        list.iter()
            .find(|q| q.path == p)
            .unwrap_or_else(|| panic!("no {p}"))
    };
    for p in [
        "effect.lights",
        "effect.light_budget",
        "lights[0].radius",
        "lights[0].smoothing",
        "lights[3].spread.shape",
        "lights[3].spread.softness",
        "lights[3].spread.falloff",
        "lights[3].spread.reach",
        "lights[5].spread.binning",
        "lights[5].spread.weight",
        "lights[5].spread.radius_scale",
        "lights[5].radius.keys[1].value",
        "lights[6].spread.every",
    ] {
        let q = at(p);
        assert!(!q.title.is_empty() && !q.description.is_empty(), "{p}");
    }
    assert_eq!(at("lights[3].spread.softness").unit, "rad");
    assert_eq!(at("lights[0].smoothing").unit, "s");
    assert_eq!(at("lights[5].spread").group, "light 5");
    assert_eq!(at("lights[3].spread.shape").title, "Light shape");
    // A new spread starts from its defaults; a shape is a choice by name.
    let mut d = every_spread();
    param::set(&mut d, "lights[0].spread", 4.0).unwrap();
    assert!(matches!(d.lights[0].spread, LightSpread::Bins { .. }));
    param::set(&mut d, "lights[3].spread.shape", 2.0).unwrap();
    assert_eq!(d.lights[3].kind(&d.emitters), LightKind::Point);
    param::set(&mut d, "lights[0].smoothing", -3.0).unwrap();
    assert_eq!(d.lights[0].smoothing, 0.0);
}

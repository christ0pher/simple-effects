//! EP14's presets, the weather and sky pack (spec docs/spec.md SFX-246): what the five files
//! claim (their form and texts, loops and prewarm, pools at every slider's ends, the emitters
//! on the GPU, and each preset's own mechanism), on the core's CPU twin.

use bevy_simple_effects::effects;
use bevy_simple_effects::simple_effects::glam::{Affine3A, Vec3};
use bevy_simple_effects::simple_effects::{
    ControlKind, Ctx, EffectDef, EffectInstance, Facing, Field, FieldSpace, Input, Inputs,
    MAX_PARAMS, Prop, Strip, TriggerEvent, gpu, io, param, quick,
};
use std::sync::Arc;

/// The pack's presets, by file stem.
const PACK: [&str; 5] = [
    "aurora",
    "hail",
    "lightning_strike",
    "sandstorm_dust_devil",
    "wind_gust_debris",
];

const DT: f32 = 1.0 / 60.0;

fn text(stem: &str) -> String {
    let path = std::path::Path::new(effects::DIR).join(format!("{stem}.effect.ron"));
    std::fs::read_to_string(path).unwrap()
}

fn preset(stem: &str) -> EffectDef {
    io::from_ron(&text(stem)).unwrap_or_else(|e| panic!("{stem}: {e}"))
}

fn index(def: &EffectDef, name: &str) -> usize {
    def.emitters
        .iter()
        .position(|e| e.name == name)
        .unwrap_or_else(|| panic!("no emitter {name}"))
}

/// The effect with a control at `value`, as an instance runs it.
fn baked(def: &EffectDef, control: &str, value: f32) -> EffectDef {
    let mut d = def.clone();
    param::set(&mut d, &format!("control.{control}"), value).unwrap();
    quick::bake(&d).def
}

fn ctx(intensity: f32, node_age: f32, strip: f32) -> Ctx {
    Ctx {
        intensity,
        lod: 1.0,
        node_age,
        particle_age_norm: 0.0,
        particle_speed: 0.0,
        params: [0.0; MAX_PARAMS],
        strip,
    }
}

// spec: SFX-246
#[test]
fn the_packs_files_are_saved_files_with_their_texts() {
    for stem in PACK {
        let text = text(stem);
        let def = preset(stem);
        assert_eq!(def.name, stem);
        // The form `io::to_ron` writes: an editor's save changes nothing.
        assert_eq!(io::to_ron(&def).unwrap(), text, "{stem}");
        param::validate(&def).unwrap_or_else(|e| panic!("{stem}: {e:?}"));
        assert!(def.description.len() > 200, "{stem}");
        assert!(def.provenance.starts_with("original"), "{stem}");
        for e in &def.emitters {
            assert!(e.description.len() > 40, "{stem}: {}", e.name);
        }
        assert!(def.controls.len() >= 3, "{stem}");
        for c in &def.controls {
            // The effect's description lists the control; the control's names each target
            // (a key of a curve by its curve's path).
            assert!(def.description.contains(&c.name), "{stem}: {}", c.name);
            for t in &c.targets {
                let named = t.path.split(".keys[").next().unwrap();
                assert!(
                    c.description.contains(named),
                    "{stem}: control {} does not name {named}",
                    c.name
                );
            }
        }
    }
}

// spec: SFX-246
#[test]
fn four_loop_prewarmed_and_the_strike_is_one_shot() {
    let mut prewarmed = Vec::new();
    for stem in PACK {
        let def = preset(stem);
        if stem == "lightning_strike" {
            assert_eq!((def.duration, def.prewarm), (Some(1.0), 0.0));
            let mut fx = EffectInstance::new(Arc::new(def), 3);
            let finished = (0..180).find(|_| {
                fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
                fx.is_finished()
            });
            assert!(finished.is_some(), "not finished within 3 s");
            continue;
        }
        assert_eq!(def.duration, None, "{stem}");
        prewarmed.push((stem, def.prewarm));
        // It starts full: its first frame holds at least 0.85 of what it holds 10 s later.
        let mut fx = EffectInstance::new(Arc::new(def), 1);
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        let first = fx.live() as f32;
        for _ in 0..600 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        }
        let later = fx.live() as f32;
        assert!(
            first >= 0.85 * later && first <= 1.25 * later,
            "{stem}: {first} particles on the first frame, {later} 10 s later"
        );
    }
    assert_eq!(
        prewarmed,
        [
            ("aurora", 10.0),
            ("hail", 4.0),
            ("sandstorm_dust_devil", 5.0),
            ("wind_gust_debris", 7.0),
        ]
    );
}

/// The definition with each slider (or only the one named) at `value(min, max)`.
fn with_sliders(def: &EffectDef, only: Option<&str>, value: impl Fn(f32, f32) -> f32) -> EffectDef {
    let mut out = def.clone();
    for c in &def.controls {
        let ControlKind::Slider { min, max, .. } = c.kind else {
            continue;
        };
        if only.is_none_or(|n| n == c.name) {
            param::set(&mut out, &format!("control.{}", c.name), value(min, max)).unwrap();
        }
    }
    out
}

/// At full intensity, with every slider at its largest, every slider at its smallest and each
/// slider alone at either end, no emitter's live particles reach its capacity in 5 s.
fn pools_hold(stem: &str) {
    let def = preset(stem);
    let mut cases = vec![
        (
            "every slider at its largest".to_string(),
            with_sliders(&def, None, |_, max| max),
        ),
        (
            "every slider at its smallest".to_string(),
            with_sliders(&def, None, |min, _| min),
        ),
    ];
    for c in &def.controls {
        if matches!(c.kind, ControlKind::Slider { .. }) {
            let name = Some(c.name.as_str());
            cases.push((
                format!("{} at its largest", c.name),
                with_sliders(&def, name, |_, max| max),
            ));
            cases.push((
                format!("{} at its smallest", c.name),
                with_sliders(&def, name, |min, _| min),
            ));
        }
    }
    for (case, at) in cases {
        let mut fx = EffectInstance::new(Arc::new(at), 5);
        for step in 0..300 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            for (e, emitter) in def.emitters.iter().enumerate() {
                assert!(
                    fx.live_of(e) < emitter.capacity as usize,
                    "{stem}, {case}: {} is full ({}) at step {step}",
                    emitter.name,
                    emitter.capacity
                );
            }
            if fx.is_finished() {
                break;
            }
        }
    }
}

// spec: SFX-246
#[test]
fn the_auroras_pools_hold_at_every_sliders_ends() {
    pools_hold("aurora");
}

// spec: SFX-246
#[test]
fn the_hails_pools_hold_at_every_sliders_ends() {
    pools_hold("hail");
}

// spec: SFX-246
#[test]
fn the_dust_devils_pools_hold_at_every_sliders_ends() {
    pools_hold("sandstorm_dust_devil");
}

// spec: SFX-246
#[test]
fn the_winds_pools_hold_at_every_sliders_ends() {
    pools_hold("wind_gust_debris");
}

// spec: SFX-246
#[test]
fn the_strikes_pools_hold_and_its_bands_hold_twelve_branches() {
    pools_hold("lightning_strike");
    // The bands with twelve branches: 45 joints and twelve times 10, all packed.
    let mut def = preset("lightning_strike");
    let branches = def.controls.iter().find(|c| c.name == "branches").unwrap();
    let ControlKind::Slider { max, .. } = branches.kind else {
        panic!("branches is a slider");
    };
    assert_eq!(max, 12.0);
    param::set(&mut def, "control.branches", max).unwrap();
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 5);
    for _ in 0..8 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    }
    for name in ["glow", "core"] {
        let e = index(&def, name);
        assert_eq!(fx.batches()[e].count, 45 + 12 * 10, "{name}");
        assert!(def.emitters[e].capacity >= 45 + 12 * 10, "{name}");
    }
}

// spec: SFX-246
#[test]
fn the_packs_dense_emitters_run_on_the_gpu() {
    let mut found = Vec::new();
    for stem in PACK {
        let def = preset(stem);
        for (e, emitter) in def.emitters.iter().enumerate() {
            if gpu::effective(&def, e) {
                found.push(format!("{stem}/{}", emitter.name));
            }
        }
    }
    assert_eq!(
        found,
        [
            "hail/sheet",
            "sandstorm_dust_devil/skirt",
            "sandstorm_dust_devil/dust",
            "sandstorm_dust_devil/ropes",
            "sandstorm_dust_devil/grit",
            "wind_gust_debris/dust",
            "wind_gust_debris/streaks",
            "wind_gust_debris/grit",
        ]
    );
}

// spec: SFX-246
#[test]
fn the_dust_devil_is_a_funnel_and_its_controls_widen_and_raise_it() {
    let def = preset("sandstorm_dust_devil");
    let dust = index(&def, "dust");
    // On the CPU twin: the dust high in the column circles further from the axis than the
    // dust low in it (the axis wanders with the animation: measured from the dust's middle
    // at each height).
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 2);
    for _ in 0..120 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    }
    let rows = fx.batches()[dust].rows();
    assert!(rows.len() > 500, "{}", rows.len());
    let top = rows.iter().map(|r| r.position.y).fold(0.0, f32::max);
    assert!(top > 4.0 && top < 9.0, "{top}");
    let mean_radius = |low: f32, high: f32| {
        let band: Vec<Vec3> = rows
            .iter()
            .map(|r| r.position)
            .filter(|p| p.y >= low * top && p.y < high * top)
            .collect();
        assert!(band.len() > 40, "{} between {low} and {high}", band.len());
        let middle = band.iter().sum::<Vec3>() / band.len() as f32;
        band.iter()
            .map(|p| (p.x - middle.x).hypot(p.z - middle.z))
            .sum::<f32>()
            / band.len() as f32
    };
    let (foot, crown) = (mean_radius(0.0, 0.33), mean_radius(0.67, 1.01));
    assert!(crown > 2.0 * foot, "foot {foot}, crown {crown}");

    // `width` at 2 halves the pull at every key; `height` at 1.5 lifts half as fast again.
    let pulls = |d: &EffectDef| -> Vec<f32> {
        let Field::Vortex {
            pull: Prop::Curve { curve, .. },
            ..
        } = &d.emitters[dust].fields[0]
        else {
            panic!("the dust's first field is its vortex, its pull a curve");
        };
        curve.keys().iter().map(|k| k.value).collect()
    };
    let lift = |d: &EffectDef| {
        let Field::Air { wind, .. } = &d.emitters[dust].fields[1] else {
            panic!("the dust's second field is the air");
        };
        wind.y
    };
    let plain = quick::bake(&def).def;
    let (wide, tall) = (baked(&def, "width", 2.0), baked(&def, "height", 1.5));
    assert_eq!(pulls(&plain).len(), 3);
    for (a, b) in pulls(&plain).iter().zip(pulls(&wide)) {
        assert_eq!(b, a / 2.0);
    }
    assert_eq!(lift(&tall), lift(&plain) * 1.5);
}

// spec: SFX-246
#[test]
fn hail_bounces_where_its_stones_land() {
    let def = preset("hail");
    for child in ["bouncers", "chips", "puffs"] {
        let trigger = def.emitters[index(&def, child)].trigger.as_ref().unwrap();
        assert_eq!(
            (trigger.parent.as_str(), trigger.event),
            ("stones", TriggerEvent::Death),
            "{child}"
        );
    }
    let bouncers = index(&def, "bouncers");
    let plane = |d: &EffectDef| {
        let Field::Plane {
            point,
            restitution,
            kill,
            ..
        } = &d.emitters[bouncers].fields[1]
        else {
            panic!("the bouncers' second field is their plane");
        };
        assert!(!kill);
        (point.y, *restitution)
    };
    let (ground, restitution) = plane(&def);
    assert!(restitution > 0.0);
    assert_eq!(plane(&baked(&def, "bounce", 0.7)).1, 0.7);
    // Stones land and leave balls: none of them (past the step it was born in) is under the
    // plane, and some are in the air above it.
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 4);
    for _ in 0..60 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    }
    let rows = fx.batches()[bouncers].rows();
    assert!(rows.len() > 200, "{}", rows.len());
    let settled: Vec<f32> = rows
        .iter()
        .filter(|r| r.age > 0.0)
        .map(|r| r.position.y)
        .collect();
    assert!(settled.iter().all(|y| *y >= ground - 1e-4));
    assert!(settled.iter().any(|y| *y > ground + 0.15));
}

// spec: SFX-246
#[test]
fn the_strikes_two_bands_take_one_shape_from_its_top_to_the_origin() {
    let def = preset("lightning_strike");
    let (glow, core) = (&def.emitters[0], &def.emitters[1]);
    assert_eq!((glow.name.as_str(), core.name.as_str()), ("glow", "core"));
    // The same beam to the origin from the same top, the same jitter but the branches'
    // brightness, the same animation.
    assert_eq!(glow.strip, core.strip);
    assert!(matches!(glow.strip, Strip::Beam { to, segments: 44 } if to == Vec3::ZERO));
    assert_eq!(glow.offset, core.offset);
    let (mut a, mut b) = (glow.beam_jitter.unwrap(), core.beam_jitter.unwrap());
    assert!(a.branches.count > 0 && a.flicker == 0.0);
    (a.branches.brightness, b.branches.brightness) = (1.0, 1.0);
    assert_eq!(a, b);
    assert_eq!(glow.animate, core.animate);
    assert_eq!(glow.animate[0].path, "strip.jitter.branches.count");
    // It follows no target (SFX-239).
    assert!(def.emitters.iter().all(|e| e.follow.is_empty()));

    // Joint for joint the same places; the controls move the top, the foot stays.
    let mut moved = def.clone();
    param::set(&mut moved, "control.height", 20.0).unwrap();
    param::set(&mut moved, "control.lean", -3.0).unwrap();
    let mut fx = EffectInstance::new(Arc::new(moved), 6);
    for _ in 0..8 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    }
    let (g, c) = (fx.batches()[0].rows(), fx.batches()[1].rows());
    assert!(g.len() > 45);
    assert_eq!(g.len(), c.len());
    assert!(g.iter().zip(&c).all(|(p, q)| p.position == q.position));
    // The beam's 45 joints are packed from its far end back to the emitter, its branches after.
    let top = Vec3::new(-3.0, 20.0, glow.offset.z);
    assert!(g[0].position.length() < 1e-3, "{:?}", g[0].position);
    assert!(g[44].position.distance(top) < 1e-3, "{:?}", g[44].position);
}

// spec: SFX-246
#[test]
fn the_auroras_curtains_shift_colour_along_and_over_time_and_hang_rays() {
    let def = preset("aurora");
    for name in ["curtain", "far_curtain"] {
        let e = &def.emitters[index(&def, name)];
        assert!(
            matches!(e.appearance.facing, Facing::Ribbon { .. }),
            "{name}"
        );
        assert_eq!(e.strip, Strip::Particles, "{name}");
        let Prop::Curve2 { outer, inner, .. } = &e.color else {
            panic!("{name}: its colour is a curve of curves");
        };
        assert_eq!((*outer, *inner), (Input::NodeAge, Input::Strip), "{name}");
        let hue = |node_age: f32, strip: f32| e.color.eval(&ctx(1.0, node_age, strip)).truncate();
        // Along the band, and over time at one place of it.
        assert!(hue(0.0, 0.2).distance(hue(0.0, 0.8)) > 0.3, "{name}");
        assert!(hue(0.0, 0.5).distance(hue(9.0, 0.5)) > 0.3, "{name}");
        // Back and forth: as long after the turn at 17 s as before it, the same colour.
        assert!(hue(23.0, 0.3).distance(hue(11.0, 0.3)) < 1e-4, "{name}");
        // Both ends of the band fade out.
        assert_eq!(e.color.eval(&ctx(1.0, 3.0, 0.0)).w, 0.0, "{name}");
        assert_eq!(e.color.eval(&ctx(1.0, 3.0, 1.0)).w, 0.0, "{name}");
    }
    let rays = [
        ("rays_green", "curtain"),
        ("rays_violet", "curtain"),
        ("rays_far", "far_curtain"),
    ];
    for (name, parent) in rays {
        let e = &def.emitters[index(&def, name)];
        let trigger = e.trigger.as_ref().unwrap();
        assert_eq!(trigger.parent, parent, "{name}");
        assert!(matches!(trigger.event, TriggerEvent::Every { interval } if interval > 0.0));
        assert!(
            matches!(e.appearance.facing, Facing::Velocity { .. }),
            "{name}"
        );
    }
    // `rays` at 2: about twice the rays.
    let live = |control: f32| {
        let mut d = def.clone();
        param::set(&mut d, "control.rays", control).unwrap();
        let mut fx = EffectInstance::new(Arc::new(d), 8);
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        rays.map(|(name, _)| fx.live_of(index(&def, name)) as f32)
    };
    for (one, two) in live(1.0).iter().zip(live(2.0)) {
        assert!(*one > 300.0, "{one}");
        assert!((1.6..2.4).contains(&(two / one)), "{one} rays, {two} at 2");
    }
}

// spec: SFX-246
#[test]
fn the_winds_strength_is_its_speed_and_it_blows_in_gusts() {
    let def = preset("wind_gust_debris");
    let winds = |d: &EffectDef| -> Vec<f32> {
        d.emitters
            .iter()
            .map(|e| {
                let Field::Air { wind, .. } = &e.fields[0] else {
                    panic!("{}: its first field is the air", e.name);
                };
                assert_eq!(
                    (wind.z, e.field_space),
                    (0.0, FieldSpace::Effect),
                    "{}",
                    e.name
                );
                wind.x
            })
            .collect()
    };
    let (plain, strong) = (
        winds(&quick::bake(&def).def),
        winds(&baked(&def, "strength", 2.0)),
    );
    assert_eq!(plain.len(), 4);
    for (a, b) in plain.iter().zip(strong) {
        assert!(*a > 3.0);
        assert_eq!(b, a * 2.0);
    }
    // A gust every 5 s: the rate repeats, and its peak is more than three times its lull.
    for e in &def.emitters {
        for intensity in [0.0, 0.5, 1.0] {
            let rate = |t: f32| e.rate.eval(&ctx(intensity, t, 0.0));
            let cycle: Vec<f32> = (0..50).map(|k| rate(k as f32 * 0.1)).collect();
            let lull = cycle.iter().copied().fold(f32::MAX, f32::min);
            let peak = cycle.iter().copied().fold(0.0, f32::max);
            assert!(
                lull > 0.0 && peak > 3.0 * lull,
                "{}: {lull}..{peak}",
                e.name
            );
            for (k, r) in cycle.iter().enumerate() {
                let again = rate(k as f32 * 0.1 + 5.0);
                assert!((again - r).abs() < 1e-3 * peak, "{} at step {k}", e.name);
            }
        }
    }
}

// spec: SFX-246
#[test]
fn the_wind_starts_in_mid_blow() {
    let def = preset("wind_gust_debris");
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 1);
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    let emitters = ["dust", "streaks", "grit"].map(|name| index(&def, name));
    let first = emitters.map(|e| fx.live_of(e));
    // The most each holds over the gust that follows.
    let mut most = first;
    for _ in 0..300 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        for (m, e) in most.iter_mut().zip(emitters) {
            *m = (*m).max(fx.live_of(e));
        }
    }
    for ((first, most), e) in first.into_iter().zip(most).zip(emitters) {
        assert!(
            first as f32 >= 0.6 * most as f32,
            "{}: {first} on the first frame, {most} at the gust's height",
            def.emitters[e].name
        );
    }
}

// spec: SFX-246
#[test]
fn hail_lands_around_the_origin_in_any_wind() {
    let def = preset("hail");
    let bouncers = index(&def, "bouncers");
    for wind in [0.0, 0.8, 3.0, 6.0] {
        let mut fx = EffectInstance::new(Arc::new(baked(&def, "wind", wind)), 4);
        // Where the stones land: the balls they leave, in the step they are born in.
        let (mut sum, mut n) = (0.0f64, 0u32);
        for _ in 0..180 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            for r in fx.batches()[bouncers].rows() {
                if r.age == 0.0 {
                    sum += r.position.x as f64;
                    n += 1;
                }
            }
        }
        assert!(n > 300, "wind {wind}: {n} stones landed");
        let mean = sum / n as f64;
        assert!(mean.abs() < 0.3, "wind {wind}: they land around x = {mean}");
    }
    // The further hail is on the GPU, where a stone holds its slot for its whole lifetime
    // (SFX-147), not only until the ground: the pool holds them at the largest amount.
    let most = with_sliders(&def, Some("amount"), |_, max| max);
    let sheet = &quick::bake(&most).def.emitters[index(&def, "sheet")];
    let held = sheet.rate.eval(&ctx(1.0, 0.0, 0.0)) * sheet.lifetime.eval(&ctx(1.0, 0.0, 0.0));
    assert!(
        held > 1000.0 && held < sheet.capacity as f32,
        "{held} of {}",
        sheet.capacity
    );
}

// spec: SFX-246
#[test]
fn the_strikes_branches_lean_and_light_follow_their_controls() {
    let def = preset("lightning_strike");
    // No branches: a single bolt of 45 joints at any intensity; twelve at full intensity only.
    for (branches, intensity, joints) in [
        (0.0, 0.0, 45),
        (0.0, 0.5, 45),
        (0.0, 1.0, 45),
        (5.0, 1.0, 45 + 5 * 10),
        (12.0, 1.0, 45 + 12 * 10),
    ] {
        let mut d = def.clone();
        param::set(&mut d, "control.branches", branches).unwrap();
        let mut fx = EffectInstance::new(Arc::new(d), 6);
        let inputs = Inputs {
            intensity,
            ..Inputs::default()
        };
        for _ in 0..8 {
            fx.update(DT, &inputs, Affine3A::IDENTITY);
        }
        for band in 0..2 {
            assert_eq!(
                fx.batches()[band].count,
                joints,
                "{branches} branches at intensity {intensity}"
            );
        }
    }
    // More branches with more intensity, never fewer, whatever the control says.
    for branches in [0.0, 0.5, 3.0, 12.0] {
        let d = baked(&def, "branches", branches);
        let count = |i: f32| d.emitters[0].animate[0].value.eval(&ctx(i, 0.0, 0.0));
        assert!(count(0.0) <= count(0.5) && count(0.5) <= count(1.0));
        assert_eq!(count(1.0), branches);
    }
    // No lean: the bolt's top stands straight over the strike point.
    let mut straight = def.clone();
    param::set(&mut straight, "control.lean", 0.0).unwrap();
    param::set(&mut straight, "control.height", 20.0).unwrap();
    let mut fx = EffectInstance::new(Arc::new(straight), 6);
    for _ in 0..8 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    }
    let top = fx.batches()[0].rows()[44].position;
    assert!(top.distance(Vec3::new(0.0, 20.0, 0.0)) < 1e-3, "{top:?}");
    // The light in the air stays half way up the bolt; the one at the foot stays there.
    for (height, lean) in [(14.0, 1.6), (5.0, 0.0), (40.0, -10.0)] {
        let mut d = def.clone();
        param::set(&mut d, "control.height", height).unwrap();
        param::set(&mut d, "control.lean", lean).unwrap();
        let d = quick::bake(&d).def;
        let top = d.emitters[0].offset;
        assert_eq!(top, Vec3::new(lean, height, 0.0));
        assert_eq!(
            d.lights[1].offset,
            top * 0.5,
            "height {height}, lean {lean}"
        );
        assert_eq!(d.lights[0].offset, def.lights[0].offset);
    }
}

// spec: SFX-246
#[test]
fn the_strikes_strokes_come_together() {
    let def = preset("lightning_strike");
    const STROKES: [f32; 3] = [0.1, 0.215, 0.325];
    let bursts = |name: &str| -> Vec<f32> {
        def.emitters[index(&def, name)]
            .bursts
            .iter()
            .map(|b| b.time)
            .collect()
    };
    // The flashes in the sky and on the ground at every stroke; what the first stroke alone
    // leaves (the star, the ring, the scorch) at the first; sparks at the first two.
    for name in ["sky_flash", "ground_flash"] {
        assert_eq!(bursts(name), STROKES, "{name}");
    }
    for name in ["star", "ring", "scorch"] {
        assert_eq!(bursts(name), STROKES[..1], "{name}");
    }
    assert_eq!(bursts("sparks"), STROKES[..2]);
    // Both lights and both bands peak at each stroke: brightest there (a little before and
    // after it is less), more than twice the dimmest moment since the stroke before, and dark
    // before the first and after the afterglow.
    let peaks = |what: &str, at: &dyn Fn(f32) -> f32| {
        assert_eq!(at(0.0), 0.0, "{what}");
        assert_eq!(at(0.9), 0.0, "{what}");
        let mut before = 0.0;
        for (k, t) in STROKES.into_iter().enumerate() {
            assert!(
                at(t) > at(t - 0.005) && at(t) > at(t + 0.005),
                "{what}: stroke {k} is a peak"
            );
            let dimmest = (0..=100)
                .map(|i| at(before + (t - before) * i as f32 / 100.0))
                .fold(f32::MAX, f32::min);
            assert!(at(t) > 2.0 * dimmest, "{what}: stroke {k} over {dimmest}");
            before = t;
        }
        // Each stroke weaker than the one before.
        assert!(at(STROKES[0]) > at(STROKES[1]) && at(STROKES[1]) > at(STROKES[2]));
    };
    for (k, light) in def.lights.iter().enumerate() {
        peaks(&format!("light {k}"), &|t| {
            light.intensity.eval(&ctx(1.0, t, 0.0))
        });
    }
    for band in 0..2 {
        // The band's alpha half way down (dark there until the leader passes; its very tip at
        // the foot fades to nothing at all times).
        peaks(&def.emitters[band].name, &|t| {
            def.emitters[band].color.eval(&ctx(1.0, t, 0.5)).w
        });
    }
}

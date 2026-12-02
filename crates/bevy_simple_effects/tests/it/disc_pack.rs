//! EP18's presets, the disc weapons pack (spec docs/spec.md SFX-261): what the six files claim
//! (their form and texts, one-shots and loops, pools at every slider's ends, the controls, and
//! each preset's own mechanism), on the core's CPU twin.

use bevy_simple_effects::effects;
use bevy_simple_effects::simple_effects::glam::{Affine3A, Quat, Vec3, Vec4};
use bevy_simple_effects::simple_effects::{
    ControlKind, Ctx, EffectDef, EffectInstance, Facing, Inputs, LightSpread, MAX_PARAMS, MapMode,
    ParticleRow, Prop, Simulation, Space, Strip, gpu, io, param, quick,
};
use std::collections::HashSet;
use std::sync::Arc;

/// The pack's presets, by file stem.
const PACK: [&str; 6] = [
    "disc_projectile",
    "disc_ricochet",
    "disc_split",
    "grinding_sparks",
    "proximity_mine",
    "orbit_discs",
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

/// The definition with a control at `value` (an instance bakes it).
fn with(def: &EffectDef, control: &str, value: f32) -> EffectDef {
    let mut d = def.clone();
    param::set(&mut d, &format!("control.{control}"), value).unwrap();
    d
}

/// The effect with a control at `value`, as an instance runs it.
fn baked(def: &EffectDef, control: &str, value: f32) -> EffectDef {
    quick::bake(&with(def, control, value)).def
}

/// The definition with colour control `name` at `rgb`.
fn with_colour(def: &EffectDef, name: &str, rgb: Vec3) -> EffectDef {
    let mut d = def.clone();
    for (k, v) in ["r", "g", "b"].iter().zip(rgb.to_array()) {
        param::set(&mut d, &format!("control.{name}.{k}"), v).unwrap();
    }
    d
}

fn ctx(intensity: f32, node_age: f32, age: f32, strip: f32) -> Ctx {
    Ctx {
        intensity,
        lod: 1.0,
        node_age,
        particle_age_norm: age,
        particle_speed: 0.0,
        params: [0.0; MAX_PARAMS],
        strip,
    }
}

fn at(intensity: f32) -> Inputs {
    Inputs {
        intensity,
        ..Inputs::default()
    }
}

/// An instance of `def` after `steps` updates of 1/60 s at the identity.
fn played(def: &EffectDef, seed: u64, inputs: &Inputs, steps: usize) -> EffectInstance {
    let mut fx = EffectInstance::new(Arc::new(def.clone()), seed);
    for _ in 0..steps {
        fx.update(DT, inputs, Affine3A::IDENTITY);
    }
    fx
}

fn rows(fx: &EffectInstance, def: &EffectDef, name: &str) -> Vec<ParticleRow> {
    fx.batches()[index(def, name)].rows()
}

/// The rows of particles not seen before (by their seeds), and remember them.
fn newborn(rows: Vec<ParticleRow>, seen: &mut HashSet<u32>) -> Vec<ParticleRow> {
    rows.into_iter().filter(|p| seen.insert(p.seed)).collect()
}

/// Whether an emitter draws joints (a trail or a beam) instead of particles.
fn strip(def: &EffectDef, e: usize) -> bool {
    !matches!(def.emitters[e].strip, Strip::Particles)
}

/// The one-shots and their durations.
fn duration(stem: &str) -> Option<f32> {
    match stem {
        "disc_ricochet" => Some(0.15),
        "disc_split" => Some(0.1),
        _ => None,
    }
}

/// A disc flying at `speed` units a second: on a circle of 5 units round the world's `Y`
/// axis, a unit up, `+Z` along its flight.
fn on_circle(t: f32, speed: f32) -> Affine3A {
    let a = t * speed / 5.0;
    let p = Vec3::new(5.0 * a.cos(), 1.0, 5.0 * a.sin());
    let heading = Vec3::new(-a.sin(), 0.0, a.cos());
    Affine3A::from_rotation_translation(Quat::from_rotation_arc(Vec3::Z, heading), p)
}

/// The way out and back of a disc that bounces off a wall at `BOUNCE` seconds: from a unit up
/// along `+Z`, then along `AWAY`.
const BOUNCE: f32 = 1.0;
const AWAY: Vec3 = Vec3::new(0.8, 0.0, -0.6);

fn bouncing(t: f32, speed: f32) -> Affine3A {
    let start = Vec3::new(0.0, 1.0, 0.0);
    let wall = start + Vec3::Z * (BOUNCE * speed);
    let (p, heading) = if t <= BOUNCE {
        (start + Vec3::Z * (t * speed), Vec3::Z)
    } else {
        (wall + AWAY * ((t - BOUNCE) * speed), AWAY)
    };
    Affine3A::from_rotation_translation(Quat::from_rotation_arc(Vec3::Z, heading), p)
}

// spec: SFX-261
#[test]
fn the_packs_files_are_saved_files_with_their_texts() {
    for stem in PACK {
        let text = text(stem);
        let def = preset(stem);
        assert_eq!(def.name, stem);
        // The form `io::to_ron` writes: an editor's save changes nothing.
        assert_eq!(io::to_ron(&def).unwrap(), text, "{stem}");
        param::validate(&def).unwrap_or_else(|e| panic!("{stem}: {e:?}"));
        assert!(def.description.len() > 300, "{stem}");
        assert!(def.provenance.starts_with("original"), "{stem}");
        assert!(def.provenance.contains("no data"), "{stem}");
        assert!(def.controls.len() >= 3, "{stem}");
        // The effect's description lists the controls, in their order.
        let names: Vec<&str> = def.controls.iter().map(|c| c.name.as_str()).collect();
        let list = format!("Controls: {}.", names.join(", "));
        assert!(def.description.contains(&list), "{stem}: {list}");
        for c in &def.controls {
            // The control's description names each target.
            for t in &c.targets {
                assert!(
                    c.description.contains(&t.path),
                    "{stem}: control {} does not name {}",
                    c.name,
                    t.path
                );
            }
        }
        // One preset for every player: a colour control named `color`, first.
        assert_eq!(def.controls[0].name, "color", "{stem}");
        assert!(
            matches!(def.controls[0].kind, ControlKind::Color { .. }),
            "{stem}"
        );
        // Each emitter says where its particles live, and the effect names each space it uses.
        for e in &def.emitters {
            assert!(e.description.len() > 60, "{stem}: {}", e.name);
            let space = match e.space {
                Space::Local => "space: Local",
                Space::World => "space: World",
            };
            assert!(e.description.contains(space), "{stem}: {} {space}", e.name);
            assert!(def.description.contains(space), "{stem}: {space}");
        }
        assert!(
            def.description.contains("EffectInputs::intensity"),
            "{stem}"
        );
        assert_eq!(
            def.description.contains("DespawnWhenFinished"),
            duration(stem).is_some(),
            "{stem}"
        );
    }
}

/// Each slider of the pack: (preset, control, min, max, default).
const SLIDERS: [(&str, &str, f32, f32, f32); 18] = [
    ("disc_projectile", "size", 0.25, 4.0, 1.0),
    ("disc_projectile", "trail_length", 0.2, 3.0, 1.0),
    ("disc_projectile", "spin", 0.0, 3.0, 1.0),
    ("disc_projectile", "light", 0.0, 4.0, 1.0),
    ("disc_ricochet", "sparks", 0.0, 3.0, 1.0),
    ("disc_ricochet", "light", 0.0, 4.0, 1.0),
    ("disc_split", "count", 0.0, 32.0, 14.0),
    ("disc_split", "light", 0.0, 4.0, 1.0),
    ("grinding_sparks", "spin", 0.0, 3.0, 1.0),
    ("grinding_sparks", "smoke", 0.0, 3.0, 1.0),
    ("grinding_sparks", "light", 0.0, 4.0, 1.0),
    ("proximity_mine", "radius", 0.5, 8.0, 2.5),
    ("proximity_mine", "light", 0.0, 4.0, 1.0),
    ("orbit_discs", "radius", 0.4, 3.0, 0.9),
    ("orbit_discs", "height", 0.0, 4.0, 1.0),
    ("orbit_discs", "count", 1.0, 8.0, 3.0),
    ("orbit_discs", "spin", 0.25, 3.0, 1.0),
    ("orbit_discs", "light", 0.0, 4.0, 1.0),
];

/// The colour controls besides each preset's `color`.
const ACCENTS: [(&str, &str); 1] = [("disc_projectile", "accent")];

// spec: SFX-261
#[test]
fn the_controls_are_these() {
    let mut found = Vec::new();
    for stem in PACK {
        for c in &preset(stem).controls {
            match c.kind {
                ControlKind::Slider {
                    min, max, default, ..
                } => found.push((stem, c.name.clone(), Some((min, max, default)))),
                ControlKind::Color { .. } => found.push((stem, c.name.clone(), None)),
            }
        }
    }
    let mut want: Vec<_> = SLIDERS
        .iter()
        .map(|&(s, c, a, b, d)| (s, c.to_string(), Some((a, b, d))))
        .chain(PACK.iter().map(|&s| (s, "color".to_string(), None)))
        .chain(ACCENTS.iter().map(|&(s, c)| (s, c.to_string(), None)))
        .collect();
    found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    want.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    assert_eq!(found, want);
}

// spec: SFX-261
#[test]
fn the_files_are_their_controls_defaults() {
    for stem in PACK {
        let def = preset(stem);
        // Every control stands at its default, so the running definition is the file's own.
        let running = quick::bake(&def).def;
        assert_eq!(running.emitters, def.emitters, "{stem}");
        assert_eq!(running.lights, def.lights, "{stem}");
        for c in &def.controls {
            match c.kind {
                ControlKind::Slider {
                    min,
                    max,
                    default,
                    value,
                } => {
                    assert_eq!(value.to_bits(), default.to_bits(), "{stem}: {}", c.name);
                    assert!(min <= default && default <= max, "{stem}: {}", c.name);
                    for t in c.targets.iter().filter(|t| t.mode == MapMode::Set) {
                        let sets = t.scale * default + t.offset;
                        let holds = param::get(&def, &t.path).unwrap();
                        assert_eq!(holds.to_bits(), sets.to_bits(), "{stem}: {}", t.path);
                    }
                    // The slider moves it at either end, and back at its default it is the
                    // file's again.
                    let plain = quick::bake(&def);
                    for end in [min, max] {
                        let away = quick::bake(&with(&def, &c.name, end));
                        assert_ne!(away, plain, "{stem}: {} at {end} changes nothing", c.name);
                        let back = baked(&with(&def, &c.name, end), &c.name, default);
                        assert_eq!(back.emitters, def.emitters, "{stem}: {}", c.name);
                        assert_eq!(back.lights, def.lights, "{stem}: {}", c.name);
                    }
                }
                ControlKind::Color { default, value } => {
                    assert_eq!(value, default, "{stem}: {}", c.name)
                }
            }
        }
    }
}

/// The seconds after which an instance of `def` is finished, at `intensity`.
fn finished_after(def: &EffectDef, seed: u64, intensity: f32) -> f32 {
    let mut fx = EffectInstance::new(Arc::new(def.clone()), seed);
    for step in 1..=600 {
        fx.update(DT, &at(intensity), Affine3A::IDENTITY);
        if fx.is_finished() {
            return step as f32 * DT;
        }
    }
    panic!("{} never finished", def.name)
}

// spec: SFX-261
#[test]
fn two_one_shots_and_three_loops() {
    // The one-shots: (the preset, not finished before, finished within).
    for (stem, not_before, within) in [("disc_ricochet", 0.4, 0.5), ("disc_split", 0.4, 0.56)] {
        let def = preset(stem);
        let duration = duration(stem).unwrap();
        assert_eq!((def.duration, def.prewarm), (Some(duration), 0.0), "{stem}");
        for emitter in &def.emitters {
            assert_eq!(emitter.rate, Prop::Const(0.0), "{stem}: {}", emitter.name);
            assert!(!emitter.bursts.is_empty(), "{stem}: {}", emitter.name);
            for b in &emitter.bursts {
                assert!(b.time < duration && b.repeat.is_none(), "{stem}");
            }
        }
        for intensity in [0.0, 1.0] {
            for seed in [1, 3, 8] {
                let finished = finished_after(&def, seed, intensity);
                assert!(
                    finished > not_before && finished <= within,
                    "{stem} at intensity {intensity}, seed {seed}: finished after {finished} s"
                );
            }
        }
    }
    // The loops: no duration, never finished; those that stand still start full.
    for (stem, prewarm) in [
        ("disc_projectile", 0.0),
        ("grinding_sparks", 2.0),
        ("proximity_mine", 2.0),
        ("orbit_discs", 1.8),
    ] {
        let def = preset(stem);
        assert_eq!((def.duration, def.prewarm), (None, prewarm), "{stem}");
        let mut fx = EffectInstance::new(Arc::new(def.clone()), 4);
        for t in 0..600 {
            fx.update(DT, &Inputs::default(), on_circle(t as f32 * DT, 10.0));
            assert!(!fx.is_finished(), "{stem}");
        }
        assert!(fx.live() > 0, "{stem}");
        // The two that stand start full: on the first frame each emitter holds what it holds
        // 10 s later (summed over five seeds: within a fifth, or ten particles), at intensity
        // 0, 0.5 and 1.
        if prewarm == 0.0 {
            continue;
        }
        for intensity in [0.0, 0.5, 1.0] {
            let (mut first, mut later) = (
                vec![0usize; def.emitters.len()],
                vec![0usize; def.emitters.len()],
            );
            for seed in 1..=5 {
                let mut fx = EffectInstance::new(Arc::new(def.clone()), seed);
                fx.update(DT, &at(intensity), Affine3A::IDENTITY);
                for (e, n) in first.iter_mut().enumerate() {
                    *n += fx.live_of(e);
                }
                for _ in 0..600 {
                    fx.update(DT, &at(intensity), Affine3A::IDENTITY);
                }
                for (e, n) in later.iter_mut().enumerate() {
                    *n += fx.live_of(e);
                }
            }
            for (e, emitter) in def.emitters.iter().enumerate() {
                let (a, b) = (first[e] as f32, later[e] as f32);
                assert!(
                    (a - b).abs() <= (0.2 * b).max(10.0),
                    "{stem}/{} at intensity {intensity}: {a} on the first frame, {b} later",
                    emitter.name
                );
            }
        }
    }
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

// spec: SFX-261
#[test]
fn no_pool_fills_at_any_sliders_ends() {
    for stem in PACK {
        let def = preset(stem);
        let mut cases = vec![
            (
                "every slider at its largest".to_string(),
                with_sliders(&def, None, |_, m| m),
            ),
            (
                "every slider at its smallest".to_string(),
                with_sliders(&def, None, |m, _| m),
            ),
        ];
        for c in &def.controls {
            if matches!(c.kind, ControlKind::Slider { .. }) {
                let name = Some(c.name.as_str());
                cases.push((
                    format!("{} at its largest", c.name),
                    with_sliders(&def, name, |_, m| m),
                ));
                cases.push((
                    format!("{} at its smallest", c.name),
                    with_sliders(&def, name, |m, _| m),
                ));
            }
        }
        for (case, d) in cases {
            for intensity in [0.0, 1.0] {
                for seed in [5, 6] {
                    let mut fx = EffectInstance::new(Arc::new(d.clone()), seed);
                    for step in 0..240 {
                        // The disc flies fast (40 units a second); the others stand.
                        let place = if stem == "disc_projectile" {
                            on_circle(step as f32 * DT, 40.0)
                        } else {
                            Affine3A::IDENTITY
                        };
                        fx.update(DT, &at(intensity), place);
                        for (e, emitter) in def.emitters.iter().enumerate() {
                            assert!(
                                fx.live_of(e) < emitter.capacity as usize,
                                "{stem}, {case}, intensity {intensity}: {} is full ({}) at step {step}",
                                emitter.name,
                                emitter.capacity
                            );
                        }
                    }
                    // A trail's records fit its pool too: none is dropped for want of
                    // room, so the band reaches back its whole length.
                    for (e, emitter) in d.emitters.iter().enumerate() {
                        if let Strip::Trail { length, .. } = quick::bake(&d).def.emitters[e].strip {
                            let oldest = fx.batches()[e]
                                .rows()
                                .iter()
                                .map(|j| j.age)
                                .fold(0.0, f32::max);
                            assert!(
                                oldest > length - DT - 1e-4,
                                "{stem}, {case}: {} reaches back {oldest} of {length} s",
                                emitter.name
                            );
                        }
                    }
                }
            }
        }
    }
}

// spec: SFX-261
#[test]
fn the_pack_runs_on_the_cpu_without_animations_or_targets() {
    for stem in PACK {
        let def = preset(stem);
        for (e, emitter) in def.emitters.iter().enumerate() {
            assert_eq!(
                emitter.simulation,
                Simulation::Cpu,
                "{stem}/{}",
                emitter.name
            );
            assert!(!gpu::effective(&def, e), "{stem}/{}", emitter.name);
            assert!(emitter.animate.is_empty(), "{stem}/{}", emitter.name);
            assert!(emitter.follow.is_empty(), "{stem}/{}", emitter.name);
        }
        assert_eq!(def.lights.len(), 1, "{stem}: one light");
    }
}

/// The emitters of one quad a burst, by preset.
fn singles(stem: &str) -> &'static [&'static str] {
    match stem {
        "disc_projectile" => &["blades"],
        "disc_ricochet" => &["flash", "ring", "spot"],
        "disc_split" => &["flash", "ring"],
        _ => &[],
    }
}

/// The emitters with a rate (or, `orbit_discs`' discs, a repeating burst of one) that keep it
/// at any level of detail, by preset.
fn steady(stem: &str) -> &'static [&'static str] {
    match stem {
        "disc_projectile" => &["halo", "core"],
        "proximity_mine" => &["core", "ember", "ring", "pulse"],
        "orbit_discs" => &["halo", "core", "rim", "blades", "pace"],
        _ => &[],
    }
}

// spec: SFX-261
#[test]
fn the_single_quads_and_the_signals_stay_at_any_level_of_detail() {
    let half = Inputs {
        lod: 0.5,
        ..Inputs::default()
    };
    for stem in PACK {
        let def = preset(stem);
        let mut found: Vec<&str> = def
            .emitters
            .iter()
            .filter(|e| e.lod_scale.is_some())
            .map(|e| e.name.as_str())
            .collect();
        found.sort();
        let mut want = [singles(stem), steady(stem)].concat();
        want.sort();
        assert_eq!(found, want, "{stem}");
        for name in steady(stem) {
            let e = &def.emitters[index(&def, name)];
            assert_eq!(e.lod_scale, Some(Prop::Const(1.0)), "{stem}/{name}");
            let one_repeating = e.bursts.len() == 1
                && e.bursts[0].count == 1
                && e.bursts[0].repeat.is_some()
                && e.rate == Prop::Const(0.0);
            assert!(e.bursts.is_empty() || one_repeating, "{stem}/{name}");
        }
        for name in singles(stem) {
            let e = &def.emitters[index(&def, name)];
            assert_eq!(e.lod_scale, Some(Prop::Const(1.0)), "{stem}/{name}");
            assert!(
                e.bursts.len() == 1 && e.bursts[0].count == 1,
                "{stem}/{name}"
            );
        }
        // At half the level of detail each still has its one particle; a burst of many (no
        // jitter on its count) emits half, rounded down; a rate emits about half.
        let mut most = vec![0usize; def.emitters.len()];
        let mut full = vec![0usize; def.emitters.len()];
        let (mut sum_half, mut sum_full) = (
            vec![0usize; def.emitters.len()],
            vec![0usize; def.emitters.len()],
        );
        let mut a = EffectInstance::new(Arc::new(def.clone()), 2);
        let mut b = EffectInstance::new(Arc::new(def.clone()), 2);
        for t in 0..120 {
            let place = on_circle(t as f32 * DT, 20.0);
            a.update(DT, &half, place);
            b.update(DT, &Inputs::default(), place);
            for e in 0..def.emitters.len() {
                most[e] = most[e].max(a.live_of(e));
                full[e] = full[e].max(b.live_of(e));
                sum_half[e] += a.live_of(e);
                sum_full[e] += b.live_of(e);
            }
        }
        for (e, emitter) in def.emitters.iter().enumerate() {
            if strip(&def, e) {
                continue;
            }
            let name = emitter.name.as_str();
            if singles(stem).contains(&name) {
                assert_eq!(most[e], 1, "{stem}/{name}");
            } else if steady(stem).contains(&name) {
                // The mine's countdown and the disc's glow at a distance: all of it.
                assert_eq!(sum_half[e], sum_full[e], "{stem}/{name}");
            } else if !emitter.bursts.is_empty() {
                assert_eq!(most[e], full[e] / 2, "{stem}/{name}");
            } else {
                let share = sum_half[e] as f32 / sum_full[e] as f32;
                assert!((0.35..=0.65).contains(&share), "{stem}/{name}: {share}");
            }
        }
    }
}

/// The colours a property can take: over the intensity, the particle's age, the effect's age
/// and the place along a band.
fn colours(p: &Prop<Vec4>) -> Vec<Vec4> {
    let mut out = Vec::new();
    for i in [0.0, 0.5, 1.0] {
        for age in [0.0, 0.1, 0.3, 0.5, 0.7, 0.9, 1.0] {
            for node in [0.0, 0.05, 0.3, 0.6, 1.0, 2.0] {
                for strip in [0.0, 0.5, 1.0] {
                    out.push(p.eval(&ctx(i, node, age, strip)));
                }
            }
        }
    }
    out
}

/// The hue of an RGB colour: over its largest channel.
fn hue_of(c: Vec3) -> Vec3 {
    c / c.max_element()
}

/// The emitters a colour control reaches, by preset and control.
fn reached(stem: &str, control: &str) -> &'static [&'static str] {
    match (stem, control) {
        ("disc_projectile", "color") => &["halo", "core", "blades", "trail", "trail_glow", "motes"],
        ("disc_projectile", "accent") => &["rim", "sparks"],
        ("disc_ricochet", "color") => &["flash", "fan", "ring", "spot"],
        ("disc_split", "color") => &["flash", "streaks", "ring", "glints"],
        ("grinding_sparks", "color") => &["sparks", "bits", "hot_spot", "glow"],
        ("proximity_mine", "color") => &["core", "ember", "ring", "pulse"],
        ("orbit_discs", "color") => &["halo", "core", "rim", "blades", "pace", "trail"],
        _ => unreachable!(),
    }
}

// spec: SFX-261
#[test]
fn the_colour_controls_give_their_emitters_and_the_light_their_hue() {
    let pick = Vec3::new(0.2, 1.0, 0.4);
    for stem in PACK {
        let def = preset(stem);
        for c in def
            .controls
            .iter()
            .filter(|c| matches!(c.kind, ControlKind::Color { .. }))
        {
            let reach = reached(stem, &c.name);
            let d = with_colour(&def, &c.name, pick);
            let running = quick::bake(&d).def;
            for (e, ran) in def.emitters.iter().zip(&running.emitters) {
                if !reach.contains(&e.name.as_str()) {
                    assert_eq!(e.color, ran.color, "{stem}/{}: {}", c.name, e.name);
                    continue;
                }
                for (b, a) in colours(&e.color).iter().zip(&colours(&ran.color)) {
                    assert_eq!(a.w, b.w, "{stem}/{}", e.name);
                    if a.truncate().max_element() > 1e-4 {
                        assert!(
                            hue_of(a.truncate()).abs_diff_eq(pick, 1e-4),
                            "{stem}/{}: {a}",
                            e.name
                        );
                    }
                }
            }
        }
        // The light takes the colour control's hue: on a point or an emitter's place the hue
        // itself; on the mine's blink (a light on particles, lit in its colour times the
        // particle's hue) the hue's square.
        let d = with_colour(&def, "color", pick);
        let lit_hue = if stem == "proximity_mine" {
            hue_of(pick * pick)
        } else {
            pick
        };
        let mut fx = EffectInstance::new(Arc::new(d), 1);
        let mut lit = false;
        for t in 0..90 {
            fx.update(DT, &Inputs::default(), on_circle(t as f32 * DT, 10.0));
            for l in fx.lights() {
                if l.intensity > 0.0 {
                    lit = true;
                    assert!(
                        hue_of(l.color).abs_diff_eq(lit_hue, 1e-3),
                        "{stem}: {}",
                        l.color
                    );
                }
            }
        }
        assert!(lit, "{stem}");
        // A light on particles is the colour control's default in the file, so the default
        // colour lights in its square as every other does.
        if matches!(def.lights[0].spread, LightSpread::Particles { .. }) {
            let ControlKind::Color { default, .. } = def.controls[0].kind else {
                unreachable!()
            };
            assert_eq!(def.lights[0].color, Prop::Const(default), "{stem}");
        }
        // The accent leaves the light as it is.
        if stem == "disc_projectile" {
            let accent = with_colour(&def, "accent", pick);
            assert_eq!(quick::bake(&accent).def.lights, def.lights);
        }
    }
}

// spec: SFX-261
#[test]
fn the_number_controls_scale_their_emitters_counts() {
    // The one-shots' bursts: (preset, control, emitters).
    for (stem, control, targets) in [("disc_ricochet", "sparks", &["fan"][..])] {
        let def = preset(stem);
        for intensity in [0.0, 0.5, 1.0] {
            for name in targets {
                let e = index(&def, name);
                let count = def.emitters[e].bursts[0].count as usize;
                let after = 3;
                let live =
                    |v: f32| played(&with(&def, control, v), 7, &at(intensity), after).live_of(e);
                assert_eq!(live(1.0), count, "{stem}/{name}");
                assert_eq!(live(0.0), 0, "{stem}/{name}");
                assert_eq!(live(3.0), 3 * count, "{stem}/{name}");
                assert_eq!(live(0.5), count / 2, "{stem}/{name}");
            }
        }
    }
    // The grinder's rates: (control, emitters), each rate times the control.
    let def = preset("grinding_sparks");
    for (control, targets) in [("spin", &["sparks", "bits"][..]), ("smoke", &["smoke"][..])] {
        for name in targets {
            let path = format!("{name}.rate");
            for intensity in [0.0, 0.5, 1.0] {
                let rate = |v: f32| {
                    let d = baked(&def, control, v);
                    d.emitters[index(&d, name)]
                        .rate
                        .eval(&ctx(intensity, 0.0, 0.0, 0.0))
                };
                let one = rate(1.0);
                assert!(one > 0.0, "{path}");
                assert_eq!(rate(0.0), 0.0, "{path}");
                assert!((rate(3.0) - 3.0 * one).abs() < 1e-3 * one, "{path}");
            }
        }
        // At 0 the grinder throws nothing of them.
        let fx = played(&with(&def, control, 0.0), 2, &Inputs::default(), 120);
        for name in targets {
            assert_eq!(fx.live_of(index(&def, name)), 0, "{control}: {name}");
        }
    }
}

fn light_over_time(def: &EffectDef) -> Vec<f32> {
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 1);
    (0..120)
        .map(|t| {
            fx.update(DT, &Inputs::default(), on_circle(t as f32 * DT, 10.0));
            fx.lights().iter().map(|l| l.intensity).sum()
        })
        .collect()
}

// spec: SFX-261
#[test]
fn the_light_control_scales_the_light() {
    for stem in PACK {
        let def = preset(stem);
        let base = light_over_time(&def);
        assert!(base.iter().any(|&l| l > 1000.0), "{stem}");
        assert!(
            light_over_time(&with(&def, "light", 0.0))
                .iter()
                .all(|&l| l == 0.0),
            "{stem}"
        );
        for (a, b) in light_over_time(&with(&def, "light", 2.0)).iter().zip(&base) {
            assert!((a - 2.0 * b).abs() <= 1e-3 * b.max(1.0), "{stem}: {a} {b}");
        }
    }
}

// --- disc_projectile ---------------------------------------------------------------------------

/// The emitters that ride on the disc.
const RIDING: [&str; 4] = ["halo", "core", "rim", "blades"];
/// Those left in the world.
const LEFT: [&str; 4] = ["sparks", "trail", "trail_glow", "motes"];
/// The rim's radius.
const RIM: f32 = 0.17;

// spec: SFX-261
#[test]
fn the_disc_rides_on_its_entity_and_leaves_its_trail_in_the_world() {
    let def = preset("disc_projectile");
    for name in RIDING {
        assert_eq!(
            def.emitters[index(&def, name)].space,
            Space::Local,
            "{name}"
        );
    }
    for name in LEFT {
        assert_eq!(
            def.emitters[index(&def, name)].space,
            Space::World,
            "{name}"
        );
    }
    for name in ["trail", "trail_glow"] {
        let e = &def.emitters[index(&def, name)];
        assert!(matches!(e.strip, Strip::Trail { .. }), "{name}");
        assert!(
            matches!(e.appearance.facing, Facing::Ribbon { .. }),
            "{name}"
        );
    }
    // The rim and the star lie in the disc's plane, the effect's XZ.
    for name in ["rim", "blades"] {
        assert_eq!(
            def.emitters[index(&def, name)].appearance.facing,
            Facing::Axis {
                normal: Vec3::Y,
                local: true
            },
            "{name}"
        );
    }
    // The light stands on the halo, at the disc.
    assert_eq!(def.lights[0].spread.emitter(), Some(index(&def, "halo")));
    for (path, name) in [
        (on_circle as fn(f32, f32) -> Affine3A, "circle"),
        (bouncing, "bounce"),
    ] {
        let mut fx = EffectInstance::new(Arc::new(def.clone()), 9);
        for step in 1..=75 {
            let place = path(step as f32 * DT, 30.0);
            fx.update(DT, &Inputs::default(), place);
            // Whatever rides is at the disc, in its plane.
            for rider in RIDING {
                for p in rows(&fx, &def, rider) {
                    let local = place.inverse().transform_point3(p.position);
                    assert!(local.length() < 1e-3, "{name}: {rider} at {local}");
                }
            }
            let light = fx.lights()[0];
            assert!(
                light.position.distance(place.translation.into()) < 1e-3,
                "{name}"
            );
        }
    }
}

/// The distance from `p` to the path `path` took at 30 units a second over `0..=until`
/// seconds (sampled every 1/1200 s).
fn off_path(path: fn(f32, f32) -> Affine3A, p: Vec3, until: f32) -> f32 {
    let n = (until * 1200.0).ceil() as usize;
    (0..=n)
        .map(|k| {
            let t = (k as f32 / 1200.0).min(until);
            Vec3::from(path(t, 30.0).translation).distance(p)
        })
        .fold(f32::INFINITY, f32::min)
}

// spec: SFX-261
#[test]
fn the_trail_stays_where_the_disc_was_round_a_curve_and_a_bounce() {
    let def = preset("disc_projectile");
    for name in ["trail", "trail_glow"] {
        let e = index(&def, name);
        let Strip::Trail { length, .. } = def.emitters[e].strip else {
            unreachable!()
        };
        for (path, what) in [
            (on_circle as fn(f32, f32) -> Affine3A, "circle"),
            (bouncing, "bounce"),
        ] {
            for trail_length in [0.5, 1.0, 2.0] {
                let d = with(&def, "trail_length", trail_length);
                let length = length * trail_length;
                let mut fx = EffectInstance::new(Arc::new(d.clone()), 3);
                let steps = ((BOUNCE + 0.5 * length) / DT).round() as usize;
                for step in 1..=steps {
                    fx.update(DT, &Inputs::default(), path(step as f32 * DT, 30.0));
                }
                let now = steps as f32 * DT;
                let joints = fx.batches()[e].rows();
                assert!(joints.len() > 5, "{name} on the {what}");
                // Every joint lies on the way the disc went (each a record of its place, the
                // last its place now), none older than the trail's length.
                for j in &joints {
                    assert!(
                        off_path(path, j.position, now) < 1e-3,
                        "{name} on the {what}: a joint {} off the path",
                        off_path(path, j.position, now)
                    );
                    assert!(j.age <= length + 1e-4, "{name}");
                }
                // It reaches back the trail's length (within a frame) to where the disc was
                // then: on the bounce, through the bounce, on both legs.
                let oldest = joints.iter().map(|j| j.age).fold(0.0, f32::max);
                assert!(
                    oldest > length - DT - 1e-4,
                    "{name} on the {what}: {oldest}"
                );
                let then = path(now - oldest, 30.0).translation;
                assert!(
                    joints
                        .iter()
                        .any(|j| j.position.distance(then.into()) < 1e-3),
                    "{name} on the {what}"
                );
                if what == "bounce" {
                    let wall = Vec3::new(0.0, 1.0, BOUNCE * 30.0);
                    let before = joints
                        .iter()
                        .filter(|j| j.position.x.abs() < 1e-4 && j.position.z < wall.z - 0.1)
                        .count();
                    let after = joints.iter().filter(|j| j.position.x > 0.1).count();
                    assert!(
                        before > 0 && after > 0,
                        "{name}: {before} before, {after} after"
                    );
                }
            }
        }
    }
}

// spec: SFX-261
#[test]
fn the_sparks_leave_the_rim_and_fly_out_in_the_discs_plane() {
    let def = preset("disc_projectile");
    for size in [0.5, 1.0, 2.0] {
        let d = with(&def, "size", size);
        let mut fx = EffectInstance::new(Arc::new(d.clone()), 5);
        let (mut born, mut seen) = (0, HashSet::new());
        for _ in 0..60 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            for p in newborn(rows(&fx, &d, "sparks"), &mut seen) {
                born += 1;
                assert!(p.position.y.abs() < 1e-4, "{}", p.position);
                let r = Vec3::new(p.position.x, 0.0, p.position.z).length();
                assert!(
                    r >= RIM * size - 1e-3 && r <= RIM * size + 3.5 * DT + 1e-3,
                    "size {size}: born {r} from the axis"
                );
                // Outward from the axis.
                let out = Vec3::new(p.position.x, 0.0, p.position.z).normalize();
                assert!(p.velocity.normalize().dot(out) > 0.999, "{}", p.velocity);
            }
        }
        // 40 a second at full intensity.
        assert!((36..=44).contains(&born), "{born} sparks in a second");
    }
    // None at intensity 0, where the disc itself is dark.
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 5);
    for t in 0..120 {
        fx.update(DT, &at(0.0), on_circle(t as f32 * DT, 30.0));
        assert_eq!(fx.live_of(index(&def, "sparks")), 0);
        for rider in RIDING {
            for p in rows(&fx, &def, rider) {
                assert_eq!(p.color[3], 0.0, "{rider}");
            }
        }
        assert!(fx.lights().iter().all(|l| l.intensity == 0.0));
    }
}

// spec: SFX-261
#[test]
fn the_star_turns_with_the_spin_control() {
    let def = preset("disc_projectile");
    let blades = index(&def, "blades");
    assert_eq!(def.emitters[blades].spin, (15.0, 15.0));
    for spin in [0.0, 1.0, 2.5] {
        let d = with(&def, "spin", spin);
        let fx = played(&d, 1, &Inputs::default(), 60);
        let star = &fx.batches()[blades].rows()[0];
        assert!(
            (star.rotation - 15.0 * spin * star.age).abs() < 1e-3,
            "spin {spin}: {} after {} s",
            star.rotation,
            star.age
        );
        // The sparks are flung harder with it.
        let sparks = &quick::bake(&d).def.emitters[index(&d, "sparks")];
        assert!(
            (sparks.speed.eval(&ctx(1.0, 0.0, 0.0, 0.0)) - 2.5 * spin).abs() < 1e-5,
            "spin {spin}"
        );
    }
}

// spec: SFX-261
#[test]
fn the_motes_are_shed_by_the_distance_flown() {
    let def = preset("disc_projectile");
    let motes = index(&def, "motes");
    // None while it stands still.
    assert_eq!(played(&def, 1, &Inputs::default(), 120).live_of(motes), 0);
    // Three for every unit, at 10 and 40 units a second: count the births of a second.
    for speed in [10.0, 40.0] {
        let mut fx = EffectInstance::new(Arc::new(def.clone()), 1);
        let (mut born, mut seen) = (0, HashSet::new());
        for t in 1..=60 {
            fx.update(DT, &Inputs::default(), on_circle(t as f32 * DT, speed));
            born += newborn(rows(&fx, &def, "motes"), &mut seen).len();
        }
        let want = 3.0 * speed;
        assert!(
            (born as f32 - want).abs() <= 0.1 * want + 1.0,
            "{speed}: {born}"
        );
    }
}

// --- disc_ricochet ------------------------------------------------------------------------------

// spec: SFX-261
#[test]
fn the_ricochet_fans_out_along_the_outgoing_way_and_stays_over_the_surface() {
    let def = preset("disc_ricochet");
    let up = Facing::Axis {
        normal: Vec3::Y,
        local: true,
    };
    for name in ["ring", "spot"] {
        let e = &def.emitters[index(&def, name)];
        assert_eq!(e.appearance.facing, up, "{name}");
        assert!(e.offset.y > 0.0 && e.offset.y <= 0.05, "{name}");
    }
    let axis = Vec3::new(0.0, 22f32.to_radians().sin(), 22f32.to_radians().cos());
    for intensity in [0.0, 1.0] {
        for seed in [1, 2, 3, 4] {
            let mut fx = EffectInstance::new(Arc::new(def.clone()), seed);
            let mut light_seen = false;
            for step in 1..=36 {
                fx.update(DT, &at(intensity), Affine3A::IDENTITY);
                for p in rows(&fx, &def, "fan") {
                    // Never under the surface.
                    assert!(p.position.y >= -1e-4, "{}", p.position);
                    if step == 1 {
                        // Thrown within the cone round the outgoing way (and a frame's fall).
                        let angle = p.velocity.normalize().angle_between(axis);
                        assert!(angle < 0.35 + 0.05, "{angle}");
                    }
                    // Out along +Z, never back past the bounce.
                    assert!(p.position.z > -0.008, "{}", p.position);
                }
                let light = fx.lights()[0];
                if light.intensity > 0.0 {
                    light_seen = true;
                    assert!(step as f32 * DT <= 0.2 + 1e-4, "{step}");
                    assert!(light.position.distance(Vec3::new(0.0, 0.15, 0.0)) < 1e-4);
                }
            }
            assert!(light_seen);
        }
    }
}

// --- disc_split ---------------------------------------------------------------------------------

// spec: SFX-261
#[test]
fn the_split_fans_short_streaks_forward() {
    let def = preset("disc_split");
    assert_eq!(
        def.emitters[index(&def, "ring")].appearance.facing,
        Facing::Axis {
            normal: Vec3::Z,
            local: true
        }
    );
    let mut directions = Vec::new();
    for intensity in [0.0, 1.0] {
        for seed in [1, 2, 3, 4] {
            let mut fx = EffectInstance::new(Arc::new(def.clone()), seed);
            for step in 1..=40 {
                fx.update(DT, &at(intensity), Affine3A::IDENTITY);
                for p in rows(&fx, &def, "streaks") {
                    assert!(p.position.length() < 1.6, "{}", p.position);
                    if step == 1 {
                        let angle = p.velocity.normalize().angle_between(Vec3::Z);
                        assert!(angle < 0.85 + 1e-3, "{angle}");
                        directions.push(p.velocity.normalize());
                    }
                }
            }
        }
    }
    // Forward on average, spread across the flight.
    let m = directions.iter().copied().sum::<Vec3>() / directions.len() as f32;
    assert!(
        m.z > 0.75 && Vec3::new(m.x, m.y, 0.0).length() < 0.15,
        "{m}"
    );
}

// spec: SFX-261, SFX-271, SFX-272
#[test]
fn the_splits_count_is_its_number_of_streaks() {
    // A whole slider setting the streaks' burst count exactly and the glints' to half of it,
    // a half rounded up (SE29: before, a density rounded down).
    let def = preset("disc_split");
    let c = def.controls.iter().find(|c| c.name == "count").unwrap();
    assert!(c.whole);
    let (streaks, glints) = (index(&def, "streaks"), index(&def, "glints"));
    for intensity in [0.0, 0.5, 1.0] {
        for (n, halves) in [
            (0.0, 0),
            (1.0, 1),
            (5.0, 3),
            (14.0, 7),
            (31.0, 16),
            (32.0, 16),
        ] {
            let fx = played(&with(&def, "count", n), 7, &at(intensity), 3);
            assert_eq!(fx.live_of(streaks), n as usize, "{n} at {intensity}");
            assert_eq!(fx.live_of(glints), halves, "{n} at {intensity}");
        }
    }
    // The slider holds whole numbers: 5.6 is 6 streaks and 3 glints.
    let six = with(&def, "count", 5.6);
    assert_eq!(param::get(&six, "control.count"), Some(6.0));
    let fx = played(&six, 7, &at(1.0), 3);
    assert_eq!((fx.live_of(streaks), fx.live_of(glints)), (6, 3));
    // An instance's own value is held alike.
    let mut fx = EffectInstance::with_controls(
        Arc::new(def.clone()),
        7,
        quick::ControlValues::new().slider("count", 8.4),
    );
    for _ in 0..3 {
        fx.update(DT, &at(1.0), Affine3A::IDENTITY);
    }
    assert_eq!((fx.live_of(streaks), fx.live_of(glints)), (8, 4));
    // At half the level of detail the fan thins as any burst of many (rounded down).
    let half = Inputs {
        lod: 0.5,
        ..at(1.0)
    };
    let fx = played(&with(&def, "count", 9.0), 7, &half, 3);
    assert_eq!((fx.live_of(streaks), fx.live_of(glints)), (4, 2));
}

// --- grinding_sparks ----------------------------------------------------------------------------

// spec: SFX-261
#[test]
fn the_grinder_throws_its_sparks_along_the_discs_plane_and_they_bounce_on_the_surface() {
    let def = preset("grinding_sparks");
    let axis = Vec3::new(0.0, 22f32.to_radians().sin(), 22f32.to_radians().cos());
    for name in ["sparks", "bits", "smoke"] {
        assert_eq!(
            def.emitters[index(&def, name)].space,
            Space::World,
            "{name}"
        );
    }
    for name in ["hot_spot", "glow"] {
        assert_eq!(
            def.emitters[index(&def, name)].space,
            Space::Local,
            "{name}"
        );
    }
    for (intensity, seed) in [0.0, 1.0]
        .into_iter()
        .flat_map(|i| (1..=4).map(move |s| (i, s)))
    {
        let mut fx = EffectInstance::new(Arc::new(def.clone()), seed);
        let mut angles = Vec::new();
        let mut far = 0usize;
        let mut seen = HashSet::new();
        for step in 0..180 {
            fx.update(DT, &at(intensity), Affine3A::IDENTITY);
            // The first frame holds the prewarm's sparks, flying for a while already.
            for p in newborn(rows(&fx, &def, "sparks"), &mut seen) {
                if step > 0 {
                    angles.push(p.velocity.normalize().angle_between(axis));
                }
            }
            for name in ["sparks", "bits"] {
                for p in rows(&fx, &def, name) {
                    // Never under the surface.
                    assert!(p.position.y >= -1e-4, "{name}: {}", p.position);
                    if name == "sparks" && p.position.z > 0.5 {
                        far += 1;
                    }
                }
            }
        }
        // Thrown within 0.28 radians of the way the rim moves (and a frame's fall).
        assert!(angles.iter().all(|&a| a < 0.28 + 0.05), "{angles:?}");
        assert!(far > 0);
    }
    // The light flickers but never goes out: on the glare, within 3 s it swings between half
    // its largest and its largest, 16000 lumens at full intensity and 5000 at 0.
    assert_eq!(
        def.lights[0].spread.emitter(),
        Some(index(&def, "hot_spot"))
    );
    for (intensity, top) in [(1.0, 16000.0), (0.0, 5000.0)] {
        let mut fx = EffectInstance::new(Arc::new(def.clone()), 1);
        let mut seen = Vec::new();
        for _ in 0..180 {
            fx.update(DT, &at(intensity), Affine3A::IDENTITY);
            let l = fx.lights()[0];
            assert!(
                l.position.distance(Vec3::new(0.0, 0.18, 0.0)) < 1e-3,
                "{}",
                l.position
            );
            seen.push(l.intensity);
        }
        let (lo, hi) = seen
            .iter()
            .fold((f32::MAX, 0.0f32), |(a, b), &x| (a.min(x), b.max(x)));
        assert!(lo >= 0.5 * top - 1.0 && hi <= top + 1.0, "{lo}..{hi}");
        assert!(hi >= 0.99 * top, "{lo}..{hi}");
        assert!(hi - lo > 0.3 * top, "{lo}..{hi}");
    }
}

// --- proximity_mine -----------------------------------------------------------------------------

// spec: SFX-261
#[test]
fn the_mine_blinks_faster_and_brighter_as_it_nears_going_off() {
    let def = preset("proximity_mine");
    let mut sizes = Vec::new();
    // (intensity, blinks in 4 s, the share of frames the light is lit)
    for (intensity, blinks, lit) in [
        (0.0, 4, (0.15, 0.35)),
        (0.5, 12, (0.2, 0.75)),
        (1.0, 32, (0.5, 0.8)),
    ] {
        let mut fx = EffectInstance::new(Arc::new(def.clone()), 1);
        let (mut born, mut on, mut seen) = (0, 0, HashSet::new());
        let mut largest = 0.0f32;
        for _ in 0..240 {
            fx.update(DT, &at(intensity), Affine3A::IDENTITY);
            let r = rows(&fx, &def, "core");
            // One blink at a time.
            assert!(
                r.len() <= 1,
                "intensity {intensity}: {} blinks at once",
                r.len()
            );
            born += newborn(r.clone(), &mut seen).len();
            largest = largest.max(r.iter().map(|p| p.size).fold(0.0, f32::max));
            if fx.lights().iter().any(|l| l.intensity > 0.0) {
                on += 1;
                // The light stands on the blink.
                assert!(
                    r.iter()
                        .any(|p| p.position.distance(fx.lights()[0].position) < 1e-4)
                );
            }
        }
        assert!(
            (born as i32 - blinks).abs() <= 1,
            "intensity {intensity}: {born} blinks in 4 s"
        );
        let share = on as f32 / 240.0;
        assert!(
            share > lit.0 && share < lit.1,
            "intensity {intensity}: lit {share}"
        );
        sizes.push(largest);
    }
    assert!(sizes[0] < sizes[1] && sizes[1] < sizes[2], "{sizes:?}");
}

// spec: SFX-261
#[test]
fn the_mines_rings_lie_on_the_ground_at_its_radius() {
    let def = preset("proximity_mine");
    let up = Facing::Axis {
        normal: Vec3::Y,
        local: true,
    };
    for name in ["ring", "pulse"] {
        let e = &def.emitters[index(&def, name)];
        assert_eq!(e.appearance.facing, up, "{name}");
        assert!(e.offset.y > 0.0 && e.offset.y <= 0.05, "{name}");
    }
    for radius in [0.5, 2.5, 8.0] {
        let d = with(&def, "radius", radius);
        let mut fx = EffectInstance::new(Arc::new(d.clone()), 1);
        let mut widest = 0.0f32;
        for _ in 0..240 {
            fx.update(DT, &at(1.0), Affine3A::IDENTITY);
            for p in rows(&fx, &d, "ring") {
                assert!((p.size - 2.0 * radius).abs() < 1e-4 * radius, "{}", p.size);
            }
            for p in rows(&fx, &d, "pulse") {
                assert!(p.size <= 2.0 * radius + 1e-4, "{}", p.size);
                widest = widest.max(p.size);
            }
        }
        // The pulse runs out to the ring.
        assert!(widest > 0.95 * 2.0 * radius, "{radius}: {widest}");
    }
}

// --- orbit_discs (SE24) ------------------------------------------------------------------------

/// The emitters that draw the discs, born and held alike (with `pace`, the trail's parent,
/// which lives one turn and is drawn clear).
const DISCS: [&str; 4] = ["halo", "core", "rim", "blades"];
/// A turn's seconds at `spin` 1.
const TURN: f32 = 1.6;

/// `orbit_discs` with its sliders at these values.
fn orbiting(radius: f32, height: f32, count: f32, spin: f32) -> EffectDef {
    let mut d = preset("orbit_discs");
    for (c, v) in [
        ("radius", radius),
        ("height", height),
        ("count", count),
        ("spin", spin),
    ] {
        param::set(&mut d, &format!("control.{c}"), v).unwrap();
    }
    d
}

/// A body that walks a circle of 5 units round the world's `Y` at 2 units a second, turning
/// along its way, its feet on the ground.
fn walking(t: f32) -> Affine3A {
    on_circle(t, 2.0) * Affine3A::from_translation(Vec3::new(0.0, -1.0, 0.0))
}

/// A point's angle round the ring's axis (the effect's `+Y`), counter-clockwise seen from
/// above: from `+X` toward `-Z`.
fn angle(local: Vec3) -> f32 {
    (-local.z).atan2(local.x)
}

/// The discs as clusters of the core's particles within 0.15 radians of each other: each
/// cluster's angle (its last particle's) and summed alpha.
fn discs(fx: &EffectInstance, def: &EffectDef, place: Affine3A) -> Vec<(f32, f32)> {
    let inverse = place.inverse();
    let mut parts: Vec<(f32, f32)> = rows(fx, def, "core")
        .iter()
        .map(|p| (angle(inverse.transform_point3(p.position)), p.color[3]))
        .collect();
    parts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f32, f32)> = Vec::new();
    for (a, alpha) in parts {
        match out.last_mut() {
            Some((last, sum)) if a - *last < 0.15 => {
                *last = a;
                *sum += alpha;
            }
            _ => out.push((a, alpha)),
        }
    }
    // The first and the last cluster may be one across ±π.
    if out.len() > 1 {
        let (first, last) = (out[0], out[out.len() - 1]);
        if first.0 + std::f32::consts::TAU - last.0 < 0.15 {
            out[0].1 += last.1;
            out.pop();
        }
    }
    out
}

// spec: SFX-261
#[test]
fn the_orbiting_discs_ride_their_ring_on_the_body() {
    let def = preset("orbit_discs");
    for e in &def.emitters {
        assert_eq!(e.space, Space::Local, "{}", e.name);
    }
    for name in DISCS.into_iter().chain(["pace"]) {
        let e = &def.emitters[index(&def, name)];
        assert!(
            matches!(
                e.fields.as_slice(),
                [bevy_simple_effects::simple_effects::Field::Orbit {
                    band: Some((0.0, 0.0)),
                    ..
                }]
            ),
            "{name}"
        );
    }
    for name in ["rim", "blades"] {
        assert_eq!(
            def.emitters[index(&def, name)].appearance.facing,
            Facing::Axis {
                normal: Vec3::Y,
                local: true
            },
            "{name}"
        );
    }
    // At several radii, heights and turn rates, standing and walking: every disc particle 0.15 s
    // old is on the ring (within a thousandth of a unit), its trail near it; the light stands
    // at the ring's centre.
    for (radius, height, spin) in [
        (0.9, 1.0, 1.0),
        (0.4, 0.0, 0.25),
        (3.0, 2.5, 3.0),
        (1.5, 1.8, 2.0),
    ] {
        let d = orbiting(radius, height, 3.0, spin);
        for moving in [false, true] {
            let mut fx = EffectInstance::new(Arc::new(d.clone()), 3);
            for step in 1..=150 {
                let t = step as f32 * DT;
                let place = if moving {
                    walking(t)
                } else {
                    Affine3A::IDENTITY
                };
                fx.update(DT, &Inputs::default(), place);
                let inverse = place.inverse();
                let off = |p: Vec3| {
                    let l = inverse.transform_point3(p);
                    (Vec3::new(l.x, 0.0, l.z).length() - radius)
                        .abs()
                        .max((l.y - height).abs())
                };
                for name in DISCS {
                    for p in rows(&fx, &d, name).iter().filter(|p| p.age > 0.15) {
                        let o = off(p.position);
                        assert!(o < 1e-3, "{radius} {height} {spin} {name}: {o}");
                    }
                }
                // A glow is left between two frames' places (on the chord) and a disc's first
                // glows carry what its birth's straight step left off the ring.
                let w = std::f32::consts::TAU / TURN * spin;
                let near = 1e-3 + radius * (w * DT) * (w * DT) / 2.0;
                for p in rows(&fx, &d, "trail") {
                    let o = off(p.position);
                    assert!(o < near, "{radius} {height} {spin} trail: {o} {near}");
                }
                let light = fx.lights()[0].position;
                let centre = place.transform_point3(Vec3::new(0.0, height, 0.0));
                assert!(light.distance(centre) < 1e-4, "{light} {centre}");
            }
        }
    }
}

// spec: SFX-261
#[test]
fn the_discs_turn_counter_clockwise_at_the_spin_and_move_together() {
    for spin in [0.25, 1.0, 3.0] {
        let d = orbiting(0.9, 1.0, 3.0, spin);
        let mut fx = played(&d, 5, &Inputs::default(), 30);
        // One disc followed by its seed for 20 frames.
        let span = 20;
        let seed = rows(&fx, &d, "core")
            .iter()
            .find(|p| p.age_norm < 0.5)
            .unwrap()
            .seed;
        let at = |fx: &EffectInstance| {
            rows(fx, &d, "core")
                .iter()
                .find(|p| p.seed == seed)
                .map(|p| angle(p.position))
                .unwrap()
        };
        let mut turned = 0.0;
        let mut last = at(&fx);
        for _ in 0..span {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            let now = at(&fx);
            let mut step = now - last;
            if step < -std::f32::consts::PI {
                step += std::f32::consts::TAU;
            }
            turned += step;
            last = now;
        }
        let want = std::f32::consts::TAU / TURN * spin * span as f32 * DT;
        assert!((turned - want).abs() < 1e-3, "{spin}: {turned} {want}");
        // The four emitters' particles are at the same places, bit for bit; each of the
        // pace-maker's (one a disc, a turn long) is at one of them.
        let places = |name: &str| fx.pool(index(&d, name)).position.clone();
        for name in DISCS {
            assert_eq!(places(name), places("core"), "{spin}: {name}");
        }
        for p in places("pace") {
            assert!(places("core").contains(&p), "{spin}: pace at {p}");
        }
        assert!(
            rows(&fx, &d, "pace").iter().all(|p| p.color[3] == 0.0),
            "{spin}: the pace-maker is clear"
        );
        assert!(fx.pool(index(&d, "core")).len() >= 3);
    }
}

// spec: SFX-261
#[test]
fn the_count_gives_that_many_discs_evenly_spaced_and_steady() {
    for count in [1.0, 3.0, 5.0, 8.0] {
        for spin in [1.0, 2.5] {
            for intensity in [0.0, 1.0] {
                let d = orbiting(0.9, 1.0, count, spin);
                // The core's full alpha at this intensity.
                let full = if intensity == 0.0 { 0.35 } else { 1.0 };
                let mut fx = EffectInstance::new(Arc::new(d.clone()), 7);
                for step in 0..180 {
                    fx.update(DT, &at(intensity), Affine3A::IDENTITY);
                    if step % 9 != 0 {
                        continue;
                    }
                    let found = discs(&fx, &d, Affine3A::IDENTITY);
                    let n = count as usize;
                    assert_eq!(found.len(), n, "{count} {spin}: {found:?}");
                    for (k, &(a, sum)) in found.iter().enumerate() {
                        // Steady: a disc in its hand-over sums to one disc's alpha.
                        assert!(
                            (sum - full).abs() < 0.02 * full,
                            "{count} {spin}: {sum} {found:?}"
                        );
                        // Evenly spaced, within 0.05 radians.
                        let next = found[(k + 1) % n].0;
                        let mut gap = next - a;
                        if gap <= 0.0 {
                            gap += std::f32::consts::TAU;
                        }
                        let want = std::f32::consts::TAU / count;
                        assert!((gap - want).abs() < 0.05, "{count} {spin}: {gap} {want}");
                    }
                }
            }
        }
    }
    // A count changed while it runs (3 to 5, SFX-233) shows fully within a turn and an
    // eighth.
    let d = preset("orbit_discs");
    let mut fx = EffectInstance::new(Arc::new(d.clone()), 2);
    for _ in 0..30 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    }
    fx.set_controls(quick::ControlValues::new().slider("count", 5.0));
    for _ in 0..110 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    }
    let found = discs(&fx, &d, Affine3A::IDENTITY);
    assert_eq!(found.len(), 5);
    // SE29: the count is a whole slider, so a value between (4.6 here) is 5 discs, evenly
    // spaced, as 5 is.
    assert!(d.controls.iter().any(|c| c.name == "count" && c.whole));
    let between = orbiting(0.9, 1.0, 4.6, 1.0);
    assert_eq!(param::get(&between, "control.count"), Some(5.0));
    assert_eq!(
        quick::bake(&between).def,
        quick::bake(&orbiting(0.9, 1.0, 5.0, 1.0)).def
    );
    for (k, &(a, sum)) in found.iter().enumerate() {
        assert!((sum - 1.0).abs() < 0.02, "{sum}");
        let gap = (found[(k + 1) % 5].0 - a).rem_euclid(std::f32::consts::TAU);
        assert!((gap - std::f32::consts::TAU / 5.0).abs() < 0.05, "{gap}");
    }
}

// spec: SFX-261
#[test]
fn at_a_hand_over_the_stars_stand_alike() {
    for spin in [0.25, 1.0, 3.0] {
        let d = orbiting(0.9, 1.0, 3.0, spin);
        let mut fx = EffectInstance::new(Arc::new(d.clone()), 6);
        let mut pairs = 0;
        for _ in 0..240 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            let stars = rows(&fx, &d, "blades");
            for (i, a) in stars.iter().enumerate() {
                for b in &stars[i + 1..] {
                    if a.position.distance(b.position) < 0.05 {
                        pairs += 1;
                        // Three rays: alike every third of a turn.
                        let third = std::f32::consts::TAU / 3.0;
                        let off = (a.rotation - b.rotation).rem_euclid(third);
                        let off = off.min(third - off);
                        assert!(off < 1e-2, "{spin}: {} {}", a.rotation, b.rotation);
                    }
                }
            }
        }
        assert!(pairs > 0, "{spin}: no hand-over seen");
    }
}

// spec: SFX-261
#[test]
fn each_disc_trails_a_short_tail_behind_it() {
    // The tail's glows are as many at any spin (its time between glows and its life both over
    // the spin), and a hand-over does not double them: every disc's tail holds as many.
    let glows = |spin: f32| {
        let d = orbiting(0.9, 1.0, 3.0, spin);
        let fx = played(&d, 4, &Inputs::default(), 240);
        fx.live_of(index(&d, "trail"))
    };
    let (slow, one, fast) = (glows(0.25), glows(1.0), glows(3.0));
    for n in [slow, fast] {
        assert!(
            (n as f32 - one as f32).abs() <= 0.15 * one as f32,
            "{slow} {one} {fast}"
        );
    }
    let d = preset("orbit_discs");
    let mut fx = played(&d, 4, &Inputs::default(), 60);
    for _ in 0..96 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        let found = discs(&fx, &d, Affine3A::IDENTITY);
        let mut per = vec![0usize; found.len()];
        for p in rows(&fx, &d, "trail") {
            let a = angle(p.position);
            let k = (0..found.len())
                .min_by(|&i, &j| {
                    let bi = (found[i].0 - a).rem_euclid(std::f32::consts::TAU);
                    let bj = (found[j].0 - a).rem_euclid(std::f32::consts::TAU);
                    bi.total_cmp(&bj)
                })
                .unwrap();
            per[k] += 1;
        }
        let (lo, hi) = (*per.iter().min().unwrap(), *per.iter().max().unwrap());
        assert!(hi <= lo + 4, "a tail doubled: {per:?}");
    }
    for spin in [0.25, 1.0, 2.5] {
        let d = orbiting(0.9, 1.0, 3.0, spin);
        let mut fx = played(&d, 4, &Inputs::default(), 120);
        for _ in 0..20 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            let found = discs(&fx, &d, Affine3A::IDENTITY);
            let trail = rows(&fx, &d, "trail");
            assert!(trail.len() > 20, "{spin}: {}", trail.len());
            // Each glow is behind a disc (against the turn) by at most what it falls behind in
            // its life (it turns at half the disc's rate for 0.4 s over the spin: 0.79 radians
            // at any spin) and a frame's turn.
            let w = std::f32::consts::TAU / TURN * spin;
            let reach = w / 2.0 * (0.4 / spin) + w * DT + 0.02;
            for p in &trail {
                let a = angle(p.position);
                let behind = found
                    .iter()
                    .map(|&(disc, _)| (disc - a).rem_euclid(std::f32::consts::TAU))
                    .fold(f32::MAX, f32::min);
                assert!(behind < reach, "{spin}: {behind} {reach}");
            }
        }
    }
}

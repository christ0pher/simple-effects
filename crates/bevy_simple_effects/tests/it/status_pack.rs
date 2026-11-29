//! EP10's presets, the status effects pack (spec docs/spec.md SFX-248): what the six files
//! claim (their form and texts, what rides on a character that moves and what is left behind,
//! the `height` and `radius` controls, loops and prewarm, pools at every slider's ends, and
//! each preset's own mechanism), on the core's CPU twin.

use bevy_simple_effects::effects;
use bevy_simple_effects::simple_effects::glam::{Affine3A, Quat, Vec3};
use bevy_simple_effects::simple_effects::{
    Blend, ControlKind, Ctx, EffectDef, EffectInstance, EmitterDef, Facing, Field, Inputs,
    MAX_PARAMS, MapMode, MeshShape, ParticleRow, Prop, Simulation, Space, TriggerEvent, gpu, io,
    look, param, quick,
};
use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::sync::Arc;

/// The pack's presets, by file stem.
const PACK: [&str; 6] = [
    "buff_aura",
    "burning",
    "debuff_aura",
    "frozen",
    "poisoned",
    "stunned",
];

/// The emitters that live in the effect's space and ride on the character; every other
/// emitter of the pack is left to the world.
const RIDES: [(&str, &[&str]); 6] = [
    (
        "buff_aura",
        &["ring", "ground", "runners", "motes", "shine"],
    ),
    ("burning", &["flames", "glow", "haze"]),
    (
        "debuff_aura",
        &["stain", "dark_ring", "closing", "motes", "gloom"],
    ),
    ("frozen", &["shards", "frost", "glints", "chill"]),
    ("poisoned", &["bubbles", "pops", "aura"]),
    ("stunned", &["stars", "sparkles", "halo"]),
];

/// What the body sheds, per preset: left to the world.
const SHED: [(&str, &[&str]); 6] = [
    ("buff_aura", &[]),
    ("burning", &["tips", "embers", "smoke"]),
    ("debuff_aura", &[]),
    ("frozen", &["mist"]),
    ("poisoned", &["drips", "splats", "mist"]),
    ("stunned", &[]),
];

const DT: f32 = 1.0 / 60.0;
/// The body the files are made for.
const HEIGHT: f32 = 1.8;
const RADIUS: f32 = 0.35;
/// A walk and a run, units a second.
const WALK: f32 = 1.5;
const RUN: f32 = 6.0;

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

fn emitter<'a>(def: &'a EffectDef, name: &str) -> &'a EmitterDef {
    &def.emitters[index(def, name)]
}

/// The definition with a control at `value` (an instance bakes it).
fn with(def: &EffectDef, control: &str, value: f32) -> EffectDef {
    let mut d = def.clone();
    param::set(&mut d, &format!("control.{control}"), value).unwrap();
    d
}

/// The definition for a body of this height and radius.
fn fitted(def: &EffectDef, height: f32, radius: f32) -> EffectDef {
    with(&with(def, "height", height), "radius", radius)
}

/// The effect with a control at `value`, as an instance runs it.
fn baked(def: &EffectDef, control: &str, value: f32) -> EffectDef {
    quick::bake(&with(def, control, value)).def
}

/// The definition with a colour control at `rgb`.
fn colored(def: &EffectDef, control: &str, rgb: Vec3) -> EffectDef {
    let mut d = def.clone();
    for (comp, v) in ["r", "g", "b"].iter().zip(rgb.to_array()) {
        param::set(&mut d, &format!("control.{control}.{comp}"), v).unwrap();
    }
    quick::bake(&d).def
}

fn ctx(intensity: f32, node_age: f32, age: f32) -> Ctx {
    Ctx {
        intensity,
        lod: 1.0,
        node_age,
        particle_age_norm: age,
        particle_speed: 0.0,
        params: [0.0; MAX_PARAMS],
        strip: 0.0,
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

fn mean(values: impl IntoIterator<Item = f32>) -> f32 {
    let (mut sum, mut n) = (0.0f64, 0u32);
    for v in values {
        sum += v as f64;
        n += 1;
    }
    assert!(n > 0, "nothing to average");
    (sum / n as f64) as f32
}

fn close(a: f32, b: f32, share: f32) -> bool {
    (a - b).abs() <= share * b.abs()
}

/// Each emitter's live particles.
fn lives(fx: &EffectInstance, def: &EffectDef) -> Vec<usize> {
    (0..def.emitters.len()).map(|e| fx.live_of(e)).collect()
}

/// What an emitter's particles did over a run: each particle's row when it was first seen
/// (its birth) and when it was last seen before it was gone (its end), by its seed.
struct Lives {
    births: Vec<ParticleRow>,
    ends: Vec<ParticleRow>,
}

/// Plays `def` for `steps` updates with the entity at `frame(step)` and follows the emitter's
/// particles; `each` sees the instance after every update.
fn follow(
    def: &EffectDef,
    name: &str,
    inputs: &Inputs,
    steps: usize,
    frame: impl Fn(usize) -> Affine3A,
    mut each: impl FnMut(usize, &EffectInstance),
) -> Lives {
    let e = index(def, name);
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 2);
    let mut seen: BTreeMap<u32, ParticleRow> = BTreeMap::new();
    let mut out = Lives {
        births: Vec::new(),
        ends: Vec::new(),
    };
    for step in 0..steps {
        fx.update(DT, inputs, frame(step));
        let now: BTreeMap<u32, ParticleRow> = fx.batches()[e]
            .rows()
            .into_iter()
            .map(|r| (r.seed, r))
            .collect();
        // (What a prewarmed effect holds on its first frame was born before it.)
        for (seed, row) in &now {
            if step > 0 && !seen.contains_key(seed) {
                out.births.push(row.clone());
            }
        }
        for (seed, row) in &seen {
            if !now.contains_key(seed) {
                out.ends.push(row.clone());
            }
        }
        seen = now;
        each(step, &fx);
    }
    out
}

/// The same at the identity.
fn lived(def: &EffectDef, name: &str, inputs: &Inputs, steps: usize) -> Lives {
    follow(def, name, inputs, steps, |_| Affine3A::IDENTITY, |_, _| {})
}

/// The bodies the `height` and `radius` controls are tried at: the default, the sliders' ends
/// and a tall thin one.
const BODIES: [(f32, f32); 4] = [(HEIGHT, RADIUS), (0.5, 0.1), (6.0, 2.0), (3.0, 0.2)];

/// A point's distance from the effect's `Y` axis.
fn out(p: Vec3) -> f32 {
    p.x.hypot(p.z)
}

// spec: SFX-248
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
        // The body: the origin at the feet, fitted per entity.
        for word in ["feet", "+Y up", "EffectControls", "`height`", "`radius`"] {
            assert!(def.description.contains(word), "{stem}: {word}");
        }
        let rides = RIDES.iter().find(|(s, _)| *s == stem).unwrap().1;
        let shed = SHED.iter().find(|(s, _)| *s == stem).unwrap().1;
        assert_eq!(rides.len() + shed.len(), def.emitters.len(), "{stem}");
        for e in &def.emitters {
            assert!(e.description.len() > 40, "{stem}: {}", e.name);
            // Each emitter is where the test's own list has it and says so.
            let (space, says, other) = if rides.contains(&e.name.as_str()) {
                (Space::Local, "space: Local", "space: World")
            } else {
                assert!(shed.contains(&e.name.as_str()), "{stem}: {}", e.name);
                (Space::World, "space: World", "space: Local")
            };
            assert_eq!(e.space, space, "{stem}: {}", e.name);
            assert!(e.description.contains(says), "{stem}: {}", e.name);
            assert!(!e.description.contains(other), "{stem}: {}", e.name);
            // The effect's text names what is shed.
            if space == Space::World {
                assert!(
                    def.description.contains(&format!("`{}`", e.name)),
                    "{stem}: {}",
                    e.name
                );
            }
        }
        assert!(def.controls.len() >= 6, "{stem}");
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
        // The same two body controls in every preset, in units.
        let kind = |name: &str| {
            let c = def.controls.iter().find(|c| c.name == name).unwrap();
            assert_eq!(c.unit, "units", "{stem}: {name}");
            c.kind
        };
        assert_eq!(
            kind("height"),
            ControlKind::Slider {
                min: 0.5,
                max: 6.0,
                default: HEIGHT,
                value: HEIGHT
            },
            "{stem}"
        );
        assert_eq!(
            kind("radius"),
            ControlKind::Slider {
                min: 0.1,
                max: 2.0,
                default: RADIUS,
                value: RADIUS
            },
            "{stem}"
        );
        assert_eq!(def.controls[0].name, "height", "{stem}");
        assert_eq!(def.controls[1].name, "radius", "{stem}");
    }
}

// spec: SFX-248
#[test]
fn the_files_are_their_controls_defaults() {
    for stem in PACK {
        let def = preset(stem);
        // Every control stands at its default, so the running definition is the file's own.
        let running = quick::bake(&def).def;
        assert_eq!(running.emitters, def.emitters, "{stem}");
        assert_eq!(running.lights, def.lights, "{stem}");
        assert_eq!(
            (running.duration, running.prewarm),
            (def.duration, def.prewarm)
        );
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
                        // What the slider sets at its default is what the file holds: moving
                        // the slider away and back changes nothing.
                        let sets = t.scale * default + t.offset;
                        let holds = param::get(&def, &t.path).unwrap();
                        assert_eq!(
                            holds.to_bits(),
                            sets.to_bits(),
                            "{stem}: {} sets {} to {sets}, the file holds {holds}",
                            c.name,
                            t.path
                        );
                    }
                    // The slider does move the effect: at either end the running definition
                    // is another one, and back at its default the file's again.
                    for end in [min, max] {
                        // (A child's count is not in the definition: the bake hands the
                        // emitter's density to its bursts and events.)
                        let moved = quick::bake(&with(&def, &c.name, end));
                        let away = &moved.def;
                        assert!(
                            away.emitters != def.emitters
                                || away.lights != def.lights
                                || away.prewarm != def.prewarm
                                || moved.burst_scale != quick::bake(&def).burst_scale,
                            "{stem}: {} at {end} changes nothing",
                            c.name
                        );
                        let back = baked(&with(&def, &c.name, end), &c.name, default);
                        assert_eq!(back.emitters, def.emitters, "{stem}: {}", c.name);
                        assert_eq!(back.lights, def.lights, "{stem}: {}", c.name);
                        assert_eq!(back.prewarm, def.prewarm, "{stem}: {}", c.name);
                    }
                    // Every target is moved by its slider at its largest, each on its own.
                    let away = quick::bake(&with(&def, &c.name, max)).def;
                    for t in &c.targets {
                        if t.path.contains("quick.") {
                            // (A modifier is folded into the keys by the bake and neutral
                            // after it: its factor is what moves.)
                            assert!(
                                max * t.scale + t.offset != 1.0,
                                "{stem}: {} leaves {}",
                                c.name,
                                t.path
                            );
                        } else {
                            let (before, after) =
                                (param::get(&def, &t.path), param::get(&away, &t.path));
                            assert!(
                                before.is_some() && before != after,
                                "{stem}: {} at {max} leaves {} at {before:?}",
                                c.name,
                                t.path
                            );
                        }
                    }
                }
                ControlKind::Color { default, value } => {
                    assert_eq!(value, default, "{stem}: {}", c.name)
                }
            }
        }
    }
}

// spec: SFX-248
#[test]
fn three_start_full_and_three_start_as_the_status_sets_in() {
    // Prewarmed: every emitter holds on the first frame what it holds 10 s later.
    for (stem, prewarm) in [("stunned", 1.5), ("buff_aura", 3.5), ("debuff_aura", 3.5)] {
        let def = preset(stem);
        assert_eq!((def.duration, def.prewarm), (None, prewarm), "{stem}");
        for intensity in [0.0, 0.5, 1.0] {
            let mut fx = played(&def, 1, &at(intensity), 1);
            let first = lives(&fx, &def);
            for _ in 0..600 {
                fx.update(DT, &at(intensity), Affine3A::IDENTITY);
            }
            let later = lives(&fx, &def);
            for ((first, later), e) in first.iter().zip(&later).zip(&def.emitters) {
                let slack = (0.2 * *later as f32).max(2.0);
                assert!(
                    (*first as f32 - *later as f32).abs() <= slack,
                    "{stem} at intensity {intensity}: {} holds {first} on the first frame, {later} 10 s later",
                    e.name
                );
            }
        }
    }
    // The other three set in: no prewarm, a frame's births at first, and within 2.5 s
    // (`burning`) or 3.5 s each emitter holds what it holds 10 s later.
    for (stem, full) in [("burning", 150), ("poisoned", 210), ("frozen", 210)] {
        let def = preset(stem);
        assert_eq!((def.duration, def.prewarm), (None, 0.0), "{stem}");
        let mut fx = played(&def, 1, &Inputs::default(), 1);
        let first = fx.live();
        for _ in 1..full {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        }
        let soon = lives(&fx, &def);
        for _ in full..600 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        }
        let later = lives(&fx, &def);
        assert!(first * 10 < later.iter().sum::<usize>(), "{stem}: {first}");
        for ((soon, later), e) in soon.iter().zip(&later).zip(&def.emitters) {
            let slack = (0.3 * *later as f32).max(3.0);
            assert!(
                (*soon as f32 - *later as f32).abs() <= slack,
                "{stem}: {} holds {soon} after {full} steps, {later} after 10 s",
                e.name
            );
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

// spec: SFX-248
#[test]
fn the_pools_hold_at_every_sliders_ends_and_through_a_step_of_the_intensity() {
    for stem in PACK {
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
        for (case, at_case) in cases {
            // Full intensity for 6 s; then from none to full and back, 4 s each.
            for (plan, steps) in [(&[1.0][..], 360), (&[0.0, 1.0, 0.0][..], 240)] {
                let mut fx = EffectInstance::new(Arc::new(at_case.clone()), 5);
                for (phase, intensity) in plan.iter().enumerate() {
                    for step in 0..steps {
                        fx.update(DT, &at(*intensity), Affine3A::IDENTITY);
                        for (e, emitter) in def.emitters.iter().enumerate() {
                            assert!(
                                fx.live_of(e) < emitter.capacity as usize,
                                "{stem}, {case}, phase {phase}: {} is full ({}) at step {step}",
                                emitter.name,
                                emitter.capacity
                            );
                        }
                    }
                }
            }
        }
    }
}

// spec: SFX-248
#[test]
fn the_pack_runs_on_the_cpu_without_animations_or_targets() {
    for stem in PACK {
        let def = preset(stem);
        assert!(!def.description.contains("EffectTargets"), "{stem}");
        for (e, emitter) in def.emitters.iter().enumerate() {
            let at = format!("{stem}/{}", emitter.name);
            assert_eq!(emitter.simulation, Simulation::Cpu, "{at}");
            assert!(!gpu::effective(&def, e), "{at}");
            assert!(emitter.animate.is_empty(), "{at}");
            assert!(emitter.follow.is_empty(), "{at}");
        }
    }
}

// spec: SFX-248
#[test]
fn the_single_quads_and_the_stars_stay_at_any_level_of_detail() {
    let lod = |lod: f32| Inputs {
        lod,
        ..Inputs::default()
    };
    // (the preset, its emitters whose count does not follow the level of detail)
    for (stem, kept) in [
        ("burning", &[][..]),
        ("frozen", &[][..]),
        ("poisoned", &["splats"][..]),
        ("stunned", &["stars", "halo"][..]),
        ("buff_aura", &["ring", "ground"][..]),
        ("debuff_aura", &["stain", "closing"][..]),
    ] {
        let def = preset(stem);
        let mut found: Vec<&str> = def
            .emitters
            .iter()
            .filter(|e| e.lod_scale.is_some())
            .map(|e| e.name.as_str())
            .collect();
        found.sort();
        let mut want = kept.to_vec();
        want.sort();
        assert_eq!(found, want, "{stem}");
        let full = played(&def, 2, &lod(1.0), 420);
        let half = played(&def, 2, &lod(0.5), 420);
        for e in &def.emitters {
            let (a, b) = (
                full.live_of(index(&def, &e.name)) as f32,
                half.live_of(index(&def, &e.name)) as f32,
            );
            if kept.contains(&e.name.as_str()) && e.trigger.is_none() {
                assert_eq!(e.lod_scale, Some(Prop::Const(1.0)), "{stem}/{}", e.name);
                assert_eq!(a, b, "{stem}/{}", e.name);
                assert!(a > 0.0, "{stem}/{}", e.name);
            } else if e.trigger.is_none() {
                // A rate thins with the level of detail.
                assert!(
                    (b - 0.5 * a).abs() <= (0.2 * a).max(3.0),
                    "{stem}/{}: {a} at full detail, {b} at half",
                    e.name
                );
            }
        }
    }
    // The children's counts are whole. `splats` (one a drip) keeps its ring at any level
    // of detail: one for each drip that lands, also where the drips are thinned.
    let def = preset("poisoned");
    for detail in [1.0, 0.5, 0.2] {
        let drips = follow(
            &def,
            "drips",
            &lod(detail),
            600,
            |_| Affine3A::IDENTITY,
            |_, _| {},
        );
        let splats = follow(
            &def,
            "splats",
            &lod(detail),
            600,
            |_| Affine3A::IDENTITY,
            |_, _| {},
        );
        assert!(drips.ends.len() > 5, "{detail}: {}", drips.ends.len());
        assert_eq!(
            splats.births.len(),
            drips.ends.len(),
            "level of detail {detail}"
        );
    }
    // `pops` (four a bubble) gives two at half the level of detail and none below a quarter.
    for (detail, each) in [(1.0, 4), (0.5, 2), (0.2, 0)] {
        let bubbles = follow(
            &def,
            "bubbles",
            &lod(detail),
            600,
            |_| Affine3A::IDENTITY,
            |_, _| {},
        );
        let pops = follow(
            &def,
            "pops",
            &lod(detail),
            600,
            |_| Affine3A::IDENTITY,
            |_, _| {},
        );
        assert!(bubbles.ends.len() > 20, "{detail}");
        assert_eq!(
            pops.births.len(),
            each * bubbles.ends.len(),
            "level of detail {detail}"
        );
    }
    // `sparkles` (two at each tenth of a second of a star's life) gives one at half the level
    // of detail and none below it, while the stars stay.
    let def = preset("stunned");
    let stars = index(&def, "stars");
    let sparkles = index(&def, "sparkles");
    let at_full = played(&def, 2, &lod(1.0), 300);
    let at_half = played(&def, 2, &lod(0.5), 300);
    let at_less = played(&def, 2, &lod(0.4), 300);
    assert_eq!(at_half.live_of(stars), at_full.live_of(stars));
    assert_eq!(at_less.live_of(stars), at_full.live_of(stars));
    assert!(close(
        at_half.live_of(sparkles) as f32,
        0.5 * at_full.live_of(sparkles) as f32,
        0.25
    ));
    assert_eq!(at_less.live_of(sparkles), 0);
}

/// A character's path: it walks for 3 s, then runs, turning all the while, and jumps half a
/// unit high at 4 s. The entity's frame after `step` updates.
fn path(steps: usize) -> Vec<Affine3A> {
    let mut at = Vec3::ZERO;
    let mut frames = Vec::with_capacity(steps);
    for step in 0..steps {
        let t = step as f32 * DT;
        let speed = if t < 3.0 { WALK } else { RUN };
        let heading = 0.5 * t;
        at += Vec3::new(heading.cos(), 0.0, -heading.sin()) * speed * DT;
        let jump = (t - 4.0).clamp(0.0, 0.6);
        at.y = 5.5 * jump * (0.6 - jump);
        frames.push(Affine3A::from_rotation_translation(
            Quat::from_rotation_y(heading),
            at,
        ));
    }
    frames
}

// spec: SFX-248
#[test]
fn what_belongs_to_the_character_rides_on_it() {
    let frames = path(480);
    for (stem, rides) in RIDES {
        let def = preset(stem);
        let mut still = EffectInstance::new(Arc::new(def.clone()), 3);
        let mut moving = EffectInstance::new(Arc::new(def.clone()), 3);
        let mut compared = 0;
        for (step, frame) in frames.iter().enumerate() {
            still.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            moving.update(DT, &Inputs::default(), *frame);
            let back = frame.inverse();
            // Each riding particle is, in the character's frame, where it is on a character
            // that stands: the same particles at the same places.
            for name in rides {
                let (a, b) = (rows(&still, &def, name), rows(&moving, &def, name));
                assert_eq!(a.len(), b.len(), "{stem}/{name} at step {step}");
                for (a, b) in a.iter().zip(&b) {
                    assert_eq!(a.seed, b.seed, "{stem}/{name}");
                    let on_body = back.transform_point3(b.position);
                    assert!(
                        on_body.distance(a.position) < 2e-3,
                        "{stem}/{name} at step {step}: {on_body:?} on the moving body, {:?} on the standing one",
                        a.position
                    );
                    compared += 1;
                }
            }
            // The lights ride too: a light at a point of the effect stands there; the one on
            // `burning`'s glow follows its particle with a time constant of 0.04 s, so it
            // is at most that long behind the body (0.24 units at a run).
            let (a, b) = (still.lights(), moving.lights());
            assert_eq!(a.len(), def.lights.len(), "{stem}");
            assert_eq!(a.len(), b.len(), "{stem}");
            for (k, (a, b)) in a.iter().zip(b).enumerate() {
                let smoothing = def.lights[k].smoothing;
                let slack = if smoothing > 0.0 {
                    assert_eq!((stem, k, smoothing), ("burning", 1, 0.04));
                    // (In the jump the body is a little faster than its run.)
                    7.0 * smoothing + 0.03
                } else {
                    2e-3
                };
                let on_body = back.transform_point3(b.position);
                assert!(
                    on_body.distance(a.position) <= slack,
                    "{stem}: light {k} at step {step}: {on_body:?} for {:?}",
                    a.position
                );
            }
        }
        assert!(compared > 2000, "{stem}: {compared}");
    }
}

/// How far the air's drag (`k` a second) has held a drop back that was let go at the body's
/// speed `v`, `age` seconds ago: `v·(age − (1 − e^(−k·age)) / k)`.
fn held_back(v: f32, k: f32, age: f32) -> f32 {
    v * (age - (1.0 - (-k * age).exp()) / k)
}

// spec: SFX-248
#[test]
fn what_the_body_sheds_is_left_behind_by_the_stated_amount() {
    // The character moves along +X at a walk and at a run; `x` below is a particle's place
    // along the path, measured from the body (negative: behind it).
    let straight = |speed: f32| {
        move |step: usize| Affine3A::from_translation(Vec3::X * speed * DT * (step + 1) as f32)
    };
    // How far from the body's axis along X an emitter's particles get on a body at rest.
    let spread = |def: &EffectDef, name: &str| -> f32 {
        let mut most = 0.0f32;
        follow(
            def,
            name,
            &Inputs::default(),
            480,
            |_| Affine3A::IDENTITY,
            |_, fx| {
                for r in rows(fx, def, name) {
                    most = most.max(r.position.x.abs());
                }
            },
        );
        most
    };
    // Every particle's (age, place along the path from the body) over a run at `speed`,
    // but those born in the instance's first update: it learns its body's velocity from its
    // second update on, so what it sheds in the first inherits none.
    let places = |def: &EffectDef, name: &str, speed: f32| -> Vec<(f32, f32)> {
        let mut out = Vec::new();
        follow(
            def,
            name,
            &Inputs::default(),
            600,
            straight(speed),
            |step, fx| {
                let body = speed * DT * (step + 1) as f32;
                for r in rows(fx, def, name) {
                    if r.age < step as f32 * DT - 1e-3 {
                        out.push((r.age, r.position.x - body));
                    }
                }
            },
        );
        out
    };
    // The share of the way the body went in a particle's age that the particle is behind it,
    // over the particles older than `from` (their own drift is to every side and averages out).
    let lag_share = |places: &[(f32, f32)], speed: f32, from: f32| -> f32 {
        let old = || places.iter().filter(|(age, _)| *age > from);
        mean(old().map(|(_, x)| -x)) / mean(old().map(|(age, _)| speed * age))
    };

    let burning = preset("burning");
    let poisoned = preset("poisoned");
    let frozen = preset("frozen");

    // The flames' tips take 0.6 of the body's velocity: a tip of age `a` lags `0.4·speed·a`
    // behind where it would be on a body at rest, at most 0.3 units at a walk and 1.21 at a
    // run within its 0.504 s. With its start on the body's box, its own speed and its
    // turbulence no tip is ever more than 1.2 units behind a walker's axis or 2.2 behind a
    // runner's.
    let tips = emitter(&burning, "tips");
    assert_eq!(tips.inherit_velocity, 0.6);
    let oldest = tips.lifetime.eval(&ctx(1.0, 0.0, 0.0)) * (1.0 + tips.lifetime_jitter);
    assert!(close(oldest, 0.504, 1e-4));
    let at_rest = spread(&burning, "tips");
    assert!(at_rest > RADIUS && at_rest < 0.8, "{at_rest}");
    for (speed, lag, behind) in [(WALK, 0.3, 1.2), (RUN, 1.21, 2.2)] {
        assert!(close(0.4 * speed * oldest, lag, 0.01));
        let places = places(&burning, "tips", speed);
        assert!(places.len() > 5000);
        let (furthest, ahead) = span(places.iter().map(|(_, x)| *x));
        assert!(
            furthest > -behind && ahead < 0.9,
            "{furthest}..{ahead} at {speed}"
        );
        // The law itself: over the older tips the lag is 0.4 of the way the body went.
        let share = lag_share(&places, speed, 0.25);
        assert!((share - 0.4).abs() < 0.05, "at {speed}: {share}");
    }

    // The embers, the smoke and both mists take none of it: each stays where it was shed,
    // so it is behind the body by the way the body went in its age: up to the body's speed
    // times its longest life.
    for (def, name, oldest, from) in [
        (&burning, "embers", 1.43, 0.5),
        (&burning, "smoke", 2.28, 1.0),
        (&poisoned, "mist", 3.25, 1.0),
        (&frozen, "mist", 2.125, 1.0),
    ] {
        let e = emitter(def, name);
        assert_eq!(e.inherit_velocity, 0.0, "{name}");
        let life = e.lifetime.eval(&ctx(1.0, 0.0, 0.0)) * (1.0 + e.lifetime_jitter);
        assert!(close(life, oldest, 1e-3), "{name}: {life}");
        let at_rest = spread(def, name);
        for speed in [WALK, RUN] {
            let places = places(def, name, speed);
            assert!(places.len() > 2000, "{name}");
            let share = lag_share(&places, speed, from);
            assert!((share - 1.0).abs() < 0.06, "{name} at {speed}: {share}");
            // None gets ahead of the body by more than it strays on a body at rest (and
            // the embers' turbulence, another where the body has moved to).
            let ahead = span(places.iter().map(|(_, x)| *x)).1;
            assert!(
                ahead <= at_rest + 0.3,
                "{name} at {speed}: {ahead} for {at_rest}"
            );
        }
    }

    // A drip is let go at the body's velocity and held back by the air's drag of 1.5 a
    // second: exactly `held_back` behind where it left the body's cylinder, 0.37 units in
    // radius; when it lands that is at most 0.3 of the body's speed in units.
    let drips = emitter(&poisoned, "drips");
    assert_eq!(drips.inherit_velocity, 1.0);
    for speed in [WALK, RUN] {
        let places = places(&poisoned, "drips", speed);
        assert!(places.len() > 1000);
        let mut furthest = 0.0f32;
        for (age, x) in &places {
            let lag = held_back(speed, 1.5, *age);
            assert!(
                (x + lag).abs() <= 1.05 * RADIUS + 0.02 * speed,
                "a drip of age {age} is {x} from a body moving at {speed}; the drag holds it back {lag}"
            );
            furthest = furthest.max(lag);
        }
        assert!(
            furthest > 0.2 * speed && furthest < 0.3 * speed,
            "{furthest}"
        );
        // Each drip by itself, when it lands (its last age before the plane takes it): one
        // from low on the body lands soonest, 0.12 of the body's speed behind, one from high
        // up last, 0.29 behind.
        let mut last: BTreeMap<u32, f32> = BTreeMap::new();
        let mut alive: Vec<u32> = Vec::new();
        follow(
            &poisoned,
            "drips",
            &Inputs::default(),
            600,
            straight(speed),
            |_, fx| {
                alive.clear();
                for r in rows(fx, &poisoned, "drips") {
                    let age = last.entry(r.seed).or_insert(0.0);
                    *age = age.max(r.age);
                    alive.push(r.seed);
                }
            },
        );
        let landed: Vec<f32> = last
            .iter()
            .filter(|(seed, age)| !alive.contains(seed) && **age > 0.0)
            .map(|(_, age)| held_back(speed, 1.5, *age) / speed)
            .collect();
        assert!(landed.len() > 50, "{}", landed.len());
        let (least, most) = span(landed);
        assert!(
            least > 0.10 && least < 0.14 && most > 0.27 && most < 0.30,
            "at {speed}: {least}..{most} of the speed"
        );
    }

    // A ring where a drip landed stays on the ground where it is while the body moves on.
    let mut first: BTreeMap<u32, Vec3> = BTreeMap::new();
    let mut checked = 0;
    follow(
        &poisoned,
        "splats",
        &Inputs::default(),
        480,
        straight(RUN),
        |_, fx| {
            for r in rows(fx, &poisoned, "splats") {
                let born = *first.entry(r.seed).or_insert(r.position);
                assert!(born.distance(r.position) < 1e-5);
                checked += 1;
            }
        },
    );
    assert!(checked > 300, "{checked}");

    // Once shed, the body has no hold on a particle: after 3 s on the path of `path` (a
    // walk, a run, a turn, a jump) the body either goes on or stops dead, and every particle
    // shed before that moves on bit for bit the same in both, to the end of its life.
    let frames = path(360);
    for (stem, shed) in SHED {
        let def = preset(stem);
        let mut going = EffectInstance::new(Arc::new(def.clone()), 4);
        for frame in &frames[..240] {
            going.update(DT, &Inputs::default(), *frame);
        }
        let mut stopped = going.clone();
        let shed_by: Vec<BTreeMap<u32, ()>> = shed
            .iter()
            .map(|name| {
                rows(&going, &def, name)
                    .iter()
                    .map(|r| (r.seed, ()))
                    .collect()
            })
            .collect();
        let mut compared = 0;
        for frame in &frames[240..] {
            going.update(DT, &Inputs::default(), *frame);
            stopped.update(DT, &Inputs::default(), frames[239]);
            for (name, before) in shed.iter().zip(&shed_by) {
                let there: BTreeMap<u32, ParticleRow> = rows(&stopped, &def, name)
                    .into_iter()
                    .map(|r| (r.seed, r))
                    .collect();
                for r in rows(&going, &def, name) {
                    if before.contains_key(&r.seed) {
                        // (The ground a drip ends on lies at the feet and jumps with them:
                        // one may end sooner under a body that goes on into its jump.)
                        let Some(twin) = there.get(&r.seed) else {
                            assert_eq!((stem, *name), ("poisoned", "drips"));
                            continue;
                        };
                        assert_eq!(
                            (r.position, r.velocity, r.age),
                            (twin.position, twin.velocity, twin.age),
                            "{stem}/{name}"
                        );
                        compared += 1;
                    }
                }
            }
        }
        assert!(compared > 500 || shed.is_empty(), "{stem}: {compared}");
    }
}

/// The largest and smallest of `values`.
fn span(values: impl IntoIterator<Item = f32>) -> (f32, f32) {
    values
        .into_iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
}

/// Asserts that the births of `name` fill the upright box from `low` to `high` and `half`
/// wide and deep around the effect's `Y` axis: none outside it (by more than `slack`, a
/// frame's flight), and reaching within a tenth of its size of each bound.
fn born_in_box(def: &EffectDef, name: &str, (low, high): (f32, f32), half: f32, slack: f32) {
    // (Long enough for the slowest emitters' sixty births.)
    let steps = if emitter(def, name).rate.eval(&ctx(1.0, 0.0, 0.0)) > 20.0 {
        300
    } else {
        900
    };
    let births = lived(def, name, &Inputs::default(), steps).births;
    assert!(births.len() > 40, "{name}: {}", births.len());
    let (y0, y1) = span(births.iter().map(|r| r.position.y));
    let (x0, x1) = span(births.iter().map(|r| r.position.x));
    let (z0, z1) = span(births.iter().map(|r| r.position.z));
    let tall = high - low;
    assert!(
        y0 >= low - slack && y1 <= high + slack,
        "{name}: {y0}..{y1} for {low}..{high}"
    );
    assert!(
        y0 <= low + 0.1 * tall + slack && y1 >= high - 0.1 * tall,
        "{name}: {y0}..{y1} for {low}..{high}"
    );
    for (a, b) in [(x0, x1), (z0, z1)] {
        assert!(
            a >= -half - slack && b <= half + slack,
            "{name}: {a}..{b} for {half}"
        );
        assert!(
            a <= -0.8 * half && b >= 0.8 * half,
            "{name}: {a}..{b} for {half}"
        );
    }
}

/// Asserts that the births of `name` fill the upright cylinder from `low` to `high` within
/// `radius` of the effect's `Y` axis (and outside `inner`).
fn born_in_cylinder(
    def: &EffectDef,
    name: &str,
    (low, high): (f32, f32),
    (inner, radius): (f32, f32),
    slack: f32,
) {
    let births = lived(def, name, &Inputs::default(), 600).births;
    assert!(births.len() > 40, "{name}: {}", births.len());
    let (y0, y1) = span(births.iter().map(|r| r.position.y));
    let (r0, r1) = span(births.iter().map(|r| out(r.position)));
    let tall = high - low;
    assert!(
        y0 >= low - slack && y1 <= high + slack,
        "{name}: {y0}..{y1} for {low}..{high}"
    );
    assert!(
        y0 <= low + 0.15 * tall + slack && y1 >= high - 0.15 * tall - slack,
        "{name}: {y0}..{y1} for {low}..{high}"
    );
    assert!(
        r0 >= inner - slack && r1 <= radius + slack,
        "{name}: {r0}..{r1} for {inner}..{radius}"
    );
    assert!(
        r1 >= radius - 0.15 * (radius - inner) - slack,
        "{name}: {r0}..{r1} for {inner}..{radius}"
    );
}

/// Whether a colour is the hue of `rgb` (parallel to it).
fn hue_of(color: Vec3, rgb: Vec3) -> bool {
    color.cross(rgb).length() <= 1e-3 * color.length() * rgb.length()
}

/// Asserts what a colour control does: at `rgb` every colour of the emitters in `takes` (and
/// of the light layers in `lights`) is of that hue, whatever the intensity and the
/// particle's age, with the alpha it had; the other emitters keep theirs.
fn recolors(stem: &str, takes: &[&str], lights: &[usize]) {
    let def = preset(stem);
    let rgb = Vec3::new(0.2, 1.0, 0.6);
    let tinted = colored(&def, "color", rgb);
    for (e, plain) in def.emitters.iter().enumerate() {
        let now = &tinted.emitters[e];
        if !takes.contains(&plain.name.as_str()) {
            assert_eq!(now.color, plain.color, "{stem}/{}", plain.name);
            continue;
        }
        for intensity in [0.0, 0.5, 1.0] {
            for age in [0.0, 0.1, 0.3, 0.5, 0.7, 0.95, 1.0] {
                let c = Ctx {
                    particle_speed: 0.5,
                    ..ctx(intensity, 0.0, age)
                };
                let (was, is) = (plain.color.eval(&c), now.color.eval(&c));
                assert_eq!(was.w, is.w, "{stem}/{}", plain.name);
                assert!(
                    hue_of(is.truncate(), rgb),
                    "{stem}/{}: {is:?} at intensity {intensity}, age {age}",
                    plain.name
                );
            }
        }
    }
    for (k, plain) in def.lights.iter().enumerate() {
        let is = tinted.lights[k].color.eval(&ctx(1.0, 0.0, 0.0));
        if lights.contains(&k) {
            assert!(hue_of(is, rgb), "{stem}: light {k}: {is:?}");
        } else {
            assert_eq!(tinted.lights[k].color, plain.color, "{stem}: light {k}");
        }
    }
}

/// Asserts what a control on emitters' numbers does (its targets all `<emitter>.quick.density`):
/// at 0 none of them ever holds a particle, at `value` each rate is `value` times the file's,
/// at intensity 0, 0.5 and 1; a child's count is times it.
fn multiplies_number(stem: &str, control: &str, emitters: &[&str], value: f32) {
    let def = preset(stem);
    let c = def.controls.iter().find(|c| c.name == control).unwrap();
    let mut aimed: Vec<&str> = c.targets.iter().map(|t| t.path.as_str()).collect();
    aimed.sort();
    let mut want: Vec<String> = emitters
        .iter()
        .map(|e| format!("{e}.quick.density"))
        .collect();
    want.sort();
    assert_eq!(aimed, want, "{stem}: {control}");
    let ControlKind::Slider { min, max, .. } = c.kind else {
        panic!("{stem}: {control} is a slider")
    };
    assert_eq!((min, max), (0.0, value), "{stem}: {control}");
    let none = with(&def, control, 0.0);
    let most = quick::bake(&with(&def, control, value));
    for intensity in [0.0, 0.5, 1.0] {
        let mut fx = EffectInstance::new(Arc::new(none.clone()), 4);
        for _ in 0..180 {
            fx.update(DT, &at(intensity), Affine3A::IDENTITY);
            for name in emitters {
                assert_eq!(
                    fx.live_of(index(&def, name)),
                    0,
                    "{stem}: {control} at 0: {name}"
                );
            }
        }
        for name in emitters {
            let e = index(&def, name);
            let (was, is) = (
                def.emitters[e].rate.eval(&ctx(intensity, 0.0, 0.0)),
                most.def.emitters[e].rate.eval(&ctx(intensity, 0.0, 0.0)),
            );
            assert!(
                close(is, value * was, 1e-5),
                "{stem}: {name}: {is} for {was}"
            );
            assert_eq!(most.burst_scale[e], value, "{stem}: {name}");
            assert!(
                was > 0.0 || def.emitters[e].trigger.is_some(),
                "{stem}: {name}"
            );
        }
    }
}

/// Asserts what a brightness control does (its targets all `<emitter>.quick.brightness`): at
/// 0 each of them draws black with the alpha it had, at `value` that many times as bright.
fn multiplies_brightness(stem: &str, control: &str, emitters: &[&str], value: f32) {
    let def = preset(stem);
    let c = def.controls.iter().find(|c| c.name == control).unwrap();
    let mut aimed: Vec<&str> = c.targets.iter().map(|t| t.path.as_str()).collect();
    aimed.sort();
    let mut want: Vec<String> = emitters
        .iter()
        .map(|e| format!("{e}.quick.brightness"))
        .collect();
    want.sort();
    assert_eq!(aimed, want, "{stem}: {control}");
    let ControlKind::Slider { min, max, .. } = c.kind else {
        panic!("{stem}: {control} is a slider")
    };
    assert_eq!((min, max), (0.0, value), "{stem}: {control}");
    let (none, most) = (baked(&def, control, 0.0), baked(&def, control, value));
    for name in emitters {
        let e = index(&def, name);
        for intensity in [0.0, 0.5, 1.0] {
            for age in [0.1, 0.4, 0.5, 0.8] {
                let c = ctx(intensity, 0.0, age);
                let was = def.emitters[e].color.eval(&c);
                assert!(
                    was.w > 0.0 && was.truncate().max_element() > 0.0,
                    "{stem}: {name}"
                );
                let dark = none.emitters[e].color.eval(&c);
                assert_eq!(
                    (dark.truncate(), dark.w),
                    (Vec3::ZERO, was.w),
                    "{stem}: {name}"
                );
                let bright = most.emitters[e].color.eval(&c);
                assert!(
                    bright.truncate().distance(was.truncate() * value) < 1e-4 && bright.w == was.w,
                    "{stem}: {name}"
                );
            }
        }
    }
}

/// Asserts what a `light` control does (`effect.quick.light`, `0..4`): every light layer's
/// intensity times it, at intensity 0, 0.5 and 1.
fn multiplies_light(stem: &str) {
    let def = preset(stem);
    let c = def.controls.iter().find(|c| c.name == "light").unwrap();
    assert_eq!(c.targets.len(), 1, "{stem}");
    assert_eq!(c.targets[0].path, "effect.quick.light", "{stem}");
    assert!(matches!(
        c.kind,
        ControlKind::Slider {
            min: 0.0,
            max: 4.0,
            ..
        }
    ));
    let (none, most) = (baked(&def, "light", 0.0), baked(&def, "light", 4.0));
    assert!(!def.lights.is_empty(), "{stem}");
    let mut last = vec![0.0; def.lights.len()];
    for intensity in [0.0, 0.5, 1.0] {
        for (k, l) in def.lights.iter().enumerate() {
            let c = ctx(intensity, 0.0, 0.0);
            let was = l.intensity.eval(&c);
            // Brighter with the intensity.
            assert!(was > last[k], "{stem}: light {k}");
            last[k] = was;
            assert_eq!(none.lights[k].intensity.eval(&c), 0.0, "{stem}");
            assert!(
                close(most.lights[k].intensity.eval(&c), 4.0 * was, 1e-5),
                "{stem}"
            );
        }
    }
}

/// A stated range: its smallest and largest value.
type Range = (f32, f32);

/// The lifetimes and the speeds at birth the texts state: (emitter, its shortest and longest
/// life in seconds, its slowest and fastest start in units a second). Every birth lies within
/// them and the births reach within a tenth of the range of both ends.
fn lives_and_speeds(stem: &str, want: &[(&str, Range, Range)]) {
    let def = preset(stem);
    assert_eq!(want.len(), def.emitters.len(), "{stem}");
    for (name, life, speed) in want {
        let births = lived(&def, name, &Inputs::default(), 900).births;
        assert!(births.len() >= 8, "{stem}/{name}: {}", births.len());
        for (what, (lo, hi), got) in [
            ("lives", *life, span(births.iter().map(|b| b.lifetime))),
            (
                "starts at",
                *speed,
                span(births.iter().map(|b| b.velocity.length())),
            ),
        ] {
            let slack = 1e-3 * hi.max(1.0);
            assert!(
                got.0 >= lo - slack && got.1 <= hi + slack,
                "{stem}/{name} {what} {got:?}, stated {lo}..{hi}"
            );
            // (The few quads of a steady ring need not reach the ends of a range of nothing.)
            let reach = if births.len() > 60 { 0.1 } else { 0.35 } * (hi - lo) + slack;
            assert!(
                got.0 <= lo + reach && got.1 >= hi - reach,
                "{stem}/{name} {what} {got:?}, stated {lo}..{hi}"
            );
        }
    }
}

/// An emitter's air field `k`: its wind and its rate at a particle's age.
fn air(e: &EmitterDef, k: usize, age: f32) -> (Vec3, f32) {
    match &e.fields[k] {
        Field::Air { wind, rate } => (*wind, rate.eval(&ctx(1.0, 0.0, age))),
        other => panic!("{}: field {k} is {other:?}", e.name),
    }
}

/// The rates the texts state: (emitter, a second at intensity 0, at intensity 1).
fn rates(stem: &str, want: &[(&str, f32, f32)]) {
    let def = preset(stem);
    for (name, low, high) in want {
        let e = emitter(&def, name);
        assert_eq!(e.rate.eval(&ctx(0.0, 0.0, 0.0)), *low, "{stem}/{name}");
        assert_eq!(e.rate.eval(&ctx(1.0, 0.0, 0.0)), *high, "{stem}/{name}");
        assert_eq!(
            e.rate.eval(&ctx(0.5, 0.0, 0.0)),
            0.5 * (low + high),
            "{stem}/{name}"
        );
    }
    // Every emitter with a rate is in the list.
    for e in &def.emitters {
        let rate = e.rate.eval(&ctx(1.0, 0.0, 0.0));
        assert_eq!(
            rate > 0.0,
            want.iter().any(|(n, _, _)| *n == e.name),
            "{stem}/{}",
            e.name
        );
    }
}

/// A light layer's samples over a run at the identity: (place, intensity) each update.
fn light_run(def: &EffectDef, layer: usize, steps: usize) -> Vec<(Vec3, f32)> {
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 6);
    (0..steps)
        .map(|_| {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            let l = &fx.lights()[layer];
            (l.position, l.intensity)
        })
        .collect()
}

// spec: SFX-248
#[test]
fn burning_wraps_a_body_of_any_size_in_fire() {
    let def = preset("burning");
    rates(
        "burning",
        &[
            ("flames", 150.0, 330.0),
            ("tips", 30.0, 80.0),
            ("embers", 8.0, 26.0),
            ("smoke", 5.0, 9.0),
            ("glow", 8.0, 12.0),
            ("haze", 4.0, 7.0),
        ],
    );
    lives_and_speeds(
        "burning",
        &[
            ("flames", (0.375, 0.625), (0.715, 1.485)),
            ("tips", (0.336, 0.504), (0.18, 0.42)),
            ("embers", (0.77, 1.43), (0.4, 1.2)),
            ("smoke", (1.52, 2.28), (0.2, 0.2)),
            ("glow", (0.45, 0.75), (0.0, 0.0)),
            ("haze", (1.04, 1.56), (0.48, 0.72)),
        ],
    );
    // The flames leave within 0.3 radians of straight up; the air lifts them at 2.4 units a
    // second, the embers at 1.2 and the smoke at 0.85; the tips are lifted by 5 units a second
    // squared. A trail of embers is as long as the way the body goes in their longest life.
    for b in lived(&def, "flames", &Inputs::default(), 120).births {
        assert!(b.velocity.normalize().y >= 0.3f32.cos() - 1e-4);
    }
    assert_eq!(air(emitter(&def, "flames"), 0, 0.5).0, Vec3::Y * 2.4);
    assert_eq!(air(emitter(&def, "embers"), 0, 0.5).0, Vec3::Y * 1.2);
    assert_eq!(air(emitter(&def, "smoke"), 0, 0.5).0, Vec3::Y * 0.85);
    assert_eq!(
        emitter(&def, "tips").fields[0],
        Field::Gravity(Vec3::Y * 5.0)
    );
    assert!(close(WALK * 1.43, 2.1, 0.03) && close(RUN * 1.43, 8.6, 0.03));
    let smoke = emitter(&def, "smoke");
    assert_eq!(
        (
            smoke.size.eval(&ctx(1.0, 0.0, 0.0)),
            smoke.size.eval(&ctx(1.0, 0.0, 1.0))
        ),
        (0.4, 1.25)
    );
    for (h, r) in BODIES {
        let d = fitted(&def, h, r);
        // The flames are born on the faces of a box around the body from 0.05 to 0.85 of
        // its height, the tips from 0.32 to 0.92, the embers inside one from 0.1 to 0.9
        // (each within a frame's flight of it).
        born_in_box(&d, "flames", (0.05 * h, 0.85 * h), r, 0.04);
        born_in_box(&d, "tips", (0.32 * h, 0.92 * h), r, 0.02);
        born_in_box(&d, "embers", (0.1 * h, 0.9 * h), r, 0.03);
        born_in_box(&d, "glow", (0.2 * h, 0.8 * h), 0.5 * r, 1e-4);
        let on_face = |p: Vec3, mid: f32, half: f32| {
            (p.x.abs() / r)
                .max(p.z.abs() / r)
                .max((p.y - mid).abs() / half)
        };
        for row in lived(&d, "flames", &Inputs::default(), 120).births {
            // (A birth is a frame's flight up its face.)
            let k = on_face(
                row.position - Vec3::Y * row.velocity.y * row.age,
                0.45 * h,
                0.4 * h,
            );
            assert!(
                (k - 1.0).abs() < 0.05 + 0.03 / r,
                "a flame is born at {:?}",
                row.position
            );
        }
        // The smoke starts in a ball of the body's radius a tenth of a unit over the head;
        // the haze rises from a disc of that radius at 0.9 of the height.
        for row in lived(&d, "smoke", &Inputs::default(), 300).births {
            let from = row.position.distance(Vec3::new(0.0, h + 0.1, 0.0));
            assert!(
                from <= r + 0.02,
                "smoke is born {from} from its ball's middle"
            );
        }
        for row in lived(&d, "haze", &Inputs::default(), 300).births {
            assert!(out(row.position) <= r + 0.02 && (row.position.y - 0.9 * h).abs() < 0.03);
        }
        // The steady light stands at the glow's origin, the body's middle; the flickering
        // one on a particle of the glow, inside its box (a little behind where the
        // particle is: it follows with its smoothing).
        for (p, _) in light_run(&d, 0, 120) {
            assert!(p.distance(Vec3::new(0.0, 0.5 * h, 0.0)) < 1e-4);
        }
        for (p, _) in light_run(&d, 1, 240).into_iter().skip(30) {
            assert!(
                out(p) <= 0.71 * r + 1e-3 && (p.y - 0.5 * h).abs() <= 0.3 * h + 1e-3,
                "{p:?}"
            );
        }
    }
    // The flames rise along the body: lifted by their air at 2.4 units a second.
    let fx = played(&def, 1, &Inputs::default(), 120);
    let rising = mean(
        rows(&fx, &def, "flames")
            .iter()
            .filter(|r| r.age > 0.2)
            .map(|r| r.velocity.y),
    );
    assert!(rising > 1.5 && rising < 2.6, "{rising}");
    // With the radius the size of the flames, the tips, the glow, the smoke and the haze:
    // at 0.7 twice the size at every age; the embers keep theirs.
    let (plain, wide) = (quick::bake(&def).def, baked(&def, "radius", 0.7));
    for e in &def.emitters {
        for age in [0.0, 0.3, 0.6, 1.0] {
            let size = |d: &EffectDef| emitter(d, &e.name).size.eval(&ctx(1.0, 0.0, age));
            let k = if e.name == "embers" { 1.0 } else { 2.0 };
            assert!(close(size(&wide), k * size(&plain), 1e-5), "{}", e.name);
        }
    }
    // The height leaves every size, speed, lifetime and rate alone.
    let tall = baked(&def, "height", 6.0);
    for (a, b) in plain.emitters.iter().zip(&tall.emitters) {
        assert_eq!(
            (&a.size, &a.speed, &a.lifetime, &a.rate, &a.fields),
            (&b.size, &b.speed, &b.lifetime, &b.rate, &b.fields),
            "{}",
            a.name
        );
    }
    // The light flickers: the layer on the glow's particles swings by more than half its
    // mean within 3 s, the steady one not at all.
    let steady = light_run(&def, 0, 180);
    assert!(steady.iter().all(|(_, i)| *i == steady[0].1 && *i > 0.0));
    let flicker: Vec<f32> = light_run(&def, 1, 240)
        .into_iter()
        .skip(60)
        .map(|(_, i)| i)
        .collect();
    let (low, high) = span(flicker.iter().copied());
    let middle = mean(flicker.iter().copied());
    assert!(high - low > 0.5 * middle, "{low}..{high} around {middle}");
    // (At most the layer's 120000 lumens times the glow's largest alpha, 0.3.)
    assert!(
        low > 0.0 && high <= 36000.0 && high > 27000.0,
        "{low}..{high}"
    );
    for (k, (dim, bright)) in [(14000.0, 26000.0), (65000.0, 120000.0)]
        .into_iter()
        .enumerate()
    {
        assert_eq!(def.lights[k].intensity.eval(&ctx(0.0, 0.0, 0.0)), dim);
        assert_eq!(def.lights[k].intensity.eval(&ctx(1.0, 0.0, 0.0)), bright);
    }
    assert!(close(RUN * def.lights[1].smoothing, 0.24, 1e-4));
    // Its controls.
    recolors("burning", &["flames", "tips", "embers", "glow"], &[0, 1]);
    multiplies_number("burning", "amount", &["flames", "tips"], 3.0);
    multiplies_number("burning", "embers", &["embers"], 4.0);
    multiplies_number("burning", "smoke", &["smoke"], 3.0);
    multiplies_light("burning");
    // The haze is the last emitter, bends lightly, and its control turns it off.
    let haze = def.emitters.last().unwrap();
    assert_eq!(
        (haze.name.as_str(), haze.appearance.look.as_str()),
        ("haze", "distortion")
    );
    assert_eq!(haze.appearance.param("strength"), Some(0.028));
    let strength = |v: f32| {
        emitter(&baked(&def, "haze", v), "haze")
            .appearance
            .param("strength")
    };
    assert_eq!((strength(0.0), strength(2.0)), (Some(0.0), Some(0.056)));
    assert!(
        def.description.contains("distortion look") && haze.description.contains("distortion look")
    );
    // The smoke is dark, lit and alpha blended; the rest glows.
    for e in &def.emitters {
        let dark = e.name == "smoke";
        assert_eq!(e.appearance.blend == Blend::Alpha, dark, "{}", e.name);
        assert_eq!(e.appearance.lit > 0.0, dark, "{}", e.name);
    }
}

// spec: SFX-248
#[test]
fn poisoned_bubbles_drip_and_lie_in_mist() {
    let def = preset("poisoned");
    rates(
        "poisoned",
        &[
            ("bubbles", 10.0, 28.0),
            ("drips", 3.0, 9.0),
            ("mist", 5.0, 9.0),
            ("aura", 6.0, 6.0),
        ],
    );
    lives_and_speeds(
        "poisoned",
        &[
            ("bubbles", (1.05, 1.95), (0.208, 0.432)),
            ("pops", (0.168, 0.312), (0.45, 1.35)),
            ("drips", (0.846, 0.846), (0.0, 0.0)),
            ("splats", (0.32, 0.48), (0.0, 0.0)),
            ("mist", (1.95, 3.25), (0.05, 0.15)),
            ("aura", (0.96, 1.44), (0.0, 0.0)),
        ],
    );
    // The drips fall under 7 units a second squared against a drag of 1.5 a second and end
    // on a plane 0.09 units up; held back by at most 0.3 of the body's speed in units.
    let drips = emitter(&def, "drips");
    assert_eq!(drips.fields[0], Field::Gravity(Vec3::Y * -7.0));
    assert_eq!(drips.fields[1], Field::LinearDrag(1.5));
    assert!(
        matches!(drips.fields[2], Field::Plane { point, kill: true, .. } if point == Vec3::Y * 0.09)
    );
    assert!(close(0.3 * WALK, 0.45, 1e-4) && close(0.3 * RUN, 1.8, 1e-4));
    for (h, r) in BODIES {
        let d = fitted(&def, h, r);
        // The bubbles are born in a cylinder 1.2 radii wide from 0.1 units up to 0.6 of the
        // height above that; the drips in one 1.05 radii wide from 0.35 to 0.8 of it; the
        // mist on a ring from half a radius to 2.2 radii out, 0.14 units up.
        born_in_cylinder(&d, "bubbles", (0.1, 0.1 + 0.6 * h), (0.0, 1.2 * r), 0.02);
        born_in_cylinder(&d, "drips", (0.35 * h, 0.8 * h), (0.0, 1.05 * r), 0.03);
        born_in_cylinder(&d, "mist", (0.14, 0.14), (0.5 * r, 2.2 * r), 0.01);
        born_in_box(&d, "aura", (0.15 * h, 0.85 * h), 0.6 * r, 1e-4);
        // Every drip reaches the ground at the feet (the plane 0.09 units up takes it;
        // none ends in the air of old age), and leaves one ring there, above the ground.
        let drips = lived(&d, "drips", &Inputs::default(), 600);
        assert!(drips.ends.len() > 20, "{h}: {}", drips.ends.len());
        for row in &drips.ends {
            assert!(
                row.position.y < 0.09 + 0.1 && row.age < row.lifetime - DT,
                "a drip from a body {h} tall ends at {:?}, age {} of {}",
                row.position,
                row.age,
                row.lifetime
            );
        }
        let splats = lived(&d, "splats", &Inputs::default(), 600);
        assert_eq!(splats.births.len(), drips.ends.len());
        for row in &splats.births {
            assert!(
                row.position.y > 0.0 && row.position.y <= 0.09 + 1e-4,
                "{:?}",
                row.position
            );
        }
    }
    // The bubbles rise at 0.21 to 0.43 units a second, the faster ones larger, and each
    // bursts into four droplets where it ends.
    let fx = played(&def, 1, &Inputs::default(), 300);
    let bubbles = rows(&fx, &def, "bubbles");
    let (mut slow, mut fast) = (Vec::new(), Vec::new());
    for b in bubbles
        .iter()
        .filter(|b| b.age_norm > 0.2 && b.age_norm < 0.9)
    {
        if b.velocity.length() < 0.26 {
            slow.push(b.size);
        } else if b.velocity.length() > 0.38 {
            fast.push(b.size);
        }
    }
    assert!(slow.len() > 3 && fast.len() > 3);
    assert!(mean(fast) > 1.5 * mean(slow));
    // Between 0.05 and 0.16 units until they swell at their end.
    for b in bubbles
        .iter()
        .filter(|b| b.age_norm > 0.15 && b.age_norm < 0.92)
    {
        assert!(b.size >= 0.0499 && b.size <= 0.1601, "{}", b.size);
    }
    let births = lived(&def, "bubbles", &Inputs::default(), 300).births;
    let (slowest, fastest) = span(births.iter().map(|b| b.velocity.y));
    assert!(slowest >= 0.207 && fastest <= 0.433, "{slowest}..{fastest}");
    assert!(slowest < 0.23 && fastest > 0.41, "{slowest}..{fastest}");
    let ends = lived(&def, "bubbles", &Inputs::default(), 600).ends;
    let pops = lived(&def, "pops", &Inputs::default(), 600).births;
    assert_eq!(pops.len(), 4 * ends.len());
    for p in &pops {
        // (A bubble's last place is a step before its end; a droplet is born there.)
        let near = ends
            .iter()
            .map(|b| b.position.distance(p.position))
            .fold(f32::MAX, f32::min);
        assert!(
            near < 0.05,
            "a droplet is born {near} from where a bubble ended"
        );
    }
    for name in ["pops", "splats"] {
        let e = emitter(&def, name);
        let trigger = e.trigger.as_ref().unwrap();
        assert_eq!(trigger.event, TriggerEvent::Death, "{name}");
        assert_eq!(e.rate, Prop::Const(0.0), "{name}");
    }
    assert_eq!(
        emitter(&def, "pops").trigger.as_ref().unwrap().parent,
        "bubbles"
    );
    assert_eq!(
        emitter(&def, "splats").trigger.as_ref().unwrap().parent,
        "drips"
    );
    // The rings lie flat on the ground; the mist's size follows the radius, at 0.7 twice.
    assert!(matches!(
        emitter(&def, "splats").appearance.facing,
        Facing::Axis { normal, local: true } if normal == Vec3::Y
    ));
    let (plain, wide) = (quick::bake(&def).def, baked(&def, "radius", 0.7));
    for e in &def.emitters {
        let size = |d: &EffectDef| {
            emitter(d, &e.name).size.eval(&Ctx {
                particle_speed: 0.5,
                ..ctx(1.0, 0.0, 0.5)
            })
        };
        let k = if ["mist", "aura"].contains(&e.name.as_str()) {
            2.0
        } else {
            1.0
        };
        assert!(close(size(&wide), k * size(&plain), 1e-5), "{}", e.name);
    }
    // No light; additive.
    assert!(def.lights.is_empty());
    assert!(
        def.emitters
            .iter()
            .all(|e| e.appearance.blend == Blend::Add)
    );
    // Its controls.
    recolors(
        "poisoned",
        &["bubbles", "pops", "drips", "splats", "mist", "aura"],
        &[],
    );
    multiplies_number("poisoned", "amount", &["bubbles"], 3.0);
    multiplies_number("poisoned", "drips", &["drips"], 4.0);
    multiplies_number("poisoned", "mist", &["mist"], 3.0);
}

// spec: SFX-248
#[test]
fn frozen_sinks_mist_and_grows_shards_that_cling_and_fall() {
    let def = preset("frozen");
    rates(
        "frozen",
        &[
            ("mist", 10.0, 22.0),
            ("shards", 6.0, 12.0),
            ("frost", 40.0, 90.0),
            ("glints", 4.0, 9.0),
            ("chill", 6.0, 6.0),
        ],
    );
    lives_and_speeds(
        "frozen",
        &[
            ("mist", (1.275, 2.125), (0.0, 0.0)),
            ("shards", (1.76, 2.64), (0.0, 0.0)),
            ("frost", (1.12, 2.08), (0.0, 0.0)),
            ("glints", (0.315, 0.585), (0.0, 0.0)),
            ("chill", (1.04, 1.56), (0.0, 0.0)),
        ],
    );
    // A shard is a fifth of a unit long (the shard mesh is one long at size 1).
    assert_eq!(emitter(&def, "shards").size.eval(&ctx(1.0, 0.0, 0.5)), 0.2);
    assert_eq!(
        emitter(&def, "shards")
            .appearance
            .mesh
            .as_ref()
            .unwrap()
            .scale
            .y,
        1.0
    );
    assert_eq!(air(emitter(&def, "mist"), 0, 0.5).0, Vec3::Y * -0.45);
    for (h, r) in BODIES {
        let d = fitted(&def, h, r);
        // The mist is born in a cylinder 1.1 radii wide from a quarter to 0.95 of the
        // height; the shards, the frost and the glints on the faces of boxes around the
        // body; the glow in one at its middle.
        born_in_cylinder(&d, "mist", (0.25 * h, 0.95 * h), (0.0, 1.1 * r), 0.01);
        born_in_box(&d, "shards", (0.14 * h, 0.9 * h), 0.95 * r, 1e-3);
        born_in_box(&d, "frost", (0.08 * h, 0.92 * h), r, 1e-4);
        born_in_box(&d, "glints", (0.08 * h, 0.92 * h), r, 1e-4);
        born_in_box(&d, "chill", (0.15 * h, 0.85 * h), 0.6 * r, 1e-4);
        // The frost and the glints are at rest on those faces all their life.
        let fx = played(&d, 1, &Inputs::default(), 200);
        for name in ["frost", "glints"] {
            for row in rows(&fx, &d, name) {
                let p = row.position;
                let face = (p.x.abs() / r)
                    .max(p.z.abs() / r)
                    .max((p.y - 0.5 * h).abs() / (0.42 * h));
                assert!(
                    (face - 1.0).abs() < 1e-3 && row.velocity == Vec3::ZERO,
                    "{name}: {p:?}"
                );
            }
        }
        // A shard clings where it grew for the first 0.6 of its life, then falls at 2.2
        // heights a second and ends at the feet: at any height in the same time.
        let mut born: BTreeMap<u32, Vec3> = BTreeMap::new();
        let mut falling = Vec::new();
        let shards = follow(
            &d,
            "shards",
            &Inputs::default(),
            600,
            |_| Affine3A::IDENTITY,
            |_, fx| {
                for row in rows(fx, &d, "shards") {
                    let at = *born.entry(row.seed).or_insert(row.position);
                    if row.age_norm <= 0.6 {
                        assert!(row.position.distance(at) < 1e-4 && row.velocity == Vec3::ZERO);
                    } else if row.age_norm > 0.8 {
                        falling.push(row.velocity.y);
                    }
                }
            },
        );
        assert!(falling.len() > 50);
        for v in &falling {
            assert!(
                close(*v, -2.2 * h, 0.05),
                "a shard falls at {v} from a body {h} tall"
            );
        }
        assert!(shards.ends.len() > 20);
        let landed = shards
            .ends
            .iter()
            .filter(|row| {
                row.position.y < 0.02 + 2.2 * h * DT + 1e-3 && row.age < row.lifetime - DT
            })
            .count();
        assert!(
            landed as f32 >= 0.95 * shards.ends.len() as f32,
            "{landed} of {} shards land from a body {h} tall",
            shards.ends.len()
        );
        // The mist sinks at about 0.45 units a second (its turbulence stirs it).
        let mut sinking = Vec::new();
        follow(
            &d,
            "mist",
            &Inputs::default(),
            300,
            |_| Affine3A::IDENTITY,
            |_, fx| {
                for row in rows(fx, &d, "mist") {
                    if row.age > 0.8 {
                        sinking.push(row.velocity.y);
                    }
                }
            },
        );
        let sinking = mean(sinking);
        assert!((sinking + 0.45).abs() < 0.09, "{sinking}");
    }
    // The mist has no ground of its own (a plane at the feet would lift it in a jump): it
    // fades softly into whatever it sinks into.
    let mist = emitter(&def, "mist");
    assert!(mist.fields.iter().all(|f| !f.moves()));
    assert!(mist.appearance.soft > 0.0);
    // The shards are mesh particles of the shard shape, lit; the rest is additive.
    let shards = emitter(&def, "shards");
    let mesh = shards.appearance.mesh.as_ref().unwrap();
    assert_eq!(mesh.shape, MeshShape::Shard);
    assert!(mesh.opaque);
    assert_eq!(shards.spin, (0.0, 0.0));
    for e in def.emitters.iter().filter(|e| e.name != "shards") {
        assert!(
            e.appearance.mesh.is_none() && e.appearance.blend == Blend::Add,
            "{}",
            e.name
        );
    }
    assert!(def.lights.is_empty());
    // With the radius the mist's and the glow's size: at 0.7 twice; the rest keeps its own.
    let (plain, wide) = (quick::bake(&def).def, baked(&def, "radius", 0.7));
    for e in &def.emitters {
        let size = |d: &EffectDef| emitter(d, &e.name).size.eval(&ctx(1.0, 0.0, 0.5));
        let k = if ["mist", "chill"].contains(&e.name.as_str()) {
            2.0
        } else {
            1.0
        };
        assert!(close(size(&wide), k * size(&plain), 1e-5), "{}", e.name);
    }
    // Its controls.
    recolors(
        "frozen",
        &["mist", "shards", "frost", "glints", "chill"],
        &[],
    );
    multiplies_number("frozen", "mist", &["mist"], 3.0);
    multiplies_number("frozen", "shards", &["shards"], 3.0);
    multiplies_number("frozen", "sparkle", &["frost", "glints"], 2.0);
}

/// The stunned ring's numbers for a body: its centre, its axis (tilted 14 degrees from +Y
/// toward +X) and its radius.
fn stun_ring(h: f32, r: f32) -> (Vec3, Vec3, f32) {
    let tilt = 14.0f32.to_radians();
    (
        Vec3::new(0.0, h + 0.22, 0.0),
        Vec3::new(tilt.sin(), tilt.cos(), 0.0),
        0.9 * r,
    )
}

/// Where a star is on the ring: (its distance from the axis, its height over the ring's
/// plane, its angle around the axis).
fn on_ring(p: Vec3, (centre, axis, _): (Vec3, Vec3, f32)) -> (f32, f32, f32) {
    let rel = p - centre;
    let up = rel.dot(axis);
    let flat = rel - axis * up;
    let (u, v) = axis.any_orthonormal_pair();
    (flat.length(), up, flat.dot(v).atan2(flat.dot(u)))
}

/// Checks the ring of `stars` of `def` for a body: every star on the circle, `count` steady
/// places a turn apart, each turning once in `turn` seconds.
fn stars_circle(def: &EffectDef, (h, r): (f32, f32), count: usize, turn: f32) {
    let ring = stun_ring(h, r);
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 1);
    let mut last: BTreeMap<u32, f32> = BTreeMap::new();
    let mut turned = Vec::new();
    for step in 0..400 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        let stars = rows(&fx, def, "stars");
        // On the circle, in its tilted plane (a stepped orbit: within 3.4 % of the radius at
        // a turn in 1.25 s and 60 steps a second, more at a faster turn).
        let round = 0.01 + 0.03 / turn;
        let mut places = vec![0.0f32; count];
        let first = on_ring(stars[0].position, ring).2;
        for s in &stars {
            let (from_axis, over, angle) = on_ring(s.position, ring);
            assert!(
                close(from_axis, ring.2, round) && over.abs() < 0.04 * ring.2,
                "a star {from_axis} from the axis and {over} over the plane of a ring of {} (step {step}; {count} stars, a turn in {turn} s)",
                ring.2
            );
            // Evenly spaced: each a whole number of `count`ths of a turn from the first.
            // (A star is born at the end of a frame, so up to a frame's turn off its place.)
            let k = (angle - first) / (TAU / count as f32);
            // (Its stepped orbit runs a little ahead and behind its place, as it is a little
            // inside and outside the circle. Measured: 0.04 of a place at the default, 0.32
            // with eight stars at twice the speed.)
            let slack = 0.02 + count as f32 * DT / turn + 2.0 * round * count as f32 / TAU;
            assert!(
                (k - k.round()).abs() < slack,
                "a star {k} places from the first of {count}"
            );
            places[(k.round() as i32).rem_euclid(count as i32) as usize] += s.color[3];
            // Each turns at the same rate, the same way.
            if let Some(before) = last.get(&s.seed) {
                turned.push((angle - before + TAU * 1.5).rem_euclid(TAU) - TAU * 0.5);
            }
        }
        last = stars
            .iter()
            .map(|s| (s.seed, on_ring(s.position, ring).2))
            .collect();
        // Every place holds a star, or two handing over, whose alphas sum to one: steady.
        // (A hand-over lasts a fifth of a turn; a frame's birth late or early shows in it.)
        for a in &places {
            assert!(
                (a - 1.0).abs() < 0.03 + DT / (0.2 * turn),
                "a place of the ring shows {a} at step {step}: {places:?}"
            );
        }
    }
    let rate = mean(turned.iter().copied()) / DT;
    assert!(
        close(rate.abs(), TAU / turn, 0.02),
        "{rate} rad/s for a turn in {turn} s"
    );
    assert!(turned.iter().all(|a| a.signum() == rate.signum()));
}

// spec: SFX-248
#[test]
fn stunned_circles_its_stars_evenly_over_the_head() {
    let def = preset("stunned");
    rates("stunned", &[("stars", 4.0, 4.0), ("halo", 4.0, 4.0)]);
    lives_and_speeds(
        "stunned",
        &[
            ("stars", (1.5, 1.5), (1.583, 1.584)),
            ("sparkles", (0.224, 0.416), (0.06, 0.18)),
            ("halo", (0.5, 0.5), (0.0, 0.0)),
        ],
    );
    // Five stars, a turn in 1.25 s, over a body of any size; from the first frame on.
    for body in BODIES {
        stars_circle(&fitted(&def, body.0, body.1), body, 5, 1.25);
    }
    // `count`: that many, evenly; `speed`: that many times as fast on the same circle (the
    // pull follows its square), still steady and full from the first frame.
    for count in [3.0, 4.0, 8.0] {
        stars_circle(
            &with(&def, "count", count),
            (HEIGHT, RADIUS),
            count as usize,
            1.25,
        );
    }
    for speed in [0.4, 1.5, 2.0] {
        stars_circle(
            &with(&def, "speed", speed),
            (HEIGHT, RADIUS),
            5,
            1.25 / speed,
        );
        let d = with(&with(&def, "speed", speed), "count", 8.0);
        stars_circle(&fitted(&d, 6.0, 2.0), (6.0, 2.0), 8, 1.25 / speed);
    }
    // A star lives a turn and a fifth and spins three fifths of a turn a turn, so the two
    // stars of a hand-over, a turn apart in age, stand alike (a fifth of a turn is the
    // star's own symmetry).
    let stars = emitter(&def, "stars");
    assert_eq!(stars.lifetime, Prop::Const(1.5));
    assert_eq!(stars.appearance.param("rays"), Some(5.0));
    assert!(close(stars.spin.0 * 1.25, 0.6 * TAU, 1e-5) && stars.spin.0 == stars.spin.1);
    assert_eq!(stars.rotation, (0.0, 0.0));
    let fx = played(&def, 1, &Inputs::default(), 100);
    let all = rows(&fx, &def, "stars");
    for a in &all {
        for b in &all {
            if (a.age - b.age - 1.25).abs() < 1e-3 {
                let apart = (a.rotation - b.rotation).rem_euclid(TAU / 5.0);
                assert!(apart.min(TAU / 5.0 - apart) < 1e-3);
            }
        }
    }
    // The sparkles are shed where the stars are (a child at each tenth of a second of a
    // star's life, two at a time) and are gone within 0.42 s.
    let trigger = emitter(&def, "sparkles").trigger.as_ref().unwrap();
    assert_eq!((trigger.parent.as_str(), trigger.count), ("stars", 2));
    assert_eq!(trigger.event, TriggerEvent::Every { interval: 0.1 });
    let ring = stun_ring(HEIGHT, RADIUS);
    let sparkles = lived(&def, "sparkles", &Inputs::default(), 300);
    assert!(sparkles.births.len() > 400);
    for s in &sparkles.births {
        let (from_axis, over, _) = on_ring(s.position, ring);
        assert!(
            close(from_axis, ring.2, 0.06) && over.abs() < 0.02,
            "{:?}",
            s.position
        );
        assert!(s.lifetime <= 0.4161);
    }
    // The halo lies in the ring's plane and its rim (where the glow look's rim is
    // brightest) is the stars' circle, at any radius.
    for (h, r) in BODIES {
        let d = quick::bake(&fitted(&def, h, r)).def;
        let ring = stun_ring(h, r);
        let halo = emitter(&d, "halo");
        assert_eq!(halo.offset, ring.0);
        let Facing::Axis {
            normal,
            local: true,
        } = halo.appearance.facing
        else {
            panic!("the halo lies in a plane of the effect")
        };
        assert!(normal.distance(ring.1) < 1e-6);
        let rim = rim_radius(halo, halo.size.eval(&ctx(1.0, 0.0, 0.5)));
        assert!(close(rim, ring.2, 0.02), "{rim} for {}", ring.2);
    }
    // The halo is steady from the first frame on, at any speed (which divides the prewarm).
    for speed in [0.4, 1.0, 1.5, 2.0] {
        cross_fades(&with(&def, "speed", speed), "halo", 1.0, 0.6);
    }
    // No light; nothing follows the intensity.
    assert!(def.lights.is_empty());
    for intensity in [0.0, 0.5] {
        let (a, b) = (
            played(&def, 1, &at(intensity), 90),
            played(&def, 1, &at(1.0), 90),
        );
        for e in 0..def.emitters.len() {
            assert_eq!(a.batches()[e].rows(), b.batches()[e].rows());
        }
    }
    // Its controls.
    recolors("stunned", &["stars", "sparkles", "halo"], &[]);
    multiplies_number("stunned", "sparkles", &["sparkles"], 3.0);
    // (Their count is whole: two a tenth of a second at 1, one from 0.5 on, none below.)
    let shed = |density: f32| {
        played(&with(&def, "sparkles", density), 1, &Inputs::default(), 120)
            .live_of(index(&def, "sparkles"))
    };
    assert_eq!(shed(0.4), 0);
    assert!(close(shed(0.5) as f32, 0.5 * shed(1.0) as f32, 0.25) && shed(1.0) > 20);
}

/// The radius of a `glow` quad's rim: where `look::glow_terms`' rim is brightest, in units,
/// for a quad of `size`.
fn rim_radius(e: &EmitterDef, size: f32) -> f32 {
    assert_eq!(e.appearance.look, "glow");
    let spec = look::find("glow").unwrap();
    let v: [f32; 7] = look::values(spec, &e.appearance.params).try_into().unwrap();
    let mut best = (0.0f32, 0.0f32);
    for i in 0..=4000 {
        let d = i as f32 / 4000.0;
        let rim = look::glow_terms(d * d, v).rim;
        if rim > best.1 {
            best = (d, rim);
        }
    }
    assert!(best.1 > 0.0);
    best.0 * 0.5 * size
}

/// Asserts that the quads of `name` (born at a steady rate, each living two births long,
/// fading in for the first half of its life and out for the second) together show a steady
/// alpha of `want`, from the first frame on.
fn cross_fades(def: &EffectDef, name: &str, intensity: f32, want: f32) {
    let running = quick::bake(def).def;
    let e = emitter(&running, name);
    let (Prop::Const(rate), Prop::Const(life)) = (e.rate.clone(), e.lifetime.clone()) else {
        panic!("{name}: a steady rate and lifetime");
    };
    assert_eq!(rate * life, 2.0, "{name}");
    assert_eq!(e.lifetime_jitter, 0.0);
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 1);
    for step in 0..200 {
        fx.update(DT, &at(intensity), Affine3A::IDENTITY);
        let sum: f32 = rows(&fx, def, name).iter().map(|r| r.color[3]).sum();
        // (A quad is born at the end of a frame: up to a frame's fade off, a thirtieth of a
        // second's of a quad's rise.)
        let slack = (0.04f32).max(2.0 * DT / (0.5 * life));
        assert!(
            (sum - want).abs() < slack * want,
            "{name}: {sum} at step {step}"
        );
    }
}

// spec: SFX-248
#[test]
fn buff_aura_is_a_ring_of_light_and_motes_that_rise() {
    let def = preset("buff_aura");
    rates(
        "buff_aura",
        &[
            ("ring", 1.0, 1.0),
            ("ground", 1.0, 1.0),
            ("runners", 30.0, 55.0),
            ("motes", 16.0, 36.0),
            ("shine", 4.0, 4.0),
        ],
    );
    lives_and_speeds(
        "buff_aura",
        &[
            ("ring", (2.0, 2.0), (0.0, 0.0)),
            ("ground", (2.0, 2.0), (0.0, 0.0)),
            ("runners", (1.05, 1.95), (0.0, 0.0)),
            ("motes", (2.55, 3.45), (0.4125, 0.6875)),
            ("shine", (1.28, 1.92), (0.0, 0.0)),
        ],
    );
    assert_eq!(def.lights[0].intensity.eval(&ctx(0.0, 0.0, 0.0)), 20000.0);
    assert_eq!(def.lights[0].intensity.eval(&ctx(1.0, 0.0, 0.0)), 45000.0);
    for (h, r) in BODIES {
        let d = fitted(&def, h, r);
        let b = quick::bake(&d).def;
        // The ring's rim is a circle 1.7 radii out, flat on the ground; the points of the
        // lights circling on it lie on that circle, at rest.
        let ring = emitter(&b, "ring");
        let rim = rim_radius(ring, ring.size.eval(&ctx(1.0, 0.0, 0.5)));
        assert!(close(rim, 1.7 * r, 0.02), "{rim}");
        for name in ["ring", "ground"] {
            assert!(matches!(
                emitter(&b, name).appearance.facing,
                Facing::Axis { normal, local: true } if normal == Vec3::Y
            ));
        }
        let fx = played(&d, 1, &Inputs::default(), 60);
        for row in rows(&fx, &d, "runners") {
            assert!(close(out(row.position), 1.7 * r, 1e-3) && row.velocity == Vec3::ZERO);
            assert!((row.position.y - 0.04).abs() < 1e-5);
        }
        // The motes are born on a band from 0.9 to 1.5 radii out at the feet and rise
        // straight up, 0.92 of the body's height in their three seconds (0.306 heights a
        // second), swaying less than a quarter of a unit.
        born_in_cylinder(
            &d,
            "motes",
            (0.05, 0.05),
            (0.9 * r, 1.5 * r),
            0.012 * h + 0.01,
        );
        let motes = lived(&d, "motes", &Inputs::default(), 600);
        let speed = mean(motes.births.iter().map(|m| m.velocity.y));
        assert!(close(speed, 0.55 * h / 1.8, 0.04), "{speed}");
        // Each ends where its own speed took it in its life, straight over where it was born
        // (0.92 of the height for the middle speed and three seconds).
        let born: BTreeMap<u32, &ParticleRow> = motes.births.iter().map(|m| (m.seed, m)).collect();
        let mut straight = 0;
        for m in &motes.ends {
            let Some(b) = born.get(&m.seed) else { continue };
            let rose = b.velocity.y * (m.age - b.age);
            assert!(
                (m.position.y - b.position.y - rose).abs() < 1e-3 * h
                    && out(m.position - b.position) < 1e-4,
                "a mote born at {:?} ends at {:?} after {} s",
                b.position,
                m.position,
                m.age
            );
            assert!(m.age > 2.5 && m.age < 3.46 && m.velocity.y > 0.0);
            straight += 1;
        }
        assert!(straight > 100, "{straight}");
        assert!(close(0.05 + speed * 3.0, 0.05 + 0.917 * h, 0.04));
        born_in_box(&d, "shine", (0.05 * h, 0.55 * h), 0.8 * r, 1e-4);
    }
    // Three bands of brightness travel around the ring, 0.12 turns a second: the points'
    // brightness around the circle has three crests, and they move on by 0.12 turns in a
    // second.
    let crest = |fx: &EffectInstance| -> (f32, f32) {
        // The third harmonic of the brightness over the angle: its strength over the mean,
        // and its phase.
        let (mut c, mut s, mut sum) = (0.0f32, 0.0f32, 0.0f32);
        for row in rows(fx, &def, "runners") {
            let angle = row.position.z.atan2(row.position.x);
            let bright = row.color[0] * row.color[3];
            c += bright * (3.0 * angle).cos();
            s += bright * (3.0 * angle).sin();
            sum += bright;
        }
        (c.hypot(s) / sum, s.atan2(c))
    };
    let mut fx = played(&def, 1, &Inputs::default(), 60);
    let (strength, phase) = crest(&fx);
    assert!(strength > 0.4, "{strength}");
    for _ in 0..60 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    }
    let moved = ((crest(&fx).1 - phase) / TAU).rem_euclid(1.0);
    // (The third harmonic's phase turns three times as fast as the bands.)
    assert!(
        (moved - 0.36).abs() < 0.05 || (moved - 0.64).abs() < 0.05,
        "{moved}"
    );
    let wave = &emitter(&def, "runners").wave;
    assert_eq!((wave.turns, wave.rate, wave.radial), (3.0, 0.36, 0.0));
    // The ring and the light inside it are steady from the first frame; the ring twice as
    // bright at full intensity as at none.
    cross_fades(&def, "ring", 1.0, 1.0);
    cross_fades(&def, "ring", 0.0, 0.5);
    cross_fades(&def, "ground", 1.0, 0.45);
    // One light 0.4 units over the ground, whatever the body.
    assert_eq!(def.lights.len(), 1);
    for (h, r) in BODIES {
        for (p, i) in light_run(&fitted(&def, h, r), 0, 30) {
            assert!(p.distance(Vec3::new(0.0, 0.4, 0.0)) < 1e-5 && i > 0.0);
        }
    }
    // Additive, unlit.
    assert!(
        def.emitters
            .iter()
            .all(|e| e.appearance.blend == Blend::Add && e.appearance.lit == 0.0)
    );
    // With the radius the size of the ring, of the light inside it and of the glow: at 0.7
    // twice; the motes and the circling points keep theirs.
    let (plain, wide) = (quick::bake(&def).def, baked(&def, "radius", 0.7));
    for e in &def.emitters {
        let size = |d: &EffectDef| emitter(d, &e.name).size.eval(&ctx(1.0, 0.0, 0.5));
        let k = if ["ring", "ground", "shine"].contains(&e.name.as_str()) {
            2.0
        } else {
            1.0
        };
        assert!(close(size(&wide), k * size(&plain), 1e-5), "{}", e.name);
    }
    // Its controls.
    recolors(
        "buff_aura",
        &["ring", "ground", "runners", "motes", "shine"],
        &[0],
    );
    multiplies_number("buff_aura", "amount", &["motes"], 3.0);
    multiplies_brightness("buff_aura", "ring", &["ring", "ground", "runners"], 2.0);
    multiplies_light("buff_aura");
}

// spec: SFX-248
#[test]
fn debuff_aura_closes_rings_on_the_feet_and_winds_motes_down() {
    let def = preset("debuff_aura");
    rates(
        "debuff_aura",
        &[
            ("stain", 1.0, 1.0),
            ("dark_ring", 22.0, 22.0),
            ("motes", 14.0, 30.0),
            ("gloom", 7.0, 7.0),
        ],
    );
    lives_and_speeds(
        "debuff_aura",
        &[
            ("stain", (2.0, 2.0), (0.0, 0.0)),
            ("dark_ring", (1.6, 2.4), (0.0, 0.0)),
            ("closing", (1.6, 1.6), (0.0, 0.0)),
            ("motes", (2.55, 3.45), (0.0, 0.0)),
            ("gloom", (1.44, 2.16), (0.0, 0.0)),
        ],
    );
    // The stain is gone a unit and a half out (a soft glow ends at its quad's edge); a closing
    // ring is brightest shortly before it is gone and twice as bright at full intensity.
    assert!(close(
        0.5 * emitter(&def, "stain").size.eval(&ctx(1.0, 0.0, 0.5)),
        1.49,
        0.01
    ));
    let ring = emitter(&def, "closing");
    let alpha = |intensity: f32, age: f32| ring.color.eval(&ctx(intensity, 0.0, age)).w;
    let brightest = (0..=100)
        .map(|k| k as f32 / 100.0)
        .max_by(|a, b| alpha(1.0, *a).total_cmp(&alpha(1.0, *b)))
        .unwrap();
    assert_eq!(brightest, 0.8);
    for age in [0.2, 0.5, 0.8, 0.9] {
        assert!(close(alpha(1.0, age), 2.0 * alpha(0.0, age), 1e-5));
    }
    // Its own motion, not `buff_aura`'s: rings that close in (a repeating burst, a size that
    // shrinks) where the other's ring stands, motes that sink on a spiral (a vortex) where
    // the other's rise straight, dark alpha-blended parts where the other has a light.
    let buff = preset("buff_aura");
    assert!(def.description.contains("`buff_aura`"));
    assert!(
        buff.emitters
            .iter()
            .all(|e| e.bursts.is_empty() && e.appearance.blend == Blend::Add)
    );
    assert!(def.lights.is_empty() && !buff.lights.is_empty());
    for name in ["stain", "dark_ring", "gloom"] {
        let e = emitter(&def, name);
        assert_eq!(e.appearance.blend, Blend::Alpha, "{name}");
        // Dark: no channel above a tenth.
        for age in [0.2, 0.5, 0.8] {
            let c = e.color.eval(&ctx(1.0, 0.0, age));
            assert!(c.truncate().max_element() < 0.1 && c.w > 0.1, "{name}");
        }
    }
    for name in ["closing", "motes"] {
        assert_eq!(emitter(&def, name).appearance.blend, Blend::Add, "{name}");
    }
    // The rings: one every 0.8 s, each 1.6 s, so two at a time, also on the first frame
    // (one in the first half of its life, one in the second); each closes from 2.4 to 0.55
    // of the ground ring's radius (1.7 body radii).
    let closing = emitter(&def, "closing");
    assert_eq!(closing.bursts.len(), 1);
    assert_eq!(
        (
            closing.bursts[0].time,
            closing.bursts[0].count,
            closing.bursts[0].repeat
        ),
        (0.0, 1, Some(0.8))
    );
    assert_eq!(
        (closing.lifetime.clone(), closing.lifetime_jitter),
        (Prop::Const(1.6), 0.0)
    );
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 1);
    for step in 0..300 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        let rings = rows(&fx, &def, "closing");
        assert!(
            rings.len() == 2 || (rings.len() == 3 && rings[0].age_norm > 0.98),
            "{} rings at step {step}",
            rings.len()
        );
        let (old, new) = (&rings[rings.len() - 2], &rings[rings.len() - 1]);
        assert!(old.age_norm >= 0.49 && new.age_norm <= 0.51, "step {step}");
        assert!(old.size < new.size);
    }
    for (h, r) in BODIES {
        let d = fitted(&def, h, r);
        let b = quick::bake(&d).def;
        let ring = emitter(&b, "closing");
        for (age, share) in [(0.0, 2.4), (0.5, 1.475), (1.0, 0.55)] {
            let rim = rim_radius(ring, ring.size.eval(&ctx(1.0, 0.0, age)));
            assert!(close(rim, share * 1.7 * r, 0.02), "{rim} at {age}");
        }
        // The dark ring's puffs lie on the circle 1.7 radii out, flat, at rest.
        let fx = played(&d, 1, &Inputs::default(), 60);
        for row in rows(&fx, &d, "dark_ring") {
            assert!(close(out(row.position), 1.7 * r, 1e-3) && row.velocity == Vec3::ZERO);
        }
        for name in ["stain", "dark_ring", "closing"] {
            assert!(matches!(
                emitter(&b, name).appearance.facing,
                Facing::Axis { normal, local: true } if normal == Vec3::Y
            ));
        }
        // The motes are born at rest on a band from 1 to 1.6 radii out at 0.95 of the
        // height, sink at 0.278 heights a second and wind around the body one way while
        // they close in on it: the same spiral around any body, measured in its radii.
        born_in_cylinder(
            &d,
            "motes",
            (0.95 * h, 0.95 * h),
            (r, 1.6 * r),
            0.01 + 0.005 * h,
        );
        let mut turns = Vec::new();
        let (mut early, mut late, mut sinking) = (Vec::new(), Vec::new(), Vec::new());
        let motes = follow(
            &d,
            "motes",
            &Inputs::default(),
            600,
            |_| Affine3A::IDENTITY,
            |_, fx| {
                for m in rows(fx, &d, "motes") {
                    if m.age > 1.0 {
                        turns.push(m.position.x * m.velocity.z - m.position.z * m.velocity.x);
                        sinking.push(m.velocity.y);
                    }
                    if m.age_norm < 0.1 {
                        early.push(out(m.position) / r);
                    } else if m.age_norm > 0.9 {
                        late.push(out(m.position) / r);
                    }
                }
            },
        );
        assert!(turns.iter().all(|t| *t > 0.0) || turns.iter().all(|t| *t < 0.0));
        assert!(close(mean(sinking), -0.5 * h / 1.8, 0.02));
        let (early, late) = (mean(early), mean(late));
        assert!(close(early, 1.3, 0.05), "{early}");
        assert!(
            close(late, 0.92, 0.08),
            "{late} radii out at the end, for a radius of {r}"
        );
        // They end near the feet: 0.95 of the height less what they sank in 3 s.
        let low = mean(motes.ends.iter().map(|m| m.position.y));
        assert!(close(low, 0.21 * h, 0.15), "{low}");
        assert!(motes.ends.iter().all(|m| m.position.y > 0.0));
        born_in_box(&d, "gloom", (0.15 * h, 0.95 * h), 1.1 * r, 1e-4);
    }
    // The gloom sinks slowly.
    let fx = played(&def, 1, &Inputs::default(), 300);
    let sinking = mean(
        rows(&fx, &def, "gloom")
            .iter()
            .filter(|g| g.age > 1.0)
            .map(|g| g.velocity.y),
    );
    assert!(sinking < -0.15 && sinking > -0.35, "{sinking}");
    // With the radius the size of the stain, the dark ring's puffs, the closing rings and
    // the gloom: at 0.7 twice; the motes keep theirs. The vortex's swirl and pull are 3.43
    // and 1.71 times the radius.
    let (plain, wide) = (quick::bake(&def).def, baked(&def, "radius", 0.7));
    for (d, r) in [(&plain, RADIUS), (&wide, 0.7)] {
        let swirl = param::get(d, "motes.fields[0].strength").unwrap();
        let pull = param::get(d, "motes.fields[0].pull").unwrap();
        assert!(close(swirl, -1.2 / 0.35 * r, 1e-5) && close(pull, 0.6 / 0.35 * r, 1e-5));
        assert!(close(swirl, -3.43 * r, 1e-3) && close(pull, 1.71 * r, 3e-3));
    }
    // A mote's streak is 1 + 1.2 times its speed times its size long.
    assert_eq!(
        emitter(&def, "motes").appearance.facing,
        Facing::Velocity { stretch: 1.2 }
    );
    for e in &def.emitters {
        let size = |d: &EffectDef| emitter(d, &e.name).size.eval(&ctx(1.0, 0.0, 0.5));
        let k = if e.name == "motes" { 1.0 } else { 2.0 };
        assert!(close(size(&wide), k * size(&plain), 1e-5), "{}", e.name);
    }
    // Its controls: the colour leaves the dark parts dark.
    recolors("debuff_aura", &["closing", "motes"], &[]);
    multiplies_number("debuff_aura", "amount", &["motes"], 3.0);
    multiplies_number("debuff_aura", "gloom", &["gloom"], 3.0);
    multiplies_brightness("debuff_aura", "rings", &["closing"], 2.0);
}

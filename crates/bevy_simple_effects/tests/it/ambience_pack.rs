//! EP11's presets, the ambience pack (spec docs/spec.md SFX-249): what the six files claim
//! (their form and texts, loops and prewarm, pools at every slider's ends, what rides on an
//! entity that moves and what stays in the place, the size, area, interval and depth
//! controls, and each preset's own mechanism), on the core's CPU twin.

use bevy_simple_effects::effects;
use bevy_simple_effects::simple_effects::glam::{Affine3A, Quat, Vec3};
use bevy_simple_effects::simple_effects::{
    Blend, ControlKind, Ctx, EffectDef, EffectInstance, EmitterDef, Facing, Field, Inputs,
    LightSpread, MAX_PARAMS, MapMode, ParticleRow, ParticleSort, Prop, Simulation, Space, Strip,
    TriggerEvent, gpu, io, param, quick,
};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The pack's presets, by file stem, with their prewarm in seconds.
const PACK: [(&str, f32); 6] = [
    ("fireflies", 7.5),
    ("lava_embers", 6.5),
    ("marker_column", 2.75),
    ("steam_vent", 6.2),
    ("torch_candle", 1.6),
    ("underwater_bubbles", 4.0),
];

/// The emitters that live in the effect's space and ride on the entity; every other emitter
/// of the pack is in the world.
const RIDES: [(&str, &[&str]); 6] = [
    ("fireflies", &[]),
    ("lava_embers", &["glow"]),
    ("marker_column", &["tube", "motes"]),
    ("steam_vent", &[]),
    ("torch_candle", &["core", "glow"]),
    ("underwater_bubbles", &[]),
];

/// The emitters in the world, per preset.
const WORLD: [(&str, &[&str]); 6] = [
    ("fireflies", &["flies"]),
    ("lava_embers", &["embers", "ash", "haze"]),
    ("marker_column", &[]),
    ("steam_vent", &["puffs", "hiss", "spray"]),
    ("torch_candle", &["flame", "embers"]),
    ("underwater_bubbles", &["bubbles", "pops", "fizz"]),
];

/// Each preset's controls, in the file's order.
const CONTROLS: [(&str, &[&str]); 6] = [
    (
        "fireflies",
        &["area", "height", "amount", "color", "size", "light"],
    ),
    (
        "lava_embers",
        &["area", "amount", "ash", "height", "color", "light", "haze"],
    ),
    (
        "steam_vent",
        &[
            "interval", "size", "power", "amount", "color", "drift_x", "drift_z",
        ],
    ),
    (
        "marker_column",
        &["height", "width", "color", "amount", "brightness"],
    ),
    ("torch_candle", &["size", "color", "embers", "light"]),
    (
        "underwater_bubbles",
        &["depth", "spread", "amount", "size", "color", "rings"],
    ),
];

const DT: f32 = 1.0 / 60.0;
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

/// The effect with a control at `value`, as an instance runs it.
fn baked(def: &EffectDef, control: &str, value: f32) -> EffectDef {
    quick::bake(&with(def, control, value)).def
}

/// The definition with a colour control at `rgb`, as an instance runs it.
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

/// An emitter's live particles by their seed.
fn by_seed(fx: &EffectInstance, def: &EffectDef, name: &str) -> BTreeMap<u32, ParticleRow> {
    rows(fx, def, name)
        .into_iter()
        .map(|r| (r.seed, r))
        .collect()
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

/// The smallest and largest of `values`.
fn span(values: impl IntoIterator<Item = f32>) -> (f32, f32) {
    values
        .into_iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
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
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 2);
    let mut seen: BTreeMap<u32, ParticleRow> = BTreeMap::new();
    let mut out = Lives {
        births: Vec::new(),
        ends: Vec::new(),
    };
    for step in 0..steps {
        fx.update(DT, inputs, frame(step));
        let now = by_seed(&fx, def, name);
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

fn table<'a>(of: &'a [(&'a str, &'a [&'a str])], stem: &str) -> &'a [&'a str] {
    of.iter().find(|(s, _)| *s == stem).unwrap().1
}

// spec: SFX-249
#[test]
fn the_packs_files_are_saved_files_with_their_texts() {
    for (stem, _) in PACK {
        let text = text(stem);
        let def = preset(stem);
        assert_eq!(def.name, stem);
        // The form `io::to_ron` writes: an editor's save changes nothing.
        assert_eq!(io::to_ron(&def).unwrap(), text, "{stem}");
        param::validate(&def).unwrap_or_else(|e| panic!("{stem}: {e:?}"));
        assert!(def.description.len() > 400, "{stem}");
        assert!(def.provenance.starts_with("original"), "{stem}");
        for word in [
            "+Y",
            "EffectInputs::intensity",
            "looping",
            "twenty",
            "despawn",
        ] {
            assert!(def.description.contains(word), "{stem}: {word}");
        }
        let (rides, world) = (table(&RIDES, stem), table(&WORLD, stem));
        assert_eq!(rides.len() + world.len(), def.emitters.len(), "{stem}");
        for e in &def.emitters {
            assert!(e.description.len() > 40, "{stem}: {}", e.name);
            // Each emitter is where the test's own list has it and says so.
            let (space, says, other) = if rides.contains(&e.name.as_str()) {
                (Space::Local, "space: Local", "space: World")
            } else {
                assert!(world.contains(&e.name.as_str()), "{stem}: {}", e.name);
                (Space::World, "space: World", "space: Local")
            };
            assert_eq!(e.space, space, "{stem}: {}", e.name);
            assert!(e.description.contains(says), "{stem}: {}", e.name);
            assert!(!e.description.contains(other), "{stem}: {}", e.name);
            // The effect's text names what is in the world.
            if space == Space::World {
                assert!(
                    def.description.contains(&format!("`{}`", e.name)),
                    "{stem}: {}",
                    e.name
                );
            }
        }
        let names: Vec<&str> = def.controls.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, table(&CONTROLS, stem), "{stem}");
        for c in &def.controls {
            // The effect's description lists the control; the control's names each target
            // (a key of a curve by its curve's path).
            assert!(
                def.description.contains(&format!("`{}`", c.name)),
                "{stem}: {}",
                c.name
            );
            assert!(c.description.len() > 40, "{stem}: {}", c.name);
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

// spec: SFX-249
#[test]
fn the_files_are_their_controls_defaults() {
    for (stem, _) in PACK {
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
                    // (A `Multiply` or `Divide` target's factor is exactly 1 at the default.)
                    for t in c.targets.iter().filter(|t| t.mode != MapMode::Set) {
                        assert_eq!(
                            t.scale * default + t.offset,
                            1.0,
                            "{stem}: {} on {}",
                            c.name,
                            t.path
                        );
                    }
                    // The slider does move the effect: at either end the running definition
                    // is another one, and back at its default the file's again.
                    for end in [min, max] {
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

/// Asserts that `def` starts full: on its first frame each emitter holds what it holds
/// `later` updates on, summed over five seeds (within a fifth, or twelve particles: the
/// emitters that hold a handful come and go).
fn starts_full(case: &str, def: &EffectDef, intensity: f32, later: usize) {
    let (mut first, mut then) = (
        vec![0usize; def.emitters.len()],
        vec![0usize; def.emitters.len()],
    );
    for seed in 1..=5 {
        let mut fx = played(def, seed, &at(intensity), 1);
        for (sum, n) in first.iter_mut().zip(lives(&fx, def)) {
            *sum += n;
        }
        for _ in 0..later {
            fx.update(DT, &at(intensity), Affine3A::IDENTITY);
        }
        for (sum, n) in then.iter_mut().zip(lives(&fx, def)) {
            *sum += n;
        }
    }
    for ((first, then), e) in first.iter().zip(&then).zip(&def.emitters) {
        let slack = (0.2 * *then as f32).max(12.0);
        assert!(
            (*first as f32 - *then as f32).abs() <= slack,
            "{case} at intensity {intensity}: {} holds {first} on the first frame, {then} after {later} more (five seeds)",
            e.name
        );
    }
}

// spec: SFX-249
#[test]
fn all_six_loop_and_start_full() {
    for (stem, prewarm) in PACK {
        let def = preset(stem);
        assert_eq!((def.duration, def.prewarm), (None, prewarm), "{stem}");
        // (10 s later `steam_vent` stands at the same moment of a burst: two intervals on.)
        for intensity in [0.0, 0.5, 1.0] {
            starts_full(stem, &def, intensity, 600);
        }
        // Without the prewarm the first frame holds next to nothing.
        let mut dry = def.clone();
        dry.prewarm = 0.0;
        let (dry, full) = (
            played(&dry, 1, &Inputs::default(), 1).live(),
            played(&def, 1, &Inputs::default(), 1).live(),
        );
        assert!(
            dry * 4 < full,
            "{stem}: {dry} without the prewarm, {full} with"
        );
    }
    // A control that changes a rate keeps the start full.
    for (stem, control, values) in [
        ("fireflies", "area", [1.0, 8.0]),
        ("fireflies", "amount", [0.4, 3.0]),
        ("lava_embers", "area", [1.0, 10.0]),
        ("marker_column", "height", [1.5, 12.0]),
        ("marker_column", "amount", [0.5, 3.0]),
        ("torch_candle", "embers", [0.5, 4.0]),
    ] {
        let def = preset(stem);
        for value in values {
            starts_full(
                &format!("{stem}, {control} at {value}"),
                &with(&def, control, value),
                1.0,
                600,
            );
        }
    }

    // The vent's prewarm is its interval and 1.2 s: the first frame stands 1.2 s into a burst
    // with what is left of the burst before, as the frame one interval later does, and it is
    // the height of the burst: at least 0.85 of the most puffs the vent ever holds.
    let def = preset("steam_vent");
    let puffs = index(&def, "puffs");
    for interval in [2.0f32, 5.0, 8.0] {
        let at_interval = with(&def, "interval", interval);
        assert_eq!(quick::bake(&at_interval).def.prewarm, interval + 1.2);
        let period = (interval / DT).round() as usize;
        starts_full(
            &format!("steam_vent, interval {interval}"),
            &at_interval,
            1.0,
            period,
        );
        let mut fx = played(&at_interval, 1, &Inputs::default(), 1);
        let first = fx.live_of(puffs);
        let mut most = first;
        for _ in 0..2 * period {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            most = most.max(fx.live_of(puffs));
        }
        assert!(first >= 60, "interval {interval}: {first}");
        assert!(
            first as f32 >= 0.85 * most as f32,
            "interval {interval}: {first} puffs on the first frame, {most} at most"
        );
    }

    // The bubbles' prewarm follows the depth: the column reaches the surface on the first
    // frame (bubbles in its top fifth), and each fifth of it holds what it holds later.
    let def = preset("underwater_bubbles");
    for depth in [0.5f32, 3.0, 8.0] {
        let at_depth = with(&def, "depth", depth);
        assert_eq!(quick::bake(&at_depth).def.prewarm, 0.625 + 1.125 * depth);
        starts_full(
            &format!("underwater_bubbles, depth {depth}"),
            &at_depth,
            1.0,
            600,
        );
        let fifths = |fx: &EffectInstance| {
            let mut n = [0usize; 5];
            for r in rows(fx, &at_depth, "bubbles") {
                n[((r.position.y / depth * 5.0) as usize).min(4)] += 1;
            }
            n
        };
        // (Summed over five seeds: a fifth of a shallow column holds one bubble or none.)
        let (mut first, mut then) = ([0usize; 5], [0usize; 5]);
        for seed in 0..5 {
            let mut fx = played(&at_depth, seed, &Inputs::default(), 1);
            for (sum, n) in first.iter_mut().zip(fifths(&fx)) {
                *sum += n;
            }
            for _ in 0..600 {
                fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            }
            for (sum, n) in then.iter_mut().zip(fifths(&fx)) {
                *sum += n;
            }
        }
        assert!(first[4] > 0, "depth {depth}: {first:?}");
        for (a, b) in first.iter().zip(&then) {
            assert!(
                (*a as f32 - *b as f32).abs() <= (0.35 * *b as f32).max(4.0),
                "depth {depth}: {first:?} on the first frame, {then:?} later"
            );
        }
    }
}

// spec: SFX-249
#[test]
fn the_pools_hold_at_every_sliders_ends_and_through_a_step_of_the_intensity() {
    for (stem, _) in PACK {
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
        // A GPU emitter holds a slot for a particle's whole lifetime, whatever removes it
        // (SFX-147): its capacity holds its largest rate times its longest life.
        let most = quick::bake(&with_sliders(&def, None, |_, max| max)).def;
        for (e, emitter) in most.emitters.iter().enumerate() {
            if gpu::effective(&most, e) {
                let c = ctx(1.0, 0.0, 0.0);
                let slots = emitter.rate.eval(&c)
                    * emitter.lifetime.eval(&c)
                    * (1.0 + emitter.lifetime_jitter);
                assert!(
                    slots + 60.0 <= emitter.capacity as f32,
                    "{stem}/{}: {slots} slots for a capacity of {}",
                    emitter.name,
                    emitter.capacity
                );
            }
        }
    }
}

// spec: SFX-249
#[test]
fn the_embers_and_the_ash_run_on_the_gpu_and_nothing_else() {
    for (stem, _) in PACK {
        let def = preset(stem);
        assert!(!def.description.contains("EffectTargets"), "{stem}");
        for (e, emitter) in def.emitters.iter().enumerate() {
            let at = format!("{stem}/{}", emitter.name);
            let on_gpu =
                stem == "lava_embers" && ["embers", "ash"].contains(&emitter.name.as_str());
            assert_eq!(emitter.simulation == Simulation::Gpu, on_gpu, "{at}");
            assert_eq!(gpu::effective(&def, e), on_gpu, "{at}");
            // Steady (SFX-229): the compute pass replays their prewarm, the CPU does not
            // play it.
            assert!(!on_gpu || gpu::steady(emitter), "{at}");
            assert_eq!(emitter.description.contains("on the GPU"), on_gpu, "{at}");
            assert!(emitter.animate.is_empty(), "{at}");
            assert!(emitter.follow.is_empty(), "{at}");
        }
    }
}

// spec: SFX-249
#[test]
fn the_rings_stay_at_any_level_of_detail_and_the_rates_thin() {
    let lod = |lod: f32| Inputs {
        lod,
        ..Inputs::default()
    };
    for (stem, _) in PACK {
        let def = preset(stem);
        let kept: Vec<&str> = def
            .emitters
            .iter()
            .filter(|e| e.lod_scale.is_some())
            .map(|e| e.name.as_str())
            .collect();
        let want: &[&str] = if stem == "underwater_bubbles" {
            &["pops"]
        } else {
            &[]
        };
        assert_eq!(kept, want, "{stem}");
        // A rate thins with the level of detail (summed over five seeds: some hold few).
        let (mut full, mut half) = (
            vec![0usize; def.emitters.len()],
            vec![0usize; def.emitters.len()],
        );
        for seed in 0..5 {
            for (sum, level) in [(&mut full, 1.0), (&mut half, 0.5)] {
                let fx = played(&def, seed, &lod(level), 420);
                for (n, live) in sum.iter_mut().zip(lives(&fx, &def)) {
                    *n += live;
                }
            }
        }
        for (e, emitter) in def.emitters.iter().enumerate() {
            // (A beam's joints are no particles: their number is the beam's segments.)
            if emitter.trigger.is_none() && emitter.strip == Strip::Particles {
                let (a, b) = (full[e] as f32, half[e] as f32);
                assert!(
                    (b - 0.5 * a).abs() <= (0.2 * a).max(4.0),
                    "{stem}/{}: {a} at full detail, {b} at half",
                    emitter.name
                );
            }
        }
    }
    // `pops` is one ring a bubble: one for each bubble that ends, also where the bubbles
    // are thinned.
    let def = preset("underwater_bubbles");
    let pops = emitter(&def, "pops");
    assert_eq!(pops.lod_scale, Some(Prop::Const(1.0)));
    let trigger = pops.trigger.as_ref().unwrap();
    assert_eq!(
        (trigger.parent.as_str(), trigger.event, trigger.count),
        ("bubbles", TriggerEvent::Death, 1)
    );
    for detail in [1.0, 0.5, 0.2] {
        let bubbles = lived(&def, "bubbles", &lod(detail), 720);
        let rings = lived(&def, "pops", &lod(detail), 720);
        assert!(bubbles.ends.len() > 15, "{detail}: {}", bubbles.ends.len());
        assert_eq!(
            rings.births.len(),
            bubbles.ends.len(),
            "level of detail {detail}"
        );
    }
}

/// An entity's path: it walks for 3 s, then runs, turning all the while; with `jump` it
/// jumps half a unit high at 4 s. The entity's frame after each update.
fn path(steps: usize, jump: bool) -> Vec<Affine3A> {
    let mut at = Vec3::ZERO;
    let mut frames = Vec::with_capacity(steps);
    for step in 0..steps {
        let t = step as f32 * DT;
        let speed = if t < 3.0 { WALK } else { RUN };
        let heading = 0.5 * t;
        at += Vec3::new(heading.cos(), 0.0, -heading.sin()) * speed * DT;
        if jump {
            let up = (t - 4.0).clamp(0.0, 0.6);
            at.y = 5.5 * up * (0.6 - up);
        }
        frames.push(Affine3A::from_rotation_translation(
            Quat::from_rotation_y(heading),
            at,
        ));
    }
    frames
}

// spec: SFX-249
#[test]
fn what_belongs_to_the_entity_rides_on_it() {
    let frames = path(480, true);
    for (stem, rides) in RIDES {
        let def = preset(stem);
        let mut still = EffectInstance::new(Arc::new(def.clone()), 3);
        let mut moving = EffectInstance::new(Arc::new(def.clone()), 3);
        let mut compared = 0;
        for (step, frame) in frames.iter().enumerate() {
            still.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            moving.update(DT, &Inputs::default(), *frame);
            let back = frame.inverse();
            // Each riding particle is, in the entity's frame, where it is on an entity that
            // stands: the same particles at the same places.
            for name in rides {
                let (a, b) = (rows(&still, &def, name), rows(&moving, &def, name));
                assert_eq!(a.len(), b.len(), "{stem}/{name} at step {step}");
                for (a, b) in a.iter().zip(&b) {
                    assert_eq!(a.seed, b.seed, "{stem}/{name}");
                    let on_entity = back.transform_point3(b.position);
                    assert!(
                        on_entity.distance(a.position) < 2e-3,
                        "{stem}/{name} at step {step}: {on_entity:?} on the moving entity, {:?} on the standing one",
                        a.position
                    );
                    compared += 1;
                }
            }
            // (The marker has no light; the fireflies' lights stand on flies, which stay.)
            if def.lights.is_empty() || rides.is_empty() {
                continue;
            }
            // The lights ride too: `lava_embers`' stands over the glow's origin;
            // `torch_candle`'s follows a particle of its glow with a time constant of 0.05 s,
            // so it is at most that long behind (0.3 units at a run).
            let (a, b) = (still.lights(), moving.lights());
            assert_eq!((a.len(), b.len()), (1, 1), "{stem}");
            let smoothing = def.lights[0].smoothing;
            let slack = if stem == "torch_candle" {
                assert_eq!(smoothing, 0.05);
                // (In the jump the entity is a little faster than its run.)
                7.0 * smoothing + 0.03
            } else {
                assert_eq!(smoothing, 0.0);
                2e-3
            };
            let on_entity = back.transform_point3(b[0].position);
            assert!(
                on_entity.distance(a[0].position) <= slack,
                "{stem}: the light at step {step}: {on_entity:?} for {:?}",
                a[0].position
            );
        }
        assert!(compared > 2000 || rides.is_empty(), "{stem}: {compared}");
    }
}

// spec: SFX-249
#[test]
fn once_born_a_world_particle_is_the_places() {
    // After 4 s on the path (a walk, a run, a turn; no jump: the planes are the entity's)
    // the entity either goes on or stops dead, and every world particle born before that
    // moves on bit for bit the same in both, to the end of its life.
    let frames = path(480, false);
    for (stem, world) in WORLD {
        let def = preset(stem);
        let mut going = EffectInstance::new(Arc::new(def.clone()), 4);
        for frame in &frames[..240] {
            going.update(DT, &Inputs::default(), *frame);
        }
        let mut stopped = going.clone();
        let born: Vec<BTreeMap<u32, ParticleRow>> = world
            .iter()
            .map(|name| by_seed(&going, &def, name))
            .collect();
        let mut compared = vec![0usize; world.len()];
        for frame in &frames[240..] {
            going.update(DT, &Inputs::default(), *frame);
            stopped.update(DT, &Inputs::default(), frames[239]);
            for (k, name) in world.iter().enumerate() {
                let there = by_seed(&stopped, &def, name);
                let here = by_seed(&going, &def, name);
                for seed in born[k].keys() {
                    // (Gone in both at the same step.)
                    assert_eq!(
                        here.contains_key(seed),
                        there.contains_key(seed),
                        "{stem}/{name}"
                    );
                    if let (Some(r), Some(twin)) = (here.get(seed), there.get(seed)) {
                        assert_eq!(
                            (r.position, r.velocity, r.age),
                            (twin.position, twin.velocity, twin.age),
                            "{stem}/{name}"
                        );
                        compared[k] += 1;
                    }
                }
            }
        }
        for (name, n) in world.iter().zip(&compared) {
            // (A rare ember, a ring that lives half a second.)
            let least = match *name {
                "embers" if stem == "torch_candle" => 20,
                "pops" => 20,
                _ => 150,
            };
            assert!(*n >= least, "{stem}/{name}: {n}");
        }
    }
}

/// The entity's frame after `step` updates on a straight way along `+X` at `speed`.
fn straight(speed: f32) -> impl Fn(usize) -> Affine3A {
    move |step: usize| Affine3A::from_translation(Vec3::X * speed * DT * (step + 1) as f32)
}

/// How far behind the entity a particle is that left it `age` seconds ago with all of its
/// velocity `v` and has been held back since at `k` a second: `v·(age − (1 − e^(−k·age)) / k)`.
fn held_back(v: f32, k: f32, age: f32) -> f32 {
    v * (age - (1.0 - (-k * age).exp()) / k)
}

/// Runs `def` at rest and on a straight way at `speed`, with the same seed, and hands `each`
/// every particle of `name` alive in both and born after the first half second (what an
/// instance sheds in its first update, and in its prewarm, inherits nothing): the particle
/// at rest, the one on the way, and how far the entity has gone.
fn twins(
    def: &EffectDef,
    name: &str,
    speed: f32,
    steps: usize,
    mut each: impl FnMut(&ParticleRow, &ParticleRow, f32),
) {
    let mut still = EffectInstance::new(Arc::new(def.clone()), 2);
    let mut moving = EffectInstance::new(Arc::new(def.clone()), 2);
    for step in 0..steps {
        still.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        moving.update(DT, &Inputs::default(), straight(speed)(step));
        let gone = speed * DT * (step + 1) as f32;
        let there = by_seed(&moving, def, name);
        for a in rows(&still, def, name) {
            let Some(b) = there.get(&a.seed) else {
                continue;
            };
            if a.age < step as f32 * DT - 0.5 {
                each(&a, b, gone);
            }
        }
    }
}

// spec: SFX-249
#[test]
fn a_carried_torchs_flame_stays_on_the_wick_and_leans_back() {
    let def = preset("torch_candle");
    let flame = emitter(&def, "flame");
    assert_eq!(flame.inherit_velocity, 1.0);
    assert_eq!(flame.fields[1], Field::LinearDrag(1.2));
    // The stated most: a tongue of the longest life, 0.475 s.
    assert!(close(held_back(WALK, 1.2, 0.475), 0.17, 0.02));
    assert!(close(held_back(RUN, 1.2, 0.475), 0.68, 0.02));
    for (speed, lean) in [(WALK, (20.0, 40.0)), (RUN, (55.0, 80.0))] {
        let (mut lag, mut law) = (Vec::new(), Vec::new());
        let (mut back, mut up, mut up_at_rest) = (Vec::new(), Vec::new(), Vec::new());
        let mut compared = 0;
        twins(&def, "flame", speed, 600, |rest, carried, gone| {
            // How far behind the wick it is.
            let behind = gone - carried.position.x;
            let want = held_back(speed, 1.2, rest.age);
            // Each tongue by itself: within the flame's own width (the disc it is born on,
            // the cone it leaves in, the stir).
            assert!(
                (behind - want).abs() < 0.1 + 0.1 * want,
                "a tongue of age {} is {behind} behind at {speed}; the drag holds it back {want}",
                rest.age
            );
            // The youngest are on the wick: the disc they are born on and a frame's way.
            if rest.age < 0.02 {
                let off = (carried.position - Vec3::X * gone).length();
                assert!(
                    off < 0.08,
                    "a newborn tongue {off} from the wick at {speed}"
                );
            }
            if rest.age > 0.2 {
                lag.push(behind);
                law.push(want);
            }
            if rest.age > 0.35 {
                back.push(gone - carried.position.x);
                up.push(carried.position.y);
                up_at_rest.push(rest.position.y);
            }
            compared += 1;
        });
        assert!(compared > 10_000, "{compared}");
        // The law over the older tongues: within a tenth.
        let share = mean(lag) / mean(law);
        assert!((share - 1.0).abs() < 0.1, "at {speed}: {share}");
        // The lean of the flame's upper part, and its height as at rest.
        let (back, up, up_at_rest) = (mean(back), mean(up), mean(up_at_rest));
        let angle = back.atan2(up).to_degrees();
        assert!(
            angle > lean.0 && angle < lean.1,
            "at {speed}: {angle} degrees ({back} behind, {up} up)"
        );
        assert!(close(up, up_at_rest, 0.1), "{up} for {up_at_rest}");
    }

    // An ember takes none of the torch's velocity: it stays where it was shed, behind the
    // torch by the way the torch went in its age (its own drift is the same to every side).
    let embers = emitter(&def, "embers");
    assert_eq!(embers.inherit_velocity, 0.0);
    let more = with(&def, "embers", 4.0);
    for speed in [WALK, RUN] {
        let (mut lag, mut way) = (Vec::new(), Vec::new());
        twins(&more, "embers", speed, 1800, |rest, carried, gone| {
            if rest.age > 0.3 {
                lag.push(gone - carried.position.x);
                way.push(speed * rest.age);
            }
        });
        assert!(lag.len() > 1000, "{}", lag.len());
        let share = mean(lag) / mean(way);
        assert!((share - 1.0).abs() < 0.1, "embers at {speed}: {share}");
    }
}

// spec: SFX-249
#[test]
fn a_moving_vents_steam_trails_by_the_airs_hold() {
    let def = preset("steam_vent");
    let puffs = emitter(&def, "puffs");
    assert_eq!(puffs.inherit_velocity, 1.0);
    assert!(matches!(&puffs.fields[0], Field::Air { rate, .. } if *rate == Prop::Const(1.3)));
    // The stated most, at the end of the longest life (2.912 s), and the thin jet's (0.6 s
    // against a hold of 2 a second).
    assert!(close(held_back(WALK, 1.3, 2.912), 3.2, 0.02));
    assert!(close(held_back(RUN, 1.3, 2.912), 13.0, 0.02));
    assert!(close(held_back(WALK, 2.0, 0.6), 0.4, 0.07));
    assert!(close(held_back(RUN, 2.0, 0.6), 1.5, 0.02));
    // (With no wind: the drift carries the steam on along the world's +X.)
    let calm = with(&def, "drift_x", 0.0);
    for (name, hold, from) in [("puffs", 1.3, 1.0), ("hiss", 2.0, 0.25)] {
        assert_eq!(emitter(&def, name).inherit_velocity, 1.0);
        for speed in [WALK, RUN] {
            let (mut lag, mut law) = (Vec::new(), Vec::new());
            twins(&calm, name, speed, 900, |rest, carried, gone| {
                if rest.age > from {
                    lag.push(gone - carried.position.x);
                    law.push(held_back(speed, hold, rest.age));
                }
            });
            assert!(lag.len() > 2000, "{name}: {}", lag.len());
            let share = mean(lag) / mean(law);
            assert!((share - 1.0).abs() < 0.1, "{name} at {speed}: {share}");
        }
    }
}

// spec: SFX-249
#[test]
fn fireflies_and_bubbles_are_born_where_the_entity_is_and_stay_in_the_place() {
    for (stem, name, reach, speeds) in [
        // (the preset, its emitter, how far from the entity's axis it is born, its first speed)
        ("fireflies", "flies", 3.0, (0.07, 0.33)),
        ("underwater_bubbles", "bubbles", 0.25, (1.1, 1.3)),
    ] {
        let def = preset(stem);
        assert_eq!(emitter(&def, name).inherit_velocity, 0.0);
        for speed in [WALK, RUN] {
            let mut born: BTreeMap<u32, (Vec3, f32)> = BTreeMap::new();
            let mut checked = 0;
            follow(
                &def,
                name,
                &Inputs::default(),
                900,
                straight(speed),
                |step, fx| {
                    let gone = speed * DT * (step + 1) as f32;
                    for r in rows(fx, &def, name) {
                        if step == 0 {
                            // (The prewarm's: born around the start.)
                            born.insert(r.seed, (r.position, f32::NAN));
                        }
                        let fresh = !born.contains_key(&r.seed);
                        let (_, entity_at_birth) =
                            *born.entry(r.seed).or_insert((r.position, gone));
                        if fresh {
                            // Born around where the entity then is (within its shape and a
                            // frame's way), with none of its velocity.
                            let off = r.position - Vec3::X * gone;
                            assert!(
                                off.x.abs() <= reach + 0.15 && off.z.abs() <= reach + 0.05,
                                "{stem}: born {off:?} from the entity at {speed}"
                            );
                            let v = r.velocity.length();
                            assert!(
                                (speeds.0..=speeds.1).contains(&v),
                                "{stem}: born at {v} units a second at {speed}"
                            );
                        } else if entity_at_birth.is_finite() && r.age > 1.0 {
                            // It does not go with the entity: a second and more after its
                            // birth it is still around where the entity was then, while the
                            // entity is `speed × age` further.
                            let from_birth = (r.position.x - entity_at_birth).abs();
                            assert!(
                                from_birth <= reach + 3.1,
                                "{stem}: {from_birth} from where the entity was at its birth"
                            );
                            checked += 1;
                        }
                    }
                },
            );
            assert!(checked > 2000, "{stem} at {speed}: {checked}");
        }
    }
}

// spec: SFX-249
#[test]
fn a_tilted_entity_tilts_what_rides_and_the_world_keeps_its_up() {
    // A torch tilted 30 degrees: its heart leaves along its own +Y, its flame bends toward
    // the world's up: the tip stands 10 to 25 degrees off the plumb line over the wick.
    let def = preset("torch_candle");
    let tilt = Quat::from_rotation_z(30f32.to_radians());
    let frame = Affine3A::from_quat(tilt);
    let axis = tilt * Vec3::Y;
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 3);
    let (mut tip, mut heart) = (Vec::new(), Vec::new());
    for _ in 0..300 {
        fx.update(DT, &Inputs::default(), frame);
        for r in rows(&fx, &def, "flame") {
            if r.age > 0.35 {
                tip.push(r.position);
            }
        }
        for r in rows(&fx, &def, "core") {
            if r.age > 0.1 {
                heart.push(r.velocity.normalize());
            }
        }
    }
    let tip = tip.iter().sum::<Vec3>() / tip.len() as f32;
    let off_plumb = tip.x.hypot(tip.z).atan2(tip.y).to_degrees();
    assert!(
        off_plumb > 10.0 && off_plumb < 25.0,
        "{off_plumb} ({tip:?})"
    );
    let heart = heart.iter().sum::<Vec3>() / heart.len() as f32;
    assert!(
        heart.normalize().dot(axis) > 6f32.to_radians().cos(),
        "{heart:?}"
    );

    // A vent turned a quarter turn (its +Y level, along the world's +X): the puffs leave
    // along it and then rise.
    let def = preset("steam_vent");
    let frame = Affine3A::from_quat(Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2));
    let mut seen = BTreeMap::new();
    let (mut first, mut late) = (Vec::new(), Vec::new());
    follow(
        &def,
        "puffs",
        &Inputs::default(),
        600,
        |_| frame,
        |step, fx| {
            for r in rows(fx, &def, "puffs") {
                if seen.insert(r.seed, ()).is_none() && step > 0 {
                    first.push(r.velocity.normalize());
                }
                if r.age > 1.5 {
                    late.push((r.position, r.velocity));
                }
            }
        },
    );
    assert!(first.len() > 100 && late.len() > 1000);
    for v in &first {
        assert!(v.x > 0.95, "a puff leaves along {v:?}");
    }
    assert!(mean(late.iter().map(|(_, v)| v.y)) > 0.2);
    assert!(mean(late.iter().map(|(p, _)| p.x)) > 1.5);
    assert!(mean(late.iter().map(|(p, _)| p.y)) > 0.3);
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
    let c = def.controls.iter().find(|c| c.name == "color").unwrap();
    let mut aimed: Vec<&str> = c.targets.iter().map(|t| t.path.as_str()).collect();
    aimed.sort();
    let mut want: Vec<String> = takes.iter().map(|e| format!("{e}.quick.color")).collect();
    want.sort();
    assert_eq!(aimed, want, "{stem}");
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
    // A light layer that follows one of those emitters takes the colour too.
    for (k, plain) in def.lights.iter().enumerate() {
        let is = tinted.lights[k].color.eval(&ctx(1.0, 0.0, 0.0));
        if lights.contains(&k) {
            let follows = plain.spread.emitter().unwrap();
            assert!(
                takes.contains(&def.emitters[follows].name.as_str()),
                "{stem}"
            );
            assert!(hue_of(is, rgb), "{stem}: light {k}: {is:?}");
        } else {
            assert_eq!(tinted.lights[k].color, plain.color, "{stem}: light {k}");
        }
    }
    assert_eq!(lights.len(), def.lights.len(), "{stem}");
}

/// Asserts what a control on emitters' numbers does (its targets all `<emitter>.quick.density`):
/// at 0 none of them ever holds a particle, at `value` each rate is `value` times the file's,
/// at intensity 0, 0.5 and 1.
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
        // (Long enough for a burst of the vent to come: none does.)
        let mut fx = EffectInstance::new(Arc::new(none.clone()), 4);
        for _ in 0..420 {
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
            // (A burst's rate at its height: 0.5 s into it.)
            let c = ctx(intensity, 0.5, 0.0);
            let (was, is) = (
                def.emitters[e].rate.eval(&c),
                most.def.emitters[e].rate.eval(&c),
            );
            assert!(
                close(is, value * was, 1e-5),
                "{stem}: {name}: {is} for {was}"
            );
            assert_eq!(most.burst_scale[e], value, "{stem}: {name}");
            assert!(was > 0.0 || intensity == 0.0, "{stem}: {name}");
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
    for intensity in [0.0, 0.5, 1.0] {
        for (k, l) in def.lights.iter().enumerate() {
            let c = ctx(intensity, 0.0, 0.0);
            let was = l.intensity.eval(&c);
            assert!(was > 0.0, "{stem}: light {k}");
            assert_eq!(none.lights[k].intensity.eval(&c), 0.0, "{stem}");
            assert!(
                close(most.lights[k].intensity.eval(&c), 4.0 * was, 1e-5),
                "{stem}"
            );
        }
    }
    // At 0 the running lights are dark.
    let fx = played(&with(&def, "light", 0.0), 3, &Inputs::default(), 120);
    assert!(fx.lights().iter().all(|l| l.intensity == 0.0), "{stem}");
}

/// A stated range: its smallest and largest value.
type Range = (f32, f32);

/// The lifetimes and the speeds at birth the texts state: (emitter, its shortest and longest
/// life in seconds, its slowest and fastest start in units a second). Every birth lies within
/// them and the births reach within a tenth of the range of both ends. The lifetimes are
/// read off the preset as it runs; the speeds off a copy without fields (a field moves a
/// newborn within the frame it is born in) and without planes that end a child's parent.
fn lives_and_speeds(stem: &str, want: &[(&str, Range, Range)]) {
    let def = preset(stem);
    // (Every emitter but a beam, which has no particles.)
    for e in &def.emitters {
        assert_eq!(
            want.iter().any(|(n, _, _)| *n == e.name),
            e.strip == Strip::Particles,
            "{stem}/{}",
            e.name
        );
    }
    let mut bare = def.clone();
    bare.controls.clear();
    for e in &mut bare.emitters {
        e.fields.retain(|f| matches!(f, Field::Plane { .. }));
    }
    for (name, life, speed) in want {
        let births = lived(&def, name, &Inputs::default(), 1500).births;
        let starts = lived(&bare, name, &Inputs::default(), 1500).births;
        assert!(births.len() >= 10 && starts.len() >= 10, "{stem}/{name}");
        for (what, (lo, hi), got, n) in [
            (
                "lives",
                *life,
                span(births.iter().map(|b| b.lifetime)),
                births.len(),
            ),
            (
                "starts at",
                *speed,
                span(starts.iter().map(|b| b.velocity.length())),
                starts.len(),
            ),
        ] {
            let slack = 1e-3 * hi.max(1.0);
            assert!(
                got.0 >= lo - slack && got.1 <= hi + slack,
                "{stem}/{name} {what} {got:?}, stated {lo}..{hi}"
            );
            // (A dozen embers need not reach the ends of their range.)
            let reach = if n > 60 { 0.1 } else { 0.4 } * (hi - lo) + slack;
            assert!(
                got.0 <= lo + reach && got.1 >= hi - reach,
                "{stem}/{name} {what} {got:?}, stated {lo}..{hi}"
            );
        }
    }
}

/// The rates the texts state: (emitter, a second at intensity 0, at intensity 1). Every
/// emitter with a steady rate is in the list.
fn rates(stem: &str, want: &[(&str, f32, f32)]) {
    let def = preset(stem);
    for (name, low, high) in want {
        let e = emitter(&def, name);
        assert_eq!(e.rate.eval(&ctx(0.0, 0.0, 0.0)), *low, "{stem}/{name}");
        assert_eq!(e.rate.eval(&ctx(1.0, 0.0, 0.0)), *high, "{stem}/{name}");
        assert!(
            close(e.rate.eval(&ctx(0.5, 0.0, 0.0)), 0.5 * (low + high), 1e-5),
            "{stem}/{name}"
        );
        // The description states them.
        for n in [low, high] {
            assert!(
                e.description.contains(&format!("{n}")),
                "{stem}/{name}: {n} is not in its description"
            );
        }
    }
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

/// Asserts that each stated number is in the emitter's description as written.
fn states(stem: &str, want: &[(&str, Range, Range)]) {
    let def = preset(stem);
    for (name, life, speed) in want {
        let text = &emitter(&def, name).description;
        for n in [life.0, life.1, speed.0, speed.1] {
            assert!(
                n == 0.0 || text.contains(&format!("{n}")),
                "{stem}/{name}: {n} is not in its description"
            );
        }
    }
}

// spec: SFX-249
#[test]
fn the_texts_numbers_are_the_files() {
    for (stem, rate, ranges) in [
        (
            "torch_candle",
            &[
                ("flame", 70.0, 70.0),
                ("core", 26.0, 26.0),
                ("glow", 10.0, 10.0),
                ("embers", 0.3, 0.9),
            ][..],
            &[
                ("flame", (0.285, 0.475), (0.3375, 0.5625)),
                ("core", (0.176, 0.264), (0.24, 0.36)),
                ("glow", (0.45, 0.75), (0.0, 0.0)),
                ("embers", (0.66, 1.54), (0.54, 1.26)),
            ][..],
        ),
        (
            "fireflies",
            &[("flies", 1.1, 3.3)][..],
            &[("flies", (4.5, 7.5), (0.08, 0.32))][..],
        ),
        (
            "steam_vent",
            &[("hiss", 18.0, 40.0)][..],
            &[
                ("puffs", (2.288, 2.912), (2.1, 3.9)),
                ("hiss", (0.4, 0.6), (1.54, 2.86)),
                ("spray", (0.385, 0.715), (2.21, 4.59)),
            ][..],
        ),
        (
            "lava_embers",
            &[
                ("glow", 8.0, 8.0),
                ("embers", 18.0, 50.0),
                ("ash", 15.0, 40.0),
                ("haze", 3.0, 6.0),
            ][..],
            &[
                ("glow", (1.92, 2.88), (0.0, 0.0)),
                ("embers", (2.08, 4.32), (0.35, 1.05)),
                ("ash", (3.5, 6.5), (0.15, 0.45)),
                ("haze", (1.28, 1.92), (0.32, 0.48)),
            ][..],
        ),
        (
            "marker_column",
            &[("motes", 8.0, 8.0)][..],
            &[("motes", (2.16, 2.64), (0.3, 0.3))][..],
        ),
        (
            "underwater_bubbles",
            &[("bubbles", 5.0, 14.0), ("fizz", 8.0, 22.0)][..],
            &[
                ("bubbles", (5.3, 5.3), (1.2, 1.2)),
                ("pops", (0.36, 0.54), (0.0, 0.0)),
                ("fizz", (0.98, 1.82), (0.3, 0.7)),
            ][..],
        ),
    ] {
        rates(stem, rate);
        lives_and_speeds(stem, ranges);
        states(stem, ranges);
    }
    // The torch's flame is lower at intensity 0: its tongues live 0.1875 to 0.3125 s.
    let def = preset("torch_candle");
    let births = lived(&def, "flame", &at(0.0), 600).births;
    let (lo, hi) = span(births.iter().map(|b| b.lifetime));
    assert!((0.1875 - 1e-4..0.2).contains(&lo), "{lo}");
    assert!(hi > 0.3 && hi <= 0.3125 + 1e-4, "{hi}");
    for n in ["0.1875", "0.3125"] {
        assert!(emitter(&def, "flame").description.contains(n));
    }
}

// spec: SFX-249
#[test]
fn the_colour_number_and_light_controls_do_what_they_say() {
    recolors("torch_candle", &["flame", "core", "embers", "glow"], &[0]);
    recolors("fireflies", &["flies"], &[0]);
    recolors("steam_vent", &["puffs", "hiss"], &[]);
    recolors("lava_embers", &["embers", "glow"], &[0]);
    recolors("underwater_bubbles", &["bubbles", "pops", "fizz"], &[]);
    recolors("marker_column", &["tube", "motes"], &[]);

    multiplies_number("torch_candle", "embers", &["embers"], 4.0);
    multiplies_number("fireflies", "amount", &["flies"], 3.0);
    multiplies_number("steam_vent", "amount", &["puffs", "hiss", "spray"], 2.5);
    multiplies_number("lava_embers", "amount", &["embers"], 2.0);
    multiplies_number("lava_embers", "ash", &["ash"], 2.0);
    multiplies_number("underwater_bubbles", "amount", &["bubbles", "fizz"], 3.0);
    multiplies_number("marker_column", "amount", &["motes"], 3.0);

    multiplies_light("torch_candle");
    multiplies_light("fireflies");
    multiplies_light("lava_embers");
    for stem in ["steam_vent", "underwater_bubbles", "marker_column"] {
        assert!(preset(stem).lights.is_empty(), "{stem}");
    }

    // A brightness control: its emitter draws black with its alpha at 0 and that many times
    // as bright at its largest (the rings on the water, the marker's tube along its band).
    for (stem, control, name, largest) in [
        ("underwater_bubbles", "rings", "pops", 2.0),
        ("marker_column", "brightness", "tube", 3.0),
    ] {
        let def = preset(stem);
        let c = def.controls.iter().find(|c| c.name == control).unwrap();
        assert_eq!(c.targets.len(), 1, "{stem}");
        assert_eq!(c.targets[0].path, format!("{name}.quick.brightness"));
        assert!(matches!(c.kind, ControlKind::Slider { min: 0.0, max, .. } if max == largest));
        let (none, most) = (baked(&def, control, 0.0), baked(&def, control, largest));
        for along in [0.0, 0.3, 0.6, 0.9] {
            let c = Ctx {
                strip: along,
                ..ctx(1.0, 0.0, along)
            };
            let was = emitter(&def, name).color.eval(&c);
            assert!(was.w > 0.0 && was.truncate().max_element() > 0.0, "{stem}");
            let dark = emitter(&none, name).color.eval(&c);
            assert_eq!((dark.truncate(), dark.w), (Vec3::ZERO, was.w), "{stem}");
            let bright = emitter(&most, name).color.eval(&c);
            assert!(
                bright.truncate().distance(was.truncate() * largest) < 1e-5 && bright.w == was.w,
                "{stem}"
            );
        }
    }
}

/// A velocity-stretched quad's drawn length: its size times 1 + its stretch times its speed.
fn drawn_length(e: &EmitterDef, r: &ParticleRow) -> f32 {
    let Facing::Velocity { stretch } = e.appearance.facing else {
        panic!("{} is not stretched along its velocity", e.name)
    };
    r.size * (1.0 + stretch * r.velocity.length())
}

/// Asserts that `scaled` is `plain` times `s`: run side by side with the same seed, every
/// particle of every emitter is where the particle of the same seed is in `plain`, times `s`
/// (within `share` of it and `slack` units), with `s` times its size, and a
/// velocity-stretched quad's drawn length is times `s`.
fn is_scaled(
    case: &str,
    plain: &EffectDef,
    scaled: &EffectDef,
    s: f32,
    intensity: f32,
    share: f32,
) {
    let (plain_run, scaled_run) = (quick::bake(plain).def, quick::bake(scaled).def);
    let mut a = EffectInstance::new(Arc::new(plain.clone()), 9);
    let mut b = EffectInstance::new(Arc::new(scaled.clone()), 9);
    let mut compared = vec![0usize; plain.emitters.len()];
    for step in 0..420 {
        a.update(DT, &at(intensity), Affine3A::IDENTITY);
        b.update(DT, &at(intensity), Affine3A::IDENTITY);
        for (e, emitter) in plain.emitters.iter().enumerate() {
            let (x, y) = (a.batches()[e].rows(), b.batches()[e].rows());
            assert_eq!(x.len(), y.len(), "{case}: {} at step {step}", emitter.name);
            for (p, q) in x.iter().zip(&y) {
                assert_eq!(p.seed, q.seed, "{case}: {}", emitter.name);
                let want = p.position * s;
                assert!(
                    q.position.distance(want) <= share * want.length() + 0.002 * s.max(0.25),
                    "{case}: {} at step {step}: {:?} for {want:?}",
                    emitter.name,
                    q.position
                );
                assert!(
                    close(q.size, p.size * s, 1e-4),
                    "{case}: {}: size {} for {}",
                    emitter.name,
                    q.size,
                    p.size * s
                );
                if matches!(emitter.appearance.facing, Facing::Velocity { .. }) {
                    let (was, is) = (
                        drawn_length(&plain_run.emitters[e], p),
                        drawn_length(&scaled_run.emitters[e], q),
                    );
                    assert!(
                        close(is, was * s, 2e-2),
                        "{case}: {}: drawn {is} long for {was} at size 1",
                        emitter.name
                    );
                }
                compared[e] += 1;
            }
        }
    }
    for (emitter, n) in plain.emitters.iter().zip(&compared) {
        assert!(*n > 20, "{case}: {}: {n}", emitter.name);
    }
}

// spec: SFX-249
#[test]
fn torch_candle_is_a_flame_of_any_size_with_a_light_that_flickers() {
    let def = preset("torch_candle");
    // The flame's height over the wick: its highest tongue, at intensity 1 and 0.
    let top = |intensity: f32| {
        let mut top = 0.0f32;
        let mut fx = played(&def, 2, &at(intensity), 1);
        for _ in 0..600 {
            fx.update(DT, &at(intensity), Affine3A::IDENTITY);
            for r in rows(&fx, &def, "flame") {
                top = top.max(r.position.y);
            }
        }
        top
    };
    let (full, low) = (top(1.0), top(0.0));
    assert!(full > 0.27 && full < 0.38, "{full}");
    assert!(low > 0.55 * full && low < 0.8 * full, "{low} for {full}");

    // One light, on a particle of the glow: near the glow's origin, flickering, never dark.
    assert_eq!(def.lights.len(), 1);
    let glow = index(&def, "glow");
    assert_eq!(
        def.lights[0].spread,
        LightSpread::Particles { emitter: glow }
    );
    assert_eq!(def.lights[0].count, 1);
    assert_eq!(def.emitters[glow].offset, Vec3::new(0.0, 0.16, 0.0));
    for (intensity, most) in [(0.0, 15000.0), (1.0, 30000.0)] {
        let mut fx = played(&def, 6, &at(intensity), 1);
        let mut seen = Vec::new();
        for _ in 0..180 {
            fx.update(DT, &at(intensity), Affine3A::IDENTITY);
            let l = fx.lights()[0];
            assert!(
                l.position.distance(Vec3::new(0.0, 0.16, 0.0)) < 0.05,
                "{:?}",
                l.position
            );
            seen.push(l.intensity);
        }
        let (lo, hi) = span(seen.iter().copied());
        let middle = mean(seen.iter().copied());
        assert!(
            hi <= most && hi > 0.8 * most,
            "{hi} at intensity {intensity}"
        );
        assert!(lo > 0.45 * hi, "{lo}..{hi}");
        assert!(hi - lo > 0.25 * middle, "{lo}..{hi} around {middle}");
    }
    // Each seed its own flicker; one seed, one flicker (two torches that start together
    // with the same seed flicker in step).
    let flicker = |seed: u64| -> Vec<f32> {
        let mut fx = played(&def, seed, &Inputs::default(), 1);
        (0..120)
            .map(|_| {
                fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
                fx.lights()[0].intensity
            })
            .collect()
    };
    assert_eq!(flicker(6), flicker(6));
    let apart = flicker(6)
        .iter()
        .zip(flicker(7))
        .filter(|(a, b)| (**a - *b).abs() > 1000.0)
        .count();
    assert!(apart > 60, "{apart}");
    // On the first frame the light is lit.
    assert!(played(&def, 6, &Inputs::default(), 1).lights()[0].intensity > 15000.0);

    // The `size` control scales the whole effect, and the light with it.
    for s in [0.2, 2.5] {
        let sized = with(&def, "size", s);
        for intensity in [0.0, 1.0] {
            is_scaled(
                &format!("torch_candle at size {s}"),
                &def,
                &sized,
                s,
                intensity,
                1e-3,
            );
        }
        let mut a = EffectInstance::new(Arc::new(def.clone()), 9);
        let mut b = EffectInstance::new(Arc::new(sized.clone()), 9);
        for _ in 0..240 {
            a.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            b.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            let (plain, big) = (a.lights()[0], b.lights()[0]);
            assert!(big.position.distance(plain.position * s) < 1e-3 * s.max(1.0));
            assert!(close(big.intensity, plain.intensity * s * s, 1e-4));
            assert!(close(big.radius, plain.radius * s, 1e-5));
            assert_eq!((plain.range, big.range), (8.0, 3.0 + 5.0 * s));
            assert_eq!(big.color, plain.color);
        }
    }
    // What it leaves alone: every lifetime, rate, drag and pool.
    let sized = baked(&def, "size", 2.5);
    for (e, plain) in def.emitters.iter().enumerate() {
        let now = &sized.emitters[e];
        assert_eq!(
            (&now.rate, &now.lifetime, now.lifetime_jitter, now.capacity),
            (
                &plain.rate,
                &plain.lifetime,
                plain.lifetime_jitter,
                plain.capacity
            ),
            "{}",
            plain.name
        );
    }
    assert_eq!(sized.emitters[0].fields[1], Field::LinearDrag(1.2));
    assert_eq!(sized.lights[0].smoothing, 0.05);

    // Additive, unlit.
    for e in &def.emitters {
        assert_eq!((e.appearance.blend, e.appearance.lit), (Blend::Add, 0.0));
    }
}

// spec: SFX-249
#[test]
fn fireflies_wander_over_their_patch_and_flash_in_their_own_rhythm() {
    let def = preset("fireflies");
    let flies = emitter(&def, "flies");

    // Born in the box `area` wide to each side and half a unit over and under `height`.
    for (area, height) in [(3.0, 1.2), (1.0, 0.7), (8.0, 5.0)] {
        let fitted = with(&with(&def, "area", area), "height", height);
        let births = lived(&fitted, "flies", &Inputs::default(), 900).births;
        assert!(births.len() > 4, "{area}: {}", births.len());
        // (A newborn has flown a frame at most.)
        let slack = 0.02;
        for b in &births {
            assert!(
                b.position.x.abs() <= area + slack
                    && b.position.z.abs() <= area + slack
                    && (b.position.y - height).abs() <= 0.5 + slack,
                "area {area}, height {height}: born at {:?}",
                b.position
            );
        }
        if births.len() > 40 {
            let (x0, x1) = span(births.iter().map(|b| b.position.x));
            let (y0, y1) = span(births.iter().map(|b| b.position.y));
            assert!(x0 < -0.8 * area && x1 > 0.8 * area, "{x0}..{x1}");
            assert!(y0 < height - 0.35 && y1 > height + 0.35, "{y0}..{y1}");
        }
        // As full a patch at any area: the rate is times the area's square over 9.
        let run = quick::bake(&fitted).def;
        for intensity in [0.0, 1.0] {
            let c = ctx(intensity, 0.0, 0.0);
            assert!(close(
                run.emitters[0].rate.eval(&c),
                flies.rate.eval(&c) * (area / 3.0) * (area / 3.0),
                1e-5
            ));
        }
        // Two lights at any area.
        assert_eq!(played(&fitted, 1, &Inputs::default(), 2).lights().len(), 2);
    }

    // They wander: never under the plane 0.12 units over the origin, never further than 3
    // units from where they were born, and they do move (the farthest more than half a unit).
    let mut born: BTreeMap<u32, Vec3> = BTreeMap::new();
    let mut farthest = 0.0f32;
    follow(
        &def,
        "flies",
        &Inputs::default(),
        1800,
        |_| Affine3A::IDENTITY,
        |step, fx| {
            for r in rows(fx, &def, "flies") {
                assert!(r.position.y >= 0.12 - 1e-4, "{:?}", r.position);
                if step > 0 {
                    let from = *born.entry(r.seed).or_insert(r.position);
                    farthest = farthest.max(r.position.distance(from));
                } else {
                    born.insert(r.seed, Vec3::splat(f32::NAN));
                }
            }
        },
    );
    assert!(farthest > 0.5 && farthest < 3.0, "{farthest}");
    assert!(
        matches!(flies.fields[2], Field::Plane { point, normal, kill: false, .. }
            if point == Vec3::new(0.0, 0.12, 0.0) && normal == Vec3::Y)
    );

    // A fly's alpha over its life: nothing at its ends, four flashes at 1, 0.03 between.
    let alpha = |age: f32| flies.color.eval(&ctx(1.0, 0.0, age)).w;
    assert_eq!((alpha(0.0), alpha(1.0)), (0.0, 0.0));
    let (mut flashes, mut lit, mut gaps, mut dark) = (0, 0, Vec::new(), 0);
    let mut on = false;
    for k in 0..=2000 {
        let a = alpha(k as f32 / 2000.0);
        assert!((0.0..=1.0).contains(&a));
        if a > 0.5 {
            if !on {
                flashes += 1;
                if flashes > 1 {
                    gaps.push(dark);
                }
            }
            lit += 1;
            dark = 0;
        } else {
            dark += 1;
            // Between the flashes (not at the life's two ends) it glows at 0.03.
            if a < 0.031 && (0.03..=0.97).contains(&(k as f32 / 2000.0)) {
                assert!((a - 0.03).abs() < 1e-4, "{a}");
            }
        }
        on = a > 0.5;
    }
    assert_eq!(flashes, 4);
    // Each flash swells in 0.025 of the life, is held for 0.04 and dies away in 0.06 (0.15,
    // 0.24 and 0.36 s of a life of 6 s), around these moments of the life.
    for at in [0.10, 0.34, 0.55, 0.82] {
        for (age, want) in [
            (at - 0.035, 0.03),
            (at - 0.01, 1.0),
            (at + 0.03, 1.0),
            (at + 0.09, 0.03),
        ] {
            assert!((alpha(age) - want).abs() < 1e-3, "{age}: {}", alpha(age));
        }
    }
    assert_eq!(flies.lifetime, Prop::Const(6.0));
    // Each flash is brighter than a half for 0.084 of the life; the gaps between two are
    // 0.12 of it and more.
    assert!(close(lit as f32 / 2000.0, 4.0 * 0.084, 0.03), "{lit}");
    assert_eq!(gaps.len(), 3);
    assert!(gaps.iter().all(|g| *g as f32 / 2000.0 >= 0.12), "{gaps:?}");
    assert_eq!(flies.lifetime_jitter, 0.25);

    // Each in its own rhythm: at most moments some are lit and some are dark, and two flies
    // do not flash together all the time.
    let mut fx = played(&def, 5, &Inputs::default(), 1);
    let (mut mixed, mut frames) = (0, 0);
    let mut together: BTreeMap<(u32, u32), (u32, u32)> = BTreeMap::new();
    for _ in 0..900 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        let flies = rows(&fx, &def, "flies");
        let lit: Vec<bool> = flies.iter().map(|r| r.color[3] > 0.5).collect();
        frames += 1;
        if lit.iter().any(|l| *l) && lit.iter().any(|l| !*l) {
            mixed += 1;
        }
        for (i, a) in flies.iter().enumerate() {
            for (j, b) in flies.iter().enumerate().skip(i + 1) {
                let both = together.entry((a.seed, b.seed)).or_insert((0, 0));
                if lit[i] || lit[j] {
                    both.1 += 1;
                    if lit[i] && lit[j] {
                        both.0 += 1;
                    }
                }
            }
        }
    }
    assert!(mixed * 10 > frames * 9, "{mixed} of {frames}");
    for ((a, b), (both, either)) in &together {
        assert!(
            *either < 60 || *both * 10 < *either * 9,
            "flies {a} and {b} flash together {both} of {either} frames"
        );
    }

    // Two lights, each on a live fly with 8000 lumens times that fly's alpha.
    assert_eq!(def.lights.len(), 1);
    assert_eq!(def.lights[0].count, 2);
    assert!(matches!(
        def.lights[0].spread,
        LightSpread::PerParticle {
            emitter: 0,
            every: 1,
            ..
        }
    ));
    let (mut bright, mut faint) = (0, 0);
    for _ in 0..600 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        let flies = rows(&fx, &def, "flies");
        assert_eq!(fx.lights().len(), 2);
        for l in fx.lights() {
            let fly = flies
                .iter()
                .find(|r| r.position.distance(l.position) < 1e-4)
                .unwrap_or_else(|| panic!("a light at {:?} is on no fly", l.position));
            assert!(
                (l.intensity - 8000.0 * fly.color[3]).abs() < 1.0,
                "{} lumens on a fly of alpha {}",
                l.intensity,
                fly.color[3]
            );
            assert_eq!(l.range, 3.5);
            if l.intensity > 7900.0 {
                bright += 1;
            }
            if (l.intensity - 240.0).abs() < 1.0 {
                faint += 1;
            }
        }
    }
    assert!(
        bright > 100 && faint > 300,
        "{bright} bright, {faint} faint"
    );
    // The lights sit on the pool's first two flies, the oldest, and a fly is dark at the end
    // of its life. The more flies are born, the nearer their end the two oldest are: over a
    // large patch the lights stay dark nearly all the time (the texts say so: they are for
    // small patches).
    let large = with(&def, "area", 8.0);
    let mut fx = EffectInstance::new(Arc::new(large), 1);
    let (mut lit, mut samples) = (0, 0);
    for _ in 0..1200 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        assert_eq!(fx.lights().len(), 2);
        for l in fx.lights() {
            samples += 1;
            if l.intensity > 4000.0 {
                lit += 1;
            }
        }
    }
    assert!(
        lit * 20 < samples,
        "{lit} of {samples}: the lights of a large patch above half"
    );

    // The size control multiplies the points' size; additive, unlit.
    assert_eq!(flies.size, Prop::Const(0.22));
    for size in [0.4, 3.0] {
        assert_eq!(
            baked(&def, "size", size).emitters[0].size,
            Prop::Const(0.22 * size)
        );
    }
    assert_eq!(
        (flies.appearance.blend, flies.appearance.lit),
        (Blend::Add, 0.0)
    );
}

// spec: SFX-249
#[test]
fn steam_vent_bursts_every_interval_and_hisses_between() {
    let def = preset("steam_vent");
    let puffs = index(&def, "puffs");

    // At intensity 0 only the hiss; the puffs a burst emits are times the intensity.
    let quiet = played(&def, 2, &at(0.0), 600);
    assert_eq!(quiet.live_of(puffs), 0);
    assert_eq!(quiet.live_of(index(&def, "spray")), 0);
    assert!(quiet.live_of(index(&def, "hiss")) > 4);
    let burst = |d: &EffectDef, intensity: f32, steps: usize| {
        lived(d, "puffs", &at(intensity), steps).births.len() as f32
    };
    // (Two bursts in 10 s at the default interval.)
    let (full, half) = (burst(&def, 1.0, 600), burst(&def, 0.5, 600));
    assert!(full > 150.0 && full < 190.0, "{full}");
    assert!(close(half, 0.5 * full, 0.1), "{half} for {full}");

    // A burst comes every `interval`: every puff is born within 1.6 s after a whole number
    // of intervals of the effect's age (which counts the prewarm, the interval and 1.2 s),
    // and a burst emits as many at any interval.
    for interval in [2.0f32, 5.0, 8.0] {
        let d = with(&def, "interval", interval);
        let period = (interval / DT).round() as usize;
        let mut fx = EffectInstance::new(Arc::new(d.clone()), 2);
        let mut seen: BTreeMap<u32, ()> = BTreeMap::new();
        let mut born = 0;
        for step in 0..1 + 3 * period {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            // The effect's age after this update, and the time since the burst's start.
            let age = interval + 1.2 + (step + 1) as f32 * DT;
            let since = age.rem_euclid(interval);
            for r in rows(&fx, &d, "puffs") {
                if seen.insert(r.seed, ()).is_none() && step > 0 {
                    born += 1;
                    assert!(
                        since < 1.6 + 2.0 * DT || since > interval - DT,
                        "interval {interval}: a puff born {since} s after a burst's start"
                    );
                }
            }
        }
        // Three bursts' worth (the first frame stands 1.2 s into one).
        assert!(
            close(born as f32, 1.5 * full, 0.08),
            "interval {interval}: {born} for {full} in two bursts"
        );
    }

    // The rates over a burst, as the texts state them: (seconds into it, a second).
    for (name, keys) in [
        (
            "puffs",
            [
                (0.0, 0.0),
                (0.08, 80.0),
                (1.0, 60.0),
                (1.6, 0.0),
                (3.0, 0.0),
            ],
        ),
        (
            "spray",
            [
                (0.0, 0.0),
                (0.05, 90.0),
                (0.5, 40.0),
                (0.9, 0.0),
                (3.0, 0.0),
            ],
        ),
    ] {
        for (t, rate) in keys {
            for burst in [0.0, 5.0, 10.0] {
                let got = emitter(&def, name).rate.eval(&ctx(1.0, burst + t, 0.0));
                assert!((got - rate).abs() < 1e-3, "{name} at {t}: {got}");
                let half = emitter(&def, name).rate.eval(&ctx(0.5, burst + t, 0.0));
                assert!((half - 0.5 * rate).abs() < 1e-3, "{name} at {t}: {half}");
            }
        }
    }
    let puff = emitter(&def, "puffs");
    assert_eq!(puff.size.eval(&ctx(1.0, 0.0, 0.0)), 0.2);
    assert_eq!(puff.size.eval(&ctx(1.0, 0.0, 1.0)), 1.5);

    // On the first frame the column stands 2.3 to 3.4 units tall; it comes loose and
    // drifts up to between 4 and 6.
    let mut fx = played(&def, 2, &Inputs::default(), 1);
    let top = span(rows(&fx, &def, "puffs").iter().map(|r| r.position.y)).1;
    assert!(top > 2.3 && top < 3.4, "{top}");
    let mut highest = 0.0f32;
    for _ in 0..600 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        for r in rows(&fx, &def, "puffs") {
            highest = highest.max(r.position.y);
        }
    }
    assert!(highest > 4.0 && highest < 6.0, "{highest}");

    // `power`: every particle leaves that many times as fast (at 0.5 and 2), as large.
    for power in [0.5, 2.0] {
        let strong = baked(&def, "power", power);
        for (e, plain) in def.emitters.iter().enumerate() {
            let c = ctx(1.0, 0.0, 0.0);
            assert_eq!(
                strong.emitters[e].speed.eval(&c),
                power * plain.speed.eval(&c),
                "{}",
                plain.name
            );
            assert_eq!(strong.emitters[e].size, plain.size);
            assert_eq!(strong.emitters[e].fields, plain.fields);
        }
    }

    // `size` scales the whole effect (with no wind: the drift is in units a second).
    let calm = with(&with(&def, "drift_x", 0.0), "drift_z", 0.0);
    for s in [0.4, 3.0] {
        is_scaled(
            &format!("steam_vent at size {s}"),
            &calm,
            &with(&calm, "size", s),
            s,
            1.0,
            1e-2,
        );
    }
    let sized = baked(&def, "size", 3.0);
    for (e, plain) in def.emitters.iter().enumerate() {
        let now = &sized.emitters[e];
        assert_eq!(
            (&now.rate, &now.lifetime, now.capacity),
            (&plain.rate, &plain.lifetime, plain.capacity)
        );
    }
    assert_eq!(sized.prewarm, def.prewarm);

    // The drift controls set the wind of the puffs' and the hiss's air: at 2 (or -2) along
    // +X (or +Z) the older puffs have drifted more than a unit and a half further that way.
    for (control, axis, speed) in [
        ("drift_x", Vec3::X, 2.0),
        ("drift_z", Vec3::Z, 2.0),
        ("drift_x", Vec3::NEG_X, -2.0),
        ("drift_z", Vec3::NEG_Z, -2.0),
    ] {
        let windy = with(&calm, control, speed);
        let run = quick::bake(&windy).def;
        for name in ["puffs", "hiss"] {
            let Field::Air { wind, .. } = &emitter(&run, name).fields[0] else {
                panic!("{name}: field 0 is the air")
            };
            assert_eq!(wind.dot(axis), 2.0, "{name}");
            assert_eq!(wind.y, 0.4, "{name}");
        }
        let along = |d: &EffectDef| {
            let mut all = Vec::new();
            let mut fx = played(d, 2, &Inputs::default(), 1);
            for _ in 0..600 {
                fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
                for r in rows(&fx, d, "puffs") {
                    if r.age > 2.0 {
                        all.push(r.position.dot(axis));
                    }
                }
            }
            mean(all)
        };
        let (still, blown) = (along(&calm), along(&windy));
        assert!(blown - still > 1.5, "{control}: {blown} for {still}");
    }

    // No light; the steam is alpha blended, lit and sorted, the spray additive.
    assert!(def.lights.is_empty());
    for name in ["puffs", "hiss"] {
        let a = &emitter(&def, name).appearance;
        assert_eq!((a.blend, a.sort), (Blend::Alpha, ParticleSort::BackToFront));
        assert!(a.lit > 0.5 && a.soft > 0.0, "{name}");
    }
    assert_eq!(emitter(&def, "spray").appearance.blend, Blend::Add);
}

// spec: SFX-249
#[test]
fn lava_embers_rise_and_cool_over_a_patch_of_any_area() {
    let def = preset("lava_embers");
    for area in [3.0f32, 1.0, 10.0] {
        let d = with(&def, "area", area);
        let run = quick::bake(&d).def;
        // Where each emitter's particles are born: the embers and the ash on the square
        // `area` wide to each side, the glow and the haze within 0.8 of it; at the ground.
        for (name, share, up) in [
            ("embers", 1.0, 0.05),
            ("ash", 1.0, 0.05),
            ("glow", 0.8, 0.04),
            ("haze", 0.8, 0.3),
        ] {
            // (Long enough for the smallest patch's few haze particles.)
            let steps = if area < 2.0 { 3600 } else { 420 };
            let births = lived(&d, name, &Inputs::default(), steps).births;
            assert!(births.len() > 20, "{name} at {area}: {}", births.len());
            let half = share * area;
            for b in &births {
                assert!(
                    b.position.x.abs() <= half + 0.03
                        && b.position.z.abs() <= half + 0.03
                        && (b.position.y - up).abs() <= 0.06,
                    "{name} at {area}: born at {:?}",
                    b.position
                );
            }
            let (x0, x1) = span(births.iter().map(|b| b.position.x));
            let (z0, z1) = span(births.iter().map(|b| b.position.z));
            assert!(x0 < -0.7 * half && x1 > 0.7 * half, "{name}: {x0}..{x1}");
            assert!(z0 < -0.7 * half && z1 > 0.7 * half, "{name}: {z0}..{z1}");
        }
        // As full a patch at any area: the rates are times its square over 9; the glow's
        // number stays and its discs are times the area over 3.
        let k = area / 3.0;
        for intensity in [0.0, 1.0] {
            let c = ctx(intensity, 0.0, 0.3);
            for name in ["embers", "ash", "haze"] {
                assert!(
                    close(
                        emitter(&run, name).rate.eval(&c),
                        emitter(&def, name).rate.eval(&c) * k * k,
                        1e-5
                    ),
                    "{name}"
                );
                assert_eq!(emitter(&run, name).size, emitter(&def, name).size, "{name}");
            }
            assert_eq!(emitter(&run, "glow").rate, emitter(&def, "glow").rate);
            assert!(close(
                emitter(&run, "glow").size.eval(&c),
                emitter(&def, "glow").size.eval(&c) * k,
                1e-5
            ));
            // One light, steady: over the glow's origin a quarter of the area up.
            let mut fx = played(&d, 3, &at(intensity), 1);
            for _ in 0..120 {
                fx.update(DT, &at(intensity), Affine3A::IDENTITY);
                assert_eq!(fx.lights().len(), 1);
                let l = fx.lights()[0];
                assert!(l.position.distance(Vec3::new(0.0, 0.04 + 0.25 * area, 0.0)) < 1e-5);
                let lumens = 50000.0 * k * k * (1.0 + intensity);
                assert!(
                    close(l.intensity, lumens, 1e-4),
                    "{} for {lumens}",
                    l.intensity
                );
                assert_eq!(l.range, 4.0 + 2.0 * area);
            }
        }
    }

    // Nothing under the ground; the embers climb 4 to 7 units; an ember dims and reddens.
    let mut fx = played(&def, 2, &Inputs::default(), 1);
    let mut top = 0.0f32;
    for _ in 0..900 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        for name in ["embers", "ash"] {
            for r in rows(&fx, &def, name) {
                assert!(r.position.y >= -1e-4, "{name}: {:?}", r.position);
                if name == "embers" {
                    top = top.max(r.position.y);
                }
            }
        }
    }
    assert!(top > 4.0 && top < 7.0, "{top}");
    // They wander out of the patch (3 units to each side): the embers less than 3 units,
    // the ash less than 6.
    let mut out = [0.0f32; 2];
    for _ in 0..600 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        for (k, name) in ["embers", "ash"].iter().enumerate() {
            for r in rows(&fx, &def, name) {
                out[k] = out[k].max(r.position.x.abs().max(r.position.z.abs()) - 3.0);
            }
        }
    }
    assert!(out[0] > 0.5 && out[0] < 3.0, "{out:?}");
    assert!(out[1] > out[0] && out[1] < 6.0, "{out:?}");
    for (name, lift) in [("embers", 0.8), ("ash", 0.45)] {
        assert!(
            matches!(&emitter(&def, name).fields[0], Field::Air { wind, .. } if wind.y == lift),
            "{name}"
        );
    }
    for name in ["embers", "ash"] {
        assert!(
            matches!(emitter(&def, name).fields[2], Field::Plane { point, normal, kill: true, .. }
                if point == Vec3::ZERO && normal == Vec3::Y),
            "{name}"
        );
    }
    let embers = emitter(&def, "embers");
    let ages = [0.0, 0.2, 0.4, 0.6, 0.8, 0.99];
    let colors = ages.map(|a| embers.color.eval(&ctx(1.0, 0.0, a)));
    assert!(colors.windows(2).all(|w| w[1].x < w[0].x), "{colors:?}");
    assert!(
        colors.windows(2).all(|w| w[1].y / w[1].x < w[0].y / w[0].x),
        "{colors:?}"
    );
    assert!(colors[0].y / colors[0].x > 0.6 && colors[5].y / colors[5].x < 0.1);

    // The glow lies flat on the ground and stays there.
    let glow = emitter(&def, "glow");
    assert_eq!(
        glow.appearance.facing,
        Facing::Axis {
            normal: Vec3::Y,
            local: true
        }
    );
    assert!(
        rows(&fx, &def, "glow")
            .iter()
            .all(|r| (r.position.y - 0.04).abs() < 1e-6)
    );

    // `height`: that many times the speed at birth and the air's lift (at 0.4, 2 and 2.5),
    // the same lives; at 2 the embers are on average about twice as high.
    for height in [0.4, 2.0, 2.5] {
        let high = baked(&def, "height", height);
        for name in ["embers", "ash"] {
            let (was, is) = (emitter(&def, name), emitter(&high, name));
            let c = ctx(1.0, 0.0, 0.0);
            assert_eq!(is.speed.eval(&c), height * was.speed.eval(&c), "{name}");
            let (Field::Air { wind: a, .. }, Field::Air { wind: b, .. }) =
                (&was.fields[0], &is.fields[0])
            else {
                panic!("{name}: field 0 is the air")
            };
            assert_eq!((b.x, b.y, b.z), (a.x, height * a.y, a.z), "{name}");
            assert_eq!(is.lifetime, was.lifetime, "{name}");
        }
    }
    let level = |d: &EffectDef| {
        let fx = played(d, 2, &Inputs::default(), 300);
        mean(rows(&fx, d, "embers").iter().map(|r| r.position.y))
    };
    let (plain, high) = (level(&def), level(&with(&def, "height", 2.0)));
    assert!(
        high > 1.6 * plain && high < 2.3 * plain,
        "{high} for {plain}"
    );

    // The haze is the last emitter and bends the picture lightly (SFX-245); the ash alone
    // is alpha blended and lit.
    let haze = def.emitters.last().unwrap();
    assert_eq!(
        (haze.name.as_str(), haze.appearance.look.as_str()),
        ("haze", "distortion")
    );
    assert_eq!(haze.appearance.param("strength"), Some(0.035));
    assert_eq!(
        baked(&def, "haze", 2.0)
            .emitters
            .last()
            .unwrap()
            .appearance
            .param("strength"),
        Some(0.07)
    );
    for e in &def.emitters {
        let ash = e.name == "ash";
        assert_eq!(e.appearance.blend == Blend::Alpha, ash, "{}", e.name);
        assert_eq!(e.appearance.lit > 0.0, ash, "{}", e.name);
    }
}

// spec: SFX-249
#[test]
fn underwater_bubbles_rise_at_their_own_speeds_and_end_at_the_surface() {
    let def = preset("underwater_bubbles");

    // Born on a disc of the `spread` control's radius at the source.
    for spread in [0.0f32, 0.25, 1.5] {
        let d = with(&def, "spread", spread);
        for name in ["bubbles", "fizz"] {
            let births = lived(&d, name, &Inputs::default(), 600).births;
            assert!(births.len() > 60, "{name}");
            let out = span(births.iter().map(|b| b.position.x.hypot(b.position.z))).1;
            // (A newborn has risen a frame at most, a little aside.)
            assert!(out <= spread + 0.02, "{name} at {spread}: {out}");
            assert!(out >= 0.85 * spread, "{name} at {spread}: {out}");
            assert!(births.iter().all(|b| b.position.y < 0.08), "{name}");
        }
    }

    for depth in [0.5f32, 3.0, 8.0] {
        let d = with(&def, "depth", depth);
        let run = quick::bake(&d).def;
        assert!(close(
            emitter(&run, "bubbles").lifetime.eval(&ctx(1.0, 0.0, 0.0)),
            0.8 + 1.5 * depth,
            1e-6
        ));
        for name in ["bubbles", "fizz"] {
            assert!(
                matches!(emitter(&run, name).fields[3], Field::Plane { point, normal, kill: true, .. }
                    if point == Vec3::new(0.0, depth, 0.0) && normal == Vec3::NEG_Y),
                "{name}"
            );
        }
        // Every bubble ends at the surface, none of old age, and leaves one ring there,
        // which lies flat and does not move; no fizz is ever over the surface.
        let mut rings: BTreeMap<u32, Vec3> = BTreeMap::new();
        let mut last: BTreeMap<u32, ParticleRow> = BTreeMap::new();
        let (mut ended, mut widest) = (0, 0.0f32);
        let mut rises = Vec::new();
        let mut halfway: BTreeMap<u32, (f32, f32)> = BTreeMap::new();
        follow(
            &d,
            "bubbles",
            &Inputs::default(),
            1500,
            |_| Affine3A::IDENTITY,
            |_, fx| {
                let now = by_seed(fx, &d, "bubbles");
                for (seed, r) in &last {
                    if now.contains_key(seed) {
                        continue;
                    }
                    // Its last place before it was gone: within a frame's rise of the surface,
                    // and younger than its lifetime.
                    ended += 1;
                    assert!(
                        r.position.y > depth - 2.6 * DT && r.position.y <= depth,
                        "depth {depth}: a bubble ends at {:?}",
                        r.position
                    );
                    assert!(r.age < r.lifetime - 0.2, "{} of {}", r.age, r.lifetime);
                    widest = widest.max(r.position.x.hypot(r.position.z));
                    // Its mean rise over the second half of its way up, and its size.
                    if let Some((y, age)) = halfway.remove(seed) {
                        rises.push(((r.position.y - y) / (r.age - age), r.size));
                    }
                }
                for (seed, r) in &now {
                    if r.position.y < 0.5 * depth {
                        halfway.insert(*seed, (r.position.y, r.age));
                    }
                }
                last = now;
                for r in rows(fx, &d, "pops") {
                    let at = *rings.entry(r.seed).or_insert(r.position);
                    assert_eq!(at, r.position, "a ring moves");
                    assert!(
                        r.position.y > depth - 2.6 * DT && r.position.y <= depth + 2.6 * DT,
                        "depth {depth}: a ring at {:?}",
                        r.position
                    );
                }
                for r in rows(fx, &d, "fizz") {
                    assert!(r.position.y <= depth + 1e-4, "{:?}", r.position);
                }
            },
        );
        assert!(ended > 150, "depth {depth}: {ended}");
        // (The rings of the bubbles that ended in the run's last half second are still
        // there; those of the prewarm's bubbles were born before the first frame.)
        assert!(
            (rings.len() as i32 - ended).abs() <= 12,
            "depth {depth}: {} rings for {ended} bubbles",
            rings.len()
        );
        if depth == 3.0 {
            assert!(widest > 0.4 && widest < 1.0, "{widest}");
        }
        if depth == 8.0 {
            assert!(widest > 0.8 && widest < 1.8, "{widest}");
        }
        if depth >= 3.0 {
            // Each at its own speed, the faster the larger.
            assert!(rises.len() > 100, "{}", rises.len());
            let (slowest, fastest) = span(rises.iter().map(|(v, _)| *v));
            assert!(slowest > 0.5 && fastest < 2.0, "{slowest}..{fastest}");
            assert!(fastest > 1.33 * slowest, "{slowest}..{fastest}");
            rises.sort_by(|a, b| a.0.total_cmp(&b.0));
            let quarter = rises.len() / 4;
            let slow = mean(rises[..quarter].iter().map(|(_, s)| *s));
            let fast = mean(rises[rises.len() - quarter..].iter().map(|(_, s)| *s));
            assert!(fast > 1.3 * slow, "{fast} for {slow}");
            let (small, large) = span(rises.iter().map(|(_, s)| *s));
            assert!(
                small >= 0.055 - 1e-4 && large <= 0.13 + 1e-4,
                "{small}..{large}"
            );
        }
    }

    // A ring spreads from 0.06 to 0.4 units.
    let ring = emitter(&def, "pops");
    assert_eq!(ring.size.eval(&ctx(1.0, 0.0, 0.0)), 0.06);
    assert_eq!(ring.size.eval(&ctx(1.0, 0.0, 1.0)), 0.4);
    // The rings lie in the surface's plane; the size control multiplies every size.
    assert_eq!(
        emitter(&def, "pops").appearance.facing,
        Facing::Axis {
            normal: Vec3::Y,
            local: true
        }
    );
    for size in [0.4, 3.0] {
        let big = baked(&def, "size", size);
        for (e, plain) in def.emitters.iter().enumerate() {
            for age in [0.0, 0.3, 1.0] {
                let c = Ctx {
                    particle_speed: 0.4,
                    ..ctx(1.0, 0.0, age)
                };
                assert!(
                    close(
                        big.emitters[e].size.eval(&c),
                        size * plain.size.eval(&c),
                        1e-5
                    ),
                    "{}",
                    plain.name
                );
            }
            assert_eq!(big.emitters[e].speed, plain.speed, "{}", plain.name);
            assert_eq!(
                (plain.appearance.blend, plain.appearance.lit),
                (Blend::Add, 0.0)
            );
        }
    }
    assert!(def.lights.is_empty());
    // Each bubble has its own buoyancy against the same drag: 0.84 to 1.56 units a second.
    let bubbles = emitter(&def, "bubbles");
    assert_eq!(bubbles.response_jitter, 0.3);
    assert_eq!(bubbles.fields[0], Field::Gravity(Vec3::new(0.0, 2.4, 0.0)));
    assert_eq!(bubbles.fields[1], Field::LinearDrag(2.0));
    assert!(close(2.4 * 0.7 / 2.0, 0.84, 1e-5) && close(2.4 * 1.3 / 2.0, 1.56, 1e-5));
}

// spec: SFX-249
#[test]
fn marker_column_is_a_quiet_tube_with_motes_rising_evenly() {
    let def = preset("marker_column");
    for (height, width) in [(3.0f32, 0.25f32), (1.5, 0.1), (12.0, 1.0)] {
        let d = with(&with(&def, "height", height), "width", width);
        let mut fx = played(&d, 2, &Inputs::default(), 1);

        // The tube: a beam's 13 joints on the effect's Y axis from the foot to the top,
        // evenly spaced, as wide as the control says, brightest at the foot and gone at the
        // top; the same joints on every frame.
        let tube = rows(&fx, &d, "tube");
        assert_eq!(tube.len(), 13);
        let mut joints: Vec<&ParticleRow> = tube.iter().collect();
        joints.sort_by(|a, b| a.position.y.total_cmp(&b.position.y));
        for (k, j) in joints.iter().enumerate() {
            let want = Vec3::new(0.0, height * k as f32 / 12.0, 0.0);
            assert!(
                j.position.distance(want) < 1e-5,
                "{:?} for {want:?}",
                j.position
            );
            assert_eq!(j.size, width);
        }
        let alphas: Vec<f32> = joints.iter().map(|j| j.color[3]).collect();
        assert!(
            (alphas[0] - 0.5).abs() < 1e-6 && alphas[12] == 0.0,
            "{alphas:?}"
        );
        assert!(alphas.windows(2).all(|w| w[1] < w[0]), "{alphas:?}");
        // (Slightly brighter at the foot: the lowest sixth holds a third of the fall.)
        assert!((alphas[2] - 0.34).abs() < 0.01, "{alphas:?}");
        let first = fx.batches()[index(&d, "tube")].data.clone();

        // The motes: born inside the tube, 0.3 of its width to each side of the axis, from
        // 0.05 units up to 0.8 under the top; each rises straight up at 0.3 units a second
        // all its life and none passes the top.
        let mut born: BTreeMap<u32, ()> = by_seed(&fx, &d, "motes")
            .into_keys()
            .map(|seed| (seed, ()))
            .collect();
        let (mut births, mut top) = (Vec::new(), 0.0f32);
        for _ in 0..600 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            assert!(
                fx.batches()[index(&d, "tube")]
                    .data
                    .iter()
                    .zip(&first)
                    .all(|(a, b)| a.to_bits() == b.to_bits()),
                "the tube changes"
            );
            for r in rows(&fx, &d, "motes") {
                assert!(
                    r.velocity.distance(Vec3::new(0.0, 0.3, 0.0)) < 1e-6,
                    "{:?}",
                    r.velocity
                );
                top = top.max(r.position.y);
                if born.insert(r.seed, ()).is_none() {
                    births.push(r.position);
                }
            }
        }
        assert!(births.len() > 30, "{}", births.len());
        // (A newborn has risen a frame at most: 0.005 units.)
        for b in &births {
            assert!(
                b.x.abs() <= 0.3 * width + 1e-5
                    && b.z.abs() <= 0.3 * width + 1e-5
                    && b.y >= 0.05 - 1e-5
                    && b.y <= height - 0.8 + 0.006,
                "height {height}, width {width}: born at {b:?}"
            );
        }
        let (x0, x1) = span(births.iter().map(|b| b.x));
        let (y0, y1) = span(births.iter().map(|b| b.y));
        assert!(x0 < -0.2 * width && x1 > 0.2 * width, "{x0}..{x1}");
        assert!(
            y0 < 0.05 + 0.15 * height && y1 > 0.75 * height - 0.8,
            "{y0}..{y1}"
        );
        assert!(top > height - 0.4 && top < height, "{top} for {height}");
        // As full a tube at any height: the rate is times the height over 3.
        let run = quick::bake(&d).def;
        assert!(close(
            emitter(&run, "motes").rate.eval(&ctx(1.0, 0.0, 0.0)),
            8.0 * height / 3.0,
            1e-5
        ));
        assert_eq!(emitter(&run, "motes").size, Prop::Const(0.035));
        assert_eq!(emitter(&run, "motes").speed, Prop::Const(0.3));
    }

    // Quiet: no bursts, nothing that reads the effect's age or the intensity, no glow wave,
    // no field, no flat quad on the ground, no light; additive, unlit. (`marker_ping`, the
    // pulsing one, has repeating bursts and three flat rings.)
    for e in &def.emitters {
        assert!(e.bursts.is_empty() && e.fields.is_empty(), "{}", e.name);
        assert!(e.wave.is_off() && e.trigger.is_none(), "{}", e.name);
        assert!(matches!(e.rate, Prop::Const(_)), "{}", e.name);
        assert!(
            !matches!(e.appearance.facing, Facing::Axis { .. }),
            "{}",
            e.name
        );
        assert_eq!((e.appearance.blend, e.appearance.lit), (Blend::Add, 0.0));
    }
    assert!(def.lights.is_empty());
    let running = |intensity: f32| {
        let fx = played(&def, 3, &at(intensity), 200);
        fx.batches()
            .iter()
            .map(|b| b.data.iter().map(|x| x.to_bits()).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    };
    assert_eq!(running(0.0), running(1.0));
    let ping = preset("marker_ping");
    assert_eq!(
        ping.emitters
            .iter()
            .filter(|e| matches!(e.appearance.facing, Facing::Axis { .. }))
            .count(),
        3
    );
    assert!(
        ping.emitters
            .iter()
            .any(|e| e.bursts.iter().any(|b| b.repeat.is_some()))
    );
    let tube = emitter(&def, "tube");
    assert_eq!(
        tube.strip,
        Strip::Beam {
            to: Vec3::new(0.0, 3.0, 0.0),
            segments: 12
        }
    );
    assert!(matches!(tube.appearance.facing, Facing::Ribbon { .. }));
}

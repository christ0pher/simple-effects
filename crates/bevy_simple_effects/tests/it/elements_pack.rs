//! EP19's presets, the elements pack (spec docs/spec.md SFX-262): what the nine files claim
//! (their form and texts, one-shots and loops, pools at every slider's ends, the controls, and
//! each element's own shape), on the core's CPU twin.

use bevy_simple_effects::effects;
use bevy_simple_effects::simple_effects::glam::{Affine3A, Vec3, Vec4};
use bevy_simple_effects::simple_effects::{
    ControlKind, ControlValues, Ctx, EffectDef, EffectInstance, Facing, Inputs, LightSpread,
    MAX_PARAMS, MapMode, MeshOrient, MeshShape, ParticleRow, Prop, Simulation, Space, Strip, gpu,
    io, param, quick,
};
use std::collections::HashSet;
use std::sync::Arc;

/// The pack's presets, by file stem.
const PACK: [&str; 9] = [
    "emp_dome",
    "fire_impact",
    "fire_line",
    "frost_impact",
    "ice_shatter",
    "shock_impact",
    "steam_screen",
    "toxic_cloud",
    "void_singularity",
];

const DT: f32 = 1.0 / 60.0;

/// An instance of `def` playing the authored values exactly (SFX-275): the pack's rules
/// describe each preset's centre; its variance is SFX-278's.
fn exact(def: Arc<EffectDef>, seed: u64) -> EffectInstance {
    EffectInstance::with_controls(def, seed, ControlValues::new().exact())
}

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
    let mut fx = exact(Arc::new(def.clone()), seed);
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

/// The one-shots: (preset, duration, finished after more than, and within, seconds).
const ONE_SHOTS: [(&str, f32, f32, f32); 7] = [
    ("emp_dome", 0.72, 0.9, 1.25),
    ("fire_impact", 0.46, 1.2, 1.5),
    ("frost_impact", 0.1, 1.2, 1.5),
    ("ice_shatter", 0.1, 2.2, 2.75),
    ("shock_impact", 0.36, 0.45, 0.65),
    ("steam_screen", 3.05, 5.5, 6.7),
    ("void_singularity", 2.25, 2.6, 2.95),
];

/// The loops and their prewarms.
const LOOPS: [(&str, f32); 2] = [("fire_line", 2.0), ("toxic_cloud", 4.5)];

fn duration(stem: &str) -> Option<f32> {
    ONE_SHOTS
        .iter()
        .find(|(s, ..)| *s == stem)
        .map(|&(_, d, ..)| d)
}

const UP: Facing = Facing::Axis {
    normal: Vec3::Y,
    local: true,
};

// spec: SFX-262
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
        // The element's tint: a colour control named `color`, first, and no other colour.
        assert_eq!(def.controls[0].name, "color", "{stem}");
        for (k, c) in def.controls.iter().enumerate() {
            assert_eq!(
                matches!(c.kind, ControlKind::Color { .. }),
                k == 0,
                "{stem}: {}",
                c.name
            );
        }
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
const SLIDERS: [(&str, &str, f32, f32, f32); 20] = [
    ("emp_dome", "radius", 1.0, 10.0, 4.0),
    ("emp_dome", "light", 0.0, 4.0, 1.0),
    ("fire_impact", "amount", 0.0, 3.0, 1.0),
    ("fire_impact", "light", 0.0, 4.0, 1.0),
    ("fire_line", "length", 1.0, 12.0, 4.0),
    ("fire_line", "light", 0.0, 4.0, 1.0),
    ("fire_line", "haze", 0.0, 2.0, 1.0),
    ("frost_impact", "amount", 0.0, 3.0, 1.0),
    ("frost_impact", "light", 0.0, 4.0, 1.0),
    ("ice_shatter", "height", 0.5, 6.0, 1.8),
    ("ice_shatter", "radius", 0.1, 2.0, 0.35),
    ("ice_shatter", "amount", 0.0, 3.0, 1.0),
    ("ice_shatter", "light", 0.0, 4.0, 1.0),
    ("shock_impact", "amount", 0.0, 3.0, 1.0),
    ("shock_impact", "light", 0.0, 4.0, 1.0),
    ("steam_screen", "radius", 0.5, 8.0, 2.5),
    ("steam_screen", "amount", 0.0, 3.0, 1.0),
    ("toxic_cloud", "radius", 0.5, 8.0, 2.5),
    ("toxic_cloud", "light", 0.0, 4.0, 1.0),
    ("void_singularity", "radius", 1.0, 8.0, 3.0),
];

// spec: SFX-262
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
        .chain([
            (
                "void_singularity",
                "light".to_string(),
                Some((0.0, 4.0, 1.0)),
            ),
            (
                "void_singularity",
                "distortion".to_string(),
                Some((0.0, 2.0, 1.0)),
            ),
        ])
        .chain(PACK.iter().map(|&s| (s, "color".to_string(), None)))
        .collect();
    found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    want.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    assert_eq!(found, want);
}

// spec: SFX-262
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
    let mut fx = exact(Arc::new(def.clone()), seed);
    for step in 1..=900 {
        fx.update(DT, &at(intensity), Affine3A::IDENTITY);
        if fx.is_finished() {
            return step as f32 * DT;
        }
    }
    panic!("{} never finished", def.name)
}

// spec: SFX-262
#[test]
fn seven_one_shots_and_two_loops() {
    for (stem, duration, not_before, within) in ONE_SHOTS {
        let def = preset(stem);
        assert_eq!((def.duration, def.prewarm), (Some(duration), 0.0), "{stem}");
        for emitter in &def.emitters {
            // Bursts within the duration, none repeating; a rate (over the effect's age) that
            // is over by then; a beam's joints drawn while the effect plays.
            for b in &emitter.bursts {
                assert!(b.time < duration && b.repeat.is_none(), "{stem}");
            }
            for intensity in [0.0, 0.5, 1.0] {
                for t in [duration, duration + 0.5, duration + 3.0] {
                    let rate = emitter.rate.eval(&ctx(intensity, t, 0.0, 0.0));
                    assert_eq!(rate, 0.0, "{stem}/{} at {t} s", emitter.name);
                }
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
    for (stem, prewarm) in LOOPS {
        let def = preset(stem);
        assert_eq!((def.duration, def.prewarm), (None, prewarm), "{stem}");
        let fx = played(&def, 4, &Inputs::default(), 600);
        assert!(!fx.is_finished() && fx.live() > 0, "{stem}");
        // They start full: on the first frame each emitter holds what it holds 10 s later
        // (summed over five seeds: within a fifth, or ten particles), at intensity 0.5 and 1;
        // a child (the toxic bubbles' droplets, a few at a time) is left out.
        for intensity in [0.5, 1.0] {
            let (mut first, mut later) = (
                vec![0usize; def.emitters.len()],
                vec![0usize; def.emitters.len()],
            );
            for seed in 1..=5 {
                let mut fx = exact(Arc::new(def.clone()), seed);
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
                if emitter.trigger.is_some() {
                    continue;
                }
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

// spec: SFX-262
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
        // Long enough for the steam's fill and the loops' steady state.
        let steps = if stem == "steam_screen" { 270 } else { 210 };
        for (case, d) in cases {
            for intensity in [0.0, 1.0] {
                for seed in [5, 6] {
                    let mut fx = exact(Arc::new(d.clone()), seed);
                    for step in 0..steps {
                        fx.update(DT, &at(intensity), Affine3A::IDENTITY);
                        for (e, emitter) in def.emitters.iter().enumerate() {
                            assert!(
                                fx.live_of(e) < emitter.capacity as usize,
                                "{stem}, {case}, intensity {intensity}: {} is full ({}) at step {step}",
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

// spec: SFX-262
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
        // One light layer each (fire_line's of three lights along the strip), none on the steam.
        let layers = if stem == "steam_screen" { 0 } else { 1 };
        assert_eq!(def.lights.len(), layers, "{stem}");
        for l in &def.lights {
            assert_eq!(l.count, if stem == "fire_line" { 3 } else { 1 }, "{stem}");
        }
    }
}

/// Whether an emitter is a single quad a burst: bursts of one, no rate, not a child.
fn single(def: &EffectDef, e: usize) -> bool {
    let em = &def.emitters[e];
    !em.bursts.is_empty()
        && em.bursts.iter().all(|b| b.count == 1)
        && em.rate == Prop::Const(0.0)
        && em.trigger.is_none()
}

// spec: SFX-262
#[test]
fn the_single_quads_stay_at_any_level_of_detail() {
    let half = Inputs {
        lod: 0.5,
        ..Inputs::default()
    };
    for stem in PACK {
        let def = preset(stem);
        for (e, emitter) in def.emitters.iter().enumerate() {
            // Only the single quads keep their particle at any level of detail.
            let keeps = emitter.lod_scale == Some(Prop::Const(1.0));
            assert_eq!(keeps, single(&def, e), "{stem}/{}", emitter.name);
            assert!(
                emitter.lod_scale.is_none() || keeps,
                "{stem}/{}",
                emitter.name
            );
        }
        let n = def.emitters.len();
        let (mut most_half, mut most_full) = (vec![0usize; n], vec![0usize; n]);
        let (mut sum_half, mut sum_full) = (vec![0usize; n], vec![0usize; n]);
        let mut a = exact(Arc::new(def.clone()), 2);
        let mut b = exact(Arc::new(def.clone()), 2);
        for _ in 0..180 {
            a.update(DT, &half, Affine3A::IDENTITY);
            b.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            for e in 0..n {
                if single(&def, e) {
                    // All of it, frame by frame.
                    assert_eq!(
                        a.live_of(e),
                        b.live_of(e),
                        "{stem}/{}",
                        def.emitters[e].name
                    );
                }
                most_half[e] = most_half[e].max(a.live_of(e));
                most_full[e] = most_full[e].max(b.live_of(e));
                sum_half[e] += a.live_of(e);
                sum_full[e] += b.live_of(e);
            }
        }
        for (e, emitter) in def.emitters.iter().enumerate() {
            if strip(&def, e) || single(&def, e) || emitter.trigger.is_some() {
                continue;
            }
            let name = emitter.name.as_str();
            if emitter.rate == Prop::Const(0.0) {
                // Bursts of many: half, rounded down.
                let full: usize = emitter.bursts.iter().map(|b| b.count as usize).sum();
                let halved: usize = emitter.bursts.iter().map(|b| b.count as usize / 2).sum();
                assert_eq!(most_full[e], full, "{stem}/{name}");
                assert_eq!(most_half[e], halved, "{stem}/{name}");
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
            for node in [0.0, 0.05, 0.2, 0.6, 1.0, 2.2, 3.0] {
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

/// The emitters `color` leaves as they are, by preset.
fn kept(stem: &str) -> &'static [&'static str] {
    match stem {
        "void_singularity" => &["core", "lens"],
        _ => &[],
    }
}

// spec: SFX-262
#[test]
fn the_colour_control_gives_its_emitters_and_the_light_its_hue() {
    let pick = Vec3::new(0.2, 1.0, 0.4);
    for stem in PACK {
        let def = preset(stem);
        let d = with_colour(&def, "color", pick);
        let running = quick::bake(&d).def;
        for (e, ran) in def.emitters.iter().zip(&running.emitters) {
            if kept(stem).contains(&e.name.as_str()) {
                assert_eq!(e.color, ran.color, "{stem}: {}", e.name);
                continue;
            }
            assert_ne!(e.color, ran.color, "{stem}: {}", e.name);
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
        if def.lights.is_empty() {
            continue;
        }
        // The light takes the colour's hue itself (on a point, along the strip, on the void's
        // rim).
        let mut fx = exact(Arc::new(d), 1);
        let mut lit = false;
        for _ in 0..150 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            for l in fx.lights() {
                if l.intensity > 0.0 {
                    lit = true;
                    assert!(
                        hue_of(l.color).abs_diff_eq(pick, 1e-3),
                        "{stem}: {}",
                        l.color
                    );
                }
            }
        }
        assert!(lit, "{stem}");
        assert!(
            !matches!(def.lights[0].spread, LightSpread::Particles { .. }),
            "{stem}"
        );
    }
}

/// The emitters a number control (`amount`) reaches with bursts at the start, by preset.
fn counted(stem: &str) -> &'static [&'static str] {
    match stem {
        "fire_impact" => &["tongues", "embers"],
        "frost_impact" => &["shards", "puff", "glints"],
        "ice_shatter" => &["shards", "chunks", "mist", "glints"],
        "shock_impact" => &["sparks", "crackle"],
        "steam_screen" => &["billow"],
        _ => &[],
    }
}

// spec: SFX-262
#[test]
fn the_amount_controls_scale_their_emitters_counts() {
    for stem in PACK {
        let def = preset(stem);
        let Some(c) = def.controls.iter().find(|c| c.name == "amount") else {
            assert!(counted(stem).is_empty(), "{stem}");
            continue;
        };
        // It reaches the density of its emitters and nothing else.
        assert!(c.targets.iter().all(|t| t.path.ends_with(".quick.density")
            && t.mode == MapMode::Multiply
            && (t.scale, t.offset) == (1.0, 0.0)));
        for name in counted(stem) {
            assert!(
                c.targets
                    .iter()
                    .any(|t| t.path == format!("{name}.quick.density"))
            );
        }
        for intensity in [0.0, 0.5, 1.0] {
            for name in counted(stem) {
                let e = index(&def, name);
                let count = def.emitters[e].bursts[0].count as usize;
                assert_eq!(def.emitters[e].bursts[0].time, 0.0, "{stem}/{name}");
                let live =
                    |v: f32| played(&with(&def, "amount", v), 7, &at(intensity), 1).live_of(e);
                assert_eq!(live(1.0), count, "{stem}/{name}");
                assert_eq!(live(0.0), 0, "{stem}/{name}");
                assert_eq!(live(3.0), 3 * count, "{stem}/{name}");
                assert_eq!(live(0.5), count / 2, "{stem}/{name}");
            }
        }
    }
}

fn light_over_time(def: &EffectDef) -> Vec<f32> {
    let mut fx = exact(Arc::new(def.clone()), 1);
    (0..180)
        .map(|_| {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            fx.lights().iter().map(|l| l.intensity).sum()
        })
        .collect()
}

// spec: SFX-262
#[test]
fn the_light_control_scales_the_light() {
    for stem in PACK {
        let def = preset(stem);
        if def.lights.is_empty() {
            assert!(def.controls.iter().all(|c| c.name != "light"), "{stem}");
            continue;
        }
        let base = light_over_time(&def);
        assert!(base.iter().any(|&l| l > 1000.0), "{stem}: lit");
        assert!(
            light_over_time(&with(&def, "light", 0.0))
                .iter()
                .all(|&l| l == 0.0),
            "{stem}: light 0 leaves it dark"
        );
        for (a, b) in light_over_time(&with(&def, "light", 2.0)).iter().zip(&base) {
            assert!((a - 2.0 * b).abs() <= 1e-3 * b.max(1.0), "{stem}: {a} {b}");
        }
    }
}

/// The emitters lying flat on the surface (`Axis`, local `+Y`), by preset.
fn flat(stem: &str) -> &'static [&'static str] {
    match stem {
        "emp_dome" => &["ring"],
        "fire_impact" => &["scorch"],
        "fire_line" => &["bed"],
        "frost_impact" => &["ring", "frost"],
        "ice_shatter" => &["ring"],
        "shock_impact" => &["scorch"],
        _ => &[],
    }
}

// spec: SFX-262
#[test]
fn the_marks_lie_flat_on_the_surface() {
    for stem in PACK {
        let def = preset(stem);
        for e in &def.emitters {
            let is_flat = flat(stem).contains(&e.name.as_str());
            assert_eq!(
                matches!(e.appearance.facing, Facing::Axis { .. }),
                is_flat,
                "{stem}/{}",
                e.name
            );
            if is_flat {
                assert_eq!(e.appearance.facing, UP, "{stem}/{}", e.name);
                assert!(e.offset.y > 0.0 && e.offset.y <= 0.05, "{stem}/{}", e.name);
                assert_eq!((e.offset.x, e.offset.z), (0.0, 0.0), "{stem}/{}", e.name);
                assert_eq!(e.space, Space::Local, "{stem}/{}", e.name);
            }
        }
    }
}

// --- fire -----------------------------------------------------------------------------------------

/// The mean of some numbers (0 for none).
fn mean(v: impl IntoIterator<Item = f32>) -> f32 {
    let (n, s) = v.into_iter().fold((0, 0.0), |(n, s), x| (n + 1, s + x));
    if n == 0 { 0.0 } else { s / n as f32 }
}

// spec: SFX-262
#[test]
fn fire_rises() {
    // The impact's flames and embers are held by air rising along the effect's +Y: over four
    // seeds at intensity 0 and 1, 0.4 s in, the flames are on average more than half a unit up
    // and rising, the embers rising.
    let def = preset("fire_impact");
    for name in ["tongues", "fire", "embers"] {
        let e = &def.emitters[index(&def, name)];
        assert!(
            e.fields.iter().any(|f| matches!(f,
                bevy_simple_effects::simple_effects::Field::Air { wind, .. } if wind.y > 1.0
                    && wind.x == 0.0 && wind.z == 0.0)),
            "{name}"
        );
    }
    for intensity in [0.0, 1.0] {
        for seed in [1, 2, 3, 4] {
            let fx = played(&def, seed, &at(intensity), 24);
            let flames: Vec<_> = ["tongues", "fire"]
                .iter()
                .flat_map(|n| rows(&fx, &def, n))
                .collect();
            assert!(flames.len() > 20);
            let y = mean(flames.iter().map(|p| p.position.y));
            let vy = mean(flames.iter().map(|p| p.velocity.y));
            assert!(
                y > 0.5 && vy > 0.5,
                "intensity {intensity}, seed {seed}: {y} {vy}"
            );
            let vy = mean(rows(&fx, &def, "embers").iter().map(|p| p.velocity.y));
            assert!(vy > 0.3, "embers: {vy}");
        }
    }
    // The line's flames rise too, wherever along it, and so do its tips and embers.
    let def = preset("fire_line");
    for name in ["flames", "tips", "embers"] {
        let e = &def.emitters[index(&def, name)];
        assert!(
            e.fields.iter().any(|f| matches!(f,
                bevy_simple_effects::simple_effects::Field::Air { wind, .. } if wind.y > 1.0
                    && wind.x == 0.0 && wind.z == 0.0)),
            "{name}"
        );
    }
    for intensity in [0.0, 1.0] {
        for seed in [1, 2, 3, 4] {
            let fx = played(&def, seed, &at(intensity), 60);
            let vy = mean(rows(&fx, &def, "flames").iter().map(|p| p.velocity.y));
            assert!(
                vy > 1.0,
                "flames at intensity {intensity}, seed {seed}: {vy}"
            );
            let vy = mean(rows(&fx, &def, "embers").iter().map(|p| p.velocity.y));
            assert!(
                vy > 0.3,
                "embers at intensity {intensity}, seed {seed}: {vy}"
            );
        }
    }
}

// spec: SFX-262
#[test]
fn the_fire_line_burns_along_its_length() {
    let def = preset("fire_line");
    for length in [1.0, 4.0, 12.0] {
        let d = with(&def, "length", length);
        let mut fx = exact(Arc::new(d.clone()), 3);
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        let mut seen: Vec<HashSet<u32>> = vec![HashSet::new(); d.emitters.len()];
        for (e, s) in seen.iter_mut().enumerate() {
            for p in fx.batches()[e].rows() {
                s.insert(p.seed);
            }
        }
        let mut born = 0usize;
        for _ in 0..60 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            for (e, emitter) in d.emitters.iter().enumerate() {
                for p in newborn(fx.batches()[e].rows(), &mut seen[e]) {
                    // Born on the line from the origin along +Z (and a frame's flight).
                    let reach = 3.0 * DT + 1e-3;
                    assert!(
                        p.position.x.abs() < reach,
                        "{}: {}",
                        emitter.name,
                        p.position
                    );
                    assert!(
                        p.position.z > -reach && p.position.z < length + reach,
                        "length {length}, {}: {}",
                        emitter.name,
                        p.position
                    );
                    assert!(
                        (p.position.y - emitter.offset.y).abs() < reach,
                        "{}: {}",
                        emitter.name,
                        p.position
                    );
                    if emitter.name == "flames" {
                        born += 1;
                    }
                }
            }
        }
        // 25 flames a second for every unit of strip at full strength.
        let want = 25.0 * length;
        assert!(
            (born as f32 - want).abs() <= 0.15 * want + 3.0,
            "length {length}: {born} flames in a second"
        );
        // Three lights along the strip, from 0.5 to the length less 0.5.
        let lights = fx.lights();
        assert_eq!(lights.len(), 3);
        for l in lights {
            assert!(l.position.x.abs() < 1e-4 && (l.position.y - 0.6).abs() < 1e-4);
            let (lo, hi) = (0.5f32.min(length - 0.5), (length - 0.5).max(0.5));
            assert!(
                l.position.z > lo - 1e-3 && l.position.z < hi + 1e-3,
                "length {length}: {}",
                l.position
            );
        }
        let zs: Vec<f32> = lights.iter().map(|l| l.position.z).collect();
        assert!(
            (zs.iter().cloned().fold(f32::MIN, f32::max) - (length - 0.5).max(0.5)).abs() < 1e-3
        );
        assert!((zs.iter().cloned().fold(f32::MAX, f32::min) - 0.5).abs() < 1e-3);
    }
}

// spec: SFX-262
#[test]
fn the_fire_lines_haze_follows_the_strip_and_the_strength() {
    let def = preset("fire_line");
    let haze = index(&def, "haze");
    // More haze along a longer strip: births in two seconds at a length of 4 and 12.
    let born = |length: f32| {
        let d = with(&def, "length", length);
        let mut fx = exact(Arc::new(d.clone()), 2);
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        let mut seen: HashSet<u32> = fx.batches()[haze].rows().iter().map(|p| p.seed).collect();
        let mut n = 0;
        for _ in 0..120 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            n += newborn(fx.batches()[haze].rows(), &mut seen).len();
        }
        n as f32
    };
    let (short, long) = (born(4.0), born(12.0));
    assert!(
        short > 6.0 && (long / short - 3.0).abs() < 0.6,
        "{short} {long}"
    );
    // Its bending (the alpha) is stronger with the intensity: at most 0.3 at 0, 1 at 1.
    let colour = &def.emitters[haze].color;
    let most = |i: f32| {
        (0..=100)
            .map(|k| colour.eval(&ctx(i, 0.0, k as f32 / 100.0, 0.0)).w)
            .fold(0.0, f32::max)
    };
    assert!((most(0.0) - 0.3).abs() < 1e-3 && (most(1.0) - 1.0).abs() < 1e-3);
}

// --- frost ----------------------------------------------------------------------------------------

// spec: SFX-262
#[test]
fn frost_is_sharp_shards_that_stay_over_the_surface() {
    for (stem, shards) in [
        ("frost_impact", &["shards"][..]),
        ("ice_shatter", &["shards", "chunks"][..]),
    ] {
        let def = preset(stem);
        for name in shards {
            let e = &def.emitters[index(&def, name)];
            let mesh = e
                .appearance
                .mesh
                .as_ref()
                .unwrap_or_else(|| panic!("{name}"));
            let want = if *name == "chunks" {
                MeshShape::Tetrahedron
            } else {
                MeshShape::Shard
            };
            assert_eq!(mesh.shape, want, "{stem}/{name}");
            if stem == "frost_impact" {
                assert_eq!(mesh.shape, MeshShape::Shard);
                assert_eq!(mesh.orient, MeshOrient::Velocity);
            }
        }
        for intensity in [0.0, 1.0] {
            for seed in [1, 2, 3, 4] {
                let mut fx = exact(Arc::new(def.clone()), seed);
                for _ in 0..150 {
                    fx.update(DT, &at(intensity), Affine3A::IDENTITY);
                    for name in shards {
                        for p in rows(&fx, &def, name) {
                            assert!(p.position.y > -1e-3, "{stem}/{name}: {}", p.position);
                        }
                    }
                }
            }
        }
    }
    // The frost left on the surface is a crystal of six points.
    let def = preset("frost_impact");
    let frost = &def.emitters[index(&def, "frost")];
    assert_eq!(frost.appearance.look, "star");
    assert_eq!(frost.appearance.param("rays"), Some(6.0));
}

// spec: SFX-262
#[test]
fn the_body_bursts_from_inside_and_its_shards_come_to_rest() {
    let def = preset("ice_shatter");
    let inside = ["shards", "chunks", "mist", "glints"];
    for (height, radius) in [(1.8, 0.35), (3.0, 0.2), (0.5, 2.0), (6.0, 0.1)] {
        let d = with(&with(&def, "height", height), "radius", radius);
        let mut fx = exact(Arc::new(d.clone()), 2);
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        for name in inside {
            let born = rows(&fx, &d, name);
            assert!(!born.is_empty(), "{name}");
            for p in born {
                // Inside the body's box (and a frame's flight).
                let reach = p.velocity.length() * DT + 1e-3;
                let q = p.position;
                assert!(
                    q.x.abs() <= radius + reach
                        && q.z.abs() <= radius + reach
                        && q.y >= -reach
                        && q.y <= height + reach,
                    "body {height} by {radius}, {name}: {q}"
                );
            }
        }
        // The flash and the light at the middle of the body.
        let flash = &rows(&fx, &d, "flash")[0];
        assert!(flash.position.distance(Vec3::Y * height * 0.5) < 1e-3);
        assert!(fx.lights()[0].position.distance(Vec3::Y * height * 0.5) < 1e-3);
    }
    // On the default body every shard and chunk still there 1.8 s in lies within a quarter
    // unit of the ground: they fell and came to rest.
    for seed in [1, 2, 3] {
        let fx = played(&def, seed, &Inputs::default(), 108);
        for name in ["shards", "chunks"] {
            for p in rows(&fx, &def, name) {
                assert!(p.position.y < 0.25, "{name}: {}", p.position);
            }
        }
    }
}

// --- shock ----------------------------------------------------------------------------------------

// spec: SFX-262
#[test]
fn the_shock_is_a_star_of_short_jagged_arcs_that_flicker_out() {
    for (stem, arcs) in [
        ("shock_impact", ["arcs", "arcs_high"]),
        ("emp_dome", ["arcs", "arcs_low"]),
    ] {
        for radius in [None, Some(1.0), Some(10.0)] {
            if stem == "shock_impact" && radius.is_some() {
                continue;
            }
            let def = preset(stem);
            let def = radius.map_or(def.clone(), |r| baked(&def, "radius", r));
            for name in arcs {
                let e = &def.emitters[index(&def, name)];
                let Strip::Beam { to, segments } = e.strip else {
                    panic!("{name}")
                };
                let jitter = e.beam_jitter.unwrap();
                assert!(jitter.amplitude > 0.0, "{stem}/{name}");
                assert!(jitter.branches.count >= 3, "{stem}/{name}");
                if stem == "shock_impact" {
                    assert!(jitter.flicker >= 20.0, "{name}");
                }
                // The stem is not drawn: each of its halves is longer than the ribbon's
                // max_link and twice the crackle.
                let Facing::Ribbon { max_link } = e.appearance.facing else {
                    panic!("{name}")
                };
                assert_eq!(segments, 2);
                assert!(
                    (to - e.offset).length() / 2.0 > max_link + 2.0 * jitter.amplitude,
                    "{stem}/{name} at {radius:?}"
                );
            }
        }
    }
    let def = preset("shock_impact");
    // Every branch's joint stays within 1.3 units of the hit; the arcs are dark from 0.36 s.
    for intensity in [0.0, 1.0] {
        let mut fx = exact(Arc::new(def.clone()), 5);
        for step in 1..=40 {
            fx.update(DT, &at(intensity), Affine3A::IDENTITY);
            for name in ["arcs", "arcs_high"] {
                let joints = rows(&fx, &def, name);
                assert!(joints.len() > 3, "{name}");
                for j in &joints[3..] {
                    assert!(j.position.length() < 1.3, "{name}: {}", j.position);
                    if step as f32 * DT > 0.36 {
                        assert_eq!(j.color[3], 0.0, "{name} at step {step}");
                    }
                }
            }
        }
    }
    // The light flickers as it dies: within 0.36 s it turns from brightening to dimming and
    // back at least six times, and it is out after that.
    let light = light_over_time(&def);
    let turns = light
        .windows(3)
        .take(22)
        .filter(|w| (w[1] - w[0]) * (w[2] - w[1]) < 0.0)
        .count();
    assert!(turns >= 6, "{turns}");
    assert!(light[22..].iter().all(|&l| l == 0.0));
}

// spec: SFX-262
#[test]
fn the_emp_dome_stands_at_its_radius() {
    let def = preset("emp_dome");
    let shell = index(&def, "shell");
    assert!(matches!(
        def.emitters[shell].appearance.facing,
        Facing::Perp { .. }
    ));
    for radius in [1.0, 4.0, 10.0] {
        let d = with(&def, "radius", radius);
        let mut fx = exact(Arc::new(d.clone()), 4);
        let mut seen = HashSet::new();
        for step in 1..=42 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            // The points flash on the hemisphere of the radius.
            for p in newborn(rows(&fx, &d, "points"), &mut seen) {
                assert!(
                    (p.position.length() - radius).abs() < 1e-3 * radius,
                    "{}",
                    p.position
                );
                assert!(p.position.y > -1e-3, "{}", p.position);
            }
            // The shell comes to rest on it: 0.6 s in, every tile between 0.9 and 1.05 radii
            // out, over the ground.
            if step == 36 {
                assert_eq!(rows(&fx, &d, "shell").len(), 90, "radius {radius}");
                for p in rows(&fx, &d, "shell") {
                    let r = p.position.length();
                    assert!(
                        r > 0.9 * radius && r < 1.05 * radius + 0.06,
                        "radius {radius}: {r}"
                    );
                    assert!(p.position.y > -1e-3);
                }
            }
            // The arcs reach into the dome, not beyond it.
            for name in ["arcs", "arcs_low"] {
                for j in &rows(&fx, &d, name)[3..] {
                    assert!(
                        j.position.length() < 1.15 * radius + 0.1,
                        "{name}: {}",
                        j.position
                    );
                }
            }
        }
        assert!(seen.len() > 20, "{}", seen.len());
    }
}

// --- toxic ----------------------------------------------------------------------------------------

// spec: SFX-262
#[test]
fn the_toxic_cloud_is_round_lit_and_fades_with_the_intensity() {
    let def = preset("toxic_cloud");
    let cloud = &def.emitters[index(&def, "cloud")];
    let a = &cloud.appearance;
    assert!(a.lit > 0.0 && a.soft > 0.0, "lit and soft");
    assert_ne!(a.sort, Default::default(), "sorted");
    assert_eq!(a.look, "soft_glow", "round");
    assert_eq!(
        a.blend,
        bevy_simple_effects::simple_effects::Blend::Alpha,
        "alpha-blended"
    );
    for e in &def.emitters {
        assert_eq!(e.space, Space::World, "{}", e.name);
    }
    // The bubbles pop into droplets.
    let pops = &def.emitters[index(&def, "pops")];
    let trigger = pops.trigger.as_ref().unwrap();
    assert_eq!(trigger.parent, "bubbles");
    assert_eq!(
        trigger.event,
        bevy_simple_effects::simple_effects::TriggerEvent::Death
    );
    assert_eq!(trigger.count, 4);
    // At intensity 0 nothing shows: no bubble, and the puffs, the glow and the mist draw
    // nothing; the light is dark.
    let mut fx = exact(Arc::new(def.clone()), 2);
    for _ in 0..120 {
        fx.update(DT, &at(0.0), Affine3A::IDENTITY);
        for name in ["cloud", "glow", "mist"] {
            for p in rows(&fx, &def, name) {
                assert_eq!(p.color[3], 0.0, "{name}");
            }
        }
        assert_eq!(fx.live_of(index(&def, "bubbles")), 0);
        assert!(fx.lights().iter().all(|l| l.intensity == 0.0));
    }
    // The cloud's puffs are born over the radius: within 0.85 of it of the axis, 0.6 up.
    for radius in [0.5, 2.5, 8.0] {
        let d = with(&def, "radius", radius);
        let mut fx = exact(Arc::new(d.clone()), 3);
        let mut seen = HashSet::new();
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        for p in rows(&fx, &d, "cloud") {
            seen.insert(p.seed);
        }
        let mut born = Vec::new();
        for _ in 0..180 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            born.extend(newborn(rows(&fx, &d, "cloud"), &mut seen));
        }
        assert!(born.len() > 10);
        for p in &born {
            let r = Vec3::new(p.position.x, 0.0, p.position.z).length();
            assert!(r < 0.85 * radius + 0.02, "radius {radius}: {r}");
            assert!((p.position.y - 0.6).abs() < 0.02);
        }
        // Spread over it, not bunched at the middle (on the larger clouds, with more puffs).
        if radius < 2.0 {
            continue;
        }
        let far = born
            .iter()
            .filter(|p| Vec3::new(p.position.x, 0.0, p.position.z).length() > 0.5 * radius)
            .count();
        assert!(
            far * 2 > born.len(),
            "radius {radius}: {far} of {}",
            born.len()
        );
    }
}

// --- void -----------------------------------------------------------------------------------------

// spec: SFX-262
#[test]
fn the_void_draws_everything_in_and_pops() {
    let def = preset("void_singularity");
    for radius in [1.5, 3.0, 8.0] {
        let d = with(&def, "radius", radius);
        let mut fx = exact(Arc::new(d.clone()), 6);
        let mut seen = HashSet::new();
        // The motes born in the first 0.3 s, by seed: their distance at birth.
        let mut first = std::collections::HashMap::new();
        let mut checked = [0usize; 2];
        for step in 1..=66 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            for p in newborn(rows(&fx, &d, "motes"), &mut seen) {
                // Born on the sphere of the radius (at rest: no flight).
                assert!(
                    (p.position.length() - radius).abs() < 1e-3 * radius + 1e-4,
                    "radius {radius}: {}",
                    p.position.length()
                );
                if step <= 18 {
                    first.insert(p.seed, p.position.length());
                }
            }
            if step > 6 {
                // Inward and turning (counter-clockwise round +Y): what the motes and the
                // streaks do on average.
                for (k, name) in ["motes", "streaks"].into_iter().enumerate() {
                    let ps: Vec<_> = rows(&fx, &d, name)
                        .into_iter()
                        .filter(|p| p.age > 0.1)
                        .collect();
                    if ps.len() < 5 {
                        continue;
                    }
                    let inward = mean(ps.iter().map(|p| -p.velocity.dot(p.position.normalize())));
                    let turn = mean(ps.iter().map(|p| p.position.cross(p.velocity).y));
                    assert!(inward > 0.0 && turn > 0.0, "{name}: {inward} {turn}");
                    checked[k] += 1;
                }
            }
        }
        assert!(
            checked.iter().all(|&n| n >= 10),
            "radius {radius}: {checked:?}"
        );
        // The core, its rim and the flash follow the reach: the rim at its largest stays
        // inside the sphere the motes start on.
        let baked = quick::bake(&d).def;
        let rim = &baked.emitters[index(&baked, "rim")];
        let largest = (0..=100)
            .map(|k| rim.size.eval(&ctx(1.0, 0.0, k as f32 / 100.0, 0.0)))
            .fold(0.0, f32::max);
        assert!(largest / 2.0 < 0.5 * radius, "radius {radius}: {largest}");
        // 1.1 s in, the first motes still alive are within 0.3 of their first distance.
        let now: Vec<_> = rows(&fx, &d, "motes")
            .into_iter()
            .filter(|p| first.contains_key(&p.seed))
            .collect();
        assert!(now.len() > 5, "radius {radius}");
        for p in &now {
            let r0 = first[&p.seed];
            assert!((r0 - radius).abs() < 0.05 * radius, "{r0}");
            assert!(
                p.position.length() < 0.3 * r0,
                "radius {radius}: {} of {r0}",
                p.position.length()
            );
        }
    }
    // The pop at 2.2 s: the flash and the burst born then (none before), the light brightest
    // after it.
    let mut fx = exact(Arc::new(def.clone()), 1);
    let (flash, burst) = (index(&def, "flash"), index(&def, "burst"));
    let mut light = Vec::new();
    let mut popped = None;
    for step in 1..=150 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        let t = step as f32 * DT;
        if popped.is_none() && fx.live_of(flash) > 0 {
            assert_eq!((fx.live_of(flash), fx.live_of(burst)), (1, 40), "{t}");
            popped = Some(t);
        }
        light.push((t, fx.lights()[0].intensity));
    }
    let popped = popped.unwrap();
    assert!(popped > 2.2 - 1e-4 && popped < 2.2 + DT + 1e-4, "{popped}");
    let brightest = light
        .iter()
        .cloned()
        .fold((0.0, 0.0), |a, b| if b.1 > a.1 { b } else { a });
    assert!(
        brightest.0 > 2.2 - 1e-4 && brightest.0 < 2.25,
        "{brightest:?}"
    );
    assert!(light.iter().filter(|l| l.0 < 2.18).all(|l| l.1 < 7000.0));
    // The light stands on the rim.
    assert_eq!(def.lights[0].spread.emitter(), Some(index(&def, "rim")));
    // The lens bends most before the pop and is gone with it.
    let lens_at = index(&def, "lens");
    let mut fx = exact(Arc::new(def.clone()), 1);
    let (mut most, mut when) = (0.0f32, 0.0f32);
    for step in 1..=150 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        let t = step as f32 * DT;
        for p in fx.batches()[lens_at].rows() {
            if p.color[3] > most {
                (most, when) = (p.color[3], t);
            }
        }
        if t > 2.25 {
            assert_eq!(fx.live_of(lens_at), 0, "{t}");
        }
    }
    assert!(most > 0.5 && when < 2.1, "{most} at {when}");
    // The lens: the last emitter, bending inward (a negative radial push).
    let lens = def.emitters.last().unwrap();
    assert_eq!(lens.name, "lens");
    assert_eq!(lens.appearance.look, "distortion");
    assert!(lens.appearance.param("radial").unwrap() < 0.0);
}

// --- steam ----------------------------------------------------------------------------------------

// spec: SFX-262
#[test]
fn the_steam_screen_is_a_thick_lit_cloud_that_ignores_the_intensity() {
    let def = preset("steam_screen");
    for name in ["billow", "fill", "hiss"] {
        let a = &def.emitters[index(&def, name)].appearance;
        assert!(a.lit > 0.0 && a.soft > 0.0, "{name}");
        assert_ne!(a.sort, Default::default(), "{name}");
        assert_eq!(
            a.blend,
            bevy_simple_effects::simple_effects::Blend::Alpha,
            "{name}"
        );
    }
    // Intensity is not used: the same at 0 and 1, bit for bit.
    let mut a = exact(Arc::new(def.clone()), 3);
    let mut b = exact(Arc::new(def.clone()), 3);
    for _ in 0..420 {
        a.update(DT, &at(0.0), Affine3A::IDENTITY);
        b.update(DT, &at(1.0), Affine3A::IDENTITY);
        for (x, y) in a.batches().iter().zip(b.batches()) {
            assert_eq!(x.count, y.count);
            assert!(
                x.data
                    .iter()
                    .zip(&y.data)
                    .all(|(p, q)| p.to_bits() == q.to_bits())
            );
        }
    }
    // Thick: from 0.5 s to 4 s at least 25 puffs of more than half alpha stand within the
    // radius and a half of its middle; at a radius of 5 the screen reaches twice as far.
    for radius in [2.5, 5.0] {
        let d = with(&def, "radius", radius);
        let mut fx = exact(Arc::new(d.clone()), 4);
        let mut reach: f32 = 0.0;
        for step in 1..=240 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            let puffs: Vec<_> = ["billow", "fill"]
                .iter()
                .flat_map(|n| rows(&fx, &d, n))
                .filter(|p| p.color[3] > 0.5)
                .collect();
            if step >= 30 {
                let near = puffs
                    .iter()
                    .filter(|p| Vec3::new(p.position.x, 0.0, p.position.z).length() < 1.5 * radius)
                    .count();
                assert!(near >= 25, "radius {radius}, step {step}: {near}");
            }
            for p in &puffs {
                reach = reach.max(Vec3::new(p.position.x, 0.0, p.position.z).length());
            }
        }
        assert!(
            reach > 0.6 * radius && reach < 1.5 * radius,
            "radius {radius}: {reach}"
        );
    }
}

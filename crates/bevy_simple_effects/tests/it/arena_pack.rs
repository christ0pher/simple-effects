//! EP20's presets, the arena pack (spec docs/spec.md SFX-263): what the six files claim (their
//! form and texts, the one-shot and the loops, pools at every slider's ends, the controls, the
//! cues that stay at any level of detail, and each piece's own shape), on the core's CPU twin.

use bevy_simple_effects::effects;
use bevy_simple_effects::simple_effects::glam::{Affine3A, Vec3, Vec4};
use bevy_simple_effects::simple_effects::{
    Blend, ControlKind, ControlValues, Ctx, EffectDef, EffectInstance, Facing, Inputs, LightSpread,
    MAX_PARAMS, MapMode, ParticleRow, Prop, Shape, Simulation, Space, Strip, gpu, io, look, param,
    quick,
};
use std::collections::HashSet;
use std::sync::Arc;

/// The pack's presets, by file stem.
const PACK: [&str; 6] = [
    "area_telegraph",
    "item_pedestal",
    "jump_pad",
    "kill_zone_wall",
    "launch_burst",
    "teleporter_pad",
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

/// Whether an emitter draws joints (a beam) instead of particles.
fn strip(def: &EffectDef, e: usize) -> bool {
    !matches!(def.emitters[e].strip, Strip::Particles)
}

/// The distance of a point from the effect's `+Y` axis.
fn across(p: Vec3) -> f32 {
    Vec3::new(p.x, 0.0, p.z).length()
}

/// The loops and their prewarms.
const LOOPS: [(&str, f32); 5] = [
    ("area_telegraph", 1.0),
    ("item_pedestal", 3.0),
    ("jump_pad", 2.0),
    ("kill_zone_wall", 3.0),
    ("teleporter_pad", 3.0),
];

/// The presets without a light (and without a `light` control).
const DARK: [&str; 2] = ["area_telegraph", "kill_zone_wall"];

const UP: Facing = Facing::Axis {
    normal: Vec3::Y,
    local: true,
};

// spec: SFX-263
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
            for t in &c.targets {
                assert!(
                    c.description.contains(&t.path),
                    "{stem}: control {} does not name {}",
                    c.name,
                    t.path
                );
            }
        }
        // The owner's colour: a colour control named `color`, first, and no other colour.
        assert_eq!(def.controls[0].name, "color", "{stem}");
        for (k, c) in def.controls.iter().enumerate() {
            assert_eq!(
                matches!(c.kind, ControlKind::Color { .. }),
                k == 0,
                "{stem}: {}",
                c.name
            );
        }
        // Every emitter lives in the effect's space and says so, as does the effect.
        for e in &def.emitters {
            assert!(e.description.len() > 60, "{stem}: {}", e.name);
            assert_eq!(e.space, Space::Local, "{stem}: {}", e.name);
            assert!(e.description.contains("space: Local"), "{stem}: {}", e.name);
        }
        assert!(def.description.contains("space: Local"), "{stem}");
        assert!(
            def.description.contains("EffectInputs::intensity"),
            "{stem}"
        );
        assert_eq!(
            def.description.contains("DespawnWhenFinished"),
            stem == "launch_burst",
            "{stem}"
        );
    }
}

/// Each slider of the pack: (preset, control, min, max, default).
const SLIDERS: [(&str, &str, f32, f32, f32); 17] = [
    ("area_telegraph", "radius", 0.5, 12.0, 4.0),
    ("area_telegraph", "brightness", 0.25, 4.0, 1.0),
    ("area_telegraph", "dashes", 0.0, 32.0, 0.0),
    ("area_telegraph", "spin", -0.25, 0.25, 0.02),
    ("item_pedestal", "height", 0.5, 6.0, 2.0),
    ("item_pedestal", "light", 0.0, 4.0, 1.0),
    ("jump_pad", "radius", 0.3, 3.0, 1.0),
    ("jump_pad", "height", 1.0, 12.0, 4.0),
    ("jump_pad", "light", 0.0, 4.0, 1.0),
    ("kill_zone_wall", "radius", 2.0, 60.0, 20.0),
    ("kill_zone_wall", "height", 1.0, 20.0, 8.0),
    ("kill_zone_wall", "shimmer", 0.0, 2.0, 1.0),
    ("launch_burst", "radius", 0.3, 3.0, 1.0),
    ("launch_burst", "light", 0.0, 4.0, 1.0),
    ("teleporter_pad", "radius", 0.4, 4.0, 1.25),
    ("teleporter_pad", "light", 0.0, 4.0, 1.0),
    ("teleporter_pad", "shimmer", 0.0, 2.0, 1.0),
];

// spec: SFX-263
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
        .collect();
    found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    want.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    assert_eq!(found, want);
}

// spec: SFX-263
#[test]
fn the_files_are_their_controls_defaults() {
    for stem in PACK {
        let def = preset(stem);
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
                    let plain = quick::bake(&def);
                    // A slider whose default is an end (only the telegraph's `dashes`, 0: a
                    // solid rim) changes nothing there.
                    if min == default || max == default {
                        assert_eq!((stem, c.name.as_str()), ("area_telegraph", "dashes"));
                    }
                    for end in [min, max].into_iter().filter(|end| *end != default) {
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
    for step in 1..=600 {
        fx.update(DT, &at(intensity), Affine3A::IDENTITY);
        if fx.is_finished() {
            return step as f32 * DT;
        }
    }
    panic!("{} never finished", def.name)
}

// spec: SFX-263
#[test]
fn one_one_shot_and_five_loops() {
    let def = preset("launch_burst");
    assert_eq!((def.duration, def.prewarm), (Some(0.15), 0.0));
    for emitter in &def.emitters {
        assert!(!emitter.bursts.is_empty(), "{}", emitter.name);
        assert_eq!(emitter.rate, Prop::Const(0.0), "{}", emitter.name);
        for b in &emitter.bursts {
            assert!(b.time < 0.15 && b.repeat.is_none(), "{}", emitter.name);
        }
    }
    for intensity in [0.0, 1.0] {
        for seed in [1, 3, 8] {
            let finished = finished_after(&def, seed, intensity);
            assert!(
                finished > 0.6 && finished <= 0.8,
                "intensity {intensity}, seed {seed}: finished after {finished} s"
            );
        }
    }
    for (stem, prewarm) in LOOPS {
        let def = preset(stem);
        assert_eq!((def.duration, def.prewarm), (None, prewarm), "{stem}");
        let fx = played(&def, 4, &Inputs::default(), 600);
        assert!(!fx.is_finished() && fx.live() > 0, "{stem}");
        // They start full: on the first frame each emitter holds what it holds 10 s later
        // (summed over five seeds: within a fifth, or ten particles).
        for intensity in [0.0, 0.5, 1.0] {
            let n = def.emitters.len();
            let (mut first, mut later) = (vec![0usize; n], vec![0usize; n]);
            for seed in 1..=5 {
                let mut fx = exact(Arc::new(def.clone()), seed);
                fx.update(DT, &at(intensity), Affine3A::IDENTITY);
                for (e, k) in first.iter_mut().enumerate() {
                    *k += fx.live_of(e);
                }
                for _ in 0..600 {
                    fx.update(DT, &at(intensity), Affine3A::IDENTITY);
                }
                for (e, k) in later.iter_mut().enumerate() {
                    *k += fx.live_of(e);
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

// spec: SFX-263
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
                    let mut fx = exact(Arc::new(d.clone()), seed);
                    for step in 0..240 {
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

// spec: SFX-263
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
        // One point light on the four pieces, none on the telegraph and the wall.
        let layers = usize::from(!DARK.contains(&stem));
        assert_eq!(def.lights.len(), layers, "{stem}");
        for l in &def.lights {
            assert_eq!(l.count, 1, "{stem}");
            assert!(matches!(l.spread, LightSpread::Point), "{stem}");
        }
    }
}

/// The cues: the emitters that keep their particles at any level of detail, by preset.
fn cues(stem: &str) -> &'static [&'static str] {
    match stem {
        "area_telegraph" => &["ring", "pulse", "fill", "front"],
        "jump_pad" => &["glow", "rim", "rings"],
        "launch_burst" => &["flash", "spot", "rings"],
        "teleporter_pad" => &["ring", "floor"],
        "item_pedestal" => &["halo", "ring"],
        "kill_zone_wall" => &["band"],
        _ => &[],
    }
}

// spec: SFX-263
#[test]
fn the_cues_stay_at_any_level_of_detail() {
    let half = Inputs {
        lod: 0.5,
        ..Inputs::default()
    };
    for stem in PACK {
        let def = preset(stem);
        for emitter in &def.emitters {
            let keeps = emitter.lod_scale == Some(Prop::Const(1.0));
            assert_eq!(
                keeps,
                cues(stem).contains(&emitter.name.as_str()),
                "{stem}/{}",
                emitter.name
            );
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
            for (e, emitter) in def.emitters.iter().enumerate() {
                if cues(stem).contains(&emitter.name.as_str()) {
                    // All of it, frame by frame.
                    assert_eq!(a.live_of(e), b.live_of(e), "{stem}/{}", emitter.name);
                }
                most_half[e] = most_half[e].max(a.live_of(e));
                most_full[e] = most_full[e].max(b.live_of(e));
                sum_half[e] += a.live_of(e);
                sum_full[e] += b.live_of(e);
            }
        }
        for (e, emitter) in def.emitters.iter().enumerate() {
            let name = emitter.name.as_str();
            if strip(&def, e) || cues(stem).contains(&name) {
                continue;
            }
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
            for node in [0.0, 0.05, 0.2, 0.6, 1.0, 3.0] {
                for strip in [0.0, 0.3, 0.5, 1.0] {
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

// spec: SFX-263
#[test]
fn the_colour_control_gives_every_emitter_and_the_light_its_hue() {
    let pick = Vec3::new(0.2, 1.0, 0.4);
    for stem in PACK {
        let def = preset(stem);
        let d = with_colour(&def, "color", pick);
        let running = quick::bake(&d).def;
        for (e, ran) in def.emitters.iter().zip(&running.emitters) {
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
        if DARK.contains(&stem) {
            assert!(def.controls.iter().all(|c| c.name != "light"), "{stem}");
            continue;
        }
        // The light takes the colour's hue itself, at intensity 0 and 1.
        for intensity in [0.0, 1.0] {
            let mut fx = exact(Arc::new(d.clone()), 1);
            let mut lit = false;
            for _ in 0..60 {
                fx.update(DT, &at(intensity), Affine3A::IDENTITY);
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
        }
    }
}

fn light_over_time(def: &EffectDef) -> Vec<f32> {
    light_at(def, 1.0)
}

fn light_at(def: &EffectDef, intensity: f32) -> Vec<f32> {
    let mut fx = exact(Arc::new(def.clone()), 1);
    (0..120)
        .map(|_| {
            fx.update(DT, &at(intensity), Affine3A::IDENTITY);
            fx.lights().iter().map(|l| l.intensity).sum()
        })
        .collect()
}

// spec: SFX-263
#[test]
fn the_light_control_scales_the_light() {
    for stem in PACK {
        if DARK.contains(&stem) {
            continue;
        }
        let def = preset(stem);
        for intensity in [0.0, 1.0] {
            let base = light_at(&def, intensity);
            assert!(base.iter().any(|&l| l > 500.0), "{stem}: lit");
            assert!(
                light_at(&with(&def, "light", 0.0), intensity)
                    .iter()
                    .all(|&l| l == 0.0),
                "{stem}: light 0 leaves it dark"
            );
            for (a, b) in light_at(&with(&def, "light", 2.0), intensity)
                .iter()
                .zip(&base)
            {
                assert!((a - 2.0 * b).abs() <= 1e-3 * b.max(1.0), "{stem}: {a} {b}");
            }
        }
    }
}

/// The emitters lying flat on the ground (`Axis`, local `+Y`), by preset.
fn flat(stem: &str) -> &'static [&'static str] {
    match stem {
        "area_telegraph" => &["ring", "pulse", "fill", "front"],
        "jump_pad" => &["glow", "rim", "rings"],
        "launch_burst" => &["spot", "rings"],
        "teleporter_pad" => &["ring", "floor"],
        "item_pedestal" => &["ring"],
        _ => &[],
    }
}

// spec: SFX-263
#[test]
fn the_flat_pieces_lie_on_the_ground() {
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
                // Born at the offset: a point, or a disc of no size.
                let at_origin = match e.shape {
                    Shape::Point => true,
                    Shape::Disc { radius, .. } => radius == 0.0,
                    _ => false,
                };
                assert!(at_origin, "{stem}/{}", e.name);
            }
        }
    }
}

// --- the telegraph -------------------------------------------------------------------------------

// spec: SFX-263
#[test]
fn the_telegraph_fills_toward_its_ring_and_pulses_faster() {
    let def = preset("area_telegraph");
    for e in &def.emitters {
        assert_eq!(e.appearance.blend, Blend::Add, "{}", e.name);
        assert_eq!(e.appearance.lit, 0.0, "{}", e.name);
    }
    for radius in [0.5, 4.0, 12.0] {
        let d = with(&def, "radius", radius);
        let across_ = 2.0 * radius;
        let mut fx = exact(Arc::new(d.clone()), 3);
        // The fill and the front follow the intensity at once while it runs.
        for intensity in [0.0, 0.25, 0.5, 1.0] {
            for _ in 0..20 {
                fx.update(DT, &at(intensity), Affine3A::IDENTITY);
                for p in rows(&fx, &d, "ring") {
                    assert!((p.size - across_).abs() <= 1e-5 * across_, "{}", p.size);
                }
                for p in rows(&fx, &d, "pulse") {
                    assert!(
                        p.size >= across_ * (1.0 - 1e-5) && p.size <= 1.04 * across_ * (1.0 + 1e-5),
                        "{}",
                        p.size
                    );
                }
                for name in ["fill", "front"] {
                    let r = rows(&fx, &d, name);
                    assert!(!r.is_empty(), "{name}");
                    for p in r {
                        let want = intensity * across_;
                        assert!(
                            (p.size - want).abs() <= 1e-5 * across_,
                            "{name}: {}",
                            p.size
                        );
                    }
                }
            }
        }
    }
    // The pulse: one at a time, 0.7, 1.5, 3 and 6 a second at intensity 0, 0.6, 0.85 and 1,
    // and brighter toward the end.
    let pulse = index(&def, "pulse");
    let mut brightest = Vec::new();
    for (intensity, rate) in [(0.0, 0.7), (0.6, 1.5), (0.85, 3.0), (1.0, 6.0)] {
        let mut fx = exact(Arc::new(def.clone()), 9);
        let mut seen = HashSet::new();
        fx.update(DT, &at(intensity), Affine3A::IDENTITY);
        newborn(rows(&fx, &def, "pulse"), &mut seen);
        let mut born = 0usize;
        let mut most = 0.0f32;
        for _ in 0..360 {
            fx.update(DT, &at(intensity), Affine3A::IDENTITY);
            assert!(fx.live_of(pulse) <= 1, "intensity {intensity}");
            born += newborn(rows(&fx, &def, "pulse"), &mut seen).len();
            for p in rows(&fx, &def, "pulse") {
                let c = Vec4::from_array(p.color);
                most = most.max(c.truncate().max_element() * c.w);
            }
        }
        let want = rate * 6.0;
        assert!(
            (born as f32 - want).abs() <= 1.0 + 0.1 * want,
            "intensity {intensity}: {born} pulses in 6 s"
        );
        brightest.push(most);
    }
    assert!(brightest[3] > 2.0 * brightest[0], "{brightest:?}");
}

/// The telegraph rim's look numbers as the shape look reads them, from a running definition.
fn rim_numbers(def: &EffectDef) -> [f32; 8] {
    let ring = &def.emitters[index(def, "ring")];
    let spec = look::find(&ring.appearance.look).expect("a built-in look");
    look::values(spec, &ring.appearance.params)
        .try_into()
        .unwrap()
}

/// How many separate lit arcs the rim's mark shows round its circle at `turn`.
fn arcs(v: [f32; 8], turn: f32) -> (usize, usize) {
    let n = 720;
    let lit: Vec<bool> = (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            let q = [v[1] * a.cos(), v[1] * a.sin()];
            look::shape_coverage(q, turn, 0.001, v) > 0.5
        })
        .collect();
    let starts = (0..n).filter(|&i| lit[i] && !lit[(i + n - 1) % n]).count();
    (starts, lit.iter().filter(|l| **l).count())
}

// spec: SFX-263, SFX-267
#[test]
fn the_telegraphs_rim_is_solid_or_dashed_and_its_dashes_turn_slowly() {
    let def = preset("area_telegraph");
    let ring = &def.emitters[index(&def, "ring")];
    assert_eq!(ring.appearance.look, "shape");
    // Solid by default: lit all round its circle at any turn.
    let v = rim_numbers(&def);
    assert_eq!(look::shape_kind(v[0]), 0);
    assert_eq!(v[3], 0.0);
    for turn in [0.0, 0.3] {
        assert_eq!(arcs(v, turn), (0, 720), "solid at {turn}");
    }
    // `dashes` that many dashes (rounded); the look's numbers are the same at every radius (the
    // dashes scale with the quad).
    for (dashes, want) in [(8.0, 8), (16.0, 16), (12.4, 12), (32.0, 32)] {
        for radius in [0.5, 4.0, 12.0] {
            let d = quick::bake(&with(&with(&def, "dashes", dashes), "radius", radius)).def;
            let v = rim_numbers(&d);
            let (n, lit) = arcs(v, 0.1);
            assert_eq!(n, want, "{dashes} dashes at radius {radius}");
            // Each dash 0.6 of its period, plus its round ends.
            assert!(lit > 720 * 6 / 10 && lit < 720 * 8 / 10, "{dashes}: {lit}");
        }
    }
    // The turn: the same for every particle of the rim at every moment, `spin` turns a second
    // (0.02 by default, the control's value otherwise), whatever the intensity.
    for (spin, intensity) in [
        (None, 0.0),
        (None, 1.0),
        (Some(-0.1), 0.5),
        (Some(0.25), 1.0),
    ] {
        let d = match spin {
            Some(s) => with(&with(&def, "dashes", 16.0), "spin", s),
            None => with(&def, "dashes", 16.0),
        };
        let rate = spin.unwrap_or(0.02);
        let mut fx = played(&d, 4, &at(intensity), 30);
        let turn_now = |fx: &EffectInstance| {
            let r = rows(fx, &d, "ring");
            assert!(r.len() >= 2);
            let x = r[0].custom[0][0];
            for p in &r {
                assert!(
                    (p.custom[0][0] - x).abs() <= 1e-6,
                    "{} vs {x}",
                    p.custom[0][0]
                );
            }
            x
        };
        let before = turn_now(&fx);
        for _ in 0..120 {
            fx.update(DT, &at(intensity), Affine3A::IDENTITY);
        }
        let after = turn_now(&fx);
        assert!(
            (after - before - 2.0 * rate).abs() <= 1e-4,
            "spin {rate}: {before} -> {after}"
        );
    }
    // A positive turn is counter-clockwise seen from above: the ring's quad's right × up is +Y.
    let (right, up) = bevy_simple_effects::simple_effects::emitter::axis_basis(Vec3::Y);
    assert!((right.cross(up) - Vec3::Y).length() < 1e-6);
}

// --- the jump pad and the launch ---------------------------------------------------------------------

// spec: SFX-263
#[test]
fn the_jump_pads_rings_and_motes_climb_its_column() {
    let def = preset("jump_pad");
    for (height, radius) in [(2.0, 0.3), (4.0, 1.0), (8.0, 3.0)] {
        let d = with(&with(&def, "height", height), "radius", radius);
        let mut fx = exact(Arc::new(d.clone()), 5);
        let mut seen = HashSet::new();
        let (mut ring_top, mut mote_top) = (0.0f32, 0.0f32);
        for _ in 0..240 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            // The column reaches the height.
            let column = rows(&fx, &d, "column");
            let top = column.iter().map(|j| j.position.y).fold(0.0, f32::max);
            assert!((top - height).abs() < 1e-4, "column {top}");
            for p in rows(&fx, &d, "rings") {
                assert!(across(p.position) < 1e-4, "{}", p.position);
                assert!(
                    p.position.y <= height + 0.05 + height * DT,
                    "{}",
                    p.position
                );
                let up = p.velocity.y;
                assert!((up - height).abs() < 1e-3 * height, "{up}");
                ring_top = ring_top.max(p.position.y);
            }
            for p in newborn(rows(&fx, &d, "motes"), &mut seen) {
                let flight = p.velocity.length() * DT;
                assert!(
                    across(p.position) <= 0.85 * radius + flight + 1e-4,
                    "{}",
                    p.position
                );
                assert!(p.velocity.angle_between(Vec3::Y) <= 0.06 + 1e-4);
            }
            for p in rows(&fx, &d, "motes") {
                mote_top = mote_top.max(p.position.y);
            }
        }
        assert!(ring_top >= height * (1.0 - DT), "rings: {ring_top}");
        assert!(mote_top > 0.8 * height, "motes: {mote_top}");
        assert!(seen.len() > 30, "{}", seen.len());
    }
}

// spec: SFX-263
#[test]
fn the_launch_rushes_up_from_the_pad() {
    let def = preset("launch_burst");
    for radius in [0.3, 1.0, 3.0] {
        let d = with(&def, "radius", radius);
        for seed in [1, 2, 3, 4] {
            let mut fx = exact(Arc::new(d.clone()), seed);
            let mut seen = HashSet::new();
            let mut top = 0.0f32;
            let mut rings: Vec<(f32, f32)> = Vec::new();
            for step in 1..=48 {
                fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
                for p in newborn(rows(&fx, &d, "streaks"), &mut seen) {
                    let flight = p.velocity.length() * DT;
                    assert!(across(p.position) <= 0.9 * radius + flight + 1e-4);
                    assert!(p.velocity.angle_between(Vec3::Y) <= 0.15 + 1e-4);
                }
                for p in rows(&fx, &d, "streaks") {
                    assert!(p.position.y >= 0.0, "{}", p.position);
                    top = top.max(p.position.y);
                }
                if step == 7 {
                    rings = rows(&fx, &d, "rings")
                        .iter()
                        .map(|p| (p.position.y, p.size))
                        .collect();
                }
            }
            assert!(top > 3.0, "radius {radius}, seed {seed}: {top}");
            // The three rings are out by 0.1 s (looked at a frame later), the oldest highest and
            // widest, each at least twice the radius across.
            assert_eq!(rings.len(), 3, "{rings:?}");
            assert!(
                rings[0].0 > rings[1].0 && rings[1].0 > rings[2].0,
                "{rings:?}"
            );
            assert!(
                rings[0].1 > rings[1].1 && rings[1].1 > rings[2].1,
                "{rings:?}"
            );
            assert!(rings[2].1 >= 2.0 * radius * (1.0 - 1e-5), "{rings:?}");
        }
    }
    // The light flashes at once and is dark after 0.35 s.
    let light = light_over_time(&def);
    let peak = light.iter().cloned().fold(0.0, f32::max);
    let when = light.iter().position(|&l| l == peak).unwrap();
    assert!((when + 1) as f32 * DT <= 0.05, "brightest at frame {when}");
    for (k, l) in light.iter().enumerate() {
        if (k + 1) as f32 * DT > 0.35 + 1e-4 {
            assert_eq!(*l, 0.0, "frame {k}");
        }
    }
}

// --- the teleporter and the pedestal -----------------------------------------------------------------

// spec: SFX-263
#[test]
fn the_teleporters_curtain_rises_off_its_ring() {
    let def = preset("teleporter_pad");
    assert_eq!(def.emitters.last().unwrap().name, "shimmer");
    // The arrival and the departure are other shipped presets, which it names.
    for other in ["dash_blink", "spawn_in"] {
        assert_eq!(preset(other).name, other);
        assert!(def.description.contains(other), "{other}");
    }
    for radius in [0.4, 1.25, 4.0] {
        let d = with(&def, "radius", radius);
        let mut fx = exact(Arc::new(d.clone()), 6);
        let (mut curtain, mut core) = (HashSet::new(), HashSet::new());
        for _ in 0..120 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            for p in newborn(rows(&fx, &d, "curtain"), &mut curtain) {
                let flight = p.velocity.length() * DT;
                assert!(
                    (across(p.position) - radius).abs() <= 1e-3 * radius + flight,
                    "{radius}: {}",
                    p.position
                );
                assert!(p.velocity.y > 0.0);
            }
            for p in rows(&fx, &d, "curtain") {
                assert!(p.velocity.y > 0.0);
            }
            newborn(rows(&fx, &d, "core"), &mut core);
            for p in rows(&fx, &d, "core") {
                assert!(across(p.position) <= 0.25 + 1e-4, "{}", p.position);
            }
        }
        assert!(curtain.len() > 40 && core.len() > 15);
    }
}

// spec: SFX-263
#[test]
fn the_pedestals_motes_spiral_up_its_beam() {
    let def = preset("item_pedestal");
    for height in [0.5, 2.0, 6.0] {
        let d = with(&def, "height", height);
        let fx = played(&d, 1, &Inputs::default(), 2);
        let top = rows(&fx, &d, "beam")
            .iter()
            .map(|j| j.position.y)
            .fold(0.0, f32::max);
        assert!((top - height).abs() < 1e-4, "{top}");
    }
    for height in [1.0, 2.0, 4.0] {
        let d = with(&def, "height", height);
        let mut fx = exact(Arc::new(d.clone()), 2);
        let mut seen = HashSet::new();
        // The prewarm's particles are not newborn.
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        newborn(rows(&fx, &d, "motes"), &mut seen);
        let (mut turn, mut rise, mut n) = (0.0f32, 0.0f32, 0usize);
        let mut highest = 0.0f32;
        for _ in 0..600 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            for p in newborn(rows(&fx, &d, "motes"), &mut seen) {
                let r = across(p.position);
                assert!((0.3 - 1e-3..=0.38 + 1e-3).contains(&r), "{r}");
            }
            for p in rows(&fx, &d, "motes") {
                assert!(across(p.position) < 0.6, "{}", p.position);
                assert!(
                    p.position.y <= height + 0.5,
                    "height {height}: {}",
                    p.position
                );
                highest = highest.max(p.position.y);
                if p.age > 0.5 {
                    // Counter-clockwise round +Y: the angular momentum along +Y.
                    turn += p.position.z * p.velocity.x - p.position.x * p.velocity.z;
                    rise += p.velocity.y;
                    n += 1;
                }
            }
        }
        assert!(n > 100, "{n}");
        assert!(turn > 0.0 && rise > 0.0, "{turn} {rise}");
        assert!(highest > 0.8 * height, "height {height}: {highest}");
    }
}

// --- the kill zone ---------------------------------------------------------------------------------

// spec: SFX-263
#[test]
fn the_wall_stands_on_its_circle_and_its_budget_is_bounded() {
    let def = preset("kill_zone_wall");
    assert_eq!(def.emitters.last().unwrap().name, "shimmer");
    let (mut most, mut mean) = (Vec::new(), Vec::new());
    for radius in [2.0, 20.0, 60.0] {
        let d = with(&def, "radius", radius);
        let (mut top, mut sum) = (0usize, 0usize);
        for seed in [11, 12] {
            let mut fx = exact(Arc::new(d.clone()), seed);
            for _ in 0..90 {
                fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
                top = top.max(fx.live());
                sum += fx.live();
            }
        }
        most.push(top as f32);
        mean.push(sum as f32 / 180.0);
        let mut fx = exact(Arc::new(d.clone()), 7);
        let mut seen = HashSet::new();
        // The prewarm's particles are not newborn.
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        for e in &d.emitters {
            newborn(rows(&fx, &d, &e.name), &mut seen);
        }
        let first = seen.len();
        for _ in 0..90 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            for e in &d.emitters {
                for p in newborn(rows(&fx, &d, &e.name), &mut seen) {
                    let flight = p.velocity.length() * DT;
                    assert!(
                        (across(p.position) - radius).abs() <= 0.01 + flight,
                        "{}, radius {radius}: {}",
                        e.name,
                        p.position
                    );
                }
            }
        }
        assert!(seen.len() > first + 50, "{}", seen.len());
    }
    // Every rate times 0.4 + 0.03·radius; the slider's top bounds the particles.
    assert!(most[1] < 400.0 && most[2] < 850.0, "{most:?}");
    let ratio = mean[2] / mean[1];
    assert!((ratio - 2.2).abs() <= 2.2 / 6.0, "{mean:?}");
    // The motes climb the wall.
    for height in [4.0, 8.0, 16.0] {
        let d = with(&def, "height", height);
        let fx = played(&d, 3, &Inputs::default(), 60);
        let top = rows(&fx, &d, "motes")
            .iter()
            .map(|p| p.position.y)
            .fold(0.0, f32::max);
        assert!(top > 0.8 * height, "height {height}: {top}");
    }
}

// spec: SFX-263
#[test]
fn the_wall_moves_with_its_radius_while_it_runs() {
    use bevy_simple_effects::simple_effects::quick::ControlValues;
    let def = Arc::new(preset("kill_zone_wall"));
    for to in [10.0, 30.0] {
        let mut fx = exact(def.clone(), 8);
        for _ in 0..60 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        }
        assert!(fx.set_controls(ControlValues::new().slider("radius", to)));
        let before = fx.live();
        for step in 1..=240 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            if step == 1 {
                // The particles stay (SFX-233): the wall does not restart.
                assert!(fx.live() + 20 > before, "{} {before}", fx.live());
            }
            if step >= 180 {
                for e in &def.emitters {
                    for p in rows(&fx, &def, &e.name) {
                        assert!(
                            (across(p.position) - to).abs() <= 0.5,
                            "{}, to {to}, step {step}: {}",
                            e.name,
                            p.position
                        );
                    }
                }
            }
        }
    }
}

/// The most alpha the colour of `emitter` reaches over the particle's age, at `intensity`.
fn peak_alpha(def: &EffectDef, emitter: &str, intensity: f32) -> f32 {
    let e = &def.emitters[index(def, emitter)];
    (0..=20)
        .map(|k| e.color.eval(&ctx(intensity, 0.0, k as f32 / 20.0, 0.0)).w)
        .fold(0.0, f32::max)
}

// spec: SFX-263
#[test]
fn the_shimmers_rise_and_grow_with_the_intensity() {
    for (stem, low) in [("teleporter_pad", 0.35), ("kill_zone_wall", 0.3)] {
        let def = preset(stem);
        assert!(peak_alpha(&def, "shimmer", 0.0) <= low, "{stem}");
        assert_eq!(peak_alpha(&def, "shimmer", 1.0), 1.0, "{stem}");
        let mut fx = exact(Arc::new(def.clone()), 3);
        for _ in 0..90 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            let r = rows(&fx, &def, "shimmer");
            assert!(!r.is_empty(), "{stem}");
            for p in r {
                assert!(p.velocity.y > 0.0, "{stem}: {}", p.velocity);
            }
        }
    }
}

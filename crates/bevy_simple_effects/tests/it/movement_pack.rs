//! EP12's presets, the movement and hits pack (spec docs/spec.md SFX-260): what the five files
//! claim (their form and texts, one-shots, pools at every slider's ends, the controls, and each
//! preset's own mechanism), on the core's CPU twin.

use bevy_simple_effects::effects;
use bevy_simple_effects::simple_effects::glam::{Affine3A, EulerRot, Quat, Vec3, Vec4};
use bevy_simple_effects::simple_effects::{
    ControlKind, ControlValues, Ctx, EffectDef, EffectInstance, Facing, FollowPoint, Inputs,
    MAX_PARAMS, MapMode, ParticleRow, Prop, Simulation, Space, Strip, gpu, io, param, quick,
};
use std::sync::Arc;

/// The pack's presets, by file stem.
const PACK: [&str; 5] = [
    "crit_hit",
    "dash_blink",
    "death_poof",
    "ground_slam",
    "spawn_in",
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

fn mean(values: impl IntoIterator<Item = f32>) -> f32 {
    let (mut sum, mut n) = (0.0f64, 0u32);
    for v in values {
        sum += v as f64;
        n += 1;
    }
    assert!(n > 0, "nothing to average");
    (sum / n as f64) as f32
}

/// The distance of `p` from the effect's Y axis.
fn off_axis(p: Vec3) -> f32 {
    Vec3::new(p.x, 0.0, p.z).length()
}

/// A place and a turn for an entity, to show that a result does not depend on them.
fn somewhere() -> Affine3A {
    Affine3A::from_rotation_translation(
        Quat::from_euler(EulerRot::XYZ, 0.7, -1.1, 0.4),
        Vec3::new(3.0, -2.0, 5.0),
    )
}

/// Whether an emitter is a beam (a band of joints, no particles).
fn beam(def: &EffectDef, e: usize) -> bool {
    matches!(def.emitters[e].strip, Strip::Beam { .. })
}

// spec: SFX-260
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
        for e in &def.emitters {
            assert!(e.description.len() > 60, "{stem}: {}", e.name);
        }
        assert!(def.controls.len() >= 4, "{stem}");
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
        // One preset for every player: a colour control named `color`.
        let color = def.controls.iter().find(|c| c.name == "color").unwrap();
        assert!(matches!(color.kind, ControlKind::Color { .. }), "{stem}");
        // Everything in the effect's space, and the description says so; how the game places
        // it and what the intensity is.
        for e in &def.emitters {
            assert_eq!(e.space, Space::Local, "{stem}: {}", e.name);
        }
        for words in [
            "space: Local",
            "EffectInputs::intensity",
            "DespawnWhenFinished",
        ] {
            assert!(def.description.contains(words), "{stem}: {words}");
        }
    }
}

/// Each slider of the pack: (preset, control, min, max, default).
const SLIDERS: [(&str, &str, f32, f32, f32); 19] = [
    ("dash_blink", "distance", 1.0, 20.0, 4.0),
    ("dash_blink", "amount", 0.0, 3.0, 1.0),
    ("dash_blink", "light", 0.0, 4.0, 1.0),
    ("crit_hit", "size", 0.25, 4.0, 1.0),
    ("crit_hit", "streaks", 0.0, 3.0, 1.0),
    ("crit_hit", "light", 0.0, 4.0, 1.0),
    ("ground_slam", "radius", 1.0, 8.0, 3.0),
    ("ground_slam", "dust", 0.0, 3.0, 1.0),
    ("ground_slam", "chips", 0.0, 3.0, 1.0),
    ("ground_slam", "light", 0.0, 4.0, 1.0),
    ("ground_slam", "distortion", 0.0, 2.0, 1.0),
    ("spawn_in", "height", 0.5, 6.0, 1.8),
    ("spawn_in", "radius", 0.1, 2.0, 0.35),
    ("spawn_in", "amount", 0.0, 3.0, 1.0),
    ("spawn_in", "light", 0.0, 4.0, 1.0),
    ("death_poof", "height", 0.5, 6.0, 1.8),
    ("death_poof", "radius", 0.1, 2.0, 0.35),
    ("death_poof", "amount", 0.0, 3.0, 1.0),
    ("death_poof", "light", 0.0, 4.0, 1.0),
];

// spec: SFX-260
#[test]
fn the_sliders_have_their_ranges() {
    let mut found = Vec::new();
    for stem in PACK {
        for c in &preset(stem).controls {
            if let ControlKind::Slider {
                min, max, default, ..
            } = c.kind
            {
                found.push((stem, c.name.clone(), min, max, default));
            }
        }
    }
    let mut want: Vec<_> = SLIDERS
        .iter()
        .map(|&(s, c, a, b, d)| (s, c.to_string(), a, b, d))
        .collect();
    found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    want.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    assert_eq!(found, want);
}

// spec: SFX-260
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
                        // What the slider sets at its default is what the file holds.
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
                    // The slider does move it: at either end the running definition (with its
                    // bursts' factors) is another one, and back at its default the file's again.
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
    for step in 1..=600 {
        fx.update(DT, &at(intensity), Affine3A::IDENTITY);
        if fx.is_finished() {
            return step as f32 * DT;
        }
    }
    panic!("{} never finished", def.name)
}

// spec: SFX-260
#[test]
fn all_five_are_one_shots_that_finish_on_time() {
    // (the preset, its duration, not finished before, finished within)
    for (stem, duration, not_before, within) in [
        ("dash_blink", 0.5, 0.9, 1.1),
        ("crit_hit", 0.2, 0.4, 0.5),
        ("ground_slam", 0.6, 1.6, 2.0),
        ("spawn_in", 1.0, 1.35, 1.6),
        ("death_poof", 0.5, 1.8, 2.1),
    ] {
        let def = preset(stem);
        assert_eq!((def.duration, def.prewarm), (Some(duration), 0.0), "{stem}");
        for (e, emitter) in def.emitters.iter().enumerate() {
            assert_eq!(emitter.rate, Prop::Const(0.0), "{stem}: {}", emitter.name);
            // A beam is a band of joints, drawn while the effect plays; everything else comes
            // in bursts within the duration.
            assert_eq!(emitter.bursts.is_empty(), beam(&def, e), "{stem}");
            for b in &emitter.bursts {
                assert!(
                    b.time < duration && b.repeat.is_none(),
                    "{stem}: {}",
                    emitter.name
                );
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

// spec: SFX-260
#[test]
fn no_pool_fills_at_any_sliders_ends() {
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
        for (case, d) in cases {
            for intensity in [0.0, 1.0] {
                for seed in [5, 6] {
                    let mut fx = exact(Arc::new(d.clone()), seed);
                    for step in 0..180 {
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

// spec: SFX-260
#[test]
fn the_pack_runs_on_the_cpu_without_animations() {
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
            // Only the dash follows a target.
            assert!(
                emitter.follow.is_empty() || stem == "dash_blink",
                "{stem}/{}",
                emitter.name
            );
        }
        assert_eq!(def.lights.len(), 1, "{stem}: one light");
    }
}

/// The emitters of one quad a burst, by preset.
fn singles(stem: &str) -> &'static [&'static str] {
    match stem {
        "dash_blink" => &["depart_flash", "arrive_flash", "arrive_ring"],
        "crit_hit" => &["flash", "star", "ring"],
        "ground_slam" => &["flash", "ground_glow", "ring", "ring_slow", "shock_lens"],
        "spawn_in" => &["ring", "flash"],
        "death_poof" => &["flash", "ring"],
        _ => unreachable!(),
    }
}

// spec: SFX-260
#[test]
fn the_single_quads_stay_at_any_level_of_detail() {
    for stem in PACK {
        let def = preset(stem);
        let mut found: Vec<&str> = def
            .emitters
            .iter()
            .filter(|e| e.lod_scale.is_some())
            .map(|e| e.name.as_str())
            .collect();
        found.sort();
        let mut want = singles(stem).to_vec();
        want.sort();
        assert_eq!(found, want, "{stem}");
        for name in singles(stem) {
            let e = &def.emitters[index(&def, name)];
            assert_eq!(e.lod_scale, Some(Prop::Const(1.0)), "{stem}/{name}");
            assert!(e.bursts.iter().all(|b| b.count == 1), "{stem}/{name}");
        }
        // At half the level of detail each still emits its one particle, while every burst of
        // many (without a jitter on its count) emits half (rounded down).
        let half = Inputs {
            lod: 0.5,
            ..Inputs::default()
        };
        let mut most = vec![0usize; def.emitters.len()];
        let mut full = vec![0usize; def.emitters.len()];
        let mut a = exact(Arc::new(def.clone()), 2);
        let mut b = exact(Arc::new(def.clone()), 2);
        for _ in 0..60 {
            a.update(DT, &half, Affine3A::IDENTITY);
            b.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            for e in 0..def.emitters.len() {
                most[e] = most[e].max(a.live_of(e));
                full[e] = full[e].max(b.live_of(e));
            }
        }
        for (e, emitter) in def.emitters.iter().enumerate() {
            if beam(&def, e) {
                continue;
            }
            if singles(stem).contains(&emitter.name.as_str()) {
                assert_eq!(most[e], 1, "{stem}/{}", emitter.name);
            } else if emitter.bursts.iter().all(|b| b.count_jitter == 0.0)
                && emitter.bursts.len() == 1
            {
                assert_eq!(most[e], full[e] / 2, "{stem}/{}", emitter.name);
            } else {
                assert!(
                    most[e] as f32 <= 0.6 * full[e] as f32,
                    "{stem}/{}: {} of {}",
                    emitter.name,
                    most[e],
                    full[e]
                );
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
            for node in [0.0, 0.05, 0.12, 0.3, 0.5, 0.8, 0.9, 1.0] {
                for strip in [0.0, 0.3, 0.6, 0.9, 1.0] {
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

// spec: SFX-260
#[test]
fn the_colour_control_gives_its_emitters_and_the_light_the_players_colour() {
    let pick = Vec3::new(0.2, 1.0, 0.4);
    for stem in PACK {
        let def = preset(stem);
        let colour = def.controls.iter().find(|c| c.name == "color").unwrap();
        // `ground_slam`'s earth keeps its colours, and so does its lens (no colour of its own).
        let kept: &[&str] = if stem == "ground_slam" {
            &["dust", "chips", "shock_lens"]
        } else {
            &[]
        };
        let mut d = def.clone();
        for (k, v) in ["r", "g", "b"].iter().zip(pick.to_array()) {
            param::set(&mut d, &format!("control.{}.{k}", colour.name), v).unwrap();
        }
        let running = quick::bake(&d).def;
        for (e, ran) in def.emitters.iter().zip(&running.emitters) {
            if kept.contains(&e.name.as_str()) {
                assert_eq!(e.color, ran.color, "{stem}/{}", e.name);
                continue;
            }
            let (before, after) = (colours(&e.color), colours(&ran.color));
            for (b, a) in before.iter().zip(&after) {
                // Its alpha as it was, its colour the picked hue (where it has any).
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
        // The light layer takes the hue too. A light on particles (`dash_blink`'s on its
        // arrival's flash, `ground_slam`'s on its flash) is lit in its own colour times the
        // particle's hue, both of the picked hue: the hue's square.
        let layer = running.lights[0].color.eval(&ctx(1.0, 0.0, 0.0, 0.0));
        assert!(hue_of(layer).abs_diff_eq(pick, 1e-4), "{stem}: {layer}");
        let on_particles = def.lights[0].spread.emitter().is_some();
        assert_eq!(
            on_particles,
            matches!(stem, "dash_blink" | "ground_slam"),
            "{stem}"
        );
        let lit_hue = if on_particles {
            hue_of(pick * pick)
        } else {
            pick
        };
        let mut fx = exact(Arc::new(d), 1);
        let mut lit = false;
        for _ in 0..90 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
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
    }
}

/// The step at which every burst of emitter `e` has fired (and none of its particles died).
fn after_bursts(def: &EffectDef, e: usize) -> usize {
    let last = def.emitters[e]
        .bursts
        .iter()
        .map(|b| b.time)
        .fold(0.0, f32::max);
    (last / DT).ceil() as usize + 2
}

// spec: SFX-260
#[test]
fn the_number_controls_scale_their_emitters_counts() {
    for (stem, control, targets) in [
        (
            "dash_blink",
            "amount",
            &[
                "depart_puff",
                "depart_motes",
                "arrive_motes",
                "arrive_sparks",
            ][..],
        ),
        ("crit_hit", "streaks", &["streaks", "glints"][..]),
        ("ground_slam", "dust", &["dust"][..]),
        ("ground_slam", "chips", &["chips"][..]),
        ("spawn_in", "amount", &["motes", "sparkle"][..]),
        ("death_poof", "amount", &["motes", "puff", "streaks"][..]),
    ] {
        let def = preset(stem);
        let ControlKind::Slider { max, .. } =
            def.controls[def.controls.iter().position(|c| c.name == control).unwrap()].kind
        else {
            panic!("{stem}: {control}")
        };
        assert_eq!(max, 3.0, "{stem}: {control}");
        for intensity in [0.0, 0.5, 1.0] {
            for name in targets {
                let e = index(&def, name);
                let step = after_bursts(&def, e);
                let count = |d: &EffectDef| played(d, 4, &at(intensity), step).live_of(e) as i64;
                let n = count(&def);
                assert!(n > 0, "{stem}/{name}");
                // None at 0; three times (each burst's count rounded down) at 3.
                assert_eq!(count(&with(&def, control, 0.0)), 0, "{stem}/{name}");
                let bursts = def.emitters[e].bursts.len() as i64;
                let most = count(&with(&def, control, 3.0));
                assert!(
                    (most - 3 * n).abs() <= 3 * bursts,
                    "{stem}/{name}: {most} at 3, {n} at 1"
                );
            }
        }
        // At 0 none of them ever holds a particle.
        let none = with(&def, control, 0.0);
        let mut fx = exact(Arc::new(none), 1);
        for _ in 0..120 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            for name in targets {
                assert_eq!(fx.live_of(index(&def, name)), 0, "{stem}/{name}");
            }
        }
    }
}

/// The light's intensity over the first 1.5 s.
fn light_over_time(def: &EffectDef) -> Vec<f32> {
    let mut fx = exact(Arc::new(def.clone()), 1);
    (0..90)
        .map(|_| {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            fx.lights().iter().map(|l| l.intensity).sum()
        })
        .collect()
}

// spec: SFX-260
#[test]
fn the_light_control_scales_the_light() {
    for stem in PACK {
        let def = preset(stem);
        let base = light_over_time(&def);
        assert!(base.iter().any(|&l| l > 1000.0), "{stem}");
        assert!(
            light_over_time(&with(&def, "light", 0.0))
                .iter()
                .all(|&l| l == 0.0)
        );
        for (a, b) in light_over_time(&with(&def, "light", 2.0)).iter().zip(&base) {
            assert!((a - 2.0 * b).abs() <= 1e-3 * b.max(1.0), "{stem}: {a} {b}");
        }
    }
}

// --- dash_blink --------------------------------------------------------------------------------

const BANDS: [&str; 2] = ["trail_glow", "trail_core"];

// spec: SFX-260
#[test]
fn the_dash_runs_from_the_departure_to_its_arrival() {
    let def = preset("dash_blink");
    let follows: Vec<(&str, FollowPoint, u32)> = def
        .emitters
        .iter()
        .flat_map(|e| {
            e.follow
                .iter()
                .map(|f| (e.name.as_str(), f.point, f.target))
        })
        .collect();
    assert_eq!(
        follows,
        [
            ("trail_glow", FollowPoint::BeamEnd, 0),
            ("trail_core", FollowPoint::BeamEnd, 0),
            ("arrive_motes", FollowPoint::Offset, 0),
            ("arrive_motes", FollowPoint::FieldCenter(0), 0),
            ("arrive_flash", FollowPoint::Offset, 0),
            ("arrive_ring", FollowPoint::Offset, 0),
            ("arrive_sparks", FollowPoint::Offset, 0),
        ]
    );
    // (the entity's frame, the target, where the arrival is in the world)
    let frame = somewhere();
    let cases = [
        (Affine3A::IDENTITY, None, 4.0, Vec3::new(0.0, 0.0, 4.0)),
        (Affine3A::IDENTITY, None, 1.5, Vec3::new(0.0, 0.0, 1.5)),
        (
            frame,
            None,
            12.0,
            frame.transform_point3(Vec3::new(0.0, 0.0, 12.0)),
        ),
        (
            frame,
            None,
            20.0,
            frame.transform_point3(Vec3::new(0.0, 0.0, 20.0)),
        ),
        (
            frame,
            Some(Vec3::new(-4.0, 3.0, 1.0)),
            4.0,
            Vec3::new(-4.0, 3.0, 1.0),
        ),
        (
            Affine3A::IDENTITY,
            Some(Vec3::new(9.0, 1.0, -3.0)),
            20.0,
            Vec3::new(9.0, 1.0, -3.0),
        ),
    ];
    for (place, target, distance, arrival) in cases {
        let d = with(&def, "distance", distance);
        let departure = place.transform_point3(Vec3::ZERO);
        let mut fx = exact(Arc::new(d.clone()), 3);
        fx.set_targets([target, None, None, None]);
        let mut flash_seen = false;
        for step in 1..=66 {
            fx.update(DT, &Inputs::default(), place);
            // Both bands run from the departure to the arrival (joints packed from the far end)
            // while they show (until 0.3 s).
            if step <= 18 {
                for band in BANDS {
                    let joints = rows(&fx, &d, band);
                    assert_eq!(joints.len(), 17, "{band}");
                    assert!(joints[0].position.distance(arrival) < 1e-3, "{band}");
                    assert!(joints[16].position.distance(departure) < 1e-3, "{band}");
                }
            }
            // The arrival's flash (with the light on it) and its ring stand at the arrival,
            // born 0.1 s after the start.
            let flash = rows(&fx, &d, "arrive_flash");
            if step <= 18 {
                assert_eq!(
                    flash.is_empty(),
                    (step as f32) * DT < 0.1 - 1e-4,
                    "step {step}"
                );
            }
            for name in ["arrive_flash", "arrive_ring"] {
                for p in rows(&fx, &d, name) {
                    assert!(p.position.distance(arrival) < 1e-3, "{name}");
                }
            }
            if let Some(f) = flash.first() {
                flash_seen = true;
                let light = fx.lights()[0];
                assert!(light.position.distance(f.position) < 1e-4);
                assert!(light.intensity > 0.0);
            }
            // The sparks leave from a sphere of 0.12 around it.
            for p in rows(&fx, &d, "arrive_sparks") {
                if p.age <= DT {
                    assert!(p.position.distance(arrival) < 0.12 + 7.0 * DT * 1.35 + 1e-3);
                }
            }
            // The departure's puffs and motes stay around the departure.
            for name in ["depart_flash", "depart_puff", "depart_motes"] {
                for p in rows(&fx, &d, name) {
                    assert!(p.position.distance(departure) < 1.6, "{name}");
                }
            }
        }
        assert!(flash_seen);
        // The motes gather in to the arrival: from a unit away to a tenth of it.
        let mut fx = exact(Arc::new(d.clone()), 5);
        fx.set_targets([target, None, None, None]);
        let mut first = Vec::new();
        let mut last = Vec::new();
        for _ in 0..12 {
            fx.update(DT, &Inputs::default(), place);
            let motes = rows(&fx, &d, "arrive_motes");
            if first.is_empty() {
                first = motes.iter().map(|p| p.position.distance(arrival)).collect();
            }
            if !motes.is_empty() {
                last = motes.iter().map(|p| p.position.distance(arrival)).collect();
            }
        }
        assert_eq!(first.len(), 18);
        assert!(
            first.iter().all(|&r| (0.8..=1.001).contains(&r)),
            "{first:?}"
        );
        assert!(mean(last.iter().copied()) < 0.2, "{last:?}");
    }
}

// spec: SFX-260
#[test]
fn the_dashs_streak_fades_from_the_departure_toward_the_arrival() {
    let def = preset("dash_blink");
    for band in BANDS {
        let e = &def.emitters[index(&def, band)];
        let alpha = |node: f32, strip: f32| e.color.eval(&ctx(1.0, node, 0.0, strip)).w;
        // Whole on the first frame, its ends faded in.
        assert!(alpha(0.0, 0.5) > 0.4 && alpha(0.0, 0.0) == 0.0 && alpha(0.0, 1.0) == 0.0);
        // Then gone from the departure first: at 0.1 s the departure's half is dimmer than the
        // arrival's, and nothing is left from 0.3 s on.
        for node in [0.06, 0.1] {
            assert!(
                alpha(node, 0.2) < 0.6 * alpha(node, 0.9),
                "{band} at {node}"
            );
        }
        for node in [0.3, 0.5, 1.0] {
            for strip in [0.0, 0.5, 0.9, 1.0] {
                assert_eq!(alpha(node, strip), 0.0, "{band}");
            }
        }
    }
}

// --- crit_hit ----------------------------------------------------------------------------------

// spec: SFX-260
#[test]
fn the_crit_is_small_faces_the_camera_and_flies_out_every_way() {
    let def = preset("crit_hit");
    for e in &def.emitters {
        assert!(
            matches!(
                e.appearance.facing,
                Facing::Camera | Facing::Velocity { .. }
            ),
            "{}",
            e.name
        );
        // Nothing falls.
        assert!(
            e.fields
                .iter()
                .all(|f| matches!(f, bevy_simple_effects::simple_effects::Field::LinearDrag(_)))
        );
    }
    let mut dirs = Vec::new();
    for (intensity, seed) in [0.0, 1.0]
        .into_iter()
        .flat_map(|i| [(i, 7), (i, 8), (i, 9), (i, 10)])
    {
        let mut first = true;
        let mut fx = exact(Arc::new(def.clone()), seed);
        for _ in 0..40 {
            fx.update(DT, &at(intensity), Affine3A::IDENTITY);
            for e in &def.emitters {
                for p in rows(&fx, &def, &e.name) {
                    // Within a unit of the hit, all of it.
                    assert!(p.position.length() < 1.0, "{}: {}", e.name, p.position);
                    assert!(p.size <= 1.6 + 1e-4, "{}", e.name);
                }
            }
            if first {
                first = false;
                dirs.extend(
                    rows(&fx, &def, "streaks")
                        .iter()
                        .map(|p| p.velocity.normalize()),
                );
            }
        }
    }
    // Out every way: over the eight runs the mean of the streaks' directions is short.
    assert!(dirs.len() >= 80);
    let m = dirs.iter().copied().sum::<Vec3>() / dirs.len() as f32;
    assert!(m.length() < 0.25, "{m}");
}

// spec: SFX-260
#[test]
fn the_crits_size_control_scales_the_whole_hit() {
    let def = preset("crit_hit");
    for size in [0.25, 0.5, 2.0, 4.0] {
        let big = with(&def, "size", size);
        for intensity in [0.0, 1.0] {
            let mut a = exact(Arc::new(def.clone()), 9);
            let mut b = exact(Arc::new(big.clone()), 9);
            for _ in 0..30 {
                a.update(DT, &at(intensity), Affine3A::IDENTITY);
                b.update(DT, &at(intensity), Affine3A::IDENTITY);
                for e in &def.emitters {
                    let (pa, pb) = (rows(&a, &def, &e.name), rows(&b, &big, &e.name));
                    assert_eq!(pa.len(), pb.len(), "{}", e.name);
                    for (p, q) in pa.iter().zip(&pb) {
                        let want = p.position * size;
                        assert!(
                            q.position.distance(want) <= 1e-3 * size + 5e-4,
                            "{} at {size}: {} for {want}",
                            e.name,
                            q.position
                        );
                        assert!((q.size - p.size * size).abs() <= 1e-4 * size, "{}", e.name);
                    }
                }
                // A streak's drawn length (its size times 1 + its stretch times its speed) is
                // times the size, not its square.
                let stretch = |d: &EffectDef| match quick::bake(d).def.emitters[index(d, "streaks")]
                    .appearance
                    .facing
                {
                    Facing::Velocity { stretch } => stretch,
                    _ => panic!(),
                };
                for (p, q) in rows(&a, &def, "streaks")
                    .iter()
                    .zip(rows(&b, &big, "streaks"))
                {
                    let len = |r: &ParticleRow, s: f32| r.size * (1.0 + s * r.velocity.length());
                    let (la, lb) = (len(p, stretch(&def)), len(&q, stretch(&big)));
                    assert!((lb - la * size).abs() <= 2e-3 * la * size, "{la} {lb}");
                }
            }
        }
    }
}

// --- ground_slam -------------------------------------------------------------------------------

// spec: SFX-260
#[test]
fn the_slams_rings_lie_on_the_ground_and_reach_the_radius() {
    let def = preset("ground_slam");
    let flat = Facing::Axis {
        normal: Vec3::Y,
        local: true,
    };
    for name in ["ground_glow", "ring", "ring_slow", "shock_lens"] {
        let e = &def.emitters[index(&def, name)];
        assert_eq!(e.appearance.facing, flat, "{name}");
        assert!(e.offset.y > 0.0 && e.offset.y <= 0.05, "{name}");
    }
    for radius in [1.0, 3.0, 8.0] {
        let d = baked(&def, "radius", radius);
        let (ring, slow, lens) = (
            &d.emitters[index(&d, "ring")],
            &d.emitters[index(&d, "ring_slow")],
            &d.emitters[index(&d, "shock_lens")],
        );
        // The ring ends twice the radius across at full strength and 0.6 of that at none,
        // growing all its life; the slow ring follows later and reaches less far.
        let size = |e: &bevy_simple_effects::simple_effects::EmitterDef, i: f32, age: f32| {
            e.size.eval(&ctx(i, 0.0, age, 0.0))
        };
        assert!((size(ring, 1.0, 1.0) - 2.0 * radius).abs() < 1e-4 * radius);
        assert!((size(ring, 0.0, 1.0) - 1.2 * radius).abs() < 1e-4 * radius);
        for i in [0.0, 1.0] {
            let sizes = [0.0, 0.25, 0.5, 0.75, 1.0].map(|age| size(ring, i, age));
            assert!(sizes.windows(2).all(|w| w[1] > w[0]), "{sizes:?}");
            assert!(size(slow, i, 1.0) < size(ring, i, 1.0));
        }
        assert!(slow.bursts[0].time > ring.bursts[0].time);
        // The lens is the ring's twin: born, growing and gone with it, its bending fading out.
        assert_eq!(lens.bursts, ring.bursts);
        assert_eq!(lens.size, ring.size);
        assert_eq!(lens.lifetime, ring.lifetime);
        assert_eq!(lens.appearance.look, "distortion");
        assert_eq!(lens.appearance.param("strength"), Some(0.04));
        assert_eq!(index(&d, "shock_lens"), d.emitters.len() - 1);
        let alphas = [0.0, 0.5, 1.0].map(|age| lens.color.eval(&ctx(1.0, 0.0, age, 0.0)).w);
        assert!(alphas.windows(2).all(|w| w[1] < w[0]) && alphas[2] == 0.0);
    }
    // The light stands on the flash, 0.3 units over the ground.
    let mut fx = exact(Arc::new(def.clone()), 1);
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    assert!(fx.lights()[0].position.distance(Vec3::new(0.0, 0.3, 0.0)) < 1e-4);
}

// spec: SFX-260
#[test]
fn the_slams_chips_bounce_to_rest_and_its_dust_runs_out_low() {
    let def = preset("ground_slam");
    let chips = &def.emitters[index(&def, "chips")];
    assert!(chips.appearance.mesh.is_some());
    let dust = &def.emitters[index(&def, "dust")];
    assert_eq!(
        dust.appearance.blend,
        bevy_simple_effects::simple_effects::Blend::Alpha
    );
    assert!(dust.appearance.lit > 0.0 && dust.appearance.soft > 0.0);
    assert_ne!(dust.appearance.sort, Default::default());
    for intensity in [0.0, 1.0] {
        for seed in [1, 2, 3] {
            let mut fx = exact(Arc::new(def.clone()), seed);
            let mut born = Vec::new();
            for step in 0..130 {
                fx.update(DT, &at(intensity), Affine3A::IDENTITY);
                for p in rows(&fx, &def, "chips") {
                    // Never under the ground; at rest on it near the end of their life.
                    assert!(p.position.y >= 0.03 - 1e-4, "{}", p.position);
                    if p.age > 1.3 {
                        assert!(
                            p.position.y < 0.25,
                            "a chip at {} after {} s",
                            p.position,
                            p.age
                        );
                    }
                }
                let puffs = rows(&fx, &def, "dust");
                if step == 1 {
                    born = puffs.iter().map(|p| off_axis(p.position)).collect();
                }
                for p in puffs {
                    assert!(p.position.y < 1.0, "dust at {}", p.position);
                }
            }
            assert!(born.iter().all(|&r| (0.39..=0.75).contains(&r)), "{born:?}");
        }
    }
    // The dust runs out with the ring (its reach times the radius over 3).
    for radius in [1.0, 3.0, 8.0] {
        let d = with(&def, "radius", radius);
        let fx = played(&d, 2, &Inputs::default(), 60);
        let reach = mean(rows(&fx, &d, "dust").iter().map(|p| off_axis(p.position)));
        assert!(
            reach > 0.45 * radius && reach < 0.8 * radius + 0.5,
            "radius {radius}: the dust is {reach} out after a second"
        );
    }
}

// --- spawn_in and death_poof: the body -----------------------------------------------------------

/// The bodies each is tried on: (height, radius).
const BODIES: [(f32, f32); 4] = [(1.8, 0.35), (3.0, 0.2), (0.5, 2.0), (6.0, 0.1)];

fn on_body(def: &EffectDef, height: f32, radius: f32) -> EffectDef {
    with(&with(def, "height", height), "radius", radius)
}

// spec: SFX-260
#[test]
fn the_body_controls_come_first_and_fit_the_body() {
    for stem in ["spawn_in", "death_poof"] {
        let def = preset(stem);
        let names: Vec<&str> = def
            .controls
            .iter()
            .take(2)
            .map(|c| c.name.as_str())
            .collect();
        assert_eq!(names, ["height", "radius"], "{stem}");
        for (c, (min, max, default)) in def.controls.iter().zip([(0.5, 6.0, 1.8), (0.1, 2.0, 0.35)])
        {
            assert_eq!(
                c.kind,
                ControlKind::Slider {
                    min,
                    max,
                    default,
                    value: default
                },
                "{stem}"
            );
        }
        for (height, radius) in BODIES {
            let d = on_body(&def, height, radius);
            let fx = played(&d, 1, &Inputs::default(), 3);
            // A column from the feet to the head (`shell`, `column`).
            let band = if stem == "spawn_in" {
                "column"
            } else {
                "shell"
            };
            let joints = rows(&fx, &d, band);
            assert_eq!(joints.len(), 9);
            assert!(joints[0].position.distance(Vec3::new(0.0, height, 0.0)) < 1e-4);
            assert!(joints[8].position.length() < 1e-4);
            // The light at the middle of the body.
            let mid = Vec3::new(0.0, height / 2.0, 0.0);
            assert!(fx.lights()[0].position.distance(mid) < 1e-4, "{stem}");
        }
    }
}

// spec: SFX-260
#[test]
fn the_spawn_gathers_into_the_body_and_resolves_at_its_moment() {
    let def = preset("spawn_in");
    for (height, radius) in BODIES {
        let d = on_body(&def, height, radius);
        let motes = index(&d, "motes");
        for seed in [1, 2] {
            let mut fx = exact(Arc::new(d.clone()), seed);
            let mut start = Vec::new();
            let mut end = Vec::new();
            let mut flash_at = None;
            let mut heights = std::collections::BTreeMap::new();
            for step in 1..=60 {
                fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
                let rs = rows(&fx, &d, "motes");
                if step == 1 {
                    assert_eq!(rs.len(), 60);
                    start = rs.iter().map(|p| off_axis(p.position)).collect();
                    // Born on the faces of the box 2.5 radii to each side, the body's height.
                    for p in &rs {
                        let r = 2.5 * radius;
                        let on_side = (p.position.x.abs() - r).abs() < 1e-3
                            || (p.position.z.abs() - r).abs() < 1e-3;
                        let on_cap =
                            p.position.y.abs() < 1e-3 || (p.position.y - height).abs() < 1e-3;
                        assert!(on_side || on_cap, "{}", p.position);
                    }
                }
                // Each keeps its height: drawn in level, never under the feet or over the head.
                for p in &rs {
                    assert!(p.position.y > -1e-3 && p.position.y < height + 1e-3);
                    let y0 = *heights.entry(p.seed).or_insert(p.position.y);
                    assert!((p.position.y - y0).abs() < 1e-4, "{} from {y0}", p.position);
                }
                if step == 47 {
                    end = rs.iter().map(|p| off_axis(p.position)).collect();
                }
                if flash_at.is_none() && !rows(&fx, &d, "flash").is_empty() {
                    flash_at = Some(step as f32 * DT);
                    let f = &rows(&fx, &d, "flash")[0];
                    assert!(f.position.distance(Vec3::new(0.0, height / 2.0, 0.0)) < 1e-4);
                }
            }
            // At 0.78 s less than a quarter of the way is left, every mote within the body's
            // radius of its axis or half a radius of where it began... in short: gathered.
            let (s, e) = (mean(start.iter().copied()), mean(end.iter().copied()));
            assert!(e < 0.25 * s, "height {height}, radius {radius}: {s} -> {e}");
            assert!(
                e < radius.max(0.1) * 1.2,
                "height {height}, radius {radius}: {e}"
            );
            let _ = motes;
            let flash_at = flash_at.unwrap();
            assert!((flash_at - 0.8).abs() < 1.5 * DT, "{flash_at}");
        }
    }
    // The light is brightest as the body resolves.
    let light = light_over_time(&def);
    let brightest = light
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap()
        .0 as f32
        * DT
        + DT;
    assert!((brightest - 0.82).abs() < 0.05, "{brightest}");
    // The ring closes in on the feet.
    let ring = &def.emitters[index(&def, "ring")];
    let sizes = [0.0, 0.25, 0.5, 0.75, 1.0].map(|age| ring.size.eval(&ctx(1.0, 0.0, age, 0.0)));
    assert!(sizes.windows(2).all(|w| w[1] < w[0]), "{sizes:?}");
}

// spec: SFX-260
#[test]
fn the_body_dissolves_outward_and_up_from_where_it_stood() {
    let def = preset("death_poof");
    for (height, radius) in BODIES {
        let d = on_body(&def, height, radius);
        for seed in [1, 2] {
            let mut fx = exact(Arc::new(d.clone()), seed);
            let mut seen = std::collections::BTreeMap::new();
            let mut born_y = Vec::new();
            let mut born_r = Vec::new();
            let mut late_y = Vec::new();
            let mut late_r = Vec::new();
            for _ in 0..120 {
                fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
                for p in rows(&fx, &d, "motes") {
                    if seen.insert(p.seed, ()).is_none() {
                        // Born inside the body's box (within a frame's flight).
                        let slack = 2.0 * DT;
                        assert!(p.position.x.abs() <= radius + slack, "{}", p.position);
                        assert!(p.position.z.abs() <= radius + slack, "{}", p.position);
                        assert!(p.position.y >= -slack && p.position.y <= height + slack);
                        born_y.push(p.position.y);
                        born_r.push(off_axis(p.position));
                    } else if (0.8..0.9).contains(&p.age) {
                        late_y.push(p.position.y);
                        late_r.push(off_axis(p.position));
                    }
                }
            }
            assert_eq!(seen.len(), 90, "height {height}, radius {radius}");
            // They rise on the air and spread out.
            let (y0, y1) = (mean(born_y.iter().copied()), mean(late_y.iter().copied()));
            assert!(y1 > y0 + 0.3, "{y0} -> {y1}");
            let (r0, r1) = (mean(born_r.iter().copied()), mean(late_r.iter().copied()));
            assert!(r1 > r0 + 0.1, "{r0} -> {r1}");
        }
        // The flash, the puff and the streaks at the middle of the body.
        let fx = played(&d, 1, &Inputs::default(), 1);
        let mid = Vec3::new(0.0, height / 2.0, 0.0);
        assert!(rows(&fx, &d, "flash")[0].position.distance(mid) < 1e-4);
        for p in rows(&fx, &d, "streaks") {
            assert!(p.position.distance(mid) < 0.2 + 6.0 * DT * 1.3 + 1e-3);
        }
    }
}

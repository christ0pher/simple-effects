//! EP15's presets, the sci-fi pack (spec docs/spec.md SFX-247): what the five files claim
//! (their form and texts, loops, prewarm and one-shots, pools at every slider's ends, and each
//! preset's own mechanism), on the core's CPU twin.

use bevy_simple_effects::effects;
use bevy_simple_effects::simple_effects::glam::{Affine3A, Quat, Vec3};
use bevy_simple_effects::simple_effects::{
    ControlKind, Ctx, EffectDef, EffectInstance, Facing, Field, FollowPoint, Inputs, MAX_PARAMS,
    MapMode, Motion, ParticleRow, Prop, Shape, Simulation, Space, Strip, gpu, io, param, quick,
};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The pack's presets, by file stem.
const PACK: [&str; 5] = [
    "cloak_shimmer",
    "shield_hit",
    "tractor_beam",
    "vacuum_explosion",
    "warp_tunnel",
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

/// Whether every particle of the emitter is drawn black (its colour's RGB all zero).
fn black(fx: &EffectInstance, def: &EffectDef, name: &str) -> bool {
    let rows = rows(fx, def, name);
    !rows.is_empty() && rows.iter().all(|r| r.color[..3] == [0.0; 3])
}

// spec: SFX-247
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

// spec: SFX-247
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
                        // (The slider does move it: at its largest the running definition
                        // is another one, and back at its default the file's again.)
                        let away = quick::bake(&with(&def, &c.name, max)).def;
                        assert!(
                            max == default
                                || away.emitters != def.emitters
                                || away.lights != def.lights
                                || away.prewarm != def.prewarm,
                            "{stem}: {} at {max} changes nothing",
                            c.name
                        );
                        let back = baked(&with(&def, &c.name, max), &c.name, default);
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

/// Each emitter's live particles.
fn lives(fx: &EffectInstance, def: &EffectDef) -> Vec<usize> {
    (0..def.emitters.len()).map(|e| fx.live_of(e)).collect()
}

// spec: SFX-247
#[test]
fn two_loop_prewarmed_one_is_switched_on_and_two_are_one_shots() {
    // Prewarmed: every emitter holds on the first frame what it holds 10 s later.
    for (stem, prewarm, intensities) in [
        ("warp_tunnel", 5.0, &[0.0, 0.5, 1.0][..]),
        ("cloak_shimmer", 3.5, &[1.0][..]),
    ] {
        let def = preset(stem);
        assert_eq!((def.duration, def.prewarm), (None, prewarm), "{stem}");
        for &intensity in intensities {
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

    // The beam is switched on: its bands at once, the first ring in the first frame, full
    // from 2.5 s on.
    let def = preset("tractor_beam");
    assert_eq!((def.duration, def.prewarm), (None, 0.0));
    let rings = index(&def, "rings");
    let mut fx = played(&def, 1, &Inputs::default(), 1);
    assert_eq!(fx.live_of(rings), 1);
    for band in ["haze", "core"] {
        assert_eq!(fx.batches()[index(&def, band)].count, 13, "{band}");
    }
    for step in 1..600 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        if step >= 150 {
            assert!(
                (5..=6).contains(&fx.live_of(rings)),
                "{} rings at step {step}",
                fx.live_of(rings)
            );
        }
    }

    // The one-shots: every burst within the duration, finished within the stated time and
    // not long before.
    for (stem, duration, not_before, within) in [
        ("vacuum_explosion", 0.5, 3.0, 4.5),
        ("shield_hit", 0.6, 0.7, 1.1),
    ] {
        let def = preset(stem);
        assert_eq!((def.duration, def.prewarm), (Some(duration), 0.0), "{stem}");
        for e in &def.emitters {
            assert_eq!(e.rate, Prop::Const(0.0), "{stem}: {}", e.name);
            assert!(!e.bursts.is_empty(), "{stem}: {}", e.name);
            for b in &e.bursts {
                assert!(
                    b.time < duration && b.repeat.is_none(),
                    "{stem}: {}",
                    e.name
                );
            }
        }
        for intensity in [0.0, 1.0] {
            let mut fx = EffectInstance::new(Arc::new(def.clone()), 3);
            let mut finished = None;
            for step in 1..=600 {
                fx.update(DT, &at(intensity), Affine3A::IDENTITY);
                if fx.is_finished() {
                    finished = Some(step as f32 * DT);
                    break;
                }
            }
            let finished = finished.unwrap_or_else(|| panic!("{stem} never finished"));
            assert!(
                finished > not_before && finished <= within,
                "{stem} finished after {finished} s"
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

/// With every slider at its largest, every slider at its smallest and each slider alone at
/// either end, no emitter's live particles reach its capacity in `seconds`.
fn pools_hold(stem: &str, intensity: f32, seconds: f32) {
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
        let mut fx = EffectInstance::new(Arc::new(at_case), 5);
        for step in 0..(seconds * 60.0) as usize {
            fx.update(DT, &at(intensity), Affine3A::IDENTITY);
            for (e, emitter) in def.emitters.iter().enumerate() {
                assert!(
                    fx.live_of(e) < emitter.capacity as usize,
                    "{stem}, {case}, intensity {intensity}: {} is full ({}) at step {step}",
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

// spec: SFX-247
#[test]
fn the_warp_tunnels_pools_hold_at_every_sliders_ends() {
    pools_hold("warp_tunnel", 1.0, 5.0);
    // The slowest tunnel takes longest to fill: at cruise, over 12 s.
    pools_hold("warp_tunnel", 0.0, 12.0);
}

// spec: SFX-247
#[test]
fn the_warp_tunnel_starts_full_at_any_speed_and_holds_a_jump_to_warp() {
    let def = preset("warp_tunnel");
    let streaks = ["streaks", "fine"].map(|name| index(&def, name));
    // The slowest tunnel (half the speed, no intensity) and the fastest: the first frame holds
    // what the tunnel holds later.
    for (speed, intensity) in [(0.5, 0.0), (1.0, 0.0), (1.0, 1.0), (2.0, 1.0)] {
        let d = with(&def, "speed", speed);
        let mut fx = EffectInstance::new(Arc::new(d), 3);
        fx.update(DT, &at(intensity), Affine3A::IDENTITY);
        let first = streaks.map(|e| fx.live_of(e));
        for _ in 0..900 {
            fx.update(DT, &at(intensity), Affine3A::IDENTITY);
        }
        for (first, e) in first.into_iter().zip(streaks) {
            let later = fx.live_of(e);
            assert!(
                first as f32 >= 0.9 * later as f32 && first as f32 <= 1.1 * later as f32,
                "speed {speed}, intensity {intensity}: {} starts with {first}, holds {later}",
                def.emitters[e].name
            );
        }
    }
    // The jump: a full tunnel at no intensity, then full intensity at once, with the most
    // streaks the `amount` control gives. The slow streaks still in flight and the fast new
    // ones together stay within the pools.
    let most = with_sliders(&def, Some("amount"), |_, max| max);
    for (from, to) in [(0.0, 1.0), (1.0, 0.0)] {
        let mut fx = EffectInstance::new(Arc::new(most.clone()), 3);
        for step in 0..1200 {
            let intensity = if step < 300 { from } else { to };
            fx.update(DT, &at(intensity), Affine3A::IDENTITY);
            for e in streaks {
                assert!(
                    fx.live_of(e) < def.emitters[e].capacity as usize,
                    "{} is full at step {step} going from {from} to {to}",
                    def.emitters[e].name
                );
            }
        }
    }
}

// spec: SFX-247
#[test]
fn the_vacuum_explosions_pools_hold_at_every_sliders_ends() {
    pools_hold("vacuum_explosion", 1.0, 5.0);
}

// spec: SFX-247
#[test]
fn the_tractor_beams_pools_hold_at_every_sliders_ends() {
    pools_hold("tractor_beam", 1.0, 5.0);
    // The bands' joints are no particles: 13 of them, within the capacity.
    let def = preset("tractor_beam");
    let fx = played(
        &with_sliders(&def, None, |_, max| max),
        5,
        &Inputs::default(),
        8,
    );
    for band in ["haze", "core"] {
        let e = index(&def, band);
        assert!(matches!(
            def.emitters[e].strip,
            Strip::Beam { segments: 12, .. }
        ));
        assert_eq!(fx.batches()[e].count, 13, "{band}");
        assert!(def.emitters[e].capacity >= 13, "{band}");
    }
}

// spec: SFX-247
#[test]
fn the_shield_hits_pools_hold_at_every_sliders_ends() {
    pools_hold("shield_hit", 1.0, 5.0);
}

// spec: SFX-247
#[test]
fn the_cloaks_pools_hold_at_every_sliders_ends() {
    pools_hold("cloak_shimmer", 1.0, 5.0);
}

// spec: SFX-247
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
        }
    }
}

// spec: SFX-247
#[test]
fn the_single_quads_stay_at_any_level_of_detail() {
    let half = Inputs {
        lod: 0.5,
        ..Inputs::default()
    };
    // (the preset, its emitters of one quad a burst, an emitter of many and its count)
    for (stem, singles, many, count) in [
        (
            "vacuum_explosion",
            &["flash", "glint", "ring", "core"][..],
            "debris",
            44,
        ),
        (
            "shield_hit",
            &["flash", "glint", "film", "ripple"][..],
            "sparks",
            34,
        ),
        ("tractor_beam", &["rings"][..], "", 0),
    ] {
        let def = preset(stem);
        let mut found: Vec<&str> = def
            .emitters
            .iter()
            .filter(|e| e.lod_scale.is_some())
            .map(|e| e.name.as_str())
            .collect();
        found.sort();
        let mut want = singles.to_vec();
        want.sort();
        assert_eq!(found, want, "{stem}");
        for name in singles {
            let e = &def.emitters[index(&def, name)];
            assert_eq!(e.lod_scale, Some(Prop::Const(1.0)), "{stem}/{name}");
            assert!(e.bursts.iter().all(|b| b.count == 1), "{stem}/{name}");
        }
        // Three updates in: the bursts at 0 (and the ring's, 0.03 s in) have fired.
        let fx = played(&def, 2, &half, 3);
        for name in singles {
            let fired = def.emitters[index(&def, name)]
                .bursts
                .iter()
                .filter(|b| b.time <= 0.05)
                .count();
            assert_eq!(fx.live_of(index(&def, name)), fired, "{stem}/{name}");
            assert!(fired > 0 || *name == "ripple", "{stem}/{name}");
        }
        if !many.is_empty() {
            assert_eq!(fx.live_of(index(&def, many)), count / 2, "{stem}/{many}");
        }
    }
    // The ripple's rings come later: all three still fire at half the level of detail.
    let def = preset("shield_hit");
    let ripple = index(&def, "ripple");
    let mut fx = EffectInstance::new(Arc::new(def), 2);
    let mut most = 0;
    for _ in 0..40 {
        fx.update(DT, &half, Affine3A::IDENTITY);
        most = most.max(fx.live_of(ripple));
    }
    assert_eq!(most, 3);
}

/// A warp emitter's numbers: the push of field 0 over the drag of field 1 at `intensity`.
fn cruise_speed(def: &EffectDef, name: &str, intensity: f32) -> f32 {
    let e = &def.emitters[index(def, name)];
    let Field::Radial {
        strength, approach, ..
    } = &e.fields[0]
    else {
        panic!("{name}: field 0 is the push");
    };
    assert_eq!(*approach, 0.0);
    let Field::LinearDrag(drag) = e.fields[1] else {
        panic!("{name}: field 1 is the drag");
    };
    strength.eval(&ctx(intensity, 0.0, 0.0)) / drag
}

// spec: SFX-247
#[test]
fn the_warp_tunnels_streaks_fly_past_at_the_intensitys_speed() {
    let def = preset("warp_tunnel");
    assert!(def.emitters.iter().all(|e| e.space == Space::Local));
    for name in ["streaks", "fine"] {
        let e = &def.emitters[index(&def, name)];
        let Shape::Disc {
            radius,
            inner_radius,
            ..
        } = e.shape
        else {
            panic!("{name} is born on a disc");
        };
        assert_eq!(e.offset, Vec3::new(0.0, 0.0, -44.0), "{name}");
        let Facing::Velocity { stretch } = e.appearance.facing else {
            panic!("{name} is stretched along its velocity");
        };
        assert!(e.appearance.velocity_axis.world, "{name}");
        let mut counts = Vec::new();
        let mut lengths = Vec::new();
        for (intensity, speed) in [(0.0, 12.0), (0.5, 54.0), (1.0, 96.0)] {
            assert!(close(cruise_speed(&def, name, intensity), speed, 1e-4));
            let mut fx = EffectInstance::new(Arc::new(def.clone()), 4);
            let mut born = 0;
            for _ in 0..240 {
                fx.update(DT, &at(intensity), Affine3A::IDENTITY);
                for r in rows(&fx, &def, name) {
                    // Never far behind the viewer; born on the disc 44 units ahead.
                    assert!(r.position.z <= 8.5, "{name}: {:?}", r.position);
                    if r.age <= DT {
                        let off = r.position.truncate().length();
                        assert!(
                            off >= inner_radius - 1e-3 && off <= radius + 1e-3,
                            "{name}: born {off} from the axis"
                        );
                        // (A birth is spread over its update: up to a step's flight on.)
                        assert!(r.position.z >= -44.0 && r.position.z < -44.0 + 1.5 * speed * DT);
                        born += 1;
                    }
                }
            }
            assert!(born > 100, "{name}: {born} born");
            let rows = rows(&fx, &def, name);
            counts.push(rows.len() as f32);
            // Along +Z, at the intensity's speed on average.
            for r in &rows {
                assert!(
                    r.velocity.normalize().z > 0.9998,
                    "{name}: {:?}",
                    r.velocity
                );
            }
            let flying = mean(rows.iter().map(|r| r.velocity.length()));
            assert!(
                close(flying, speed, 0.06),
                "{name} at intensity {intensity}: {flying} units a second"
            );
            let size = e.size.eval(&ctx(intensity, 0.0, 0.5));
            lengths.push((size, size * (1.0 + stretch * flying)));
        }
        // As many in the tunnel at any intensity; longer, wider and brighter with it.
        for c in &counts {
            assert!(close(*c, counts[2], 0.2), "{name}: {counts:?}");
        }
        assert!(
            lengths
                .windows(2)
                .all(|w| w[1].0 > w[0].0 && w[1].1 > 2.0 * w[0].1)
        );
        if name == "streaks" {
            assert!(lengths[0].1 < 1.0 && lengths[2].1 > 8.0, "{lengths:?}");
            assert!((200.0..330.0).contains(&counts[2]), "{counts:?}");
        } else {
            assert!((500.0..760.0).contains(&counts[2]), "{counts:?}");
        }
        let bright = [0.0, 0.5, 1.0].map(|i| {
            let c = e.color.eval(&ctx(i, 0.0, 0.5));
            c.truncate().max_element() * c.w
        });
        assert!(
            bright.windows(2).all(|w| w[1] > 1.3 * w[0]),
            "{name}: {bright:?}"
        );
    }

    // A jump: the streaks in flight follow the intensity.
    let streaks = index(&def, "streaks");
    let mut fx = played(&def, 4, &at(0.0), 120);
    let cruising: Vec<u32> = fx.batches()[streaks]
        .rows()
        .iter()
        .map(|r| r.seed)
        .collect();
    for _ in 0..30 {
        fx.update(DT, &at(1.0), Affine3A::IDENTITY);
    }
    let still: Vec<f32> = fx.batches()[streaks]
        .rows()
        .iter()
        .filter(|r| r.age > 0.5 && cruising.contains(&r.seed))
        .map(|r| r.velocity.length())
        .collect();
    assert!(still.len() > 20, "{}", still.len());
    assert!(mean(still.iter().copied()) > 0.75 * 96.0);

    // The hoops: none up to intensity 0.35.
    let rings = index(&def, "rings");
    assert_eq!(played(&def, 4, &at(0.35), 600).live_of(rings), 0);
    let mut fx = played(&def, 4, &at(1.0), 1);
    let mut seen = fx.live_of(rings);
    for _ in 0..120 {
        fx.update(DT, &at(1.0), Affine3A::IDENTITY);
        seen = seen.max(fx.live_of(rings));
    }
    assert!((1..=4).contains(&seen), "{seen} hoops");
}

// spec: SFX-247
#[test]
fn the_warp_tunnels_controls_do_what_they_say() {
    let def = preset("warp_tunnel");
    let flying = |d: &EffectDef, intensity: f32| {
        let fx = played(d, 4, &at(intensity), 240);
        let rows = rows(&fx, d, "streaks");
        (
            rows.len() as f32,
            mean(rows.iter().map(|r| r.velocity.length())),
        )
    };
    for intensity in [0.0, 0.5, 1.0] {
        let (count, speed) = flying(&def, intensity);
        for factor in [0.5, 2.0] {
            let d = with(&def, "speed", factor);
            let (c, s) = flying(&d, intensity);
            assert!(
                close(s, factor * speed, 0.06),
                "speed {factor}: {s} for {speed}"
            );
            assert!(
                close(c, count, 0.2),
                "speed {factor}: {c} streaks for {count}"
            );
            assert_eq!(quick::bake(&d).def.prewarm, 5.0 / factor);
        }
        let (c, s) = flying(&with(&def, "amount", 2.0), intensity);
        assert!(close(c, 2.0 * count, 0.2) && close(s, speed, 0.06));
        let (c, _) = flying(&with(&def, "amount", 0.25), intensity);
        assert!(close(c, 0.25 * count, 0.3), "{c} for a quarter of {count}");
    }
    let plain = quick::bake(&def).def;
    let stretch = |d: &EffectDef, name: &str| match d.emitters[index(d, name)].appearance.facing {
        Facing::Velocity { stretch } => stretch,
        _ => panic!("{name} is stretched"),
    };
    let disc = |d: &EffectDef, name: &str| match d.emitters[index(d, name)].shape {
        Shape::Disc {
            radius,
            inner_radius,
            ..
        } => (radius, inner_radius),
        _ => panic!("{name} is born on a disc"),
    };
    for factor in [0.25, 3.0] {
        let long = baked(&def, "length", factor);
        for name in ["streaks", "fine"] {
            assert_eq!(stretch(&long, name), factor * stretch(&plain, name));
        }
    }
    for factor in [0.5, 3.0] {
        let wide = baked(&def, "radius", factor);
        for name in ["streaks", "fine"] {
            let (outer, inner) = disc(&plain, name);
            assert_eq!(disc(&wide, name), (factor * outer, factor * inner));
        }
        let hoop = |d: &EffectDef| d.emitters[index(d, "rings")].size.eval(&ctx(1.0, 0.0, 0.5));
        assert_eq!(hoop(&wide), factor * hoop(&plain));
    }
    // `glow` and `rings` at 0: their emitters draw black; the streaks do not.
    let dark = with(&with(&def, "glow", 0.0), "rings", 0.0);
    let mut fx = played(&dark, 4, &Inputs::default(), 1);
    let mut hoops = false;
    for _ in 0..90 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        for name in ["glow", "core"] {
            assert!(black(&fx, &dark, name), "{name}");
        }
        if fx.live_of(index(&dark, "rings")) > 0 {
            assert!(black(&fx, &dark, "rings"));
            hoops = true;
        }
        assert!(!black(&fx, &dark, "streaks"));
    }
    assert!(hoops);
    // The light follows its control.
    let light = |d: &EffectDef| d.lights[0].intensity.eval(&ctx(1.0, 0.0, 0.0));
    assert_eq!(light(&baked(&def, "light", 3.0)), 3.0 * light(&plain));
    assert_eq!(light(&baked(&def, "light", 0.0)), 0.0);
}

// spec: SFX-247
#[test]
fn nothing_slows_or_falls_in_the_vacuum_explosion() {
    let def = preset("vacuum_explosion");
    assert!(def.emitters.iter().all(|e| e.fields.is_empty()));
    assert!(def.emitters.iter().all(|e| e.space == Space::World));
    let thrown = ["ring_sparks", "gas", "debris", "sparks", "glitter"];
    // Every particle's velocity and place a quarter of a second in.
    let mut fx = played(&def, 9, &Inputs::default(), 15);
    let mut then: BTreeMap<(usize, u32), ParticleRow> = BTreeMap::new();
    for name in thrown {
        let rows = rows(&fx, &def, name);
        assert!(rows.len() >= 44, "{name}: {}", rows.len());
        // Out in every direction: the directions all but cancel (the ring's lie in a plane).
        let sum: Vec3 = rows.iter().map(|r| r.velocity.normalize()).sum();
        assert!(
            (sum / rows.len() as f32).length() < 0.35,
            "{name}: {}",
            sum / rows.len() as f32
        );
        for r in rows {
            then.insert((index(&def, name), r.seed), r);
        }
    }
    // A quarter of a second later: the same velocity, bit for bit, on a straight line.
    for _ in 0..15 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    }
    let mut kept = 0;
    for name in thrown {
        for r in rows(&fx, &def, name) {
            let Some(before) = then.get(&(index(&def, name), r.seed)) else {
                continue;
            };
            assert_eq!(r.velocity, before.velocity, "{name}");
            let straight = before.position + before.velocity * (r.age - before.age);
            assert!(
                r.position.distance(straight) < 1e-3 * (1.0 + r.position.length()),
                "{name}: {:?} for {straight:?}",
                r.position
            );
            kept += 1;
        }
    }
    assert!(kept > 450, "{kept}");
}

// spec: SFX-247
#[test]
fn the_vacuum_explosions_ring_and_its_sparks_run_together() {
    let def = preset("vacuum_explosion");
    let (ring, sparks) = (
        &def.emitters[index(&def, "ring")],
        &def.emitters[index(&def, "ring_sparks")],
    );
    assert_eq!(
        ring.appearance.facing,
        Facing::Axis {
            normal: Vec3::Y,
            local: true
        }
    );
    assert_eq!(ring.bursts.len(), 1);
    assert_eq!(sparks.bursts.len(), 1);
    assert_eq!(ring.bursts[0].time, sparks.bursts[0].time);
    assert_eq!(ring.bursts[0].count, 1);
    // The ring's edge and the sparks have one speed, at any intensity.
    for intensity in [0.0, 0.5, 1.0] {
        let life = ring.lifetime.eval(&ctx(intensity, 0.0, 0.0));
        let size = |age: f32| ring.size.eval(&ctx(intensity, 0.0, age));
        let edge = (size(1.0) - size(0.0)) / 2.0 / life;
        // (A steady speed: half way through its life, half way out.)
        assert!(close(size(0.5), (size(0.0) + size(1.0)) / 2.0, 1e-4));
        let speed = sparks.speed.eval(&ctx(intensity, 0.0, 0.0));
        assert!(
            close(speed, edge, 1e-4),
            "intensity {intensity}: {speed}, {edge}"
        );
        assert!(edge > 11.0 && edge < 22.0);
        // In the picture: the sparks stay near the ring's edge, in its plane.
        let mut fx = EffectInstance::new(Arc::new(def.clone()), 9);
        let mut seen = 0;
        for _ in 0..24 {
            fx.update(DT, &at(intensity), Affine3A::IDENTITY);
            let rings = rows(&fx, &def, "ring");
            let Some(quad) = rings.first() else { continue };
            let radius = quad.size / 2.0;
            for r in rows(&fx, &def, "ring_sparks") {
                assert!(r.position.y.abs() < 1e-3 && r.velocity.y.abs() < 1e-3);
                let out = r.position.length();
                assert!(
                    (out - radius).abs() <= radius / 7.0 + 0.15,
                    "intensity {intensity}: a spark {out} out, the ring {radius}"
                );
                seen += 1;
            }
        }
        assert!(seen > 1000, "{seen}");
    }
    // The light: dark at the start, brightest as the ring is born, dark from 2 s on.
    let light = |intensity: f32, t: f32| def.lights[0].intensity.eval(&ctx(intensity, t, 0.0));
    let at_ring = ring.bursts[0].time;
    for intensity in [0.0, 1.0] {
        assert_eq!(light(intensity, 0.0), 0.0);
        assert_eq!(light(intensity, 2.0), 0.0);
        assert_eq!(light(intensity, 3.0), 0.0);
        for k in 0..=200 {
            let t = k as f32 * 0.01;
            assert!(light(intensity, t) <= light(intensity, at_ring));
        }
    }
    assert!(close(light(0.0, at_ring), 0.35 * light(1.0, at_ring), 1e-4));
}

// spec: SFX-247
#[test]
fn the_vacuum_explosions_controls_do_what_they_say() {
    let def = preset("vacuum_explosion");
    let thrown = ["ring_sparks", "gas", "debris", "sparks", "glitter"];
    let shot = |d: &EffectDef, intensity: f32| played(d, 9, &at(intensity), 12);
    let plain = shot(&def, 1.0);
    // `size` at 2: every particle twice as fast and twice as large; intensity 0: 0.55 of the
    // speed. The same seed draws the same particles, so each is compared with itself.
    let big = shot(&with(&def, "size", 2.0), 1.0);
    let weak = shot(&def, 0.0);
    for name in thrown {
        let (a, b, c) = (
            rows(&plain, &def, name),
            rows(&big, &def, name),
            rows(&weak, &def, name),
        );
        assert!(
            a.len() == b.len() && a.len() == c.len() && !a.is_empty(),
            "{name}"
        );
        for ((a, b), c) in a.iter().zip(&b).zip(&c) {
            assert!(b.velocity.distance(a.velocity * 2.0) < 1e-3 * a.velocity.length());
            assert!(close(b.size, 2.0 * a.size, 1e-4), "{name}");
            assert!(c.velocity.distance(a.velocity * 0.55) < 1e-3 * a.velocity.length());
        }
    }
    for name in ["flash", "glint", "ring", "core"] {
        let (a, b) = (rows(&plain, &def, name), rows(&big, &def, name));
        assert_eq!((a.len(), b.len()), (1, 1), "{name}");
        assert!(close(b[0].size, 2.0 * a[0].size, 1e-4), "{name}");
    }
    // A streak is as many times as long as the blast is large, not its square: its length is
    // size · (1 + stretch · speed), and `size` divides the stretch a unit of speed.
    let stretch = |d: &EffectDef, name: &str| match quick::bake(d).def.emitters[index(d, name)]
        .appearance
        .facing
    {
        Facing::Velocity { stretch } => stretch,
        other => panic!("{name}: {other:?}"),
    };
    let length = |r: &ParticleRow, stretch: f32| r.size * (1.0 + stretch * r.velocity.length());
    for scale in [0.25, 2.0, 4.0] {
        let scaled = with(&def, "size", scale);
        let fx = shot(&scaled, 1.0);
        for name in ["ring_sparks", "sparks"] {
            let (a, b) = (rows(&plain, &def, name), rows(&fx, &def, name));
            assert!(a.len() == b.len() && !a.is_empty(), "{name}");
            for (a, b) in a.iter().zip(&b) {
                let (was, is) = (
                    length(a, stretch(&def, name)),
                    length(b, stretch(&scaled, name)),
                );
                assert!(
                    close(is, scale * was, 1e-3),
                    "{name} at {scale}: {was} to {is}"
                );
            }
        }
    }
    // The amounts.
    for (control, emitters) in [
        ("debris", &["debris"][..]),
        ("sparks", &["sparks", "glitter"][..]),
    ] {
        let none = shot(&with(&def, control, 0.0), 1.0);
        let most = shot(&with(&def, control, 3.0), 1.0);
        for name in emitters {
            let e = index(&def, name);
            assert_eq!(none.live_of(e), 0, "{name}");
            assert_eq!(most.live_of(e), 3 * plain.live_of(e), "{name}");
            assert!(plain.live_of(e) >= 44, "{name}");
        }
    }
    // No ring: both of its emitters draw black, the rest does not.
    let d = with(&def, "ring", 0.0);
    let fx = shot(&d, 1.0);
    assert!(black(&fx, &d, "ring") && black(&fx, &d, "ring_sparks"));
    assert!(!black(&fx, &d, "sparks") && !black(&plain, &def, "ring"));
    let light = |d: &EffectDef| d.lights[0].intensity.eval(&ctx(1.0, 0.03, 0.0));
    assert_eq!(light(&baked(&def, "light", 0.0)), 0.0);
    assert_eq!(light(&baked(&def, "light", 3.0)), 3.0 * light(&def));
}

/// A place and a turn for an entity, to show that a result does not depend on them.
fn somewhere() -> Affine3A {
    Affine3A::from_rotation_translation(
        Quat::from_euler(
            bevy_simple_effects::simple_effects::glam::EulerRot::XYZ,
            0.7,
            -1.1,
            0.4,
        ),
        Vec3::new(3.0, -2.0, 5.0),
    )
}

/// The tractor beam's first ring over its life, step by step, with the entity at `frame` and
/// target 0 at `target`: (its age, the share of the way to the source it has left, its
/// distance off the straight line as a share of the beam's length, its size).
fn ring_path(def: &EffectDef, frame: Affine3A, target: Option<Vec3>) -> Vec<(f32, f32, f32, f32)> {
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 1);
    fx.set_targets([target, None, None, None]);
    let source = frame.transform_point3(Vec3::ZERO);
    let far = target.unwrap_or(frame.transform_point3(Vec3::new(0.0, 0.0, 6.0)));
    let length = far.distance(source);
    let along = (far - source) / length;
    let mut path: Vec<(f32, f32, f32, f32)> = Vec::new();
    loop {
        fx.update(DT, &Inputs::default(), frame);
        // The oldest ring is the first: the one born in the first update.
        let Some(first) = rows(&fx, def, "rings").into_iter().next() else {
            panic!("no ring");
        };
        if path.last().is_some_and(|p| first.age < p.0) {
            return path;
        }
        let from_source = first.position - source;
        let on = from_source.dot(along);
        path.push((
            first.age,
            on / length,
            (from_source - along * on).length() / length,
            first.size,
        ));
    }
}

/// The share of the way left at `age` on a ring's path (between its steps).
fn left_at(path: &[(f32, f32, f32, f32)], age: f32) -> f32 {
    let k = path.partition_point(|p| p.0 < age).clamp(1, path.len() - 1);
    let (a, b) = (path[k - 1], path[k]);
    a.1 + (b.1 - a.1) * (age - a.0) / (b.0 - a.0)
}

/// How many rings are on the beam after 6 s.
fn rings_on(def: &EffectDef) -> usize {
    played(def, 1, &Inputs::default(), 360).live_of(index(def, "rings"))
}

// spec: SFX-247
#[test]
fn the_tractor_beam_runs_to_its_target_and_its_rings_travel_to_the_source() {
    let def = preset("tractor_beam");
    assert!(def.description.contains("EffectTargets"));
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
            ("haze", FollowPoint::BeamEnd, 0),
            ("core", FollowPoint::BeamEnd, 0),
            ("rings", FollowPoint::Offset, 0),
            ("stream", FollowPoint::Offset, 0),
            ("motes", FollowPoint::Offset, 0),
            ("motes", FollowPoint::FieldCenter(0), 0),
            ("motes", FollowPoint::FieldCenter(1), 0),
            ("grip", FollowPoint::Offset, 0),
        ]
    );
    assert_eq!(
        def.emitters[index(&def, "rings")].appearance.facing,
        Facing::Perp {
            viewing_angle_fade: 0.0
        }
    );

    // Without a target: 6 units along +Z, or where `length` puts it.
    for (length, d) in [
        (6.0, def.clone()),
        (12.0, with(&def, "length", 12.0)),
        (2.0, with(&def, "length", 2.0)),
    ] {
        let fx = played(&d, 1, &Inputs::default(), 120);
        let far = Vec3::new(0.0, 0.0, length);
        for band in ["haze", "core"] {
            // A beam's joints are packed from its far end back to the emitter.
            let joints = rows(&fx, &d, band);
            assert!(joints[0].position.distance(far) < 1e-4, "{band}");
            assert!(joints[12].position.length() < 1e-4, "{band}");
        }
        for name in ["stream", "grip"] {
            let newest = rows(&fx, &d, name)
                .into_iter()
                .min_by(|a, b| a.age.total_cmp(&b.age));
            let born = newest.unwrap().position.distance(far);
            assert!(
                born < 0.8,
                "{name} is born {born} from the far end at length {length}"
            );
        }
        let lights = fx.lights();
        assert_eq!(lights.len(), 2);
        assert!(lights[0].position.length() < 1e-4);
        assert!(
            lights[1].position.distance(far) < 0.2,
            "{:?}",
            lights[1].position
        );
    }

    // With a target: from the entity's origin to it, wherever the entity is and however turned.
    let frame = somewhere();
    let source = frame.transform_point3(Vec3::ZERO);
    for target in [Vec3::new(-4.0, 3.0, 1.0), Vec3::new(9.0, 8.0, -3.0)] {
        let mut fx = EffectInstance::new(Arc::new(def.clone()), 1);
        fx.set_targets([Some(target), None, None, None]);
        for _ in 0..240 {
            fx.update(DT, &Inputs::default(), frame);
        }
        let length = target.distance(source);
        let along = (target - source) / length;
        for band in ["haze", "core"] {
            let joints = rows(&fx, &def, band);
            assert_eq!(joints.len(), 13);
            assert!(joints[0].position.distance(target) < 1e-3, "{band}");
            assert!(joints[12].position.distance(source) < 1e-3, "{band}");
            // The thread sways a little; the body is straight.
            let sway = if band == "core" { 0.08 } else { 1e-3 };
            for j in &joints {
                let from = j.position - source;
                assert!((from - along * from.dot(along)).length() < sway, "{band}");
            }
        }
        // The rings lie across the beam: they move along it.
        for r in rows(&fx, &def, "rings").iter().filter(|r| r.age > 0.1) {
            assert!(
                r.velocity.normalize().dot(-along) > 0.9999,
                "{:?}",
                r.velocity
            );
        }
        // The motes: born within their shell around the target, nearer the older.
        let motes = rows(&fx, &def, "motes");
        assert!(motes.len() > 50);
        let out = |r: &ParticleRow| r.position.distance(target);
        assert!(motes.iter().all(|r| out(r) <= 1.85));
        assert!(
            motes
                .iter()
                .filter(|r| r.age <= DT)
                .all(|r| out(r) <= 1.8 + 1e-3)
        );
        let young = mean(motes.iter().filter(|r| r.age_norm < 0.3).map(out));
        let old = mean(motes.iter().filter(|r| r.age_norm > 0.7).map(out));
        assert!(young > 1.0 && old < 0.5 * young, "young {young}, old {old}");
        // The stream closes in on the source.
        let stream = rows(&fx, &def, "stream");
        let from_source = |r: &ParticleRow| r.position.distance(source) / length;
        assert!(mean(stream.iter().filter(|r| r.age_norm > 0.8).map(from_source)) < 0.2);
        // One light at the source, one at the target.
        let lights = fx.lights();
        assert!(lights[0].position.distance(source) < 1e-3);
        assert!(lights[1].position.distance(target) < 0.2);
    }

    // The rings' way is a share of the beam's length: the same on a beam of 6 and of 15 units.
    let short = ring_path(&def, Affine3A::IDENTITY, None);
    let long = ring_path(&def, frame, Some(source + Vec3::new(9.0, -12.0, 0.0)));
    assert!((5..=6).contains(&rings_on(&def)));
    assert_eq!(short.len(), long.len());
    assert!(
        short.len() > 140,
        "a ring lives 2.4 s: {} steps",
        short.len()
    );
    let haze = &def.emitters[index(&def, "haze")];
    for (a, b) in short.iter().zip(&long) {
        assert!((a.0 - b.0).abs() < 1e-3);
        assert!((a.1 - b.1).abs() < 0.01, "{a:?} {b:?}");
        assert!(a.2 < 1e-3 && b.2 < 1e-3, "off the line: {a:?} {b:?}");
        assert_eq!(a.3, b.3);
        // A ring is a quarter wider than the body where it is.
        let body = haze.size.eval(&Ctx {
            strip: a.1,
            ..ctx(1.0, 0.0, 0.0)
        });
        assert!(
            close(a.3, 1.25 * body, 0.05),
            "a ring of {} on a body of {body} at age {}",
            a.3,
            a.0
        );
    }
    // From rest at the far end toward the source, ever nearer.
    assert!(short[0].1 > 0.99);
    assert!(short.windows(2).all(|w| w[1].1 < w[0].1));
    let left = |age: f32| left_at(&short, age);
    assert!(left(0.55) < 0.7 && left(0.55) > 0.5, "{}", left(0.55));
    assert!(left(1.0) < 0.4 && left(1.0) > 0.25, "{}", left(1.0));
    assert!(left(2.35) < 0.06, "{}", left(2.35));
}

// spec: SFX-247
#[test]
fn the_tractor_beams_rings_stream_and_motes_ride_along_with_a_moving_projector() {
    let def = preset("tractor_beam");
    // The projector flies across its beam at 3 units a second, turning slowly, and what it
    // holds flies along with it: with a target (riding along) and without.
    let velocity = Vec3::new(3.0, 0.5, 0.0);
    let hold = Vec3::new(0.0, 2.0, 5.0);
    for target in [None, Some(hold)] {
        let mut fx = EffectInstance::new(Arc::new(def.clone()), 1);
        let (mut rings, mut streaks, mut motes) = (0, 0, 0);
        for step in 0..300 {
            let t = step as f32 * DT;
            let frame =
                Affine3A::from_rotation_translation(Quat::from_rotation_y(0.2 * t), velocity * t);
            let source = frame.transform_point3(Vec3::ZERO);
            // What it holds stays where it is for the projector: a point of its own frame.
            let far = frame.transform_point3(target.unwrap_or(Vec3::new(0.0, 0.0, 6.0)));
            fx.set_targets([target.map(|_| far), None, None, None]);
            fx.update(DT, &Inputs::default(), frame);
            let length = far.distance(source);
            let along = (far - source) / length;
            let off = |p: Vec3| {
                let from = p - source;
                (from - along * from.dot(along)).length()
            };
            // A ring is on the beam's line all its life.
            for r in rows(&fx, &def, "rings") {
                assert!(
                    off(r.position) < 1e-3 * length,
                    "a ring {} off the beam at {t} s (age {})",
                    off(r.position),
                    r.age
                );
                rings += 1;
            }
            // The stream is born in a ball of 0.75 around the far end and closes in on the
            // source: never further off the line than it was born.
            for r in rows(&fx, &def, "stream") {
                assert!(
                    off(r.position) < 0.76,
                    "a streak {} off the beam at {t} s (age {})",
                    off(r.position),
                    r.age
                );
                streaks += 1;
            }
            // The motes are born within 1.8 of the far end and drawn in to it.
            for r in rows(&fx, &def, "motes") {
                let out = r.position.distance(far);
                assert!(out < 1.85, "a mote {out} from the far end at {t} s");
                motes += 1;
            }
        }
        assert!(rings > 1000 && streaks > 5000 && motes > 5000);
    }
}

// spec: SFX-247
#[test]
fn the_tractor_beams_controls_do_what_they_say() {
    let def = preset("tractor_beam");
    let plain = ring_path(&def, Affine3A::IDENTITY, None);
    // `pull`: the same path in that much less time, as many rings on the beam.
    for pull in [0.4, 2.0, 2.5] {
        let d = with(&def, "pull", pull);
        let path = ring_path(&d, Affine3A::IDENTITY, None);
        assert!(
            close(path.len() as f32, plain.len() as f32 / pull, 0.03),
            "pull {pull}"
        );
        for p in path.iter().skip(1) {
            let same = left_at(&plain, p.0 * pull);
            assert!(
                (p.1 - same).abs() < 0.03,
                "pull {pull}: {} for {same} at {}",
                p.1,
                p.0
            );
        }
        assert!(
            (rings_on(&d) as i32 - rings_on(&def) as i32).abs() <= 1,
            "pull {pull}"
        );
    }
    // `rings`: three times as many, or one or two.
    assert!((15..=17).contains(&rings_on(&with(&def, "rings", 3.0))));
    assert!((1..=2).contains(&rings_on(&with(&def, "rings", 0.25))));
    // `motes` at 0: neither motes nor the stream; at 2 twice as many.
    let live = |d: &EffectDef, name: &str| {
        played(d, 1, &Inputs::default(), 600).live_of(index(d, name)) as f32
    };
    for name in ["motes", "stream"] {
        assert_eq!(live(&with(&def, "motes", 0.0), name), 0.0);
        assert!(close(
            live(&with(&def, "motes", 2.0), name),
            2.0 * live(&def, name),
            0.2
        ));
        // As many on the beam at any pull.
        for pull in [0.4, 2.5] {
            assert!(
                close(
                    live(&with(&def, "pull", pull), name),
                    live(&def, name),
                    0.25
                ),
                "{name}"
            );
        }
    }
    // `width` at 2: the bands, the rings and the glow twice as wide, the stream's ball too.
    let (plain, wide) = (quick::bake(&def).def, baked(&def, "width", 2.0));
    for name in ["haze", "core", "rings", "grip"] {
        for age in [0.0, 0.5, 1.0] {
            let size = |d: &EffectDef| {
                d.emitters[index(d, name)].size.eval(&Ctx {
                    strip: age,
                    ..ctx(1.0, 0.0, age)
                })
            };
            assert_eq!(size(&wide), 2.0 * size(&plain), "{name}");
        }
    }
    let ball = |d: &EffectDef| match d.emitters[index(d, "stream")].shape {
        Shape::Sphere { radius, .. } => radius,
        _ => panic!("the stream is born in a ball"),
    };
    assert_eq!(ball(&wide), 2.0 * ball(&plain));
    // Brighter with the intensity, and the lights follow their control.
    for name in ["haze", "core", "rings", "stream", "motes", "grip", "source"] {
        let e = &def.emitters[index(&def, name)];
        let alpha = |i: f32| {
            e.color
                .eval(&Ctx {
                    strip: 0.5,
                    ..ctx(i, 0.0, 0.4)
                })
                .w
        };
        assert!(alpha(1.0) > 2.0 * alpha(0.0) && alpha(0.0) > 0.0, "{name}");
    }
    for k in 0..2 {
        let light = |d: &EffectDef| d.lights[k].intensity.eval(&ctx(1.0, 0.0, 0.0));
        assert_eq!(light(&baked(&def, "light", 3.0)), 3.0 * light(&plain));
        assert_eq!(light(&baked(&def, "light", 0.0)), 0.0);
    }
}

/// The shield hit's numbers as an instance runs them: (the sphere's radius, the distance of
/// its centre behind the hit, the ring's edge speed, its lifetime, its fall, the wave's rate
/// and its bands per unit, the rings' burst times).
struct Ripple {
    radius: f32,
    behind: f32,
    edge: f32,
    life: f32,
    fall: f32,
    rate: f32,
    radial: f32,
    bursts: Vec<f32>,
}

fn ripple_of(d: &EffectDef) -> Ripple {
    let (cap, ripple) = (
        &d.emitters[index(d, "cap")],
        &d.emitters[index(d, "ripple")],
    );
    let Shape::Cone {
        radius: disc,
        min_distance,
        max_distance,
        ..
    } = cap.shape
    else {
        panic!("the cap is a cone's shell");
    };
    assert_eq!((disc, min_distance), (0.0, max_distance));
    let Field::Gravity(fall) = ripple.fields[0] else {
        panic!("the ripple's field 0 is its fall");
    };
    assert_eq!(
        (fall.x, fall.z, cap.offset.x, cap.offset.z),
        (0.0, 0.0, 0.0, 0.0)
    );
    let life = ripple.lifetime.eval(&ctx(1.0, 0.0, 0.0));
    let size = |age: f32| ripple.size.eval(&ctx(1.0, 0.0, age));
    assert_eq!(size(0.0), 0.0);
    assert!(close(size(0.5), size(1.0) / 2.0, 1e-5));
    Ripple {
        radius: max_distance,
        behind: -cap.offset.y,
        edge: size(1.0) / 2.0 / life,
        life,
        fall: -fall.y,
        rate: cap.wave.rate,
        radial: cap.wave.radial,
        bursts: ripple.bursts.iter().map(|b| b.time).collect(),
    }
}

// spec: SFX-247
#[test]
fn the_shield_hits_ripple_lines_up_on_a_sphere_of_any_radius() {
    let def = preset("shield_hit");
    // No target: the hit is the entity's place, its +Y the shield's normal.
    assert!(def.emitters.iter().all(|e| e.follow.is_empty()));
    for (name, space) in [
        ("flash", Space::Local),
        ("glint", Space::Local),
        ("film", Space::Local),
        ("ripple", Space::Local),
        ("cap", Space::Local),
        ("sparks", Space::World),
    ] {
        assert_eq!(def.emitters[index(&def, name)].space, space, "{name}");
    }
    for name in ["film", "ripple"] {
        assert_eq!(
            def.emitters[index(&def, name)].appearance.facing,
            Facing::Axis {
                normal: Vec3::Y,
                local: true
            },
            "{name}"
        );
    }
    let cap = &def.emitters[index(&def, "cap")];
    assert_eq!((cap.wave.center, cap.wave.axis), (Vec3::ZERO, Vec3::Y));
    for radius in [0.5, 1.2, 4.0, 12.0] {
        let d = baked(&def, "radius", radius);
        let r = ripple_of(&d);
        assert_eq!((r.radius, r.behind), (radius, radius));
        // The rings are born as the wave's fronts leave the hit, grow at the fronts' speed
        // and fall as the sphere curves away under them.
        let fronts: Vec<f32> = (0..3).map(|n| (n as f32 + 0.5) / r.rate).collect();
        assert_eq!(r.bursts.len(), 3);
        for (b, f) in r.bursts.iter().zip(&fronts) {
            assert!((b - f).abs() < 1e-5, "{:?} for {fronts:?}", r.bursts);
        }
        assert!(close(r.edge, r.rate / r.radial, 1e-4), "radius {radius}");
        assert!(
            close(r.fall, r.edge * r.edge / radius, 1e-4),
            "radius {radius}"
        );
        // The same share of any sphere in the same time: out to 0.6 of the radius.
        assert!(close(r.edge * r.life, 0.6 * radius, 1e-4));
        assert_eq!(r.life, 0.45);
        // In the picture, wherever the entity stands and however it is turned.
        let frame = somewhere();
        let (hit, normal) = (
            frame.transform_point3(Vec3::ZERO),
            frame.transform_vector3(Vec3::Y),
        );
        let centre = hit - normal * radius;
        let mut fx = EffectInstance::new(Arc::new(with(&def, "radius", radius)), 7);
        let mut rings = 0;
        for step in 1..=60 {
            fx.update(DT, &Inputs::default(), frame);
            if step == 1 {
                let points = rows(&fx, &def, "cap");
                assert_eq!(points.len(), 700);
                let angle = |p: &ParticleRow| (p.position - centre).normalize().dot(normal).acos();
                for p in &points {
                    assert!(close(p.position.distance(centre), radius, 1e-3));
                    assert!(angle(p) <= 0.75 + 1e-3);
                }
                // Denser toward the hit: the inner half of the angle is a quarter of the
                // cap's area and holds far more than a quarter of the points.
                let inner = points.iter().filter(|p| angle(p) < 0.375).count();
                assert!(inner > 280, "{inner} of 700 in the inner half");
                let sparks = rows(&fx, &def, "sparks");
                assert_eq!(sparks.len(), 34);
                assert!(sparks.iter().all(|s| s.velocity.dot(normal) > 0.0));
            }
            for ring in rows(&fx, &def, "ripple") {
                let middle = ring.position - centre;
                // On the normal through the hit, its edge on the sphere.
                assert!(middle.cross(normal).length() < 1e-3 * radius);
                let edge = middle.length().hypot(ring.size / 2.0);
                assert!(
                    close(edge, radius, 0.02),
                    "radius {radius}: a ring's edge {edge} from the centre at age {}",
                    ring.age
                );
                rings += 1;
            }
        }
        assert!(rings > 60, "{rings}");
    }
}

// spec: SFX-247
#[test]
fn the_shield_hits_fronts_flash_and_its_controls_do_what_they_say() {
    let def = preset("shield_hit");
    let r = ripple_of(&def);
    // 0.4 s in: the points on a front against those half way between two.
    let fx = played(&def, 7, &Inputs::default(), 24);
    let t = 24.0 * DT;
    let (mut on, mut between) = (Vec::new(), Vec::new());
    for p in rows(&fx, &def, "cap") {
        let out = p.position.x.hypot(p.position.z);
        // The wave's phase there: a front at a half.
        let phase = (r.rate * t - r.radial * out).rem_euclid(1.0);
        let bright = p.color[..3].iter().copied().fold(0.0, f32::max) * p.color[3];
        if (phase - 0.5).abs() < 0.06 {
            on.push(bright);
        } else if !(0.25..=0.75).contains(&phase) {
            between.push(bright);
        }
    }
    assert!(
        on.len() > 30 && between.len() > 100,
        "{} on, {} between",
        on.len(),
        between.len()
    );
    let (on, between) = (mean(on), mean(between));
    assert!(on > 5.0 * between, "{on} on a front, {between} between two");

    // `ripples` at 0: the ripple's three emitters draw black, the flash does not.
    let d = with(&def, "ripples", 0.0);
    let mut fx = EffectInstance::new(Arc::new(d.clone()), 7);
    let mut seen = [false; 3];
    for step in 0..40 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        for (k, name) in ["ripple", "cap", "film"].into_iter().enumerate() {
            if fx.live_of(index(&d, name)) > 0 {
                assert!(black(&fx, &d, name), "{name}");
                seen[k] = true;
            }
        }
        if step == 0 {
            assert!(!black(&fx, &d, "flash"));
        }
    }
    assert_eq!(seen, [true; 3]);
    // The sparks' number.
    let sparks = |v: f32| {
        played(&with(&def, "sparks", v), 7, &Inputs::default(), 1).live_of(index(&def, "sparks"))
    };
    assert_eq!((sparks(0.0), sparks(1.0), sparks(3.0)), (0, 34, 102));
    // The intensity: a weaker hit is dimmer and its flash smaller; its shape and timing stay.
    for name in ["flash", "film", "ripple", "cap"] {
        let e = &def.emitters[index(&def, name)];
        let alpha = |i: f32| e.color.eval(&ctx(i, 0.0, 0.3)).w;
        assert!(close(alpha(0.0), 0.4 * alpha(1.0), 1e-4), "{name}");
    }
    for name in ["flash", "glint"] {
        let e = &def.emitters[index(&def, name)];
        let size = |i: f32| e.size.eval(&ctx(i, 0.0, 1.0));
        assert!(close(size(0.0), 0.6 * size(1.0), 1e-4), "{name}");
    }
    let ripple = &def.emitters[index(&def, "ripple")];
    assert_eq!(
        ripple.size.eval(&ctx(0.0, 0.0, 0.7)),
        ripple.size.eval(&ctx(1.0, 0.0, 0.7))
    );
    let light = |d: &EffectDef, i: f32| d.lights[0].intensity.eval(&ctx(i, 0.02, 0.0));
    assert!(close(light(&def, 0.0), 0.4 * light(&def, 1.0), 1e-4));
    assert_eq!(
        light(&baked(&def, "light", 3.0), 1.0),
        3.0 * light(&def, 1.0)
    );
    assert_eq!(light(&baked(&def, "light", 0.0), 1.0), 0.0);
    assert_eq!(def.lights[0].intensity.eval(&ctx(1.0, 0.4, 0.0)), 0.0);
}

// spec: SFX-247
#[test]
fn the_cloak_bends_at_any_intensity_and_shimmers_with_it() {
    let def = preset("cloak_shimmer");
    assert!(def.emitters.iter().all(|e| e.space == Space::Local));
    assert!(def.lights.is_empty());
    // The bending emitter: the last, the distortion look, subtle, on one control.
    let bend = def.emitters.last().unwrap();
    assert_eq!(bend.name, "bend");
    assert_eq!(bend.appearance.look, "distortion");
    let looks: Vec<&str> = def
        .emitters
        .iter()
        .map(|e| e.appearance.look.as_str())
        .collect();
    assert_eq!(looks.iter().filter(|l| **l == "distortion").count(), 1);
    let strength = bend.appearance.param("strength").unwrap();
    assert!(strength > 0.0 && strength <= 0.05);
    let control = def.controls.iter().find(|c| c.name == "bend").unwrap();
    assert_eq!(
        control.kind,
        ControlKind::Slider {
            min: 0.0,
            max: 2.0,
            default: 1.0,
            value: 1.0
        }
    );
    assert_eq!(control.targets.len(), 1);
    assert_eq!(
        (control.targets[0].path.as_str(), control.targets[0].mode),
        ("bend.look.strength", MapMode::Multiply)
    );
    let bent = |v: f32| {
        baked(&def, "bend", v)
            .emitters
            .last()
            .unwrap()
            .appearance
            .param("strength")
    };
    assert_eq!((bent(0.0), bent(2.0)), (Some(0.0), Some(2.0 * strength)));
    // Its alpha (how much it bends) fades in and out over each particle's life.
    assert_eq!(bend.color.eval(&ctx(0.0, 0.0, 0.0)).w, 0.0);
    assert_eq!(bend.color.eval(&ctx(0.0, 0.0, 1.0)).w, 0.0);
    assert_eq!(bend.color.eval(&ctx(0.0, 0.0, 0.5)).w, 1.0);

    // Fully cloaked: nothing but the bending, which is the same at any intensity.
    let last = def.emitters.len() - 1;
    let mut dark = EffectInstance::new(Arc::new(def.clone()), 6);
    let mut lit = EffectInstance::new(Arc::new(def.clone()), 6);
    for step in 0..300 {
        dark.update(DT, &at(0.0), Affine3A::IDENTITY);
        lit.update(DT, &at(1.0), Affine3A::IDENTITY);
        for e in 0..last {
            assert_eq!(
                dark.live_of(e),
                0,
                "{} at step {step}",
                def.emitters[e].name
            );
        }
        let (a, b) = (&dark.batches()[last], &lit.batches()[last]);
        // Five a second, each for 1.92 to 2.88 s.
        assert!((9..=15).contains(&a.count), "{} bending", a.count);
        assert_eq!(a.count, b.count);
        assert!(
            a.data
                .iter()
                .zip(&b.data)
                .all(|(p, q)| p.to_bits() == q.to_bits())
        );
    }

    // The shimmer at full intensity. Its points and glints move by their drag's exact
    // solution, so where they come to rest does not depend on the frame rate.
    for name in ["sheen", "glints"] {
        assert_eq!(
            def.emitters[index(&def, name)].motion,
            Motion::Closed,
            "{name}"
        );
    }
    let fx = lit;
    let from_axis = |r: &ParticleRow| r.position.x.hypot(r.position.z);
    let sheen = rows(&fx, &def, "sheen");
    assert!(sheen.len() > 250, "{}", sheen.len());
    for r in sheen.iter().filter(|r| r.age > 1.0) {
        assert!((0.28..=0.66).contains(&from_axis(r)), "{}", from_axis(r));
        assert!(r.position.y.abs() <= 0.76, "{}", r.position.y);
    }
    let rings = rows(&fx, &def, "rings");
    assert!((3..=5).contains(&rings.len()), "{}", rings.len());
    for r in &rings {
        assert!(from_axis(r) < 1e-4);
        assert!(
            (r.position.y - (-0.9 + 0.55 * r.age)).abs() < 2e-3,
            "{:?} at {}",
            r.position,
            r.age
        );
    }
    assert_eq!(
        def.emitters[index(&def, "rings")].appearance.facing,
        Facing::Axis {
            normal: Vec3::Y,
            local: true
        }
    );
    let mut flashing = 0;
    let mut glints = fx;
    for _ in 0..120 {
        glints.update(DT, &at(1.0), Affine3A::IDENTITY);
        for r in rows(&glints, &def, "glints")
            .iter()
            .filter(|r| r.age_norm > 0.5)
        {
            assert!((0.35..=0.5).contains(&from_axis(r)), "{}", from_axis(r));
            flashing += 1;
        }
    }
    assert!(flashing > 100, "{flashing}");
    // A glint shows only in that second half.
    let glint = &def.emitters[index(&def, "glints")];
    assert_eq!(glint.color.eval(&ctx(1.0, 0.0, 0.4)).w, 0.0);
    assert!(glint.color.eval(&ctx(1.0, 0.0, 0.72)).w > 0.5);

    // The bands of brightness climb: the wave a second later is the wave now, higher up.
    let wave = def.emitters[index(&def, "sheen")].wave;
    let climb = wave.rate / wave.radial;
    assert!(close(climb, 0.545, 0.01), "{climb}");
    let mut contrast = (f32::MAX, 0.0f32);
    for k in 0..40 {
        let y = -0.75 + k as f32 * 0.03;
        let now = wave.gain(Vec3::new(0.4, y, 0.0), 2.0);
        let later = wave.gain(Vec3::new(0.4, y + 0.5 * climb, 0.0), 2.5);
        assert!(
            (now - later).abs() < 0.02,
            "{now} at {y}, {later} half a second later"
        );
        contrast = (contrast.0.min(now), contrast.1.max(now));
    }
    assert!(contrast.1 > 10.0 * contrast.0, "{contrast:?}");
}

// spec: SFX-247
#[test]
fn the_cloaks_controls_do_what_they_say() {
    let def = preset("cloak_shimmer");
    // `size` at 2: a body twice as large.
    let (plain, big) = (quick::bake(&def).def, baked(&def, "size", 2.0));
    for name in ["sheen", "glints"] {
        let line = |d: &EffectDef| match d.emitters[index(d, name)].shape {
            Shape::Line { start, end, .. } => (start, end),
            _ => panic!("{name} leaves a line"),
        };
        let (start, end) = line(&plain);
        assert_eq!(
            (start, end),
            (Vec3::new(0.0, -0.75, 0.0), Vec3::new(0.0, 0.75, 0.0))
        );
        assert_eq!(line(&big), (2.0 * start, 2.0 * end));
        let speed = |d: &EffectDef| d.emitters[index(d, name)].speed.eval(&ctx(1.0, 0.0, 0.0));
        assert_eq!(speed(&big), 2.0 * speed(&plain), "{name}");
    }
    let ring = |d: &EffectDef| {
        let e = &d.emitters[index(d, "rings")];
        (
            e.offset.y,
            e.speed.eval(&ctx(1.0, 0.0, 0.0)),
            e.size.eval(&ctx(1.0, 0.0, 0.5)),
        )
    };
    assert_eq!(ring(&plain), (-0.9, 0.55, 1.05));
    assert_eq!(ring(&big), (-1.8, 1.1, 2.1));
    let bending = |d: &EffectDef| {
        let e = d.emitters.last().unwrap();
        match e.shape {
            Shape::Box { half_extents, .. } => (half_extents, e.size.eval(&ctx(1.0, 0.0, 0.5))),
            _ => panic!("the bending particles are born in a box"),
        }
    };
    assert_eq!(bending(&plain).0, Vec3::new(0.3, 0.75, 0.2));
    assert_eq!(
        bending(&big),
        (2.0 * bending(&plain).0, 2.0 * bending(&plain).1)
    );
    // In the picture: the points of the larger body come to rest twice as far out.
    let rest = |d: &EffectDef| {
        let fx = played(d, 6, &Inputs::default(), 60);
        mean(
            rows(&fx, d, "sheen")
                .iter()
                .filter(|r| r.age > 1.0)
                .map(|r| r.position.x.hypot(r.position.z)),
        )
    };
    let d = with(&def, "size", 2.0);
    assert!(
        close(rest(&d), 2.0 * rest(&def), 0.05),
        "{} for {}",
        rest(&d),
        rest(&def)
    );
    // `glints`: none at 0, three times as many at 3; `sheen` at 0: the points and the rings
    // draw black, the glints do not.
    let glints = |v: f32| {
        let d = with(&def, "glints", v);
        let mut fx = played(&d, 6, &Inputs::default(), 1);
        let mut sum = 0;
        for _ in 0..600 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
            sum += fx.live_of(index(&d, "glints"));
        }
        sum as f32
    };
    assert_eq!(glints(0.0), 0.0);
    assert!(close(glints(3.0), 3.0 * glints(1.0), 0.1));
    let d = with(&def, "sheen", 0.0);
    let fx = played(&d, 6, &Inputs::default(), 30);
    assert!(black(&fx, &d, "sheen") && black(&fx, &d, "rings"));
    assert!(!black(
        &played(&def, 6, &Inputs::default(), 30),
        &def,
        "sheen"
    ));
    // More shimmer with more intensity: rates and brightness.
    for name in ["sheen", "rings", "glints"] {
        let e = &def.emitters[index(&def, name)];
        let rate = |i: f32| e.rate.eval(&ctx(i, 0.0, 0.0));
        assert!(
            rate(0.0) == 0.0 && rate(0.5) > 0.0 && rate(1.0) > rate(0.5),
            "{name}"
        );
        let alpha = |i: f32| e.color.eval(&ctx(i, 0.0, 0.72)).w;
        assert!(
            alpha(0.0) == 0.0 && alpha(1.0) > alpha(0.5) && alpha(0.5) > 0.0,
            "{name}"
        );
    }
}

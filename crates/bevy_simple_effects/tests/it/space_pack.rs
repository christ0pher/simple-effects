//! EP21's presets, the space explosions pack (spec docs/spec.md SFX-282): what the three files
//! claim (their form and texts, one-shots, one set of controls, the ring's parts and its tilt,
//! the cloud's lobes, the variants and the pools), on the core's CPU twin.

use bevy_simple_effects::effects;
use bevy_simple_effects::simple_effects::glam::{Affine3A, Vec3};
use bevy_simple_effects::simple_effects::{
    ControlKind, ControlValue, ControlValues, Ctx, EffectDef, EffectInstance, Facing, Inputs,
    MAX_PARAMS, MapMode, ParticleRow, Prop, Shape, Simulation, Space, Vary, gpu, io, param, quick,
};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The pack's presets, by file stem.
const PACK: [&str; 3] = ["ship_explosion", "missile_explosion", "mine_explosion"];
/// The two with a flat ring.
const FLAT: [&str; 2] = ["ship_explosion", "missile_explosion"];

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

fn has(def: &EffectDef, name: &str) -> bool {
    def.emitters.iter().any(|e| e.name == name)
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

/// An instance of `def` after `steps` updates of 1/60 s at the identity, without its variant
/// (the definition's centre).
fn played(def: &EffectDef, seed: u64, inputs: &Inputs, steps: usize) -> EffectInstance {
    let mut fx =
        EffectInstance::with_controls(Arc::new(def.clone()), seed, ControlValues::new().exact());
    for _ in 0..steps {
        fx.update(DT, inputs, Affine3A::IDENTITY);
    }
    fx
}

fn rows(fx: &EffectInstance, def: &EffectDef, name: &str) -> Vec<ParticleRow> {
    fx.batches()[index(def, name)].rows()
}

fn close(a: f32, b: f32, share: f32) -> bool {
    (a - b).abs() <= share * b.abs()
}

/// Whether every particle of the emitter is drawn black (its colour's RGB all zero).
fn black(fx: &EffectInstance, def: &EffectDef, name: &str) -> bool {
    let rows = rows(fx, def, name);
    !rows.is_empty() && rows.iter().all(|r| r.color[..3] == [0.0; 3])
}

/// The lobes of the cloud in a preset.
fn lobes(def: &EffectDef) -> Vec<&'static str> {
    ["lobe_a", "lobe_b", "lobe_c"]
        .into_iter()
        .filter(|n| has(def, n))
        .collect()
}

/// The emitters of many particles in a preset.
fn many(def: &EffectDef) -> Vec<&'static str> {
    let mut out = vec!["gas"];
    out.extend(lobes(def));
    out.extend(["debris", "sparks", "glitter", "ring_sparks"]);
    if has(def, "ring_tears") {
        out.push("ring_tears");
    }
    out
}

/// The emitters of one quad a burst.
const SINGLES: [&str; 6] = ["flash", "glint", "ring", "ring_wake", "shock", "core"];

// spec: SFX-282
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
        for c in &def.controls {
            // The effect's description lists the control; the control's names each target.
            assert!(def.description.contains(&c.name), "{stem}: {}", c.name);
            for t in &c.targets {
                assert!(
                    c.description.contains(&t.path),
                    "{stem}: control {} does not name {}",
                    c.name,
                    t.path
                );
            }
        }
    }
}

// spec: SFX-282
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
                        assert_eq!(
                            holds.to_bits(),
                            sets.to_bits(),
                            "{stem}: {} sets {} to {sets}, the file holds {holds}",
                            c.name,
                            t.path
                        );
                        let away = quick::bake(&with(&def, &c.name, max)).def;
                        assert_ne!(away.emitters, def.emitters, "{stem}: {}", c.name);
                        let back = baked(&with(&def, &c.name, max), &c.name, default);
                        assert_eq!(back.emitters, def.emitters, "{stem}: {}", c.name);
                    }
                }
                ControlKind::Color { default, value } => {
                    assert_eq!(value, default, "{stem}: {}", c.name)
                }
            }
        }
    }
}

// spec: SFX-282
#[test]
fn three_one_shots_on_straight_lines() {
    for (stem, duration, not_before, within) in [
        ("ship_explosion", 0.5, 3.0, 4.5),
        ("missile_explosion", 0.4, 1.5, 2.5),
        ("mine_explosion", 0.4, 2.0, 3.5),
    ] {
        let def = preset(stem);
        assert_eq!((def.duration, def.prewarm), (Some(duration), 0.0), "{stem}");
        for (e, emitter) in def.emitters.iter().enumerate() {
            assert_eq!(emitter.rate, Prop::Const(0.0), "{stem}: {}", emitter.name);
            assert!(!emitter.bursts.is_empty(), "{stem}: {}", emitter.name);
            for b in &emitter.bursts {
                assert!(b.time < duration && b.repeat.is_none(), "{stem}");
            }
            assert!(emitter.fields.is_empty(), "{stem}: {}", emitter.name);
            assert!(emitter.animate.is_empty(), "{stem}: {}", emitter.name);
            assert_eq!(emitter.space, Space::World, "{stem}: {}", emitter.name);
            assert_eq!(emitter.simulation, Simulation::Cpu, "{stem}");
            assert!(!gpu::effective(&def, e), "{stem}: {}", emitter.name);
        }
        for intensity in [0.0, 1.0] {
            let mut fx = played(&def, 3, &at(intensity), 0);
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
                "{stem} at {intensity} finished after {finished} s"
            );
        }
        // Every particle keeps its velocity, bit for bit, on a straight line.
        let mut fx = played(&def, 9, &Inputs::default(), 15);
        let mut then: BTreeMap<(usize, u32), ParticleRow> = BTreeMap::new();
        for (e, emitter) in def.emitters.iter().enumerate() {
            for r in rows(&fx, &def, &emitter.name) {
                then.insert((e, r.seed), r);
            }
        }
        for _ in 0..15 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        }
        let mut kept = 0;
        for (e, emitter) in def.emitters.iter().enumerate() {
            for r in rows(&fx, &def, &emitter.name) {
                let Some(before) = then.get(&(e, r.seed)) else {
                    continue;
                };
                assert_eq!(r.velocity, before.velocity, "{stem}: {}", emitter.name);
                let straight = before.position + before.velocity * (r.age - before.age);
                assert!(
                    r.position.distance(straight) < 1e-3 * (1.0 + r.position.length()),
                    "{stem}: {}",
                    emitter.name
                );
                kept += 1;
            }
        }
        assert!(kept > 300, "{stem}: {kept}");
    }
}

// spec: SFX-282
#[test]
fn the_single_quads_stay_at_any_level_of_detail() {
    let half = Inputs {
        lod: 0.5,
        ..Inputs::default()
    };
    for stem in PACK {
        let def = preset(stem);
        let full = played(&def, 4, &Inputs::default(), 4);
        let low = played(&def, 4, &half, 4);
        for name in SINGLES {
            let e = index(&def, name);
            assert_eq!(def.emitters[e].lod_scale, Some(Prop::Const(1.0)), "{stem}");
            assert!(full.live_of(e) >= 1, "{stem}: {name}");
            assert_eq!(low.live_of(e), full.live_of(e), "{stem}: {name}");
        }
        let sparks = index(&def, "sparks");
        assert_eq!(low.live_of(sparks), full.live_of(sparks) / 2, "{stem}");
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

/// No emitter's live particles reach its capacity before `fx` is finished.
fn hold(stem: &str, case: &str, def: &EffectDef, mut fx: EffectInstance) {
    for step in 0..600 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        for (e, d) in def.emitters.iter().enumerate() {
            assert!(
                fx.live_of(e) < d.capacity as usize,
                "{stem}, {case}: {} fills its capacity {} at step {step}",
                d.name,
                d.capacity
            );
        }
        if fx.is_finished() {
            return;
        }
    }
    panic!("{stem}, {case}: never finished");
}

// spec: SFX-282
#[test]
fn the_pools_hold_at_every_sliders_ends_and_in_every_variant() {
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
                    format!("{} largest", c.name),
                    with_sliders(&def, name, |_, m| m),
                ));
                cases.push((
                    format!("{} smallest", c.name),
                    with_sliders(&def, name, |m, _| m),
                ));
            }
        }
        for (case, d) in cases {
            let fx = EffectInstance::with_controls(Arc::new(d), 5, ControlValues::new().exact());
            hold(stem, &case, &def, fx);
        }
        // Every variant, and every variant with the counts at their largest.
        let most = with_sliders(&def, Some("particles"), |_, m| m);
        let most = ["cloud", "sparks", "debris"]
            .into_iter()
            .fold(most, |d, c| with_sliders(&d, Some(c), |_, m| m));
        for lobes in [0.0, 1.0] {
            let d = with(&most, "cloud_lobes", lobes);
            let fx = EffectInstance::with_controls(Arc::new(d), 5, ControlValues::new().exact());
            hold(
                stem,
                &format!("the counts largest, cloud_lobes {lobes}"),
                &def,
                fx,
            );
        }
        for s in seeds(&def) {
            hold(
                stem,
                &format!("seed {s}"),
                &def,
                EffectInstance::new(Arc::new(def.clone()), s),
            );
            let fx = EffectInstance::new(Arc::new(most.clone()), s);
            hold(stem, &format!("seed {s}, the counts largest"), &def, fx);
        }
    }
}

// spec: SFX-282
#[test]
fn the_three_share_one_set_of_controls() {
    let sliders: [(&str, f32, f32, f32); 11] = [
        ("size", 0.25, 4.0, 1.0),
        ("particles", 0.0, 2.0, 1.0),
        ("cloud", 0.0, 2.0, 1.0),
        ("sparks", 0.0, 2.0, 1.0),
        ("debris", 0.0, 2.0, 1.0),
        ("ring", 0.0, 2.0, 1.0),
        ("shimmer", 0.0, 2.0, 1.0),
        ("cloud_turn", -50.0, 50.0, 0.0),
        ("cloud_lobes", 0.0, 1.0, 0.5),
        ("cloud_swell", 0.6, 1.4, 1.0),
        ("light", 0.0, 3.0, 1.0),
    ];
    for stem in PACK {
        let def = preset(stem);
        let mut names: Vec<&str> = sliders.iter().map(|s| s.0).collect();
        names.extend(["fire_color", "cloud_color", "ring_color"]);
        if FLAT.contains(&stem) {
            names.push("tilt");
        }
        let mut have: Vec<&str> = def.controls.iter().map(|c| c.name.as_str()).collect();
        names.sort_unstable();
        have.sort_unstable();
        assert_eq!(have, names, "{stem}");
        for (name, lo, hi, centre) in sliders
            .iter()
            .copied()
            .chain(FLAT.contains(&stem).then_some(("tilt", -25.0, 25.0, 0.0)))
        {
            let c = def.controls.iter().find(|c| c.name == name).unwrap();
            assert!(
                matches!(c.kind, ControlKind::Slider { min, max, default, .. }
                    if min == lo && max == hi && default == centre),
                "{stem}: {name} {:?}",
                c.kind
            );
        }
        for name in ["fire_color", "cloud_color", "ring_color"] {
            let c = def.controls.iter().find(|c| c.name == name).unwrap();
            assert!(
                matches!(c.kind, ControlKind::Color { .. }),
                "{stem}: {name}"
            );
        }

        // `particles`, `cloud`, `sparks` and `debris`: the counts, the single quads stay.
        let shot = |d: &EffectDef| played(d, 9, &Inputs::default(), 2);
        let plain = shot(&def);
        let twice = shot(&with(&def, "particles", 2.0));
        let none = shot(&with(&def, "particles", 0.0));
        for name in many(&def) {
            let e = index(&def, name);
            assert!(plain.live_of(e) >= 10, "{stem}: {name}");
            assert_eq!(twice.live_of(e), 2 * plain.live_of(e), "{stem}: {name}");
            assert_eq!(none.live_of(e), 0, "{stem}: {name}");
        }
        for name in SINGLES {
            let e = index(&def, name);
            assert_eq!(twice.live_of(e), plain.live_of(e), "{stem}: {name}");
            assert_eq!(none.live_of(e), plain.live_of(e), "{stem}: {name}");
        }
        let mut cloud = vec!["gas"];
        cloud.extend(lobes(&def));
        for (control, emitters) in [
            ("cloud", cloud.clone()),
            ("sparks", vec!["sparks", "glitter"]),
            ("debris", vec!["debris"]),
        ] {
            let none = shot(&with(&def, control, 0.0));
            let most = shot(&with(&def, control, 2.0));
            for (e, emitter) in def.emitters.iter().enumerate() {
                if emitters.contains(&emitter.name.as_str()) {
                    assert_eq!(none.live_of(e), 0, "{stem}: {control}");
                    assert_eq!(most.live_of(e), 2 * plain.live_of(e), "{stem}: {control}");
                } else {
                    assert_eq!(most.live_of(e), plain.live_of(e), "{stem}: {control}");
                }
            }
        }

        // The colours: each recolours its own emitters and nothing else.
        let green = |c: &str| {
            let mut d = def.clone();
            for (k, v) in [("r", 0.1), ("g", 1.0), ("b", 0.1)] {
                param::set(&mut d, &format!("control.{c}.{k}"), v).unwrap();
            }
            quick::bake(&d).def
        };
        let mut ring_parts = vec!["ring", "ring_wake", "ring_sparks"];
        if has(&def, "ring_tears") {
            ring_parts.push("ring_tears");
        }
        for (control, own) in [
            ("cloud_color", cloud.clone()),
            ("fire_color", vec!["core", "sparks", "debris"]),
            ("ring_color", ring_parts.clone()),
        ] {
            let d = green(control);
            for (e, emitter) in def.emitters.iter().enumerate() {
                let changed = d.emitters[e].color != emitter.color;
                assert_eq!(
                    changed,
                    own.contains(&emitter.name.as_str()),
                    "{stem}: {control} on {}",
                    emitter.name
                );
            }
        }

        // `size` at 2: twice the speed and size; a streak's drawn length twice, not four times.
        let big_def = with(&def, "size", 2.0);
        let big = shot(&big_def);
        let stretch = |d: &EffectDef, name: &str| match quick::bake(d).def.emitters[index(d, name)]
            .appearance
            .facing
        {
            Facing::Velocity { stretch } => stretch,
            other => panic!("{name}: {other:?}"),
        };
        for name in many(&def) {
            let (a, b) = (rows(&plain, &def, name), rows(&big, &def, name));
            assert_eq!(a.len(), b.len(), "{stem}: {name}");
            for (a, b) in a.iter().zip(&b) {
                assert!(b.velocity.distance(a.velocity * 2.0) < 1e-3 * a.velocity.length());
                assert!(close(b.size, 2.0 * a.size, 1e-4), "{stem}: {name}");
            }
            if matches!(
                def.emitters[index(&def, name)].appearance.facing,
                Facing::Velocity { .. }
            ) {
                for (a, b) in a.iter().zip(&b) {
                    let was = a.size * (1.0 + stretch(&def, name) * a.velocity.length());
                    let is = b.size * (1.0 + stretch(&big_def, name) * b.velocity.length());
                    assert!(close(is, 2.0 * was, 1e-3), "{stem}: {name}");
                }
            }
        }

        for name in SINGLES {
            let (a, b) = (rows(&plain, &def, name), rows(&big, &def, name));
            assert!(!a.is_empty() && a.len() == b.len(), "{stem}: {name}");
            for (a, b) in a.iter().zip(&b) {
                assert!(close(b.size, 2.0 * a.size, 1e-4), "{stem}: {name}");
            }
        }

        // `ring` at 0: the ring's emitters black; `shimmer` at 0: no strength; `light`.
        let later = |d: &EffectDef| played(d, 9, &Inputs::default(), 6);
        let d = with(&def, "ring", 0.0);
        let fx = later(&d);
        for name in &ring_parts {
            assert!(black(&fx, &d, name), "{stem}: {name}");
        }
        assert!(!black(&fx, &d, "sparks") && !black(&later(&def), &def, "ring"));
        let strength = |d: &EffectDef| param::get(d, "shock.look.strength").unwrap();
        assert_eq!(strength(&baked(&def, "shimmer", 0.0)), 0.0, "{stem}");
        assert!(strength(&def) > 0.0);
        let light = |d: &EffectDef| d.lights[0].intensity.eval(&ctx(1.0, 0.03, 0.0));
        assert_eq!(light(&baked(&def, "light", 0.0)), 0.0);
        assert!(close(
            light(&baked(&def, "light", 3.0)),
            3.0 * light(&def),
            1e-6
        ));
    }
}

/// The plane normal of a disc or cone emitter's shape (its local Z turned by its orientation).
fn shape_normal(def: &EffectDef, name: &str) -> Vec3 {
    let e = &def.emitters[index(def, name)];
    (e.orientation_quat() * Vec3::Z).normalize()
}

fn facing_normal(def: &EffectDef, name: &str) -> Vec3 {
    match def.emitters[index(def, name)].appearance.facing {
        Facing::Axis { normal, local } => {
            assert!(local, "{name}");
            normal.normalize()
        }
        other => panic!("{name}: {other:?}"),
    }
}

/// The angle in degrees between two plane normals (either side).
fn degrees(a: Vec3, b: Vec3) -> f32 {
    a.dot(b).abs().clamp(0.0, 1.0).acos().to_degrees()
}

// spec: SFX-282
#[test]
fn the_rings_parts_run_together() {
    for stem in PACK {
        let def = preset(stem);
        let flat = FLAT.contains(&stem);
        let ring = &def.emitters[index(&def, "ring")];
        let born = ring.bursts[0].time;
        let mut streaks = vec!["ring_sparks"];
        if flat {
            streaks.push("ring_tears");
        }
        for name in ["ring", "ring_wake", "shock"].iter().chain(&streaks) {
            let e = &def.emitters[index(&def, name)];
            assert_eq!(e.bursts.len(), 1, "{stem}: {name}");
            assert_eq!(e.bursts[0].time, born, "{stem}: {name}");
            if ["ring", "ring_wake", "shock"].contains(name) {
                assert_eq!(e.bursts[0].count, 1, "{stem}: {name}");
                let want = if flat {
                    Facing::Axis {
                        normal: Vec3::Y,
                        local: true,
                    }
                } else {
                    Facing::Camera
                };
                assert_eq!(e.appearance.facing, want, "{stem}: {name}");
            }
        }
        assert_eq!(flat, has(&def, "ring_tears"), "{stem}");
        let spark_shape = &def.emitters[index(&def, "ring_sparks")].shape;
        if flat {
            assert!(matches!(spark_shape, Shape::Disc { .. }), "{stem}");
        } else {
            assert!(
                matches!(spark_shape, Shape::Sphere { surface: true, .. }),
                "{stem}"
            );
        }
        let shock = &def.emitters[index(&def, "shock")];
        assert_eq!(shock.appearance.look, "distortion", "{stem}");
        assert_eq!((&shock.size, &shock.lifetime), (&ring.size, &ring.lifetime));
        let wake = &def.emitters[index(&def, "ring_wake")];
        for intensity in [0.0, 0.5, 1.0] {
            let life = ring.lifetime.eval(&ctx(intensity, 0.0, 0.0));
            let wake_life = wake.lifetime.eval(&ctx(intensity, 0.0, 0.0));
            assert!(wake_life > life, "{stem}");
            let size = |age: f32| ring.size.eval(&ctx(intensity, 0.0, age));
            // The body is never larger than the edge while both live.
            for k in 0..=100 {
                let t = life * k as f32 / 100.0;
                let w = wake.size.eval(&ctx(intensity, 0.0, t / wake_life));
                assert!(
                    w <= size(t / life) + 1e-4,
                    "{stem}: at {t} s {w} > {}",
                    size(t / life)
                );
            }
            let edge = (size(1.0) - size(0.0)) / 2.0 / life;
            assert!(close(size(0.5), (size(0.0) + size(1.0)) / 2.0, 1e-4));
            let sparks = &def.emitters[index(&def, "ring_sparks")];
            let speed = sparks.speed.eval(&ctx(intensity, 0.0, 0.0));
            assert!(
                close(speed, edge, 1e-4),
                "{stem} at {intensity}: {speed}, {edge}"
            );
            if flat {
                let tears = &def.emitters[index(&def, "ring_tears")];
                let speed = tears.speed.eval(&ctx(intensity, 0.0, 0.0));
                assert!(
                    close(speed, edge, 1e-4),
                    "{stem} at {intensity}: {speed}, {edge}"
                );
                assert!(tears.speed_jitter <= 0.16, "{stem}");
            }
            // In the picture: the sparks on the edge (in its plane on the flat two), the
            // tears near the plane, above it and below.
            let mut fx = played(&def, 9, &at(intensity), 0);
            let (mut seen, mut above, mut below) = (0, 0, 0);
            for _ in 0..30 {
                fx.update(DT, &at(intensity), Affine3A::IDENTITY);
                let Some(radius) = rows(&fx, &def, "ring").first().map(|q| q.size / 2.0) else {
                    continue;
                };
                for r in rows(&fx, &def, "ring_sparks") {
                    if flat {
                        assert!(r.position.y.abs() < 1e-3 && r.velocity.y.abs() < 1e-3);
                    }
                    let out = r.position.length();
                    assert!(
                        (out - radius).abs() <= radius / 7.0 + 0.15,
                        "{stem} at {intensity}: a spark {out} out, the edge {radius}"
                    );
                    seen += 1;
                }
                if flat {
                    for r in rows(&fx, &def, "ring_tears") {
                        let lift = (r.velocity.y / r.velocity.length()).asin().to_degrees();
                        assert!(lift.abs() <= 7.0, "{stem}: a tear {lift} degrees off");
                        above += usize::from(lift > 1.0);
                        below += usize::from(lift < -1.0);
                    }
                }
            }
            assert!(seen > 1000, "{stem}: {seen}");
            if flat {
                assert!(
                    above > 50 && below > 50,
                    "{stem}: {above} above, {below} below"
                );
            }
        }
        // The light: dark at the start, brightest as the ring is born, dark at the end.
        let light = |intensity: f32, t: f32| def.lights[0].intensity.eval(&ctx(intensity, t, 0.0));
        for intensity in [0.0, 1.0] {
            assert_eq!(light(intensity, 0.0), 0.0);
            assert_eq!(light(intensity, 3.0), 0.0);
            for k in 0..=200 {
                assert!(light(intensity, k as f32 * 0.01) <= light(intensity, born));
            }
        }
        assert!(close(light(0.0, born), 0.35 * light(1.0, born), 1e-4));
    }
}

// spec: SFX-282
#[test]
fn the_tilt_turns_the_rings_plane_as_one() {
    for stem in FLAT {
        let def = preset(stem);
        for value in [-25.0, -17.5, -9.0, -3.0, 0.0, 4.0, 12.5, 14.0, 20.0, 25.0] {
            let d = baked(&def, "tilt", value);
            let normal = facing_normal(&d, "ring");
            for name in ["ring_wake", "shock"] {
                assert_eq!(facing_normal(&d, name), normal, "{stem}: {name}");
            }
            for name in ["ring_sparks", "ring_tears"] {
                let off = degrees(shape_normal(&d, name), normal);
                assert!(off <= 1.0, "{stem}: {name} {off} degrees off at {value}");
            }
            // A turn about the effect's Z of the value, within a degree; exact at the ends.
            assert!(normal.z.abs() < 1e-6, "{stem}");
            let tilt = (-normal.x).atan2(normal.y).to_degrees();
            assert!((tilt - value).abs() <= 1.0, "{stem}: {tilt} at {value}");
            if value == 0.0 || value.abs() == 25.0 {
                assert!((tilt - value).abs() < 1e-3, "{stem}: {tilt} at {value}");
                // The disc's normal is the plane's turned upside down: (sin v, -cos v, 0).
                let n = shape_normal(&d, "ring_sparks");
                let sparks = n.x.atan2(-n.y).to_degrees();
                assert!((sparks - value).abs() < 1e-3, "{stem}: {sparks} at {value}");
            }
            // The streaks fly in the turned plane.
            let fx = played(&d, 2, &Inputs::default(), 8);
            let rows = rows(&fx, &d, "ring_sparks");
            assert!(!rows.is_empty());
            for r in rows {
                assert!(r.velocity.normalize().dot(normal).abs() < 0.02, "{stem}");
            }
        }
    }
}

/// The mean direction the cloud's puffs fly in.
fn lean(def: &EffectDef, fx: &EffectInstance) -> Vec3 {
    let mut sum = Vec3::ZERO;
    let mut n = 0;
    for name in std::iter::once("gas").chain(lobes(def)) {
        for r in rows(fx, def, name) {
            sum += r.velocity.normalize();
            n += 1;
        }
    }
    sum / n as f32
}

// spec: SFX-282
#[test]
fn the_cloud_leans_another_way_in_each_variant() {
    for stem in PACK {
        let def = preset(stem);
        // The lobes: cones of the gas's look and colours, turned off the centre.
        let gas = &def.emitters[index(&def, "gas")];
        assert!(lobes(&def).len() >= 2);
        for name in lobes(&def) {
            let lobe = &def.emitters[index(&def, name)];
            assert!(matches!(lobe.shape, Shape::Cone { .. }), "{stem}: {name}");
            assert_ne!(lobe.orientation, Vec3::ZERO, "{stem}: {name}");
            assert_eq!(lobe.appearance, gas.appearance, "{stem}: {name}");
            assert_eq!(lobe.color, gas.color, "{stem}: {name}");
        }
        // `cloud_turn` adds its value to each lobe's heading, within -180..180 at either end.
        for value in [-50.0, 23.0, 50.0] {
            let d = baked(&def, "cloud_turn", value);
            for name in lobes(&def) {
                let (was, is) = (
                    def.emitters[index(&def, name)].orientation,
                    d.emitters[index(&d, name)].orientation,
                );
                assert_eq!((is.x, is.z), (was.x, was.z), "{stem}: {name}");
                assert!(close(is.y, was.y + value, 1e-6) || is.y == was.y + value);
                assert!(
                    (-180.0..=180.0).contains(&is.y),
                    "{stem}: {name} at {}",
                    is.y
                );
            }
        }
        // `cloud_lobes` at an end: one lobe throws none, another twice.
        let one_end = played(&with(&def, "cloud_lobes", 0.0), 1, &Inputs::default(), 2);
        let plain = played(&def, 1, &Inputs::default(), 2);
        let (a, b) = (index(&def, "lobe_a"), index(&def, "lobe_b"));
        assert_eq!(one_end.live_of(a), 0, "{stem}");
        assert_eq!(one_end.live_of(b), 2 * plain.live_of(b), "{stem}");
        // The variants' clouds lean different ways.
        let leans: Vec<Vec3> = seeds(&def)
            .into_iter()
            .map(|s| {
                let mut fx = EffectInstance::new(Arc::new(def.clone()), s);
                fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
                lean(&def, &fx)
            })
            .collect();
        let mut apart = 0;
        for (i, a) in leans.iter().enumerate() {
            for b in &leans[i + 1..] {
                if a.distance(*b) > 0.08 {
                    apart += 1;
                }
            }
        }
        let pairs = leans.len() * (leans.len() - 1) / 2;
        assert!(
            apart * 4 >= pairs * 3,
            "{stem}: {apart} of {pairs} pairs lean apart"
        );
    }
}

/// A seed per variant of `def`.
fn seeds(def: &EffectDef) -> Vec<u64> {
    let mut out: Vec<Option<u64>> = vec![None; def.variants as usize];
    for s in 0..4000u64 {
        let v = quick::variant(def, s, &ControlValues::new()).unwrap() as usize;
        out[v].get_or_insert(s);
    }
    out.into_iter().map(Option::unwrap).collect()
}

// spec: SFX-282
#[test]
fn the_spreads_are_these_and_the_variants_differ() {
    for stem in PACK {
        let def = Arc::new(preset(stem));
        assert_eq!(def.variants, 16, "{stem}");
        let mut want: Vec<(&str, Vary)> = vec![
            ("cloud_color", Vary::color(12.0, 0.2)),
            ("ring_color", Vary::color(5.0, 0.0)),
            ("debris", Vary::amount(0.25)),
        ];
        if FLAT.contains(&stem) {
            want.push(("tilt", Vary::amount(25.0)));
        }
        want.extend([
            ("cloud_turn", Vary::amount(50.0)),
            ("cloud_lobes", Vary::amount(0.5)),
            ("cloud_swell", Vary::amount(0.2)),
            ("light", Vary::amount(0.15)),
        ]);
        let have: Vec<(&str, Vary)> = def
            .controls
            .iter()
            .filter(|c| !c.vary.is_none())
            .map(|c| (c.name.as_str(), c.vary))
            .collect();
        assert_eq!(have, want, "{stem}");
        let mut runs: Vec<Arc<EffectDef>> = Vec::new();
        for s in seeds(&def) {
            let rolled = quick::varied(&def, s, &ControlValues::new());
            for c in def.controls.iter().filter(|c| c.varies()) {
                if let (
                    ControlKind::Slider {
                        min, max, default, ..
                    },
                    Some(ControlValue::Slider(x)),
                ) = (c.kind, rolled.get(&c.name))
                {
                    assert!((min..=max).contains(&x), "{stem}: {} {x}", c.name);
                    assert!(
                        (x - default).abs() <= c.vary.amount + 1e-4,
                        "{stem}: {}",
                        c.name
                    );
                }
            }
            let fx = EffectInstance::new(def.clone(), s);
            assert!(fx.variant().is_some());
            if !runs.iter().any(|r| r == fx.running()) {
                runs.push(fx.running().clone());
            }
        }
        assert_eq!(
            runs.len(),
            16,
            "{stem}: sixteen variants, sixteen definitions"
        );
        // Exact: the centre, the definition itself.
        let exact = EffectInstance::with_controls(def.clone(), 1, ControlValues::new().exact());
        assert!(Arc::ptr_eq(exact.running(), &def), "{stem}");
    }
}

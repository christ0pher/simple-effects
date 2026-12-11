//! An instance restarted with a seed and control values (spec docs/spec.md SFX-289): what a new
//! instance of its definition with them gives, bit for bit, in the memory it had.

use simple_effects::glam::{Affine3A, Quat, Vec3};
use simple_effects::quick::{BakeCache, ControlKind, ControlValue, ControlValues};
use simple_effects::{EffectDef, EffectInstance, EmitterDef, Inputs, Obstacle, Prop, io};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const DT: f32 = 1.0 / 30.0;

/// The presets' effect files.
fn presets() -> Vec<EffectDef> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bevy_simple_effects/assets/effects");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".effect.ron"))
        .collect();
    files.sort();
    files
        .iter()
        .map(|p| {
            let text = std::fs::read_to_string(p).unwrap();
            io::from_ron(&text).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
        })
        .collect()
}

/// Frame `k` of a path that moves and turns.
fn path(k: u32) -> Affine3A {
    let t = k as f32 * DT;
    Affine3A::from_rotation_translation(
        Quat::from_rotation_y(0.7 * t),
        Vec3::new(3.0 * (0.9 * t).cos(), 0.2 * t, 3.0 * (0.9 * t).sin()),
    )
}

/// Values other than the definition's: its first slider a third of the way up its range.
fn other_values(def: &EffectDef) -> ControlValues {
    let mut values = ControlValues::default();
    if let Some((name, min, max)) = def.controls.iter().find_map(|c| match c.kind {
        ControlKind::Slider { min, max, .. } => Some((c.name.clone(), min, max)),
        _ => None,
    }) {
        values.set(name, ControlValue::Slider(min + (max - min) / 3.0));
    }
    values
}

/// What one emitter's batch holds, bit for bit (a packed seed is a bit pattern, NaN as a float).
type Bits = (u32, bool, bool, String, Vec<u32>);

/// What an update hands out: the batches bit for bit, then the rest printed.
fn output(fx: &EffectInstance) -> (Vec<Bits>, String) {
    let batches = fx
        .batches()
        .iter()
        .map(|b| {
            let data = b.data.iter().map(|x| x.to_bits()).collect();
            (
                b.count,
                b.axis,
                b.unbounded,
                format!("{:?}", b.bounds),
                data,
            )
        })
        .collect();
    let gpu: Vec<_> = (0..fx.batches().len())
        .map(|e| format!("{:?}", fx.gpu_frame(e)))
        .collect();
    let live: Vec<_> = (0..fx.batches().len()).map(|e| fx.live_of(e)).collect();
    let rest = format!(
        "{gpu:?}
{live:?}
{:?}
{:?}
{:?}
{}
{:?}
{:?}",
        fx.events(),
        fx.effect_spawns(),
        fx.lights(),
        fx.is_finished(),
        fx.variant(),
        fx.controls(),
    );
    (batches, rest)
}

/// `restarted` (an instance run a while, then restarted with `seed` and `values`) against a new
/// instance made with them, `frames` updates along the path.
fn compare(def: &Arc<EffectDef>, gpu: bool, seed: u64, values: ControlValues, frames: u32) {
    let mut cache = BakeCache::default();
    let mut restarted =
        EffectInstance::with_controls_in(def.clone(), 7, ControlValues::default(), &mut cache);
    restarted.set_gpu(gpu);
    for k in 0..40 {
        restarted.update(DT, &Inputs::default(), path(k));
    }
    restarted.restart_with(seed, values.clone(), &mut cache);
    let mut fresh = EffectInstance::with_controls_in(def.clone(), seed, values, &mut cache);
    fresh.set_gpu(gpu);
    assert_eq!(
        output(&restarted),
        output(&fresh),
        "{}: restarted",
        def.name
    );
    for k in 0..frames {
        // Elsewhere than the first run ended: no streak from there.
        let at = path(k + 100);
        restarted.update(DT, &Inputs::default(), at);
        fresh.update(DT, &Inputs::default(), at);
        assert_eq!(
            output(&restarted),
            output(&fresh),
            "{} (gpu {gpu}): frame {k}",
            def.name
        );
    }
}

// spec: SFX-289
#[test]
fn every_preset_restarted_is_a_new_instance_bit_for_bit() {
    for def in presets() {
        let values = other_values(&def);
        let def = Arc::new(def);
        compare(&def, false, 99, values, 45);
        compare(&def, true, 1234, ControlValues::default(), 45);
    }
}

// spec: SFX-289
#[test]
fn a_restart_rolls_the_variant_of_its_new_seed() {
    let varied: Vec<EffectDef> = presets()
        .into_iter()
        .filter(|d| {
            let fx = EffectInstance::new(Arc::new(d.clone()), 1);
            fx.variant().is_some()
        })
        .collect();
    assert!(!varied.is_empty(), "some presets vary (SE30)");
    for def in varied {
        let def = Arc::new(def);
        let mut cache = BakeCache::default();
        let mut fx =
            EffectInstance::with_controls_in(def.clone(), 1, ControlValues::default(), &mut cache);
        for seed in [2_u64, 3, 40, 500] {
            fx.restart_with(seed, ControlValues::default(), &mut cache);
            let fresh = EffectInstance::new(def.clone(), seed);
            assert_eq!(fx.variant(), fresh.variant(), "{} seed {seed}", def.name);
            assert_eq!(fx.seed(), seed);
            assert_eq!(
                format!("{:?}", fx.running()),
                format!("{:?}", fresh.running()),
                "{} seed {seed}",
                def.name
            );
        }
    }
}

fn spray() -> EffectDef {
    EffectDef::new("spray").emitter(
        EmitterDef::new("e")
            .rate(Prop::Const(400.0))
            .speed(Prop::Const(2.0), 0.0)
            .lifetime(Prop::Const(5.0), 0.0)
            .capacity(300),
    )
}

// spec: SFX-289
#[test]
fn a_restart_keeps_the_backend_obstacles_bodies_targets_and_counts_the_epoch() {
    let mut cache = BakeCache::default();
    let mut fx = EffectInstance::with_controls_in(
        Arc::new(spray()),
        1,
        ControlValues::default(),
        &mut cache,
    );
    let obstacle = Obstacle::sphere(Vec3::new(0.0, 1.0, 0.0), 0.5, Vec3::ZERO);
    fx.set_gpu(true);
    fx.set_obstacles(&[obstacle]);
    fx.set_bodies(true);
    let mut targets = *fx.targets();
    targets[0] = Some(Vec3::new(1.0, 2.0, 3.0));
    fx.set_targets(targets);
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    let epoch = fx.epoch();
    fx.restart_with(5, ControlValues::default(), &mut cache);
    assert!(fx.gpu());
    assert_eq!(fx.obstacles(), &[obstacle]);
    assert!(fx.bodies_on());
    assert_eq!(fx.targets(), &targets);
    assert_eq!(fx.epoch(), epoch + 1);
    assert_eq!(fx.seed(), 5);
    assert_eq!(fx.age(), 0.0);
    assert_eq!(fx.live_of(0), 0);
}

// spec: SFX-289
#[test]
fn a_restart_keeps_the_particle_storage() {
    let mut cache = BakeCache::default();
    let mut fx = EffectInstance::with_controls_in(
        Arc::new(spray()),
        1,
        ControlValues::default(),
        &mut cache,
    );
    for _ in 0..30 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    }
    assert!(fx.live_of(0) > 100, "the pool fills");
    let pool = fx.pool(0);
    let (positions, ids) = (pool.position.as_ptr(), pool.id.as_ptr());
    let data = fx.batches()[0].data.as_ptr();
    let data_room = fx.batches()[0].data.capacity();
    for seed in 2..6 {
        fx.restart_with(seed, ControlValues::default(), &mut cache);
        assert_eq!(fx.pool(0).capacity(), 300);
        assert!(fx.pool(0).is_empty());
        for _ in 0..60 {
            fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        }
        assert_eq!(fx.live_of(0), 300, "full again");
        // The same arrays: nothing was allocated anew.
        assert_eq!(fx.pool(0).position.as_ptr(), positions);
        assert_eq!(fx.pool(0).id.as_ptr(), ids);
        assert_eq!(fx.batches()[0].data.as_ptr(), data);
        assert_eq!(fx.batches()[0].data.capacity(), data_room);
        // Ids count from 0 again (SFX-219).
        assert_eq!(fx.pool(0).id[0], 0);
    }
}

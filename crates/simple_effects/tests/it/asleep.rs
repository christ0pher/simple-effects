//! An asleep instance's short update (spec docs/spec.md SFX-287): the same result as the full
//! step, bit for bit, for every built-in effect and the cases that wake one.

use simple_effects::glam::{Affine3A, Quat, Vec3};
use simple_effects::{
    Burst, Curve, EffectDef, EffectInstance, Emission, EmitterDef, Facing, Input, Inputs, LightDef,
    LodMode, Loop, Prop, Shape, Simulation, SpawnOn, Strip, io,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const DT: f32 = 1.0 / 30.0;

/// The presets' effect files, by name.
fn presets() -> Vec<(String, EffectDef)> {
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
            let def = io::from_ron(&text).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            (def.name.clone(), def)
        })
        .collect()
}

/// Frame `k` of a path that moves and turns (so the distance emitters and the turned fields
/// see a moving frame).
fn path(k: u32) -> Affine3A {
    let t = k as f32 * DT;
    Affine3A::from_rotation_translation(
        Quat::from_rotation_y(0.7 * t),
        Vec3::new(3.0 * (0.9 * t).cos(), 0.2 * t, 3.0 * (0.9 * t).sin()),
    )
}

/// Two instances of `def`: `short` by [`EffectInstance::update`], `full` by the full step.
struct Pair {
    short: EffectInstance,
    full: EffectInstance,
    frame: u32,
    /// Updates that took the short path.
    slept: u32,
}

impl Pair {
    fn new(def: EffectDef, seed: u64) -> Self {
        let def = Arc::new(def);
        Pair {
            short: EffectInstance::new(def.clone(), seed),
            full: EffectInstance::new(def, seed),
            frame: 0,
            slept: 0,
        }
    }

    /// One update of both at `lod`, `dt` and frame `at`; they must be equal after it.
    fn step_at(&mut self, lod: f32, dt: f32, at: Affine3A) {
        let inputs = Inputs {
            lod,
            ..Inputs::default()
        };
        let predicted = self.short.sleeps(dt, &inputs, at);
        let slept = self.short.update_slept(dt, &inputs, at);
        assert_eq!(
            slept, predicted,
            "the short path is taken exactly when it may be"
        );
        self.slept += u32::from(slept);
        self.full.update_full(dt, &inputs, at);
        let name = &self.short.def().name;
        let k = self.frame;
        // Bit for bit: a packed seed is a bit pattern, NaN as a float.
        let bits = |fx: &EffectInstance| {
            fx.batches()
                .iter()
                .map(|b| {
                    let data: Vec<u32> = b.data.iter().map(|x| x.to_bits()).collect();
                    (
                        b.count,
                        b.axis,
                        b.unbounded,
                        format!("{:?}", b.bounds),
                        data,
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(bits(&self.short), bits(&self.full), "{name}: frame {k}");
        assert_eq!(self.short.events(), self.full.events(), "{name}: frame {k}");
        assert_eq!(
            self.short.effect_spawns(),
            self.full.effect_spawns(),
            "{name}: frame {k}"
        );
        assert_eq!(self.short.lights(), self.full.lights(), "{name}: frame {k}");
        // `PartialEq`, unless a NaN seed in the batches fails it: then their full print.
        if self.short != self.full {
            assert_eq!(
                format!("{:?}", self.short),
                format!("{:?}", self.full),
                "{name}: frame {k}"
            );
        }
        assert_eq!(self.short.is_finished(), self.full.is_finished());
        self.frame += 1;
    }

    fn step(&mut self, lod: f32) {
        let at = path(self.frame);
        self.step_at(lod, DT, at);
    }
}

/// Whether an instance of `def` can sleep at a level of detail of 0 once its particles are
/// gone (SFX-287): no light, and every emitter on follows the level of detail with nothing that
/// needs the full step, and its particles die within the run or it pauses (SFX-347: a
/// shader-first effect's surface is one particle that lives for ever).
fn can_sleep(def: &EffectDef) -> bool {
    def.lights.is_empty()
        && def.emitters.iter().filter(|e| e.enabled).all(|e| {
            (e.lod_mode == LodMode::Pause
                || !matches!(e.lifetime, Prop::Const(life) if life > 450.0 * DT))
                && e.lod_scale.is_none()
                && e.emission != Emission::Alchemy
                && !e.gathers(SpawnOn::Burst)
                && !(matches!(e.appearance.facing, Facing::Ribbon { .. })
                    && e.strip != Strip::Particles)
        })
}

// spec: SFX-287, SFX-012
#[test]
fn every_preset_sleeps_and_wakes_as_the_full_step_does() {
    let mut never = Vec::new();
    let mut slept = 0;
    let presets = presets();
    for (name, def) in &presets {
        let mut pair = Pair::new(def.clone(), 9);
        for _ in 0..30 {
            pair.step(1.0);
        }
        // Down to 0 until empty (an emitter whose `lod_scale` ignores the level of detail may
        // never be), then on asleep a while.
        let mut left = 450;
        while pair.short.live() > 0 && left > 0 {
            pair.step(0.0);
            left -= 1;
        }
        for _ in 0..10 {
            pair.step(0.0);
        }
        for _ in 0..30 {
            pair.step(1.0);
        }
        slept += usize::from(pair.slept > 0);
        if can_sleep(def) && pair.slept == 0 {
            never.push(name.clone());
        }
    }
    // The short path is taken, not only proven harmless: by every preset that can take it
    // (`falling_leaves` among them, the case that asked for it).
    assert!(never.is_empty(), "never slept: {never:?}");
    assert!(slept >= 20, "{slept} of {} presets slept", presets.len());
    let leaves = presets.iter().find(|(n, _)| n == "falling_leaves").unwrap();
    assert!(can_sleep(&leaves.1));
}

/// A still emitter of particles at its origin.
fn still(rate: f32, life: f32) -> EmitterDef {
    EmitterDef::new("e")
        .shape(Shape::cone(0.0, 0.0))
        .rate(rate)
        .speed(0.0, 0.0)
        .lifetime(life, 0.0)
        .capacity(1000)
}

// spec: SFX-287, SFX-008
#[test]
fn a_repeating_burst_wakes_in_phase() {
    let e = still(0.0, 0.3).burst(Burst {
        time: 0.1,
        count: 5,
        repeat: Some(0.7),
        ..Default::default()
    });
    let mut pair = Pair::new(EffectDef::new("t").emitter(e), 3);
    for _ in 0..10 {
        pair.step(1.0);
    }
    assert_eq!(pair.short.live(), 5);
    for _ in 0..61 {
        pair.step(0.0);
    }
    assert_eq!(pair.short.live(), 0);
    assert!(pair.slept > 40, "slept {}", pair.slept);
    // Woken at age 71/30 ≈ 2.37: the next firing is at 0.1 + 4 · 0.7 = 2.9, in the update
    // that passes it.
    for _ in 0..30 {
        let before = pair.short.age();
        pair.step(1.0);
        if pair.short.live() > 0 {
            assert!(before < 2.9 && pair.short.age() >= 2.9, "fired at {before}");
            return;
        }
    }
    panic!("the burst fires again");
}

// spec: SFX-287
#[test]
fn a_looping_rate_wakes_in_phase_and_a_moving_trail_sees_no_teleport() {
    let looping = Curve::linear(&[(0.0, 0.0), (0.5, 120.0), (1.0, 0.0)])
        .with_loops(Loop::Repeat, Loop::Repeat);
    let e = still(0.0, 0.2)
        .rate(Prop::curve(Input::NodeAge, looping))
        .per_distance(4.0);
    let mut pair = Pair::new(EffectDef::new("t").emitter(e), 5);
    for _ in 0..20 {
        pair.step(1.0);
    }
    for _ in 0..40 {
        pair.step(0.0);
    }
    assert!(pair.slept > 20, "slept {}", pair.slept);
    // The instance moved on while asleep: the first update awake owes this frame's distance,
    // not the whole way since it slept.
    let before = pair.short.age();
    pair.step(1.0);
    assert_eq!(pair.short.age(), before + DT);
    let born = pair.short.live() as f32;
    let travelled = path(60).translation.distance(path(61).translation);
    assert!(
        born <= 4.0 * travelled + 120.0 * DT + 2.0,
        "{born} born for {travelled}"
    );
    for _ in 0..30 {
        pair.step(1.0);
    }
}

// spec: SFX-287
#[test]
fn a_finished_one_shot_sleeps_and_stays_finished() {
    let e = still(0.0, 0.2).burst(Burst {
        time: 0.0,
        count: 8,
        repeat: None,
        ..Default::default()
    });
    let mut pair = Pair::new(EffectDef::new("t").emitter(e).duration(0.1), 1);
    for _ in 0..30 {
        pair.step(1.0);
    }
    assert!(pair.short.is_finished());
    assert!(pair.slept > 15, "slept {}", pair.slept);
}

// spec: SFX-287, SFX-102
#[test]
fn a_switched_off_emitter_is_reset_as_the_full_step_resets_it() {
    let mut off = still(30.0, 1.0);
    off.name = "off".into();
    off.enabled = false;
    let def = EffectDef::new("t").emitter(still(20.0, 0.2)).emitter(off);
    let mut pair = Pair::new(def, 2);
    for _ in 0..10 {
        pair.step(1.0);
    }
    for _ in 0..30 {
        pair.step(0.0);
    }
    assert!(pair.slept > 0);
    // Zero and odd steps.
    for dt in [0.0, f32::NAN, -1.0, 1e-7, 0.5] {
        pair.step_at(0.0, dt, path(3));
    }
    for _ in 0..10 {
        pair.step(1.0);
    }
}

// spec: SFX-287
#[test]
fn what_needs_the_full_step_never_sleeps() {
    let idle = |pair: &mut Pair| {
        for _ in 0..10 {
            pair.step(1.0);
        }
        for _ in 0..40 {
            pair.step(0.0);
        }
        pair.slept
    };
    // A light.
    let lit = EffectDef::new("t")
        .emitter(still(20.0, 0.2))
        .light(LightDef::default());
    assert_eq!(idle(&mut Pair::new(lit, 1)), 0, "a light");
    // Burst events.
    let mut e = still(0.0, 0.2).burst(Burst {
        time: 0.0,
        count: 3,
        repeat: Some(0.5),
        ..Default::default()
    });
    e.events.burst = true;
    assert_eq!(
        idle(&mut Pair::new(EffectDef::new("t").emitter(e), 1)),
        0,
        "burst events"
    );
    // An emitter whose count ignores the level of detail.
    let e = still(20.0, 0.2).lod_scale(1.0);
    assert_eq!(
        idle(&mut Pair::new(EffectDef::new("t").emitter(e), 1)),
        0,
        "lod_scale 1"
    );
    // A GPU emitter with a backend.
    let def = EffectDef::new("t").emitter(still(20.0, 0.2).simulation(Simulation::Gpu));
    let mut pair = Pair::new(def, 1);
    pair.short.set_gpu(true);
    pair.full.set_gpu(true);
    assert_eq!(idle(&mut pair), 0, "a GPU emitter");
}

// spec: SFX-287, SFX-008
#[test]
fn a_duration_that_is_no_number_never_lets_a_repeating_burst_sleep_through() {
    // Built in code (files and parameters refuse it): bursts never stop at a NaN duration.
    let e = still(0.0, 0.2).burst(Burst {
        time: 0.0,
        count: 5,
        repeat: Some(0.5),
        ..Default::default()
    });
    let mut pair = Pair::new(EffectDef::new("t").emitter(e).duration(f32::NAN), 1);
    let mut fired = 0;
    for _ in 0..60 {
        let before = pair.full.live();
        pair.step(1.0);
        fired += usize::from(pair.full.live() > before);
    }
    assert!(fired >= 3, "fired {fired} times");
}

// spec: SFX-287
#[test]
fn a_zero_step_at_full_detail_sleeps_without_emitting() {
    let mut pair = Pair::new(EffectDef::new("t").emitter(still(30.0, 0.1)), 4);
    for _ in 0..10 {
        pair.step(1.0);
    }
    for _ in 0..10 {
        pair.step(0.0);
    }
    let before = pair.slept;
    // A paused clock at a level of detail of 1: nothing can be emitted, it sleeps.
    for _ in 0..5 {
        pair.step_at(1.0, 0.0, path(20));
    }
    assert_eq!(pair.slept, before + 5);
    pair.step(1.0);
    assert!(pair.short.live() > 0);
}

//! Child emitters (spec docs/spec.md SFX-141): particles spawned at another emitter's
//! particles' births, deaths and intervals.

use simple_effects::effect::{child_parents, multiples, passes};
use simple_effects::glam::{Affine3A, Vec3};
use simple_effects::{Burst, EffectDef, EffectInstance, EmitterDef, Inputs, TriggerEvent, param};
use std::sync::Arc;

const DT: f32 = 1.0 / 60.0;

fn run(def: EffectDef, steps: usize) -> EffectInstance {
    let mut fx = EffectInstance::new(Arc::new(def), 3);
    for _ in 0..steps {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    }
    fx
}

/// A still emitter at `at`: `count` particles at the start, living `life` seconds.
fn burst_at(name: &str, at: Vec3, count: u32, life: f32) -> EmitterDef {
    EmitterDef::new(name)
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count,
            ..Default::default()
        })
        .capacity(64)
        .lifetime(life, 0.0)
        .speed(0.0, 0.0)
        .offset(at)
}

/// A still child that keeps its particles.
fn child(name: &str, parent: &str, event: TriggerEvent, count: u32) -> EmitterDef {
    EmitterDef::new(name)
        .rate(0.0)
        .capacity(256)
        .lifetime(100.0, 0.0)
        .speed(0.0, 0.0)
        .trigger(parent, event, count)
}

fn live(fx: &EffectInstance, e: usize) -> usize {
    fx.batches()[e].count as usize
}

// spec: SFX-141
#[test]
fn children_spawn_where_their_parents_particles_die() {
    let at = Vec3::new(2.0, 0.0, 0.0);
    let def = EffectDef::new("die")
        .emitter(burst_at("sparks", at, 4, 0.5))
        .emitter(child("smoke", "sparks", TriggerEvent::Death, 3));
    let before = run(def.clone(), 29);
    assert_eq!(
        (live(&before, 0), live(&before, 1)),
        (4, 0),
        "alive, nothing yet"
    );
    let after = run(def, 32);
    assert_eq!((live(&after, 0), live(&after, 1)), (0, 12), "3 per death");
    for r in after.batches()[1].rows() {
        assert_eq!(r.position, at, "at the dead spark");
    }
}

// spec: SFX-141
#[test]
fn children_spawn_at_births_and_inherit_the_parents_velocity() {
    let parent = EmitterDef::new("a")
        .rate(60.0)
        .capacity(256)
        .lifetime(100.0, 0.0)
        .speed(2.0, 0.0);
    let def = EffectDef::new("born")
        .emitter(parent)
        .emitter(child("b", "a", TriggerEvent::Birth, 2).inherit_velocity(1.0));
    let fx = run(def, 30);
    assert_eq!(live(&fx, 1), 2 * live(&fx, 0));
    assert!(live(&fx, 0) > 20);
    let parent_speeds: Vec<f32> = fx.batches()[0]
        .rows()
        .iter()
        .map(|r| r.velocity.length())
        .collect();
    for r in fx.batches()[1].rows() {
        assert!(
            (r.velocity.length() - 2.0).abs() < 1e-5,
            "the parent's speed"
        );
    }
    assert!(parent_speeds.iter().all(|v| (v - 2.0).abs() < 1e-5));
}

// spec: SFX-141
#[test]
fn children_spawn_at_each_interval_of_a_parents_life() {
    let def = EffectDef::new("trail")
        .emitter(burst_at("spark", Vec3::ZERO, 1, 10.0))
        .emitter(child(
            "puff",
            "spark",
            TriggerEvent::Every { interval: 0.25 },
            1,
        ));
    // 63 steps: the age passes 0.25, 0.5, 0.75 and 1.0.
    assert_eq!(live(&run(def.clone(), 63), 1), 4);
    assert_eq!(live(&run(def, 14), 1), 0);
    assert_eq!(passes(0.2, 0.3, 0.25), 1);
    assert_eq!(passes(-0.1, 0.1, 0.25), 0);
    assert_eq!(passes(0.0, 1.0, 0.25), 4);
    assert_eq!(passes(0.0, 100.0, 0.001), 64, "at most MAX_PASSES");
    assert_eq!(passes(0.0, 1.0, 0.0), 0);
    assert_eq!(passes(0.0, 1.0, f32::NAN), 0);
}

// spec: SFX-141
#[test]
fn a_child_of_a_child_spawns_at_its_births() {
    let def = EffectDef::new("chain")
        .emitter(burst_at("a", Vec3::ZERO, 2, 0.2))
        .emitter(child("b", "a", TriggerEvent::Death, 2))
        .emitter(child("c", "b", TriggerEvent::Birth, 3));
    let fx = run(def, 20);
    assert_eq!((live(&fx, 1), live(&fx, 2)), (4, 12));
    // A child listed before its parent sees deaths, not the births its parent's trigger made.
    let early = EffectDef::new("order")
        .emitter(child("c", "b", TriggerEvent::Birth, 3))
        .emitter(burst_at("a", Vec3::ZERO, 2, 0.2))
        .emitter(child("b", "a", TriggerEvent::Death, 2));
    let fx = run(early, 20);
    assert_eq!((live(&fx, 2), live(&fx, 0)), (4, 0));
}

// spec: SFX-141
#[test]
fn a_trigger_without_a_proper_parent_spawns_nothing_and_fails_validation() {
    let lonely = EffectDef::new("x")
        .emitter(burst_at("a", Vec3::ZERO, 2, 0.1))
        .emitter(child("b", "nobody", TriggerEvent::Death, 2))
        .emitter(child("c", "c", TriggerEvent::Birth, 2));
    assert_eq!(child_parents(&lonely.emitters), vec![None, None, None]);
    let fx = run(lonely.clone(), 20);
    assert_eq!((live(&fx, 1), live(&fx, 2)), (0, 0));
    let errors = param::validate(&lonely).unwrap_err();
    assert!(
        errors.iter().any(|e| e.path == "b.trigger.parent"),
        "{errors:?}"
    );
    assert!(
        errors.iter().any(|e| e.path == "c.trigger.parent"),
        "{errors:?}"
    );
}

// spec: SFX-141
#[test]
fn children_are_deterministic_and_limited_by_their_capacity() {
    let def = EffectDef::new("d")
        .emitter(
            EmitterDef::new("a")
                .rate(200.0)
                .capacity(512)
                .lifetime(0.3, 0.5)
                .speed(3.0, 0.5),
        )
        .emitter(
            child("b", "a", TriggerEvent::Death, 5)
                .capacity(40)
                .speed(1.0, 0.5),
        );
    let bits = |fx: &EffectInstance| -> Vec<Vec<u32>> {
        fx.batches()
            .iter()
            .map(|b| b.data.iter().map(|x| x.to_bits()).collect())
            .collect()
    };
    let (x, y) = (run(def.clone(), 90), run(def, 90));
    assert_eq!(bits(&x), bits(&y));
    assert_eq!(live(&x, 1), 40, "full, never more");
}

// spec: SFX-141
#[test]
fn a_trigger_is_data_parameters_and_follows_renames_and_removals() {
    let mut def = EffectDef::new("t")
        .emitter(burst_at("sparks", Vec3::ZERO, 1, 1.0))
        .emitter(EmitterDef::new("smoke"));
    assert!(
        !simple_effects::io::to_ron(&def)
            .unwrap()
            .contains("trigger")
    );
    // Turned on: the first other emitter is the parent.
    param::set(&mut def, "smoke.trigger", 2.0).unwrap();
    let t = def.emitters[1].trigger.clone().unwrap();
    assert_eq!(
        (t.parent.as_str(), t.event, t.count),
        ("sparks", TriggerEvent::Death, 1)
    );
    param::set(&mut def, "smoke.trigger", 3.0).unwrap();
    param::set(&mut def, "smoke.trigger.interval", 0.5).unwrap();
    param::set(&mut def, "smoke.trigger.count", 4.0).unwrap();
    assert_eq!(
        def.emitters[1].trigger.as_ref().unwrap().event,
        TriggerEvent::Every { interval: 0.5 }
    );
    let doc = param::params(&def)
        .into_iter()
        .find(|p| p.path == "smoke.trigger")
        .unwrap();
    assert!(doc.description.contains("child"), "{}", doc.description);
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(ron.contains("parent: \"sparks\""), "{ron}");
    assert_eq!(simple_effects::io::from_ron(&ron).unwrap(), def);
    let rust = simple_effects::codegen::to_rust(&def);
    assert!(
        rust.contains("trigger: Some(Trigger { parent: \"sparks\".into(), event: TriggerEvent::Every { interval: 0.5 }, count: 4, every: 1 })"),
        "{rust}"
    );
    // The parent renamed: the child follows; removed: the child is an ordinary emitter.
    def.rename_emitter(0, "embers").unwrap();
    assert_eq!(def.emitters[1].trigger.as_ref().unwrap().parent, "embers");
    let removed = def.remove_emitter(0).unwrap();
    assert_eq!(removed.children, vec!["smoke".to_string()]);
    assert_eq!(def.emitters[0].trigger, None);
    // Off again.
    let mut def = EffectDef::new("u")
        .emitter(EmitterDef::new("a"))
        .emitter(child("b", "a", TriggerEvent::Birth, 1));
    param::set(&mut def, "b.trigger", 0.0).unwrap();
    assert_eq!(def.emitters[1].trigger, None);
}

/// A still parent that bears one particle every `period` seconds, each living `life`.
fn ticking(name: &str, period: f32, life: f32) -> EmitterDef {
    EmitterDef::new(name)
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count: 1,
            repeat: Some(period),
            ..Default::default()
        })
        .capacity(64)
        .lifetime(life, 0.0)
        .speed(0.0, 0.0)
}

fn bits(fx: &EffectInstance) -> Vec<Vec<u32>> {
    fx.batches()
        .iter()
        .map(|b| b.data.iter().map(|x| x.to_bits()).collect())
        .collect()
}

fn step(fx: &mut EffectInstance, n: usize) {
    for _ in 0..n {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    }
}

// spec: SFX-270
#[test]
fn a_child_spawns_at_every_nth_event_counted_since_the_start() {
    // Ten sparks die at once: every third death (the 1st, 4th, 7th, 10th) puts two puffs.
    let at = Vec3::new(1.0, 2.0, 0.0);
    let nth = |every: u32| {
        EffectDef::new("die")
            .emitter(burst_at("sparks", at, 10, 0.5))
            .emitter(child("smoke", "sparks", TriggerEvent::Death, 2).trigger_every(every))
    };
    assert_eq!(live(&run(nth(3), 40), 1), 8);
    assert_eq!(live(&run(nth(1), 40), 1), 20, "every 1: each");
    assert_eq!(live(&run(nth(0), 40), 1), 20, "0 counts as 1");
    assert_eq!(live(&run(nth(11), 40), 1), 2, "only the first");
    // Every 1 is the plain child, bit for bit.
    let plain = EffectDef::new("die")
        .emitter(burst_at("sparks", at, 10, 0.5))
        .emitter(child("smoke", "sparks", TriggerEvent::Death, 2));
    assert_eq!(bits(&run(nth(1), 40)), bits(&run(plain, 40)));
    // Runs are bit for bit.
    assert_eq!(bits(&run(nth(3), 40)), bits(&run(nth(3), 40)));
    // Deaths in different updates are counted across them: a death every 0.1 s, one child
    // takes every third, another each.
    let def = EffectDef::new("tick")
        .emitter(ticking("p", 0.1, 0.05))
        .emitter(child("all", "p", TriggerEvent::Death, 1))
        .emitter(child("third", "p", TriggerEvent::Death, 1).trigger_every(3));
    let mut fx = EffectInstance::new(Arc::new(def), 3);
    let mut most = 0;
    for _ in 0..200 {
        step(&mut fx, 1);
        let (all, third) = (live(&fx, 1), live(&fx, 2));
        assert_eq!(third, all.div_ceil(3), "{all} deaths");
        most = most.max(all);
    }
    assert!(most >= 30, "{most}");
}

// spec: SFX-270
#[test]
fn each_interval_passed_is_an_event_of_its_own() {
    // One spark passing 0.25, 0.5, 0.75 and 1.0.
    let def = |every: u32| {
        EffectDef::new("trail")
            .emitter(burst_at("spark", Vec3::ZERO, 1, 10.0))
            .emitter(
                child("puff", "spark", TriggerEvent::Every { interval: 0.25 }, 1)
                    .trigger_every(every),
            )
    };
    assert_eq!(live(&run(def(2), 63), 1), 2, "the 1st and 3rd");
    assert_eq!(live(&run(def(3), 63), 1), 2, "the 1st and 4th");
    // The passes of one update (a long step over three intervals) are counted one by one.
    let mut fx = EffectInstance::new(Arc::new(def(2)), 3);
    step(&mut fx, 1);
    fx.update(0.8, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(live(&fx, 1), 2, "passes 0.25, 0.5, 0.75: the 1st and 3rd");
    assert_eq!(multiples(0, 3, 2), 2);
    assert_eq!(multiples(3, 5, 2), 1);
    assert_eq!(multiples(4, 4, 2), 0);
    assert_eq!(multiples(5, 2, 2), 0);
    assert_eq!(multiples(0, 7, 0), 7, "0 counts as 1");
}

// spec: SFX-270
#[test]
fn a_changed_trigger_counts_afresh_and_a_disabled_child_counts_none() {
    let def = |every: u32| {
        EffectDef::new("tick")
            .emitter(ticking("p", 0.1, 0.05))
            .emitter(child("c", "p", TriggerEvent::Death, 1).trigger_every(every))
    };
    // Four deaths by 0.4 s (at 0.05, 0.15, 0.25, 0.35): the 1st and 4th spawn.
    let mut fx = EffectInstance::new(Arc::new(def(3)), 3);
    step(&mut fx, 24);
    assert_eq!(live(&fx, 1), 2);
    // Kept as it is, the fifth death is the count 4: none.
    let mut same = EffectInstance::new(Arc::new(def(3)), 3);
    step(&mut same, 24);
    assert!(same.set_def(Arc::new(def(3))));
    // Every 2 from now: the fifth death is the count 0 of the new trigger: one more.
    assert!(fx.set_def(Arc::new(def(2))));
    step(&mut fx, 6);
    step(&mut same, 6);
    assert_eq!((live(&fx, 1), live(&same, 1)), (3, 2));
    // Disabled for two deaths: they are not counted; enabled again, the next death is the
    // count 1 (none) and the one after the count 2 (one).
    let mut off = def(2);
    off.emitters[1].enabled = false;
    let mut fx = EffectInstance::new(Arc::new(def(2)), 3);
    step(&mut fx, 6);
    assert_eq!(live(&fx, 1), 1, "the 1st death");
    assert!(fx.set_def(Arc::new(off)));
    step(&mut fx, 12);
    // Switched off, its particles vanished (SFX-102).
    assert_eq!(live(&fx, 1), 0);
    assert!(fx.set_def(Arc::new(def(2))));
    step(&mut fx, 6);
    assert_eq!(live(&fx, 1), 0, "the count 1: none");
    step(&mut fx, 6);
    assert_eq!(live(&fx, 1), 1, "the count 2: one");
}

// spec: SFX-270
#[test]
fn every_nth_is_data_a_parameter_and_rust() {
    let mut def = EffectDef::new("t")
        .emitter(burst_at("sparks", Vec3::ZERO, 1, 1.0))
        .emitter(child("smoke", "sparks", TriggerEvent::Death, 2));
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(!ron.contains("every"), "left out at 1: {ron}");
    param::set(&mut def, "smoke.trigger.every", 3.4).unwrap();
    assert_eq!(def.emitters[1].trigger.as_ref().unwrap().every, 3);
    let p = param::params(&def)
        .into_iter()
        .find(|p| p.path == "smoke.trigger.every")
        .unwrap();
    assert!(
        matches!(p.kind, param::ParamKind::Int { min: 1, .. }) && !p.structural,
        "{p:?}"
    );
    assert!(p.description.contains("n-th"), "{}", p.description);
    let paths: Vec<String> = param::params(&def).into_iter().map(|p| p.path).collect();
    let at = |s: &str| paths.iter().position(|p| p == s).unwrap();
    assert_eq!(at("smoke.trigger.every"), at("smoke.trigger.count") + 1);
    param::set(&mut def, "smoke.trigger.every", 0.0).unwrap();
    assert_eq!(
        def.emitters[1].trigger.as_ref().unwrap().every,
        1,
        "at least 1"
    );
    param::set(&mut def, "smoke.trigger.every", 3.0).unwrap();
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(ron.contains("every: 3"), "{ron}");
    assert_eq!(simple_effects::io::from_ron(&ron).unwrap(), def);
    let rust = simple_effects::codegen::to_rust(&def);
    assert!(
        rust.contains("event: TriggerEvent::Death, count: 2, every: 3 })"),
        "{rust}"
    );
    // A file of before reads 1.
    let old = ron.replace("every: 3,", "");
    assert_ne!(old, ron);
    let read = simple_effects::io::from_ron(&old).unwrap();
    assert_eq!(read.emitters[1].trigger.as_ref().unwrap().every, 1);
    // The builder sets nothing on an emitter without a trigger.
    assert_eq!(EmitterDef::new("x").trigger_every(4).trigger, None);
}

// spec: SFX-270
#[test]
fn a_gpu_child_is_thinned_as_a_cpu_child() {
    let parent = || {
        EmitterDef::new("sparks")
            .rate(120.0)
            .capacity(256)
            .lifetime(0.2, 0.5)
            .speed(2.0, 0.5)
    };
    let child = || {
        EmitterDef::new("puffs")
            .rate(0.0)
            .capacity(512)
            .lifetime(1.0, 0.3)
            .speed(0.5, 0.5)
            .trigger("sparks", TriggerEvent::Death, 2)
            .trigger_every(3)
    };
    let mut cpu = EffectInstance::new(
        Arc::new(EffectDef::new("fx").emitter(parent()).emitter(child())),
        7,
    );
    let gpu_def = EffectDef::new("fx")
        .emitter(parent())
        .emitter(child().simulation(simple_effects::Simulation::Gpu));
    assert!(simple_effects::gpu::effective(&gpu_def, 1));
    let mut fx = EffectInstance::new(Arc::new(gpu_def), 7);
    fx.set_gpu(true);
    let mut born = 0;
    for k in 0..90 {
        step(&mut cpu, 1);
        step(&mut fx, 1);
        assert_eq!(cpu.live_of(1), fx.live_of(1), "update {k}");
        born += fx.gpu_frame(1).unwrap().spawns.len();
    }
    assert!(born > 50, "{born}");
}

proptest::proptest! {
    // spec: SFX-270
    #[test]
    fn every_nth_of_n_deaths_spawns_their_multiples(n in 0u32..40, every in 1u32..7, count in 0u32..4) {
        let def = EffectDef::new("die")
            .emitter(burst_at("sparks", Vec3::ZERO, n, 0.5))
            .emitter(child("smoke", "sparks", TriggerEvent::Death, count).trigger_every(every));
        let got = live(&run(def, 40), 1) as u32;
        proptest::prop_assert_eq!(got, n.div_ceil(every) * count);
    }

    // spec: SFX-270
    #[test]
    fn multiples_count_as_a_walk_does(from in 0u64..200, len in 0u64..200, every in 0u64..9) {
        let walk = (from..from + len).filter(|j| j % every.max(1) == 0).count() as u64;
        proptest::prop_assert_eq!(multiples(from, from + len, every), walk);
    }
}

// spec: SFX-270
#[test]
fn events_count_with_a_full_pool_or_none_spawned_and_a_restart_counts_afresh() {
    // A full child still counts: 10 deaths at once into room for 2, every 3, count 2: the 1st
    // spawns (2, full); then ten more deaths counted from 10 (the 10th, 13th, 16th, 19th).
    let def = |count: u32, capacity: u32| {
        EffectDef::new("die")
            .emitter(ticking("sparks", 0.5, 0.1).burst(Burst {
                time: 0.0,
                count: 9,
                repeat: Some(0.5),
                ..Default::default()
            }))
            .emitter(
                child("smoke", "sparks", TriggerEvent::Death, count)
                    .trigger_every(3)
                    .capacity(capacity)
                    .lifetime(0.4, 0.0),
            )
    };
    // Each 0.5 s ten deaths (one plus nine), each child living 0.4 s so the pool empties
    // between. With room for every particle: counts 0..10 spawn at 0, 3, 6, 9 (four events);
    // the next ten (10..20) at 12, 15, 18 (three).
    let alive_after = |count: u32, capacity: u32, steps: usize| {
        let mut fx = EffectInstance::new(Arc::new(def(count, capacity)), 3);
        step(&mut fx, steps);
        live(&fx, 1)
    };
    assert_eq!(alive_after(1, 64, 8), 4);
    assert_eq!(alive_after(1, 64, 38), 3);
    // Room for one: the first ten still count, so the second ten spawn at 12, 15, 18 alike.
    assert_eq!(alive_after(1, 1, 8), 1);
    assert_eq!(alive_after(1, 1, 38), 1);
    assert_eq!(alive_after(2, 64, 38), 6);
    // Nothing spawned (a density of 0) still counts: the first ten at density 0, the next ten
    // at 1 (the trigger unchanged) spawn at 12, 15, 18, not afresh at 0, 3, 6, 9.
    let mut none = def(1, 64);
    none.emitters[1].quick.density = 0.0;
    let mut fx = EffectInstance::new(Arc::new(none), 3);
    step(&mut fx, 8);
    assert_eq!(live(&fx, 1), 0);
    assert!(fx.set_def(Arc::new(def(1, 64))));
    step(&mut fx, 30);
    assert_eq!(live(&fx, 1), 3);
    // A restart counts from 0 again: the same as a fresh instance.
    let mut fx = EffectInstance::new(Arc::new(def(1, 64)), 3);
    step(&mut fx, 38);
    fx.restart();
    step(&mut fx, 8);
    assert_eq!(live(&fx, 1), 4);
}

// spec: SFX-270
#[test]
fn a_trigger_changed_and_back_between_events_counts_afresh() {
    let def = |every: u32| {
        EffectDef::new("tick")
            .emitter(ticking("p", 0.1, 0.05))
            .emitter(child("c", "p", TriggerEvent::Death, 1).trigger_every(every))
    };
    // Deaths at 0.05, 0.15, …: after the 2nd (count 1, none), every 2 for one frame without
    // an event and back to 3: the 3rd death is the count 0 again, so it spawns.
    let mut fx = EffectInstance::new(Arc::new(def(3)), 3);
    step(&mut fx, 12);
    assert_eq!(live(&fx, 1), 1);
    assert!(fx.set_def(Arc::new(def(2))));
    step(&mut fx, 1);
    assert!(fx.set_def(Arc::new(def(3))));
    step(&mut fx, 5);
    assert_eq!(live(&fx, 1), 2, "afresh: the 3rd death spawns");
}

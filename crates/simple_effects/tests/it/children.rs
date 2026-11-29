//! Child emitters (spec docs/spec.md SFX-141): particles spawned at another emitter's
//! particles' births, deaths and intervals.

use simple_effects::effect::{child_parents, passes};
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
        rust.contains("trigger: Some(Trigger { parent: \"sparks\".into(), event: TriggerEvent::Every { interval: 0.5 }, count: 4 })"),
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

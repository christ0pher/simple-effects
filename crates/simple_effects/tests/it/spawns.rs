//! Effects spawned at particle events (spec docs/spec.md SFX-191).

use simple_effects::glam::{Affine3A, Vec3};
use simple_effects::{
    Burst, EffectDef, EffectInstance, EffectSpawn, EffectSpawnRequest, EmitterDef, Inputs, Prop,
    Shape, SpawnOn, codegen, io, param,
};
use std::sync::Arc;

/// `count` particles at 0.05 s and every 0.1 s after (one firing an update of 0.1 s), living
/// 0.15 s, straight along −Z.
fn popper(count: u32, rules: Vec<EffectSpawn>) -> EffectDef {
    let mut e = EmitterDef::new("pop")
        .rate(Prop::Const(0.0))
        .shape(Shape::Cone {
            half_angle: 0.0,
            radius: 0.0,
            inner_angle: 0.0,
            min_distance: 0.0,
            max_distance: 0.0,
            sampling: Default::default(),
        })
        .lifetime(Prop::Const(0.15), 0.0)
        .burst(Burst {
            time: 0.05,
            count,
            repeat: Some(0.1),
            ..Burst::default()
        });
    e.spawn_effects = rules;
    EffectDef::new("t").emitter(e)
}

fn rule(on: SpawnOn, effect: &str, every: u32, limit: u32) -> EffectSpawn {
    EffectSpawn {
        on,
        effect: effect.into(),
        every,
        limit,
    }
}

fn play(def: &EffectDef, updates: usize) -> Vec<Vec<EffectSpawnRequest>> {
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 5);
    (0..updates)
        .map(|_| {
            fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
            assert!(fx.events().is_empty(), "spawns report no events");
            fx.effect_spawns().to_vec()
        })
        .collect()
}

// spec: SFX-191
#[test]
fn each_rule_spawns_at_its_events_where_they_happen() {
    let def = popper(
        2,
        vec![
            rule(SpawnOn::Death, "puff", 1, 4),
            rule(SpawnOn::Burst, "flash", 1, 4),
        ],
    );
    let frames = play(&def, 3);
    // Update 0: one firing (the burst rule) at the emitter; no deaths yet.
    let names = |f: &[EffectSpawnRequest]| f.iter().map(|r| r.effect.clone()).collect::<Vec<_>>();
    assert_eq!(names(&frames[0]), ["flash"]);
    assert_eq!(frames[0][0].position, Vec3::ZERO);
    // Update 1 (0.1..0.2): the two die at 0.2 (rule 0 first), then the next firing (rule 1).
    assert_eq!(names(&frames[1]), ["puff", "puff", "flash"]);
    for r in &frames[1][..2] {
        assert_eq!((r.emitter, r.rule), (0, 0));
        assert!(r.position.z < -0.1, "{r:?}");
        assert!((r.velocity - Vec3::NEG_Z).length() < 1e-5);
    }
    // Each request its own seed.
    assert_ne!(frames[1][0].seed, frames[1][1].seed);
}

// spec: SFX-191
#[test]
fn every_counts_across_updates_and_limit_caps_one_update() {
    // 3 births an update; every 2nd birth, at most 1 an update.
    let def = popper(3, vec![rule(SpawnOn::Birth, "b", 2, 1)]);
    let counts: Vec<usize> = play(&def, 4).iter().map(Vec::len).collect();
    assert_eq!(counts, [1, 1, 1, 1]);
    // Without a limit: births 0, 2 | 4 | 6, 8 | 10 (of 3 an update).
    let def = popper(3, vec![rule(SpawnOn::Birth, "b", 2, 64)]);
    let counts: Vec<usize> = play(&def, 4).iter().map(Vec::len).collect();
    assert_eq!(counts, [2, 1, 2, 1]);
    // A limit of 0 and an empty name spawn nothing; the empty name still counts its events.
    let def = popper(
        3,
        vec![
            rule(SpawnOn::Birth, "b", 1, 0),
            rule(SpawnOn::Birth, "", 1, 4),
        ],
    );
    assert!(play(&def, 3).iter().all(Vec::is_empty));
}

// spec: SFX-191
#[test]
fn spawn_rules_never_change_the_particles_and_are_deterministic() {
    let plain = popper(4, vec![]);
    let spawning = popper(4, vec![rule(SpawnOn::Death, "puff", 1, 4)]);
    let run = |def: &EffectDef| {
        let mut fx = EffectInstance::new(Arc::new(def.clone()), 5);
        (0..20)
            .map(|_| {
                fx.update(0.05, &Inputs::default(), Affine3A::IDENTITY);
                (fx.batches().to_vec(), fx.effect_spawns().to_vec())
            })
            .collect::<Vec<_>>()
    };
    let (a, b) = (run(&plain), run(&spawning));
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(x.0, y.0);
    }
    assert_eq!(b, run(&spawning));
    assert!(b.iter().any(|f| !f.1.is_empty()));
}

// spec: SFX-191
#[test]
fn spawn_rules_are_parameters_files_and_code() {
    let mut def = EffectDef::new("t").emitter(EmitterDef::new("e"));
    assert!(!io::to_ron(&def).unwrap().contains("spawn_effects"));
    assert!(param::set(&mut def, "e.spawn_effects", 1.0).unwrap());
    assert_eq!(def.emitters[0].spawn_effects, [EffectSpawn::default()]);
    assert_eq!(
        EffectSpawn::default(),
        rule(SpawnOn::Death, "", 1, 4),
        "a new rule"
    );
    assert!(!param::set(&mut def, "e.spawn_effects[0].on", 2.0).unwrap());
    assert!(!param::set(&mut def, "e.spawn_effects[0].every", 3.0).unwrap());
    assert!(!param::set(&mut def, "e.spawn_effects[0].limit", 2.0).unwrap());
    def.emitters[0].spawn_effects[0].effect = "sparks".into();
    assert_eq!(
        def.emitters[0].spawn_effects[0],
        rule(SpawnOn::Burst, "sparks", 3, 2)
    );
    let list = param::params(&def);
    for k in [
        "spawn_effects",
        "spawn_effects[0].on",
        "spawn_effects[0].every",
        "spawn_effects[0].limit",
    ] {
        let p = list.iter().find(|p| p.path == format!("e.{k}")).unwrap();
        assert!(!p.title.is_empty() && !p.description.is_empty(), "{k}");
    }
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("spawn_effects"), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    // Left-out numbers read as their defaults.
    let short = text.replace("every: 3,", "").replace("limit: 2,", "");
    let read = io::from_ron(&short).unwrap();
    assert_eq!(
        read.emitters[0].spawn_effects[0],
        rule(SpawnOn::Burst, "sparks", 1, 4)
    );
    assert!(codegen::to_rust(&def).contains(
        "EffectSpawn { on: SpawnOn::Burst, effect: \"sparks\".into(), every: 3, limit: 2 }"
    ));
    assert!(param::set(&mut def, "e.spawn_effects", 0.0).unwrap());
    assert!(!io::to_ron(&def).unwrap().contains("spawn_effects"));
}

// spec: SFX-191
#[test]
fn burst_spawns_differ_by_instance_and_emitter() {
    let def = popper(1, vec![rule(SpawnOn::Burst, "boom", 1, 4)]);
    let seeds = |seed: u64, def: &EffectDef| {
        let mut fx = EffectInstance::new(Arc::new(def.clone()), seed);
        fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
        fx.effect_spawns()
            .iter()
            .map(|r| r.seed)
            .collect::<Vec<_>>()
    };
    assert_ne!(seeds(1, &def), seeds(2, &def));
    // Two emitters with the same rule: each its own seed.
    let mut two = def.clone();
    let mut other = two.emitters[0].clone();
    other.name = "pop2".into();
    two.emitters.push(other);
    let s = seeds(1, &two);
    assert_eq!(s.len(), 2);
    assert_ne!(s[0], s[1]);
}

// spec: SFX-191
#[test]
fn events_keep_only_the_reported_kinds_when_rules_gather_others() {
    let mut def = popper(2, vec![rule(SpawnOn::Birth, "b", 1, 4)]);
    def.emitters[0].events.death = true;
    let mut fx = EffectInstance::new(Arc::new(def), 5);
    let mut kinds = Vec::new();
    let mut spawns = 0;
    for _ in 0..3 {
        fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
        kinds.extend(fx.events().iter().map(|e| e.kind));
        spawns += fx.effect_spawns().len();
    }
    // Births make requests but are no events; deaths are events.
    assert!(spawns >= 4);
    assert!(!kinds.is_empty());
    assert!(
        kinds
            .iter()
            .all(|k| *k == simple_effects::ParticleEventKind::Death),
        "{kinds:?}"
    );
    // A triggered child's births are gathered for its own rule.
    let parent = popper(2, vec![]).emitters.remove(0);
    let mut kid = EmitterDef::new("kid").rate(Prop::Const(0.0)).trigger(
        "pop",
        simple_effects::TriggerEvent::Birth,
        1,
    );
    kid.spawn_effects = vec![rule(SpawnOn::Birth, "k", 1, 8)];
    let def = EffectDef::new("t").emitter(parent).emitter(kid);
    let frames = play(&def, 1);
    assert_eq!(frames[0].len(), 2);
    assert!(frames[0].iter().all(|r| r.emitter == 1 && r.effect == "k"));
}

// spec: SFX-191
#[test]
fn a_live_edit_of_the_rules_counts_afresh() {
    // Every 2nd birth of 3 an update: counted 0..2, then the rules change.
    let def = popper(3, vec![rule(SpawnOn::Birth, "a", 2, 64)]);
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 5);
    fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(fx.effect_spawns().len(), 2);
    // Unchanged, the count goes on: births 3, 4, 5 take 4 only.
    fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(fx.effect_spawns().len(), 1);
    // A new rule in front: both count from 0 (births 6, 7, 8 take 6 and 8 for each).
    let mut edited = def.clone();
    edited.emitters[0]
        .spawn_effects
        .insert(0, rule(SpawnOn::Birth, "b", 2, 64));
    fx.set_def(Arc::new(edited));
    fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
    let names: Vec<String> = fx
        .effect_spawns()
        .iter()
        .map(|r| r.effect.clone())
        .collect();
    assert_eq!(names, ["b", "b", "a", "a"]);
}

// spec: SFX-191
#[test]
fn every_field_of_a_rule_may_be_left_out_of_a_file() {
    let mut def = EffectDef::new("t").emitter(EmitterDef::new("e"));
    def.emitters[0].spawn_effects = vec![rule(SpawnOn::Burst, "x", 7, 9)];
    let text = io::to_ron(&def).unwrap();
    let (start, rest) = text.split_once("EffectSpawn(").unwrap();
    let end = rest.find(')').unwrap();
    let text = format!("{start}EffectSpawn(){}", &rest[end + 1..]);
    let def = io::from_ron(&text).unwrap();
    assert_eq!(def.emitters[0].spawn_effects, [EffectSpawn::default()]);
    assert_eq!(EffectSpawn::default(), rule(SpawnOn::Death, "", 1, 4));
}

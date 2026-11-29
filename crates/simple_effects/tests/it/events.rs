//! An emitter's events out of the effect (spec docs/spec.md SFX-189).

use simple_effects::glam::{Affine3A, Quat, Vec3};
use simple_effects::{
    Burst, EffectDef, EffectInstance, Emission, EmitterDef, EmitterEvents, Inputs,
    ParticleEventKind, Prop, Shape, Simulation, Space, TriggerEvent, codegen, io, param,
};
use std::sync::Arc;

const ALL: EmitterEvents = EmitterEvents {
    birth: true,
    death: true,
    burst: true,
};

/// A burst of `count` at 0, living `life` seconds, moving at 1 unit/s along −Z.
fn burst(name: &str, count: u32, life: f32) -> EmitterDef {
    let mut e = EmitterDef::new(name)
        .rate(Prop::Const(0.0))
        // Straight along −Z.
        .shape(Shape::Cone {
            half_angle: 0.0,
            radius: 0.0,
            inner_angle: 0.0,
            min_distance: 0.0,
            max_distance: 0.0,
            sampling: Default::default(),
        })
        .lifetime(Prop::Const(life), 0.0)
        .burst(Burst {
            time: 0.0,
            count,
            ..Burst::default()
        });
    e.events = ALL;
    e
}

fn run(def: &EffectDef, steps: usize, at: Affine3A) -> Vec<Vec<simple_effects::ParticleEvent>> {
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 3);
    (0..steps)
        .map(|_| {
            fx.update(0.1, &Inputs::default(), at);
            fx.events().to_vec()
        })
        .collect()
}

// spec: SFX-189
#[test]
fn a_burst_reports_its_firing_its_births_and_later_its_deaths() {
    let def = EffectDef::new("t").emitter(burst("b", 3, 0.25));
    let at = Affine3A::from_translation(Vec3::new(1.0, 2.0, 3.0));
    let frames = run(&def, 5, at);
    // Update 0: the firing (3 emitted, at the emitter's origin), then 3 births.
    let first = &frames[0];
    assert_eq!(first.len(), 4, "{first:?}");
    assert_eq!(
        first[0].kind,
        ParticleEventKind::Burst { burst: 0, count: 3 }
    );
    assert_eq!(first[0].position, Vec3::new(1.0, 2.0, 3.0));
    assert_eq!((first[0].velocity, first[0].seed), (Vec3::ZERO, 0));
    assert!(
        first[1..]
            .iter()
            .all(|e| e.kind == ParticleEventKind::Birth)
    );
    // Births at the emitter, moving along −Z, each its own seed.
    for b in &first[1..] {
        assert!((b.velocity - Vec3::NEG_Z).length() < 1e-5, "{b:?}");
    }
    let seeds: Vec<u32> = first[1..].iter().map(|e| e.seed).collect();
    // Nothing in update 1; deaths once 0.25 s have passed (update 2, age 0.3), at their last
    // place, the same seeds.
    assert!(frames[1].is_empty(), "{:?}", frames[1]);
    let deaths = &frames[2];
    assert_eq!(deaths.len(), 3);
    assert!(deaths.iter().all(|e| e.kind == ParticleEventKind::Death));
    assert_eq!(deaths.iter().map(|e| e.seed).collect::<Vec<_>>(), seeds);
    for d in deaths {
        assert!(d.position.z < 3.0 - 0.15, "{d:?}");
    }
    assert!(frames[3].is_empty() && frames[4].is_empty());
}

// spec: SFX-189
#[test]
fn only_the_events_switched_on_are_reported_and_none_by_default() {
    let mut e = burst("b", 2, 0.15);
    e.events = EmitterEvents::default();
    let frames = run(
        &EffectDef::new("t").emitter(e.clone()),
        3,
        Affine3A::IDENTITY,
    );
    assert!(frames.iter().all(Vec::is_empty));
    e.events.death = true;
    let frames = run(&EffectDef::new("t").emitter(e), 3, Affine3A::IDENTITY);
    let kinds: Vec<_> = frames.iter().flatten().map(|e| e.kind).collect();
    assert_eq!(kinds, [ParticleEventKind::Death; 2]);
}

// spec: SFX-189
#[test]
fn a_burst_that_emits_nothing_still_reports_its_firing() {
    let mut e = burst("b", 4, 1.0).capacity(2);
    e.bursts.push(Burst {
        time: 0.15,
        count: 3,
        ..Burst::default()
    });
    let frames = run(&EffectDef::new("t").emitter(e), 3, Affine3A::IDENTITY);
    let fired: Vec<_> = frames
        .iter()
        .flatten()
        .filter_map(|e| match e.kind {
            ParticleEventKind::Burst { burst, count } => Some((burst, count)),
            _ => None,
        })
        .collect();
    // The first fills the pool's 2; the second finds it full.
    assert_eq!(fired, [(0, 2), (1, 0)]);
}

// spec: SFX-189
#[test]
fn the_order_is_deaths_bursts_births_per_emitter_then_children() {
    // `a` dies at 0.15 while it bursts again at 0.2; `kid` spawns at each of `a`'s deaths.
    let mut a = burst("a", 2, 0.15);
    a.bursts[0].repeat = Some(0.2);
    let mut kid =
        EmitterDef::new("kid")
            .rate(Prop::Const(0.0))
            .trigger("a", TriggerEvent::Death, 1);
    kid.events = EmitterEvents {
        birth: true,
        ..Default::default()
    };
    let frames = run(
        &EffectDef::new("t").emitter(a).emitter(kid),
        3,
        Affine3A::IDENTITY,
    );
    // Update 1 (age 0.1..0.2): a's deaths, a's burst, a's births, then the child's births.
    let kinds: Vec<(usize, ParticleEventKind)> =
        frames[1].iter().map(|e| (e.emitter, e.kind)).collect();
    assert_eq!(
        kinds,
        [
            (0, ParticleEventKind::Death),
            (0, ParticleEventKind::Death),
            (0, ParticleEventKind::Burst { burst: 0, count: 2 }),
            (0, ParticleEventKind::Birth),
            (0, ParticleEventKind::Birth),
            (1, ParticleEventKind::Birth),
            (1, ParticleEventKind::Birth),
        ]
    );
    // The child is born where its parent died.
    assert_eq!(frames[1][5].position, frames[1][0].position);
}

// spec: SFX-189
#[test]
fn a_local_emitter_reports_in_the_world() {
    let mut e = burst("b", 1, 1.0);
    e.space = Space::Local;
    let at = Affine3A::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        Vec3::new(5.0, 0.0, 0.0),
    );
    let frames = run(&EffectDef::new("t").emitter(e), 1, at);
    let birth = frames[0]
        .iter()
        .find(|e| e.kind == ParticleEventKind::Birth)
        .unwrap();
    // −Z turned a quarter about Y is −X.
    assert!((birth.velocity - Vec3::NEG_X).length() < 1e-5, "{birth:?}");
    assert!((birth.position.x - 5.0).abs() < 0.2, "{birth:?}");
}

// spec: SFX-189
#[test]
fn gpu_emitters_report_bursts_only_and_alchemy_no_bursts() {
    let e = burst("b", 3, 0.15).simulation(Simulation::Gpu);
    let def = EffectDef::new("t").emitter(e);
    let mut fx = EffectInstance::new(Arc::new(def), 1);
    fx.set_gpu(true);
    let mut kinds = Vec::new();
    for _ in 0..4 {
        fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
        kinds.extend(fx.events().iter().map(|e| e.kind));
    }
    assert_eq!(kinds, [ParticleEventKind::Burst { burst: 0, count: 3 }]);
    // Alchemy: births and deaths, no firings.
    let e = burst("b", 3, 0.15).emission(Emission::Alchemy);
    let frames = run(&EffectDef::new("t").emitter(e), 4, Affine3A::IDENTITY);
    let kinds: Vec<_> = frames.iter().flatten().map(|e| e.kind).collect();
    assert!(!kinds.is_empty());
    assert!(
        kinds
            .iter()
            .all(|k| !matches!(k, ParticleEventKind::Burst { .. })),
        "{kinds:?}"
    );
}

// spec: SFX-189
#[test]
fn events_never_change_the_particles() {
    let make = |events: EmitterEvents| {
        let mut e = EmitterDef::new("e")
            .rate(Prop::Const(60.0))
            .lifetime(Prop::Const(0.4), 0.3)
            .burst(Burst {
                time: 0.1,
                count: 5,
                repeat: Some(0.3),
                ..Burst::default()
            });
        e.events = events;
        let mut kid = EmitterDef::new("kid").trigger("e", TriggerEvent::Death, 2);
        kid.events = events;
        EffectDef::new("t").emitter(e).emitter(kid)
    };
    let play = |def: EffectDef| {
        let mut fx = EffectInstance::new(Arc::new(def), 9);
        let mut out = Vec::new();
        for f in 0..90 {
            let at = Affine3A::from_translation(Vec3::new(f as f32 * 0.05, 0.0, 0.0));
            fx.update(1.0 / 60.0, &Inputs::default(), at);
            out.push(fx.batches().to_vec());
        }
        out
    };
    assert_eq!(play(make(EmitterEvents::default())), play(make(ALL)));
}

// spec: SFX-189
#[test]
fn the_events_are_parameters_left_out_of_files_when_off() {
    let mut def = EffectDef::new("t").emitter(EmitterDef::new("e"));
    let text = io::to_ron(&def).unwrap();
    assert!(!text.contains("events"), "{text}");
    for k in ["birth", "death", "burst"] {
        let path = format!("e.events.{k}");
        let list = param::params(&def);
        let p = list.iter().find(|p| p.path == path).unwrap();
        assert_eq!(p.value, 0.0);
        assert!(!p.title.is_empty() && !p.description.is_empty(), "{path}");
    }
    assert!(!param::set(&mut def, "e.events.death", 1.0).unwrap());
    assert_eq!(
        def.emitters[0].events,
        EmitterEvents {
            death: true,
            ..Default::default()
        }
    );
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("death: true"), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    assert!(
        codegen::to_rust(&def)
            .contains("events: EmitterEvents { birth: false, death: true, burst: false }")
    );
    assert!(!param::set(&mut def, "e.events.death", 0.0).unwrap());
    assert!(!io::to_ron(&def).unwrap().contains("events"));
}

// spec: SFX-189
#[test]
fn a_kill_region_s_victims_are_deaths_before_their_lifetime() {
    use simple_effects::{Bounds, Field};
    // Moving along −Z at 1 unit/s, living 10 s; killed once outside a sphere of 0.25.
    let e = burst("b", 3, 10.0).field(Field::Kill {
        bounds: Bounds::Sphere {
            center: Vec3::ZERO,
            radius: 0.25,
        },
        inside: false,
    });
    let frames = run(&EffectDef::new("t").emitter(e), 5, Affine3A::IDENTITY);
    let deaths: Vec<usize> = frames
        .iter()
        .enumerate()
        .flat_map(|(f, evs)| {
            evs.iter()
                .filter(|e| e.kind == ParticleEventKind::Death)
                .map(move |_| f)
        })
        .collect();
    // All three cross 0.25 in the update ending at 0.3 s.
    assert_eq!(deaths, [2, 2, 2]);
}

// spec: SFX-189
#[test]
fn a_burst_fires_at_its_emitter_s_origin_through_the_instance() {
    let at = Affine3A::from_scale_rotation_translation(
        Vec3::splat(2.0),
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        Vec3::new(1.0, 0.0, 0.0),
    );
    // (0, 0, −1) scaled 2 and turned a quarter about Y is (−2, 0, 0), then moved by (1, 0, 0);
    // the emitter's own orientation turns its shape, not its origin.
    for space in [Space::World, Space::Local] {
        let mut e = burst("b", 1, 1.0).offset(Vec3::new(0.0, 0.0, -1.0));
        e.orientation = Vec3::new(0.0, 45.0, 0.0);
        e.space = space;
        let frames = run(&EffectDef::new("t").emitter(e), 1, at);
        let fired = frames[0]
            .iter()
            .find(|e| matches!(e.kind, ParticleEventKind::Burst { .. }))
            .unwrap();
        assert!(
            (fired.position - Vec3::new(-1.0, 0.0, 0.0)).length() < 1e-5,
            "{space:?}: {fired:?}"
        );
    }
}

// spec: SFX-189
#[test]
fn trails_beams_and_gpu_children_report_no_particles() {
    use simple_effects::{Facing, Strip};
    for strip in [
        Strip::Trail {
            length: 1.0,
            spacing: 0.1,
        },
        Strip::Beam {
            to: Vec3::X,
            segments: 4,
        },
    ] {
        let mut e = burst("b", 3, 1.0).strip(strip);
        e.appearance.facing = Facing::Ribbon { max_link: 0.0 };
        let frames = run(&EffectDef::new("t").emitter(e), 3, Affine3A::IDENTITY);
        assert!(frames.iter().all(Vec::is_empty), "{strip:?}: {frames:?}");
    }
    // A child on the GPU reports no births, its first update (still on the CPU) included.
    let mut parent = burst("a", 2, 1.0);
    parent.events = EmitterEvents::default();
    let mut kid = EmitterDef::new("kid")
        .rate(Prop::Const(0.0))
        .simulation(Simulation::Gpu)
        .trigger("a", TriggerEvent::Birth, 1);
    kid.events = ALL;
    let mut fx = EffectInstance::new(
        Arc::new(EffectDef::new("t").emitter(parent).emitter(kid)),
        1,
    );
    fx.set_gpu(true);
    let mut seen = Vec::new();
    for _ in 0..3 {
        fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
        seen.extend_from_slice(fx.events());
    }
    assert!(seen.is_empty(), "{seen:?}");
}

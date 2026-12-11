//! An emitter that pauses at a level of detail of 0 (spec docs/spec.md SFX-347): all or nothing
//! above 0, its particles left as they are and not drawn at 0, going on as though the pause had
//! not been.

use simple_effects::glam::{Affine3A, Vec3};
use simple_effects::light::LightSpread;
use simple_effects::{
    Burst, EffectDef, EffectInstance, EmitterDef, Inputs, LightDef, LodMode, ParticleBodies, Shape,
    Simulation, Space, TriggerEvent, codegen, io, param,
};
use std::sync::Arc;

const DT: f32 = 1.0 / 30.0;

/// Five particles thrown at once that live `life` s, taking the level of detail by `mode`.
fn thrown(mode: LodMode, life: f32) -> EmitterDef {
    EmitterDef::new("e")
        .shape(Shape::cone(0.4, 0.0))
        .rate(0.0)
        .speed(2.0, 0.3)
        .lifetime(life, 0.0)
        .burst(Burst {
            time: 0.0,
            count: 5,
            ..Default::default()
        })
        .capacity(16)
        .lod_mode(mode)
}

fn instance(def: EffectDef) -> EffectInstance {
    EffectInstance::new(Arc::new(def), 7)
}

/// One update at `lod`; whether it took the short path (SFX-287).
fn step(fx: &mut EffectInstance, lod: f32) -> bool {
    step_at(fx, lod, Affine3A::IDENTITY)
}

/// One update at `lod` with the effect at `at`.
fn step_at(fx: &mut EffectInstance, lod: f32, at: Affine3A) -> bool {
    let inputs = Inputs {
        lod,
        ..Inputs::default()
    };
    fx.update_slept(DT, &inputs, at)
}

/// The batches' counts and data, bit for bit.
fn bits(fx: &EffectInstance) -> Vec<(u32, Vec<u32>)> {
    fx.batches()
        .iter()
        .map(|b| (b.count, b.data.iter().map(|x| x.to_bits()).collect()))
        .collect()
}

// spec: SFX-347
#[test]
fn a_pausing_emitter_takes_the_level_of_detail_as_all_or_nothing() {
    // A surface: one particle that lives for ever, started at half the detail.
    let surface = |mode| {
        EmitterDef::new("surface")
            .rate(0.0)
            .lifetime(1.0e6, 0.0)
            .burst(Burst {
                time: 0.0,
                count: 1,
                ..Default::default()
            })
            .capacity(1)
            .lod_mode(mode)
    };
    for (mode, shown) in [(LodMode::Scale, 0), (LodMode::Pause, 1)] {
        let mut fx = instance(EffectDef::new("t").emitter(surface(mode)));
        step(&mut fx, 0.5);
        assert_eq!(fx.live(), shown, "{mode:?}");
        assert_eq!(fx.batches()[0].count as usize, shown, "{mode:?}");
    }
    // A rate at 0.3 of the detail for a second: a third of it scaled, all of it paused.
    for (mode, low, high) in [(LodMode::Scale, 8, 10), (LodMode::Pause, 29, 31)] {
        let e = EmitterDef::new("e")
            .rate(30.0)
            .lifetime(5.0, 0.0)
            .capacity(64);
        let mut fx = instance(EffectDef::new("t").emitter(e.lod_mode(mode)));
        for _ in 0..30 {
            step(&mut fx, 0.3);
        }
        assert!((low..=high).contains(&fx.live()), "{mode:?}: {}", fx.live());
    }
    // The factor itself: any value above 0 is 1, 0 is 0; scaled, the value.
    let ctx = simple_effects::prop::Ctx {
        intensity: 1.0,
        lod: 1.0,
        node_age: 0.0,
        particle_age_norm: 0.0,
        particle_speed: 0.0,
        params: [0.0; simple_effects::prop::MAX_PARAMS],
        strip: 0.0,
    };
    let e = EmitterDef::new("e");
    assert_eq!(e.count_factor(0.25, &ctx), 0.25);
    let e = e.lod_mode(LodMode::Pause);
    assert_eq!(e.count_factor(0.25, &ctx), 1.0);
    assert_eq!(e.count_factor(1e-6, &ctx), 1.0);
    assert_eq!(e.count_factor(0.0, &ctx), 0.0);
    let e = e.lod_scale(0.0);
    assert_eq!(e.count_factor(1.0, &ctx), 0.0, "a LOD curve at 0 pauses it");
}

// spec: SFX-347, SFX-287
#[test]
fn paused_particles_stay_undrawn_and_go_on_as_though_the_pause_had_not_been() {
    let def = EffectDef::new("t").emitter(thrown(LodMode::Pause, 100.0));
    let mut paused = instance(def.clone());
    let mut straight = instance(def);
    for _ in 0..10 {
        step(&mut paused, 1.0);
        step(&mut straight, 1.0);
    }
    assert_eq!(paused.live(), 5);
    // At 0: held, not drawn, asleep from the second update on (the first is the full step
    // that pauses it).
    let mut slept = 0;
    for _ in 0..20 {
        slept += usize::from(step(&mut paused, 0.0));
        assert_eq!(paused.live(), 5);
        assert_eq!(paused.batches()[0].count, 0);
        assert!(paused.batches()[0].data.is_empty());
    }
    assert!(slept >= 19, "slept {slept} of 20");
    // Back up: the same particles as a run that was never paused, bit for bit.
    for _ in 0..10 {
        step(&mut paused, 1.0);
        step(&mut straight, 1.0);
        assert_eq!(bits(&paused), bits(&straight));
    }
    // A scaled emitter's particles go on moving at 0 and are drawn.
    let mut scaled = instance(EffectDef::new("t").emitter(thrown(LodMode::Scale, 100.0)));
    step(&mut scaled, 1.0);
    let before = bits(&scaled);
    assert!(!step(&mut scaled, 0.0));
    assert_eq!(scaled.batches()[0].count, 5);
    assert_ne!(bits(&scaled), before);
}

// spec: SFX-347
#[test]
fn paused_particles_neither_die_nor_give_events_nor_light_and_hold_their_one_shot() {
    let mut e = thrown(LodMode::Pause, 0.5);
    e.events.death = true;
    // A child that follows the deaths, and lights on the particles.
    let child = EmitterDef::new("child")
        .rate(0.0)
        .lifetime(0.2, 0.0)
        .capacity(16)
        .trigger("e", simple_effects::TriggerEvent::Death, 1);
    let light = LightDef {
        count: 2,
        spread: LightSpread::Particles { emitter: 0 },
        ..LightDef::default()
    };
    // A one-shot: it finishes once its particles are gone, not while they are paused.
    let mut def = EffectDef::new("t").emitter(e).emitter(child).light(light);
    def.duration = Some(0.2);
    let mut fx = instance(def);
    for _ in 0..3 {
        step(&mut fx, 1.0);
    }
    assert!(fx.lights().iter().any(|l| l.intensity > 0.0));
    // Paused for a second, twice the particles' lifetime: none dies, nothing follows, dark.
    for _ in 0..30 {
        step(&mut fx, 0.0);
        assert_eq!(fx.live_of(0), 5);
        assert!(fx.events().is_empty());
        assert_eq!(fx.live_of(1), 0);
        assert!(fx.lights().iter().all(|l| l.intensity == 0.0));
        assert!(!fx.is_finished(), "its particles are held");
    }
    // Going on, they die when their half second is up: about 0.4 s later.
    let (mut deaths, mut children) = (0, 0);
    for k in 0..20 {
        step(&mut fx, 1.0);
        deaths += fx.events().len();
        children = children.max(fx.live_of(1));
        if k < 10 {
            assert_eq!(fx.live_of(0), 5, "update {k}");
        }
    }
    assert_eq!(deaths, 5);
    assert_eq!(fx.live_of(0), 0);
    assert_eq!(children, 5, "the child followed the deaths");
    for _ in 0..10 {
        step(&mut fx, 1.0);
    }
    assert!(fx.is_finished());
}

// spec: SFX-347
#[test]
fn an_emitter_on_the_gpu_takes_only_the_counts() {
    let e = EmitterDef::new("e")
        .rate(30.0)
        .lifetime(5.0, 0.0)
        .capacity(64)
        .simulation(Simulation::Gpu)
        .lod_mode(LodMode::Pause);
    let mut fx = instance(EffectDef::new("t").emitter(e));
    fx.set_gpu(true);
    for _ in 0..30 {
        step(&mut fx, 0.3);
    }
    let live = fx.live();
    assert!((29..=31).contains(&live), "{live}");
    // At 0 its slots go on ageing (the GPU's): it never takes the short path.
    for _ in 0..10 {
        assert!(!step(&mut fx, 0.0));
    }
}

// spec: SFX-347
#[test]
fn the_mode_is_a_parameter_left_out_of_files_when_it_scales() {
    let scaled = EffectDef::new("t").emitter(EmitterDef::new("e"));
    assert!(!io::to_ron(&scaled).unwrap().contains("lod_mode"));
    assert!(!codegen::to_rust(&scaled).contains("lod_mode"));
    let mut paused = scaled.clone();
    param::set(&mut paused, "e.lod_mode", 1.0).unwrap();
    assert_eq!(paused.emitters[0].lod_mode, LodMode::Pause);
    assert_eq!(param::get(&paused, "e.lod_mode"), Some(1.0));
    let ron = io::to_ron(&paused).unwrap();
    assert!(ron.contains("lod_mode: Pause"), "{ron}");
    assert_eq!(io::from_ron(&ron).unwrap(), paused);
    assert!(codegen::to_rust(&paused).contains("lod_mode: LodMode::Pause"));
    assert_eq!(param::LOD_MODES, ["scale", "pause"]);
    let doc = simple_effects::doc::base("lod_mode");
    assert_eq!(doc.title, "LOD mode");
    assert!(doc.description.contains("pause:"), "{}", doc.description);
}

// spec: SFX-347
#[test]
fn a_paused_parent_triggers_no_child_at_its_intervals() {
    // The child takes the full detail whatever the level, so only the pause can stop it.
    let child = EmitterDef::new("child")
        .rate(0.0)
        .lifetime(5.0, 0.0)
        .capacity(256)
        .lod_scale(1.0)
        .trigger("e", TriggerEvent::Every { interval: 0.09 }, 1);
    let def = EffectDef::new("t")
        .emitter(thrown(LodMode::Pause, 100.0))
        .emitter(child);
    let mut fx = instance(def);
    for _ in 0..3 {
        step(&mut fx, 1.0);
    }
    let before = fx.live_of(1);
    for _ in 0..30 {
        step(&mut fx, 0.0);
        assert!(fx.paused(0));
        assert_eq!(fx.live_of(1), before, "no interval passes while paused");
    }
    for _ in 0..10 {
        step(&mut fx, 1.0);
    }
    assert!(!fx.paused(0));
    assert!(fx.live_of(1) > before, "its intervals pass again");
}

// spec: SFX-347, SFX-219
#[test]
fn a_paused_emitter_hands_no_bodies_and_its_particles_ride_its_frame() {
    let mut e = thrown(LodMode::Pause, 100.0).bodies(ParticleBodies::default());
    e.space = Space::Local;
    let mut fx = instance(EffectDef::new("t").emitter(e));
    fx.set_bodies(true);
    let here = Affine3A::IDENTITY;
    let there = Affine3A::from_translation(Vec3::new(5.0, 0.0, 0.0));
    for _ in 0..3 {
        step_at(&mut fx, 1.0, here);
    }
    let before = fx.bodies(0);
    assert_eq!(before.len(), 5);
    // Paused while the effect moves: none handed, none set, none moved into the new frame.
    for _ in 0..3 {
        step_at(&mut fx, 0.0, there);
        assert!(fx.bodies(0).is_empty());
        assert_eq!(fx.move_bodies(0, &before), 0);
    }
    // Running again at the new place: they are where the frame took them.
    step_at(&mut fx, 1.0, there);
    let after = fx.bodies(0);
    assert_eq!(after.len(), 5);
    for (a, b) in after.iter().zip(&before) {
        assert_eq!(a.id, b.id);
        let moved = a.position - b.position;
        assert!(
            (moved - Vec3::new(5.0, 0.0, 0.0)).length() < 1e-4,
            "{moved}"
        );
    }
}

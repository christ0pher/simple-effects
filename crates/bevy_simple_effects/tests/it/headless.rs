//! Effect entities and their update in a headless app (spec simple_effects.md SFX-017, SFX-018,
//! SFX-022, SFX-102, SFX-134).

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::{
    EffectInputs, EffectRegistry, EffectState, EmitterDraw, EmitterDrawOf, EmitterDraws,
    ParticleEffect, SimpleEffectsPlugin,
};
use std::time::Duration;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        SimpleEffectsPlugin::headless(),
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )));
    app.update();
    app
}

fn draws(app: &mut App, effect: Entity) -> Vec<(usize, u32)> {
    let list: Vec<Entity> = app
        .world()
        .get::<EmitterDraws>(effect)
        .map(|d| d.iter().collect())
        .unwrap_or_default();
    list.iter()
        .map(|&e| {
            let d = app.world().get::<EmitterDraw>(e).unwrap();
            (d.emitter, d.live)
        })
        .collect()
}

// spec: SFX-017
#[test]
fn an_effect_makes_one_draw_per_emitter() {
    let mut app = app();
    let fx = app
        .world_mut()
        .spawn(ParticleEffect::named("thruster_flame"))
        .id();
    app.update();
    assert!(app.world().get::<EffectInputs>(fx).is_some(), "required");
    let list: Vec<Entity> = app
        .world()
        .get::<EmitterDraws>(fx)
        .unwrap()
        .iter()
        .collect();
    // `core`, `glow` and (SFX-245) `haze`.
    assert_eq!(list.len(), 3);
    for (i, &d) in list.iter().enumerate() {
        assert_eq!(app.world().get::<EmitterDrawOf>(d).unwrap().0, fx);
        let draw = app.world().get::<EmitterDraw>(d).unwrap();
        assert_eq!((draw.effect.as_str(), draw.emitter), ("thruster_flame", i));
    }
    // Inserting it again replaces the instance and the draws.
    app.world_mut()
        .entity_mut(fx)
        .insert(ParticleEffect::named("thruster_flame").with_seed(3));
    app.update();
    let again: Vec<Entity> = app
        .world()
        .get::<EmitterDraws>(fx)
        .unwrap()
        .iter()
        .collect();
    assert_eq!(again.len(), 3);
    assert!(again.iter().all(|e| !list.contains(e)));
    assert!(list.iter().all(|&e| app.world().get_entity(e).is_err()));
    assert_eq!(app.world().get::<EffectState>(fx).unwrap().0.seed(), 3);
    // An unknown name: no instance, no draws.
    app.world_mut()
        .entity_mut(fx)
        .insert(ParticleEffect::named("no_such_effect"));
    app.update();
    assert!(app.world().get::<EffectState>(fx).is_none());
    assert!(again.iter().all(|&e| app.world().get_entity(e).is_err()));
    // Despawning the effect despawns its draws.
    app.world_mut()
        .entity_mut(fx)
        .insert(ParticleEffect::named("thruster_flame"));
    app.update();
    let last: Vec<Entity> = app
        .world()
        .get::<EmitterDraws>(fx)
        .unwrap()
        .iter()
        .collect();
    app.world_mut().despawn(fx);
    assert!(last.iter().all(|&e| app.world().get_entity(e).is_err()));
}

/// Live particles per emitter after `frames` frames at `intensity`.
fn live_after(intensity: f32, frames: usize) -> Vec<(usize, u32)> {
    let mut app = app();
    let fx = app
        .world_mut()
        .spawn((
            ParticleEffect::named("thruster_flame").with_seed(7),
            EffectInputs::intensity(intensity),
        ))
        .id();
    for _ in 0..frames {
        app.update();
    }
    let live = draws(&mut app, fx);
    let state = app.world().get::<EffectState>(fx).unwrap();
    for &(e, n) in &live {
        assert_eq!(state.0.batches()[e].count, n, "the draw mirrors its batch");
    }
    live
}

// spec: SFX-018, SFX-022
#[test]
fn the_flames_particle_counts_follow_the_intensity() {
    let idle = live_after(0.0, 60);
    let low = live_after(0.3, 60);
    let full = live_after(1.0, 60);
    for e in 0..2 {
        assert!(idle[e].1 > 0, "a pilot flame remains: {idle:?}");
        assert!(
            idle[e].1 < low[e].1 && low[e].1 < full[e].1,
            "{idle:?} {low:?} {full:?}"
        );
    }
    // The same seed and frames: the same counts.
    assert_eq!(live_after(0.3, 60), low);
}

// spec: SFX-018
#[test]
fn the_update_follows_virtual_time_and_the_transform() {
    let mut app = app();
    let fx = app
        .world_mut()
        .spawn((
            ParticleEffect::named("thruster_flame"),
            Transform::from_xyz(100.0, 0.0, 0.0),
        ))
        .id();
    for _ in 0..10 {
        app.update();
    }
    let age = app.world().get::<EffectState>(fx).unwrap().0.age();
    assert!((age - 10.0 / 60.0).abs() < 1e-4, "{age}");
    let pool = app
        .world()
        .get::<EffectState>(fx)
        .unwrap()
        .0
        .pool(0)
        .clone();
    assert!(pool.position.iter().all(|p| (p.x - 100.0).abs() < 1.0));
    app.world_mut().resource_mut::<Time<Virtual>>().pause();
    app.update();
    let paused = app.world().get::<EffectState>(fx).unwrap().0.age();
    assert_eq!(paused, age, "a paused clock stops the effect");
}

// spec: SFX-017
#[test]
fn an_effect_under_an_unknown_name_is_built_once_the_name_is_registered() {
    use bevy_simple_effects::SimpleEffectsApp;
    use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef};
    let mut app = app();
    let fx = app.world_mut().spawn(ParticleEffect::named("later")).id();
    app.update();
    assert!(
        app.world().get::<EffectState>(fx).is_none(),
        "no instance yet"
    );
    assert!(draws(&mut app, fx).is_empty());
    app.register_effect(EffectDef::new("later").emitter(EmitterDef::new("a").rate(60.0)));
    app.update();
    app.update();
    assert!(app.world().get::<EffectState>(fx).is_some(), "built");
    assert_eq!(draws(&mut app, fx).len(), 1);
}

/// `thruster_flame` with its emitter `emitter` on or off, as the registry's.
fn switch(app: &mut App, emitter: usize, on: bool) {
    let mut registry = app.world_mut().resource_mut::<EffectRegistry>();
    let mut def = (**registry.get("thruster_flame").unwrap()).clone();
    def.emitters[emitter].enabled = on;
    registry.insert(def);
}

// spec: SFX-102
#[test]
fn an_emitter_switched_off_keeps_its_draw_hidden_and_empty() {
    let mut app = app();
    let fx = app
        .world_mut()
        .spawn(ParticleEffect::named("thruster_flame"))
        .id();
    for _ in 0..20 {
        app.update();
    }
    let before: Vec<Entity> = app
        .world()
        .get::<EmitterDraws>(fx)
        .unwrap()
        .iter()
        .collect();
    assert!(draws(&mut app, fx).iter().all(|(_, live)| *live > 0));
    switch(&mut app, 1, false);
    app.update();
    app.update();
    let after: Vec<Entity> = app
        .world()
        .get::<EmitterDraws>(fx)
        .unwrap()
        .iter()
        .collect();
    assert_eq!(after, before, "the draws stay: no rebuild");
    let live = draws(&mut app, fx);
    assert!(live[0].1 > 0 && live[1].1 == 0, "{live:?}");
    let shown = |app: &App, e: Entity| *app.world().get::<Visibility>(e).unwrap();
    assert_eq!(shown(&app, before[1]), Visibility::Hidden);
    assert_eq!(shown(&app, before[0]), Visibility::Inherited);
    switch(&mut app, 1, true);
    app.update();
    app.update();
    assert_eq!(shown(&app, before[1]), Visibility::Inherited);
    assert!(draws(&mut app, fx)[1].1 > 0);
}

// spec: SFX-134
#[test]
fn an_effects_draws_take_its_render_layers() {
    use bevy_simple_effects::compat::RenderLayers;
    let mut app = app();
    let on_two = app
        .world_mut()
        .spawn((
            ParticleEffect::named("thruster_flame"),
            RenderLayers::layer(2),
        ))
        .id();
    let plain = app
        .world_mut()
        .spawn(ParticleEffect::named("thruster_flame"))
        .id();
    app.update();
    let layers = |app: &App, fx: Entity| -> Vec<Option<RenderLayers>> {
        app.world()
            .get::<EmitterDraws>(fx)
            .unwrap()
            .iter()
            .map(|d| app.world().get::<RenderLayers>(d).cloned())
            .collect()
    };
    assert_eq!(layers(&app, on_two), vec![Some(RenderLayers::layer(2)); 3]);
    assert_eq!(layers(&app, plain), vec![None, None, None]);
}

// spec: SFX-146, SFX-151
#[test]
fn a_headless_app_simulates_gpu_emitters_on_the_cpu() {
    use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef, Simulation, gpu, io};
    use bevy_simple_effects::{EffectsGpu, GpuDraw, SimpleEffectsApp, effects};
    let mut app = app();
    assert!(!app.world().resource::<EffectsGpu>().0, "no backend");
    let def = EffectDef::new("dense").emitter(
        EmitterDef::new("e")
            .simulation(Simulation::Gpu)
            .rate(600.0)
            .capacity(2048),
    );
    assert!(gpu::effective(&def, 0));
    app.register_effect(def);
    let fx = app.world_mut().spawn(ParticleEffect::named("dense")).id();
    for _ in 0..30 {
        app.update();
    }
    let state = &app.world().get::<EffectState>(fx).unwrap().0;
    assert!(!state.gpu() && state.gpu_frame(0).is_none());
    assert!(
        state.batches()[0].count > 200,
        "its particles are the CPU's"
    );
    let list: Vec<Entity> = app
        .world()
        .get::<EmitterDraws>(fx)
        .unwrap()
        .iter()
        .collect();
    assert!(app.world().get::<GpuDraw>(list[0]).is_none());
    assert_eq!(
        app.world().get::<EmitterDraw>(list[0]).unwrap().live,
        state.batches()[0].count
    );

    // The shipped dense smoke: its file reads as it is written, is valid, and its smoke can run
    // on the GPU.
    let path = std::path::Path::new(effects::DIR).join("smoke_plume.effect.ron");
    let text = std::fs::read_to_string(path).unwrap();
    let plume = io::from_ron_with_looks(
        &text,
        &effects::builtin_looks()
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    )
    .unwrap();
    assert_eq!(
        io::to_ron(&plume).unwrap(),
        text,
        "written as the core writes it"
    );
    assert_eq!(plume.emitters[0].simulation, Simulation::Gpu);
    assert!(gpu::unsupported(&plume, 0).is_empty());
    assert!(!plume.provenance.is_empty() && !plume.description.is_empty());
}

// spec: SFX-151
#[test]
fn an_effect_built_with_another_backend_is_built_anew() {
    use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef, Simulation};
    use bevy_simple_effects::{EffectsGpu, SimpleEffectsApp};
    let def = EffectDef::new("dense").emitter(
        EmitterDef::new("e")
            .simulation(Simulation::Gpu)
            .rate(600.0)
            .capacity(2048),
    );
    let draws_of = |app: &App, fx: Entity| -> Vec<Entity> {
        app.world()
            .get::<EmitterDraws>(fx)
            .unwrap()
            .iter()
            .collect()
    };
    // Placed while the app still expected a backend (before the renderer said it has no
    // compute shaders), then the backend is gone before the first frame: built anew, on the CPU.
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        SimpleEffectsPlugin::headless(),
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )))
    .insert_resource(EffectsGpu(true));
    app.register_effect(def);
    let fx = app.world_mut().spawn(ParticleEffect::named("dense")).id();
    assert!(app.world().get::<EffectState>(fx).unwrap().0.gpu());
    let first = draws_of(&app, fx);
    app.insert_resource(EffectsGpu(false));
    for _ in 0..10 {
        app.update();
    }
    let state = &app.world().get::<EffectState>(fx).unwrap().0;
    assert!(!state.gpu() && state.batches()[0].count > 50);
    assert_ne!(draws_of(&app, fx), first, "built anew");
    // And the other way, while it runs.
    let second = draws_of(&app, fx);
    app.insert_resource(EffectsGpu(true));
    for _ in 0..3 {
        app.update();
    }
    let state = &app.world().get::<EffectState>(fx).unwrap().0;
    assert!(state.gpu() && state.gpu_frame(0).is_some());
    assert_ne!(draws_of(&app, fx), second);
    // Unchanged, nothing is built again.
    let third = draws_of(&app, fx);
    app.update();
    assert_eq!(draws_of(&app, fx), third);
}

// spec: SFX-154
#[test]
fn a_draws_buffer_is_made_empty_and_written_with_only_its_live_particles() {
    use bevy_simple_effects::compat;
    use bevy_simple_effects::simple_effects::RenderBatch;
    // Capacity 16384 of 4 vec4s: 1 MiB on the device, nothing on the CPU.
    let size = compat::particle_buffer_size(16384, 4);
    let mut buffer = compat::particle_buffer(16384, 4);
    assert_eq!(buffer.buffer_size(), size);
    assert!(
        buffer.cast_slice::<f32>().is_none(),
        "no CPU copy until written"
    );
    // 30 live particles: the header and 30 · 16 floats are what Bevy uploads.
    let batch = RenderBatch {
        count: 30,
        capacity: 10000,
        data: vec![1.0; 30 * 16],
        ..Default::default()
    };
    compat::write_particles(&mut buffer, &batch, size, [0.0, 1.0, 0.0]);
    assert_eq!(buffer.buffer_size(), size, "the buffer keeps its size");
    let data = buffer.cast_slice::<f32>().unwrap();
    assert_eq!(data.len(), 4 + 30 * 16);
    assert_eq!(data[0].to_bits(), 30);
    assert_eq!(&data[1..4], &[0.0, 1.0, 0.0]);
    // Fewer the next frame: fewer written.
    let batch = RenderBatch {
        count: 2,
        data: vec![1.0; 2 * 16],
        ..batch
    };
    compat::write_particles(&mut buffer, &batch, size, [0.0; 3]);
    assert_eq!(buffer.cast_slice::<f32>().unwrap().len(), 4 + 2 * 16);
}

// spec: SFX-155
#[test]
fn a_quad_mesh_is_bounded_around_its_origin_whatever_its_quads() {
    use bevy::camera::primitives::MeshAabb;
    for quads in [1, 2, 64, 1024] {
        let mesh = bevy_simple_effects::compat::quad_mesh(quads);
        let aabb = mesh.get_aabb().unwrap();
        assert_eq!(Vec3::from(aabb.center), Vec3::ZERO, "{quads} quads");
        assert_eq!(mesh.indices().unwrap().len(), quads as usize * 6);
    }
}

/// Every batch's count and floats as bits.
fn batch_bits(fx: &bevy_simple_effects::simple_effects::EffectInstance) -> Vec<(u32, Vec<u32>)> {
    fx.batches()
        .iter()
        .map(|b| (b.count, b.data.iter().map(|x| x.to_bits()).collect()))
        .collect()
}

// spec: SFX-231
#[test]
fn a_prewarmed_effect_is_full_on_its_first_frame_and_after_a_restart() {
    use bevy_simple_effects::SimpleEffectsApp;
    use bevy_simple_effects::simple_effects::{
        EffectDef, EffectInstance, EmitterDef, Field, Inputs, glam,
    };
    let rain = |name: &str| {
        EffectDef::new(name).emitter(
            EmitterDef::new("drops")
                .rate(120.0)
                .capacity(512)
                .lifetime(1.5, 0.2)
                .field(Field::Gravity(glam::Vec3::new(0.0, -3.0, 0.0))),
        )
    };
    let mut app = app();
    app.register_effect(rain("dry"));
    app.register_effect(rain("wet").prewarm(2.0));
    let at = Transform::from_xyz(3.0, 1.0, -2.0).with_rotation(Quat::from_rotation_z(0.4));
    let mut place = |name: &str| {
        app.world_mut()
            .spawn((
                ParticleEffect::named(name).with_seed(11),
                EffectInputs::intensity(0.5),
                at,
            ))
            .id()
    };
    let (dry, wet) = (place("dry"), place("wet"));
    app.update();
    // Without a prewarm: what one frame emits. With it: the steady rain, at once.
    let (dry_live, wet_live) = (draws(&mut app, dry)[0].1, draws(&mut app, wet)[0].1);
    assert!(dry_live <= 2, "{dry_live}");
    assert!((150..=200).contains(&wet_live), "{wet_live}");
    // It is the core's run at the effect's place and inputs: 120 steps, then the frame's.
    let state = app.world().get::<EffectState>(wet).unwrap();
    let dt = state.0.elapsed();
    assert!((dt - 1.0 / 60.0).abs() < 1e-6, "{dt}");
    assert!((state.0.age() - 2.0 - dt).abs() < 1e-4);
    let transform = app.world().get::<GlobalTransform>(wet).unwrap().affine();
    let inputs = Inputs {
        intensity: 0.5,
        ..Inputs::default()
    };
    let mut twin = EffectInstance::new(std::sync::Arc::new(rain("dry")), 11);
    for _ in 0..120 {
        twin.update(1.0 / 60.0, &inputs, transform);
    }
    twin.update(dt, &inputs, transform);
    assert_eq!(batch_bits(&state.0), batch_bits(&twin));
    assert_eq!(state.0.batches()[0].count, wet_live);
    let first = batch_bits(&state.0);
    // It goes on from there; a restart (the component inserted again) starts full again.
    for _ in 0..30 {
        app.update();
    }
    assert!((app.world().get::<EffectState>(wet).unwrap().0.elapsed() - 31.0 / 60.0).abs() < 1e-4);
    app.world_mut()
        .entity_mut(wet)
        .insert(ParticleEffect::named("wet").with_seed(11));
    app.update();
    let state = app.world().get::<EffectState>(wet).unwrap();
    assert_eq!(batch_bits(&state.0), first);
    assert_eq!(draws(&mut app, wet)[0].1, wet_live);
}

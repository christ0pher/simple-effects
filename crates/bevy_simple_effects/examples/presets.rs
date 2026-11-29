//! Presets that are files (`docs/guide`, chapter "Using the presets"; spec `docs/spec.md`
//! SFX-251): the shipped directory loaded as `effects://`, two loops that start full, each with
//! its own seed and control values, and a one-shot spawned again and again that despawns
//! itself.
//!
//! ```text
//! cargo run -p bevy_simple_effects --example presets
//! ```

// ANCHOR: imports
use bevy::prelude::*;
use bevy_simple_effects::{
    DespawnWhenFinished, EffectControls, EffectFilesPlugin, EffectInputs, ParticleEffect,
    SimpleEffectsPlugin, effects,
};
// ANCHOR_END: imports

fn setup(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 2.0, 9.0).looking_at(Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
    ));
}

// ANCHOR: looping
/// Two torches of one definition. `torch_candle` has a prewarm, so both burn on their first
/// frame; each has its own seed, or they would flicker in step. A control's value is per
/// entity: the left one is a candle, the right one a wall torch.
fn torches(mut commands: Commands) {
    for (seed, x, size) in [(1, -1.5, 0.2), (2, 1.5, 1.0)] {
        commands.spawn((
            ParticleEffect::named("torch_candle").with_seed(seed),
            EffectControls::new().slider("size", size),
            Transform::from_xyz(x, 0.5, 0.0),
        ));
    }
}
// ANCHOR_END: looping

// ANCHOR: one_shot
/// An explosion every five seconds. It has a duration, so it finishes by itself, and
/// `DespawnWhenFinished` then removes its entity with its draws and lights.
fn explode(time: Res<Time>, mut next: Local<f32>, mut commands: Commands) {
    if time.elapsed_secs() < *next {
        return;
    }
    *next = time.elapsed_secs() + 5.0;
    commands.spawn((
        ParticleEffect::named("explosion"),
        EffectInputs::intensity(0.8),
        EffectControls::new().slider("size", 0.5),
        DespawnWhenFinished,
        Transform::from_xyz(0.0, 0.0, -4.0),
    ));
}
// ANCHOR_END: one_shot

// ANCHOR: main
fn main() -> AppExit {
    App::new()
        // The shipped presets' directory as the asset source `effects://`: every file in it
        // is loaded and registered under its effect's name. Before DefaultPlugins.
        .add_plugins(EffectFilesPlugin::new(effects::DIR))
        .add_plugins((DefaultPlugins, SimpleEffectsPlugin::default()))
        .insert_resource(ClearColor(Color::srgb(0.01, 0.012, 0.02)))
        .add_systems(Startup, (setup, torches))
        .add_systems(Update, explode)
        .run()
}
// ANCHOR_END: main

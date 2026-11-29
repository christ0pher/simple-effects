//! The guide's first effect (`docs/guide`, chapter "Getting started"; spec `docs/spec.md`
//! SFX-251): a built-in preset placed by its name, its intensity changed every frame.
//!
//! ```text
//! cargo run -p bevy_simple_effects --example first_effect
//! ```

// ANCHOR: imports
use bevy::prelude::*;
use bevy_simple_effects::{EffectInputs, ParticleEffect, SimpleEffectsPlugin};
// ANCHOR_END: imports

// ANCHOR: setup
fn setup(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 1.5, 7.0).looking_at(Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
    ));
    // A built-in preset by its name. The flame streams along the entity's -Z, so the entity
    // is turned to point its -Z up.
    commands.spawn((
        ParticleEffect::named("thruster_flame"),
        EffectInputs::intensity(0.7),
        Transform::default().looking_to(Vec3::Y, Vec3::Z),
    ));
}
// ANCHOR_END: setup

// ANCHOR: throttle
/// The throttle goes up and down: an effect reads its inputs every frame.
fn throttle(time: Res<Time>, mut effects: Query<&mut EffectInputs>) {
    for mut inputs in &mut effects {
        inputs.intensity = 0.5 + 0.5 * (time.elapsed_secs() * 0.8).sin();
    }
}
// ANCHOR_END: throttle

// ANCHOR: main
fn main() -> AppExit {
    App::new()
        .add_plugins((DefaultPlugins, SimpleEffectsPlugin::default()))
        .insert_resource(ClearColor(Color::srgb(0.01, 0.012, 0.02)))
        .add_systems(Startup, setup)
        .add_systems(Update, throttle)
        .run()
}
// ANCHOR_END: main

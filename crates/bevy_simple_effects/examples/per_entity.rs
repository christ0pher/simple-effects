//! What differs per entity (spec `simple_effects.md` SFX-237, SFX-239): two flames of one
//! definition, each with its own values for the effect's named controls (`EffectControls`),
//! and an arc whose far end follows a moving entity (`EffectTargets`). No copy of an effect is
//! registered per colour, and the arc's entity is never turned or scaled.
//!
//! ```text
//! cargo run -p bevy_simple_effects --example per_entity
//! ```

// ANCHOR: imports
use bevy::prelude::*;
use bevy_simple_effects::{
    EffectControls, EffectFilesPlugin, EffectTargets, ParticleEffect, SimpleEffectsPlugin, effects,
};
// ANCHOR_END: imports

/// What the arc strikes.
#[derive(Component)]
struct Wanderer;

// ANCHOR: setup
fn setup(mut commands: Commands, server: Res<AssetServer>) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 2.0, 9.0).looking_at(Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
    ));
    // One definition, two entities: the controls by name, the colours linear RGB. A control
    // without a value keeps the definition's.
    for (x, color, length) in [
        (-3.5, Vec3::new(1.0, 0.25, 0.1), 0.6),
        (-2.0, Vec3::new(0.2, 0.5, 1.0), 1.8),
    ] {
        commands.spawn((
            ParticleEffect::named("thruster_flame"),
            EffectControls::new()
                .color("color", color)
                .slider("length", length),
            // The flame streams along -Z: turned upward.
            Transform::from_xyz(x, 0.0, 0.0).looking_to(Vec3::Y, Vec3::Z),
        ));
    }
    // The arc's far end follows target 0 (its file's `follow` flags): give it an entity.
    let wanderer = commands
        .spawn((Wanderer, Transform::from_xyz(3.0, 1.0, 0.0)))
        .id();
    commands.spawn((
        ParticleEffect::from_path(&server, "effects://lightning_arc.effect.ron"),
        EffectTargets::entity(wanderer),
        Transform::from_xyz(0.5, 1.0, 0.0),
    ));
}
// ANCHOR_END: setup

/// The struck entity moves; the arc is on it in the same frame.
fn wander(time: Res<Time>, mut wanderers: Query<&mut Transform, With<Wanderer>>) {
    let t = time.elapsed_secs();
    for mut at in &mut wanderers {
        at.translation = Vec3::new(
            3.0 + (t * 0.7).cos(),
            1.5 + (t * 1.3).sin(),
            (t * 0.9).sin() * 1.5,
        );
    }
}

fn main() -> AppExit {
    App::new()
        // The shipped presets' directory as `effects://` (`lightning_arc` is not built in).
        .add_plugins(EffectFilesPlugin::new(effects::DIR))
        .add_plugins((DefaultPlugins, SimpleEffectsPlugin::default()))
        .insert_resource(ClearColor(Color::srgb(0.01, 0.012, 0.02)))
        .add_systems(Startup, setup)
        .add_systems(Update, wander)
        .run()
}

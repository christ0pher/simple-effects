//! A code-defined effect (spec `simple_effects.md` SFX-021, SFX-082): the `.rs` route beside the
//! data files. An `EffectDef` built in Rust, drawn with two built-in looks (`streak` with its
//! numbers set in code, and the default `soft_glow`), registered by name and placed, next to a
//! preset loaded from its file through the asset server.
//!
//! ```text
//! cargo run -p bevy_simple_effects --example code_effect
//! ```

// ANCHOR: imports
use bevy::prelude::*;
use bevy_simple_effects::simple_effects::glam::{Vec3, Vec4};
use bevy_simple_effects::simple_effects::{
    Burst, EffectDef, EmitterDef, Facing, Field, Shape, color_over_life,
};
use bevy_simple_effects::{
    EffectFilesPlugin, EffectInputs, ParticleEffect, SimpleEffectsApp, SimpleEffectsPlugin, effects,
};
// ANCHOR_END: imports

// ANCHOR: def
/// A fountain of streaks with a soft glow at its foot. Its name is no preset's: the shipped
/// directory this example loads holds a `fountain`, and a loaded file is registered under its
/// effect's name, replacing what was there.
fn fountain() -> EffectDef {
    EffectDef::new("streak_fountain")
        .describe("A fountain of blue streaks falling back under gravity, a glow at its foot.")
        .provenance("original: the bevy_simple_effects example")
        .emitter(
            EmitterDef::new("jets")
                .shape(Shape::cone(0.25, 0.05))
                .rate(240.0)
                .capacity(1024)
                .lifetime(1.6, 0.2)
                .speed(7.0, 0.15)
                .size(0.04)
                .color(color_over_life(&[
                    (0.0, Vec4::new(1.0, 2.0, 6.0, 1.0)),
                    (1.0, Vec4::new(0.2, 0.4, 1.0, 0.0)),
                ]))
                .field(Field::Gravity(Vec3::new(0.0, -9.81, 0.0)))
                .appearance("streak", Facing::Velocity { stretch: 0.08 })
                .look_param("width", 6.0)
                .look_param("head", 2.0),
        )
        .emitter(
            EmitterDef::new("glow")
                .burst(Burst {
                    time: 0.0,
                    count: 4,
                    repeat: Some(0.5),
                    ..Default::default()
                })
                .rate(0.0)
                .capacity(16)
                .lifetime(1.0, 0.0)
                .speed(0.0, 0.0)
                .size(1.2)
                .color(color_over_life(&[
                    (0.0, Vec4::new(0.3, 0.6, 2.0, 0.6)),
                    (1.0, Vec4::new(0.1, 0.2, 0.6, 0.0)),
                ])),
        )
}
// ANCHOR_END: def

// ANCHOR: setup
fn setup(mut commands: Commands, server: Res<AssetServer>) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 2.0, 9.0).looking_at(Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
    ));
    // The code-defined effect by name; its emitters fire along -Z, so turn it upward.
    commands.spawn((
        ParticleEffect::named("streak_fountain"),
        Transform::from_xyz(-2.0, 0.0, 0.0).looking_to(Vec3::Y, Vec3::Z),
    ));
    // A preset from its file (edit the file while this runs: it reloads).
    commands.spawn((
        ParticleEffect::from_path(&server, "effects://thruster_flame.effect.ron"),
        EffectInputs::intensity(0.8),
        Transform::from_xyz(2.0, 1.0, 0.0).looking_to(Vec3::Y, Vec3::Z),
    ));
}
// ANCHOR_END: setup

// ANCHOR: main
fn main() -> AppExit {
    App::new()
        // The shipped presets' directory as `effects://`, with hot reload: before DefaultPlugins.
        .add_plugins(EffectFilesPlugin::new(effects::DIR).hot_reload(true))
        .add_plugins((DefaultPlugins, SimpleEffectsPlugin::default()))
        .register_effect(fountain())
        .insert_resource(ClearColor(Color::srgb(0.01, 0.012, 0.02)))
        .add_systems(Startup, setup)
        .run()
}
// ANCHOR_END: main

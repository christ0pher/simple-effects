//! The editor in an app with an effect of its own: registers `own_sparks` beside the built-in
//! effects and opens the editor on it. Its name is no built-in's or preset's: an effect
//! registered under such a name replaces that one.
//!
//! ```text
//! cargo run -p simple_effects_editor --example own_effect
//! ```

use bevy::prelude::*;
use bevy_simple_effects::SimpleEffectsApp;
use bevy_simple_effects::simple_effects::glam::{Vec3, Vec4};
use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef, Field, Shape, color_over_life};
use simple_effects_editor::{EditorConfig, run};

fn sparks() -> EffectDef {
    EffectDef::new("own_sparks").emitter(
        EmitterDef::new("sparks")
            .shape(Shape::cone(0.5, 0.0))
            .rate(200.0)
            .capacity(512)
            .lifetime(0.8, 0.3)
            .speed(6.0, 0.4)
            .size(0.08)
            .color(color_over_life(&[
                (0.0, Vec4::new(4.0, 2.5, 0.8, 1.0)),
                (1.0, Vec4::new(1.0, 0.2, 0.0, 0.0)),
            ]))
            .field(Field::Gravity(Vec3::new(0.0, -9.81, 0.0))),
    )
}

fn main() -> AppExit {
    let config = EditorConfig {
        effect: Some("own_sparks".into()),
        ..EditorConfig::default()
    };
    run(config, |app| {
        app.register_effect(sparks());
    })
}

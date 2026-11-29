//! The effect registry and the built-in effects' shader modules (spec simple_effects.md SFX-015,
//! SFX-021).

use bevy::prelude::*;
use bevy_simple_effects::effects::thruster_flame;
use bevy_simple_effects::simple_effects::glam::Vec4;
use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef, Facing, look};
use bevy_simple_effects::{EffectRegistry, LookUniform, SimpleEffectsApp, SimpleEffectsPlugin};

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, SimpleEffectsPlugin::headless()));
    app
}

// spec: SFX-021
#[test]
fn effects_are_registered_by_name() {
    let mut app = app();
    app.register_effect(EffectDef::new("a_spark").emitter(EmitterDef::new("s")));
    let registry = app.world().resource::<EffectRegistry>();
    let names: Vec<&str> = registry.names().collect();
    assert_eq!(
        names,
        vec![
            "a_spark",
            "dust_motes",
            "laser_beam",
            "muzzle_flash",
            "smoke_trail",
            "sparks",
            "thruster_flame",
            "vortex",
        ]
    );
    assert!(registry.has_material("thruster_flame"));
    assert!(!registry.has_material("nothing"));
    // Registering a name again replaces it.
    app.register_effect(
        EffectDef::new("a_spark")
            .emitter(EmitterDef::new("s"))
            .emitter(EmitterDef::new("t")),
    );
    let registry = app.world().resource::<EffectRegistry>();
    assert_eq!(registry.get("a_spark").unwrap().emitters.len(), 2);
}

// spec: SFX-022, SFX-075, SFX-081
#[test]
fn the_flame_draws_with_the_flame_look_and_its_heat_channel() {
    let def = thruster_flame::def();
    // SFX-245: its last emitter is the heat haze, of the distortion look.
    let names: Vec<&str> = def.emitters.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["core", "glow", "haze"]);
    assert_eq!(def.emitters[2].appearance.look, "distortion");
    assert!(def.emitters[2].custom.is_empty());
    for emitter in &def.emitters[..2] {
        assert_eq!(emitter.appearance.look, "flame", "emitter {}", emitter.name);
        let (channel, _) = look::FLAME.channel.unwrap();
        assert_eq!(emitter.custom[0].name, channel, "emitter {}", emitter.name);
        let uniform = LookUniform::new(4, &look::FLAME, emitter);
        assert_eq!((uniform.look, uniform.channel), (4, 0));
        assert_eq!(uniform.a, Vec4::new(0.25, 3.0, 0.2, 0.8));
    }
    // An emitter without the look's channel reads none.
    let plain = EmitterDef::new("plain").appearance("flame", Facing::Camera);
    assert_eq!(
        LookUniform::new(4, &look::FLAME, &plain).channel,
        bevy_simple_effects::looks::NO_CHANNEL
    );
    // Every built-in look and older name is a registered material.
    let mut app = App::new();
    app.add_plugins(SimpleEffectsPlugin::headless());
    let registry = app.world().resource::<EffectRegistry>();
    for l in look::LOOKS {
        for name in std::iter::once(&l.name).chain(l.aliases) {
            assert!(registry.has_material(name), "{name}");
        }
    }
}

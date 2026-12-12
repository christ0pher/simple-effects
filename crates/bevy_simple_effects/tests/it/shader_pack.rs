//! The shader versions (spec docs/spec.md SFX-331; EP22's eleven, SH3's two, EP23b's six
//! (SFX-335)): what the files
//! claim (their form and texts, that each can stand in for its particles version, that they
//! draw with the shade stack, that they hold no more particles), on the core's CPU twin.

use bevy_simple_effects::effects;
use bevy_simple_effects::simple_effects::glam::Affine3A;
use bevy_simple_effects::simple_effects::surface;
use bevy_simple_effects::simple_effects::{
    ControlKind, ControlValues, EffectDef, EffectInstance, Facing, Inputs, MapMode, RibbonUv,
    Style, family, io, param, quick,
};
use std::sync::Arc;

/// The particles versions that have a shader version, `NAME_shader`.
const PACK: [&str; 19] = [
    "area_telegraph",
    "aurora",
    "claw_swipe",
    "cloak_shimmer",
    "emp_dome",
    "energy_orb",
    "explosion",
    "fire_pillar",
    "heal_levelup",
    "magic_circle",
    "portal",
    "sandstorm_dust_devil",
    "shield_bubble",
    "sword_slash",
    "tornado",
    "tractor_beam",
    "void_singularity",
    "vortex",
    "warp_tunnel",
];

const DT: f32 = 1.0 / 60.0;

fn text(stem: &str) -> String {
    let path = std::path::Path::new(effects::DIR).join(format!("{stem}.effect.ron"));
    std::fs::read_to_string(path).unwrap()
}

fn preset(stem: &str) -> EffectDef {
    io::from_ron(&text(stem)).unwrap_or_else(|e| panic!("{stem}: {e}"))
}

fn twin(stem: &str) -> EffectDef {
    preset(&format!("{stem}_shader"))
}

/// Every shipped preset.
fn shipped() -> Vec<EffectDef> {
    let mut all: Vec<EffectDef> = std::fs::read_dir(effects::DIR)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".effect.ron"))
        .map(|p| io::from_ron(&std::fs::read_to_string(&p).unwrap()).unwrap())
        .collect();
    all.sort_by(|a, b| a.name.cmp(&b.name));
    all
}

/// The definition with a control at `value`.
fn with(def: &EffectDef, control: &str, value: f32) -> EffectDef {
    let mut d = def.clone();
    param::set(&mut d, &format!("control.{control}"), value).unwrap();
    d
}

// spec: SFX-331
#[test]
fn the_packs_files_are_saved_files_with_their_texts() {
    for stem in PACK {
        let name = format!("{stem}_shader");
        let text = text(&name);
        let def = twin(stem);
        assert_eq!(def.name, name);
        // The form `io::to_ron` writes: an editor's save changes nothing.
        assert_eq!(io::to_ron(&def).unwrap(), text, "{name}");
        param::validate(&def).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(def.style, Style::Shader, "{name}");
        assert_eq!(def.family, stem, "{name}");
        assert_eq!(preset(stem).style, Style::Particles, "{stem}");
        let opening = format!("The shader version of {stem} (style Shader, family {stem})");
        assert!(def.description.starts_with(&opening), "{name}");
        assert!(def.provenance.starts_with("original"), "{name}");
        assert!(def.provenance.contains("no data"), "{name}");
        let names: Vec<&str> = def.controls.iter().map(|c| c.name.as_str()).collect();
        if names.is_empty() {
            assert_eq!(stem, "portal");
        } else {
            let list = format!("Controls (the particles version's): {}.", names.join(", "));
            assert!(def.description.contains(&list), "{name}: {list}");
        }
        for c in &def.controls {
            for t in &c.targets {
                assert!(
                    c.description.contains(&t.path),
                    "{name}: control {} does not name {}",
                    c.name,
                    t.path
                );
            }
        }
        for e in &def.emitters {
            assert!(e.description.len() > 60, "{name}: {}", e.name);
        }
        // It stands where its particles version does (SFX-281).
        assert_eq!(def.preview_height, preset(stem).preview_height, "{name}");
    }
}

// spec: SFX-331
#[test]
fn either_version_can_stand_in_for_the_other() {
    for stem in PACK {
        let differences = family::contract(&preset(stem), &twin(stem));
        assert!(differences.is_empty(), "{stem}: {differences:?}");
    }
    let all = shipped();
    assert!(family::problems(all.iter()).is_empty());
    // Each family of the pack has its two versions, and no other family has two.
    let families = family::versions(all.iter());
    let two: Vec<&str> = families
        .iter()
        .filter(|(_, v)| v.len() == 2)
        .map(|(f, _)| f.as_str())
        .collect();
    assert_eq!(two, PACK);
}

// spec: SFX-331
#[test]
fn the_files_are_their_controls_defaults() {
    for stem in PACK {
        let name = format!("{stem}_shader");
        let def = twin(stem);
        // The whole running definition, its effect-level numbers too (a prewarm, a duration):
        // the file's, less the controls a bake takes away.
        let running = quick::bake(&def).def;
        let mut file = def.clone();
        file.controls.clear();
        assert_eq!(running, file, "{name}");
        for c in &def.controls {
            match c.kind {
                ControlKind::Slider {
                    min,
                    max,
                    default,
                    value,
                } => {
                    assert_eq!(value.to_bits(), default.to_bits(), "{name}: {}", c.name);
                    for t in c.targets.iter().filter(|t| t.mode == MapMode::Set) {
                        let sets = t.scale * default + t.offset;
                        let holds = param::get(&def, &t.path).unwrap();
                        assert_eq!(holds.to_bits(), sets.to_bits(), "{name}: {}", t.path);
                    }
                    let plain = quick::bake(&def);
                    for end in [min, max].into_iter().filter(|end| *end != default) {
                        let away = quick::bake(&with(&def, &c.name, end));
                        assert_ne!(away, plain, "{name}: {} at {end} changes nothing", c.name);
                    }
                }
                ControlKind::Color { default, value } => {
                    assert_eq!(value, default, "{name}: {}", c.name)
                }
            }
        }
    }
}

// spec: SFX-331
#[test]
fn each_draws_with_the_shade_stack_on_surfaces_or_stretched_bands() {
    for stem in PACK {
        let name = format!("{stem}_shader");
        let def = twin(stem);
        let shaded: Vec<_> = def
            .emitters
            .iter()
            .filter(|e| e.appearance.shade.is_some())
            .collect();
        assert!(!shaded.is_empty(), "{name}");
        for e in shaded {
            if let Some(m) = &e.appearance.mesh {
                assert!(surface::is_surface(m.shape), "{name}: {}", e.name);
                assert!(!m.opaque, "{name}: {}", e.name);
            } else if matches!(e.appearance.facing, Facing::Ribbon { .. }) {
                assert_eq!(
                    e.appearance.ribbon_uv,
                    RibbonUv::Stretch,
                    "{name}: {}",
                    e.name
                );
            }
        }
    }
}

/// The most live particles `def` holds at any frame over 6 s at intensity 1 (seed 1).
fn peak(def: &EffectDef) -> usize {
    let mut fx =
        EffectInstance::with_controls(Arc::new(def.clone()), 1, ControlValues::new().exact());
    let inputs = Inputs {
        intensity: 1.0,
        ..Inputs::default()
    };
    let mut most = 0;
    for _ in 0..360 {
        fx.update(DT, &inputs, Affine3A::IDENTITY);
        most = most.max(fx.live());
    }
    most
}

// spec: SFX-331
#[test]
fn a_shader_version_holds_no_more_particles() {
    for stem in PACK {
        let (particles, shader) = (peak(&preset(stem)), peak(&twin(stem)));
        eprintln!("{stem}: {particles} particles, its shader version {shader}");
        assert!(shader <= particles, "{stem}: {shader} > {particles}");
        assert!(shader > 0, "{stem}");
    }
}

// spec: SFX-331
#[test]
fn the_warp_tunnels_radius_widens_its_tube_and_keeps_its_length() {
    let def = twin("warp_tunnel");
    let radius = def.controls.iter().find(|c| c.name == "radius").unwrap();
    // The tube's size (all three axes) times the radius, its length scale over it.
    let aims = |path: &str| {
        let t = radius.targets.iter().find(|t| t.path == path).unwrap();
        (t.mode, t.scale, t.offset)
    };
    assert_eq!(aims("tunnel.quick.size"), (MapMode::Multiply, 1.0, 0.0));
    assert_eq!(aims("tunnel.mesh.scale.y"), (MapMode::Divide, 1.0, 0.0));
    let length = param::get(&def, "tunnel.mesh.scale.y").unwrap();
    let ControlKind::Slider { min, max, .. } = radius.kind else {
        panic!("radius is a slider")
    };
    for r in [min, max] {
        let baked = quick::bake(&with(&def, "radius", r)).def;
        let scaled = param::get(&baked, "tunnel.mesh.scale.y").unwrap();
        assert!((scaled * r - length).abs() < 1e-5, "{r}: {scaled}");
    }
}

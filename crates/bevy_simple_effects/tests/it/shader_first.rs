//! The shader-first effects (spec docs/spec.md SFX-334; EP23a's six): what the files claim
//! (their form and texts, that they draw with the shade stack, how long they last, that their
//! controls do something), on the core's CPU twin.

use bevy_simple_effects::effects;
use bevy_simple_effects::simple_effects::glam::Affine3A;
use bevy_simple_effects::simple_effects::{
    ControlKind, ControlValues, EffectDef, EffectInstance, Inputs, Style, family, io, param, quick,
};
use std::sync::Arc;

/// EP23a: the shader-first effects with no particles version.
const ALONE: [&str; 6] = [
    "black_hole",
    "dissolve_out",
    "force_field_wall",
    "ground_crack",
    "hologram",
    "water_ripple",
];

/// Of them, those that loop.
const LOOPING: [&str; 4] = ["black_hole", "force_field_wall", "hologram", "water_ripple"];

const DT: f32 = 1.0 / 60.0;

fn text(stem: &str) -> String {
    let path = std::path::Path::new(effects::DIR).join(format!("{stem}.effect.ron"));
    std::fs::read_to_string(path).unwrap()
}

fn preset(stem: &str) -> EffectDef {
    io::from_ron(&text(stem)).unwrap_or_else(|e| panic!("{stem}: {e}"))
}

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

fn with(def: &EffectDef, control: &str, value: f32) -> EffectDef {
    let mut d = def.clone();
    param::set(&mut d, &format!("control.{control}"), value).unwrap();
    d
}

// spec: SFX-334
#[test]
fn the_files_are_saved_files_with_their_texts() {
    let all = shipped();
    for stem in ALONE {
        let def = preset(stem);
        assert_eq!(def.name, stem);
        assert_eq!(io::to_ron(&def).unwrap(), text(stem), "{stem}");
        param::validate(&def).unwrap_or_else(|e| panic!("{stem}: {e:?}"));
        assert_eq!(def.style, Style::Shader, "{stem}");
        assert_eq!(def.family, "", "{stem}: its own family");
        // The one version of its family.
        assert_eq!(
            all.iter().filter(|d| d.family_name() == stem).count(),
            1,
            "{stem}"
        );
        assert!(def.provenance.starts_with("original"), "{stem}");
        assert!(def.provenance.contains("no data"), "{stem}");
        assert!(def.description.contains("Shader-first"), "{stem}");
        let names: Vec<&str> = def.controls.iter().map(|c| c.name.as_str()).collect();
        assert!(!names.is_empty(), "{stem}");
        let list = format!("Controls: {}.", names.join(", "));
        assert!(def.description.contains(&list), "{stem}: {list}");
        for c in &def.controls {
            for t in &c.targets {
                assert!(
                    c.description.contains(&t.path),
                    "{stem}: control {} does not name {}",
                    c.name,
                    t.path
                );
            }
        }
        for e in &def.emitters {
            assert!(e.description.len() > 60, "{stem}: {}", e.name);
        }
        let floats = if stem == "black_hole" { 3.4 } else { 0.0 };
        assert_eq!(def.preview_height, floats, "{stem}");
    }
    assert!(family::problems(all.iter()).is_empty());
}

// spec: SFX-334
#[test]
fn the_files_hold_their_controls_defaults_and_each_slider_does_something() {
    for stem in ALONE {
        let def = preset(stem);
        let running = quick::bake(&def).def;
        let mut file = def.clone();
        file.controls.clear();
        assert_eq!(running, file, "{stem}");
        let plain = quick::bake(&def);
        for c in &def.controls {
            match c.kind {
                ControlKind::Slider {
                    min,
                    max,
                    default,
                    value,
                } => {
                    assert_eq!(value.to_bits(), default.to_bits(), "{stem}: {}", c.name);
                    for end in [min, max].into_iter().filter(|end| *end != default) {
                        let away = quick::bake(&with(&def, &c.name, end));
                        assert_ne!(away, plain, "{stem}: {} at {end} changes nothing", c.name);
                    }
                }
                ControlKind::Color { default, value } => {
                    assert_eq!(value, default, "{stem}: {}", c.name)
                }
            }
        }
    }
}

/// The most live particles over 6 s at intensity 1 (seed 1), and when it finished, if it did.
fn run(def: &EffectDef) -> (usize, Option<f32>) {
    let mut fx =
        EffectInstance::with_controls(Arc::new(def.clone()), 1, ControlValues::new().exact());
    let inputs = Inputs {
        intensity: 1.0,
        ..Inputs::default()
    };
    let (mut most, mut ended) = (0, None);
    for step in 1..=360 {
        fx.update(DT, &inputs, Affine3A::IDENTITY);
        most = most.max(fx.live());
        if ended.is_none() && fx.is_finished() {
            ended = Some(step as f32 * DT);
        }
    }
    (most, ended)
}

// spec: SFX-334
#[test]
fn most_of_what_they_draw_is_the_shade_stack() {
    for stem in ALONE {
        let def = preset(stem);
        let shaded = def
            .emitters
            .iter()
            .filter(|e| e.appearance.shade.is_some() && e.appearance.mesh.is_some())
            .count();
        assert!(shaded >= 1, "{stem}");
        let (most, ended) = run(&def);
        eprintln!("{stem}: at most {most} particles, ended {ended:?}");
        if LOOPING.contains(&stem) {
            assert_eq!(def.duration, None, "{stem}");
            assert_eq!(ended, None, "{stem}");
            // Only its surfaces: one particle per emitter, each a shaded mesh (the lens is a
            // quad).
            assert!(most <= def.emitters.len().min(4), "{stem}: {most}");
            assert!(most >= shaded, "{stem}");
        }
    }
    // The one-shots emit for their duration and end within a second after it, when their last
    // particle is gone.
    for (stem, duration) in [("ground_crack", 3.0), ("dissolve_out", 2.0)] {
        assert_eq!(preset(stem).duration, Some(duration));
        let ended = run(&preset(stem)).1.unwrap();
        assert!(
            ended >= duration - 0.05 && ended <= duration + 1.0,
            "{stem}: {ended}"
        );
    }
}

/// The value of `emitter`'s stack in the baked `def` with only the layers `keep` (flow off), at
/// the mesh's `uv` and the particle's `age` (the core's CPU evaluation, SFX-319, SFX-320).
fn layers_at(def: &EffectDef, emitter: &str, keep: &[usize], uv: (f32, f32), age: f32) -> f32 {
    use bevy_simple_effects::simple_effects::glam::Vec2;
    use bevy_simple_effects::simple_effects::shade::{self, ShadeInput};
    let e = def.emitters.iter().find(|e| e.name == emitter).unwrap();
    let mut s = e.appearance.shade.clone().unwrap();
    s.layers = keep.iter().map(|&k| s.layers[k]).collect();
    for l in &mut s.layers {
        l.flow = 0.0;
    }
    s.erosion = None;
    let input = ShadeInput {
        uv: Vec2::new(uv.0, uv.1),
        age,
        ..ShadeInput::default()
    };
    shade::stack_value(&shade::pack(&s, None), &input)
}

// spec: SFX-334
#[test]
fn the_patterns_move_as_their_texts_say_and_the_flicker_slider_works_up() {
    // The ripples run out from the centre: at an age the ring pattern is the one at birth
    // carried outward along the ring's v (0 at its centre) by 0.5 a second (a period of the
    // rings is 0.2 of v, so 0.1 s carries them a quarter of one).
    let ripple = quick::bake(&preset("water_ripple")).def;
    let mut inward = 0.0f32;
    for k in 0..12 {
        let v = 0.2 + k as f32 * 0.04;
        let later = layers_at(&ripple, "ripples", &[0], (0.3, v), 0.1);
        let from_inside = layers_at(&ripple, "ripples", &[0], (0.3, v - 0.05), 0.0);
        assert!(
            (later - from_inside).abs() < 1e-4,
            "{v}: {later} {from_inside}"
        );
        let from_outside = layers_at(&ripple, "ripples", &[0], (0.3, v + 0.05), 0.0);
        inward = inward.max((later - from_outside).abs());
    }
    assert!(inward > 0.3, "the rings run outward, not inward: {inward}");

    // The hologram's scanlines rise up the globe (its v runs up), by 0.15 a second.
    let holo = quick::bake(&preset("hologram")).def;
    for v in [0.3, 0.42, 0.55] {
        let later = layers_at(&holo, "figure", &[2], (0.5, v), 0.5);
        let from_below = layers_at(&holo, "figure", &[2], (0.5, v - 0.075), 0.0);
        assert!(
            (later - from_below).abs() < 1e-3,
            "{v}: {later} {from_below}"
        );
    }
    // The beam's bands rise too: the cone is turned over (aimed down, so its v runs down from
    // its wide top) and its bands move toward a smaller v, by 0.6 a second.
    let beam = holo.emitters.iter().find(|e| e.name == "beam").unwrap();
    assert_eq!(beam.orientation.x, -90.0);
    for v in [0.3, 0.5, 0.7] {
        let later = layers_at(&holo, "beam", &[0], (0.5, v), 0.1);
        let from_lower = layers_at(&holo, "beam", &[0], (0.5, v + 0.06), 0.0);
        assert!(
            (later - from_lower).abs() < 1e-3,
            "{v}: {later} {from_lower}"
        );
    }

    // The flicker: 0 holds it steady at full; 1 dips it to half; 2 to a quarter.
    let dims = |flicker: f32| -> (f32, f32) {
        let baked = quick::bake(&with(&preset("hologram"), "flicker", flicker)).def;
        let values: Vec<f32> = (0..400)
            .map(|k| layers_at(&baked, "figure", &[0, 1], (0.5, 0.5), k as f32 * 0.05))
            .collect();
        let lo = values.iter().copied().fold(f32::MAX, f32::min);
        let hi = values.iter().copied().fold(f32::MIN, f32::max);
        (lo, hi)
    };
    let (lo0, hi0) = dims(0.0);
    assert!(lo0 > 0.999 && hi0 <= 1.0, "{lo0} {hi0}");
    let (lo1, hi1) = dims(1.0);
    assert!((0.5..0.6).contains(&lo1) && hi1 > 0.95, "{lo1} {hi1}");
    let (lo2, _) = dims(2.0);
    assert!((0.25..0.35).contains(&lo2), "{lo2}");
}

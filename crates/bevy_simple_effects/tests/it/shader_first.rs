//! The shader-first effects (spec docs/spec.md SFX-334: EP23a's six; SFX-335: EP23b's six,
//! which have a particles version and keep SFX-331 in shader_pack.rs): what the files claim
//! (their form and texts, that they draw with the shade stack, how long they last, that their
//! controls do something, where the swings, the circle, the tornado and the pillar are), on the
//! core's CPU twin.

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

/// The index of `def`'s emitter `name`.
fn index(def: &EffectDef, name: &str) -> usize {
    def.emitters.iter().position(|e| e.name == name).unwrap()
}

/// `def` running `steps` updates of `DT` at intensity 1 (seed 1).
fn ran(def: &EffectDef, steps: usize) -> EffectInstance {
    let mut fx =
        EffectInstance::with_controls(Arc::new(def.clone()), 1, ControlValues::new().exact());
    let inputs = Inputs {
        intensity: 1.0,
        ..Inputs::default()
    };
    for _ in 0..steps {
        fx.update(DT, &inputs, Affine3A::IDENTITY);
    }
    fx
}

/// The swings: (family, emitter, the radius of its circle about the origin).
const SWINGS: [(&str, &str, f32); 4] = [
    ("sword_slash", "arc", 1.1),
    ("claw_swipe", "claw1", 0.68),
    ("claw_swipe", "claw2", 0.8),
    ("claw_swipe", "claw3", 0.92),
];

/// Checks the swing `name` of a run of `def` 0.2 s long: ribbon particles on a circle of
/// `radius` about the origin in the XY plane, turning clockwise seen from +Z.
fn on_its_circle(def: &EffectDef, name: &str, radius: f32) {
    use bevy_simple_effects::simple_effects::Facing;
    let e = index(def, name);
    assert!(
        matches!(def.emitters[e].appearance.facing, Facing::Ribbon { .. }),
        "{name}"
    );
    let fx = ran(def, 12);
    let pool = fx.pool(e);
    assert!(pool.len() >= 10, "{name} holds {}", pool.len());
    for k in 0..pool.len() {
        let d = pool.position[k];
        assert!(d.z.abs() < 1e-3, "{name} leaves its plane: {d}");
        let off = (d.truncate().length() - radius).abs();
        assert!(
            off < 0.05 * radius,
            "{name} {off} off its circle of {radius}"
        );
        // Clockwise seen from +Z: the turn from where it is to where it goes is negative.
        assert!(
            d.cross(pool.velocity[k]).z < 0.0,
            "{name} turns the other way"
        );
    }
}

// spec: SFX-335
#[test]
fn the_swings_lie_on_their_circles_and_sweep_clockwise() {
    use bevy_simple_effects::simple_effects::MeshOrient;
    use bevy_simple_effects::simple_effects::glam::Vec3;
    for (stem, name, radius) in SWINGS {
        on_its_circle(&preset(stem), name, radius);
        // Its shader version's arc lies in the same plane about the same centre: the ring's +Y
        // (its normal) follows its velocity, which the emitter's turned −Z sends along +Z.
        let def = preset(&format!("{stem}_shader"));
        let e = &def.emitters[index(&def, name)];
        let mesh = e.appearance.mesh.as_ref().unwrap();
        assert_eq!(mesh.orient, MeshOrient::Velocity, "{stem}_shader: {name}");
        let heading = e.orientation_quat() * Vec3::NEG_Z;
        assert!(
            (heading - Vec3::Z).length() < 1e-5,
            "{stem}_shader: {name}: {heading}"
        );
        assert_eq!(e.offset, Vec3::ZERO, "{stem}_shader: {name}");
    }
    // The sword's sparks fly from where the blade's head is when they are thrown (0.08 s):
    // the arc's oldest particle, one step after.
    let def = preset("sword_slash");
    let fx = ran(&def, 5);
    let arc = fx.pool(index(&def, "arc"));
    let head = (0..arc.len())
        .max_by(|&a, &b| arc.age[a].total_cmp(&arc.age[b]))
        .map(|k| arc.position[k])
        .unwrap();
    let from = def.emitters[index(&def, "sparks")].offset;
    assert!(
        (head - from).length() < 0.2,
        "the head at {head}, the sparks from {from}"
    );
    assert!(from.x > 0.0, "the sparks fly from the left: {from}");
}

// spec: SFX-335
#[test]
fn the_size_slider_scales_the_swings_and_the_circle_themselves() {
    use bevy_simple_effects::simple_effects::glam::Vec3;
    for (stem, name, radius) in SWINGS {
        let twice = quick::bake(&with(&preset(stem), "size", 2.0)).def;
        on_its_circle(&twice, name, 2.0 * radius);
    }
    // The sparks fly from twice as far out in either version.
    for stem in ["sword_slash", "sword_slash_shader"] {
        let def = preset(stem);
        let twice = quick::bake(&with(&def, "size", 2.0)).def;
        let at = |d: &EffectDef| d.emitters[index(d, "sparks")].offset;
        assert!((at(&twice) - 2.0 * at(&def)).length() < 1e-5, "{stem}");
    }
    // The circle's rings of twinkles: their distance from its axis.
    let reach = |def: &EffectDef, ring: &str| {
        let fx = ran(def, 60);
        let pool = fx.pool(index(def, ring));
        assert!(pool.len() > 10, "{ring}");
        (0..pool.len())
            .map(|k| (pool.position[k] * Vec3::new(1.0, 0.0, 1.0)).length())
            .sum::<f32>()
            / pool.len() as f32
    };
    let circle = preset("magic_circle");
    let twice = quick::bake(&with(&circle, "size", 2.0)).def;
    for (ring, r) in [("outer", 1.8), ("inner", 1.1)] {
        assert!((reach(&circle, ring) - r).abs() < 0.05 * r, "{ring}");
        assert!(
            (reach(&twice, ring) - 2.0 * r).abs() < 0.1 * r,
            "{ring} at size 2"
        );
    }
}

// spec: SFX-335
#[test]
fn a_colour_control_recolours_the_shaded_surfaces() {
    use bevy_simple_effects::simple_effects::Prop;
    use bevy_simple_effects::simple_effects::glam::Vec3;
    for stem in [
        "sword_slash",
        "claw_swipe",
        "magic_circle",
        "energy_orb",
        "tornado",
        "fire_pillar",
    ] {
        let name = format!("{stem}_shader");
        let def = preset(&name);
        let control = def
            .controls
            .iter()
            .find(|c| matches!(c.kind, ControlKind::Color { .. }))
            .unwrap_or_else(|| panic!("{name}: no colour control"));
        let pick = Vec3::new(0.2, 0.5, 1.0);
        let mut d = def.clone();
        for (k, v) in ["r", "g", "b"].iter().zip(pick.to_array()) {
            param::set(&mut d, &format!("control.{}.{k}", control.name), v).unwrap();
        }
        let baked = quick::bake(&d).def;
        let shaded: Vec<_> = baked
            .emitters
            .iter()
            .filter(|e| e.appearance.mesh.is_some() && e.appearance.shade.is_some())
            .collect();
        assert!(!shaded.is_empty(), "{name}");
        for e in shaded {
            // Its own colour takes the picked hue …
            let Prop::Const(c) = e.color else {
                panic!("{name}: {} has no one colour", e.name)
            };
            let hue = |v: Vec3| v / v.max_element();
            assert!(
                (hue(c.truncate()) - hue(pick)).length() < 1e-3,
                "{name}: {}",
                e.name
            );
            // … and its ramp holds only lightness: each key's channels within a factor of 2.
            let shade = e.appearance.shade.as_ref().unwrap();
            let keys: Vec<Vec3> = match &shade.ramp {
                Prop::Const(v) => vec![v.truncate()],
                Prop::Curve { curve, .. } => {
                    curve.keys().iter().map(|k| k.value.truncate()).collect()
                }
                _ => panic!("{name}: {}", e.name),
            };
            for k in keys {
                assert!(
                    k.max_element() <= 2.0 * k.min_element() + 1e-6,
                    "{name}: {}: {k}",
                    e.name
                );
            }
        }
    }
}

// spec: SFX-335
#[test]
fn the_tornados_amount_at_zero_leaves_no_dust_in_its_funnel() {
    let def = preset("tornado_shader");
    let parts = ["funnel_low", "funnel_middle", "funnel_top"];
    let grid: Vec<(f32, f32)> = (0..12)
        .flat_map(|i| (0..12).map(move |j| ((i as f32 + 0.5) / 12.0, (j as f32 + 0.5) / 12.0)))
        .collect();
    let most = |d: &EffectDef, part: &str| {
        let mut m = 0.0f32;
        for age in [0.0, 0.7, 1.9] {
            for &uv in &grid {
                m = m.max(layers_at(d, part, &[0], uv, age));
            }
        }
        m
    };
    let none = quick::bake(&with(&def, "amount", 0.0)).def;
    let plain = quick::bake(&def).def;
    for part in parts {
        assert_eq!(most(&none, part), 0.0, "{part} at amount 0");
        assert!(most(&plain, part) > 0.5, "{part} at its default");
    }
}

// spec: SFX-335
#[test]
fn the_circles_spin_turns_its_rings_and_marks_and_zero_holds_them() {
    // The shader version: the stack's value at a point, at ages 0 and 2.
    let shader = preset("magic_circle_shader");
    let all = [0, 1, 2, 3];
    let grid: Vec<(f32, f32)> = (0..16)
        .flat_map(|i| (0..8).map(move |j| (i as f32 / 16.0 + 0.01, 0.5 + j as f32 / 24.0)))
        .collect();
    let moved = |def: &EffectDef| {
        grid.iter().any(|&uv| {
            let (a, b) = (
                layers_at(def, "circle", &all, uv, 0.0),
                layers_at(def, "circle", &all, uv, 2.0),
            );
            (a - b).abs() > 1e-3
        })
    };
    assert!(
        moved(&quick::bake(&shader).def),
        "the marks stand still at the default"
    );
    assert!(
        !moved(&quick::bake(&with(&shader, "spin", 0.0)).def),
        "spin 0 turns them"
    );
    // The particles version: how its rings turn about +Y, seen from above.
    let particles = preset("magic_circle");
    let turn = |def: &EffectDef, ring: &str| {
        let e = index(def, ring);
        let fx = ran(def, 60);
        let pool = fx.pool(e);
        assert!(pool.len() > 10, "{ring}");
        (0..pool.len())
            .map(|k| pool.position[k].cross(pool.velocity[k]).y)
            .sum::<f32>()
            / pool.len() as f32
    };
    let running = quick::bake(&particles).def;
    assert!(
        turn(&running, "outer") > 0.1,
        "the outer ring turns clockwise"
    );
    assert!(
        turn(&running, "inner") < -0.1,
        "the inner ring turns counter-clockwise"
    );
    let held = quick::bake(&with(&particles, "spin", 0.0)).def;
    for ring in ["outer", "inner"] {
        assert!(turn(&held, ring).abs() < 1e-3, "spin 0 turns {ring}");
    }
}

// spec: SFX-335
#[test]
fn the_tornados_parts_stack_into_one_funnel() {
    let def = preset("tornado_shader");
    let parts: Vec<_> = ["funnel_low", "funnel_middle", "funnel_top"]
        .iter()
        .map(|n| {
            let e = &def.emitters[index(&def, n)];
            let m = e.appearance.mesh.as_ref().unwrap();
            assert_eq!(m.scale.x, m.scale.z, "{n}");
            let (foot, top) = (e.offset.y - m.scale.y / 2.0, e.offset.y + m.scale.y / 2.0);
            (foot, top, m.scale.x, m.scale.x * (1.0 - m.surface.taper))
        })
        .collect();
    assert!(
        (-0.1..=1e-4).contains(&parts[0].0),
        "its foot: {}",
        parts[0].0
    );
    for w in parts.windows(2) {
        let ((_, top, _, top_width), (foot, _, foot_width, _)) = (w[0], w[1]);
        assert!(
            (foot_width - top_width).abs() < 0.01,
            "{foot_width} on {top_width}"
        );
        let overlap = top - foot;
        assert!(
            (0.3 - 1e-4..=0.5 + 1e-4).contains(&overlap),
            "overlap {overlap}"
        );
    }
    assert!((parts[2].1 - 10.2).abs() < 0.05, "its top: {}", parts[2].1);
    // The particles version's dust is about as tall.
    let particles = preset("tornado");
    let fx = ran(&particles, 360);
    let pool = fx.pool(index(&particles, "funnel"));
    let highest = (0..pool.len())
        .map(|k| pool.position[k].y)
        .fold(f32::MIN, f32::max);
    assert!(
        (8.0..=12.0).contains(&highest),
        "the dust reaches {highest}"
    );
}

// spec: SFX-335
#[test]
fn the_pillar_burns_from_its_top_down_in_its_second_half() {
    use bevy_simple_effects::simple_effects::glam::Vec2;
    use bevy_simple_effects::simple_effects::shade::{self, ShadeInput};
    let def = preset("fire_pillar_shader");
    let around = |v: f32, age: f32| {
        (0..32)
            .map(|i| layers_at(&def, "pillar", &[0, 1, 2], (i as f32 / 32.0, v), age))
            .sum::<f32>()
            / 32.0
    };
    for age in [0.2, 0.8, 1.4, 2.0] {
        let (top, foot) = (around(0.9, age), around(0.2, age));
        assert!(
            top < 0.5 * foot,
            "at {age}: {top} at the top, {foot} at the foot"
        );
    }
    let stack = def.emitters[index(&def, "pillar")]
        .appearance
        .shade
        .clone()
        .unwrap();
    let packed = shade::pack(&stack, None);
    let at = |age_norm: f32, v: f32| {
        let input = ShadeInput {
            uv: Vec2::ZERO,
            age_norm,
            ..ShadeInput::default()
        };
        shade::erosion_terms(&packed, v, &input).0
    };
    for life in [0.0, 0.25, 0.5] {
        assert_eq!(at(life, 0.0), 1.0, "it burns at {life} of its life");
    }
    assert!(at(0.75, 0.1) < 0.5, "it does not burn in its second half");
}

// spec: SFX-347
#[test]
fn the_surfaces_pause_at_a_level_of_detail_of_zero_and_show_whole_above_it() {
    let at = |lod: f32| Inputs {
        lod,
        ..Inputs::default()
    };
    let mut checked = 0;
    for def in shipped().into_iter().filter(|d| d.style == Style::Shader) {
        let name = def.name.clone();
        let surfaces: Vec<usize> = (0..def.emitters.len())
            .filter(|&e| {
                matches!(def.emitters[e].lifetime,
                    bevy_simple_effects::simple_effects::Prop::Const(l) if l >= 1.0e5)
            })
            .collect();
        for &e in &surfaces {
            let mode = def.emitters[e].lod_mode;
            assert_eq!(
                mode,
                bevy_simple_effects::simple_effects::LodMode::Pause,
                "{name}: {}",
                def.emitters[e].name
            );
        }
        if surfaces.is_empty() {
            continue;
        }
        checked += 1;
        let def = Arc::new(def);
        // Started at half the detail: every surface shows, as at full detail.
        let mut full = EffectInstance::new(def.clone(), 3);
        full.update(DT, &at(1.0), Affine3A::IDENTITY);
        let mut fx = EffectInstance::new(def.clone(), 3);
        fx.update(DT, &at(0.5), Affine3A::IDENTITY);
        let held: u32 = surfaces.iter().map(|&e| full.batches()[e].count).sum();
        for &e in &surfaces {
            let shown = fx.batches()[e].count;
            assert!(shown > 0, "{name}: surface {e}");
            assert_eq!(shown, full.batches()[e].count, "{name}: surface {e}");
        }
        // Down to 0: within ten seconds it draws nothing and sleeps (with lights it stays
        // awake, SFX-287), its surfaces held.
        let lit = !def.lights.is_empty();
        let mut done = false;
        for _ in 0..600 {
            let slept = fx.update_slept(DT, &at(0.0), Affine3A::IDENTITY);
            let dark = fx.batches().iter().all(|b| b.count == 0);
            assert!(!slept || dark, "{name}");
            if if lit { dark } else { slept } {
                done = true;
                break;
            }
        }
        assert!(done, "{name} draws nothing and sleeps at 0 (lit: {lit})");
        assert_eq!(fx.live(), held as usize, "{name}: its surfaces are held");
        // Up again: they show where they were.
        fx.update(DT, &at(1.0), Affine3A::IDENTITY);
        let shown: u32 = surfaces.iter().map(|&e| fx.batches()[e].count).sum();
        assert_eq!(shown, held, "{name}: its surfaces again");
    }
    // Every looping shader-first effect and the shader versions with a surface for ever.
    assert!(checked >= 14, "{checked}");
}

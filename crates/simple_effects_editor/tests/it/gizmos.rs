//! The shape and field gizmos, their switch and SE2's parameters through the editor's
//! actions and control (spec simple_effects.md SFX-097).

use bevy_simple_effects::effects::{smoke_trail, vortex};
use bevy_simple_effects::simple_effects::glam::{Affine3A, Quat, Vec3};
use bevy_simple_effects::simple_effects::{
    Aim, Bounds, EffectDef, EmitterDef, Field, MeshSurface, Rng, Sampling, Shape,
};
use serde_json::json;
use simple_effects_editor::config::EditorConfig;
use simple_effects_editor::control::protocol::{
    ACTION_FORMS, Plan, Request, Stats, plan, plan_set, plan_view, snapshot,
};
use simple_effects_editor::gizmos::{GizmoKind, plan as gizmo_plan, shape_outline};
use simple_effects_editor::model::{EditorAction as A, EditorState, update};
use std::collections::BTreeMap;

fn shapes() -> Vec<Shape> {
    vec![
        Shape::Point,
        Shape::Sphere {
            radius: 2.0,
            surface: false,
            inner_radius: 1.0,
            sampling: Sampling::Linear,
        },
        Shape::Cone {
            half_angle: 0.6,
            radius: 0.3,
            inner_angle: 0.2,
            min_distance: 0.5,
            max_distance: 1.5,
            sampling: Sampling::Uniform,
        },
        Shape::Box {
            half_extents: Vec3::new(1.0, 2.0, 0.5),
            surface: true,
            aim: Aim::Outward,
        },
        Shape::Disc {
            radius: 2.0,
            inner_radius: 1.0,
            aim: Aim::default(),
        },
        Shape::Line {
            start: Vec3::ZERO,
            end: Vec3::new(0.0, 1.0, -2.0),
            aim: Aim::ANY,
        },
        Shape::Mesh {
            mesh: String::new(),
            surface: MeshSurface::octahedron(),
            aim: Aim::Outward,
        },
    ]
}

/// The bounding box of segments.
fn aabb(lines: &[(Vec3, Vec3)]) -> (Vec3, Vec3) {
    lines.iter().fold(
        (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
        |(lo, hi), (a, b)| (lo.min(a.min(*b)), hi.max(a.max(*b))),
    )
}

// spec: SFX-097
#[test]
fn every_shapes_outline_bounds_its_particles() {
    for shape in shapes() {
        let lines = shape_outline(&shape);
        assert!(!lines.is_empty(), "{shape:?}");
        let (lo, hi) = aabb(&lines);
        let mut rng = Rng::new(1, 0);
        for _ in 0..500 {
            let (p, _) = shape.sample(&mut rng);
            let slack = Vec3::splat(0.11);
            assert!(
                p.cmpge(lo - slack).all() && p.cmple(hi + slack).all(),
                "{shape:?}: {p} outside {lo}..{hi}"
            );
        }
    }
}

// spec: SFX-097
#[test]
fn the_plan_places_shapes_at_their_emitters_and_draws_each_field() {
    let def = EffectDef::new("g").emitter(
        EmitterDef::new("e")
            .offset(Vec3::new(1.0, 0.0, 0.0))
            .shape(Shape::sphere(0.5, false))
            .field(Field::Gravity(Vec3::new(0.0, -9.8, 0.0)))
            .field(Field::radial(Vec3::new(0.0, 2.0, 0.0), -4.0, 3.0))
            .field(Field::vortex(Vec3::ZERO, Vec3::Y, 2.0, 1.5))
            .field(Field::plane(Vec3::new(0.0, -1.0, 0.0), Vec3::Y, 0.5))
            .field(Field::Kill {
                bounds: Bounds::Box {
                    center: Vec3::ZERO,
                    half_extents: Vec3::splat(5.0),
                },
                inside: false,
            }),
    );
    let at = Affine3A::from_rotation_translation(Quat::IDENTITY, Vec3::new(0.0, 0.0, 10.0));
    let lines = gizmo_plan(&def, at);
    let shape: Vec<_> = lines
        .iter()
        .filter(|l| l.kind == GizmoKind::Shape)
        .collect();
    // The sphere around the emitter's place.
    for l in &shape {
        let c = Vec3::new(1.0, 0.0, 10.0);
        assert!((l.from.distance(c) - 0.5).abs() < 1e-4, "{l:?}");
    }
    let arrows: Vec<_> = lines.iter().filter(|l| l.arrow).collect();
    // Gravity: one unit down from the emitter.
    assert!(
        arrows
            .iter()
            .any(|l| (l.to - l.from - Vec3::NEG_Y).length() < 1e-5
                && l.from == Vec3::new(1.0, 0.0, 10.0))
    );
    // A pulling radial field: arrows toward its centre.
    let centre = Vec3::new(0.0, 2.0, 10.0);
    let inward = arrows
        .iter()
        .filter(|l| {
            (l.from.distance(centre) - 2.4).abs() < 1e-4
                && (l.to.distance(centre) - 1.2).abs() < 1e-4
        })
        .count();
    assert_eq!(inward, 6);
    // The plane's normal and its square through its point.
    assert!(
        arrows
            .iter()
            .any(|l| l.from == Vec3::new(0.0, -1.0, 10.0)
                && (l.to - l.from - Vec3::Y).length() < 1e-5)
    );
    assert!(
        lines
            .iter()
            .any(|l| !l.arrow && l.from.y == -1.0 && l.to.y == -1.0)
    );
    // The kill box's twelve edges at ±5 around the effect.
    let edges = lines
        .iter()
        .filter(|l| {
            (l.from - Vec3::new(0.0, 0.0, 10.0)).abs().max_element() == 5.0
                && (l.to - l.from).length() == 10.0
        })
        .count();
    assert_eq!(edges, 12);
    // The vortex's axis through its centre.
    assert!(
        arrows
            .iter()
            .any(|l| l.from == Vec3::new(0.0, -1.5, 10.0) && l.to == Vec3::new(0.0, 1.5, 10.0))
    );
}

fn state() -> EditorState {
    let mut lib = BTreeMap::new();
    lib.insert(vortex::NAME.to_string(), vortex::def());
    lib.insert(smoke_trail::NAME.to_string(), smoke_trail::def());
    EditorState::new(
        &EditorConfig {
            effect: Some(vortex::NAME.into()),
            ..EditorConfig::default()
        },
        lib,
    )
}

// spec: SFX-097
#[test]
fn the_shape_overlay_is_a_switch_a_view_key_and_an_action() {
    let mut s = state();
    assert!(!s.shape_debug);
    assert!(update(&mut s, A::ToggleShapeDebug).is_empty() && s.shape_debug);
    update(&mut s, A::SetShapeDebug(false));
    assert!(!s.shape_debug);
    let c = EditorConfig::parse(["--shape-debug".to_string()])
        .unwrap()
        .unwrap();
    assert!(c.shape_debug);
    assert!(simple_effects_editor::config::HELP.contains("--shape-debug"));
    assert_eq!(
        plan_view(&s, &[("shape_debug".into(), json!("on"))]).unwrap(),
        vec![A::SetShapeDebug(true)]
    );
    assert!(plan_view(&s, &[("shape_debug".into(), json!("maybe"))]).is_err());
    let mut on = s.clone();
    update(&mut on, A::SetShapeDebug(true));
    assert_ne!(snapshot(&s), snapshot(&on));
    assert!(
        ACTION_FORMS
            .iter()
            .any(|(form, _)| form.contains("shape_debug"))
    );
    let parsed: A = serde_json::from_str(r#"{"set_shape_debug":true}"#).unwrap();
    assert_eq!(parsed, A::SetShapeDebug(true));
}

// spec: SFX-097
#[test]
fn ctl_lists_and_sets_the_new_parameters() {
    let s = state();
    let Plan::Reply(v) = plan(
        &s,
        &Stats::default(),
        Request::Params {
            emitter: Some("swirl".into()),
            filter: Some("fields".into()),
        },
    ) else {
        panic!("a reply");
    };
    let list = v["params"].as_array().unwrap();
    let at = |path: &str| {
        list.iter()
            .find(|p| p["path"] == path)
            .unwrap_or_else(|| panic!("no {path}"))
    };
    assert_eq!(at("swirl.fields[0].kind")["choice"], "vortex");
    assert_eq!(at("swirl.fields[0].strength")["title"], "Swirl");
    assert!(
        !at("swirl.fields[0].pull")["description"]
            .as_str()
            .unwrap()
            .is_empty()
    );
    assert_eq!(at("swirl.fields[3].bounds")["choice"], "sphere");
    // A set goes through the same action as the windows' sliders.
    let actions = plan_set(&s, &[("swirl.fields[0].pull".into(), json!(1.5))]).unwrap();
    let mut t = s.clone();
    for a in actions {
        update(&mut t, a);
    }
    assert!(matches!(
        &t.working.emitters[0].fields[0],
        Field::Vortex { pull, .. } if *pull == bevy_simple_effects::simple_effects::Prop::Const(1.5)
    ));
    // The shape's kind too, and its explained new parameters.
    let actions = plan_set(&s, &[("swirl.shape".into(), json!("box"))]).unwrap();
    for a in actions {
        update(&mut t, a);
    }
    assert!(matches!(t.working.emitters[0].shape, Shape::Box { .. }));
}

// spec: SFX-162
#[test]
fn a_hovered_emitter_shows_its_shape_a_cross_and_its_particles_box() {
    use simple_effects_editor::gizmos::{HIGHLIGHT_CROSS, highlight};
    let def = EffectDef::new("h")
        .emitter(EmitterDef::new("a").shape(Shape::Point))
        .emitter(
            EmitterDef::new("b")
                .offset(Vec3::new(1.0, 2.0, 3.0))
                .shape(Shape::Sphere {
                    radius: 0.5,
                    surface: true,
                    inner_radius: 0.0,
                    sampling: Sampling::Uniform,
                })
                .field(Field::Gravity(Vec3::new(0.0, -9.8, 0.0))),
        );
    let at = Affine3A::from_translation(Vec3::new(10.0, 0.0, 0.0));
    let (lines, origin) = highlight(&def, at, 1, None).unwrap();
    assert_eq!(origin, Vec3::new(11.0, 2.0, 3.0));
    // Its shape's lines (not its gravity arrow), then the cross through its origin.
    let shape: Vec<_> = gizmo_plan(&def, at)
        .into_iter()
        .filter(|l| l.emitter == 1 && l.kind == GizmoKind::Shape)
        .collect();
    assert!(!shape.is_empty());
    assert_eq!(&lines[..shape.len()], &shape[..]);
    let cross = &lines[shape.len()..];
    assert_eq!(cross.len(), 3);
    for (l, axis) in cross.iter().zip([Vec3::X, Vec3::Y, Vec3::Z]) {
        assert_eq!(l.kind, GizmoKind::Highlight);
        assert!(((l.to - l.from) - axis * HIGHLIGHT_CROSS).length() < 1e-6);
        assert!(((l.to + l.from) / 2.0 - origin).length() < 1e-6);
    }
    // A point emitter shows its outline and cross; with bounds, the box's 12 edges, each along
    // one axis.
    let lo = Vec3::new(-1.0, 0.0, 2.0);
    let hi = Vec3::new(1.0, 3.0, 2.5);
    let (lines, _) = highlight(&def, at, 0, Some((lo, hi))).unwrap();
    let own = gizmo_plan(&def, at)
        .into_iter()
        .filter(|l| l.emitter == 0 && l.kind == GizmoKind::Shape)
        .count();
    assert_eq!(lines.len(), own + 3 + 12);
    let edges = &lines[own + 3..];
    for e in edges {
        let d = (e.to - e.from).abs();
        let along = [d.x > 0.0, d.y > 0.0, d.z > 0.0];
        assert_eq!(along.iter().filter(|b| **b).count(), 1, "{e:?}");
        for p in [e.from, e.to] {
            assert!(p.cmpge(lo).all() && p.cmple(hi).all());
        }
    }
    // 4 edges along each axis.
    for k in 0..3 {
        let n = edges
            .iter()
            .filter(|e| (e.to - e.from).to_array()[k] != 0.0)
            .count();
        assert_eq!(n, 4);
    }
    assert!(highlight(&def, at, 2, None).is_none());
}

// spec: SFX-167
#[test]
fn the_shape_gizmo_turns_with_the_orientation() {
    let cone = || {
        EmitterDef::new("c")
            .offset(Vec3::new(1.0, 0.0, 0.0))
            .shape(Shape::Cone {
                half_angle: 0.4,
                radius: 0.5,
                inner_angle: 0.0,
                min_distance: 0.0,
                max_distance: 1.0,
                sampling: Sampling::Uniform,
            })
    };
    let turned = cone().orientation(Vec3::new(0.0, 90.0, 0.0));
    let q = turned.orientation_quat();
    let plain = gizmo_plan(&EffectDef::new("a").emitter(cone()), Affine3A::IDENTITY);
    let lines = gizmo_plan(&EffectDef::new("b").emitter(turned), Affine3A::IDENTITY);
    assert_eq!(plain.len(), lines.len());
    let offset = Vec3::new(1.0, 0.0, 0.0);
    for (a, b) in plain.iter().zip(&lines) {
        for (p, t) in [(a.from, b.from), (a.to, b.to)] {
            let want = offset + q * (p - offset);
            assert!((want - t).length() < 1e-5, "{want} {t}");
        }
    }
}

// spec: SFX-168
#[test]
fn gravity_in_the_effects_frame_points_its_gizmo_with_the_effect() {
    let fall = |space| {
        EmitterDef::new("g")
            .field(Field::Gravity(Vec3::new(0.0, -10.0, 0.0)))
            .field_space(space)
    };
    let flipped = Affine3A::from_rotation_z(std::f32::consts::PI);
    let arrow = |space| {
        let lines = gizmo_plan(&EffectDef::new("t").emitter(fall(space)), flipped);
        let l = lines.iter().find(|l| l.kind == GizmoKind::Field).unwrap();
        (l.to - l.from).normalize()
    };
    use bevy_simple_effects::simple_effects::FieldSpace;
    assert!(arrow(FieldSpace::World).dot(Vec3::NEG_Y) > 0.999);
    assert!(arrow(FieldSpace::Effect).dot(Vec3::Y) > 0.999);
}

// spec: SFX-171
#[test]
fn the_dust_field_draws_its_sphere() {
    let def = EffectDef::new("t").emitter(EmitterDef::new("d").field(Field::Dust {
        center: Vec3::new(0.0, 1.0, 0.0),
        radius: 2.0,
    }));
    let lines: Vec<_> = gizmo_plan(&def, Affine3A::IDENTITY)
        .into_iter()
        .filter(|l| l.kind == GizmoKind::Field)
        .collect();
    assert!(!lines.is_empty());
    for l in &lines {
        for p in [l.from, l.to] {
            assert!(
                ((p - Vec3::new(0.0, 1.0, 0.0)).length() - 2.0).abs() < 1e-4,
                "{p}"
            );
        }
    }
}

// spec: SFX-265
#[test]
fn the_orbit_field_draws_its_axis_circle_and_band() {
    let at =
        Affine3A::from_rotation_translation(Quat::from_rotation_x(0.6), Vec3::new(1.0, 0.0, 2.0));
    let field = |speed: f32, band: Option<(f32, f32)>| Field::Orbit {
        center: Vec3::new(0.0, 1.0, 0.0),
        axis: Vec3::new(0.0, 2.0, 0.0),
        radius: bevy_simple_effects::simple_effects::Prop::Const(1.5),
        speed: bevy_simple_effects::simple_effects::Prop::Const(speed),
        pull: 4.0,
        band,
        bounds: Bounds::Everywhere,
    };
    let lines = |f: Field| -> Vec<_> {
        gizmo_plan(
            &EffectDef::new("t").emitter(EmitterDef::new("o").field(f)),
            at,
        )
        .into_iter()
        .filter(|l| l.kind == GizmoKind::Field)
        .collect()
    };
    let c = at.transform_point3(Vec3::new(0.0, 1.0, 0.0));
    let a = at.transform_vector3(Vec3::Y).normalize();
    let polar = |p: Vec3| {
        let rel = p - c;
        let h = rel.dot(a);
        ((rel - a * h).length(), h)
    };
    // Without a band: the axis (an arrow through the centre), then 24 segments of the circle
    // at the centre, every fourth an arrow turning counter-clockwise round the axis.
    let plain = lines(field(3.0, None));
    assert_eq!(plain.len(), 25);
    assert!(plain[0].arrow && (plain[0].to - plain[0].from).normalize().dot(a) > 0.9999);
    assert!(((plain[0].from + plain[0].to) / 2.0 - c).length() < 1e-5);
    for (k, l) in plain[1..].iter().enumerate() {
        assert_eq!(l.arrow, k % 4 == 0);
        for p in [l.from, l.to] {
            let (rho, h) = polar(p);
            assert!((rho - 1.5).abs() < 1e-4 && h.abs() < 1e-4, "{rho} {h}");
        }
        assert!(
            a.dot((l.from - c).cross(l.to - c)) > 0.0,
            "counter-clockwise"
        );
    }
    // A negative speed turns them round.
    let back = lines(field(-3.0, None));
    assert!(
        back[1..]
            .iter()
            .all(|l| a.dot((l.from - c).cross(l.to - c)) < 0.0)
    );
    // A band: the circle at its middle, its low and high circles.
    let banded = lines(field(3.0, Some((0.5, -0.25))));
    assert_eq!(banded.len(), 1 + 24 * 3);
    let heights = |ls: &[_]| -> Vec<f32> {
        let ls: &[simple_effects_editor::gizmos::GizmoLine] = ls;
        ls.iter().map(|l| polar(l.from).1).collect()
    };
    assert!(
        heights(&banded[1..25])
            .iter()
            .all(|h| (h - 0.125).abs() < 1e-4)
    );
    assert!(
        heights(&banded[25..49])
            .iter()
            .all(|h| (h - 0.5).abs() < 1e-4)
    );
    assert!(
        heights(&banded[49..])
            .iter()
            .all(|h| (h + 0.25).abs() < 1e-4)
    );
    // A flat band: one circle, at its height.
    let flat = lines(field(3.0, Some((0.3, 0.3))));
    assert_eq!(flat.len(), 25);
    assert!(heights(&flat[1..]).iter().all(|h| (h - 0.3).abs() < 1e-4));
}

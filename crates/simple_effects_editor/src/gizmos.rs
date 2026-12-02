//! The shape and field gizmos (spec `simple_effects.md` SFX-097) as plain data: where each
//! emitter's particles start (its shape's outline at the emitter, its axis) and where every
//! field acts (arrows for gravity, air and a vortex's axis and swirl, a sphere for a radial
//! field, a square and its normal for a plane, an orbit's axis, circle and band, the bounds and
//! kill regions), in world space for
//! an effect at a transform. The shell draws them with Bevy's gizmos; tests read them.

use bevy_simple_effects::simple_effects::glam::{Affine3A, Vec3};
use bevy_simple_effects::simple_effects::{
    Aim, Bounds, Ctx, EffectDef, Field, MAX_PARAMS, Prop, Shape, field,
};
use std::f32::consts::{PI, TAU};

/// What a gizmo line belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GizmoKind {
    /// An emitter's shape or axis.
    Shape,
    /// A field's influence.
    Field,
    /// A hovered emitter's origin cross or its particles' box (SFX-162).
    Highlight,
}

/// One line of the overlay, world space; an arrow points at `to`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GizmoLine {
    pub from: Vec3,
    pub to: Vec3,
    pub arrow: bool,
    pub kind: GizmoKind,
    /// The emitter it belongs to.
    pub emitter: usize,
}

/// The most edges a mesh shape draws.
pub const MAX_MESH_EDGES: usize = 3000;

/// The overlay of `def` at `transform` (SFX-097): each emitter's shape, then its fields.
pub fn plan(def: &EffectDef, transform: Affine3A) -> Vec<GizmoLine> {
    let ctx = Ctx {
        intensity: 1.0,
        lod: 1.0,
        node_age: 0.0,
        particle_age_norm: 0.0,
        particle_speed: 0.0,
        params: [0.0; MAX_PARAMS],
        strip: 0.0,
    };
    let mut out = Vec::new();
    for (e, emitter) in def.emitters.iter().enumerate() {
        // SFX-167: the shape turned about the emitter's origin.
        let turn = emitter.orientation_quat();
        let local = |p: Vec3| transform.transform_point3(emitter.offset + turn * p);
        let mut add = |kind, arrow, a: Vec3, b: Vec3| {
            out.push(GizmoLine {
                from: a,
                to: b,
                arrow,
                kind,
                emitter: e,
            })
        };
        for (a, b) in shape_outline(&emitter.shape) {
            add(GizmoKind::Shape, false, local(a), local(b));
        }
        if let Some(axis) = shape_axis(&emitter.shape) {
            add(GizmoKind::Shape, true, local(Vec3::ZERO), local(axis));
        }
        let origin = local(Vec3::ZERO);
        let eval = |p: &Prop<f32>| p.eval(&ctx);
        for field in &emitter.fields {
            let world = |p: Vec3| transform.transform_point3(p);
            let dir = |v: Vec3| transform.transform_vector3(v).normalize_or_zero();
            match field {
                Field::Gravity(g) | Field::Air { wind: g, .. } => {
                    // SFX-168: in the effect's frame, turned by its rotation.
                    let g = if emitter.field_space
                        == bevy_simple_effects::simple_effects::FieldSpace::Effect
                    {
                        transform.to_scale_rotation_translation().1 * *g
                    } else {
                        *g
                    };
                    if let Some(d) = g.try_normalize() {
                        add(GizmoKind::Field, true, origin, origin + d);
                    }
                }
                Field::Radial {
                    center,
                    strength,
                    radius,
                    bounds,
                    ..
                } => {
                    let c = world(*center);
                    for (a, b) in sphere_lines(*radius) {
                        add(GizmoKind::Field, false, c + a, c + b);
                    }
                    // Six arrows out (pushing) or in (pulling).
                    let s = eval(strength).signum();
                    for d in [
                        Vec3::X,
                        Vec3::NEG_X,
                        Vec3::Y,
                        Vec3::NEG_Y,
                        Vec3::Z,
                        Vec3::NEG_Z,
                    ] {
                        let (near, far) = (c + d * (radius * 0.4), c + d * (radius * 0.8));
                        if s >= 0.0 {
                            add(GizmoKind::Field, true, near, far);
                        } else {
                            add(GizmoKind::Field, true, far, near);
                        }
                    }
                    bounds_lines(bounds, &world, &mut add);
                }
                Field::Vortex {
                    center,
                    axis,
                    strength,
                    radius,
                    bounds,
                    ..
                } => {
                    let c = world(*center);
                    let a = dir(*axis);
                    add(GizmoKind::Field, true, c - a * *radius, c + a * *radius);
                    let (u, v) = a.any_orthonormal_pair();
                    let n = 24;
                    let s = eval(strength).signum();
                    for k in 0..n {
                        let (t0, t1) = (TAU * k as f32 / n as f32, TAU * (k + 1) as f32 / n as f32);
                        let p = |t: f32| c + (u * t.cos() + v * t.sin()) * *radius;
                        // Every fourth segment an arrow along the swirl.
                        let arrow = k % 4 == 0;
                        if s >= 0.0 {
                            add(GizmoKind::Field, arrow, p(t0), p(t1));
                        } else {
                            add(GizmoKind::Field, arrow, p(t1), p(t0));
                        }
                    }
                    bounds_lines(bounds, &world, &mut add);
                }
                Field::Noise { bounds, .. } => bounds_lines(bounds, &world, &mut add),
                Field::Plane { point, normal, .. } => {
                    let (q, n) = field::plane_world(transform, *point, *normal);
                    let (u, v) = n.any_orthonormal_pair();
                    let h = 2.0;
                    for k in -2..=2 {
                        let t = k as f32 * h / 2.0;
                        add(
                            GizmoKind::Field,
                            false,
                            q + u * t - v * h,
                            q + u * t + v * h,
                        );
                        add(
                            GizmoKind::Field,
                            false,
                            q + v * t - u * h,
                            q + v * t + u * h,
                        );
                    }
                    add(GizmoKind::Field, true, q, q + n);
                }
                Field::Kill { bounds, .. } => bounds_lines(bounds, &world, &mut add),
                // SFX-171: the dust field's sphere.
                Field::Dust { center, radius } => bounds_lines(
                    &bevy_simple_effects::simple_effects::Bounds::Sphere {
                        center: *center,
                        radius: *radius,
                    },
                    &world,
                    &mut add,
                ),
                // SFX-265: the axis, the circle with arrows along the turn, the band's circles.
                Field::Orbit {
                    center,
                    axis,
                    radius,
                    speed,
                    band,
                    bounds,
                    ..
                } => {
                    let c = world(*center);
                    let a = dir(*axis);
                    let r = eval(radius).max(0.0);
                    let reach = r.max(0.5);
                    add(GizmoKind::Field, true, c - a * reach, c + a * reach);
                    let (u, v) = a.any_orthonormal_pair();
                    let ring = |h: f32| {
                        let n = 24;
                        (0..n).map(move |k| {
                            let (t0, t1) =
                                (TAU * k as f32 / n as f32, TAU * (k + 1) as f32 / n as f32);
                            let p = |t: f32| c + a * h + (u * t.cos() + v * t.sin()) * r;
                            (k, p(t0), p(t1))
                        })
                    };
                    let middle = band.map_or(0.0, |(low, high)| (low + high) / 2.0);
                    let s = eval(speed).signum();
                    for (k, p0, p1) in ring(middle) {
                        // Every fourth segment an arrow along the turn.
                        let arrow = k % 4 == 0;
                        if s >= 0.0 {
                            add(GizmoKind::Field, arrow, p0, p1);
                        } else {
                            add(GizmoKind::Field, arrow, p1, p0);
                        }
                    }
                    if let Some((low, high)) = *band
                        && low != high
                    {
                        for h in [low, high] {
                            for (_, p0, p1) in ring(h) {
                                add(GizmoKind::Field, false, p0, p1);
                            }
                        }
                    }
                    bounds_lines(bounds, &world, &mut add);
                }
                Field::LinearDrag(_) | Field::Jitter { .. } | Field::Custom(_) => {}
            }
        }
    }
    out
}

/// A bounds' outline, local points through `world`.
fn bounds_lines(
    bounds: &Bounds,
    world: &dyn Fn(Vec3) -> Vec3,
    add: &mut dyn FnMut(GizmoKind, bool, Vec3, Vec3),
) {
    match *bounds {
        Bounds::Everywhere => {}
        Bounds::Sphere { center, radius } => {
            for (a, b) in sphere_lines(radius) {
                add(
                    GizmoKind::Field,
                    false,
                    world(center + a),
                    world(center + b),
                );
            }
        }
        Bounds::Box {
            center,
            half_extents,
        } => {
            for (a, b) in box_lines(half_extents) {
                add(
                    GizmoKind::Field,
                    false,
                    world(center + a),
                    world(center + b),
                );
            }
        }
    }
}

/// A circle of `r` around `c` in the plane of `u` and `v`, 32 segments.
fn circle(c: Vec3, u: Vec3, v: Vec3, r: f32) -> impl Iterator<Item = (Vec3, Vec3)> {
    let n = 32;
    (0..n).map(move |k| {
        let (a, b) = (TAU * k as f32 / n as f32, TAU * (k + 1) as f32 / n as f32);
        (
            c + (u * a.cos() + v * a.sin()) * r,
            c + (u * b.cos() + v * b.sin()) * r,
        )
    })
}

/// A sphere of `r` as its three great circles.
fn sphere_lines(r: f32) -> Vec<(Vec3, Vec3)> {
    circle(Vec3::ZERO, Vec3::X, Vec3::Y, r)
        .chain(circle(Vec3::ZERO, Vec3::X, Vec3::Z, r))
        .chain(circle(Vec3::ZERO, Vec3::Y, Vec3::Z, r))
        .collect()
}

/// A box's twelve edges.
fn box_lines(half: Vec3) -> Vec<(Vec3, Vec3)> {
    let h = half.abs();
    let mut out = Vec::new();
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for (su, sv) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let mut a = Vec3::ZERO;
            a[u] = su * h[u];
            a[v] = sv * h[v];
            let (mut p, mut q) = (a, a);
            p[axis] = -h[axis];
            q[axis] = h[axis];
            out.push((p, q));
        }
    }
    out
}

/// A shape's outline in the emitter's local space (SFX-097): a sphere's great circles (and the
/// inner ones), a cone's start disc, its rim at its reach and four sides, a box's edges, a
/// disc's circles, a line, a mesh's triangle edges (at most [`MAX_MESH_EDGES`]); a point's
/// small cross.
pub fn shape_outline(shape: &Shape) -> Vec<(Vec3, Vec3)> {
    match shape {
        Shape::Point => [Vec3::X, Vec3::Y, Vec3::Z]
            .into_iter()
            .map(|a| (a * -0.1, a * 0.1))
            .collect(),
        Shape::Sphere {
            radius,
            inner_radius,
            ..
        } => {
            let mut out = sphere_lines(*radius);
            if *inner_radius > 0.0 {
                out.extend(sphere_lines(*inner_radius));
            }
            out
        }
        Shape::Cone {
            half_angle,
            radius,
            inner_angle,
            max_distance,
            ..
        } => {
            let len = max_distance.max(1.0);
            let mut out: Vec<_> = circle(Vec3::ZERO, Vec3::X, Vec3::Y, radius.max(0.02)).collect();
            for (k, angle) in [*half_angle, *inner_angle].into_iter().enumerate() {
                let a = angle.clamp(0.0, PI);
                if k == 1 && a == 0.0 {
                    continue;
                }
                let tip = Vec3::NEG_Z * (a.cos() * len);
                let rim = a.sin() * len + radius;
                out.extend(circle(tip, Vec3::X, Vec3::Y, rim));
                for k in 0..4 {
                    let t = TAU * k as f32 / 4.0;
                    let d = Vec3::new(t.cos(), t.sin(), 0.0);
                    out.push((d * *radius, tip + d * rim));
                }
            }
            out
        }
        Shape::Box { half_extents, .. } => box_lines(*half_extents),
        Shape::Disc {
            radius,
            inner_radius,
            ..
        } => {
            let mut out: Vec<_> = circle(Vec3::ZERO, Vec3::X, Vec3::Y, *radius).collect();
            if *inner_radius > 0.0 {
                out.extend(circle(Vec3::ZERO, Vec3::X, Vec3::Y, *inner_radius));
            }
            out
        }
        Shape::Line { start, end, .. } => vec![(*start, *end)],
        Shape::Mesh { surface, .. } => {
            let mut out: Vec<_> = surface
                .triangles()
                .iter()
                .take(MAX_MESH_EDGES / 3 + 1)
                .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
                .collect();
            out.truncate(MAX_MESH_EDGES);
            out
        }
    }
}

/// The arrow of a shape's aim along `-Z` (a cone, a disc or a box heading in a cone): one unit
/// long; none for outward and the point.
pub fn shape_axis(shape: &Shape) -> Option<Vec3> {
    let along = matches!(
        shape,
        Shape::Cone { .. }
            | Shape::Box {
                aim: Aim::Cone { .. },
                ..
            }
            | Shape::Disc {
                aim: Aim::Cone { .. },
                ..
            }
    );
    along.then_some(Vec3::NEG_Z)
}

/// The length of each line of a hovered emitter's origin cross (SFX-162).
pub const HIGHLIGHT_CROSS: f32 = 0.3;

/// Where emitter `i` of `def` at `transform` is, for its hovered row (SFX-162, pure): its shape
/// and axis lines of [`plan`] (not its fields), a cross through its origin and, with `bounds`
/// (its batch's, SFX-014, world space), that box's 12 edges; and its origin, where the shell
/// writes its name. `None` for an emitter `def` does not have.
pub fn highlight(
    def: &EffectDef,
    transform: Affine3A,
    i: usize,
    bounds: Option<(Vec3, Vec3)>,
) -> Option<(Vec<GizmoLine>, Vec3)> {
    let emitter = def.emitters.get(i)?;
    let origin = transform.transform_point3(emitter.offset);
    let mut out: Vec<GizmoLine> = plan(def, transform)
        .into_iter()
        .filter(|l| l.emitter == i && l.kind == GizmoKind::Shape)
        .collect();
    let line = |from: Vec3, to: Vec3| GizmoLine {
        from,
        to,
        arrow: false,
        kind: GizmoKind::Highlight,
        emitter: i,
    };
    let h = HIGHLIGHT_CROSS / 2.0;
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        out.push(line(origin - axis * h, origin + axis * h));
    }
    if let Some((lo, hi)) = bounds {
        let corner = |k: usize| {
            Vec3::new(
                if k & 1 == 0 { lo.x } else { hi.x },
                if k & 2 == 0 { lo.y } else { hi.y },
                if k & 4 == 0 { lo.z } else { hi.z },
            )
        };
        // The edges join corners that differ in one coordinate.
        for a in 0..8usize {
            for bit in [1usize, 2, 4] {
                if a & bit == 0 {
                    out.push(line(corner(a), corner(a | bit)));
                }
            }
        }
    }
    Some((out, origin))
}

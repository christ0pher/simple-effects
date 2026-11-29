//! SE2's emitter shapes, emission by distance and the speed input (spec simple_effects.md
//! SFX-086..SFX-090, SFX-095).

use proptest::prelude::*;
use simple_effects::Rng;
use simple_effects::glam::{Affine3A, Vec3};
use simple_effects::shape::cone_direction;
use simple_effects::*;
use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

fn samples(shape: &Shape, n: usize, seed: u64) -> Vec<(Vec3, Vec3)> {
    let mut rng = Rng::new(seed, 0);
    (0..n).map(|_| shape.sample(&mut rng)).collect()
}

/// The angle between `d` and the local `-Z`.
fn polar(d: Vec3) -> f32 {
    (-d.z).clamp(-1.0, 1.0).acos()
}

fn is_unit(d: Vec3) -> bool {
    (d.length() - 1.0).abs() < 1e-4
}

// spec: SFX-086
#[test]
fn the_old_shapes_draw_as_before() {
    // SE0's sampling written out: a sphere's direction then `radius·cbrt(u)`, a cone's disc
    // point then `1 − u·(1 − cos h)` and the azimuth.
    let mut a = Rng::new(9, 0);
    let mut b = Rng::new(9, 0);
    for _ in 0..200 {
        let (p, d) = Shape::sphere(2.0, false).sample(&mut a);
        let dir = b.unit_vector();
        let r = 2.0 * b.next_f32().cbrt();
        assert_eq!(bits((p, d)), bits((dir * r, dir)));
        let (p, d) = Shape::cone(0.4, 0.5).sample(&mut a);
        let q = b.unit_disc() * 0.5;
        let cos_t = 1.0 - b.next_f32() * (1.0 - 0.4f32.cos());
        let sin_t = (1.0 - cos_t * cos_t).max(0.0).sqrt();
        let phi = std::f32::consts::TAU * b.next_f32();
        assert_eq!(
            bits((p, d)),
            bits((q, Vec3::new(sin_t * phi.cos(), sin_t * phi.sin(), -cos_t)))
        );
        // A cone of no radius: the disc point's signed zeros kept.
        let (p, _) = Shape::cone(0.4, 0.0).sample(&mut a);
        let q = b.unit_disc() * 0.0;
        b.next_f32();
        b.next_f32();
        assert_eq!(bits((p, Vec3::ZERO)), bits((q, Vec3::ZERO)));
    }
}

/// A sample's bits: equal only if every component is the same float, signed zeros included.
fn bits((p, d): (Vec3, Vec3)) -> [u32; 6] {
    let (p, d) = (p.to_array(), d.to_array());
    [p[0], p[1], p[2], d[0], d[1], d[2]].map(f32::to_bits)
}

// spec: SFX-086
#[test]
fn a_shell_and_a_hollow_cone_stay_within_their_bounds() {
    for sampling in [Sampling::Uniform, Sampling::Linear] {
        let shell = Shape::Sphere {
            radius: 3.0,
            surface: false,
            inner_radius: 1.0,
            sampling,
        };
        for (p, d) in samples(&shell, 2000, 1) {
            let r = p.length();
            assert!((1.0 - 1e-4..=3.0 + 1e-4).contains(&r), "{r}");
            assert!(is_unit(d));
            assert!((p.normalize() - d).length() < 1e-4, "outward");
        }
        let cone = Shape::Cone {
            half_angle: 0.6,
            radius: 0.0,
            inner_angle: 0.2,
            min_distance: 1.0,
            max_distance: 2.0,
            sampling,
        };
        for (p, d) in samples(&cone, 2000, 2) {
            let a = polar(d);
            assert!((0.2 - 1e-3..=0.6 + 1e-3).contains(&a), "{a}");
            let r = p.length();
            assert!((1.0 - 1e-4..=2.0 + 1e-4).contains(&r), "{r}");
            assert!((p.normalize() - d).length() < 1e-3, "along its direction");
        }
    }
}

/// The share of `xs` below `x`.
fn cdf(xs: &[f32], x: f32) -> f32 {
    xs.iter().filter(|v| **v < x).count() as f32 / xs.len() as f32
}

// spec: SFX-087
#[test]
fn uniform_fills_the_volume_and_linear_draws_the_radius_evenly() {
    let n = 20_000;
    let shell = |sampling| Shape::Sphere {
        radius: 2.0,
        surface: false,
        inner_radius: 1.0,
        sampling,
    };
    let uniform: Vec<f32> = samples(&shell(Sampling::Uniform), n, 3)
        .iter()
        .map(|(p, _)| p.length())
        .collect();
    let linear: Vec<f32> = samples(&shell(Sampling::Linear), n, 3)
        .iter()
        .map(|(p, _)| p.length())
        .collect();
    // By volume: P(r < 1.5) = (1.5³ − 1) / (2³ − 1); linearly: one half.
    let by_volume = (1.5f32.powi(3) - 1.0) / 7.0;
    assert!((cdf(&uniform, 1.5) - by_volume).abs() < 0.02);
    assert!((cdf(&linear, 1.5) - 0.5).abs() < 0.02);
    // A cone's angle: uniform over the solid angle (cos θ linear) or in the angle.
    let cone = |sampling| Shape::Cone {
        half_angle: FRAC_PI_2,
        radius: 0.0,
        inner_angle: 0.0,
        min_distance: 0.0,
        max_distance: 0.0,
        sampling,
    };
    let solid: Vec<f32> = samples(&cone(Sampling::Uniform), n, 4)
        .iter()
        .map(|(_, d)| polar(*d))
        .collect();
    let angle: Vec<f32> = samples(&cone(Sampling::Linear), n, 4)
        .iter()
        .map(|(_, d)| polar(*d))
        .collect();
    assert!((cdf(&solid, PI / 4.0) - (1.0 - (PI / 4.0).cos())).abs() < 0.02);
    assert!((cdf(&angle, PI / 4.0) - 0.5).abs() < 0.02);
}

// spec: SFX-088
#[test]
fn a_box_holds_its_particles_and_its_surface_is_sampled_by_area() {
    let h = Vec3::new(1.0, 2.0, 0.5);
    let volume = Shape::Box {
        half_extents: h,
        surface: false,
        aim: Aim::ANY,
    };
    for (p, d) in samples(&volume, 4000, 5) {
        assert!(p.abs().cmple(h).all(), "{p}");
        assert!(is_unit(d));
    }
    let surface = Shape::Box {
        half_extents: h,
        surface: true,
        aim: Aim::Outward,
    };
    let n = 30_000;
    let mut faces = [0usize; 3];
    for (p, d) in samples(&surface, n, 6) {
        assert!(p.abs().cmple(h + 1e-5).all(), "{p}");
        // On a face, heading along its normal.
        let axis = (0..3)
            .find(|&a| (p[a].abs() - h[a]).abs() < 1e-5 && d[a].abs() > 0.99)
            .expect("on a face, along its normal");
        assert_eq!(d[axis].signum(), p[axis].signum());
        faces[axis] += 1;
    }
    let areas = [h.y * h.z, h.x * h.z, h.x * h.y];
    let total: f32 = areas.iter().sum();
    for a in 0..3 {
        let share = faces[a] as f32 / n as f32;
        assert!((share - areas[a] / total).abs() < 0.02, "face {a}: {share}");
    }
}

// spec: SFX-088
#[test]
fn a_disc_a_ring_and_a_line() {
    let ring = Shape::Disc {
        radius: 2.0,
        inner_radius: 1.0,
        aim: Aim::Outward,
    };
    let n = 20_000;
    let mut radii = Vec::new();
    for (p, d) in samples(&ring, n, 7) {
        assert_eq!(p.z, 0.0);
        let r = p.length();
        assert!((1.0 - 1e-4..=2.0 + 1e-4).contains(&r));
        assert!((d - p / r).length() < 1e-4, "outward in its plane");
        radii.push(r);
    }
    // Uniform by area: P(r < 1.5) = (1.5² − 1) / (2² − 1).
    assert!((cdf(&radii, 1.5) - 1.25 / 3.0).abs() < 0.02);
    let circle = Shape::Disc {
        radius: 1.0,
        inner_radius: 1.0,
        aim: Aim::default(),
    };
    for (p, d) in samples(&circle, 500, 8) {
        assert!((p.length() - 1.0).abs() < 1e-5);
        assert_eq!(d, Vec3::NEG_Z);
    }
    let line = Shape::Line {
        start: Vec3::new(-1.0, 0.0, 0.0),
        end: Vec3::new(3.0, 0.0, 0.0),
        aim: Aim::Outward,
    };
    let mut xs = Vec::new();
    for (p, d) in samples(&line, n, 9) {
        assert!((-1.0..=3.0).contains(&p.x) && p.y == 0.0 && p.z == 0.0);
        assert!(d.x.abs() < 1e-5 && is_unit(d), "across the line");
        xs.push(p.x);
    }
    assert!((cdf(&xs, 1.0) - 0.5).abs() < 0.02);
}

// spec: SFX-089
#[test]
fn a_mesh_is_sampled_by_area() {
    // Two triangles in the XY plane, of areas 0.5 and 1.5.
    let small = [Vec3::ZERO, Vec3::X, Vec3::Y];
    let big = [
        Vec3::new(2.0, 0.0, 0.0),
        Vec3::new(5.0, 0.0, 0.0),
        Vec3::new(2.0, 1.0, 0.0),
    ];
    let surface = MeshSurface::new(vec![small, big]);
    assert_eq!(surface.area(), 2.0);
    let mesh = Shape::Mesh {
        mesh: String::new(),
        surface,
        aim: Aim::Outward,
    };
    let n = 20_000;
    let mut on_big = 0;
    for (p, d) in samples(&mesh, n, 10) {
        assert_eq!(p.z, 0.0);
        assert_eq!(d, Vec3::Z, "the triangles' normal");
        let inside = |t: [Vec3; 3]| {
            let e = |a: Vec3, b: Vec3| (b - a).cross(p - a).z >= -1e-5;
            e(t[0], t[1]) && e(t[1], t[2]) && e(t[2], t[0])
        };
        assert!(inside(small) || inside(big), "{p}");
        on_big += usize::from(inside(big) && !inside(small));
    }
    assert!((on_big as f32 / n as f32 - 0.75).abs() < 0.02);
    // Without triangles: the origin, heading by its aim.
    let empty = Shape::Mesh {
        mesh: String::new(),
        surface: MeshSurface::default(),
        aim: Aim::default(),
    };
    assert_eq!(samples(&empty, 1, 1)[0], (Vec3::ZERO, Vec3::NEG_Z));
    assert_eq!(MeshSurface::octahedron().triangles().len(), 8);
}

proptest! {
    // spec: SFX-086, SFX-088
    #[test]
    fn every_aim_cone_stays_in_its_angles(lo in 0.0f32..3.1, span in 0.0f32..3.1, seed in 0u64..1000) {
        let hi = (lo + span).min(PI);
        let mut rng = Rng::new(seed, 0);
        for sampling in [Sampling::Uniform, Sampling::Linear] {
            for _ in 0..50 {
                let d = cone_direction(&mut rng, lo, hi, sampling);
                prop_assert!(is_unit(d));
                let a = polar(d);
                prop_assert!(a >= lo - 2e-3 && a <= hi + 2e-3, "{} not in {}..{}", a, lo, hi);
            }
        }
    }

    // spec: SFX-088
    #[test]
    fn every_box_sample_is_inside(x in 0.0f32..5.0, y in 0.0f32..5.0, z in 0.0f32..5.0, surface: bool, seed in 0u64..1000) {
        let h = Vec3::new(x, y, z);
        let shape = Shape::Box { half_extents: h, surface, aim: Aim::Outward };
        for (p, d) in samples(&shape, 50, seed) {
            prop_assert!(p.abs().cmple(h + 1e-4).all());
            prop_assert!(d.is_finite());
        }
    }
}

fn mover(per_distance: f32, rate: f32) -> EffectInstance {
    let def = EffectDef::new("t").emitter(
        EmitterDef::new("trail")
            .shape(Shape::cone(0.0, 0.0))
            .rate(rate)
            .per_distance(per_distance)
            .speed(0.0, 0.0)
            .lifetime(100.0, 0.0)
            .capacity(100_000),
    );
    EffectInstance::new(Arc::new(def), 1)
}

fn at(x: f32) -> Affine3A {
    Affine3A::from_translation(Vec3::new(x, 0.0, 0.0))
}

// spec: SFX-090
#[test]
fn distance_emits_per_unit_travelled_and_carries_its_fraction() {
    let mut fx = mover(3.0, 0.0);
    fx.update(0.0, &Inputs::default(), at(0.0));
    let mut x = 0.0;
    // Half a unit per update: 1.5 particles each, the fraction carried.
    let mut counts = Vec::new();
    for _ in 0..10 {
        x += 0.5;
        fx.update(0.1, &Inputs::default(), at(x));
        counts.push(fx.live());
    }
    assert_eq!(counts, [1, 3, 4, 6, 7, 9, 10, 12, 13, 15]);
    // Spread evenly along the path: one particle every 1/3 unit.
    let pool = fx.pool(0);
    for k in 1..pool.len() {
        let gap = pool.position[k].x - pool.position[k - 1].x;
        assert!((gap - 1.0 / 3.0).abs() < 1e-3, "gap {k}: {gap}");
    }
    // Standing still emits nothing; the LOD scales it.
    fx.update(0.1, &Inputs::default(), at(x));
    assert_eq!(fx.live(), 15);
    let mut half = mover(3.0, 0.0);
    half.update(0.0, &Inputs::default(), at(0.0));
    half.update(
        0.1,
        &Inputs {
            lod: 0.5,
            ..Inputs::default()
        },
        at(10.0),
    );
    assert_eq!(half.live(), 15);
}

// spec: SFX-090
#[test]
fn distance_emission_adds_to_the_rate_and_the_bursts() {
    let def = EffectDef::new("t").emitter(
        EmitterDef::new("both")
            .shape(Shape::cone(0.0, 0.0))
            .rate(10.0)
            .per_distance(2.0)
            .burst(Burst {
                time: 0.0,
                count: 5,
                repeat: None,
                ..Default::default()
            })
            .speed(0.0, 0.0)
            .lifetime(100.0, 0.0)
            .capacity(1000),
    );
    let mut fx = EffectInstance::new(Arc::new(def), 1);
    fx.update(0.0, &Inputs::default(), at(0.0));
    assert_eq!(fx.live(), 5);
    // One second, four units: 10 by time and 8 by distance.
    fx.update(1.0, &Inputs::default(), at(4.0));
    assert_eq!(fx.live(), 5 + 10 + 8);
}

// spec: SFX-090
#[test]
fn a_teleport_emits_what_fits_without_listing_what_it_owes() {
    // A jump of a billion units owes three billion particles by distance; the update emits the
    // pool's room, the earliest along the path, without listing the rest.
    let mut fx = mover(3.0, 0.0);
    fx.update(0.0, &Inputs::default(), at(0.0));
    fx.update(0.1, &Inputs::default(), at(1.0e9));
    assert_eq!(fx.live(), 100_000);
    let pool = fx.pool(0);
    let last = (0..pool.len())
        .map(|i| pool.position[i].x)
        .fold(0.0, f32::max);
    assert!(last < 1.0e5, "the earliest along the path: {last}");
}

// spec: SFX-095
#[test]
fn curves_over_speed_read_the_speed_range() {
    assert_eq!(Ctx::speed_fraction(5.0, (0.0, 10.0)), 0.5);
    assert_eq!(Ctx::speed_fraction(-1.0, (0.0, 10.0)), 0.0);
    assert_eq!(Ctx::speed_fraction(20.0, (2.0, 10.0)), 1.0);
    assert_eq!(Ctx::speed_fraction(3.0, (4.0, 4.0)), 0.0);
    assert_eq!(Ctx::speed_fraction(4.0, (4.0, 4.0)), 1.0);
    assert_eq!(Ctx::speed_fraction(f32::NAN, (0.0, 1.0)), 0.0);
    // Size grows with speed, colour cools with it: each particle by its own speed.
    let def = EffectDef::new("t").emitter(
        EmitterDef::new("e")
            .shape(Shape::cone(0.0, 0.0))
            .rate(0.0)
            .burst(Burst {
                time: 0.0,
                count: 64,
                repeat: None,
                ..Default::default()
            })
            .speed(5.0, 1.0)
            .speed_range(1.0, 9.0)
            .lifetime(10.0, 0.0)
            .capacity(64)
            .size(Prop::curve(
                Input::Speed,
                Curve::linear(&[(0.0, 1.0), (1.0, 3.0)]),
            )),
    );
    let mut fx = EffectInstance::new(Arc::new(def), 3);
    fx.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    let batch = &fx.batches()[0];
    assert_eq!(batch.count, 64);
    let mut sizes = Vec::new();
    for i in 0..64 {
        let d = batch.particle(i);
        let speed = Vec3::new(d[4], d[5], d[6]).length();
        let expect = 1.0 + 2.0 * ((speed - 1.0) / 8.0).clamp(0.0, 1.0);
        assert!(
            (d[7] - expect).abs() < 1e-4,
            "{speed}: {} vs {expect}",
            d[7]
        );
        sizes.push(d[7]);
    }
    assert!(sizes.iter().any(|s| *s > 2.0) && sizes.iter().any(|s| *s < 2.0));
}

// spec: SFX-096
#[test]
fn shapes_distance_and_speed_round_trip_through_ron_and_rust() {
    let def = crate::fields::every_field_and_shape();
    let text = simple_effects::io::to_ron(&def).unwrap();
    assert_eq!(simple_effects::io::from_ron(&text).unwrap(), def);
    // An old file's sphere and cone read with their defaults.
    let old = "(name: \"o\", emitters: [(name: \"a\", offset: (0.0, 0.0, 0.0), shape: \
               Sphere(radius: 1.0, surface: false), rate: Const(1.0), bursts: [], capacity: 4, \
               lifetime: Const(1.0), lifetime_jitter: 0.0, speed: Const(1.0), speed_jitter: 0.0, \
               inherit_velocity: 0.0, size: Const(1.0), color: Const((1.0, 1.0, 1.0, 1.0)), \
               rotation: (0.0, 0.0), spin: (0.0, 0.0), fields: [LinearDrag(1.0)], custom: [], \
               appearance: (look: \"soft_glow\", facing: Camera))], lights: [], light_budget: 8)";
    let read = simple_effects::io::from_ron(old).unwrap();
    assert_eq!(read.emitters[0].shape, Shape::sphere(1.0, false));
    assert_eq!(read.emitters[0].per_distance, Prop::Const(0.0));
    assert_eq!(read.emitters[0].speed_range, DEFAULT_SPEED_RANGE);
    // Neutral new values stay out of the file.
    let plain = simple_effects::io::to_ron(&read).unwrap();
    for word in ["inner_radius", "sampling", "per_distance", "speed_range"] {
        assert!(!plain.contains(word), "{word} in {plain}");
    }
    // An unknown field of a new shape is refused.
    let bad = old.replace(
        "Sphere(radius: 1.0, surface: false)",
        "Box(half_extents: (1.0, 1.0, 1.0), corners: 3)",
    );
    assert!(simple_effects::io::from_ron(&bad).is_err());
}

// spec: SFX-086, SFX-088, SFX-089
#[test]
fn degenerate_shapes_sample_finite_unit_directions() {
    let a = Vec3::new(1.0, 2.0, 3.0);
    let mut shapes = vec![
        Shape::sphere(0.0, false),
        Shape::sphere(0.0, true),
        Shape::Sphere {
            radius: 0.0,
            surface: false,
            inner_radius: 2.0,
            sampling: Sampling::Linear,
        },
        Shape::cone(0.0, 0.0),
        Shape::Cone {
            half_angle: 0.0,
            radius: 0.0,
            inner_angle: 1.0,
            min_distance: 3.0,
            max_distance: 0.0,
            sampling: Sampling::Uniform,
        },
        Shape::Disc {
            radius: 0.0,
            inner_radius: 0.0,
            aim: Aim::Outward,
        },
        Shape::Line {
            start: a,
            end: a,
            aim: Aim::Outward,
        },
    ];
    for surface in [false, true] {
        shapes.push(Shape::Box {
            half_extents: Vec3::ZERO,
            surface,
            aim: Aim::Outward,
        });
        // A flat box: two faces of area, four without.
        shapes.push(Shape::Box {
            half_extents: Vec3::new(1.0, 1.0, 0.0),
            surface,
            aim: Aim::Outward,
        });
    }
    for triangles in [
        vec![],
        vec![[a, a, a]],
        vec![[Vec3::ZERO, Vec3::X, Vec3::X * 2.0]],
        vec![[Vec3::ZERO, Vec3::X, Vec3::Y], [a, a, a]],
        vec![
            [Vec3::NAN, Vec3::X, Vec3::Y],
            [Vec3::ZERO, Vec3::X, Vec3::Y],
        ],
    ] {
        shapes.push(Shape::Mesh {
            mesh: String::new(),
            surface: MeshSurface::new(triangles),
            aim: Aim::Outward,
        });
    }
    for shape in &shapes {
        for (p, d) in samples(shape, 500, 4) {
            assert!(p.is_finite() && is_unit(d), "{shape:?}: {p} {d}");
        }
    }
}

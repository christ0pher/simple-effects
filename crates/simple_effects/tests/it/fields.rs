//! SE2's fields: air, radial, vortex, noise, jitter, planes, kill regions and their bounds;
//! their parameters, explanations, files and snippets (spec simple_effects.md SFX-091..SFX-096).

use proptest::prelude::*;
use simple_effects::field::{
    approach_blend, distance_fraction, jitter_target, particle_draws, plane_move, vortex_accel,
};
use simple_effects::glam::{Affine3A, Quat, Vec3};
use simple_effects::noise::{curl_noise, gradient_noise};
use simple_effects::*;
use std::sync::Arc;

/// A definition with every SE2 shape and field, and the distance and speed values.
pub fn every_field_and_shape() -> EffectDef {
    let e = |name: &str, shape: Shape| {
        EmitterDef::new(name)
            .shape(shape)
            .rate(20.0)
            .lifetime(1.0, 0.0)
            .capacity(64)
    };
    EffectDef::new("se2")
        .emitter(
            e(
                "shell",
                Shape::Sphere {
                    radius: 2.0,
                    surface: false,
                    inner_radius: 1.0,
                    sampling: Sampling::Linear,
                },
            )
            .per_distance(Prop::curve(
                Input::Intensity,
                Curve::linear(&[(0.0, 1.0), (1.0, 4.0)]),
            ))
            .speed_range(2.0, 12.0)
            .size(Prop::curve(
                Input::Speed,
                Curve::linear(&[(0.0, 1.0), (1.0, 2.0)]),
            ))
            .field(Field::Air {
                wind: Vec3::new(1.0, 0.0, 0.0),
                rate: Prop::Const(2.0),
            })
            .field(Field::Radial {
                center: Vec3::new(0.0, 1.0, 0.0),
                strength: Prop::Const(-3.0),
                radius: 4.0,
                falloff: Curve::linear(&[(0.0, 1.0), (1.0, 0.001)]),
                approach: 1.2,
                bounds: Bounds::Sphere {
                    center: Vec3::ZERO,
                    radius: 6.0,
                },
            }),
        )
        .emitter(
            e(
                "cone",
                Shape::Cone {
                    half_angle: 0.5,
                    radius: 0.0,
                    inner_angle: 0.1,
                    min_distance: 0.5,
                    max_distance: 1.0,
                    sampling: Sampling::Linear,
                },
            )
            .field(Field::Vortex {
                center: Vec3::ZERO,
                axis: Vec3::Y,
                strength: Prop::Const(4.0),
                pull: Prop::curve(Input::NodeAge, Curve::linear(&[(0.0, 0.0), (2.0, 1.0)])),
                radius: 3.0,
                falloff: field::default_falloff(),
                bounds: Bounds::Box {
                    center: Vec3::ZERO,
                    half_extents: Vec3::splat(4.0),
                },
            })
            .field(Field::Noise {
                strength: Prop::Const(2.0),
                frequency: 0.7,
                scroll: Vec3::new(0.0, 0.3, 0.0),
                seed: 5,
                bounds: Bounds::Everywhere,
            }),
        )
        .emitter(
            e(
                "box",
                Shape::Box {
                    half_extents: Vec3::new(1.0, 2.0, 3.0),
                    surface: true,
                    aim: Aim::Outward,
                },
            )
            .field(Field::Jitter {
                strength: Prop::Const(1.5),
                rate: Prop::Const(3.0),
            })
            .field(Field::Plane {
                point: Vec3::new(0.0, -1.0, 0.0),
                normal: Vec3::Y,
                restitution: 0.6,
                friction: 0.2,
                kill: false,
            }),
        )
        .emitter(
            e(
                "ring",
                Shape::Disc {
                    radius: 2.0,
                    inner_radius: 1.5,
                    aim: Aim::Cone {
                        min_angle: 0.2,
                        max_angle: 0.4,
                        sampling: Sampling::Linear,
                    },
                },
            )
            .field(Field::Kill {
                bounds: Bounds::Sphere {
                    center: Vec3::ZERO,
                    radius: 8.0,
                },
                inside: false,
            }),
        )
        .emitter(e(
            "line",
            Shape::Line {
                start: Vec3::ZERO,
                end: Vec3::new(0.0, 0.0, -3.0),
                aim: Aim::ANY,
            },
        ))
        .emitter(e(
            "mesh",
            Shape::Mesh {
                mesh: "models/hull.glb#Mesh0/Primitive0".into(),
                surface: MeshSurface::new(vec![[Vec3::ZERO, Vec3::X, Vec3::Y]]),
                aim: Aim::Outward,
            },
        ))
}

const DT: f32 = 1.0 / 60.0;

fn set_velocity(params: simple_effects::glam::Vec4, particle: &mut FieldParticle<'_>, _: f32) {
    *particle.velocity = params.truncate();
}

/// One particle at `p` with velocity `v` under `fields`, stepped once by `dt` with the effect
/// at `transform`: its position and velocity after the step, `None` when removed. (A custom
/// field first gives the still particle its velocity.)
fn step_one(
    fields: Vec<Field>,
    p: Vec3,
    v: Vec3,
    dt: f32,
    transform: Affine3A,
) -> Option<(Vec3, Vec3)> {
    let mut e = EmitterDef::new("e")
        .offset(transform.inverse().transform_point3(p))
        .shape(Shape::cone(0.0, 0.0))
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count: 1,
            repeat: None,
            ..Default::default()
        })
        .speed(0.0, 0.0)
        .lifetime(100.0, 0.0)
        .capacity(1)
        .field(Field::Custom(CustomField {
            name: "set",
            params: v.extend(0.0),
            apply: set_velocity,
        }));
    e.fields.extend(fields);
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), 1);
    fx.update(0.0, &Inputs::default(), transform);
    assert!((fx.pool(0).position[0] - p).length() < 1e-4, "placed");
    fx.update(dt, &Inputs::default(), transform);
    let pool = fx.pool(0);
    (pool.len() == 1).then(|| (pool.position[0], pool.velocity[0]))
}

/// A batch's floats as bits (a particle's seed is a float of arbitrary bits).
fn bits(fx: &EffectInstance) -> Vec<Vec<u32>> {
    fx.batches()
        .iter()
        .map(|b| b.data.iter().map(|x| x.to_bits()).collect())
        .collect()
}

fn close(a: Vec3, b: Vec3, tol: f32) -> bool {
    (a - b).length() <= tol * (1.0 + b.length())
}

// spec: SFX-010
#[test]
fn gravity_and_drag_act_as_before() {
    let (p, v) = step_one(
        vec![
            Field::Gravity(Vec3::new(0.0, -9.8, 0.0)),
            Field::LinearDrag(0.5),
        ],
        Vec3::ZERO,
        Vec3::X * 4.0,
        DT,
        Affine3A::IDENTITY,
    )
    .unwrap();
    let want = (Vec3::X * 4.0 + Vec3::new(0.0, -9.8, 0.0) * DT) * (-0.5 * DT).exp();
    assert!(close(v, want, 1e-5));
    assert!(close(p, want * DT, 1e-5));
}

// spec: SFX-091
#[test]
fn air_approaches_its_wind() {
    let wind = Vec3::new(0.0, 0.0, 5.0);
    let air = Field::Air {
        wind,
        rate: Prop::Const(3.0),
    };
    let (_, v) = step_one(
        vec![air.clone()],
        Vec3::ZERO,
        Vec3::X * 2.0,
        0.1,
        Affine3A::IDENTITY,
    )
    .unwrap();
    assert!(close(v, Vec3::X * 2.0 + (wind - Vec3::X * 2.0) * 0.3, 1e-5));
    // A long step reaches the wind and stops there.
    let (_, v) = step_one(
        vec![air],
        Vec3::ZERO,
        Vec3::X * 2.0,
        1.0,
        Affine3A::IDENTITY,
    )
    .unwrap();
    assert!(close(v, wind, 1e-6));
    assert_eq!(approach_blend(-1.0, 0.1), 0.0);
    assert_eq!(approach_blend(f32::NAN, 0.1), 0.0);
}

// spec: SFX-092
#[test]
fn a_radial_field_pushes_out_or_pulls_in_with_its_falloff() {
    let at = Vec3::new(2.0, 0.0, 0.0);
    let v0 = Vec3::new(0.0, 0.0, 1.0);
    // Force: strength 6 at half the radius of 4, falloff 1 → 0: 3 along +x.
    let (_, v) = step_one(
        vec![Field::radial(Vec3::ZERO, 6.0, 4.0)],
        at,
        v0,
        DT,
        Affine3A::IDENTITY,
    )
    .unwrap();
    assert!(close(v, v0 + Vec3::X * (3.0 * DT), 1e-5));
    let (_, v) = step_one(
        vec![Field::radial(Vec3::ZERO, -6.0, 4.0)],
        at,
        v0,
        DT,
        Affine3A::IDENTITY,
    )
    .unwrap();
    assert!(close(v, v0 - Vec3::X * (3.0 * DT), 1e-5));
    // Its centre moves with the effect.
    let moved = Affine3A::from_translation(Vec3::new(10.0, 0.0, 0.0));
    let (_, v) = step_one(
        vec![Field::radial(Vec3::ZERO, 6.0, 4.0)],
        at + Vec3::new(10.0, 0.0, 0.0),
        v0,
        DT,
        moved,
    )
    .unwrap();
    assert!(close(v, v0 + Vec3::X * (3.0 * DT), 1e-4));
    // Outside its bounds it does nothing.
    let bounded = Field::Radial {
        center: Vec3::ZERO,
        strength: Prop::Const(6.0),
        radius: 4.0,
        falloff: field::default_falloff(),
        approach: 0.0,
        bounds: Bounds::Sphere {
            center: Vec3::ZERO,
            radius: 1.0,
        },
    };
    let (_, v) = step_one(vec![bounded], at, v0, DT, Affine3A::IDENTITY).unwrap();
    assert!(close(v, v0, 1e-6));
    assert_eq!(distance_fraction(10.0, 0.0), 1.0);
    assert_eq!(distance_fraction(0.0005, 0.0), 0.5);
}

// spec: SFX-092
#[test]
fn a_vortex_swirls_around_its_axis_and_pulls_toward_it() {
    let falloff = Curve::linear(&[(0.0, 1.0), (1.0, 1.0)]);
    let a = vortex_accel(Vec3::X, Vec3::ZERO, Vec3::Y, (2.0, 0.0), 5.0, &falloff);
    // Counter-clockwise seen from +Y: at +X it heads to -Z.
    assert!(close(a, Vec3::NEG_Z * 2.0, 1e-6));
    let a = vortex_accel(
        Vec3::X * 3.0 + Vec3::Y * 7.0,
        Vec3::ZERO,
        Vec3::Y,
        (0.0, 1.5),
        5.0,
        &falloff,
    );
    assert!(close(a, Vec3::NEG_X * 1.5, 1e-6));
    assert_eq!(
        vortex_accel(Vec3::Y, Vec3::ZERO, Vec3::Y, (2.0, 1.0), 5.0, &falloff),
        Vec3::ZERO
    );
    // A particle on a circle keeps orbiting: its distance from the axis changes little.
    let mut p = Vec3::X;
    let mut v = Vec3::NEG_Z;
    for _ in 0..600 {
        v += (vortex_accel(p, Vec3::ZERO, Vec3::Y, (0.0, 1.0), 5.0, &falloff)) * DT;
        p += v * DT;
    }
    assert!((p.length() - 1.0).abs() < 0.05, "{}", p.length());
}

// spec: SFX-093
#[test]
fn the_noise_is_smooth_divergence_free_and_seeded() {
    // Its gradient is the value's derivative.
    for k in 0..50 {
        let p = Vec3::new(
            0.37 * k as f32,
            -1.3 + 0.11 * k as f32,
            2.9 - 0.07 * k as f32,
        );
        let (v, g) = gradient_noise(p, 7);
        let h = 1e-3;
        let fd = Vec3::new(
            gradient_noise(p + Vec3::X * h, 7).0 - v,
            gradient_noise(p + Vec3::Y * h, 7).0 - v,
            gradient_noise(p + Vec3::Z * h, 7).0 - v,
        ) / h;
        assert!(
            (fd - g).length() < 0.02 * (1.0 + g.length()),
            "{p}: {fd} vs {g}"
        );
    }
    // The curl's divergence is zero.
    for k in 0..50 {
        let p = Vec3::new(0.21 * k as f32, 0.5 - 0.13 * k as f32, 0.17 * k as f32);
        let h = 1e-2;
        let d = |a: Vec3| curl_noise(p + a * h, 3) - curl_noise(p - a * h, 3);
        let div = (d(Vec3::X).x + d(Vec3::Y).y + d(Vec3::Z).z) / (2.0 * h);
        assert!(div.abs() < 0.05, "{p}: {div}");
    }
    assert_eq!(
        curl_noise(Vec3::splat(0.4), 1),
        curl_noise(Vec3::splat(0.4), 1)
    );
    assert_ne!(
        curl_noise(Vec3::splat(0.4), 1),
        curl_noise(Vec3::splat(0.4), 2)
    );
}

fn smoke(seed: u64, noise: bool) -> EffectInstance {
    let mut e = EmitterDef::new("smoke")
        .shape(Shape::sphere(0.5, false))
        .rate(200.0)
        .speed(1.0, 0.3)
        .lifetime(2.0, 0.2)
        .capacity(1024);
    if noise {
        e = e.field(Field::noise(3.0, 0.8));
    }
    EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), seed)
}

fn run(fx: &mut EffectInstance, n: usize) {
    for _ in 0..n {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    }
}

// spec: SFX-093
#[test]
fn turbulence_is_deterministic_with_the_seed() {
    let (mut a, mut b, mut c, mut off) = (
        smoke(4, true),
        smoke(4, true),
        smoke(5, true),
        smoke(4, false),
    );
    for fx in [&mut a, &mut b, &mut c, &mut off] {
        run(fx, 90);
    }
    assert_eq!(bits(&a), bits(&b), "the same seed: bit for bit");
    assert_ne!(bits(&a), bits(&c), "another seed: another pattern");
    assert_ne!(bits(&a), bits(&off), "the noise moves them");
}

// spec: SFX-093
#[test]
fn jitter_approaches_a_random_velocity_from_the_particle() {
    let d = particle_draws(17, 0.25);
    assert_eq!(d, particle_draws(17, 0.25));
    assert_ne!(d, particle_draws(17, 0.5));
    assert!(d.iter().all(|x| (0.0..1.0).contains(x)));
    let t = jitter_target(d, 2.0);
    assert!(t.length() <= 2.0 + 1e-5);
    assert_eq!(jitter_target([0.5, 0.5, 0.5, 1.0], 2.0), Vec3::ZERO);
}

// spec: SFX-094
#[test]
fn a_plane_bounces_at_the_crossing_or_removes() {
    let q = (Vec3::ZERO, Vec3::Y);
    // From y = 1 at -10 units/s for 0.2 s: crosses at half the step, then rises at 5 for 0.1 s.
    let (p, v) = plane_move(
        q,
        0.5,
        0.0,
        false,
        Vec3::Y,
        Vec3::new(0.0, -1.0, 0.0),
        Vec3::new(0.0, -10.0, 0.0),
        0.2,
    )
    .unwrap();
    assert!(close(v, Vec3::new(0.0, 5.0, 0.0), 1e-6));
    assert!(close(p, Vec3::new(0.0, 0.5, 0.0), 1e-6));
    // Friction on the tangential part.
    let (_, v) = plane_move(
        q,
        1.0,
        0.25,
        false,
        Vec3::Y,
        Vec3::new(4.0, -1.0, 0.0),
        Vec3::new(4.0, -2.0, 0.0),
        1.0,
    )
    .unwrap();
    assert!(close(v, Vec3::new(3.0, 2.0, 0.0), 1e-6));
    assert!(
        plane_move(q, 0.5, 0.0, true, Vec3::Y, Vec3::NEG_Y, Vec3::NEG_Y, 1.0).is_none(),
        "kill"
    );
    // In front: untouched.
    assert_eq!(
        plane_move(q, 0.5, 0.0, false, Vec3::Y, Vec3::Y * 0.5, Vec3::NEG_Y, 0.5),
        Some((Vec3::Y * 0.5, Vec3::NEG_Y))
    );
}

proptest! {
    // spec: SFX-094
    #[test]
    fn no_particle_stays_behind_a_plane(
        px in -3.0f32..3.0, py in -2.0f32..3.0, pz in -3.0f32..3.0,
        vx in -20.0f32..20.0, vy in -20.0f32..20.0, vz in -20.0f32..20.0,
        nx in -1.0f32..1.0, ny in 0.1f32..1.0, restitution in 0.0f32..1.0, kill: bool,
    ) {
        let n = Vec3::new(nx, ny, 0.0).normalize();
        let plane = Field::Plane {
            point: Vec3::new(0.0, -0.5, 0.0),
            normal: n,
            restitution,
            friction: 0.1,
            kill,
        };
        let p = Vec3::new(px, py, pz);
        let v = Vec3::new(vx, vy, vz);
        let turn = Affine3A::from_rotation_translation(Quat::from_rotation_z(0.3), Vec3::new(1.0, 2.0, 0.0));
        match step_one(vec![Field::Gravity(Vec3::NEG_Y * 9.8), plane], turn.transform_point3(p), turn.transform_vector3(v), DT, turn) {
            Some((p2, _)) => {
                let world_n = turn.transform_vector3(n).normalize();
                let d = (p2 - turn.transform_point3(Vec3::new(0.0, -0.5, 0.0))).dot(world_n);
                prop_assert!(d >= -1e-4, "behind by {}", d);
            }
            None => prop_assert!(kill),
        }
    }
}

// spec: SFX-094
#[test]
fn a_plane_of_a_stretched_effect_stays_a_plane() {
    // A tilted plane through the origin of an effect stretched 3× along X: its world normal is
    // at right angles to the stretched plane (the inverse transpose), and a particle crossing it
    // is stopped on the stretched plane, not on a plane turned by the stretch.
    let local_n = Vec3::new(1.0, 1.0, 0.0).normalize();
    let stretch = Affine3A::from_scale(Vec3::new(3.0, 1.0, 1.0));
    let (q, n) = simple_effects::field::plane_world(stretch, Vec3::ZERO, local_n);
    assert_eq!(q, Vec3::ZERO);
    for along in [Vec3::new(3.0, -1.0, 0.0), Vec3::Z] {
        assert!(n.dot(along).abs() < 1e-6, "{n} · {along}");
    }
    assert!((n.length() - 1.0).abs() < 1e-6 && n.dot(local_n) > 0.0);
    let plane = Field::Plane {
        point: Vec3::ZERO,
        normal: local_n,
        restitution: 0.0,
        friction: 1.0,
        kill: false,
    };
    let (p, _) = step_one(
        vec![plane],
        Vec3::new(0.5, 0.0, 0.0),
        Vec3::new(-60.0, 0.0, 0.0),
        DT,
        stretch,
    )
    .unwrap();
    let local = stretch.inverse().transform_point3(p);
    assert!(
        local.dot(local_n) >= -1e-5,
        "behind the plane in the effect's space: {local}"
    );
}

// spec: SFX-094
#[test]
fn a_kill_region_removes_outside_or_inside() {
    let sphere = Bounds::Sphere {
        center: Vec3::ZERO,
        radius: 2.0,
    };
    let kill = |inside| Field::Kill {
        bounds: sphere,
        inside,
    };
    let id = Affine3A::IDENTITY;
    assert!(step_one(vec![kill(false)], Vec3::X, Vec3::X, DT, id).is_some());
    assert!(step_one(vec![kill(false)], Vec3::X * 3.0, Vec3::X, DT, id).is_none());
    assert!(step_one(vec![kill(true)], Vec3::X, Vec3::X, DT, id).is_none());
    assert!(
        Bounds::Box {
            center: Vec3::ONE,
            half_extents: Vec3::splat(0.5),
        }
        .contains(Vec3::new(1.4, 0.6, 1.0))
    );
    assert!(Bounds::Everywhere.contains(Vec3::splat(1e9)));
}

// spec: SFX-096
#[test]
fn every_new_parameter_is_listed_explained_and_set() {
    let def = every_field_and_shape();
    let list = param::params(&def);
    for p in &list {
        assert!(
            !p.title.is_empty() && p.title != "Value",
            "{} has no title",
            p.path
        );
        assert!(!p.description.is_empty(), "{} has no description", p.path);
        if matches!(
            p.kind,
            param::ParamKind::Float { .. } | param::ParamKind::Int { .. }
        ) {
            assert!(p.typical.is_some(), "{}", p.path);
            assert!(!p.unit.is_empty(), "{} has no unit", p.path);
        }
    }
    let at = |path: &str| {
        list.iter()
            .find(|p| p.path == path)
            .unwrap_or_else(|| panic!("no {path}"))
    };
    assert_eq!(at("shell.shape.inner_radius").value, 1.0);
    assert_eq!(at("shell.shape.sampling").value, 1.0);
    assert_eq!(at("shell.per_distance.kind").value, 1.0);
    assert_eq!(at("shell.speed_range.max").value, 12.0);
    assert_eq!(at("shell.fields[0].wind.x").unit, "units/s");
    assert_eq!(at("shell.fields[1].strength").title, "Radial strength");
    assert_eq!(
        at("shell.fields[1].falloff.keys[1].value").title,
        "Falloff · key 1"
    );
    let falloff_t = at("shell.fields[1].falloff.keys[1].t");
    assert_eq!(falloff_t.unit, "fraction of the radius");
    assert!(
        falloff_t
            .description
            .contains("(the distance over the radius)")
    );
    assert_eq!(at("shell.fields[1].bounds.radius").value, 6.0);
    assert_eq!(at("cone.shape.max_distance").value, 1.0);
    assert_eq!(at("cone.fields[0].strength").title, "Swirl");
    assert_eq!(at("cone.fields[0].pull.kind").value, 1.0);
    assert_eq!(at("cone.fields[1].frequency").unit, "1/unit");
    assert_eq!(at("box.shape.half_extents.z").value, 3.0);
    assert_eq!(at("box.shape.aim").value, 1.0);
    assert_eq!(at("box.fields[1].restitution").unit, "0..1");
    assert_eq!(at("ring.shape.aim.max_angle").value, 0.4);
    assert_eq!(at("ring.fields[0].inside").value, 0.0);
    assert_eq!(at("line.shape.end.z").value, -3.0);
    assert!(at("mesh.shape").description.contains("mesh"));
    assert_eq!(doc::input(Input::Speed).title, "Particle speed");
    // Setting them.
    let mut d = def.clone();
    param::set(&mut d, "box.fields[1].restitution", 0.9).unwrap();
    param::set(&mut d, "cone.fields[1].strength", 5.0).unwrap();
    param::set(&mut d, "shell.speed_range.min", 1.0).unwrap();
    assert!(matches!(
        d.emitters[2].fields[1],
        Field::Plane { restitution, .. } if restitution == 0.9
    ));
    assert_eq!(d.emitters[0].speed_range, (1.0, 12.0));
    // Choosing a kind starts from its defaults; every kind but custom can be chosen.
    for (k, name) in param::FIELDS.iter().enumerate() {
        let mut d = def.clone();
        let r = param::set(&mut d, "line.fields", 1.0)
            .and_then(|_| param::set(&mut d, "line.fields[0].kind", k as f32));
        assert_eq!(r.is_ok(), *name != "custom", "{name}");
        assert!(param::validate(&d).is_ok());
    }
    for (k, _) in param::SHAPES.iter().enumerate() {
        let mut d = def.clone();
        param::set(&mut d, "line.shape", k as f32).unwrap();
        assert!(param::validate(&d).is_ok());
        assert!(param::params(&d).iter().all(|p| !p.description.is_empty()));
    }
    let mut d = def.clone();
    param::set(&mut d, "line.shape", 6.0).unwrap();
    assert!(
        matches!(&d.emitters[4].shape, Shape::Mesh { surface, .. } if surface.triangles().len() == 8)
    );
    param::set(&mut d, "cone.fields[0].bounds", 0.0).unwrap();
    assert!(matches!(
        d.emitters[1].fields[0],
        Field::Vortex {
            bounds: Bounds::Everywhere,
            ..
        }
    ));
    // The fields' properties are curves the curve editor edits.
    let mut d = def.clone();
    let paths: Vec<String> = param::props_mut(&mut d)
        .into_iter()
        .map(|e| e.path)
        .collect();
    for p in [
        "shell.fields[0].rate",
        "cone.fields[0].pull",
        "box.fields[0].rate",
        "shell.per_distance",
    ] {
        assert!(paths.iter().any(|q| q == p), "{p}");
    }
}

/// The checked-in snippet of [`every_field_and_shape`], written by `codegen::to_rust`.
/// Regenerate it with `SIMPLE_EFFECTS_BLESS=1`.
const SNIPPET: &str = include_str!("snippets/fields.rs.txt");
const SNIPPET_PATH: &str = "tests/it/snippets/fields.rs.txt";

#[allow(clippy::approx_constant)]
mod snippet {
    #[allow(unused_imports)]
    use simple_effects::glam::{Vec3, Vec4};
    use simple_effects::*;
    include!("snippets/fields.rs.txt");
}

// spec: SFX-096
#[test]
fn fields_and_shapes_round_trip_through_the_rust_snippet() {
    let def = every_field_and_shape();
    let text = codegen::to_rust(&def);
    if std::env::var_os("SIMPLE_EFFECTS_BLESS").is_some() {
        std::fs::write(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(SNIPPET_PATH),
            &text,
        )
        .unwrap();
        return;
    }
    assert_eq!(
        text, SNIPPET,
        "the snippet is stale: run with SIMPLE_EFFECTS_BLESS=1"
    );
    assert_eq!(snippet::def(), def);
}

// spec: SFX-096
#[test]
fn the_new_definition_runs_deterministically() {
    let def = Arc::new(every_field_and_shape());
    let mut a = EffectInstance::new(def.clone(), 9);
    let mut b = EffectInstance::new(def, 9);
    for k in 0..120 {
        let t = Affine3A::from_translation(Vec3::new(0.05 * k as f32, 0.0, 0.0));
        a.update(DT, &Inputs::default(), t);
        b.update(DT, &Inputs::default(), t);
    }
    assert_eq!(bits(&a), bits(&b));
    assert!(a.live() > 0);
    for batch in a.batches() {
        assert!(batch.data.iter().all(|x| x.is_finite()));
    }
}

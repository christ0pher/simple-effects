//! Culling bounds (spec docs/spec.md SFX-173..SFX-175): how far a quad reaches, a CPU emitter's
//! box from its particles, a GPU emitter's conservative box from its slots.

use simple_effects::glam::{Affine3A, Quat, Vec3};
use simple_effects::{
    Bounds, Curve, EffectDef, EffectInstance, Emission, EmitterDef, Facing, Field, Input, Inputs,
    Prop, Rng, Sampling, Shape, Simulation, Space, quad_reach,
};
use std::sync::Arc;

/// The corners the vertex stage (particle.wesl) places for a particle at `center` with `size`,
/// `velocity`, `rotation`, seen with the camera's `right` and `up` and from `eye`.
fn corners(
    facing: Facing,
    center: Vec3,
    size: f32,
    velocity: Vec3,
    rotation: f32,
    (right, up, eye): (Vec3, Vec3, Vec3),
    anchored: bool,
) -> Vec<Vec3> {
    let (c, s) = (rotation.cos(), rotation.sin());
    let mut axis_x = (right * c + up * s) * size;
    let mut axis_y = (up * c - right * s) * size;
    let mut middle = center;
    match facing {
        Facing::Velocity { stretch } => {
            let len = size * (1.0 + stretch * velocity.length());
            let to_camera = (eye - center).normalize();
            let v = velocity - to_camera * velocity.dot(to_camera);
            if v.length() > 1e-5 {
                let dir = v.normalize();
                let side = dir.cross(to_camera).normalize();
                axis_y = dir * len;
                axis_x = side * size;
                if anchored {
                    middle = center + axis_y * 0.5;
                }
            }
        }
        Facing::Ribbon { .. } => {
            // Each end of a segment: half the width to the side of its particle.
            return [-0.5, 0.5].map(|k| center + right * size * k).to_vec();
        }
        _ => {}
    }
    let mut out = Vec::new();
    for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)] {
        out.push(middle + axis_x * x + axis_y * y);
    }
    out
}

const FACINGS: [Facing; 6] = [
    Facing::Camera,
    Facing::Velocity { stretch: 0.0 },
    Facing::Velocity { stretch: 0.3 },
    Facing::Velocity { stretch: -2.0 },
    Facing::Ribbon { max_link: 0.0 },
    Facing::Perp {
        viewing_angle_fade: 0.0,
    },
];

// spec: SFX-173
#[test]
fn no_corner_lies_beyond_the_quads_reach() {
    let mut rng = Rng::new(9, 0);
    let v3 = |rng: &mut Rng, k: f32| Vec3::new(rng.signed(), rng.signed(), rng.signed()) * k;
    for _ in 0..4000 {
        let center = v3(&mut rng, 5.0);
        let velocity = v3(&mut rng, 8.0);
        let size = rng.signed() * 3.0;
        let rotation = rng.signed() * 7.0;
        let view = Quat::from_euler(
            simple_effects::glam::EulerRot::XYZ,
            rng.signed() * 3.0,
            rng.signed() * 3.0,
            rng.signed() * 3.0,
        );
        let eye = center + v3(&mut rng, 20.0) + Vec3::splat(0.1);
        let camera = (view * Vec3::X, view * Vec3::Y, eye);
        for facing in FACINGS {
            let reach = quad_reach(facing, size, velocity.length());
            for anchored in [false, true] {
                for p in corners(facing, center, size, velocity, rotation, camera, anchored) {
                    let d = (p - center).length();
                    assert!(d <= reach * (1.0 + 1e-5) + 1e-5, "{facing:?} {d} > {reach}");
                }
            }
        }
    }
    // The square's corner is exactly at the reach; a ribbon's at half the size.
    assert!((quad_reach(Facing::Camera, 2.0, 0.0) - 2f32.sqrt()).abs() < 1e-6);
    assert_eq!(quad_reach(Facing::Ribbon { max_link: 0.0 }, -2.0, 9.0), 1.0);
    assert_eq!(quad_reach(Facing::Velocity { stretch: 0.5 }, 2.0, 2.0), 5.0);
}

/// A spray of `facing` with gravity, sizes over age, moving through the world.
fn spray(facing: Facing) -> EmitterDef {
    let mut e = EmitterDef::new("e")
        .shape(Shape::Sphere {
            radius: 0.5,
            surface: false,
            inner_radius: 0.0,
            sampling: Sampling::Uniform,
        })
        .rate(Prop::Const(120.0))
        .speed(Prop::Const(3.0), 0.5)
        .lifetime(Prop::Const(2.0), 0.3)
        .size(Prop::Curve {
            input: Input::ParticleAgeNorm,
            curve: Curve::linear(&[(0.0, 0.2), (0.5, 1.4), (1.0, 0.1)]),
        })
        .capacity(1024)
        .field(Field::Gravity(Vec3::new(0.0, -4.0, 1.0)))
        .field(Field::LinearDrag(0.3))
        .field(Field::Air {
            wind: Vec3::new(5.0, 0.0, 0.0),
            rate: Prop::Const(0.8),
        });
    e.appearance.facing = facing;
    e.inherit_velocity = 1.0;
    e
}

fn moving(k: u32) -> Affine3A {
    Affine3A::from_scale_rotation_translation(
        Vec3::splat(1.0 + 0.002 * k as f32),
        Quat::from_rotation_y(0.03 * k as f32),
        Vec3::new(0.08 * k as f32, 0.02 * k as f32, 0.0),
    )
}

fn inside((lo, hi): (Vec3, Vec3), p: Vec3, r: f32) -> bool {
    let eps = 1e-4 * (1.0 + p.abs().max_element());
    (p - Vec3::splat(r)).cmpge(lo - eps).all() && (p + Vec3::splat(r)).cmple(hi + eps).all()
}

// spec: SFX-174
#[test]
fn a_cpu_emitter_s_box_holds_every_quad() {
    for facing in FACINGS {
        for space in [Space::World, Space::Local] {
            let mut e = spray(facing);
            e.space = space;
            let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), 3);
            for k in 0..90 {
                fx.update(1.0 / 30.0, &Inputs::default(), moving(k));
                let b = &fx.batches()[0];
                assert!(!b.unbounded);
                let rows = b.rows();
                let Some(bounds) = b.bounds else {
                    assert!(rows.is_empty());
                    continue;
                };
                for r in &rows {
                    let reach = quad_reach(facing, r.size, r.velocity.length());
                    assert!(
                        inside(bounds, r.position, reach),
                        "{facing:?} {space:?} {k}"
                    );
                }
                // Tight: some quad touches each side.
                let lo = rows
                    .iter()
                    .map(|r| r.position.x - quad_reach(facing, r.size, r.velocity.length()))
                    .fold(f32::INFINITY, f32::min);
                assert_eq!(lo, bounds.0.x);
            }
        }
    }
}

// spec: SFX-174
#[test]
fn sizes_in_pixels_are_unbounded() {
    let mut e = spray(Facing::Camera);
    e.appearance.screen_size = true;
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), 3);
    fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
    let b = &fx.batches()[0];
    assert!(b.unbounded && b.bounds.is_none() && b.count > 0);
}

/// `e` on the GPU (backend on) and its CPU twin, updated together `n` times; checks after each
/// update that the twin's quads lie in the GPU emitter's box.
fn gpu_holds_its_twin(e: EmitterDef, n: u32) {
    gpu_holds_its_twin_at(e, n, moving);
}

/// [`gpu_holds_its_twin`] with the instance at `at(k)`.
fn gpu_holds_its_twin_at(e: EmitterDef, n: u32, at: fn(u32) -> Affine3A) {
    let gpu_def = EffectDef::new("t").emitter(e.clone().simulation(Simulation::Gpu));
    let mut gpu = EffectInstance::new(Arc::new(gpu_def.clone()), 5);
    gpu.set_gpu(true);
    let mut cpu = EffectInstance::new(Arc::new(gpu_def.clone()), 5);
    cpu.set_gpu(false);
    let mut checked = 0;
    for k in 0..n {
        let dt = [1.0 / 30.0, 1.0 / 90.0, 1.0 / 20.0][k as usize % 3];
        gpu.update(dt, &Inputs::default(), at(k));
        cpu.update(dt, &Inputs::default(), at(k));
        assert!(gpu.gpu_frame(0).is_some());
        let g = &gpu.batches()[0];
        assert!(!g.unbounded, "{e:?}");
        let rows = cpu.batches()[0].rows();
        // The GPU's kills free no slot before its lifetime ends (SFX-147): the slots hold at
        // least the twin's particles.
        assert!(gpu.live() >= rows.len());
        let Some(bounds) = g.bounds else {
            assert!(rows.is_empty());
            continue;
        };
        for r in &rows {
            let reach = quad_reach(e.appearance.facing, r.size, r.velocity.length());
            assert!(
                inside(bounds, r.position, reach),
                "update {k}: {} {reach}",
                r.position
            );
            checked += 1;
        }
    }
    assert!(checked > 1000, "{checked}");
}

// spec: SFX-175
#[test]
fn a_gpu_emitter_s_box_holds_what_its_cpu_twin_draws() {
    for facing in [
        Facing::Camera,
        Facing::Velocity { stretch: 0.3 },
        Facing::Perp {
            viewing_angle_fade: 0.0,
        },
    ] {
        gpu_holds_its_twin(spray(facing), 120);
        let mut local = spray(facing);
        local.space = Space::Local;
        gpu_holds_its_twin(local, 120);
    }
    // Alchemy's spread along the path, a kill region and no fields at all.
    gpu_holds_its_twin(spray(Facing::Camera).emission(Emission::Alchemy), 120);
    let mut killed = spray(Facing::Camera).field(Field::Kill {
        bounds: Bounds::Sphere {
            center: Vec3::ZERO,
            radius: 3.0,
        },
        inside: false,
    });
    killed.lifetime = Prop::Const(4.0);
    gpu_holds_its_twin(killed, 120);
    let mut bare = spray(Facing::Camera);
    bare.fields.clear();
    gpu_holds_its_twin(bare, 120);
}

// spec: SFX-175
#[test]
fn a_gpu_emitter_without_a_speed_limit_is_unbounded() {
    let unbounded = |e: EmitterDef| {
        let def = EffectDef::new("t").emitter(e.simulation(Simulation::Gpu));
        let mut fx = EffectInstance::new(Arc::new(def), 5);
        fx.set_gpu(true);
        fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
        let b = &fx.batches()[0];
        assert!(b.bounds.is_none() || !b.unbounded);
        b.unbounded
    };
    assert!(!unbounded(spray(Facing::Camera)));
    for field in [
        Field::noise(2.0, 0.5),
        Field::radial(Vec3::ZERO, 5.0, 3.0),
        Field::vortex(Vec3::ZERO, Vec3::Y, 5.0, 3.0),
        Field::plane(Vec3::new(0.0, -1.0, 0.0), Vec3::Y, 0.5),
        Field::Jitter {
            strength: Prop::Const(1.0),
            rate: Prop::Const(4.0),
        },
        Field::LinearDrag(-0.5),
    ] {
        assert!(
            unbounded(spray(Facing::Camera).field(field.clone())),
            "{field:?}"
        );
    }
    let mut pixels = spray(Facing::Camera);
    pixels.appearance.screen_size = true;
    assert!(unbounded(pixels));
    let animated = spray(Facing::Camera).animate(
        "fields[0].gravity.y",
        Prop::Curve {
            input: Input::NodeAge,
            curve: Curve::linear(&[(0.0, 0.0), (1.0, -9.0)]),
        },
    );
    assert!(unbounded(animated));
}

// spec: SFX-175
#[test]
fn the_box_holds_a_jittered_response_and_a_small_local_instance() {
    // Gravity pushed up to twice as hard by the response.
    let mut jittered = spray(Facing::Velocity { stretch: 1.0 });
    jittered.response_jitter = 1.0;
    jittered.speed = Prop::Const(0.0);
    jittered.fields = vec![Field::Gravity(Vec3::new(0.0, -20.0, 0.0))];
    gpu_holds_its_twin(jittered.clone(), 120);
    // A local emitter on an instance a tenth the size: its quads keep their world size.
    fn small(k: u32) -> Affine3A {
        Affine3A::from_scale_rotation_translation(
            Vec3::splat(0.1),
            Quat::from_rotation_y(0.03 * k as f32),
            Vec3::new(0.05 * k as f32, 0.0, 0.0),
        )
    }
    for facing in [Facing::Camera, Facing::Velocity { stretch: 1.0 }] {
        let mut local = spray(facing);
        local.space = Space::Local;
        gpu_holds_its_twin_at(local, 120, small);
    }
    let mut local = jittered;
    local.space = Space::Local;
    gpu_holds_its_twin_at(local, 120, small);
}

// spec: SFX-175
#[test]
fn particles_moved_by_fields_a_new_definition_dropped_are_unbounded_until_gone() {
    let mut e = spray(Facing::Camera);
    e.speed = Prop::Const(0.0);
    e.lifetime = Prop::Const(1.0);
    e.fields = vec![Field::Gravity(Vec3::new(0.0, -20.0, 0.0))];
    let def = |e: &EmitterDef| {
        Arc::new(EffectDef::new("t").emitter(e.clone().simulation(Simulation::Gpu)))
    };
    let mut fx = EffectInstance::new(def(&e), 5);
    fx.set_gpu(true);
    let dt = 1.0 / 30.0;
    for _ in 0..30 {
        fx.update(dt, &Inputs::default(), Affine3A::IDENTITY);
    }
    assert!(!fx.batches()[0].unbounded);
    // The gravity removed live: the particles keep the speed they picked up.
    let mut calm = e.clone();
    calm.fields.clear();
    assert!(fx.set_def(def(&calm)));
    fx.update(dt, &Inputs::default(), Affine3A::IDENTITY);
    assert!(fx.batches()[0].unbounded && fx.batches()[0].bounds.is_none());
    // Once every particle from before has died, a box again.
    for _ in 0..40 {
        fx.update(dt, &Inputs::default(), Affine3A::IDENTITY);
    }
    assert!(!fx.batches()[0].unbounded && fx.batches()[0].bounds.is_some());
    // A change that leaves the fields alone keeps the box.
    let mut brighter = calm.clone();
    brighter.color = Prop::Const(simple_effects::glam::Vec4::ONE);
    assert!(fx.set_def(def(&brighter)));
    fx.update(dt, &Inputs::default(), Affine3A::IDENTITY);
    assert!(!fx.batches()[0].unbounded);
}

// spec: SFX-175, SFX-215
#[test]
fn a_gpu_emitter_stays_unbounded_while_particles_an_obstacle_moved_live() {
    use simple_effects::{Obstacle, ObstacleResponse};
    let e = spray(Facing::Camera)
        .simulation(Simulation::Gpu)
        .obstacles(ObstacleResponse::default());
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), 5);
    fx.set_gpu(true);
    let unbounded = |fx: &EffectInstance| fx.batches()[0].unbounded;
    for _ in 0..5 {
        fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
    }
    assert!(!unbounded(&fx), "bounded before any obstacle");
    // A fast ball through the spray drags its particles where no reach foresees.
    fx.set_obstacles(&[Obstacle::sphere(Vec3::ZERO, 0.8, Vec3::new(20.0, 0.0, 0.0))]);
    for _ in 0..3 {
        fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
        assert!(unbounded(&fx), "unbounded while it acts");
    }
    // Gone: the particles it moved still live, so still no box.
    fx.set_obstacles(&[]);
    fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
    assert!(unbounded(&fx), "unbounded while the moved particles live");
    // Once every particle it moved has died (lifetimes at most 2.6 s), the box is back.
    for _ in 0..30 {
        fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
    }
    assert!(!unbounded(&fx), "bounded again");
}

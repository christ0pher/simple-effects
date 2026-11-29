//! Moving obstacles (spec docs/spec.md SFX-214, SFX-215).

use proptest::prelude::*;
use simple_effects::glam::{Affine3A, Quat, Vec3};
use simple_effects::obstacle::{MAX_OBSTACLES, distance, obstacle_move, obstacles_move};
use simple_effects::{
    EffectDef, EffectInstance, EmitterDef, Inputs, Obstacle, ObstacleResponse, Shape, Space,
    codegen, io, param,
};
use std::sync::Arc;

const FULL: ObstacleResponse = ObstacleResponse {
    push: 1.0,
    drag: 0.0,
    reach: 0.0,
};

// spec: SFX-214
#[test]
fn the_distance_to_a_sphere_and_a_capsule() {
    let s = Obstacle::sphere(Vec3::new(1.0, 0.0, 0.0), 0.5, Vec3::ZERO);
    let (d, n) = distance(&s, Vec3::new(3.0, 0.0, 0.0));
    assert_eq!((d, n), (1.5, Vec3::X));
    let (d, n) = distance(&s, Vec3::new(1.0, 0.2, 0.0));
    assert!((d + 0.3).abs() < 1e-6 && n == Vec3::Y);
    // On the centre: out is up.
    assert_eq!(distance(&s, Vec3::new(1.0, 0.0, 0.0)), (-0.5, Vec3::Y));
    let c = Obstacle::capsule(Vec3::ZERO, Vec3::new(0.0, 2.0, 0.0), 0.25, Vec3::ZERO);
    // Beside the segment's middle, beyond its ends.
    let (d, n) = distance(&c, Vec3::new(1.0, 1.0, 0.0));
    assert!((d - 0.75).abs() < 1e-6 && n == Vec3::X, "{d} {n}");
    let (d, n) = distance(&c, Vec3::new(0.0, 3.0, 0.0));
    assert!((d - 0.75).abs() < 1e-6 && n == Vec3::Y);
    let (d, _) = distance(&c, Vec3::new(0.0, -1.0, 0.0));
    assert!((d - 0.75).abs() < 1e-6);
}

// spec: SFX-214
#[test]
fn an_obstacle_goes_into_another_space() {
    let to = Affine3A::from_scale_rotation_translation(
        Vec3::new(2.0, 1.0, 1.0),
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        Vec3::new(0.0, 0.0, 5.0),
    );
    let o = Obstacle::capsule(Vec3::X, Vec3::new(1.0, 1.0, 0.0), 0.5, Vec3::X);
    let t = o.through(&to);
    let (a, b, r) = t.segment();
    assert!(a.abs_diff_eq(to.transform_point3(Vec3::X), 1e-6));
    assert!(b.abs_diff_eq(to.transform_point3(Vec3::new(1.0, 1.0, 0.0)), 1e-6));
    // The largest scale.
    assert!((r - 1.0).abs() < 1e-6, "{r}");
    assert!(t.velocity.abs_diff_eq(to.transform_vector3(Vec3::X), 1e-6));
    // A sphere stays one.
    let s = Obstacle::sphere(Vec3::ZERO, 1.0, Vec3::ZERO).through(&to);
    assert!(matches!(
        s.shape,
        simple_effects::obstacle::ObstacleShape::Sphere { .. }
    ));
}

// spec: SFX-215
#[test]
fn inside_a_particle_is_pushed_out_and_loses_its_way_in() {
    let o = Obstacle::sphere(Vec3::ZERO, 1.0, Vec3::ZERO);
    // Moving in at 2 along −x from x = 0.5: on the surface, the inward speed gone.
    let (p, v) = obstacle_move(
        &o,
        &FULL,
        Vec3::new(0.5, 0.0, 0.0),
        Vec3::new(-2.0, 1.0, 0.0),
        0.1,
    );
    assert!(p.abs_diff_eq(Vec3::X, 1e-6), "{p}");
    assert!(v.abs_diff_eq(Vec3::new(0.0, 1.0, 0.0), 1e-6), "{v}");
    // Moving out already: kept.
    let (_, v) = obstacle_move(
        &o,
        &FULL,
        Vec3::new(0.5, 0.0, 0.0),
        Vec3::new(2.0, 0.0, 0.0),
        0.1,
    );
    assert_eq!(v, Vec3::new(2.0, 0.0, 0.0));
    // Half a push: half of the way, half the inward speed.
    let half = ObstacleResponse { push: 0.5, ..FULL };
    let (p, v) = obstacle_move(
        &o,
        &half,
        Vec3::new(0.5, 0.0, 0.0),
        Vec3::new(-2.0, 0.0, 0.0),
        0.1,
    );
    assert!(p.abs_diff_eq(Vec3::new(0.75, 0.0, 0.0), 1e-6), "{p}");
    assert!(v.abs_diff_eq(Vec3::new(-1.0, 0.0, 0.0), 1e-6), "{v}");
    // Relative to a moving obstacle: one chasing the particle at 3 pushes it to 3.
    let moving = Obstacle::sphere(Vec3::ZERO, 1.0, Vec3::new(3.0, 0.0, 0.0));
    let (_, v) = obstacle_move(
        &moving,
        &FULL,
        Vec3::new(0.5, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        0.1,
    );
    assert!(v.abs_diff_eq(Vec3::new(3.0, 0.0, 0.0), 1e-6), "{v}");
    // Push clamped to 1.
    let over = ObstacleResponse { push: 3.0, ..FULL };
    let (p, _) = obstacle_move(&o, &over, Vec3::new(0.5, 0.0, 0.0), Vec3::ZERO, 0.1);
    assert!(p.abs_diff_eq(Vec3::X, 1e-6));
}

// spec: SFX-215
#[test]
fn the_wake_drags_particles_toward_the_obstacles_velocity() {
    let u = Vec3::new(2.0, 0.0, 0.0);
    let o = Obstacle::sphere(Vec3::ZERO, 1.0, u);
    let r = ObstacleResponse {
        push: 0.0,
        drag: 4.0,
        reach: 0.5,
    };
    let dt = 0.1;
    // At the surface w = 1, halfway out w = 1/2, beyond the reach nothing.
    for (x, w) in [(1.0, 1.0), (1.25, 0.5), (1.6, 0.0)] {
        let (p, v) = obstacle_move(&o, &r, Vec3::new(x, 0.0, 0.0), Vec3::ZERO, dt);
        assert_eq!(p, Vec3::new(x, 0.0, 0.0));
        let want = u * (1.0 - (-4.0f32 * w * dt).exp());
        assert!(v.abs_diff_eq(want, 1e-6), "{x}: {v} vs {want}");
    }
    // Inside: w = 1 (and no push).
    let (_, v) = obstacle_move(&o, &r, Vec3::new(0.3, 0.0, 0.0), Vec3::ZERO, dt);
    assert!(v.abs_diff_eq(u * (1.0 - (-0.4f32).exp()), 1e-6));
    // A reach of 0: only inside and on the surface.
    let r0 = ObstacleResponse { reach: 0.0, ..r };
    assert_eq!(
        obstacle_move(&o, &r0, Vec3::new(1.01, 0.0, 0.0), Vec3::ZERO, dt).1,
        Vec3::ZERO
    );
}

// spec: SFX-215
#[test]
fn a_non_finite_distance_changes_nothing() {
    let o = Obstacle::sphere(Vec3::splat(f32::NAN), 1.0, Vec3::ONE);
    let r = ObstacleResponse::default();
    assert_eq!(
        obstacle_move(&o, &r, Vec3::ZERO, Vec3::X, 0.1),
        (Vec3::ZERO, Vec3::X)
    );
    let o = Obstacle::sphere(Vec3::ZERO, f32::INFINITY, Vec3::ONE);
    assert_eq!(
        obstacle_move(&o, &r, Vec3::ZERO, Vec3::X, 0.1),
        (Vec3::ZERO, Vec3::X)
    );
}

// spec: SFX-215
#[test]
fn obstacles_act_in_their_order() {
    let a = Obstacle::sphere(Vec3::ZERO, 1.0, Vec3::ZERO);
    let b = Obstacle::sphere(Vec3::new(2.0, 0.0, 0.0), 1.5, Vec3::ZERO);
    let p = Vec3::new(0.5, 0.0, 0.0);
    let ab = obstacles_move(&[a, b], &FULL, p, Vec3::ZERO, 0.1);
    let one = obstacle_move(&a, &FULL, p, Vec3::ZERO, 0.1);
    let two = obstacle_move(&b, &FULL, one.0, one.1, 0.1);
    assert_eq!(ab, two);
}

// spec: SFX-215
#[test]
fn the_response_is_off_by_default_and_round_trips() {
    let mut def = EffectDef::new("t").emitter(EmitterDef::new("flames"));
    assert_eq!(def.emitters[0].obstacles, None);
    assert!(!io::to_ron(&def).unwrap().contains("obstacles"));
    let list = param::params(&def);
    let p = list.iter().find(|p| p.path == "flames.obstacles").unwrap();
    assert!(p.value == 0.0 && !p.title.is_empty() && p.description.contains("obstacles"));
    assert!(!list.iter().any(|p| p.path == "flames.obstacles.push"));
    // On is structural (its numbers appear) and gives the default.
    assert!(param::set(&mut def, "flames.obstacles", 1.0).unwrap());
    assert_eq!(
        def.emitters[0].obstacles,
        Some(ObstacleResponse {
            push: 1.0,
            drag: 4.0,
            reach: 0.3
        })
    );
    let list = param::params(&def);
    for path in ["push", "drag", "reach"] {
        let p = list
            .iter()
            .find(|p| p.path == format!("flames.obstacles.{path}"))
            .unwrap();
        assert!(!p.title.is_empty() && !p.description.is_empty());
    }
    param::set(&mut def, "flames.obstacles.push", 0.7).unwrap();
    param::set(&mut def, "flames.obstacles.drag", 6.0).unwrap();
    param::set(&mut def, "flames.obstacles.reach", 0.5).unwrap();
    // Refused: push above 1, a negative drag or reach; nothing changes.
    let before = def.clone();
    for (path, v) in [("push", 1.5), ("drag", -1.0), ("reach", -0.1)] {
        assert!(param::set(&mut def, &format!("flames.obstacles.{path}"), v).is_err());
        assert_eq!(def, before);
    }
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("obstacles"), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    let rust = codegen::to_rust(&def);
    assert!(
        rust.contains("obstacles: Some(ObstacleResponse { push: 0.7, drag: 6.0, reach: 0.5 })"),
        "{rust}"
    );
    assert!(param::set(&mut def, "flames.obstacles", 0.0).unwrap());
    assert!(!io::to_ron(&def).unwrap().contains("obstacles"));
}

/// Fire-like particles rising (pulled up at 3 units/s²) from a ball at the origin, 200 a second.
fn rising(space: Space) -> EmitterDef {
    let mut e = EmitterDef::new("flames")
        .shape(Shape::sphere(0.3, false))
        .rate(200.0)
        .capacity(400)
        .lifetime(1.5, 0.0)
        .speed(0.3, 0.3)
        .field(simple_effects::Field::Gravity(Vec3::new(0.0, 3.0, 0.0)));
    e.space = space;
    e
}

fn run(def: EffectDef, obstacles: &[Obstacle], at: Affine3A, steps: usize) -> EffectInstance {
    let mut i = EffectInstance::new(Arc::new(def), 5);
    i.set_obstacles(obstacles);
    for _ in 0..steps {
        i.update(1.0 / 60.0, &Inputs::default(), at);
    }
    i
}

/// Every batch's floats as bits (a seed's bits can be a NaN, which compares unequal to itself).
fn bits(i: &EffectInstance) -> Vec<Vec<u32>> {
    i.batches()
        .iter()
        .map(|b| b.data.iter().map(|x| x.to_bits()).collect())
        .collect()
}

// spec: SFX-214
#[test]
fn an_instance_holds_up_to_eight_obstacles_through_a_restart_and_a_new_definition() {
    let def = EffectDef::new("t").emitter(rising(Space::World));
    let mut i = EffectInstance::new(Arc::new(def), 1);
    assert!(i.obstacles().is_empty());
    let many: Vec<Obstacle> = (0..12)
        .map(|k| Obstacle::sphere(Vec3::splat(k as f32), 0.1, Vec3::ZERO))
        .collect();
    i.set_obstacles(&many);
    assert_eq!(i.obstacles(), &many[..MAX_OBSTACLES]);
    i.restart();
    assert_eq!(i.obstacles().len(), MAX_OBSTACLES);
    // A definition of another layout starts the instance afresh: the obstacles stay.
    let other = EffectDef::new("t")
        .emitter(rising(Space::World))
        .emitter(rising(Space::Local));
    assert!(!i.set_def(Arc::new(other)));
    assert_eq!(i.obstacles(), &many[..MAX_OBSTACLES]);
    i.set_obstacles(&[]);
    assert!(i.obstacles().is_empty());
}

// spec: SFX-215
#[test]
fn without_a_response_or_obstacles_nothing_changes_bit_for_bit() {
    let plain = EffectDef::new("t").emitter(rising(Space::World));
    let mut responding = plain.clone();
    responding.emitters[0].obstacles = Some(ObstacleResponse::default());
    let ball = [Obstacle::sphere(Vec3::new(0.0, 0.5, 0.0), 0.4, Vec3::X)];
    let base = run(plain.clone(), &[], Affine3A::IDENTITY, 60);
    // Obstacles, no response; a response, no obstacles; a response and obstacles far away.
    let far = [Obstacle::sphere(Vec3::new(100.0, 0.0, 0.0), 0.4, Vec3::X)];
    for (name, i) in [
        ("no response", run(plain, &ball, Affine3A::IDENTITY, 60)),
        (
            "no obstacles",
            run(responding.clone(), &[], Affine3A::IDENTITY, 60),
        ),
        (
            "far away",
            run(responding.clone(), &far, Affine3A::IDENTITY, 60),
        ),
    ] {
        assert_eq!(bits(&i), bits(&base), "{name}");
    }
    // Near: different.
    assert_ne!(
        bits(&run(responding, &ball, Affine3A::IDENTITY, 60)),
        bits(&base)
    );
}

// spec: SFX-214, SFX-215
#[test]
fn a_full_push_leaves_no_particle_inside_world_or_local() {
    let at = Affine3A::from_scale_rotation_translation(
        Vec3::splat(2.0),
        Quat::from_rotation_y(0.7),
        Vec3::new(4.0, 0.0, -1.0),
    );
    for space in [Space::World, Space::Local] {
        let mut def = EffectDef::new("t").emitter(rising(space));
        def.emitters[0].obstacles = Some(ObstacleResponse {
            push: 1.0,
            drag: 0.0,
            reach: 0.0,
        });
        // A ball in the world above the effect's origin (its radius 0.4 there, 0.8 in the world),
        // in the flames' way; the particles are born below it.
        let ball = Obstacle::sphere(
            at.transform_point3(Vec3::new(0.0, 1.0, 0.0)),
            0.8,
            Vec3::ZERO,
        );
        let i = run(def, &[ball], at, 90);
        let batch = &i.batches()[0];
        assert!(batch.count > 50);
        let mut near = 0;
        for k in 0..batch.count as usize {
            let v = batch.particle(k);
            let (d, _) = distance(&ball, Vec3::new(v[0], v[1], v[2]));
            assert!(d >= -1e-4, "{space:?}: particle {k} inside by {d}");
            near += usize::from(d < 0.05);
        }
        // The flames pile up on its surface.
        assert!(near > 5, "{space:?}: {near} on the surface");
    }
}

proptest! {
    // spec: SFX-215
    #[test]
    fn the_drag_never_overshoots(
        x in -3.0f32..3.0, y in -3.0f32..3.0,
        vx in -5.0f32..5.0, vy in -5.0f32..5.0,
        ux in -5.0f32..5.0, drag in 0.0f32..50.0, dt in 0.0f32..0.5,
    ) {
        let u = Vec3::new(ux, 0.0, 0.0);
        let o = Obstacle::sphere(Vec3::ZERO, 1.0, u);
        let r = ObstacleResponse { push: 0.0, drag, reach: 1.0 };
        let v0 = Vec3::new(vx, vy, 0.0);
        let (_, v) = obstacle_move(&o, &r, Vec3::new(x, y, 0.0), v0, dt);
        // Each component between where it was and the obstacle's.
        for k in 0..3 {
            let (lo, hi) = (v0[k].min(u[k]), v0[k].max(u[k]));
            prop_assert!(v[k] >= lo - 1e-5 && v[k] <= hi + 1e-5, "{} not in {}..{}", v[k], lo, hi);
        }
    }

    // spec: SFX-215
    #[test]
    fn a_full_push_ends_on_or_outside_the_surface(
        x in -2.0f32..2.0, y in -2.0f32..2.0, z in -2.0f32..2.0,
        len in 0.0f32..2.0, r in 0.05f32..1.5,
    ) {
        let o = Obstacle::capsule(Vec3::ZERO, Vec3::new(0.0, len, 0.0), r, Vec3::ZERO);
        let (p, _) = obstacle_move(&o, &FULL, Vec3::new(x, y, z), Vec3::ZERO, 0.1);
        prop_assert!(distance(&o, p).0 >= -1e-4);
    }
}

// spec: SFX-214, SFX-215
#[test]
fn non_finite_obstacles_and_responses_change_nothing() {
    let nan = f32::NAN;
    let bad = [
        Obstacle::sphere(Vec3::new(nan, 0.0, 0.0), 0.5, Vec3::ZERO),
        Obstacle::sphere(Vec3::ZERO, f32::INFINITY, Vec3::ZERO),
        Obstacle::sphere(Vec3::ZERO, -1.0, Vec3::ZERO),
        Obstacle::sphere(Vec3::ZERO, 0.5, Vec3::new(0.0, nan, 0.0)),
        Obstacle::capsule(Vec3::ZERO, Vec3::splat(f32::INFINITY), 0.5, Vec3::ZERO),
    ];
    let good = Obstacle::sphere(Vec3::new(0.0, 0.3, 0.0), 0.4, Vec3::new(1.0, 0.0, 0.0));
    let mut i = EffectInstance::new(Arc::new(EffectDef::new("t")), 1);
    let mut given = bad.to_vec();
    given.push(good);
    i.set_obstacles(&given);
    assert_eq!(i.obstacles(), &[good], "only the finite one is held");
    // A response of non-finite numbers acts as 0 for each: push 0, no drag, so the particles
    // run bit for bit as without obstacles.
    let mut e = rising(Space::World);
    e.obstacles = Some(ObstacleResponse {
        push: nan,
        drag: f32::INFINITY,
        reach: nan,
    });
    let with = run(
        EffectDef::new("t").emitter(e),
        &[good],
        Affine3A::IDENTITY,
        60,
    );
    let without = run(
        EffectDef::new("t").emitter(rising(Space::World)),
        &[],
        Affine3A::IDENTITY,
        60,
    );
    assert_eq!(bits(&with), bits(&without));
    for p in &with.pool(0).position {
        assert!(p.is_finite());
    }
}

//! Particles as physics bodies (spec docs/spec.md SFX-218, SFX-219): the option, stable ids and
//! the caller moving the particles of emitters with bodies.

use simple_effects::glam::{Affine3A, Quat, Vec3};
use simple_effects::gpu::{Unsupported, unsupported};
use simple_effects::{
    BodyParticle, Bounds, EffectDef, EffectInstance, EmitterDef, Field, Inputs, Obstacle,
    ObstacleResponse, ParticleBodies, ParticlePool, Shape, Simulation, Space, codegen, io, param,
};
use std::sync::Arc;

const DT: f32 = 1.0 / 60.0;

/// Motes drifting from a ball at the origin, pulled down at 2 units/s², 60 a second.
fn motes(space: Space) -> EmitterDef {
    let mut e = EmitterDef::new("motes")
        .shape(Shape::sphere(0.5, false))
        .rate(60.0)
        .capacity(200)
        .lifetime(2.0, 0.3)
        .speed(0.4, 0.5)
        .field(Field::Gravity(Vec3::new(0.0, -2.0, 0.0)))
        .bodies(ParticleBodies::default());
    e.space = space;
    e
}

fn instance(e: EmitterDef, bodies: bool) -> EffectInstance {
    let mut i = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), 9);
    i.set_bodies(bodies);
    i
}

/// Every batch's floats as bits (a seed's bits can be a NaN, which compares unequal to itself).
fn bits(i: &EffectInstance) -> Vec<Vec<u32>> {
    i.batches()
        .iter()
        .map(|b| b.data.iter().map(|x| x.to_bits()).collect())
        .collect()
}

// spec: SFX-218
#[test]
fn the_option_is_off_by_default_round_trips_and_keeps_the_emitter_on_the_cpu() {
    let mut def = EffectDef::new("t").emitter(EmitterDef::new("motes"));
    assert_eq!(def.emitters[0].bodies, None);
    assert!(!io::to_ron(&def).unwrap().contains("bodies"));
    let list = param::params(&def);
    let p = list.iter().find(|p| p.path == "motes.bodies").unwrap();
    assert!(p.value == 0.0 && !p.title.is_empty() && p.description.contains("physics body"));
    assert!(!list.iter().any(|p| p.path == "motes.bodies.radius"));
    // On is structural (its numbers appear) and gives the default.
    assert!(param::set(&mut def, "motes.bodies", 1.0).unwrap());
    assert_eq!(
        def.emitters[0].bodies,
        Some(ParticleBodies {
            radius: 0.03,
            restitution: 0.5,
            friction: 0.3,
            each_other: true,
        })
    );
    let list = param::params(&def);
    for path in ["radius", "restitution", "friction", "each_other"] {
        let p = list
            .iter()
            .find(|p| p.path == format!("motes.bodies.{path}"))
            .unwrap_or_else(|| panic!("{path}"));
        assert!(!p.title.is_empty() && !p.description.is_empty(), "{path}");
    }
    param::set(&mut def, "motes.bodies.radius", 0.05).unwrap();
    param::set(&mut def, "motes.bodies.restitution", 0.8).unwrap();
    param::set(&mut def, "motes.bodies.friction", 0.1).unwrap();
    // A toggle, not structural: nothing appears or goes.
    assert!(!param::set(&mut def, "motes.bodies.each_other", 0.0).unwrap());
    // Refused: no radius, bounce above 1, negative friction; nothing changes.
    let before = def.clone();
    for (path, v) in [
        ("radius", 0.0),
        ("radius", -1.0),
        ("restitution", 1.5),
        ("restitution", -0.1),
        ("friction", -0.1),
    ] {
        assert!(
            param::set(&mut def, &format!("motes.bodies.{path}"), v).is_err(),
            "{path} {v}"
        );
        assert_eq!(def, before);
    }
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("bodies"), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    let rust = codegen::to_rust(&def);
    assert!(
        rust.contains(
            "bodies: Some(ParticleBodies { radius: 0.05, restitution: 0.8, friction: 0.1, each_other: false })"
        ),
        "{rust}"
    );
    // SFX-146: a GPU emitter with bodies stays on the CPU.
    def.emitters[0].simulation = Simulation::Gpu;
    assert_eq!(unsupported(&def, 0), vec![Unsupported::Bodies]);
    assert_eq!(Unsupported::Bodies.text(), "particles as physics bodies");
    assert!(param::set(&mut def, "motes.bodies", 0.0).unwrap());
    assert!(!io::to_ron(&def).unwrap().contains("bodies"));
    assert!(unsupported(&def, 0).is_empty());
}

// spec: SFX-219
#[test]
fn ids_count_the_particles_pushed_and_ascend_through_deaths() {
    let mut pool = ParticlePool::new(8);
    let mut i = instance(motes(Space::World), false);
    for _ in 0..30 {
        i.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
        let ids = &i.pool(0).id;
        assert_eq!(ids.len(), i.pool(0).len());
        assert!(ids.windows(2).all(|w| w[0] < w[1]), "{ids:?}");
    }
    // After 3 s some particles have died: the oldest live id is no longer 0.
    assert!(i.pool(0).id[0] > 0);
    // A plain pool: 0, 1, 2 …, kept through a removal, never reused, not by a clear either.
    let p = simple_effects::Particle {
        position: Vec3::ZERO,
        velocity: Vec3::ZERO,
        age: 0.0,
        lifetime: 1.0,
        rotation: 0.0,
        spin: 0.0,
        seed: 0,
        axis: Vec3::X,
    };
    for k in 0..4 {
        assert!(pool.push(simple_effects::Particle {
            age: if k == 1 { 2.0 } else { 0.0 },
            ..p
        }));
    }
    pool.remove_dead();
    assert_eq!(pool.id, [0, 2, 3]);
    assert_eq!((pool.index_of(2), pool.index_of(1)), (Some(1), None));
    pool.clear();
    pool.push(p);
    assert_eq!(pool.id, [4]);
}

// spec: SFX-219
#[test]
fn off_or_without_bodies_an_update_is_as_before_bit_for_bit() {
    let mut plain = motes(Space::World);
    plain.bodies = None;
    let run = |e: EmitterDef, on: bool| {
        let mut i = instance(e, on);
        for _ in 0..90 {
            i.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        }
        i
    };
    let reference = bits(&run(plain.clone(), false));
    // The option with bodies off; bodies on for an emitter without the option.
    assert_eq!(bits(&run(motes(Space::World), false)), reference);
    assert_eq!(bits(&run(plain, true)), reference);
    // Off, `bodies` and `move_bodies` see nothing.
    let mut i = run(motes(Space::World), false);
    assert!(i.bodies(0).is_empty());
    let id = i.pool(0).id[0];
    let moved = BodyParticle {
        id,
        position: Vec3::splat(9.0),
        velocity: Vec3::ZERO,
    };
    assert_eq!(i.move_bodies(0, &[moved]), 0);
    assert_ne!(i.pool(0).position[0], Vec3::splat(9.0));
}

// spec: SFX-219
#[test]
fn the_caller_moves_body_particles_the_fields_change_their_velocity() {
    let mut i = instance(motes(Space::World), true);
    i.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    let before = i.bodies(0);
    assert_eq!(before.len(), i.pool(0).len());
    assert!(!before.is_empty());
    i.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    let after = i.bodies(0);
    for b in &before {
        let a = after.iter().find(|a| a.id == b.id).unwrap();
        // The place stays (the caller moves it); gravity changed its velocity by g·dt.
        assert_eq!(a.position, b.position);
        let dv = a.velocity - b.velocity;
        assert!(
            (dv - Vec3::new(0.0, -2.0, 0.0) * DT).length() < 1e-5,
            "{dv}"
        );
    }
    // The caller sets places and velocities by id; unknown ids are left out.
    let first = after[0];
    let moved = [
        BodyParticle {
            id: first.id,
            position: Vec3::new(1.0, 2.0, 3.0),
            velocity: Vec3::new(0.0, 5.0, 0.0),
        },
        BodyParticle {
            id: u64::MAX,
            position: Vec3::ZERO,
            velocity: Vec3::ZERO,
        },
    ];
    assert_eq!(i.move_bodies(0, &moved), 1);
    let now = i.bodies(0);
    assert_eq!(now[0].position, Vec3::new(1.0, 2.0, 3.0));
    assert_eq!(now[0].velocity, Vec3::new(0.0, 5.0, 0.0));
    // The drawn particle is where the caller put it.
    let row = &i.batches()[0].rows()[0];
    assert_eq!(row.seed, i.pool(0).seed[0]);
}

// spec: SFX-219
#[test]
fn planes_and_obstacles_leave_body_particles_kill_regions_still_kill() {
    let e = motes(Space::World)
        .field(Field::plane(Vec3::new(0.0, -0.1, 0.0), Vec3::Y, 0.5))
        .obstacles(ObstacleResponse::default());
    let mut i = instance(e.clone(), true);
    i.set_obstacles(&[Obstacle::sphere(Vec3::ZERO, 2.0, Vec3::new(9.0, 0.0, 0.0))]);
    for _ in 0..20 {
        i.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    }
    // Inside the big obstacle and below nothing: no push out, no drag toward 9 units/s, no
    // bounce: velocities are the emission's plus gravity only.
    for b in i.bodies(0) {
        assert!(b.velocity.x.abs() < 1.0, "{b:?}");
        assert!(b.position.length() < 2.0, "{b:?}");
    }
    // Put below the plane (the physics world's floor may be lower) and falling: it stays there,
    // no bounce back up.
    let low = i.bodies(0)[0].id;
    let below = Vec3::new(0.0, -1.0, 0.0);
    i.move_bodies(
        0,
        &[BodyParticle {
            id: low,
            position: below,
            velocity: Vec3::new(0.0, -1.0, 0.0),
        }],
    );
    i.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    let b = i.bodies(0).into_iter().find(|b| b.id == low).unwrap();
    assert_eq!(b.position, below);
    assert!(b.velocity.y < -1.0, "{b:?}");
    // A kill region around the place a particle is moved to kills it.
    let mut killing = e.field(Field::Kill {
        bounds: Bounds::Sphere {
            center: Vec3::new(5.0, 0.0, 0.0),
            radius: 1.0,
        },
        inside: true,
    });
    killing.bodies = Some(ParticleBodies::default());
    let mut i = instance(killing, true);
    i.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    i.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    let victim = i.bodies(0)[0].id;
    i.move_bodies(
        0,
        &[BodyParticle {
            id: victim,
            position: Vec3::new(5.0, 0.0, 0.0),
            velocity: Vec3::ZERO,
        }],
    );
    i.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    assert!(i.bodies(0).iter().all(|b| b.id != victim), "killed");
}

// spec: SFX-219
#[test]
fn a_local_emitter_s_bodies_are_in_the_world() {
    let at = Affine3A::from_scale_rotation_translation(
        Vec3::splat(2.0),
        Quat::from_rotation_y(1.0),
        Vec3::new(3.0, 1.0, -2.0),
    );
    let mut i = instance(motes(Space::Local), true);
    for _ in 0..10 {
        i.update(DT, &Inputs::default(), at);
    }
    let pool = i.pool(0);
    let bodies = i.bodies(0);
    for (k, b) in bodies.iter().enumerate() {
        assert_eq!(b.id, pool.id[k]);
        assert!((b.position - at.transform_point3(pool.position[k])).length() < 1e-5);
        assert!((b.velocity - at.transform_vector3(pool.velocity[k])).length() < 1e-5);
    }
    // Moved back in the world: into the emitter's space.
    let world = Vec3::new(4.0, 2.0, -1.0);
    i.move_bodies(
        0,
        &[BodyParticle {
            id: bodies[0].id,
            position: world,
            velocity: Vec3::X,
        }],
    );
    assert!((i.bodies(0)[0].position - world).length() < 1e-5);
    let local = at.inverse().transform_point3(world);
    assert!((i.pool(0).position[0] - local).length() < 1e-5);
    // The effect moves and turns: the particle stays where the caller put it in the world, its
    // velocity the world's (plus a frame of the emitter's gravity, |g|·scale·dt ≈ 0.07).
    let id = bodies[0].id;
    let moved = Affine3A::from_scale_rotation_translation(
        Vec3::splat(2.0),
        Quat::from_rotation_y(1.6),
        Vec3::new(5.0, 1.0, 0.0),
    );
    i.update(DT, &Inputs::default(), moved);
    let b = i.bodies(0).into_iter().find(|b| b.id == id).unwrap();
    assert!((b.position - world).length() < 1e-4, "{b:?}");
    assert!((b.velocity - Vec3::X).length() < 0.1, "{b:?}");
}

// spec: SFX-219
#[test]
fn a_restart_or_a_fresh_definition_starts_a_new_epoch_and_keeps_bodies_on() {
    let mut i = instance(motes(Space::World), true);
    assert_eq!(i.epoch(), 0);
    i.update(0.2, &Inputs::default(), Affine3A::IDENTITY);
    i.restart();
    assert_eq!(i.epoch(), 1);
    assert!(i.bodies_on());
    // Same layout: the same pools, the same epoch.
    let mut same = motes(Space::World);
    same.bodies = Some(ParticleBodies {
        radius: 0.1,
        ..ParticleBodies::default()
    });
    assert!(i.set_def(Arc::new(EffectDef::new("t").emitter(same))));
    assert_eq!(i.epoch(), 1);
    // Another layout: afresh, the next epoch, still on.
    let two = EffectDef::new("t")
        .emitter(motes(Space::World))
        .emitter(motes(Space::Local));
    assert!(!i.set_def(Arc::new(two)));
    assert_eq!(i.epoch(), 2);
    assert!(i.bodies_on());
    i.set_bodies(false);
    assert!(!i.bodies_on());
}

// spec: SFX-219
#[test]
fn a_dust_field_still_kills_and_a_closed_flow_still_changes_the_velocity() {
    // A dust field around the origin: a particle the caller moves out of it dies.
    // (A long life: the field gives each particle the age 10·its height through the sphere.)
    let dusty = motes(Space::World).lifetime(100.0, 0.0).field(Field::Dust {
        center: Vec3::ZERO,
        radius: 5.0,
    });
    let mut i = instance(dusty, true);
    for _ in 0..6 {
        i.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    }
    assert!(i.bodies(0).len() >= 2);
    let out = i.bodies(0)[0].id;
    let kept = i.bodies(0)[1].id;
    i.move_bodies(
        0,
        &[BodyParticle {
            id: out,
            position: Vec3::new(20.0, 0.0, 0.0),
            velocity: Vec3::ZERO,
        }],
    );
    i.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    let ids: Vec<u64> = i.bodies(0).iter().map(|b| b.id).collect();
    assert!(!ids.contains(&out), "out of the dust field: dead");
    assert!(ids.contains(&kept));
    // A closed emitter (its exact flow of gravity): the velocity changes, the place stays.
    let mut closed = motes(Space::World);
    closed.motion = simple_effects::emitter::Motion::Closed;
    assert!(simple_effects::closed::is_closed(&closed));
    let mut i = instance(closed, true);
    i.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    let before = i.bodies(0);
    i.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    for b in &before {
        let a = i.bodies(0).into_iter().find(|a| a.id == b.id).unwrap();
        assert_eq!(a.position, b.position);
        let dv = a.velocity - b.velocity;
        assert!(
            (dv - Vec3::new(0.0, -2.0, 0.0) * DT).length() < 1e-5,
            "{dv}"
        );
    }
}

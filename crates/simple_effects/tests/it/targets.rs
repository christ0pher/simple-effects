//! Target points (spec docs/spec.md SFX-235, SFX-236): an instance's points in the world and
//! the vectors of an emitter that follow them, against the definition with those vectors
//! written out; the follows' parameters, validation, files and code.

use proptest::prelude::*;
use simple_effects::glam::{Affine3A, Quat, Vec3};
use simple_effects::target::{self, Follow, FollowPoint};
use simple_effects::{
    BeamJitter, Burst, EffectDef, EffectInstance, EmitterDef, EmitterEvents, Facing, Field, Inputs,
    LightDef, LightShape, LightSpread, MAX_TARGETS, ParamKind, ParticleEventKind, Prop, Shape,
    Simulation, Space, Strip, Targets, codegen, io, param,
};
use std::sync::Arc;

const STEP: f32 = 1.0 / 60.0;

/// Somewhere that is not the origin, turned and scaled.
fn place() -> Affine3A {
    Affine3A::from_scale_rotation_translation(
        Vec3::new(1.5, 0.75, 2.0),
        Quat::from_rotation_y(0.7) * Quat::from_rotation_x(-0.3),
        Vec3::new(2.0, 1.0, -3.0),
    )
}

fn only(k: usize, p: Vec3) -> Targets {
    let mut t = [None; MAX_TARGETS];
    t[k] = Some(p);
    t
}

/// A ribbon beam from 0.5 up its origin to 8 units down −Z in 16 segments.
fn arc() -> EmitterDef {
    let mut e = EmitterDef::new("arc")
        .offset(Vec3::new(0.0, 0.5, 0.0))
        .capacity(64)
        .strip(Strip::Beam {
            to: Vec3::new(0.0, 0.0, -8.0),
            segments: 16,
        });
    e.appearance.facing = Facing::Ribbon { max_link: 0.0 };
    e
}

/// Motes born at a point, drifting, pulled by a radial field and turned by a vortex.
fn motes() -> EmitterDef {
    EmitterDef::new("motes")
        .shape(Shape::sphere(0.3, false))
        .rate(120.0)
        .capacity(400)
        .lifetime(1.5, 0.2)
        .speed(0.5, 0.3)
        .field(Field::Gravity(Vec3::new(0.0, -0.5, 0.0)))
        .field(Field::radial(Vec3::new(0.0, 2.0, 0.0), -6.0, 9.0))
        .field(Field::vortex(Vec3::new(1.0, 0.0, 0.0), Vec3::Y, 3.0, 6.0))
        .burst(Burst {
            time: 0.1,
            count: 10,
            ..Burst::default()
        })
}

fn effect(e: EmitterDef) -> EffectDef {
    EffectDef::new("t").emitter(e)
}

/// Each batch's count and floats, each pool's particles, the events and the age, as bits.
fn bits(fx: &EffectInstance) -> Vec<Vec<u32>> {
    let f = |x: f32| x.to_bits();
    let v = |p: Vec3| [f(p.x), f(p.y), f(p.z)];
    let mut out = Vec::new();
    for (e, b) in fx.batches().iter().enumerate() {
        let mut row = vec![b.count];
        row.extend(b.data.iter().map(|x| x.to_bits()));
        let pool = fx.pool(e);
        for i in 0..pool.len() {
            row.extend([f(pool.age[i]), f(pool.lifetime[i]), pool.seed[i]]);
            row.extend(v(pool.position[i]));
            row.extend(v(pool.velocity[i]));
        }
        out.push(row);
    }
    out.push(
        fx.events()
            .iter()
            .flat_map(|ev| {
                let mut x = vec![ev.emitter as u32, ev.seed];
                x.extend(v(ev.position));
                x
            })
            .collect(),
    );
    out.push(
        fx.lights()
            .iter()
            .flat_map(|l| {
                let mut x = vec![f(l.intensity)];
                x.extend(v(l.position));
                x
            })
            .collect(),
    );
    out.push(vec![f(fx.age())]);
    out
}

/// The joints of emitter 0's batch, in order.
fn joints(fx: &EffectInstance) -> Vec<Vec3> {
    let b = &fx.batches()[0];
    (0..b.count as usize)
        .map(|i| {
            let p = b.particle(i);
            Vec3::new(p[0], p[1], p[2])
        })
        .collect()
}

/// `fx` and `twin` played the same `steps` standing at `at` stay the same, bit for bit.
fn same_run(fx: &mut EffectInstance, twin: &mut EffectInstance, at: Affine3A, steps: u32) {
    for k in 0..steps {
        fx.update(STEP, &Inputs::default(), at);
        twin.update(STEP, &Inputs::default(), at);
        assert_eq!(bits(fx), bits(twin), "update {k}");
    }
}

// spec: SFX-235
#[test]
fn an_instance_keeps_its_finite_targets_until_they_are_set_again() {
    assert_eq!(MAX_TARGETS, 4);
    let def = Arc::new(effect(motes()));
    let mut fx = EffectInstance::new(def.clone(), 1);
    assert_eq!(fx.targets(), &[None; MAX_TARGETS], "none given at first");
    let p = Vec3::new(1.0, 2.0, 3.0);
    fx.set_targets([
        Some(p),
        Some(Vec3::new(0.0, f32::NAN, 0.0)),
        None,
        Some(Vec3::splat(f32::INFINITY)),
    ]);
    // One that is not finite is not given.
    assert_eq!(fx.targets(), &[Some(p), None, None, None]);
    // They stay through updates, a restart and a new definition, kept or afresh.
    fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    fx.restart();
    assert_eq!(fx.targets()[0], Some(p));
    let mut edited = effect(motes());
    edited.emitters[0].lifetime = Prop::Const(0.5);
    assert!(fx.set_def(Arc::new(edited)));
    assert_eq!(fx.targets()[0], Some(p));
    let mut bigger = effect(motes());
    bigger.emitters[0].capacity = 999;
    assert!(!fx.set_def(Arc::new(bigger)));
    assert_eq!(fx.targets()[0], Some(p));
    // Set again: the new ones.
    fx.set_targets([None; MAX_TARGETS]);
    assert_eq!(fx.targets(), &[None; MAX_TARGETS]);
}

// spec: SFX-235
#[test]
fn a_beam_ends_at_its_target_wherever_the_instance_stands() {
    let def = Arc::new(effect(arc().follow(FollowPoint::BeamEnd, 0)));
    let point = Vec3::new(4.0, -1.5, 2.25);
    // At the identity the target is its own local point: the far end is the target exactly.
    let mut fx = EffectInstance::new(def.clone(), 1);
    fx.set_targets(only(0, point));
    fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    let j = joints(&fx);
    assert_eq!(j.len(), 17);
    // SFX-184: joint 0 is the far end, the last the origin.
    assert_eq!(j[0], point);
    assert_eq!(j[16], Vec3::new(0.0, 0.5, 0.0));
    assert_eq!(j[8], point.lerp(Vec3::new(0.0, 0.5, 0.0), 0.5));
    // Turned, scaled and moved: still the target in the world (to rounding), the origin where
    // the transform puts it.
    let at = place();
    let mut fx = EffectInstance::new(def.clone(), 1);
    fx.set_targets(only(0, point));
    fx.update(STEP, &Inputs::default(), at);
    let j = joints(&fx);
    assert!(j[0].distance(point) < 1e-5, "{:?}", j[0]);
    assert_eq!(j[16], at.transform_point3(Vec3::new(0.0, 0.5, 0.0)));
    // It is the instance of the definition with the end written out in the instance's space.
    let local = at.inverse().transform_point3(point);
    let mut written = arc();
    written.strip = Strip::Beam {
        to: local,
        segments: 16,
    };
    let mut twin = EffectInstance::new(Arc::new(effect(written)), 1);
    let mut fx = EffectInstance::new(def.clone(), 1);
    fx.set_targets(only(0, point));
    same_run(&mut fx, &mut twin, at, 5);
}

// spec: SFX-235
#[test]
fn without_its_target_the_authored_vector_applies() {
    let followed = Arc::new(effect(
        arc()
            .follow(FollowPoint::BeamEnd, 0)
            .follow(FollowPoint::Offset, 2),
    ));
    let plain = Arc::new(effect(arc()));
    // No target given at all.
    let mut fx = EffectInstance::new(followed.clone(), 1);
    let mut twin = EffectInstance::new(plain.clone(), 1);
    same_run(&mut fx, &mut twin, place(), 5);
    // Other targets given, not the ones it follows.
    let mut fx = EffectInstance::new(followed.clone(), 1);
    fx.set_targets([None, Some(Vec3::ONE), None, Some(Vec3::X)]);
    let mut twin = EffectInstance::new(plain.clone(), 1);
    same_run(&mut fx, &mut twin, place(), 5);
    // A target taken away again: the authored end from the next update.
    let mut fx = EffectInstance::new(followed.clone(), 1);
    fx.set_targets(only(0, Vec3::new(3.0, 3.0, 3.0)));
    fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(joints(&fx)[0], Vec3::new(3.0, 3.0, 3.0));
    fx.set_targets([None; MAX_TARGETS]);
    fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(joints(&fx)[0], Vec3::new(0.0, 0.0, -8.0));
    // A definition without follows does not read the targets.
    let mut fx = EffectInstance::new(plain.clone(), 1);
    fx.set_targets([Some(Vec3::ONE); MAX_TARGETS]);
    let mut twin = EffectInstance::new(plain.clone(), 1);
    same_run(&mut fx, &mut twin, place(), 5);
}

// spec: SFX-235
#[test]
fn a_follow_without_its_vector_or_of_a_target_that_is_not_one_changes_nothing() {
    let mut odd = motes();
    odd.follow = vec![
        // No beam.
        Follow {
            point: FollowPoint::BeamEnd,
            target: 0,
        },
        // Field 0 is gravity (no centre); there is no field 7.
        Follow {
            point: FollowPoint::FieldCenter(0),
            target: 0,
        },
        Follow {
            point: FollowPoint::FieldCenter(7),
            target: 0,
        },
        // No target 4 or 9.
        Follow {
            point: FollowPoint::Offset,
            target: 4,
        },
        Follow {
            point: FollowPoint::FieldCenter(1),
            target: 9,
        },
    ];
    let mut fx = EffectInstance::new(Arc::new(effect(odd)), 3);
    fx.set_targets([Some(Vec3::new(5.0, 5.0, 5.0)); MAX_TARGETS]);
    let mut twin = EffectInstance::new(Arc::new(effect(motes())), 3);
    same_run(&mut fx, &mut twin, place(), 60);
    assert!(fx.live() > 50);
}

// spec: SFX-235
#[test]
fn an_offset_that_follows_emits_at_the_target() {
    let point = Vec3::new(-2.0, 3.0, 1.5);
    let mut e = EmitterDef::new("spot")
        .shape(Shape::Point)
        .rate(60.0)
        .lifetime(2.0, 0.0)
        .speed(0.0, 0.0)
        .burst(Burst {
            time: 0.0,
            count: 3,
            ..Burst::default()
        })
        .follow(FollowPoint::Offset, 1);
    e.events = EmitterEvents {
        birth: false,
        death: false,
        burst: true,
    };
    let def = Arc::new(effect(e.clone()));
    // Standing at the identity: every particle is born at the target itself, and the burst
    // is reported there.
    let mut fx = EffectInstance::new(def.clone(), 1);
    fx.set_targets(only(1, point));
    fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    assert!(fx.pool(0).len() >= 3);
    for p in &fx.pool(0).position {
        assert_eq!(*p, point);
    }
    let burst = fx.events()[0];
    assert!(matches!(
        burst.kind,
        ParticleEventKind::Burst { count: 3, .. }
    ));
    assert_eq!(burst.position, point);
    // Standing somewhere else: at the target to within rounding; and exactly the instance of
    // the definition with that offset written out, a prewarm included.
    let at = place();
    let mut warm = effect(e.clone());
    warm.prewarm = 0.5;
    let mut written = warm.clone();
    written.emitters[0].follow.clear();
    written.emitters[0].offset = at.inverse().transform_point3(point);
    let mut fx = EffectInstance::new(Arc::new(warm), 1);
    fx.set_targets(only(1, point));
    let mut twin = EffectInstance::new(Arc::new(written), 1);
    same_run(&mut fx, &mut twin, at, 30);
    assert!(fx.pool(0).len() > 40, "the prewarm's too");
    for p in &fx.pool(0).position {
        assert!(p.distance(point) < 1e-5, "{p:?}");
    }
    // In the instance's own space the pool holds local places; they are packed at the target.
    let mut local = e.clone();
    local.space = Space::Local;
    let mut fx = EffectInstance::new(Arc::new(effect(local)), 1);
    fx.set_targets(only(1, point));
    fx.update(STEP, &Inputs::default(), at);
    for i in 0..fx.batches()[0].count as usize {
        let p = fx.batches()[0].particle(i);
        assert!(Vec3::new(p[0], p[1], p[2]).distance(point) < 1e-5);
    }
}

// spec: SFX-235
#[test]
fn a_trail_whose_offset_follows_runs_through_the_target_s_path() {
    let mut e = EmitterDef::new("trail")
        .rate(0.0)
        .capacity(64)
        .strip(Strip::Trail {
            length: 10.0,
            spacing: 0.0,
        })
        .follow(FollowPoint::Offset, 0);
    e.appearance.facing = Facing::Ribbon { max_link: 0.0 };
    let mut fx = EffectInstance::new(Arc::new(effect(e)), 1);
    let path: Vec<Vec3> = (0..10)
        .map(|k| Vec3::new(k as f32 * 0.5, (k as f32 * 0.7).sin(), 1.0))
        .collect();
    for p in &path {
        fx.set_targets(only(0, *p));
        fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    }
    // The instance never moved; its trail is the target's path, oldest first.
    assert_eq!(joints(&fx), path);
}

// spec: SFX-235
#[test]
fn a_field_s_centre_that_follows_pulls_to_the_target() {
    let point = Vec3::new(6.0, 1.0, -4.0);
    let at = place();
    let local = at.inverse().transform_point3(point);
    for space in [Space::World, Space::Local] {
        // The radial field (1) and the vortex (2) both around target 3.
        let mut e = motes()
            .follow(FollowPoint::FieldCenter(1), 3)
            .follow(FollowPoint::FieldCenter(2), 3);
        e.space = space;
        let mut written = e.clone();
        written.follow.clear();
        for f in written.fields.iter_mut() {
            if let Field::Radial { center, .. } | Field::Vortex { center, .. } = f {
                *center = local;
            }
        }
        let mut fx = EffectInstance::new(Arc::new(effect(e)), 5);
        fx.set_targets(only(3, point));
        let mut twin = EffectInstance::new(Arc::new(effect(written)), 5);
        same_run(&mut fx, &mut twin, at, 90);
        assert!(fx.live() > 100, "{space:?}");
    }
    // And it does pull there: with only the pull (an approach onto the centre), particles
    // born around the origin end up near the target, far from where they started.
    let mut e = EmitterDef::new("drawn")
        .shape(Shape::sphere(0.2, false))
        .rate(60.0)
        .capacity(200)
        .lifetime(3.0, 0.0)
        .speed(0.0, 0.0)
        .field(Field::Radial {
            center: Vec3::ZERO,
            strength: Prop::Const(-4.0),
            radius: 100.0,
            falloff: simple_effects::Curve::constant(1.0),
            approach: 20.0,
            bounds: simple_effects::Bounds::Everywhere,
        })
        .follow(FollowPoint::FieldCenter(0), 0);
    e.space = Space::World;
    let mut fx = EffectInstance::new(Arc::new(effect(e)), 5);
    fx.set_targets(only(0, point));
    for _ in 0..120 {
        fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    }
    let pool = fx.pool(0);
    let oldest = pool.position[0];
    assert!(pool.age[0] > 1.5);
    assert!(oldest.distance(point) < 0.05, "{oldest:?}");
    assert!(point.length() > 7.0);
}

// spec: SFX-235
#[test]
fn a_dust_field_s_centre_follows_too() {
    let point = Vec3::new(1.0, 0.5, -2.0);
    let e = EmitterDef::new("dust")
        .shape(Shape::sphere(4.0, false))
        .rate(200.0)
        .capacity(300)
        // (The dust field gives ages up to 10 s.)
        .lifetime(20.0, 0.0)
        .speed(0.1, 0.0)
        .field(Field::Dust {
            center: Vec3::new(9.0, 9.0, 9.0),
            radius: 3.0,
        })
        .follow(FollowPoint::FieldCenter(0), 0);
    let mut written = e.clone();
    written.follow.clear();
    written.fields[0] = Field::Dust {
        center: point,
        radius: 3.0,
    };
    let mut fx = EffectInstance::new(Arc::new(effect(e)), 2);
    fx.set_targets(only(0, point));
    let mut twin = EffectInstance::new(Arc::new(effect(written)), 2);
    same_run(&mut fx, &mut twin, Affine3A::IDENTITY, 30);
    // Those the field has acted on (a newborn of this update has not been stepped: its age
    // is under a step) and left alive are inside the sphere around the target, not the
    // authored one far away.
    let pool = fx.pool(0);
    let stepped: Vec<Vec3> = (0..pool.len())
        .filter(|&i| pool.age[i] >= STEP)
        .map(|i| pool.position[i])
        .collect();
    assert!(stepped.len() > 10, "{}", stepped.len());
    for p in stepped {
        assert!(p.distance(point) <= 3.01, "{p:?}");
    }
}

// spec: SFX-235
#[test]
fn a_moving_target_and_a_moving_instance_are_both_followed_every_update() {
    let def = Arc::new(effect(arc().follow(FollowPoint::BeamEnd, 0)));
    // The target moves, the instance stands: the end is the target of that update.
    let mut fx = EffectInstance::new(def.clone(), 1);
    for k in 0..30 {
        let p = Vec3::new(
            3.0 * (k as f32 * 0.2).cos(),
            1.0,
            3.0 * (k as f32 * 0.2).sin(),
        );
        fx.set_targets(only(0, p));
        fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
        assert_eq!(joints(&fx)[0], p, "update {k}");
    }
    // The instance moves and turns, the target stands: the end stays on it.
    let point = Vec3::new(5.0, 2.0, -1.0);
    let mut fx = EffectInstance::new(def.clone(), 1);
    fx.set_targets(only(0, point));
    for k in 0..30 {
        let at = Affine3A::from_scale_rotation_translation(
            Vec3::splat(1.0 + 0.02 * k as f32),
            Quat::from_rotation_z(0.1 * k as f32),
            Vec3::new(k as f32 * 0.3, 0.0, 1.0),
        );
        fx.update(STEP, &Inputs::default(), at);
        let j = joints(&fx);
        assert!(j[0].distance(point) < 1e-4, "update {k}: {:?}", j[0]);
        assert_eq!(j[16], at.transform_point3(Vec3::new(0.0, 0.5, 0.0)));
    }
}

// spec: SFX-235
#[test]
fn a_jittered_and_a_local_beam_reach_the_target_as_the_written_one() {
    let point = Vec3::new(2.0, 4.0, -6.0);
    let at = place();
    let local = at.inverse().transform_point3(point);
    for (space, jitter) in [
        (Space::World, true),
        (Space::Local, false),
        (Space::Local, true),
    ] {
        let mut e = arc().follow(FollowPoint::BeamEnd, 0);
        e.space = space;
        if jitter {
            e.beam_jitter = Some(BeamJitter {
                amplitude: 0.3,
                flicker: 12.0,
                taper: 0.2,
                ..BeamJitter::default()
            });
        }
        let mut written = e.clone();
        written.follow.clear();
        written.strip = Strip::Beam {
            to: local,
            segments: 16,
        };
        let mut fx = EffectInstance::new(Arc::new(effect(e)), 9);
        fx.set_targets(only(0, point));
        let mut twin = EffectInstance::new(Arc::new(effect(written)), 9);
        same_run(&mut fx, &mut twin, at, 20);
        // Its two ends are where they belong (a taper holds a jittered beam's ends).
        let j = joints(&fx);
        let (a, b) = (j[0], j[16]);
        let origin = at.transform_point3(Vec3::new(0.0, 0.5, 0.0));
        let ends_ok = (a.distance(point) < 1e-4 && b.distance(origin) < 1e-4)
            || (b.distance(point) < 1e-4 && a.distance(origin) < 1e-4);
        assert!(ends_ok, "{space:?} jitter {jitter}: {a:?} {b:?}");
    }
}

// spec: SFX-235
#[test]
fn a_follow_applies_after_the_animations_and_the_later_of_two_wins() {
    let a = Vec3::new(1.0, 1.0, 1.0);
    let b = Vec3::new(-2.0, 0.0, 5.0);
    // An animation drives the end's x; the follow sets the whole vector after it.
    let e = arc()
        .animate("strip.to.x", 7.0)
        .follow(FollowPoint::BeamEnd, 0);
    let mut fx = EffectInstance::new(Arc::new(effect(e.clone())), 1);
    fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(
        joints(&fx)[0],
        Vec3::new(7.0, 0.0, -8.0),
        "animated, no target"
    );
    fx.set_targets(only(0, a));
    fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(joints(&fx)[0], a);
    // Two follows of one vector (which `validate` reports): in list order, the later wins when
    // its target is given.
    let mut two = arc();
    two.follow = vec![
        Follow {
            point: FollowPoint::BeamEnd,
            target: 0,
        },
        Follow {
            point: FollowPoint::BeamEnd,
            target: 1,
        },
    ];
    let mut fx = EffectInstance::new(Arc::new(effect(two)), 1);
    fx.set_targets([Some(a), Some(b), None, None]);
    fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(joints(&fx)[0], b);
    fx.set_targets([Some(a), None, None, None]);
    fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(joints(&fx)[0], a);
    // `apply` itself, on a copy: the definition never changes.
    let mut copy = e.clone();
    target::apply(&mut copy, &only(0, a));
    assert_eq!(
        copy.strip,
        Strip::Beam {
            to: a,
            segments: 16
        }
    );
    assert_eq!(e.strip, arc().strip);
    assert!(target::follows(&e, &only(0, a)));
    assert!(!target::follows(&e, &only(1, a)));
    assert!(!target::follows(&arc(), &only(0, a)));
}

// spec: SFX-235
#[test]
fn a_transform_without_an_inverse_takes_the_translation_back() {
    let def = Arc::new(effect(arc().follow(FollowPoint::BeamEnd, 0)));
    let flat = Affine3A::from_scale_rotation_translation(
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::new(1.0, 2.0, 3.0),
    );
    let point = Vec3::new(4.0, 4.0, 4.0);
    let mut fx = EffectInstance::new(def.clone(), 1);
    fx.set_targets(only(0, point));
    fx.update(STEP, &Inputs::default(), flat);
    // Every joint is finite (all at the translation: the scale is zero).
    for j in joints(&fx) {
        assert_eq!(j, Vec3::new(1.0, 2.0, 3.0));
    }
    // The local point is the target minus the translation.
    let local = target::to_local(
        &only(0, point),
        &Affine3A::from_translation(-Vec3::new(1.0, 2.0, 3.0)),
    );
    assert_eq!(local[0], Some(Vec3::new(3.0, 2.0, 1.0)));
    assert_eq!(local[1], None);
}

// spec: SFX-235
#[test]
fn the_gpu_step_reads_the_followed_centre_and_spawns_at_the_followed_offset() {
    let point = Vec3::new(6.0, 1.0, -4.0);
    let origin = Vec3::new(-3.0, 0.5, 2.0);
    let at = place();
    let e = EmitterDef::new("motes")
        .shape(Shape::Point)
        .rate(120.0)
        .capacity(400)
        .lifetime(1.5, 0.0)
        .speed(0.0, 0.0)
        .field(Field::radial(Vec3::new(0.0, 2.0, 0.0), -6.0, 9.0))
        .simulation(Simulation::Gpu)
        .follow(FollowPoint::FieldCenter(0), 0)
        .follow(FollowPoint::Offset, 1);
    let def = Arc::new(effect(e));
    assert!(
        simple_effects::gpu::effective(&def, 0),
        "still a GPU emitter"
    );
    let mut fx = EffectInstance::new(def.clone(), 1);
    fx.set_gpu(true);
    fx.set_targets([Some(point), Some(origin), None, None]);
    for _ in 0..3 {
        fx.update(STEP, &Inputs::default(), at);
        let frame = fx.gpu_frame(0).unwrap();
        // SFX-150: the radial field's centre in the world, with its radius.
        let a = frame.step.fields[0].a;
        assert!(a.truncate().distance(point) < 1e-5, "{a:?}");
        assert_eq!(a.w, 9.0);
        assert!(!frame.spawns.is_empty());
        for s in frame.spawns {
            assert!(s.particle.position.distance(origin) < 1e-5);
        }
    }
    // Without the targets: the authored centre and offset, through the transform.
    let mut plain = EffectInstance::new(def.clone(), 1);
    plain.set_gpu(true);
    plain.update(STEP, &Inputs::default(), at);
    let frame = plain.gpu_frame(0).unwrap();
    assert_eq!(
        frame.step.fields[0].a.truncate(),
        at.transform_point3(Vec3::new(0.0, 2.0, 0.0))
    );
    // A target that moves is in the next step.
    let moved = point + Vec3::new(1.0, 0.0, 0.0);
    fx.set_targets([Some(moved), Some(origin), None, None]);
    fx.update(STEP, &Inputs::default(), at);
    let a = fx.gpu_frame(0).unwrap().step.fields[0].a;
    assert!(a.truncate().distance(moved) < 1e-5);
}

// spec: SFX-235
#[test]
fn the_light_layers_read_the_definition() {
    let e = EmitterDef::new("jet")
        .offset(Vec3::new(0.0, 1.0, 0.0))
        .shape(Shape::cone(0.5, 0.1))
        .rate(0.0)
        .follow(FollowPoint::Offset, 0);
    let def = effect(e).light(LightDef {
        spread: LightSpread::Emitter {
            emitter: 0,
            shape: LightShape::Sphere,
            softness: Prop::Const(0.0),
            falloff: Prop::Const(0.0),
            reach: false,
        },
        ..LightDef::default()
    });
    let def = Arc::new(def);
    let mut fx = EffectInstance::new(def.clone(), 1);
    fx.set_targets(only(0, Vec3::new(9.0, 9.0, 9.0)));
    let mut alone = EffectInstance::new(def.clone(), 1);
    fx.update(STEP, &Inputs::default(), place());
    alone.update(STEP, &Inputs::default(), place());
    assert_eq!(fx.lights().len(), 1);
    assert_eq!(fx.lights(), alone.lights());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    // spec: SFX-235, SFX-012
    #[test]
    fn the_same_targets_and_updates_give_the_same_particles(
        x in -10.0f32..10.0,
        y in -10.0f32..10.0,
        z in -10.0f32..10.0,
        seed in 0u64..1000,
        steps in 1u32..60,
    ) {
        let e = motes()
            .follow(FollowPoint::FieldCenter(1), 0)
            .follow(FollowPoint::Offset, 1);
        let def = Arc::new(effect(e).emitter(arc().follow(FollowPoint::BeamEnd, 0)));
        let targets = [Some(Vec3::new(x, y, z)), Some(Vec3::new(z, x, y)), None, None];
        let run = || {
            let mut fx = EffectInstance::new(def.clone(), seed);
            fx.set_targets(targets);
            for _ in 0..steps {
                fx.update(STEP, &Inputs::default(), place());
            }
            fx
        };
        let (a, b) = (run(), run());
        // (Not `==`: a batch packs each seed's bits as a float, which may be a NaN's.)
        prop_assert_eq!(bits(&a), bits(&b));
        // The beam's end is on its target.
        let p = a.batches()[1].particle(0);
        prop_assert!(Vec3::new(p[0], p[1], p[2]).distance(Vec3::new(x, y, z)) < 1e-4);
    }
}

fn choice_of(def: &EffectDef, path: &str) -> Option<param::Param> {
    param::params(def).into_iter().find(|p| p.path == path)
}

// spec: SFX-236
#[test]
fn the_follows_are_choices_beside_the_vectors_that_have_them() {
    assert_eq!(
        param::FOLLOWS,
        &["off", "target0", "target1", "target2", "target3"]
    );
    let mut def = effect(arc()).emitter(motes());
    // Listed beside its vector: the offset's for every emitter, the far end's for a beam, the
    // centre's for each field with one (motes: gravity 0 has none; radial 1 and vortex 2 do).
    let all = param::params(&def);
    let follows: Vec<String> = all
        .iter()
        .filter(|p| p.path.ends_with(".follow"))
        .map(|p| p.path.clone())
        .collect();
    assert_eq!(
        follows,
        [
            "arc.offset.follow",
            "arc.strip.to.follow",
            "motes.offset.follow",
            "motes.fields[1].center.follow",
            "motes.fields[2].center.follow",
        ]
    );
    // Each right after its vector's components, in its vector's group.
    for (follow, before) in [
        ("arc.offset.follow", "arc.offset.z"),
        ("arc.strip.to.follow", "arc.strip.to.z"),
        ("motes.fields[1].center.follow", "motes.fields[1].center.z"),
    ] {
        let i = all.iter().position(|p| p.path == follow).unwrap();
        assert_eq!(all[i - 1].path, before);
        assert_eq!(all[i].group, all[i - 1].group, "{follow}");
    }
    for path in &follows {
        let p = choice_of(&def, path).unwrap();
        assert_eq!(p.kind, ParamKind::Choice(param::FOLLOWS), "{path}");
        assert_eq!(p.value, 0.0, "off by default");
        assert!(!p.structural);
        // Explained (SFX-032).
        assert!(p.title.contains("follows"), "{path}: {}", p.title);
        assert!(p.description.contains("target"), "{path}");
    }
    // Setting one to a target adds the follow; another target changes it; off removes it.
    assert_eq!(param::set(&mut def, "arc.strip.to.follow", 1.0), Ok(false));
    assert_eq!(
        def.emitters[0].follow,
        vec![Follow {
            point: FollowPoint::BeamEnd,
            target: 0
        }]
    );
    assert_eq!(param::get(&def, "arc.strip.to.follow"), Some(1.0));
    param::set(&mut def, "arc.offset.follow", 4.0).unwrap();
    param::set(&mut def, "arc.strip.to.follow", 3.0).unwrap();
    assert_eq!(
        def.emitters[0].follow,
        vec![
            Follow {
                point: FollowPoint::BeamEnd,
                target: 2
            },
            Follow {
                point: FollowPoint::Offset,
                target: 3
            },
        ]
    );
    param::set(&mut def, "motes.fields[2].center.follow", 2.0).unwrap();
    assert_eq!(
        def.emitters[1].follow,
        vec![Follow {
            point: FollowPoint::FieldCenter(2),
            target: 1
        }]
    );
    param::set(&mut def, "arc.strip.to.follow", 0.0).unwrap();
    assert_eq!(
        def.emitters[0].follow,
        vec![Follow {
            point: FollowPoint::Offset,
            target: 3
        }]
    );
    assert!(param::validate(&def).is_ok());
    // Not a choice: refused, nothing changed.
    let before = def.clone();
    assert!(param::set(&mut def, "arc.strip.to.follow", 5.0).is_err());
    assert!(
        param::set(&mut def, "motes.strip.to.follow", 1.0).is_err(),
        "no beam"
    );
    assert!(
        param::set(&mut def, "motes.fields[0].center.follow", 1.0).is_err(),
        "gravity"
    );
    assert_eq!(def, before);
    // No control's and no animation's target.
    assert!(
        !simple_effects::animate::animatable_paths(&def.emitters[0])
            .iter()
            .any(|p| p.contains("follow"))
    );
    let controlled = def.clone().control(
        simple_effects::Control::slider("c", "C", (0.0, 4.0), 0.0)
            .target(simple_effects::ControlTarget::set("arc.offset.follow")),
    );
    assert!(param::validate(&controlled).is_err());
}

// spec: SFX-236
#[test]
fn an_edit_that_takes_a_vector_away_drops_its_follow() {
    let mut def = effect(
        arc()
            .follow(FollowPoint::BeamEnd, 0)
            .follow(FollowPoint::Offset, 1),
    )
    .emitter(
        motes()
            .follow(FollowPoint::FieldCenter(1), 0)
            .follow(FollowPoint::FieldCenter(2), 2),
    );
    assert!(param::validate(&def).is_ok());
    // The strip no longer a beam (0: particles): the beam's follow goes, the offset's stays.
    param::set(&mut def, "arc.strip", 0.0).unwrap();
    assert_eq!(
        def.emitters[0].follow,
        vec![Follow {
            point: FollowPoint::Offset,
            target: 1
        }]
    );
    // Field 1 becomes a drag (kind 1: no centre): its follow goes.
    param::set(&mut def, "motes.fields[1].kind", 1.0).unwrap();
    assert_eq!(
        def.emitters[1].follow,
        vec![Follow {
            point: FollowPoint::FieldCenter(2),
            target: 2
        }]
    );
    // Field 2 removed (two fields left).
    param::set(&mut def, "motes.fields", 2.0).unwrap();
    assert!(def.emitters[1].follow.is_empty());
    assert!(param::validate(&def).is_ok());
}

// spec: SFX-236
#[test]
fn validate_reports_a_follow_that_cannot_be() {
    let errors = |e: EmitterDef| -> Vec<String> {
        match param::validate(&effect(e)) {
            Ok(()) => Vec::new(),
            Err(list) => list.into_iter().map(|e| e.path).collect(),
        }
    };
    let follow = |point, target| Follow { point, target };
    assert!(errors(arc().follow(FollowPoint::BeamEnd, 3)).is_empty());
    // A target an instance does not have.
    let mut e = arc();
    e.follow = vec![follow(FollowPoint::BeamEnd, MAX_TARGETS as u32)];
    assert_eq!(errors(e), ["arc.follow[0]"]);
    // A vector the emitter does not have.
    let mut e = motes();
    e.follow = vec![
        follow(FollowPoint::Offset, 0),
        follow(FollowPoint::BeamEnd, 0),
        follow(FollowPoint::FieldCenter(0), 0),
        follow(FollowPoint::FieldCenter(1), 0),
        follow(FollowPoint::FieldCenter(3), 0),
    ];
    assert_eq!(
        errors(e),
        ["motes.follow[1]", "motes.follow[2]", "motes.follow[4]"]
    );
    // A second follow of the same vector.
    let mut e = arc();
    e.follow = vec![
        follow(FollowPoint::BeamEnd, 0),
        follow(FollowPoint::Offset, 0),
        follow(FollowPoint::BeamEnd, 1),
    ];
    assert_eq!(errors(e), ["arc.follow[2]"]);
    // The builder keeps one follow per vector.
    let e = arc()
        .follow(FollowPoint::BeamEnd, 0)
        .follow(FollowPoint::Offset, 0)
        .follow(FollowPoint::BeamEnd, 1);
    assert_eq!(
        e.follow,
        vec![
            follow(FollowPoint::BeamEnd, 1),
            follow(FollowPoint::Offset, 0)
        ]
    );
    // What a file with such a follow says.
    let mut bad = effect(arc());
    bad.emitters[0].follow = vec![follow(FollowPoint::FieldCenter(0), 0)];
    let text = io::to_ron(&bad).unwrap();
    let err = io::from_ron(&text).unwrap_err().to_string();
    assert!(err.contains("arc.follow[0]"), "{err}");
}

// spec: SFX-236
#[test]
fn follows_are_written_only_when_there_are_any() {
    // RON.
    let plain = effect(arc()).emitter(motes());
    let text = io::to_ron(&plain).unwrap();
    assert!(!text.contains("follow"), "left out");
    assert_eq!(io::from_ron(&text).unwrap(), plain);
    let def = effect(
        arc()
            .follow(FollowPoint::BeamEnd, 0)
            .follow(FollowPoint::Offset, 2),
    )
    .emitter(motes().follow(FollowPoint::FieldCenter(1), 3));
    let text = io::to_ron(&def).unwrap();
    assert_eq!(text.matches("follow: [").count(), 2);
    assert!(text.contains("point: BeamEnd"), "{text}");
    assert!(text.contains("point: FieldCenter(1)"), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    // The target may be left out: 0.
    let short = text.replace(
        "point: BeamEnd,\n                    target: 0,",
        "point: BeamEnd,",
    );
    assert_ne!(short, text, "the text had the line");
    assert_eq!(io::from_ron(&short).unwrap(), def);
    // Rust.
    let code = codegen::to_rust(&plain);
    assert!(!code.contains("follow"), "left out");
    let code = codegen::to_rust(&def);
    assert!(
        code.contains(
            "follow: vec![Follow { point: FollowPoint::BeamEnd, target: 0 }, Follow { point: \
             FollowPoint::Offset, target: 2 }],"
        ),
        "{code}"
    );
    assert!(
        code.contains("follow: vec![Follow { point: FollowPoint::FieldCenter(1), target: 3 }],"),
        "{code}"
    );
}

// spec: SFX-236
#[test]
fn changed_follows_are_a_definition_of_the_same_layout() {
    let plain = Arc::new(effect(arc()));
    let followed = Arc::new(effect(arc().follow(FollowPoint::BeamEnd, 0)));
    assert!(plain.same_layout(&followed));
    let point = Vec3::new(1.0, 2.0, 3.0);
    let mut fx = EffectInstance::new(plain.clone(), 1);
    fx.set_targets(only(0, point));
    fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(joints(&fx)[0], Vec3::new(0.0, 0.0, -8.0));
    assert!(fx.set_def(followed), "kept");
    fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(joints(&fx)[0], point);
    assert_eq!(fx.epoch(), 0);
    // SFX-175: a GPU emitter's box is stale after its fields' follows change, as after a
    // change of its fields.
    let gpu = |follow: bool| {
        let mut e = motes().simulation(Simulation::Gpu);
        e.fields.truncate(1);
        if follow {
            e = e.follow(FollowPoint::Offset, 0);
        }
        Arc::new(effect(e))
    };
    let mut fx = EffectInstance::new(gpu(false), 1);
    fx.set_gpu(true);
    for _ in 0..10 {
        fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    }
    assert!(fx.batches()[0].bounds.is_some());
    assert!(fx.set_def(gpu(true)));
    fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    assert!(
        fx.batches()[0].unbounded,
        "no box until the old particles are gone"
    );
}

/// The crate README's example of SE22, as it is written there.
// spec: SFX-232, SFX-235
#[test]
fn the_readme_s_example_runs() {
    use simple_effects::*;
    let mut arc = EmitterDef::new("arc")
        .strip(Strip::Beam {
            to: glam::Vec3::new(0.0, 0.0, 4.0),
            segments: 16,
        })
        .follow(FollowPoint::BeamEnd, 0);
    arc.appearance.facing = Facing::Ribbon { max_link: 0.0 };
    let def = Arc::new(
        EffectDef::new("arc").emitter(arc).control(
            Control::color("color", "Colour", glam::Vec3::ONE)
                .target(ControlTarget::set("effect.quick.color")),
        ),
    );
    let red = ControlValues::new().color("color", glam::Vec3::new(1.0, 0.1, 0.1));
    let blue = ControlValues::new().color("color", glam::Vec3::new(0.1, 0.2, 1.0));
    let mut a = EffectInstance::with_controls(def.clone(), 1, red);
    let mut b = EffectInstance::with_controls(def.clone(), 2, blue);
    let mut enemy = glam::Vec3::ZERO;
    for frame in 0..60 {
        // The arcs' far ends follow target 0, wherever the instances stand.
        enemy = glam::Vec3::new(frame as f32 * 0.1, 1.0, 5.0);
        a.set_targets([Some(enemy), None, None, None]);
        b.set_targets([Some(enemy), None, None, None]);
        a.update(1.0 / 60.0, &Inputs::default(), glam::Affine3A::IDENTITY);
        b.update(
            1.0 / 60.0,
            &Inputs::default(),
            glam::Affine3A::from_translation(glam::Vec3::X),
        );
    }
    // Both end on the enemy, each in its colour.
    let end = |fx: &EffectInstance| {
        let p = fx.batches()[0].particle(0);
        (Vec3::new(p[0], p[1], p[2]), Vec3::new(p[8], p[9], p[10]))
    };
    assert_eq!(end(&a), (enemy, Vec3::new(1.0, 0.1, 0.1)));
    assert!(end(&b).0.distance(enemy) < 1e-5);
    assert_eq!(end(&b).1, Vec3::new(0.1, 0.2, 1.0));
    let readme = include_str!("../../README.md");
    assert!(readme.contains("EffectInstance::with_controls(def.clone(), 1, red)"));
    assert!(readme.contains(".follow(FollowPoint::BeamEnd, 0)"));
}

// spec: SFX-235
#[test]
fn under_a_shear_the_beam_and_the_field_still_reach_the_target() {
    // A turned child of an unevenly scaled parent: a transform with a shear.
    let parent = Affine3A::from_scale(Vec3::new(3.0, 1.0, 1.0));
    let child =
        Affine3A::from_rotation_y(0.8) * Affine3A::from_translation(Vec3::new(0.5, 0.0, 1.0));
    let at = parent * child;
    let point = Vec3::new(2.0, 1.0, -3.0);
    let def = Arc::new(effect(arc().follow(FollowPoint::BeamEnd, 0)));
    let mut fx = EffectInstance::new(def, 1);
    fx.set_targets(only(0, point));
    fx.update(STEP, &Inputs::default(), at);
    let j = joints(&fx);
    assert!(j[0].distance(point) < 1e-4, "{:?}", j[0]);
    assert!(j[16].distance(at.transform_point3(Vec3::new(0.0, 0.5, 0.0))) < 1e-4);
    // A GPU emitter's followed centre, as its step has it in the world.
    let e = motes()
        .simulation(Simulation::Gpu)
        .follow(FollowPoint::FieldCenter(1), 0);
    let mut fx = EffectInstance::new(Arc::new(effect(e)), 1);
    fx.set_gpu(true);
    fx.set_targets(only(0, point));
    fx.update(STEP, &Inputs::default(), at);
    let centres: Vec<Vec3> = fx
        .gpu_frame(0)
        .unwrap()
        .step
        .fields
        .iter()
        .map(|f| f.a.truncate())
        .collect();
    assert!(
        centres.iter().any(|c| c.distance(point) < 1e-4),
        "{centres:?}"
    );
}

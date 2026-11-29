//! Particles in the instance's space and quads across the velocity (spec docs/spec.md SFX-144,
//! SFX-145).

use simple_effects::glam::{Affine3A, Quat, Vec3};
use simple_effects::{
    Burst, EffectDef, EffectInstance, EmitterDef, Facing, Field, Inputs, LightDef, LightSpread,
    Prop, Shape, Space, TriggerEvent, param, perp_axis, perp_basis, perp_normal, viewing_fade,
};
use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;

const DT: f32 = 1.0 / 60.0;

fn close(a: Vec3, b: Vec3) -> bool {
    (a - b).length() < 1e-4
}

/// One still particle at `at`, born at the start, living 100 s.
fn still(name: &str, at: Vec3) -> EmitterDef {
    EmitterDef::new(name)
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count: 1,
            ..Default::default()
        })
        .capacity(8)
        .lifetime(100.0, 0.0)
        .speed(0.0, 0.0)
        .offset(at)
}

fn local(mut e: EmitterDef) -> EmitterDef {
    e.space = Space::Local;
    e
}

/// The packed positions of emitter `e`.
fn positions(fx: &EffectInstance, e: usize) -> Vec<Vec3> {
    fx.batches()[e].rows().iter().map(|r| r.position).collect()
}

// spec: SFX-144, SFX-174
#[test]
fn a_local_emitter_s_particles_turn_and_move_with_the_instance() {
    let def = EffectDef::new("s")
        .emitter(still("world", Vec3::X))
        .emitter(local(still("local", Vec3::X)));
    let mut fx = EffectInstance::new(Arc::new(def), 1);
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    assert!(close(positions(&fx, 0)[0], Vec3::X));
    assert!(close(positions(&fx, 1)[0], Vec3::X));
    // The instance turns a quarter about Z and moves: the local particle follows at once.
    let t = Affine3A::from_rotation_translation(
        Quat::from_rotation_z(FRAC_PI_2),
        Vec3::new(0.0, 0.0, 5.0),
    );
    fx.update(DT, &Inputs::default(), t);
    assert!(
        close(positions(&fx, 0)[0], Vec3::X),
        "a world particle stays"
    );
    let p = positions(&fx, 1)[0];
    assert!(close(p, Vec3::new(0.0, 1.0, 5.0)), "{p}");
    // The pool keeps the local position.
    assert!(close(fx.pool(1).position[0], Vec3::X));
    // The bounds follow the packed positions.
    let (lo, hi) = fx.batches()[1].bounds.unwrap();
    assert!(close((lo + hi) * 0.5, p));
}

// spec: SFX-144
#[test]
fn a_local_emitter_s_fields_act_in_its_frame_and_it_inherits_no_velocity() {
    let mover = |space: Space| {
        let mut e = still("e", Vec3::ZERO)
            .field(Field::Gravity(Vec3::NEG_Y))
            .inherit_velocity(1.0);
        // Born once the instance moves.
        e.bursts[0].time = 0.05;
        e.space = space;
        e
    };
    let turned = |x: f32| {
        Affine3A::from_rotation_translation(
            Quat::from_rotation_z(FRAC_PI_2),
            Vec3::new(x, 0.0, 0.0),
        )
    };
    let run = |space: Space| {
        let mut fx = EffectInstance::new(Arc::new(EffectDef::new("f").emitter(mover(space))), 1);
        // The instance moves along +X at 60 units/s, turned a quarter about Z.
        for k in 0..40 {
            fx.update(DT, &Inputs::default(), turned(k as f32));
        }
        fx
    };
    let world = run(Space::World);
    let local = run(Space::Local);
    // World: gravity along -Y, the emitter's velocity inherited along +X.
    let v = world.batches()[0].rows()[0].velocity;
    assert!(v.y < -0.4 && v.x > 50.0, "{v}");
    // Local: gravity along the instance's -Y (the world's +X), nothing inherited.
    let v = local.batches()[0].rows()[0].velocity;
    assert!(v.x > 0.4 && v.x < 0.7 && v.y.abs() < 1e-4, "{v}");
    let v = local.pool(0).velocity[0];
    assert!(close(v, Vec3::new(0.0, v.y, 0.0)) && v.y < -0.4, "{v}");
}

// spec: SFX-144
#[test]
fn a_local_emitter_at_a_still_frame_is_the_world_emitter_through_it() {
    let e = || {
        EmitterDef::new("e")
            .shape(Shape::sphere(0.5, false))
            .rate(200.0)
            .capacity(64)
            .lifetime(0.5, 0.2)
            .speed(2.0, 0.3)
            .field(Field::Gravity(Vec3::new(0.0, -2.0, 0.0)))
    };
    let t =
        Affine3A::from_rotation_translation(Quat::from_rotation_y(0.7), Vec3::new(1.0, 2.0, 3.0));
    let mut world = EffectInstance::new(Arc::new(EffectDef::new("a").emitter(e())), 9);
    let mut local = EffectInstance::new(Arc::new(EffectDef::new("a").emitter(local(e()))), 9);
    for _ in 0..40 {
        world.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        local.update(DT, &Inputs::default(), t);
    }
    let (w, l) = (positions(&world, 0), positions(&local, 0));
    assert_eq!(w.len(), l.len());
    assert!(!w.is_empty());
    for (w, l) in w.iter().zip(&l) {
        assert!(close(t.transform_point3(*w), *l), "{w} {l}");
    }
}

// spec: SFX-144
#[test]
fn children_take_their_parents_events_across_spaces() {
    let at = Vec3::X;
    let t = Affine3A::from_translation(Vec3::new(10.0, 0.0, 0.0));
    let kid = |space: Space| {
        let mut e = EmitterDef::new("kid")
            .rate(0.0)
            .capacity(8)
            .lifetime(100.0, 0.0)
            .speed(0.0, 0.0)
            .trigger("parent", TriggerEvent::Birth, 1);
        e.space = space;
        e
    };
    // A local parent, a world child: the child is born at the parent's world place and stays.
    let def = EffectDef::new("c")
        .emitter(local(still("parent", at)))
        .emitter(kid(Space::World));
    let mut fx = EffectInstance::new(Arc::new(def), 1);
    fx.update(DT, &Inputs::default(), t);
    assert!(close(positions(&fx, 1)[0], Vec3::new(11.0, 0.0, 0.0)));
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    assert!(close(positions(&fx, 1)[0], Vec3::new(11.0, 0.0, 0.0)));
    assert!(close(positions(&fx, 0)[0], at), "the parent follows");
    // A world parent, a local child: the child is born at the parent and then follows the
    // instance.
    let def = EffectDef::new("c")
        .emitter(still("parent", at))
        .emitter(kid(Space::Local));
    let mut fx = EffectInstance::new(Arc::new(def), 1);
    fx.update(DT, &Inputs::default(), t);
    assert!(close(positions(&fx, 1)[0], Vec3::new(11.0, 0.0, 0.0)));
    assert!(close(fx.pool(1).position[0], at));
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    assert!(close(positions(&fx, 1)[0], at));
}

// spec: SFX-144
#[test]
fn a_light_on_local_particles_is_where_they_are_drawn() {
    let def = EffectDef::new("l")
        .emitter(local(still("e", Vec3::X)))
        .light(LightDef {
            color: Prop::Const(Vec3::ONE),
            intensity: Prop::Const(100.0),
            range: Prop::Const(3.0),
            count: 1,
            spread: LightSpread::Particles { emitter: 0 },
            ..LightDef::default()
        });
    let mut fx = EffectInstance::new(Arc::new(def), 1);
    let t = Affine3A::from_translation(Vec3::new(0.0, 4.0, 0.0));
    fx.update(DT, &Inputs::default(), t);
    let p = fx.lights()[0].position;
    assert!(close(p, Vec3::new(1.0, 4.0, 0.0)), "{p}");
}

// spec: SFX-144
#[test]
fn the_space_is_a_structural_parameter_left_out_of_files_when_world() {
    let mut def = EffectDef::new("p").emitter(EmitterDef::new("e"));
    assert_eq!(def.emitters[0].space, Space::World);
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(!ron.contains("space"), "{ron}");
    assert!(!simple_effects::codegen::to_rust(&def).contains("space"));
    let before = def.clone();
    param::set(&mut def, "e.space", 1.0).unwrap();
    assert_eq!(def.emitters[0].space, Space::Local);
    assert!(!before.same_layout(&def), "a change restarts the instance");
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(ron.contains("space: Local"), "{ron}");
    assert_eq!(simple_effects::io::from_ron(&ron).unwrap(), def);
    assert!(simple_effects::codegen::to_rust(&def).contains("space: Space::Local"));
    let doc = param::params(&def)
        .into_iter()
        .find(|p| p.path == "e.space")
        .unwrap();
    assert!(doc.description.contains("frame"), "{}", doc.description);
}

// spec: SFX-145
#[test]
fn perp_normals_axes_and_fades() {
    assert_eq!(perp_normal(Vec3::new(0.0, 0.0, -3.0)), Vec3::NEG_Z);
    assert_eq!(perp_normal(Vec3::ZERO), Vec3::Y);
    assert_eq!(perp_normal(Vec3::splat(f32::NAN)), Vec3::Y);
    // Born: the reference +Y across the normal, +Z near the poles.
    assert!(close(perp_axis(Vec3::X, Vec3::ZERO), Vec3::Y));
    assert!(close(perp_axis(Vec3::Y, Vec3::ZERO), Vec3::Z));
    assert!(close(perp_axis(Vec3::NEG_Y, Vec3::ZERO), Vec3::Z));
    // Kept: the previous axis without its part along the normal.
    let a = perp_axis(Vec3::Z, Vec3::new(1.0, 0.0, 5.0));
    assert!(close(a, Vec3::X));
    assert_eq!(
        perp_axis(Vec3::X, Vec3::splat(f32::NAN)),
        perp_axis(Vec3::X, Vec3::ZERO)
    );
    for v in [
        Vec3::new(0.3, -0.8, 0.5),
        Vec3::new(-1.0, 2.0, 0.1),
        Vec3::NEG_Y * 7.0,
    ] {
        let (r, u) = perp_basis(v, Vec3::new(0.2, 0.9, -0.1));
        let n = v.normalize();
        assert!((r.length() - 1.0).abs() < 1e-5 && (u.length() - 1.0).abs() < 1e-5);
        assert!(r.dot(n).abs() < 1e-5 && u.dot(n).abs() < 1e-5 && r.dot(u).abs() < 1e-5);
        assert!(close(r.cross(u), n), "right × up is the velocity");
    }
    // The fade: off at 0, 1 face on, 0 edge on, squared in between.
    assert_eq!(viewing_fade(Vec3::Z, Vec3::X, 0.0), 1.0);
    assert_eq!(viewing_fade(Vec3::Z, Vec3::Z * 4.0, 0.5), 1.0);
    assert_eq!(viewing_fade(Vec3::Z, -Vec3::Z, 0.5), 1.0);
    assert_eq!(viewing_fade(Vec3::Z, Vec3::X, 0.5), 0.0);
    let d = Vec3::new(0.25f32.mul_add(-0.25, 1.0).sqrt(), 0.0, 0.25);
    assert!((viewing_fade(Vec3::Z, d, 0.5) - 0.25).abs() < 1e-5);
    assert_eq!(viewing_fade(Vec3::Z, Vec3::ZERO, 0.5), 1.0);
}

/// A burst of `n` particles flying out of a sphere, perp-facing.
fn shell(n: u32) -> EmitterDef {
    EmitterDef::new("shell")
        .shape(Shape::sphere(1.0, true))
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count: n,
            ..Default::default()
        })
        .capacity(n)
        .lifetime(100.0, 0.0)
        .speed(1.0, 0.0)
        .appearance(
            "soft_glow",
            Facing::Perp {
                viewing_angle_fade: 0.0,
            },
        )
}

// spec: SFX-145
#[test]
fn a_sphere_of_outward_perp_quads_lies_tangent_to_its_shell() {
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("s").emitter(shell(64))), 5);
    for _ in 0..10 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    }
    let b = &fx.batches()[0];
    assert!(b.axis && b.layout().stride_floats() == 20);
    assert_eq!(b.count, 64);
    for i in 0..b.count as usize {
        let p = b.particle(i);
        let (pos, v) = (Vec3::new(p[0], p[1], p[2]), Vec3::new(p[4], p[5], p[6]));
        let axis = Vec3::new(p[16], p[17], p[18]);
        assert_eq!(p[19], 0.0);
        let (r, u) = perp_basis(v, axis);
        let radial = pos.normalize();
        assert!(
            r.dot(radial).abs() < 1e-4 && u.dot(radial).abs() < 1e-4,
            "tangent"
        );
        assert!(close(r, axis), "the packed axis is the quad's right");
    }
    // A camera-facing emitter has no axis vec4.
    let mut def = EffectDef::new("s").emitter(shell(4));
    def.emitters[0].appearance.facing = Facing::Camera;
    let mut fx = EffectInstance::new(Arc::new(def), 5);
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    assert!(!fx.batches()[0].axis && fx.batches()[0].layout().stride_floats() == 16);
}

// spec: SFX-145
#[test]
fn a_perp_particle_s_axis_turns_with_its_velocity_without_flipping() {
    // Thrown along (10, 4, 0) under a pull along -X: the velocity turns through +Y, the pole
    // where an axis made afresh each frame from the reference would flip.
    let v0 = Vec3::new(10.0, 4.0, 0.0);
    let e = EmitterDef::new("e")
        .shape(Shape::cone(0.0, 0.0))
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count: 1,
            ..Default::default()
        })
        .capacity(1)
        .lifetime(100.0, 0.0)
        .speed(v0.length(), 0.0)
        .field(Field::Gravity(Vec3::new(-40.0, 0.0, 0.0)))
        .appearance(
            "soft_glow",
            Facing::Perp {
                viewing_angle_fade: 0.0,
            },
        );
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("p").emitter(e)), 1);
    // The cone emits along -Z: turned toward `v0`.
    let turn = Affine3A::from_quat(Quat::from_rotation_arc(Vec3::NEG_Z, v0.normalize()));
    let mut last: Option<(Vec3, Vec3)> = None;
    let mut pole = false;
    for _ in 0..90 {
        fx.update(DT, &Inputs::default(), turn);
        let p = fx.batches()[0].particle(0).to_vec();
        let v = Vec3::new(p[4], p[5], p[6]);
        let a = Vec3::new(p[16], p[17], p[18]);
        assert!(a.dot(v.normalize()).abs() < 1e-4, "across the velocity");
        if let Some((l, _)) = last {
            assert!(a.dot(l) > 0.9, "no flip: {l} → {a} at v {v}");
        }
        pole |= v.normalize().y > 0.99;
        last = Some((a, v));
    }
    let (a, v) = last.unwrap();
    assert!(
        pole && v.x < -40.0,
        "the velocity turned over the pole: {v}"
    );
    assert!(
        a.dot(perp_axis(perp_normal(v), Vec3::ZERO)) < -0.9,
        "an axis made afresh would have flipped"
    );
}

// spec: SFX-144, SFX-145
#[test]
fn a_local_perp_emitter_s_axes_turn_with_the_instance() {
    let def = EffectDef::new("s").emitter(local(shell(16)));
    let mut fx = EffectInstance::new(Arc::new(def), 5);
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    let before: Vec<Vec3> = (0..16)
        .map(|i| Vec3::from_slice(&fx.batches()[0].particle(i)[16..19]))
        .collect();
    let q = Quat::from_rotation_z(FRAC_PI_2);
    fx.update(0.0, &Inputs::default(), Affine3A::from_quat(q));
    for (i, a) in before.iter().enumerate() {
        let now = Vec3::from_slice(&fx.batches()[0].particle(i)[16..19]);
        assert!(close(now, q * *a), "{now} {a}");
    }
}

// spec: SFX-145
#[test]
fn the_perp_facing_is_a_choice_written_in_files_and_snippets() {
    let mut def = EffectDef::new("a").emitter(EmitterDef::new("e"));
    let before = def.clone();
    param::set(&mut def, "e.facing", 4.0).unwrap();
    assert_eq!(
        def.emitters[0].appearance.facing,
        Facing::Perp {
            viewing_angle_fade: 0.0
        }
    );
    assert!(!before.same_layout(&def), "the stride changes");
    param::set(&mut def, "e.facing.viewing_angle_fade", 0.25).unwrap();
    assert_eq!(
        def.emitters[0].appearance.facing,
        Facing::Perp {
            viewing_angle_fade: 0.25
        }
    );
    let doc = param::params(&def)
        .into_iter()
        .find(|p| p.path == "e.facing.viewing_angle_fade")
        .unwrap();
    assert!(doc.description.contains("edge-on"), "{}", doc.description);
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(
        ron.contains("Perp(") && ron.contains("viewing_angle_fade: 0.25"),
        "{ron}"
    );
    assert_eq!(simple_effects::io::from_ron(&ron).unwrap(), def);
    // A file that leaves the fade out reads it as off.
    let ron = ron.replace("viewing_angle_fade: 0.25,", "");
    assert_eq!(
        simple_effects::io::from_ron(&ron).unwrap().emitters[0]
            .appearance
            .facing,
        Facing::Perp {
            viewing_angle_fade: 0.0
        }
    );
    let rust = simple_effects::codegen::to_rust(&def);
    assert!(
        rust.contains("Facing::Perp { viewing_angle_fade: 0.25 }"),
        "{rust}"
    );
}

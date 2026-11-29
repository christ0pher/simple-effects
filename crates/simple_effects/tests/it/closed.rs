//! Closed motion (spec docs/spec.md SFX-180..SFX-182).

use simple_effects::closed::{self, Pull, flow, state_at};
use simple_effects::glam::{Affine3A, Vec3};
use simple_effects::{
    Burst, EffectDef, EffectInstance, EmitterDef, Field, Inputs, Motion, Prop, Rng, codegen, io,
    param,
};
use std::sync::Arc;

fn close(a: Vec3, b: Vec3, rel: f32) -> bool {
    (a - b).length() <= rel * (1.0 + a.length().max(b.length()))
}

// spec: SFX-180
#[test]
fn the_flow_solves_its_equation() {
    // No drag: a parabola.
    let (p, v) = flow(Vec3::ZERO, Vec3::X, 2.0, 0.0, Vec3::new(0.0, -10.0, 0.0));
    assert_eq!(
        (p, v),
        (Vec3::new(2.0, -20.0, 0.0), Vec3::new(1.0, -20.0, 0.0))
    );
    // Drag alone: v·e^{−kt}, p + v·(1 − e^{−kt})/k.
    let (p, v) = flow(Vec3::ZERO, Vec3::X * 4.0, 1.0, 2.0, Vec3::ZERO);
    let e = (-2.0f32).exp();
    assert!(close(v, Vec3::X * 4.0 * e, 1e-6) && close(p, Vec3::X * 2.0 * (1.0 - e), 1e-6));
    // Towards the terminal velocity a/k.
    let (_, v) = flow(Vec3::ZERO, Vec3::ZERO, 50.0, 0.5, Vec3::new(0.0, -5.0, 0.0));
    assert!(close(v, Vec3::new(0.0, -10.0, 0.0), 1e-5));
    // dv/dt = a − k·v by finite differences, and the series agrees across its threshold.
    let mut rng = Rng::new(2, 0);
    for _ in 0..500 {
        let v0 = rng.unit_vector() * rng.range(0.0, 10.0);
        let a = rng.unit_vector() * rng.range(0.0, 10.0);
        let k = rng.range(0.0, 3.0);
        let t = rng.range(0.1, 2.0);
        let h = 1e-3;
        let (p1, v1) = flow(Vec3::ZERO, v0, t, k, a);
        let (p2, v2) = flow(Vec3::ZERO, v0, t + h, k, a);
        assert!(close((v2 - v1) / h, a - v1 * k, 2e-2), "{k} {t}");
        assert!(close((p2 - p1) / h, v1, 2e-2));
    }
    // The series and the direct form agree across the threshold.
    let x = closed::SERIES_BELOW;
    let (a, b) = (
        closed::phi_h(x * (1.0 - 1e-6)),
        closed::phi_h(x * (1.0 + 1e-6)),
    );
    assert!(
        (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-5,
        "{a:?} {b:?}"
    );
    assert_eq!(closed::phi_h(0.0), (1.0, 0.5));
}

// spec: SFX-181
#[test]
fn the_flow_composes_so_steps_of_any_length_agree() {
    let mut rng = Rng::new(7, 0);
    for _ in 0..500 {
        let v0 = rng.unit_vector() * rng.range(0.0, 10.0);
        let a = rng.unit_vector() * rng.range(0.0, 10.0);
        let k = rng.range(0.0, 3.0);
        let (t1, t2) = (rng.range(0.0, 1.0), rng.range(0.0, 1.0));
        let (p, v) = flow(Vec3::ONE, v0, t1, k, a);
        let (p, v) = flow(p, v, t2, k, a);
        let (q, w) = flow(Vec3::ONE, v0, t1 + t2, k, a);
        assert!(close(p, q, 1e-5) && close(v, w, 1e-5), "{k} {t1} {t2}");
    }
}

/// A burst of 64 at 0 with gravity, drag and air, `motion`.
fn burst(motion: Motion) -> EmitterDef {
    let mut e = EmitterDef::new("e")
        .rate(Prop::Const(0.0))
        .burst(Burst {
            time: 0.0,
            count: 64,
            ..Burst::default()
        })
        .speed(Prop::Const(6.0), 0.5)
        .lifetime(Prop::Const(10.0), 0.0)
        .capacity(64)
        .field(Field::Gravity(Vec3::new(0.0, -9.0, 0.0)))
        .field(Field::LinearDrag(0.4))
        .field(Field::Air {
            wind: Vec3::new(3.0, 0.0, 0.0),
            rate: Prop::Const(0.7),
        })
        .motion(motion);
    e.response_jitter = 0.5;
    e
}

/// `e`'s particles (by seed: position, velocity) after updates of `steps`.
fn after(e: EmitterDef, steps: &[f32]) -> Vec<(u32, Vec3, Vec3)> {
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), 9);
    for &dt in steps {
        fx.update(dt, &Inputs::default(), Affine3A::IDENTITY);
    }
    let mut out: Vec<_> = fx.batches()[0]
        .rows()
        .iter()
        .map(|r| (r.seed, r.position, r.velocity))
        .collect();
    out.sort_by_key(|r| r.0);
    out
}

// spec: SFX-181
#[test]
fn a_closed_emitter_is_the_same_at_any_frame_rate() {
    let schedules: [Vec<f32>; 4] = [
        vec![1.0 / 30.0; 60],
        vec![1.0 / 120.0; 240],
        [0.5, 0.01, 0.3, 0.19, 0.6, 0.4].to_vec(),
        vec![2.0],
    ];
    let runs: Vec<_> = schedules
        .iter()
        .map(|s| after(burst(Motion::Closed), s))
        .collect();
    assert_eq!(runs[0].len(), 64);
    for run in &runs[1..] {
        assert_eq!(run.len(), 64);
        for (a, b) in runs[0].iter().zip(run) {
            assert_eq!(a.0, b.0);
            assert!(
                close(a.1, b.1, 1e-4) && close(a.2, b.2, 1e-4),
                "{a:?} {b:?}"
            );
        }
    }
    // Each where state_at puts its birth state over its age: the run of one step is that.
    let def = burst(Motion::Closed);
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(def.clone())), 9);
    fx.update(1e-6, &Inputs::default(), Affine3A::IDENTITY);
    let born: Vec<_> = fx.batches()[0].rows();
    for r in &born {
        let (p, v) = state_at(&def, r.position, r.velocity, r.seed, 2.0 - r.age);
        let twin = runs[0].iter().find(|x| x.0 == r.seed).unwrap();
        assert!(close(p, twin.1, 1e-4) && close(v, twin.2, 1e-4));
    }
    // A stepped emitter depends on the steps.
    let a = after(burst(Motion::Stepped), &schedules[0]);
    let b = after(burst(Motion::Stepped), &schedules[3]);
    assert!(a.iter().zip(&b).any(|(x, y)| !close(x.1, y.1, 1e-2)));
}

// spec: SFX-180
#[test]
fn closed_motion_is_an_option_with_its_limits() {
    let mut def = EffectDef::new("t").emitter(burst(Motion::Stepped));
    assert!(!io::to_ron(&def).unwrap().contains("motion"));
    let list = param::params(&def);
    let p = list.iter().find(|p| p.path == "e.motion").unwrap();
    assert!(p.title == "Motion" && p.description.contains("exact"));
    assert_eq!(param::MOTIONS, ["stepped", "closed"]);
    param::set(&mut def, "e.motion", 1.0).unwrap();
    assert_eq!(def.emitters[0].motion, Motion::Closed);
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("motion: Closed"), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    assert!(codegen::to_rust(&def).contains("motion: Motion::Closed"));
    // The pull: drags' k plus airs' rates; gravity scaled by the response, wind times rate.
    let e = &def.emitters[0];
    let pull = Pull::of(e);
    assert!((pull.k - 1.1).abs() < 1e-6);
    assert_eq!(pull.a(2.0), Vec3::new(2.1, -18.0, 0.0));
    assert!(closed::is_closed(e));
    // What keeps it stepped: a pushing field, a varying or negative air rate, a negative drag,
    // an animated field.
    let with = |f: Field| burst(Motion::Closed).field(f);
    assert_eq!(closed::unsupported(&with(Field::noise(1.0, 1.0))), [3]);
    assert_eq!(closed::unsupported(&with(Field::LinearDrag(-1.0))), [3]);
    let varying = Field::Air {
        wind: Vec3::X,
        rate: Prop::Curve {
            input: simple_effects::Input::ParticleAgeNorm,
            curve: simple_effects::Curve::linear(&[(0.0, 0.0), (1.0, 1.0)]),
        },
    };
    assert_eq!(closed::unsupported(&with(varying)), [3]);
    let planes = with(Field::plane(Vec3::ZERO, Vec3::Y, 0.5));
    assert!(closed::unsupported(&planes).is_empty());
    let animated = burst(Motion::Closed).animate("fields[1].k", Prop::Const(2.0));
    if simple_effects::animate::animatable(&animated, "fields[1].k") {
        assert_eq!(closed::unsupported(&animated), [1]);
    }
    // Unsupported: moves stepped (the same as a stepped emitter).
    let noisy = |m| burst(m).field(Field::noise(1.0, 1.0));
    assert_eq!(
        after(noisy(Motion::Closed), &[0.1; 5]),
        after(noisy(Motion::Stepped), &[0.1; 5])
    );
}

/// The box's volume.
fn volume((lo, hi): (Vec3, Vec3)) -> f32 {
    let d = hi - lo;
    d.x * d.y * d.z
}

// spec: SFX-182
#[test]
fn a_closed_gpu_emitter_s_box_is_exact() {
    use simple_effects::Simulation;
    let stream = |motion: Motion, space: simple_effects::Space| {
        let mut e = burst(motion);
        e.rate = Prop::Const(80.0);
        e.capacity = 1024;
        e.lifetime = Prop::Const(3.0);
        e.space = space;
        e
    };
    let moving = |k: u32| {
        Affine3A::from_scale_rotation_translation(
            Vec3::splat(0.5 + 0.01 * k as f32),
            simple_effects::glam::Quat::from_rotation_y(0.02 * k as f32),
            Vec3::new(0.05 * k as f32, 0.0, 0.0),
        )
    };
    for space in [simple_effects::Space::World, simple_effects::Space::Local] {
        let e = stream(Motion::Closed, space);
        let gpu_def = Arc::new(EffectDef::new("t").emitter(e.clone().simulation(Simulation::Gpu)));
        let mut gpu = EffectInstance::new(gpu_def.clone(), 5);
        gpu.set_gpu(true);
        let mut cpu = EffectInstance::new(gpu_def, 5);
        let stepped =
            EffectDef::new("t").emitter(stream(Motion::Stepped, space).simulation(Simulation::Gpu));
        let mut loose = EffectInstance::new(Arc::new(stepped), 5);
        loose.set_gpu(true);
        let mut checked = 0;
        for k in 0..90 {
            let dt = [1.0 / 30.0, 1.0 / 90.0][k as usize % 2];
            for fx in [&mut gpu, &mut cpu, &mut loose] {
                fx.update(dt, &Inputs::default(), moving(k));
            }
            let b = &gpu.batches()[0];
            assert!(!b.unbounded);
            let Some(bounds) = b.bounds else { continue };
            for r in cpu.batches()[0].rows() {
                let reach = simple_effects::quad_reach(
                    simple_effects::Facing::Camera,
                    r.size,
                    r.velocity.length(),
                );
                let eps = 1e-3 * (1.0 + r.position.length());
                assert!(
                    (r.position - Vec3::splat(reach))
                        .cmpge(bounds.0 - eps)
                        .all()
                        && (r.position + Vec3::splat(reach))
                            .cmple(bounds.1 + eps)
                            .all(),
                    "{space:?} update {k}"
                );
                checked += 1;
            }
            // No larger than the conservative box of the same spawns stepped.
            if k > 30 {
                let conservative = loose.batches()[0].bounds.unwrap();
                assert!(volume(bounds) <= volume(conservative), "{space:?} {k}");
            }
        }
        assert!(checked > 2000);
    }
}

/// Checks after each of `n` updates at `at(k)` that the CPU twin's quads lie in the GPU
/// emitter's box (`set` changes both definitions after update 20, when given).
fn holds(e: EmitterDef, n: u32, at: fn(u32) -> Affine3A, set: Option<EmitterDef>) -> usize {
    use simple_effects::Simulation;
    let def = |e: &EmitterDef| {
        Arc::new(EffectDef::new("t").emitter(e.clone().simulation(Simulation::Gpu)))
    };
    let mut gpu = EffectInstance::new(def(&e), 5);
    gpu.set_gpu(true);
    let mut cpu = EffectInstance::new(def(&e), 5);
    let mut checked = 0;
    for k in 0..n {
        if k == 20
            && let Some(s) = &set
        {
            gpu.set_def(def(s));
            cpu.set_def(def(s));
        }
        gpu.update(0.1, &Inputs::default(), at(k));
        cpu.update(0.1, &Inputs::default(), at(k));
        let b = &gpu.batches()[0];
        let Some(bounds) = b.bounds else {
            continue;
        };
        for r in cpu.batches()[0].rows() {
            let reach = simple_effects::quad_reach(
                simple_effects::Facing::Camera,
                r.size,
                r.velocity.length(),
            );
            let eps = 1e-3 * (1.0 + r.position.length());
            assert!(
                (r.position - Vec3::splat(reach))
                    .cmpge(bounds.0 - eps)
                    .all()
                    && (r.position + Vec3::splat(reach))
                        .cmple(bounds.1 + eps)
                        .all(),
                "update {k}: {} outside {bounds:?}",
                r.position
            );
            checked += 1;
        }
    }
    checked
}

/// A stream with strong gravity and air.
fn stream(motion: Motion) -> EmitterDef {
    let mut e = burst(motion);
    e.rate = Prop::Const(40.0);
    e.capacity = 512;
    e.lifetime = Prop::Const(3.0);
    e.fields = vec![
        Field::Gravity(Vec3::new(0.0, -10.0, 0.0)),
        Field::Air {
            wind: Vec3::new(4.0, 0.0, 0.0),
            rate: Prop::Const(4.0),
        },
    ];
    e
}

// spec: SFX-182
#[test]
fn a_turning_field_frame_and_live_switches_keep_the_box_sound() {
    // Gravity and wind turning with the instance: the conservative box.
    let mut turned = stream(Motion::Closed);
    turned.field_space = simple_effects::FieldSpace::Effect;
    fn turning(k: u32) -> Affine3A {
        Affine3A::from_rotation_x(0.3 * k as f32)
    }
    assert!(holds(turned, 60, turning, None) > 500);
    // Stepped to closed, and the field frame switched, live: stale until the old ones are gone.
    let mut air = stream(Motion::Stepped);
    air.fields[1] = Field::Air {
        wind: Vec3::new(4.0, 0.0, 0.0),
        rate: Prop::Const(30.0),
    };
    let mut switched = air.clone();
    switched.motion = Motion::Closed;
    assert!(
        holds(
            air.clone(),
            60,
            |_| Affine3A::IDENTITY,
            Some(switched.clone())
        ) > 500
    );
    let mut framed = switched.clone();
    framed.field_space = simple_effects::FieldSpace::Effect;
    assert!(holds(switched, 60, turning, Some(framed)) > 500);
}

// spec: SFX-180, SFX-181
#[test]
fn local_kill_and_alchemy_closed_emitters() {
    // A local emitter on a still instance: the same at any frame rate, in its own frame.
    let mut local = burst(Motion::Closed);
    local.space = simple_effects::Space::Local;
    let a = after(local.clone(), &[1.0 / 30.0; 60]);
    let b = after(local, &[2.0]);
    for (x, y) in a.iter().zip(&b) {
        assert!(close(x.1, y.1, 1e-4), "{x:?} {y:?}");
    }
    // A kill region after the flow: what leaves it is gone, the rest where the flow puts it.
    let killed = burst(Motion::Closed).field(Field::Kill {
        bounds: simple_effects::Bounds::Sphere {
            center: Vec3::ZERO,
            radius: 4.0,
        },
        inside: false,
    });
    let free = after(burst(Motion::Closed), &[1.0 / 30.0; 30]);
    let kept = after(killed, &[1.0 / 30.0; 30]);
    assert!(!kept.is_empty() && kept.len() < free.len());
    for k in &kept {
        assert!(k.1.length() <= 4.0 + 1e-4);
        let twin = free.iter().find(|f| f.0 == k.0).unwrap();
        assert_eq!(k.1, twin.1);
    }
    // Alchemy's spawn: its own part flowed over its age, the inherited part added after.
    let alchemy = |m: Motion| {
        let mut e = stream(m).emission(simple_effects::Emission::Alchemy);
        e.inherit_velocity = 1.0;
        e
    };
    let mut fx = EffectInstance::new(
        Arc::new(EffectDef::new("t").emitter(alchemy(Motion::Closed))),
        2,
    );
    fx.update(0.5, &Inputs::default(), Affine3A::IDENTITY);
    fx.update(
        0.5,
        &Inputs::default(),
        Affine3A::from_translation(Vec3::new(5.0, 0.0, 0.0)),
    );
    let rows = fx.batches()[0].rows();
    assert!(!rows.is_empty());
    // The newest carry the emitter's mean velocity (10 a second along x) on top of their own.
    let mut stepped = EffectInstance::new(
        Arc::new(EffectDef::new("t").emitter(alchemy(Motion::Stepped))),
        2,
    );
    stepped.update(0.5, &Inputs::default(), Affine3A::IDENTITY);
    stepped.update(
        0.5,
        &Inputs::default(),
        Affine3A::from_translation(Vec3::new(5.0, 0.0, 0.0)),
    );
    let s = stepped.batches()[0].rows();
    assert_eq!(rows.len(), s.len());
    let newest = rows.last().unwrap();
    assert!(newest.velocity.x > 5.0, "{}", newest.velocity);
    assert!(
        rows.iter()
            .zip(&s)
            .any(|(c, t)| !close(c.position, t.position, 1e-3))
    );
}

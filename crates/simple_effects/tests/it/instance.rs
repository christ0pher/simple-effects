//! Emitters, fields, the pool and the batches (spec simple_effects.md SFX-006..SFX-016).

use proptest::prelude::*;
use simple_effects::glam::{Affine3A, Quat, Vec3, Vec4};
use simple_effects::{
    Burst, Curve, CustomField, EffectDef, EffectInstance, EmitterDef, Field, FieldParticle, Input,
    Inputs, Prop, Rng, Shape, batch,
};
use std::sync::Arc;

const STILL: Affine3A = Affine3A::IDENTITY;

fn at(x: f32) -> Affine3A {
    Affine3A::from_translation(Vec3::new(x, 0.0, 0.0))
}

/// A still emitter of particles that start at its origin without speed.
fn still(rate: f32) -> EmitterDef {
    EmitterDef::new("e")
        .shape(Shape::cone(0.0, 0.0))
        .rate(rate)
        .speed(0.0, 0.0)
        .lifetime(10.0, 0.0)
        .capacity(10_000)
}

fn instance(e: EmitterDef, seed: u64) -> EffectInstance {
    EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), seed)
}

// spec: SFX-006
#[test]
fn an_update_spreads_its_particles_over_the_emitters_path() {
    let mut fx = instance(still(600.0), 1);
    fx.update(0.0, &Inputs::default(), at(0.0));
    assert_eq!(fx.live(), 0);
    fx.update(0.1, &Inputs::default(), at(10.0));
    let pool = fx.pool(0);
    let n = pool.len();
    assert_eq!(n, 60);
    for k in 0..n {
        let f = (k + 1) as f32 / n as f32;
        assert!((pool.age[k] - 0.1 * (1.0 - f)).abs() < 1e-6, "age {k}");
        assert!((pool.position[k].x - 10.0 * f).abs() < 1e-4, "x {k}");
        if k > 0 {
            assert!(pool.age[k] < pool.age[k - 1], "older first");
        }
    }
    assert_eq!(pool.age[n - 1], 0.0);
    assert_eq!(pool.position[n - 1].x, 10.0);
}

// spec: SFX-007
#[test]
fn the_rate_carries_its_fraction_and_follows_the_lod() {
    let mut fx = instance(still(15.0), 1);
    let mut counts = Vec::new();
    for _ in 0..4 {
        fx.update(0.1, &Inputs::default(), STILL);
        counts.push(fx.live());
    }
    assert_eq!(counts, vec![1, 3, 4, 6]);
    fx.update(0.0, &Inputs::default(), STILL);
    assert_eq!(fx.live(), 6, "dt = 0 emits nothing");

    let half = Inputs {
        lod: 0.5,
        ..Inputs::default()
    };
    let mut fx = instance(still(100.0), 1);
    for _ in 0..10 {
        fx.update(0.1, &half, STILL);
    }
    assert_eq!(fx.live(), 50);
    let mut fx = instance(still(100.0), 1);
    fx.update(
        0.1,
        &Inputs {
            lod: f32::NAN,
            ..Inputs::default()
        },
        STILL,
    );
    assert_eq!(fx.live(), 0);
}

// spec: SFX-008
#[test]
fn bursts_fire_as_the_age_passes_them() {
    let e = still(0.0).burst(Burst {
        time: 0.0,
        count: 5,
        repeat: Some(1.0),
        ..Default::default()
    });
    let mut fx = instance(e.clone(), 1);
    fx.update(0.0, &Inputs::default(), STILL);
    assert_eq!(fx.live(), 5, "a burst at 0 fires on the first update");
    fx.update(0.0, &Inputs::default(), STILL);
    assert_eq!(fx.live(), 5);
    fx.update(0.6, &Inputs::default(), STILL);
    assert_eq!(fx.live(), 5);
    fx.update(0.6, &Inputs::default(), STILL); // age 1.2 passes 1.0
    assert_eq!(fx.live(), 10);
    let newest = fx.pool(0).age[9];
    assert!((newest - 0.2).abs() < 1e-6, "aged since its time: {newest}");
    fx.update(2.0, &Inputs::default(), STILL); // passes 2.0 and 3.0
    assert_eq!(fx.live(), 20);

    let mut fx = instance(e, 1);
    fx.update(
        0.0,
        &Inputs {
            lod: 0.5,
            ..Inputs::default()
        },
        STILL,
    );
    assert_eq!(fx.live(), 2, "floor(5 · 0.5)");

    let once = still(0.0).burst(Burst {
        time: 0.5,
        count: 3,
        repeat: None,
        ..Default::default()
    });
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(once).duration(1.0)), 1);
    for _ in 0..30 {
        fx.update(0.1, &Inputs::default(), STILL);
    }
    assert_eq!(fx.live(), 3);
}

// spec: SFX-008
#[test]
fn a_repeating_burst_keeps_firing_after_many_repeats() {
    // 100 repeats per update: past age 1000 the repeat count passes 100 000.
    let e = still(0.0).capacity(100_000).burst(Burst {
        time: 0.0,
        count: 1,
        repeat: Some(0.01),
        ..Default::default()
    });
    let mut fx = instance(e, 1);
    fx.update(0.0, &Inputs::default(), STILL);
    for _ in 0..1_100 {
        fx.update(1.0, &Inputs::default(), STILL);
    }
    // Lifetime 10 s: the last ten updates' bursts, about 1000 particles.
    let live = fx.live();
    assert!((990..=1_010).contains(&live), "live {live}");
}

// spec: SFX-010
#[test]
fn fields_act_on_the_velocity_then_particles_move() {
    let g = Vec3::new(0.0, -10.0, 0.0);
    let e = still(0.0)
        .burst(Burst {
            time: 0.0,
            count: 1,
            repeat: None,
            ..Default::default()
        })
        .field(Field::Gravity(g));
    let mut fx = instance(e, 1);
    fx.update(0.0, &Inputs::default(), STILL);
    let dt = 0.5;
    fx.update(dt, &Inputs::default(), STILL);
    fx.update(dt, &Inputs::default(), STILL);
    let p = fx.pool(0).get(0);
    assert_eq!(p.velocity, g * dt * 2.0);
    // Semi-implicit Euler: x1 = v1·dt, x2 = x1 + v2·dt.
    assert_eq!(p.position, g * dt * dt + g * 2.0 * dt * dt);
    assert_eq!(p.age, 1.0);

    let drag = EmitterDef::new("d")
        .shape(Shape::cone(0.0, 0.0))
        .rate(0.0)
        .speed(8.0, 0.0)
        .lifetime(10.0, 0.0)
        .burst(Burst {
            time: 0.0,
            count: 1,
            repeat: None,
            ..Default::default()
        })
        .field(Field::LinearDrag(2.0));
    let mut fx = instance(drag, 1);
    fx.update(0.0, &Inputs::default(), STILL);
    fx.update(0.25, &Inputs::default(), STILL);
    let v = fx.pool(0).velocity[0];
    assert_eq!(v, Vec3::new(0.0, 0.0, -8.0) * (-2.0f32 * 0.25).exp());

    fn push_up(params: Vec4, p: &mut FieldParticle<'_>, dt: f32) {
        p.velocity.y += params.x * dt + p.age * 0.0;
    }
    let custom = still(0.0)
        .burst(Burst {
            time: 0.0,
            count: 1,
            repeat: None,
            ..Default::default()
        })
        .field(Field::Custom(CustomField {
            name: "up",
            params: Vec4::new(3.0, 0.0, 0.0, 0.0),
            apply: push_up,
        }))
        .field(Field::LinearDrag(0.0));
    let mut fx = instance(custom, 1);
    fx.update(0.0, &Inputs::default(), STILL);
    fx.update(1.0, &Inputs::default(), STILL);
    assert_eq!(fx.pool(0).velocity[0], Vec3::new(0.0, 3.0, 0.0));
    assert_eq!(fx.pool(0).position[0], Vec3::new(0.0, 3.0, 0.0));

    // Dead particles go after the step.
    let short = still(0.0).lifetime(0.3, 0.0).burst(Burst {
        time: 0.0,
        count: 4,
        repeat: None,
        ..Default::default()
    });
    let mut fx = instance(short, 1);
    fx.update(0.0, &Inputs::default(), STILL);
    fx.update(0.2, &Inputs::default(), STILL);
    assert_eq!(fx.live(), 4);
    fx.update(0.1, &Inputs::default(), STILL);
    assert_eq!(fx.live(), 0, "age 0.3 >= lifetime 0.3");
}

// spec: SFX-011
#[test]
fn particles_inherit_a_share_of_the_emitters_velocity() {
    let e = still(10.0).inherit_velocity(0.5);
    let mut fx = instance(e, 1);
    fx.update(0.1, &Inputs::default(), at(0.0));
    assert_eq!(
        fx.pool(0).velocity[0],
        Vec3::ZERO,
        "first update: no velocity"
    );
    fx.update(0.1, &Inputs::default(), at(5.0));
    let last = fx.live() - 1;
    let v = fx.pool(0).velocity[last];
    assert!((v - Vec3::new(25.0, 0.0, 0.0)).length() < 1e-3, "{v}");
}

// spec: SFX-014, SFX-174
#[test]
fn a_batch_packs_the_documented_layout() {
    let e = still(0.0)
        .lifetime(2.0, 0.0)
        .speed(4.0, 0.0)
        .rotation(0.5, 0.5)
        .spin(1.0, 1.0)
        .size(Prop::curve(
            Input::ParticleAgeNorm,
            Curve::linear(&[(0.0, 1.0), (1.0, 3.0)]),
        ))
        .color(Prop::curve(
            Input::ParticleAgeNorm,
            Curve::linear(&[(0.0, Vec4::ONE), (1.0, Vec4::ZERO)]),
        ))
        .custom(
            "heat",
            Prop::curve(
                Input::Intensity,
                Curve::linear(&[(0.0, Vec4::ZERO), (1.0, Vec4::splat(2.0))]),
            ),
        )
        .burst(Burst {
            time: 0.0,
            count: 1,
            repeat: None,
            ..Default::default()
        });
    let mut fx = instance(e, 9);
    let inputs = Inputs {
        intensity: 0.5,
        ..Inputs::default()
    };
    fx.update(0.0, &inputs, STILL);
    fx.update(0.5, &inputs, STILL);
    let b = &fx.batches()[0];
    assert_eq!((b.count, b.custom, b.capacity), (1, 1, 10_000));
    assert_eq!(b.layout().stride_floats(), 20);
    assert_eq!(b.data.len(), 20);
    let p = b.particle(0);
    let seed = fx.pool(0).seed[0];
    assert_eq!(&p[0..4], &[0.0, 0.0, -2.0, 0.25]);
    assert_eq!(&p[4..8], &[0.0, 0.0, -4.0, 1.5]);
    assert_eq!(&p[8..12], &[0.75, 0.75, 0.75, 0.75]);
    assert_eq!(&p[12..15], &[1.0, 0.5, 2.0]);
    assert_eq!(p[15].to_bits(), seed);
    assert_eq!(&p[16..20], &[1.0, 1.0, 1.0, 1.0]);
    // SFX-174: the camera-facing square of side 1.5 reaches 1.5·√2/2 from its centre.
    let (lo, hi) = b.bounds.unwrap();
    let r = 1.5 * std::f32::consts::FRAC_1_SQRT_2;
    assert_eq!(lo, Vec3::new(0.0, 0.0, -2.0) - Vec3::splat(r));
    assert_eq!(hi, Vec3::new(0.0, 0.0, -2.0) + Vec3::splat(r));
    assert!(!b.unbounded);
}

// spec: SFX-015
#[test]
fn the_wesl_module_reads_the_layout() {
    let text = batch::wesl_module("FlameParticle", &["heat", "bad name"], "a::b::get");
    assert!(text.contains("import a::b::get;"));
    assert!(text.contains("struct FlameParticle {"));
    assert!(text.contains("    seed: u32,\n    heat: vec4<f32>,\n    bad_name: vec4<f32>,\n}"));
    assert!(text.contains("const FLAME_PARTICLE_STRIDE: u32 = 6u;"));
    assert!(text.contains("fn load_flame_particle(i: u32) -> FlameParticle {"));
    assert!(text.contains("    let v5 = get(i, 5u);"));
    assert!(text.contains(
        "return FlameParticle(v0.xyz, v0.w, v1.xyz, v1.w, v2, v3.x, v3.y, v3.z, bitcast<u32>(v3.w), v4, v5);"
    ));
}

// spec: SFX-016
#[test]
fn shapes_place_and_aim_their_particles() {
    let mut rng = Rng::new(3, 0);
    let half = 0.3f32;
    let cone = Shape::cone(half, 2.0);
    let sphere = Shape::sphere(4.0, true);
    let ball = Shape::sphere(4.0, false);
    for _ in 0..2_000 {
        let (p, d) = cone.sample(&mut rng);
        assert!(p.z == 0.0 && p.length() <= 2.0 + 1e-5);
        assert!((d.length() - 1.0).abs() < 1e-5);
        assert!(d.dot(-Vec3::Z) >= half.cos() - 1e-5);
        let (p, d) = sphere.sample(&mut rng);
        assert!((p.length() - 4.0).abs() < 1e-4 && (p.normalize() - d).length() < 1e-4);
        let (p, _) = ball.sample(&mut rng);
        assert!(p.length() <= 4.0 + 1e-4);
        let (p, d) = Shape::Point.sample(&mut rng);
        assert!(p == Vec3::ZERO && (d.length() - 1.0).abs() < 1e-5);
    }
    // The emitter frame turns the direction: -Z turned a quarter about Y points along -X.
    let e = EmitterDef::new("e")
        .shape(Shape::cone(0.0, 0.0))
        .offset(Vec3::new(0.0, 0.0, -1.0))
        .speed(1.0, 0.0)
        .lifetime(5.0, 0.0)
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count: 1,
            repeat: None,
            ..Default::default()
        });
    let mut fx = instance(e, 1);
    let turn = Affine3A::from_rotation_translation(
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        Vec3::new(0.0, 7.0, 0.0),
    );
    fx.update(0.0, &Inputs::default(), turn);
    let p = fx.pool(0).get(0);
    assert!((p.velocity - Vec3::new(-1.0, 0.0, 0.0)).length() < 1e-5);
    assert!((p.position - Vec3::new(-1.0, 7.0, 0.0)).length() < 1e-5);
}

fn sprayer(capacity: u32) -> EmitterDef {
    EmitterDef::new("s")
        .shape(Shape::sphere(1.0, false))
        .rate(Prop::curve(
            Input::Intensity,
            Curve::linear(&[(0.0, 10.0), (1.0, 3_000.0)]),
        ))
        .lifetime(0.4, 0.9)
        .speed(3.0, 0.5)
        .spin(-2.0, 2.0)
        .inherit_velocity(0.7)
        .capacity(capacity)
        .field(Field::Gravity(Vec3::new(0.0, -1.0, 0.0)))
        .field(Field::LinearDrag(0.3))
        .burst(Burst {
            time: 0.1,
            count: 40,
            repeat: Some(0.25),
            ..Default::default()
        })
}

fn steps() -> impl Strategy<Value = Vec<(f32, f32, f32)>> {
    prop::collection::vec((0.0f32..0.1, 0.0f32..1.0, -5.0f32..5.0), 1..40)
}

proptest! {
    // spec: SFX-009
    #[test]
    fn an_emitter_never_holds_more_than_its_capacity(capacity in 0u32..200, steps in steps()) {
        let mut fx = instance(sprayer(capacity), 5);
        for (dt, intensity, x) in steps {
            fx.update(dt, &Inputs { intensity, ..Inputs::default() }, at(x));
            prop_assert!(fx.live() <= capacity as usize);
            prop_assert_eq!(fx.batches()[0].count as usize, fx.live());
        }
    }

    // spec: SFX-012
    #[test]
    fn the_same_seed_and_updates_give_identical_batches(seed in any::<u64>(), steps in steps()) {
        let mut a = instance(sprayer(500), seed);
        let mut b = instance(sprayer(500), seed);
        for &(dt, intensity, x) in &steps {
            let inputs = Inputs { intensity, ..Inputs::default() };
            a.update(dt, &inputs, at(x));
            b.update(dt, &inputs, at(x));
            let bits = |fx: &EffectInstance| -> Vec<u32> {
                fx.batches()[0].data.iter().map(|f| f.to_bits()).collect()
            };
            prop_assert_eq!(bits(&a), bits(&b));
        }
    }

    // spec: SFX-013
    #[test]
    fn particles_keep_their_order(steps in steps()) {
        let mut fx = instance(sprayer(300), 11);
        let mut before: Vec<u32> = Vec::new();
        for (dt, intensity, x) in steps {
            fx.update(dt, &Inputs { intensity, ..Inputs::default() }, at(x));
            let now = fx.pool(0).seed.clone();
            let survivors: Vec<u32> = before.iter().copied().filter(|s| now.contains(s)).collect();
            prop_assert_eq!(&now[..survivors.len()], &survivors[..]);
            before = now;
        }
    }
}

// spec: SFX-012
#[test]
fn another_seed_gives_other_particles() {
    let mut a = instance(sprayer(500), 1);
    let mut b = instance(sprayer(500), 2);
    for _ in 0..10 {
        a.update(1.0 / 60.0, &Inputs::default(), STILL);
        b.update(1.0 / 60.0, &Inputs::default(), STILL);
    }
    assert_eq!(a.live(), b.live());
    assert_ne!(a.batches()[0].data, b.batches()[0].data);
    a.restart();
    let mut c = instance(sprayer(500), 1);
    a.update(0.1, &Inputs::default(), STILL);
    c.update(0.1, &Inputs::default(), STILL);
    // A restart is a fresh instance (compared by bits: a seed's bits may be a NaN pattern).
    let bits = |fx: &EffectInstance| -> Vec<u32> {
        fx.batches()[0].data.iter().map(|f| f.to_bits()).collect()
    };
    assert_eq!(bits(&a), bits(&c));
    assert_eq!(a.age(), c.age());
}

/// A flash is an update that changes the picture at once (SFX-101): the first one, the first
/// after a new definition, a burst that emits, an emitter going from no particle to some; a
/// steady stream is none, and a burst whose count rounds to nothing is none.
// spec: SFX-101
#[test]
fn an_update_flashes_on_a_start_a_burst_or_a_first_particle() {
    let dt = 0.1;
    let u = |fx: &mut EffectInstance| {
        fx.update(dt, &Inputs::default(), STILL);
        fx.flashed()
    };
    // A steady stream: only the start (spawn or restart) flashes.
    let mut fx = instance(still(100.0), 1);
    assert!(!fx.flashed(), "nothing before the first update");
    assert!(u(&mut fx), "the first update");
    assert_eq!([u(&mut fx), u(&mut fx), u(&mut fx)], [false; 3]);
    fx.restart();
    assert!(u(&mut fx), "a restart starts again");
    assert!(!u(&mut fx));
    // A new definition (kept particles) flashes once.
    let def = Arc::new(EffectDef::new("t").emitter(still(50.0)));
    assert!(fx.set_def(def));
    assert!(u(&mut fx), "the first update after set_def");
    assert!(!u(&mut fx));
    // A burst repeating every 0.3 s over a stream: each burst flashes.
    let e = still(100.0).burst(Burst {
        time: 0.25,
        count: 5,
        repeat: Some(0.3),
        ..Default::default()
    });
    let mut fx = instance(e, 1);
    let flashes: Vec<bool> = (0..8).map(|_| u(&mut fx)).collect();
    // Ages 0.1 .. 0.8: bursts at 0.25 (update 3), 0.55 (update 6).
    assert_eq!(
        flashes,
        [true, false, true, false, false, true, false, false]
    );
    // A burst whose count the LOD rounds to none.
    let e = EmitterDef::new("b")
        .rate(0.0)
        .lifetime(10.0, 0.0)
        .capacity(16)
        .burst(Burst {
            time: 0.15,
            count: 1,
            repeat: None,
            ..Default::default()
        });
    let mut fx = instance(e, 1);
    let low = Inputs {
        lod: 0.5,
        ..Inputs::default()
    };
    fx.update(dt, &low, STILL);
    fx.update(dt, &low, STILL);
    assert!(!fx.flashed(), "a burst of no particle");
    // A sparse stream of short particles: each first particle out of nothing flashes.
    let e = EmitterDef::new("s")
        .rate(5.0)
        .lifetime(0.05, 0.0)
        .capacity(16);
    let mut fx = instance(e, 1);
    let flashes: Vec<bool> = (0..6).map(|_| u(&mut fx)).collect();
    assert!(flashes[0]);
    assert!(
        flashes[1..].iter().filter(|f| **f).count() >= 2,
        "each lone particle out of nothing: {flashes:?}"
    );
}

/// The firings of `e` over `seconds` in 1/120 s steps: (the time, the particles born). Under
/// 10 s, before `still`'s first particles die and hide births in the live count.
fn firings(e: &EmitterDef, seed: u64, seconds: f32) -> Vec<(f32, usize)> {
    let mut fx = instance(e.clone(), seed);
    fx.update(0.0, &Inputs::default(), STILL);
    let mut out = Vec::new();
    if fx.live() > 0 {
        out.push((0.0, fx.live()));
    }
    let dt = 1.0 / 120.0;
    for step in 1..=(seconds / dt) as usize {
        let before = fx.live();
        fx.update(dt, &Inputs::default(), STILL);
        if fx.live() > before {
            // The newest particle's age says when in the step it fired.
            let t = step as f32 * dt - fx.pool(0).age[fx.live() - 1];
            out.push((t, fx.live() - before));
        }
    }
    out
}

fn jittered(repeat_jitter: f32, count_jitter: f32) -> EmitterDef {
    still(0.0).burst(Burst {
        time: 0.0,
        count: 20,
        repeat: Some(1.0),
        repeat_jitter,
        count_jitter,
    })
}

// spec: SFX-115
#[test]
fn a_bursts_repeats_come_late_at_random_once_per_interval() {
    let fired = firings(&jittered(0.8, 0.0), 3, 9.9);
    assert_eq!(fired.len(), 10, "one firing per interval: {fired:?}");
    for (n, (t, count)) in fired.iter().enumerate() {
        let n = n as f32;
        assert!(*t >= n - 1e-4 && *t < n + 0.8 + 1e-4, "firing {n} at {t}");
        assert_eq!(*count, 20);
    }
    // Off the beat, and not all by the same amount.
    let late: Vec<f32> = fired
        .iter()
        .enumerate()
        .map(|(n, (t, _))| t - n as f32)
        .collect();
    assert!(late.iter().any(|d| *d > 0.2), "{late:?}");
    let (lo, hi) = late
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), d| (a.min(*d), b.max(*d)));
    assert!(hi - lo > 0.2, "{late:?}");
    // Same seed: same firings; another seed: others.
    assert_eq!(fired, firings(&jittered(0.8, 0.0), 3, 9.9));
    assert_ne!(fired, firings(&jittered(0.8, 0.0), 4, 9.9));
}

// spec: SFX-115
#[test]
fn a_bursts_counts_vary_at_random_within_the_jitter() {
    let fired = firings(&jittered(0.0, 0.5), 3, 9.9);
    assert_eq!(fired.len(), 10, "{fired:?}");
    let counts: Vec<usize> = fired.iter().map(|(_, c)| *c).collect();
    // floor(20 · (1 ± 0.5)): 10..=30 (30 itself is not reached, h < 1).
    assert!(counts.iter().all(|c| (10..30).contains(c)), "{counts:?}");
    assert!(counts.iter().min() != counts.iter().max(), "{counts:?}");
    // On the beat without a repeat jitter.
    for (n, (t, _)) in fired.iter().enumerate() {
        assert!((t - n as f32).abs() < 1e-4, "firing {n} at {t}");
    }
}

// spec: SFX-115
#[test]
fn burst_jitter_draws_nothing_from_the_particles_generator() {
    // The particles' own random numbers come in the same order with or without the jitter.
    let mut plain = instance(jittered(0.0, 0.0), 9);
    let mut late = instance(jittered(0.9, 0.0), 9);
    for fx in [&mut plain, &mut late] {
        fx.update(0.0, &Inputs::default(), STILL);
        for _ in 0..240 {
            fx.update(1.0 / 60.0, &Inputs::default(), STILL);
        }
    }
    assert_eq!(plain.live(), late.live());
    assert_eq!(plain.pool(0).seed, late.pool(0).seed);
}

// spec: SFX-116
#[test]
fn a_particles_response_lies_within_the_jitter_and_is_one_without_it() {
    let mut seen = Vec::new();
    for seed in 0..256u32 {
        assert_eq!(
            simple_effects::field::response(seed, 0.0).to_bits(),
            1.0f32.to_bits()
        );
        let k = simple_effects::field::response(seed, 0.5);
        assert!((0.5..1.5).contains(&k), "seed {seed}: {k}");
        assert_eq!(k, simple_effects::field::response(seed, 0.5));
        // Clamped to 0..=1.
        assert!(simple_effects::field::response(seed, 3.0) >= 0.0);
        seen.push(k);
    }
    let (lo, hi) = seen
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), k| (a.min(*k), b.max(*k)));
    assert!(lo < 0.6 && hi > 1.4, "spread over the range: {lo}..{hi}");
}

fn falling(jitter: f32) -> EffectInstance {
    let e = still(100.0)
        .field(Field::Gravity(Vec3::new(0.0, -10.0, 0.0)))
        .field(Field::LinearDrag(0.5))
        .response_jitter(jitter);
    let mut fx = instance(e, 7);
    for _ in 0..30 {
        fx.update(1.0 / 60.0, &Inputs::default(), STILL);
    }
    fx
}

// spec: SFX-116
#[test]
fn each_particle_takes_the_force_fields_push_times_its_response() {
    let (plain, jittered) = (falling(0.0), falling(0.6));
    let (a, b) = (plain.pool(0), jittered.pool(0));
    assert_eq!(a.len(), b.len());
    // The same particles are born (the response draws from no generator)...
    assert_eq!(a.seed, b.seed);
    assert_eq!(a.age, b.age);
    // ...but fall at their own speeds, each about its response times the plain one's.
    let mut speeds = Vec::new();
    for i in 0..a.len() {
        if a.age[i] < 0.1 {
            continue;
        }
        let k = simple_effects::field::response(b.seed[i], 0.6);
        let ratio = b.velocity[i].y / a.velocity[i].y;
        assert!((ratio - k).abs() < 0.05 * k, "particle {i}: {ratio} vs {k}");
        speeds.push(b.velocity[i].y);
    }
    assert!(
        speeds.windows(2).any(|w| (w[0] - w[1]).abs() > 0.1),
        "{speeds:?}"
    );
}

// spec: SFX-116
#[test]
fn drag_alone_acts_on_every_particle_alike() {
    let run = |jitter: f32| {
        let e = EmitterDef::new("e")
            .shape(Shape::cone(0.0, 0.0))
            .rate(50.0)
            .speed(5.0, 0.0)
            .lifetime(10.0, 0.0)
            .capacity(1000)
            .field(Field::LinearDrag(1.5))
            .response_jitter(jitter);
        let mut fx = instance(e, 2);
        for _ in 0..40 {
            fx.update(1.0 / 60.0, &Inputs::default(), STILL);
        }
        let p = fx.pool(0);
        (p.position.clone(), p.velocity.clone())
    };
    let (p0, v0) = run(0.0);
    let (p1, v1) = run(0.9);
    let bits = |v: &[Vec3]| {
        v.iter()
            .map(|x| x.to_array().map(f32::to_bits))
            .collect::<Vec<_>>()
    };
    assert_eq!(bits(&p0), bits(&p1));
    assert_eq!(bits(&v0), bits(&v1));
}

// spec: SFX-117
#[test]
fn a_glow_waves_crest_sweeps_outward_and_around() {
    use simple_effects::GlowWave;
    let w = GlowWave {
        depth: 0.8,
        peak: 3.0,
        sharpness: 1.0,
        rate: 0.5,
        radial: 0.5,
        ..Default::default()
    };
    // Off: exactly 1.
    assert_eq!(
        GlowWave::default()
            .gain(Vec3::new(1.0, 2.0, 3.0), 4.0)
            .to_bits(),
        1.0f32.to_bits()
    );
    // Within (1 - depth)..=peak, crest at phase 0.5.
    let at = |r: f32, t: f32| w.gain(Vec3::new(r, 0.0, 0.0), t);
    for k in 0..50 {
        let g = at(k as f32 * 0.17, 1.3);
        assert!((0.2 - 1e-5..=3.0 + 1e-5).contains(&g), "{g}");
    }
    // The crest at r = 0, t = 1 (φ = 0.5) moves out at rate / radial = 1 unit/s, and the next
    // band (1 / radial = 2 units behind) arrives one 1 / rate = 2 s later.
    assert!((at(0.0, 1.0) - 3.0).abs() < 1e-4);
    assert!((at(1.0, 2.0) - 3.0).abs() < 1e-4);
    assert!((at(0.0, 3.0) - 3.0).abs() < 1e-4);
    assert!(at(0.0, 2.0) < 0.21);
    // Along the axis nothing changes.
    assert!((w.gain(Vec3::new(1.0, 0.0, 7.0), 1.5) - at(1.0, 1.5)).abs() < 1e-6);
    // Around: with turns the gain depends on the angle, not only the distance.
    let s = GlowWave {
        radial: 0.0,
        turns: 2.0,
        ..w
    };
    let (u, v) = Vec3::Z.any_orthonormal_pair();
    assert!(
        (s.gain(u, 0.3) - s.gain(-u, 0.3)).abs() < 1e-4,
        "two arms: half a turn apart"
    );
    assert!(
        (s.gain(u, 0.3) - s.gain(v, 0.3)).abs() > 0.5,
        "a quarter turn is out of step"
    );
}

fn waved(wave: simple_effects::GlowWave) -> EffectInstance {
    let mut e = EmitterDef::new("e")
        .shape(Shape::sphere(3.0, false))
        .rate(200.0)
        .speed(0.5, 0.3)
        .lifetime(5.0, 0.2)
        .capacity(1000);
    e.wave = wave;
    let mut fx = instance(e, 11);
    for _ in 0..60 {
        fx.update(1.0 / 60.0, &Inputs::default(), at(2.0));
    }
    fx
}

// spec: SFX-117
#[test]
fn a_glow_wave_scales_each_particles_colour_by_its_gain_and_nothing_else() {
    use simple_effects::GlowWave;
    let w = GlowWave {
        depth: 0.6,
        peak: 2.5,
        turns: 1.0,
        ..Default::default()
    };
    let (plain, wavy) = (waved(GlowWave::default()), waved(w));
    let (a, b) = (&plain.batches()[0], &wavy.batches()[0]);
    assert_eq!(a.count, b.count);
    let stride = a.layout().stride_floats();
    let mut gains = Vec::new();
    for i in 0..a.count as usize {
        let (pa, pb) = (a.particle(i), b.particle(i));
        // Everything but rgb as without the wave.
        for k in (0..stride).filter(|k| !(8..11).contains(k)) {
            assert_eq!(pa[k].to_bits(), pb[k].to_bits(), "particle {i} float {k}");
        }
        // The effect is at x = 2: the gain at the local position, at the instance's age.
        let local = Vec3::new(pa[0] - 2.0, pa[1], pa[2]);
        let g = w.gain(local, 1.0);
        for k in 8..11 {
            assert!(
                (pb[k] - pa[k] * g).abs() < 1e-4 * (1.0 + pa[k] * g),
                "particle {i}"
            );
        }
        gains.push(g);
    }
    assert!(
        gains.iter().any(|g| *g > 1.5) && gains.iter().any(|g| *g < 0.6),
        "{gains:?}"
    );
}

// spec: SFX-120
#[test]
fn a_palette_follows_its_formula_and_spreads_particles_by_seed() {
    use simple_effects::Palette;
    let p = Palette {
        amount: 1.0,
        ..Default::default()
    };
    // The rainbow: red at t = 0 is a + b = 1, its green and blue a third of a turn later.
    let c0 = p.at(0.0);
    assert!((c0.x - 1.0).abs() < 1e-6 && (c0.y - 0.25).abs() < 1e-5 && (c0.z - 0.25).abs() < 1e-5);
    let tau = std::f32::consts::TAU;
    let t = 0.37;
    let want = p.base
        + p.swing
            * Vec3::new(
                (tau * t).cos(),
                (tau * (t + 1.0 / 3.0)).cos(),
                (tau * (t + 2.0 / 3.0)).cos(),
            );
    assert!((p.at(t) - want).length() < 1e-5);
    // Seeds spread over [0, 1); age adds.
    let ts: Vec<f32> = (0..64).map(|s| p.t(s, 0.0)).collect();
    assert!(ts.iter().all(|t| (0.0..1.0).contains(t)));
    assert!(ts.iter().cloned().fold(f32::MAX, f32::min) < 0.2);
    assert!(ts.iter().cloned().fold(f32::MIN, f32::max) > 0.8);
    let aged = Palette {
        seed: 0.0,
        age: 2.0,
        ..p
    };
    assert_eq!(aged.t(9, 0.25), 0.5);
}

// spec: SFX-121
#[test]
fn a_blackbody_is_red_when_cool_white_at_6500_and_blue_when_hot() {
    use simple_effects::tint::blackbody;
    let w = blackbody(6500.0);
    assert!((w - Vec3::ONE).abs().max_element() < 1e-5, "{w}");
    let cool = blackbody(1500.0);
    assert_eq!(cool.x, 1.0);
    assert!(cool.y < 0.5 && cool.z < cool.y, "{cool}");
    let warm = blackbody(3000.0);
    assert!(
        warm.y > cool.y && warm.z > cool.z,
        "warmer is less red: {warm} {cool}"
    );
    let hot = blackbody(15000.0);
    assert_eq!(hot.z, 1.0);
    assert!(hot.x < hot.y && hot.y < 1.0, "{hot}");
    // Clamped, and finite everywhere.
    assert_eq!(blackbody(100.0), blackbody(500.0));
    assert_eq!(blackbody(1e9), blackbody(40000.0));
    assert_eq!(blackbody(f32::NAN), blackbody(6500.0));
    for k in [500.0, 800.0, 2000.0, 9000.0, 40000.0] {
        assert!(
            blackbody(k).is_finite() && blackbody(k).max_element() == 1.0,
            "{k}"
        );
    }
}

fn tinted(
    palette: simple_effects::Palette,
    blackbody: simple_effects::Blackbody,
) -> EffectInstance {
    let mut e = EmitterDef::new("e")
        .shape(Shape::sphere(1.0, false))
        .rate(120.0)
        .speed(0.5, 0.3)
        .lifetime(2.0, 0.2)
        .capacity(500)
        .color(Vec4::new(3.0, 1.5, 0.5, 0.8));
    e.palette = palette;
    e.blackbody = blackbody;
    let mut fx = instance(e, 5);
    for _ in 0..40 {
        fx.update(1.0 / 60.0, &Inputs::default(), STILL);
    }
    fx
}

// spec: SFX-120, SFX-121
#[test]
fn tints_take_the_hue_keep_the_peak_and_change_nothing_else() {
    use simple_effects::{Blackbody, Palette, tint};
    let plain = tinted(Palette::default(), Blackbody::default());
    let pal = Palette {
        amount: 1.0,
        ..Default::default()
    };
    let bb = Blackbody {
        amount: 0.5,
        temperature: Prop::Const(2000.0),
    };
    let both = tinted(pal, bb.clone());
    let (a, b) = (&plain.batches()[0], &both.batches()[0]);
    assert_eq!(a.count, b.count);
    let stride = a.layout().stride_floats();
    let mut hues = Vec::new();
    for i in 0..a.count as usize {
        let (pa, pb) = (a.particle(i), b.particle(i));
        for k in (0..stride).filter(|k| !(8..11).contains(k)) {
            assert_eq!(pa[k].to_bits(), pb[k].to_bits(), "particle {i} float {k}");
        }
        let rgb = Vec3::new(pa[8], pa[9], pa[10]);
        let seed = pa[15].to_bits();
        // Blackbody halfway, then all of the palette's hue: the palette's colour at the peak.
        let half = rgb.lerp(tint::blackbody(2000.0) * rgb.max_element(), 0.5);
        let hue = pal.at(pal.t(seed, pa[3]));
        let want = hue / hue.max_element() * half.max_element();
        let got = Vec3::new(pb[8], pb[9], pb[10]);
        assert!(
            (got - want).length() < 1e-4,
            "particle {i}: {got} vs {want}"
        );
        hues.push(got / got.max_element());
    }
    assert!(
        hues.windows(2).any(|w| (w[0] - w[1]).length() > 0.3),
        "particles differ in hue"
    );
}

// spec: SFX-123
#[test]
fn a_ribbons_segments_share_their_joints_and_face_the_eye() {
    use simple_effects::glam::Vec2;
    use simple_effects::ribbon::{corner, linked};
    let p = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(1.0, 0.2, 0.0),
        Vec3::new(2.0, 0.0, 0.5),
        Vec3::new(3.0, -0.4, 0.5),
        Vec3::new(9.0, 0.0, 0.0),
    ];
    let size = [0.2, 0.3, 0.4, 0.3, 0.2];
    let eye = Vec3::new(1.0, 1.0, 8.0);
    for x in [-0.5, 0.5] {
        for i in 0..2 {
            // The end of segment i is the start of segment i + 1.
            let end = corner(&p, &size, i, Vec2::new(x, 0.5), eye, 0.0).unwrap();
            let start = corner(&p, &size, i + 1, Vec2::new(x, -0.5), eye, 0.0).unwrap();
            assert_eq!(end, start, "joint {}", i + 1);
        }
    }
    // size wide, across the band and the eye.
    let a = corner(&p, &size, 1, Vec2::new(-0.5, -0.5), eye, 0.0).unwrap();
    let b = corner(&p, &size, 1, Vec2::new(0.5, -0.5), eye, 0.0).unwrap();
    assert!((a.distance(b) - 0.3).abs() < 1e-5);
    let across = (b - a).normalize();
    assert!(across.dot((p[2] - p[0]).normalize()).abs() < 1e-5);
    assert!(across.dot((eye - p[1]).normalize()).abs() < 1e-5);
    // The last particle has no segment; a long link breaks the band.
    assert!(corner(&p, &size, 4, Vec2::new(0.5, 0.5), eye, 0.0).is_none());
    assert!(linked(&p, 3, 0.0) && !linked(&p, 3, 2.0));
    assert!(corner(&p, &size, 3, Vec2::new(0.5, 0.5), eye, 2.0).is_none());
    // The particle before a break runs along its one joined neighbour.
    let a = corner(&p, &size, 2, Vec2::new(-0.5, 0.5), eye, 2.0).unwrap();
    let b = corner(&p, &size, 2, Vec2::new(0.5, 0.5), eye, 2.0).unwrap();
    assert!((b - a).normalize().dot((p[3] - p[2]).normalize()).abs() < 1e-5);
}

// spec: SFX-117
#[test]
fn a_waves_turns_are_whole_so_the_bands_have_no_seam() {
    use simple_effects::GlowWave;
    let w = |turns: f32| GlowWave {
        depth: 0.8,
        peak: 3.0,
        radial: 0.0,
        turns,
        ..Default::default()
    };
    let p = Vec3::new(0.7, -0.4, 0.0);
    assert_eq!(w(2.4).gain(p, 0.3), w(2.0).gain(p, 0.3));
    assert_eq!(w(2.5).gain(p, 0.3), w(2.0).gain(p, 0.3));
    // Just either side of θ = ±π the gain is continuous.
    let (u, v) = Vec3::Z.any_orthonormal_pair();
    let side = |s: f32| (-u + v * s).normalize();
    let a = w(3.0).gain(side(1e-3), 0.3);
    let b = w(3.0).gain(side(-1e-3), 0.3);
    assert!((a - b).abs() < 0.05, "{a} vs {b}");
}

// spec: SFX-136
#[test]
fn a_batchs_rows_unpack_every_particle_in_its_order() {
    use simple_effects::{EffectDef, EffectInstance, EmitterDef, Inputs, PARTICLE_COLUMNS};
    let def = EffectDef::new("rows").emitter(
        EmitterDef::new("e")
            .rate(120.0)
            .capacity(64)
            .custom("heat", Vec4::new(0.5, 1.0, 2.0, 3.0)),
    );
    let mut fx = EffectInstance::new(std::sync::Arc::new(def), 7);
    for _ in 0..20 {
        fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
    }
    let batch = &fx.batches()[0];
    let rows = batch.rows();
    assert_eq!(rows.len(), batch.count as usize);
    assert!(rows.len() > 5);
    for (i, r) in rows.iter().enumerate() {
        let p = batch.particle(i);
        assert_eq!(r.index, i);
        assert_eq!(r.position.to_array(), [p[0], p[1], p[2]]);
        assert_eq!(r.age_norm, p[3]);
        assert_eq!(r.velocity.to_array(), [p[4], p[5], p[6]]);
        assert_eq!(r.size, p[7]);
        assert_eq!(r.color, [p[8], p[9], p[10], p[11]]);
        assert_eq!((r.rotation, r.age, r.lifetime), (p[12], p[13], p[14]));
        assert_eq!(r.seed, p[15].to_bits());
        assert_eq!(r.custom, vec![[p[16], p[17], p[18], p[19]]]);
        assert_eq!(r.custom, vec![[0.5, 1.0, 2.0, 3.0]]);
        assert_eq!(r.column("speed"), Some(r.velocity.length()));
        assert_eq!(r.column("life"), Some(r.age_norm));
        assert_eq!(r.column("seed"), Some(r.seed as f32));
        assert_eq!(r.column("what"), None);
        for c in PARTICLE_COLUMNS {
            assert!(r.column(c).is_some(), "{c}");
        }
    }
    // The pool's order: oldest first.
    assert!(rows.windows(2).all(|w| w[0].age >= w[1].age));
}

// spec: SFX-139
#[test]
fn a_seek_is_the_effect_played_from_its_start_bit_for_bit() {
    use simple_effects::{EffectDef, EffectInstance, EmitterDef, Inputs, Timeline};
    let def = Arc::new(
        EffectDef::new("seek")
            .emitter(
                EmitterDef::new("a")
                    .rate(90.0)
                    .capacity(256)
                    .lifetime(0.7, 0.3),
            )
            .emitter(EmitterDef::new("b").rate(25.0).capacity(64).speed(3.0, 0.5)),
    );
    let inputs = Inputs::default();
    // A moving emitter: the transform is part of what is played again.
    let pose = |t: f32| Affine3A::from_translation(Vec3::new(2.0 * t.sin(), 0.0, -t));
    let played = |steps: u32| {
        let mut fx = EffectInstance::new(def.clone(), 5);
        for k in 1..=steps {
            // The step's time as the timeline computes it: k · dt.
            fx.update(1.0 / 60.0, &inputs, pose(k as f32 * (1.0 / 60.0)));
        }
        fx
    };
    let mut timeline = Timeline::new(EffectInstance::new(def.clone(), 5), 1.0 / 60.0, 10, 4);
    // Forward past the snapshots kept, back, between snapshots, to the start.
    for (seconds, steps) in [
        (1.0, 60),
        (0.25, 15),
        (0.5, 30),
        (0.1, 6),
        (0.0, 0),
        (1.5, 90),
    ] {
        let fx = timeline.seek(seconds, &inputs, pose);
        let want = played(steps);
        // By bits: a seed's bits can be a NaN pattern, which never equals itself.
        assert_eq!(batch_bits(&fx), batch_bits(&want), "at {seconds} s");
        assert_eq!(fx.age().to_bits(), want.age().to_bits(), "at {seconds} s");
    }
    assert_eq!(timeline.snapshots(), 4, "at most the limit");
    assert_eq!(timeline.steps(0.0249), 1);
    assert_eq!(timeline.steps(-3.0), 0);
}

/// Every batch's floats as bits, with its emitter and count.
fn batch_bits(fx: &simple_effects::EffectInstance) -> Vec<(usize, u32, Vec<u32>)> {
    fx.batches()
        .iter()
        .map(|b| {
            (
                b.emitter,
                b.count,
                b.data.iter().map(|x| x.to_bits()).collect(),
            )
        })
        .collect()
}

//! Prewarm (spec docs/spec.md SFX-227..SFX-230): an effect that starts as if it had already
//! played, bit for bit the run it stands for; what the prewarm leaves out; the handover of a
//! GPU emitter; the parameter, files and code.

use proptest::prelude::*;
use simple_effects::glam::{Affine3A, Quat, Vec3};
use simple_effects::gpu::{self, Spawn};
use simple_effects::{
    Bounds, Burst, Control, ControlTarget, Curve, EffectDef, EffectInstance, EffectSpawn,
    EmitterDef, EmitterEvents, Facing, Field, Input, Inputs, LightDef, LightSpread,
    MAX_PREWARM_STEPS, Obstacle, ObstacleResponse, PREWARM_STEP, Particle, ParticleBodies, Prop,
    Shape, Simulation, Space, SpawnOn, Strip, TriggerEvent, codegen, io, param, prewarm_steps,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const STEP: f32 = 1.0 / 60.0;

/// Somewhere that is not the origin, turned and scaled.
fn place() -> Affine3A {
    Affine3A::from_scale_rotation_translation(
        Vec3::splat(1.5),
        Quat::from_rotation_y(0.7),
        Vec3::new(2.0, 1.0, -3.0),
    )
}

fn inputs() -> Inputs {
    Inputs {
        intensity: 0.7,
        lod: 0.9,
        ..Inputs::default()
    }
}

/// A fountain-like emitter: a steady rate (more with the intensity) under gravity, drag and
/// noise, a first burst and a repeating one.
fn spray(name: &str) -> EmitterDef {
    EmitterDef::new(name)
        .shape(Shape::cone(0.4, 0.1))
        .rate(Prop::curve(
            Input::Intensity,
            Curve::linear(&[(0.0, 40.0), (1.0, 120.0)]),
        ))
        .capacity(600)
        .lifetime(1.6, 0.3)
        .speed(3.0, 0.4)
        .field(Field::Gravity(Vec3::new(0.0, -4.0, 0.0)))
        .field(Field::LinearDrag(0.4))
        .field(Field::Noise {
            strength: Prop::Const(0.8),
            frequency: 0.6,
            scroll: Vec3::new(0.0, 0.1, 0.0),
            seed: 5,
            bounds: Bounds::Everywhere,
        })
        .burst(Burst {
            time: 0.0,
            count: 12,
            ..Burst::default()
        })
        .burst(Burst {
            time: 0.35,
            count: 5,
            repeat: Some(0.4),
            ..Burst::default()
        })
}

/// An effect with a bit of everything an update keeps: the spray, a child spawning where its
/// particles die, an emitter in the effect's local space, a trail, and a smoothed light on the
/// spray's particles.
fn rich() -> EffectDef {
    let mut local = spray("local").capacity(300);
    local.space = Space::Local;
    let mut trail = EmitterDef::new("trail")
        .rate(0.0)
        .lifetime(1.0, 0.0)
        .capacity(32)
        .strip(Strip::Trail {
            length: 0.5,
            spacing: 0.05,
        });
    trail.appearance.facing = Facing::Ribbon { max_link: 0.0 };
    EffectDef::new("rich")
        .emitter(spray("spray"))
        .emitter(
            EmitterDef::new("puffs")
                .rate(0.0)
                .capacity(400)
                .lifetime(0.5, 0.2)
                .speed(0.3, 0.5)
                .trigger("spray", TriggerEvent::Death, 2),
        )
        .emitter(local)
        .emitter(trail)
        .light(LightDef {
            spread: LightSpread::Particles { emitter: 0 },
            smoothing: 0.2,
            ..LightDef::default()
        })
}

/// Everything an instance shows and keeps that a test can read, as bits: each batch's count
/// and floats, each pool's ages, places and velocities, the lights, the age.
fn bits(fx: &EffectInstance) -> Vec<Vec<u32>> {
    let f = |x: f32| x.to_bits();
    let v = |p: Vec3| [f(p.x), f(p.y), f(p.z)];
    let mut out = Vec::new();
    for (e, b) in fx.batches().iter().enumerate() {
        let mut row = vec![b.count];
        row.extend(b.data.iter().map(|x| x.to_bits()));
        let pool = fx.pool(e);
        for i in 0..pool.len() {
            row.push(f(pool.age[i]));
            row.push(f(pool.lifetime[i]));
            row.push(pool.seed[i]);
            row.extend(v(pool.position[i]));
            row.extend(v(pool.velocity[i]));
        }
        out.push(row);
    }
    out.push(
        fx.lights()
            .iter()
            .flat_map(|l| {
                let mut x = vec![f(l.intensity), f(l.range)];
                x.extend(v(l.position));
                x.extend(v(l.color));
                x
            })
            .collect(),
    );
    out.push(vec![f(fx.age())]);
    out
}

/// A fresh instance of `def` without its prewarm, played the `steps` a prewarm plays.
fn played(def: &EffectDef, seed: u64, steps: u32, inputs: &Inputs, at: Affine3A) -> EffectInstance {
    let mut plain = def.clone();
    plain.prewarm = 0.0;
    let mut fx = EffectInstance::new(Arc::new(plain), seed);
    for _ in 0..steps {
        fx.update(STEP, inputs, at);
    }
    fx
}

fn warm(def: &EffectDef, seed: u64) -> EffectInstance {
    EffectInstance::new(Arc::new(def.clone()), seed)
}

// spec: SFX-227
#[test]
fn a_prewarm_plays_sixtieths_of_a_second_up_to_ten_seconds() {
    assert_eq!(PREWARM_STEP, 1.0 / 60.0);
    assert_eq!(MAX_PREWARM_STEPS, 600);
    for (seconds, steps) in [
        (0.0, 0),
        (-0.0, 0),
        (-3.0, 0),
        (f32::NAN, 0),
        (f32::NEG_INFINITY, 0),
        (0.008, 0),
        (0.009, 1),
        (1.0 / 60.0, 1),
        (0.5, 30),
        (1.0, 60),
        (2.51, 151),
        (9.0, 540),
        (10.0, 600),
        (10.01, 600),
        (1e9, 600),
        (f32::INFINITY, 600),
    ] {
        assert_eq!(prewarm_steps(seconds), steps, "{seconds}");
        assert_eq!(
            EffectDef::new("t").prewarm(seconds).prewarm_steps(),
            steps,
            "{seconds}"
        );
        // A one-shot is not prewarmed.
        assert_eq!(
            EffectDef::new("t")
                .prewarm(seconds)
                .duration(2.0)
                .prewarm_steps(),
            0
        );
    }
    assert_eq!(EffectDef::new("t").prewarm, 0.0);
    assert_eq!(EffectDef::default().prewarm_steps(), 0);
}

proptest! {
    // spec: SFX-227
    #[test]
    fn the_steps_played_are_the_time_to_the_nearest_step(seconds in 0.0f32..10.0) {
        let n = prewarm_steps(seconds);
        prop_assert!((n as f32 * PREWARM_STEP - seconds).abs() <= 0.5 * PREWARM_STEP + 1e-5);
        prop_assert!(n <= MAX_PREWARM_STEPS);
    }
}

// spec: SFX-227
#[test]
fn a_prewarmed_instance_is_the_one_played_that_long_bit_for_bit() {
    let def = rich().prewarm(2.5);
    assert_eq!(def.prewarm_steps(), 150);
    for seed in [1, 9] {
        for dt in [0.0, STEP, 0.031] {
            let mut plain = played(&def, seed, 150, &inputs(), place());
            let mut fx = warm(&def, seed);
            assert_eq!(fx.live(), 0, "nothing before the first update");
            plain.update(dt, &inputs(), place());
            fx.update(dt, &inputs(), place());
            // Every emitter holds particles: the first frame is full.
            assert!(fx.live_of(0) > 100, "{}", fx.live_of(0));
            assert!(
                fx.live_of(1) > 10 && fx.live_of(2) > 100,
                "{} {}",
                fx.live_of(1),
                fx.live_of(2)
            );
            assert!(fx.batches()[3].count > 0, "the trail's joints");
            assert!(fx.lights()[0].intensity > 0.0);
            assert_eq!(bits(&fx), bits(&plain), "seed {seed}, dt {dt}");
            // And it goes on as that run, moving, with other inputs.
            for k in 1..=40 {
                let at = place() * Affine3A::from_translation(Vec3::new(0.05 * k as f32, 0.0, 0.0));
                let now = Inputs {
                    intensity: 0.3 + 0.01 * k as f32,
                    ..inputs()
                };
                let dt = STEP * (1.0 + (k % 3) as f32 * 0.5);
                plain.update(dt, &now, at);
                fx.update(dt, &now, at);
                assert_eq!(bits(&fx), bits(&plain), "seed {seed}, update {k}");
                assert_eq!(fx.events(), plain.events());
                assert_eq!(fx.flashed(), plain.flashed());
            }
        }
    }
    // Another seed is another start.
    let (mut a, mut b) = (warm(&def, 1), warm(&def, 2));
    a.update(0.0, &inputs(), place());
    b.update(0.0, &inputs(), place());
    assert_ne!(bits(&a), bits(&b));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    // spec: SFX-227, SFX-012
    #[test]
    fn any_prewarm_is_its_run_and_the_same_every_time(
        seconds in 0.0f32..1.5,
        dt in 0.0f32..0.05,
        seed in 0u64..1000,
        intensity in 0.0f32..1.0,
    ) {
        let def = EffectDef::new("p").emitter(spray("spray")).prewarm(seconds);
        let inputs = Inputs { intensity, ..Inputs::default() };
        let mut plain = played(&def, seed, prewarm_steps(seconds), &inputs, place());
        plain.update(dt, &inputs, place());
        let mut fx = warm(&def, seed);
        fx.update(dt, &inputs, place());
        prop_assert_eq!(bits(&fx), bits(&plain));
        let mut again = warm(&def, seed);
        again.update(dt, &inputs, place());
        // The same definition, seed, inputs and step: the same instance.
        prop_assert_eq!(bits(&again), bits(&fx));
    }
}

// spec: SFX-227
#[test]
fn without_a_prewarm_nothing_changes() {
    // 0, a negative time, a NaN, a time under half a step, and any time with a duration.
    let cases = [
        rich().prewarm(0.0),
        rich().prewarm(-2.0),
        rich().prewarm(f32::NAN),
        rich().prewarm(0.008),
        rich().prewarm(5.0).duration(3.0),
    ];
    for def in cases {
        let mut reference = def.clone();
        reference.prewarm = 0.0;
        let mut plain = EffectInstance::new(Arc::new(reference), 4);
        let mut fx = warm(&def, 4);
        for k in 0..90 {
            let dt = if k == 0 { 0.0 } else { STEP };
            plain.update(dt, &inputs(), place());
            fx.update(dt, &inputs(), place());
            assert_eq!(bits(&fx), bits(&plain), "prewarm {}", def.prewarm);
            assert_eq!(fx.events(), plain.events());
            assert_eq!(fx.flashed(), plain.flashed());
            assert_eq!(fx.age().to_bits(), fx.elapsed().to_bits());
        }
        assert_eq!(fx.live(), plain.live());
    }
    // A one-shot starts at its start: its first burst is all it holds.
    let one_shot = EffectDef::new("t")
        .emitter(spray("spray"))
        .prewarm(5.0)
        .duration(3.0);
    let mut fx = warm(&one_shot, 1);
    fx.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!((fx.live(), fx.age()), (12, 0.0));
}

// spec: SFX-227
#[test]
fn the_age_counts_the_prewarm_and_elapsed_the_updates() {
    // A burst within the prewarm, one that repeats, and a rate that follows the effect's age.
    let e = EmitterDef::new("e")
        .shape(Shape::cone(0.0, 0.0))
        .speed(0.0, 0.0)
        .lifetime(100.0, 0.0)
        .capacity(4096)
        .rate(Prop::curve(
            Input::NodeAge,
            Curve::linear(&[(0.0, 0.0), (1.0, 0.0), (1.001, 60.0), (10.0, 60.0)]),
        ))
        .burst(Burst {
            time: 0.5,
            count: 7,
            ..Burst::default()
        })
        .burst(Burst {
            time: 0.2,
            count: 100,
            repeat: Some(0.5),
            ..Burst::default()
        });
    let def = EffectDef::new("t").emitter(e).prewarm(1.0);
    let mut fx = warm(&def, 1);
    fx.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    // 60 steps of 1/60 s added up, as the run's age is.
    let mut age = 0.0f32;
    for _ in 0..60 {
        age += PREWARM_STEP;
    }
    assert_eq!(fx.age().to_bits(), age.to_bits());
    assert!((fx.age() - 1.0).abs() < 1e-5);
    assert_eq!(fx.elapsed(), 0.0);
    // The burst at 0.5 fired (once), the repeating one at 0.2 and 0.7; no rate yet.
    assert_eq!(fx.live(), 7 + 200);
    let oldest = fx.pool(0).age.iter().copied().fold(0.0f32, f32::max);
    assert!((oldest - 0.8).abs() < 1e-4, "{oldest}");
    assert!(fx.flashed());
    // 0.1 s on (age 1.1): the rate has set in; the repeat's next firing is at 1.2.
    for _ in 0..6 {
        fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    }
    assert!((fx.elapsed() - 0.1).abs() < 1e-6 && (fx.age() - 1.1).abs() < 1e-5);
    let rated = fx.live() - 207;
    assert!((4..=6).contains(&rated), "{rated}");
    for _ in 0..7 {
        fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    }
    assert!(
        fx.live() >= 307 + rated,
        "the repeat fired in its phase: {}",
        fx.live()
    );
    // A negative or non-finite step adds nothing to either.
    let (age, elapsed) = (fx.age(), fx.elapsed());
    fx.update(-1.0, &Inputs::default(), Affine3A::IDENTITY);
    fx.update(f32::NAN, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!((fx.age(), fx.elapsed()), (age, elapsed));
}

// spec: SFX-227
#[test]
fn a_prewarm_longer_than_ten_seconds_plays_ten() {
    let e = EmitterDef::new("e")
        .rate(20.0)
        .lifetime(30.0, 0.0)
        .capacity(1024);
    let def = EffectDef::new("t").emitter(e).prewarm(1000.0);
    let mut fx = warm(&def, 3);
    fx.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    let mut plain = played(&def, 3, 600, &Inputs::default(), Affine3A::IDENTITY);
    plain.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(bits(&fx), bits(&plain));
    assert!((fx.age() - 10.0).abs() < 1e-3, "{}", fx.age());
    assert!((199..=200).contains(&fx.live()), "{}", fx.live());
}

// spec: SFX-227
#[test]
fn a_fresh_start_prewarms_again_and_a_kept_instance_does_not() {
    let def = Arc::new(rich().prewarm(1.0));
    let mut fx = EffectInstance::new(def.clone(), 6);
    fx.update(STEP, &inputs(), place());
    let first = bits(&fx);
    let full = fx.live();
    assert!(full > 100);
    for _ in 0..30 {
        fx.update(STEP, &inputs(), place());
    }
    // A restart: the same start again.
    fx.restart();
    assert_eq!((fx.live(), fx.age(), fx.elapsed()), (0, 0.0, 0.0));
    fx.update(STEP, &inputs(), place());
    assert_eq!(bits(&fx), first);
    assert!(fx.flashed());
    // A definition that starts afresh (another capacity): prewarmed, by its own prewarm.
    let mut other = (*def).clone();
    other.emitters[0].capacity = 700;
    other.prewarm = 0.5;
    assert!(!fx.set_def(Arc::new(other.clone())));
    fx.update(0.0, &inputs(), place());
    let mut plain = played(&other, 6, 30, &inputs(), place());
    plain.update(0.0, &inputs(), place());
    assert_eq!(bits(&fx), bits(&plain));
    // A definition that keeps the particles: no prewarm, whatever it says.
    let mut kept = other.clone();
    kept.prewarm = 4.0;
    let (live, age, elapsed) = (fx.live(), fx.age(), fx.elapsed());
    assert!(fx.set_def(Arc::new(kept.clone())));
    fx.update(0.0, &inputs(), place());
    assert_eq!((fx.live(), fx.age(), fx.elapsed()), (live, age, elapsed));
    // Its next start plays the new one.
    fx.restart();
    fx.update(0.0, &inputs(), place());
    assert!((fx.age() - 4.0).abs() < 1e-4, "{}", fx.age());
    // An emitter switched off and on again starts from nothing, as ever.
    let mut off = kept.clone();
    off.emitters[0].enabled = false;
    assert!(fx.set_def(Arc::new(off)));
    fx.update(STEP, &inputs(), place());
    assert_eq!(fx.live_of(0), 0);
    assert!(fx.set_def(Arc::new(kept)));
    fx.update(STEP, &inputs(), place());
    assert!(fx.live_of(0) < 10, "{}", fx.live_of(0));
}

// spec: SFX-227
#[test]
fn a_control_can_set_the_prewarm() {
    let mut def = EffectDef::new("t").emitter(spray("spray")).control(
        Control::slider("warm", "Warm", (0.0, 10.0), 0.0)
            .target(ControlTarget::set("effect.prewarm")),
    );
    // At its default the control leaves the definition as it is.
    let mut fx = warm(&def, 2);
    fx.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!((fx.age(), fx.live()), (0.0, 12));
    param::set(&mut def, "control.warm", 1.5).unwrap();
    assert_eq!(def.prewarm, 0.0);
    let mut fx = warm(&def, 2);
    assert_eq!(fx.running().prewarm, 1.5);
    fx.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    assert!((fx.age() - 1.5).abs() < 1e-4 && fx.live() > 100);
}

/// An emitter that reports everything and spawns an effect at every event: a burst of 6 every
/// 0.25 s from 0.1 s on, living 0.2 s.
fn popper() -> EffectDef {
    let mut e = EmitterDef::new("pop")
        .rate(0.0)
        .lifetime(0.2, 0.0)
        .speed(1.0, 0.0)
        .burst(Burst {
            time: 0.1,
            count: 6,
            repeat: Some(0.25),
            ..Burst::default()
        });
    e.events = EmitterEvents {
        birth: true,
        death: true,
        burst: true,
    };
    e.spawn_effects = vec![
        EffectSpawn {
            on: SpawnOn::Death,
            effect: "puff".into(),
            every: 4,
            limit: 8,
        },
        EffectSpawn {
            on: SpawnOn::Burst,
            effect: "bang".into(),
            every: 1,
            limit: 8,
        },
    ];
    EffectDef::new("t").emitter(e)
}

// spec: SFX-228
#[test]
fn a_prewarm_reports_no_events_and_spawns_no_effects() {
    let def = popper().prewarm(1.0);
    // The run it stands for reported plenty within that second.
    let mut plain = EffectInstance::new(Arc::new(popper()), 8);
    let (mut events, mut spawns) = (0, 0);
    for _ in 0..60 {
        plain.update(STEP, &Inputs::default(), place());
        events += plain.events().len();
        spawns += plain.effect_spawns().len();
    }
    assert!(events >= 4 * 13 - 6 && spawns >= 8, "{events} {spawns}");
    // A first update of no time: the prewarm alone. Nothing is reported.
    let mut still = warm(&def, 8);
    still.update(0.0, &Inputs::default(), place());
    assert!((still.age() - 1.0).abs() < 1e-5);
    assert!(still.events().is_empty() && still.effect_spawns().is_empty());
    // A first update with time: what that update itself made, as the run's update did (the
    // rules' counts having gone on through the prewarm: the same requests, with their seeds).
    let mut fx = warm(&def, 8);
    let mut reported = 0;
    for _ in 0..40 {
        plain.update(STEP, &Inputs::default(), place());
        fx.update(STEP, &Inputs::default(), place());
        assert_eq!(fx.events(), plain.events());
        assert_eq!(fx.effect_spawns(), plain.effect_spawns());
        reported += fx.events().len() + fx.effect_spawns().len();
    }
    assert!(reported > 20, "{reported}");
}

/// Particles rising from a ball, pulled up, that an obstacle would move and bodies would hold.
fn rising() -> EmitterDef {
    EmitterDef::new("flames")
        .shape(Shape::sphere(0.3, false))
        .rate(200.0)
        .capacity(400)
        .lifetime(1.5, 0.0)
        .speed(0.3, 0.3)
        .field(Field::Gravity(Vec3::new(0.0, 3.0, 0.0)))
        .field(Field::Plane {
            point: Vec3::new(0.0, 1.0, 0.0),
            normal: Vec3::NEG_Y,
            restitution: 0.5,
            friction: 0.0,
            kill: false,
        })
}

// spec: SFX-228
#[test]
fn the_games_obstacles_do_not_act_in_a_prewarm() {
    let e = rising().obstacles(ObstacleResponse::default());
    let def = EffectDef::new("t").emitter(e).prewarm(1.0);
    let ball = [Obstacle::sphere(
        Vec3::new(0.0, 0.5, 0.0),
        0.4,
        Vec3::new(2.0, 0.0, 0.0),
    )];
    let mut fx = warm(&def, 5);
    fx.set_obstacles(&ball);
    fx.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    // The run without the obstacle.
    let mut free = played(&def, 5, 60, &Inputs::default(), Affine3A::IDENTITY);
    free.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(bits(&fx), bits(&free));
    // A run with it would have moved particles.
    let mut pushed = {
        let mut plain = def.clone();
        plain.prewarm = 0.0;
        EffectInstance::new(Arc::new(plain), 5)
    };
    pushed.set_obstacles(&ball);
    for _ in 0..60 {
        pushed.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    }
    assert_ne!(bits(&pushed)[0], bits(&free)[0]);
    // It stays set and acts from the first update with time on.
    assert_eq!(fx.obstacles(), &ball);
    free.set_obstacles(&ball);
    let before = bits(&fx);
    for _ in 0..10 {
        fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
        free.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
        assert_eq!(bits(&fx), bits(&free));
    }
    let mut unhindered = played(&def, 5, 60, &Inputs::default(), Affine3A::IDENTITY);
    for _ in 0..10 {
        unhindered.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    }
    assert_ne!(bits(&fx), before);
    assert_ne!(bits(&fx)[0], bits(&unhindered)[0], "the obstacle acts now");
    // A first update with time: the obstacle acts in that update's own step already, and only
    // there.
    let mut fx = warm(&def, 5);
    fx.set_obstacles(&ball);
    fx.update(0.05, &Inputs::default(), Affine3A::IDENTITY);
    let mut twin = played(&def, 5, 60, &Inputs::default(), Affine3A::IDENTITY);
    twin.set_obstacles(&ball);
    twin.update(0.05, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(bits(&fx), bits(&twin));
    let mut unhindered = played(&def, 5, 60, &Inputs::default(), Affine3A::IDENTITY);
    unhindered.update(0.05, &Inputs::default(), Affine3A::IDENTITY);
    assert_ne!(
        bits(&fx)[0],
        bits(&unhindered)[0],
        "it acts in the first update"
    );
}

// spec: SFX-228
#[test]
fn the_core_moves_body_particles_through_a_prewarm_and_then_hands_them_over() {
    let e = rising().bodies(ParticleBodies::default());
    let def = EffectDef::new("t").emitter(e).prewarm(1.0);
    let mut fx = warm(&def, 5);
    fx.set_bodies(true);
    fx.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    // The run with the core moving them (bodies off), its plane acting.
    let mut free = played(&def, 5, 60, &Inputs::default(), Affine3A::IDENTITY);
    free.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(bits(&fx), bits(&free));
    assert!(fx.bodies_on());
    let bodies = fx.bodies(0);
    assert_eq!(bodies.len(), fx.live());
    assert!(bodies.len() > 150);
    // They are where the prewarm left them: risen, none through the plane at y = 1.
    let top = bodies.iter().map(|b| b.position.y).fold(0.0f32, f32::max);
    assert!(top > 0.6 && top <= 1.0 + 1e-4, "{top}");
    assert_eq!(bodies[0].id, 0, "ids count from the instance's start");
    // From now on the caller moves them: a step changes their velocity, not their place.
    let at: Vec<Vec3> = bodies.iter().map(|b| b.position).collect();
    fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    let after = fx.bodies(0);
    for (b, p) in after.iter().zip(&at).take(100) {
        assert_eq!(b.position, *p);
    }
    // A first update with time: the prewarm's steps with the core moving them, then that
    // update with the caller holding them.
    let mut fx = warm(&def, 5);
    fx.set_bodies(true);
    fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    let mut twin = played(&def, 5, 60, &Inputs::default(), Affine3A::IDENTITY);
    twin.set_bodies(true);
    twin.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(bits(&fx), bits(&twin));
    let mut moved = played(&def, 5, 60, &Inputs::default(), Affine3A::IDENTITY);
    moved.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    assert_ne!(bits(&fx)[0], bits(&moved)[0], "held in the first update");
    // With bodies on from the start and no prewarm they would all still be in the ball (but
    // for the part of a step each moved when it was born).
    let mut held = {
        let mut plain = def.clone();
        plain.prewarm = 0.0;
        EffectInstance::new(Arc::new(plain), 5)
    };
    held.set_bodies(true);
    for _ in 0..60 {
        held.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    }
    assert!(
        held.bodies(0)
            .iter()
            .all(|b| b.position.length() <= 0.3 + 0.39 * STEP + 1e-4)
    );
}

/// The spray on the GPU (no field of it removes a particle, so its slots are its twin's
/// particles), prewarmed 1.2 s: 72 steps.
fn gpu_spray() -> EffectDef {
    EffectDef::new("g")
        .emitter(spray("spray").simulation(Simulation::Gpu))
        .prewarm(1.2)
}

fn particle_bits(p: &Particle) -> Vec<u32> {
    Spawn {
        slot: 0,
        particle: *p,
        replay: 0,
    }
    .floats()
    .iter()
    .map(|x| x.to_bits())
    .collect()
}

// spec: SFX-229
#[test]
fn a_steady_gpu_emitters_prewarm_is_handed_over_as_births_to_replay() {
    let def = gpu_spray();
    assert!(gpu::steady(&def.emitters[0]));
    let mut cpu = def.clone();
    cpu.emitters[0].simulation = Simulation::Cpu;
    cpu.prewarm = 0.0;
    for dt in [0.0, STEP] {
        // The CPU twin, step by step: each particle as it was at the end of the step it was
        // born in, and that step.
        let mut twin = warm(&cpu, 7);
        let mut births: BTreeMap<u32, (u32, Particle)> = BTreeMap::new();
        let mut age = 0.0f32;
        // The twin's age after each step: the time its fields read in it.
        let mut ages = vec![0.0f32];
        for k in 1..=72 {
            twin.update(STEP, &inputs(), place());
            age += STEP;
            ages.push(twin.age());
            let pool = twin.pool(0);
            for i in 0..pool.len() {
                births.entry(pool.seed[i]).or_insert((k, pool.get(i)));
            }
        }
        twin.update(dt, &inputs(), place());
        let held = twin.pool(0);
        assert!(held.len() > 100);

        let mut fx = warm(&def, 7);
        fx.set_gpu(true);
        assert!(fx.on_gpu(0) && fx.gpu_frame(0).is_none());
        fx.update(dt, &inputs(), place());
        let frame = fx.gpu_frame(0).expect("slots from the prewarm on");
        assert!(frame.reset);
        assert_eq!(frame.step.replay_dt, PREWARM_STEP);
        assert_eq!(frame.step.replay_time.to_bits(), age.to_bits());
        assert_eq!(
            (frame.step.dt, frame.step.spawns),
            (dt, frame.spawns.len() as u32)
        );
        // One record per particle the twin holds, and no other; no slot twice.
        assert_eq!(frame.spawns.len(), held.len());
        assert_eq!(frame.live as usize, held.len());
        let slots: BTreeSet<u32> = frame.spawns.iter().map(|s| s.slot).collect();
        assert_eq!(slots.len(), frame.spawns.len());
        let alive: BTreeMap<u32, Particle> = (0..held.len())
            .map(|i| (held.seed[i], held.get(i)))
            .collect();
        let (mut replayed, mut newborn) = (0, 0);
        let mut last = 0;
        for spawn in frame.spawns {
            let seed = spawn.particle.seed;
            assert!(
                alive.contains_key(&seed),
                "a record of a particle that is gone"
            );
            match births.get(&seed) {
                // Born in the prewarm: as it was born, with the steps it is still to be played.
                Some((k, born)) => {
                    assert_eq!(particle_bits(&spawn.particle), particle_bits(born));
                    assert_eq!(spawn.replay, 72 - k + 1, "born in step {k}");
                    assert_eq!(spawn.floats()[15], spawn.replay as f32);
                    // The steps the GPU plays it are the twin's steps after its birth, each
                    // at that step's time; the last ends the prewarm.
                    let (t, h) = (frame.step.replay_time, frame.step.replay_dt);
                    for j in 0..spawn.replay - 1 {
                        let at = gpu::replay_step_time(t, h, spawn.replay, j);
                        let twin_at = ages[(*k + 1 + j) as usize];
                        assert!((at - twin_at).abs() < 1e-5, "step {j}: {at} {twin_at}");
                    }
                    if spawn.replay > 1 {
                        let last = gpu::replay_step_time(t, h, spawn.replay, spawn.replay - 2);
                        assert_eq!(last.to_bits(), t.to_bits());
                    }
                    assert_eq!(newborn, 0, "the prewarm's records come first");
                    assert!(spawn.replay <= 72 && *k >= last, "in birth order");
                    last = *k;
                    replayed += 1;
                }
                // Born in the update itself: as the twin holds it, not replayed.
                None => {
                    assert_eq!(particle_bits(&spawn.particle), particle_bits(&alive[&seed]));
                    assert_eq!(spawn.replay, 0);
                    newborn += 1;
                }
            }
        }
        assert!(replayed > 100, "{replayed}");
        assert_eq!(newborn > 0, dt > 0.0);
        // Particles of every age up to the prewarm's: the oldest are to be played most.
        assert!(frame.spawns.iter().any(|s| s.replay > 60));
        assert!(frame.spawns.iter().any(|s| s.replay == 1));
        assert_eq!(fx.pool(0).len(), 0, "the core holds slots, not particles");
        assert_eq!(fx.age().to_bits(), twin.age().to_bits());
        assert_eq!(fx.elapsed(), dt);
        assert!(fx.flashed());
        // From then on a GPU emitter as any: no reset, nothing to replay, the update's births,
        // the slots freed as the twin's particles die.
        for k in 0..120 {
            twin.update(STEP, &inputs(), place());
            fx.update(STEP, &inputs(), place());
            let frame = fx.gpu_frame(0).unwrap();
            assert!(!frame.reset, "update {k}");
            assert_eq!((frame.step.replay_dt, frame.step.replay_time), (0.0, 0.0));
            assert!(frame.spawns.iter().all(|s| s.replay == 0));
            assert_eq!(fx.live(), twin.live(), "update {k}");
        }
    }
    // A restart replays again.
    let mut fx = warm(&def, 7);
    fx.set_gpu(true);
    fx.update(STEP, &inputs(), place());
    let first: Vec<Vec<u32>> = fx
        .gpu_frame(0)
        .unwrap()
        .spawns
        .iter()
        .map(spawn_bits)
        .collect();
    fx.update(STEP, &inputs(), place());
    fx.restart();
    fx.update(STEP, &inputs(), place());
    let frame = fx.gpu_frame(0).unwrap();
    assert!(frame.reset);
    let again: Vec<Vec<u32>> = frame.spawns.iter().map(spawn_bits).collect();
    assert_eq!(again, first);
    // Without a backend the emitter is prewarmed on the CPU like any other.
    let mut cpu = def.clone();
    cpu.emitters[0].simulation = Simulation::Cpu;
    let (mut fx, mut twin) = (warm(&def, 7), warm(&cpu, 7));
    fx.update(0.0, &inputs(), place());
    twin.update(0.0, &inputs(), place());
    assert_eq!(bits(&fx), bits(&twin));
}

// spec: SFX-229
#[test]
fn a_slot_taken_again_within_a_prewarm_hands_over_its_last_particle_only() {
    // Short lives in a small pool: every slot is taken many times within the prewarm.
    let e = EmitterDef::new("e")
        .simulation(Simulation::Gpu)
        .rate(60.0)
        .capacity(16)
        .lifetime(0.2, 0.0);
    let def = EffectDef::new("t").emitter(e).prewarm(2.0);
    let mut fx = warm(&def, 3);
    fx.set_gpu(true);
    fx.update(STEP, &Inputs::default(), Affine3A::IDENTITY);
    let frame = fx.gpu_frame(0).unwrap();
    assert_eq!(frame.spawns.len() as u32, frame.live);
    assert!((11..=13).contains(&frame.live), "{}", frame.live);
    let slots: BTreeSet<u32> = frame.spawns.iter().map(|s| s.slot).collect();
    assert_eq!(slots.len(), frame.spawns.len(), "no slot is written twice");
    // Only particles born in the last 0.2 s are left: at most 12 steps to play, and one
    // particle born in the update itself.
    assert!(
        frame.spawns.iter().all(|s| s.replay <= 12),
        "{:?}",
        frame.spawns
    );
    assert_eq!(frame.spawns.iter().filter(|s| s.replay == 0).count(), 1);
}

// spec: SFX-229
#[test]
fn a_gpu_emitter_that_is_not_steady_is_prewarmed_on_the_cpu_and_handed_over() {
    // Its size follows the effect's age: its tables change from step to step.
    let grows = spray("spray").simulation(Simulation::Gpu).size(Prop::curve(
        Input::NodeAge,
        Curve::linear(&[(0.0, 0.1), (5.0, 1.0)]),
    ));
    assert!(!gpu::steady(&grows));
    let mut animated = spray("spray").simulation(Simulation::Gpu);
    animated.animate.push(simple_effects::Animate {
        path: "fields[0].y".into(),
        value: Prop::curve(Input::NodeAge, Curve::linear(&[(0.0, -4.0), (5.0, -1.0)])),
    });
    assert!(!gpu::steady(&animated));
    for e in [grows, animated] {
        let def = EffectDef::new("g").emitter(e).prewarm(1.2);
        let mut cpu = def.clone();
        cpu.emitters[0].simulation = Simulation::Cpu;
        for dt in [0.0, STEP] {
            let mut twin = warm(&cpu, 7);
            let mut fx = warm(&def, 7);
            fx.set_gpu(true);
            twin.update(dt, &inputs(), place());
            fx.update(dt, &inputs(), place());
            let frame = fx.gpu_frame(0).expect("handed over");
            let pool = twin.pool(0);
            assert!(pool.len() > 100);
            assert!(frame.reset);
            assert_eq!((frame.step.replay_dt, frame.step.replay_time), (0.0, 0.0));
            assert_eq!(frame.spawns.len(), pool.len());
            assert_eq!(frame.live as usize, pool.len());
            // Particle `i` in slot `i`, as the twin holds it: aged and moved, nothing to replay.
            for (i, spawn) in frame.spawns.iter().enumerate() {
                let want = Spawn {
                    slot: i as u32,
                    particle: pool.get(i),
                    replay: 0,
                };
                assert_eq!(spawn_bits(spawn), spawn_bits(&want), "particle {i}");
            }
            assert!(frame.spawns.iter().any(|s| s.particle.age > 1.0));
            assert_eq!(fx.pool(0).len(), 0, "the slots hold them now");
            assert_eq!(fx.age().to_bits(), twin.age().to_bits());
            for k in 0..120 {
                twin.update(STEP, &inputs(), place());
                fx.update(STEP, &inputs(), place());
                assert!(!fx.gpu_frame(0).unwrap().reset, "update {k}");
                assert_eq!(fx.live(), twin.live(), "update {k}");
            }
        }
    }
}

fn spawn_bits(s: &Spawn) -> Vec<u32> {
    s.floats().iter().map(|x| x.to_bits()).collect()
}

fn sample() -> EffectDef {
    EffectDef::new("sample")
        .describe("A sample.")
        .emitter(spray("spray"))
}

// spec: SFX-230
#[test]
fn the_prewarm_is_a_parameter_with_its_explanation() {
    let mut def = sample();
    let list = param::params(&def);
    let at = list
        .iter()
        .position(|p| p.path == "effect.prewarm")
        .unwrap();
    assert_eq!(list[at - 1].path, "effect.duration");
    let p = &list[at];
    assert_eq!(
        p.kind,
        param::ParamKind::Float {
            min: 0.0,
            max: 10.0
        }
    );
    assert_eq!((p.value, p.structural, p.group), (0.0, false, "effect"));
    assert_eq!(p.title, "Prewarm");
    assert!(p.description.contains("already been playing") && p.unit.starts_with('s'));
    assert_eq!(param::set(&mut def, "effect.prewarm", 3.5), Ok(false));
    assert_eq!(def.prewarm, 3.5);
    assert_eq!(param::get(&def, "effect.prewarm"), Some(3.5));
    // A value past the slider's range is taken (the cap is on the steps).
    assert_eq!(param::set(&mut def, "effect.prewarm", 25.0), Ok(false));
    assert_eq!((def.prewarm, def.prewarm_steps()), (25.0, 600));
    // Refused: below 0, not finite. Nothing changes.
    for bad in [-0.5, f32::NAN, f32::INFINITY] {
        let before = def.clone();
        assert!(
            param::set(&mut def, "effect.prewarm", bad).is_err(),
            "{bad}"
        );
        assert_eq!(def, before);
    }
    assert_eq!(param::set(&mut def, "effect.prewarm", 0.0), Ok(false));
    assert_eq!(def, sample());
    // Validation names it.
    assert!(param::validate(&sample().prewarm(2.0)).is_ok());
    let errors = param::validate(&sample().prewarm(-1.0)).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|e| e.path == "effect.prewarm" && e.message.contains("negative")),
        "{errors:?}"
    );
    let errors = param::validate(&sample().prewarm(f32::NAN)).unwrap_err();
    assert!(errors.iter().any(|e| e.path == "effect.prewarm"));
}

// spec: SFX-230
#[test]
fn files_and_code_hold_a_prewarm_only_when_there_is_one() {
    // None: nothing written, and what is written reads back without one.
    let plain = sample();
    let text = io::to_ron(&plain).unwrap();
    assert!(!text.contains("prewarm"), "{text}");
    assert_eq!(io::from_ron(&text).unwrap().prewarm, 0.0);
    assert!(!codegen::to_rust(&plain).contains("prewarm"));
    // One: written and read.
    let warm = sample().prewarm(2.5);
    let text = io::to_ron(&warm).unwrap();
    assert!(text.contains("    prewarm: 2.5,\n"), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), warm);
    let rust = codegen::to_rust(&warm);
    assert!(rust.contains("        prewarm: 2.5,\n"), "{rust}");
    assert!(rust.contains("..Default::default()"));
    // A file from before the field reads as it did.
    let old = text.replace("    prewarm: 2.5,\n", "");
    assert_eq!(io::from_ron(&old).unwrap(), plain);
}

// spec: SFX-229
#[test]
fn a_replayed_step_reads_the_fields_at_its_own_time() {
    // Four steps to play of a quarter second each, the prewarm ending at 1 s: a record with
    // replay 5 plays them at 0.25, 0.5, 0.75 and 1 s.
    let times: Vec<f32> = (0..4)
        .map(|j| gpu::replay_step_time(1.0, 0.25, 5, j))
        .collect();
    assert_eq!(times, [0.25, 0.5, 0.75, 1.0]);
    // A particle born in the last step (replay 1) has none to play; the formula stays at the
    // prewarm's end for it, for a record that is not replayed and past the last step.
    assert_eq!(gpu::replay_step_time(1.0, 0.25, 1, 0), 1.0);
    assert_eq!(gpu::replay_step_time(1.0, 0.25, 0, 0), 1.0);
    assert_eq!(gpu::replay_step_time(1.0, 0.25, 5, 9), 1.0);
}

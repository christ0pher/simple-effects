//! SE24's orbit field: where a particle is after each step, at any step rate; its parameters,
//! explanations, files, Rust code and GPU numbers (spec docs/spec.md SFX-264..SFX-266).

use proptest::prelude::*;
use simple_effects::field::{orbit_basis, orbit_velocity};
use simple_effects::glam::{Affine3A, Quat, Vec3, Vec4};
use simple_effects::*;
use std::f32::consts::TAU;
use std::sync::Arc;

/// An emitter of one particle at `p` (local) flying at `speed` along the local `-Z`, living
/// long, under `fields`.
fn one(p: Vec3, speed: f32, fields: Vec<Field>) -> EmitterDef {
    let mut e = EmitterDef::new("one")
        .offset(p)
        .shape(Shape::cone(0.0, 0.0))
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count: 1,
            repeat: None,
            ..Default::default()
        })
        .speed(speed, 0.0)
        .lifetime(1000.0, 0.0)
        .capacity(1);
    e.fields = fields;
    e
}

/// The instance of `e` placed at `transform` (one update of 0 s: the particle born).
fn start(e: EmitterDef, transform: Affine3A) -> EffectInstance {
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), 1);
    fx.update(0.0, &Inputs::default(), transform);
    assert_eq!(fx.pool(0).len(), 1, "born");
    fx
}

/// `steps` updates of `dt` at `transform`.
fn run(fx: &mut EffectInstance, steps: usize, dt: f32, transform: Affine3A) {
    for _ in 0..steps {
        fx.update(dt, &Inputs::default(), transform);
    }
}

/// A point's distance from the line through `c` along the unit `a`, and its height along it.
fn polar(p: Vec3, c: Vec3, a: Vec3) -> (f32, f32) {
    let rel = p - c;
    let h = rel.dot(a);
    ((rel - a * h).length(), h)
}

/// An orbit of constant numbers.
fn orbit(center: Vec3, axis: Vec3, radius: f32, speed: f32, pull: f32) -> Field {
    Field::orbit(center, axis, radius, speed, pull)
}

// spec: SFX-264
#[test]
fn a_particle_on_the_circle_stays_on_it_and_turns_at_its_speed() {
    // A tilted axis off the origin, an effect turned and moved: the circle is in its frame.
    let axis = Vec3::new(0.3, 1.0, 0.2);
    let a_local = axis.normalize();
    let center = Vec3::new(0.4, 1.5, -0.3);
    let (u, _) = orbit_basis(a_local);
    let (radius, speed, dt) = (1.25, 2.5, 1.0 / 60.0);
    let transform = Affine3A::from_rotation_translation(
        Quat::from_rotation_z(0.4) * Quat::from_rotation_y(1.1),
        Vec3::new(3.0, -1.0, 2.0),
    );
    let c = transform.transform_point3(center);
    let a = transform.transform_vector3(a_local).normalize();
    for (band, speed) in [
        (None, speed),
        (Some((0.0, 0.0)), speed),
        (Some((-0.5, 0.5)), speed),
        // Clockwise seen from the axis's tip.
        (None, -speed),
    ] {
        let mut field = orbit(center, axis, radius, speed, 5.0);
        if let Field::Orbit { band: b, .. } = &mut field {
            *b = band;
        }
        let mut fx = start(one(center + u * radius, 0.0, vec![field]), transform);
        let mut last = fx.pool(0).position[0] - c;
        let mut turned = 0.0f32;
        for step in 0..600 {
            run(&mut fx, 1, dt, transform);
            let p = fx.pool(0).position[0];
            let (rho, h) = polar(p, c, a);
            assert!(
                (rho - radius).abs() < 1e-4 * radius,
                "{band:?} {step}: {rho}"
            );
            assert!(h.abs() < 1e-4, "{band:?} {step}: height {h}");
            // The angle turned this step, about the axis.
            let now = p - c;
            let (x, y) = (last.dot(now), a.dot(last.cross(now)));
            turned += y.atan2(x);
            last = now;
            // Its speed is the chord over the step.
            let chord = 2.0 * radius * (speed.abs() * dt / 2.0).sin() / dt;
            let v = fx.pool(0).velocity[0].length();
            assert!((v - chord).abs() < 1e-3 * chord, "{band:?}: {v} {chord}");
        }
        assert!((turned - speed * 10.0).abs() < 1e-3, "{band:?}: {turned}");
    }
}

/// One particle at distance `rho0` from the axis `+Y` and height `h0`, under an orbit of
/// radius 1 and `pull` with `band`, stepped at `rate` a second: its distance from the axis and
/// height after each of `times`.
fn converge(rho0: f32, h0: f32, pull: f32, band: Option<(f32, f32)>, rate: u32) -> Vec<(f32, f32)> {
    let mut field = orbit(Vec3::ZERO, Vec3::Y, 1.0, 3.0, pull);
    if let Field::Orbit { band: b, .. } = &mut field {
        *b = band;
    }
    let mut fx = start(
        one(Vec3::new(rho0, h0, 0.0), 0.0, vec![field]),
        Affine3A::IDENTITY,
    );
    let dt = 1.0 / rate as f32;
    let mut out = Vec::new();
    let mut done = 0;
    for t in [0.5, 1.0, 2.0] {
        let k = (t * rate as f32).round() as usize;
        run(&mut fx, k - done, dt, Affine3A::IDENTITY);
        done = k;
        out.push(polar(fx.pool(0).position[0], Vec3::ZERO, Vec3::Y));
    }
    out
}

// spec: SFX-264
#[test]
fn a_particle_off_the_circle_comes_to_it_with_the_time_constant_at_any_step_rate() {
    let pull = 2.0;
    for rate in [30, 60, 144] {
        // Outside and above the band, inside and below it.
        for (rho0, h0) in [(3.0, 0.7), (0.25, -0.9)] {
            let got = converge(rho0, h0, pull, Some((-0.1, 0.2)), rate);
            for (k, t) in [0.5f32, 1.0, 2.0].into_iter().enumerate() {
                let e = (-pull * t).exp();
                let rho = 1.0 + (rho0 - 1.0) * e;
                let hb = h0.clamp(-0.1, 0.2);
                let h = hb + (h0 - hb) * e;
                assert!(
                    (got[k].0 - rho).abs() < 1e-4,
                    "{rate} {t}: {} {rho}",
                    got[k].0
                );
                assert!((got[k].1 - h).abs() < 1e-4, "{rate} {t}: {} {h}", got[k].1);
            }
        }
    }
    // Pull 0: it keeps its distance (and, without a band, its height).
    for rate in [30, 144] {
        for (rho, h) in converge(2.5, 0.3, 0.0, None, rate) {
            assert!(
                (rho - 2.5).abs() < 1e-4 && (h - 0.3).abs() < 1e-5,
                "{rho} {h}"
            );
        }
    }
}

// spec: SFX-264
#[test]
fn far_away_a_particle_is_pulled_at_the_same_rate_and_bounds_limit_the_reach() {
    let pull = 1.5;
    let near = converge(2.0, 0.0, pull, None, 60);
    let far = converge(100.0, 0.0, pull, None, 60);
    for k in 0..3 {
        // The same share of the distance left at each time.
        let (n, f) = ((near[k].0 - 1.0) / 1.0, (far[k].0 - 1.0) / 99.0);
        assert!((n - f).abs() < 1e-4, "{n} {f}");
    }
    // Its first step's speed toward the circle grows with the distance.
    let dt = 1.0 / 60.0;
    let speed_in = |rho0: f32| {
        let v = orbit_velocity(
            Vec3::new(rho0, 0.0, 0.0),
            Vec3::ZERO,
            dt,
            (Vec3::ZERO, Vec3::Y),
            (1.0, 0.0, pull),
            None,
            0,
        );
        -v.x
    };
    let ratio = speed_in(100.0) / speed_in(2.0);
    assert!((ratio - 99.0).abs() < 1e-2, "{ratio}");
    // Outside its bounds it does nothing: the particle flies on.
    let mut field = orbit(Vec3::ZERO, Vec3::Y, 1.0, 3.0, pull);
    if let Field::Orbit { bounds, .. } = &mut field {
        *bounds = Bounds::Sphere {
            center: Vec3::ZERO,
            radius: 5.0,
        };
    }
    let mut fx = start(
        one(Vec3::new(6.0, 0.0, 0.0), 1.0, vec![field]),
        Affine3A::IDENTITY,
    );
    run(&mut fx, 60, dt, Affine3A::IDENTITY);
    let p = fx.pool(0).position[0];
    assert!((p - Vec3::new(6.0, 0.0, -1.0)).length() < 1e-4, "{p}");
    assert_eq!(fx.pool(0).velocity[0], Vec3::new(0.0, 0.0, -1.0));
}

// spec: SFX-264
#[test]
fn radius_and_heights_are_world_units_under_a_scaled_effect() {
    // An effect scaled by 2: its centre and axis are its own, the radius and the band are not
    // scaled.
    let transform = Affine3A::from_scale_rotation_translation(
        Vec3::splat(2.0),
        Quat::from_rotation_z(0.3),
        Vec3::new(1.0, 2.0, 0.0),
    );
    let mut field = orbit(Vec3::new(0.0, 0.5, 0.0), Vec3::Y, 1.5, 2.0, 3.0);
    if let Field::Orbit { band, .. } = &mut field {
        *band = Some((0.25, 0.25));
    }
    let mut fx = start(one(Vec3::new(0.3, 0.5, 0.0), 0.0, vec![field]), transform);
    run(&mut fx, 240, 1.0 / 60.0, transform);
    let c = transform.transform_point3(Vec3::new(0.0, 0.5, 0.0));
    let a = transform.transform_vector3(Vec3::Y).normalize();
    let (rho, h) = polar(fx.pool(0).position[0], c, a);
    assert!(
        (rho - 1.5).abs() < 1e-3 && (h - 0.25).abs() < 1e-3,
        "{rho} {h}"
    );
}

// spec: SFX-264
#[test]
fn without_a_band_the_motion_along_the_axis_is_the_particle_s_own() {
    // Axis `+Z`, the particle thrown along `-Z` and pulled back by gravity: its height is that
    // of the same particle without the orbit, while it circles.
    let dt = 1.0 / 60.0;
    let gravity = Field::Gravity(Vec3::new(0.0, 0.0, 2.0));
    let p0 = Vec3::new(0.8, 0.0, 0.0);
    let mut circling = start(
        one(
            p0,
            3.0,
            vec![gravity.clone(), orbit(Vec3::ZERO, Vec3::Z, 0.8, 4.0, 3.0)],
        ),
        Affine3A::IDENTITY,
    );
    let mut plain = start(one(p0, 3.0, vec![gravity]), Affine3A::IDENTITY);
    for _ in 0..120 {
        run(&mut circling, 1, dt, Affine3A::IDENTITY);
        run(&mut plain, 1, dt, Affine3A::IDENTITY);
        let (rho, h) = polar(circling.pool(0).position[0], Vec3::ZERO, Vec3::Z);
        assert!((h - plain.pool(0).position[0].z).abs() < 1e-5, "{h}");
        assert!((rho - 0.8).abs() < 1e-4, "{rho}");
    }
    // Thrown down the axis and pulled back: a helix that turned round.
    assert!(circling.pool(0).velocity[0].z > 0.0);
}

// spec: SFX-264
#[test]
fn the_field_sets_the_velocity_across_the_axis_and_later_fields_add_to_it() {
    let dt = 1.0 / 60.0;
    let p = Vec3::new(1.3, 0.4, -0.2);
    let args = ((Vec3::ZERO, Vec3::Y), (1.0, 2.0, 3.0));
    // What came before across the axis is gone; along it kept (without a band).
    let v1 = orbit_velocity(p, Vec3::new(5.0, 0.7, -3.0), dt, args.0, args.1, None, 7);
    let v2 = orbit_velocity(p, Vec3::new(-2.0, 0.7, 9.0), dt, args.0, args.1, None, 7);
    assert_eq!(v1, v2);
    assert_eq!(v1.y, 0.7);
    // With a band the part along the axis is the band's too.
    let b1 = orbit_velocity(
        p,
        Vec3::new(5.0, 0.7, -3.0),
        dt,
        args.0,
        args.1,
        Some((0.0, 0.1)),
        7,
    );
    let b2 = orbit_velocity(
        p,
        Vec3::new(1.0, -4.0, 2.0),
        dt,
        args.0,
        args.1,
        Some((0.0, 0.1)),
        7,
    );
    assert_eq!(b1, b2);
    // A band given high first is the same band.
    let b3 = orbit_velocity(p, Vec3::ZERO, dt, args.0, args.1, Some((0.1, 0.0)), 7);
    assert_eq!(b1, b3);
    // A NaN radius or pull reads as 0: onto the axis, or no pull; a NaN band end never panics.
    let on_axis = orbit_velocity(p, Vec3::ZERO, dt, args.0, (f32::NAN, 2.0, 1e9), None, 7);
    let at = p + on_axis * dt;
    assert!(Vec3::new(at.x, 0.0, at.z).length() < 1e-5, "{at}");
    let nan_pull = orbit_velocity(p, Vec3::ZERO, dt, args.0, (1.0, 2.0, f32::NAN), None, 7);
    let zero_pull = orbit_velocity(p, Vec3::ZERO, dt, args.0, (1.0, 2.0, 0.0), None, 7);
    assert_eq!(nan_pull, zero_pull);
    let _ = orbit_velocity(p, Vec3::ZERO, dt, args.0, args.1, Some((f32::NAN, 0.1)), 7);
    // No step, or no axis: the velocity as it is.
    let v = Vec3::new(1.0, 2.0, 3.0);
    assert_eq!(orbit_velocity(p, v, 0.0, args.0, args.1, None, 7), v);
    assert_eq!(orbit_velocity(p, v, f32::NAN, args.0, args.1, None, 7), v);
    assert_eq!(
        orbit_velocity(p, v, dt, (Vec3::ZERO, Vec3::ZERO), args.1, None, 7),
        v
    );
    // A later field adds: gravity after the orbit moves the particle by its step.
    let g = Vec3::new(0.0, -6.0, 0.0);
    let start_at = Vec3::new(1.0, 0.0, 0.0);
    let mut with = start(
        one(
            start_at,
            0.0,
            vec![orbit(Vec3::ZERO, Vec3::Y, 1.0, 2.0, 3.0), Field::Gravity(g)],
        ),
        Affine3A::IDENTITY,
    );
    let mut without = start(
        one(
            start_at,
            0.0,
            vec![orbit(Vec3::ZERO, Vec3::Y, 1.0, 2.0, 3.0)],
        ),
        Affine3A::IDENTITY,
    );
    run(&mut with, 1, dt, Affine3A::IDENTITY);
    run(&mut without, 1, dt, Affine3A::IDENTITY);
    let d = with.pool(0).velocity[0] - without.pool(0).velocity[0];
    assert!((d - g * dt).length() < 1e-6, "{d}");
    // Not a push: the particles' response does not scale it.
    let mut e = one(
        start_at,
        0.0,
        vec![orbit(Vec3::ZERO, Vec3::Y, 1.0, 2.0, 3.0)],
    );
    let still = start(e.clone(), Affine3A::IDENTITY);
    e.response_jitter = 1.0;
    let jittered = start(e, Affine3A::IDENTITY);
    let (mut a, mut b) = (still, jittered);
    run(&mut a, 30, dt, Affine3A::IDENTITY);
    run(&mut b, 30, dt, Affine3A::IDENTITY);
    assert_eq!(a.pool(0).position[0], b.pool(0).position[0]);
}

// spec: SFX-264
#[test]
fn on_the_axis_each_particle_takes_its_own_direction() {
    let dt = 1.0 / 60.0;
    let e = EmitterDef::new("spray")
        .shape(Shape::Point)
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count: 64,
            repeat: None,
            ..Default::default()
        })
        .speed(0.0, 0.0)
        .lifetime(100.0, 0.0)
        .capacity(64)
        .field(orbit(Vec3::ZERO, Vec3::Y, 1.0, 2.0, 3.0));
    let def = Arc::new(EffectDef::new("t").emitter(e));
    let mut fx = EffectInstance::new(def.clone(), 5);
    let mut again = EffectInstance::new(def, 5);
    fx.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    again.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    run(&mut fx, 180, dt, Affine3A::IDENTITY);
    run(&mut again, 180, dt, Affine3A::IDENTITY);
    let pool = fx.pool(0);
    assert_eq!(pool.len(), 64);
    let mut mean = Vec3::ZERO;
    for p in &pool.position {
        let (rho, h) = polar(*p, Vec3::ZERO, Vec3::Y);
        // 3 s at a pull of 3: e^-9 of the radius left.
        assert!((rho - 1.0).abs() < 1e-3 && h.abs() < 1e-6, "{rho} {h}");
        mean += *p / 64.0;
    }
    assert!(mean.length() < 0.4, "spread round the circle: {mean}");
    // From the seed alone: the same run bit for bit.
    let bits = |fx: &EffectInstance| {
        fx.pool(0)
            .position
            .iter()
            .flat_map(|p| p.to_array().map(f32::to_bits))
            .collect::<Vec<_>>()
    };
    assert_eq!(bits(&fx), bits(&again));
    // The direction on the axis is the seed's own: `cos φ·u + sin φ·w`, `φ` from its hash.
    for seed in [0u32, 9, 12345, u32::MAX] {
        let (u, w) = orbit_basis(Vec3::Y);
        let phi = TAU * beam::unit(rng::hash_u32(seed ^ field::ORBIT_SALT));
        let want = (u * phi.cos() + w * phi.sin()) * (1.0 - (-3.0f32 * dt).exp()) / dt;
        let got = orbit_velocity(
            Vec3::new(0.0, 0.3, 0.0),
            Vec3::ZERO,
            dt,
            (Vec3::ZERO, Vec3::Y),
            (1.0, 0.0, 3.0),
            None,
            seed,
        );
        assert!(
            (got - want).length() < 1e-4 * want.length(),
            "{seed}: {got} {want}"
        );
    }
    // The direction on the axis is the seed's own.
    let on_axis = |seed: u32| {
        orbit_velocity(
            Vec3::new(0.0, 0.3, 0.0),
            Vec3::ZERO,
            dt,
            (Vec3::ZERO, Vec3::Y),
            (1.0, 0.0, 3.0),
            None,
            seed,
        )
    };
    assert_eq!(on_axis(9), on_axis(9));
    assert!(on_axis(9).angle_between(on_axis(10)) > 1e-3);
}

// spec: SFX-264
#[test]
fn emitters_alike_hold_their_particles_at_the_same_places() {
    // A disc drawn by several emitters: same place, timing and orbit, nothing random in the
    // motion; their particles coincide bit for bit, with the effect moving.
    let e = |name: &str| {
        EmitterDef::new(name)
            .offset(Vec3::new(0.9, 1.2, 0.0))
            .shape(Shape::cone(0.0, 0.0))
            .rate(3.0)
            .speed(0.0, 0.0)
            .lifetime(2.2, 0.0)
            .capacity(16)
            .field(Field::Orbit {
                center: Vec3::new(0.0, 1.2, 0.0),
                axis: Vec3::Y,
                radius: Prop::Const(0.9),
                speed: Prop::Const(2.8),
                pull: 8.0,
                band: Some((0.0, 0.0)),
                bounds: Bounds::Everywhere,
            })
    };
    let mut fx = EffectInstance::new(
        Arc::new(EffectDef::new("t").emitter(e("core")).emitter(e("rim"))),
        3,
    );
    for k in 0..240 {
        let t = Affine3A::from_rotation_translation(
            Quat::from_rotation_y(0.01 * k as f32),
            Vec3::new(0.05 * k as f32, 0.0, 0.0),
        );
        fx.update(1.0 / 60.0, &Inputs::default(), t);
    }
    assert!(fx.pool(0).len() >= 6);
    assert_eq!(fx.pool(0).position, fx.pool(1).position);
}

// spec: SFX-264
#[test]
fn closed_motion_refuses_it_and_a_gpu_emitter_with_one_has_no_box() {
    let e = one(
        Vec3::X,
        0.0,
        vec![orbit(Vec3::ZERO, Vec3::Y, 1.0, 1.0, 1.0)],
    )
    .motion(Motion::Closed);
    assert_eq!(closed::unsupported(&e), [0]);
    assert!(!closed::is_closed(&e));
    assert!(gpu::Reach::of(&e, &[1.0]).is_none());
}

fn finite_vec() -> impl Strategy<Value = Vec3> {
    (-5.0f32..5.0, -5.0f32..5.0, -5.0f32..5.0).prop_map(|(x, y, z)| Vec3::new(x, y, z))
}

proptest! {
    // spec: SFX-264
    #[test]
    fn one_step_reaches_the_place_the_rule_names(
        p in finite_vec(),
        v in finite_vec(),
        center in finite_vec(),
        axis in finite_vec(),
        dt in (1.0f32 / 240.0)..0.1,
        radius in 0.0f32..4.0,
        speed in -10.0f32..10.0,
        pull in 0.0f32..20.0,
        band in proptest::option::of((-2.0f32..2.0, -2.0f32..2.0)),
        seed in any::<u32>(),
    ) {
        prop_assume!(axis.length() > 0.1);
        let out = orbit_velocity(p, v, dt, (center, axis), (radius, speed, pull), band, seed);
        prop_assert!(out.is_finite());
        let a = axis.normalize();
        let (rho0, h0) = polar(p, center, a);
        let (rho1, h1) = polar(p + out * dt, center, a);
        let e = (-pull * dt).exp();
        let tol = 1e-4 * (1.0 + p.length() + center.length() + v.length());
        prop_assert!((rho1 - (radius + (rho0 - radius) * e)).abs() < tol, "{rho1}");
        let h = match band {
            Some((x, y)) => {
                let hb = h0.clamp(x.min(y), x.max(y));
                hb + (h0 - hb) * e
            }
            None => h0 + v.dot(a) * dt,
        };
        prop_assert!((h1 - h).abs() < tol, "{h1} {h}");
        // The basis is at right angles.
        let (u, w) = orbit_basis(a);
        prop_assert!((u.length() - 1.0).abs() < 1e-5 && (w.length() - 1.0).abs() < 1e-5);
        prop_assert!(u.dot(a).abs() < 1e-5 && w.dot(a).abs() < 1e-5 && u.dot(w).abs() < 1e-5);
    }
}

/// An effect with an orbit of every option: a band, bounds, a speed over the particle's age.
fn orbiting() -> EffectDef {
    EffectDef::new("orbits")
        .emitter(
            EmitterDef::new("ring")
                .rate(10.0)
                .lifetime(2.0, 0.0)
                .capacity(32)
                .field(Field::Orbit {
                    center: Vec3::new(0.0, 1.0, 0.0),
                    axis: Vec3::new(0.0, 1.0, 0.25),
                    radius: Prop::Const(1.5),
                    speed: Prop::curve(
                        Input::ParticleAgeNorm,
                        Curve::linear(&[(0.0, 4.0), (1.0, 1.0)]),
                    ),
                    pull: 6.0,
                    band: Some((-0.25, 0.5)),
                    bounds: Bounds::Sphere {
                        center: Vec3::ZERO,
                        radius: 6.0,
                    },
                }),
        )
        .emitter(
            EmitterDef::new("helix")
                .rate(10.0)
                .lifetime(2.0, 0.0)
                .capacity(32)
                .field(orbit(Vec3::ZERO, Vec3::Y, 0.5, -3.0, 2.0)),
        )
}

// spec: SFX-265
#[test]
fn its_parameters_are_listed_explained_and_set() {
    let def = orbiting();
    let params = param::params(&def);
    let at = |path: &str| {
        params
            .iter()
            .find(|p| p.path == path)
            .unwrap_or_else(|| panic!("{path}"))
            .clone()
    };
    let orbit_kind = param::FIELDS.iter().position(|k| *k == "orbit").unwrap();
    assert_eq!(orbit_kind, 11);
    assert_eq!(param::FIELDS[10], "dust");
    assert_eq!(at("ring.fields[0].kind").value, 11.0);
    assert_eq!(at("ring.fields[0].center.y").value, 1.0);
    assert_eq!(at("ring.fields[0].axis.z").value, 0.25);
    assert_eq!(at("ring.fields[0].radius").value, 1.5);
    assert_eq!(at("ring.fields[0].radius").title, "Orbit radius");
    assert_eq!(at("ring.fields[0].speed.kind").value, 1.0);
    assert_eq!(at("helix.fields[0].speed").unit, "rad/s");
    assert_eq!(at("helix.fields[0].speed").value, -3.0);
    assert_eq!(at("ring.fields[0].pull").value, 6.0);
    assert_eq!(at("ring.fields[0].pull").unit, "1/s");
    assert_eq!(at("ring.fields[0].band").value, 1.0);
    assert_eq!(at("ring.fields[0].band.low").value, -0.25);
    assert_eq!(at("ring.fields[0].band.high").value, 0.5);
    assert_eq!(at("ring.fields[0].bounds.radius").value, 6.0);
    assert!(
        at("ring.fields[0].center.follow")
            .description
            .contains("target")
    );
    assert!(at("ring.fields[0].band").title.contains("band"));
    assert!(params.iter().all(|p| p.path != "helix.fields[0].band.low"));
    for path in [
        "ring.fields[0].center.x",
        "ring.fields[0].axis.y",
        "ring.fields[0].pull",
        "ring.fields[0].band",
        "ring.fields[0].band.low",
        "ring.fields[0].band.high",
        "helix.fields[0].radius",
        "helix.fields[0].speed",
    ] {
        let p = at(path);
        assert!(!p.description.is_empty() && p.title != "Value", "{path}");
    }
    assert!(at("ring.fields[0].kind").description.contains("orbit"));
    // Chosen, it starts from its defaults.
    let mut d = def.clone();
    param::set(&mut d, "helix.fields[0].kind", 0.0).unwrap();
    param::set(&mut d, "helix.fields[0].kind", 11.0).unwrap();
    assert_eq!(
        d.emitters[1].fields[0],
        Field::orbit(Vec3::ZERO, Vec3::Y, 1.0, 3.0, 4.0)
    );
    // The band switched on starts at (0, 0); its ends set; off again: none.
    param::set(&mut d, "helix.fields[0].band", 1.0).unwrap();
    assert!(matches!(
        d.emitters[1].fields[0],
        Field::Orbit {
            band: Some((0.0, 0.0)),
            ..
        }
    ));
    param::set(&mut d, "helix.fields[0].band.high", 0.75).unwrap();
    param::set(&mut d, "helix.fields[0].pull", -1.0).unwrap();
    assert!(matches!(
        d.emitters[1].fields[0],
        Field::Orbit { pull: 0.0, .. }
    ));
    param::set(&mut d, "helix.fields[0].pull", 9.0).unwrap();
    param::set(&mut d, "helix.fields[0].speed", -2.0).unwrap();
    assert!(matches!(
        &d.emitters[1].fields[0],
        Field::Orbit {
            band: Some((0.0, 0.75)),
            pull: 9.0,
            speed: Prop::Const(-2.0),
            ..
        }
    ));
    assert!(param::validate(&d).is_ok());
    param::set(&mut d, "helix.fields[0].band", 0.0).unwrap();
    assert!(matches!(
        d.emitters[1].fields[0],
        Field::Orbit { band: None, .. }
    ));
    // Its properties are curves the curve editor edits.
    let mut d = def.clone();
    let paths: Vec<String> = param::props_mut(&mut d)
        .into_iter()
        .map(|e| e.path)
        .collect();
    for p in ["ring.fields[0].radius", "ring.fields[0].speed"] {
        assert!(paths.iter().any(|q| q == p), "{p}");
    }
    // Its centre can follow a target (SFX-236).
    let mut d = def.clone();
    param::set(&mut d, "ring.fields[0].center.follow", 2.0).unwrap();
    assert_eq!(
        d.emitters[0].follow,
        [target::Follow {
            point: target::FollowPoint::FieldCenter(0),
            target: 1
        }]
    );
    assert!(param::validate(&d).is_ok());
    assert!(target::has(
        &d.emitters[0],
        target::FollowPoint::FieldCenter(0)
    ));
}

// spec: SFX-265
#[test]
fn its_file_leaves_out_what_is_not_set_and_reads_back() {
    let def = orbiting();
    let text = io::to_ron(&def).unwrap();
    assert_eq!(io::from_ron(&text).unwrap(), def);
    assert!(text.contains("Orbit("));
    assert!(text.contains("band: Some((-0.25, 0.5))"), "{text}");
    // The helix has neither band nor bounds in the file.
    let helix = io::emitter_to_ron(&def.emitters[1]).unwrap();
    assert!(
        !helix.contains("band") && !helix.contains("bounds"),
        "{helix}"
    );
    assert!(
        helix.contains("Orbit(") && helix.contains("pull: 2.0,"),
        "{helix}"
    );
    assert_eq!(io::emitter_from_ron(&helix).unwrap(), def.emitters[1]);
}

/// The checked-in snippet of [`orbiting`], written by `codegen::to_rust`. Regenerate it with
/// `SIMPLE_EFFECTS_BLESS=1`.
const SNIPPET: &str = include_str!("snippets/orbit.rs.txt");
const SNIPPET_PATH: &str = "tests/it/snippets/orbit.rs.txt";

#[allow(clippy::approx_constant)]
mod snippet {
    #[allow(unused_imports)]
    use simple_effects::glam::{Vec3, Vec4};
    use simple_effects::*;
    include!("snippets/orbit.rs.txt");
}

// spec: SFX-265
#[test]
fn its_rust_code_builds_the_same_definition() {
    let def = orbiting();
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
    assert!(text.contains("Field::Orbit {"));
    assert!(text.contains("band: Some((-0.25, 0.5)),"));
    assert!(text.contains("band: None,"));
    assert_eq!(snippet::def(), def);
}

// spec: SFX-266
#[test]
fn on_the_gpu_its_numbers_and_rows_are_in_the_field_frame() {
    let at =
        Affine3A::from_rotation_translation(Quat::from_rotation_x(0.5), Vec3::new(0.0, 0.0, 5.0));
    let mut def = orbiting();
    def.emitters[0].simulation = Simulation::Gpu;
    def.emitters[1].simulation = Simulation::Gpu;
    def.emitters[1].fields.insert(0, Field::Gravity(Vec3::Y));
    assert!(gpu::unsupported(&def, 0).is_empty());
    assert!(gpu::effective(&def, 0) && gpu::effective(&def, 1));
    let mut fx = EffectInstance::new(Arc::new(def), 1);
    fx.set_gpu(true);
    fx.update(1.0 / 60.0, &Inputs::default(), at);
    let frame = fx.gpu_frame(0).unwrap();
    let f = &frame.step.fields[0];
    assert_eq!(f.kind, gpu::FIELD_ORBIT);
    assert_eq!(gpu::FIELD_ORBIT, 10);
    assert_eq!(
        f.a,
        at.transform_point3(Vec3::new(0.0, 1.0, 0.0)).extend(6.0)
    );
    assert_eq!(
        f.b,
        at.transform_vector3(Vec3::new(0.0, 1.0, 0.25)).extend(0.0)
    );
    assert_eq!((f.c, f.flag), (Vec4::new(-0.25, 0.5, 0.0, 0.0), 1));
    assert_eq!((f.bounds, f.bounds_a), (1, Vec4::new(0.0, 0.0, 0.0, 6.0)));
    // Its rows after size and colour: the radius, then the speed over the particle's age.
    assert_eq!(f.row, 5);
    let (kind, radius) = gpu::row(frame.tables, 5);
    assert_eq!((kind, radius[0]), (gpu::ROW_CONST, 1.5));
    let (kind, speed) = gpu::row(frame.tables, 6);
    assert_eq!((kind, speed[0], speed[127]), (gpu::ROW_AGE, 4.0, 1.0));
    assert_eq!(frame.tables.len(), 7 * gpu::ROW_FLOATS);
    // Without a band: flag 0; after a gravity its rows are the first.
    let frame = fx.gpu_frame(1).unwrap();
    let f = &frame.step.fields[1];
    assert_eq!(
        (f.kind, f.flag, f.c, f.row, f.bounds),
        (10, 0, Vec4::ZERO, 5, 0)
    );
    assert_eq!(f.a.w, 2.0);
}

//! SE2's emitters and fields against transcriptions of alchemy's (spec simple_effects.md
//! SFX-098): the C++ of src/alchemy/alchemy_emitters.cpp and alchemy_fields.cpp written out
//! as plain Rust (the x87 casts dropped), fed the same numbers. Alchemy's generator is
//! unseeded and its output is not bit-exact, so the emitters are compared by their bounds and
//! distributions, the fields by their maths.

use simple_effects::field::{approach, approach_blend, distance_fraction, jitter_target};
use simple_effects::glam::{Affine3A, Quat, Vec3};
use simple_effects::*;
use std::f32::consts::{FRAC_PI_2, TAU};

const DEG: f32 = 0.017_453_292;

/// alchemy_emitters.cpp `SpreadDirection`: around +Y.
fn spread_direction(azimuth: f32, spread: f32) -> Vec3 {
    Vec3::new(
        azimuth.cos() * spread.sin(),
        spread.cos(),
        -(azimuth.sin() * spread.sin()),
    )
}

/// `FxConeEmitter::EmitParticle` with the draws `u`: position and velocity.
fn retail_cone(
    u: [f32; 3],
    min_r: f32,
    max_r: f32,
    min_deg: f32,
    max_deg: f32,
    pressure: f32,
) -> (Vec3, Vec3) {
    let (min_sp, range_sp) = (min_deg * DEG, max_deg * DEG - min_deg * DEG);
    let dir = spread_direction(u[0] * TAU, u[1] * range_sp + min_sp);
    let r = u[2] * (max_r - min_r) + min_r;
    (dir * r, dir * pressure)
}

/// `FxCubeEmitter::EmitParticle`'s position with the draws `u` (height, width, depth).
fn retail_cube(u: [f32; 3], w: f32, h: f32, d: f32) -> Vec3 {
    Vec3::new(
        (u[1] - 0.5) * w * 2.0,
        (u[0] - 0.5) * h * 2.0,
        (u[2] - 0.5) * d * 2.0,
    )
}

/// `FxSphereEmitter::EmitParticle` with the draws `u` (y, x, z, radius).
fn retail_sphere(u: [f32; 4], min_r: f32, max_r: f32) -> (Vec3, Vec3) {
    let dir = Vec3::new((u[1] - 0.5) * 2.0, (u[0] - 0.5) * 2.0, (u[2] - 0.5) * 2.0).normalize();
    (dir * (u[3] * (max_r - min_r) + min_r), dir)
}

/// alchemy's +Y axis turned onto ours, -Z.
fn y_to_neg_z(v: Vec3) -> Vec3 {
    Quat::from_rotation_arc(Vec3::Y, Vec3::NEG_Z) * v
}

fn draws<const N: usize>(rng: &mut Rng) -> [f32; N] {
    std::array::from_fn(|_| rng.next_f32())
}

fn quantiles(mut xs: Vec<f32>) -> [f32; 9] {
    xs.sort_by(f32::total_cmp);
    std::array::from_fn(|k| xs[(k + 1) * xs.len() / 10])
}

fn same_distribution(a: Vec<f32>, b: Vec<f32>, tol: f32) {
    let (qa, qb) = (quantiles(a), quantiles(b));
    for k in 0..9 {
        assert!(
            (qa[k] - qb[k]).abs() < tol,
            "decile {}: {} vs {}",
            k + 1,
            qa[k],
            qb[k]
        );
    }
}

// spec: SFX-098
#[test]
fn alchemy_cone_maps_to_a_linear_cone_of_start_distances() {
    let (min_r, max_r, min_deg, max_deg) = (0.5, 2.0, 10.0, 40.0);
    let ours = Shape::Cone {
        half_angle: max_deg * DEG,
        radius: 0.0,
        inner_angle: min_deg * DEG,
        min_distance: min_r,
        max_distance: max_r,
        sampling: Sampling::Linear,
    };
    let n = 20_000;
    let mut rng = Rng::new(1, 0);
    let mut theirs = Vec::new();
    let mut mine = Vec::new();
    for _ in 0..n {
        let (p, v) = retail_cone(draws(&mut rng), min_r, max_r, min_deg, max_deg, 1.0);
        let (p, v) = (y_to_neg_z(p), y_to_neg_z(v));
        // Every retail particle is one of ours: in the angles, at the distances, outward.
        let a = (-v.z).acos();
        assert!(a >= min_deg * DEG - 1e-4 && a <= max_deg * DEG + 1e-4);
        assert!((min_r - 1e-4..=max_r + 1e-4).contains(&p.length()));
        theirs.push((a, p.length()));
        let (q, d) = ours.sample(&mut rng);
        mine.push(((-d.z).acos(), q.length()));
    }
    same_distribution(
        theirs.iter().map(|x| x.0).collect(),
        mine.iter().map(|x| x.0).collect(),
        0.01,
    );
    same_distribution(
        theirs.iter().map(|x| x.1).collect(),
        mine.iter().map(|x| x.1).collect(),
        0.03,
    );
}

// spec: SFX-098
#[test]
fn alchemy_cube_maps_to_a_box_of_half_extents_turned_onto_minus_z() {
    // Width, Height and Depth are half extents along alchemy's x, y (the spread's axis) and z;
    // turned from +Y to -Z, Height lies along our z and Depth along our y: (W, D, H).
    let (w, h, d) = (5.0, 2.0, 1.0);
    let ours = Shape::Box {
        half_extents: Vec3::new(w, d, h),
        surface: false,
        aim: Aim::Cone {
            min_angle: 0.0,
            max_angle: 15.0 * DEG,
            sampling: Sampling::Linear,
        },
    };
    let mut rng = Rng::new(2, 0);
    let (mut theirs, mut mine) = (Vec::new(), Vec::new());
    for _ in 0..20_000 {
        let p = retail_cube(draws(&mut rng), w, h, d);
        assert!(
            p.abs().cmple(Vec3::new(w, h, d)).all(),
            "Width is a half extent"
        );
        theirs.push(y_to_neg_z(p));
        mine.push(ours.sample(&mut rng).0);
    }
    for axis in 0..3 {
        same_distribution(
            theirs.iter().map(|p| p[axis]).collect(),
            mine.iter().map(|p| p[axis]).collect(),
            0.15,
        );
    }
}

// spec: SFX-098
#[test]
fn alchemy_sphere_maps_to_a_linear_shell() {
    let ours = Shape::Sphere {
        radius: 3.0,
        surface: false,
        inner_radius: 1.0,
        sampling: Sampling::Linear,
    };
    let mut rng = Rng::new(3, 0);
    let (mut r_theirs, mut r_mine, mut z_theirs, mut z_mine) = (vec![], vec![], vec![], vec![]);
    for _ in 0..20_000 {
        let (p, dir) = retail_sphere(draws(&mut rng), 1.0, 3.0);
        r_theirs.push(p.length());
        // The cube's corners make the direction's components non-uniform.
        z_theirs.push(dir.z);
        let (q, d) = ours.sample(&mut rng);
        r_mine.push(q.length());
        z_mine.push(d.z);
    }
    same_distribution(r_theirs, r_mine, 0.04);
    same_distribution(z_theirs, z_mine, 0.02);
}

/// One field step of ours on one particle at `p` with `v`.
fn ours(field: Field, p: Vec3, v: Vec3, dt: f32) -> Vec3 {
    // The core's field step in isolation: an emitter of one still particle at `p`, its velocity
    // set before the step through a custom field that runs first.
    fn set(params: simple_effects::glam::Vec4, particle: &mut FieldParticle<'_>, _dt: f32) {
        *particle.velocity = params.truncate();
    }
    let def = EffectDef::new("t").emitter(
        EmitterDef::new("e")
            .offset(p)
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
                apply: set,
            }))
            .field(field),
    );
    let mut fx = EffectInstance::new(std::sync::Arc::new(def), 1);
    fx.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    fx.update(dt, &Inputs::default(), Affine3A::IDENTITY);
    fx.pool(0).velocity[0]
}

fn close(a: Vec3, b: Vec3) -> bool {
    (a - b).length() <= 1e-5 * (1.0 + b.length())
}

// spec: SFX-098
#[test]
fn alchemy_gravity_is_gravity() {
    // FxGravityField: Gravity_ = Eval · Dt; cache = rotate((0, -Gravity_, 0)); vel += cache.
    let (g, dt, v) = (9.8, 0.02, Vec3::new(1.0, 2.0, 3.0));
    let retail = v + Vec3::new(0.0, -(g * dt), 0.0);
    assert!(close(
        ours(Field::Gravity(Vec3::new(0.0, -g, 0.0)), Vec3::ZERO, v, dt),
        retail
    ));
}

// spec: SFX-098
#[test]
fn alchemy_air_is_air_at_four_times_the_approach() {
    // FxAirField: Blend = min(Dt · Approach · 4, 1); cache = rotate((0, Magnitude, 0));
    // vel = (cache - vel) · Blend + vel.
    for (approach_retail, magnitude, dt) in [(1.0, 1.0, 0.016), (0.3, -4.0, 0.05), (2.0, 7.0, 0.5)]
    {
        let v = Vec3::new(3.0, -1.0, 0.5);
        let blend = (dt * approach_retail * 4.0f32).min(1.0);
        let cache = Vec3::new(0.0, magnitude, 0.0);
        let retail = (cache - v) * blend + v;
        let air = Field::Air {
            wind: cache,
            rate: Prop::Const(4.0 * approach_retail),
        };
        assert!(
            close(ours(air, Vec3::ZERO, v, dt), retail),
            "{approach_retail} {magnitude}"
        );
    }
}

// spec: SFX-098
#[test]
fn alchemy_radial_is_an_approaching_radial_field() {
    // FxRadialField: DistScale = 1 / max(Radius, 0.001); Dist = min(|c - p| · DistScale, 1);
    // Scale = Falloff(Dist) · -Magnitude; Target = (c - p) · Scale;
    // Blend = min(Dt · Approach · 4, 1); vel = (Target - vel) · Blend + vel.
    // The default attenuation: an FxRampSingle keyed (0, 1) and (1, 0.001) in mode 3,
    // RampSingleEaseOut: (B − A)·(1 − (1 − T)²) + A.
    let retail_falloff = |t: f32| (0.001 - 1.0) * (1.0 - (1.0 - t) * (1.0 - t)) + 1.0;
    let falloff = Curve::from_points(Interp::EaseOut, &[(0.0, 1.0), (1.0, 0.001)]);
    for (magnitude, approach_retail, radius, p) in [
        (10.0, 0.3, 50.0, Vec3::new(3.0, 4.0, 0.0)),
        (-5.0, 1.0, 2.0, Vec3::new(1.0, 0.0, 1.0)),
        (10.0, 0.3, 1.0, Vec3::new(30.0, 0.0, 0.0)),
        (2.0, 2.0, 0.0, Vec3::new(0.0, 0.0, 0.0005)),
    ] {
        let (c, v, dt) = (Vec3::ZERO, Vec3::new(0.5, -0.5, 2.0), 0.02);
        let dist_scale = 1.0 / if radius < 0.001 { 0.001 } else { radius };
        let dist = ((c - p).length() * dist_scale).min(1.0);
        let target = (c - p) * (retail_falloff(dist) * -magnitude);
        let retail = (target - v) * (dt * approach_retail * 4.0f32).min(1.0) + v;
        let radial = Field::Radial {
            center: c,
            strength: Prop::Const(magnitude),
            radius,
            falloff: falloff.clone(),
            approach: 4.0 * approach_retail,
            bounds: Bounds::Everywhere,
        };
        let got = ours(radial, p, v, dt);
        assert!(
            close(got, retail),
            "{magnitude} {radius}: {got} vs {retail}"
        );
    }
    assert_eq!(distance_fraction(0.0, 0.0005), 0.0);
}

// spec: SFX-098
#[test]
fn alchemy_turbulence_is_jitter() {
    // FxTurbulenceField: R1, R2, R3 = (rand - 0.5) · 2; Dir = (R2, R1, R3) · rsqrt(L);
    // k = rand · Magnitude; Target = Dir · k; vel = (Target - vel) · Blend + vel.
    let mut rng = Rng::new(4, 0);
    for _ in 0..200 {
        let d: [f32; 4] = draws(&mut rng);
        let (r1, r2, r3) = ((d[1] - 0.5) * 2.0, (d[0] - 0.5) * 2.0, (d[2] - 0.5) * 2.0);
        let dir = Vec3::new(r2, r1, r3).normalize_or_zero();
        let retail_target = dir * (d[3] * 6.0);
        let target = jitter_target(d, 6.0);
        assert!(close(target, retail_target));
        let v = Vec3::new(1.0, 1.0, 1.0);
        let blend = (0.016f32 * 1.0 * 4.0).min(1.0);
        assert!(close(
            approach(v, target, approach_blend(4.0, 0.016)),
            (retail_target - v) * blend + v
        ));
    }
}

// spec: SFX-098
#[test]
fn alchemy_collide_reflects_like_a_plane() {
    // FxCollideField's response: Dir = Vel / Speed; Reflected = 2·(Dir·N)·N - Dir;
    // Vel = -(Speed · Reflectivity) · Reflected: the mirrored velocity times the
    // reflectivity, i.e. our plane with restitution R and friction 1 - R (normal -N).
    let n_retail = Vec3::Y;
    for (vel, reflect) in [
        (Vec3::new(1.0, 3.0, 0.5), 0.7),
        (Vec3::new(-2.0, 0.1, 4.0), 0.3),
    ] {
        let speed = vel.length();
        let dir = vel / speed;
        let reflected = n_retail * (2.0 * dir.dot(n_retail)) - dir;
        let retail = reflected * -(speed * reflect);
        // Ours: the free side faces -N; the particle crosses it moving along +N.
        let (_, got) = field::plane_move(
            (Vec3::ZERO, -n_retail),
            reflect,
            1.0 - reflect,
            false,
            Vec3::new(0.0, -0.01, 0.0),
            Vec3::new(0.0, -0.01, 0.0) + vel,
            vel,
            1.0,
        )
        .unwrap();
        assert!(close(got, retail), "{got} vs {retail}");
    }
}

// spec: SFX-098
#[test]
fn alchemy_dust_kills_outside_its_radius() {
    // FLDustField: |L|² > R² → the age is FLT_MAX (removed).
    let r = 60.1f32;
    let kill = Bounds::Sphere {
        center: Vec3::ZERO,
        radius: r,
    };
    for p in [
        Vec3::X * 60.0,
        Vec3::new(40.0, 40.0, 20.0),
        Vec3::Z * 60.2,
        Vec3::ZERO,
    ] {
        let retail_killed = p.length_squared() > r * r;
        assert_eq!(!kill.contains(p), retail_killed, "{p}");
    }
}

// spec: SFX-098
#[test]
fn alchemy_spread_direction_is_our_cone_turned() {
    // At a spread of 90 degrees, alchemy's direction lies in the XZ plane; ours (turned from
    // +Y to -Z) in the XY plane.
    let d = y_to_neg_z(spread_direction(0.3, FRAC_PI_2));
    assert!(d.z.abs() < 1e-6 && (d.length() - 1.0).abs() < 1e-6);
}

/// alchemy_emitters.cpp `UpdateEmitter`'s count (06245cc0..06245e20, 06245fd0..0624602c): the
/// frequency over the elapsed time (truncated), times the LOD curve's value plus the carried
/// fraction (the whole part emitted, the rest carried), capped by the max particles ramp's room
/// over the live count. Returns the count and the new fraction.
fn retail_count(
    elapsed: f64,
    frequency: f32,
    lod_curve: f64,
    fraction: f32,
    max_particles: f32,
    live: u32,
) -> (i64, f32) {
    let count = (elapsed * frequency as f64) as i64;
    let ext = lod_curve * count as f64 + fraction as f64;
    let mut now = ext as i64;
    let fraction = ext as f32 - now as f32;
    let room = max_particles as f64 - live as i64 as f64;
    if room < now as f64 {
        now = room as i64;
    }
    (now, fraction)
}

/// The particles an emitter of `def` emits per update of `dt` over `n` updates (none die),
/// with `lod` as the LOD input.
fn emitted_per_update(def: EmitterDef, lod: f32, dt: f32, n: usize) -> Vec<i64> {
    let mut fx = EffectInstance::new(std::sync::Arc::new(EffectDef::new("t").emitter(def)), 1);
    let inputs = Inputs {
        lod,
        ..Inputs::default()
    };
    let mut live = 0i64;
    (0..n)
        .map(|_| {
            fx.update(dt, &inputs, Affine3A::IDENTITY);
            let now = fx.batches()[0].count as i64;
            let out = now - live;
            live = now;
            out
        })
        .collect()
}

/// A long-lived spray of `rate` particles per second.
fn spray(rate: f32) -> EmitterDef {
    EmitterDef::new("e")
        .rate(Prop::Const(rate))
        .lifetime(Prop::Const(1000.0), 0.0)
        .capacity(4096)
}

// spec: SFX-163
#[test]
fn a_lod_curve_scales_the_count_as_alchemys_does() {
    let curve = Curve::from_points(Interp::Linear, &[(0.0, 0.0), (0.5, 0.25), (1.0, 1.0)]);
    let (rate, dt, n) = (8.0, 0.25, 40);
    // The input 0.75 reads 0.625 on the curve; 1.5 (unclamped) reads the end key, 1.
    for (lod, value) in [(0.75f32, 0.625f64), (0.5, 0.25), (1.5, 1.0), (0.0, 0.0)] {
        let ours = emitted_per_update(
            spray(rate).lod_scale(Prop::curve(Input::Lod, curve.clone())),
            lod,
            dt,
            n,
        );
        let mut fraction = 0.0;
        let mut live = 0u32;
        let retail: Vec<i64> = (0..n)
            .map(|_| {
                let (k, f) = retail_count(dt as f64, rate, value, fraction, 10_000.0, live);
                fraction = f;
                live += k.max(0) as u32;
                k.max(0)
            })
            .collect();
        assert_eq!(ours, retail, "lod {lod}");
    }
    // Without a curve, the clamped LOD itself (a curve equal to it gives the same counts).
    let plain = emitted_per_update(spray(rate), 0.75, dt, n);
    let identity = emitted_per_update(
        spray(rate).lod_scale(Prop::curve(
            Input::Lod,
            Curve::from_points(Interp::Linear, &[(0.0, 0.0), (1.0, 1.0)]),
        )),
        0.75,
        dt,
        n,
    );
    assert_eq!(plain, identity);
}

// spec: SFX-164
#[test]
fn a_max_particles_ramp_caps_the_count_as_alchemys_does() {
    let (rate, dt, n) = (8.0, 0.25, 40);
    // A cap rising over the node's age: 1 at the start, 9.5 after 2 s, held.
    let ramp = Curve::from_points(Interp::Linear, &[(0.0, 1.0), (2.0, 9.5)]);
    let ours = emitted_per_update(
        spray(rate).max_live(Prop::curve(Input::NodeAge, ramp.clone())),
        1.0,
        dt,
        n,
    );
    let mut fraction = 0.0;
    let mut live = 0u32;
    let retail: Vec<i64> = (0..n)
        .map(|k| {
            let age = (k + 1) as f32 * dt;
            let (c, f) = retail_count(dt as f64, rate, 1.0, fraction, ramp.eval(age), live);
            fraction = f;
            live += c.max(0) as u32;
            c.max(0)
        })
        .collect();
    assert_eq!(ours, retail);
    assert_eq!(ours.iter().sum::<i64>(), 9, "held at trunc(9.5)");
    // A constant cap below the capacity: never more live than it.
    let capped = emitted_per_update(spray(rate).max_live(Prop::Const(5.5)), 1.0, dt, n);
    assert_eq!(capped.iter().sum::<i64>(), 5);
}

// spec: SFX-164
#[test]
fn bursts_stop_at_the_live_cap() {
    let def = EffectDef::new("t").emitter(
        EmitterDef::new("e")
            .rate(Prop::Const(0.0))
            .burst(Burst {
                time: 0.0,
                count: 50,
                ..Burst::default()
            })
            .lifetime(Prop::Const(10.0), 0.0)
            .capacity(64)
            .max_live(Prop::Const(7.0)),
    );
    let mut fx = EffectInstance::new(std::sync::Arc::new(def), 1);
    fx.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(fx.batches()[0].count, 7);
}

// spec: SFX-163, SFX-164
#[test]
fn child_events_take_the_lod_factor_and_stop_at_the_live_cap() {
    let parent = EmitterDef::new("p")
        .rate(Prop::Const(0.0))
        .burst(Burst {
            time: 0.0,
            count: 10,
            ..Burst::default()
        })
        .lifetime(Prop::Const(10.0), 0.0)
        .capacity(16);
    let child = |count: u32| {
        let mut c = EmitterDef::new("c")
            .rate(Prop::Const(0.0))
            .lifetime(Prop::Const(10.0), 0.0)
            .capacity(256);
        c.trigger = Some(Trigger {
            parent: "p".into(),
            event: TriggerEvent::Birth,
            count,
            every: 1,
        });
        c
    };
    let run = |c: EmitterDef| {
        let def = EffectDef::new("t").emitter(parent.clone()).emitter(c);
        let mut fx = EffectInstance::new(std::sync::Arc::new(def), 3);
        fx.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
        fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
        fx.batches()[1].count
    };
    // 10 births × 4 each.
    assert_eq!(run(child(4)), 40);
    // The factor 0.5 on each event's count: floor(4 · 0.5) = 2 each.
    assert_eq!(run(child(4).lod_scale(Prop::Const(0.5))), 20);
    // The live cap stops them.
    assert_eq!(run(child(4).max_live(Prop::Const(13.0))), 13);
}

// spec: SFX-163
#[test]
fn bursts_and_the_distance_take_the_lod_factor() {
    let def = |e: EmitterDef| EffectDef::new("t").emitter(e);
    let burst = EmitterDef::new("e")
        .rate(Prop::Const(0.0))
        .burst(Burst {
            time: 0.0,
            count: 9,
            ..Burst::default()
        })
        .lifetime(Prop::Const(10.0), 0.0)
        .capacity(64);
    let mut fx = EffectInstance::new(
        std::sync::Arc::new(def(burst.lod_scale(Prop::Const(0.5)))),
        1,
    );
    fx.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(fx.batches()[0].count, 4, "floor(9 · 0.5)");
    // Per distance: 4 a unit over 2 units at the factor 0.75 owe 6; capped at 5 live.
    let trail = EmitterDef::new("e")
        .rate(Prop::Const(0.0))
        .per_distance(Prop::Const(4.0))
        .lifetime(Prop::Const(10.0), 0.0)
        .capacity(64);
    let moved = |e: EmitterDef| {
        let mut fx = EffectInstance::new(std::sync::Arc::new(def(e)), 1);
        fx.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
        fx.update(
            0.5,
            &Inputs::default(),
            Affine3A::from_translation(Vec3::new(2.0, 0.0, 0.0)),
        );
        fx.batches()[0].count
    };
    assert_eq!(moved(trail.clone().lod_scale(Prop::Const(0.75))), 6);
    assert_eq!(
        moved(
            trail
                .lod_scale(Prop::Const(0.75))
                .max_live(Prop::Const(5.0))
        ),
        5
    );
}

// spec: SFX-164
#[test]
fn an_infinite_cap_is_no_cap() {
    let e = spray(8.0).max_live(Prop::Const(f32::INFINITY));
    assert_eq!(
        emitted_per_update(e, 1.0, 0.25, 4),
        emitted_per_update(spray(8.0), 1.0, 0.25, 4)
    );
}

/// alchemy_emitters.cpp `UpdateEmitter`'s whole count (06245cc0..06245e49, 06246097): the
/// frequency over the time since the last emit, the keys in `[last, age]` added, the LOD curve
/// and the carried fraction, the zero-frequency settle and `LastEmitTime += Elapsed` after an
/// emit. Returns the count emitted; updates `last` and `fraction`.
struct Retail {
    last: f64,
    fraction: f32,
}

impl Retail {
    fn update(&mut self, age: f32, frequency: f32, keys: &[(f32, f32)], lod_curve: f64) -> i64 {
        let elapsed = age as f64 - self.last;
        let mut count = (elapsed * frequency as f64) as i64;
        for (t, value) in keys {
            if (*t as f64) < self.last {
                continue;
            }
            if *t > age {
                break;
            }
            count = (count as f64 + *value as f64) as i64;
        }
        let ext = lod_curve * count as f64 + self.fraction as f64;
        let now = ext as i64;
        self.fraction = ext as f32 - now as f32;
        if now == 0 {
            if frequency == 0.0 {
                self.last = age as f64;
            }
            return 0;
        }
        self.last += elapsed;
        now
    }
}

/// An alchemy emitter's counts per update against [`Retail`], with `dt`, `n` updates.
fn alchemy_counts(rate: f32, keys: &[(f32, u32)], factor: f32, dt: f32, n: usize) {
    let mut e = spray(rate)
        .emission(Emission::Alchemy)
        .lod_scale(Prop::Const(factor));
    for (t, count) in keys {
        e = e.burst(Burst {
            time: *t,
            count: *count,
            ..Burst::default()
        });
    }
    let ours = emitted_per_update(e, 1.0, dt, n);
    let mut retail = Retail {
        last: 0.0,
        fraction: 0.0,
    };
    let keys: Vec<(f32, f32)> = keys.iter().map(|(t, c)| (*t, *c as f32)).collect();
    let theirs: Vec<i64> = (0..n)
        .map(|k| retail.update((k + 1) as f32 * dt, rate, &keys, factor as f64))
        .collect();
    assert_eq!(ours, theirs, "rate {rate}, keys {keys:?}, factor {factor}");
}

// spec: SFX-169
#[test]
fn alchemy_emission_counts_as_update_emitter_does() {
    let dt = 1.0 / 64.0;
    // 40 a second at 64 frames a second: alchemy emits one every other frame (the fraction of
    // 0.625 dropped), 32 a second, where carrying would emit 40.
    alchemy_counts(40.0, &[], 1.0, dt, 128);
    let total: i64 = emitted_per_update(spray(40.0).emission(Emission::Alchemy), 1.0, dt, 128)
        .iter()
        .sum();
    assert_eq!(total, 64);
    // Keys in the count, before the LOD factor, inclusive at the last emit: a key at 0 with a
    // factor of a quarter counts again each update until the sum emits.
    alchemy_counts(1.0, &[(0.0, 1), (0.5, 3)], 0.25, dt, 96);
    alchemy_counts(30.0, &[(0.0, 5), (0.25, 2)], 0.75, dt, 96);
    // A zero frequency settles the last emit at the age: a key at 0 counts once.
    alchemy_counts(0.0, &[(0.0, 1)], 0.25, dt, 16);
}

// spec: SFX-170
#[test]
fn alchemy_particles_spread_back_along_the_path_and_inherit_the_mean_velocity() {
    // 96 a second at 16 frames a second: 6 a frame. The emitter moves +x at 2 units a second.
    let e = spray(96.0)
        .emission(Emission::Alchemy)
        .speed(Prop::Const(0.0), 0.0);
    let mut e = e;
    e.inherit_velocity = 1.0;
    let mut fx = EffectInstance::new(std::sync::Arc::new(EffectDef::new("t").emitter(e)), 1);
    let dt = 1.0 / 16.0;
    let at = |k: usize| Affine3A::from_translation(Vec3::new(2.0 * k as f32 * dt, 0.0, 0.0));
    fx.update(dt, &Inputs::default(), at(1));
    fx.update(dt, &Inputs::default(), at(2));
    // The newest 6, oldest first: from the last emit's place (x = 1/16·2) toward the current
    // (x = 2/16·2), ages from 5/6 of a frame to 0, all with the emitter's velocity.
    let b = &fx.batches()[0];
    let count = b.count as usize;
    let (last, here) = (2.0 * dt, 4.0 * dt);
    for k in 0..6 {
        let p = b.particle(count - 6 + k);
        let f = 1.0 - (k + 1) as f32 / 6.0;
        let want = here + (last - here) * f;
        assert!((p[0] - want).abs() < 1e-5, "{k}: x {} want {want}", p[0]);
        assert!((p[4] - 2.0).abs() < 1e-4, "{k}: inherited {}", p[4]);
    }
}

/// An alchemy spray instance.
fn alchemy_fx(e: EmitterDef) -> EffectInstance {
    EffectInstance::new(std::sync::Arc::new(EffectDef::new("t").emitter(e)), 1)
}

// spec: SFX-169
#[test]
fn the_cap_keeps_the_fraction_and_the_last_emit_moving() {
    // 6 owed a frame, at most 3 live: the rest dropped, and the next frame counts from the last
    // update, not from the start.
    let e = spray(96.0)
        .emission(Emission::Alchemy)
        .max_live(Prop::Const(3.0));
    let counts = emitted_per_update(e, 1.0, 1.0 / 16.0, 4);
    assert_eq!(counts, [3, 0, 0, 0]);
}

// spec: SFX-170
#[test]
fn the_mean_velocity_spans_updates_that_emitted_nothing() {
    // One a second at 4 frames a second: an emit every 4th update, the emitter moving +x at 2/s
    // then standing still; the inherited velocity is the mean since the last emit.
    let mut e = spray(1.0)
        .emission(Emission::Alchemy)
        .speed(Prop::Const(0.0), 0.0);
    e.inherit_velocity = 1.0;
    let mut fx = alchemy_fx(e);
    let dt = 0.25;
    let xs = [0.5, 1.0, 1.0, 1.0];
    for x in xs {
        fx.update(
            dt,
            &Inputs::default(),
            Affine3A::from_translation(Vec3::new(x, 0.0, 0.0)),
        );
    }
    let b = &fx.batches()[0];
    assert_eq!(b.count, 1);
    // From x = 0.5 (the first update's place) to 1.0, over the 1 s since the last emit (age 0):
    // 0.5 a second, the mean across the updates that emitted nothing.
    let v = b.particle(0)[4];
    assert!((v - 0.5).abs() < 1e-4, "{v}");
}

// spec: SFX-170
#[test]
fn a_local_alchemy_emitter_is_not_spread_along_the_path() {
    let mut e = spray(96.0)
        .emission(Emission::Alchemy)
        .speed(Prop::Const(0.0), 0.0);
    e.space = Space::Local;
    e.inherit_velocity = 1.0;
    let mut fx = alchemy_fx(e);
    let dt = 1.0 / 16.0;
    for k in 1..=2 {
        fx.update(
            dt,
            &Inputs::default(),
            Affine3A::from_translation(Vec3::new(2.0 * k as f32 * dt, 0.0, 0.0)),
        );
    }
    let b = &fx.batches()[0];
    for i in 0..b.count as usize {
        let p = b.particle(i);
        // Drawn through the instance's transform: all at its origin, none moving in its frame.
        assert!((p[0] - 4.0 * dt).abs() < 1e-5, "{}", p[0]);
        assert!(p[4].abs() < 1e-6, "{}", p[4]);
    }
}

// spec: SFX-169
#[test]
fn keys_past_the_duration_and_repeating_keys() {
    let keyed = |duration: Option<f32>| {
        let e = spray(0.0).emission(Emission::Alchemy).burst(Burst {
            time: 0.0,
            count: 2,
            repeat: Some(0.5),
            ..Burst::default()
        });
        let mut def = EffectDef::new("t").emitter(e);
        def.duration = duration;
        let mut fx = EffectInstance::new(std::sync::Arc::new(def), 1);
        let mut out = Vec::new();
        for _ in 0..8 {
            fx.update(0.25, &Inputs::default(), Affine3A::IDENTITY);
            out.push(fx.batches()[0].count);
        }
        out
    };
    // Two at every firing (0, 0.5, 1, …), both ends inclusive: a firing on the last emit's time
    // counts again on the next update (alchemy's `KeyTime < LastEmit` skips only earlier ones),
    // so with updates of 0.25 s every update adds two.
    assert_eq!(keyed(None), [2, 4, 6, 8, 10, 12, 14, 16]);
    // A duration of 1.1 s: the firing at 1.5 s is past it, and the effect stops emitting.
    assert_eq!(keyed(Some(1.1)), [2, 4, 6, 8, 10, 10, 10, 10]);
}

// spec: SFX-169
#[test]
fn switching_the_mode_or_the_emitter_counts_from_then() {
    let base = || spray(8.0).capacity(4096);
    let mut fx = alchemy_fx(base());
    for _ in 0..20 {
        fx.update(0.25, &Inputs::default(), Affine3A::IDENTITY);
    }
    let before = fx.batches()[0].count;
    // Carry to Alchemy live: the next update owes one update's worth, not 5 s of it.
    let alchemy = EffectDef::new("t").emitter(base().emission(Emission::Alchemy));
    assert!(fx.set_def(std::sync::Arc::new(alchemy.clone())));
    fx.update(0.25, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(fx.batches()[0].count - before, 2);
    // Off for 5 s, then on: no catching up either.
    let mut off = alchemy.clone();
    off.emitters[0].enabled = false;
    assert!(fx.set_def(std::sync::Arc::new(off)));
    for _ in 0..20 {
        fx.update(0.25, &Inputs::default(), Affine3A::IDENTITY);
    }
    assert!(fx.set_def(std::sync::Arc::new(alchemy)));
    fx.update(0.25, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(fx.batches()[0].count, 2);
}

// spec: SFX-169
#[test]
fn a_steady_alchemy_stream_is_not_a_flash_and_a_key_is() {
    let mut steady = alchemy_fx(spray(8.0).emission(Emission::Alchemy));
    steady.update(0.25, &Inputs::default(), Affine3A::IDENTITY);
    steady.update(0.25, &Inputs::default(), Affine3A::IDENTITY);
    assert!(!steady.flashed(), "a steady stream");
    let mut keyed = alchemy_fx(spray(8.0).emission(Emission::Alchemy).burst(Burst {
        time: 0.4,
        count: 3,
        ..Burst::default()
    }));
    keyed.update(0.25, &Inputs::default(), Affine3A::IDENTITY);
    keyed.update(0.25, &Inputs::default(), Affine3A::IDENTITY);
    assert!(keyed.flashed(), "a key");
}

/// alchemy_fields.cpp `FLDustField::ApplyFieldToVel` (the field's local place given): `None` for
/// the kill (outside the sphere), else the age: the height through the sphere times the fade,
/// times 10 (`G_DustAgeMinusUpdateDt` off).
fn retail_dust(local: Vec3, radius: f32) -> Option<f32> {
    let radius_sq = radius * radius;
    let dist_sq_ext = (local.y as f64 * local.y as f64 + local.x as f64 * local.x as f64)
        + local.z as f64 * local.z as f64;
    let dist_sq = dist_sq_ext as f32;
    if dist_sq_ext > radius_sq as f64 {
        return None;
    }
    let height = 1.0 - (radius as f64 - local.z as f64) / (radius as f64 + radius as f64);
    let mut fade = 1.0;
    if local.z < 0.0 {
        let band = radius_sq * 0.8;
        if dist_sq > band {
            fade = 1.0 - (dist_sq as f64 - band as f64) / (radius_sq as f64 - band as f64);
        }
    }
    Some((height * fade * 10.0) as f32)
}

// spec: SFX-171
#[test]
fn the_dust_age_is_alchemys() {
    let mut rng = Rng::new(5, 0);
    for _ in 0..2000 {
        let p = Vec3::new(rng.signed(), rng.signed(), rng.signed()) * 3.0;
        for r in [0.5f32, 2.0, 2.9] {
            let ours = simple_effects::field::dust_age(p, r);
            let theirs = retail_dust(p, r);
            match (ours, theirs) {
                (None, None) => {}
                (Some(a), Some(b)) => assert!((a - b).abs() <= 1e-5 * b.abs().max(1.0), "{p} {r}"),
                _ => panic!("{p} {r}: {ours:?} {theirs:?}"),
            }
        }
    }
    // The top of the sphere reads 10, its middle 5, its bottom (faded to nothing) 0.
    assert_eq!(
        simple_effects::field::dust_age(Vec3::new(0.0, 0.0, 2.0), 2.0),
        Some(10.0)
    );
    assert_eq!(simple_effects::field::dust_age(Vec3::ZERO, 2.0), Some(5.0));
}

// spec: SFX-171
#[test]
fn a_dust_field_kills_outside_and_sets_the_age_inside() {
    let e = EmitterDef::new("e")
        .shape(Shape::Box {
            half_extents: Vec3::splat(3.0),
            surface: false,
            aim: Aim::Outward,
        })
        .rate(Prop::Const(400.0))
        .speed(Prop::Const(0.0), 0.0)
        .lifetime(Prop::Const(100.0), 0.0)
        .capacity(1024)
        .field(Field::Dust {
            center: Vec3::new(0.0, 0.0, 0.5),
            radius: 2.0,
        });
    let mut fx = EffectInstance::new(std::sync::Arc::new(EffectDef::new("t").emitter(e)), 3);
    fx.update(0.25, &Inputs::default(), Affine3A::IDENTITY);
    // The first update's particles, before any field acted on them (born after the step).
    let first: Vec<(u32, Vec3)> = fx.batches()[0]
        .rows()
        .iter()
        .map(|r| (r.seed, r.position))
        .collect();
    assert!(first.len() > 50);
    fx.update(0.25, &Inputs::default(), Affine3A::IDENTITY);
    let rows = fx.batches()[0].rows();
    let centre = Vec3::new(0.0, 0.0, 0.5);
    let (mut inside, mut outside) = (0, 0);
    for (seed, place) in &first {
        let survivor = rows.iter().find(|r| r.seed == *seed);
        match simple_effects::field::dust_age(*place - centre, 2.0) {
            // Inside: alive, with the dust field's age for its place (it did not move).
            Some(a) if a + 0.25 < 100.0 => {
                let r = survivor.expect("inside the sphere it lives");
                // The field's age before the move, then the step's dt (alchemy's NewAge + Dt).
                assert!(
                    (r.age - (a + 0.25)).abs() < 1e-5,
                    "{place}: age {} want {a}",
                    r.age
                );
                inside += 1;
            }
            Some(_) => {}
            // Outside: gone.
            None => {
                assert!(survivor.is_none(), "{place} outside the sphere lives");
                outside += 1;
            }
        }
    }
    assert!(
        inside > 0 && outside > 0,
        "{inside} inside, {outside} outside"
    );
}

//! Jittered, branching beams (spec docs/spec.md SFX-222..SFX-226).

use proptest::prelude::*;
use simple_effects::beam::{self, BeamBranches, BeamJitter, BeamJoint};
use simple_effects::glam::{Affine3A, Quat, Vec2, Vec3, Vec4};
use simple_effects::rng::hash_u32;
use simple_effects::{
    Curve, EffectDef, EffectInstance, EmitterDef, Facing, Input, Inputs, Prop, Strip, animate,
    codegen, io, param, ribbon,
};
use std::sync::Arc;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

/// A crackle of `amplitude` at `flicker`, with no taper, wander or branches.
fn crackling(amplitude: f32, flicker: f32) -> BeamJitter {
    BeamJitter {
        amplitude,
        flicker,
        taper: 0.0,
        wander: 0.0,
        ..BeamJitter::default()
    }
}

fn forked(count: u32) -> BeamJitter {
    BeamJitter {
        branches: BeamBranches {
            count,
            length: 0.4,
            angle: 40.0,
            segments: 4,
            width: 0.5,
            brightness: 0.25,
        },
        ..crackling(0.3, 10.0)
    }
}

// spec: SFX-222
#[test]
fn the_hash_the_unit_and_the_disc_are_the_rules() {
    assert_eq!(
        beam::hash(7, 1, 2, 3),
        hash_u32(7 ^ hash_u32(1 ^ hash_u32(2 ^ hash_u32(3))))
    );
    assert_eq!(beam::unit(0), 0.0);
    assert_eq!(beam::unit(0xff), 0.0);
    assert_eq!(beam::unit(0x8000_0000), 0.5);
    assert!(beam::unit(u32::MAX) < 1.0);
    // The square's point drawn in radially: its length the larger of its two sizes.
    for h in [0u32, 1, 77, 0xdead_beef, u32::MAX] {
        let x = 2.0 * beam::unit(h) - 1.0;
        let y = 2.0 * beam::unit(hash_u32(h ^ 0x9e37_79b9)) - 1.0;
        let m = x.abs().max(y.abs());
        let d = beam::disc(h);
        assert!(close(d.length(), m), "{h}: {d} {m}");
        // Along the square's point.
        assert!(close(d.x * y, d.y * x), "{h}");
        assert!(d.x * x >= 0.0 && d.y * y >= 0.0);
    }
}

// spec: SFX-222
#[test]
fn the_flicker_s_index_counts_its_ticks() {
    assert_eq!(beam::tick(0.0, 20.0), 0);
    assert_eq!(beam::tick(0.26, 20.0), 5);
    assert_eq!(beam::tick(2.5, 2.0), 5);
    assert_eq!(beam::tick(0.99, 1.0), 0);
    // No flicker, or no positive finite product: 0.
    assert_eq!(beam::tick(9.0, 0.0), 0);
    assert_eq!(beam::tick(9.0, -3.0), 0);
    assert_eq!(beam::tick(-1.0, 20.0), 0);
    assert_eq!(beam::tick(f32::NAN, 20.0), 0);
    assert_eq!(beam::tick(f32::INFINITY, 20.0), 0);
    assert_eq!(beam::tick(1.0, f32::NAN), 0);
}

// spec: SFX-222
#[test]
fn the_envelope_is_zero_at_the_ends_and_grows_over_the_taper() {
    assert_eq!(beam::envelope(0, 8, 0.25), 0.0);
    assert_eq!(beam::envelope(8, 8, 0.25), 0.0);
    assert_eq!(beam::envelope(9, 8, 0.25), 0.0);
    assert_eq!(beam::envelope(1, 8, 0.25), 0.5);
    assert_eq!(beam::envelope(2, 8, 0.25), 1.0);
    assert_eq!(beam::envelope(4, 8, 0.25), 1.0);
    assert_eq!(beam::envelope(7, 8, 0.25), 0.5);
    // No taper: full at every joint but the ends.
    assert_eq!(beam::envelope(1, 8, 0.0), 1.0);
    assert_eq!(beam::envelope(7, 8, -1.0), 1.0);
    assert_eq!(beam::envelope(0, 8, 0.0), 0.0);
    // A taper above a half never reaches the full size.
    assert_eq!(beam::envelope(4, 8, 1.0), 0.5);
}

// spec: SFX-222
#[test]
fn the_crackle_is_one_disc_point_per_strip_tick_and_joint() {
    let c = beam::crackle(11, 2, 5, 3);
    assert_eq!(c, beam::disc(beam::hash(11 ^ 0x6a09_e667, 2, 5, 3)));
    assert_eq!(c, beam::crackle(11, 2, 5, 3));
    for other in [
        beam::crackle(12, 2, 5, 3),
        beam::crackle(11, 3, 5, 3),
        beam::crackle(11, 2, 6, 3),
        beam::crackle(11, 2, 5, 4),
    ] {
        assert_ne!(c, other);
    }
}

// spec: SFX-222
#[test]
fn the_wander_is_smooth_noise_between_lattice_points() {
    let corner =
        |ix: i32, it: i32| beam::disc(beam::hash(9 ^ 0xbb67_ae85, 4, ix as u32, it as u32));
    // On the lattice: the corner's own point, also below zero.
    assert_eq!(beam::wander(9, 4, 3.0, 5.0), corner(3, 5));
    assert_eq!(beam::wander(9, 4, -1.0, -2.0), corner(-1, -2));
    // Half-way along x: the two corners' mean (smoothstep(0.5) = 0.5).
    let mid = beam::wander(9, 4, 3.5, 5.0);
    assert!((mid - (corner(3, 5) + corner(4, 5)) * 0.5).length() < 1e-6);
    // The four corners blended by the fractions' smoothsteps.
    let s = |f: f32| f * f * (3.0 - 2.0 * f);
    let (wx, wt) = (s(0.25), s(0.75));
    let want = corner(3, 5)
        .lerp(corner(4, 5), wx)
        .lerp(corner(3, 6).lerp(corner(4, 6), wx), wt);
    assert!((beam::wander(9, 4, 3.25, 5.75) - want).length() < 1e-6);
    // Continuous, across a lattice line too.
    for x in [0.3f32, 0.999, 1.0, 7.5] {
        let d = beam::wander(9, 4, x + 1e-3, 2.2) - beam::wander(9, 4, x, 2.2);
        assert!(d.length() < 0.01, "{x}: {d}");
        let d = beam::wander(9, 4, 2.2, x + 1e-3) - beam::wander(9, 4, 2.2, x);
        assert!(d.length() < 0.01, "{x}: {d}");
    }
}

// spec: SFX-222
#[test]
fn a_joint_s_offset_is_the_envelope_times_crackle_and_wander() {
    let j = BeamJitter {
        amplitude: 0.5,
        flicker: 10.0,
        taper: 0.25,
        wander: 0.2,
        wander_scale: 2.0,
        wander_speed: 3.0,
        seed: 0,
        branches: BeamBranches::default(),
    };
    // Joint 1 of 8 on a line of 16 units at 0.37 s: tick 3, half the envelope, 2 units along.
    let got = beam::offset(&j, 5, 0, 0.37, 1, 8, 16.0);
    let want =
        (beam::crackle(5, 0, 3, 1) * 0.5 + beam::wander(5, 0, 2.0 / 2.0, 0.37 * 3.0) * 0.2) * 0.5;
    assert!((got - want).length() < 1e-6, "{got} {want}");
    // The ends never move.
    assert_eq!(beam::offset(&j, 5, 0, 0.37, 0, 8, 16.0), Vec2::ZERO);
    assert_eq!(beam::offset(&j, 5, 0, 0.37, 8, 8, 16.0), Vec2::ZERO);
    // No wander without an amount or a scale.
    for still in [
        BeamJitter { wander: 0.0, ..j },
        BeamJitter {
            wander_scale: 0.0,
            ..j
        },
    ] {
        let got = beam::offset(&still, 5, 0, 0.37, 4, 8, 16.0);
        assert!((got - beam::crackle(5, 0, 3, 4) * 0.5).length() < 1e-6);
    }
    // Non-finite and negative numbers act as 0 (a taper beyond 1 as 1).
    let odd = BeamJitter {
        amplitude: f32::NAN,
        flicker: f32::INFINITY,
        taper: 7.0,
        wander: -1.0,
        wander_scale: f32::NAN,
        wander_speed: f32::NAN,
        seed: 9,
        branches: BeamBranches {
            length: 3.0,
            width: -1.0,
            brightness: f32::NAN,
            angle: f32::INFINITY,
            ..BeamBranches::default()
        },
    }
    .sane();
    assert_eq!(
        (odd.amplitude, odd.flicker, odd.taper, odd.wander),
        (0.0, 0.0, 1.0, 0.0)
    );
    assert_eq!(
        (odd.wander_scale, odd.wander_speed, odd.seed),
        (0.0, 0.0, 9)
    );
    let k = odd.branches;
    assert_eq!(
        (k.length, k.width, k.brightness, k.angle),
        (1.0, 0.0, 0.0, 0.0)
    );
}

fn any_jitter() -> impl Strategy<Value = BeamJitter> {
    (
        0.0f32..3.0,
        prop_oneof![Just(0.0f32), 0.5f32..60.0],
        0.0f32..1.0,
        prop_oneof![Just(0.0f32), 0.0f32..2.0],
        0.05f32..10.0,
        0.0f32..4.0,
    )
        .prop_map(
            |(amplitude, flicker, taper, wander, wander_scale, wander_speed)| BeamJitter {
                amplitude,
                flicker,
                taper,
                wander,
                wander_scale,
                wander_speed,
                seed: 0,
                branches: BeamBranches::default(),
            },
        )
}

fn any_point() -> impl Strategy<Value = Vec3> {
    (-20.0f32..20.0, -20.0f32..20.0, -20.0f32..20.0).prop_map(|(x, y, z)| Vec3::new(x, y, z))
}

proptest! {
    // spec: SFX-222
    #[test]
    fn the_noise_stays_in_the_unit_disc(
        h in any::<u32>(), seed in any::<u32>(), strip in 0u32..9, x in -50.0f32..50.0, t in -50.0f32..50.0,
    ) {
        prop_assert!(beam::disc(h).length() <= 1.0 + 1e-6);
        prop_assert!(beam::crackle(seed, strip, h, strip).length() <= 1.0 + 1e-6);
        prop_assert!(beam::wander(seed, strip, x, t).length() <= 1.0 + 1e-6);
    }

    // spec: SFX-222
    #[test]
    fn an_offset_is_never_longer_than_its_amplitudes(
        j in any_jitter(), seed in any::<u32>(), strip in 0u32..9, time in 0.0f32..100.0,
        n in 1u32..64, i in 0u32..70, length in 0.0f32..50.0,
    ) {
        let o = beam::offset(&j, seed, strip, time, i, n, length);
        let most = (j.amplitude + j.wander) * beam::envelope(i, n, j.taper);
        prop_assert!(o.length() <= most + 1e-5, "{} > {}", o.length(), most);
        if i == 0 || i >= n {
            prop_assert_eq!(o, Vec2::ZERO);
        }
    }

    // spec: SFX-223
    #[test]
    fn a_jittered_line_keeps_its_ends_and_moves_only_across_itself(
        j in any_jitter(), seed in any::<u32>(), time in 0.0f32..100.0,
        a in any_point(), b in any_point(), n in 1u32..48,
    ) {
        let line = beam::line(&j, seed, 0, time, a, b, n);
        prop_assert_eq!(line.len(), n as usize + 1);
        // Both ends where they are, bit for bit.
        let bits = |p: Vec3| p.to_array().map(f32::to_bits);
        prop_assert_eq!(bits(line[0]), bits(a));
        prop_assert_eq!(bits(line[n as usize]), bits(b));
        let dir = (b - a).normalize_or_zero();
        for (i, p) in line.iter().enumerate() {
            let on = a + (b - a) * (i as f32 / n as f32);
            let off = *p - on;
            // Across the line only, by at most the amplitudes under the envelope.
            prop_assert!(off.dot(dir).abs() < 1e-3, "{i}: along by {}", off.dot(dir));
            let most = (j.amplitude + j.wander) * beam::envelope(i as u32, n, j.taper);
            prop_assert!(off.length() <= most + 1e-3, "{i}: {} > {most}", off.length());
        }
        // The same numbers: the same joints.
        let again = beam::line(&j, seed, 0, time, a, b, n);
        prop_assert!(line.iter().zip(&again).all(|(p, q)| p.to_array().map(f32::to_bits) == q.to_array().map(f32::to_bits)));
    }

    // spec: SFX-223
    #[test]
    fn the_shape_changes_only_at_the_flicker_s_ticks(
        amplitude in 0.05f32..2.0, flicker in 0.5f32..60.0, wander in prop_oneof![Just(0.0f32), 0.1f32..1.0],
        seed in any::<u32>(), tick in 0u32..2000, f0 in 0.05f32..0.95, f1 in 0.05f32..0.95,
    ) {
        // A still wander (no speed): only the tick chooses the shape.
        let j = BeamJitter { amplitude, flicker, wander, wander_speed: 0.0, ..BeamJitter::default() };
        let (t0, t1) = ((tick as f32 + f0) / flicker, (tick as f32 + f1) / flicker);
        prop_assume!(beam::tick(t0, flicker) == tick && beam::tick(t1, flicker) == tick);
        let (a, b) = (Vec3::new(1.0, 2.0, 3.0), Vec3::new(-4.0, 0.5, 9.0));
        prop_assert_eq!(beam::line(&j, seed, 0, t0, a, b, 12), beam::line(&j, seed, 0, t1, a, b, 12));
        // Without a flicker it never changes.
        let fixed = BeamJitter { flicker: 0.0, ..j };
        prop_assert_eq!(beam::line(&fixed, seed, 0, t0, a, b, 12), beam::line(&fixed, seed, 0, t1 + 37.0, a, b, 12));
    }
}

// spec: SFX-223
#[test]
fn the_next_tick_is_another_shape_and_a_moving_wander_drifts_between_ticks() {
    let (a, b) = (Vec3::ZERO, Vec3::new(0.0, 0.0, -8.0));
    let j = crackling(0.4, 10.0);
    // 0.31 s and 0.39 s are tick 3; 0.41 s is tick 4.
    let at = |j: &BeamJitter, t: f32| beam::line(j, 3, 0, t, a, b, 8);
    assert_eq!(at(&j, 0.31), at(&j, 0.39));
    let (t3, t4) = (at(&j, 0.39), at(&j, 0.41));
    for i in 1..8 {
        assert_ne!(t3[i], t4[i], "joint {i}");
    }
    assert_eq!((t3[0], t3[8]), (t4[0], t4[8]));
    // The basis: two unit vectors across the line and each other; none for no line.
    let (u, v) = beam::basis(b - a);
    assert!(close(u.length(), 1.0) && close(v.length(), 1.0));
    assert!(
        close(u.dot(v), 0.0) && close(u.dot(Vec3::NEG_Z), 0.0) && close(v.dot(Vec3::NEG_Z), 0.0)
    );
    assert_eq!(beam::basis(Vec3::ZERO), (Vec3::ZERO, Vec3::ZERO));
    // Joint 3 is where the rule puts it.
    let o = beam::offset(&j, 3, 0, 0.39, 3, 8, 8.0);
    let want = a + (b - a) * (3.0 / 8.0) + u * o.x + v * o.y;
    assert_eq!(t3[3], want);
    // A line of no length is not displaced; no segments: its start alone.
    assert!(beam::line(&j, 3, 0, 0.39, a, a, 4).iter().all(|p| *p == a));
    assert_eq!(beam::line(&j, 3, 0, 0.39, a, b, 0), vec![a]);
    // A wander that moves changes the shape within a tick, smoothly.
    let w = BeamJitter {
        wander: 0.5,
        wander_speed: 2.0,
        ..j
    };
    let (w0, w1) = (at(&w, 0.31), at(&w, 0.312));
    let moved = (w0[4] - w1[4]).length();
    assert!(moved > 0.0 && moved < 0.02, "{moved}");
}

// spec: SFX-223
#[test]
fn the_basis_turns_smoothly_with_the_direction() {
    // u across the direction and the pole, v across the direction and u.
    let d = Vec3::new(2.0, -1.0, 0.5);
    let (u, v) = beam::basis(d);
    let n = d.normalize();
    assert!((u - n.cross(beam::POLE).normalize()).length() < 1e-6);
    assert!((v - n.cross(u)).length() < 1e-6);
    assert!(close(beam::POLE.length(), 1.0));
    // Across the planes of the axes (where a sign would flip a frame) it moves as little as
    // the direction does.
    for (a, b) in [
        (Vec3::new(1.0, 0.0, 1e-4), Vec3::new(1.0, 0.0, -1e-4)),
        (Vec3::new(0.3, 1.0, 1e-4), Vec3::new(0.3, 1.0, -1e-4)),
        (Vec3::new(1e-4, 0.0, -1.0), Vec3::new(-1e-4, 0.0, -1.0)),
        (Vec3::new(0.0, 1e-4, -1.0), Vec3::new(0.0, -1e-4, -1.0)),
        (Vec3::new(1e-4, 1.0, 0.0), Vec3::new(-1e-4, 1.0, 0.0)),
    ] {
        let ((ua, va), (ub, vb)) = (beam::basis(a), beam::basis(b));
        assert!(
            (ua - ub).length() < 1e-3 && (va - vb).length() < 1e-3,
            "{a} {b}"
        );
    }
    // At the pole itself: still a frame.
    for pole in [beam::POLE, -beam::POLE] {
        let (u, v) = beam::basis(pole * 3.0);
        assert!(close(u.length(), 1.0) && close(v.length(), 1.0));
        assert!(close(u.dot(v), 0.0) && close(u.dot(pole), 0.0) && close(v.dot(pole), 0.0));
    }
}

proptest! {
    // spec: SFX-223
    #[test]
    fn the_basis_is_two_unit_vectors_across_the_direction_and_each_other(d in any_point()) {
        prop_assume!(d.length() > 1e-3);
        let (u, v) = beam::basis(d);
        let n = d.normalize();
        prop_assert!((u.length() - 1.0).abs() < 1e-4 && (v.length() - 1.0).abs() < 1e-4);
        prop_assert!(u.dot(v).abs() < 1e-4 && u.dot(n).abs() < 1e-4 && v.dot(n).abs() < 1e-4);
    }
}

/// A ribbon beam from the origin to 8 units down −Z in 16 segments.
fn arc(jitter: Option<BeamJitter>) -> EmitterDef {
    let mut e = EmitterDef::new("arc").capacity(64).strip(Strip::Beam {
        to: Vec3::new(0.0, 0.0, -8.0),
        segments: 16,
    });
    e.appearance.facing = Facing::Ribbon { max_link: 0.0 };
    e.beam_jitter = jitter;
    e
}

/// One joint of a batch as it is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Row {
    p: Vec3,
    size: f32,
    alpha: f32,
    age: f32,
    lifetime: f32,
    seed: u32,
    s: f32,
    d: f32,
    cut: f32,
    last: f32,
}

fn rows_of(fx: &EffectInstance, e: usize) -> Vec<Row> {
    let b = &fx.batches()[e];
    assert!(b.axis);
    (0..b.count as usize)
        .map(|i| {
            let p = b.particle(i);
            let n = p.len();
            Row {
                p: Vec3::new(p[0], p[1], p[2]),
                size: p[7],
                alpha: p[11],
                age: p[13],
                lifetime: p[14],
                seed: p[15].to_bits(),
                s: p[n - 4],
                d: p[n - 3],
                cut: p[n - 2],
                last: p[n - 1],
            }
        })
        .collect()
}

fn rows(fx: &EffectInstance) -> Vec<Row> {
    rows_of(fx, 0)
}

fn bits(fx: &EffectInstance) -> Vec<u32> {
    fx.batches()
        .iter()
        .flat_map(|b| b.data.iter().map(|x| x.to_bits()))
        .collect()
}

/// The instance's seed as the beam reads it.
fn folded(seed: u64) -> u32 {
    (seed ^ (seed >> 32)) as u32
}

// spec: SFX-223
#[test]
fn a_beam_emitter_packs_its_jittered_joints_through_the_transform() {
    let j = BeamJitter {
        wander: 0.2,
        ..crackling(0.3, 20.0)
    };
    let seed = 0x1234_5678_9abc_def0u64;
    let t = Affine3A::from_scale_rotation_translation(
        Vec3::splat(2.0),
        Quat::from_rotation_y(0.7),
        Vec3::new(1.0, 2.0, 3.0),
    );
    for local in [false, true] {
        let mut e = arc(Some(j));
        e.offset = Vec3::new(0.5, 0.0, 0.0);
        if local {
            e.space = simple_effects::Space::Local;
        }
        let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), seed);
        let mut age = 0.0f32;
        for _ in 0..7 {
            fx.update(0.03, &Inputs::default(), t);
            age += 0.03;
        }
        // The core's joints in the instance's local space at the effect's age, then through
        // its transform: bit for bit.
        let want = beam::joints(
            &j,
            beam::seed(folded(seed), 0),
            age,
            Vec3::new(0.5, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -8.0),
            16,
            64,
        );
        let r = rows(&fx);
        assert_eq!(r.len(), 17);
        assert_eq!(fx.live(), 0, "no particles of its own");
        for (k, (row, joint)) in r.iter().zip(&want).enumerate() {
            assert_eq!(row.p, t.transform_point3(joint.position), "{local} {k}");
            assert_eq!((row.age, row.lifetime, row.seed), (0.0, 1.0, k as u32));
            assert_eq!((row.cut, row.last), (0.0, 0.0));
        }
        // Laid from the end to the origin; both ends where the straight beam has them.
        assert!((r[0].p - t.transform_point3(Vec3::new(0.0, 0.0, -8.0))).length() < 1e-5);
        assert!((r[16].p - t.transform_point3(Vec3::new(0.5, 0.0, 0.0))).length() < 1e-5);
        // And off the line in between.
        assert!((1..16).any(|k| {
            let on = r[0].p.lerp(r[16].p, k as f32 / 16.0);
            (r[k].p - on).length() > 0.05
        }));
    }
    assert_eq!(beam::seed(5, 2), hash_u32(5 ^ hash_u32(2 ^ 0x3c6e_f372)));
    // The jitter's own seed goes into the beam's.
    let own = BeamJitter { seed: 6, ..j };
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(arc(Some(own)))), seed);
    fx.update(0.03, &Inputs::default(), Affine3A::IDENTITY);
    let want = beam::joints(
        &own,
        beam::seed(folded(seed), 6),
        0.03,
        Vec3::ZERO,
        Vec3::new(0.0, 0.0, -8.0),
        16,
        64,
    );
    for (row, joint) in rows(&fx).iter().zip(&want) {
        assert_eq!(row.p, joint.position);
    }
}

// spec: SFX-223, SFX-012
#[test]
fn the_same_seed_and_steps_give_the_same_joints_bit_for_bit() {
    // Three beams of one effect: the second with the first's seed, the third with another.
    let named = |name: &str, seed: u32| {
        let mut e = arc(Some(BeamJitter { seed, ..forked(3) }));
        e.name = name.into();
        e
    };
    let def = Arc::new(
        EffectDef::new("t")
            .emitter(named("core", 0))
            .emitter(named("glow", 0))
            .emitter(named("other", 1)),
    );
    let run = |seed: u64| {
        let mut fx = EffectInstance::new(def.clone(), seed);
        let mut frames = Vec::new();
        for k in 0..40 {
            fx.update(
                0.016 + 0.001 * (k % 3) as f32,
                &Inputs::default(),
                Affine3A::from_translation(Vec3::X * k as f32 * 0.1),
            );
            frames.push(bits(&fx));
        }
        (frames, fx)
    };
    let (a, fx) = run(42);
    let (b, _) = run(42);
    assert_eq!(a, b);
    // Another instance seed is another shape.
    let (c, _) = run(43);
    assert_ne!(a.last(), c.last());
    // Emitters with the same jitter seed take the same shape (a core and its glow); another
    // seed is another arc.
    let (core, glow, other) = (rows_of(&fx, 0), rows_of(&fx, 1), rows_of(&fx, 2));
    assert_eq!(core, glow);
    assert_eq!(core.len(), other.len());
    assert!(core.iter().zip(&other).any(|(x, y)| x.p != y.p));
    // The shape holds between ticks (10 a second) and has changed 6 ticks on.
    let mut fx = EffectInstance::new(def.clone(), 42);
    fx.update(0.31, &Inputs::default(), Affine3A::IDENTITY);
    let at_31 = bits(&fx);
    fx.update(0.08, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(bits(&fx), at_31, "0.31 s and 0.39 s are one tick");
    fx.update(0.6, &Inputs::default(), Affine3A::IDENTITY);
    assert_ne!(bits(&fx), at_31);
}

// spec: SFX-223
#[test]
fn without_the_option_or_without_amplitude_the_beam_is_straight() {
    let straight = |e: EmitterDef| {
        let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), 9);
        fx.update(0.25, &Inputs::default(), Affine3A::IDENTITY);
        rows(&fx)
    };
    let plain = straight(arc(None));
    assert_eq!(plain.len(), 17);
    for (k, r) in plain.iter().enumerate() {
        // SFX-184's joints: evenly from the end to the origin, nothing cut.
        let on = Vec3::new(0.0, 0.0, -8.0).lerp(Vec3::ZERO, k as f32 / 16.0);
        assert_eq!(r.p, on);
        assert_eq!((r.cut, r.last, r.seed), (0.0, 0.0, k as u32));
    }
    // The option with no amplitude: the same line (the origin end exact).
    let still = straight(arc(Some(crackling(0.0, 20.0))));
    for (a, b) in plain.iter().zip(&still) {
        assert!((a.p - b.p).length() < 1e-5);
        assert_eq!((a.size, a.alpha, a.cut), (b.size, b.alpha, b.cut));
        assert!(close(a.s, b.s) && close(a.d, b.d));
    }
    // Only a ribbon's beam is jittered: the option on a particle emitter changes nothing.
    let particles = |jitter: Option<BeamJitter>| {
        let mut e = EmitterDef::new("p").rate(Prop::Const(40.0));
        e.beam_jitter = jitter;
        let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), 9);
        for _ in 0..10 {
            fx.update(0.05, &Inputs::default(), Affine3A::IDENTITY);
        }
        bits(&fx)
    };
    assert_eq!(particles(None), particles(Some(forked(4))));
    // Nor on a ribbon through its particles or its trail (a file may carry it there).
    for strip in [
        Strip::Particles,
        Strip::Trail {
            length: 1.0,
            spacing: 0.05,
        },
    ] {
        let band = |jitter: Option<BeamJitter>| {
            let mut e = arc(jitter).rate(Prop::Const(40.0));
            e.strip = strip;
            let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), 9);
            for k in 0..10 {
                fx.update(
                    0.05,
                    &Inputs::default(),
                    Affine3A::from_translation(Vec3::X * k as f32 * 0.2),
                );
            }
            assert!(fx.batches()[0].count > 1);
            bits(&fx)
        };
        assert_eq!(band(None), band(Some(forked(4))), "{strip:?}");
    }
    // A beam below a capacity of 2 draws nothing, jittered too.
    let mut tiny = arc(Some(forked(2)));
    tiny.capacity = 1;
    assert!(straight(tiny).is_empty());
    assert!(beam::joints(&forked(2), 1, 0.0, Vec3::ZERO, Vec3::X, 0, 64).is_empty());
}

// spec: SFX-224
#[test]
fn a_branch_forks_off_an_inner_joint_at_its_angle_and_length() {
    let k = BeamBranches {
        count: 1,
        length: 0.4,
        angle: 40.0,
        segments: 4,
        width: 0.5,
        brightness: 0.25,
    };
    let (origin, to) = (Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, -10.0));
    for (b, tick) in [(0u32, 0u32), (1, 0), (0, 7), (5, 123)] {
        let got = beam::branch(&k, 77, tick, b, origin, to, 16).unwrap();
        let h = |c: u32| beam::hash(77 ^ 0xa54f_f53a, b + 1, tick, c);
        assert_eq!(got.joint, 1 + h(0) % 15);
        assert!((1..16).contains(&got.joint));
        assert!(close(
            got.length,
            10.0 * 0.4 * (0.5 + 0.5 * beam::unit(h(1)))
        ));
        assert!(got.length >= 2.0 - 1e-5 && got.length <= 4.0 + 1e-5);
        // Turned 40° off the beam's direction, toward the seeded side.
        assert!(close(got.direction.length(), 1.0));
        let angle = got.direction.dot(Vec3::NEG_Z).acos().to_degrees();
        assert!((angle - 40.0).abs() < 1e-2, "{angle}");
        let (u, v) = beam::basis(to - origin);
        let q = beam::disc(h(2));
        let side = (u * q.x + v * q.y).normalize();
        let want = Vec3::NEG_Z * 40f32.to_radians().cos() + side * 40f32.to_radians().sin();
        assert!((got.direction - want).length() < 1e-5);
    }
    // Chosen anew with the tick; another branch is another one.
    let at = |b, tick| beam::branch(&k, 77, tick, b, origin, to, 16).unwrap();
    assert_ne!(at(0, 0), at(0, 1));
    assert_ne!(at(0, 0), at(1, 0));
    assert_eq!(at(2, 9), at(2, 9));
    // No inner joint, or no length: no branch.
    assert_eq!(beam::branch(&k, 77, 0, 0, origin, to, 1), None);
    assert_eq!(beam::branch(&k, 77, 0, 0, origin, origin, 16), None);
}

/// The strips of a beam's joints: each strip's joints in the batch's order.
fn strips(joints: &[BeamJoint]) -> Vec<Vec<BeamJoint>> {
    let mut out: Vec<Vec<BeamJoint>> = Vec::new();
    for j in joints {
        match out.last_mut() {
            Some(last) if last[0].strip == j.strip => last.push(*j),
            _ => out.push(vec![*j]),
        }
    }
    out
}

// spec: SFX-224
#[test]
fn branches_follow_the_main_line_each_from_its_tip_to_its_root() {
    let j = forked(3);
    let (origin, to) = (Vec3::ZERO, Vec3::new(0.0, 0.0, -8.0));
    let seed = 21;
    let time = 0.47;
    let joints = beam::joints(&j, seed, time, origin, to, 16, 64);
    let s = strips(&joints);
    assert_eq!(s.len(), 4);
    assert_eq!(joints.len(), 17 + 3 * 5);
    // The main line: from the end to the origin, as wide and bright as the emitter says.
    let main = beam::line(&j, seed, 0, time, origin, to, 16);
    assert_eq!(s[0].len(), 17);
    for (k, joint) in s[0].iter().enumerate() {
        assert_eq!(joint.position, main[16 - k]);
        assert_eq!((joint.strip, joint.width, joint.brightness), (0, 1.0, 1.0));
    }
    let tick = beam::tick(time, j.flicker);
    assert_eq!(tick, 4);
    for b in 0..3u32 {
        let strip = &s[b as usize + 1];
        let br = beam::branch(&j.branches, seed, tick, b, origin, to, 16).unwrap();
        // Its root, the last of its joints, is the main line's displaced joint, bit for bit.
        let root = main[br.joint as usize];
        assert_eq!(strip.len(), 5);
        assert_eq!(strip[4].position, root);
        // Its tip, the first, where its direction and length put it; jittered between as
        // strip b + 1.
        let tip = root + br.direction * br.length;
        assert_eq!(strip[0].position, tip);
        let line = beam::line(&j, seed, b + 1, time, root, tip, 4);
        for (k, joint) in strip.iter().enumerate() {
            assert_eq!(joint.position, line[4 - k]);
            assert_eq!(
                (joint.strip, joint.width, joint.brightness),
                (b + 1, 0.5, 0.25)
            );
        }
        // Within the beam's length: between half and all of 0.4 of it.
        let reach = (tip - root).length();
        assert!((1.6 - 1e-4..=3.2 + 1e-4).contains(&reach), "{reach}");
    }
    // A cut after every strip another follows, nowhere else.
    for (i, joint) in joints.iter().enumerate() {
        let ends = i + 1 < joints.len() && joints[i + 1].strip != joint.strip;
        assert_eq!(joint.cut, ends, "joint {i}");
    }
    assert!(!joints.last().unwrap().cut);
}

// spec: SFX-224
#[test]
fn branches_fit_the_capacity_whole_and_need_something_to_fork_off() {
    let (origin, to) = (Vec3::ZERO, Vec3::new(0.0, 0.0, -8.0));
    let n = |j: &BeamJitter, segments: u32, capacity: u32| {
        beam::joints(j, 1, 0.0, origin, to, segments, capacity).len()
    };
    // 9 joints of the line and 5 a branch: two fit 20, the third does not.
    assert_eq!(n(&forked(6), 8, 20), 9 + 2 * 5);
    assert_eq!(n(&forked(6), 8, 9), 9);
    assert_eq!(n(&forked(6), 8, 13), 9);
    assert_eq!(n(&forked(6), 8, 14), 14);
    // The line itself is capped as a beam's: capacity − 1 segments.
    assert_eq!(n(&forked(0), 8, 5), 5);
    // None: a count, segments or a length of 0, fewer than 2 segments, no length.
    assert_eq!(n(&forked(0), 8, 64), 9);
    let mut none = forked(3);
    none.branches.segments = 0;
    assert_eq!(n(&none, 8, 64), 9);
    let mut none = forked(3);
    none.branches.length = 0.0;
    assert_eq!(n(&none, 8, 64), 9);
    assert_eq!(n(&forked(3), 1, 64), 2);
    assert_eq!(
        beam::joints(&forked(3), 1, 0.0, origin, origin, 8, 64).len(),
        9
    );
}

proptest! {
    // spec: SFX-224
    #[test]
    fn every_branch_is_attached_to_an_inner_joint_and_stays_within_its_length(
        j in any_jitter(), count in 0u32..9, length in 0.0f32..1.0, angle in 0.0f32..180.0,
        segments in 1u32..12, n in 1u32..40, capacity in 0u32..200,
        seed in any::<u32>(), time in 0.0f32..100.0, a in any_point(), b in any_point(),
    ) {
        let j = BeamJitter {
            branches: BeamBranches { count, length, angle, segments, width: 0.5, brightness: 0.5 },
            ..j
        };
        let joints = beam::joints(&j, seed, time, a, b, n, capacity);
        prop_assert!(joints.len() <= capacity as usize);
        let s = strips(&joints);
        if s.is_empty() {
            prop_assert!(capacity < 2);
            return Ok(());
        }
        let main = &s[0];
        prop_assert_eq!(main.len() as u32, n.min(capacity - 1) + 1);
        prop_assert_eq!(main[0].position, b);
        prop_assert_eq!(main[main.len() - 1].position, a);
        prop_assert!(s.len() - 1 <= count as usize);
        let beam_length = (b - a).length();
        for (k, strip) in s.iter().enumerate().skip(1) {
            prop_assert_eq!(strip[0].strip as usize, k);
            prop_assert_eq!(strip.len() as u32, segments + 1);
            // The root is one of the main line's joints between its ends.
            let root = strip[strip.len() - 1].position;
            prop_assert!(main[1..main.len() - 1].iter().any(|m| m.position == root));
            // The tip no farther than `length` of the beam, no nearer than half of it.
            let reach = (strip[0].position - root).length();
            prop_assert!(reach <= beam_length * length * (1.0 + 1e-4) + 1e-4);
            prop_assert!(reach >= 0.5 * beam_length * length * (1.0 - 1e-4) - 1e-4);
            // Jittered as the beam: every joint within the amplitudes of the branch's line.
            for (i, joint) in strip.iter().rev().enumerate() {
                let on = root.lerp(strip[0].position, i as f32 / segments as f32);
                prop_assert!((joint.position - on).length() <= j.amplitude + j.wander + 1e-3);
            }
        }
        // Cuts between strips only.
        for (i, joint) in joints.iter().enumerate() {
            let ends = i + 1 < joints.len() && joints[i + 1].strip != joint.strip;
            prop_assert_eq!(joint.cut, ends);
        }
    }
}

// spec: SFX-224, SFX-225
#[test]
fn a_branch_is_drawn_thinner_and_dimmer_as_a_band_of_its_own() {
    let mut e = arc(Some(forked(2)));
    e.size = Prop::Const(0.4);
    e.color = Prop::Const(Vec4::new(1.0, 2.0, 3.0, 0.8));
    let seed = 5u64;
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), seed);
    fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
    let r = rows(&fx);
    let want = beam::joints(
        &forked(2),
        beam::seed(folded(seed), 0),
        0.1,
        Vec3::ZERO,
        Vec3::new(0.0, 0.0, -8.0),
        16,
        64,
    );
    assert_eq!(r.len(), 17 + 2 * 5);
    assert_eq!(r.len(), want.len());
    for (k, (row, joint)) in r.iter().zip(&want).enumerate() {
        assert_eq!(row.p, joint.position);
        // Its seed its index; a branch half as wide and a quarter as bright (its alpha).
        assert_eq!(row.seed, k as u32);
        let branch = joint.strip > 0;
        assert!(close(row.size, if branch { 0.2 } else { 0.4 }), "{k}");
        assert!(close(row.alpha, if branch { 0.2 } else { 0.8 }), "{k}");
        // The batch's last vec4: (s, d, cut, 0).
        assert_eq!(row.cut, f32::from(u8::from(joint.cut)), "{k}");
        assert_eq!(row.last, 0.0);
    }
    // Exactly two cuts: after the origin and after the first branch's root.
    let cuts: Vec<usize> = (0..r.len()).filter(|i| r[*i].cut == 1.0).collect();
    assert_eq!(cuts, [16, 21]);
    // Each strip its own run of `Strip`: 0 at its source (the origin, a branch's root), 1 at
    // its far end, its own length along it.
    for (first, last) in [(0usize, 16usize), (17, 21), (22, 26)] {
        assert_eq!((r[last].s, r[last].d), (0.0, 0.0));
        assert!(close(r[first].s, 1.0));
        let length: f32 = (first..last).map(|i| (r[i + 1].p - r[i].p).length()).sum();
        assert!((r[first].d - length).abs() < 1e-4);
        assert!((first..last).all(|i| r[i].s > r[i + 1].s));
    }
    // A property over `Strip` reads each strip's own place: a width falling along it.
    let mut e = arc(Some(forked(2)));
    e.size = Prop::Curve {
        input: Input::Strip,
        curve: Curve::linear(&[(0.0, 1.0), (1.0, 0.0)]),
    };
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), seed);
    fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
    let r = rows(&fx);
    assert!(close(r[16].size, 1.0) && close(r[0].size, 0.0));
    assert!(close(r[21].size, 0.5) && close(r[17].size, 0.0));
}

// spec: SFX-225
#[test]
fn a_cut_ends_the_band_its_direction_and_its_run() {
    let p: Vec<Vec3> = (0..5).map(|k| Vec3::new(k as f32, 0.0, 0.0)).collect();
    let cut = [false, false, true, false, false];
    // Joined but for the cut after joint 2 and the last joint.
    let joined: Vec<bool> = (0..5)
        .map(|j| ribbon::linked_cut(&p, &cut, j, 0.0))
        .collect();
    assert_eq!(joined, [true, true, false, true, false]);
    // A short or empty list of cuts: none beyond it.
    assert!(ribbon::linked_cut(&p, &[true], 1, 0.0));
    assert!(!ribbon::linked_cut(&p, &[true], 0, 0.0));
    // max_link still breaks it.
    assert!(!ribbon::linked_cut(&p, &cut, 0, 0.5));
    // Each run by itself: the source (its last joint) 0, its oldest 1.
    let s = ribbon::strip_cut(&p, &cut, 0.0);
    assert_eq!(
        s,
        [(1.0, 2.0), (0.5, 1.0), (0.0, 0.0), (1.0, 1.0), (0.0, 0.0)]
    );
    // The segment after the cut collapses; the bands on either side end as bands of their own.
    let size = [0.5f32; 5];
    let eye = Vec3::new(2.0, 0.0, 10.0);
    let c = Vec2::new(0.5, 0.5);
    assert_eq!(ribbon::corner_cut(&p, &cut, &size, 2, c, eye, 0.0), None);
    for (i, c) in [
        (1, Vec2::new(0.5, 0.5)),
        (1, Vec2::new(-0.5, -0.5)),
        (0, Vec2::new(0.5, -0.5)),
    ] {
        assert_eq!(
            ribbon::corner_cut(&p, &cut, &size, i, c, eye, 0.0),
            ribbon::corner(&p[..3], &size[..3], i, c, eye, 0.0),
            "{i} {c}"
        );
    }
    for c in [Vec2::new(0.5, -0.5), Vec2::new(-0.5, 0.5)] {
        assert_eq!(
            ribbon::corner_cut(&p, &cut, &size, 3, c, eye, 0.0),
            ribbon::corner(&p[3..], &size[3..], 0, c, eye, 0.0)
        );
    }
    // A bent band: the direction at the cut joint is its own run's, not the next run's.
    let bent = [
        Vec3::ZERO,
        Vec3::X,
        Vec3::new(1.0, 5.0, 0.0),
        Vec3::new(2.0, 5.0, 0.0),
    ];
    let cut = [false, true, false, false];
    let end = ribbon::corner_cut(&bent, &cut, &size, 0, Vec2::new(0.5, 0.5), eye, 0.0).unwrap();
    assert!(close(end.x, 1.0), "across +X only: {end}");
}

proptest! {
    // spec: SFX-225
    #[test]
    fn without_cuts_a_band_is_as_before(
        places in proptest::collection::vec((-9.0f32..9.0, -9.0f32..9.0, -9.0f32..9.0), 0..24),
        max_link in prop_oneof![Just(0.0f32), 0.5f32..12.0],
        cx in -0.5f32..0.5, far in any::<bool>(),
    ) {
        let p: Vec<Vec3> = places.into_iter().map(|(x, y, z)| Vec3::new(x, y, z)).collect();
        let none = vec![false; p.len()];
        let size = vec![0.7f32; p.len()];
        let eye = Vec3::new(0.0, 3.0, 30.0);
        let c = Vec2::new(cx, if far { 0.5 } else { -0.5 });
        prop_assert_eq!(ribbon::strip_cut(&p, &none, max_link), ribbon::strip(&p, max_link));
        for j in 0..p.len() {
            prop_assert_eq!(ribbon::linked_cut(&p, &none, j, max_link), ribbon::linked(&p, j, max_link));
            prop_assert_eq!(
                ribbon::corner_cut(&p, &none, &size, j, c, eye, max_link),
                ribbon::corner(&p, &size, j, c, eye, max_link)
            );
        }
        // A cut everywhere: every joint a run of its own.
        let all = vec![true; p.len()];
        prop_assert!(ribbon::strip_cut(&p, &all, max_link).iter().all(|x| *x == (0.0, 0.0)));
        prop_assert!((0..p.len()).all(|j| ribbon::corner_cut(&p, &all, &size, j, c, eye, max_link).is_none()));
    }
}

// spec: SFX-226
#[test]
fn the_jitter_is_off_by_default_listed_documented_and_round_trips() {
    let mut def = EffectDef::new("t").emitter(arc(None));
    assert_eq!(def.emitters[0].beam_jitter, None);
    let plain = io::to_ron(&def).unwrap();
    assert!(!plain.contains("beam_jitter"), "{plain}");
    let list = param::params(&def);
    let p = list.iter().find(|p| p.path == "arc.strip.jitter").unwrap();
    assert!(p.value == 0.0 && p.structural && !p.title.is_empty());
    assert!(p.description.contains("lightning"));
    assert!(!list.iter().any(|p| p.path.starts_with("arc.strip.jitter.")));
    // Only a beam has it.
    let mut trail = arc(None);
    trail.strip = Strip::Trail {
        length: 1.0,
        spacing: 0.1,
    };
    let other = EffectDef::new("t").emitter(trail);
    assert!(
        !param::params(&other)
            .iter()
            .any(|p| p.path.contains("strip.jitter"))
    );
    // On is structural (its numbers appear) and gives the default.
    assert!(param::set(&mut def, "arc.strip.jitter", 1.0).unwrap());
    let default = BeamJitter {
        amplitude: 0.3,
        flicker: 20.0,
        taper: 0.25,
        wander: 0.0,
        wander_scale: 2.0,
        wander_speed: 0.5,
        seed: 0,
        branches: BeamBranches {
            count: 0,
            length: 0.3,
            angle: 30.0,
            segments: 6,
            width: 0.5,
            brightness: 0.5,
        },
    };
    assert_eq!(def.emitters[0].beam_jitter, Some(default));
    assert_eq!(BeamJitter::default(), default);
    let numbers = [
        ("amplitude", 0.45),
        ("flicker", 12.0),
        ("taper", 0.1),
        ("wander", 0.2),
        ("wander_scale", 3.0),
        ("wander_speed", 1.5),
        ("seed", 4.0),
        ("branches.count", 3.0),
        ("branches.length", 0.5),
        ("branches.angle", 45.0),
        ("branches.segments", 5.0),
        ("branches.width", 0.6),
        ("branches.brightness", 0.4),
    ];
    // Each number's kind with its typical range, and its unit.
    use param::ParamKind::{Float, Int};
    let float = |min, max| Float { min, max };
    let int = |min, max| Int {
        min,
        max,
        hard: false,
    };
    let kinds = [
        ("amplitude", float(0.0, 2.0), "units"),
        ("flicker", float(0.0, 60.0), "1/s"),
        ("taper", float(0.0, 0.5), "0..1"),
        ("wander", float(0.0, 2.0), "units"),
        ("wander_scale", float(0.1, 10.0), "units"),
        ("wander_speed", float(0.0, 5.0), "1/s"),
        ("seed", int(0, 64), ""),
        ("branches.count", int(0, 16), ""),
        ("branches.length", float(0.0, 1.0), "0..1"),
        ("branches.angle", float(0.0, 90.0), "deg"),
        ("branches.segments", int(1, 32), ""),
        ("branches.width", float(0.0, 1.0), "0..1"),
        ("branches.brightness", float(0.0, 1.0), "0..1"),
    ];
    let list = param::params(&def);
    assert_eq!(
        list.iter()
            .filter(|p| p.path.starts_with("arc.strip.jitter."))
            .count(),
        kinds.len()
    );
    for (name, kind, unit) in kinds {
        let path = format!("arc.strip.jitter.{name}");
        let p = list.iter().find(|p| p.path == path).unwrap();
        assert_eq!((p.kind, p.unit.as_str()), (kind, unit), "{path}");
    }
    for (name, v) in numbers {
        let path = format!("arc.strip.jitter.{name}");
        let p = list.iter().find(|p| p.path == path).unwrap();
        assert!(!p.title.is_empty() && !p.description.is_empty(), "{path}");
        assert!(!p.structural, "{path}");
        assert_eq!(param::set(&mut def, &path, v), Ok(false), "{path}");
        assert_eq!(param::get(&def, &path), Some(v));
    }
    let set = BeamJitter {
        amplitude: 0.45,
        flicker: 12.0,
        taper: 0.1,
        wander: 0.2,
        wander_scale: 3.0,
        wander_speed: 1.5,
        seed: 4,
        branches: BeamBranches {
            count: 3,
            length: 0.5,
            angle: 45.0,
            segments: 5,
            width: 0.6,
            brightness: 0.4,
        },
    };
    assert_eq!(def.emitters[0].beam_jitter, Some(set));
    // Refused, changing nothing: numbers below 0, a taper or a branch length beyond 1.
    let before = def.clone();
    for (name, v) in [
        ("amplitude", -0.1),
        ("flicker", -1.0),
        ("taper", 1.5),
        ("taper", -0.1),
        ("wander", -0.1),
        ("wander_scale", -1.0),
        ("branches.length", 1.5),
        ("branches.length", -0.5),
        ("branches.width", -0.1),
        ("branches.brightness", -0.1),
        ("amplitude", f32::NAN),
    ] {
        let path = format!("arc.strip.jitter.{name}");
        assert!(param::set(&mut def, &path, v).is_err(), "{path} = {v}");
        assert_eq!(def, before);
    }
    assert!(param::validate(&def).is_ok());
    // RON and Rust, both ways.
    let text = io::to_ron(&def).unwrap();
    assert!(
        text.contains("beam_jitter: Some(BeamJitter(") && text.contains("branches: BeamBranches("),
        "{text}"
    );
    assert_eq!(io::from_ron(&text).unwrap(), def);
    let rust = codegen::to_rust(&def);
    assert!(
        rust.contains(
            "beam_jitter: Some(BeamJitter { amplitude: 0.45, flicker: 12.0, taper: 0.1, \
             wander: 0.2, wander_scale: 3.0, wander_speed: 1.5, seed: 4, branches: BeamBranches { \
             count: 3, length: 0.5, angle: 45.0, segments: 5, width: 0.6, brightness: 0.4 } })"
        ),
        "{rust}"
    );
    // The literal the export writes is this value.
    let written = Some(BeamJitter {
        amplitude: 0.45,
        flicker: 12.0,
        taper: 0.1,
        wander: 0.2,
        wander_scale: 3.0,
        wander_speed: 1.5,
        seed: 4,
        branches: BeamBranches {
            count: 3,
            length: 0.5,
            angle: 45.0,
            segments: 5,
            width: 0.6,
            brightness: 0.4,
        },
    });
    assert_eq!(written, def.emitters[0].beam_jitter);
    assert!(!codegen::to_rust(&EffectDef::new("t").emitter(arc(None))).contains("beam_jitter"));
    // A file with some of its numbers reads the rest as the defaults.
    let some = plain.replacen(
        "            size:",
        "            beam_jitter: Some((amplitude: 0.7, branches: (count: 2))),\n            size:",
        1,
    );
    assert_ne!(some, plain);
    let read = io::from_ron(&some).unwrap();
    assert_eq!(
        read.emitters[0].beam_jitter,
        Some(BeamJitter {
            amplitude: 0.7,
            branches: BeamBranches {
                count: 2,
                ..BeamBranches::default()
            },
            ..BeamJitter::default()
        })
    );
    // An unknown number in it is refused.
    let wrong = plain.replacen(
        "            size:",
        "            beam_jitter: Some((amplitud: 0.7)),\n            size:",
        1,
    );
    assert!(io::from_ron(&wrong).is_err());
    // Another strip takes the jitter away (its list would not show it); the beam chosen again
    // is a straight one.
    let mut other = def.clone();
    assert!(param::set(&mut other, "arc.strip", 1.0).unwrap());
    assert_eq!(other.emitters[0].beam_jitter, None);
    assert!(!io::to_ron(&other).unwrap().contains("beam_jitter"));
    assert!(param::set(&mut other, "arc.strip", 2.0).unwrap());
    assert_eq!(other.emitters[0].beam_jitter, None);
    // Setting the strip to what it is keeps it.
    let mut same = def.clone();
    param::set(&mut same, "arc.strip", 2.0).unwrap();
    assert_eq!(same, def);
    // Off again: gone from the list and the file; the builder sets it.
    assert!(param::set(&mut def, "arc.strip.jitter", 0.0).unwrap());
    assert_eq!(def.emitters[0].beam_jitter, None);
    assert_eq!(io::to_ron(&def).unwrap(), plain);
    assert_eq!(EmitterDef::new("b").beam_jitter(set).beam_jitter, Some(set));
}

// spec: SFX-226
#[test]
fn the_jitter_s_numbers_can_be_animated() {
    let e = arc(Some(crackling(0.5, 0.0)));
    for path in [
        "strip.jitter.amplitude",
        "strip.jitter.flicker",
        "strip.jitter.wander",
        "strip.jitter.branches.count",
        "strip.jitter.branches.length",
    ] {
        assert!(animate::animatable(&e, path), "{path}");
    }
    assert!(!animate::animatable(&arc(None), "strip.jitter.amplitude"));
    // The amplitude from the intensity: straight at 0, thrown as far as the core says at 1.
    let e = e.animate(
        "strip.jitter.amplitude",
        Prop::Curve {
            input: Input::Intensity,
            curve: Curve::linear(&[(0.0, 0.0), (1.0, 0.5)]),
        },
    );
    let run = |intensity: f32| {
        let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e.clone())), 3);
        let inputs = Inputs {
            intensity,
            ..Inputs::default()
        };
        fx.update(0.1, &inputs, Affine3A::IDENTITY);
        rows(&fx)
    };
    let (calm, wild) = (run(0.0), run(1.0));
    let off = |r: &[Row]| {
        (0..17)
            .map(|k| (r[k].p - Vec3::new(0.0, 0.0, -8.0 + 0.5 * k as f32)).length())
            .fold(0.0f32, f32::max)
    };
    assert!(off(&calm) < 1e-5, "{}", off(&calm));
    let want = beam::joints(
        &crackling(0.5, 0.0),
        beam::seed(folded(3), 0),
        0.1,
        Vec3::ZERO,
        Vec3::new(0.0, 0.0, -8.0),
        16,
        64,
    );
    assert!(
        off(&wild) > 0.2 && off(&wild) <= 0.5 + 1e-5,
        "{}",
        off(&wild)
    );
    for (row, joint) in wild.iter().zip(&want) {
        assert!((row.p - joint.position).length() < 1e-5);
    }
}

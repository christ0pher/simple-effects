//! SE1's curve modes (spec simple_effects.md SFX-049..SFX-056): the rise/fall eases, Hermite
//! and Bézier keys with tangents, the loop modes, a curve of curves' blend, the sampling table
//! and the files. The `retail_*` tests compare the curves, built as FX2 will build them from
//! alchemy's ramps, with a transcription of alchemy_ramp.cpp's formulas (in double precision,
//! as the x87 keeps them) here in the test.

use proptest::prelude::*;
use simple_effects::glam::{Vec3, Vec4};
use simple_effects::{
    Curve, Curve2, EffectDef, EmitterDef, Input, Interp, Key, Loop, LoopSide, Prop, TangentPreset,
    TangentSide, Tangents, codegen, io, param,
};

fn close(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol * (1.0 + a.abs().max(b.abs()))
}

// ---- SFX-049 --------------------------------------------------------------------------------

// spec: SFX-049
#[test]
fn ease_by_rise_and_fall_pick_ease_in_by_the_direction() {
    let up = Curve::from_points(Interp::EaseByRise, &[(0.0, 0.0), (1.0, 10.0), (2.0, 0.0)]);
    assert_eq!(up.eval(0.5), 2.5); // rising: ease in, 10·0.25
    assert_eq!(up.eval(1.5), 2.5); // falling: ease out, 10 - 10·0.75
    let down = Curve::from_points(Interp::EaseByFall, &[(0.0, 0.0), (1.0, 10.0), (2.0, 0.0)]);
    assert_eq!(down.eval(0.5), 7.5); // rising: ease out
    assert_eq!(down.eval(1.5), 7.5); // falling: ease in, 10 - 10·0.25
    // A vector rises by the sum of its components.
    let c = Curve::from_points(
        Interp::EaseByRise,
        &[
            (0.0, Vec3::new(1.0, 0.0, 0.0)),
            (1.0, Vec3::new(0.0, 0.0, 2.0)),
        ],
    );
    assert_eq!(c.eval(0.5), Vec3::new(0.75, 0.0, 0.5));
    // Equal values: neither rises nor falls, ease out (flat anyway).
    let flat = Curve::from_points(Interp::EaseByRise, &[(0.0, 3.0), (1.0, 3.0)]);
    assert_eq!(flat.eval(0.3), 3.0);
}

// ---- SFX-050, SFX-051 -------------------------------------------------------------------------

/// Strictly increasing times with gaps of at least `gap`, and values in `-1..1`.
fn keys_strategy(n: std::ops::Range<usize>, gap: f32) -> impl Strategy<Value = Vec<(f32, f32)>> {
    prop::collection::vec((gap..1.0f32, -1.0f32..1.0), n).prop_map(|v| {
        let mut t = 0.0;
        v.into_iter()
            .map(|(dt, y)| {
                let k = (t, y);
                t += dt;
                k
            })
            .collect()
    })
}

// spec: SFX-050
#[test]
fn a_hermite_segment_is_the_cubic_through_its_slopes() {
    let c = Curve::new(vec![
        Key::hermite(0.0, 1.0, 0.0, 2.0),
        Key::hermite(2.0, 3.0, -1.0, 0.0),
    ]);
    // h00 a + h10 m0 span + h01 b + h11 m1 span at u = 0.25.
    let u: f32 = 0.25;
    let (h00, h10, h01, h11) = (
        2.0 * u.powi(3) - 3.0 * u * u + 1.0,
        u.powi(3) - 2.0 * u * u + u,
        3.0 * u * u - 2.0 * u.powi(3),
        u.powi(3) - u * u,
    );
    let want = h00 * 1.0 + h10 * 2.0 * 2.0 + h01 * 3.0 + -h11 * 2.0;
    assert!(close(c.eval(0.5), want, 1e-6));
    assert_eq!(c.eval(0.0), 1.0);
    assert_eq!(c.eval(2.0), 3.0);
    // Overshoot is allowed: the out-slope of 2 lifts the start above the line.
    assert!(c.eval(0.25) > 1.0 + 0.25);
}

// spec: SFX-050
#[test]
fn automatic_tangents_are_catmull_rom() {
    let c = Curve::hermite(&[(0.0, 0.0), (1.0, 2.0), (3.0, 2.0), (4.0, 10.0)]);
    assert_eq!(c.auto_slope(0), 2.0); // one-sided
    assert_eq!(c.auto_slope(1), 2.0 / 3.0); // (2 - 0) / (3 - 0)
    assert_eq!(c.auto_slope(2), 8.0 / 3.0); // (10 - 2) / (4 - 1)
    assert_eq!(c.auto_slope(3), 8.0);
    assert_eq!(Curve::hermite(&[(0.0, 5.0)]).auto_slope(0), 0.0);
    assert_eq!(c.tangents(1), Tangents::new(2.0 / 3.0, 2.0 / 3.0));
}

proptest! {
    // spec: SFX-050
    #[test]
    fn hermite_curves_are_continuous_and_follow_their_slopes_at_the_keys(
        keys in keys_strategy(2..7, 0.25),
        slopes in prop::collection::vec((-2.0f32..2.0, -2.0f32..2.0, any::<bool>()), 7),
    ) {
        let curve = Curve::new(
            keys.iter()
                .zip(&slopes)
                .map(|(&(t, v), &(i, o, explicit))| {
                    let k = Key::with(t, v, Interp::Hermite);
                    if explicit { k.with_tangents(Tangents::new(i, o)) } else { k }
                })
                .collect(),
        );
        let h = 2e-4;
        for (k, key) in curve.keys().iter().enumerate() {
            // C0: the value at the key from both sides.
            if k > 0 {
                prop_assert!((curve.eval(key.t - 1e-5) - key.value).abs() < 2e-3);
            }
            if k + 1 < keys.len() {
                prop_assert!((curve.eval(key.t + 1e-5) - key.value).abs() < 2e-3);
            }
            // The segments leave and arrive along the key's tangents.
            let t = curve.tangents(k);
            if k + 1 < keys.len() {
                let right = (curve.eval(key.t + h) - curve.eval(key.t)) / h;
                prop_assert!((right - t.out_slope).abs() < 0.08, "{right} vs {}", t.out_slope);
            }
            if k > 0 {
                let left = (curve.eval(key.t) - curve.eval(key.t - h)) / h;
                prop_assert!((left - t.in_slope).abs() < 0.08, "{left} vs {}", t.in_slope);
            }
            // C1 where in = out (automatic tangents always).
            if key.tangents.is_none() {
                prop_assert_eq!(t.in_slope, t.out_slope);
            }
        }
    }

    // spec: SFX-051
    #[test]
    fn bezier_segments_end_on_their_keys_and_thirds_are_hermite(
        keys in keys_strategy(2..6, 0.25),
        tans in prop::collection::vec((-2.0f32..2.0, -2.0f32..2.0, 0.0f32..1.0, 0.0f32..1.0), 6),
    ) {
        let make = |interp, third: bool| Curve::new(
            keys.iter()
                .zip(&tans)
                .map(|(&(t, v), &(i, o, wi, wo))| {
                    let (wi, wo) = if third { (1.0 / 3.0, 1.0 / 3.0) } else { (wi, wo) };
                    Key::with(t, v, interp).with_tangents(Tangents::new(i, o).weights(wi, wo))
                })
                .collect(),
        );
        let bezier = make(Interp::Bezier, false);
        for (k, key) in bezier.keys().iter().enumerate() {
            prop_assert_eq!(bezier.eval(key.t), key.value);
            if k > 0 {
                prop_assert!((bezier.eval(key.t - 1e-5) - key.value).abs() < 5e-3);
            }
            let x = key.t + 0.37 * bezier.segment_span(k, TangentSide::Out).unwrap_or(0.0);
            prop_assert!(bezier.eval(x).is_finite());
        }
        let (b3, h) = (make(Interp::Bezier, true), make(Interp::Hermite, true));
        let (t0, tl) = (keys[0].0, keys[keys.len() - 1].0);
        for p in 0..=50 {
            let x = t0 + (tl - t0) * p as f32 / 50.0;
            prop_assert_eq!(b3.eval(x), h.eval(x));
        }
    }
}

// spec: SFX-051
#[test]
fn bezier_weights_near_a_third_solve_to_the_hermite_curve() {
    let w = 1.0 / 3.0 + 1e-4;
    let k = |t, v, i, o| {
        Key::with(t, v, Interp::Bezier).with_tangents(Tangents::new(i, o).weights(w, w))
    };
    let b = Curve::new(vec![k(0.0, 0.0, 1.0, 3.0), k(1.0, 1.0, -2.0, 0.5)]);
    let h = Curve::new(vec![
        Key::hermite(0.0, 0.0, 1.0, 3.0),
        Key::hermite(1.0, 1.0, -2.0, 0.5),
    ]);
    for p in 0..=20 {
        let x = p as f32 / 20.0;
        assert!((b.eval(x) - h.eval(x)).abs() < 2e-3, "{x}");
    }
    // Long handles hold the slope longer: with weight 1, early values follow the out-slope
    // further than Hermite does.
    let long = Curve::new(vec![
        Key::with(0.0, 0.0, Interp::Bezier)
            .with_tangents(Tangents::new(0.0, 0.0).weights(1.0, 1.0)),
        Key::with(1.0, 1.0, Interp::Bezier)
            .with_tangents(Tangents::new(0.0, 0.0).weights(1.0, 1.0)),
    ]);
    let short = Curve::new(vec![
        Key::hermite(0.0, 0.0, 0.0, 0.0),
        Key::hermite(1.0, 1.0, 0.0, 0.0),
    ]);
    assert!(long.eval(0.2) < short.eval(0.2));
    assert!(long.eval(0.8) > short.eval(0.8));
    // Where the time's derivative is 0 (the middle, with both weights 1) the solve is coarser.
    // (x − ½ grows as (s − ½)³ there, so f32 pins s to a few thousandths).
    assert!((long.eval(0.5) - 0.5).abs() < 1e-2);
}

// ---- SFX-052 ----------------------------------------------------------------------------------

proptest! {
    // spec: SFX-052
    #[test]
    fn repeat_is_periodic_and_repeat_offset_shifts_by_a_period(
        keys in keys_strategy(2..6, 0.1),
        x in -3.0f32..6.0,
        interp in prop::sample::select(vec![Interp::Linear, Interp::Smooth, Interp::Hermite]),
    ) {
        let base = Curve::from_points(interp, &keys);
        let (t0, tl) = (keys[0].0, keys[keys.len() - 1].0);
        let span = tl - t0;
        let rep = base.clone().with_loops(Loop::Repeat, Loop::Repeat);
        let x = t0 + x * span;
        prop_assert!(close(rep.eval(x + span), rep.eval(x), 2e-3), "{x}");
        let off = base.with_loops(Loop::RepeatOffset, Loop::RepeatOffset);
        let rise = keys[keys.len() - 1].1 - keys[0].1;
        prop_assert!(close(off.eval(x + span), off.eval(x) + rise, 2e-3), "{x}");
    }

    // spec: SFX-052
    #[test]
    fn ping_pong_mirrors_about_each_end(
        keys in keys_strategy(2..6, 0.1),
        d in 0.0f32..1.0,
        k in 0u32..3,
    ) {
        let c = Curve::from_points(Interp::Smooth, &keys).with_loops(Loop::PingPong, Loop::PingPong);
        let (t0, tl) = (keys[0].0, keys[keys.len() - 1].0);
        let span = tl - t0;
        let d = d * span;
        // Mirrored about the last key and about the first.
        prop_assert!(close(c.eval(tl + d), c.eval(tl - d), 2e-3));
        prop_assert!(close(c.eval(t0 - d), c.eval(t0 + d), 2e-3));
        // A period of two spans.
        let x = t0 + d + k as f32 * span;
        prop_assert!(close(c.eval(x + 2.0 * span), c.eval(x), 2e-3));
    }
}

// spec: SFX-052
#[test]
fn extrapolate_goes_on_along_the_end_slopes_and_clamp_holds() {
    let c = Curve::new(vec![
        Key::hermite(0.0, 1.0, 2.0, 0.0),
        Key::hermite(1.0, 2.0, 0.0, -3.0),
    ])
    .with_loops(Loop::Extrapolate, Loop::Extrapolate);
    assert_eq!(c.eval(-0.5), 1.0 - 2.0 * 0.5);
    assert_eq!(c.eval(3.0), 2.0 - 3.0 * 2.0);
    // Automatic slopes at the ends: the one-sided secant.
    let lin = Curve::linear(&[(0.0, 0.0), (2.0, 4.0)]).with_loops(Loop::Extrapolate, Loop::Clamp);
    assert_eq!(lin.eval(-1.0), -2.0);
    assert_eq!(lin.eval(9.0), 4.0);
    // One key: only extrapolate leaves its value (with a zero automatic slope: still it).
    let one = Curve::new(vec![Key::hermite(0.0, 5.0, 1.0, 1.0)])
        .with_loops(Loop::Repeat, Loop::Extrapolate);
    assert_eq!(one.eval(-3.0), 5.0);
    assert_eq!(one.eval(2.0), 7.0);
    // NaN reads the first key on every mode.
    assert_eq!(c.eval(f32::NAN), 1.0);
}

// spec: SFX-052
#[test]
fn a_whole_negative_period_lands_on_the_last_key() {
    // x − t0 = −span exactly: remainder 0, the period −2, the point on the last key.
    let c = Curve::linear(&[(0.0, 0.0), (1.0, 1.0)]).with_loops(Loop::RepeatOffset, Loop::Clamp);
    assert_eq!(c.eval(-1.0), -1.0);
    assert_eq!(c.eval(-0.5), -0.5);
    assert_eq!(c.eval(-2.25), -2.25);
}

// ---- SFX-053 ----------------------------------------------------------------------------------

// spec: SFX-053
#[test]
fn handles_set_slopes_and_weights_and_presets_set_tangents() {
    let mut c = Curve::from_points(Interp::Bezier, &[(0.0, 0.0), (2.0, 1.0), (3.0, 0.0)]);
    let (dt, dv) = c.handle(1, TangentSide::Out).unwrap();
    assert!(close(dt, 1.0 / 3.0, 1e-6));
    assert!(close(dv, c.auto_slope(1) * dt, 1e-6));
    assert!(c.handle(0, TangentSide::In).is_none());
    assert!(c.handle(2, TangentSide::Out).is_none());
    // A handle half the next segment long, rising by 1: slope 2, weight 0.5; the in-side keeps
    // its automatic slope, now stored.
    let auto = c.auto_slope(1);
    assert!(c.set_handle(1, TangentSide::Out, 0.5, 1.0));
    let t = c.keys()[1].tangents.unwrap();
    assert_eq!((t.out_slope, t.out_weight, t.in_slope), (2.0, 0.5, auto));
    // An in-handle: its offset is backwards; the slope is dv/dt either way.
    assert!(c.set_handle(1, TangentSide::In, -1.0, -3.0));
    let t = c.keys()[1].tangents.unwrap();
    assert_eq!((t.in_slope, t.in_weight), (3.0, 0.5));
    assert!(!c.set_handle(1, TangentSide::In, 0.0, 1.0));
    assert!(!c.set_handle(9, TangentSide::In, 1.0, 1.0));
    // Presets.
    assert!(c.set_tangent_preset(Some(1), TangentPreset::Flat));
    let t = c.keys()[1].tangents.unwrap();
    assert_eq!((t.in_slope, t.out_slope, t.in_weight), (0.0, 0.0, 0.5));
    assert!(c.set_tangent_preset(None, TangentPreset::Linear));
    assert_eq!(c.keys()[1].tangents.unwrap().in_slope, 0.5);
    assert_eq!(c.keys()[1].tangents.unwrap().out_slope, -1.0);
    assert!(c.set_tangent_preset(None, TangentPreset::CatmullRom));
    assert_eq!(c.keys()[1].tangents.unwrap().in_slope, c.auto_slope(1));
    assert!(c.set_tangent_preset(None, TangentPreset::Auto));
    assert!(c.keys().iter().all(|k| k.tangents.is_none()));
    assert!(!c.set_tangent_preset(Some(3), TangentPreset::Auto));
    // A moved key keeps its tangents.
    c.set_tangents(0, Some(Tangents::new(1.0, 1.0)));
    let j = c.move_key(0, 2.5, 7.0).unwrap();
    assert_eq!(c.keys()[j].tangents, Some(Tangents::new(1.0, 1.0)));
}

// spec: SFX-053
#[test]
fn tangent_and_loop_parameters_are_listed_explained_and_set() {
    let mut def = EffectDef::new("t").emitter(EmitterDef::new("e").size(Prop::curve(
        Input::ParticleAgeNorm,
        Curve::from_points(Interp::Hermite, &[(0.0, 1.0), (1.0, 2.0)]),
    )));
    let at = |def: &EffectDef, p: &str| param::params(def).into_iter().find(|q| q.path == p);
    for p in [
        "e.size.before",
        "e.size.after",
        "e.size.bake",
        "e.size.keys[0].tangents",
    ] {
        let q = at(&def, p).unwrap_or_else(|| panic!("{p}"));
        assert!(!q.title.is_empty() && !q.description.is_empty(), "{p}");
    }
    assert!(at(&def, "e.size.keys[0].in_slope").is_none());
    // Explicit tangents: the automatic ones stored, and their values listed.
    assert!(param::set(&mut def, "e.size.keys[0].tangents", 1.0).unwrap());
    let slope = at(&def, "e.size.keys[0].out_slope").unwrap();
    assert_eq!(slope.value, 1.0);
    assert!(slope.unit.contains("per"), "{}", slope.unit);
    param::set(&mut def, "e.size.keys[0].out_weight", 7.0).unwrap();
    assert_eq!(at(&def, "e.size.keys[0].out_weight").unwrap().value, 1.0);
    param::set(&mut def, "e.size.after", 3.0).unwrap();
    param::set(&mut def, "e.size.bake", 64.0).unwrap();
    let Prop::Curve { curve, .. } = &def.emitters[0].size else {
        panic!()
    };
    assert_eq!(curve.after(), Loop::PingPong);
    assert!(curve.is_baked());
    param::set(&mut def, "e.size.keys[0].tangents", 0.0).unwrap();
    assert!(at(&def, "e.size.keys[0].out_slope").is_none());
}

// spec: SFX-055
#[test]
fn a_parameter_edit_rebuilds_the_table() {
    let mut def = EffectDef::new("t").emitter(EmitterDef::new("e").size(Prop::curve(
        Input::ParticleAgeNorm,
        Curve::from_points(Interp::Smooth, &[(0.0, 1.0), (0.5, 2.0), (1.0, 1.0)]).with_bake(64),
    )));
    let size = |def: &EffectDef| match &def.emitters[0].size {
        Prop::Curve { curve, .. } => curve.clone(),
        _ => panic!(),
    };
    for (path, v) in [
        ("e.size.keys[1].value", 5.0),
        ("e.size.keys[1].t", 0.3),
        ("e.size.keys[1].interp", 1.0),
    ] {
        param::set(&mut def, path, v).unwrap();
        let c = size(&def);
        // The same keys baked afresh: the edited curve's table must be theirs.
        let fresh = Curve::new(c.keys().to_vec()).with_bake(64);
        assert!(c.is_baked(), "{path}");
        for i in 0..=40 {
            let x = i as f32 / 40.0;
            assert_eq!(c.eval(x), fresh.eval(x), "{path} at {x}: a stale table");
        }
    }
}

// ---- SFX-054 ----------------------------------------------------------------------------------

// spec: SFX-054
#[test]
fn a_curve_of_curves_blends_by_its_blend_mode() {
    let c = |blend| {
        Curve2::new(vec![
            (0.0, Curve::constant(0.0f32)),
            (1.0, Curve::constant(10.0)),
        ])
        .with_blend(blend)
    };
    assert_eq!(c(Interp::Linear).eval(0.5, 0.0), 5.0);
    assert_eq!(c(Interp::Step).eval(0.9, 0.0), 0.0);
    assert_eq!(c(Interp::EaseIn).eval(0.5, 0.0), 2.5);
    assert_eq!(c(Interp::EaseByRise).eval(0.5, 0.0), 2.5);
    assert_eq!(c(Interp::EaseByFall).eval(0.5, 0.0), 7.5);
    // validate refuses a non-blending mode.
    let def = EffectDef::new("b").emitter(EmitterDef::new("e").size(Prop::Curve2 {
        outer: Input::Intensity,
        inner: Input::ParticleAgeNorm,
        curves: c(Interp::Hermite),
    }));
    let errors = param::validate(&def).unwrap_err();
    assert!(
        errors.iter().any(|e| e.path == "e.size.blend"),
        "{errors:?}"
    );
    let mut ok = def.clone();
    param::set(&mut ok, "e.size.blend", 4.0).unwrap();
    assert!(param::validate(&ok).is_ok());
}

// ---- SFX-055 ----------------------------------------------------------------------------------

proptest! {
    // spec: SFX-055
    #[test]
    fn a_table_stays_within_its_lipschitz_bound(
        keys in keys_strategy(2..8, 0.05),
        interp in prop::sample::select(vec![Interp::Linear, Interp::Smooth, Interp::Hermite, Interp::EaseIn]),
        samples in prop::sample::select(vec![16u32, 64, 256, 1024]),
    ) {
        let direct = Curve::from_points(interp, &keys);
        let baked = direct.clone().with_bake(samples);
        let (t0, tl) = (keys[0].0, keys[keys.len() - 1].0);
        let span = tl - t0;
        // The curve's largest slope, measured densely.
        let n = 8192;
        let lip = (0..n)
            .map(|i| {
                let (a, b) = (t0 + span * i as f32 / n as f32, t0 + span * (i + 1) as f32 / n as f32);
                ((direct.eval(b) - direct.eval(a)) / (b - a)).abs()
            })
            .fold(0.0f32, f32::max);
        let h = span / (samples - 1) as f32;
        let err = baked.table_max_error(2048);
        prop_assert!(err <= 1.5 * lip * h / 2.0 + 1e-5, "{err} > {}", lip * h / 2.0);
        // Exact at the samples, and the loops apply to the table's values exactly.
        prop_assert_eq!(baked.eval(t0), direct.eval(t0));
        prop_assert_eq!(baked.eval(tl), direct.eval(tl));
        let rep = baked.clone().with_loops(Loop::Repeat, Loop::Repeat);
        let x = t0 + 0.3 * span;
        prop_assert!(close(rep.eval(x + 2.0 * span), baked.eval(x), 1e-4));
    }
}

// spec: SFX-055
#[test]
fn a_smooth_curves_table_error_falls_with_the_square_of_its_spacing() {
    let c = Curve::hermite(&[(0.0, 0.0), (0.3, 1.0), (0.7, -0.5), (1.0, 0.2)]);
    let e = |n| c.clone().with_bake(n).table_max_error(4096);
    let (e64, e256, e1024) = (e(64), e(256), e(1024));
    assert!(e256 < 2e-3, "{e256}");
    assert!(
        e1024 < e256 * 0.3 && e256 < e64 * 0.3,
        "{e64} {e256} {e1024}"
    );
    assert_eq!(c.table_max_error(100), 0.0);
    // Edits rebuild the table.
    let mut b = c.clone().with_bake(256);
    b.move_key(1, 0.3, 5.0);
    assert!(b.table_max_error(1024) < 2e-2);
    assert_eq!(b.eval_direct(0.3), 5.0);
    // Fewer than 2 samples: no table.
    assert!(!c.clone().with_bake(1).is_baked());
}

// ---- SFX-056 ----------------------------------------------------------------------------------

fn every_mode() -> EffectDef {
    let tangents = Tangents::new(0.5, -1.5).weights(0.25, 0.75);
    EffectDef::new("modes").emitter(
        EmitterDef::new("e")
            .rate(Prop::curve(
                Input::NodeAge,
                Curve::new(vec![
                    Key::with(0.0, 10.0, Interp::EaseByRise),
                    Key::with(0.5, 30.0, Interp::Bezier).with_tangents(tangents),
                    Key::hermite(1.0, 20.0, 2.0, -2.0),
                    Key::with(1.5, 25.0, Interp::EaseByFall),
                ])
                .with_loops(Loop::PingPong, Loop::RepeatOffset)
                .with_bake(128),
            ))
            .size(Prop::Curve2 {
                outer: Input::Intensity,
                inner: Input::ParticleAgeNorm,
                curves: Curve2::new(vec![
                    (0.0, Curve::hermite(&[(0.0, 0.1), (1.0, 0.3)])),
                    (
                        1.0,
                        Curve::linear(&[(0.0, 0.5), (1.0, 0.2)])
                            .with_loops(Loop::Extrapolate, Loop::Repeat),
                    ),
                ])
                .with_blend(Interp::EaseByFall),
            })
            .color(Prop::curve(
                Input::ParticleAgeNorm,
                Curve::new(vec![
                    Key::with(0.0, Vec4::ONE, Interp::Hermite)
                        .with_tangents(Tangents::new(Vec4::ZERO, Vec4::new(1.0, -1.0, 0.0, -2.0))),
                    Key::new(1.0, Vec4::ZERO),
                ])
                .with_loops(Loop::Clamp, Loop::Extrapolate),
            )),
    )
}

// spec: SFX-056
#[test]
fn every_mode_round_trips_through_ron() {
    let def = every_mode();
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("PingPong") && text.contains("tangents") && text.contains("blend"));
    assert_eq!(io::from_ron(&text).unwrap(), def);
    // Edits through the parameter list round-trip too, and the table is rebuilt on reading.
    let mut edited = def.clone();
    param::set(&mut edited, "e.rate.keys[1].out_weight", 0.9).unwrap();
    param::set(&mut edited, "e.size.curves[1].before", 1.0).unwrap();
    let read = io::from_ron(&io::to_ron(&edited).unwrap()).unwrap();
    assert_eq!(read, edited);
    let Prop::Curve { curve, .. } = &read.emitters[0].rate else {
        panic!()
    };
    assert!(curve.is_baked());
}

/// An SE0..SE0e file: curves as key lists, keys without tangents, a curve of curves as a list.
const OLD_FILE: &str = r#"EffectDef(
    name: "old",
    emitters: [
        EmitterDef(
            name: "e",
            offset: Vec3(0.0, 0.0, 0.0),
            shape: Point,
            rate: Curve(
                input: Intensity,
                curve: [
                    Key(t: 0.0, value: 1.0, interp: Smooth),
                    Key(t: 1.0, value: 3.0),
                ],
            ),
            bursts: [],
            capacity: 64,
            lifetime: Const(1.0),
            lifetime_jitter: 0.0,
            speed: Const(1.0),
            speed_jitter: 0.0,
            inherit_velocity: 0.0,
            size: Curve2(
                outer: Intensity,
                inner: ParticleAgeNorm,
                curves: [
                    (0.0, [Key(t: 0.0, value: 0.1)]),
                    (1.0, [Key(t: 0.0, value: 0.2), Key(t: 1.0, value: 0.4)]),
                ],
            ),
            color: Const(Vec4(1.0, 1.0, 1.0, 1.0)),
            rotation: (0.0, 0.0),
            spin: (0.0, 0.0),
            fields: [],
            custom: [],
            appearance: Appearance(material: "default", facing: Camera),
        ),
    ],
)"#;

// spec: SFX-056
#[test]
fn old_files_without_the_new_fields_still_load() {
    let def = io::from_ron(OLD_FILE).unwrap_or_else(|e| panic!("{e}"));
    let Prop::Curve { curve, .. } = &def.emitters[0].rate else {
        panic!()
    };
    assert_eq!(curve.keys()[0].interp, Interp::Smooth);
    assert_eq!(curve.keys()[1].tangents, None);
    assert_eq!(
        (curve.before(), curve.after(), curve.bake()),
        (Loop::Clamp, Loop::Clamp, 0)
    );
    let Prop::Curve2 { curves, .. } = &def.emitters[0].size else {
        panic!()
    };
    assert_eq!(curves.blend(), Interp::Linear);
    // A plain definition is written in the old form: no new field appears.
    let text = io::to_ron(&def).unwrap();
    for new in ["tangents", "\"before\"", "\"bake\"", "\"blend\""] {
        assert!(!text.contains(new), "{new} in\n{text}");
    }
}

/// The checked-in snippet of [`every_mode`], written by `codegen::to_rust`. Regenerate it with
/// `SIMPLE_EFFECTS_BLESS=1`.
const SNIPPET: &str = include_str!("snippets/curve_modes.rs.txt");
const SNIPPET_PATH: &str = "tests/it/snippets/curve_modes.rs.txt";

mod snippet {
    #[allow(unused_imports)]
    use simple_effects::glam::{Vec3, Vec4};
    use simple_effects::*;
    include!("snippets/curve_modes.rs.txt");
}

// spec: SFX-056
#[test]
fn every_mode_round_trips_through_the_rust_snippet() {
    let def = every_mode();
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
    assert_eq!(snippet::def(), def);
}

// spec: SFX-053
#[test]
fn loop_side_and_tangent_side_name_their_ends() {
    let mut c = Curve::linear(&[(0.0, 0.0), (1.0, 1.0)]);
    c.set_loop(LoopSide::Before, Loop::Repeat);
    assert_eq!(c.loop_mode(LoopSide::Before), Loop::Repeat);
    assert_eq!(c.loop_mode(LoopSide::After), Loop::Clamp);
    assert_eq!(c.segment_span(0, TangentSide::Out), Some(1.0));
    assert_eq!(c.segment_span(0, TangentSide::In), None);
}

// ---- Retail's ramps (alchemy_ramp.cpp), transcribed ---------------------------------------------

/// FRampSingle's interpolators 0..6 (alchemy_ramp.cpp:66..121), x87 table.
fn retail_single(mode: u32, a: f32, b: f32, t: f32) -> f64 {
    let (a64, b64, t64) = (a as f64, b as f64, t as f64);
    let ease_in = (b64 - a64) * (t64 * t64) + a64;
    let ease_out = {
        let o = 1.0 - t64;
        (b64 - a64) * (1.0 - o * o) + a64
    };
    match mode {
        0 => a64,
        1 => (b64 - a64) * t64 + a64,
        2 => ease_in,
        3 => ease_out,
        4 => (b64 - a64) * ((3.0 - (t64 + t64)) * t64 * t64) + a64,
        5 => {
            if a < b {
                ease_in
            } else {
                ease_out
            }
        }
        6 => {
            if b < a {
                ease_in
            } else {
                ease_out
            }
        }
        _ => unreachable!(),
    }
}

/// FRampSingle::Eval (alchemy_ramp.cpp:397) away from interior key times (where its cached
/// segment walk decides the side).
fn retail_ramp(keys: &[(f32, f32)], mode: u32, x: f32) -> f64 {
    if x <= keys[0].0 {
        return keys[0].1 as f64;
    }
    let l = keys.len() - 1;
    if x >= keys[l].0 {
        return keys[l].1 as f64;
    }
    let i = keys.iter().rposition(|k| k.0 <= x).unwrap();
    let span = keys[i + 1].0 as f64 - keys[i].0 as f64;
    let inv = if span == 0.0 {
        0.0
    } else {
        (1.0 / span) as f32
    };
    let u = ((x as f64 - keys[i].0 as f64) * inv as f64) as f32;
    retail_single(mode, keys[i].1, keys[i + 1].1, u)
}

/// A Hermite track key: (time, value, in-slope, out-slope).
type TrackKey = (f32, f32, f32, f32);

/// FFxAnimatedSingle::EvalSegment (alchemy_ramp.cpp:1894).
fn retail_segment(a: TrackKey, b: TrackKey, t: f32) -> f64 {
    if a.0 == t {
        return a.1 as f64;
    }
    if b.0 == t {
        return b.1 as f64;
    }
    let span = b.0 as f64 - a.0 as f64;
    let u = ((t as f64 - a.0 as f64) / span) as f32 as f64;
    let u2 = u * u;
    let u3 = u * u2;
    let tangents = (((u3 - (u2 + u2)) + u) * a.3 as f64 * span) + ((u3 - u2) * b.2 as f64 * span);
    let with_a = tangents + (((u3 + u3) - u2 * 3.0) + 1.0) * a.1 as f64;
    with_a + (u2 * 3.0 - (u3 + u3)) * b.1 as f64
}

/// FFxAnimatedSingle::EvalTrack (alchemy_ramp.cpp:1938) with the loop nibbles `before | after
/// << 4`, for two keys or more.
fn retail_track(keys: &[TrackKey], loop_type: u32, time: f32) -> f64 {
    let last = keys.len() - 1;
    let (t0, v0, tl, vl) = (keys[0].0, keys[0].1, keys[last].0, keys[last].1);
    let span = tl - t0;
    let mut time = time;
    let mut offset = 0.0f32;
    let period = |time: f32| {
        let rel = time as f64 - t0 as f64;
        let fm = (rel % span as f64) as f32;
        let mut q = (rel as f32) as f64 / span as f64;
        if q < 0.0 {
            q -= 1.0;
        }
        (fm, q.trunc() as i64)
    };
    if time < t0 {
        let mode = loop_type & 0xF;
        let (fm, n) = period(time);
        match mode {
            0 => return v0 as f64,
            1 => time = (fm as f64 + tl as f64) as f32,
            2 => {
                time = (fm as f64 + tl as f64) as f32;
                offset = ((vl as f64 - v0 as f64) * n as f32 as f64) as f32;
            }
            3 if n & 1 == 0 => time = (fm as f64 + tl as f64) as f32,
            3 => time = (t0 as f64 - fm as f64) as f32,
            4 => return v0 as f64 - (t0 as f64 - time as f64) * keys[0].2 as f64,
            _ => {}
        }
    } else if time > tl {
        let mode = (loop_type & 0xF0) >> 4;
        let (fm, n) = period(time);
        match mode {
            0 => return vl as f64,
            1 => time = (fm as f64 + t0 as f64) as f32,
            2 => {
                time = (fm as f64 + t0 as f64) as f32;
                offset = ((vl as f64 - v0 as f64) * n as f32 as f64) as f32;
            }
            3 if n & 1 == 0 => time = (fm as f64 + t0 as f64) as f32,
            3 => time = (tl as f64 - fm as f64) as f32,
            4 => return vl as f64 - (tl as f64 - time as f64) * keys[last].3 as f64,
            _ => {}
        }
    }
    let i = keys
        .iter()
        .rposition(|k| k.0 <= time)
        .unwrap_or(0)
        .min(last - 1);
    retail_segment(keys[i], keys[i + 1], time) + offset as f64
}

/// Retail's loop nibble → ours (the mapping FX2 uses, SFX-052).
fn loop_of(n: u32) -> Loop {
    [
        Loop::Clamp,
        Loop::Repeat,
        Loop::RepeatOffset,
        Loop::PingPong,
        Loop::Extrapolate,
    ][n as usize]
}

/// Retail's ramp mode → ours (SFX-049).
fn interp_of(mode: u32) -> Interp {
    Interp::BLENDING[mode as usize]
}

proptest! {
    // spec: SFX-049
    #[test]
    fn retail_ramp_modes_are_our_blending_modes(
        keys in keys_strategy(2..7, 0.05),
        mode in 0u32..7,
        f in -0.2f32..1.2,
    ) {
        let c = Curve::from_points(interp_of(mode), &keys);
        let (t0, tl) = (keys[0].0, keys[keys.len() - 1].0);
        let x = t0 + f * (tl - t0);
        prop_assume!(keys.iter().all(|k| (k.0 - x).abs() > 1e-4));
        let want = retail_ramp(&keys, mode, x) as f32;
        prop_assert!(close(c.eval(x), want, 1e-5), "mode {mode} at {x}: {} vs {want}", c.eval(x));
    }

    // spec: SFX-050, SFX-052
    #[test]
    fn retail_hermite_tracks_and_their_loops_are_our_hermite_curves(
        keys in keys_strategy(2..6, 0.1),
        slopes in prop::collection::vec((-3.0f32..3.0, -3.0f32..3.0), 6),
        before in 0u32..5,
        after in 0u32..5,
        f in -3.0f32..4.0,
    ) {
        let track: Vec<TrackKey> = keys
            .iter()
            .zip(&slopes)
            .map(|(&(t, v), &(i, o))| (t, v, i, o))
            .collect();
        let c = Curve::new(
            track.iter().map(|&(t, v, i, o)| Key::hermite(t, v, i, o)).collect(),
        )
        .with_loops(loop_of(before), loop_of(after));
        let (t0, tl) = (keys[0].0, keys[keys.len() - 1].0);
        let x = t0 + f * (tl - t0);
        let want = retail_track(&track, before | after << 4, x) as f32;
        prop_assert!(close(c.eval(x), want, 2e-5), "{before}/{after} at {x}: {} vs {want}", c.eval(x));
    }
}

/// FFxAnimatedSingle's ComputeSlopes rules (alchemy_ramp.cpp:1815) are explicit tangents: a
/// rule's slopes stored on Hermite keys give the track's values (mode 2 shown: out 0, in
/// `2·dv/dt`; mode 0, a step, is `Interp::Step` on the key).
// spec: SFX-050
#[test]
fn retail_computed_slopes_are_explicit_tangents() {
    let pts = [(0.0f32, 0.0f32), (1.0, 2.0), (3.0, -1.0)];
    let mut track: Vec<TrackKey> = pts.iter().map(|&(t, v)| (t, v, 0.0, 0.0)).collect();
    for k in 1..track.len() {
        let (dt, dv) = (track[k].0 - track[k - 1].0, track[k].1 - track[k - 1].1);
        let half = (dv as f64 / (dt as f64 * 0.5)) as f32;
        track[k - 1].3 = 0.0;
        track[k].2 = half;
    }
    let c = Curve::new(
        track
            .iter()
            .map(|&(t, v, i, o)| Key::hermite(t, v, i, o))
            .collect(),
    );
    for p in 0..=30 {
        let x = 3.0 * p as f32 / 30.0 + 0.013;
        if x < 3.0 {
            assert!(
                close(c.eval(x), retail_track(&track, 0, x) as f32, 1e-5),
                "{x}"
            );
        }
    }
    let step = Curve::from_points(Interp::Step, &pts);
    assert_eq!(step.eval(0.9), 0.0);
    assert_eq!(step.eval(2.9), 2.0);
}

// spec: SFX-051
#[test]
fn a_weight_outside_0_1_is_held_within_it_when_a_curve_is_built_or_read() {
    let key = |w: f32| {
        Key::with(0.0, 0.0f32, Interp::Bezier)
            .with_tangents(Tangents::new(1.0, 1.0).weights(-0.5, w))
    };
    let built = Curve::new(vec![key(1.5), Key::new(1.0, 1.0f32)]);
    let t = built.keys()[0].tangents.unwrap();
    assert_eq!((t.in_weight, t.out_weight), (0.0, 1.0));
    // A file's 1.5 reads as 1, and the curve evaluates as with 1 (the weight was clamped there).
    let def = |c: Curve<f32>| {
        EffectDef::new("weights")
            .emitter(EmitterDef::new("core").size(Prop::curve(Input::ParticleAgeNorm, c)))
    };
    let text = io::to_ron(&def(built.clone()))
        .unwrap()
        .replace("out_weight: 1.0", "out_weight: 1.5");
    assert!(text.contains("out_weight: 1.5"), "{text}");
    let Prop::Curve { curve: read, .. } = io::from_ron(&text).unwrap().emitters[0].size.clone()
    else {
        panic!("not a curve")
    };
    assert!(read == built);
    let one = Curve::new(vec![key(1.0), Key::new(1.0, 1.0f32)]);
    for p in 0..=20 {
        let x = p as f32 / 20.0;
        assert_eq!(read.eval(x).to_bits(), one.eval(x).to_bits());
    }
}

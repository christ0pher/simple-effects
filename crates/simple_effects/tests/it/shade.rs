//! The shade stack (spec docs/spec.md SFX-342, SFX-319..SFX-323).

use proptest::prelude::*;
use simple_effects::curve::Curve;
use simple_effects::glam::{Vec2, Vec4};
use simple_effects::prop::{Curve2, Input, Prop};
use simple_effects::shade::{
    self, Coords, Ease, Erosion, FBM_QUANTILES, Layer, Mask, Op, PACKED_VEC4S, Shade, ShadeInput,
    Source,
};
use simple_effects::{EffectDef, EmitterDef, codegen, io, param};

/// Points spread over a large area by a fixed sequence (no randomness).
fn points(n: usize) -> impl Iterator<Item = (f32, f32)> {
    (0..n).map(|i| {
        let a = (i as f64 * 0.618_033_988_75).fract() * 400.0;
        let b = (i as f64 * 0.754_877_666_25).fract() * 400.0;
        (a as f32, b as f32)
    })
}

/// A stack of `layers` without seeds or masks (the value is the layers' alone).
fn bare(layers: impl IntoIterator<Item = Layer>) -> Shade {
    Shade::layers(layers).seeded(false).mask(Mask {
        radial: 0.0,
        ..Default::default()
    })
}

/// A layer of `source` at scale 1 (in uv coordinates its x and y are the quad's uv).
fn unit(source: Source) -> Layer {
    Layer::new(source).scale(1.0, 1.0)
}

fn at(uv: (f32, f32)) -> ShadeInput {
    ShadeInput {
        uv: Vec2::new(uv.0, uv.1),
        ..Default::default()
    }
}

/// The drawn alpha of `shade` at `inp`.
fn alpha(shade: &Shade, inp: &ShadeInput) -> f32 {
    shade::evaluate(shade, false, inp)[3]
}

fn value(shade: &Shade, inp: &ShadeInput) -> f32 {
    shade::stack_value(&shade::pack(shade, None), inp)
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

// spec: SFX-320
#[test]
fn shade_noise_is_equalised() {
    let mut v: Vec<f32> = points(1 << 22)
        .map(|(x, y)| shade::fbm(x, y, 0.0))
        .collect();
    v.sort_by(f32::total_cmp);
    for k in 1..32 {
        let m = v[k * v.len() / 32];
        assert!(
            (m - FBM_QUANTILES[k]).abs() < 0.002,
            "{k}: {m} vs {}",
            FBM_QUANTILES[k]
        );
    }
    // Equalised, the noise spreads evenly: a tenth of it in each tenth of 0..1.
    let mut bins = [0usize; 10];
    for (x, y) in points(1 << 18) {
        let e = shade::equalize(shade::fbm(x * 0.37, y * 0.37, 0.0));
        bins[((e * 10.0) as usize).min(9)] += 1;
    }
    for b in bins {
        let share = b as f32 / (1 << 18) as f32;
        assert!((share - 0.1).abs() < 0.01, "{bins:?}");
    }
    assert_eq!(shade::equalize(-1.0), 0.0);
    assert_eq!(shade::equalize(2.0), 1.0);
    assert!(close(shade::equalize(FBM_QUANTILES[3]), 3.0 / 32.0));
}

// spec: SFX-320
#[test]
fn without_a_period_the_noise_is_the_wisps() {
    for (x, y) in points(2000) {
        assert_eq!(
            shade::value_noise(x - 200.0, y - 200.0, 0.0),
            simple_effects::look::value_noise(x - 200.0, y - 200.0)
        );
        assert_eq!(shade::fbm(x, y, 0.0), simple_effects::look::fbm(x, y));
    }
}

proptest! {
    // spec: SFX-320
    #[test]
    fn a_period_repeats_every_pattern_along_x(
        x in -50.0f32..50.0,
        y in -50.0f32..50.0,
        p in 1u32..12,
    ) {
        let p = p as f32;
        for f in [
            shade::value_noise,
            shade::fbm,
            shade::gradient_noise,
            shade::ridged,
            shade::cells,
        ] {
            let (a, b) = (f(x, y, p), f(x + p, y, p));
            prop_assert!((a - b).abs() < 2e-3, "{a} {b}");
        }
    }

    // spec: SFX-320
    #[test]
    fn every_source_is_in_zero_to_one(x in -100.0f32..100.0, y in -100.0f32..100.0) {
        for v in [
            shade::equalize(shade::fbm(x, y, 0.0)),
            shade::cells(x, y, 0.0),
            shade::ridged(x, y, 0.0),
            shade::hexagons(x, y),
        ] {
            prop_assert!((0.0..=1.0).contains(&v), "{v}");
        }
        for i in 0..shade::SOURCES.len() {
            let s = bare([Layer::new(shade::source_of(i)).scale(1.0, 1.0)]);
            let v = value(&s, &at((x.fract().abs(), y.fract().abs())));
            prop_assert!((0.0..=1.0).contains(&v), "{i}: {v}");
        }
    }
}

// spec: SFX-320
#[test]
fn the_simple_sources_have_their_values() {
    let v = |s: Source, uv| value(&bare([unit(s)]), &at(uv));
    assert!(close(v(Source::Gradient, (0.3, 0.8)), 0.3));
    assert!(close(v(Source::GradientY, (0.3, 0.8)), 0.8));
    assert!(close(v(Source::Solid, (0.3, 0.8)), 1.0));
    // Stripes: ½ − ½cos(2πx): 0 at whole x, 1 at the halves.
    assert!(close(v(Source::Stripes, (0.5, 0.1)), 1.0));
    assert!(close(v(Source::Stripes, (0.25, 0.1)), 0.5));
    assert!(v(Source::Stripes, (0.0, 0.1)).abs() < 1e-6);
    // Hexagons: 1 at the cells' centres, 0 on the edge between two of them.
    assert!(close(shade::hexagons(0.0, 0.0), 1.0));
    assert!(close(shade::hexagons(0.5, 0.866_025_4), 1.0));
    assert!(shade::hexagons(0.5, 0.0).abs() < 1e-5);
    assert!(close(shade::hexagons(0.25, 0.0), 0.5));
    // Cells: 0 on a cell's point.
    let h01 = |x: u32| (simple_effects::rng::hash_u32(x) >> 8) as f32 / 16_777_216.0;
    let k = simple_effects::rng::hash_u32(3 ^ simple_effects::rng::hash_u32(5));
    let (px, py) = (3.0 + h01(k), 5.0 + h01(k ^ 0x68e3_1da4));
    assert!(shade::cells(px, py, 0.0) < 1e-6);
}

// spec: SFX-320
#[test]
fn layers_join_by_their_op_and_levels() {
    // x = 0.3 and y = 0.6 through every op.
    let two = |op: Op| {
        value(
            &bare([unit(Source::Gradient), unit(Source::GradientY).op(op)]),
            &at((0.3, 0.6)),
        )
    };
    assert!(close(two(Op::Multiply), 0.18));
    assert!(close(two(Op::Add), 0.9));
    assert!(close(two(Op::Max), 0.6));
    assert!(close(two(Op::Min), 0.3));
    assert!(close(two(Op::Subtract), 0.0));
    assert!(close(two(Op::Screen), 0.72));
    // The first layer's op is not used; sums are clamped.
    let first = value(
        &bare([unit(Source::Gradient).op(Op::Subtract)]),
        &at((0.3, 0.6)),
    );
    assert!(close(first, 0.3));
    let over = value(
        &bare([unit(Source::Solid), unit(Source::Solid).op(Op::Add)]),
        &at((0.3, 0.6)),
    );
    assert!(close(over, 1.0));
    // Levels: low 0.2, high 0.6 stretch 0.4 to 0.5; reversed they invert; equal, a hard cut.
    let lv = |low, high, x| {
        value(
            &bare([unit(Source::Gradient).levels(low, high)]),
            &at((x, 0.5)),
        )
    };
    assert!(close(lv(0.2, 0.6, 0.4), 0.5));
    assert!(close(lv(0.2, 0.6, 0.1), 0.0));
    assert!(close(lv(0.2, 0.6, 0.9), 1.0));
    assert!(close(lv(1.0, 0.0, 0.3), 0.7));
    assert!(close(lv(0.5, 0.5, 0.49), 0.0));
    assert!(close(lv(0.5, 0.5, 0.5), 1.0));
    // More than four layers pack as four.
    let five = bare([unit(Source::Solid); 5]);
    assert_eq!(shade::pack(&five, None)[0][1], 4.0);
}

// spec: SFX-319
#[test]
fn coordinates_turn_twist_pan_and_scale() {
    let polar = |l: Layer| bare([l]).coords(Coords::Polar);
    // Polar: the angle in turns (½ toward +x, ¾ toward +y, 1 toward −x), and the distance.
    let g = unit(Source::Gradient);
    assert!(close(value(&polar(g), &at((1.0, 0.5))), 0.5));
    assert!(close(value(&polar(g), &at((0.5, 1.0))), 0.75));
    assert!(close(value(&polar(g), &at((0.5, 0.0))), 0.25));
    assert!(close(
        value(&polar(unit(Source::GradientY)), &at((0.75, 0.5))),
        0.5
    ));
    // Twist: half a turn per unit radius turns a point at radius ½ by a quarter turn.
    let mut l = unit(Source::Gradient);
    l.twist = 0.5;
    assert!(close(value(&polar(l), &at((0.75, 0.5))), 0.75));
    // In uv coordinates the twist turns the quad about its centre: (½, 0) → (0, ½) in d.
    let uv = value(&bare([l]), &at((0.75, 0.5)));
    assert!(close(uv, 0.5), "{uv}");
    // Rotate turns the coordinates about their origin: a quarter turn makes x the old −y.
    let mut r = unit(Source::Gradient);
    r.rotate = 0.25;
    let mut y = unit(Source::GradientY);
    y.rotate = 0.25;
    assert!(value(&bare([r]), &at((0.3, 0.6))).abs() < 1e-6);
    assert!(close(value(&bare([y]), &at((0.3, 0.6))), 0.3));
    // Pan moves by pan · age before the scale; the scale multiplies.
    let panned = unit(Source::Gradient).pan(0.1, 0.0);
    let inp = ShadeInput {
        age: 2.0,
        ..at((0.3, 0.5))
    };
    assert!(close(value(&bare([panned]), &inp), 0.5));
    let scaled = Layer::new(Source::Gradient).scale(0.5, 1.0).pan(0.1, 0.0);
    assert!(close(value(&bare([scaled]), &inp), 0.25));
    // A polar layer's x scale is rounded to a whole number, at least 1: it meets itself.
    let p = shade::pack(
        &bare([Layer::new(Source::Noise).scale(2.6, 1.0)]).coords(Coords::Polar),
        None,
    );
    assert_eq!(p[shade::HEAD_VEC4S + 1][0], 3.0);
    assert_eq!(p[shade::HEAD_VEC4S + 2][3], 3.0);
    let p = shade::pack(
        &bare([Layer::new(Source::Noise).scale(0.2, 1.0)]).coords(Coords::Polar),
        None,
    );
    assert_eq!(p[shade::HEAD_VEC4S + 1][0], 1.0);
    // The seam holds for every turn too: in polar coordinates the turn adds to the angle.
    for source in [
        Source::Noise,
        Source::Cells,
        Source::Ridged,
        Source::Stripes,
    ] {
        for turn in [0.0, 0.1, 0.25, 0.6] {
            let mut l = Layer::new(source).scale(5.0, 4.0);
            l.rotate = turn;
            let seam = bare([l]).coords(Coords::Polar);
            for r in [0.2, 0.5, 0.9] {
                // Just above and just below the −x axis, where the angle wraps from 1 to 0.
                let a = value(&seam, &at((0.5 - r * 0.5, 0.5 + 1e-4)));
                let b = value(&seam, &at((0.5 - r * 0.5, 0.5 - 1e-4)));
                assert!(
                    (a - b).abs() < 0.01,
                    "{source:?} turned {turn}, seam at {r}: {a} {b}"
                );
            }
        }
    }
    // A polar turn moves the angle: a gradient a quarter turned reads ¼ more (wrapping).
    let mut g = unit(Source::Gradient);
    g.rotate = 0.25;
    assert!(close(value(&polar(g), &at((1.0, 0.5))), 0.75));
}

// spec: SFX-319
#[test]
fn the_seed_moves_patterns_not_gradients() {
    // A seeded gradient (or solid) reads the same for every seed: the seed would push it out
    // of 0..1 and clamp it to 1.
    for source in [Source::Gradient, Source::GradientY, Source::Solid] {
        let seeded = Shade::layers([Layer::new(source).scale(1.0, 1.0)]).mask(Mask {
            radial: 0.0,
            ..Default::default()
        });
        let unseeded = seeded.clone().seeded(false);
        for seed in [0, 1, 99, 123_456] {
            for k in 0..8 {
                let inp = ShadeInput {
                    seed,
                    ..at((k as f32 / 8.0 + 0.03, 0.7 - k as f32 / 16.0))
                };
                assert_eq!(value(&seeded, &inp), value(&unseeded, &inp), "{source:?}");
            }
        }
    }
    // A gradient multiplied over a seeded noise still fades it.
    let s = Shade::layers([
        Layer::new(Source::Solid),
        Layer::new(Source::GradientY)
            .op(Op::Multiply)
            .scale(1.0, 1.0),
    ])
    .mask(Mask {
        radial: 0.0,
        ..Default::default()
    });
    let low = value(
        &s,
        &ShadeInput {
            seed: 5,
            ..at((0.5, 0.1))
        },
    );
    assert!(close(low, 0.1), "{low}");
}

// spec: SFX-326
#[test]
fn the_fresnel_mask_shows_the_rim() {
    let s = |fresnel, floor| {
        Shade::layers([Layer::new(Source::Solid)]).mask(Mask {
            radial: 0.0,
            fresnel,
            fresnel_floor: floor,
            ..Default::default()
        })
    };
    let facing = |f| ShadeInput {
        facing: f,
        ..at((0.5, 0.5))
    };
    // Off: every facing shows the stack.
    assert!(close(alpha(&s(0.0, 0.0), &facing(1.0)), 1.0));
    // floor + (1 − floor)·(1 − facing)^p.
    assert!(close(alpha(&s(2.0, 0.0), &facing(1.0)), 0.0));
    assert!(close(alpha(&s(2.0, 0.0), &facing(0.0)), 1.0));
    assert!(close(alpha(&s(2.0, 0.0), &facing(0.5)), 0.25));
    assert!(close(alpha(&s(2.0, 0.2), &facing(0.5)), 0.2 + 0.8 * 0.25));
    // A quad faces the camera squarely: the floor shows.
    assert!(close(alpha(&s(3.0, 0.3), &at((0.5, 0.5))), 0.3));
    // Packed at 5.
    let p = shade::pack(&s(3.0, 0.3), None);
    assert_eq!(p[5], [3.0, 0.3, 0.0, 0.0]);
}

// spec: SFX-319
#[test]
fn each_seed_has_its_own_pattern_unless_unseeded() {
    let s = Shade::layers([Layer::default()]).mask(Mask {
        radial: 0.0,
        ..Default::default()
    });
    let with = |seed, shade: &Shade| {
        (0..16)
            .map(|i| {
                let inp = ShadeInput {
                    seed,
                    ..at((i as f32 / 16.0, 0.4))
                };
                value(shade, &inp)
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(with(7, &s), with(7, &s));
    assert_ne!(with(7, &s), with(8, &s));
    let unseeded = s.clone().seeded(false);
    assert_eq!(with(7, &unseeded), with(8, &unseeded));
    // Flow distorts the coordinates; no flow leaves them.
    let mut f = s.clone();
    f.layers[0].flow = 0.5;
    assert_ne!(with(7, &f), with(7, &s));
}

// spec: SFX-321
#[test]
fn erosion_moves_its_threshold_over_the_life() {
    let p = |e: Erosion| shade::pack(&bare([unit(Source::Gradient)]).erosion(e), None);
    let life = |age_norm, x| ShadeInput {
        age_norm,
        ..at((x, 0.5))
    };
    let e = Erosion {
        softness: 0.1,
        edge: 0.05,
        ..Default::default()
    };
    // At birth (threshold 0) all is kept and no band shows; at death (1) nothing is.
    for x in [0.0, 0.3, 1.0] {
        assert_eq!(shade::erosion_terms(&p(e), x, &life(0.0, x)), (1.0, 0.0));
        assert_eq!(shade::erosion_terms(&p(e), x, &life(1.0, x)).0, 0.0);
    }
    // Halfway (0.5): t = 0.5 · 1.1 − 0.1 = 0.45; kept above 0.55, cut below 0.45.
    assert!(close(
        shade::erosion_terms(&p(e), 0.6, &life(0.5, 0.6)).0,
        1.0
    ));
    assert!(close(
        shade::erosion_terms(&p(e), 0.4, &life(0.5, 0.4)).0,
        0.0
    ));
    assert!(close(
        shade::erosion_terms(&p(e), 0.5, &life(0.5, 0.5)).0,
        0.5
    ));
    // The band: kept and within `edge` above the cut.
    let (keep, band) = shade::erosion_terms(&p(e), 0.56, &life(0.5, 0.56));
    assert!(keep > 0.99 && band > 0.8, "{keep} {band}");
    let (_, band) = shade::erosion_terms(&p(e), 0.7, &life(0.5, 0.7));
    assert!(close(band, 0.0));
    // The ease shapes the threshold over the life.
    let th = |ease, age_norm| {
        let e = Erosion {
            ease,
            softness: 0.0,
            edge: 0.0,
            ..Default::default()
        };
        // With softness 0.001, keep is ½ at t + s/2 = threshold · 1.001 − 0.0005.
        let pk = p(e);
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..40 {
            let mid = (lo + hi) * 0.5;
            if shade::erosion_terms(&pk, mid, &life(age_norm, mid)).0 < 0.5 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (lo + 0.0005) / 1.001
    };
    assert!((th(Ease::Linear, 0.5) - 0.5).abs() < 1e-3);
    assert!((th(Ease::EaseIn, 0.5) - 0.25).abs() < 1e-3);
    assert!((th(Ease::EaseOut, 0.5) - 0.75).abs() < 1e-3);
    assert!((th(Ease::Smooth, 0.25) - 0.156_25).abs() < 1e-3);
    // The erode channel sets the threshold instead.
    let chan = shade::pack(&bare([unit(Source::Gradient)]).erosion(e), Some(2));
    assert_eq!(chan[2][2], 2.0);
    let inp = ShadeInput {
        erode: 1.0,
        ..life(0.0, 0.5)
    };
    assert_eq!(shade::erosion_terms(&chan, 0.9, &inp).0, 0.0);
    // Without erosion: kept, no band.
    let none = shade::pack(&bare([unit(Source::Gradient)]), None);
    assert_eq!(
        shade::erosion_terms(&none, 0.1, &life(1.0, 0.1)),
        (1.0, 0.0)
    );
}

// spec: SFX-321
#[test]
fn erosion_of_noise_is_linear_in_coverage() {
    let stack = |th: f32| {
        Shade::layers([Layer::new(Source::Noise).scale(8.0, 8.0)])
            .mask(Mask {
                radial: 0.0,
                ..Default::default()
            })
            .erosion(Erosion {
                from: th,
                to: th,
                softness: 0.02,
                edge: 0.0,
                solid: true,
                ..Default::default()
            })
    };
    for th in [0.1, 0.3, 0.5, 0.7, 0.9] {
        let p = shade::pack(&stack(th), None);
        let mut kept = 0usize;
        let mut n = 0usize;
        // 256 particles' patterns (2048 noise cells), each sampled on a 16 × 16 grid.
        for seed in 0..256u32 {
            for j in 0..16 {
                for i in 0..16 {
                    let inp = ShadeInput {
                        seed,
                        ..at(((i as f32 + 0.5) / 16.0, (j as f32 + 0.5) / 16.0))
                    };
                    kept += usize::from(shade::evaluate_packed(&p, &inp)[3] > 0.5);
                    n += 1;
                }
            }
        }
        let eroded = 1.0 - kept as f32 / n as f32;
        assert!(
            (eroded - th).abs() < 0.04,
            "threshold {th}: {eroded} eroded"
        );
    }
}

// spec: SFX-322
#[test]
fn masks_steps_and_the_intersection() {
    let solid = |mask: Mask| bare([unit(Source::Solid)]).mask(mask);
    let radial = solid(Mask::default());
    assert!(close(alpha(&radial, &at((0.5, 0.5))), 1.0));
    assert!(alpha(&radial, &at((1.0, 0.5))).abs() < 1e-6);
    assert!(close(alpha(&radial, &at((0.75, 0.5))), 0.5));
    let half = solid(Mask {
        radial: 0.5,
        ..Default::default()
    });
    assert!(close(alpha(&half, &at((0.75, 0.5))), 1.0));
    assert!(close(alpha(&half, &at((0.875, 0.5))), 0.5));
    let edge = solid(Mask {
        radial: 0.0,
        edge: 0.5,
        intersect: 0.0,
        ..Default::default()
    });
    assert!(close(alpha(&edge, &at((0.5, 0.0))), 1.0));
    assert!(alpha(&edge, &at((1.0, 0.3))).abs() < 1e-6);
    assert!(close(alpha(&edge, &at((0.875, 0.3))), 0.5));
    // The intersection raises the value to 1 − gap/distance near the scene.
    let dim = bare([Layer::new(Source::Solid).levels(0.0, 4.0)]).mask(Mask {
        radial: 0.0,
        edge: 0.0,
        intersect: 0.5,
        ..Default::default()
    });
    let gap = |g| ShadeInput {
        gap: g,
        ..at((0.5, 0.5))
    };
    assert!(close(alpha(&dim, &gap(0.0)), 1.0));
    assert!(close(alpha(&dim, &gap(0.25)), 0.5));
    assert!(close(alpha(&dim, &gap(0.5)), 0.25));
    assert!(close(alpha(&dim, &gap(f32::INFINITY)), 0.25));
    // Steps: floor(v · n) / (n − 1), the last band 1.
    let stepped = |v: f32, n| {
        alpha(
            &bare([Layer::new(Source::Solid).levels(0.0, 1.0 / v)]).steps(n),
            &at((0.5, 0.5)),
        )
    };
    assert!(close(stepped(0.3, 4), 1.0 / 3.0));
    assert!(close(stepped(0.2, 4), 0.0));
    assert!(close(stepped(1.0, 4), 1.0));
    assert!(close(stepped(0.6, 2), 1.0));
    assert!(close(stepped(0.4, 2), 0.0));
}

fn grey_ramp() -> Prop<Vec4> {
    Prop::Curve {
        input: Input::ParticleAgeNorm,
        curve: Curve::linear(&[
            (0.0, Vec4::new(0.0, 0.0, 0.0, 1.0)),
            (1.0, Vec4::new(2.0, 1.0, 0.0, 1.0)),
        ]),
    }
}

// spec: SFX-322
#[test]
fn the_ramp_colours_the_value_and_the_output_is_premultiplied() {
    let inp = ShadeInput {
        color: Vec4::new(1.0, 0.5, 0.25, 0.8),
        ..at((0.5, 0.5))
    };
    // Value 0.5; the ramp black at 0 and (2, 1, 0, 1) at 1: (1, 0.5, 0, 1) at 0.5.
    let s = bare([unit(Source::Gradient)]).ramp(grey_ramp());
    let out = shade::evaluate(&s, false, &inp);
    let a = 0.8 * 0.5;
    assert!(close(out[3], a), "{out:?}");
    assert!(close(out[0], a));
    assert!(close(out[1], 0.5 * 0.5 * a));
    assert!(close(out[2], 0.0));
    // A constant ramp tints.
    let tint = bare([unit(Source::Gradient)]).ramp(Prop::Const(Vec4::splat(0.5)));
    let out = shade::evaluate(&tint, false, &inp);
    assert!(close(out[3], 0.8 * 0.5 * 0.5));
    assert!(close(out[0], 0.5 * out[3]));
    // A curve of curves: its rows over the particle's life.
    let blue = Vec4::new(0.0, 0.0, 1.0, 1.0);
    let rows = Prop::Curve2 {
        outer: Input::ParticleAgeNorm,
        inner: Input::ParticleAgeNorm,
        curves: Curve2::new(vec![
            (0.0, Curve::linear(&[(0.0, Vec4::ONE), (1.0, Vec4::ONE)])),
            (1.0, Curve::linear(&[(0.0, blue), (1.0, blue)])),
        ]),
    };
    let s = bare([unit(Source::Solid)]).ramp(rows);
    let life = |age_norm| ShadeInput {
        age_norm,
        ..at((0.5, 0.5))
    };
    let early = shade::evaluate(&s, false, &life(0.0));
    let late = shade::evaluate(&s, false, &life(1.0));
    let middle = shade::evaluate(&s, false, &life(0.5));
    assert!(close(early[0], 1.0) && close(early[2], 1.0));
    assert!(late[0].abs() < 1e-6 && close(late[2], 1.0));
    assert!(close(middle[0], 0.5), "{middle:?}");
    assert_eq!(shade::pack(&s, None)[2][3], shade::RAMP_ROWS as f32);
    // The erosion's band adds its own colour and coverage.
    let e = bare([unit(Source::Gradient)]).erosion(Erosion {
        from: 0.5,
        to: 0.5,
        softness: 0.1,
        edge: 0.1,
        edge_color: Vec4::new(3.0, 1.0, 0.0, 1.0),
        ..Default::default()
    });
    let at_band = ShadeInput {
        color: Vec4::new(0.0, 0.0, 1.0, 1.0),
        ..at((0.6, 0.5))
    };
    let out = shade::evaluate(&e, false, &at_band);
    let (keep, band) = shade::erosion_terms(&shade::pack(&e, None), 0.6, &at_band);
    assert!(band > 0.4, "{band}");
    let a = 0.6 * keep;
    assert!(close(out[0], 3.0 * band), "{out:?}");
    assert!(close(out[2], a));
    assert!(close(out[3], a + band * (1.0 - a)));
    // Solid: what is kept at full strength.
    let mut solid = e.clone();
    solid.erosion.as_mut().unwrap().solid = true;
    let out = shade::evaluate(&solid, false, &at_band);
    assert!(close(out[2], keep));
}

/// An emitter with a rich stack (every part on).
fn rich() -> EffectDef {
    let ramp = Prop::Curve {
        input: Input::ParticleAgeNorm,
        curve: Curve::linear(&[
            (0.0, Vec4::new(0.0, 0.0, 0.0, 1.0)),
            (1.0, Vec4::new(4.0, 2.0, 0.5, 1.0)),
        ]),
    };
    let stack = Shade::layers([
        Layer::new(Source::Noise).pan(0.1, -0.3),
        Layer {
            source: Source::Cells,
            op: Op::Screen,
            scale: Vec2::new(4.0, 2.0),
            rotate: 0.1,
            twist: 0.5,
            pan: Vec2::new(0.0, 0.2),
            flow: 0.3,
            low: 0.1,
            high: 0.9,
        },
    ])
    .coords(Coords::Polar)
    .erosion(Erosion {
        ease: Ease::EaseOut,
        solid: true,
        ..Default::default()
    })
    .mask(Mask {
        radial: 0.6,
        edge: 0.2,
        intersect: 0.3,
        fresnel: 2.0,
        fresnel_floor: 0.25,
    })
    .steps(5)
    .ramp(ramp);
    EffectDef::new("shaded").emitter(EmitterDef::new("puff").rate(10.0).shade(stack))
}

// spec: SFX-342
#[test]
fn a_stack_is_data_in_files() {
    let def = rich();
    param::validate(&def).unwrap();
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("shade: Some("), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    // Defaults are left out of a file; no stack, no field.
    let plain = EffectDef::new("p").emitter(EmitterDef::new("e").shade(Shade::default()));
    let text = io::to_ron(&plain).unwrap();
    for left_out in [
        "seeded", "coords", "mask", "steps", "ramp", "erosion", "pan", "flow",
    ] {
        assert!(!text.contains(left_out), "{left_out}: {text}");
    }
    assert_eq!(io::from_ron(&text).unwrap(), plain);
    // A number at a value other than its default is written, also 0 where the default is not
    // (a mask without its radial fade, a layer's levels turned round).
    for radial in [0.0, 0.4, 1.0] {
        let mut l = Layer::new(Source::Noise).levels(1.0, 0.0);
        l.scale = Vec2::ZERO;
        let stack = Shade::layers([l]).mask(Mask {
            radial,
            ..Default::default()
        });
        let def = EffectDef::new("p").emitter(EmitterDef::new("e").shade(stack));
        let text = io::to_ron(&def).unwrap();
        assert_eq!(io::from_ron(&text).unwrap(), def, "{text}");
        assert_eq!(text.contains("radial"), radial != 1.0, "{text}");
    }
    let none = EffectDef::new("p").emitter(EmitterDef::new("e"));
    assert!(!io::to_ron(&none).unwrap().contains("shade"));
    assert!(codegen::to_rust(&def).contains("shade: Some(shade::Shade {"));
}

/// The checked-in snippet of [`rich`], written by `codegen::to_rust`. Regenerate it with
/// `SIMPLE_EFFECTS_BLESS=1`.
const SNIPPET: &str = include_str!("snippets/shade.rs.txt");
const SNIPPET_PATH: &str = "tests/it/snippets/shade.rs.txt";

#[allow(clippy::approx_constant)]
mod snippet {
    #[allow(unused_imports)]
    use simple_effects::glam::{Vec3, Vec4};
    use simple_effects::*;
    include!("snippets/shade.rs.txt");
}

// spec: SFX-342
#[test]
fn a_stack_round_trips_through_the_rust_snippet() {
    let text = codegen::to_rust(&rich());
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
    assert_eq!(snippet::def(), rich());
}

// spec: SFX-342
#[test]
fn a_stack_is_checked() {
    let with = |f: &dyn Fn(&mut Shade)| {
        let mut def = rich();
        f(def.emitters[0].appearance.shade.as_mut().unwrap());
        param::validate(&def).err().unwrap_or_default()
    };
    let paths =
        |errs: Vec<param::ValidationError>| errs.into_iter().map(|e| e.path).collect::<Vec<_>>();
    assert_eq!(paths(with(&|s| s.layers.clear())), ["puff.shade.layers"]);
    assert_eq!(
        paths(with(&|s| s.layers = vec![Layer::default(); 5])),
        ["puff.shade.layers"]
    );
    assert_eq!(paths(with(&|s| s.steps = 1)), ["puff.shade.steps"]);
    assert_eq!(paths(with(&|s| s.steps = 17)), ["puff.shade.steps"]);
    assert!(with(&|s| s.steps = 16).is_empty());
    // spec: SFX-326 (a file's fresnel numbers, which the parameters would refuse)
    assert_eq!(
        paths(with(&|s| s.mask.fresnel_floor = 5.0)),
        ["puff.shade.mask.fresnel_floor"]
    );
    assert_eq!(
        paths(with(&|s| s.mask.fresnel = -1.0)),
        ["puff.shade.mask.fresnel"]
    );
    assert_eq!(
        paths(with(&|s| s.mask.fresnel = f32::NAN)),
        ["puff.shade.mask.fresnel"]
    );
    assert!(with(&|s| s.mask.fresnel = 64.0).is_empty());
    assert!(with(&|s| s.steps = 0).is_empty());
    let intensity = |s: &mut Shade| {
        s.ramp = Prop::Curve {
            input: Input::Intensity,
            curve: Curve::linear(&[(0.0, Vec4::ONE), (1.0, Vec4::ONE)]),
        }
    };
    assert_eq!(paths(with(&intensity)), ["puff.shade.ramp"]);
    // Another edit leaves such a ramp as it is (no silent rewrite); validation still reports it.
    let mut def = rich();
    intensity(def.emitters[0].appearance.shade.as_mut().unwrap());
    param::set(&mut def, "puff.shade.steps", 4.0).unwrap();
    let ramp = &def.emitters[0].appearance.shade.as_ref().unwrap().ramp;
    assert!(matches!(
        ramp,
        Prop::Curve {
            input: Input::Intensity,
            ..
        }
    ));
    assert!(
        with(&|s| s.layers[0].scale.x = f32::NAN)
            .iter()
            .any(|e| e.path == "puff.shade.layers[0].scale.x")
    );
}

// spec: SFX-342
#[test]
fn every_number_of_a_stack_is_a_described_parameter() {
    let mut def = EffectDef::new("p").emitter(EmitterDef::new("e").rate(1.0));
    // Switched on, a stack starts at the defaults.
    param::set(&mut def, "e.shade", 1.0).unwrap();
    let get = |d: &EffectDef| d.emitters[0].appearance.shade.clone().unwrap();
    assert_eq!(get(&def), Shade::default());
    param::set(&mut def, "e.shade.erosion", 1.0).unwrap();
    assert_eq!(get(&def).erosion, Some(Erosion::default()));
    // More layers copy the last one; at most four.
    param::set(&mut def, "e.shade.layers[0].source", 3.0).unwrap();
    param::set(&mut def, "e.shade.layers", 3.0).unwrap();
    assert_eq!(get(&def).layers.len(), 3);
    assert!(get(&def).layers.iter().all(|l| l.source == Source::Stripes));
    param::set(&mut def, "e.shade.layers", 5.0).unwrap();
    assert_eq!(get(&def).layers.len(), 4);
    // One step is refused and changes nothing; a negative softness too.
    assert!(param::set(&mut def, "e.shade.steps", 1.0).is_err());
    assert_eq!(get(&def).steps, 0);
    assert!(param::set(&mut def, "e.shade.erosion.softness", -1.0).is_err());
    param::set(&mut def, "e.shade.coords", 1.0).unwrap();
    param::set(&mut def, "e.shade.layers[1].op", 5.0).unwrap();
    param::set(&mut def, "e.shade.erosion.ease", 3.0).unwrap();
    param::set(&mut def, "e.shade.mask.intersect", 0.4).unwrap();
    // A ramp made a curve of curves reads the life and the value; no other input.
    param::set(&mut def, "e.shade.ramp.kind", 2.0).unwrap();
    assert!(param::set(&mut def, "e.shade.ramp.outer", 0.0).is_err());
    // Its inputs have no other value, so they are not listed; get and set still reach them.
    let age = param::input_index(Input::ParticleAgeNorm) as f32;
    let listed = |d: &EffectDef| -> Vec<String> {
        param::params(d)
            .into_iter()
            .map(|p| p.path)
            .filter(|p| {
                p.starts_with("e.shade.ramp.")
                    && [".input", ".outer", ".inner"]
                        .iter()
                        .any(|s| p.ends_with(s))
            })
            .collect()
    };
    assert_eq!(listed(&def), Vec::<String>::new());
    assert_eq!(param::get(&def, "e.shade.ramp.outer"), Some(age));
    param::set(&mut def, "e.shade.ramp.inner", age).unwrap();
    param::validate(&def).unwrap();
    let s = get(&def);
    assert_eq!(s.coords, Coords::Polar);
    assert_eq!(s.layers[1].op, Op::Screen);
    assert_eq!(s.erosion.unwrap().ease, Ease::Smooth);
    assert!(matches!(s.ramp, Prop::Curve2 { .. }));
    assert_eq!(s.mask.intersect, 0.4);
    // Every parameter of it is explained and is an appearance value.
    let list = param::params(&def);
    let shade_params: Vec<_> = list
        .iter()
        .filter(|p| p.path.starts_with("e.shade"))
        .collect();
    assert!(shade_params.len() > 40, "{}", shade_params.len());
    for p in shade_params {
        assert!(
            !p.description.is_empty() && p.title != "Value",
            "{}: {} / {}",
            p.path,
            p.title,
            p.description
        );
        assert_eq!(p.group, "appearance", "{}", p.path);
    }
    // The ramp is a property the curve editor edits.
    let paths: Vec<String> = param::props_mut(&mut def)
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert!(paths.iter().any(|p| p == "e.shade.ramp"));
    // Off again: gone.
    param::set(&mut def, "e.shade", 0.0).unwrap();
    assert!(def.emitters[0].appearance.shade.is_none());
}

// spec: SFX-323
#[test]
fn a_stack_packs_into_its_uniform() {
    let def = rich();
    let s = def.emitters[0].appearance.shade.as_ref().unwrap();
    let p = shade::pack(s, Some(1));
    assert_eq!(p.len(), PACKED_VEC4S);
    assert_eq!(PACKED_VEC4S, 82);
    assert_eq!(p[0], [1.0, 2.0, 1.0, 5.0]);
    assert_eq!(p[1], [1.0, 0.0, 1.0, 2.0]);
    assert_eq!(p[2], [0.1, 0.05, 1.0, 1.0]);
    assert_eq!(p[3], [4.0, 1.6, 0.4, 1.0]);
    assert_eq!(p[4], [0.6, 0.2, 0.3, 1.0]);
    let l1 = shade::HEAD_VEC4S + shade::LAYER_VEC4S;
    assert_eq!(p[l1], [1.0, 5.0, 0.1, 0.9]);
    assert_eq!(p[l1 + 1], [4.0, 2.0, 0.1, 0.5]);
    assert_eq!(p[l1 + 2], [0.0, 0.2, 0.3, 4.0]);
    // The ramp's samples at 0..1 of the value: black to (4, 2, 0.5).
    assert_eq!(p[shade::RAMP_AT], [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(p[shade::RAMP_AT + 15], [4.0, 2.0, 0.5, 1.0]);
    let mid = p[shade::RAMP_AT + 5];
    assert!(close(mid[0], 4.0 / 3.0), "{mid:?}");
    // Unused layers and rows stay zero.
    assert_eq!(p[shade::HEAD_VEC4S + 2 * shade::LAYER_VEC4S], [0.0; 4]);
    assert_eq!(p[shade::RAMP_AT + 16], [0.0; 4]);
}

// spec: SFX-319
#[test]
fn a_uv_layer_joins_across_a_wrapped_surfaces_seam() {
    use simple_effects::MeshShape;
    use simple_effects::surface::{self, Surface};
    // Which surfaces go once around: the ring, tube, dome, globe and torus of a whole sweep.
    let whole = Surface::default();
    let half = Surface {
        sweep: 0.5,
        ..Surface::default()
    };
    for (shape, wraps) in [
        (MeshShape::Disc, false),
        (MeshShape::Ring, true),
        (MeshShape::Tube, true),
        (MeshShape::Dome, true),
        (MeshShape::Globe, true),
        (MeshShape::Torus, true),
        (MeshShape::Cube, false),
        (MeshShape::Asset, false),
    ] {
        assert_eq!(surface::wraps(shape, &whole), wraps, "{shape:?}");
        assert!(!surface::wraps(shape, &half), "{shape:?}");
    }
    // There a uv layer's x scale is a whole number and its period: u = 0 and u = 1 meet,
    // panned or not; without wrapping the noise does not.
    let mut apart = 0;
    for source in [
        Source::Noise,
        Source::Cells,
        Source::Ridged,
        Source::Stripes,
        Source::Hexagons,
    ] {
        // Panned, flowing and seeded: the flow's noise and the seed's offset keep the period.
        let mut layer = Layer::new(source).scale(4.6, 3.0).pan(0.3, 0.1);
        layer.flow = 0.35;
        let stack = bare([layer]).seeded(true);
        let p = shade::pack_on(&stack, None, true);
        assert_eq!(p[shade::HEAD_VEC4S + 1][0], 5.0);
        assert_eq!(p[shade::HEAD_VEC4S + 2][3], 5.0);
        let open = shade::pack(&stack, None);
        for (v, seed) in [(0.1, 0), (0.4, 7), (0.75, 123_456)] {
            let inp = |u: f32| ShadeInput {
                uv: Vec2::new(u, v),
                age: 1.7,
                seed,
                ..Default::default()
            };
            let (a, b) = (
                shade::stack_value(&p, &inp(0.0)),
                shade::stack_value(&p, &inp(1.0)),
            );
            assert!((a - b).abs() < 1e-4, "{source:?} at v {v}: {a} {b}");
            let (a, b) = (
                shade::stack_value(&open, &inp(0.0)),
                shade::stack_value(&open, &inp(1.0)),
            );
            apart += usize::from((a - b).abs() > 1e-3);
        }
    }
    assert!(apart > 0);
    // A turned or twisted layer runs across the seam at a slant and cannot join, and the
    // gradients and the solid have no period: those are packed as off a wrapping surface,
    // their scale not rounded (a control on it moves smoothly).
    let turned = Layer::new(Source::Stripes).scale(18.75, 1.0);
    let mut twisted = Layer::new(Source::Noise).scale(4.6, 2.0);
    twisted.twist = 0.5;
    let mut rotated = turned;
    rotated.rotate = 0.25;
    for layer in [
        rotated,
        twisted,
        Layer::new(Source::Gradient).scale(0.4, 1.0),
        Layer::new(Source::GradientY).scale(2.3, 1.0),
        Layer::new(Source::Solid).scale(2.3, 1.0),
    ] {
        let stack = bare([layer]);
        assert_eq!(
            shade::pack_on(&stack, None, true),
            shade::pack(&stack, None),
            "{layer:?}"
        );
    }
    // A polar stack is packed the same either way.
    let polar = bare([Layer::new(Source::Noise).scale(2.6, 1.0)]).coords(Coords::Polar);
    assert_eq!(
        shade::pack_on(&polar, None, true),
        shade::pack(&polar, None)
    );
}

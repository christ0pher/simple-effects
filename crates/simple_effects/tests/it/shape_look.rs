//! SE23's `shape` look: marks from signed distances (spec docs/spec.md SFX-267..SFX-269).

use proptest::prelude::*;
use simple_effects::curve::Loop;
use simple_effects::glam::{Affine3A, Vec4};
use simple_effects::io::{from_ron, to_ron};
use simple_effects::look::{self, SHAPE, SHAPE_KINDS, shape_coverage, shape_distance, shape_kind};
use simple_effects::param::{self, validate};
use simple_effects::*;
use std::f32::consts::{FRAC_1_SQRT_2, PI, TAU};

/// The look's defaults with `kind`.
fn mark(kind: usize) -> [f32; 8] {
    let mut v = defaults();
    v[0] = kind as f32;
    v
}

fn defaults() -> [f32; 8] {
    look::values(&SHAPE, &Default::default())
        .try_into()
        .unwrap()
}

/// A dashed ring: size 0.8, width 0.1, `n` dashes, `duty`.
fn dashed(n: f32, duty: f32) -> [f32; 8] {
    [0.0, 0.8, 0.1, n, duty, 0.02, 0.0, 0.0]
}

fn at(angle: f32, r: f32) -> [f32; 2] {
    [r * angle.cos(), r * angle.sin()]
}

fn turned(p: [f32; 2], angle: f32) -> [f32; 2] {
    let (s, c) = angle.sin_cos();
    [c * p[0] - s * p[1], s * p[0] + c * p[1]]
}

fn close(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

// spec: SFX-267
#[test]
fn shape_is_the_thirteenth_look_with_its_eight_numbers_and_channel() {
    assert_eq!(look::LOOKS[12], &SHAPE);
    assert_eq!(look::NAMES[12], "shape");
    assert_eq!(look::index("shape"), Some(12));
    // The earlier looks keep their ids.
    assert_eq!(look::index("distortion"), Some(11));
    assert!(SHAPE.aliases.is_empty());
    let got: Vec<(&str, f32)> = SHAPE.params.iter().map(|p| (p.name, p.default)).collect();
    assert_eq!(
        got,
        [
            ("kind", 0.0),
            ("size", 0.8),
            ("width", 0.15),
            ("dashes", 0.0),
            ("duty", 0.5),
            ("soft", 0.02),
            ("glow", 0.0),
            ("outline", 0.0),
        ]
    );
    assert_eq!(SHAPE.params.len(), look::MAX_LOOK_PARAMS);
    for p in SHAPE.params {
        assert!(
            !p.title.is_empty() && !p.description.is_empty() && !p.unit.is_empty(),
            "{}",
            p.name
        );
        assert!(p.range.0 < p.range.1 && p.range.0 <= p.default && p.default <= p.range.1);
    }
    assert_eq!(SHAPE.channel.map(|c| c.0), Some("shape"));
    assert_eq!(
        SHAPE_KINDS,
        [
            "ring",
            "heart",
            "plus",
            "cross",
            "arrow",
            "chevron",
            "exclamation",
            "warning"
        ]
    );
    // The kind's description names every mark with its number.
    for (i, k) in SHAPE_KINDS.iter().enumerate() {
        assert!(
            SHAPE.params[0].description.contains(&format!("{i} {k}")),
            "{k}"
        );
    }
}

// spec: SFX-267
#[test]
fn the_kind_rounds_to_even_and_clamps() {
    for (k, want) in [
        (0.0, 0),
        (0.4, 0),
        (0.5, 0),
        (1.5, 2),
        (2.5, 2),
        (3.6, 4),
        (6.5, 6),
        (7.0, 7),
        (9.0, 7),
        (-3.0, 0),
        (f32::NAN, 0),
        (f32::INFINITY, 7),
    ] {
        assert_eq!(shape_kind(k), want, "{k}");
    }
    // The distance follows the rounded kind.
    let p = [0.1, 0.3];
    for (k, whole) in [(1.4, 1.0), (2.5, 2.0), (12.0, 7.0)] {
        let mut a = defaults();
        let mut b = defaults();
        a[0] = k;
        b[0] = whole;
        assert_eq!(shape_distance(p, a), shape_distance(p, b), "{k}");
    }
}

// spec: SFX-267
#[test]
fn the_shape_look_is_a_parameter_a_file_and_rust_without_code_of_its_own() {
    let mut def = EffectDef::new("marks").emitter(
        EmitterDef::new("icon")
            .appearance("shape", Facing::Camera)
            .look_param("kind", 1.0)
            .custom("shape", Vec4::new(0.25, 0.0, 0.0, 0.0)),
    );
    assert_eq!(validate(&def), Ok(()));
    let list = param::params(&def);
    let names: Vec<&str> = list
        .iter()
        .filter(|p| p.path.starts_with("icon.look."))
        .map(|p| p.path.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "icon.look.kind",
            "icon.look.size",
            "icon.look.width",
            "icon.look.dashes",
            "icon.look.duty",
            "icon.look.soft",
            "icon.look.glow",
            "icon.look.outline",
        ]
    );
    let kind = list.iter().find(|p| p.path == "icon.look.kind").unwrap();
    assert_eq!(kind.value, 1.0);
    assert!(kind.title.starts_with("Shape · "), "{}", kind.title);
    assert!(
        kind.description.contains("7 warning"),
        "{}",
        kind.description
    );
    // The look is a choice of the built-in looks, `shape` the thirteenth.
    let choice = list.iter().find(|p| p.path == "icon.look").unwrap();
    assert_eq!(choice.value, 12.0);
    // Setting a number writes it.
    param::set(&mut def, "icon.look.dashes", 12.0).unwrap();
    assert_eq!(def.emitters[0].appearance.params["dashes"], 12.0);
    // RON and Rust hold the look, its numbers and the channel.
    let text = to_ron(&def).unwrap();
    assert!(text.contains("look: \"shape\""), "{text}");
    assert!(text.contains("\"dashes\": 12.0"), "{text}");
    assert_eq!(from_ron(&text).unwrap(), def);
    let rust = codegen::to_rust(&def);
    assert!(
        rust.contains("look: \"shape\".into()") && rust.contains("(\"dashes\", 12.0),"),
        "{rust}"
    );
    // A number the look does not have is refused, naming its numbers.
    def.emitters[0]
        .appearance
        .params
        .insert("radius".into(), 1.0);
    let errors = validate(&def).unwrap_err();
    assert!(
        errors.iter().any(|e| e.path == "icon.look.radius"
            && e.message
                .contains("kind, size, width, dashes, duty, soft, glow, outline")),
        "{errors:?}"
    );
}

// spec: SFX-268
#[test]
fn a_solid_ring_is_its_line_round_the_radius() {
    let v = mark(0);
    let (s, h) = (0.8, 0.075);
    for a in [0.0, 1.0, 2.5, -2.0] {
        assert!(close(shape_distance(at(a, s), v), -h, 1e-6));
        assert!(close(shape_distance(at(a, s + 0.2), v), 0.2 - h, 1e-6));
        assert!(close(shape_distance(at(a, s - h), v), 0.0, 1e-6));
    }
    assert!(close(shape_distance([0.0, 0.0], v), s - h, 1e-6));
    // Below one dash (rounded), a NaN dash count and a full duty: solid.
    for (n, duty) in [
        (0.4, 0.5),
        (f32::NAN, 0.5),
        (12.0, 1.0),
        (12.0, 1.5),
        (12.0, f32::NAN),
    ] {
        let mut w = v;
        w[3] = n;
        w[4] = duty;
        for a in [0.0, 0.13, 0.4, 2.0] {
            assert_eq!(
                shape_distance(at(a, 0.7), w),
                shape_distance(at(a, 0.7), v),
                "{n} {duty}"
            );
        }
    }
}

// spec: SFX-268
#[test]
fn a_dashed_ring_has_its_dashes_on_their_angles_with_round_ends() {
    let v = dashed(4.0, 0.5);
    let (s, h) = (0.8, 0.05);
    // Four dashes centred on the axes, each a quarter turn's half: ±π/8 round its centre.
    for k in 0..4 {
        let c = k as f32 * PI / 2.0;
        assert!(close(shape_distance(at(c, s), v), -h, 1e-6), "{k}");
        assert!(close(shape_distance(at(c + 0.3, s), v), -h, 1e-6), "{k}");
        // The gap's middle: the chord to the nearer end, less the half width.
        let gap = shape_distance(at(c + PI / 4.0, s), v);
        assert!(
            close(gap, 2.0 * s * (PI / 16.0).sin() - h, 1e-5),
            "{k}: {gap}"
        );
        assert!(gap > 0.0);
    }
    // Past an end the distance is to the end's point (a round cap).
    let end = at(PI / 8.0, s);
    let beyond = at(PI / 8.0 + 0.05, s + 0.02);
    let want = (beyond[0] - end[0]).hypot(beyond[1] - end[1]) - h;
    assert!(close(shape_distance(beyond, v), want, 1e-6));
    // The dash count rounds, ties to even.
    for (n, whole) in [(3.6, 4.0), (4.4, 4.0), (2.5, 2.0), (3.5, 4.0)] {
        for a in [0.1, 0.5, 1.2, 2.9] {
            assert_eq!(
                shape_distance(at(a, 0.75), dashed(n, 0.5)),
                shape_distance(at(a, 0.75), dashed(whole, 0.5)),
                "{n}"
            );
        }
    }
    // Duty 0: dots as wide as the line at the dashes' centres.
    let dots = dashed(8.0, 0.0);
    assert!(close(shape_distance(at(0.0, s), dots), -h, 1e-6));
    assert!(close(
        shape_distance(at(0.0, s + 0.03), dots),
        0.03 - h,
        1e-6
    ));
    assert!(shape_distance(at(PI / 8.0, s), dots) > 0.2);
    // One dash: duty of the full turn round the +x axis.
    let one = dashed(1.0, 0.25);
    assert!(shape_distance(at(0.7, s), one) < 0.0);
    assert!(shape_distance(at(PI, s), one) > 0.5);
}

// spec: SFX-268
#[test]
fn the_heart_plus_cross_and_arrow_sit_where_they_say() {
    let (s, h) = (0.8f32, 0.075f32);
    // Heart: S to either side, its point down, as high above the centre as below.
    let heart = mark(1);
    let a = s / (0.5 + 0.5 * FRAC_1_SQRT_2);
    let y0 = -a * (0.5 + 0.5 * FRAC_1_SQRT_2 - FRAC_1_SQRT_2) * 0.5;
    let (cx, cy) = (a * 0.5 * FRAC_1_SQRT_2, y0 + a * 0.5 * FRAC_1_SQRT_2);
    let bottom = y0 - a * FRAC_1_SQRT_2;
    let top = cy + a * 0.5;
    assert!(close(top, -bottom, 1e-6), "{top} {bottom}");
    assert!(close(shape_distance([0.0, bottom], heart), 0.0, 1e-6));
    assert!(close(shape_distance([0.0, bottom - 0.1], heart), 0.1, 1e-6));
    assert!(close(shape_distance([cx, top], heart), 0.0, 1e-6));
    assert!(close(shape_distance([-s, cy], heart), 0.0, 1e-6));
    assert!(close(shape_distance([s + 0.1, cy], heart), 0.1, 1e-6));
    assert!(shape_distance([0.0, 0.0], heart) < -0.3);
    // The notch between the lobes: the top of the turned square.
    assert!(close(
        shape_distance([0.0, y0 + a * FRAC_1_SQRT_2], heart),
        0.0,
        1e-6
    ));
    assert!(shape_distance([0.0, top - 0.02], heart) > 0.0);
    // Plus: arms S long, h half wide.
    let plus = mark(2);
    assert!(close(shape_distance([0.0, 0.0], plus), -h, 1e-6));
    assert!(close(shape_distance([s, 0.0], plus), 0.0, 1e-6));
    assert!(close(shape_distance([0.0, -s - 0.1], plus), 0.1, 1e-6));
    assert!(close(shape_distance([0.5, 0.5], plus), 0.5 - h, 1e-6));
    // Cross: the plus turned by 45°.
    let cross = mark(3);
    let d = s * FRAC_1_SQRT_2;
    assert!(close(shape_distance([d, d], cross), 0.0, 1e-5));
    assert!(close(shape_distance([-d, d], cross), 0.0, 1e-5));
    assert!(shape_distance([s, 0.0], cross) > 0.4);
    // Arrow up: tip at S, shaft from −S, head from 0.1·S, 0.6·S to either side.
    let arrow = mark(4);
    assert!(close(shape_distance([0.0, s], arrow), 0.0, 1e-6));
    assert!(close(shape_distance([0.0, s + 0.1], arrow), 0.1, 1e-6));
    assert!(close(shape_distance([0.0, -s], arrow), 0.0, 1e-6));
    assert!(close(shape_distance([0.0, -s - 0.1], arrow), 0.1, 1e-6));
    assert!(close(shape_distance([0.6 * s, 0.1 * s], arrow), 0.0, 1e-6));
    assert!(close(shape_distance([h, -0.5], arrow), 0.0, 1e-6));
    assert!(shape_distance([0.0, 0.5], arrow) < 0.0);
    assert!(shape_distance([0.3, -0.5], arrow) > 0.2);
}

// spec: SFX-268
#[test]
fn the_chevron_exclamation_and_warning_sit_where_they_say() {
    let (s, w) = (0.8f32, 0.15f32);
    let h = w / 2.0;
    // Chevron: a line through (−S, −S/2), (0, S/2), (S, −S/2); hollow below its tip.
    let chevron = mark(5);
    assert!(close(shape_distance([0.0, s / 2.0], chevron), -h, 1e-6));
    assert!(close(shape_distance([-s, -s / 2.0], chevron), -h, 1e-6));
    assert!(close(shape_distance([s / 2.0, 0.0], chevron), -h, 1e-6));
    assert!(close(
        shape_distance([0.0, 0.0], chevron),
        s / 2.0 * FRAC_1_SQRT_2 - h,
        1e-6
    ));
    // Exclamation: a bar from −0.3·S to the top, a dot at the bottom, a gap between.
    let mark6 = mark(6);
    assert!(close(shape_distance([0.0, 0.3], mark6), -h, 1e-6));
    assert!(close(shape_distance([0.0, s], mark6), 0.0, 1e-6));
    assert!(close(
        shape_distance([0.0, -s + 0.6 * w], mark6),
        -0.6 * w,
        1e-6
    ));
    assert!(close(shape_distance([0.0, -s], mark6), 0.0, 1e-6));
    assert!(shape_distance([0.0, -0.47], mark6) > 0.1);
    // Warning: a triangle with the exclamation cut out of it.
    let warning = mark(7);
    assert!(close(shape_distance([0.0, s], warning), 0.0, 1e-6));
    assert!(close(shape_distance([-s, -0.75 * s], warning), 0.0, 1e-6));
    assert!(close(shape_distance([0.0, -0.75 * s], warning), 0.0, 1e-6));
    assert!(shape_distance([-0.4, -0.5], warning) < -0.03);
    assert!(shape_distance([0.4, -0.5], warning) < -0.03);
    // The cut: the bar's middle and the dot's centre are outside the mark.
    assert!(close(
        shape_distance([0.0, 0.15 * s], warning),
        0.4 * w,
        1e-6
    ));
    assert!(close(
        shape_distance([0.0, -0.4 * s], warning),
        0.5 * w,
        1e-6
    ));
    assert!(shape_distance([0.0, -0.9], warning) > 0.0);
}

// spec: SFX-268
#[test]
fn an_outline_is_a_line_along_the_edge_and_size_scales_the_filled_marks() {
    for kind in 0..8 {
        let mut v = mark(kind);
        v[7] = 0.04;
        for p in [[0.0, 0.0], [0.3, 0.1], [-0.5, 0.5], [0.0, 0.79], [0.9, 0.9]] {
            let filled = shape_distance(p, mark(kind));
            assert!(
                close(shape_distance(p, v), filled.abs() - 0.02, 1e-6),
                "{kind}"
            );
        }
    }
    // The heart has no line: half the size is the same heart at half the scale.
    let mut small = mark(1);
    small[1] = 0.4;
    for p in [[0.1, 0.2], [-0.3, -0.5], [0.0, 0.7], [0.6, 0.1]] {
        let big = shape_distance(p, mark(1));
        let half = shape_distance([p[0] / 2.0, p[1] / 2.0], small);
        assert!(close(half, big / 2.0, 1e-6), "{p:?}");
    }
}

/// Every kind's numbers drawn freely in ranges that keep it a mark.
fn any_mark() -> impl Strategy<Value = [f32; 8]> {
    (
        0usize..8,
        0.1f32..1.0,
        0.02f32..0.5,
        0.0f32..20.0,
        0.0f32..1.0,
        prop_oneof![Just(0.0f32), 0.02f32..0.2],
    )
        .prop_map(|(kind, size, width, dashes, duty, outline)| {
            [kind as f32, size, width, dashes, duty, 0.02, 0.0, outline]
        })
}

proptest! {
    // spec: SFX-268
    #[test]
    fn every_mark_is_a_distance_bound(
        v in any_mark(),
        a in (-1.2f32..1.2, -1.2f32..1.2),
        b in (-1.2f32..1.2, -1.2f32..1.2),
    ) {
        let (p, q) = ([a.0, a.1], [b.0, b.1]);
        let gap = (p[0] - q[0]).hypot(p[1] - q[1]);
        let (dp, dq) = (shape_distance(p, v), shape_distance(q, v));
        prop_assert!(dp.is_finite() && dq.is_finite());
        prop_assert!((dp - dq).abs() <= gap * 1.001 + 1e-5, "{v:?}: {dp} {dq} {gap}");
    }

    // spec: SFX-268
    #[test]
    fn the_plus_and_the_ring_tell_inside_from_outside(
        size in 0.1f32..1.0,
        width in 0.02f32..0.5,
        x in -1.2f32..1.2,
        y in -1.2f32..1.2,
    ) {
        let h = width / 2.0;
        let plus = [2.0, size, width, 0.0, 0.5, 0.02, 0.0, 0.0];
        let d = shape_distance([x, y], plus);
        let inside = (x.abs() <= size && y.abs() <= h) || (x.abs() <= h && y.abs() <= size);
        prop_assume!(d.abs() > 1e-4);
        prop_assert_eq!(d < 0.0, inside);
        let ring = [0.0, size, width, 0.0, 0.5, 0.02, 0.0, 0.0];
        let d = shape_distance([x, y], ring);
        prop_assume!(d.abs() > 1e-4);
        prop_assert_eq!(d < 0.0, (x.hypot(y) - size).abs() <= h);
    }

    // spec: SFX-268
    #[test]
    fn a_dashed_ring_repeats_every_dash(
        n in 1u32..24,
        duty in 0.0f32..1.0,
        angle in -PI..PI,
        r in 0.0f32..1.2,
    ) {
        let v = dashed(n as f32, duty);
        let p = at(angle, r);
        let period = TAU / n as f32;
        let d = shape_distance(p, v);
        prop_assert!((shape_distance(turned(p, period), v) - d).abs() < 2e-4);
        prop_assert!((shape_distance(turned(p, -period), v) - d).abs() < 2e-4);
    }

    // spec: SFX-269
    #[test]
    fn coverage_stays_in_range(
        v in any_mark(),
        soft in 0.0f32..0.3,
        glow in -1.0f32..2.0,
        px in 0.0f32..0.2,
        turn in -3.0f32..3.0,
        x in -1.5f32..1.5,
        y in -1.5f32..1.5,
    ) {
        let mut v = v;
        v[5] = soft;
        v[6] = glow;
        let c = shape_coverage([x, y], turn, px, v);
        prop_assert!((0.0..=1.0).contains(&c), "{c}");
    }
}

// spec: SFX-268
#[test]
fn turning_a_dashed_ring_by_half_a_period_swaps_dashes_and_gaps() {
    let v = dashed(6.0, 0.5);
    let period = TAU / 6.0;
    for k in 0..6 {
        let centre = at(k as f32 * period, 0.8);
        assert!(shape_distance(centre, v) < 0.0);
        let gap = turned(centre, period / 2.0);
        assert!(shape_distance(gap, v) > 0.0);
        // A turn by a whole period: the same.
        assert!(close(
            shape_distance(turned(centre, period), v),
            shape_distance(centre, v),
            1e-5
        ));
    }
}

// spec: SFX-269
#[test]
fn coverage_fills_the_mark_with_an_edge_never_sharper_than_a_pixel() {
    let v = mark(2); // the plus: d = −h at the centre, d = 0.5 − h at (0.5, 0.5)
    assert_eq!(shape_coverage([0.0, 0.0], 0.0, 0.001, v), 1.0);
    assert_eq!(shape_coverage([0.5, 0.5], 0.0, 0.001, v), 0.0);
    // On the edge half; the edge spans ±soft, or ±px when a pixel is wider.
    let edge = [0.8, 0.0];
    assert!(close(shape_coverage(edge, 0.0, 0.001, v), 0.5, 1e-6));
    let out = |dx: f32, px: f32| shape_coverage([0.8 + dx, 0.0], 0.0, px, v);
    assert_eq!(out(0.021, 0.001), 0.0);
    assert!(out(0.019, 0.001) > 0.0);
    assert!(out(0.03, 0.05) > 0.0 && out(0.051, 0.05) == 0.0);
    // NaN softness or pixel: the other; both nothing: 1e-4.
    let mut nan = v;
    nan[5] = f32::NAN;
    assert_eq!(
        shape_coverage([0.81, 0.0], 0.0, 0.02, nan),
        shape_coverage([0.81, 0.0], 0.0, 0.02, {
            let mut z = v;
            z[5] = 0.0;
            z
        })
    );
    assert!(close(
        shape_coverage([0.8, 0.0], 0.0, f32::NAN, nan),
        0.5,
        1e-6
    ));
    assert_eq!(shape_coverage([0.8001, 0.0], 0.0, 0.0, nan), 0.0);
    // The smoothstep in between.
    let e = 0.02f32;
    let d = 0.01f32;
    let t = (d + e) / (2.0 * e);
    let want = 1.0 - t * t * (3.0 - 2.0 * t);
    assert!(close(out(d, 0.001), want, 1e-5));
}

// spec: SFX-269
#[test]
fn a_glow_haloes_the_mark_and_is_gone_at_the_quads_circle() {
    let mut v = mark(0);
    v[1] = 0.5;
    v[2] = 0.1;
    v[6] = 0.6;
    // Outside the edge: glow · e^(−d/0.1), while |q| ≤ 0.7; then fading to the circle.
    let q = [0.65, 0.0];
    let d = shape_distance(q, v);
    assert!(close(d, 0.1, 1e-6));
    assert!(close(
        shape_coverage(q, 0.0, 0.001, v),
        0.6 * (-d / 0.1).exp(),
        1e-6
    ));
    let far = [0.0, 0.85];
    assert!(close(
        shape_coverage(far, 0.0, 0.001, v),
        0.6 * (-0.3f32 / 0.1).exp() * 0.5,
        1e-6
    ));
    // Fading to nothing at the quad's inscribed circle.
    assert!(shape_coverage([0.92, 0.0], 0.0, 0.001, v) < shape_coverage(q, 0.0, 0.001, v));
    assert_eq!(shape_coverage([1.0, 0.0], 0.0, 0.001, v), 0.0);
    assert_eq!(shape_coverage([0.9, 0.9], 0.0, 0.001, v), 0.0);
    // Inside the mark it is full either way; glow above 1 is 1, below 0 none.
    assert_eq!(shape_coverage([0.5, 0.0], 0.0, 0.001, v), 1.0);
    let mut strong = v;
    strong[6] = 3.0;
    let mut full = v;
    full[6] = 1.0;
    assert_eq!(
        shape_coverage(q, 0.0, 0.001, strong),
        shape_coverage(q, 0.0, 0.001, full)
    );
    let mut none = v;
    none[6] = -1.0;
    assert_eq!(shape_coverage(q, 0.0, 0.001, none), 0.0);
    let mut nan = v;
    nan[6] = f32::NAN;
    assert_eq!(shape_coverage(q, 0.0, 0.001, nan), 0.0);
}

// spec: SFX-269
#[test]
fn the_channels_turn_turns_the_mark_counter_clockwise() {
    let arrow = mark(4);
    let c = |q: [f32; 2], turn: f32| shape_coverage(q, turn, 0.001, arrow);
    // Up the quad unturned; a quarter turn points it left, a half turn down.
    assert_eq!(c([0.0, 0.5], 0.0), 1.0);
    assert_eq!(c([-0.5, 0.0], 0.0), 0.0);
    assert_eq!(c([-0.5, 0.0], 0.25), 1.0);
    assert_eq!(c([0.0, 0.5], 0.25), 0.0);
    assert_eq!(c([0.0, -0.5], 0.5), 1.0);
    // A whole turn is none; the coverage is that of the point turned back.
    for turn in [0.1f32, 0.37, -0.2, 2.6] {
        for q in [[0.3f32, 0.2], [-0.4, 0.55], [0.1, -0.7]] {
            let back = turned(q, -TAU * turn);
            assert!(close(c(q, turn), c(back, 0.0), 1e-4), "{turn} {q:?}");
        }
    }
    for q in [[0.3f32, 0.2], [-0.4, 0.55]] {
        assert!(close(c(q, 1.0), c(q, 0.0), 1e-5));
    }
    // A dashed ring turned by its channel: a dash where a gap was.
    let ring = dashed(8.0, 0.5);
    let gap = at(TAU / 16.0, 0.8);
    assert_eq!(shape_coverage(gap, 0.0, 0.001, ring), 0.0);
    assert_eq!(shape_coverage(gap, 1.0 / 16.0, 0.001, ring), 1.0);
}

// spec: SFX-267, SFX-269
#[test]
fn a_channel_over_the_effects_age_turns_every_particle_alike() {
    // The recipe of SFX-267: the `shape` channel's x a straight line over the effect's age.
    let turn = Curve::linear(&[(0.0, Vec4::ZERO), (1.0, Vec4::new(0.05, 0.0, 0.0, 0.0))])
        .with_loops(Loop::Clamp, Loop::Extrapolate);
    let e = EmitterDef::new("ring")
        .rate(10.0)
        .capacity(32)
        .lifetime(0.6, 0.0)
        .speed(0.0, 0.0)
        .appearance("shape", Facing::Camera)
        .look_param("dashes", 12.0)
        .custom("shape", Prop::curve(Input::NodeAge, turn));
    let def = std::sync::Arc::new(EffectDef::new("turning").emitter(e));
    let mut inst = EffectInstance::new(def, 5);
    let mut t = 0.0;
    for _ in 0..150 {
        inst.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
        t += 1.0 / 60.0;
    }
    let batch = &inst.batches()[0];
    let stride = batch.layout().stride_vec4s() * 4;
    let n = batch.data.len() / stride;
    assert!(n > 3, "{n}");
    // Every live particle, whatever its age, carries the same turn: 0.05 a second.
    for i in 0..n {
        let x = batch.data[i * stride + 16];
        assert!(close(x, 0.05 * t, 1e-4), "{x} at {t}");
    }
}

// spec: SFX-268
#[test]
fn every_mark_has_an_inside_and_stays_off_the_quads_corners() {
    for kind in 0..8 {
        let v = mark(kind);
        let inside = [
            [0.8, 0.0],
            [0.0, 0.0],
            [0.0, 0.0],
            [0.0, 0.0],
            [0.0, 0.0],
            [0.0, 0.4],
            [0.0, 0.3],
            [-0.4, -0.5],
        ];
        assert!(
            shape_distance(inside[kind], v) < -0.05,
            "{}",
            SHAPE_KINDS[kind]
        );
        for corner in [[1.0, 1.0], [-1.0, 1.0], [1.0, -1.0], [-1.0, -1.0]] {
            assert!(
                shape_distance(corner, v) > 0.1,
                "{} at {corner:?}",
                SHAPE_KINDS[kind]
            );
        }
    }
}

// spec: SFX-268
#[test]
fn a_mark_of_no_size_has_no_triangle_filling_the_quad() {
    // A triangle of no area has no inside: the arrow at size 0 is its shaft's nothing, the
    // warning only the cut's dot, never the whole quad.
    for kind in [4usize, 7] {
        let mut v = mark(kind);
        for size in [0.0, -0.5] {
            v[1] = size;
            for p in [[0.9f32, 0.9], [-0.7, 0.2], [0.0, -0.95], [0.3, 0.0]] {
                assert!(
                    shape_distance(p, v) > 0.0,
                    "{} at {size}, {p:?}",
                    SHAPE_KINDS[kind]
                );
                assert_eq!(shape_coverage(p, 0.0, 0.001, v), 0.0);
            }
        }
    }
}

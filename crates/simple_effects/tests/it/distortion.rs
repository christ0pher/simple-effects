//! Distortion's data and arithmetic (spec docs/spec.md SFX-241, SFX-242, SFX-244).

use proptest::prelude::*;
use simple_effects::distortion::{
    DISTORTION_MAX, DISTORTION_MIN, distortion_offset, distortion_read, distortion_step,
    distortion_sum, distortion_uv, distorts,
};
use simple_effects::{
    Control, ControlTarget, EffectDef, EmitterDef, Facing, MapMode, codegen, io, look, param,
    quick, rng,
};

/// The look's numbers with only a radial push: strength 0.1, radial 1, radius 0.6, width 0.25.
const RING: [f32; 7] = [0.1, 1.0, 0.6, 0.25, 0.0, 3.0, 1.0];

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-6 + 1e-5 * b.abs()
}

// spec: SFX-241, SFX-267
#[test]
fn the_catalogue_holds_distortion_at_eleven_with_its_seven_numbers() {
    assert_eq!(look::LOOKS.len(), 13);
    assert_eq!(look::LOOKS[11], &look::DISTORTION);
    assert_eq!(look::NAMES[11], "distortion");
    assert_eq!(look::index("distortion"), Some(11));
    assert_eq!(look::NAMES.len(), look::LOOKS.len());
    let spec = look::DISTORTION;
    assert!(spec.aliases.is_empty() && spec.channel.is_none());
    let got: Vec<(&str, f32)> = spec.params.iter().map(|p| (p.name, p.default)).collect();
    assert_eq!(
        got,
        [
            ("strength", 0.1),
            ("radial", 1.0),
            ("radius", 0.6),
            ("width", 0.25),
            ("noise", 0.0),
            ("scale", 3.0),
            ("speed", 1.0),
        ]
    );
    // The defaults are the numbers `RING` spells out.
    let defaults: Vec<f32> = look::values(&spec, &Default::default());
    assert_eq!(defaults, RING);
    for p in spec.params {
        assert!(
            !p.title.is_empty() && !p.description.is_empty(),
            "{}",
            p.name
        );
        assert!(p.range.0 < p.range.1 && p.range.0 <= p.default && p.default <= p.range.1);
    }
}

// spec: SFX-241
#[test]
fn a_ring_pushes_along_the_line_from_the_centre_strongest_at_its_radius() {
    // At the ring's radius, away from the edge: the whole strength, outward.
    let o = distortion_offset([0.6, 0.0], 0.0, 1, 1.0, RING);
    assert!(close(o[0], 0.1) && o[1] == 0.0, "{o:?}");
    // Inside the ring: exp(−((0.3 − 0.6)/0.25)²) = exp(−1.44) of it, at half alpha.
    let o = distortion_offset([0.0, 0.3], 0.0, 1, 0.5, RING);
    assert!(o[0] == 0.0 && close(o[1], 0.05 * (-1.44f32).exp()), "{o:?}");
    assert!(close(o[1], 0.011_846_39), "{o:?}");
    // Near the centre the direction shrinks (0.1 / 0.25) instead of jumping: exp(−4) · 0.4.
    let o = distortion_offset([0.1, 0.0], 0.0, 1, 1.0, RING);
    assert!(close(o[0], 0.1 * 0.4 * (-4.0f32).exp()), "{o:?}");
    assert_eq!(distortion_offset([0.0, 0.0], 0.0, 1, 1.0, RING), [0.0, 0.0]);
    // Toward the rim the edge fades it: smoothstep(4 · (1 − 0.9025)) = 0.39² · (3 − 0.78).
    let o = distortion_offset([0.95, 0.0], 0.0, 1, 1.0, RING);
    let want = 0.1 * (-1.96f32).exp() * (0.39 * 0.39 * (3.0 - 0.78));
    assert!(
        close(o[0], want) && close(o[0], 0.004_756_2),
        "{o:?} {want}"
    );
    // A negative radial share pulls inward (a lens), a negative strength as well.
    let mut lens = RING;
    lens[1] = -1.0;
    let o = distortion_offset([0.6, 0.0], 0.0, 1, 1.0, lens);
    assert!(close(o[0], -0.1), "{o:?}");
    let mut back = RING;
    back[0] = -0.1;
    assert_eq!(distortion_offset([0.6, 0.0], 0.0, 1, 1.0, back), o);
    // The alpha is clamped to 0..1.
    assert_eq!(
        distortion_offset([0.6, 0.0], 0.0, 1, 3.0, RING),
        distortion_offset([0.6, 0.0], 0.0, 1, 1.0, RING)
    );
    // Seed and age do not matter without the wobble.
    assert_eq!(
        distortion_offset([0.3, 0.4], 2.5, 77, 1.0, RING),
        distortion_offset([0.3, 0.4], 0.0, 1, 1.0, RING)
    );
}

// spec: SFX-241
#[test]
fn nothing_without_strength_without_alpha_and_outside_the_circle() {
    let mut both = RING;
    both[4] = 0.7;
    for q in [[0.6, 0.0], [0.1, -0.2], [0.0, 0.0], [-0.5, 0.5]] {
        let mut none = both;
        none[0] = 0.0;
        assert_eq!(distortion_offset(q, 1.0, 9, 1.0, none), [0.0, 0.0]);
        assert_eq!(distortion_offset(q, 1.0, 9, 0.0, both), [0.0, 0.0]);
        assert_eq!(distortion_offset(q, 1.0, 9, -1.0, both), [0.0, 0.0]);
        assert_eq!(distortion_offset(q, 1.0, 9, f32::NAN, both), [0.0, 0.0]);
    }
    // On and outside the inscribed circle (the quad's corners too).
    for q in [
        [1.0, 0.0],
        [0.0, -1.0],
        [0.8, 0.8],
        [1.0, 1.0],
        [-0.71, 0.71],
    ] {
        assert_eq!(distortion_offset(q, 1.0, 9, 1.0, both), [0.0, 0.0], "{q:?}");
    }
    // Just inside there is some.
    assert_ne!(distortion_offset([0.7, 0.7], 1.0, 9, 1.0, both), [0.0, 0.0]);
}

/// `look`'s private `hash01`, from the public hash.
fn hash01(x: u32) -> f32 {
    (rng::hash_u32(x) >> 8) as f32 * (1.0 / 16_777_216.0)
}

// spec: SFX-241
#[test]
fn the_wobble_is_the_wisps_noise_strongest_at_the_centre_and_each_seeds_own() {
    // strength 0.2, no radial push, wobble 0.5 at scale 2 drifting 1.5 a second.
    let v = [0.2, 0.0, 0.6, 0.25, 0.5, 2.0, 1.5];
    let (q, age, seed) = ([0.3f32, -0.4f32], 2.0f32, 0xabcdu32);
    let o = distortion_offset(q, age, seed, 0.8, v);
    let ox = hash01(seed ^ 0x1656_67b1) * 64.0;
    let oy = hash01(seed ^ 0xd3a2_646c) * 64.0 + age * 1.5;
    let (px, py) = (q[0] * 2.0 + ox, q[1] * 2.0 + oy);
    let blob = (1.0f32 - 0.25) * (1.0 - 0.25);
    let k = 0.2 * 0.8 * 0.5 * blob;
    let want = [
        k * 2.0 * (look::fbm(px, py) - 0.5),
        k * 2.0 * (look::fbm(px + 5.2, py + 1.3) - 0.5),
    ];
    assert!(
        close(o[0], want[0]) && close(o[1], want[1]),
        "{o:?} {want:?}"
    );
    assert_ne!(o, [0.0, 0.0]);
    // It fades to the rim: at nine tenths of the way out at most (1 − 0.81)² of the wobble.
    let rim = distortion_offset([0.9, 0.0], age, seed, 0.8, v);
    let most = 0.2 * 0.8 * 0.5 * (0.19f32 * 0.19) * 1.000_01;
    assert!(rim[0].abs() <= most && rim[1].abs() <= most, "{rim:?}");
    // Another seed, another pattern; another age, the pattern has drifted.
    assert_ne!(distortion_offset(q, age, seed + 1, 0.8, v), o);
    assert_ne!(distortion_offset(q, age + 0.5, seed, 0.8, v), o);
    // Without drift the age does not matter.
    let mut still = v;
    still[6] = 0.0;
    assert_eq!(
        distortion_offset(q, 0.0, seed, 0.8, still),
        distortion_offset(q, 9.0, seed, 0.8, still)
    );
    // Both parts add.
    let mut both = v;
    both[1] = 1.0;
    let ring_only = {
        let mut r = both;
        r[4] = 0.0;
        distortion_offset(q, age, seed, 0.8, r)
    };
    let sum = distortion_offset(q, age, seed, 0.8, both);
    assert!(close(sum[0], ring_only[0] + o[0]) && close(sum[1], ring_only[1] + o[1]));
}

proptest! {
    // spec: SFX-241
    #[test]
    fn an_offset_is_finite_and_bounded_by_its_strength_and_alpha(
        qx in -1.2f32..1.2, qy in -1.2f32..1.2, age in 0.0f32..100.0, seed: u32,
        alpha in -0.5f32..2.0, strength in -1.0f32..1.0, radial in -2.0f32..2.0,
        radius in 0.0f32..1.0, width in 0.0f32..1.0, noise in -1.0f32..1.0,
        scale in 0.0f32..10.0, speed in 0.0f32..5.0,
    ) {
        let v = [strength, radial, radius, width, noise, scale, speed];
        let o = distortion_offset([qx, qy], age, seed, alpha, v);
        let bound = strength.abs() * alpha.clamp(0.0, 1.0) * (radial.abs() + noise.abs());
        for c in o {
            prop_assert!(c.is_finite());
            prop_assert!(c.abs() <= bound * (1.0 + 1e-5) + 1e-9, "{c} > {bound}");
        }
        if qx * qx + qy * qy >= 1.0 || alpha <= 0.0 || strength == 0.0 {
            prop_assert_eq!(o, [0.0, 0.0]);
        }
        // Twice the strength, twice the offset; the alpha scales it the same way.
        let mut twice = v;
        twice[0] = 2.0 * strength;
        let o2 = distortion_offset([qx, qy], age, seed, alpha, twice);
        prop_assert_eq!(o2, [2.0 * o[0], 2.0 * o[1]]);
    }

    // spec: SFX-241
    #[test]
    fn a_ring_is_the_same_all_around_and_points_along_the_radius(
        r in 0.01f32..0.99, angle in 0.0f32..std::f32::consts::TAU, turn in 0.0f32..std::f32::consts::TAU,
        radial in -1.0f32..1.0, radius in 0.0f32..1.0, width in 0.02f32..1.0,
    ) {
        let v = [0.3, radial, radius, width, 0.0, 3.0, 1.0];
        let at = |a: f32| distortion_offset([r * a.cos(), r * a.sin()], 0.0, 5, 1.0, v);
        let (o, p) = (at(angle), at(angle + turn));
        let len = |o: [f32; 2]| (o[0] * o[0] + o[1] * o[1]).sqrt();
        prop_assert!((len(o) - len(p)).abs() <= 1e-5 * (1.0 + len(o)), "{} {}", len(o), len(p));
        // Along the radius: no part across it, outward exactly when the share is positive.
        let (c, s) = (angle.cos(), angle.sin());
        let across = o[0] * -s + o[1] * c;
        let along = o[0] * c + o[1] * s;
        prop_assert!(across.abs() <= 1e-6, "{across}");
        prop_assert!(along * radial >= 0.0);
    }
}

// spec: SFX-242
#[test]
fn an_offset_on_the_screen_is_the_difference_of_two_points_in_viewport_fractions() {
    // The middle of the view, then half way to its right and top: x grows right, y down.
    let o = distortion_uv([0.0, 0.0, 0.5, 1.0], [0.5, 0.5, 0.5, 1.0]);
    assert_eq!(o, [0.25, -0.25]);
    // Clip coordinates are divided by w: the same step at twice the distance is half as far.
    let near = distortion_uv([0.2, 0.0, 0.1, 2.0], [0.6, 0.0, 0.1, 2.0]);
    let far = distortion_uv([0.2, 0.0, 0.1, 4.0], [0.6, 0.0, 0.1, 4.0]);
    assert!(
        close(near[0], 0.1) && close(far[0], 0.05),
        "{near:?} {far:?}"
    );
    assert_eq!((near[1], far[1]), (0.0, 0.0));
    // No step, no offset.
    assert_eq!(
        distortion_uv([0.3, -0.2, 0.5, 1.5], [0.3, -0.2, 0.5, 1.5]),
        [0.0, 0.0]
    );
    // Behind the camera (or on its plane), or not a number: nothing.
    let ok = [0.0, 0.0, 0.5, 1.0];
    for bad in [
        [0.5, 0.5, 0.5, 0.0],
        [0.5, 0.5, 0.5, -1.0],
        [0.5, 0.5, 0.5, 1e-7],
        [0.5, 0.5, 0.5, f32::NAN],
        [f32::NAN, 0.5, 0.5, 1.0],
        [f32::INFINITY, 0.5, 0.5, 1.0],
    ] {
        assert_eq!(distortion_uv(ok, bad), [0.0, 0.0], "{bad:?}");
        assert_eq!(distortion_uv(bad, ok), [0.0, 0.0], "{bad:?}");
    }
}

// spec: SFX-242
#[test]
fn a_fragments_step_in_the_world_is_its_offset_along_the_quads_axes_times_its_half_size() {
    // A camera-facing quad seen along -Z: right +X, up +Y.
    let step = distortion_step([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 2.0, [0.25, -0.5]);
    assert_eq!(step, [0.5, -1.0, 0.0]);
    // A quad lying on the ground (right +X, up -Z): the step stays in the ground's plane.
    let step = distortion_step([1.0, 0.0, 0.0], [0.0, 0.0, -1.0], 0.5, [0.2, 0.4]);
    assert!(
        close(step[0], 0.1) && step[1] == 0.0 && close(step[2], -0.2),
        "{step:?}"
    );
    assert_eq!(
        distortion_step([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 3.0, [0.0, 0.0]),
        [0.0; 3]
    );
    // Seen from above at the same distance, the step along the ground's far axis is as long
    // on the screen as the one across; seen at a slant it is foreshortened.
    let across = distortion_uv([0.0, 0.0, 0.1, 5.0], [0.5, 0.0, 0.1, 5.0])[0];
    // Half a unit away from the camera along its view: the point's w grows, its x and y stay.
    let along = distortion_uv([0.2, 0.2, 0.1, 5.0], [0.2, 0.2, 0.1, 5.5]);
    assert!(close(across, 0.05));
    assert!(
        along[0].abs() < across * 0.1 && along[1].abs() < across * 0.1,
        "{along:?}"
    );
}

// spec: SFX-242
#[test]
fn offsets_add_and_small_ones_change_nothing() {
    assert_eq!(distortion_sum(&[]), [0.0, 0.0]);
    assert_eq!(distortion_sum(&[[0.25, -0.5]]), [0.25, -0.5]);
    let all = [[0.25, -0.5], [0.5, 0.125], [-1.0, 0.25]];
    assert_eq!(distortion_sum(&all), [-0.25, -0.125]);
    let mut back = all;
    back.reverse();
    assert_eq!(distortion_sum(&back), [-0.25, -0.125]);
    // Opposite pushes cancel.
    assert!(!distorts(distortion_sum(&[[0.01, 0.0], [-0.01, 0.0]])));
    assert_eq!(DISTORTION_MIN, 1.0 / 65536.0);
    assert!(!distorts([0.0, 0.0]));
    assert!(!distorts([DISTORTION_MIN, -DISTORTION_MIN]));
    assert!(distorts([DISTORTION_MIN * 1.01, 0.0]));
    assert!(distorts([0.0, -DISTORTION_MIN * 1.01]));
    assert!(!distorts([f32::NAN, f32::NAN]));
    assert!(distorts([f32::NAN, 0.1]));
}

// spec: SFX-242
#[test]
fn a_read_is_clamped_to_a_quarter_of_the_view_and_stays_inside_it() {
    assert_eq!(DISTORTION_MAX, 0.25);
    let texel = [1.0 / 320.0, 1.0 / 240.0];
    // No offset: the pixel itself.
    assert_eq!(distortion_read([0.4, 0.6], [0.0, 0.0], texel), [0.4, 0.6]);
    // A small one adds.
    let r = distortion_read([0.4, 0.6], [0.05, -0.1], texel);
    assert!(close(r[0], 0.45) && close(r[1], 0.5), "{r:?}");
    // A large one is cut to a quarter of the view, per axis.
    let r = distortion_read([0.5, 0.5], [0.9, -0.3], texel);
    assert_eq!(r, [0.75, 0.25]);
    // Not a number: no offset on that axis.
    assert_eq!(
        distortion_read([0.5, 0.5], [f32::NAN, 0.1], texel),
        [0.5, 0.6]
    );
    // At the view's edges the read stops at the outermost pixels' centres.
    let r = distortion_read([0.9, 0.1], [0.25, -0.25], texel);
    assert_eq!(r, [1.0 - 0.5 / 320.0, 0.5 / 240.0]);
}

proptest! {
    // spec: SFX-242
    #[test]
    fn a_read_never_leaves_the_view_nor_goes_further_than_the_clamp(
        px in 0u32..320, py in 0u32..240, ox in -3.0f32..3.0, oy in -3.0f32..3.0,
    ) {
        let texel = [1.0 / 320.0, 1.0 / 240.0];
        let uv = [(px as f32 + 0.5) * texel[0], (py as f32 + 0.5) * texel[1]];
        let r = distortion_read(uv, [ox, oy], texel);
        for k in 0..2 {
            prop_assert!(r[k] >= 0.5 * texel[k] && r[k] <= 1.0 - 0.5 * texel[k], "{r:?}");
            prop_assert!((r[k] - uv[k]).abs() <= DISTORTION_MAX + 1e-6, "{r:?} {uv:?}");
        }
        // A pixel's own centre is where it reads without an offset (the outermost pixels'
        // centres are the range's ends, up to rounding).
        let same = distortion_read(uv, [0.0, 0.0], texel);
        if (1..319).contains(&px) && (1..239).contains(&py) {
            prop_assert_eq!(same, uv);
        } else {
            prop_assert!((same[0] - uv[0]).abs() <= 1e-6 && (same[1] - uv[1]).abs() <= 1e-6);
        }
    }

    // spec: SFX-242
    #[test]
    fn the_same_step_in_the_world_is_smaller_on_the_screen_further_away(
        x in -0.5f32..0.5, step in 0.01f32..0.3, w in 0.5f32..50.0, k in 1.5f32..8.0,
    ) {
        let at = |w: f32| distortion_uv([x, 0.0, 0.1, w], [x + step, 0.0, 0.1, w])[0];
        let (near, far) = (at(w), at(w * k));
        prop_assert!(near > 0.0 && far > 0.0);
        prop_assert!((near / far - k).abs() <= 1e-3 * k, "{near} {far} {k}");
    }
}

fn haze() -> EffectDef {
    EffectDef::new("hot").emitter(EmitterDef::new("haze").appearance("distortion", Facing::Camera))
}

// spec: SFX-244
#[test]
fn the_look_and_its_numbers_are_parameters_ron_and_rust() {
    let mut def = haze();
    let list = param::params(&def);
    let p = list.iter().find(|p| p.path == "haze.look").unwrap();
    assert_eq!(look::NAMES[p.value as usize], "distortion");
    assert!(p.description.contains("distortion"), "{}", p.description);
    let numbers: Vec<_> = list
        .iter()
        .filter(|p| p.path.starts_with("haze.look."))
        .collect();
    assert_eq!(numbers.len(), 7);
    for (p, spec) in numbers.iter().zip(look::DISTORTION.params) {
        assert_eq!(p.path, format!("haze.look.{}", spec.name));
        assert_eq!(p.value, spec.default);
        assert_eq!(p.typical, Some(spec.range));
        assert_eq!(p.unit, spec.unit);
        assert!(p.title.starts_with("Distortion · "), "{}", p.title);
        assert!(p.description.contains(spec.description));
    }
    // Nothing set: nothing written; an older file without the look reads as before.
    let text = io::to_ron(&def).unwrap();
    assert!(
        text.contains("look: \"distortion\"") && !text.contains("params:"),
        "{text}"
    );
    // A number set is written and read back, in RON and in Rust.
    assert!(!param::set(&mut def, "haze.look.strength", 0.03).unwrap());
    assert!(!param::set(&mut def, "haze.look.noise", 1.0).unwrap());
    assert_eq!(param::get(&def, "haze.look.strength"), Some(0.03));
    assert_eq!(param::get(&def, "haze.look.radius"), Some(0.6));
    let text = io::to_ron(&def).unwrap();
    assert!(
        text.contains("\"strength\": 0.03") && text.contains("\"noise\": 1.0"),
        "{text}"
    );
    assert_eq!(io::from_ron(&text).unwrap(), def);
    let rust = codegen::to_rust(&def);
    assert!(rust.contains("look: \"distortion\".into()"), "{rust}");
    assert!(rust.contains("(\"strength\", 0.03),"), "{rust}");
    // Choosing the look from another one starts from its defaults.
    let mut other = EffectDef::new("t").emitter(EmitterDef::new("e"));
    assert!(param::set(&mut other, "e.look", 11.0).unwrap());
    assert_eq!(other.emitters[0].appearance.look, "distortion");
    assert_eq!(param::get(&other, "e.look.strength"), Some(0.1));
    // A number the look does not have is refused; a value that is not a number too.
    let mut bad = haze();
    bad.emitters[0]
        .appearance
        .params
        .insert("glare".into(), 1.0);
    let errors = param::validate(&bad).unwrap_err();
    assert_eq!(errors[0].path, "haze.look.glare");
    assert!(
        errors[0].message.contains("strength"),
        "{}",
        errors[0].message
    );
    assert!(param::set(&mut def, "haze.look.strength", f32::NAN).is_err());
    assert_eq!(param::get(&def, "haze.look.strength"), Some(0.03));
}

// spec: SFX-244
#[test]
fn a_control_scales_the_strength_down_to_nothing() {
    let mut def = haze();
    param::set(&mut def, "haze.look.strength", 0.04).unwrap();
    def.controls.push(
        Control::slider("heat", "Heat", (0.0, 2.0), 1.0).target(ControlTarget {
            path: "haze.look.strength".into(),
            mode: MapMode::Multiply,
            scale: 1.0,
            offset: 0.0,
        }),
    );
    assert!(param::validate(&def).is_ok());
    // At its default the bake is the definition's own number.
    assert_eq!(
        quick::bake(&def).def.emitters[0]
            .appearance
            .param("strength"),
        Some(0.04)
    );
    assert!(!param::set(&mut def, "control.heat", 0.0).unwrap());
    let baked = quick::bake(&def).def;
    assert_eq!(baked.emitters[0].appearance.param("strength"), Some(0.0));
    param::set(&mut def, "control.heat", 2.0).unwrap();
    let baked = quick::bake(&def).def;
    assert_eq!(baked.emitters[0].appearance.param("strength"), Some(0.08));
    // A strength left at the look's default is scaled from that default.
    let mut plain = haze();
    plain.controls = def.controls.clone();
    param::set(&mut plain, "control.heat", 0.5).unwrap();
    assert_eq!(
        quick::bake(&plain).def.emitters[0]
            .appearance
            .param("strength"),
        Some(0.05)
    );
}

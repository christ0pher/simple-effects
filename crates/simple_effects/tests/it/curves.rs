//! Curves and properties (spec simple_effects.md SFX-001..SFX-005).

use proptest::prelude::*;
use simple_effects::glam::Vec4;
use simple_effects::{Ctx, Curve, Curve2, Input, Interp, Key, MAX_PARAMS, Prop};

const ALL: [Interp; 5] = [
    Interp::Step,
    Interp::Linear,
    Interp::EaseIn,
    Interp::EaseOut,
    Interp::Smooth,
];

fn ctx() -> Ctx {
    Ctx {
        intensity: 0.0,
        lod: 1.0,
        node_age: 0.0,
        particle_age_norm: 0.0,
        particle_speed: 0.0,
        params: [0.0; MAX_PARAMS],
        strip: 0.0,
    }
}

// spec: SFX-001
#[test]
fn a_curve_clamps_outside_and_interpolates_inside() {
    let c = Curve::new(vec![
        Key::with(0.0, 0.0, Interp::Linear),
        Key::with(1.0, 10.0, Interp::Step),
        Key::with(2.0, 20.0, Interp::EaseIn),
        Key::with(3.0, 40.0, Interp::EaseOut),
        Key::with(4.0, 0.0, Interp::Smooth),
        Key::with(5.0, 100.0, Interp::Linear),
    ]);
    assert_eq!(c.eval(-1.0), 0.0);
    assert_eq!(c.eval(f32::NAN), 0.0);
    assert_eq!(c.eval(9.0), 100.0);
    assert_eq!(c.eval(0.25), 2.5); // linear
    assert_eq!(c.eval(1.0), 10.0);
    assert_eq!(c.eval(1.99), 10.0); // step holds
    assert_eq!(c.eval(2.0), 20.0);
    assert_eq!(c.eval(2.5), 25.0); // ease in: 20 + 20·0.25
    assert_eq!(c.eval(3.5), 10.0); // ease out: 40 - 40·0.75
    assert_eq!(c.eval(4.5), 50.0); // smooth at the middle
    assert_eq!(Interp::Smooth.shape(0.25), 0.15625);
}

// spec: SFX-003
#[test]
fn keys_sort_by_time_and_equal_times_keep_their_order() {
    let c = Curve::new(vec![
        Key::new(2.0, 2.0),
        Key::new(1.0, 1.0),
        Key::new(1.0, 5.0),
        Key::new(0.0, 0.0),
    ]);
    let times: Vec<f32> = c.keys().iter().map(|k| k.t).collect();
    assert_eq!(times, vec![0.0, 1.0, 1.0, 2.0]);
    assert_eq!(c.keys()[1].value, 1.0);
    assert_eq!(c.keys()[2].value, 5.0);
    // At the shared time the later key's segment starts.
    assert_eq!(c.eval(1.0), 5.0);
    assert_eq!(c.eval(0.5), 0.5);
}

// spec: SFX-003
#[test]
#[should_panic]
fn a_curve_without_keys_panics() {
    let _ = Curve::<f32>::new(Vec::new());
}

// spec: SFX-002
#[test]
fn nan_key_values_pass_through_without_a_panic() {
    let c = Curve::linear(&[(0.0, f32::NAN), (1.0, f32::NAN)]);
    assert!(c.eval(0.5).is_nan());
    let c = Curve::linear(&[(0.0, Vec4::splat(f32::NAN)), (1.0, Vec4::ONE)]);
    assert!(c.eval(0.5).x.is_nan());
}

// spec: SFX-004
#[test]
fn properties_read_their_inputs() {
    let mut c = ctx();
    c.intensity = 0.5;
    c.lod = 0.25;
    c.node_age = 3.0;
    c.particle_age_norm = 0.75;
    c.params[2] = 7.0;
    let ident = Curve::linear(&[(0.0, 0.0), (100.0, 100.0)]);
    let read = |input| Prop::curve(input, ident.clone()).eval(&c);
    assert_eq!(read(Input::Intensity), 0.5);
    assert_eq!(read(Input::Lod), 0.25);
    assert_eq!(read(Input::NodeAge), 3.0);
    assert_eq!(read(Input::ParticleAgeNorm), 0.75);
    assert_eq!(read(Input::Param(2)), 7.0);
    assert_eq!(read(Input::Param(200)), 0.0);
    assert_eq!(Prop::Const(4.0f32).eval(&c), 4.0);
}

// spec: SFX-005
#[test]
fn a_curve_of_curves_blends_its_inner_curves() {
    let low = Curve::linear(&[(0.0, 0.0), (1.0, 10.0)]);
    let high = Curve::linear(&[(0.0, 100.0), (1.0, 200.0)]);
    let p = Prop::curve2(
        Input::Intensity,
        Input::ParticleAgeNorm,
        vec![(1.0, high), (0.0, low)],
    );
    let at = |i, a| {
        let mut c = ctx();
        c.intensity = i;
        c.particle_age_norm = a;
        p.eval(&c)
    };
    assert_eq!(at(0.0, 0.5), 5.0);
    assert_eq!(at(-3.0, 0.5), 5.0);
    assert_eq!(at(1.0, 0.5), 150.0);
    assert_eq!(at(7.0, 0.0), 100.0);
    assert_eq!(at(0.5, 0.0), 50.0);
    assert_eq!(at(0.5, 1.0), 105.0);
    assert_eq!(at(f32::NAN, 1.0), 10.0);
    let v = Curve2::new(vec![
        (0.0, Curve::constant(Vec4::ZERO)),
        (2.0, Curve::constant(Vec4::ONE)),
    ]);
    assert_eq!(v.eval(1.0, 0.0), Vec4::splat(0.5));
}

fn keys() -> impl Strategy<Value = Vec<(f32, f32, usize)>> {
    prop::collection::vec((-100.0f32..100.0, -1.0e6f32..1.0e6, 0usize..5), 1..12)
}

proptest! {
    // spec: SFX-002
    #[test]
    fn every_interpolation_stays_within_its_segment(keys in keys(), x in -200.0f32..200.0) {
        let curve = Curve::new(keys.iter().map(|&(t, v, i)| Key::with(t, v, ALL[i])).collect());
        let ks = curve.keys();
        let y = curve.eval(x);
        let lo = ks.iter().map(|k| k.value).fold(f32::INFINITY, f32::min);
        let hi = ks.iter().map(|k| k.value).fold(f32::NEG_INFINITY, f32::max);
        prop_assert!(lo <= y && y <= hi, "{y} outside [{lo}, {hi}]");
        if x > ks[0].t && x < ks[ks.len() - 1].t {
            let i = ks.partition_point(|k| k.t <= x) - 1;
            let (a, b) = (ks[i].value, ks[i + 1].value);
            prop_assert!(a.min(b) <= y && y <= a.max(b), "{y} outside segment [{a}, {b}]");
            if ks[i].interp == Interp::Step {
                prop_assert_eq!(y, a);
            }
        }
    }

    // spec: SFX-002
    #[test]
    fn a_vector_curve_stays_within_its_keys_per_component(
        a in prop::array::uniform4(-1.0e3f32..1.0e3),
        b in prop::array::uniform4(-1.0e3f32..1.0e3),
        i in 0usize..5,
        x in -1.0f32..2.0,
    ) {
        let (a, b) = (Vec4::from_array(a), Vec4::from_array(b));
        let c = Curve::new(vec![Key::with(0.0, a, ALL[i]), Key::with(1.0, b, Interp::Linear)]);
        let y = c.eval(x);
        prop_assert!(a.min(b).cmple(y).all() && y.cmple(a.max(b)).all());
    }
}

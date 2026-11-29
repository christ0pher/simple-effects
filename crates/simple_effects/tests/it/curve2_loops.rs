//! SE2r: a curve of curves loops its outer value (spec simple_effects.md SFX-159): the mapping
//! (as a curve's loops, SFX-052), the readers that follow it (`eval`, `weights`, `nearest`, a
//! property's `eval` and the GPU tables), the parameters and their validation, and the files
//! (RON and Rust) that keep old definitions as they were.

use proptest::prelude::*;
use simple_effects::glam::{Affine3A, Vec3, Vec4};
use simple_effects::{
    Ctx, Curve, Curve2, EffectDef, EffectInstance, EmitterDef, Input, Inputs, Interp, Loop,
    LoopSide, MAX_PARAMS, Prop, codegen, gpu, io, param,
};
use std::sync::Arc;

fn close(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol * (1.0 + a.abs().max(b.abs()))
}

/// Inner curves over `0..1` keyed by `outer`: line `j` runs from `a_j` to `b_j`.
fn curves(outer: &[f32], ends: &[(f32, f32)]) -> Curve2<f32> {
    Curve2::new(
        outer
            .iter()
            .zip(ends)
            .map(|(k, (a, b))| {
                (
                    *k,
                    Curve::from_points(Interp::Linear, &[(0.0, *a), (1.0, *b)]),
                )
            })
            .collect(),
    )
}

/// 2..5 outer keys at least `0.1` apart from `-1`, each with an inner line's two ends.
fn curve2_strategy() -> impl Strategy<Value = (Vec<f32>, Vec<(f32, f32)>)> {
    (2usize..5).prop_flat_map(|n| {
        (
            prop::collection::vec(0.1f32..1.0, n),
            prop::collection::vec((-5.0f32..5.0, -5.0f32..5.0), n),
        )
            .prop_map(|(gaps, ends)| {
                let mut k = -1.0;
                let outer = gaps
                    .iter()
                    .map(|g| {
                        k += g;
                        k
                    })
                    .collect();
                (outer, ends)
            })
    })
}

fn ctx(node_age: f32, particle_age_norm: f32) -> Ctx {
    Ctx {
        intensity: 0.0,
        lod: 1.0,
        node_age,
        particle_age_norm,
        particle_speed: 0.0,
        params: [0.0; MAX_PARAMS],
        strip: 0.0,
    }
}

proptest! {
    // spec: SFX-159
    #[test]
    fn repeat_is_periodic_in_the_outer_span(
        (outer, ends) in curve2_strategy(),
        x in -3.0f32..4.0,
        inner in 0.0f32..1.0,
        blend in prop::sample::select(vec![Interp::Linear, Interp::Smooth, Interp::Step]),
    ) {
        let c = curves(&outer, &ends).with_blend(blend).with_outer_loops(Loop::Repeat, Loop::Repeat);
        let (k0, kl) = (outer[0], outer[outer.len() - 1]);
        let span = kl - k0;
        let x = k0 + x * span;
        prop_assert!(close(c.eval(x + span, inner), c.eval(x, inner), 2e-3), "{x}");
        // After the keys it reads the keys a whole number of spans back.
        let d = (x - k0).rem_euclid(span);
        if x > kl {
            prop_assert!(close(c.eval(x, inner), c.eval(k0 + d, inner), 2e-3), "{x}");
        }
    }

    // spec: SFX-159
    #[test]
    fn ping_pong_mirrors_the_outer_value_about_each_end(
        (outer, ends) in curve2_strategy(),
        d in 0.0f32..1.0,
        k in 0u32..3,
        inner in 0.0f32..1.0,
    ) {
        let c = curves(&outer, &ends).with_outer_loops(Loop::PingPong, Loop::PingPong);
        let (k0, kl) = (outer[0], outer[outer.len() - 1]);
        let span = kl - k0;
        let d = d * span;
        prop_assert!(close(c.eval(kl + d, inner), c.eval(kl - d, inner), 2e-3));
        prop_assert!(close(c.eval(k0 - d, inner), c.eval(k0 + d, inner), 2e-3));
        let x = k0 + d + k as f32 * span;
        prop_assert!(close(c.eval(x + 2.0 * span, inner), c.eval(x, inner), 2e-3));
    }

    // spec: SFX-159
    #[test]
    fn the_outer_mapping_is_a_curves_loop_mapping(
        (outer, _) in curve2_strategy(),
        x in -6.0f32..6.0,
        mode in prop::sample::select(vec![Loop::Repeat, Loop::PingPong]),
    ) {
        // A curve keyed at the outer keys with the identity as values loops its input exactly as
        // the curve of curves maps its outer value.
        let ends: Vec<(f32, f32)> = outer.iter().map(|_| (0.0, 0.0)).collect();
        let c = curves(&outer, &ends).with_outer_loops(mode, mode);
        let id = Curve::from_points(Interp::Linear, &outer.iter().map(|k| (*k, *k)).collect::<Vec<_>>())
            .with_loops(mode, mode);
        prop_assert!(close(c.map_outer(x), id.eval(x), 1e-4), "{x}");
    }
}

// spec: SFX-159
#[test]
fn clamp_reads_the_end_curves_and_is_the_default() {
    let plain = curves(&[0.0, 1.0], &[(1.0, 2.0), (10.0, 20.0)]);
    assert_eq!(plain.outer_loops(), (Loop::Clamp, Loop::Clamp));
    assert_eq!(plain.eval(-5.0, 0.5), 1.5);
    assert_eq!(plain.eval(7.0, 0.5), 15.0);
    // Inside the keys every mode reads the same.
    let rep = plain.clone().with_outer_loops(Loop::PingPong, Loop::Repeat);
    assert_eq!(rep.eval(0.25, 0.5), plain.eval(0.25, 0.5));
    // Hand-computed: repeat after, 1.25 → 0.25: lerp(1.5, 15, 0.25) = 4.875; ping-pong
    // before, -0.25 → 0.25 (mirrored about 0).
    assert!(close(rep.eval(1.25, 0.5), 4.875, 1e-6));
    assert!(close(rep.eval(-0.25, 0.5), 4.875, 1e-6));
    // The modes that have no meaning between curves read the end curve, and a NaN the first.
    let odd = plain
        .clone()
        .with_outer_loops(Loop::RepeatOffset, Loop::Extrapolate);
    assert_eq!(odd.eval(-3.0, 0.5), 1.5);
    assert_eq!(odd.eval(3.0, 0.5), 15.0);
    assert_eq!(rep.eval(f32::NAN, 0.5), 1.5);
    // A single outer key (no span) reads its curve.
    let one = curves(&[2.0], &[(1.0, 3.0)]).with_outer_loops(Loop::Repeat, Loop::Repeat);
    assert_eq!(one.eval(9.0, 0.5), 2.0);
}

// spec: SFX-159
#[test]
fn weights_and_nearest_follow_the_outer_loops() {
    let mut c = curves(&[0.0, 1.0, 2.0], &[(0.0, 0.0), (1.0, 1.0), (2.0, 2.0)]);
    c.set_outer_loop(LoopSide::After, Loop::Repeat);
    // 2.5 maps to 0.5: halfway between the first two curves.
    assert_eq!(c.weights(2.5), vec![0.5, 0.5, 0.0]);
    assert_eq!(c.nearest(2.9), 1);
    c.set_outer_loop(LoopSide::After, Loop::PingPong);
    // 2.5 mirrors to 1.5.
    assert_eq!(c.weights(2.5), vec![0.0, 0.5, 0.5]);
    assert_eq!(c.outer_loops(), (Loop::Clamp, Loop::PingPong));
}

/// An emitter whose size and colour cycle over the effect's time every 2 s (outer `NodeAge`),
/// over each particle's age within a cycle.
fn breathing() -> EffectDef {
    let size = Curve2::new(vec![
        (
            0.0,
            Curve::from_points(Interp::Linear, &[(0.0, 0.1), (1.0, 0.5)]),
        ),
        (
            1.0,
            Curve::from_points(Interp::Linear, &[(0.0, 0.2), (1.0, 0.8)]),
        ),
        (
            2.0,
            Curve::from_points(Interp::Linear, &[(0.0, 0.1), (1.0, 0.5)]),
        ),
    ])
    .with_blend(Interp::Smooth)
    .with_outer_loops(Loop::Clamp, Loop::Repeat);
    let color = Curve2::new(vec![
        (
            0.0,
            Curve::from_points(
                Interp::Linear,
                &[(0.0, Vec4::new(1.0, 1.0, 1.0, 1.0)), (1.0, Vec4::ZERO)],
            ),
        ),
        (
            1.5,
            Curve::from_points(
                Interp::Linear,
                &[(0.0, Vec4::new(0.6, 0.4, 1.0, 1.0)), (1.0, Vec4::ZERO)],
            ),
        ),
    ])
    .with_outer_loops(Loop::PingPong, Loop::PingPong);
    EffectDef::new("breathing").emitter(
        EmitterDef::new("e")
            .rate(Prop::Const(40.0))
            .lifetime(Prop::Const(1.0), 0.0)
            .size(Prop::Curve2 {
                outer: Input::NodeAge,
                inner: Input::ParticleAgeNorm,
                curves: size,
            })
            .color(Prop::Curve2 {
                outer: Input::NodeAge,
                inner: Input::ParticleAgeNorm,
                curves: color,
            }),
    )
}

// spec: SFX-159
#[test]
fn a_property_cycles_over_the_effects_time_on_the_cpu_and_in_the_gpu_tables() {
    let def = breathing();
    param::validate(&def).unwrap();
    let e = &def.emitters[0];
    for t in [0.3f32, 0.9, 1.7] {
        for a in [0.0f32, 0.4, 1.0] {
            let now = e.size.eval(&ctx(t, a));
            let later = e.size.eval(&ctx(t + 2.0, a));
            assert!(close(now, later, 1e-5), "{t} {a}: {now} {later}");
        }
    }
    // The tables the GPU reads are the property at the current outer value, so they repeat too:
    // every 6 s, both the size's 2 s and the colour's ping-pong period of 2 × 1.5 s.
    let same = |a: &[f32], b: &[f32]| {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| close(*x, *y, 1e-5))
    };
    let t0 = gpu::tables(e, &ctx(0.7, 0.0));
    assert!(same(&t0, &gpu::tables(e, &ctx(6.7, 0.0))));
    assert!(!same(&t0, &gpu::tables(e, &ctx(1.2, 0.0))));
}

// spec: SFX-159
#[test]
fn a_looping_curve_of_curves_runs_bit_identically() {
    let run = || {
        let mut fx = EffectInstance::new(Arc::new(breathing()), 7);
        let mut out: Vec<Vec<u32>> = Vec::new();
        for i in 0..300 {
            let at = Affine3A::from_translation(Vec3::new(i as f32 * 0.05, 0.0, 0.0));
            fx.update(1.0 / 60.0, &Inputs::default(), at);
            out.push(fx.batches()[0].data.iter().map(|f| f.to_bits()).collect());
        }
        out
    };
    assert_eq!(run(), run());
}

// spec: SFX-159
#[test]
fn outer_loop_parameters_are_listed_explained_set_and_checked() {
    let mut def = breathing();
    let at = |def: &EffectDef, p: &str| param::params(def).into_iter().find(|q| q.path == p);
    for p in [
        "e.size.outer_before",
        "e.size.outer_after",
        "e.color.outer_after",
    ] {
        let q = at(&def, p).unwrap_or_else(|| panic!("{p}"));
        assert!(!q.title.is_empty() && !q.description.is_empty(), "{p}");
    }
    assert_eq!(param::get(&def, "e.size.outer_after"), Some(1.0));
    assert_eq!(param::get(&def, "e.color.outer_before"), Some(2.0));
    param::set(&mut def, "e.size.outer_after", 2.0).unwrap();
    param::set(&mut def, "e.size.outer_before", 1.0).unwrap();
    let Prop::Curve2 { curves, .. } = &def.emitters[0].size else {
        panic!()
    };
    assert_eq!(curves.outer_loops(), (Loop::Repeat, Loop::PingPong));
    assert_eq!(param::OUTER_LOOPS, &["clamp", "repeat", "ping_pong"]);
    // A mode that has no meaning between curves, written in Rust or a file, is refused by name.
    let mut bad = breathing();
    let Prop::Curve2 { curves, .. } = &mut bad.emitters[0].size else {
        panic!()
    };
    curves.set_outer_loop(LoopSide::Before, Loop::RepeatOffset);
    curves.set_outer_loop(LoopSide::After, Loop::Extrapolate);
    let errors = param::validate(&bad).unwrap_err();
    let paths: Vec<&str> = errors.iter().map(|e| e.path.as_str()).collect();
    assert!(paths.contains(&"e.size.outer_before"), "{paths:?}");
    assert!(paths.contains(&"e.size.outer_after"), "{paths:?}");
}

// spec: SFX-159
#[test]
fn outer_loops_round_trip_through_ron_and_old_forms_stay() {
    let def = breathing();
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("\"outer_after\": Repeat"), "{text}");
    assert!(text.contains("\"outer_before\": PingPong"), "{text}");
    // A `Clamp` side is left out.
    assert!(!text.contains("Clamp"), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    // A linear curve of curves without loops is still its list; one with a blend only is still
    // `{curves, blend}`.
    let mut plain = breathing();
    let Prop::Curve2 { curves, .. } = &mut plain.emitters[0].size else {
        panic!()
    };
    curves.set_blend(Interp::Linear);
    curves.set_outer_loop(LoopSide::After, Loop::Clamp);
    let Prop::Curve2 { curves, .. } = &mut plain.emitters[0].color else {
        panic!()
    };
    *curves = curves
        .clone()
        .with_outer_loops(Loop::Clamp, Loop::Clamp)
        .with_blend(Interp::Smooth);
    let text = io::to_ron(&plain).unwrap();
    assert!(!text.contains("outer_"), "{text}");
    assert_eq!(text.matches("\"blend\"").count(), 1, "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), plain);
}

/// The checked-in snippet of [`breathing`], written by `codegen::to_rust`. Regenerate it with
/// `SIMPLE_EFFECTS_BLESS=1`.
const SNIPPET: &str = include_str!("snippets/curve2_loops.rs.txt");
const SNIPPET_PATH: &str = "tests/it/snippets/curve2_loops.rs.txt";

mod snippet {
    #[allow(unused_imports)]
    use simple_effects::glam::{Vec3, Vec4};
    use simple_effects::*;
    include!("snippets/curve2_loops.rs.txt");
}

// spec: SFX-159
#[test]
fn outer_loops_round_trip_through_the_rust_snippet() {
    let def = breathing();
    let text = codegen::to_rust(&def);
    if std::env::var_os("SIMPLE_EFFECTS_BLESS").is_some() {
        std::fs::write(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(SNIPPET_PATH),
            &text,
        )
        .unwrap();
        return;
    }
    assert!(
        text.contains(".with_outer_loops(Loop::Clamp, Loop::Repeat)"),
        "{text}"
    );
    assert_eq!(
        text, SNIPPET,
        "the snippet is stale: run with SIMPLE_EFFECTS_BLESS=1"
    );
    assert_eq!(snippet::def(), def);
}

// spec: SFX-159
#[test]
fn files_refuse_modes_without_meaning_and_unknown_keys_and_read_old_maps() {
    // `breathing`'s size writes `"blend": Smooth` and `"outer_after": Repeat`; its colour only
    // loops ping-pong. The texts below change only the size's outer-loop entry.
    let text = io::to_ron(&breathing()).unwrap();
    let entry = "\"outer_after\": Repeat";
    assert_eq!(text.matches(entry).count(), 1, "{text}");
    let with = |e: &str| text.replace(entry, e);
    // A mode with no meaning between curves, read from a file: refused at its path.
    let err = io::from_ron(&with("\"outer_after\": RepeatOffset"))
        .unwrap_err()
        .to_string();
    assert!(err.contains("e.size.outer_after"), "{err}");
    // A misspelled key: refused, naming the keys that exist.
    let err = io::from_ron(&with("\"outer_afte\": Repeat"))
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("outer_afte") && err.contains("outer_after"),
        "{err}"
    );
    // A map as written before SE2r (`{curves, blend}`) reads with both outer loops `Clamp` and
    // writes back without them.
    let old_text: String = text
        .lines()
        .filter(|l| !l.contains(entry))
        .map(|l| format!("{l}\n"))
        .collect();
    let old = io::from_ron(&old_text).unwrap_or_else(|e| panic!("{e}\n{old_text}"));
    let Prop::Curve2 { curves, .. } = &old.emitters[0].size else {
        panic!()
    };
    assert_eq!(curves.outer_loops(), (Loop::Clamp, Loop::Clamp));
    assert_eq!(curves.blend(), Interp::Smooth);
    let back = io::to_ron(&old).unwrap();
    assert_eq!(
        back.matches("outer_").count(),
        2,
        "only the colour's loops: {back}"
    );
    assert!(!back.contains(entry), "{back}");
}

// spec: SFX-159
#[test]
fn nan_and_equal_outer_keys_read_without_looping() {
    let c = curves(&[0.0, 1.0], &[(1.0, 1.0), (5.0, 5.0)])
        .with_outer_loops(Loop::Repeat, Loop::PingPong);
    // A NaN reads the first curve in every reader.
    assert_eq!(c.eval(f32::NAN, 0.5), 1.0);
    assert_eq!(c.weights(f32::NAN), vec![1.0, 0.0]);
    assert_eq!(c.nearest(f32::NAN), 0);
    // An infinite outer value with a repeating mode maps to NaN: the first curve (SFX-052's
    // remainder).
    assert_eq!(c.eval(f32::INFINITY, 0.5), 1.0);
    // Equal outer keys have no span to repeat: outside them the end curves, as with `Clamp`.
    let flat =
        curves(&[2.0, 2.0], &[(1.0, 1.0), (5.0, 5.0)]).with_outer_loops(Loop::Repeat, Loop::Repeat);
    assert_eq!(flat.map_outer(7.5), 7.5);
    assert_eq!(flat.eval(7.5, 0.5), 5.0);
    assert_eq!(flat.eval(-3.0, 0.5), 1.0);
    assert_eq!(flat.weights(7.5), vec![0.0, 1.0]);
}

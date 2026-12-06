//! Per-instance variance (spec docs/spec.md SFX-273..SFX-275): a control's spread as data, the
//! variant an instance rolls from its seed and the values it runs, and the instance against the
//! definition that holds those values, bit for bit.

use proptest::prelude::*;
use simple_effects::glam::{Affine3A, Quat, Vec3, Vec4};
use simple_effects::quick::{self, bounds, part};
use simple_effects::rng::hash_u32;
use simple_effects::{
    BakeCache, Burst, Control, ControlKind, ControlTarget, ControlValue, ControlValues, Curve,
    DEFAULT_VARIANTS, EffectDef, EffectInstance, EmitterDef, Field, Input, Inputs, LightDef,
    LightSpread, MAX_VARIANTS, Prop, Shape, Simulation, Turn, Vary, codegen, io, param,
};
use std::collections::BTreeSet;
use std::sync::Arc;

const STEP: f32 = 1.0 / 60.0;

fn place(k: u32) -> Affine3A {
    Affine3A::from_scale_rotation_translation(
        Vec3::splat(1.2),
        Quat::from_rotation_y(0.4 + 0.01 * k as f32),
        Vec3::new(1.0 + 0.02 * k as f32, 0.5, -2.0),
    )
}

fn inputs() -> Inputs {
    Inputs {
        intensity: 0.8,
        ..Inputs::default()
    }
}

/// A hit with sparks and a light: `amount` (density, a spread of 0.4), `size` (no spread),
/// `count` (a whole slider on a burst's count, a spread of 3), `color` (a colour with a hue and
/// saturation spread).
fn hit() -> EffectDef {
    EffectDef::new("hit")
        .emitter(
            EmitterDef::new("sparks")
                .shape(Shape::cone(0.5, 0.1))
                .rate(40.0)
                .capacity(400)
                .lifetime(0.8, 0.3)
                .speed(3.0, 0.4)
                .size(Prop::curve(
                    Input::ParticleAgeNorm,
                    Curve::linear(&[(0.0, 0.2), (1.0, 0.05)]),
                ))
                .color(Vec4::new(2.0, 1.0, 0.3, 1.0))
                .field(Field::Gravity(Vec3::new(0.0, -4.0, 0.0)))
                .burst(Burst {
                    time: 0.0,
                    count: 12,
                    ..Burst::default()
                }),
        )
        .light(LightDef {
            spread: LightSpread::Particles { emitter: 0 },
            ..LightDef::default()
        })
        .control(
            Control::slider("amount", "Amount", (0.0, 3.0), 1.0)
                .target(ControlTarget::multiply("sparks.quick.density"))
                .vary(Vary::amount(0.4)),
        )
        .control(
            Control::slider("size", "Size", (0.25, 4.0), 1.0)
                .target(ControlTarget::multiply("effect.quick.size")),
        )
        .control(
            Control::slider("count", "Count", (0.0, 32.0), 12.0)
                .whole()
                .target(ControlTarget::set("sparks.bursts[0].count"))
                .vary(Vary::amount(3.0)),
        )
        .control(
            Control::color("color", "Colour", Vec3::new(1.0, 0.5, 0.1))
                .target(ControlTarget::set("sparks.quick.color"))
                .vary(Vary::color(20.0, 0.3)),
        )
}

/// `def` without spreads, each control holding the value `values` gives it and each colour
/// control's targeted modifiers turned by its turn (as edits of the definition set them).
fn holding(def: &EffectDef, values: &ControlValues) -> EffectDef {
    let mut out = def.clone();
    for c in &mut out.controls {
        c.vary = Vary::NONE;
    }
    for (name, turn) in values.turns() {
        let c = def.controls.iter().find(|c| c.name == name).unwrap();
        for t in &c.targets {
            let at = t.path.strip_suffix(".color").unwrap();
            let h = param::get(&out, &format!("{at}.hue")).unwrap();
            let s = param::get(&out, &format!("{at}.saturation")).unwrap();
            param::set(&mut out, &format!("{at}.hue"), h + turn.hue).unwrap();
            param::set(&mut out, &format!("{at}.saturation"), s * turn.saturation).unwrap();
        }
    }
    for (name, v) in values.iter() {
        match v {
            ControlValue::Slider(x) => {
                param::set(&mut out, &format!("control.{name}"), x).unwrap();
            }
            ControlValue::Color(rgb) => {
                for (k, x) in ["r", "g", "b"].iter().zip(rgb.to_array()) {
                    param::set(&mut out, &format!("control.{name}.{k}"), x).unwrap();
                }
            }
        }
    }
    out
}

/// What a test can read of an instance, as bits.
fn bits(fx: &EffectInstance) -> Vec<Vec<u32>> {
    let mut out: Vec<Vec<u32>> = fx
        .batches()
        .iter()
        .map(|b| {
            let mut row = vec![b.count];
            row.extend(b.data.iter().map(|x| x.to_bits()));
            row
        })
        .collect();
    for e in 0..fx.batches().len() {
        let pool = fx.pool(e);
        out.push(
            (0..pool.len())
                .flat_map(|i| {
                    [
                        pool.seed[i],
                        pool.age[i].to_bits(),
                        pool.position[i].x.to_bits(),
                        pool.position[i].y.to_bits(),
                        pool.velocity[i].z.to_bits(),
                    ]
                })
                .collect(),
        );
    }
    out.push(
        fx.lights()
            .iter()
            .flat_map(|l| {
                [
                    l.intensity.to_bits(),
                    l.color.x.to_bits(),
                    l.color.y.to_bits(),
                ]
            })
            .collect(),
    );
    out.push(
        fx.events()
            .iter()
            .flat_map(|ev| [ev.emitter as u32, ev.seed])
            .collect(),
    );
    out
}

fn play(fx: &mut EffectInstance, from: u32, steps: u32) {
    for k in from..from + steps {
        fx.update(STEP, &inputs(), place(k));
    }
}

fn slider(v: Option<ControlValue>) -> f32 {
    match v {
        Some(ControlValue::Slider(x)) => x,
        other => panic!("not a slider value: {other:?}"),
    }
}

fn color(v: Option<ControlValue>) -> Vec3 {
    match v {
        Some(ControlValue::Color(c)) => c,
        other => panic!("not a colour value: {other:?}"),
    }
}

// spec: SFX-273
#[test]
fn a_spread_is_data_left_out_of_files_without_one() {
    assert!(Vary::NONE.is_none());
    assert!(Vary::default().is_none());
    assert_eq!(Vary::amount(0.5).amount, 0.5);
    assert_eq!(
        (Vary::color(8.0, 0.2).hue, Vary::color(8.0, 0.2).saturation),
        (8.0, 0.2)
    );
    let def = hit();
    assert_eq!(def.variants, DEFAULT_VARIANTS);
    assert_eq!(DEFAULT_VARIANTS, 4);
    let ron = io::to_ron(&def).unwrap();
    assert!(ron.contains("vary: Vary("), "{ron}");
    assert!(ron.contains("amount: 0.4,"), "{ron}");
    assert!(ron.contains("hue: 20.0,"), "{ron}");
    assert!(ron.contains("saturation: 0.3,"), "{ron}");
    // Only the controls with a spread, only the fields that are not zero, no `variants` at 4.
    assert_eq!(ron.matches("vary:").count(), 3, "{ron}");
    assert!(!ron.contains("amount: 0.0"), "{ron}");
    assert!(!ron.contains("variants"), "{ron}");
    assert_eq!(io::from_ron(&ron).unwrap(), def);
    // Other variants are written.
    let twelve = hit().variants(12);
    let ron12 = io::to_ron(&twelve).unwrap();
    assert!(ron12.contains("variants: 12,"), "{ron12}");
    assert_eq!(io::from_ron(&ron12).unwrap(), twelve);
    // A file without them reads no spread and 4 variants, and writes back the same.
    let mut plain = hit();
    for c in &mut plain.controls {
        c.vary = Vary::NONE;
    }
    let text = io::to_ron(&plain).unwrap();
    assert!(
        !text.contains("vary") && !text.contains("variants"),
        "{text}"
    );
    let back = io::from_ron(&text).unwrap();
    assert_eq!(back, plain);
    assert_eq!(io::to_ron(&back).unwrap(), text);
    assert!(!quick::varies(&plain));
    assert!(quick::varies(&def));
}

// spec: SFX-273
#[test]
fn the_rust_snippet_writes_the_spreads_and_variants() {
    let plain = EffectDef::new("x").control(
        Control::slider("a", "A", (0.0, 1.0), 0.5)
            .target(ControlTarget::multiply("effect.quick.size")),
    );
    let text = codegen::to_rust(&plain);
    assert!(text.contains("vary: Vary::NONE,"), "{text}");
    assert!(!text.contains("variants"), "{text}");
    let text = codegen::to_rust(&hit().variants(5));
    assert!(
        text.contains("vary: Vary { amount: 0.4, hue: 0.0, saturation: 0.0 },"),
        "{text}"
    );
    assert!(
        text.contains("vary: Vary { amount: 0.0, hue: 20.0, saturation: 0.3 },"),
        "{text}"
    );
    assert!(text.contains("variants: 5,"), "{text}");
}

/// The checked-in snippet of [`snippet_def`]. Regenerate with `SIMPLE_EFFECTS_BLESS=1`.
const SNIPPET: &str = include_str!("snippets/variance.rs.txt");
const SNIPPET_PATH: &str = "tests/it/snippets/variance.rs.txt";

mod snippet {
    #[allow(unused_imports)]
    use simple_effects::glam::{Vec3, Vec4};
    use simple_effects::*;
    include!("snippets/variance.rs.txt");
}

fn snippet_def() -> EffectDef {
    hit().variants(5)
}

// spec: SFX-273
#[test]
fn spreads_and_variants_round_trip_through_the_rust_snippet() {
    let def = snippet_def();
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

fn refusal(def: &EffectDef) -> Vec<String> {
    match param::validate(def) {
        Ok(()) => Vec::new(),
        Err(errors) => errors.iter().map(|e| format!("{e}")).collect(),
    }
}

// spec: SFX-273
#[test]
fn a_spread_of_the_other_kind_or_out_of_bounds_is_refused() {
    assert!(refusal(&hit()).is_empty(), "{:?}", refusal(&hit()));
    let with = |i: usize, vary: Vary| {
        let mut d = hit();
        d.controls[i].vary = vary;
        d
    };
    let cases = [
        (0, Vary::amount(-0.1), "not negative"),
        (0, Vary::amount(f32::NAN), "not negative"),
        (0, Vary::amount(3.5), "wider than the range"),
        (0, Vary::color(5.0, 0.0), "not by `hue`"),
        (0, Vary::color(0.0, 0.1), "not by `hue`"),
        (3, Vary::amount(0.2), "not by `amount`"),
        (3, Vary::color(181.0, 0.0), "above 180"),
        (3, Vary::color(10.0, 1.5), "above 1"),
        (3, Vary::color(f32::INFINITY, 0.0), "not negative"),
    ];
    for (i, vary, why) in cases {
        let errors = refusal(&with(i, vary));
        assert!(
            errors
                .iter()
                .any(|e| e.contains(&format!("controls[{i}].vary")) && e.contains(why)),
            "{vary:?}: {errors:?}"
        );
    }
    // At the bounds: allowed.
    assert!(refusal(&with(0, Vary::amount(3.0))).is_empty());
    assert!(refusal(&with(3, Vary::color(180.0, 1.0))).is_empty());
    // The variants.
    for n in [0, MAX_VARIANTS + 1] {
        let errors = refusal(&hit().variants(n));
        assert!(
            errors.iter().any(|e| e.contains("effect.variants")),
            "{n}: {errors:?}"
        );
    }
    for n in [1, MAX_VARIANTS] {
        assert!(refusal(&hit().variants(n)).is_empty(), "{n}");
    }
}

// spec: SFX-273
#[test]
fn the_spreads_and_variants_are_parameters() {
    let def = hit();
    let list = param::params(&def);
    let find = |path: &str| {
        list.iter()
            .find(|p| p.path == path)
            .unwrap_or_else(|| panic!("no {path}"))
    };
    let amount = find("control.amount.vary");
    assert_eq!(amount.value, 0.4);
    assert_eq!(amount.group, "controls");
    assert_eq!(amount.kind, param::ParamKind::Float { min: 0.0, max: 1.5 });
    assert!(!amount.structural);
    assert!(amount.title.contains("Amount") && amount.title.contains("vary"));
    assert!(!amount.description.is_empty());
    assert_eq!(find("control.size.vary").value, 0.0);
    let hue = find("control.color.vary.hue");
    assert_eq!(hue.value, 20.0);
    assert_eq!(hue.unit, "degrees");
    assert_eq!(find("control.color.vary.saturation").value, 0.3);
    // Right after the control's value.
    let pos = |path: &str| list.iter().position(|p| p.path == path).unwrap();
    assert_eq!(pos("control.amount.vary"), pos("control.amount") + 1);
    assert_eq!(pos("control.color.vary.hue"), pos("control.color.b") + 1);
    let variants = find("effect.variants");
    assert_eq!(variants.value, 4.0);
    assert_eq!(
        variants.kind,
        param::ParamKind::Int {
            min: 1,
            max: MAX_VARIANTS,
            hard: true
        }
    );
    assert_eq!(pos("effect.variants"), pos("effect.light_budget") + 1);
    assert_eq!(variants.title, "Variants");
    // The explanations read as prose: no run of spaces where a line was continued.
    for p in list
        .iter()
        .filter(|p| p.path.contains(".vary") || p.path == "effect.variants")
    {
        assert!(!p.description.is_empty(), "{}", p.path);
        assert!(
            !p.description.contains("  "),
            "{}: {}",
            p.path,
            p.description
        );
    }
    // Set as any parameter; refused outside the hard bounds.
    let mut d = def.clone();
    param::set(&mut d, "control.size.vary", 0.5).unwrap();
    param::set(&mut d, "control.color.vary.hue", 45.0).unwrap();
    param::set(&mut d, "control.color.vary.saturation", 1.0).unwrap();
    param::set(&mut d, "effect.variants", 12.0).unwrap();
    assert_eq!(d.controls[1].vary, Vary::amount(0.5));
    assert_eq!(d.controls[3].vary, Vary::color(45.0, 1.0));
    assert_eq!(d.variants, 12);
    assert!(param::set(&mut d, "control.size.vary", 3.8).is_err());
    assert!(param::set(&mut d, "control.size.vary", -0.1).is_err());
    assert!(param::set(&mut d, "control.color.vary.hue", 200.0).is_err());
    assert!(param::set(&mut d, "control.color.vary.saturation", 1.1).is_err());
    assert_eq!(d.controls[1].vary, Vary::amount(0.5));
    // No control's target.
    let mut t = hit();
    t.controls[1]
        .targets
        .push(ControlTarget::multiply("control.amount.vary"));
    assert!(
        refusal(&t)
            .iter()
            .any(|e| e.contains("control.amount.vary")),
        "{:?}",
        refusal(&t)
    );
    let mut t = hit();
    t.controls[1]
        .targets
        .push(ControlTarget::set("effect.variants"));
    assert!(!refusal(&t).is_empty());
}

// spec: SFX-273, SFX-067
#[test]
fn the_bake_of_a_definition_is_its_centre() {
    let def = hit();
    let mut plain = def.clone();
    for c in &mut plain.controls {
        c.vary = Vary::NONE;
    }
    assert_eq!(quick::bake(&def), quick::bake(&plain));
    assert!(quick::is_plain(&def));
    // With a control off its default too.
    let mut moved = def.clone();
    param::set(&mut moved, "control.amount", 2.0).unwrap();
    let mut moved_plain = plain.clone();
    param::set(&mut moved_plain, "control.amount", 2.0).unwrap();
    assert_eq!(quick::bake(&moved), quick::bake(&moved_plain));
}

/// SFX-274's variant, written out.
fn variant_by_hand(seed: u64, n: u32) -> u32 {
    let (lo, hi) = (seed as u32, (seed >> 32) as u32);
    hash_u32(hash_u32(lo ^ 0x7661_7279) ^ hi) % n
}

/// SFX-274's level, written out: FNV-1a of the name, a Fisher–Yates shuffle.
fn level_by_hand(name: &str, part: u32, v: u32, n: u32) -> f32 {
    if n <= 1 {
        return 0.0;
    }
    let mut h: u32 = 0x811c_9dc5;
    for b in name.bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    let key = h ^ hash_u32(part);
    let mut p: Vec<u32> = (0..n).collect();
    for i in (1..n).rev() {
        let j = hash_u32(key ^ hash_u32(i)) % (i + 1);
        p.swap(i as usize, j as usize);
    }
    -1.0 + 2.0 * p[v as usize] as f32 / (n - 1) as f32
}

// spec: SFX-274
#[test]
fn the_variant_is_a_hash_of_the_seed_and_none_when_exact_or_nothing_varies() {
    let def = hit();
    let none = ControlValues::new();
    for seed in [0u64, 1, 2, 7, 1 << 40, u64::MAX, 0x1234_5678_9abc_def0] {
        assert_eq!(
            quick::variant(&def, seed, &none),
            Some(variant_by_hand(seed, 4)),
            "{seed}"
        );
        assert_eq!(quick::variant(&def, seed, &none.clone().exact()), None);
        assert_eq!(
            quick::variant(&def.clone().variants(5), seed, &none),
            Some(variant_by_hand(seed, 5))
        );
        assert_eq!(
            quick::variant(&def.clone().variants(1), seed, &none),
            Some(0)
        );
    }
    // Nothing varies: no variant.
    let mut plain = def.clone();
    for c in &mut plain.controls {
        c.vary = Vary::NONE;
    }
    assert_eq!(quick::variant(&plain, 3, &none), None);
    // A slider with only a colour's fields, a colour with only an amount: nothing of its kind.
    let mut odd = plain.clone();
    odd.controls[0].vary = Vary::color(10.0, 0.0);
    odd.controls[3].vary = Vary::amount(0.5);
    assert!(!quick::varies(&odd));
    assert_eq!(quick::variant(&odd, 3, &none), None);
    // Every variant is reached by some seed.
    let seen: BTreeSet<u32> = (0..256u64)
        .filter_map(|s| quick::variant(&def, s, &none))
        .collect();
    assert_eq!(seen, (0..4).collect());
}

// spec: SFX-274
#[test]
fn levels_are_the_written_out_shuffle() {
    for name in ["amount", "color", "count", "a", ""] {
        for part in [part::AMOUNT, part::HUE, part::SATURATION] {
            for n in [1, 2, 3, 8, 13, 64] {
                for v in 0..n {
                    assert_eq!(
                        quick::level(name, part, v, n).to_bits(),
                        level_by_hand(name, part, v, n).to_bits(),
                        "{name} {part} {v}/{n}"
                    );
                }
            }
        }
    }
    // Two controls' orders differ; a control's parts differ.
    let order = |name: &str, part: u32| -> Vec<u32> {
        (0..8)
            .map(|v| quick::level(name, part, v, 8).to_bits())
            .collect()
    };
    assert_ne!(order("amount", 0), order("count", 0));
    assert_ne!(order("color", 1), order("color", 2));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    // spec: SFX-274
    #[test]
    fn each_share_is_taken_by_exactly_one_variant(
        name in "[a-z_]{0,12}",
        part in 0u32..3,
        n in 1u32..=64,
    ) {
        let mut got: Vec<f32> = (0..n).map(|v| quick::level(&name, part, v, n)).collect();
        got.sort_by(f32::total_cmp);
        let want: Vec<f32> = if n == 1 {
            vec![0.0]
        } else {
            (0..n).map(|k| -1.0 + 2.0 * k as f32 / (n - 1) as f32).collect()
        };
        prop_assert_eq!(got, want);
    }

    // spec: SFX-274
    #[test]
    fn a_slider_rolls_within_its_range_around_its_centre(seed in any::<u64>(), centre in -1.0f32..5.0) {
        let def = hit();
        let values = ControlValues::new().slider("amount", centre);
        let v = quick::variant(&def, seed, &values).unwrap();
        let out = quick::varied(&def, seed, &values);
        let x = slider(out.get("amount"));
        let held = centre.clamp(0.0, 3.0);
        let want = (held + 0.4 * quick::level("amount", part::AMOUNT, v, 4)).clamp(0.0, 3.0);
        prop_assert_eq!(x.to_bits(), want.to_bits());
        prop_assert!((0.0..=3.0).contains(&x));
        prop_assert!((x - held).abs() <= 0.4 + 1e-6);
        // The whole slider stays whole and in its range.
        let count = slider(out.get("count"));
        prop_assert_eq!(count, count.round());
        prop_assert!((9.0..=15.0).contains(&count), "{}", count);
        // The same seed and values: the same roll.
        prop_assert_eq!(quick::varied(&def, seed, &values), out);
    }
}

// spec: SFX-274
#[test]
fn varied_values_roll_each_varied_control_and_keep_the_rest() {
    let def = hit();
    let seed = 11;
    let v = quick::variant(&def, seed, &ControlValues::new()).unwrap();
    let share = |name: &str, p: u32| quick::level(name, p, v, 4);
    // Without given values: around the definition's.
    let out = quick::varied(&def, seed, &ControlValues::new());
    assert!(!out.is_exact());
    assert_eq!(
        slider(out.get("amount")).to_bits(),
        (1.0 + 0.4 * share("amount", part::AMOUNT)).to_bits()
    );
    assert_eq!(
        slider(out.get("count")),
        (12.0 + 3.0 * share("count", part::AMOUNT)).round()
    );
    // The colour: a turn of its hue and saturation, its value as it is.
    let turn = Turn {
        hue: 20.0 * share("color", part::HUE),
        saturation: 1.0 + 0.3 * share("color", part::SATURATION),
    };
    assert_eq!(out.turn("color"), Some(turn));
    assert!(!turn.is_none());
    assert_eq!(out.get("color"), None);
    // No spread: no value.
    assert_eq!(out.get("size"), None);
    assert_eq!(out.len(), 2);
    // Given values are the centres; a value without a spread stays as given.
    let given = ControlValues::new()
        .slider("amount", 2.0)
        .slider("size", 3.0)
        .color("color", Vec3::new(0.2, 0.4, 1.0));
    let out = quick::varied(&def, seed, &given);
    assert_eq!(
        slider(out.get("amount")).to_bits(),
        (2.0 + 0.4 * share("amount", part::AMOUNT)).to_bits()
    );
    assert_eq!(slider(out.get("size")), 3.0);
    assert_eq!(color(out.get("color")), Vec3::new(0.2, 0.4, 1.0));
    assert_eq!(
        out.turn("color"),
        Some(turn),
        "the same turn whatever the colour"
    );
    // A centre out of range is clamped first; at an end the roll stays in the range.
    let out = quick::varied(&def, seed, &ControlValues::new().slider("amount", 99.0));
    let x = slider(out.get("amount"));
    assert!((2.6..=3.0).contains(&x), "{x}");
    // A value that does nothing (the other kind, not finite, unknown): around the definition's.
    let plain = quick::varied(&def, seed, &ControlValues::new());
    for bad in [
        ControlValues::new().color("amount", Vec3::ONE),
        ControlValues::new().slider("amount", f32::NAN),
    ] {
        let out = quick::varied(&def, seed, &bad);
        assert_eq!(out.get("amount"), plain.get("amount"), "{bad:?}");
    }
    let unknown = ControlValues::new().slider("nope", 1.0);
    let out = quick::varied(&def, seed, &unknown);
    assert_eq!(out.get("nope"), Some(ControlValue::Slider(1.0)));
    assert_eq!(quick::value_issues(&def, &unknown).len(), 1);
    // Exact: the values as given, the flag cleared.
    let exact = given.clone().exact();
    assert!(exact.is_exact());
    let out = quick::varied(&def, seed, &exact);
    assert_eq!(out, given);
    assert!(!out.is_exact());
    // One variant: the centre itself.
    let one = def.clone().variants(1);
    let out = quick::varied(&one, seed, &ControlValues::new());
    assert_eq!(slider(out.get("amount")), 1.0);
    assert_eq!(slider(out.get("count")), 12.0);
    assert_eq!(out.turn("color"), Some(Turn::NONE));
}

// spec: SFX-274
#[test]
fn a_turn_turns_the_modifiers_a_colour_control_targets() {
    // Two targets; the effect's hue already turned a little, an emitter's saturation set.
    let mut def = hit();
    def.controls[3]
        .targets
        .push(ControlTarget::set("effect.quick.color"));
    def.quick.hue = 5.0;
    def.emitters[0].quick.saturation = 0.5;
    let turn = Turn {
        hue: -12.0,
        saturation: 1.2,
    };
    let mut values = ControlValues::new();
    values.set_turn("color", turn);
    let d = quick::with_values(&def, &values).unwrap();
    assert_eq!(d.quick.hue, 5.0 - 12.0);
    assert_eq!(d.quick.saturation, 1.2);
    assert_eq!(d.emitters[0].quick.hue, -12.0);
    assert_eq!(d.emitters[0].quick.saturation, 0.5 * 1.2);
    // The control itself stays at its default: at the default the turn turns the authored
    // colours, off it the picked colour.
    assert!(d.controls[3].at_default());
    // Kept within the modifiers' bounds.
    let mut big = ControlValues::new();
    big.set_turn(
        "color",
        Turn {
            hue: 400.0,
            saturation: 50.0,
        },
    );
    let d = quick::with_values(&def, &big).unwrap();
    assert_eq!(d.quick.hue, bounds::HUE.1);
    assert_eq!(d.emitters[0].quick.saturation, bounds::SATURATION.1);
    // No turn, a slider's name, an unknown name: nothing.
    for (name, t) in [("color", Turn::NONE), ("amount", turn), ("nope", turn)] {
        let mut v = ControlValues::new();
        v.set_turn(name, t);
        assert_eq!(quick::with_values(&def, &v), None, "{name}");
    }
    // A white key stays white under a turn (a hue turn keeps grey grey), unlike a recolour.
    let q = simple_effects::Quick {
        hue: turn.hue,
        saturation: turn.saturation,
        ..simple_effects::Quick::NEUTRAL
    };
    let white = Vec3::splat(2.0);
    assert!((q.apply_rgb(white, true) - white).abs().max_element() < 1e-5);
}

// spec: SFX-274
#[test]
fn values_compare_with_their_exact_flag() {
    let a = ControlValues::new().slider("x", 1.0);
    let mut b = a.clone();
    assert_eq!(a, b);
    b.set_exact(true);
    assert_ne!(a, b);
    assert_eq!(b, a.clone().exact());
    b.set_exact(false);
    assert_eq!(a, b);
    assert!(ControlValues::new().exact().is_empty());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]

    // spec: SFX-275, SFX-012
    #[test]
    fn an_instance_runs_the_definition_holding_its_rolled_values(
        seed in any::<u64>(),
        amount in prop::option::of(0.0f32..3.0),
    ) {
        let def = Arc::new(hit());
        let mut given = ControlValues::new();
        if let Some(a) = amount {
            given = given.slider("amount", a);
        }
        let rolled = quick::varied(&def, seed, &given);
        let twin = Arc::new(holding(&def, &rolled));
        let mut fx = EffectInstance::with_controls(def.clone(), seed, given.clone());
        let mut tw = EffectInstance::new(twin, seed);
        prop_assert_eq!(fx.variant(), quick::variant(&def, seed, &given));
        prop_assert_eq!(tw.variant(), None);
        prop_assert_eq!(fx.controls(), &given);
        play(&mut fx, 0, 40);
        play(&mut tw, 0, 40);
        prop_assert_eq!(bits(&fx), bits(&tw));
        prop_assert_eq!(fx.running().emitters.clone(), tw.running().emitters.clone());
        prop_assert_eq!(fx.running().lights.clone(), tw.running().lights.clone());
        // The same with the rolled values given exactly.
        let mut ex = EffectInstance::with_controls(def.clone(), seed, rolled.exact());
        play(&mut ex, 0, 40);
        prop_assert_eq!(bits(&fx), bits(&ex));
    }
}

// spec: SFX-275
#[test]
fn without_a_spread_or_exact_it_runs_as_before() {
    let def = Arc::new(hit());
    let mut plain = (*def).clone();
    for c in &mut plain.controls {
        c.vary = Vary::NONE;
    }
    let plain = Arc::new(plain);
    for seed in [0u64, 5, 99] {
        let given = ControlValues::new().slider("amount", 2.0);
        let mut a = EffectInstance::with_controls(def.clone(), seed, given.clone().exact());
        let mut b = EffectInstance::with_controls(plain.clone(), seed, given.clone());
        assert_eq!(a.variant(), None);
        play(&mut a, 0, 30);
        play(&mut b, 0, 30);
        assert_eq!(bits(&a), bits(&b));
        assert_eq!(a.running(), b.running());
        // No values and exact: the definition itself, not a bake.
        let c = EffectInstance::with_controls(def.clone(), seed, ControlValues::new().exact());
        assert!(Arc::ptr_eq(c.running(), &def));
    }
}

// spec: SFX-274, SFX-275
#[test]
fn a_varied_colour_leaves_the_particles_draws_as_they_were() {
    // Only the colour varies: positions, ages and seeds are those of the exact instance.
    let mut def = hit();
    def.controls[0].vary = Vary::NONE;
    def.controls[2].vary = Vary::NONE;
    let def = Arc::new(def);
    let mut varied = EffectInstance::new(def.clone(), 21);
    let mut exact = EffectInstance::with_controls(def, 21, ControlValues::new().exact());
    assert!(varied.variant().is_some());
    play(&mut varied, 0, 30);
    play(&mut exact, 0, 30);
    let pool = |fx: &EffectInstance| {
        let p = fx.pool(0);
        (0..p.len())
            .map(|i| (p.seed[i], p.position[i].to_array().map(f32::to_bits)))
            .collect::<Vec<_>>()
    };
    assert_eq!(pool(&varied), pool(&exact));
    assert_ne!(
        varied.running().emitters[0].color,
        exact.running().emitters[0].color
    );
}

// spec: SFX-275
#[test]
fn seeds_run_their_own_variants() {
    let def = Arc::new(hit());
    let mut runs: Vec<Arc<EffectDef>> = Vec::new();
    let mut variants = BTreeSet::new();
    for seed in 0..64u64 {
        let fx = EffectInstance::new(def.clone(), seed);
        let v = fx.variant().unwrap();
        variants.insert(v);
        // The same seed: the same variant and definition.
        let again = EffectInstance::new(def.clone(), seed);
        assert_eq!(again.variant(), Some(v));
        assert_eq!(again.running(), fx.running());
        if !runs.iter().any(|r| r == fx.running()) {
            runs.push(fx.running().clone());
        }
    }
    assert_eq!(variants.len(), 4);
    assert_eq!(runs.len(), 4, "four variants, four definitions");
}

// spec: SFX-275
#[test]
fn restart_and_new_definitions_keep_the_seed_and_roll_with_the_definition() {
    let def = Arc::new(hit());
    let mut fx = EffectInstance::new(def.clone(), 4);
    let (v, run) = (fx.variant(), fx.running().clone());
    play(&mut fx, 0, 20);
    fx.restart();
    assert_eq!(fx.variant(), v);
    assert_eq!(fx.running(), &run);
    // A definition without spreads: the centre.
    let mut plain = (*def).clone();
    for c in &mut plain.controls {
        c.vary = Vary::NONE;
    }
    assert!(fx.set_def(Arc::new(plain.clone())));
    assert_eq!(fx.variant(), None);
    // Its controls at their defaults: the definition itself runs.
    assert_eq!(**fx.running(), plain);
    // Back to the spreads: the same variant as before.
    assert!(fx.set_def(def.clone()));
    assert_eq!(fx.variant(), v);
    assert_eq!(fx.running(), &run);
    // Other variants: rolled anew.
    let mut cache = BakeCache::new();
    assert!(fx.set_def_in(Arc::new(hit().variants(3)), &mut cache));
    assert_eq!(fx.variant(), Some(variant_by_hand(4, 3)));
}

// spec: SFX-275
#[test]
fn set_controls_takes_exact_and_new_centres() {
    let def = Arc::new(hit());
    let mut fx = EffectInstance::new(def.clone(), 9);
    play(&mut fx, 0, 10);
    let rolled = fx.running().clone();
    // The values it has: nothing.
    assert!(fx.set_controls(ControlValues::new()));
    fx.update(STEP, &inputs(), place(10));
    assert!(!fx.flashed());
    // Exact: the centre, keeping the particles, flashing once.
    let live = fx.live();
    assert!(fx.set_controls(ControlValues::new().exact()));
    assert_eq!(fx.variant(), None);
    assert!(Arc::ptr_eq(fx.running(), &def));
    fx.update(STEP, &inputs(), place(11));
    assert!(fx.flashed());
    assert!(fx.live() + 3 >= live);
    // Back: the same variant again.
    assert!(fx.set_controls(ControlValues::new()));
    assert_eq!(fx.running(), &rolled);
    // A new centre, rolled.
    let given = ControlValues::new().slider("amount", 2.0);
    assert!(fx.set_controls(given.clone()));
    assert_eq!(
        **fx.running(),
        quick::bake(&holding(&def, &quick::varied(&def, 9, &given))).def
    );
    // Where nothing varies, exact on or off changes what it runs not at all: no bake, no flash.
    let mut plain = (*def).clone();
    for c in &mut plain.controls {
        c.vary = Vary::NONE;
    }
    let mut fx = EffectInstance::new(Arc::new(plain), 9);
    play(&mut fx, 0, 5);
    let run = fx.running().clone();
    assert!(fx.set_controls(ControlValues::new().exact()));
    assert_eq!(fx.controls(), &ControlValues::new().exact());
    assert!(Arc::ptr_eq(fx.running(), &run));
    fx.update(STEP, &inputs(), place(5));
    assert!(!fx.flashed());
}

// spec: SFX-275, SFX-234
#[test]
fn instances_share_one_bake_per_variant() {
    let def = Arc::new(hit());
    let mut cache = BakeCache::new();
    let mut fxs = Vec::new();
    for seed in 0..64u64 {
        let fx =
            EffectInstance::with_controls_in(def.clone(), seed, ControlValues::new(), &mut cache);
        let alone = EffectInstance::new(def.clone(), seed);
        assert_eq!(fx.running(), alone.running(), "{seed}");
        fxs.push(fx);
    }
    assert_eq!(cache.bakes(), 4);
    assert_eq!(cache.len(), 4);
    // Same variant: the same `Arc`.
    for a in &fxs {
        for b in &fxs {
            if a.variant() == b.variant() {
                assert!(Arc::ptr_eq(a.running(), b.running()));
            }
        }
    }
    // Exact instances share the definition itself.
    let exact =
        EffectInstance::with_controls_in(def.clone(), 3, ControlValues::new().exact(), &mut cache);
    assert!(Arc::ptr_eq(exact.running(), &def));
    assert_eq!(cache.bakes(), 4);
    // Changing values through the cache: the bake of the variant again.
    let mut fx =
        EffectInstance::with_controls_in(def.clone(), 5, ControlValues::new().exact(), &mut cache);
    assert!(fx.set_controls_in(ControlValues::new(), &mut cache));
    assert!(Arc::ptr_eq(fx.running(), fxs[5].running()));
    assert_eq!(cache.bakes(), 4);
}

// spec: SFX-275
#[test]
fn a_gpu_emitter_takes_the_tables_of_its_variant() {
    let mut def = hit();
    def.emitters[0] = EmitterDef::new("motes")
        .rate(60.0)
        .capacity(200)
        .lifetime(1.0, 0.0)
        .size(Prop::curve(
            Input::ParticleAgeNorm,
            Curve::linear(&[(0.0, 0.2), (1.0, 0.05)]),
        ))
        .simulation(Simulation::Gpu);
    def.lights.clear();
    def.controls = vec![
        Control::slider("size", "Size", (0.25, 4.0), 1.0)
            .target(ControlTarget::multiply("effect.quick.size"))
            .vary(Vary::amount(0.5)),
    ];
    let def = Arc::new(def);
    for seed in [1u64, 2, 3] {
        let mut fx = EffectInstance::new(def.clone(), seed);
        let twin_def = holding(&def, &quick::varied(&def, seed, &ControlValues::new()));
        let mut twin = EffectInstance::new(Arc::new(twin_def), seed);
        fx.set_gpu(true);
        twin.set_gpu(true);
        play(&mut fx, 0, 5);
        play(&mut twin, 0, 5);
        assert!(fx.on_gpu(0));
        assert_eq!(
            fx.gpu_frame(0).unwrap().tables,
            twin.gpu_frame(0).unwrap().tables
        );
    }
    let tables = |seed: u64| {
        let mut fx = EffectInstance::new(def.clone(), seed);
        fx.set_gpu(true);
        play(&mut fx, 0, 2);
        fx.gpu_frame(0).unwrap().tables.clone()
    };
    let all: Vec<_> = (0..16).map(tables).collect();
    assert!(all.iter().any(|t| *t != all[0]), "the variants differ");
}

// spec: SFX-273
#[test]
fn a_control_kind_tells_what_varies() {
    let s = Control::slider("s", "S", (0.0, 1.0), 0.5);
    assert!(!s.varies());
    assert!(s.clone().vary(Vary::amount(0.1)).varies());
    assert!(!s.clone().vary(Vary::color(10.0, 0.1)).varies());
    let c = Control::color("c", "C", Vec3::ONE);
    assert!(!c.varies());
    assert!(c.clone().vary(Vary::color(10.0, 0.0)).varies());
    assert!(c.clone().vary(Vary::color(0.0, 0.2)).varies());
    assert!(!c.clone().vary(Vary::amount(0.3)).varies());
    assert!(matches!(c.kind, ControlKind::Color { .. }));
}

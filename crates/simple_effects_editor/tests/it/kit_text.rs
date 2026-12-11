//! The kit's compact replies (SFX-341).

use proptest::prelude::*;
use serde_json::{Value, json};
use simple_effects_editor::kit::{self, Loaded};
use simple_effects_editor::kit_text::{decode, encode};
use std::path::Path;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_simple_effects_editor");

/// Whether `b` reads back as `a` (SFX-341): an integer exactly; a float by value, one that is an
/// `f32` as that `f32` (an integral float may come back as an integer, `-0` as `0`).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            if let Some(i) = x.as_i64() {
                return y.as_i64() == Some(i);
            }
            if let Some(u) = x.as_u64() {
                return y.as_u64() == Some(u);
            }
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            if x as f32 as f64 == x {
                x as f32 == y as f32
            } else {
                x == y
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y)
                    .all(|((ka, a), (kb, b))| ka == kb && same(a, b))
        }
        _ => a == b,
    }
}

fn round_trip(v: &Value) {
    let text = encode(v);
    let back = decode(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert!(same(v, &back), "{v}\n---\n{text}---\n{back}");
}

// spec: SFX-341
#[test]
fn a_reply_is_written_as_compact_text() {
    let v = json!({
        "ok": true,
        "effect": "smoke_trail",
        "seconds": 6.0,
        "first": 0.3333333432674408,
        "live": [12, 24, 36],
        "names": [],
        "stats": {"steps": 360, "fingerprint": "1dd6b5b89c79b914"},
        "emitters": [
            {"name": "smoke", "peak": 12, "bounds": {"min": [-2.5, 0.0], "max": [1.5, 1.0]}},
            {"name": "exhaust", "peak": 47, "family": "x, y", "bounds": {"min": [0.0, 0.0], "max": [0.5, 0.25]}}
        ],
        "findings": [{"level": "warning", "fix": "a: b"}, "plain", [1, 2]],
        "ron": "(\n    name: \"x\",\n)\n",
        "quoted": ["true", "12", "", " pad", "[x", "a,b"],
        "empty": {},
        "a key": null
    });
    let want = "\
\"a key\": null
effect: smoke_trail
emitters[2]{bounds.max,bounds.min,name,peak,family}:
  [1.5 1],[-2.5 0],smoke,12,
  [0.5 0.25],[0 0],exhaust,47,\"x, y\"
empty: {}
findings[3]:
  - fix: a: b
    level: warning
  - plain
  -[2]: 1,2
first: 0.33333334
live[3]: 12,24,36
names[0]:
ok: true
quoted[6]: \"true\",\"12\",\"\",\" pad\",\"[x\",\"a,b\"
ron: |
  (
      name: \"x\",
  )
seconds: 6
stats:
  fingerprint: 1dd6b5b89c79b914
  steps: 360
";
    assert_eq!(encode(&v), want);
    round_trip(&v);
}

// spec: SFX-341
#[test]
fn what_could_be_misread_is_quoted() {
    for s in [
        "",
        " a",
        "a ",
        "true",
        "false",
        "null",
        "1",
        "-2.5",
        "1e5",
        "inf",
        "NaN",
        "[a",
        "{}",
        "|",
        "|-",
        "- a",
        "-",
        "a\"b",
        "a\\b",
        "a\tb",
        "line\r\nbreak",
        "x: y",
        "a[1]",
    ] {
        for v in [
            json!(s),
            json!({ "k": s }),
            json!({ "k": [s, s] }),
            json!({ "k": [s, {"a": 1}] }),
            json!({ "k": [{"c": s}, {"c": 1}] }),
            json!({ "k": [[s, s]] }),
            json!({ "k": [{"c": [s, s], "d": {"e": s}}, {"c": 1}] }),
            json!([s]),
        ] {
            round_trip(&v);
        }
    }
    // An array in a cell or an inline array: a string with a space or `]` is quoted, so
    // `[["a b"]]` does not read back as `[["a", "b"]]`.
    round_trip(&json!({ "k": [["a b", "c]", "d"]] }));
    // Keys that are not plain are quoted (and make no table).
    for k in ["a[1]", "|", "{", "é", "-k", "a b", "", "a:b", "\"", "x,y"] {
        round_trip(&json!({ k: 1, "z": { k: [1, 2] } }));
        round_trip(&json!({ "rows": [{ k: 1 }, { k: 2 }] }));
    }
    // Integers exactly, at their extremes; floats as their `f32` or `f64`.
    for n in [
        json!(i64::MAX),
        json!(i64::MIN),
        json!(u64::MAX),
        json!(-0.0),
        json!(6.0),
    ] {
        round_trip(&json!({ "n": n, "a": [n, n] }));
    }
    assert_eq!(decode(&encode(&json!(i64::MAX))).unwrap(), json!(i64::MAX));
    assert_eq!(decode(&encode(&json!(u64::MAX))).unwrap(), json!(u64::MAX));
    // Text with line breaks: a block, exactly as it was.
    for s in [
        "a\nb",
        "a\n",
        "\n",
        "\n\n",
        "a\n\n",
        "  lead\n\n  x\n",
        "- a\nb: c\n[1]",
    ] {
        round_trip(&json!({ "k": s, "after": 1 }));
        round_trip(&json!({ "k": [s, 2] }));
        round_trip(&json!({ "o": { "k": s }, "z": 0 }));
        round_trip(&json!(s));
    }
    round_trip(&json!({}));
    round_trip(&json!([]));
    round_trip(&json!([{}, [], [[1], {"a": []}]]));
}

fn leaf() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::from),
        any::<i64>().prop_map(Value::from),
        any::<f32>()
            .prop_filter("finite", |x| x.is_finite())
            .prop_map(|x| json!(x as f64)),
        any::<f64>()
            .prop_filter("finite", |x| x.is_finite())
            .prop_map(|x| json!(x)),
        "[ -~\n\r\t,:|\\[\\]{}\"\\\\é\u{a0}\u{2028}-]{0,10}".prop_map(Value::from),
    ]
}

/// A table's value: plain, an array of plain values, or an object of those (columns `a.b`).
fn cell_value() -> impl Strategy<Value = Value> {
    let flat = prop_oneof![
        leaf(),
        prop::collection::vec(leaf(), 0..4).prop_map(Value::Array),
    ];
    prop_oneof![
        flat.clone(),
        prop::collection::btree_map("[d-f]", flat, 1..3)
            .prop_map(|m| Value::Object(m.into_iter().collect())),
    ]
}

fn value() -> impl Strategy<Value = Value> {
    leaf().prop_recursive(4, 48, 6, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..6).prop_map(Value::Array),
            prop::collection::btree_map("[a-z_.: \"\\[{|é-]{0,5}", inner, 0..6)
                .prop_map(|m| Value::Object(m.into_iter().collect())),
        ]
    })
}

proptest! {
    // spec: SFX-341
    #[test]
    fn what_is_written_reads_back(v in value()) {
        round_trip(&v);
    }

    // spec: SFX-341
    #[test]
    fn tables_read_back(rows in prop::collection::vec(
        prop::collection::btree_map("[a-c]", cell_value(), 1..4), 1..5)) {
        let v = Value::Array(rows.into_iter().map(|m| Value::Object(m.into_iter().collect())).collect());
        round_trip(&json!({ "rows": v }));
    }
}

fn presets() -> Vec<Loaded> {
    kit::read_dir(Path::new(bevy_simple_effects::effects::DIR))
}

/// The replies of the commands an agent reads most, over the shipped presets and recipes.
fn replies() -> Vec<(String, Value)> {
    let effects = presets();
    let recipes = kit::read_recipes(Path::new(bevy_simple_effects::effects::RECIPES_DIR));
    [
        "caps",
        "caps field",
        "caps field.orbit",
        "explain capacity",
        "examples look.wisp",
        "find wisp field.radial",
        "effects",
        "lint smoke_trail",
        "stats smoke_trail",
        "diff smoke_trail dust_puff",
        "recipes",
        "palettes",
    ]
    .iter()
    .map(|c| {
        let args: Vec<String> = c.split(' ').map(str::to_string).collect();
        let v =
            kit::run_with(&args, &effects, &recipes).unwrap_or_else(|r| panic!("{c}: {}", r.error));
        (c.to_string(), v)
    })
    .collect()
}

// spec: SFX-341
#[test]
fn the_kits_replies_read_back_and_are_shorter() {
    let (mut text, mut json) = (0, 0);
    for (c, v) in replies() {
        round_trip(&v);
        let (t, j) = (encode(&v).len(), v.to_string().len());
        eprintln!("{c}: {t} of {j} bytes");
        assert!(t <= j, "{c}: {t} of {j} bytes");
        text += t;
        json += j;
    }
    eprintln!("all: {text} of {json} bytes");
    // Most of what is left is prose (descriptions, RON), which no layout makes shorter.
    assert!(text * 4 <= json * 3, "{text} of {json}");
}

fn kit_cli(args: &[&str]) -> (Option<i32>, String) {
    let out = Command::new(BIN)
        .arg("kit")
        .args(["--effects-dir", bevy_simple_effects::effects::DIR])
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

// spec: SFX-341
#[test]
fn the_kit_answers_in_text_and_in_json_when_asked() {
    let (code, text) = kit_cli(&["explain", "capacity"]);
    assert_eq!(code, Some(0));
    let v = decode(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert_eq!(v["ok"], true, "{text}");
    let (code, line) = kit_cli(&["--json", "explain", "capacity"]);
    assert_eq!(code, Some(0));
    let j: Value = serde_json::from_str(line.trim_end()).unwrap();
    assert_eq!(line.trim_end().lines().count(), 1);
    assert!(same(&j, &v));
    // A refusal: text too, and exit code 1.
    let (code, text) = kit_cli(&["caps", "feild.orbit"]);
    assert_eq!(code, Some(1));
    let v = decode(&text).unwrap();
    assert_eq!(v["ok"], false);
    assert!(
        v["suggestions"].as_array().is_some_and(|s| !s.is_empty()),
        "{text}"
    );
    let (code, line) = kit_cli(&["--json", "caps", "feild.orbit"]);
    assert_eq!(code, Some(1));
    assert_eq!(serde_json::from_str::<Value>(&line).unwrap()["ok"], false);
    // The refusals before a command runs, in both forms.
    for args in [
        &["caps", "--sheet", "x.png"][..],
        &["caps", "--out", "x.ron"][..],
    ] {
        let (code, text) = kit_cli(args);
        assert_eq!(code, Some(1), "{args:?}");
        assert_eq!(decode(&text).unwrap()["ok"], false, "{text}");
        let json: Vec<&str> = [&["--json"][..], args].concat();
        let (code, line) = kit_cli(&json);
        assert_eq!(code, Some(1));
        assert_eq!(
            serde_json::from_str::<Value>(&line).unwrap()["ok"],
            false,
            "{line}"
        );
    }
    // RON stays RON.
    let (code, ron) = kit_cli(&["recipe", "embers", "--as", "motes", "--ron"]);
    assert_eq!(code, Some(0));
    assert!(ron.starts_with("EmitterDef("), "{ron}");
}

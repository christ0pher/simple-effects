//! SE1's curve modes in the editor (spec simple_effects.md SFX-053, SFX-057, and SE2r's outer
//! loops, SFX-160): tangent handles, presets and loop modes through the core's actions, the
//! control's `curve` requests and the `ctl` command line, one path for the windows and agents.

use bevy_simple_effects::effects::thruster_flame;
use bevy_simple_effects::simple_effects::param;
use bevy_simple_effects::simple_effects::{
    Interp, Loop, LoopSide, Prop, TangentPreset, TangentSide,
};
use serde_json::{Value, json};
use simple_effects_editor::config::EditorConfig;
use simple_effects_editor::control::cli;
use simple_effects_editor::control::protocol::{Plan, Stats, parse_request, plan};
use simple_effects_editor::model::{CurveEdit, EditorAction as A, EditorState, update};
use std::collections::BTreeMap;

fn state() -> EditorState {
    let mut lib = BTreeMap::new();
    lib.insert(thruster_flame::NAME.to_string(), thruster_flame::def());
    EditorState::new(&EditorConfig::default(), lib)
}

fn args(s: &str) -> Vec<String> {
    s.split_whitespace().map(String::from).collect()
}

/// Plans `line` against `s` and applies its actions; the reply of a read.
fn run(s: &mut EditorState, line: &str) -> Result<Option<Value>, String> {
    match plan(s, &Stats::default(), parse_request(line).unwrap()) {
        Plan::Apply { actions, .. } => {
            for a in actions {
                update(s, a);
                if let Some(why) = s.refused.take() {
                    return Err(why);
                }
            }
            Ok(None)
        }
        Plan::Reply(v) if v["ok"] == false => Err(v["error"].to_string()),
        Plan::Reply(v) => Ok(Some(v)),
        other => panic!("{other:?}"),
    }
}

fn get(s: &mut EditorState, path: &str) -> Value {
    let line = json!({"cmd": "curve", "path": path, "edit": {"op": "get"}}).to_string();
    run(s, &line).unwrap().unwrap()["curve"].clone()
}

// spec: SFX-057
#[test]
fn curve_requests_set_tangents_presets_and_loops() {
    let mut s = state();
    run(
        &mut s,
        r#"{"cmd":"curve","path":"core.rate","edit":{"op":"interp","key":0,"mode":"hermite"}}"#,
    )
    .unwrap();
    // A handle half a segment out (the rate's keys are at 0 and 1), rising by 400: slope 800.
    run(
        &mut s,
        r#"{"cmd":"curve","path":"core.rate","edit":{"op":"tangent","key":0,"side":"out","x":0.5,"y":[400]}}"#,
    )
    .unwrap();
    run(
        &mut s,
        r#"{"cmd":"curve","path":"core.rate","edit":{"op":"loop","side":"after","mode":"ping_pong"}}"#,
    )
    .unwrap();
    let c = get(&mut s, "core.rate");
    assert_eq!(c["keys"][0]["interp"], "hermite");
    assert_eq!(c["keys"][0]["tangents"], "explicit");
    assert_eq!(c["keys"][0]["out_slope"], json!([800.0]));
    assert_eq!(c["keys"][0]["out_weight"], 0.5);
    assert_eq!(c["keys"][0]["out_handle"], json!({"x": 0.5, "y": [400.0]}));
    assert_eq!(c["keys"][1]["tangents"], "auto");
    assert_eq!(c["after"], "ping_pong");
    assert_eq!(c["before"], "clamp");
    // The same values as parameters.
    assert_eq!(
        param::get(&s.working, "core.rate.keys[0].out_slope"),
        Some(800.0)
    );
    assert_eq!(param::get(&s.working, "core.rate.after"), Some(3.0));
    // Presets on every key.
    run(
        &mut s,
        r#"{"cmd":"curve","path":"core.rate","edit":{"op":"auto","key":null,"mode":"auto"}}"#,
    )
    .unwrap();
    assert_eq!(get(&mut s, "core.rate")["keys"][0]["tangents"], "auto");
    // Refused, nothing changed: a bad side, mode or preset, a zero time offset, a constant.
    let before = s.working.clone();
    for bad in [
        r#"{"cmd":"curve","path":"core.rate","edit":{"op":"tangent","key":0,"side":"up","x":0.5,"y":[1]}}"#,
        r#"{"cmd":"curve","path":"core.rate","edit":{"op":"tangent","key":0,"side":"in","x":0.0,"y":[1]}}"#,
        r#"{"cmd":"curve","path":"core.rate","edit":{"op":"tangent","key":7,"side":"in","x":-0.1,"y":[1]}}"#,
        r#"{"cmd":"curve","path":"core.rate","edit":{"op":"loop","side":"after","mode":"bounce"}}"#,
        r#"{"cmd":"curve","path":"core.rate","edit":{"op":"auto","key":0,"mode":"wild"}}"#,
        r#"{"cmd":"curve","path":"core.offset","edit":{"op":"loop","side":"after","mode":"repeat"}}"#,
    ] {
        assert!(run(&mut s, bad).is_err(), "{bad}");
        assert_eq!(s.working, before, "{bad}");
    }
}

// spec: SFX-057
#[test]
fn a_tangent_drag_is_one_undo_step_and_keeps_the_other_components() {
    let mut s = state();
    // The glow's colour is a curve of curves of RGBA keys; inner curve 1, key 0.
    let path = "glow.color".to_string();
    let edit = |dt: f32, dv: Vec<f32>| A::EditCurve {
        path: path.clone(),
        inner: 1,
        edit: CurveEdit::Tangent {
            key: 0,
            side: TangentSide::Out,
            dt,
            dv,
        },
    };
    update(
        &mut s,
        A::EditCurve {
            path: path.clone(),
            inner: 1,
            edit: CurveEdit::Interp {
                key: 0,
                interp: Interp::Bezier,
            },
        },
    );
    let depth = s.undo_depth();
    for step in 1..=5 {
        // Only the red component's handle is given; green, blue and alpha keep their slopes.
        update(&mut s, edit(0.1, vec![0.1 * step as f32]));
        assert!(s.refused.is_none(), "{:?}", s.refused);
    }
    assert_eq!(s.undo_depth(), depth + 1, "a drag is one step");
    let Prop::Curve2 { curves, .. } = &s.working.emitters[1].color else {
        panic!()
    };
    let inner = &curves.curves()[1].1;
    let auto = inner.auto_slope(0);
    let t = inner.keys()[0].tangents.unwrap();
    assert!((t.out_slope.x - 5.0).abs() < 1e-5, "{}", t.out_slope.x);
    assert!((t.out_slope.y - auto.y).abs() < 1e-5);
    assert!((t.out_slope.w - auto.w).abs() < 1e-5);
    update(&mut s, A::Undo);
    let Prop::Curve2 { curves, .. } = &s.working.emitters[1].color else {
        panic!()
    };
    assert_eq!(curves.curves()[1].1.keys()[0].tangents, None);
    // Presets and loops through the same action.
    update(
        &mut s,
        A::EditCurve {
            path: path.clone(),
            inner: 1,
            edit: CurveEdit::Tangents {
                key: Some(0),
                preset: TangentPreset::Flat,
            },
        },
    );
    update(
        &mut s,
        A::EditCurve {
            path: path.clone(),
            inner: 1,
            edit: CurveEdit::Loop {
                side: LoopSide::Before,
                mode: Loop::Repeat,
            },
        },
    );
    let Prop::Curve2 { curves, .. } = &s.working.emitters[1].color else {
        panic!()
    };
    let inner = &curves.curves()[1].1;
    assert_eq!(inner.before(), Loop::Repeat);
    assert_eq!(inner.keys()[0].tangents.unwrap().out_slope.x, 0.0);
}

// spec: SFX-057
#[test]
fn the_command_line_builds_the_tangent_loop_and_preset_requests() {
    let r = |s: &str| cli::request(&args(s)).unwrap();
    assert_eq!(
        r("curve core.size --inner 1 tangent 2 in -0.1 -0.05"),
        json!({"cmd": "curve", "path": "core.size", "inner": 1,
               "edit": {"op": "tangent", "key": 2, "side": "in", "x": -0.1, "y": [-0.05]}})
    );
    assert_eq!(
        r("curve core.color tangent 0 out 0.2 0.1,0,0,-0.2"),
        json!({"cmd": "curve", "path": "core.color", "inner": null,
               "edit": {"op": "tangent", "key": 0, "side": "out", "x": 0.2, "y": [0.1, 0.0, 0.0, -0.2]}})
    );
    assert_eq!(
        r("curve core.rate loop before repeat_offset"),
        json!({"cmd": "curve", "path": "core.rate", "inner": null,
               "edit": {"op": "loop", "side": "before", "mode": "repeat_offset"}})
    );
    assert_eq!(
        r("curve core.rate auto all flat"),
        json!({"cmd": "curve", "path": "core.rate", "inner": null,
               "edit": {"op": "auto", "key": null, "mode": "flat"}})
    );
    assert_eq!(
        r("curve core.rate auto 1 catmull_rom"),
        json!({"cmd": "curve", "path": "core.rate", "inner": null,
               "edit": {"op": "auto", "key": 1, "mode": "catmull_rom"}})
    );
    for bad in [
        "curve core.rate tangent 0 out",
        "curve core.rate tangent x out 1 1",
        "curve core.rate loop after",
        "curve core.rate auto",
    ] {
        assert!(cli::request(&args(bad)).is_err(), "{bad}");
    }
}

// spec: SFX-057
#[test]
fn the_new_curve_parameters_are_set_by_name() {
    let mut s = state();
    run(
        &mut s,
        r#"{"cmd":"set","values":[["core.rate.after","repeat"],["core.rate.bake",64],["core.rate.keys[0].interp","bezier"],["core.rate.keys[0].tangents","explicit"]]}"#,
    )
    .unwrap();
    assert_eq!(param::get(&s.working, "core.rate.after"), Some(1.0));
    assert_eq!(param::get(&s.working, "core.rate.bake"), Some(64.0));
    assert_eq!(
        param::get(&s.working, "core.rate.keys[0].interp"),
        Some(8.0)
    );
    assert!(param::get(&s.working, "core.rate.keys[0].in_weight").is_some());
    // The params listing explains them.
    let v = run(
        &mut s,
        r#"{"cmd":"params","filter":"core.rate.keys[0].out_weight"}"#,
    )
    .unwrap()
    .unwrap();
    let p = &v["params"][0];
    assert!(!p["title"].as_str().unwrap().is_empty());
    assert!(!p["description"].as_str().unwrap().is_empty());
    assert_eq!(p["unit"], "fraction of the segment");
}

// spec: SFX-160
#[test]
fn outer_loops_are_set_by_name_listed_by_curve_get_and_undone_in_one_step() {
    let mut s = state();
    // `thruster_flame`'s core size is a curve of curves over the throttle.
    let before = get(&mut s, "core.size");
    assert_eq!(before["kind"], "curve2");
    assert_eq!(
        (
            before["outer_before"].clone(),
            before["outer_after"].clone()
        ),
        (json!("clamp"), json!("clamp"))
    );
    let depth = s.undo_depth();
    run(
        &mut s,
        r#"{"cmd":"set","values":[["core.size.outer_after","ping_pong"]]}"#,
    )
    .unwrap();
    assert_eq!(s.undo_depth(), depth + 1, "one set is one step");
    let Prop::Curve2 { curves, .. } = &s.working.emitters[0].size else {
        panic!()
    };
    assert_eq!(curves.outer_loops(), (Loop::Clamp, Loop::PingPong));
    let after = get(&mut s, "core.size");
    assert_eq!(after["outer_after"], "ping_pong");
    assert_eq!(after["outer_before"], "clamp");
    // The window's selector sends the same action by index.
    update(
        &mut s,
        A::SetParam {
            path: "core.size.outer_before".into(),
            value: 1.0,
        },
    );
    assert_eq!(get(&mut s, "core.size")["outer_before"], "repeat");
    update(&mut s, A::Undo);
    update(&mut s, A::Undo);
    assert_eq!(get(&mut s, "core.size")["outer_after"], "clamp");
    // A name the selector does not offer is refused and changes nothing.
    assert!(
        run(
            &mut s,
            r#"{"cmd":"set","values":[["core.size.outer_after","repeat_offset"]]}"#
        )
        .is_err()
    );
    assert_eq!(get(&mut s, "core.size")["outer_after"], "clamp");
}

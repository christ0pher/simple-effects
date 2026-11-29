//! The simple controls in the editor: the Simple panel's actions, undo, resets, the inner curve
//! a curve of curves opens on and its weights, the colour tools, and `ctl quick`/`set
//! quick.…`/`reset`/`curve … recolor` (spec simple_effects.md SFX-068, SFX-069, SFX-071,
//! SFX-072).

use bevy_simple_effects::effects::{laser_beam, thruster_flame};
use bevy_simple_effects::simple_effects::glam::{Vec3, Vec4};
use bevy_simple_effects::simple_effects::{Prop, param};
use serde_json::{Value, json};
use simple_effects_editor::config::EditorConfig;
use simple_effects_editor::control::cli;
use simple_effects_editor::control::protocol::{Plan, Request, Stats, plan, plan_set};
use simple_effects_editor::model::{
    self, EditorAction as A, EditorState, Effect, inner_warning, inner_weights, try_update, update,
};
use std::collections::BTreeMap;

fn state_with(config: EditorConfig) -> EditorState {
    let mut lib = BTreeMap::new();
    lib.insert(thruster_flame::NAME.to_string(), thruster_flame::def());
    lib.insert(laser_beam::NAME.to_string(), laser_beam::def());
    EditorState::new(
        &EditorConfig {
            effect: Some(thruster_flame::NAME.into()),
            ..config
        },
        lib,
    )
}

fn state() -> EditorState {
    state_with(EditorConfig::default())
}

fn colors(p: &Prop<Vec4>) -> Vec<Vec4> {
    match p {
        Prop::Const(v) => vec![*v],
        Prop::Curve { curve, .. } => curve.keys().iter().map(|k| k.value).collect(),
        Prop::Curve2 { curves, .. } => curves
            .curves()
            .iter()
            .flat_map(|(_, c)| c.keys().iter().map(|k| k.value))
            .collect(),
    }
}

fn get(s: &EditorState, path: &str) -> f32 {
    param::get(&s.working, path).unwrap_or_else(|| panic!("{path}"))
}

// spec: SFX-071
#[test]
fn the_simple_panel_is_the_default_view() {
    let mut s = state();
    assert!(!s.advanced);
    update(&mut s, A::ToggleAdvanced);
    assert!(s.advanced);
    update(&mut s, A::SetAdvanced(false));
    assert!(!s.advanced);
    let s = state_with(EditorConfig {
        advanced: true,
        ..EditorConfig::default()
    });
    assert!(s.advanced);
    assert!(
        EditorConfig::parse(["--advanced".to_string()])
            .unwrap()
            .unwrap()
            .advanced
    );
}

// spec: SFX-071
#[test]
fn picking_the_simple_colour_is_one_step_and_recolours_the_running_effect() {
    let mut s = state();
    let out = update(
        &mut s,
        A::SetParams(vec![
            ("quick.color.r".into(), 0.0),
            ("quick.color.g".into(), 1.0),
            ("quick.color.b".into(), 0.0),
        ]),
    );
    assert!(s.refused.is_none(), "{:?}", s.refused);
    assert_eq!(s.working.quick.color, Vec3::new(0.0, 1.0, 0.0));
    assert_eq!(s.working.quick.color_strength, 1.0, "picking turns it on");
    assert_eq!(s.undo_depth(), 1);
    // The definition registered carries the modifier; its keys are untouched.
    let Some(Effect::Register(def)) = out.first() else {
        panic!("{out:?}")
    };
    assert_eq!(
        def.emitters[0].color,
        thruster_flame::def().emitters[0].color
    );
    assert_eq!(def.quick.color, Vec3::new(0.0, 1.0, 0.0));
    update(&mut s, A::Undo);
    assert!(s.working.quick.is_neutral());
}

// spec: SFX-071
#[test]
fn one_drag_is_one_undo_step() {
    let mut s = state();
    // A drag: one slider's values frame by frame, then the release's commit.
    for v in [1.1, 1.3, 1.6, 2.0] {
        update(
            &mut s,
            A::SetParam {
                path: "effect.quick.brightness".into(),
                value: v,
            },
        );
    }
    assert!(s.merging());
    update(&mut s, A::Commit);
    assert!(!s.merging());
    assert_eq!(s.undo_depth(), 1);
    // A second drag of the same slider is its own step.
    for v in [2.2, 2.5] {
        update(
            &mut s,
            A::SetParam {
                path: "effect.quick.brightness".into(),
                value: v,
            },
        );
    }
    update(&mut s, A::Commit);
    assert_eq!(s.undo_depth(), 2);
    update(&mut s, A::Undo);
    assert_eq!(s.working.quick.brightness, 2.0);
    update(&mut s, A::Undo);
    assert_eq!(s.working.quick.brightness, 1.0);
    // A named control's drag the same.
    for v in [1.2, 1.8] {
        update(
            &mut s,
            A::SetParam {
                path: "control.length".into(),
                value: v,
            },
        );
    }
    update(&mut s, A::Commit);
    assert_eq!(get(&s, "control.length"), 1.8);
    assert_eq!(s.undo_depth(), 1);
}

// spec: SFX-071
#[test]
fn reset_puts_one_control_or_all_back() {
    let mut s = state();
    for (path, v) in [
        ("effect.quick.size", 2.0),
        ("core.quick.brightness", 3.0),
        ("glow.quick.color.b", 0.0),
        ("control.length", 2.0),
        ("control.color.r", 0.1),
    ] {
        try_update(
            &mut s,
            A::SetParam {
                path: path.into(),
                value: v,
            },
        )
        .unwrap();
        update(&mut s, A::Commit);
    }
    try_update(&mut s, A::ResetParam("effect.quick.size".into())).unwrap();
    assert_eq!(s.working.quick.size, 1.0);
    try_update(&mut s, A::ResetParam("glow.quick.color".into())).unwrap();
    assert!(s.working.emitters[1].quick.is_neutral());
    try_update(&mut s, A::ResetParam("control.color".into())).unwrap();
    assert!(s.working.controls[0].at_default());
    let depth = s.undo_depth();
    try_update(&mut s, A::ResetQuick).unwrap();
    assert_eq!(s.undo_depth(), depth + 1, "reset all is one step");
    assert!(s.working.quick.is_neutral());
    assert!(s.working.emitters.iter().all(|e| e.quick.is_neutral()));
    assert!(s.working.controls.iter().all(|c| c.at_default()));
    assert_eq!(s.working, thruster_flame::def());
    // Nothing to reset: no step.
    try_update(&mut s, A::ResetQuick).unwrap();
    assert_eq!(s.undo_depth(), depth + 1);
    assert!(try_update(&mut s, A::ResetParam("core.rate".into())).is_err());
}

// spec: SFX-069
#[test]
fn a_curve_of_curves_opens_on_the_inner_curve_nearest_the_live_input() {
    // The user's case: intensity 1, core.color's inner #0 at 0 (3 keys), #1 at 1 (4 keys).
    let mut s = state();
    assert_eq!(s.intensity, 1.0);
    update(&mut s, A::SelectCurve(Some("core.color".into())));
    assert_eq!(s.curve.inner, 1);
    let w = inner_weights(&s, "core.color").unwrap();
    assert_eq!(w.live, 1.0);
    assert_eq!(w.curves, vec![(0.0, 0.0), (1.0, 1.0)]);
    assert_eq!(inner_warning(&s), None);
    // At intensity 0.3 the nearer one is #0, at 0.7 #1.
    update(&mut s, A::SetIntensity(0.3));
    update(&mut s, A::SelectCurve(Some("glow.color".into())));
    assert_eq!(s.curve.inner, 0);
    let w = inner_weights(&s, "glow.color").unwrap();
    assert!((w.curves[0].1 - 0.7).abs() < 1e-6 && (w.curves[1].1 - 0.3).abs() < 1e-6);
    update(&mut s, A::SetIntensity(0.7));
    update(&mut s, A::SelectCurve(Some("core.size".into())));
    assert_eq!(s.curve.inner, 1);
    // A plain curve has no weights and opens on 0.
    update(&mut s, A::SelectCurve(Some("core.rate".into())));
    assert_eq!(s.curve.inner, 0);
    assert!(inner_weights(&s, "core.rate").is_none());
    // `--curve` at start does the same.
    let s = state_with(EditorConfig {
        curve: Some("core.color".into()),
        ..EditorConfig::default()
    });
    assert_eq!(s.curve.inner, 1);
}

// spec: SFX-069
#[test]
fn an_inner_curve_without_weight_is_warned_about() {
    let mut s = state();
    update(&mut s, A::SelectCurve(Some("core.color".into())));
    update(&mut s, A::SelectInner(0));
    let w = inner_warning(&s).expect("a warning");
    assert!(
        w.contains("#0 @ 0.00 has weight 0.00 at intensity 1.00"),
        "{w}"
    );
    assert!(w.contains("#1 @ 1.00 has weight 1.00"), "{w}");
    // In between both have weight: no warning.
    update(&mut s, A::SetIntensity(0.5));
    assert_eq!(inner_warning(&s), None);
}

// spec: SFX-068
#[test]
fn recolour_all_keys_moves_every_inner_curve_and_optionally_every_emitter() {
    let mut s = state();
    let before = thruster_flame::def();
    try_update(
        &mut s,
        A::RecolorCurve {
            path: "core.color".into(),
            rgb: [0.0, 1.0, 0.0],
            all_emitters: false,
        },
    )
    .unwrap();
    let after = colors(&s.working.emitters[0].color);
    assert_eq!(after.len(), 7, "both inner curves' keys");
    for (a, b) in after.iter().zip(colors(&before.emitters[0].color)) {
        assert!(a.x == 0.0 && a.z == 0.0, "{a}");
        assert!(
            (a.y - b.truncate().max_element()).abs() < 1e-4,
            "the peak kept"
        );
        assert_eq!(a.w, b.w);
    }
    assert_eq!(s.working.emitters[1].color, before.emitters[1].color);
    try_update(
        &mut s,
        A::RecolorCurve {
            path: "core.color".into(),
            rgb: [0.0, 0.0, 1.0],
            all_emitters: true,
        },
    )
    .unwrap();
    for e in &s.working.emitters {
        for c in colors(&e.color) {
            assert!(c.x == 0.0 && c.y == 0.0, "{}: {c}", e.name);
        }
    }
    assert_eq!(s.undo_depth(), 2);
    assert!(
        try_update(
            &mut s,
            A::RecolorCurve {
                path: "core.color".into(),
                rgb: [0.0, 0.0, 0.0],
                all_emitters: false,
            },
        )
        .is_err()
    );
    assert!(
        try_update(
            &mut s,
            A::RecolorCurve {
                path: "core.rate".into(),
                rgb: [0.0, 1.0, 0.0],
                all_emitters: false,
            },
        )
        .is_err()
    );
}

// spec: SFX-068
#[test]
fn one_key_goes_onto_every_inner_curve() {
    let mut s = state();
    // Inner #1's key 1 (t 0.25) onto #0, which has no key there: a new key.
    try_update(
        &mut s,
        A::KeyToInnerCurves {
            path: "core.color".into(),
            inner: 1,
            key: 1,
        },
    )
    .unwrap();
    let Prop::Curve2 { curves, .. } = &s.working.emitters[0].color else {
        panic!()
    };
    let c0 = &curves.curves()[0].1;
    assert_eq!(c0.keys().len(), 4);
    assert_eq!(c0.keys()[1].t, 0.25);
    assert_eq!(c0.keys()[1].value, Vec4::new(1.8, 2.1, 4.5, 0.9));
    // Key 0 (t 0) onto #0's key at 0: its value replaced, no new key.
    try_update(
        &mut s,
        A::KeyToInnerCurves {
            path: "core.color".into(),
            inner: 1,
            key: 0,
        },
    )
    .unwrap();
    let Prop::Curve2 { curves, .. } = &s.working.emitters[0].color else {
        panic!()
    };
    assert_eq!(curves.curves()[0].1.keys().len(), 4);
    assert_eq!(
        curves.curves()[0].1.keys()[0].value,
        Vec4::new(3.2, 3.6, 5.5, 1.0)
    );
    assert!(
        try_update(
            &mut s,
            A::KeyToInnerCurves {
                path: "core.rate".into(),
                inner: 0,
                key: 0,
            },
        )
        .is_err()
    );
}

fn reply(p: Plan) -> Value {
    match p {
        Plan::Reply(v) => v,
        other => panic!("not a reply: {other:?}"),
    }
}

/// Runs a request's actions on `s` (the shell's part, without an app).
fn run(s: &mut EditorState, req: Request) -> Result<(), String> {
    match plan(s, &Stats::default(), req) {
        Plan::Apply { actions, .. } => {
            for a in actions {
                try_update(s, a)?;
            }
            Ok(())
        }
        Plan::Reply(v) if v["ok"] == false => Err(v["error"].to_string()),
        other => panic!("{other:?}"),
    }
}

// spec: SFX-072
#[test]
fn ctl_set_quick_color_green_then_get_returns_it() {
    let mut s = state();
    let req: Request =
        serde_json::from_value(cli::request(&["set".into(), "quick.color=0,1,0".into()]).unwrap())
            .unwrap();
    // One action for the colour (one undo step).
    let Ok(actions) = plan_set(&s, &[("quick.color".into(), json!("0,1,0"))]) else {
        panic!()
    };
    assert_eq!(actions.len(), 1);
    run(&mut s, req).unwrap();
    assert_eq!(s.working.quick.color, Vec3::new(0.0, 1.0, 0.0));
    assert_eq!(s.working.quick.color_strength, 1.0);
    let got = reply(plan(
        &s,
        &Stats::default(),
        Request::Get {
            paths: vec!["quick.color".into(), "effect.quick.color_strength".into()],
        },
    ));
    assert_eq!(
        got["values"]["quick.color"],
        json!([0.0, 1.0, 0.0]),
        "{got}"
    );
    assert_eq!(got["values"]["effect.quick.color_strength"], json!(1.0));
    // An emitter's modifier and a named control by path; arrays too.
    run(
        &mut s,
        Request::Set {
            values: vec![
                ("core.quick.brightness".into(), json!(2)),
                ("control.length".into(), json!(1.5)),
                ("glow.quick.color".into(), json!([1.0, 0.0, 0.0])),
            ],
        },
    )
    .unwrap();
    assert_eq!(s.working.emitters[0].quick.brightness, 2.0);
    assert_eq!(get(&s, "control.length"), 1.5);
    assert_eq!(s.working.emitters[1].quick.color, Vec3::X);
    // A wrong count of components, a value out of bounds: refused, nothing changed.
    let before = s.working.clone();
    assert!(
        run(
            &mut s,
            Request::Set {
                values: vec![("quick.color".into(), json!("0,1"))]
            }
        )
        .is_err()
    );
    assert!(
        run(
            &mut s,
            Request::Set {
                values: vec![("quick.size".into(), json!(-1))]
            }
        )
        .is_err()
    );
    assert!(
        run(
            &mut s,
            Request::Set {
                values: vec![("control.length".into(), json!(9))]
            }
        )
        .is_err()
    );
    assert_eq!(s.working, before);
    // reset over ctl.
    run(&mut s, Request::Reset { path: "all".into() }).unwrap();
    assert!(s.working.quick.is_neutral());
    assert_eq!(
        cli::request(&["reset".into(), "quick.size".into()]).unwrap(),
        json!({"cmd": "reset", "path": "quick.size"})
    );
    assert_eq!(model::alias("quick.size"), "effect.quick.size");
}

// spec: SFX-072
#[test]
fn ctl_quick_lists_the_controls_then_the_modifiers() {
    let mut s = state();
    update(&mut s, A::SelectEffect(0));
    let laser = s.names.iter().position(|n| n == laser_beam::NAME).unwrap();
    update(&mut s, A::SelectEffect(laser));
    let v = reply(plan(&s, &Stats::default(), Request::Quick));
    assert_eq!(v["ok"], true);
    let names: Vec<&str> = v["controls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["color", "length", "width", "fire_rate"]);
    let rate = &v["controls"][3];
    assert_eq!(rate["kind"], "slider");
    assert_eq!(rate["value"], json!(6.0));
    assert_eq!(rate["range"], json!([1.0, 20.0]));
    assert_eq!(rate["unit"], "shots/s");
    assert!(rate["description"].as_str().unwrap().len() > 20);
    assert_eq!(v["controls"][0]["kind"], "color");
    let quick = v["quick"].as_array().unwrap();
    assert_eq!(quick[0]["path"], "effect.quick.color");
    assert!(quick.iter().any(|p| p["path"] == "effect.quick.density"));
    assert!(
        quick
            .iter()
            .all(|p| !p["description"].as_str().unwrap().is_empty())
    );
    assert!(v["emitters"]["bolt"].as_array().unwrap().len() > 5);
    assert_eq!(
        cli::request(&["quick".into()]).unwrap(),
        json!({"cmd": "quick"})
    );
}

// spec: SFX-068, SFX-072
#[test]
fn ctl_curve_recolor_and_the_weights_in_curve_get() {
    let mut s = state();
    let req = cli::request(
        &"curve core.color recolor 0,1,0 --all-emitters"
            .split(' ')
            .map(String::from)
            .collect::<Vec<_>>(),
    )
    .unwrap();
    assert_eq!(
        req,
        json!({"cmd": "curve", "path": "core.color", "inner": null,
               "edit": {"op": "recolor", "rgb": [0.0, 1.0, 0.0], "all_emitters": true}})
    );
    run(&mut s, serde_json::from_value(req).unwrap()).unwrap();
    for e in &s.working.emitters {
        for c in colors(&e.color) {
            assert!(c.x == 0.0 && c.z == 0.0);
        }
    }
    let got = reply(plan(
        &s,
        &Stats::default(),
        serde_json::from_value(json!({"cmd": "curve", "path": "core.color", "inner": 0,
                                       "edit": {"op": "get"}}))
        .unwrap(),
    ));
    assert_eq!(got["curve"]["weights"], json!([0.0, 1.0]), "{got}");
    assert!(
        got["curve"]["warning"]
            .as_str()
            .unwrap()
            .contains("weight 0.00")
    );
}

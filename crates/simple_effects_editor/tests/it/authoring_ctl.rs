//! The control commands of SE2d/SE2e as pure functions (spec simple_effects.md SFX-102..SFX-110):
//! the `ctl` command lines' requests, what each plans against the state (the same actions as
//! the windows), the replies read at once, the snapshot's new keys and the status's costs.

use bevy::math::Vec3;
use bevy_simple_effects::effects::thruster_flame;
use bevy_simple_effects::simple_effects::{ControlKind, EffectDef, MapMode, param};
use serde_json::{Value, json};
use simple_effects_editor::config::EditorConfig;
use simple_effects_editor::control::cli;
use simple_effects_editor::control::protocol::{
    After, CameraView, EmitterCost, Plan, Request, Stats, diff, parse_request, plan, snapshot,
};
use simple_effects_editor::model::{
    CameraPlace, CurveEdit, EditorAction as A, EditorState, KeySpec, try_update,
};
use std::collections::BTreeMap;

/// `thruster_flame` as these tests were written for it: its two flame emitters, `core` and
/// `glow`, and their two controls. Its heat haze (SFX-245: a third emitter with a control of
/// its own) is taken out, so the lists these tests pin stay two long.
fn flame() -> EffectDef {
    let mut def = thruster_flame::def();
    def.emitters.retain(|e| e.name != "haze");
    def.controls.retain(|c| c.name != "haze");
    for c in &mut def.controls {
        c.targets.retain(|t| !t.path.starts_with("haze."));
    }
    param::validate(&def).unwrap();
    def
}

fn state() -> EditorState {
    let mut lib = BTreeMap::new();
    lib.insert(thruster_flame::NAME.to_string(), flame());
    EditorState::new(&EditorConfig::default(), lib)
}

fn args(s: &str) -> Vec<String> {
    s.split_whitespace().map(String::from).collect()
}

/// The request of a command line, through its JSON line.
fn request(line: &str) -> Request {
    let v = cli::request(&args(line)).unwrap_or_else(|e| panic!("{line}: {e}"));
    parse_request(&v.to_string()).unwrap_or_else(|e| panic!("{line}: {e}"))
}

/// The actions a command line plans.
fn actions(s: &EditorState, line: &str) -> (Vec<A>, After) {
    match plan(s, &Stats::default(), request(line)) {
        Plan::Apply { actions, after } => (actions, after),
        other => panic!("{line}: {other:?}"),
    }
}

fn reply(s: &EditorState, stats: &Stats, line: &str) -> Value {
    match plan(s, stats, request(line)) {
        Plan::Reply(v) => v,
        other => panic!("{line}: {other:?}"),
    }
}

fn error(s: &EditorState, line: &str) -> String {
    let v = reply(s, &Stats::default(), line);
    assert_eq!(v["ok"], false, "{line}: {v}");
    v["error"].as_str().unwrap().to_string()
}

// spec: SFX-102, SFX-103
#[test]
fn emitter_commands_plan_the_windows_actions() {
    let s = state();
    let cases: Vec<(&str, A)> = vec![
        (
            "emitter glow off",
            A::SetParam {
                path: "glow.enabled".into(),
                value: 0.0,
            },
        ),
        (
            "emitter core on",
            A::SetParam {
                path: "core.enabled".into(),
                value: 1.0,
            },
        ),
        ("emitter glow solo", A::SoloEmitter("glow".into())),
        (
            "emitter add sparks --template core --at 1",
            A::AddEmitter {
                name: "sparks".into(),
                template: Some("core".into()),
                at: Some(1),
            },
        ),
        (
            "emitter add puff",
            A::AddEmitter {
                name: "puff".into(),
                template: None,
                at: None,
            },
        ),
        (
            "emitter duplicate core",
            A::AddEmitter {
                name: "core_2".into(),
                template: Some("core".into()),
                at: Some(1),
            },
        ),
        (
            "emitter duplicate glow halo",
            A::AddEmitter {
                name: "halo".into(),
                template: Some("glow".into()),
                at: Some(2),
            },
        ),
        (
            "emitter rename glow halo",
            A::RenameEmitter {
                from: "glow".into(),
                to: "halo".into(),
            },
        ),
        ("emitter remove glow", A::RemoveEmitter("glow".into())),
        (
            "emitter move core down",
            A::MoveEmitter {
                name: "core".into(),
                to: 1,
            },
        ),
        (
            "emitter move glow up",
            A::MoveEmitter {
                name: "glow".into(),
                to: 0,
            },
        ),
        (
            "emitter move glow 0",
            A::MoveEmitter {
                name: "glow".into(),
                to: 0,
            },
        ),
    ];
    for (line, want) in cases {
        let (got, _) = actions(&s, line);
        assert_eq!(got, [want], "{line}");
    }
    // Refused now, nothing changed: unknown emitters, a move past the end, bad names.
    for line in [
        "emitter nope off",
        "emitter move core up",
        "emitter move glow down",
        "emitter rename glow core",
        "emitter add quick",
        "emitter fly glow",
    ] {
        error(&s, line);
    }
    assert!(cli::request(&args("emitter rename glow")).is_ok());
    assert!(error(&s, "emitter rename glow").contains("new name"));
    assert!(cli::request(&args("emitter")).is_err());
}

// spec: SFX-104
#[test]
fn texts_and_new_effects() {
    let s = state();
    let v = reply(&s, &Stats::default(), "text effect.name");
    assert_eq!(v["text"], thruster_flame::NAME);
    let v = reply(&s, &Stats::default(), "text glow.description");
    assert_eq!(v["text"], flame().emitters[1].description);
    let (got, _) = actions(&s, "text effect.description A hot jet, then a glow.");
    assert_eq!(
        got,
        [A::SetText {
            path: "effect.description".into(),
            text: "A hot jet, then a glow.".into()
        }]
    );
    let (got, after) = actions(&s, "new puff");
    assert_eq!(
        (got, after),
        (vec![A::NewEffect("puff".into())], After::Message)
    );
    error(&s, "text effect.colour x");
    error(&s, &format!("new {}", thruster_flame::NAME));
}

// spec: SFX-105
#[test]
fn control_commands_build_the_control() {
    let s = state();
    let (got, _) = actions(
        &s,
        "control add size --title Size --unit × --range 0.5,3 --default 1.5 --target core.quick.size \
         --target quick.lifetime --map divide --scale 2 --offset 0.5 --description bigger",
    );
    let [A::AddControl(c)] = got.as_slice() else {
        panic!("{got:?}")
    };
    assert_eq!(
        (c.name.as_str(), c.title.as_str(), c.unit.as_str()),
        ("size", "Size", "×")
    );
    assert_eq!(c.description, "bigger");
    assert_eq!(
        c.kind,
        ControlKind::Slider {
            min: 0.5,
            max: 3.0,
            default: 1.5,
            value: 1.5
        }
    );
    assert_eq!(c.targets.len(), 2);
    assert_eq!(
        c.targets[1].path, "effect.quick.lifetime",
        "quick.… is the effect's"
    );
    assert_eq!(
        (c.targets[1].mode, c.targets[1].scale, c.targets[1].offset),
        (MapMode::Divide, 2.0, 0.5)
    );
    let (got, _) = actions(
        &s,
        "control add tint --kind color --default 1,0.5,0 --target glow.quick.color",
    );
    let [A::AddControl(c)] = got.as_slice() else {
        panic!("{got:?}")
    };
    assert_eq!(
        c.kind,
        ControlKind::Color {
            default: Vec3::new(1.0, 0.5, 0.0),
            value: Vec3::new(1.0, 0.5, 0.0)
        }
    );
    // `set` starts from the control as it is; a target of a path it has changes.
    let existing = flame().controls[1].clone();
    let path = existing.targets[0].path.clone();
    let (got, _) = actions(
        &s,
        &format!(
            "control set {} --title Longer --target {path} --scale 3 --remove-target {} --rename len",
            existing.name, existing.targets[1].path
        ),
    );
    let [A::SetControl { name, control }] = got.as_slice() else {
        panic!("{got:?}")
    };
    assert_eq!(name, &existing.name);
    assert_eq!(control.name, "len");
    assert_eq!(control.title, "Longer");
    assert_eq!(control.targets.len(), 1);
    assert_eq!(control.targets[0].scale, 3.0);
    assert_eq!(control.kind, existing.kind);
    let (got, _) = actions(&s, &format!("control remove {}", existing.name));
    assert_eq!(got, [A::RemoveControl(existing.name.clone())]);
    // Refused now: no target, a target nobody has, a bad map, an unknown control or option.
    for line in [
        "control add lonely",
        "control add x --target nope.rate",
        "control add x --target core.speed --map add",
        "control set nope --title x",
        &format!("control set {} --remove-target nope.speed", existing.name),
        "control add x --kind dial --target core.speed",
    ] {
        error(&s, line);
    }
    assert!(cli::request(&args("control add x --bogus 1")).is_err());
    assert!(
        cli::request(&args("control add x --map set")).is_err(),
        "--map before a --target"
    );
}

// spec: SFX-106
#[test]
fn curve_set_and_copy() {
    let mut s = state();
    try_update(
        &mut s,
        A::SetParam {
            path: "core.size.kind".into(),
            value: 1.0,
        },
    )
    .unwrap();
    let (got, after) = actions(&s, "curve core.size set 0:0.1:smooth 0.5:0.4 1:0:linear");
    assert_eq!(
        got,
        [A::EditCurve {
            path: "core.size".into(),
            inner: 0,
            edit: CurveEdit::Set {
                life: false,
                keys: vec![
                    KeySpec {
                        t: 0.0,
                        value: vec![0.1],
                        interp: Some(bevy_simple_effects::simple_effects::Interp::Smooth)
                    },
                    KeySpec {
                        t: 0.5,
                        value: vec![0.4],
                        interp: None
                    },
                    KeySpec {
                        t: 1.0,
                        value: vec![0.0],
                        interp: Some(bevy_simple_effects::simple_effects::Interp::Linear)
                    },
                ]
            }
        }]
    );
    assert!(matches!(after, After::Curve { .. }));
    let (got, _) = actions(&s, "curve copy core.size glow.size");
    assert_eq!(
        got,
        [A::CopyCurve {
            from: "core.size".into(),
            to: "glow.size".into()
        }]
    );
    error(&s, "curve core.size set 0:1:wobble");
    error(&s, "curve core.size set 0:1,2");
    error(&s, "curve copy core.size glow.color");
    assert!(cli::request(&args("curve core.size set 0")).is_err());
    assert!(cli::request(&args("curve copy core.size")).is_err());
}

// spec: SFX-107
#[test]
fn ron_is_read_at_once_and_applied_as_an_action() {
    let s = state();
    let v = reply(&s, &Stats::default(), "get --ron");
    assert_eq!(
        v["ron"].as_str().unwrap(),
        bevy_simple_effects::simple_effects::io::to_ron(&s.working).unwrap()
    );
    let v = reply(&s, &Stats::default(), "get --ron glow");
    assert!(v["ron"].as_str().unwrap().contains("name: \"glow\""));
    error(&s, "get --ron nope");
    let text = v["ron"]
        .as_str()
        .unwrap()
        .replace("capacity: 256", "capacity: 300");
    let req = json!({"cmd": "apply", "text": text, "emitter": "glow"});
    let Plan::Apply { actions, .. } = plan(
        &s,
        &Stats::default(),
        parse_request(&req.to_string()).unwrap(),
    ) else {
        panic!()
    };
    assert_eq!(
        actions,
        [A::ApplyRon {
            emitter: Some("glow".into()),
            text: text.clone()
        }]
    );
    // From a file, and refused all or none.
    let dir = std::env::temp_dir().join(format!("se_apply_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("glow.ron");
    std::fs::write(&file, &text).unwrap();
    let v = cli::request(&args(&format!("apply {} --emitter glow", file.display()))).unwrap();
    assert_eq!(v["text"], json!(text));
    assert!(cli::request(&args("apply /no/such/file.ron")).is_err());
    let bad = json!({"cmd": "apply", "text": "EffectDef(", "emitter": null});
    let Plan::Reply(v) = plan(
        &s,
        &Stats::default(),
        parse_request(&bad.to_string()).unwrap(),
    ) else {
        panic!()
    };
    assert_eq!(v["ok"], false);
    std::fs::remove_dir_all(dir).ok();
}

// spec: SFX-108
#[test]
fn the_camera_is_read_at_once_and_placed_as_an_action() {
    let s = state();
    let stats = Stats {
        camera: Some(CameraView {
            position: Vec3::new(1.0, 2.0, 3.0),
            look_at: Vec3::ZERO,
            fov: 45.0,
        }),
        ..Stats::default()
    };
    let v = reply(&s, &stats, "camera");
    assert_eq!(
        v["camera"],
        json!({"position": [1.0, 2.0, 3.0], "look_at": [0.0, 0.0, 0.0], "fov": 45.0})
    );
    let (got, after) = actions(&s, "camera --pos 6,2,-1 --look-at 0,0,-2 --fov 35");
    assert_eq!(
        got,
        [A::SetCamera(CameraPlace {
            position: Some([6.0, 2.0, -1.0]),
            look_at: Some([0.0, 0.0, -2.0]),
            fov: Some(35.0),
        })]
    );
    assert_eq!(after, After::Camera);
    error(&s, "camera --fov 0");
    assert!(cli::request(&args("camera --pos 1,2")).is_err());
    assert!(cli::request(&args("camera --fly")).is_err());
}

// spec: SFX-109
#[test]
fn a_screenshot_takes_the_viewport_and_a_crop() {
    let s = state();
    let v = cli::request(&args(
        "screenshot /tmp/x.png --viewport --crop 10,20,300,200",
    ))
    .unwrap();
    assert_eq!(v["viewport"], true);
    assert_eq!(v["crop"], json!([10, 20, 300, 200]));
    match plan(
        &s,
        &Stats::default(),
        parse_request(&v.to_string()).unwrap(),
    ) {
        Plan::Screenshot { viewport, crop, .. } => {
            assert_eq!((viewport, crop), (true, Some([10, 20, 300, 200])))
        }
        other => panic!("{other:?}"),
    }
    let plain = cli::request(&args("screenshot /tmp/x.png")).unwrap();
    assert_eq!(
        (plain["viewport"].clone(), plain["crop"].clone()),
        (json!(false), Value::Null)
    );
    error(&s, "screenshot /tmp/x.png --crop 0,0,0,10");
    assert!(cli::request(&args("screenshot /tmp/x.png --crop 1,2,3")).is_err());
    assert!(cli::request(&args("screenshot /tmp/x.png --crop 1.5,2,3,4")).is_err());
}

// spec: SFX-110
#[test]
fn status_lists_each_emitters_cost() {
    let s = state();
    let stats = Stats {
        emitters: vec![EmitterCost {
            name: "core".into(),
            enabled: true,
            live: 120,
            capacity: 512,
            draws: 1,
            overdraw: 0.123_456,
            cpu_us: Some(41.6),
        }],
        viewport: (1280, 720),
        ..Stats::default()
    };
    let v = reply(&s, &stats, "status");
    assert_eq!(v["viewport"], json!([1280, 720]));
    assert_eq!(
        v["emitters"][0],
        json!({"name": "core", "enabled": true, "particles": {"live": 120, "capacity": 512},
               "draws": 1, "overdraw": 0.123, "cpu_us": 42.0})
    );
}

// spec: SFX-104, SFX-105
#[test]
fn a_reply_says_which_texts_and_controls_changed() {
    let mut s = state();
    let before = snapshot(&s);
    try_update(
        &mut s,
        A::SetText {
            path: "glow.description".into(),
            text: "new".into(),
        },
    )
    .unwrap();
    let c = s.working.controls[0].clone();
    let mut longer = c.clone();
    longer.title = "Renamed title".into();
    try_update(
        &mut s,
        A::SetControl {
            name: c.name.clone(),
            control: longer,
        },
    )
    .unwrap();
    let changed = diff(&before, &snapshot(&s));
    assert_eq!(changed["text.glow.description"], "new");
    assert_eq!(
        changed[&format!("controls.{}", c.name)]["title"],
        "Renamed title"
    );
}

// spec: SFX-110
#[test]
fn the_overdraw_is_the_screen_the_quads_cover() {
    use bevy_simple_effects::simple_effects::glam::{Affine3A, Vec3 as V};
    use bevy_simple_effects::simple_effects::{
        Burst, EffectDef, EffectInstance, EmitterDef, Facing, Inputs, Shape,
    };
    use simple_effects_editor::cost::{View, overdraw};
    let emitter = |facing| {
        EmitterDef::new("e")
            .shape(Shape::Point)
            .rate(0.0)
            .speed(0.0, 0.0)
            .size(1.0)
            .lifetime(10.0, 0.0)
            .burst(Burst {
                time: 0.0,
                count: 4,
                repeat: None,
                ..Default::default()
            })
            .appearance("soft_glow", facing)
    };
    let def = EffectDef::new("t").emitter(emitter(Facing::Camera));
    let mut fx = EffectInstance::new(std::sync::Arc::new(def.clone()), 1);
    fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(fx.batches()[0].count, 4);
    // 10 units away, 90° on 100 × 100 pixels: a focal length of 50, a 5 × 5 quad each.
    let view = View {
        position: V::new(0.0, 0.0, 10.0),
        forward: V::NEG_Z,
        fov_y: std::f32::consts::FRAC_PI_2,
        size: (100, 100),
    };
    let o = overdraw(&fx.batches()[0], &def.emitters[0], &view);
    assert!((o - 4.0 * 25.0 / 10_000.0).abs() < 1e-6, "{o}");
    // Behind the camera: nothing; at its nose: at most a screen each.
    let behind = View {
        forward: V::Z,
        ..view
    };
    assert_eq!(overdraw(&fx.batches()[0], &def.emitters[0], &behind), 0.0);
    let close = View {
        position: V::new(0.0, 0.0, 0.06),
        ..view
    };
    assert!((overdraw(&fx.batches()[0], &def.emitters[0], &close) - 4.0).abs() < 1e-6);
    // A velocity-facing quad is `1 + stretch·|v|` long (here still: as a square).
    let streak = emitter(Facing::Velocity { stretch: 0.5 });
    assert!((overdraw(&fx.batches()[0], &streak, &view) - o).abs() < 1e-9);
}

// spec: SFX-225
#[test]
fn the_overdraw_leaves_a_cut_segment_out() {
    use bevy_simple_effects::simple_effects::glam::{Affine3A, Vec3 as V};
    use bevy_simple_effects::simple_effects::{
        BeamBranches, BeamJitter, EffectDef, EffectInstance, EmitterDef, Facing, Inputs, Strip,
    };
    use simple_effects_editor::cost::{View, overdraw};
    // A straight beam of 4 unit segments across the view (no amplitude), 10 units away, with
    // one branch of 2 segments standing off it.
    let mut e = EmitterDef::new("arc")
        .size(1.0)
        .capacity(16)
        .strip(Strip::Beam {
            to: V::new(4.0, 0.0, 0.0),
            segments: 4,
        })
        .beam_jitter(BeamJitter {
            amplitude: 0.0,
            flicker: 0.0,
            branches: BeamBranches {
                count: 1,
                length: 0.5,
                angle: 90.0,
                segments: 2,
                width: 1.0,
                brightness: 1.0,
            },
            ..BeamJitter::default()
        });
    e.appearance.facing = Facing::Ribbon { max_link: 0.0 };
    let def = EffectDef::new("t").emitter(e);
    let mut fx = EffectInstance::new(std::sync::Arc::new(def.clone()), 1);
    fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
    let batch = fx.batches()[0].clone();
    assert_eq!(batch.count, 5 + 3);
    let view = View {
        position: V::new(0.0, 0.0, 10.0),
        forward: V::NEG_Z,
        fov_y: std::f32::consts::FRAC_PI_2,
        size: (100, 100),
    };
    // The origin (the main line's last joint, row 4) carries the cut.
    let row =
        |b: &bevy_simple_effects::simple_effects::RenderBatch, i: usize| b.particle(i).to_vec();
    let origin = row(&batch, 4);
    assert_eq!(origin[origin.len() - 2], 1.0);
    let cut = overdraw(&batch, &def.emitters[0], &view);
    // Without the cut the estimate would count a band from the origin to the branch's tip
    // (row 5): the origin's 5 px side (a focal length of 50, 10 away) times the way in sizes.
    let mut joined = batch.clone();
    let stride = joined.layout().stride_floats();
    joined.data[4 * stride + stride - 2] = 0.0;
    let tip = row(&batch, 5);
    let way = V::new(tip[0], tip[1], tip[2]).length();
    assert!(way > 1.0, "{way}");
    let phantom = 25.0 * way / 10_000.0;
    let uncut = overdraw(&joined, &def.emitters[0], &view);
    assert!(
        (uncut - cut - phantom).abs() < 1e-6,
        "{uncut} {cut} {phantom}"
    );
    // The main line alone: four 5 × 5 px segments.
    let mut plain = def.emitters[0].clone();
    plain.beam_jitter = None;
    let mut fx = EffectInstance::new(
        std::sync::Arc::new(EffectDef::new("t").emitter(plain.clone())),
        1,
    );
    fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
    let straight = overdraw(&fx.batches()[0], &plain, &view);
    assert!(
        (straight - 4.0 * 25.0 / 10_000.0).abs() < 1e-6,
        "{straight}"
    );
    assert!(cut > straight);
}

// spec: SFX-105
#[test]
fn control_set_keeps_the_value_unless_the_range_or_default_changes() {
    // The control's value is the effect's look: a `set` of its texts or targets leaves it where
    // it is, as the windows' fields do; a new range, default or kind puts it at the default.
    let mut s = state();
    let c = s.working.controls[1].clone();
    let ControlKind::Slider { min, max, .. } = c.kind else {
        panic!("{c:?}")
    };
    let moved = min + (max - min) * 0.75;
    try_update(
        &mut s,
        A::SetParam {
            path: format!("control.{}", c.name),
            value: moved,
        },
    )
    .unwrap();
    let value = |kind: ControlKind| match kind {
        ControlKind::Slider { value, .. } => value,
        ControlKind::Color { .. } => panic!(),
    };
    let current = value(s.working.controls[1].kind);
    assert_ne!(current, value(c.kind), "moved");
    for line in [
        format!("control set {} --title Longer", c.name),
        format!(
            "control set {} --target {} --scale 3",
            c.name, c.targets[0].path
        ),
    ] {
        let (got, _) = actions(&s, &line);
        let [A::SetControl { control, .. }] = got.as_slice() else {
            panic!("{got:?}")
        };
        assert_eq!(value(control.kind), current, "{line}");
    }
    let (got, _) = actions(&s, &format!("control set {} --default {}", c.name, min));
    let [A::SetControl { control, .. }] = got.as_slice() else {
        panic!("{got:?}")
    };
    assert_eq!(value(control.kind), min, "a new default: at it");
}

// spec: SFX-108
#[test]
fn a_camera_placed_at_the_point_it_keeps_looking_at_is_refused() {
    // Each part left out stays: a position on the kept target, or a target on the kept
    // position, would look at its own position (the shell could not place it).
    let s = state();
    let stats = Stats {
        camera: Some(CameraView {
            position: Vec3::new(1.0, 2.0, 3.0),
            look_at: Vec3::ZERO,
            fov: 45.0,
        }),
        ..Stats::default()
    };
    for line in ["camera --pos 0,0,0", "camera --look-at 1,2,3"] {
        let v = reply(&s, &stats, line);
        assert_eq!(v["ok"], false, "{line}: {v}");
        assert!(v["error"].as_str().unwrap().contains("own position"), "{v}");
    }
    // Both moved together is fine.
    match plan(&s, &stats, request("camera --pos 0,0,0 --look-at 0,0,-1")) {
        Plan::Apply { .. } => {}
        other => panic!("{other:?}"),
    }
}

// spec: SFX-103
#[test]
fn emitter_commands_refuse_extra_arguments() {
    // A word too many is a mistake, not a part to drop: `emitter remove a b` removes nothing.
    for line in [
        "emitter remove glow core",
        "emitter add puff smoke",
        "emitter rename glow halo extra",
        "emitter move glow 0 1",
        "emitter duplicate glow halo extra",
        "emitter glow off now",
    ] {
        assert!(cli::request(&args(line)).is_err(), "{line}");
    }
    assert!(cli::request(&args("emitter duplicate glow")).is_ok());
    assert!(cli::request(&args("emitter move glow 0")).is_ok());
}

// spec: SFX-271, SFX-272
#[test]
fn a_whole_control_sets_a_bursts_count() {
    let mut s = state();
    // A burst on `core`, then a whole slider setting its count.
    try_update(
        &mut s,
        A::SetParam {
            path: "core.bursts".into(),
            value: 1.0,
        },
    )
    .unwrap();
    let line = "control add count --range 0,32 --default 14.4 --whole true \
                --target core.bursts[0].count --map set";
    let (got, _) = actions(&s, line);
    let [A::AddControl(c)] = got.as_slice() else {
        panic!("{got:?}")
    };
    assert!(c.whole);
    assert_eq!(
        c.kind,
        ControlKind::Slider {
            min: 0.0,
            max: 32.0,
            default: 14.0,
            value: 14.0
        },
        "turned on, its numbers are rounded"
    );
    for a in got {
        try_update(&mut s, a).unwrap();
    }
    // The value is held whole; the running definition fires that many.
    try_update(
        &mut s,
        A::SetParam {
            path: "control.count".into(),
            value: 5.6,
        },
    )
    .unwrap();
    assert_eq!(param::get(&s.working, "control.count"), Some(6.0));
    let run = bevy_simple_effects::simple_effects::quick::bake(&s.working).def;
    assert_eq!(run.emitters[0].bursts[0].count, 6);
    // Turned off again, then a fraction is kept.
    let (got, _) = actions(&s, "control set count --whole false");
    let [A::SetControl { control, .. }] = got.as_slice() else {
        panic!("{got:?}")
    };
    assert!(!control.whole);
    // A capacity is no target; `--whole` takes true or false.
    error(
        &s,
        "control add cap --range 1,64 --default 8 --target core.capacity --map set",
    );
    assert!(cli::request(&args("control add x --whole maybe --target core.speed")).is_err());
}

// spec: SFX-277, SFX-273
#[test]
fn control_add_and_set_give_a_control_its_spread() {
    use bevy_simple_effects::simple_effects::Vary;
    let mut s = state();
    // A slider with a spread.
    let (got, _) = actions(
        &s,
        "control add size --range 0.25,4 --default 1 --vary 0.3 --target core.quick.size",
    );
    let [A::AddControl(c)] = got.as_slice() else {
        panic!("{got:?}")
    };
    assert_eq!(c.vary, Vary::amount(0.3));
    for a in got {
        try_update(&mut s, a).unwrap();
    }
    assert_eq!(param::get(&s.working, "control.size.vary"), Some(0.3));
    // A colour's hue and saturation, set on the flame's colour; the rest of it stays.
    let before = s.working.controls[0].clone();
    let (got, _) = actions(&s, "control set color --vary-hue 12 --vary-saturation 0.2");
    let [A::SetControl { control, .. }] = got.as_slice() else {
        panic!("{got:?}")
    };
    assert_eq!(control.vary, Vary::color(12.0, 0.2));
    assert_eq!(control.kind, before.kind);
    assert_eq!(control.targets, before.targets);
    for a in got {
        try_update(&mut s, a).unwrap();
    }
    // The replies list it.
    let q = reply(&s, &Stats::default(), "quick");
    let color = q["controls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "color")
        .unwrap()
        .clone();
    assert_eq!(color["vary"]["hue"], 12.0);
    assert_eq!(color["vary"]["saturation"], 0.2);
    assert_eq!(color["vary"]["amount"], 0.0);
    // A spread of the other kind, or out of bounds: refused, nothing changed.
    for line in [
        "control set color --vary 0.5",
        "control set size --vary-hue 10",
        "control set size --vary 9",
        "control set size --vary -1",
        "control set color --vary-hue 200",
        "control set color --vary-saturation 2",
    ] {
        let why = error(&s, line);
        assert!(why.contains(".vary"), "{line}: {why}");
    }
    // A new kind drops the old kind's spread.
    let (got, _) = actions(
        &s,
        "control set size --kind color --remove-target core.quick.size --target core.quick.color",
    );
    let [A::SetControl { control, .. }] = got.as_slice() else {
        panic!("{got:?}")
    };
    assert!(control.vary.is_none());
    // Not a number: refused on the command line.
    assert!(cli::request(&args("control set size --vary lots")).is_err());
}

// spec: SFX-330
#[test]
fn style_shows_the_familys_other_version() {
    use bevy_simple_effects::simple_effects::{EmitterDef, Style};
    let effect = |name: &str| EffectDef::new(name).emitter(EmitterDef::new("e").rate(10.0));
    let mut lib = BTreeMap::new();
    lib.insert("shield".to_string(), effect("shield"));
    lib.insert(
        "shield_shader".to_string(),
        effect("shield_shader")
            .style(Style::Shader)
            .family("shield"),
    );
    lib.insert("lone".to_string(), effect("lone"));
    let mut s = EditorState::new(&EditorConfig::default(), lib);
    let at = |s: &EditorState, n: &str| s.names.iter().position(|m| m == n).unwrap();
    let i = at(&s, "shield");
    try_update(&mut s, A::SelectEffect(i)).unwrap();
    // From the particles version to the shader one, and back from it.
    let (got, after) = actions(&s, "style shader");
    assert_eq!(
        (got, after),
        (
            vec![A::SelectEffect(at(&s, "shield_shader"))],
            After::Changed
        )
    );
    assert_eq!(
        actions(&s, "style particles").0,
        [A::SelectEffect(at(&s, "shield"))]
    );
    let i = at(&s, "shield_shader");
    try_update(&mut s, A::SelectEffect(i)).unwrap();
    assert_eq!(
        actions(&s, "style particles").0,
        [A::SelectEffect(at(&s, "shield"))]
    );
    // A lone effect has no shader version: refused with what it has.
    let i = at(&s, "lone");
    try_update(&mut s, A::SelectEffect(i)).unwrap();
    let e = error(&s, "style shader");
    assert!(
        e.contains("no shader version") && e.contains("particles (lone)"),
        "{e}"
    );
    assert!(error(&s, "style volume").contains("no style `volume`"));
    // The effects list names each one's style and family.
    let v = reply(&s, &Stats::default(), "effects");
    let entry = |n: &str| {
        v["effects"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == n)
            .unwrap()
            .clone()
    };
    assert_eq!(entry("shield_shader")["style"], "shader");
    assert_eq!(entry("shield_shader")["family"], "shield");
    assert_eq!(entry("lone")["style"], "particles");
    assert_eq!(entry("lone")["family"], "lone");
    // The family is a text of the effect, without spaces around it.
    let (got, _) = actions(&s, "text effect.family shield");
    assert_eq!(
        got,
        [A::SetText {
            path: "effect.family".into(),
            text: "shield".into()
        }]
    );
    let mut t = s.clone();
    assert!(
        try_update(
            &mut t,
            A::SetText {
                path: "effect.family".into(),
                text: " shield".into()
            }
        )
        .is_err()
    );
    try_update(
        &mut t,
        A::SetText {
            path: "effect.family".into(),
            text: "shield".into(),
        },
    )
    .unwrap();
    assert_eq!(t.working.family, "shield");
}

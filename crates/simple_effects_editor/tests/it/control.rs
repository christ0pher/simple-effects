//! The control protocol as pure functions, and the `ctl` command line's requests (spec
//! simple_effects.md SFX-037..SFX-039).

use bevy_simple_effects::effects::thruster_flame;
use serde_json::{Value, json};
use simple_effects_editor::config::EditorConfig;
use simple_effects_editor::control::cli;
use simple_effects_editor::control::protocol::{
    ACTION_FORMS, After, Plan, Request, Source, Stats, WatchSource, diff, event, parse_request,
    plan, plan_set, plan_view, reply_after, snapshot,
};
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

fn reply(p: Plan) -> Value {
    match p {
        Plan::Reply(v) => v,
        other => panic!("not a reply: {other:?}"),
    }
}

// spec: SFX-037
#[test]
fn requests_parse_from_their_json_lines() {
    assert_eq!(parse_request(r#"{"cmd":"status"}"#), Ok(Request::Status));
    assert_eq!(
        parse_request(r#"{"cmd":"step"}"#),
        Ok(Request::Step { frames: 1 })
    );
    assert_eq!(
        parse_request(r#"{"cmd":"watch","source":"user","count":3}"#),
        Ok(Request::Watch {
            source: WatchSource::User,
            count: Some(3)
        })
    );
    assert!(parse_request(r#"{"cmd":"fly"}"#).is_err());
    assert!(parse_request("not json").is_err());
}

// spec: SFX-037
#[test]
fn read_only_requests_reply_at_once() {
    let s = state();
    let stats = Stats {
        frame: 7,
        fps: Some(59.5),
        live: 120,
        capacity: 768,
        draws: 2,
        effects: 1,
        age: 1.5,
        lights: Vec::new(),
        ..Stats::default()
    };
    let v = reply(plan(&s, &stats, Request::Status));
    assert_eq!(v["ok"], true);
    assert_eq!(v["effect"], "thruster_flame");
    assert_eq!(v["fps"]["target"], "60");
    assert_eq!(v["fps"]["measured"], 59.5);
    assert_eq!(v["particles"]["live"], 120);
    assert_eq!(v["undo"], 0);
    let v = reply(plan(
        &s,
        &stats,
        Request::Params {
            emitter: Some("core".into()),
            filter: Some("rate".into()),
        },
    ));
    let list = v["params"].as_array().unwrap();
    assert!(!list.is_empty());
    for p in list {
        assert!(p["path"].as_str().unwrap().starts_with("core."));
        assert!(!p["description"].as_str().unwrap().is_empty());
        assert_eq!(p["emitter"], "core");
    }
    let kind = list.iter().find(|p| p["path"] == "core.rate.kind").unwrap();
    assert_eq!(kind["kind"], "choice");
    assert_eq!(kind["choice"], "curve");
    assert_eq!(kind["allowed"], json!(["const", "curve", "curve2"]));
    let v = reply(plan(
        &s,
        &stats,
        Request::Get {
            paths: vec!["core.rate.keys[1].value".into(), "glow.blend".into()],
        },
    ));
    assert_eq!(v["values"]["core.rate.keys[1].value"], 900.0);
    assert_eq!(v["choices"]["glow.blend"], "add");
    let v = reply(plan(
        &s,
        &stats,
        Request::Get {
            paths: vec!["core.nope".into()],
        },
    ));
    assert_eq!(v["ok"], false);
    let v = reply(plan(&s, &stats, Request::View { set: vec![] }));
    assert!(
        v["view"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["key"] == "fps")
    );
    let v = reply(plan(&s, &stats, Request::Effects));
    assert!(
        v["effects"][0]["description"]
            .as_str()
            .unwrap()
            .contains("engine flame")
    );
}

// spec: SFX-038
#[test]
fn set_is_all_or_none_and_takes_names() {
    let s = state();
    let ok = plan_set(
        &s,
        &[
            ("core.speed_jitter".into(), json!(0.4)),
            ("glow.blend".into(), json!("alpha")),
            ("lights[0].spread.reach".into(), json!("off")),
        ],
    )
    .unwrap();
    assert_eq!(
        ok,
        vec![
            A::SetParam {
                path: "core.speed_jitter".into(),
                value: 0.4
            },
            A::SetParam {
                path: "glow.blend".into(),
                value: 2.0
            },
            A::SetParam {
                path: "lights[0].spread.reach".into(),
                value: 0.0
            },
        ]
    );
    // A later pair sees the earlier ones: a curve made a constant has a constant value.
    assert!(
        plan_set(
            &s,
            &[
                ("core.rate.kind".into(), json!("const")),
                ("core.rate".into(), json!(300)),
            ]
        )
        .is_ok()
    );
    for bad in [
        vec![
            ("core.speed_jitter".into(), json!(0.4)),
            ("core.nope".into(), json!(1)),
        ],
        vec![("glow.blend".into(), json!("sepia"))],
        vec![("core.speed".into(), json!("fast"))],
        vec![],
    ] {
        assert!(plan_set(&s, &bad).is_err(), "{bad:?}");
    }
}

// spec: SFX-038
#[test]
fn view_settings_are_checked_then_grouped() {
    let s = state();
    let actions = plan_view(
        &s,
        &[
            ("scene".into(), json!("pbr")),
            ("bloom".into(), json!("off")),
            ("exposure".into(), json!(11)),
            ("probe_resolution".into(), json!(256)),
            ("fps".into(), json!("120")),
        ],
    )
    .unwrap();
    assert!(matches!(actions[0], A::SetScene(_)));
    assert!(actions.iter().any(|a| matches!(a, A::SetFps(_))));
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, A::SetRender(r) if !r.bloom && r.exposure == 11.0))
    );
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, A::SetProbe(p) if p.resolution == 256))
    );
    for bad in [
        ("scene", json!("moon")),
        ("probe_resolution", json!(100)),
        ("copies", json!(0)),
        ("background", json!("1,2")),
        ("nope", json!(1)),
        ("exposure", json!("NaN")),
    ] {
        assert!(
            plan_view(&s, &[(bad.0.into(), bad.1.clone())]).is_err(),
            "{bad:?}"
        );
    }
}

// spec: SFX-037, SFX-039
#[test]
fn a_reply_after_actions_names_what_changed() {
    let mut s = state();
    let before = snapshot(&s);
    let Plan::Apply { actions, after } = plan(
        &s,
        &Stats::default(),
        Request::Set {
            values: vec![("core.speed_jitter".into(), json!(0.4))],
        },
    ) else {
        panic!()
    };
    for a in actions {
        update(&mut s, a);
    }
    let v = reply_after(&before, &s, &after, None);
    assert_eq!(v["ok"], true);
    assert!((v["changed"]["core.speed_jitter"].as_f64().unwrap() - 0.4).abs() < 1e-6);
    assert_eq!(v["changed"]["dirty"], true);
    assert!(v["values"]["core.speed_jitter"].is_number());
    assert_eq!(v["changed"].as_object().unwrap().len(), 2);
    assert_eq!(
        reply_after(&before, &s, &After::Changed, Some("no".into()))["ok"],
        false
    );
    // A structural change removes parameters: they are listed as null.
    let before = snapshot(&s);
    update(
        &mut s,
        A::SetParam {
            path: "core.rate.kind".into(),
            value: 0.0,
        },
    );
    let d = diff(&before, &snapshot(&s));
    assert_eq!(d["core.rate.keys[0].value"], Value::Null);
    assert!(d["core.rate"].is_number());
    // A watch event carries the frame, source, action and changes.
    let e = event(9, Source::Agent, &A::Restart, d);
    assert_eq!(e["event"], "action");
    assert_eq!(e["source"], "agent");
    assert_eq!(e["action"], "restart");
    assert_eq!(e["frame"], 9);
}

// spec: SFX-037
#[test]
fn curve_requests_edit_by_path_without_the_selection() {
    let s = state();
    let Plan::Apply { actions, .. } = plan(
        &s,
        &Stats::default(),
        parse_request(
            r#"{"cmd":"curve","path":"core.rate","edit":{"op":"add","t":0.5,"value":[400.0]}}"#,
        )
        .unwrap(),
    ) else {
        panic!()
    };
    let mut s2 = s.clone();
    for a in actions {
        update(&mut s2, a);
    }
    assert_eq!(
        s2.curve.path, s.curve.path,
        "the curve editor's selection stays"
    );
    let v = reply(plan(
        &s2,
        &Stats::default(),
        parse_request(r#"{"cmd":"curve","path":"core.rate","edit":{"op":"get"}}"#).unwrap(),
    ));
    let keys = v["curve"]["keys"].as_array().unwrap();
    assert_eq!(keys.len(), 3);
    assert_eq!(keys[1]["t"], 0.5);
    assert_eq!(keys[1]["value"], json!([400.0]));
    // Refused at once: a constant has no keys, and a bad mode.
    let mut c = s.clone();
    update(
        &mut c,
        A::SetParam {
            path: "core.speed_jitter".into(),
            value: 0.1,
        },
    );
    for bad in [
        r#"{"cmd":"curve","path":"core.offset","edit":{"op":"add","t":0.5}}"#,
        r#"{"cmd":"curve","path":"core.rate","edit":{"op":"interp","key":0,"mode":"wobbly"}}"#,
        r#"{"cmd":"curve","path":"core.rate","edit":{"op":"remove","key":9}}"#,
    ] {
        let p = plan(&c, &Stats::default(), parse_request(bad).unwrap());
        assert!(
            matches!(&p, Plan::Reply(v) if v["ok"] == false),
            "{bad}: {p:?}"
        );
    }
    let mut d = s.clone();
    let fx = update(
        &mut d,
        A::EditCurve {
            path: "core.rate".into(),
            inner: 0,
            edit: CurveEdit::Remove { key: 0 },
        },
    );
    assert!(!fx.is_empty() && d.refused.is_none());
}

// spec: SFX-037
#[test]
fn every_action_form_of_the_schema_parses() {
    for (form, _) in ACTION_FORMS {
        let a: Result<A, _> = serde_json::from_str(form);
        assert!(a.is_ok(), "{form}: {a:?}");
        // And writes back as JSON that reads as the same action.
        let a = a.unwrap();
        let back: A = serde_json::from_value(serde_json::to_value(&a).unwrap()).unwrap();
        assert_eq!(back, a, "{form}");
    }
    let s = state();
    let p = plan(
        &s,
        &Stats::default(),
        parse_request(r#"{"cmd":"act","action":{"set_intensity":0.25}}"#).unwrap(),
    );
    assert_eq!(
        p,
        Plan::Apply {
            actions: vec![A::SetIntensity(0.25)],
            after: After::Changed
        }
    );
    for bad in [
        r#"{"cmd":"act","action":{"fly":1}}"#,
        r#"{"cmd":"act","action":{"wrote":{"Ok":[]}}}"#,
        r#"{"cmd":"act","action":{"set_param":{"path":"x.y","value":1.0}}}"#,
    ] {
        let p = plan(&s, &Stats::default(), parse_request(bad).unwrap());
        assert!(matches!(&p, Plan::Reply(v) if v["ok"] == false), "{bad}");
    }
}

// spec: SFX-038, SFX-085
#[test]
fn the_command_line_builds_the_requests() {
    let r = |s: &str| cli::request(&args(s)).unwrap();
    assert_eq!(r("status"), json!({"cmd": "status"}));
    assert_eq!(
        r("set core.rate.kind=curve2 core.speed_jitter=0.3"),
        json!({"cmd": "set", "values": [["core.rate.kind", "curve2"], ["core.speed_jitter", 0.3]]})
    );
    assert_eq!(
        r("params --emitter glow --filter size"),
        json!({"cmd": "params", "emitter": "glow", "filter": "size"})
    );
    assert_eq!(
        r("curve core.color --inner 1 move 2 0.5 1,0.5,0.2,1"),
        json!({"cmd": "curve", "path": "core.color", "inner": 1,
               "edit": {"op": "move", "key": 2, "t": 0.5, "value": [1.0, 0.5, 0.2, 1.0]}})
    );
    assert_eq!(
        r("curve core.rate interp 0 smooth"),
        json!({"cmd": "curve", "path": "core.rate", "inner": null, "edit": {"op": "interp", "key": 0, "mode": "smooth"}})
    );
    assert_eq!(
        r("curve core.rate"),
        json!({"cmd": "curve", "path": "core.rate", "inner": null, "edit": {"op": "get"}})
    );
    assert_eq!(
        r("view scene=pbr fps=30"),
        json!({"cmd": "view", "set": [["scene", "pbr"], ["fps", 30.0]]})
    );
    assert_eq!(r("view"), json!({"cmd": "view", "set": []}));
    assert_eq!(r("step 10"), json!({"cmd": "step", "frames": 10}));
    assert_eq!(
        r("intensity 0.5"),
        json!({"cmd": "intensity", "value": 0.5})
    );
    assert_eq!(
        r("watch --source user --count 2"),
        json!({"cmd": "watch", "source": "user", "count": 2})
    );
    let load = r("load fx.ron");
    assert!(std::path::Path::new(load["file"].as_str().unwrap()).is_absolute());
    assert_eq!(
        cli::request(&["act".into(), r#"{"set_lod":0.5}"#.into()]).unwrap(),
        json!({"cmd": "act", "action": {"set_lod": 0.5}})
    );
    for bad in [
        "",
        "fly",
        "set nope",
        "status extra",
        "step x",
        "curve p wobble",
        "intensity",
    ] {
        assert!(cli::request(&args(bad)).is_err(), "{bad}");
    }
    // Every request the command line makes parses on the server.
    for line in [
        "status",
        "effects",
        "select thruster_flame",
        "params",
        "get core.rate",
        "set core.rate=3",
        "curve core.rate add 0.5",
        "view fps=60",
        "intensity 1",
        "lod 1",
        "restart",
        "pause",
        "resume",
        "step",
        "export --dir out",
        "load a.ron",
        "undo",
        "redo",
        "revert",
        "screenshot a.png",
        "schema",
        "watch",
        "quit",
    ] {
        let v = cli::request(&args(line)).unwrap();
        assert!(parse_request(&v.to_string()).is_ok(), "{line}: {v}");
    }
}

// spec: SFX-048
#[test]
fn the_light_overlay_is_a_view_key_and_lights_are_listed() {
    let s = state();
    let v = reply(plan(&s, &Stats::default(), Request::View { set: vec![] }));
    let entry = v["view"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["key"] == "light_debug")
        .unwrap()
        .clone();
    assert_eq!(entry["value"], "off");
    assert_eq!(
        plan_view(&s, &[("light_debug".into(), json!("on"))]).unwrap(),
        vec![A::SetLightDebug(true)]
    );
    assert!(plan_view(&s, &[("light_debug".into(), json!("maybe"))]).is_err());
    let mut on = s.clone();
    update(&mut on, A::SetLightDebug(true));
    assert_eq!(
        diff(&snapshot(&s), &snapshot(&on))["view.light_debug"],
        "on"
    );
    // Status counts the lights; `lights` lists each sample with its layer and kind.
    let v = reply(plan(&s, &Stats::default(), Request::Status));
    assert_eq!(v["lights"]["count"], 5);
    assert_eq!(v["lights"]["budget"], 32);
    let fx = {
        use bevy_simple_effects::simple_effects::{EffectInstance, Inputs, glam::Affine3A};
        let mut fx = EffectInstance::new(std::sync::Arc::new(s.working.clone()), 0);
        for _ in 0..10 {
            fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
        }
        fx
    };
    let stats = Stats {
        lights: fx.lights().to_vec(),
        ..Stats::default()
    };
    let v = reply(plan(
        &s,
        &stats,
        parse_request(r#"{"cmd":"lights"}"#).unwrap(),
    ));
    assert_eq!(v["count"], 5);
    let lights = v["lights"].as_array().unwrap();
    assert_eq!(lights[0]["kind"], "spot");
    assert_eq!(lights[0]["layer"], 0);
    assert!(lights[0]["spot"]["outer"].as_f64().unwrap() > 0.5);
    assert_eq!(lights[4]["kind"], "point");
    assert_eq!(lights[4]["layer"], 1);
    assert_eq!(lights[4]["position"].as_array().unwrap().len(), 3);
    assert_eq!(
        cli::request(&args("lights")).unwrap(),
        json!({"cmd": "lights"})
    );
}

// spec: SFX-037
#[test]
fn a_request_line_is_bounded() {
    use simple_effects_editor::control::server::{Line, read_line};
    let long = "x".repeat(40);
    let text = format!("{long}\r\nshort\nlast");
    let mut r = std::io::BufReader::with_capacity(7, text.as_bytes());
    assert_eq!(read_line(&mut r, 16).unwrap(), Some(Line::TooLong));
    assert_eq!(
        read_line(&mut r, 16).unwrap(),
        Some(Line::Text("short".into()))
    );
    assert_eq!(
        read_line(&mut r, 16).unwrap(),
        Some(Line::Text("last".into()))
    );
    assert_eq!(read_line(&mut r, 16).unwrap(), None);
    // Exactly the limit, with a CRLF: kept.
    let exact = format!("{}\r\n", "y".repeat(16));
    let mut r = std::io::BufReader::new(exact.as_bytes());
    assert_eq!(
        read_line(&mut r, 16).unwrap(),
        Some(Line::Text("y".repeat(16)))
    );
}

// spec: SFX-038
#[test]
fn a_reply_line_is_bounded_and_a_longer_one_is_not_read_to_its_end() {
    use simple_effects_editor::control::server::Line;
    use std::io::{BufReader, Read};
    // Lines within the limit, with either line end and without one at the stream's end.
    let text = format!("{}\r\n{}\nlast", "y".repeat(16), "z".repeat(15));
    let mut r = BufReader::with_capacity(7, text.as_bytes());
    for line in ["y".repeat(16), "z".repeat(15), "last".to_string()] {
        assert_eq!(cli::reply_line(&mut r, 16).unwrap(), Some(Line::Text(line)));
    }
    assert_eq!(cli::reply_line(&mut r, 16).unwrap(), None);
    // A line that does not end: refused once the limit's bytes and a line end's two have
    // come, without a read for more (which may never come).
    struct NotRead;
    impl Read for NotRead {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            panic!("a read past the limit's bytes and a line end's two");
        }
    }
    let unending = std::io::repeat(b'x').take(18).chain(NotRead);
    let mut r = BufReader::with_capacity(7, unending);
    assert_eq!(cli::reply_line(&mut r, 16).unwrap(), Some(Line::TooLong));
    // One byte over with its line end, and much more: refused, and of the stream only the
    // limit's bytes and a line end's two were taken.
    for over in [
        format!("{}\nnext\n", "x".repeat(17)),
        format!("{}\nnext\n", "x".repeat(40)),
    ] {
        let mut r = BufReader::with_capacity(7, over.as_bytes());
        assert_eq!(cli::reply_line(&mut r, 16).unwrap(), Some(Line::TooLong));
        let mut rest = String::new();
        r.read_to_string(&mut rest).unwrap();
        assert_eq!(rest, over[18..]);
    }
    // The limit is a constant of its own, not the server's for requests, and the message
    // names it in bytes.
    assert_eq!(cli::MAX_REPLY_LINE, 64 << 20);
    let said = cli::too_long(cli::MAX_REPLY_LINE);
    assert!(said.contains("longer than 67108864 bytes"), "{said}");
    assert!(said.contains("MAX_REPLY_LINE"), "{said}");
}

/// Every shipped preset, by name.
fn presets() -> BTreeMap<String, bevy_simple_effects::simple_effects::EffectDef> {
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(bevy_simple_effects::effects::DIR).unwrap() {
        let path = entry.unwrap().path();
        if !path.to_string_lossy().ends_with(".effect.ron") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let def = bevy_simple_effects::simple_effects::io::from_ron(&text)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        found.insert(def.name.clone(), def);
    }
    found
}

/// The longest line of those noted, with what it was.
#[derive(Default)]
struct Longest(usize, String);

impl Longest {
    fn note(&mut self, what: impl FnOnce() -> String, line: &Value) {
        let bytes = line.to_string().len();
        if bytes > self.0 {
            *self = Longest(bytes, what());
        }
    }
}

// spec: SFX-038
#[test]
fn the_editors_longest_replies_are_far_below_the_command_lines_limit() {
    use bevy_simple_effects::simple_effects::{EffectInstance, Inputs, glam::Affine3A};
    let library = presets();
    assert!(library.len() > 7, "the shipped presets: {}", library.len());
    let mut s = EditorState::new(&EditorConfig::default(), library);
    let none = Stats::default();
    // The replies whose length no count of the caller's sets.
    let mut reply_line = Longest::default();
    // Every particle of a preset, four seconds after its start.
    let mut particle_list = Longest::default();
    for (what, request) in [
        ("schema", Request::Schema),
        ("effects", Request::Effects),
        ("list", Request::List),
    ] {
        reply_line.note(|| what.to_string(), &reply(plan(&s, &none, request)));
    }
    for i in 0..s.names.len() {
        let name = s.names[i].clone();
        // Showing it: the reply and the watch line, each with every parameter that changed.
        let before = snapshot(&s);
        update(&mut s, A::SelectEffect(i));
        assert_eq!(s.working.name, name);
        let changed = diff(&before, &snapshot(&s));
        reply_line.note(
            || format!("select {name}"),
            &reply_after(&before, &s, &After::Changed, None),
        );
        reply_line.note(
            || format!("the watch line of select {name}"),
            &event(
                u64::MAX,
                Source::Agent,
                &A::SelectEffect(i),
                changed.clone(),
            ),
        );
        let ron = reply(plan(&s, &none, Request::Ron { emitter: None }));
        // Applying it as text: the watch line holds the text and the changes.
        let apply = A::ApplyRon {
            emitter: None,
            text: ron["ron"].as_str().unwrap().to_string(),
        };
        reply_line.note(
            || format!("the watch line of apply ({name})"),
            &event(u64::MAX, Source::Agent, &apply, changed),
        );
        reply_line.note(|| format!("get --ron ({name})"), &ron);

        let mut fx = EffectInstance::new(std::sync::Arc::new(s.working.clone()), 0);
        for _ in 0..240 {
            fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
        }
        let stats = Stats {
            batches: fx.batches().to_vec(),
            lights: fx.lights().to_vec(),
            frame: u64::MAX,
            age: fx.age(),
            ..Stats::default()
        };
        for (what, request) in [
            (
                "params",
                Request::Params {
                    emitter: None,
                    filter: None,
                },
            ),
            ("quick", Request::Quick),
            ("status", Request::Status),
            ("lights", Request::Lights),
            (
                "text effect.description",
                Request::Text {
                    path: "effect.description".into(),
                    text: None,
                },
            ),
            (
                "particles",
                parse_request(r#"{"cmd":"particles"}"#).unwrap(),
            ),
        ] {
            reply_line.note(
                || format!("{what} ({name})"),
                &reply(plan(&s, &stats, request)),
            );
        }
        particle_list.note(
            || format!("particles --limit 1000000000 ({name})"),
            &reply(plan(
                &s,
                &stats,
                parse_request(r#"{"cmd":"particles","limit":1000000000}"#).unwrap(),
            )),
        );
    }
    let Longest(reply_bytes, reply_of) = reply_line;
    let Longest(list_bytes, list_of) = particle_list;
    println!("the longest reply line: {reply_bytes} bytes, {reply_of}");
    println!("the longest whole particle list: {list_bytes} bytes, {list_of}");
    // They are real replies: a preset's parameters, a list of thousands of particles.
    assert!(reply_bytes > 100_000, "{reply_of}: {reply_bytes}");
    assert!(list_bytes > 100_000, "{list_of}: {list_bytes}");
    assert!(
        reply_bytes * 16 <= cli::MAX_REPLY_LINE,
        "{reply_of} is {reply_bytes} bytes: more than a sixteenth of ctl's limit of {} bytes \
         (cli::MAX_REPLY_LINE); a reply that grows needs a higher limit before it reaches it",
        cli::MAX_REPLY_LINE
    );
    assert!(
        list_bytes * 8 <= cli::MAX_REPLY_LINE,
        "{list_of} is {list_bytes} bytes: more than an eighth of ctl's limit of {} bytes \
         (cli::MAX_REPLY_LINE)",
        cli::MAX_REPLY_LINE
    );
}

/// The probe's turns and its burst refresh through `view`: set, listed with their allowed
/// values, set back; the toggle action's form reads (SFX-101).
// spec: SFX-101
#[test]
fn the_probes_burst_refresh_round_trips_through_view() {
    let mut s = state();
    let listed = |s: &EditorState, key: &str| {
        let v = reply(plan(s, &Stats::default(), Request::View { set: vec![] }));
        v["view"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["key"] == key)
            .cloned()
            .unwrap_or_else(|| panic!("{key} listed"))
    };
    assert_eq!(listed(&s, "probe_refresh_on_burst")["value"], "on");
    assert_eq!(listed(&s, "probe_every")["value"], 3);
    assert!(
        listed(&s, "probe_refresh_on_burst")["allowed"]
            .as_str()
            .unwrap()
            .starts_with("on|off")
    );
    for (value, every, want) in [(json!("off"), 2, false), (json!(true), 5, true)] {
        let actions = plan_view(
            &s,
            &[
                ("probe_refresh_on_burst".into(), value.clone()),
                ("probe_every".into(), json!(every)),
            ],
        )
        .unwrap();
        assert!(
            matches!(&actions[..], [A::SetProbe(p)] if p.refresh_on_burst == want && p.every_n_frames == every),
            "{value}: {actions:?}"
        );
        for a in actions {
            update(&mut s, a);
        }
        assert_eq!(
            listed(&s, "probe_refresh_on_burst")["value"],
            if want { "on" } else { "off" }
        );
        assert_eq!(listed(&s, "probe_every")["value"], every);
    }
    assert!(plan_view(&s, &[("probe_refresh_on_burst".into(), json!("maybe"))]).is_err());
    let a: A = serde_json::from_str(r#""toggle_probe_refresh_on_burst""#).unwrap();
    assert_eq!(a, A::ToggleProbeRefreshOnBurst);
    assert!(
        ACTION_FORMS
            .iter()
            .any(|(form, _)| *form == r#""toggle_probe_refresh_on_burst""#)
    );
}

// spec: SFX-137
#[test]
fn particles_are_listed_sorted_and_paged_per_emitter() {
    use bevy_simple_effects::simple_effects::{EffectInstance, Inputs, glam::Affine3A};
    use simple_effects_editor::particles::{Sort, sorted};
    let s = state();
    let mut fx = EffectInstance::new(std::sync::Arc::new(s.working.clone()), 0);
    for _ in 0..30 {
        fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
    }
    let stats = Stats {
        batches: fx.batches().to_vec(),
        frame: 31,
        age: fx.age(),
        ..Stats::default()
    };
    let first = s.working.emitters[0].name.clone();
    let live = fx.batches()[0].count as usize;
    assert!(live > 5, "{live}");
    let v = reply(plan(
        &s,
        &stats,
        parse_request(&format!(
            r#"{{"cmd":"particles","emitter":"{first}","sort":"age","descending":true,"offset":1,"limit":3}}"#
        ))
        .unwrap(),
    ));
    assert_eq!(v["ok"], true);
    assert_eq!(v["frame"], 31);
    let e = &v["emitters"].as_array().unwrap()[0];
    assert_eq!(e["emitter"], first.as_str());
    assert_eq!(e["live"], live);
    assert_eq!(
        (e["offset"].clone(), e["shown"].clone()),
        (json!(1), json!(3))
    );
    let rows = sorted(
        fx.batches()[0].rows(),
        &Sort {
            column: "age".into(),
            descending: true,
        },
    )
    .unwrap();
    let ages: Vec<f64> = e["particles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["age"].as_f64().unwrap())
        .collect();
    let want: Vec<f64> = rows[1..4]
        .iter()
        .map(|r| ((r.age as f64) * 1e5).round() / 1e5)
        .collect();
    assert_eq!(ages, want);
    let p = &e["particles"][0];
    for k in [
        "position", "velocity", "color", "seed", "life", "lifetime", "size", "custom",
    ] {
        assert!(!p[k].is_null(), "{k}: {p}");
    }
    // Every emitter, 20 rows by default; an unknown emitter or column is an error.
    let v = reply(plan(
        &s,
        &stats,
        parse_request(r#"{"cmd":"particles"}"#).unwrap(),
    ));
    assert_eq!(
        v["emitters"].as_array().unwrap().len(),
        s.working.emitters.len()
    );
    assert!(v["emitters"][0]["shown"].as_u64().unwrap() <= 20);
    let v = reply(plan(
        &s,
        &stats,
        parse_request(r#"{"cmd":"particles","emitter":"x"}"#).unwrap(),
    ));
    assert_eq!(v["ok"], false);
    let v = reply(plan(
        &s,
        &stats,
        parse_request(r#"{"cmd":"particles","sort":"mood"}"#).unwrap(),
    ));
    assert_eq!(v["ok"], false);
    assert_eq!(
        cli::request(&args(
            "particles core --sort speed --desc --offset 5 --limit 7"
        ))
        .unwrap(),
        json!({"cmd": "particles", "emitter": "core", "sort": "speed", "descending": true,
               "offset": 5, "limit": 7})
    );
    assert_eq!(
        cli::request(&args("particles")).unwrap(),
        json!({"cmd": "particles", "emitter": null, "sort": null, "descending": false,
               "offset": 0, "limit": null})
    );
    assert!(cli::request(&args("particles a b")).is_err());
    assert!(cli::request(&args("particles --limit x")).is_err());
}

// spec: SFX-137
#[test]
fn sorting_keeps_the_batch_order_for_ties_and_puts_nans_last() {
    use bevy_simple_effects::simple_effects::ParticleRow;
    use simple_effects_editor::particles::{Sort, sorted};
    let row = |i: usize, size: f32| ParticleRow {
        index: i,
        size,
        ..Default::default()
    };
    let rows = vec![row(0, 2.0), row(1, f32::NAN), row(2, 1.0), row(3, 2.0)];
    let by = |descending| Sort {
        column: "size".into(),
        descending,
    };
    let order = |rs: Vec<ParticleRow>| rs.iter().map(|r| r.index).collect::<Vec<_>>();
    assert_eq!(
        order(sorted(rows.clone(), &by(false)).unwrap()),
        [2, 0, 3, 1]
    );
    assert_eq!(
        order(sorted(rows.clone(), &by(true)).unwrap()),
        [0, 3, 2, 1]
    );
    assert!(
        sorted(
            rows,
            &Sort {
                column: "nope".into(),
                descending: false
            }
        )
        .is_err()
    );
}

// spec: SFX-138
#[test]
fn the_particles_window_is_a_view_key_a_flag_and_an_action() {
    let s = state();
    assert!(!s.show_particles);
    let mut on = s.clone();
    assert!(update(&mut on, A::ToggleParticles).is_empty() && on.show_particles);
    assert_eq!(diff(&snapshot(&s), &snapshot(&on))["view.particles"], "on");
    update(&mut on, A::SetParticles(false));
    assert!(!on.show_particles);
    assert_eq!(
        plan_view(&s, &[("particles".into(), json!("on"))]).unwrap(),
        vec![A::SetParticles(true)]
    );
    let c = EditorConfig::parse(args("--particles")).unwrap().unwrap();
    assert!(EditorState::new(&c, BTreeMap::new()).show_particles);
    let parsed: A = serde_json::from_str(r#"{"set_particles":true}"#).unwrap();
    assert_eq!(parsed, A::SetParticles(true));
}

// spec: SFX-140
#[test]
fn seek_is_an_action_a_request_and_a_command() {
    use simple_effects_editor::model::Effect;
    let mut s = state();
    assert_eq!(update(&mut s, A::Seek(1.5)), vec![Effect::Seek(1.5)]);
    assert!(s.paused);
    assert_eq!(update(&mut s, A::Seek(-2.0)), vec![Effect::Seek(0.0)]);
    assert_eq!(update(&mut s, A::Seek(f32::NAN)), vec![Effect::Seek(0.0)]);
    let s = state();
    match plan(
        &s,
        &Stats::default(),
        parse_request(r#"{"cmd":"seek","seconds":0.75}"#).unwrap(),
    ) {
        Plan::Apply { actions, .. } => assert_eq!(actions, vec![A::Seek(0.75)]),
        other => panic!("{other:?}"),
    }
    let v = reply(plan(
        &s,
        &Stats::default(),
        parse_request(r#"{"cmd":"seek","seconds":-1}"#).unwrap(),
    ));
    assert_eq!(v["ok"], false);
    assert_eq!(
        cli::request(&args("seek 2.5")).unwrap(),
        json!({"cmd": "seek", "seconds": 2.5})
    );
    assert!(cli::request(&args("seek")).is_err());
    assert!(cli::request(&args("seek soon")).is_err());
    let parsed: A = serde_json::from_str(r#"{"seek":1.5}"#).unwrap();
    assert_eq!(parsed, A::Seek(1.5));
}

// spec: SFX-207
#[test]
fn view_sets_the_floor_and_lists_the_folders_sets() {
    use simple_effects_editor::config::FloorConfig;
    use simple_effects_editor::control::protocol::view_list;
    let mut s = state();
    update(
        &mut s,
        A::TexturesFound(Ok(vec![
            "marble/marble_diff.jpg".into(),
            "steel/steel_col.png".into(),
        ])),
    );
    let list = view_list(&s);
    let floor = list["view"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["key"] == "floor")
        .unwrap()
        .clone();
    assert_eq!(floor["value"], "flat");
    assert_eq!(floor["allowed"], "flat|rescan|marble|steel");
    let actions = plan_view(
        &s,
        &[
            ("floor".into(), json!("steel")),
            ("floor_tile".into(), json!(4)),
            ("floor_relief".into(), json!(0.3)),
        ],
    )
    .unwrap();
    assert_eq!(
        actions,
        [A::SetFloor(FloorConfig {
            texture: Some("steel".into()),
            tile: 4.0,
            relief: 0.3,
        })]
    );
    assert_eq!(
        plan_view(&s, &[("floor".into(), json!("rescan"))]).unwrap(),
        [A::RescanTextures]
    );
    // A rescan goes alone: what it finds is known only after it.
    let err = plan_view(
        &s,
        &[
            ("floor".into(), json!("rescan")),
            ("floor_tile".into(), json!(3)),
        ],
    )
    .unwrap_err();
    assert!(err.contains("alone"), "{err}");
    // All or none: an unknown set or a bad number refuses the whole call.
    for bad in [
        ("floor", json!("granite")),
        ("floor_tile", json!(0)),
        ("floor_relief", json!(-1)),
    ] {
        let err = plan_view(&s, &[("light".into(), json!("off")), (bad.0.into(), bad.1)]);
        assert!(err.is_err(), "{err:?}");
    }
}

// spec: SFX-208
#[test]
fn view_sets_ambient_and_lamp() {
    let s = state();
    assert_eq!(
        plan_view(
            &s,
            &[("ambient".into(), json!(0)), ("lamp".into(), json!(0.5))]
        )
        .unwrap(),
        [A::SetAmbient(0.0), A::SetLamp(0.5)]
    );
    for bad in [
        ("ambient", json!(-1)),
        ("lamp", json!(20)),
        ("lamp", json!("x")),
    ] {
        assert!(plan_view(&s, &[(bad.0.into(), bad.1)]).is_err());
    }
    let list = simple_effects_editor::control::protocol::view_list(&s);
    let keys: Vec<_> = list["view"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["key"].as_str().unwrap().to_string())
        .collect();
    assert!(keys.contains(&"ambient".into()) && keys.contains(&"lamp".into()));
}

// spec: SFX-217
#[test]
fn view_sets_the_test_body() {
    use simple_effects_editor::config::{BodyConfig, BodyMode};
    let s = state();
    assert_eq!(
        plan_view(
            &s,
            &[
                ("body".into(), json!("sweep")),
                ("body_speed".into(), json!(2)),
                ("body_size".into(), json!(0.4))
            ]
        )
        .unwrap(),
        [A::SetBody(BodyConfig {
            mode: BodyMode::Sweep,
            speed: 2.0,
            size: 0.4
        })]
    );
    // All or none: a bad size refuses the whole view.
    for bad in [
        vec![("body".into(), json!("spin"))],
        vec![
            ("body".into(), json!("sweep")),
            ("body_size".into(), json!(9)),
        ],
        vec![("body_speed".into(), json!(-1))],
    ] {
        assert!(plan_view(&s, &bad).is_err(), "{bad:?}");
    }
    let list = simple_effects_editor::control::protocol::view_list(&s);
    let view = list["view"].as_array().unwrap();
    let body = view.iter().find(|v| v["key"] == "body").unwrap();
    assert_eq!(body["value"], "off");
    assert!(view.iter().any(|v| v["key"] == "body_speed"));
    assert!(view.iter().any(|v| v["key"] == "body_size"));
}

// spec: SFX-226
#[test]
fn a_beam_s_jitter_is_set_as_any_parameter_all_or_none_and_undone() {
    use bevy_simple_effects::simple_effects::glam::Vec3;
    use bevy_simple_effects::simple_effects::{
        BeamBranches, BeamJitter, EffectDef, EmitterDef, Facing, Strip,
    };
    let mut e = EmitterDef::new("arc").strip(Strip::Beam {
        to: Vec3::new(0.0, 0.0, -6.0),
        segments: 16,
    });
    e.appearance.facing = Facing::Ribbon { max_link: 0.0 };
    let def = EffectDef::new("arc_test").emitter(e);
    let mut lib = BTreeMap::new();
    lib.insert(def.name.clone(), def.clone());
    let mut s = EditorState::new(&EditorConfig::default(), lib);
    assert_eq!(s.working, def);
    // `ctl set`: the toggle first, then the numbers it brings (a later pair sees the earlier).
    let before = snapshot(&s);
    let Plan::Apply { actions, after } = plan(
        &s,
        &Stats::default(),
        Request::Set {
            values: vec![
                ("arc.strip.jitter".into(), json!("on")),
                ("arc.strip.jitter.amplitude".into(), json!(0.5)),
                ("arc.strip.jitter.branches.count".into(), json!(3)),
            ],
        },
    ) else {
        panic!()
    };
    assert_eq!(
        actions,
        vec![
            A::SetParam {
                path: "arc.strip.jitter".into(),
                value: 1.0
            },
            A::SetParam {
                path: "arc.strip.jitter.amplitude".into(),
                value: 0.5
            },
            A::SetParam {
                path: "arc.strip.jitter.branches.count".into(),
                value: 3.0
            },
        ]
    );
    for a in actions {
        update(&mut s, a);
    }
    let want = BeamJitter {
        amplitude: 0.5,
        branches: BeamBranches {
            count: 3,
            ..BeamBranches::default()
        },
        ..BeamJitter::default()
    };
    assert_eq!(s.working.emitters[0].beam_jitter, Some(want));
    let v = reply_after(&before, &s, &after, None);
    assert_eq!(v["ok"], true);
    assert!((v["changed"]["arc.strip.jitter.amplitude"].as_f64().unwrap() - 0.5).abs() < 1e-6);
    assert!(!v["changed"]["arc.strip.jitter.flicker"].is_null());
    // All or none: a refused number takes the valid ones before it along.
    let held = s.working.clone();
    for bad in [
        vec![
            ("arc.strip.jitter.flicker".into(), json!(5)),
            ("arc.strip.jitter.amplitude".into(), json!(-1)),
        ],
        vec![("arc.strip.jitter.taper".into(), json!(2))],
        vec![("arc.strip.jitter.branches.length".into(), json!(1.5))],
    ] {
        assert!(plan_set(&s, &bad).is_err(), "{bad:?}");
        assert_eq!(s.working, held);
    }
    // Each set is one undo step, back to the straight beam.
    for _ in 0..3 {
        update(&mut s, A::Undo);
    }
    assert_eq!(s.working, def);
    update(&mut s, A::Redo);
    assert_eq!(
        s.working.emitters[0].beam_jitter,
        Some(BeamJitter::default())
    );
}

// spec: SFX-230
#[test]
fn the_prewarm_is_set_as_any_parameter_all_or_none_and_undone() {
    let mut s = state();
    let def = s.working.clone();
    assert_eq!(def.prewarm, 0.0);
    // `ctl set effect.prewarm=2.5`.
    assert_eq!(
        cli::request(&args("set effect.prewarm=2.5")).unwrap(),
        json!({"cmd": "set", "values": [["effect.prewarm", 2.5]]})
    );
    let before = snapshot(&s);
    let Plan::Apply { actions, after } = plan(
        &s,
        &Stats::default(),
        Request::Set {
            values: vec![("effect.prewarm".into(), json!(2.5))],
        },
    ) else {
        panic!()
    };
    assert_eq!(
        actions,
        vec![A::SetParam {
            path: "effect.prewarm".into(),
            value: 2.5
        }]
    );
    for a in actions {
        update(&mut s, a);
    }
    assert_eq!(s.working.prewarm, 2.5);
    assert_eq!(s.working.prewarm_steps(), 150);
    let v = reply_after(&before, &s, &after, None);
    assert_eq!(v["ok"], true);
    assert_eq!(v["changed"]["effect.prewarm"], 2.5);
    // It is listed with its explanation.
    let listed = snapshot(&s);
    assert_eq!(listed["effect.prewarm"], 2.5);
    // All or none: a negative prewarm takes the valid value before it along.
    let held = s.working.clone();
    let bad = vec![
        ("core.speed_jitter".into(), json!(0.4)),
        ("effect.prewarm".into(), json!(-1)),
    ];
    assert!(plan_set(&s, &bad).is_err());
    assert_eq!(s.working, held);
    // One undo step back to the effect without it; redo brings it again.
    update(&mut s, A::Undo);
    assert_eq!(s.working, def);
    update(&mut s, A::Redo);
    assert_eq!(s.working.prewarm, 2.5);
    // The exported file and code hold it.
    let ron = bevy_simple_effects::simple_effects::io::to_ron(&s.working).unwrap();
    assert!(ron.contains("    prewarm: 2.5,\n"));
}

// spec: SFX-240
#[test]
fn the_preview_targets_are_view_settings_all_or_none_and_off_the_undo_stack() {
    let mut s = state();
    assert_eq!(s.targets, [None; 4], "off by default");
    // `view` plans one action per target, in the order given.
    assert_eq!(
        plan_view(
            &s,
            &[
                ("target0".into(), json!("1,2.5,-3")),
                ("target3".into(), json!(" 0 , 0 , 7 ")),
                ("target1".into(), json!("off")),
            ]
        )
        .unwrap(),
        [
            A::SetTarget {
                k: 0,
                point: Some([1.0, 2.5, -3.0])
            },
            A::SetTarget {
                k: 3,
                point: Some([0.0, 0.0, 7.0])
            },
            A::SetTarget { k: 1, point: None },
        ]
    );
    // Not a point: the whole view is refused.
    for bad in [
        json!("1,2"),
        json!("1,2,3,4"),
        json!("a,b,c"),
        json!("nan,0,0"),
        json!("inf,0,0"),
        json!("on"),
        json!(5),
    ] {
        let pairs = [
            ("ambient".into(), json!(0.5)),
            ("target0".into(), bad.clone()),
        ];
        assert!(plan_view(&s, &pairs).is_err(), "{bad}");
    }
    assert!(plan_view(&s, &[("target4".into(), json!("0,0,0"))]).is_err());
    // The action sets the model's point; the definition and its file are not touched.
    let working = s.working.clone();
    let fx = update(
        &mut s,
        A::SetTarget {
            k: 2,
            point: Some([4.0, 5.0, 6.0]),
        },
    );
    assert!(fx.is_empty() && s.refused.is_none());
    assert_eq!(s.targets, [None, None, Some([4.0, 5.0, 6.0]), None]);
    assert_eq!(s.working, working);
    assert!(!s.dirty);
    // Listed with its value.
    let list = simple_effects_editor::control::protocol::view_list(&s);
    let view = list["view"].as_array().unwrap();
    let value = |key: &str| view.iter().find(|v| v["key"] == key).unwrap()["value"].clone();
    assert_eq!(value("target0"), "off");
    assert_eq!(value("target2"), "4,5,6");
    // Refused with nothing changed: no such target, a point that is not finite.
    for bad in [
        A::SetTarget {
            k: 4,
            point: Some([0.0; 3]),
        },
        A::SetTarget {
            k: 0,
            point: Some([0.0, f32::NAN, 0.0]),
        },
        A::SetTarget {
            k: 1,
            point: Some([f32::INFINITY, 0.0, 0.0]),
        },
    ] {
        let mut t = s.clone();
        update(&mut t, bad.clone());
        assert!(t.refused.is_some(), "{bad:?}");
        assert_eq!(t.targets, s.targets, "{bad:?}");
    }
    // A view setting, not an edit: undo leaves it, and undoes the edit before it instead.
    update(
        &mut s,
        A::SetParam {
            path: "core.offset.follow".into(),
            value: 3.0,
        },
    );
    assert_eq!(
        s.working.emitters[0].follow.len(),
        1,
        "set as any parameter"
    );
    assert_eq!(s.working.emitters[0].follow[0].target, 2);
    update(
        &mut s,
        A::SetTarget {
            k: 2,
            point: Some([1.0, 1.0, 1.0]),
        },
    );
    update(&mut s, A::Undo);
    assert!(
        s.working.emitters[0].follow.is_empty(),
        "the edit is undone"
    );
    assert_eq!(s.targets[2], Some([1.0, 1.0, 1.0]), "the target stays");
    update(&mut s, A::SetTarget { k: 2, point: None });
    assert_eq!(s.targets, [None; 4]);
    // The command line: `view target0=X,Y,Z`.
    assert_eq!(
        cli::request(&args("view target0=1,2,3 target1=off")).unwrap(),
        json!({"cmd": "view", "set": [["target0", "1,2,3"], ["target1", "off"]]})
    );
}

// spec: SFX-244
#[test]
fn the_distortion_look_is_chosen_and_its_numbers_set_all_or_none_and_undone() {
    let mut s = state();
    let def = s.working.clone();
    let glow = def.emitters.iter().position(|e| e.name == "glow").unwrap();
    // `ctl set glow.look=distortion glow.look.strength=0.2`.
    assert_eq!(
        cli::request(&args("set glow.look=distortion glow.look.strength=0.2")).unwrap(),
        json!({"cmd": "set", "values": [["glow.look", "distortion"], ["glow.look.strength", 0.2]]})
    );
    let before = snapshot(&s);
    // The second pair is checked against the first's result: the flame has no `strength`.
    assert!(plan_set(&s, &[("glow.look.strength".into(), json!(0.2))]).is_err());
    let Plan::Apply { actions, after } = plan(
        &s,
        &Stats::default(),
        Request::Set {
            values: vec![
                ("glow.look".into(), json!("distortion")),
                ("glow.look.strength".into(), json!(0.2)),
            ],
        },
    ) else {
        panic!()
    };
    assert_eq!(
        actions,
        vec![
            A::SetParam {
                path: "glow.look".into(),
                value: 11.0
            },
            A::SetParam {
                path: "glow.look.strength".into(),
                value: 0.2
            },
        ]
    );
    for a in actions {
        update(&mut s, a);
    }
    let a = &s.working.emitters[glow].appearance;
    assert_eq!(a.look, "distortion");
    assert_eq!(a.params.get("strength"), Some(&0.2));
    assert_eq!(a.params.len(), 1, "the flame's numbers are gone");
    let v = reply_after(&before, &s, &after, None);
    assert_eq!(v["ok"], true);
    // The numbers are listed with their values and explanations, the unset ones at the look's
    // defaults.
    let listed = snapshot(&s);
    assert_eq!(listed["glow.look.strength"].as_f64().unwrap() as f32, 0.2);
    assert_eq!(listed["glow.look.radial"], 1.0);
    assert_eq!(listed["glow.look.noise"], 0.0);
    let v = reply(plan(
        &s,
        &Stats::default(),
        Request::Params {
            emitter: Some("glow".into()),
            filter: Some("look.".into()),
        },
    ));
    let params = v["params"].as_array().unwrap();
    let paths: Vec<&str> = params.iter().map(|p| p["path"].as_str().unwrap()).collect();
    assert_eq!(
        paths,
        [
            "glow.look.strength",
            "glow.look.radial",
            "glow.look.radius",
            "glow.look.width",
            "glow.look.noise",
            "glow.look.scale",
            "glow.look.speed",
        ]
    );
    for p in params {
        assert!(
            p["title"].as_str().unwrap().starts_with("Distortion · "),
            "{p}"
        );
        assert!(p["description"].as_str().unwrap().len() > 20, "{p}");
        assert!(p["range"].is_array(), "{p}");
    }
    // All or none: a number the look does not have, or a value that is none, takes the valid
    // pair before it along.
    let held = s.working.clone();
    for bad in [
        vec![
            ("glow.look.radius".into(), json!(0.9)),
            ("glow.look.glare".into(), json!(1)),
        ],
        vec![
            ("glow.look.radius".into(), json!(0.9)),
            ("glow.look.strength".into(), json!("strong")),
        ],
        vec![("glow.look".into(), json!("warp"))],
    ] {
        assert!(plan_set(&s, &bad).is_err(), "{bad:?}");
        assert_eq!(s.working, held);
    }
    // Each set is one undo step, back to the flame; redo brings the look again.
    update(&mut s, A::Undo);
    assert_eq!(s.working.emitters[glow].appearance.look, "distortion");
    assert!(s.working.emitters[glow].appearance.params.is_empty());
    update(&mut s, A::Undo);
    assert_eq!(s.working, def);
    update(&mut s, A::Redo);
    update(&mut s, A::Redo);
    assert_eq!(s.working, held);
    // The exported file holds the look and the number set.
    let ron = bevy_simple_effects::simple_effects::io::to_ron(&s.working).unwrap();
    assert!(ron.contains("look: \"distortion\"") && ron.contains("\"strength\": 0.2"));
}

// spec: SFX-250
#[test]
fn the_command_line_prints_its_guide_without_an_editor() {
    assert!(cli::GUIDE.starts_with("# Driving the effect editor from an agent"));
    assert_eq!(cli::offline(&args("guide")), Some(cli::GUIDE));
    assert_eq!(
        cli::offline(&args("--addr 127.0.0.1:7878 guide")),
        Some(cli::GUIDE)
    );
    assert_eq!(cli::offline(&args("--json guide")), Some(cli::GUIDE));
    assert_eq!(cli::offline(&args("--help")), Some(cli::CTL_HELP));
    assert_eq!(cli::offline(&args("guide -h")), Some(cli::CTL_HELP));
    // Every other command line goes to an editor.
    assert_eq!(cli::offline(&args("status")), None);
    assert_eq!(cli::offline(&args("get guide")), None);
    assert_eq!(cli::offline(&[]), None);
    // The address and `--json` change nothing, wherever they stand.
    assert_eq!(cli::offline(&args("guide --json")), Some(cli::GUIDE));
    assert_eq!(
        cli::offline(&args("guide --addr 127.0.0.1:7878")),
        Some(cli::GUIDE)
    );
    // With any other word beside it the command is refused, not sent.
    for line in [
        "guide status",
        "guide guide",
        "status guide",
        "guide --addr",
    ] {
        assert_eq!(cli::offline(&args(line)), None, "{line}");
    }
    assert_eq!(
        cli::request(&args("guide status")).unwrap_err(),
        "guide takes no arguments"
    );
    // Both helps name it.
    assert!(cli::CTL_HELP.contains("\n  guide "));
    assert!(simple_effects_editor::config::HELP.contains("ctl guide"));
}

/// The help's entries: each one's first word, and every word of its left column that is a
/// command.
fn help_entries() -> (Vec<String>, Vec<String>) {
    let (mut firsts, mut commands) = (Vec::new(), Vec::<String>::new());
    for line in cli::CTL_HELP.lines() {
        // An entry starts two spaces in; its description (and a continuation line) further.
        let Some(entry) = line.strip_prefix("  ") else {
            continue;
        };
        if !entry.starts_with(|c: char| c.is_ascii_lowercase()) {
            continue;
        }
        let left = entry.split("  ").next().unwrap_or(entry);
        let mut words = left
            .split(|c: char| !(c.is_ascii_lowercase() || c == '_'))
            .filter(|w| !w.is_empty());
        firsts.extend(words.clone().next().map(String::from));
        for word in &mut words {
            if cli::COMMANDS.contains(&word) && !commands.iter().any(|c| c == word) {
                commands.push(word.to_string());
            }
        }
    }
    (firsts, commands)
}

// spec: SFX-250
#[test]
fn the_help_the_command_list_and_the_guide_name_the_same_commands() {
    // No command twice.
    let mut list: Vec<&str> = cli::COMMANDS.to_vec();
    list.sort_unstable();
    list.dedup();
    assert_eq!(list.len(), cli::COMMANDS.len());
    // A word outside the list is refused as unknown, whatever follows it; a word of the list
    // is not (it runs, or names what it needs).
    for line in ["frobnicate", "frobnicate guide", "help", "Status"] {
        let refused = cli::request(&args(line)).unwrap_err();
        assert!(refused.starts_with("unknown command"), "{line}: {refused}");
    }
    for command in cli::COMMANDS {
        if let Err(e) = cli::request(&[command.to_string()]) {
            assert!(!e.starts_with("unknown command"), "{command}: {e}");
        }
    }
    // The help: every entry starts with a command, and its commands are the whole list.
    let (firsts, mut in_help) = help_entries();
    assert!(firsts.len() >= 40, "{firsts:?}");
    for first in &firsts {
        assert!(
            cli::COMMANDS.contains(&first.as_str()),
            "the help's entry {first}"
        );
    }
    in_help.sort_unstable();
    assert_eq!(in_help, list, "the help against the list of commands");
    // The guide: every command as a call, not as the start of a longer word (`sfx set` in
    // `sfx settle`).
    let missing: Vec<&&str> = cli::COMMANDS
        .iter()
        .filter(|c| {
            let call = format!("sfx {c}");
            !cli::GUIDE.match_indices(&call).any(|(at, _)| {
                !cli::GUIDE[at + call.len()..]
                    .starts_with(|n: char| n.is_ascii_alphanumeric() || n == '_')
            })
        })
        .collect();
    assert!(
        missing.is_empty(),
        "not in AGENTS.md as `sfx …`: {missing:?}"
    );
}

// spec: SFX-250
#[test]
fn the_guide_and_the_repository_serve_an_installed_editor_and_other_agents() {
    // From a checkout and from an installed binary.
    // Amended 2026-11-29 (SFX-199): the crates are not on crates.io yet, so the editor is
    // installed from the tag of the version this binary is.
    let install = format!(
        "cargo install --locked --git https://github.com/christ0pher/simple-effects --tag v{} \
         simple_effects_editor",
        env!("CARGO_PKG_VERSION")
    );
    assert!(
        cli::GUIDE.lines().any(|l| l == install),
        "the guide has no line `{install}`"
    );
    assert!(
        cli::GUIDE.contains("The crates are not on crates.io yet: take them from a release's tag.")
    );
    assert!(cli::GUIDE.contains("target/debug/simple_effects_editor"));
    assert!(cli::GUIDE.contains("sfx guide"));
    // An installed editor opens its project's folder, or the folders it is given.
    assert!(cli::GUIDE.contains("# opens ./assets/effects"));
    assert!(cli::GUIDE.contains("simple_effects_editor --effects-dir fx --export-dir"));
    // The guide's `raw` example is a request the server reads and the default effect takes.
    let line = r#"{"cmd":"set","values":[["effect.quick.size",1.5]]}"#;
    assert!(cli::GUIDE.contains(&format!("sfx raw '{line}'")));
    let request = cli::request(&["raw".to_string(), line.to_string()]).unwrap();
    let Ok(Request::Set { values }) = parse_request(&request.to_string()) else {
        panic!("{request}");
    };
    let planned = plan_set(&state(), &values).unwrap();
    // Its `act` example is the same edit as one action.
    let action = r#"{"set_param":{"path":"effect.quick.size","value":1.5}}"#;
    assert!(cli::GUIDE.contains(&format!("sfx act '{action}'")));
    let action: A = serde_json::from_str(action).unwrap();
    assert_eq!(planned, vec![action]);
    // The root's file for agents that read that name.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../AGENTS.md");
    let text = std::fs::read_to_string(&root).expect("AGENTS.md at the repository's root");
    assert!(text.contains("CLAUDE.md"));
    assert!(text.contains("crates/simple_effects_editor/AGENTS.md"));
    assert!(text.contains("ctl guide"));
}

// spec: SFX-267
#[test]
fn the_shape_look_and_its_dashes_are_set_over_ctl_all_or_none_and_undone() {
    let mut s = state();
    let def = s.working.clone();
    let glow = def.emitters.iter().position(|e| e.name == "glow").unwrap();
    // `ctl set glow.look=shape glow.look.dashes=12 glow.look.duty=0.6`.
    assert_eq!(
        cli::request(&args(
            "set glow.look=shape glow.look.dashes=12 glow.look.duty=0.6"
        ))
        .unwrap(),
        json!({"cmd": "set", "values": [
            ["glow.look", "shape"], ["glow.look.dashes", 12.0], ["glow.look.duty", 0.6]
        ]})
    );
    let before = snapshot(&s);
    let Plan::Apply { actions, after } = plan(
        &s,
        &Stats::default(),
        Request::Set {
            values: vec![
                ("glow.look".into(), json!("shape")),
                ("glow.look.dashes".into(), json!(12)),
                ("glow.look.duty".into(), json!(0.6)),
            ],
        },
    ) else {
        panic!()
    };
    assert_eq!(
        actions[0],
        A::SetParam {
            path: "glow.look".into(),
            value: 12.0
        }
    );
    for a in actions {
        update(&mut s, a);
    }
    let a = &s.working.emitters[glow].appearance;
    assert_eq!(a.look, "shape");
    assert_eq!(a.params.get("dashes"), Some(&12.0));
    assert_eq!(a.params.get("duty"), Some(&0.6));
    assert_eq!(reply_after(&before, &s, &after, None)["ok"], true);
    // Listed with the defaults of the numbers left unset.
    let listed = snapshot(&s);
    assert_eq!(listed["glow.look.kind"], 0.0);
    assert_eq!(listed["glow.look.dashes"], 12.0);
    assert_eq!(listed["glow.look.outline"], 0.0);
    // All or none: a number the shape does not have takes the valid one before it along.
    let held = s.working.clone();
    let bad = vec![
        ("glow.look.kind".into(), json!(2)),
        ("glow.look.radius".into(), json!(1)),
    ];
    assert!(plan_set(&s, &bad).is_err());
    assert_eq!(s.working, held);
    // Each set an undo step, back to the flame.
    for _ in 0..3 {
        update(&mut s, A::Undo);
    }
    assert_eq!(s.working, def);
}

// spec: SFX-277
#[test]
fn variance_is_a_view_setting_and_next_seed_a_command() {
    let mut s = state();
    assert!(s.variance, "on by default");
    assert_eq!(
        plan_view(&s, &[("variance".into(), json!("off"))]).unwrap(),
        [A::SetVariance(false)]
    );
    assert!(plan_view(&s, &[("variance".into(), json!("maybe"))]).is_err());
    let working = s.working.clone();
    let undo = s.undo_depth();
    let fx = update(&mut s, A::SetVariance(false));
    assert!(fx.is_empty() && s.refused.is_none());
    assert!(!s.variance);
    assert_eq!(s.working, working);
    assert_eq!(s.undo_depth(), undo, "off the undo stack");
    assert!(!s.dirty);
    let list = simple_effects_editor::control::protocol::view_list(&s);
    let view = list["view"].as_array().unwrap();
    let value = |key: &str| view.iter().find(|v| v["key"] == key).unwrap()["value"].clone();
    assert_eq!(value("variance"), "off");
    // `status` says the seed, the view's variance and copy 0's variant.
    let stats = Stats {
        variant: Some(2),
        ..Stats::default()
    };
    let st = simple_effects_editor::control::protocol::status(&s, &stats);
    assert_eq!(st["variant"], 2);
    assert_eq!(st["variance"], "off");
    assert_eq!(st["seed"], s.seed);
    let st = simple_effects_editor::control::protocol::status(&s, &Stats::default());
    assert!(st["variant"].is_null());
    // `next_seed`: the command line's request, the windows' action.
    let v = cli::request(&args("next_seed")).unwrap();
    assert_eq!(v, json!({"cmd": "next_seed"}));
    assert_eq!(parse_request(&v.to_string()), Ok(Request::NextSeed));
    match plan(&s, &Stats::default(), Request::NextSeed) {
        Plan::Apply { actions, .. } => assert_eq!(actions, [A::NextSeed]),
        other => panic!("{other:?}"),
    }
    assert!(cli::request(&args("next_seed 3")).is_err());
    // The schema lists the spreads' keys and the action.
    let schema = simple_effects_editor::control::protocol::schema().to_string();
    for key in [
        "\"vary\"",
        "\"vary_hue\"",
        "\"vary_saturation\"",
        "set_variance",
        "next_seed",
    ] {
        assert!(schema.contains(key), "{key}");
    }
}

// spec: SFX-280
#[test]
fn lift_is_a_view_setting_listed_with_the_status() {
    use simple_effects_editor::control::protocol::{schema, status, view_list};
    let mut s = state();
    assert_eq!(s.working.preview_height, 1.2, "the flame's nozzle");
    assert_eq!(
        plan_view(&s, &[("lift".into(), json!("1.5"))]).unwrap(),
        [A::SetLift(Some(1.5))]
    );
    assert_eq!(
        plan_view(&s, &[("lift".into(), json!(0))]).unwrap(),
        [A::SetLift(Some(0.0))]
    );
    assert_eq!(
        plan_view(&s, &[("lift".into(), json!("auto"))]).unwrap(),
        [A::SetLift(None)]
    );
    // Not a height: the whole view is refused.
    for bad in [
        json!(-1),
        json!(1001),
        json!("-0.5"),
        json!("nan"),
        json!("high"),
        json!("on"),
    ] {
        let pairs = [("ambient".into(), json!(0.5)), ("lift".into(), bad.clone())];
        assert!(plan_view(&s, &pairs).is_err(), "{bad}");
    }
    let value = |s: &EditorState| {
        let list = view_list(s);
        let view = list["view"].as_array().unwrap().clone();
        view.iter().find(|v| v["key"] == "lift").unwrap().clone()
    };
    assert_eq!(value(&s)["value"], "auto");
    assert!(value(&s)["allowed"].as_str().unwrap().contains("auto"));
    assert_eq!(status(&s, &Stats::default())["lift"], 1.2);
    update(&mut s, A::SetLift(Some(0.75)));
    assert_eq!(value(&s)["value"], 0.75);
    assert_eq!(status(&s, &Stats::default())["lift"], 0.75);
    // The windows' and agents' action has its JSON form.
    assert!(schema().to_string().contains("set_lift"));
    assert!(
        ACTION_FORMS
            .iter()
            .any(|(form, _)| form.contains("set_lift"))
    );
    let a: A = serde_json::from_str(r#"{"set_lift":null}"#).unwrap();
    assert_eq!(a, A::SetLift(None));
}

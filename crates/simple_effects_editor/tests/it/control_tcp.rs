//! The control server driven over TCP: an editor app in the test (headless) and the editor's
//! binary with its `ctl` command line (spec simple_effects.md SFX-037..SFX-039).

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::SimpleEffectsPlugin;
use bevy_simple_effects::effects::thruster_flame;
use bevy_simple_effects::simple_effects::ControlKind;
use serde_json::{Value, json};
use simple_effects_editor::config::EditorConfig;
use simple_effects_editor::control::server::ControlServer;
use simple_effects_editor::{Actions, EditorAction as A, EditorPlugin, Model};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// A headless editor with its control server on a free port.
fn control_app(config: EditorConfig) -> (App, SocketAddr) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        bevy::input::InputPlugin,
        SimpleEffectsPlugin::headless(),
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )));
    app.add_plugins(EditorPlugin::headless(EditorConfig {
        effect: Some(thruster_flame::NAME.into()),
        control: Some("127.0.0.1:0".into()),
        ..config
    }));
    app.update();
    let addr = app.world().resource::<ControlServer>().addr;
    (app, addr)
}

/// A connection: one request line, one reply line.
struct Client {
    lines: std::io::Lines<BufReader<TcpStream>>,
    out: TcpStream,
}

impl Client {
    fn connect(addr: SocketAddr) -> Self {
        let s = TcpStream::connect(addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        Client {
            out: s.try_clone().unwrap(),
            lines: BufReader::new(s).lines(),
        }
    }

    fn send(&mut self, v: Value) {
        writeln!(self.out, "{v}").unwrap();
    }

    fn line(&mut self) -> Value {
        let l = self.lines.next().expect("closed").unwrap();
        serde_json::from_str(&l).unwrap()
    }

    fn req(&mut self, v: Value) -> Value {
        self.send(v);
        self.line()
    }
}

/// Runs the app's frames until `client` (on its own thread) returns; the client sends user
/// actions through its channel, which the loop hands to the app as the windows would.
fn drive<T: Send + 'static>(
    app: &mut App,
    addr: SocketAddr,
    client: impl FnOnce(SocketAddr, mpsc::Sender<A>) -> T + Send + 'static,
) -> T {
    let (tx, rx) = mpsc::channel();
    let handle = std::thread::spawn(move || client(addr, tx));
    let start = Instant::now();
    while !handle.is_finished() {
        for a in rx.try_iter() {
            app.world_mut().resource_mut::<Actions>().send(a);
        }
        app.update();
        std::thread::sleep(Duration::from_millis(1));
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "the client hangs"
        );
    }
    handle.join().unwrap()
}

// spec: SFX-037, SFX-038
#[test]
fn set_then_get_and_all_or_none() {
    let (mut app, addr) = control_app(EditorConfig::default());
    let (set, get, refused, after) = drive(&mut app, addr, |addr, _| {
        let mut c = Client::connect(addr);
        let set = c.req(
            json!({"cmd": "set", "values": [["core.speed_jitter", 0.4], ["glow.blend", "alpha"]]}),
        );
        let get = c.req(json!({"cmd": "get", "paths": ["core.speed_jitter", "glow.blend"]}));
        let refused =
            c.req(json!({"cmd": "set", "values": [["core.speed_jitter", 0.7], ["core.nope", 1]]}));
        let after = c.req(json!({"cmd": "get", "paths": ["core.speed_jitter"]}));
        (set, get, refused, after)
    });
    assert_eq!(set["ok"], true, "{set}");
    assert!(set["changed"]["glow.blend"] == 2.0);
    assert!((get["values"]["core.speed_jitter"].as_f64().unwrap() - 0.4).abs() < 1e-6);
    assert_eq!(get["choices"]["glow.blend"], "alpha");
    assert_eq!(refused["ok"], false);
    assert!(refused["error"].as_str().unwrap().contains("core.nope"));
    assert!(
        (after["values"]["core.speed_jitter"].as_f64().unwrap() - 0.4).abs() < 1e-6,
        "nothing of the refused set applied"
    );
    let s = &app.world().resource::<Model>().0;
    assert!((s.working.emitters[0].speed_jitter - 0.4).abs() < 1e-6);
    assert_eq!(s.undo_depth(), 2);
}

// spec: SFX-072
#[test]
fn set_quick_color_green_over_the_connection_then_get_returns_it() {
    let (mut app, addr) = control_app(EditorConfig::default());
    let (set, get, quick) = drive(&mut app, addr, |addr, _| {
        let mut c = Client::connect(addr);
        let set = c.req(json!({"cmd": "set", "values": [["quick.color", "0,1,0"]]}));
        let get = c.req(json!({"cmd": "get", "paths": ["quick.color"]}));
        let quick = c.req(json!({"cmd": "quick"}));
        (set, get, quick)
    });
    assert_eq!(set["ok"], true, "{set}");
    assert_eq!(set["changed"]["effect.quick.color_strength"], 1.0, "{set}");
    assert_eq!(
        get["values"]["quick.color"],
        json!([0.0, 1.0, 0.0]),
        "{get}"
    );
    assert_eq!(
        quick["quick"][0]["value"],
        json!([0.0, 1.0, 0.0]),
        "{quick}"
    );
    let s = &app.world().resource::<Model>().0;
    assert_eq!(s.undo_depth(), 1);
    // The running effect takes the modifier: its instance runs the recoloured definition.
    let running = app
        .world_mut()
        .query::<&bevy_simple_effects::EffectState>()
        .iter(app.world())
        .next()
        .map(|st| st.0.running().emitters[0].color.clone());
    if let Some(bevy_simple_effects::simple_effects::Prop::Curve2 { curves, .. }) = running {
        for (_, c) in curves.curves() {
            for k in c.keys() {
                assert!(k.value.x == 0.0 && k.value.z == 0.0, "{}", k.value);
            }
        }
    } else {
        panic!("no running flame");
    }
}

// spec: SFX-039
#[test]
fn watch_tags_user_and_agent_actions() {
    let (mut app, addr) = control_app(EditorConfig::default());
    let (ack, events, user_only) = drive(&mut app, addr, |addr, user| {
        let mut w = Client::connect(addr);
        let ack = w.req(json!({"cmd": "watch", "source": "all", "count": 2}));
        let mut u = Client::connect(addr);
        let user_ack = u.req(json!({"cmd": "watch", "source": "user", "count": 1}));
        assert_eq!(user_ack["ok"], true);
        // The user moves the intensity slider; then the agent sets a parameter.
        user.send(A::SetIntensity(0.3)).unwrap();
        let first = w.line();
        let mut c = Client::connect(addr);
        let set = c.req(json!({"cmd": "set", "values": [["core.speed_jitter", 0.25]]}));
        assert_eq!(set["ok"], true);
        let second = w.line();
        // The count is used up: the stream ends.
        let rest = w.lines.next();
        assert!(rest.is_none(), "the watch closes after its count: {rest:?}");
        let user_only = u.line();
        (ack, vec![first, second], user_only)
    });
    assert_eq!(ack["ok"], true);
    assert_eq!(events[0]["source"], "user");
    assert_eq!(events[0]["action"], json!({"set_intensity": 0.3}));
    assert_eq!(events[0]["changed"]["intensity"], 0.3);
    assert_eq!(events[1]["source"], "agent");
    assert!(events[1]["action"]["set_param"]["path"] == "core.speed_jitter");
    assert!(events[1]["changed"]["core.speed_jitter"].is_number());
    assert!(events[1]["frame"].as_u64().unwrap() >= events[0]["frame"].as_u64().unwrap());
    assert_eq!(
        user_only["source"], "user",
        "the user-only stream skips the agent"
    );
}

// spec: SFX-037
#[test]
fn export_and_load_round_trip_over_the_connection() {
    let dir = std::env::temp_dir().join(format!("se_ctl_{}", std::process::id()));
    let (mut app, addr) = control_app(EditorConfig::default());
    let d = dir.clone();
    let (export, changed, load, get, status) = drive(&mut app, addr, move |addr, _| {
        let mut c = Client::connect(addr);
        c.req(json!({"cmd": "set", "values": [["glow.speed_jitter", 0.6]]}));
        let export = c.req(json!({"cmd": "export", "dir": d}));
        let changed = c.req(json!({"cmd": "set", "values": [["glow.speed_jitter", 0.1]]}));
        let load = c.req(json!({"cmd": "load", "file": d.join("thruster_flame.ron")}));
        let get = c.req(json!({"cmd": "get", "paths": ["glow.speed_jitter"]}));
        let status = c.req(json!({"cmd": "status"}));
        (export, changed, load, get, status)
    });
    assert_eq!(export["ok"], true, "{export}");
    assert!(
        export["message"]
            .as_str()
            .unwrap()
            .contains("thruster_flame.ron")
    );
    assert_eq!(export["changed"]["dirty"], false);
    assert_eq!(changed["ok"], true);
    assert_eq!(load["ok"], true, "{load}");
    assert!((get["values"]["glow.speed_jitter"].as_f64().unwrap() - 0.6).abs() < 1e-6);
    assert_eq!(status["dirty"], false);
    // A file that is not a definition: refused.
    std::fs::write(dir.join("bad.ron"), "EffectDef(").unwrap();
    let bad_file = dir.join("bad.ron");
    let bad = drive(&mut app, addr, move |addr, _| {
        Client::connect(addr).req(json!({"cmd": "load", "file": bad_file}))
    });
    assert_eq!(bad["ok"], false);
    std::fs::remove_dir_all(dir).ok();
}

// spec: SFX-037
#[test]
fn step_pause_view_curve_and_quit() {
    let (mut app, addr) = control_app(EditorConfig::default());
    let (paused, age0, step, view, curve, quit) = drive(&mut app, addr, |addr, _| {
        let mut c = Client::connect(addr);
        let paused = c.req(json!({"cmd": "pause"}));
        let age0 = c.req(json!({"cmd": "status"}))["age"].as_f64().unwrap();
        let step = c.req(json!({"cmd": "step", "frames": 5}));
        let view = c.req(
            json!({"cmd": "view", "set": [["scene", "pbr"], ["fps", "30"], ["probe", "off"]]}),
        );
        let curve =
            c.req(json!({"cmd": "curve", "path": "core.rate", "edit": {"op": "add", "t": 0.5}}));
        let quit = c.req(json!({"cmd": "quit"}));
        (paused, age0, step, view, curve, quit)
    });
    assert_eq!(paused["changed"]["paused"], true);
    assert_eq!(step["ok"], true);
    assert_eq!(step["stepped"], 5);
    assert!(
        (step["age"].as_f64().unwrap() - age0 - 5.0 / 60.0).abs() < 1e-4,
        "five frames of 1/60 s: {step}"
    );
    assert_eq!(view["changed"]["view.scene"], "pbr");
    assert_eq!(view["changed"]["view.fps"], "30");
    assert_eq!(view["changed"]["view.probe"], "off");
    assert_eq!(curve["curve"]["keys"].as_array().unwrap().len(), 3);
    assert_eq!(quit["quit"], true);
    app.update();
    assert!(app.should_exit().is_some(), "quit ends the app");
}

/// The editor's binary.
const BIN: &str = env!("CARGO_BIN_EXE_simple_effects_editor");

/// `simple_effects_editor ctl --addr ADDR ARGS…`: its JSON reply lines and whether it succeeded.
/// A `ctl` that has not exited after 30 s is killed and fails the test (a `watch` whose event
/// never comes must not hang it).
fn ctl(addr: &str, args: &[&str]) -> (Vec<Value>, bool) {
    let mut child = Command::new(BIN)
        .arg("ctl")
        .arg("--addr")
        .arg(addr)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdout = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut stdout, &mut text).ok();
        text
    });
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if start.elapsed() > Duration::from_secs(30) {
            child.kill().ok();
            child.wait().ok();
            panic!("`ctl {}` did not finish in 30 s", args.join(" "));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let text = reader.join().unwrap();
    let lines = text
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|_| panic!("not JSON: {l}")))
        .collect();
    (lines, status.success())
}

/// The binary started with `flags` and `--control 127.0.0.1:0`; its address from the first line.
/// The editor a test started, killed when the test ends however it ends: a failed assertion
/// must not leave it running (it would hold the test run's output open).
pub(crate) struct Editor(pub(crate) std::process::Child);

impl std::ops::Deref for Editor {
    type Target = std::process::Child;
    fn deref(&self) -> &std::process::Child {
        &self.0
    }
}

impl std::ops::DerefMut for Editor {
    fn deref_mut(&mut self) -> &mut std::process::Child {
        &mut self.0
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        self.0.kill().ok();
        self.0.wait().ok();
    }
}

fn start(flags: &[&str]) -> (Editor, String) {
    start_in(None, flags)
}

/// The editor started in the working directory `cwd` (the test's own without).
fn start_in(cwd: Option<&std::path::Path>, flags: &[&str]) -> (Editor, String) {
    let mut command = Command::new(BIN);
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    let mut child = command
        .args(flags)
        .args(["--control", "127.0.0.1:0"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut first = String::new();
    BufReader::new(child.stdout.as_mut().unwrap())
        .read_line(&mut first)
        .unwrap();
    let v: Value = serde_json::from_str(&first).unwrap();
    assert_eq!(v["event"], "listening", "{first}");
    (Editor(child), v["addr"].as_str().unwrap().to_string())
}

fn wait_exit(child: &mut std::process::Child) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(30) {
        if let Some(status) = child.try_wait().unwrap() {
            return status.success();
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    child.kill().ok();
    false
}

// spec: SFX-037, SFX-038
#[test]
fn the_binary_serves_and_its_ctl_command_drives_it() {
    let (mut child, addr) = start(&["--headless", "--effect", "thruster_flame"]);
    let (status, ok) = ctl(&addr, &["status"]);
    assert!(ok, "{status:?}");
    assert_eq!(status[0]["effect"], "thruster_flame");
    let (set, ok) = ctl(
        &addr,
        &["set", "core.rate.kind=curve2", "core.speed_jitter=0.3"],
    );
    assert!(ok, "{set:?}");
    assert_eq!(set[0]["changed"]["core.rate.kind"], 2.0);
    let (bad, ok) = ctl(&addr, &["set", "core.rate.kind=bogus"]);
    assert!(!ok);
    assert_eq!(bad[0]["ok"], false);
    let (params, ok) = ctl(
        &addr,
        &["params", "--emitter", "glow", "--filter", "custom"],
    );
    assert!(ok);
    assert!(
        params[0]["params"][0]["note"]
            .as_str()
            .unwrap()
            .contains("heat.x")
    );
    let (watch, ok) = std::thread::scope(|s| {
        let w = s.spawn(|| ctl(&addr, &["watch", "--source", "agent", "--count", "1"]));
        std::thread::sleep(Duration::from_millis(300));
        ctl(&addr, &["intensity", "0.5"]);
        w.join().unwrap()
    });
    // SFX-048: a light layer's parameter set and read back; the lights listed.
    let (set, ok2) = ctl(
        &addr,
        &[
            "set",
            "lights[1].spread.weight=sum",
            "lights[1].smoothing=0.2",
        ],
    );
    assert!(ok2, "{set:?}");
    let (got, _) = ctl(
        &addr,
        &["get", "lights[1].spread.weight", "lights[1].smoothing"],
    );
    assert_eq!(got[0]["values"]["lights[1].spread.weight"], 0.0);
    assert_eq!(got[0]["values"]["lights[1].smoothing"], 0.2);
    let (lights, ok3) = ctl(&addr, &["lights"]);
    assert!(ok3 && lights[0]["count"] == 5, "{lights:?}");
    // SFX-137: the particles, each emitter's page.
    let (parts, ok4) = ctl(
        &addr,
        &["particles", "--limit", "2", "--sort", "age", "--desc"],
    );
    assert!(ok4, "{parts:?}");
    let emitters = parts[0]["emitters"].as_array().unwrap();
    assert!(!emitters.is_empty(), "{parts:?}");
    for e in emitters {
        assert!(e["shown"].as_u64().unwrap() <= 2, "{e:?}");
        let ages: Vec<f64> = e["particles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["age"].as_f64().unwrap())
            .collect();
        assert!(
            ages.windows(2).all(|w| w[0] >= w[1]),
            "oldest first: {ages:?}"
        );
    }
    let (bad, ok5) = ctl(&addr, &["particles", "nobody"]);
    assert!(!ok5 && bad[0]["ok"] == false, "{bad:?}");
    let (view, _) = ctl(&addr, &["view", "light_debug=on"]);
    assert_eq!(view[0]["changed"]["view.light_debug"], "on");
    assert!(ok, "{watch:?}");
    assert_eq!(watch.len(), 2, "the ack and one event: {watch:?}");
    assert_eq!(watch[1]["source"], "agent");
    // No address: a JSON error and a failure.
    let out = Command::new(BIN)
        .args(["ctl", "status"])
        .env_remove("SFX_CONTROL")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("\"ok\":false"));
    let (quit, ok) = ctl(&addr, &["quit"]);
    assert!(ok && quit[0]["quit"] == true);
    assert!(wait_exit(&mut child), "the editor exits");
}

// spec: SFX-037
#[test]
fn an_offscreen_editor_takes_screenshots_on_request() {
    if std::env::var_os("FL_GPU_TESTS").is_none() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let (mut child, addr) = start(&["--offscreen", "--size", "320x180", "--scene", "pbr"]);
    let out = std::env::temp_dir().join(format!("se_ctl_shot_{}.png", std::process::id()));
    let (shot, ok) = ctl(&addr, &["screenshot", out.to_str().unwrap()]);
    assert!(ok, "{shot:?}");
    assert_eq!(shot[0]["size"], json!([320, 180]));
    assert!(std::fs::metadata(&out).unwrap().len() > 1000);
    let (status, _) = ctl(&addr, &["status"]);
    assert!(status[0]["particles"]["live"].as_u64().unwrap() > 0);
    ctl(&addr, &["quit"]);
    assert!(wait_exit(&mut child));
    std::fs::remove_file(out).ok();
}

// spec: SFX-037, SFX-038
#[test]
fn a_plan_the_frames_user_actions_outdated_changes_nothing() {
    use simple_effects_editor::control::protocol::{Request, Stats, plan};
    use simple_effects_editor::control::server::Inbox;
    let (mut app, _) = control_app(EditorConfig::default());
    let before = app.world().resource::<Model>().0.working.emitters[0].speed_jitter;
    // An agent's set, planned against the state as the frame began: both paths exist.
    let request = Request::Set {
        values: vec![
            ("core.speed_jitter".into(), json!(0.7)),
            ("core.rate.keys[1].value".into(), json!(640)),
        ],
    };
    let p = plan(
        &app.world().resource::<Model>().0,
        &Stats::default(),
        request,
    );
    let (tx, rx) = mpsc::channel();
    app.world_mut()
        .resource_mut::<Inbox>()
        .pending
        .push((p, tx));
    // In the same frame, before it, the user makes the rate a constant: its keys are gone.
    app.world_mut().resource_mut::<Actions>().send(A::SetParam {
        path: "core.rate.kind".into(),
        value: 0.0,
    });
    app.update();
    let reply: Value = serde_json::from_str(&rx.recv().unwrap()).unwrap();
    assert_eq!(reply["ok"], false, "{reply}");
    let s = &app.world().resource::<Model>().0;
    assert_eq!(
        s.working.emitters[0].speed_jitter, before,
        "a refused set applies none of its pairs"
    );
}

/// The control `name` of thruster_flame with its title `title`: the edit its field sends.
fn titled(app: &App, name: &str, title: &str) -> A {
    let s = &app.world().resource::<Model>().0;
    let mut c = s.working.controls[s
        .working
        .controls
        .iter()
        .position(|c| c.name == name)
        .unwrap()]
    .clone();
    c.title = title.into();
    A::SetControl {
        name: name.into(),
        control: c,
    }
}

/// The user typing `typed` in the field `key` (its value `current`), as the windows record it.
fn typing(app: &mut App, key: &str, typed: &str, current: &str, action: A) {
    use simple_effects_editor::ui::UiScratch;
    app.world_mut().resource_mut::<UiScratch>().drafts().field(
        key,
        true,
        typed.into(),
        current,
        |_| action,
    );
}

fn draft(app: &mut App, key: &str) -> Option<String> {
    use simple_effects_editor::ui::UiScratch;
    app.world_mut()
        .resource_mut::<UiScratch>()
        .drafts()
        .text(key)
        .map(str::to_string)
}

// spec: SFX-288
#[test]
fn what_the_user_is_typing_is_applied_before_an_agents_request() {
    use simple_effects_editor::ui::UiScratch;
    let (mut app, addr) = control_app(EditorConfig::default());
    app.init_resource::<UiScratch>();
    let depth = app.world().resource::<Model>().0.undo_depth();
    let old_title = {
        let s = &app.world().resource::<Model>().0;
        s.working
            .controls
            .iter()
            .find(|c| c.name == "length")
            .unwrap()
            .title
            .clone()
    };
    // The user types the title of `length` and, for another emitter, a name taken.
    let action = titled(&app, "length", "Plume");
    typing(
        &mut app,
        "control/length/title",
        "Plume",
        &old_title,
        action,
    );
    let rename = A::RenameEmitter {
        from: "core".into(),
        to: "glow".into(),
    };
    typing(&mut app, "emitter/core/name", "glow", "core", rename);
    // The agent changes the same control's range: planned against the typed title.
    let reply = drive(&mut app, addr, |addr, _| {
        let mut c = Client::connect(addr);
        c.req(json!({"cmd": "control", "op": "set", "name": "length",
                     "spec": {"range": [0.0, 5.0]}}))
    });
    assert_eq!(reply["ok"], true, "{reply}");
    let s = &app.world().resource::<Model>().0;
    let length = s
        .working
        .controls
        .iter()
        .find(|c| c.name == "length")
        .unwrap();
    assert_eq!(length.title, "Plume", "what was typed is kept");
    assert!(
        matches!(
            length.kind,
            ControlKind::Slider {
                min: 0.0,
                max: 5.0,
                ..
            }
        ),
        "{:?}",
        length.kind
    );
    assert_eq!(s.working.emitters[0].name, "core", "the taken name refused");
    // The draft and the request: two undo steps.
    assert_eq!(s.undo_depth(), depth + 2);
    // The refused name is still in its field; sent, the title's draft is gone.
    assert_eq!(
        draft(&mut app, "emitter/core/name").as_deref(),
        Some("glow")
    );
    assert_eq!(draft(&mut app, "control/length/title"), None);
    // Stale now: not sent before the next request, dropped when its field goes.
    let reply = drive(&mut app, addr, |addr, _| {
        Client::connect(addr).req(json!({"cmd": "set", "values": [["core.speed_jitter", 0.3]]}))
    });
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(app.world().resource::<Model>().0.undo_depth(), depth + 3);
    let mut scratch = app.world_mut().resource_mut::<UiScratch>();
    scratch.drafts().end_frame(); // the frame it was typed in drew it
    assert_eq!(
        scratch.drafts().end_frame(),
        vec![],
        "not drawn: dropped, not sent"
    );
    assert_eq!(draft(&mut app, "emitter/core/name"), None);
}

// spec: SFX-288
#[test]
fn an_agents_undo_leaves_the_users_typing_as_it_is() {
    use simple_effects_editor::ui::UiScratch;
    let (mut app, addr) = control_app(EditorConfig::default());
    app.init_resource::<UiScratch>();
    let jitter = app.world().resource::<Model>().0.working.emitters[0].speed_jitter;
    let reply = drive(&mut app, addr, |addr, _| {
        Client::connect(addr).req(json!({"cmd": "set", "values": [["core.speed_jitter", 0.3]]}))
    });
    assert_eq!(reply["ok"], true, "{reply}");
    let set = A::SetText {
        path: "effect.description".into(),
        text: "Typed.".into(),
    };
    typing(&mut app, "effect.description", "Typed.", "", set);
    let (undo, redo) = drive(&mut app, addr, |addr, _| {
        let mut c = Client::connect(addr);
        (c.req(json!({"cmd": "undo"})), c.req(json!({"cmd": "redo"})))
    });
    assert_eq!(undo["ok"], true, "{undo}");
    assert_eq!(redo["ok"], true, "{redo}");
    let s = &app.world().resource::<Model>().0;
    assert_eq!(
        s.working.emitters[0].speed_jitter, 0.3,
        "undone, then redone"
    );
    assert_ne!(s.working.description, "Typed.", "not sent");
    assert_ne!(jitter, 0.3);
    // Still in its field; stale until the field is drawn again (then made anew).
    assert_eq!(
        draft(&mut app, "effect.description").as_deref(),
        Some("Typed.")
    );
    assert!(!app.world_mut().resource_mut::<UiScratch>().drafts_waiting());
}

// spec: SFX-037
#[test]
fn a_request_line_over_the_limit_is_refused_and_the_connection_stays() {
    let (mut app, addr) = control_app(EditorConfig::default());
    let (too_long, after) = drive(&mut app, addr, |addr, _| {
        let mut c = Client::connect(addr);
        let line = format!(
            r#"{{"cmd":"get","paths":["{}"]}}"#,
            "x".repeat(simple_effects_editor::control::server::MAX_LINE)
        );
        writeln!(c.out, "\n{line}").unwrap(); // a blank line first: skipped
        let too_long = c.line();
        (too_long, c.req(json!({"cmd": "status"})))
    });
    assert_eq!(too_long["ok"], false);
    assert!(
        too_long["error"].as_str().unwrap().contains("at most"),
        "{too_long}"
    );
    assert_eq!(after["ok"], true);
}

// spec: SFX-030
#[test]
fn a_headless_run_of_n_frames_exports_and_exits() {
    let dir = std::env::temp_dir().join(format!("sfx_headless_frames_{}", std::process::id()));
    let mut child = Command::new(BIN)
        .args(["--headless", "--effect", "thruster_flame", "--frames", "3"])
        .args(["--export", "--export-dir"])
        .arg(&dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    assert!(wait_exit(&mut child), "the run ends after its frames");
    let ron = std::fs::read_to_string(dir.join("thruster_flame.ron")).unwrap();
    assert!(ron.contains("lights: ["));
    std::fs::remove_dir_all(&dir).ok();
}

// spec: SFX-102, SFX-103, SFX-104, SFX-105, SFX-106, SFX-107, SFX-108, SFX-110
#[test]
fn the_authoring_commands_round_trip_over_the_connection() {
    let (mut app, addr) = control_app(EditorConfig::default());
    let replies = drive(&mut app, addr, |addr, _| {
        let mut c = Client::connect(addr);
        let reqs = [
            json!({"cmd": "emitter", "op": "off", "name": "glow"}),
            json!({"cmd": "emitter", "op": "duplicate", "name": "core"}),
            json!({"cmd": "emitter", "op": "rename", "name": "core_2", "to": "sparks"}),
            json!({"cmd": "control", "op": "add", "name": "spark_size",
                   "spec": {"title": "Spark size", "targets": [{"path": "sparks.quick.size"}]}}),
            json!({"cmd": "curve", "path": "sparks.rate",
                   "edit": {"op": "set", "keys": [{"t": 0.0, "value": [5.0]}, {"t": 1.0, "value": [50.0], "interp": "smooth"}]}}),
            json!({"cmd": "curve_copy", "from": "core.size", "to": "sparks.size"}),
            json!({"cmd": "text", "path": "sparks.description", "text": "made over ctl"}),
            json!({"cmd": "ron", "emitter": "sparks"}),
            json!({"cmd": "camera", "position": [5.0, 2.0, 3.0], "look_at": [0.0, 0.0, -2.0], "fov": 40.0}),
            json!({"cmd": "camera"}),
            json!({"cmd": "status"}),
            json!({"cmd": "emitter", "op": "remove", "name": "sparks"}),
            json!({"cmd": "undo"}),
            json!({"cmd": "emitter", "op": "rename", "name": "nope", "to": "x"}),
        ];
        reqs.into_iter().map(|r| c.req(r)).collect::<Vec<Value>>()
    });
    for (i, r) in replies.iter().enumerate().take(13) {
        assert_eq!(r["ok"], true, "request {i}: {r}");
    }
    assert_eq!(replies[13]["ok"], false);
    assert_eq!(replies[0]["changed"]["glow.enabled"], 0.0);
    assert!(replies[2]["message"].as_str().unwrap().contains("sparks"));
    assert_eq!(replies[4]["curve"]["keys"][1]["interp"], "smooth");
    assert!(
        replies[7]["ron"]
            .as_str()
            .unwrap()
            .contains("made over ctl")
    );
    let camera = &replies[8]["camera"];
    assert_eq!(camera["look_at"], json!([0.0, 0.0, -2.0]));
    assert_eq!(camera["fov"], 40.0);
    assert_eq!(replies[9]["camera"]["fov"], 40.0);
    let costs = replies[10]["emitters"].as_array().unwrap();
    let names: Vec<&str> = costs.iter().map(|e| e["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["core", "sparks", "glow", "haze"]);
    assert_eq!(costs[2]["enabled"], false);
    assert_eq!(costs[2]["draws"], 0);
    assert!(costs[0]["cpu_us"].is_number());
    // The undo brought `sparks` back with its control.
    let s = &app.world().resource::<Model>().0;
    let names: Vec<&str> = s.working.emitters.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["core", "sparks", "glow", "haze"]);
    assert!(s.working.controls.iter().any(|c| c.name == "spark_size"));
    assert_eq!(s.working.emitters[1].size, s.working.emitters[0].size);
    let registry = app
        .world()
        .resource::<bevy_simple_effects::EffectRegistry>();
    assert_eq!(**registry.get(thruster_flame::NAME).unwrap(), s.working);
}

/// The shipped `smoke_trail` as a new effect `name` in a file of `dir`.
fn preset_copy(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    let text = std::fs::read_to_string(
        std::path::Path::new(bevy_simple_effects::effects::DIR).join("smoke_trail.effect.ron"),
    )
    .unwrap()
    .replacen("name: \"smoke_trail\"", &format!("name: \"{name}\""), 1);
    let path = dir.join(format!("{name}.effect.ron"));
    std::fs::write(&path, text).unwrap();
    path
}

/// The session that made `missile_trail` (SE2e): a copy of a preset given its own name, texts,
/// emitters and named controls over `ctl`, then saved, read back from its file.
// spec: SFX-103, SFX-104, SFX-105
#[test]
fn the_ctl_command_line_makes_a_preset_copy_its_own() {
    let dir = std::env::temp_dir().join(format!("se_ctl_own_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = preset_copy(&dir, "trail_copy");
    let (mut child, addr) = start(&["--headless", "--effects-dir", dir.to_str().unwrap()]);
    let run = |args: &[&str]| {
        let (lines, ok) = ctl(&addr, args);
        assert!(ok, "ctl {args:?}: {lines:?}");
        lines.into_iter().next().unwrap()
    };
    // The directory's file loads a moment after the start.
    let start = Instant::now();
    while !ctl(&addr, &["open", "trail_copy"]).1 {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "trail_copy never loaded"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    run(&["text", "effect.name", "missile_exhaust"]);
    run(&[
        "text",
        "effect.description",
        "A missile's exhaust: a hot glow and its smoke.",
    ]);
    run(&["text", "effect.provenance", "original, made over ctl"]);
    run(&["emitter", "duplicate", "exhaust", "sparks"]);
    run(&[
        "text",
        "sparks.description",
        "Sparks flung from the nozzle.",
    ]);
    run(&[
        "control",
        "add",
        "spark_size",
        "--title",
        "Spark size",
        "--range",
        "0.25,4",
        "--default",
        "1",
        "--target",
        "sparks.quick.size",
    ]);
    run(&["emitter", "move", "sparks", "0"]);
    let saved = run(&["save"]);
    assert!(
        saved["message"].as_str().unwrap().contains("saved"),
        "{saved}"
    );
    let (got, _) = ctl(&addr, &["get", "--ron"]);
    let def =
        bevy_simple_effects::simple_effects::io::from_ron(&std::fs::read_to_string(&file).unwrap())
            .unwrap();
    assert_eq!(
        def,
        bevy_simple_effects::simple_effects::io::from_ron(got[0]["ron"].as_str().unwrap()).unwrap()
    );
    assert_eq!(def.name, "missile_exhaust");
    assert_eq!(def.provenance, "original, made over ctl");
    assert_eq!(def.emitters[0].name, "sparks");
    assert_eq!(def.emitters[0].description, "Sparks flung from the nozzle.");
    assert!(def.controls.iter().any(|c| c.name == "spark_size"));
    ctl(&addr, &["quit"]);
    assert!(wait_exit(&mut child));
    std::fs::remove_dir_all(dir).ok();
}

/// A viewport screenshot leaves the windows out and a crop saves its rectangle (SFX-109): in a
/// paused offscreen editor, the frame with the windows differs from the viewport shot where the
/// Effect window is, and the viewport shot is the frame with the windows hidden.
// spec: SFX-109
#[test]
fn a_viewport_screenshot_has_no_windows_and_a_crop_its_rectangle() {
    if std::env::var_os("FL_GPU_TESTS").is_none() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use crate::gpu::image_rows;
    let (mut child, addr) = start(&[
        "--offscreen",
        "--size",
        "640x360",
        "--effect",
        "thruster_flame",
    ]);
    let dir = std::env::temp_dir().join(format!("se_ctl_viewport_{}", std::process::id()));
    let shot = |name: &str, extra: &[&str]| {
        let path = dir.join(format!("{name}.png"));
        let mut args = vec!["screenshot", path.to_str().unwrap()];
        args.extend_from_slice(extra);
        let (reply, ok) = ctl(&addr, &args);
        assert!(ok, "{reply:?}");
        (image_rows::read(&path), reply[0].clone())
    };
    ctl(&addr, &["pause"]);
    ctl(&addr, &["step", "30"]);
    let (windows, _) = shot("windows", &[]);
    let (viewport, reply) = shot("viewport", &["--viewport"]);
    assert_eq!(reply["viewport"], true);
    // The next frame has its windows again.
    let (again, _) = shot("again", &[]);
    ctl(&addr, &["view", "ui=off"]);
    let (hidden, _) = shot("hidden", &[]);
    let effect_window = ((10, 40), (150, 120));
    assert!(
        windows.mean(effect_window.0, effect_window.1)
            > viewport.mean(effect_window.0, effect_window.1) + 5.0,
        "the Effect window is not in the viewport shot"
    );
    assert!(
        again.mean(effect_window.0, effect_window.1)
            > viewport.mean(effect_window.0, effect_window.1) + 5.0,
        "the windows are back on the next shot"
    );
    assert_eq!(
        viewport.differ(&hidden),
        0,
        "the viewport shot is the frame without windows"
    );
    let (crop, reply) = shot("crop", &["--viewport", "--crop", "100,50,200,120"]);
    assert_eq!(reply["size"], json!([200, 120]));
    assert_eq!(reply["frame"], json!([640, 360]));
    assert_eq!(crop.width, 200);
    assert_eq!(crop.data.len(), 200 * 120 * 4);
    let (bad, ok) = ctl(
        &addr,
        &[
            "screenshot",
            dir.join("bad.png").to_str().unwrap(),
            "--crop",
            "600,300,100,100",
        ],
    );
    assert!(!ok && bad[0]["error"].as_str().unwrap().contains("does not fit"));
    ctl(&addr, &["quit"]);
    assert!(wait_exit(&mut child));
    std::fs::remove_dir_all(dir).ok();
}

// spec: SFX-191
#[test]
fn a_spawn_rule_s_effect_is_text_checked_against_the_known_effects() {
    let (mut app, addr) = control_app(EditorConfig::default());
    let replies = drive(&mut app, addr, |addr, _| {
        let mut c = Client::connect(addr);
        let reqs = [
            json!({"cmd": "set", "values": [["core.spawn_effects", 1], ["core.spawn_effects[0].on", "burst"]]}),
            json!({"cmd": "text", "path": "core.spawn_effects[0].effect", "text": "sparks"}),
            json!({"cmd": "text", "path": "core.spawn_effects[0].effect", "text": "no_such_effect"}),
            json!({"cmd": "text", "path": "core.spawn_effects[3].effect", "text": "sparks"}),
            json!({"cmd": "ron", "emitter": "core"}),
            json!({"cmd": "undo"}),
        ];
        reqs.into_iter().map(|r| c.req(r)).collect::<Vec<Value>>()
    });
    assert_eq!(replies[0]["ok"], true, "{}", replies[0]);
    assert_eq!(replies[1]["ok"], true, "{}", replies[1]);
    // An unknown effect and a rule that is not there are refused (nothing changes).
    assert_eq!(replies[2]["ok"], false);
    assert!(
        replies[2]["error"]
            .as_str()
            .unwrap()
            .contains("no_such_effect")
    );
    assert_eq!(replies[3]["ok"], false);
    let ron = replies[4]["ron"].as_str().unwrap();
    assert!(ron.contains("effect: \"sparks\""), "{ron}");
    assert!(ron.contains("on: Burst"), "{ron}");
    // The undo took the name back; the rule stays.
    let s = &app.world().resource::<Model>().0;
    let rule = &s.working.emitters[0].spawn_effects[0];
    assert_eq!(rule.effect, "");
    assert_eq!(rule.on, bevy_simple_effects::simple_effects::SpawnOn::Burst);
}

// spec: SFX-193
#[test]
fn a_mesh_particles_path_is_text_once_the_emitter_draws_a_mesh() {
    let (mut app, addr) = control_app(EditorConfig::default());
    let replies = drive(&mut app, addr, |addr, _| {
        let mut c = Client::connect(addr);
        let reqs = [
            json!({"cmd": "text", "path": "core.mesh.path", "text": "rock.glb#Mesh0"}),
            json!({"cmd": "set", "values": [["core.mesh", 1], ["core.mesh.shape", "asset"], ["core.mesh.orient", "velocity"]]}),
            json!({"cmd": "text", "path": "core.mesh.path", "text": "rock.glb#Mesh0"}),
            json!({"cmd": "ron", "emitter": "core"}),
            json!({"cmd": "undo"}),
        ];
        reqs.into_iter().map(|r| c.req(r)).collect::<Vec<Value>>()
    });
    // Refused while the emitter has no mesh (nothing changes).
    assert_eq!(replies[0]["ok"], false, "{}", replies[0]);
    assert!(replies[0]["error"].as_str().unwrap().contains("no mesh"));
    assert_eq!(replies[1]["ok"], true, "{}", replies[1]);
    assert_eq!(replies[2]["ok"], true, "{}", replies[2]);
    let ron = replies[3]["ron"].as_str().unwrap();
    assert!(ron.contains("path: \"rock.glb#Mesh0\""), "{ron}");
    assert!(ron.contains("shape: Asset"), "{ron}");
    assert!(ron.contains("orient: Velocity"), "{ron}");
    // The undo took the path back; the mesh stays.
    let s = &app.world().resource::<Model>().0;
    let mesh = s.working.emitters[0].appearance.mesh.as_ref().unwrap();
    assert_eq!(mesh.path, "");
    assert_eq!(
        mesh.shape,
        bevy_simple_effects::simple_effects::MeshShape::Asset
    );
}

// spec: SFX-230
#[test]
fn status_counts_its_age_from_the_prewarmed_start() {
    let (mut app, addr) = control_app(EditorConfig {
        effect: Some(thruster_flame::NAME.into()),
        ..EditorConfig::default()
    });
    let (set, start, later) = drive(&mut app, addr, |addr, _| {
        let mut c = Client::connect(addr);
        let set = c.req(json!({"cmd": "set", "values": [["effect.prewarm", 1.0]]}));
        c.req(json!({"cmd": "restart"}));
        c.req(json!({"cmd": "seek", "seconds": 0}));
        let start = c.req(json!({"cmd": "status"}));
        c.req(json!({"cmd": "seek", "seconds": 0.5}));
        let later = c.req(json!({"cmd": "status"}));
        c.req(json!({"cmd": "quit"}));
        (set, start, later)
    });
    assert_eq!(set["changed"]["effect.prewarm"], 1.0);
    // The start: no time yet, and the effect already full.
    assert_eq!(start["age"].as_f64().unwrap(), 0.0, "{start}");
    assert!(start["particles"]["live"].as_u64().unwrap() > 0, "{start}");
    // Half a second on: the seek's time, not the second and a half the effect has played.
    assert!(
        (later["age"].as_f64().unwrap() - 0.5).abs() < 1e-4,
        "{later}"
    );
}

// spec: SFX-240, SFX-236, SFX-280
#[test]
fn a_follow_and_its_preview_target_are_set_over_the_connection() {
    let (mut app, addr) = control_app(EditorConfig {
        effect: Some(thruster_flame::NAME.into()),
        ..EditorConfig::default()
    });
    let (set, view, bad, list, got) = drive(&mut app, addr, |addr, _| {
        let mut c = Client::connect(addr);
        let set = c.req(json!({"cmd": "set", "values": [["core.offset.follow", "target0"]]}));
        let view = c.req(json!({"cmd": "view", "set": [["target0", "1,2,3"]]}));
        // All or none: the bad point refuses the scene change with it.
        let bad = c.req(json!({"cmd": "view", "set": [["scene", "pbr"], ["target1", "1,2"]]}));
        let list = c.req(json!({"cmd": "view", "set": []}));
        let got = c.req(json!({"cmd": "get", "paths": ["core.offset.follow"]}));
        c.req(json!({"cmd": "quit"}));
        (set, view, bad, list, got)
    });
    assert_eq!(set["ok"], true, "{set}");
    assert_eq!(view["changed"]["view.target0"], "1,2,3", "{view}");
    assert_eq!(bad["ok"], false, "{bad}");
    let listed = list["view"].as_array().unwrap();
    let value = |key: &str| listed.iter().find(|v| v["key"] == key).unwrap()["value"].clone();
    assert_eq!(value("target0"), "1,2,3");
    assert_eq!(value("target1"), "off");
    assert_ne!(value("scene"), "pbr", "refused whole");
    assert_eq!(got["choices"]["core.offset.follow"], "target0", "{got}");
    // The running copy has the point (SFX-280: raised with the lifted origin); the model
    // holds the follow in the definition.
    let model = &app.world().resource::<simple_effects_editor::Model>().0;
    assert_eq!(model.targets[0], Some([1.0, 2.0, 3.0]));
    assert_eq!(model.working.emitters[0].follow.len(), 1);
    let up = simple_effects_editor::model::node_height(model);
    let mut q = app
        .world_mut()
        .query::<&bevy_simple_effects::EffectTargets>();
    let targets: Vec<_> = q.iter(app.world()).collect();
    assert_eq!(
        targets,
        [&bevy_simple_effects::EffectTargets::point(
            bevy::prelude::Vec3::new(1.0, 2.0 + up, 3.0)
        )]
    );
}

/// The effects directory a running editor reports (`list`'s `dir`), then the editor quit.
fn reported_effects_dir(cwd: Option<&std::path::Path>, flags: &[&str]) -> Option<String> {
    let (mut child, addr) = start_in(cwd, flags);
    let (lines, ok) = ctl(&addr, &["list"]);
    assert!(ok, "{lines:?}");
    let dir = lines[0]["dir"].as_str().map(String::from);
    assert!(ctl(&addr, &["quit"]).1);
    assert!(wait_exit(&mut child));
    dir
}

// spec: SFX-083
#[test]
fn the_editor_opens_the_folder_of_the_place_it_starts_in() {
    let real = |p: &std::path::Path| p.canonicalize().unwrap();
    // In the library's repository (the tests run inside it): its presets.
    let shipped = real(std::path::Path::new(bevy_simple_effects::effects::DIR));
    let dir = reported_effects_dir(None, &["--headless"]).expect("the presets' directory");
    assert_eq!(real(std::path::Path::new(&dir)), shipped);

    // In a project with `assets/effects`: that folder, and its file is listed.
    let project = std::env::temp_dir().join(format!("se_ctl_project_{}", std::process::id()));
    let effects = project.join("assets/effects");
    std::fs::create_dir_all(&effects).unwrap();
    preset_copy(&effects, "project_trail");
    let dir = reported_effects_dir(Some(&project), &["--headless"]).expect("the project's");
    assert_eq!(real(std::path::Path::new(&dir)), real(&effects));
    // Named on the command line, the directory is the one named, or none.
    assert_eq!(
        reported_effects_dir(Some(&project), &["--headless", "--effects-dir", "none"]),
        None
    );

    // Anywhere else: no directory, and a save says how to get one instead of writing into
    // the presets.
    let empty = std::env::temp_dir().join(format!("se_ctl_nowhere_{}", std::process::id()));
    std::fs::create_dir_all(&empty).unwrap();
    let (mut child, addr) = start_in(Some(&empty), &["--headless"]);
    let (lines, ok) = ctl(&addr, &["list"]);
    assert!(ok, "{lines:?}");
    assert!(lines[0]["dir"].is_null(), "{lines:?}");
    let (lines, ok) = ctl(&addr, &["save_as", "nowhere_copy"]);
    assert!(!ok, "{lines:?}");
    assert!(
        lines[0]["error"]
            .as_str()
            .unwrap()
            .contains("--effects-dir"),
        "{lines:?}"
    );
    assert!(ctl(&addr, &["quit"]).1);
    assert!(wait_exit(&mut child));
    assert!(!shipped.join("nowhere_copy.effect.ron").exists());
    let _ = std::fs::remove_dir_all(&project);
    let _ = std::fs::remove_dir_all(&empty);
}

// spec: SFX-037
#[test]
fn the_reply_to_quit_is_on_its_connection_before_the_editor_may_exit() {
    let server = ControlServer::bind("127.0.0.1:0").unwrap();
    let mut client = TcpStream::connect(server.addr).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    // The next request of the connection, as the editor's frame takes it.
    let next = |server: &ControlServer| {
        let start = Instant::now();
        loop {
            if let Some(one) = server.incoming().pop() {
                return one;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "no request");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    writeln!(client, "{}", json!({"cmd": "quit"})).unwrap();
    let quit = next(&server);
    // Nothing is reported written before the editor has answered.
    assert!(!server.reply_written(Duration::from_millis(50)));
    quit.reply
        .send(json!({"ok": true, "quit": true}).to_string())
        .unwrap();
    // The editor waits here before it exits: the reply is on the connection then.
    assert!(server.reply_written(Duration::from_secs(10)));
    let mut read = BufReader::new(client.try_clone().unwrap());
    let mut line = String::new();
    read.read_line(&mut line).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&line).unwrap()["quit"], true);

    // Only `quit` is waited for: another request's reply reports nothing.
    writeln!(client, "{}", json!({"cmd": "status"})).unwrap();
    let status = next(&server);
    status.reply.send(json!({"ok": true}).to_string()).unwrap();
    line.clear();
    read.read_line(&mut line).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&line).unwrap()["ok"], true);
    assert!(!server.reply_written(Duration::from_millis(50)));
}

// spec: SFX-037
#[test]
fn the_command_line_gets_its_answer_to_quit_every_time() {
    // The reply raced the exit: `ctl quit` failed once in a while, mostly on a busy machine.
    for round in 0..10 {
        let (mut child, addr) = start(&["--headless"]);
        let (lines, ok) = ctl(&addr, &["quit"]);
        assert!(ok && lines[0]["quit"] == true, "round {round}: {lines:?}");
        assert!(wait_exit(&mut child), "round {round}");
    }
}

/// A stand-in for the editor on a free local port: it takes one connection, reads its
/// request line and hands the connection to `answer`. Its address, and the request line once
/// `answer` returned.
fn stand_in(
    answer: impl FnOnce(&mut TcpStream) + Send + 'static,
) -> (String, std::thread::JoinHandle<String>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let served = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = String::new();
        BufReader::new(stream.try_clone().unwrap())
            .read_line(&mut request)
            .unwrap();
        answer(&mut stream);
        request
    });
    (addr, served)
}

/// `simple_effects_editor ctl --addr ADDR ARGS…` to its end: what it printed, as text, and its
/// exit code. (Not [`ctl`]: what is printed here need not be JSON lines.)
fn ctl_text(addr: &str, args: &[&str]) -> (String, Option<i32>) {
    let out = Command::new(BIN)
        .args(["ctl", "--addr", addr])
        .args(args)
        .stderr(Stdio::null())
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        out.status.code(),
    )
}

/// Writes `bytes` times `x` to `stream`, no line end; whether all of it was taken.
fn write_xs(stream: &mut TcpStream, bytes: usize) -> bool {
    let chunk = [b'x'; 1 << 16];
    let mut left = bytes;
    while left > 0 {
        let n = left.min(chunk.len());
        if stream.write_all(&chunk[..n]).is_err() {
            return false;
        }
        left -= n;
    }
    stream.flush().is_ok()
}

/// Waits until the other end of `stream` has closed it, at most 20 s; whether it has.
fn closed_by_the_other_end(stream: &mut TcpStream) -> bool {
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let mut byte = [0u8; 1];
    match std::io::Read::read(stream, &mut byte) {
        Ok(0) => true,
        Ok(_) => false,
        // Still open after the wait; any other error is the reset of a client that left
        // with bytes unread.
        Err(e) => !matches!(
            e.kind(),
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
        ),
    }
}

/// Asserts that a `ctl` printed exactly `expected` and failed. The lengths first: what was
/// printed instead may be as long as the limit.
fn assert_refused(what: &str, (printed, code): (String, Option<i32>), expected: &str) {
    assert_eq!(
        printed.len(),
        expected.len(),
        "{what}: nothing else is printed, nothing of the long line"
    );
    assert!(printed == expected, "{what}: {printed}");
    assert_eq!(code, Some(1), "{what}");
}

// spec: SFX-038
#[test]
fn the_command_line_refuses_a_reply_line_over_its_limit() {
    use simple_effects_editor::control::cli::{MAX_REPLY_LINE, too_long};
    let refusal = format!(
        "{}\n",
        json!({"ok": false, "error": too_long(MAX_REPLY_LINE)})
    );
    assert!(refusal.contains(&MAX_REPLY_LINE.to_string()), "{refusal}");

    // A line that does not end: the limit's bytes and two more, and then the stand-in keeps
    // the connection open. The command line leaves without the line's end.
    let (left_tx, left) = mpsc::channel();
    let (addr, served) = stand_in(move |stream| {
        let sent = write_xs(stream, MAX_REPLY_LINE + 2);
        left_tx
            .send(sent && closed_by_the_other_end(stream))
            .unwrap();
    });
    assert_refused("a line without end", ctl_text(&addr, &["status"]), &refusal);
    assert!(served.join().unwrap().contains(r#""cmd":"status""#));
    assert!(
        left.recv().unwrap(),
        "the command line took the limit's bytes and left before the stand-in closed"
    );

    // One byte over the limit, with its line end and an ok reply after it: refused as well,
    // and what follows is not read as the reply.
    let (addr, served) = stand_in(|stream| {
        write_xs(stream, MAX_REPLY_LINE + 1);
        let _ = writeln!(stream, "\n{}", json!({"ok": true}));
        closed_by_the_other_end(stream);
    });
    assert_refused("one byte over", ctl_text(&addr, &["status"]), &refusal);
    served.join().unwrap();

    // In a watch: the lines before it stay printed, then the refusal and the failure.
    let ack = json!({"ok": true, "watching": "all"}).to_string();
    let event = json!({"event": "action", "frame": 1, "source": "user"}).to_string();
    let lines = format!("{ack}\n{event}\n");
    let (addr, served) = stand_in(move |stream| {
        stream.write_all(lines.as_bytes()).unwrap();
        write_xs(stream, MAX_REPLY_LINE + 2);
        closed_by_the_other_end(stream);
    });
    assert_refused(
        "in a watch",
        ctl_text(&addr, &["watch"]),
        &format!("{ack}\n{event}\n{refusal}"),
    );
    assert!(served.join().unwrap().contains(r#""cmd":"watch""#));
}

// spec: SFX-038
#[test]
fn the_command_line_prints_a_reply_within_its_limit() {
    use simple_effects_editor::control::cli::MAX_REPLY_LINE;
    use simple_effects_editor::control::server::MAX_LINE;
    // A reply longer than a request may be, as `params` of a large effect is: printed whole.
    let long = json!({"ok": true, "pad": "p".repeat(2 * MAX_LINE)}).to_string();
    assert!(long.len() > MAX_LINE && long.len() < MAX_REPLY_LINE);
    let line = long.clone();
    let (addr, served) = stand_in(move |stream| {
        writeln!(stream, "{line}").unwrap();
        closed_by_the_other_end(stream);
    });
    let (printed, code) = ctl_text(&addr, &["status"]);
    assert_eq!(code, Some(0));
    assert!(printed == format!("{long}\n"), "{} bytes", printed.len());
    served.join().unwrap();

    // A refusal of the editor's: printed, and the failure.
    let no = json!({"ok": false, "error": "no"}).to_string();
    let line = no.clone();
    let (addr, served) = stand_in(move |stream| {
        writeln!(stream, "{line}").unwrap();
    });
    assert_eq!(ctl_text(&addr, &["status"]), (format!("{no}\n"), Some(1)));
    served.join().unwrap();

    // The real editor's longest kind of reply, every parameter of the shown effect.
    let (mut child, addr) = start(&["--headless", "--effect", "thruster_flame"]);
    let (printed, code) = ctl_text(&addr, &["params"]);
    assert_eq!(code, Some(0));
    assert_eq!(printed.lines().count(), 1);
    let params: Value = serde_json::from_str(printed.trim_end()).unwrap();
    assert!(
        params["params"].as_array().unwrap().len() > 100,
        "{}",
        printed.len()
    );
    assert!(ctl(&addr, &["quit"]).1);
    assert!(wait_exit(&mut child));
}

// spec: SFX-280, SFX-279
#[test]
fn the_preview_height_and_the_lift_are_set_over_the_connection() {
    let (mut app, addr) = control_app(EditorConfig::default());
    let replies = drive(&mut app, addr, |addr, _| {
        let mut c = Client::connect(addr);
        let reqs = [
            json!({"cmd": "status"}),
            json!({"cmd": "set", "values": [["effect.preview_height", 2.5]]}),
            json!({"cmd": "status"}),
            json!({"cmd": "view", "set": [["lift", "0.5"]]}),
            json!({"cmd": "status"}),
            json!({"cmd": "view", "set": [["lift", "-1"]]}),
            json!({"cmd": "undo"}),
            json!({"cmd": "view", "set": [["lift", "auto"]]}),
            json!({"cmd": "status"}),
            json!({"cmd": "get", "paths": ["effect.preview_height"]}),
        ];
        let out: Vec<Value> = reqs.into_iter().map(|r| c.req(r)).collect();
        c.req(json!({"cmd": "quit"}));
        out
    });
    assert_eq!(replies[0]["lift"], 1.2, "{}", replies[0]);
    assert_eq!(replies[1]["ok"], true, "{}", replies[1]);
    assert_eq!(replies[2]["lift"], 2.5);
    let undo = replies[2]["undo"].clone();
    assert_eq!(replies[3]["changed"]["view.lift"], 0.5, "{}", replies[3]);
    assert_eq!(replies[4]["lift"], 0.5);
    assert_eq!(replies[4]["undo"], undo, "a view setting: no undo step");
    assert_eq!(replies[4]["dirty"], replies[2]["dirty"]);
    assert_eq!(replies[5]["ok"], false, "{}", replies[5]);
    // The undo took the edit of the height back, not the view's lift.
    assert_eq!(replies[6]["ok"], true);
    assert_eq!(replies[8]["lift"], 1.2);
    assert_eq!(
        replies[9]["values"]["effect.preview_height"], 1.2,
        "{}",
        replies[9]
    );
    let model = &app.world().resource::<simple_effects_editor::Model>().0;
    assert_eq!(model.lift, None);
    let mut q = app.world_mut().query::<(
        &simple_effects_editor::scene::EffectCopy,
        &bevy::prelude::GlobalTransform,
    )>();
    let ys: Vec<f32> = q
        .iter(app.world())
        .map(|(_, t)| t.translation().y)
        .collect();
    assert_eq!(ys, [1.2]);
}

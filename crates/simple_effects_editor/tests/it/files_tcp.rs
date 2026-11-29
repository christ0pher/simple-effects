//! The editor over a real effects directory, driven over TCP (spec simple_effects.md
//! SFX-083..SFX-085): the files listed, `save` and `save_as` written and read back, an outside
//! edit shown live or waiting for `reload`, each request its own undo step, and `curve` on the
//! inner curve nearest the live input.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::effects::{BUILTINS, laser_beam};
use bevy_simple_effects::simple_effects::{io, param};
use bevy_simple_effects::{EffectFilesPlugin, SimpleEffectsPlugin};
use serde_json::{Value, json};
use simple_effects_editor::config::EditorConfig;
use simple_effects_editor::control::server::ControlServer;
use simple_effects_editor::{EditorPlugin, Model};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A directory with the flame's and the laser's files.
fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("editor_files_{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for b in BUILTINS
        .iter()
        .filter(|b| matches!(b.name, "thruster_flame" | "laser_beam"))
    {
        std::fs::write(d.join(b.file), b.text).unwrap();
    }
    d
}

/// A headless editor over `dir` with hot reload (polled every 10 ms) and its control server.
fn editor(dir: &Path) -> (App, SocketAddr) {
    let mut app = App::new();
    let mut files = EffectFilesPlugin::new(dir).hot_reload(true);
    files.poll = Duration::from_millis(10);
    files.register = false;
    app.add_plugins(files)
        .add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            TransformPlugin,
            bevy::input::InputPlugin,
            SimpleEffectsPlugin::headless(),
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )));
    app.add_plugins(EditorPlugin::headless(EditorConfig {
        effect: Some("thruster_flame".into()),
        effects_dir: Some(dir.to_path_buf()),
        export_dir: dir.join("out"),
        control: Some("127.0.0.1:0".into()),
        ..EditorConfig::default()
    }));
    app.update();
    let addr = app.world().resource::<ControlServer>().addr;
    (app, addr)
}

struct Client {
    lines: std::io::Lines<BufReader<TcpStream>>,
    out: TcpStream,
}

impl Client {
    fn req(&mut self, v: Value) -> Value {
        writeln!(self.out, "{v}").unwrap();
        serde_json::from_str(&self.lines.next().expect("closed").unwrap()).unwrap()
    }

    /// Asks again (a few ms apart) until `done` holds of the reply; at most 10 s.
    fn until(&mut self, v: Value, what: &str, done: impl Fn(&Value) -> bool) -> Value {
        let start = Instant::now();
        loop {
            let r = self.req(v.clone());
            if done(&r) {
                return r;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "{what}: {r}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// Runs the app until `client` returns.
fn drive<T: Send + 'static>(
    app: &mut App,
    addr: SocketAddr,
    client: impl FnOnce(Client) -> T + Send + 'static,
) -> T {
    let handle = std::thread::spawn(move || {
        let s = TcpStream::connect(addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        client(Client {
            out: s.try_clone().unwrap(),
            lines: BufReader::new(s).lines(),
        })
    });
    let start = Instant::now();
    while !handle.is_finished() {
        app.update();
        std::thread::sleep(Duration::from_millis(1));
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "the client hangs"
        );
    }
    handle.join().unwrap()
}

fn value(r: &Value, path: &str) -> f64 {
    r["values"][path].as_f64().unwrap_or(f64::NAN)
}

// spec: SFX-083, SFX-085
#[test]
fn save_and_save_as_write_files_the_list_shows() {
    let d = dir("save");
    let (mut app, addr) = editor(&d);
    let (list, saved, save_as, list2, undone) = drive(&mut app, addr, |mut c| {
        let list = c.until(json!({"cmd": "list"}), "the files", |r| {
            r["files"].as_array().is_some_and(|f| f.len() == 2)
        });
        assert_eq!(
            c.req(json!({"cmd": "open", "target": "laser_beam.effect.ron"}))["ok"],
            true
        );
        let set = c.req(json!({"cmd": "set", "values": [["bolt.look.glow", 1.25]]}));
        assert_eq!(set["ok"], true, "{set}");
        let saved = c.req(json!({"cmd": "save"}));
        let save_as = c.req(json!({"cmd": "save_as", "name": "laser_red"}));
        let list2 = c.until(json!({"cmd": "list"}), "the new file", |r| {
            r["files"].as_array().is_some_and(|f| f.len() == 3)
        });
        // SFX-085: two requests setting one path are two undo steps.
        c.req(json!({"cmd": "set", "values": [["bolt.speed_jitter", 0.3]]}));
        c.req(json!({"cmd": "set", "values": [["bolt.speed_jitter", 0.6]]}));
        c.req(json!({"cmd": "undo"}));
        let undone = c.req(json!({"cmd": "get", "paths": ["bolt.speed_jitter"]}));
        (list, saved, save_as, list2, undone)
    });
    assert_eq!(list["dir"], d.display().to_string());
    assert_eq!(list["files"][1]["effect"], "thruster_flame");
    assert_eq!(list["files"][1]["shown"], true);
    assert_eq!(saved["ok"], true, "{saved}");
    let path = d.join("laser_beam.effect.ron");
    assert_eq!(
        saved["message"],
        format!("saved {}", path.display()),
        "{saved}"
    );
    let file = io::from_ron(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(param::get(&file, "bolt.look.glow"), Some(1.25));
    assert_eq!(save_as["ok"], true, "{save_as}");
    let red =
        io::from_ron(&std::fs::read_to_string(d.join("laser_red.effect.ron")).unwrap()).unwrap();
    assert_eq!(red.name, "laser_red");
    assert_eq!(param::get(&red, "bolt.look.glow"), Some(1.25));
    let names: Vec<&str> = list2["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "laser_beam.effect.ron",
            "laser_red.effect.ron",
            "thruster_flame.effect.ron"
        ]
    );
    assert!(
        (value(&undone, "bolt.speed_jitter") - 0.3).abs() < 1e-6,
        "{undone}"
    );
    // Not a shipped directory: no backup.
    assert!(!d.join("out/backups").exists());
}

// spec: SFX-084, SFX-085
#[test]
fn an_outside_edit_shows_live_and_waits_for_reload_while_there_are_edits() {
    let d = dir("outside");
    let (mut app, addr) = editor(&d);
    let laser = d.join("laser_beam.effect.ron");
    let edit = move |tail: f32| {
        let mut def = laser_beam::def();
        param::set(&mut def, "bolt.look.tail", tail).unwrap();
        std::fs::write(&laser, io::to_ron(&def).unwrap()).unwrap();
    };
    let (live, waiting, kept, reloaded, curve) = drive(&mut app, addr, move |mut c| {
        c.until(json!({"cmd": "list"}), "the files", |r| {
            r["files"].as_array().is_some_and(|f| f.len() == 2)
        });
        c.req(json!({"cmd": "select", "name": "laser_beam"}));
        // No unsaved edits: the file's change shows.
        edit(3.0);
        let live = c.until(
            json!({"cmd": "get", "paths": ["bolt.look.tail"]}),
            "the live edit",
            |r| (value(r, "bolt.look.tail") - 3.0).abs() < 1e-6,
        );
        // With unsaved edits: it waits.
        c.req(json!({"cmd": "set", "values": [["bolt.size", 0.6]]}));
        edit(4.0);
        let waiting = c.until(json!({"cmd": "status"}), "the waiting edit", |r| {
            r["changed_on_disk"] == true
        });
        let kept = c.req(json!({"cmd": "get", "paths": ["bolt.look.tail", "bolt.size"]}));
        let reloaded = c.req(json!({"cmd": "reload"}));
        let after = c.req(json!({"cmd": "get", "paths": ["bolt.look.tail", "bolt.size"]}));
        // SFX-085: `curve` without --inner opens the inner curve nearest the live input
        // (the flame's colour at intensity 1: the second).
        c.req(json!({"cmd": "select", "name": "thruster_flame"}));
        let curve = c.req(json!({"cmd": "curve", "path": "core.color", "edit": {"op": "get"}}));
        (live, waiting, kept, (reloaded, after), curve)
    });
    assert!((value(&live, "bolt.look.tail") - 3.0).abs() < 1e-6);
    assert_eq!(waiting["dirty"], true, "{waiting}");
    assert!(
        (value(&kept, "bolt.look.tail") - 3.0).abs() < 1e-6,
        "{kept}"
    );
    assert!((value(&kept, "bolt.size") - 0.6).abs() < 1e-6, "{kept}");
    let (reloaded, after) = reloaded;
    assert_eq!(reloaded["ok"], true, "{reloaded}");
    assert!(
        (value(&after, "bolt.look.tail") - 4.0).abs() < 1e-6,
        "{after}"
    );
    assert!((value(&after, "bolt.size") - 0.45).abs() < 1e-6, "{after}");
    assert_eq!(curve["curve"]["inner"], 1, "{curve}");
    let s = &app.world().resource::<Model>().0;
    assert!(s.pending.is_none());
}

//! `ctl run` scripts and snapshots (spec docs/spec.md SFX-316, SFX-317).

use bevy_simple_effects::effects::thruster_flame;
use serde_json::Value;
use simple_effects_editor::EditorAction as A;
use simple_effects_editor::config::EditorConfig;
use simple_effects_editor::control::cli;
use simple_effects_editor::model::{EditorState, update};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

// spec: SFX-316
#[test]
fn words_keep_quotes_together() {
    let w = |l: &str| cli::words(l).unwrap();
    assert_eq!(w("set  a=1 b=2"), ["set", "a=1", "b=2"]);
    assert_eq!(
        w("text effect.description 'two words' \"and more\""),
        ["text", "effect.description", "two words", "and more"]
    );
    assert_eq!(w("x ''"), ["x", ""]);
    assert_eq!(w("a'b c'd"), ["ab cd"]);
    assert!(cli::words("say 'open").is_err());
}

// spec: SFX-316
#[test]
fn a_script_is_one_run_request() {
    let r = cli::run_request(
        "# tune\n\nset core.size=2\nsfx set 'core.speed_jitter=0.3'\nctl curve core.size preset pop\n",
    )
    .unwrap();
    assert_eq!(r["cmd"], "run");
    let reqs = r["requests"].as_array().unwrap();
    assert_eq!(reqs.len(), 3);
    assert_eq!(reqs[0]["cmd"], "set");
    assert_eq!(reqs[1]["values"][0][0], "core.speed_jitter");
    assert_eq!(reqs[2]["cmd"], "curve");
    for (text, line) in [
        ("set a=1\nfrobnicate\n", "line 2"),
        ("set a=1\nrun other.sfx\n", "line 2"),
        ("snapshot save a\n", "line 1"),
        ("set a=1\n\nsay 'open\n", "line 3"),
        ("set a=1\napply - --emitter x\n", "line 2"),
    ] {
        let e = cli::run_request(text).unwrap_err();
        assert!(e.starts_with(line), "{text:?}: {e}");
    }
    assert!(cli::run_request("# nothing\n\n").is_err());
    // The protocol reads it back.
    let req = simple_effects_editor::control::protocol::parse_request(&r.to_string()).unwrap();
    assert!(matches!(
        req,
        simple_effects_editor::control::protocol::Request::Run { .. }
    ));
}

fn state() -> EditorState {
    let mut lib = BTreeMap::new();
    lib.insert(thruster_flame::NAME.to_string(), thruster_flame::def());
    EditorState::new(&EditorConfig::default(), lib)
}

fn set(path: &str, value: f32) -> A {
    A::SetParam {
        path: path.into(),
        value,
    }
}

// spec: SFX-316
#[test]
fn a_group_is_one_undo_step() {
    let mut s = state();
    let original = s.working.clone();
    update(&mut s, set("core.speed_jitter", 0.1));
    update(&mut s, A::Commit);
    let before = s.working.clone();
    let depth = s.undo_depth();
    update(
        &mut s,
        A::Group(vec![
            set("core.capacity", 99.0),
            set("core.speed_jitter", 0.4),
            set("glow.capacity", 7.0),
        ]),
    );
    assert_eq!(s.undo_depth(), depth + 1);
    assert_ne!(s.working, before);
    let after = s.working.clone();
    update(&mut s, A::Undo);
    assert_eq!(s.working, before, "one undo takes the whole group back");
    update(&mut s, A::Redo);
    assert_eq!(s.working, after);
    // Closed: the next edit, even of the group's last path, is its own step.
    update(&mut s, set("glow.capacity", 8.0));
    update(&mut s, A::Undo);
    assert_eq!(s.working, after);
    update(&mut s, A::Undo);
    update(&mut s, A::Undo);
    assert_eq!(s.working, original);
    // A group that changes nothing leaves the steps alone.
    let depth = s.undo_depth();
    update(&mut s, A::Group(vec![A::Commit]));
    assert_eq!(s.undo_depth(), depth);
}

// spec: SFX-316
#[test]
fn a_group_is_all_or_none_and_edits_only() {
    use simple_effects_editor::model::try_update;
    let mut s = state();
    update(&mut s, set("core.speed_jitter", 0.1));
    update(&mut s, A::Commit);
    update(&mut s, set("core.speed_jitter", 0.2));
    update(&mut s, A::Undo);
    let (working, undo, redo) = (s.working.clone(), s.undo_depth(), s.redo_depth());
    assert_eq!(redo, 1);
    // Something that is not an edit of the shown effect: refused, nothing changed.
    for not_edit in [A::SelectEffect(0), A::Undo, A::Redo, A::Save, A::Seek(1.0)] {
        let name = not_edit.name();
        let e =
            try_update(&mut s, A::Group(vec![set("core.capacity", 99.0), not_edit])).unwrap_err();
        assert!(e.contains(&name), "{e}");
        assert_eq!(s.working, working);
        assert_eq!((s.undo_depth(), s.redo_depth()), (undo, redo));
    }
    // A refusal halfway: the edits before it are taken back too.
    try_update(
        &mut s,
        A::Group(vec![
            set("core.capacity", 99.0),
            set("no_such_emitter.capacity", 1.0),
        ]),
    )
    .unwrap_err();
    assert_eq!(s.working, working);
    assert_eq!((s.undo_depth(), s.redo_depth()), (undo, redo));
    // Changed and changed back: the undo and redo steps as they were.
    let cap = s.working.emitters[0].capacity as f32;
    let first = s.working.emitters[0].name.clone();
    try_update(
        &mut s,
        A::Group(vec![
            set(&format!("{first}.capacity"), cap + 5.0),
            set(&format!("{first}.capacity"), cap),
        ]),
    )
    .unwrap();
    assert_eq!(s.working, working);
    assert_eq!((s.undo_depth(), s.redo_depth()), (undo, redo));
    assert!(A::Group(vec![A::Commit, set("a", 1.0)]).is_edit());
    assert!(!A::Group(vec![A::Commit, A::NextEffect]).is_edit());
}

// spec: SFX-317
#[test]
fn snapshot_places_and_names() {
    use std::path::PathBuf;
    assert_eq!(
        cli::snapshot_dir(Some("d".into()), Some("e".into())),
        PathBuf::from("d")
    );
    assert_eq!(
        cli::snapshot_dir(None, Some("e".into())),
        PathBuf::from("e")
    );
    assert_eq!(
        cli::snapshot_dir(None, Some(String::new())),
        PathBuf::from("target/simple_effects_editor/snapshots")
    );
    assert!(cli::snapshot_name("before-2_x").is_ok());
    for bad in ["", "../x", "a b", "a.b", "a/b"] {
        assert!(cli::snapshot_name(bad).is_err(), "{bad}");
    }
}

const BIN: &str = env!("CARGO_BIN_EXE_simple_effects_editor");

fn ctl(addr: &str, args: &[&str]) -> Value {
    let out = Command::new(BIN)
        .args(["ctl", "--addr", addr])
        .args(args)
        .stderr(Stdio::null())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str(text.lines().next().unwrap_or("null")).unwrap()
}

// spec: SFX-316, SFX-317
#[test]
fn a_script_and_snapshots_against_the_editor() {
    let mut child = crate::control_tcp::Editor(
        Command::new(BIN)
            .args([
                "--headless",
                "--effect",
                "thruster_flame",
                "--control",
                "127.0.0.1:0",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let mut first = String::new();
    BufReader::new(child.0.stdout.as_mut().unwrap())
        .read_line(&mut first)
        .unwrap();
    let addr = serde_json::from_str::<Value>(&first).unwrap()["addr"]
        .as_str()
        .unwrap()
        .to_string();
    let dir = std::env::temp_dir().join(format!("sfx-scripts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let snaps = dir.join("snaps");
    let snaps = snaps.to_str().unwrap();
    assert_eq!(
        ctl(&addr, &["snapshot", "save", "start", "--dir", snaps])["ok"],
        true
    );
    let script = dir.join("edit.sfx");
    std::fs::write(
        &script,
        "# two edits\nset core.capacity=99\nset core.speed_jitter=0.4\n",
    )
    .unwrap();
    let r = ctl(&addr, &["run", script.to_str().unwrap()]);
    assert_eq!(r["ok"], true, "{r}");
    let c = ctl(&addr, &["snapshot", "compare", "start", "--dir", snaps]);
    let paths: Vec<&str> = c["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["core.capacity", "core.speed_jitter"]);
    // One undo takes the run back.
    assert_eq!(ctl(&addr, &["undo"])["ok"], true);
    let c = ctl(&addr, &["snapshot", "compare", "start", "--dir", snaps]);
    assert_eq!(c["changes"], serde_json::json!([]));
    // All or none: a refused second line changes nothing.
    std::fs::write(&script, "set core.capacity=50\nset core.nope=1\n").unwrap();
    let r = ctl(&addr, &["run", script.to_str().unwrap()]);
    assert_eq!(r["ok"], false);
    assert!(
        r["error"]
            .as_str()
            .is_some_and(|e| e.starts_with("request 2:")),
        "{r}"
    );
    // Not edits of the shown effect: a request with no actions, a change of effect, an undo, a
    // seek. None of them gets into the run's undo step. (`sparks` is built in: the preset files
    // may still be loading.)
    for line in ["status", "select sparks", "undo", "seek 0.5"] {
        std::fs::write(&script, format!("set core.capacity=50\n{line}\n")).unwrap();
        let r = ctl(&addr, &["run", script.to_str().unwrap()]);
        assert!(
            r["error"]
                .as_str()
                .is_some_and(|e| e.contains("not an edit")),
            "{line}: {r}"
        );
    }
    assert_eq!(ctl(&addr, &["status"])["effect"], "thruster_flame");
    let c = ctl(&addr, &["snapshot", "compare", "start", "--dir", snaps]);
    assert_eq!(c["changes"], serde_json::json!([]));
    // Restore puts a snapshot back.
    ctl(&addr, &["set", "core.capacity=12"]);
    assert_eq!(
        ctl(&addr, &["snapshot", "restore", "start", "--dir", snaps])["ok"],
        true
    );
    let c = ctl(&addr, &["snapshot", "compare", "start", "--dir", snaps]);
    assert_eq!(c["changes"], serde_json::json!([]));
    assert_eq!(
        ctl(&addr, &["snapshot", "list", "--dir", snaps])["snapshots"],
        serde_json::json!(["start"])
    );
    assert_eq!(
        ctl(&addr, &["snapshot", "save", "../x", "--dir", snaps])["ok"],
        false
    );
    // A snapshot the editor refuses to apply: the reply says so, and so does the exit code.
    std::fs::write(
        std::path::Path::new(snaps).join("broken.effect.ron"),
        "(name: \"broken\", emitters: [oops",
    )
    .unwrap();
    let out = Command::new(BIN)
        .args(["ctl", "--addr", &addr])
        .args(["snapshot", "restore", "broken", "--dir", snaps])
        .stderr(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let text = String::from_utf8_lossy(&out.stdout);
    let v: Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
    assert_eq!(v["ok"], false);
    ctl(&addr, &["quit"]);
    let _ = child.0.wait();
    let _ = std::fs::remove_dir_all(&dir);
}

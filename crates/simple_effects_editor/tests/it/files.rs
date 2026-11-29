//! The editor's effect files in its functional core (spec simple_effects.md SFX-083..SFX-085):
//! the directory's files into the library, save and save-as, open, an outside edit with and
//! without unsaved edits, the picker's labels, and the `ctl` requests for them.

use bevy_simple_effects::effects::{laser_beam, thruster_flame};
use bevy_simple_effects::simple_effects::{EffectDef, io, param};
use serde_json::{Value, json};
use simple_effects_editor::config::EditorConfig;
use simple_effects_editor::control::cli;
use simple_effects_editor::control::protocol::{Plan, Request, Stats, plan};
use simple_effects_editor::model::{
    EditorAction as A, EditorState, Effect, backup_path, effect_label, update,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const DIR: &str = "/fx";

fn file(name: &str) -> PathBuf {
    Path::new(DIR).join(format!("{name}.effect.ron"))
}

/// The editor over the flame and the laser, its directory `/fx` holding both files.
fn state() -> EditorState {
    let mut lib = BTreeMap::new();
    for def in [thruster_flame::def(), laser_beam::def()] {
        lib.insert(def.name.clone(), def);
    }
    let mut s = EditorState::new(
        &EditorConfig {
            effect: Some(thruster_flame::NAME.into()),
            effects_dir: Some(DIR.into()),
            export_dir: "/out".into(),
            ..EditorConfig::default()
        },
        lib,
    );
    for def in [thruster_flame::def(), laser_beam::def()] {
        let out = update(
            &mut s,
            A::FileChanged {
                path: file(&def.name),
                def: Box::new(def),
            },
        );
        // The files as the editor has them: nothing to do.
        assert!(out.is_empty(), "{out:?}");
    }
    s
}

fn edited(s: &mut EditorState, path: &str, v: f32) {
    update(
        s,
        A::SetParam {
            path: path.into(),
            value: v,
        },
    );
    assert!(s.refused.is_none(), "{:?}", s.refused);
}

fn with(def: &EffectDef, path: &str, v: f32) -> EffectDef {
    let mut d = def.clone();
    param::set(&mut d, path, v).unwrap();
    d
}

// spec: SFX-083
#[test]
fn save_writes_the_shown_effect_to_its_file_with_a_backup_for_a_shipped_preset() {
    let mut s = state();
    edited(&mut s, "core.speed_jitter", 0.4);
    assert!(s.dirty);
    let out = update(&mut s, A::Save);
    let [
        Effect::SaveFile {
            path,
            text,
            backup,
            create,
        },
    ] = &out[..]
    else {
        panic!("{out:?}")
    };
    assert_eq!(*path, file("thruster_flame"));
    assert_eq!(io::from_ron(text).unwrap(), s.working);
    assert_eq!((backup, create), (&None, &false));
    update(&mut s, A::Saved(Ok(file("thruster_flame"))));
    assert!(!s.dirty);
    // The path as the platform writes it (`\` after the directory on Windows).
    assert_eq!(
        s.message,
        format!("saved {}", file("thruster_flame").display())
    );
    // The save read back by the directory changes nothing.
    let back = Box::new(s.working.clone());
    let out = update(
        &mut s,
        A::FileChanged {
            path: file("thruster_flame"),
            def: back,
        },
    );
    assert!(out.is_empty() && !s.dirty && s.pending.is_none());
    // A shipped preset keeps its previous version.
    s.shipped = true;
    let out = update(&mut s, A::Save);
    let [Effect::SaveFile { backup, .. }] = &out[..] else {
        panic!("{out:?}")
    };
    assert_eq!(
        backup.as_deref(),
        Some(Path::new("/out/backups/thruster_flame.effect.ron"))
    );
    assert_eq!(
        backup_path(Path::new("/out"), &file("x")),
        PathBuf::from("/out/backups/x.effect.ron")
    );
    // A failed write: refused, still dirty.
    edited(&mut s, "core.speed_jitter", 0.5);
    update(&mut s, A::Saved(Err("disk full".into())));
    assert!(s.dirty && s.refused.as_deref() == Some("save failed: disk full"));
    // An effect without a file cannot be saved.
    let mut code = EditorState::new(&EditorConfig::default(), BTreeMap::new());
    update(&mut code, A::Save);
    assert!(code.refused.unwrap().contains("save_as NAME"));
}

// spec: SFX-083
#[test]
fn save_as_makes_a_new_effect_and_file_and_never_overwrites() {
    let mut s = state();
    edited(&mut s, "core.speed_jitter", 0.3);
    let out = update(&mut s, A::SaveAs("green flame".into()));
    assert!(s.refused.is_none(), "{:?}", s.refused);
    let Some(Effect::SaveFile {
        path, text, create, ..
    }) = out.last()
    else {
        panic!("{out:?}")
    };
    assert_eq!(*path, Path::new(DIR).join("green_flame.effect.ron"));
    assert!(*create);
    let saved = io::from_ron(text).unwrap();
    assert_eq!(saved.name, "green flame");
    assert_eq!(saved.emitters[0].speed_jitter, 0.3);
    // It is shown and listed with its file; the flame keeps its own file.
    assert_eq!(s.working.name, "green flame");
    assert!(s.names.contains(&"green flame".to_string()));
    assert_eq!(s.files["green flame"], *path);
    assert!(out.contains(&Effect::Register(saved.clone())));
    update(&mut s, A::Saved(Ok(path.clone())));
    // Not over an existing file or effect, not without a name or a directory.
    for (name, why) in [
        ("laser_beam", "exists"),
        ("green flame", "exists"),
        ("  ", "needs a name"),
    ] {
        update(&mut s, A::SaveAs(name.into()));
        let refused = s.refused.clone().unwrap_or_default();
        assert!(refused.contains(why), "{name}: {refused}");
    }
    let mut no_dir = EditorState::new(&EditorConfig::default(), BTreeMap::new());
    update(&mut no_dir, A::SaveAs("x".into()));
    assert!(no_dir.refused.unwrap().contains("--effects-dir"));
}

// spec: SFX-084
#[test]
fn an_outside_edit_shows_live_or_waits_while_there_are_unsaved_edits() {
    let mut s = state();
    // Another effect's file: into the library and the registry.
    let laser = with(&laser_beam::def(), "bolt.look.glow", 1.5);
    let out = update(
        &mut s,
        A::FileChanged {
            path: file("laser_beam"),
            def: Box::new(laser.clone()),
        },
    );
    assert_eq!(out, vec![Effect::Register(laser.clone())]);
    assert_eq!(s.library["laser_beam"], laser);
    // The shown one's without edits: shown live, an undo step.
    let flame = with(&thruster_flame::def(), "core.speed_jitter", 0.6);
    let out = update(
        &mut s,
        A::FileChanged {
            path: file("thruster_flame"),
            def: Box::new(flame.clone()),
        },
    );
    assert!(out.contains(&Effect::Register(flame.clone())), "{out:?}");
    assert_eq!(s.working, flame);
    assert!(!s.dirty && s.can_undo());
    update(&mut s, A::Undo);
    assert_eq!(s.working, thruster_flame::def());
    update(&mut s, A::Redo);
    // With unsaved edits: it waits; the edits stay.
    edited(&mut s, "glow.speed_jitter", 0.1);
    let mine = s.working.clone();
    let theirs = with(&flame, "core.speed_jitter", 0.9);
    let out = update(
        &mut s,
        A::FileChanged {
            path: file("thruster_flame"),
            def: Box::new(theirs.clone()),
        },
    );
    assert!(!out.iter().any(|e| matches!(e, Effect::Register(_))));
    assert_eq!(s.working, mine);
    assert_eq!(s.pending.as_ref(), Some(&theirs));
    assert!(s.message.contains("changed on disk"), "{}", s.message);
    assert!(effect_label(&s, "thruster_flame").ends_with("(changed on disk)"));
    // Keep: the edits stay. Then another outside edit and take it.
    update(&mut s, A::KeepEdits);
    assert!(s.pending.is_none() && s.working == mine);
    update(
        &mut s,
        A::FileChanged {
            path: file("thruster_flame"),
            def: Box::new(theirs.clone()),
        },
    );
    let out = update(&mut s, A::Reload);
    assert!(out.contains(&Effect::Register(theirs.clone())));
    assert_eq!(s.working, theirs);
    assert!(!s.dirty && s.pending.is_none());
    // Undo brings the edits back.
    update(&mut s, A::Undo);
    assert_eq!(s.working, mine);
    // A reload without a waiting version reads the file; its text is checked.
    assert_eq!(
        update(&mut s, A::Reload),
        vec![Effect::ReadEffectFile(file("thruster_flame"))]
    );
    update(
        &mut s,
        A::FileText {
            path: file("thruster_flame"),
            text: Ok("EffectDef(".into()),
        },
    );
    assert!(
        s.refused
            .as_deref()
            .unwrap()
            .starts_with(&format!("{}:", file("thruster_flame").display())),
        "{:?}",
        s.refused
    );
    // A file that failed to load: its error is the message.
    update(
        &mut s,
        A::FileFailed {
            path: file("bad"),
            error: "/fx/bad.effect.ron:3:4: oops".into(),
        },
    );
    assert_eq!(s.message, "/fx/bad.effect.ron:3:4: oops");
    assert!(s.dir_files.contains(&file("bad")));
    // The shown effect's file broken, then put back as it was: nothing changes, and the
    // message no longer shows the error.
    update(
        &mut s,
        A::FileFailed {
            path: file("thruster_flame"),
            error: "/fx/thruster_flame.effect.ron:9:1: oops".into(),
        },
    );
    let same = Box::new(s.working.clone());
    let out = update(
        &mut s,
        A::FileChanged {
            path: file("thruster_flame"),
            def: same,
        },
    );
    assert_eq!(
        s.message,
        format!("{} reads again", file("thruster_flame").display())
    );
    assert_eq!(out, vec![Effect::Print(s.message.clone())]);
    assert!(s.failed_file.is_none());
}

// spec: SFX-085
#[test]
fn open_takes_an_effect_a_file_of_the_directory_or_a_path() {
    let mut s = state();
    update(&mut s, A::Open("laser_beam".into()));
    assert_eq!(s.working.name, "laser_beam");
    update(&mut s, A::Open("thruster_flame.effect.ron".into()));
    assert_eq!(s.working.name, "thruster_flame");
    assert_eq!(
        update(&mut s, A::Open("/elsewhere/x.effect.ron".into())),
        vec![Effect::ReadFiles(vec!["/elsewhere/x.effect.ron".into()])]
    );
    update(&mut s, A::Open("nothing".into()));
    let why = s.refused.clone().unwrap();
    assert!(why.contains("no effect or file `nothing`"), "{why}");
    assert!(why.contains("laser_beam.effect.ron"), "{why}");
    // A loaded file is its effect's file: save writes back to it.
    update(
        &mut s,
        A::Loaded(vec![(
            "/elsewhere/x.effect.ron".into(),
            Ok(io::to_ron(&EffectDef::new("x")).unwrap()),
        )]),
    );
    assert_eq!(s.working.name, "x");
    assert_eq!(s.files["x"], PathBuf::from("/elsewhere/x.effect.ron"));
}

// spec: SFX-083
#[test]
fn the_picker_lists_each_effect_with_its_file() {
    let mut s = state();
    assert_eq!(
        effect_label(&s, "laser_beam"),
        "laser_beam — laser_beam.effect.ron"
    );
    edited(&mut s, "core.speed_jitter", 0.4);
    assert_eq!(
        effect_label(&s, "thruster_flame"),
        "thruster_flame — thruster_flame.effect.ron *"
    );
    s.files.remove("laser_beam");
    assert_eq!(effect_label(&s, "laser_beam"), "laser_beam — code");
}

fn req(s: &str) -> Value {
    cli::request(&s.split_whitespace().map(String::from).collect::<Vec<_>>()).unwrap()
}

// spec: SFX-085
#[test]
fn ctl_save_save_as_open_list_reload_and_keep() {
    assert_eq!(req("save"), json!({"cmd": "save"}));
    assert_eq!(req("list"), json!({"cmd": "list"}));
    assert_eq!(req("reload"), json!({"cmd": "reload"}));
    assert_eq!(req("keep"), json!({"cmd": "keep"}));
    assert_eq!(
        req("save_as blue"),
        json!({"cmd": "save_as", "name": "blue"})
    );
    assert_eq!(
        req("open laser_beam"),
        json!({"cmd": "open", "target": "laser_beam"})
    );
    let rel = req("open fx/a.effect.ron");
    assert!(
        Path::new(rel["target"].as_str().unwrap()).is_absolute(),
        "{rel}"
    );
    let mut s = state();
    let plan_of = |s: &EditorState, v: Value| {
        plan(
            s,
            &Stats::default(),
            serde_json::from_value::<Request>(v).unwrap(),
        )
    };
    let Plan::Reply(list) = plan_of(&s, json!({"cmd": "list"})) else {
        panic!()
    };
    assert_eq!(list["dir"], "/fx");
    let files = list["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(files[1]["file"], "thruster_flame.effect.ron");
    assert_eq!(files[1]["shown"], true);
    assert_eq!(files[1]["effect"], "thruster_flame");
    // Each plans its action; a refused one is an error now.
    assert!(matches!(
        plan_of(&s, json!({"cmd": "save"})),
        Plan::Apply { ref actions, .. } if actions == &vec![A::Save]
    ));
    assert!(matches!(
        plan_of(&s, json!({"cmd": "save_as", "name": "laser_beam"})),
        Plan::Reply(ref v) if v["ok"] == false
    ));
    assert!(matches!(
        plan_of(&s, json!({"cmd": "open", "target": "nothing"})),
        Plan::Reply(ref v) if v["ok"] == false
    ));
    edited(&mut s, "core.speed_jitter", 0.4);
    let Plan::Reply(list) = plan_of(&s, json!({"cmd": "list"})) else {
        panic!()
    };
    assert_eq!(list["files"][1]["dirty"], true);
    // A shell result is not an action to send.
    let act = plan_of(
        &s,
        json!({"cmd": "act", "action": {"saved": {"Ok": "/fx/x.effect.ron"}}}),
    );
    assert!(
        matches!(act, Plan::Reply(ref v) if v["ok"] == false),
        "{act:?}"
    );
}

// spec: SFX-083
#[test]
fn the_shells_save_keeps_a_backup_and_a_save_as_never_overwrites() {
    use simple_effects_editor::export::save_file;
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("editor_save_file");
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let path = d.join("fx.effect.ron");
    let backup = d.join("out/backups/fx.effect.ron");
    std::fs::write(&path, "old").unwrap();
    // A save with a backup: the previous version copied first (its directory made).
    assert_eq!(
        save_file(&path, "new", Some(&backup), false),
        Ok(path.clone())
    );
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), "old");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
    // A save-as onto an existing file is refused and changes nothing.
    assert!(save_file(&path, "other", None, true).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
    // A save-as of a new file writes it; a backup of a file not there yet is no error.
    let fresh = d.join("fresh.effect.ron");
    let none = d.join("out/backups/fresh.effect.ron");
    assert_eq!(save_file(&fresh, "x", Some(&none), true), Ok(fresh.clone()));
    assert!(!none.exists());
}

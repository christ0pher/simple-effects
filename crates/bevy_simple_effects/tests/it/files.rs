//! Effect files through Bevy's asset server in a headless app (spec simple_effects.md
//! SFX-078..SFX-081): the loader's good, bad and old files, placing an effect by its file, the
//! loaded effects registered by name, and hot reload into running effects.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::simple_effects::glam::Vec4;
use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef, Facing, Prop, io};
use bevy_simple_effects::{
    EffectAsset, EffectFileEvent, EffectFiles, EffectFilesPlugin, EffectRegistry, EffectState,
    ParticleEffect, SimpleEffectsPlugin,
};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A fresh directory for one test.
fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("effect_files_{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The events seen so far.
#[derive(Resource, Default)]
struct Seen(Vec<EffectFileEvent>);

fn collect(mut events: MessageReader<EffectFileEvent>, mut seen: ResMut<Seen>) {
    seen.0.extend(events.read().cloned());
}

/// A headless app with an asset server over `dir` (polled every 10 ms with `hot`).
fn app(dir: &Path, hot: bool) -> App {
    let mut app = App::new();
    let mut files = EffectFilesPlugin::new(dir).hot_reload(hot);
    files.poll = Duration::from_millis(10);
    app.add_plugins(files)
        .add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            TransformPlugin,
            SimpleEffectsPlugin::headless(),
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .init_resource::<Seen>()
        .add_systems(Last, collect);
    app
}

/// Frames until `done` holds (at most 10 s of wall time: loads run on Bevy's IO threads).
fn until(app: &mut App, what: &str, mut done: impl FnMut(&mut App) -> bool) {
    let start = Instant::now();
    while !done(app) {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "timed out waiting for {what}"
        );
        app.update();
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn effect(name: &str, rate: f32, color: Vec4) -> EffectDef {
    EffectDef::new(name).emitter(
        EmitterDef::new("puff")
            .rate(rate)
            .capacity(256)
            .lifetime(2.0, 0.0)
            .color(Prop::Const(color))
            .appearance("streak", Facing::Velocity { stretch: 0.1 })
            .look_param("width", 5.0),
    )
}

fn write(dir: &Path, file: &str, text: &str) {
    std::fs::write(dir.join(file), text).unwrap();
}

fn failed<'a>(seen: &'a Seen, file: &str) -> Option<&'a str> {
    seen.0.iter().find_map(|e| match e {
        EffectFileEvent::Failed { file: f, error } if f == file => Some(error.as_str()),
        _ => None,
    })
}

fn loaded<'a>(seen: &'a Seen, file: &str) -> Option<&'a EffectDef> {
    seen.0.iter().rev().find_map(|e| match e {
        EffectFileEvent::Loaded { file: f, def, .. } if f == file => Some(&**def),
        _ => None,
    })
}

/// An SE1c-era file: `material` instead of `look`, an old material name, one `light`.
const OLD: &str = r#"EffectDef(
    name: "old",
    emitters: [EmitterDef(name: "e", offset: (0.0, 0.0, 0.0), shape: Point, rate: Const(5.0),
        bursts: [], capacity: 8, lifetime: Const(1.0), lifetime_jitter: 0.0, speed: Const(1.0),
        speed_jitter: 0.0, inherit_velocity: 0.0, size: Const(1.0),
        color: Const((1.0, 1.0, 1.0, 1.0)), rotation: (0.0, 0.0), spin: (0.0, 0.0), fields: [],
        custom: [], appearance: Appearance(material: "thruster_flame", facing: Camera))],
    light: Some(LightDef(offset: (0.0, 0.0, 0.0), color: Const((1.0, 1.0, 1.0)),
        intensity: Const(100.0), range: Const(2.0))),
)"#;

// spec: SFX-078, SFX-079
#[test]
fn the_loader_reads_good_and_old_files_and_names_the_line_of_a_bad_one() {
    let d = dir("loader");
    let good = io::to_ron(&effect("good", 20.0, Vec4::ONE)).unwrap();
    write(&d, "good.effect.ron", &good);
    write(&d, "old.effect.ron", OLD);
    write(
        &d,
        "no_keys.effect.ron",
        &good.replacen(
            "rate: Const(20.0)",
            "rate: Curve(input: Intensity, curve: [])",
            1,
        ),
    );
    write(
        &d,
        "bad_look.effect.ron",
        &good.replacen("look: \"streak\"", "look: \"glitter\"", 1),
    );
    write(
        &d,
        "typo.effect.ron",
        &good.replacen("capacity:", "capacitty:", 1),
    );
    // Not an effect file: left alone.
    write(&d, "notes.txt", "not an effect");
    let mut app = app(&d, false);
    until(&mut app, "five files", |app| {
        app.world().resource::<Seen>().0.len() >= 5
    });
    let seen = app.world().resource::<Seen>();
    assert_eq!(seen.0.len(), 5, "{:?}", seen.0);
    assert_eq!(loaded(seen, "good.effect.ron").unwrap().name, "good");
    let old = loaded(seen, "old.effect.ron").unwrap();
    assert_eq!(old.emitters[0].appearance.look, "thruster_flame");
    assert_eq!(old.lights.len(), 1);
    let path = |f: &str| d.join(f).display().to_string();
    let e = failed(seen, "no_keys.effect.ron").unwrap();
    assert!(
        e.contains(&format!("{}:", path("no_keys.effect.ron"))),
        "{e}"
    );
    assert!(e.contains("at least one key"), "{e}");
    let e = failed(seen, "bad_look.effect.ron").unwrap();
    let line = good.lines().position(|l| l.contains("look:")).unwrap() + 1;
    assert!(
        e.contains(&format!(
            "{}:{line}: puff.look: unknown look `glitter` (known looks: beam, default, distortion, flame",
            path("bad_look.effect.ron")
        )),
        "{e}"
    );
    let e = failed(seen, "typo.effect.ron").unwrap();
    let line = good.lines().position(|l| l.contains("capacity:")).unwrap() + 1;
    assert!(
        e.contains(&format!("{}:{line}:", path("typo.effect.ron"))) && e.contains("capacitty"),
        "{e}"
    );
    // The good files are registered under their effects' names, with their files.
    let registry = app.world().resource::<EffectRegistry>();
    assert!(registry.get("good").is_some() && registry.get("old").is_some());
    let files = app.world().resource::<EffectFiles>();
    assert_eq!(files.file_of("good"), Some("good.effect.ron"));
    let listed: Vec<&str> = files.files().collect();
    assert_eq!(
        listed,
        [
            "bad_look.effect.ron",
            "good.effect.ron",
            "no_keys.effect.ron",
            "old.effect.ron",
            "typo.effect.ron"
        ]
    );
}

fn running(app: &App, e: Entity) -> Option<&EffectState> {
    app.world().get::<EffectState>(e)
}

fn color_of(state: &EffectState) -> Vec4 {
    match state.0.def().emitters[0].color {
        Prop::Const(c) => c,
        _ => panic!("a constant colour"),
    }
}

// spec: SFX-079, SFX-080
#[test]
fn a_changed_file_reaches_its_running_effects_keeping_their_particles() {
    let d = dir("hot");
    write(
        &d,
        "hot.effect.ron",
        &io::to_ron(&effect("hot", 60.0, Vec4::new(1.0, 0.0, 0.0, 1.0))).unwrap(),
    );
    let mut app = app(&d, true);
    // By name (the registered file) and by its file's handle.
    let by_name = app.world_mut().spawn(ParticleEffect::named("hot")).id();
    let handle: Handle<EffectAsset> = app
        .world()
        .resource::<AssetServer>()
        .load(EffectFiles::asset_path("hot.effect.ron"));
    let by_file = app
        .world_mut()
        .spawn(ParticleEffect::from_asset(handle).with_seed(2))
        .id();
    until(&mut app, "both running", |app| {
        running(app, by_name).is_some() && running(app, by_file).is_some()
    });
    for _ in 0..30 {
        app.update();
    }
    let before = running(&app, by_name).unwrap().0.live();
    let age = running(&app, by_name).unwrap().0.age();
    assert!(before > 0);
    // An outside edit: the colour (the layout stays).
    write(
        &d,
        "hot.effect.ron",
        &io::to_ron(&effect("hot", 60.0, Vec4::new(0.0, 1.0, 0.0, 1.0))).unwrap(),
    );
    until(&mut app, "the reload", |app| {
        running(app, by_name).is_some_and(|s| color_of(s).y == 1.0)
            && running(app, by_file).is_some_and(|s| color_of(s).y == 1.0)
    });
    let state = &running(&app, by_name).unwrap().0;
    assert!(state.age() > age, "the same instance goes on");
    assert!(state.live() >= before / 2, "particles kept");
    assert!(
        app.world()
            .resource::<Seen>()
            .0
            .iter()
            .any(|e| matches!(e, EffectFileEvent::Loaded { reload: true, .. }))
    );
    // A broken edit: the effects keep their definition, the error is announced.
    write(&d, "hot.effect.ron", "EffectDef(name: \"hot\", emitters: [");
    until(&mut app, "the failure", |app| {
        failed(app.world().resource::<Seen>(), "hot.effect.ron").is_some()
    });
    for _ in 0..5 {
        app.update();
    }
    assert_eq!(color_of(running(&app, by_name).unwrap()).y, 1.0);
    // A new file in the directory is loaded and registered.
    write(
        &d,
        "new.effect.ron",
        &io::to_ron(&effect("new", 1.0, Vec4::ONE)).unwrap(),
    );
    until(&mut app, "the new file", |app| {
        app.world()
            .resource::<EffectRegistry>()
            .get("new")
            .is_some()
    });
}

// spec: SFX-080
#[test]
fn without_hot_reload_a_changed_file_is_not_reloaded() {
    let d = dir("cold");
    let text = io::to_ron(&effect("cold", 10.0, Vec4::ONE)).unwrap();
    write(&d, "cold.effect.ron", &text);
    let mut app = app(&d, false);
    until(&mut app, "the load", |app| {
        app.world()
            .resource::<EffectRegistry>()
            .get("cold")
            .is_some()
    });
    write(&d, "cold.effect.ron", &text.replace("10.0", "11.0"));
    for _ in 0..30 {
        app.update();
        std::thread::sleep(Duration::from_millis(2));
    }
    let def = app
        .world()
        .resource::<EffectRegistry>()
        .get("cold")
        .cloned();
    assert!(matches!(def.unwrap().emitters[0].rate, Prop::Const(r) if r == 10.0));
    // Asked to look (the editor after a save), it does.
    app.world_mut().resource_mut::<EffectFiles>().poll_now();
    until(&mut app, "the asked-for reload", |app| {
        matches!(
            app.world().resource::<EffectRegistry>().get("cold").unwrap().emitters[0].rate,
            Prop::Const(r) if r == 11.0
        )
    });
}

// spec: SFX-078, SFX-079
#[test]
fn the_readmes_example_file_reads() {
    let readme = include_str!("../../README.md");
    let start = readme.find("```ron\n").expect("a RON example") + "```ron\n".len();
    let text = &readme[start..start + readme[start..].find("```").unwrap()];
    let looks = bevy_simple_effects::effects::builtin_looks();
    let def = bevy_simple_effects::files::parse_effect("README.md", text, &looks)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(def.name, "embers");
    assert_eq!(def.emitters[0].appearance.look, "streak");
    assert_eq!(def.emitters[0].appearance.param("width"), Some(10.0));
    assert_eq!(def.emitters[0].appearance.param("taper"), Some(1.0));
}

/// `to` relative to `from` (both absolute).
fn relative(from: &Path, to: &Path) -> PathBuf {
    let (f, t): (Vec<_>, Vec<_>) = (from.components().collect(), to.components().collect());
    let common = f.iter().zip(&t).take_while(|(a, b)| a == b).count();
    let mut out = PathBuf::new();
    for _ in common..f.len() {
        out.push("..");
    }
    for c in &t[common..] {
        out.push(c);
    }
    out
}

// spec: SFX-079
#[test]
fn a_relative_directory_is_the_working_directorys() {
    // Bevy resolves a relative source against the executable's directory (or
    // CARGO_MANIFEST_DIR); the scan reads the working directory. Both must be the same place.
    let d = dir("relative");
    write(
        &d,
        "rel.effect.ron",
        &io::to_ron(&effect("rel", 3.0, Vec4::ONE)).unwrap(),
    );
    let cwd = std::env::current_dir().unwrap();
    let rel = relative(&cwd, &d);
    assert!(rel.is_relative());
    let mut app = app(&rel, false);
    let files = app.world().resource::<EffectFiles>();
    assert!(files.dir.is_absolute(), "{}", files.dir.display());
    assert_eq!(files.dir.canonicalize().unwrap(), d.canonicalize().unwrap());
    until(&mut app, "the load", |app| {
        app.world()
            .resource::<EffectRegistry>()
            .get("rel")
            .is_some()
    });
}

// spec: SFX-079
#[test]
#[should_panic(expected = "before DefaultPlugins")]
fn the_files_plugin_after_the_asset_plugin_panics() {
    let d = dir("late");
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()));
    app.add_plugins(EffectFilesPlugin::new(d));
}

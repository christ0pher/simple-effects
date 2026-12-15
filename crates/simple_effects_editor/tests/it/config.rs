//! The command line.

use simple_effects_editor::config::{Aa, EditorConfig, Motion, SceneView, TONEMAPS};
use std::path::PathBuf;

fn parse(args: &[&str]) -> Result<Option<EditorConfig>, String> {
    EditorConfig::parse(args.iter().map(|s| s.to_string()))
}

// spec: SFX-030
#[test]
fn flags_set_the_start() {
    let c = parse(&[
        "--effect",
        "thruster_flame",
        "--scene",
        "pbr",
        "--light",
        "off",
        "--bloom",
        "off",
        "--bloom-intensity",
        "0.3",
        "--bloom-composite",
        "additive",
        "--tonemap",
        "agx",
        "--exposure",
        "10.5",
        "--background",
        "0.1,0.2,0.3",
        "--aa",
        "smaa",
        "--copies",
        "16",
        "--load",
        "a.ron",
        "--load",
        "b.ron",
        "--set",
        "core.rate=500",
        "--param",
        "2=0.5",
        "--curve",
        "core.color",
        "--emitter",
        "glow",
        "--motion",
        "circle",
        "--offscreen",
        "--export",
        "--export-dir",
        "out",
    ])
    .unwrap()
    .unwrap();
    assert_eq!(c.effect.as_deref(), Some("thruster_flame"));
    assert_eq!(c.scene, SceneView::Pbr);
    assert!(!c.light && !c.render.bloom && c.render.bloom_additive);
    assert_eq!(c.render.bloom_intensity, 0.3);
    assert_eq!(TONEMAPS[c.render.tonemap], "agx");
    assert_eq!(c.render.exposure, 10.5);
    assert_eq!(c.render.background, [0.1, 0.2, 0.3]);
    assert_eq!(c.render.aa, Aa::Smaa);
    assert_eq!(c.copies, 16);
    assert_eq!(c.load, vec![PathBuf::from("a.ron"), PathBuf::from("b.ron")]);
    assert_eq!(c.set, vec![("core.rate".to_string(), 500.0)]);
    assert_eq!(c.params[2], 0.5);
    assert_eq!(c.curve.as_deref(), Some("core.color"));
    assert_eq!(c.emitter.as_deref(), Some("glow"));
    assert_eq!(c.motion, Motion::Circle);
    assert_eq!(c.frames, Some(120), "offscreen implies frames");
    assert!(c.export_on_exit);
    assert_eq!(c.export_dir, PathBuf::from("out"));
    assert_eq!(parse(&["--help"]).unwrap(), None);
    assert!(parse(&["--tonemap", "sepia"]).is_err());
    assert!(parse(&["--frames"]).is_err());
    assert!(parse(&["--bogus"]).is_err());
}

// spec: SFX-030, SFX-035, SFX-036
#[test]
fn new_flags_and_refused_values() {
    use simple_effects_editor::config::FpsCap;
    let c = parse(&[
        "--fps",
        "120",
        "--probe",
        "off",
        "--probe-resolution",
        "300",
        "--probe-every",
        "3",
        "--probe-refresh-on-burst",
        "off",
        "--probe-extent",
        "20",
        "--docs",
        "--control",
        "127.0.0.1:0",
        "--headless",
    ])
    .unwrap()
    .unwrap();
    assert_eq!(c.fps, FpsCap::Fps120);
    assert!(!c.probe.on);
    assert_eq!(c.probe.resolution, 512, "rounded up to a power of two");
    assert_eq!(c.probe.every_n_frames, 3);
    assert!(!c.probe.refresh_on_burst);
    assert!(parse(&["--probe-refresh-on-burst", "maybe"]).is_err());
    assert_eq!(c.probe.extent, 20.0);
    assert!(c.docs && c.headless);
    assert_eq!(c.control.as_deref(), Some("127.0.0.1:0"));
    assert_eq!(c.frames, None);
    // A controlled offscreen run lasts until quit.
    let c = parse(&["--offscreen", "--control", "127.0.0.1:0"])
        .unwrap()
        .unwrap();
    assert_eq!(c.frames, None);
    assert!(parse(&["--fps", "75"]).is_err());
    assert!(parse(&["--frames", "0"]).is_err(), "no zero frames");
    assert!(parse(&["--offscreen", "--frames", "0"]).is_err());
    assert!(parse(&["--size", "0x0"]).is_err());
    assert!(parse(&["--size", "640x0"]).is_err());
    assert!(parse(&["--intensity", "NaN"]).is_err());
    assert!(parse(&["--lod", "inf"]).is_err());
    assert!(parse(&["--param", "1=NaN"]).is_err());
    assert!(parse(&["--headless", "--offscreen"]).is_err());
    assert_eq!(
        parse(&["--intensity", "4"]).unwrap().unwrap().intensity,
        1.0
    );
}

// spec: SFX-048
#[test]
fn light_debug_is_a_switch() {
    assert!(!parse(&[]).unwrap().unwrap().light_debug);
    let c = parse(&["--light-debug", "--effect", "thruster_flame"])
        .unwrap()
        .unwrap();
    assert!(c.light_debug);
    assert_eq!(c.effect.as_deref(), Some("thruster_flame"));
    assert!(simple_effects_editor::config::HELP.contains("--light-debug"));
}

// spec: SFX-196
#[test]
fn the_point_lit_scene_is_a_flag() {
    let c = parse(&["--scene", "point"]).unwrap().unwrap();
    assert_eq!(c.scene, SceneView::Point);
    assert!(parse(&["--scene", "spot"]).unwrap_err().contains("spot"));
    assert!(simple_effects_editor::config::HELP.contains("wire|pbr|point"));
}

// spec: SFX-207
#[test]
fn the_floor_is_flags() {
    let c = parse(&[]).unwrap().unwrap();
    assert_eq!(c.floor.texture, None);
    assert_eq!((c.floor.tile, c.floor.relief), (2.0, 0.15));
    assert_eq!(c.textures_dir, PathBuf::from("local/textures"));
    let c = parse(&[
        "--floor",
        "marble_rock_03",
        "--floor-tile",
        "3.5",
        "--floor-relief",
        "0",
        "--textures-dir",
        "/tmp/tex",
    ])
    .unwrap()
    .unwrap();
    assert_eq!(c.floor.texture.as_deref(), Some("marble_rock_03"));
    assert_eq!((c.floor.tile, c.floor.relief), (3.5, 0.0));
    assert_eq!(c.textures_dir, PathBuf::from("/tmp/tex"));
    let c = parse(&["--floor", "marble", "--floor", "flat"])
        .unwrap()
        .unwrap();
    assert_eq!(c.floor.texture, None);
    assert!(parse(&["--floor-tile", "0"]).unwrap_err().contains("tile"));
    assert!(
        parse(&["--floor-relief", "-1"])
            .unwrap_err()
            .contains("relief")
    );
    assert!(simple_effects_editor::config::HELP.contains("--floor NAME|flat"));
}

// spec: SFX-208
#[test]
fn ambient_and_lamp_are_flags() {
    let c = parse(&[]).unwrap().unwrap();
    assert_eq!((c.ambient, c.lamp), (1.0, 1.0));
    let c = parse(&["--ambient", "0", "--lamp", "0"]).unwrap().unwrap();
    assert_eq!((c.ambient, c.lamp), (0.0, 0.0));
    assert!(parse(&["--ambient", "-1"]).unwrap_err().contains("ambient"));
    assert!(parse(&["--lamp", "11"]).unwrap_err().contains("lamp"));
    assert!(simple_effects_editor::config::HELP.contains("--ambient X"));
}

// spec: SFX-217
#[test]
fn the_test_body_is_flags() {
    use simple_effects_editor::config::{BodyConfig, BodyMode, PHYSICS};
    let c = parse(&[]).unwrap().unwrap();
    assert_eq!(c.body, BodyConfig::default());
    assert_eq!(
        (c.body.mode, c.body.speed, c.body.size),
        (BodyMode::Off, 1.5, 0.3)
    );
    let c = parse(&["--body", "orbit", "--body-speed", "3", "--body-size", "0.5"])
        .unwrap()
        .unwrap();
    assert_eq!(
        c.body,
        BodyConfig {
            mode: BodyMode::Orbit,
            speed: 3.0,
            size: 0.5
        }
    );
    assert!(parse(&["--body", "spin"]).unwrap_err().contains("sweep"));
    assert!(
        parse(&["--body-size", "3"])
            .unwrap_err()
            .contains("body_size")
    );
    assert!(
        parse(&["--body-speed", "-1"])
            .unwrap_err()
            .contains("body_speed")
    );
    // Drop only with Avian built in.
    assert_eq!(parse(&["--body", "drop"]).is_ok(), PHYSICS);
    assert!(simple_effects_editor::config::HELP.contains("--body MODE"));
}

// spec: SFX-083
#[test]
fn a_command_line_without_an_effects_directory_asks_for_the_one_where_it_starts() {
    // Left out: chosen at the start, nothing named yet.
    let c = parse(&[]).unwrap().unwrap();
    assert!(c.effects_dir_auto);
    assert_eq!(c.effects_dir, None);
    // Named, or refused by name: as said, nothing chosen.
    let c = parse(&["--effects-dir", "fx"]).unwrap().unwrap();
    assert!(!c.effects_dir_auto);
    assert_eq!(c.effects_dir, Some(PathBuf::from("fx")));
    let c = parse(&["--effects-dir", "none"]).unwrap().unwrap();
    assert!(!c.effects_dir_auto);
    assert_eq!(c.effects_dir, None);
    // An app's own config names its directory or has none.
    let c = EditorConfig::default();
    assert!(!c.effects_dir_auto);
    assert_eq!(c.effects_dir, None);
    assert!(simple_effects_editor::config::HELP.contains("./assets/effects"));
}

// spec: SFX-083
#[test]
fn the_default_effects_directory_is_a_checkouts_presets_a_projects_folder_or_none() {
    use simple_effects_editor::config::{PROJECT_EFFECTS_DIR, default_effects_dir};
    use std::path::Path;
    assert_eq!(PROJECT_EFFECTS_DIR, "assets/effects");
    // The file system as a list of the directories there are.
    let pick = |shipped: &str, cwd: &str, dirs: &[&str]| {
        default_effects_dir(Path::new(shipped), Path::new(cwd), |p| {
            dirs.iter().any(|d| Path::new(d) == p)
        })
    };
    let shipped = "/work/lib/crates/bevy_simple_effects/assets/effects";
    let some = |p: &str| Some(PathBuf::from(p));

    // A checkout: started at its root or anywhere below it, the presets themselves.
    for cwd in [
        "/work/lib",
        "/work/lib/crates/simple_effects_editor",
        "/work/lib/crates/bevy_simple_effects",
    ] {
        assert_eq!(pick(shipped, cwd, &[shipped]), some(shipped), "{cwd}");
    }
    // Also when the place it starts in has an `assets/effects` of its own.
    assert_eq!(
        pick(
            shipped,
            "/work/lib/demo",
            &[shipped, "/work/lib/demo/assets/effects"]
        ),
        some(shipped)
    );
    // Outside the checkout its presets are not the files being worked on: the project's
    // folder when there is one, else none.
    assert_eq!(
        pick(
            shipped,
            "/work/game",
            &[shipped, "/work/game/assets/effects"]
        ),
        some("/work/game/assets/effects")
    );
    assert_eq!(pick(shipped, "/work/game", &[shipped]), None);
    assert_eq!(pick(shipped, "/work", &[shipped]), None);
    // A name that only starts like the checkout's is not inside it.
    assert_eq!(pick(shipped, "/work/lib2", &[shipped]), None);
    // A checkout whose presets are gone (moved after the build).
    assert_eq!(pick(shipped, "/work/lib", &[]), None);
    assert_eq!(
        pick(shipped, "/work/lib", &["/work/lib/assets/effects"]),
        some("/work/lib/assets/effects")
    );

    // An installed editor: the presets were built in the package registry, which is never
    // listed or saved into, wherever the editor starts.
    let registry = "/home/u/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f";
    let installed = format!("{registry}/bevy_simple_effects-0.1.0/assets/effects");
    for cwd in ["/home/u/game", "/home/u/.cargo/registry/src", registry] {
        assert_eq!(pick(&installed, cwd, &[&installed]), None, "{cwd}");
    }
    assert_eq!(
        pick(
            &installed,
            "/home/u/game",
            &[&installed, "/home/u/game/assets/effects"]
        ),
        some("/home/u/game/assets/effects")
    );
    // The library as a git dependency of the project: a whole repository, but not where the
    // editor starts.
    let dep =
        "/home/u/.cargo/git/checkouts/lib-0a1b/9cb9c37/crates/bevy_simple_effects/assets/effects";
    assert_eq!(pick(dep, "/home/u/game", &[dep]), None);
    // A path too short to lie in a repository.
    assert_eq!(
        pick("/assets/effects", "/", &["/assets/effects"]),
        some("/assets/effects")
    );
    assert_eq!(pick("/assets/effects", "/x", &["/assets/effects"]), None);
}

// spec: SFX-318, SFX-030
#[test]
fn the_camera_flags_place_the_start_and_bad_ones_fail_the_command_line() {
    use simple_effects_editor::model::CameraPlace;
    let c = parse(&[
        "--camera",
        "1,2.5,-3",
        "--look-at",
        " 0, 1 ,0",
        "--fov",
        "35",
    ])
    .unwrap()
    .unwrap();
    assert_eq!(
        c.camera,
        CameraPlace {
            position: Some([1.0, 2.5, -3.0]),
            look_at: Some([0.0, 1.0, 0.0]),
            fov: Some(35.0),
        }
    );
    // None given: the start as it was; one alone: only it.
    assert_eq!(parse(&[]).unwrap().unwrap().camera, CameraPlace::default());
    assert_eq!(
        parse(&["--fov", "60"]).unwrap().unwrap().camera,
        CameraPlace {
            fov: Some(60.0),
            ..CameraPlace::default()
        }
    );
    assert_eq!(
        parse(&["--camera", "-1,+2,1e1"]).unwrap().unwrap().camera,
        CameraPlace {
            position: Some([-1.0, 2.0, 10.0]),
            ..CameraPlace::default()
        },
        "a value starting with a sign is the flag's value"
    );
    // The bounds are the field of view's of SFX-108.
    for fov in ["1", "170"] {
        assert!(parse(&["--fov", fov]).is_ok(), "{fov}");
    }
    let refused: [(&[&str], &str); 10] = [
        (&["--camera", "1,2"], "--camera X,Y,Z"),
        (&["--camera", "1,2,3,4"], "--camera X,Y,Z"),
        (&["--camera", "1,x,3"], "--camera"),
        (&["--camera", "1,nan,3"], "not a finite number"),
        (&["--look-at", "inf,0,0"], "not a finite number"),
        (&["--look-at"], "--look-at needs a value"),
        (&["--fov", "0.5"], "field of view"),
        (&["--fov", "171"], "field of view"),
        (&["--fov", "NaN"], "not a finite number"),
        (
            &["--camera", "1,2,3", "--look-at", "1,2,3"],
            "cannot look at its own position",
        ),
    ];
    for (args, says) in refused {
        let e = parse(args)
            .err()
            .unwrap_or_else(|| panic!("{args:?} taken"));
        assert!(e.contains(says), "{args:?}: {e}");
    }
    let help = simple_effects_editor::config::HELP;
    for flag in ["--camera X,Y,Z", "--look-at X,Y,Z", "--fov DEG"] {
        assert!(help.contains(flag), "{flag}");
    }
}

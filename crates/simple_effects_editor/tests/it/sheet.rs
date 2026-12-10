//! Contact sheets, pixel numbers, sweeps and variations from `kit` (spec docs/spec.md
//! SFX-309..SFX-311).

use bevy::math::Vec3;
use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef, stats};
use simple_effects_editor::kit::{self, Loaded};
use simple_effects_editor::sheet::{self, Angle, SheetOptions};
use std::path::Path;

fn args(line: &str) -> Vec<String> {
    line.split_whitespace().map(String::from).collect()
}

fn opts(line: &str) -> Result<Option<SheetOptions>, String> {
    let mut a = args(line);
    let r = SheetOptions::take(&mut a);
    if r.is_ok() {
        assert!(a.iter().all(|x| !x.starts_with("--")), "left: {a:?}");
    }
    r
}

// spec: SFX-309
#[test]
fn sheet_options_are_taken_out_of_the_line() {
    assert_eq!(opts("render a").unwrap(), None);
    let o = opts("render a --sheet x.png").unwrap().unwrap();
    assert_eq!(
        (o.frames, o.times.clone(), o.angles.clone(), o.tile),
        (4, None, vec![Angle::Front], 256)
    );
    let o = opts("render a --sheet x.png --frames 8 --angles front,top,three --tile 64")
        .unwrap()
        .unwrap();
    assert_eq!(o.frames, 8);
    assert_eq!(o.angles, [Angle::Front, Angle::Top, Angle::Three]);
    assert_eq!(o.tile, 64);
    let o = opts("render a --sheet x.png --times 0.1,0.5")
        .unwrap()
        .unwrap();
    assert_eq!(o.times, Some(vec![0.1, 0.5]));
    for bad in [
        "render a --frames 4",
        "render a --angles top",
        "render a --sheet x.png --frames 0",
        "render a --sheet x.png --frames 17",
        "render a --sheet x.png --tile 16",
        "render a --sheet x.png --angles back",
        "render a --sheet x.png --times -1",
        "render a --sheet x.png --times a",
        "render a --sheet x.png --times 2,1",
        "render a --sheet x.png --times 1,1",
        "render a --sheet",
    ] {
        assert!(opts(bad).is_err(), "{bad}");
    }
}

// spec: SFX-309
#[test]
fn moments_sit_in_the_middle_of_their_slices() {
    let mut o = opts("x --sheet o.png --frames 4").unwrap().unwrap();
    let m = sheet::moments(&o, 2.0);
    let want = [0.25, 0.75, 1.25, 1.75];
    for (a, b) in m.iter().zip(want) {
        assert!((a - b).abs() <= stats::DT / 2.0 + 1e-6, "{m:?}");
    }
    // Rounded to the step, at least one.
    o.times = Some(vec![0.0, 0.1004]);
    let m = sheet::moments(&o, 2.0);
    assert_eq!(m[0], stats::DT);
    assert!(((m[1] / stats::DT) - (m[1] / stats::DT).round()).abs() < 1e-4);
    // Columns: moment by moment, the angles inside.
    let o = opts("x --sheet o.png --frames 2 --angles side,top")
        .unwrap()
        .unwrap();
    let c = o.columns(1.0);
    assert_eq!(
        c.iter().map(|(_, a)| *a).collect::<Vec<_>>(),
        [Angle::Side, Angle::Top, Angle::Side, Angle::Top]
    );
    assert_eq!(c[0].0, c[1].0);
    assert!(c[2].0 > c[1].0);
}

// spec: SFX-309
#[test]
fn the_camera_frames_the_box_from_its_side() {
    let (lo, hi) = (Vec3::new(-1.0, 0.0, -1.0), Vec3::new(1.0, 2.0, 1.0));
    for a in Angle::NAMES.map(|n| Angle::from_name(n).unwrap()) {
        let (pos, look) = sheet::frame(lo, hi, a, 40.0);
        assert_eq!(look, Vec3::new(0.0, 1.0, 0.0));
        let d = pos - look;
        assert!((d.normalize() - a.toward_camera()).length() < 1e-5, "{a:?}");
        // The sphere of half the diagonal fits with a tenth to spare.
        let r = (hi - lo).length() * 0.5;
        assert!((d.length() - r / 20f32.to_radians().sin() * 1.1).abs() < 1e-4);
        assert!(
            a.up().dot(a.toward_camera()).abs() < 0.9,
            "up not along the view"
        );
    }
    // A tiny box is framed as one of radius 0.5.
    let (pos, _) = sheet::frame(Vec3::ZERO, Vec3::ZERO, Angle::Front, 40.0);
    assert!((pos.z - 0.5 / 20f32.to_radians().sin() * 1.1).abs() < 1e-4);
}

// spec: SFX-309
#[test]
fn tiles_are_laid_out_with_gaps() {
    let tile = |v: u8| vec![v; 2 * 2 * 4];
    let (w, h, d) = sheet::compose(&[tile(10), tile(20), tile(30)], 2, 2, [0, 0, 0, 255]);
    let g = sheet::GAP;
    assert_eq!((w, h), (2 * (2 + g) + g, 2 * (2 + g) + g));
    let px = |x: u32, y: u32| d[((y * w + x) * 4) as usize];
    assert_eq!(px(0, 0), 0);
    assert_eq!(px(g, g), 10);
    assert_eq!(px(g + 2 + g, g), 20);
    assert_eq!(px(g, g + 2 + g), 30);
    assert_eq!(px(g + 2 + g, g + 2 + g), 0, "no fourth tile");
}

// spec: SFX-310
#[test]
fn pixel_numbers() {
    // 4 × 4 of background with a 2 × 1 white bar at the top left.
    let bg = [20u8, 20, 23];
    let mut t: Vec<u8> = bg
        .iter()
        .copied()
        .chain([255])
        .cycle()
        .take(4 * 4 * 4)
        .collect();
    for x in 0..2 {
        t[x * 4..x * 4 + 3].copy_from_slice(&[255, 255, 255]);
    }
    // One pixel just inside the tolerance stays background.
    t[15 * 4..15 * 4 + 3].copy_from_slice(&[28, 28, 31]);
    let p = sheet::pixel_stats(&t, 4, bg);
    assert_eq!(p.coverage, 0.125);
    assert_eq!(p.mean, 1.0);
    assert_eq!(p.peak, 1.0);
    assert_eq!(p.clipped, 1.0);
    assert_eq!(p.centroid, Some([0.25, 0.125]));
    assert_eq!(p.extent, Some([0.0, 0.0, 0.5, 0.25]));
    let empty = sheet::pixel_stats(&[20; 64], 4, [20, 20, 20]);
    assert_eq!(
        (empty.coverage, empty.centroid, empty.extent),
        (0.0, None, None)
    );
}

fn presets() -> Vec<Loaded> {
    kit::read_dir(Path::new(bevy_simple_effects::effects::DIR))
}

fn rows(line: &str, effects: &[Loaded]) -> kit::Rows {
    kit::rows(&args(line), effects).unwrap_or_else(|r| panic!("{line}: {}", r.error))
}

// spec: SFX-311
#[test]
fn sweep_and_explore_rows() {
    let effects = presets();
    let r = rows(
        "sweep sparks sparks.speed_jitter 0..0.5 --steps 3 --seconds 1",
        &effects,
    );
    assert_eq!(r.rows.len(), 3);
    assert_eq!(r.reply["rows"][2]["label"], "sparks.speed_jitter=0.5");
    assert_eq!(r.reply["rows"][1]["value"], 0.25);
    assert!(r.reply["rows"][0]["stats"]["fingerprint"].is_string());
    assert!((r.cfg.seconds - 1.0).abs() < 1e-6);
    let bad = kit::rows(&args("sweep sparks sparks.sped 0..1"), &effects).unwrap_err();
    assert!(
        bad.suggestions.iter().any(|s| s == "sparks.speed"),
        "{bad:?}"
    );
    assert!(kit::rows(&args("sweep sparks sparks.speed 0-1"), &effects).is_err());
    assert!(kit::rows(&args("sweep sparks sparks.speed 0..1 --steps 0"), &effects).is_err());

    let r = rows("explore sparks --n 3 --from 10 --seconds 1", &effects);
    assert_eq!(r.rows.len(), 4, "as it is and three");
    assert_eq!(r.reply["rows"][0]["changes"], serde_json::json!([]));
    assert_eq!(r.rows[1].1.name, "sparks_10");
    assert_eq!(r.rows[3].1.name, "sparks_12");
    for k in 1..4 {
        assert!(!r.reply["rows"][k]["changes"].as_array().unwrap().is_empty());
    }
    // The same line, the same variations.
    let again = rows("explore sparks --n 3 --from 10 --seconds 1", &effects);
    assert_eq!(again.reply, r.reply);
    // Without a picture, sweep and explore answer through `run`; render needs --sheet.
    assert!(kit::run(&args("explore sparks --n 1 --seconds 0.5"), &effects).is_ok());
    assert!(kit::run(&args("render sparks"), &effects).is_err());
}

// spec: SFX-309
#[test]
fn a_one_shot_picture_runs_until_it_ends() {
    let effects = presets();
    let r = rows("render explosion", &effects);
    let def: &EffectDef = &r.rows[0].1;
    let own = stats::run(def, &stats::RunConfig::of(def));
    assert!(
        own.finished_at.is_some_and(|t| t < own.seconds),
        "a one-shot"
    );
    assert_eq!(Some(r.cfg.seconds), own.finished_at);
    // A loop runs its own default run.
    let r = rows("render sparks", &effects);
    assert_eq!(r.cfg.seconds, stats::LOOP_SECONDS);
    // Two effects share the first one's run.
    let r = rows("render explosion sparks", &effects);
    assert_eq!(r.rows.len(), 2);
    assert_eq!(Some(r.cfg.seconds), own.finished_at);
}

// spec: SFX-311
#[test]
fn out_writes_rows_and_never_over_a_file() {
    let dir = std::env::temp_dir().join(format!("sfx-kit-out-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut def = EffectDef::new("v");
    def.emitters.push(EmitterDef::new("e"));
    let written = kit::write_rows(&dir, &[("v".into(), def.clone())]).unwrap();
    assert_eq!(written.len(), 1);
    assert!(dir.join("v.effect.ron").is_file());
    assert!(kit::write_rows(&dir, &[("v".into(), def.clone())]).is_err());
    // All or none: a new name beside one that is there, or two rows of one name, write nothing.
    let mut w = def.clone();
    w.name = "w".into();
    assert!(kit::write_rows(&dir, &[("w".into(), w.clone()), ("v".into(), def)]).is_err());
    assert!(!dir.join("w.effect.ron").exists());
    assert!(kit::write_rows(&dir, &[("w".into(), w.clone()), ("w".into(), w)]).is_err());
    assert!(!dir.join("w.effect.ron").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

fn gpu() -> bool {
    std::env::var_os("FL_GPU_TESTS").is_some()
}

// spec: SFX-309, SFX-310
#[test]
fn a_sheet_draws_every_row_the_same_way_twice() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let effects = presets();
    let dir = std::env::temp_dir().join(format!("sfx-sheet-{}", std::process::id()));
    let r = rows("render sparks sparks", &effects);
    let draw = |name: &str| {
        let o = SheetOptions::take(&mut args(&format!(
            "--sheet {} --frames 2 --angles front,top --tile 64",
            dir.join(name).display()
        )))
        .unwrap()
        .unwrap();
        let v = sheet::render(&r.rows, &r.cfg, &o).unwrap();
        (v, std::fs::read(dir.join(name)).unwrap())
    };
    let (a, bytes_a) = draw("a.png");
    let (b, bytes_b) = draw("b.png");
    assert_eq!(bytes_a, bytes_b, "the same sheet twice");
    assert_eq!(a["tiles"], b["tiles"]);
    let g = sheet::GAP;
    assert_eq!(
        a["size"],
        serde_json::json!([4 * (64 + g) + g, 2 * (64 + g) + g])
    );
    // Both rows are the same effect with the same seed: the same tiles; something is drawn.
    assert_eq!(a["tiles"][0], a["tiles"][1]);
    assert!(
        a["tiles"][0]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["coverage"].as_f64().unwrap() > 0.0)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

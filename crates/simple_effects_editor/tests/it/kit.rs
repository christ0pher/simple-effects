//! `simple_effects_editor kit`: the library's capabilities without an editor (spec
//! docs/spec.md SFX-302).

use bevy_simple_effects::simple_effects::{io, kit as core_kit};
use serde_json::Value;
use simple_effects_editor::kit::{self, Loaded};
use std::path::Path;

fn presets() -> Vec<Loaded> {
    kit::read_dir(Path::new(bevy_simple_effects::effects::DIR))
}

fn run(args: &[&str], effects: &[Loaded]) -> Value {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    kit::run(&args, effects).unwrap_or_else(|r| panic!("{args:?}: {}", r.error))
}

fn refuse(args: &[&str], effects: &[Loaded]) -> kit::Refusal {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    match kit::run(&args, effects) {
        Ok(v) => panic!("{args:?} answered {v}"),
        Err(r) => r,
    }
}

// spec: SFX-302
#[test]
fn every_preset_file_reads() {
    let effects = presets();
    assert!(effects.len() > 50);
    for (file, def) in &effects {
        assert!(def.is_ok(), "{file}: {:?}", def.as_ref().err());
    }
    let v = run(&["effects"], &effects);
    assert_eq!(v["effects"].as_array().unwrap().len(), effects.len());
    assert!(v["effects"][0]["effect"].is_string());
}

// spec: SFX-302
#[test]
fn caps_lists_the_kinds_then_a_kind_then_a_block() {
    let v = run(&["caps"], &[]);
    let kinds: Vec<&str> = v["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k["kind"].as_str().unwrap())
        .collect();
    let want: Vec<&str> = core_kit::KINDS.iter().map(|(k, _)| *k).collect();
    assert_eq!(kinds, want);
    assert_eq!(
        v["kinds"][0]["names"].as_array().unwrap().len(),
        bevy_simple_effects::simple_effects::look::NAMES.len()
    );

    let looks = run(&["caps", "look"], &[]);
    assert_eq!(
        looks["caps"].as_array().unwrap().len(),
        bevy_simple_effects::simple_effects::look::NAMES.len()
    );
    assert_eq!(looks["caps"][0]["key"], "look.soft_glow");
    assert!(looks["caps"][0]["params"].is_number());

    let wisp = run(&["caps", "wisp"], &[]);
    assert_eq!(wisp["cap"]["key"], "look.wisp");
    assert_eq!(wisp["cap"]["set"], "EMITTER.look=wisp");
    let params = wisp["cap"]["params"].as_array().unwrap();
    assert!(!params.is_empty());
    assert!(params[0]["typical"].is_array());

    // A choice's default is given by name.
    let mesh = run(&["caps", "feature.mesh"], &[]);
    let shape = mesh["cap"]["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "shape")
        .unwrap();
    assert_eq!(shape["default"], "cube");
    assert!(shape["choices"].as_array().unwrap().len() >= 5);
}

// spec: SFX-302
#[test]
fn unknown_and_ambiguous_names_are_refused_with_suggestions() {
    let r = refuse(&["caps", "orbt"], &[]);
    assert!(r.suggestions.contains(&"orbit".to_string()), "{r:?}");
    let j = r.to_json();
    assert_eq!(j["ok"], false);
    assert!(j["suggestions"].is_array());

    let r = refuse(&["caps", "sphere"], &[]);
    assert!(r.error.contains("several kinds"), "{}", r.error);
    for k in ["shape.sphere", "mesh_shape.sphere", "light_shape.sphere"] {
        assert!(r.suggestions.contains(&k.to_string()), "{k}: {r:?}");
    }

    let r = refuse(&["cap"], &[]);
    assert_eq!(r.suggestions, ["caps"]);
    assert!(refuse(&[], &[]).error.contains("needs a command"));
    // No suggestions: none in the line.
    let r = refuse(&["effects", "x"], &[]);
    assert!(r.to_json().get("suggestions").is_none());
}

// spec: SFX-302
#[test]
fn explain_takes_a_block_a_key_or_a_path() {
    // A block first: `soft` is a feature.
    let v = run(&["explain", "soft"], &[]);
    assert_eq!(v["cap"]["key"], "feature.soft");
    let v = run(&["explain", "capacity"], &[]);
    assert_eq!(v["param"]["key"], "capacity");
    assert!(!v["param"]["description"].as_str().unwrap().is_empty());

    let v = run(&["explain", "core.shape.radius"], &[]);
    assert_eq!(v["param"]["key"], "shape.radius");

    let v = run(&["explain", "core.bursts[0].count"], &[]);
    assert_eq!(v["param"]["key"], "bursts.count", "{v}");

    let v = run(&["explain", "field.orbit"], &[]);
    assert_eq!(v["cap"]["key"], "field.orbit");

    let r = refuse(&["explain", "shape.radus"], &[]);
    assert!(r.suggestions.contains(&"shape.radius".to_string()), "{r:?}");
}

// spec: SFX-302
#[test]
fn examples_are_emitters_that_use_the_block_as_ron() {
    let effects = presets();
    let v = run(&["examples", "look.wisp"], &effects);
    let total = v["total"].as_u64().unwrap();
    assert!(total >= 1);
    let list = v["examples"].as_array().unwrap();
    assert_eq!(list.len() as u64, total.min(3));
    for e in list {
        let ron = e["ron"].as_str().unwrap();
        let emitter = io::emitter_from_ron(ron).expect("the RON reads back");
        assert_eq!(emitter.name, e["emitter"].as_str().unwrap());
        assert_eq!(
            bevy_simple_effects::simple_effects::look::find(&emitter.appearance.look)
                .unwrap()
                .name,
            "wisp"
        );
    }
    let all = run(&["examples", "wisp", "--limit", "0"], &effects);
    assert_eq!(all["examples"].as_array().unwrap().len() as u64, total);
    let one = run(&["examples", "wisp", "--limit", "1"], &effects);
    assert_eq!(one["examples"].as_array().unwrap().len(), 1);
    assert!(
        refuse(&["examples", "wisp", "--limit", "x"], &effects)
            .error
            .contains("whole number")
    );

    // An effect's own feature: no emitter.
    let v = run(&["examples", "feature.prewarm", "--limit", "1"], &effects);
    assert!(v["total"].as_u64().unwrap() >= 1);
    assert!(v["examples"][0].get("emitter").is_none());
}

// spec: SFX-302
#[test]
fn find_returns_exactly_the_effects_that_use_every_block() {
    let effects = presets();
    let v = run(&["find", "wisp", "field.radial"], &effects);
    let hits: Vec<&str> = v["effects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["effect"].as_str().unwrap())
        .collect();
    assert_eq!(v["caps"], serde_json::json!(["look.wisp", "field.radial"]));
    for (_, def) in &effects {
        let def = def.as_ref().unwrap();
        let both = core_kit::uses_all(def, &["look.wisp", "field.radial"]);
        assert_eq!(hits.contains(&def.name.as_str()), both, "{}", def.name);
    }
    assert!(refuse(&["find"], &effects).error.contains("one KEY"));
    assert!(!refuse(&["find", "wisp", "nope"], &effects).error.is_empty());
}

// spec: SFX-302
#[test]
fn the_help_lists_every_command_and_the_editors_help_names_kit() {
    for c in kit::COMMANDS {
        assert!(
            kit::KIT_HELP.lines().any(|l| l.trim_start().starts_with(c)),
            "{c} in kit --help"
        );
    }
    assert!(simple_effects_editor::config::HELP.contains("kit"));
}

// spec: SFX-302
#[test]
fn without_a_directory_the_builtins_are_searched() {
    let b = kit::builtins();
    assert_eq!(b.len(), bevy_simple_effects::effects::BUILTINS.len());
    let v = run(&["find", "look.flame"], &b);
    assert!(
        v["effects"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["effect"] == "thruster_flame")
    );
}

fn loaded(name: &str, text: &str) -> Loaded {
    let looks = bevy_simple_effects::effects::builtin_looks();
    let known: Vec<&str> = looks.iter().map(String::as_str).collect();
    (
        name.to_string(),
        io::from_ron_with_looks(text, &known).map_err(|e| io::report(name, text, &e)),
    )
}

// spec: SFX-305
#[test]
fn check_reads_targets_by_file_or_name_and_reports_lines() {
    let effects = presets();
    let v = run(&["check", "sparks", "laser_beam.effect.ron"], &effects);
    assert_eq!(v["files"].as_array().unwrap().len(), 2);
    assert_eq!(v["files"][0]["effect"], "sparks");
    assert_eq!(v["files"][1]["file"], "laser_beam.effect.ron");

    let bad = loaded(
        "bad.ron",
        "EffectDef(\n    name: \"x\",\n    emitters: [],\n    nope: 1,\n)\n",
    );
    let mut with_bad = effects.clone();
    with_bad.push(bad);
    let r = refuse(&["check", "sparks", "bad.ron"], &with_bad);
    let j = r.to_json();
    assert_eq!(j["ok"], false);
    assert_eq!(j["files"][0]["ok"], true);
    assert_eq!(j["files"][1]["ok"], false);
    let err = j["files"][1]["errors"][0].as_str().unwrap();
    assert!(err.starts_with("bad.ron:"), "{err}");

    let r = refuse(&["check", "sparkz"], &effects);
    assert!(r.suggestions.contains(&"sparks".to_string()), "{r:?}");
}

// spec: SFX-305
#[test]
fn stats_runs_a_target_with_options() {
    let effects = presets();
    let v = run(
        &["stats", "sparks", "--seconds", "1", "--seed", "3"],
        &effects,
    );
    let s = &v["stats"];
    assert_eq!(s["steps"], 60);
    assert_eq!(s["seconds"], 1.0);
    assert_eq!(s["fingerprint"].as_str().unwrap().len(), 16);
    assert_eq!(v["seed"], 3);
    let names: Vec<&str> = s["emitters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    let (_, def) = effects
        .iter()
        .find(|(f, _)| f == "sparks.effect.ron")
        .unwrap();
    let want: Vec<&str> = def
        .as_ref()
        .unwrap()
        .emitters
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(names, want);
    // The same line, the same numbers; another seed, another fingerprint.
    assert_eq!(
        run(
            &["stats", "sparks", "--seconds", "1", "--seed", "3"],
            &effects
        ),
        v
    );
    let other = run(
        &["stats", "sparks", "--seconds", "1", "--seed", "4"],
        &effects,
    );
    assert_ne!(other["stats"]["fingerprint"], s["fingerprint"]);
    let moving = run(
        &["stats", "sparks", "--seconds", "1", "--move", "0,0,2"],
        &effects,
    );
    assert_eq!(
        moving["stats"]["motion"],
        serde_json::json!([0.0, 0.0, 2.0])
    );
    for bad in [
        &["stats", "sparks", "--seconds", "x"][..],
        &["stats", "sparks", "--seconds", "500"],
        &["stats", "sparks", "--move", "1,2"],
        &["stats", "sparks", "--move", "1,x,2,3"],
        &["stats", "sparks", "--seed", "-1"],
        &["stats", "sparks", "extra"],
    ] {
        refuse(bad, &effects);
    }
}

// spec: SFX-306
#[test]
fn lint_replies_with_findings_counts_and_stats() {
    let mut def = bevy_simple_effects::simple_effects::EffectDef::new("bare");
    let mut e = bevy_simple_effects::simple_effects::EmitterDef::new("e");
    e.capacity = 4;
    def.emitters.push(e);
    let text = io::to_ron(&def).unwrap();
    let effects = vec![loaded("bare.ron", &text)];
    assert!(effects[0].1.is_ok(), "{:?}", effects[0].1);
    let v = run(&["lint", "bare", "--no-controls"], &effects);
    assert_eq!(v["effect"], "bare");
    let findings = v["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f["lint"] == "pool_full" && f["severity"] == "warning")
    );
    assert!(
        findings
            .iter()
            .any(|f| f["lint"] == "missing_text" && f["severity"] == "note")
    );
    assert_eq!(
        v["warnings"].as_u64().unwrap() + v["notes"].as_u64().unwrap(),
        findings.len() as u64
    );
    assert!(
        findings
            .iter()
            .all(|f| f["fix"].as_str().is_some_and(|x| !x.is_empty()))
    );
    assert!(v["stats"]["fingerprint"].is_string());
}

// spec: SFX-306
#[test]
fn the_shipped_presets_have_no_lint_warnings_but_missile_trails_rise() {
    // missile_trail's `rise` multiplies a wind of 0 (found by this lint, 2026-12-09; the
    // preset is the user's to fix). Every other preset has no warning.
    let effects = presets();
    for (file, def) in &effects {
        let def = def.as_ref().unwrap();
        let (findings, _) = bevy_simple_effects::simple_effects::lint::lint(
            def,
            &bevy_simple_effects::simple_effects::lint::LintConfig::of(def),
        );
        let warnings: Vec<String> = findings
            .iter()
            .filter(|f| f.severity == bevy_simple_effects::simple_effects::lint::Severity::Warning)
            .map(|f| format!("{}: {}", f.lint, f.path))
            .collect();
        if def.name == "missile_trail" {
            assert_eq!(warnings, ["dead_control: control.rise"], "{file}");
        } else {
            assert!(warnings.is_empty(), "{file}: {warnings:?}");
        }
    }
}

// spec: SFX-305
#[test]
fn diff_compares_two_targets() {
    let effects = presets();
    let v = run(&["diff", "sparks", "sparks"], &effects);
    assert_eq!(v["changes"], serde_json::json!([]));
    let v = run(&["diff", "sparks", "muzzle_flash"], &effects);
    let changes = v["changes"].as_array().unwrap();
    assert!(changes.iter().any(|c| c["path"] == "effect.name"
        && c["before"] == "sparks"
        && c["after"] == "muzzle_flash"));
    refuse(&["diff", "sparks"], &effects);
}

// spec: SFX-308
#[test]
fn the_presets_hold_their_reference_numbers() {
    let text = include_str!("../golden/preset_stats.json");
    let reference: Vec<Value> = serde_json::from_str(text).expect("the reference file");
    let effects = presets();
    let defs: Vec<_> = effects
        .iter()
        .filter_map(|(_, d)| d.as_ref().ok())
        .collect();
    assert_eq!(
        reference
            .iter()
            .map(|r| r["effect"].as_str().unwrap())
            .collect::<Vec<_>>(),
        defs.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(),
        "every preset has its entry, in file order (`just golden`)"
    );
    let mut failed = Vec::new();
    for (r, d) in reference.iter().zip(&defs) {
        if let Err(e) = kit::golden_matches(r, &kit::golden_entry(d)) {
            failed.push(format!("{}: {e}", d.name));
        }
    }
    assert!(
        failed.is_empty(),
        "run `just golden` if the change is meant:\n{}",
        failed.join("\n")
    );
}

// spec: SFX-308
#[test]
fn golden_matching_allows_a_little_drift() {
    let r = serde_json::json!({"effect": "x", "steps": 60, "finished_at": 1.0, "peak_live": 100,
        "emitters": [{"name": "a", "peak_live": 100, "mean_live": 50.0}]});
    assert!(kit::golden_matches(&r, &r).is_ok());
    let mut n = r.clone();
    n["peak_live"] = 109.into();
    n["emitters"][0]["mean_live"] = 54.9.into();
    n["finished_at"] = 1.2.into();
    assert!(kit::golden_matches(&r, &n).is_ok());
    for (k, v) in [
        ("peak_live", serde_json::json!(112)),
        ("finished_at", serde_json::json!(1.3)),
        ("finished_at", Value::Null),
        ("steps", serde_json::json!(61)),
    ] {
        let mut n = r.clone();
        n[k] = v;
        assert!(kit::golden_matches(&r, &n).is_err(), "{k}");
    }
    let mut n = r.clone();
    n["emitters"][0]["name"] = "b".into();
    assert!(kit::golden_matches(&r, &n).is_err());
    // Small counts: 2 particles either way.
    let s = serde_json::json!({"effect": "x", "steps": 1, "finished_at": null, "peak_live": 1, "emitters": []});
    let mut n = s.clone();
    n["peak_live"] = 3.into();
    assert!(kit::golden_matches(&s, &n).is_ok());
    n["peak_live"] = 4.into();
    assert!(kit::golden_matches(&s, &n).is_err());
}

fn recipes() -> Vec<kit::LoadedRecipe> {
    kit::read_recipes(Path::new(bevy_simple_effects::effects::RECIPES_DIR))
}

fn run_r(args: &[&str]) -> Value {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    kit::run_with(&args, &presets(), &recipes()).unwrap_or_else(|r| panic!("{args:?}: {}", r.error))
}

fn refuse_r(args: &[&str]) -> kit::Refusal {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    match kit::run_with(&args, &presets(), &recipes()) {
        Ok(v) => panic!("{args:?} answered {v}"),
        Err(r) => r,
    }
}

// spec: SFX-314
#[test]
fn every_shipped_recipe_reads_and_draws_alone() {
    use bevy_simple_effects::simple_effects::{EffectDef, lint, param};
    let all = recipes();
    assert!(all.len() >= 10, "{}", all.len());
    for (file, r) in &all {
        let e = r.as_ref().unwrap_or_else(|err| panic!("{file}: {err}"));
        assert_eq!(format!("{}.recipe.ron", e.name), *file);
        assert!(e.description.contains("Cut from the preset"), "{file}");
        let mut def = EffectDef::new("probe");
        def.emitters.push(e.clone());
        assert!(
            param::validate(&def).is_ok(),
            "{file}: {:?}",
            param::validate(&def)
        );
        let (findings, _) = lint::lint(&def, &lint::LintConfig::of(&def));
        assert!(
            !findings
                .iter()
                .any(|f| f.lint == "nothing_drawn" || f.lint == "invisible"),
            "{file}: {findings:?}"
        );
    }
}

// spec: SFX-314
#[test]
fn the_built_in_recipes_are_the_directory() {
    // An installed binary has no recipes directory: the built-in recipes are the same files.
    let built = kit::builtin_recipes();
    let dir = recipes();
    assert_eq!(built.len(), dir.len());
    for ((bf, b), (df, d)) in built.iter().zip(&dir) {
        assert_eq!(bf, df);
        assert_eq!(b, d, "{bf}");
    }
}

// spec: SFX-305
#[test]
fn a_file_on_the_line_comes_before_the_directory() {
    let tmp = std::env::temp_dir().join(format!("sfx-kit-order-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let shipped = Path::new(bevy_simple_effects::effects::DIR).join("sparks.effect.ron");
    let mut def = kit::read_file(&shipped).unwrap();
    def.description = "an edited copy".into();
    let copy = tmp.join("sparks.effect.ron");
    std::fs::write(&copy, io::to_ron(&def).unwrap()).unwrap();
    let line = copy.to_string_lossy().into_owned();
    let args: Vec<String> = ["check".to_string(), line.clone()].into();
    let effects = kit::effects_for(&args, Some(Path::new(bevy_simple_effects::effects::DIR)));
    assert_eq!(effects[0].0, line);
    let v = run(&["stats", &line, "--seconds", "0.1"], &effects);
    assert!(v.is_object());
    // By its name too, the copy on the line is found first.
    let (_, first) = effects
        .iter()
        .find(|(_, d)| d.as_ref().is_ok_and(|d| d.name == "sparks"))
        .unwrap();
    assert_eq!(first.as_ref().unwrap().description, "an edited copy");
    std::fs::remove_dir_all(&tmp).unwrap();
}

// spec: SFX-314
#[test]
fn recipe_commands() {
    let v = run_r(&["recipes"]);
    assert!(
        v["recipes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["name"] == "embers")
    );
    assert_eq!(v["knobs"].as_array().unwrap().len(), 8);
    let v = run_r(&[
        "recipe",
        "embers",
        "--as",
        "motes",
        "--size",
        "2",
        "--color",
        "0.2,1,0.4",
    ]);
    assert_eq!(v["emitter"], "motes");
    let e = io::emitter_from_ron(v["ron"].as_str().unwrap()).unwrap();
    assert_eq!(e.name, "motes");
    assert_eq!(e.quick.color_strength, 1.0);
    assert!(
        refuse_r(&["recipe", "embrs"])
            .suggestions
            .contains(&"embers".to_string())
    );
    assert!(
        refuse_r(&["recipe", "embers", "--sise", "2"])
            .suggestions
            .contains(&"size".to_string())
    );
    refuse_r(&["recipe", "embers", "--size", "big"]);
    refuse_r(&["recipe", "embers", "--at", "1,2"]);
    refuse_r(&["recipe", "embers", "--size"]);
}

// spec: SFX-315
#[test]
fn every_archetype_builds_from_the_shipped_recipes_without_warnings() {
    use bevy_simple_effects::simple_effects::{lint, param, recipe};
    for a in recipe::ARCHETYPES {
        let v = run_r(&[
            "new",
            "x",
            "--archetype",
            a.name,
            "--palette",
            "arcane",
            "--scale",
            "1.5",
        ]);
        assert_eq!(v["archetype"], a.name);
        let def = io::from_ron(v["ron"].as_str().unwrap()).unwrap();
        assert!(
            param::validate(&def).is_ok(),
            "{}: {:?}",
            a.name,
            param::validate(&def)
        );
        assert_eq!(def.duration.is_none(), a.looping, "{}", a.name);
        let mut cfg = lint::LintConfig::of(&def);
        cfg.controls = false;
        if a.moves {
            cfg.run.motion = lint::MOTION;
        }
        let (findings, _) = lint::lint(&def, &cfg);
        let warnings: Vec<_> = findings
            .iter()
            .filter(|f| f.severity == lint::Severity::Warning)
            .map(|f| format!("{} {}", f.lint, f.path))
            .collect();
        assert!(warnings.is_empty(), "{}: {warnings:?}", a.name);
    }
    assert!(
        refuse_r(&["new", "x", "--archetype", "impakt"])
            .suggestions
            .contains(&"impact".to_string())
    );
    refuse_r(&["new", "x"]);
    refuse_r(&["new", "x", "--archetype", "impact", "--palette", "fyre"]);
    refuse_r(&["new", "x", "--archetype", "impact", "--color", "1,0"]);
    refuse_r(&["new", "x", "--archetype", "impact", "--duration", "0"]);
    refuse_r(&["new", "x", "--archetype", "impact", "--duration", "-1"]);
    refuse_r(&["new", "a b", "--archetype", "impact"]);
    refuse_r(&["new", "../x", "--archetype", "impact"]);
    refuse_r(&["recipe", "flash", "--as", "a b"]);
}

// spec: SFX-313
#[test]
fn every_preset_rescales_and_retimes() {
    use bevy_simple_effects::simple_effects::{intent, param};
    for (file, def) in presets() {
        let def = def.unwrap_or_else(|e| panic!("{file}: {e}"));
        for f in [0.25f32, 4.0] {
            for (verb, out) in [
                ("rescale", intent::rescale(&def, f)),
                ("retime", intent::retime(&def, f)),
            ] {
                let out = out.unwrap_or_else(|e| panic!("{file} {verb} {f}: {e}"));
                param::validate(&out).unwrap_or_else(|e| panic!("{file} {verb} {f}: {e:?}"));
            }
        }
    }
}

// spec: SFX-313
#[test]
fn intent_commands_reply_with_ron_and_changes() {
    let v = run_r(&["retime", "explosion", "2"]);
    let changes = v["changes"].as_array().unwrap();
    assert!(
        changes
            .iter()
            .any(|c| c["path"] == "effect.duration" && c["before"] == "4" && c["after"] == "8")
    );
    assert!(io::from_ron(v["ron"].as_str().unwrap()).is_ok());
    let v = run_r(&["rescale", "sparks", "1"]);
    assert_eq!(v["changes"], serde_json::json!([]));
    let v = run_r(&["loop", "explosion"]);
    assert!(
        v["changes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["path"] == "effect.duration")
    );
    run_r(&["one_shot", "sparks", "2"]);
    refuse_r(&["rescale", "sparks"]);
    refuse_r(&["rescale", "sparks", "0"]);
    refuse_r(&["one_shot", "sparks"]);
    refuse_r(&["loop", "sparks", "2"]);
    // The palettes list both kinds.
    let v = run_r(&["palettes"]);
    assert_eq!(v["palettes"].as_array().unwrap().len(), 8);
    assert_eq!(v["profiles"].as_array().unwrap().len(), 6);
}

// spec: SFX-312
#[test]
fn curve_preset_is_a_curve_set() {
    use simple_effects_editor::control::cli::request;
    let a = |line: &str| -> Vec<String> { line.split_whitespace().map(String::from).collect() };
    let r = request(&a("curve core.color preset ice --scale 2")).unwrap();
    assert_eq!(r["edit"]["op"], "set");
    let keys = r["edit"]["keys"].as_array().unwrap();
    assert_eq!(keys.len(), 3);
    assert_eq!(keys[0]["value"], serde_json::json!([5.0, 7.0, 9.0, 1.0]));
    assert_eq!(keys[0]["interp"], Value::Null);
    let r = request(&a("curve core.size preset pop")).unwrap();
    assert_eq!(r["edit"]["keys"][1]["value"], serde_json::json!([1.0]));
    let err = request(&a("curve core.size preset popp")).unwrap_err();
    assert!(
        err.contains("fire_cooling") && err.contains("pulse"),
        "{err}"
    );
    assert!(request(&a("curve core.size get --scale 2")).is_err());
    assert_eq!(r["edit"]["life"], true);
}

// spec: SFX-312
#[test]
fn a_curve_preset_lays_its_keys_over_the_life() {
    use bevy_simple_effects::effects::thruster_flame;
    use bevy_simple_effects::simple_effects::{Input, Interp, Loop, Prop, param};
    use simple_effects_editor::EditorAction as A;
    use simple_effects_editor::config::EditorConfig;
    use simple_effects_editor::model::{CurveEdit, EditorState, KeySpec, try_update};
    let mut lib = std::collections::BTreeMap::new();
    lib.insert(thruster_flame::NAME.to_string(), thruster_flame::def());
    let mut s = EditorState::new(&EditorConfig::default(), lib);
    let set = |s: &mut EditorState, keys: Vec<KeySpec>, life: bool| {
        try_update(
            s,
            A::EditCurve {
                path: "core.size".into(),
                inner: 0,
                edit: CurveEdit::Set { keys, life },
            },
        )
        .unwrap();
    };
    // A plain size curve (the preset's is a curve of curves) over the emitter's age, stepped,
    // repeating.
    try_update(
        &mut s,
        A::SetParam {
            path: "core.size.kind".into(),
            value: 0.0,
        },
    )
    .unwrap();
    let k = |t: f32, v: f32, interp| KeySpec {
        t,
        value: vec![v],
        interp,
    };
    set(
        &mut s,
        vec![k(0.0, 1.0, Some(Interp::Step)), k(2.0, 3.0, None)],
        false,
    );
    let age = param::input_index(Input::NodeAge) as f32;
    try_update(
        &mut s,
        A::SetParam {
            path: "core.size.input".into(),
            value: age,
        },
    )
    .unwrap();
    try_update(
        &mut s,
        A::EditCurve {
            path: "core.size".into(),
            inner: 0,
            edit: CurveEdit::Loop {
                side: bevy_simple_effects::simple_effects::LoopSide::After,
                mode: Loop::Repeat,
            },
        },
    )
    .unwrap();
    // The shape `pop` as `ctl curve core.size preset pop` sends it.
    let pop: Vec<KeySpec> = bevy_simple_effects::simple_effects::ramp::profile("pop")
        .unwrap()
        .keys_scaled(1.0)
        .iter()
        .map(|(t, v)| k(*t, *v, None))
        .collect();
    set(&mut s, pop, true);
    let core = s
        .working
        .emitters
        .iter()
        .find(|e| e.name == "core")
        .unwrap();
    let Prop::Curve { input, curve } = &core.size else {
        panic!("{:?}", core.size)
    };
    assert_eq!(*input, Input::ParticleAgeNorm);
    assert!(curve.keys().iter().all(|k| k.interp == Interp::Linear));
    assert_eq!((curve.before(), curve.after()), (Loop::Clamp, Loop::Clamp));
}

// spec: SFX-330
#[test]
fn kit_effects_names_a_shader_versions_style() {
    use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef, Style};
    let effect = |name: &str| EffectDef::new(name).emitter(EmitterDef::new("e").rate(10.0));
    let loaded: Vec<Loaded> = vec![
        ("orb.effect.ron".into(), Ok(effect("orb"))),
        (
            "orb_shader.effect.ron".into(),
            Ok(effect("orb_shader").style(Style::Shader).family("orb")),
        ),
    ];
    let v = run(&["effects"], &loaded);
    let list = v["effects"].as_array().unwrap();
    assert!(list[0].get("style").is_none(), "{v}");
    assert_eq!(list[1]["style"], "shader");
    assert_eq!(list[1]["family"], "orb");
}

//! Lints (spec docs/spec.md SFX-306).

use simple_effects::glam::{Vec3, Vec4};
use simple_effects::lint::{self, LintConfig, Severity};
use simple_effects::quick::{Control, ControlTarget, MapMode};
use simple_effects::{Burst, EffectDef, EmitterDef, Field, Prop, Trigger, TriggerEvent};

/// A clean effect: described, its particles well above the floor, a steady loop.
fn clean() -> EffectDef {
    let mut e = EmitterDef::new("e");
    e.description = "dots".into();
    let mut def = EffectDef::new("t");
    def.description = "a test".into();
    def.provenance = "original".into();
    def.preview_height = 2.0;
    def.emitters.push(e);
    def
}

fn lints(def: &EffectDef) -> Vec<(&'static str, String)> {
    let (f, _) = lint::lint(def, &LintConfig::of(def));
    f.into_iter().map(|f| (f.lint, f.path)).collect()
}

fn has(def: &EffectDef, lint: &str, path: &str) -> bool {
    lints(def).iter().any(|(l, p)| *l == lint && p == path)
}

fn burst(time: f32, count: u32) -> Burst {
    Burst {
        time,
        count,
        repeat: None,
        repeat_jitter: 0.0,
        count_jitter: 0.0,
    }
}

// spec: SFX-306
#[test]
fn a_clean_effect_has_no_findings() {
    assert_eq!(lints(&clean()), []);
}

// spec: SFX-306
#[test]
fn every_lint_is_listed_once_with_its_severity() {
    let mut names: Vec<&str> = lint::LINTS.iter().map(|(n, _, _)| *n).collect();
    let n = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), n);
    for (name, sev, what) in lint::LINTS {
        assert!(!what.is_empty(), "{name}");
        let warn = [
            "nothing_drawn",
            "invisible",
            "pool_full",
            "never_ends",
            "late_burst",
            "unknown_look_param",
            "dead_control",
            "volume_unshaded",
            "volume_mesh",
        ]
        .contains(name);
        assert_eq!(*sev == Severity::Warning, warn, "{name}");
    }
    // Every lint the code reports is listed (its severity comes from the list).
    let src = include_str!("../../src/lint.rs");
    let listed: Vec<&str> = lint::LINTS.iter().map(|(n, _, _)| *n).collect();
    let mut reported = 0;
    for chunk in src.split("find(").skip(1) {
        let name = chunk
            .trim_start()
            .strip_prefix('"')
            .and_then(|r| r.split('"').next());
        if let Some(name) = name {
            reported += 1;
            assert!(
                listed.contains(&name),
                "`{name}` is reported but not in LINTS"
            );
        }
    }
    assert!(reported >= listed.len());
}

// spec: SFX-306
#[test]
fn nothing_drawn_and_needs_motion() {
    let mut def = clean();
    def.emitters[0].rate = Prop::Const(0.0);
    assert!(has(&def, "nothing_drawn", "e"));
    // Emitting by distance: the lint moves the effect, and it draws.
    def.emitters[0].per_distance = Prop::Const(3.0);
    assert_eq!(LintConfig::of(&def).run.motion, lint::MOTION);
    assert!(lints(&def).is_empty(), "{:?}", lints(&def));
    // Without the motion it is a note, not a warning.
    let mut cfg = LintConfig::of(&def);
    cfg.run.motion = Vec3::ZERO;
    let (f, _) = lint::lint(&def, &cfg);
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].lint, "needs_motion");
    assert_eq!(f[0].severity, Severity::Note);
    // Off: nothing to say.
    def.emitters[0].per_distance = Prop::Const(0.0);
    def.emitters[0].enabled = false;
    assert!(lints(&def).is_empty());
}

// spec: SFX-306
#[test]
fn an_emitter_only_the_intensity_or_a_control_turns_on_is_drawn() {
    let mut def = clean();
    // Only at intensity 0: a rate curve over the intensity from 10 down to 0.
    def.emitters[0].rate = Prop::curve(
        simple_effects::Input::Intensity,
        simple_effects::Curve::new(vec![
            simple_effects::Key::new(0.0, 10.0),
            simple_effects::Key::new(0.5, 0.0),
        ]),
    );
    assert!(!has(&def, "nothing_drawn", "e"), "{:?}", lints(&def));
    // Only with a control up: the rate set to 10 times the control (at its default the
    // definition's own rate, 0).
    let mut def = clean();
    def.emitters[0].rate = Prop::Const(0.0);
    def.controls.push(
        Control::slider("on", "On", (0.0, 1.0), 0.0).target(ControlTarget {
            path: "e.rate".into(),
            mode: MapMode::Set,
            scale: 10.0,
            offset: 0.0,
        }),
    );
    assert!(!has(&def, "nothing_drawn", "e"), "{:?}", lints(&def));
    let mut no_controls = LintConfig::of(&def);
    no_controls.controls = false;
    let (f, _) = lint::lint(&def, &no_controls);
    assert!(f.iter().any(|f| f.lint == "nothing_drawn"));
}

// spec: SFX-306
#[test]
fn invisible_unless_it_carries_children() {
    let mut def = clean();
    def.emitters[0].color = Prop::Const(Vec4::new(1.0, 1.0, 1.0, 0.0));
    assert!(has(&def, "invisible", "e"));
    let mut child = EmitterDef::new("child");
    child.description = "the child".into();
    child.rate = Prop::Const(0.0);
    child.trigger = Some(Trigger {
        parent: "e".into(),
        event: TriggerEvent::Birth,
        count: 1,
        every: 1,
    });
    def.emitters.push(child);
    assert!(!has(&def, "invisible", "e"), "{:?}", lints(&def));
    let mut def = clean();
    def.emitters[0].size = Prop::Const(0.0);
    assert!(has(&def, "invisible", "e"));
    // The distortion look draws no colour: its alpha is not checked.
    let mut def = clean();
    def.emitters[0].appearance.look = "distortion".into();
    def.emitters[0].color = Prop::Const(Vec4::ZERO);
    assert!(!has(&def, "invisible", "e"));
}

// spec: SFX-306
#[test]
fn a_full_pool_of_more_than_one() {
    let mut def = clean();
    def.emitters[0].capacity = 4;
    assert!(has(&def, "pool_full", "e.capacity"));
    def.emitters[0].capacity = 1;
    assert!(!has(&def, "pool_full", "e.capacity"));
}

// spec: SFX-306
#[test]
fn below_the_floor() {
    let mut def = clean();
    def.preview_height = 0.0;
    def.emitters[0].speed = Prop::Const(0.0);
    def.emitters[0]
        .fields
        .push(Field::Gravity(Vec3::new(0.0, -20.0, 0.0)));
    assert!(has(&def, "below_floor", "e"));
}

// spec: SFX-306
#[test]
fn one_shots_and_loops_that_end_wrong() {
    let mut def = clean();
    def.duration = Some(1.0);
    def.emitters[0].lifetime = Prop::Const(100.0);
    assert!(has(&def, "never_ends", "effect.duration"));
    def.emitters[0].lifetime = Prop::Const(1.0);
    assert!(!has(&def, "never_ends", "effect.duration"));
    // A run whose steps round its length down (2.49 s at 1/60 s: 149 steps, 2.483 s) is still
    // the definition's own length.
    let mut short = clean();
    short.duration = Some(1.0);
    short.emitters[0].lifetime = Prop::Const(0.9);
    short.emitters[0].lifetime_jitter = 0.1;
    let seconds = simple_effects::stats::default_seconds(&short);
    assert!((seconds - 2.49).abs() < 1e-5);
    let mut alive = short.clone();
    alive.emitters[0].lifetime = Prop::Const(100.0);
    let mut cfg = simple_effects::stats::RunConfig::of(&short);
    cfg.seconds = seconds;
    let s = simple_effects::stats::run(&alive, &cfg);
    assert!(s.seconds < seconds && s.finished_at.is_none());
    let found = lint::run_lints(&short, &s, &[], "");
    assert!(found.iter().any(|f| f.lint == "never_ends"), "{found:?}");
    // A loop of one burst empties.
    let mut def = clean();
    def.emitters[0].rate = Prop::Const(0.0);
    def.emitters[0].bursts.push(burst(0.0, 5));
    assert!(has(&def, "loop_empties", "effect.duration"));
    // A burst at the duration never fires.
    let mut def = clean();
    def.duration = Some(1.0);
    def.emitters[0].bursts.push(burst(1.0, 5));
    assert!(has(&def, "late_burst", "e.bursts[0].time"));
}

// spec: SFX-306
#[test]
fn look_parameters_and_colours() {
    let mut def = clean();
    def.emitters[0].appearance.look = "glow".into();
    def.emitters[0].appearance.params.insert("nope".into(), 1.0);
    assert!(has(&def, "unknown_look_param", "e.look.nope"));
    let width = simple_effects::look::find("glow")
        .unwrap()
        .params
        .iter()
        .find(|p| p.name == "width")
        .unwrap();
    let span = width.range.1 - width.range.0;
    let mut def = clean();
    def.emitters[0].appearance.look = "glow".into();
    def.emitters[0]
        .appearance
        .params
        .insert("width".into(), width.range.1 + span * 1.01);
    assert!(has(&def, "look_param_range", "e.look.width"));
    let mut def = clean();
    def.emitters[0].color = Prop::Const(Vec4::new(65.0, 1.0, 1.0, 1.0));
    assert!(has(&def, "hot_colour", "e.color"));
    def.emitters[0].color = Prop::Const(Vec4::new(64.0, 1.0, 1.0, 1.0));
    assert!(!has(&def, "hot_colour", "e.color"));
}

// spec: SFX-306
#[test]
fn missing_texts() {
    let mut def = clean();
    def.description.clear();
    def.provenance.clear();
    def.emitters[0].description.clear();
    for p in ["effect.description", "effect.provenance", "e.description"] {
        assert!(has(&def, "missing_text", p), "{p}");
    }
}

// spec: SFX-306
#[test]
fn a_control_that_changes_nothing() {
    // It multiplies a wind of 0 (missile_trail's `rise` before it was found).
    let mut def = clean();
    def.emitters[0].fields.push(Field::Air {
        wind: Vec3::ZERO,
        rate: Prop::Const(1.0),
    });
    let target = |path: &str| ControlTarget {
        path: path.into(),
        mode: MapMode::Multiply,
        scale: 1.0,
        offset: 0.0,
    };
    def.controls.push(
        Control::slider("rise", "Rise", (0.0, 2.0), 1.0).target(target("e.fields[0].wind.y")),
    );
    def.controls
        .push(Control::slider("size", "Size", (0.5, 2.0), 1.0).target(target("e.size")));
    assert!(has(&def, "dead_control", "control.rise"));
    assert!(!has(&def, "dead_control", "control.size"));
    // Idle: its emitter draws nothing unless another control turns it on.
    let mut def = clean();
    let mut b = EmitterDef::new("b");
    b.description = "b".into();
    b.rate = Prop::Const(0.0);
    def.emitters.push(b);
    def.controls.push(
        Control::slider("b_on", "B", (0.0, 1.0), 0.0).target(ControlTarget {
            path: "b.rate".into(),
            mode: MapMode::Set,
            scale: 10.0,
            offset: 0.0,
        }),
    );
    def.controls
        .push(Control::slider("b_size", "B size", (0.5, 2.0), 1.0).target(target("b.size")));
    assert!(
        has(&def, "idle_control", "control.b_size"),
        "{:?}",
        lints(&def)
    );
    assert!(!has(&def, "dead_control", "control.b_on"));
}

// spec: SFX-306
#[test]
fn warnings_come_first() {
    let mut def = clean();
    def.description.clear();
    def.emitters[0].capacity = 4;
    let (f, _) = lint::lint(&def, &LintConfig::of(&def));
    let sev: Vec<Severity> = f.iter().map(|f| f.severity).collect();
    let mut sorted = sev.clone();
    sorted.sort();
    assert_eq!(sev, sorted);
    assert_eq!(f[0].lint, "pool_full");
}

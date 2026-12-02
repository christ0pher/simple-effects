//! The editor's functional core, without an app (spec simple_effects.md SFX-029).

use bevy_simple_effects::effects::thruster_flame;
use bevy_simple_effects::simple_effects::param;
use bevy_simple_effects::simple_effects::{
    Curve, EffectDef, EmitterDef, Input, Interp, Prop, glam::Vec4,
};
use proptest::prelude::*;
use simple_effects_editor::config::{Aa, EditorConfig, FpsCap, ProbeConfig, SceneView, TONEMAPS};
use simple_effects_editor::model::{
    DockTab, EditorAction as A, EditorState, Effect, file_stem, hovered_emitter, parse_def,
    render_export, shown_hover, update,
};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

fn spark() -> EffectDef {
    EffectDef::new("spark").emitter(
        EmitterDef::new("s")
            .rate(Prop::curve(
                Input::Intensity,
                Curve::linear(&[(0.0, 10.0), (1.0, 100.0)]),
            ))
            .color(Prop::curve(
                Input::ParticleAgeNorm,
                Curve::linear(&[(0.0, Vec4::ONE), (1.0, Vec4::ZERO)]),
            )),
    )
}

fn state() -> EditorState {
    let mut lib = BTreeMap::new();
    lib.insert("spark".to_string(), spark());
    lib.insert(thruster_flame::NAME.to_string(), thruster_flame::def());
    EditorState::new(&EditorConfig::default(), lib)
}

fn run(s: &mut EditorState, actions: impl IntoIterator<Item = A>) -> Vec<Effect> {
    actions.into_iter().flat_map(|a| update(s, a)).collect()
}

fn rate_keys(s: &EditorState) -> Vec<(f32, f32)> {
    let Prop::Curve { curve, .. } = &s.working.emitters[0].rate else {
        panic!("{:?}", s.working.emitters[0].rate)
    };
    curve.keys().iter().map(|k| (k.t, k.value)).collect()
}

// spec: SFX-029
#[test]
fn a_new_state_shows_the_first_effect() {
    let s = state();
    assert_eq!(s.names, ["spark", "thruster_flame"]);
    assert_eq!(s.working, spark());
    assert!(!s.dirty && !s.can_undo());
    let c = EditorConfig {
        effect: Some("thruster_flame".into()),
        emitter: Some("glow".into()),
        ..EditorConfig::default()
    };
    let s = EditorState::new(&c, state().library);
    assert_eq!(s.working.name, "thruster_flame");
    assert_eq!(s.emitter, Some(1));
}

// spec: SFX-029
#[test]
fn a_parameter_edit_registers_the_definition() {
    let mut s = state();
    let fx = update(
        &mut s,
        A::SetParam {
            path: "s.rate.keys[1].value".into(),
            value: 250.0,
        },
    );
    assert_eq!(rate_keys(&s), [(0.0, 10.0), (1.0, 250.0)]);
    assert_eq!(fx, vec![Effect::Register(s.working.clone())]);
    assert_eq!(s.library["spark"], s.working);
    assert!(s.dirty && s.can_undo());
    assert_eq!(s.param.as_deref(), Some("s.rate.keys[1].value"));
    // A refused edit changes nothing and says why.
    let before = s.clone();
    let fx = update(
        &mut s,
        A::SetParam {
            path: "s.nope".into(),
            value: 1.0,
        },
    );
    assert!(fx.is_empty());
    assert!(s.message.contains("no parameter"));
    assert_eq!(s.working, before.working);
}

// spec: SFX-029
#[test]
fn curve_actions_add_move_delete_and_set_interpolation() {
    let mut s = state();
    run(&mut s, [A::SelectCurve(Some("s.rate".into()))]);
    assert!(s.show_curve);
    run(&mut s, [A::AddKey { t: 0.5 }]);
    assert_eq!(rate_keys(&s), [(0.0, 10.0), (0.5, 55.0), (1.0, 100.0)]);
    assert_eq!(s.curve.key, Some(1));
    // Dragged past its neighbour: the selection follows the key.
    run(
        &mut s,
        [A::MoveKey {
            key: 1,
            t: 1.5,
            value: vec![70.0],
        }],
    );
    assert_eq!(rate_keys(&s), [(0.0, 10.0), (1.0, 100.0), (1.5, 70.0)]);
    assert_eq!(s.curve.key, Some(2));
    run(
        &mut s,
        [A::SetInterp {
            key: 0,
            interp: Interp::Smooth,
        }],
    );
    let Prop::Curve { curve, .. } = &s.working.emitters[0].rate else {
        panic!()
    };
    assert_eq!(curve.keys()[0].interp, Interp::Smooth);
    run(&mut s, [A::DeleteKey { key: 2 }, A::DeleteKey { key: 1 }]);
    assert_eq!(rate_keys(&s), [(0.0, 10.0)]);
    // The last key stays.
    run(&mut s, [A::DeleteKey { key: 0 }]);
    assert_eq!(rate_keys(&s).len(), 1);
    assert!(s.message.contains("at least one key"));
    // A constant has no keys.
    run(
        &mut s,
        [A::SelectCurve(Some("s.size".into())), A::AddKey { t: 0.5 }],
    );
    assert!(s.message.contains("constant"));
}

// spec: SFX-029
#[test]
fn a_picked_colour_is_the_colour_times_its_hdr_factor() {
    let mut s = state();
    run(
        &mut s,
        [
            A::SelectCurve(Some("s.color".into())),
            A::PickColor {
                key: 0,
                rgb: [1.0, 0.5, 0.25],
                hdr: 4.0,
                alpha: 0.5,
            },
        ],
    );
    let Prop::Curve { curve, .. } = &s.working.emitters[0].color else {
        panic!()
    };
    assert_eq!(curve.keys()[0].value, Vec4::new(4.0, 2.0, 1.0, 0.5));
    assert_eq!(curve.keys()[0].t, 0.0, "the key keeps its time");
}

// spec: SFX-029
#[test]
fn inner_curves_are_added_moved_and_removed() {
    let mut s = state();
    run(
        &mut s,
        [A::SelectEffect(1), A::SelectCurve(Some("core.size".into()))],
    );
    assert_eq!(s.working.name, "thruster_flame");
    let count = |s: &EditorState| match &s.working.emitters[0].size {
        Prop::Curve2 { curves, .. } => curves.curves().iter().map(|c| c.0).collect::<Vec<_>>(),
        p => panic!("{p:?}"),
    };
    assert_eq!(count(&s), [0.0, 1.0]);
    run(&mut s, [A::AddInnerCurve { at: 0.5 }]);
    assert_eq!(count(&s), [0.0, 0.5, 1.0]);
    assert_eq!(s.curve.inner, 1);
    run(&mut s, [A::MoveInnerCurve { at: 2.0 }]);
    assert_eq!(count(&s), [0.0, 1.0, 2.0]);
    assert_eq!(s.curve.inner, 2);
    run(&mut s, [A::RemoveInnerCurve, A::RemoveInnerCurve]);
    assert_eq!(count(&s), [0.0]);
    run(&mut s, [A::RemoveInnerCurve]);
    assert_eq!(count(&s), [0.0]);
    // On a plain curve there are no inner curves.
    run(
        &mut s,
        [
            A::SelectCurve(Some("core.rate".into())),
            A::RemoveInnerCurve,
        ],
    );
    assert!(s.message.contains("not a curve of curves"));
}

// spec: SFX-029
#[test]
fn undo_and_redo_walk_the_edits_and_a_drag_is_one_step() {
    let mut s = state();
    let original = s.working.clone();
    run(&mut s, [A::SelectCurve(Some("s.rate".into()))]);
    for t in [0.2, 0.3, 0.4] {
        run(
            &mut s,
            [A::MoveKey {
                key: 1,
                t: 1.0,
                value: vec![t * 100.0],
            }],
        );
    }
    let dragged = s.working.clone();
    run(
        &mut s,
        [A::SetParam {
            path: "s.capacity".into(),
            value: 32.0,
        }],
    );
    let edited = s.working.clone();
    let fx = run(&mut s, [A::Undo]);
    assert_eq!(s.working, dragged);
    assert_eq!(fx, vec![Effect::Register(dragged.clone())]);
    run(&mut s, [A::Undo]);
    assert_eq!(s.working, original, "the drag was one step");
    assert!(!s.can_undo());
    assert!(run(&mut s, [A::Undo]).is_empty());
    run(&mut s, [A::Redo, A::Redo]);
    assert_eq!(s.working, edited);
    assert!(!s.can_redo());
    // A new edit drops the redo steps.
    run(
        &mut s,
        [
            A::Undo,
            A::SetParam {
                path: "s.speed".into(),
                value: 3.0,
            },
        ],
    );
    assert!(!s.can_redo());
    // Revert: back to the registered definition, itself undoable.
    run(&mut s, [A::Revert]);
    assert_eq!(s.working, original);
    run(&mut s, [A::Undo]);
    assert_ne!(s.working, original);
}

// spec: SFX-029
#[test]
fn an_edit_after_an_undo_drops_the_redo_steps_even_with_the_same_tag() {
    let mut s = state();
    run(&mut s, [set("s.speed", 3.0)]);
    let first = s.working.clone();
    run(&mut s, [set("s.capacity", 32.0), A::Undo]);
    assert_eq!(s.working, first);
    // The same parameter as the step now on top of the undo stack: a new step, not a merge.
    run(&mut s, [set("s.speed", 5.0)]);
    let last = s.working.clone();
    assert!(!s.can_redo(), "the undone capacity edit must not come back");
    assert!(run(&mut s, [A::Redo]).is_empty());
    assert_eq!(s.working, last);
    run(&mut s, [A::Undo]);
    assert_eq!(
        s.working, first,
        "undo returns to the state before the new edit"
    );
}

// spec: SFX-196
#[test]
fn the_scene_toggle_cycles_wire_pbr_point() {
    let mut s = state();
    let mut seen = Vec::new();
    for _ in 0..3 {
        update(&mut s, A::ToggleScene);
        seen.push(s.scene);
    }
    assert_eq!(seen, [SceneView::Pbr, SceneView::Point, SceneView::Wire]);
    assert_eq!(
        update(&mut s, A::SetScene(SceneView::Point)),
        vec![Effect::ApplyScene {
            view: SceneView::Point,
            light: true,
            light_scale: 1.0,
            probe: ProbeConfig::default(),
        }]
    );
}

// spec: SFX-029
#[test]
fn view_render_and_stress_actions_return_their_effects() {
    let mut s = state();
    assert_eq!(
        update(&mut s, A::ToggleScene),
        vec![Effect::ApplyScene {
            view: SceneView::Pbr,
            light: true,
            light_scale: 1.0,
            probe: ProbeConfig::default(),
        }]
    );
    assert_eq!(
        update(&mut s, A::SetLightScale(f32::NAN)),
        vec![Effect::ApplyScene {
            view: SceneView::Pbr,
            light: true,
            light_scale: 1.0,
            probe: ProbeConfig::default(),
        }]
    );
    let fx = update(&mut s, A::ToggleBloom);
    assert!(matches!(&fx[..], [Effect::ApplyRender(r)] if !r.bloom));
    let t = s.render.tonemap;
    update(&mut s, A::NextTonemap);
    assert_eq!(s.render.tonemap, (t + 1) % TONEMAPS.len());
    update(&mut s, A::NextAa);
    assert_eq!(s.render.aa, Aa::Msaa8);
    let mut r = s.render.clone();
    r.exposure = f32::INFINITY;
    r.background = [2.0, -1.0, 0.5];
    r.tonemap = 99;
    update(&mut s, A::SetRender(r));
    assert_eq!(s.render.exposure, 9.7);
    assert_eq!(s.render.background, [1.0, 0.0, 0.5]);
    assert_eq!(s.render.tonemap, (t + 1) % TONEMAPS.len());
    assert_eq!(
        update(&mut s, A::SetCopies(5000)),
        vec![Effect::SetCopies(1024)]
    );
    assert_eq!(update(&mut s, A::SetCopies(0)), vec![Effect::SetCopies(1)]);
    assert_eq!(
        update(&mut s, A::NextSeed),
        vec![Effect::Rebuild {
            name: "spark".into(),
            seed: 1
        }]
    );
    let fx = update(&mut s, A::Refresh);
    assert_eq!(fx.len(), 6);
    assert!(fx.contains(&Effect::ApplyFps(FpsCap::Fps60)));
    // SFX-207: the start lists the textures folder too.
    assert!(fx.contains(&Effect::ScanTextures(PathBuf::from("local/textures"))));
    update(&mut s, A::SetIntensity(3.0));
    assert_eq!(s.intensity, 1.0);
    update(&mut s, A::Step);
    assert!(s.paused && s.step == 2);
}

// spec: SFX-035
#[test]
fn the_fps_cap_is_an_action_with_an_effect() {
    let mut s = state();
    assert_eq!(s.fps, FpsCap::Fps60);
    assert_eq!(
        update(&mut s, A::SetFps(FpsCap::Fps30)),
        vec![Effect::ApplyFps(FpsCap::Fps30)]
    );
    assert_eq!(s.fps, FpsCap::Fps30);
    // Every cap's target and period.
    for (cap, n) in [
        (FpsCap::Fps30, 30),
        (FpsCap::Fps60, 60),
        (FpsCap::Fps120, 120),
    ] {
        assert_eq!(cap.target(), Some(n));
        assert_eq!(
            cap.period(),
            Some(Duration::from_secs_f64(1.0 / f64::from(n)))
        );
        assert_eq!(FpsCap::parse(&n.to_string()), Some(cap));
    }
    assert_eq!(FpsCap::Uncapped.target(), None);
    assert_eq!(FpsCap::Uncapped.period(), None);
    assert_eq!(FpsCap::parse("uncapped"), Some(FpsCap::Uncapped));
    assert_eq!(FpsCap::parse("75"), None);
}

// spec: SFX-036
#[test]
fn probe_settings_are_sanitised_and_applied_with_the_scene() {
    let mut s = state();
    let fx = update(
        &mut s,
        A::SetProbe(ProbeConfig {
            on: true,
            resolution: 100,
            every_n_frames: 0,
            refresh_on_burst: false,
            near: f32::NAN,
            far: 0.0,
            extent: -3.0,
            follow: true,
            along: f32::INFINITY,
        }),
    );
    let d = ProbeConfig::default();
    assert_eq!(s.probe.resolution, 128, "a power of two");
    assert_eq!(s.probe.every_n_frames, 1);
    assert_eq!(
        s.probe.near, d.near,
        "a non-finite number keeps the old one"
    );
    assert!(s.probe.far > s.probe.near);
    assert_eq!(s.probe.extent, 0.1);
    assert_eq!(s.probe.along, d.along);
    assert!(matches!(&fx[..], [Effect::ApplyScene { probe, .. }] if *probe == s.probe));
    assert!(!s.probe.refresh_on_burst, "kept as set");
    update(&mut s, A::ToggleProbe);
    assert!(!s.probe.on);
}

/// The editor's probe defaults to the library's: the whole cube in 3 frames, refreshed on a
/// burst; the toggle flips the refresh and applies it with the scene (SFX-101).
// spec: SFX-101
#[test]
fn the_probe_defaults_to_turns_over_three_frames_with_the_burst_refresh() {
    let d = ProbeConfig::default();
    assert_eq!(d.every_n_frames, 3);
    assert!(d.refresh_on_burst);
    let lib = bevy_simple_effects::EffectReflectionProbe::default();
    assert_eq!(
        (d.every_n_frames, d.refresh_on_burst),
        (lib.every_n_frames, lib.refresh_on_burst)
    );
    let mut s = state();
    assert_eq!(s.probe, d);
    let fx = update(&mut s, A::ToggleProbeRefreshOnBurst);
    assert!(!s.probe.refresh_on_burst);
    assert!(matches!(&fx[..], [Effect::ApplyScene { probe, .. }] if !probe.refresh_on_burst));
    update(&mut s, A::ToggleProbeRefreshOnBurst);
    assert!(s.probe.refresh_on_burst);
    // An older form without the field reads with the refresh on.
    let old: ProbeConfig = serde_json::from_str(
        r#"{"on":true,"resolution":128,"every_n_frames":1,"near":0.05,"far":100.0,"extent":3.0,"follow":false,"along":1.5}"#,
    )
    .unwrap();
    assert!(old.refresh_on_burst);
}

// spec: SFX-032
#[test]
fn the_descriptions_toggle() {
    let mut s = state();
    assert!(!s.show_docs);
    assert!(update(&mut s, A::ToggleDocs).is_empty());
    assert!(s.show_docs);
    update(&mut s, A::SetShowDocs(false));
    assert!(!s.show_docs);
    let s = EditorState::new(
        &EditorConfig {
            docs: true,
            ..EditorConfig::default()
        },
        state().library,
    );
    assert!(s.show_docs);
}

// spec: SFX-030
#[test]
fn an_emitter_is_selected_by_name_in_the_shown_effect() {
    let mut s = state();
    update(&mut s, A::SelectEffect(1));
    update(&mut s, A::SelectEmitterNamed("glow".into()));
    assert_eq!(s.emitter, Some(1));
    assert!(s.refused.is_none());
    update(&mut s, A::SelectEmitterNamed("nope".into()));
    assert_eq!(s.emitter, Some(1), "unchanged");
    assert!(s.refused.as_deref().unwrap().contains("no emitter `nope`"));
    // A start with non-finite inputs: the defaults.
    let s = EditorState::new(
        &EditorConfig {
            intensity: f32::NAN,
            lod: f32::INFINITY,
            ..EditorConfig::default()
        },
        state().library,
    );
    assert_eq!((s.intensity, s.lod), (1.0, 1.0));
}

// spec: SFX-030
#[test]
fn a_step_of_n_frames_counts_n_plus_one() {
    let mut s = state();
    update(&mut s, A::StepFrames(5));
    assert!(s.paused);
    assert_eq!(s.step, 6);
    update(&mut s, A::SetPaused(false));
    assert!(!s.paused && s.step == 0);
}

// spec: SFX-028, SFX-029
#[test]
fn an_export_written_and_loaded_back_is_the_same_definition() {
    let mut s = state();
    s.export_dir = PathBuf::from("exports");
    run(
        &mut s,
        [
            A::SelectEffect(1),
            A::SetParam {
                path: "core.rate.keys[1].value".into(),
                value: 1234.5,
            },
        ],
    );
    let tuned = s.working.clone();
    let fx = update(&mut s, A::Export);
    let [Effect::WriteFiles(files)] = &fx[..] else {
        panic!("{fx:?}")
    };
    assert_eq!(files[0].0, PathBuf::from("exports/thruster_flame.ron"));
    assert_eq!(files[1].0, PathBuf::from("exports/thruster_flame.rs"));
    assert!(
        files[1]
            .1
            .contains("Key::with(1.0, 1234.5, Interp::Linear),")
    );
    // The shell reports the write.
    update(
        &mut s,
        A::Wrote(Ok(files.iter().map(|f| f.0.clone()).collect())),
    );
    assert!(!s.dirty);
    // The path as the platform writes it.
    assert!(s.message.contains(&files[0].0.display().to_string()));
    // Another session loads the file.
    let mut t = state();
    let fx = update(&mut t, A::Load(Some(vec![files[0].0.clone()])));
    assert_eq!(fx, vec![Effect::ReadFiles(vec![files[0].0.clone()])]);
    let fx = update(
        &mut t,
        A::Loaded(vec![(files[0].0.clone(), Ok(files[0].1.clone()))]),
    );
    assert!(fx.contains(&Effect::Register(tuned.clone())));
    assert_eq!(t.working, tuned, "the loaded effect is selected");
    assert_eq!(t.library["thruster_flame"], tuned);
    // A bad file: a message, nothing registered.
    let fx = update(
        &mut t,
        A::Loaded(vec![(PathBuf::from("bad.ron"), Ok("EffectDef(".into()))]),
    );
    assert!(fx.iter().all(|e| matches!(e, Effect::Print(_))));
    assert!(t.message.starts_with("bad.ron"));
    let fx = update(
        &mut t,
        A::Loaded(vec![(PathBuf::from("gone.ron"), Err("not found".into()))]),
    );
    assert!(fx.iter().all(|e| matches!(e, Effect::Print(_))));
    // No file to load.
    let mut u = state();
    assert!(update(&mut u, A::Load(None)).is_empty());
}

// spec: SFX-024, SFX-028
#[test]
fn export_rendering_and_parsing_are_pure_inverses() {
    for def in [spark(), thruster_flame::def()] {
        let (ron, rust) = render_export(&def).unwrap();
        assert_eq!(parse_def(&ron).unwrap(), def);
        assert!(rust.contains("pub fn def() -> EffectDef {"));
    }
    assert!(parse_def("EffectDef(name: \"x\", emitters: [EmitterDef(name: \"\")])").is_err());
    assert_eq!(file_stem("my fx/1"), "my_fx_1");
    assert_eq!(file_stem(""), "effect");
}

/// A random user operation on the spark's curves.
fn action() -> impl Strategy<Value = A> {
    prop_oneof![
        (-1.0f32..2.0).prop_map(|t| A::AddKey { t }),
        (0usize..6, -1.0f32..2.0, -50.0f32..200.0).prop_map(|(key, t, v)| A::MoveKey {
            key,
            t,
            value: vec![v, v, v, v]
        }),
        (0usize..6).prop_map(|key| A::DeleteKey { key }),
        (0usize..6, 0usize..5).prop_map(|(key, i)| A::SetInterp {
            key,
            interp: [
                Interp::Step,
                Interp::Linear,
                Interp::EaseIn,
                Interp::EaseOut,
                Interp::Smooth
            ][i]
        }),
        (0usize..6, 0.0f32..1.0, 0.0f32..8.0).prop_map(|(key, c, hdr)| A::PickColor {
            key,
            rgb: [c, 1.0 - c, 0.5],
            hdr,
            alpha: c
        }),
        prop_oneof![Just("s.rate"), Just("s.color")]
            .prop_map(|p| A::SelectCurve(Some(p.to_string()))),
        (0usize..4).prop_map(|k| A::SelectKey(Some(k))),
        Just(A::Undo),
        Just(A::Redo),
        Just(A::Revert),
    ]
}

proptest! {
    // spec: SFX-025, SFX-029
    #[test]
    fn any_action_sequence_keeps_the_curves_valid(
        actions in proptest::collection::vec(action(), 1..60)
    ) {
        let mut s = state();
        for a in actions {
            let fx = update(&mut s, a);
            // Every edit registers what the state holds.
            for e in &fx {
                if let Effect::Register(def) = e {
                    prop_assert_eq!(def, &s.working);
                }
            }
            let e = &s.working.emitters[0];
            for keys in [
                match &e.rate { Prop::Curve { curve, .. } => curve.keys().iter().map(|k| (k.t, k.interp)).collect::<Vec<_>>(), _ => unreachable!() },
                match &e.color { Prop::Curve { curve, .. } => curve.keys().iter().map(|k| (k.t, k.interp)).collect::<Vec<_>>(), _ => unreachable!() },
            ] {
                prop_assert!(!keys.is_empty());
                prop_assert!(keys.windows(2).all(|w| w[0].0 <= w[1].0));
                prop_assert!(keys.iter().all(|k| k.0.is_finite()));
            }
            // The working definition always validates and survives a file.
            prop_assert!(param::validate(&s.working).is_ok());
            let (ron, _) = render_export(&s.working).unwrap();
            prop_assert_eq!(parse_def(&ron).unwrap(), s.working.clone());
        }
    }

    // spec: SFX-029
    #[test]
    fn undo_after_any_edits_returns_to_the_start(
        edits in proptest::collection::vec((0usize..400, -100.0f32..100.0), 1..20)
    ) {
        let mut s = state();
        let start = s.working.clone();
        let mut steps = 0;
        for (i, v) in edits {
            let list = param::params(&s.working);
            let path = list[i % list.len()].path.clone();
            let before = s.can_undo();
            let fx = update(&mut s, A::SetParam { path, value: v });
            if !fx.is_empty() || (s.can_undo() && !before) {
                steps += 1;
            }
        }
        for _ in 0..steps + 1 {
            update(&mut s, A::Undo);
        }
        prop_assert_eq!(s.working, start);
    }
}

// spec: SFX-029
#[test]
fn an_empty_undo_or_redo_is_refused_and_changes_nothing() {
    use simple_effects_editor::model::try_update;
    let mut s = state();
    let before = s.clone();
    assert_eq!(try_update(&mut s, A::Undo), Err("nothing to undo".into()));
    assert_eq!(try_update(&mut s, A::Redo), Err("nothing to redo".into()));
    assert_eq!(s.working, before.working);
    assert_eq!((s.undo_depth(), s.redo_depth()), (0, 0));
    // With a step: undo works, then redo, then nothing more to redo.
    run(&mut s, [set("s.capacity", 32.0)]);
    assert!(try_update(&mut s, A::Undo).is_ok());
    assert!(try_update(&mut s, A::Redo).is_ok());
    assert!(try_update(&mut s, A::Redo).is_err());
}

// spec: SFX-029
#[test]
fn a_refused_parameter_edit_keeps_the_selected_parameter() {
    let mut s = state();
    run(&mut s, [set("s.capacity", 32.0)]);
    assert_eq!(s.param.as_deref(), Some("s.capacity"));
    run(&mut s, [set("s.nope", 1.0)]);
    assert!(s.message.contains("s.nope"));
    assert_eq!(s.param.as_deref(), Some("s.capacity"));
    run(&mut s, [set("s.speed_jitter", f32::NAN)]);
    assert_eq!(s.param.as_deref(), Some("s.capacity"));
}

// spec: SFX-044, SFX-048
#[test]
fn light_layers_are_edited_as_parameters_within_the_budget() {
    let mut s = state();
    run(&mut s, [A::SelectEffect(1)]);
    assert_eq!(s.working.name, thruster_flame::NAME);
    assert_eq!(s.working.light_count(), 5);
    let fx = run(&mut s, [set("lights[1].count", 6.0)]);
    assert!(matches!(fx.as_slice(), [Effect::Register(d)] if d.light_count() == 7));
    assert_eq!(s.param.as_deref(), Some("lights[1].count"));
    // Past the budget: refused, nothing changed, the message says why.
    let before = s.working.clone();
    run(&mut s, [set("effect.light_budget", 4.0)]);
    assert!(s.message.contains("budget"), "{}", s.message);
    assert_eq!(s.working, before);
    // The overlay is the editor's, not the effect's.
    assert!(!s.light_debug);
    let fx = run(&mut s, [A::ToggleLightDebug]);
    assert!(fx.is_empty() && s.light_debug);
    run(&mut s, [A::SetLightDebug(false)]);
    assert!(!s.light_debug);
    let c = EditorConfig {
        light_debug: true,
        ..EditorConfig::default()
    };
    assert!(EditorState::new(&c, BTreeMap::new()).light_debug);
}

fn set(path: &str, value: f32) -> A {
    A::SetParam {
        path: path.into(),
        value,
    }
}

// spec: SFX-161, SFX-162
#[test]
fn hovering_and_switching_the_docks_tab_are_view_state_not_edits() {
    let mut lib = BTreeMap::new();
    lib.insert(thruster_flame::NAME.to_string(), thruster_flame::def());
    let mut s = EditorState::new(&EditorConfig::default(), lib);
    let depth = s.undo_depth();
    assert_eq!(s.dock_tab, DockTab::Emitters);
    assert_eq!(hovered_emitter(&s), None);
    for a in [A::HoverEmitter(Some(1)), A::SetDockTab(DockTab::View)] {
        let fx = update(&mut s, a);
        assert!(fx.is_empty() && s.refused.is_none());
    }
    assert_eq!(s.undo_depth(), depth);
    assert!(!s.dirty);
    assert_eq!((hovered_emitter(&s), s.dock_tab), (Some(1), DockTab::View));
    // An index the shown effect does not have reads as none.
    update(&mut s, A::HoverEmitter(Some(9)));
    assert_eq!(hovered_emitter(&s), None);
    update(&mut s, A::HoverEmitter(Some(1)));
    update(&mut s, A::RemoveEmitter("glow".into()));
    assert_eq!(hovered_emitter(&s), None, "the hovered emitter was removed");
    // Removing or moving another emitter drops it too (its index would name another one);
    // an edit that keeps the emitters keeps it.
    update(&mut s, A::Undo);
    update(&mut s, A::HoverEmitter(Some(1)));
    update(
        &mut s,
        A::SetParam {
            path: "glow.rate".into(),
            value: 7.0,
        },
    );
    assert_eq!(hovered_emitter(&s), Some(1));
    update(
        &mut s,
        A::MoveEmitter {
            name: "glow".into(),
            to: 0,
        },
    );
    assert_eq!(hovered_emitter(&s), None, "moved");
    update(&mut s, A::HoverEmitter(Some(1)));
    update(&mut s, A::RemoveEmitter("glow".into()));
    assert_eq!(hovered_emitter(&s), None, "an earlier one removed");
    // Shown only while its rows are: the windows on, the dock on its Emitters tab.
    update(&mut s, A::Undo);
    update(&mut s, A::HoverEmitter(Some(1)));
    update(&mut s, A::SetDockTab(DockTab::Emitters));
    s.ui = true;
    assert_eq!(shown_hover(&s), Some(1));
    update(&mut s, A::SetDockTab(DockTab::Effect));
    assert_eq!(shown_hover(&s), None);
    update(&mut s, A::SetDockTab(DockTab::Emitters));
    s.ui = false;
    assert_eq!(shown_hover(&s), None);
}

// spec: SFX-208
#[test]
fn ambient_and_lamp_are_view_settings_and_refuse_bad_values() {
    let mut s = state();
    assert_eq!((s.ambient, s.lamp), (1.0, 1.0));
    let fx = update(&mut s, A::SetAmbient(0.0));
    assert!(matches!(&fx[..], [Effect::ApplyScene { .. }]), "{fx:?}");
    let fx = update(&mut s, A::SetLamp(0.0));
    assert!(matches!(&fx[..], [Effect::ApplyScene { .. }]), "{fx:?}");
    assert_eq!((s.ambient, s.lamp), (0.0, 0.0));
    for bad in [
        A::SetAmbient(-0.1),
        A::SetAmbient(f32::NAN),
        A::SetAmbient(101.0),
        A::SetLamp(-1.0),
        A::SetLamp(f32::INFINITY),
        A::SetLamp(10.5),
    ] {
        assert!(update(&mut s, bad.clone()).is_empty(), "{bad:?}");
        assert!(s.refused.is_some(), "{bad:?}");
        assert_eq!((s.ambient, s.lamp), (0.0, 0.0), "{bad:?}");
    }
    assert!(!s.can_undo(), "view settings are no undo steps");
}

// spec: SFX-217
#[test]
fn the_test_body_is_a_view_setting_and_refuses_bad_values() {
    use simple_effects_editor::config::{BodyConfig, BodyMode, PHYSICS};
    let mut s = state();
    assert_eq!(s.body, BodyConfig::default());
    let sweep = BodyConfig {
        mode: BodyMode::Sweep,
        speed: 2.0,
        size: 0.5,
    };
    assert!(update(&mut s, A::SetBody(sweep)).is_empty());
    assert_eq!(s.body, sweep);
    for bad in [
        BodyConfig { size: 0.0, ..sweep },
        BodyConfig {
            size: f32::NAN,
            ..sweep
        },
        BodyConfig {
            speed: 21.0,
            ..sweep
        },
        BodyConfig {
            speed: -0.5,
            ..sweep
        },
    ] {
        update(&mut s, A::SetBody(bad));
        assert!(s.refused.is_some(), "{bad:?}");
        assert_eq!(s.body, sweep, "{bad:?}");
    }
    let drop = BodyConfig {
        mode: BodyMode::Drop,
        ..sweep
    };
    update(&mut s, A::SetBody(drop));
    assert_eq!(s.body == drop, PHYSICS);
    assert!(!s.can_undo(), "view settings are no undo steps");
}

// spec: SFX-217
#[test]
fn the_sweep_and_the_orbit_paths() {
    use bevy::math::Vec3;
    use simple_effects_editor::config::BodyMode;
    use simple_effects_editor::model::body::{HEIGHT, ORBIT_RADIUS, SWEEP_HALF, place};
    let near = |a: Vec3, b: Vec3| (a - b).length() < 1e-4;
    // The sweep: from −2.5 to +2.5 and back at the speed, constant.
    assert!(near(
        place(BodyMode::Sweep, 1.0, 0.0).unwrap(),
        Vec3::new(-SWEEP_HALF, HEIGHT, 0.0)
    ));
    assert!(near(
        place(BodyMode::Sweep, 1.0, 2.5).unwrap(),
        Vec3::new(0.0, HEIGHT, 0.0)
    ));
    assert!(near(
        place(BodyMode::Sweep, 2.0, 2.5).unwrap(),
        Vec3::new(SWEEP_HALF, HEIGHT, 0.0)
    ));
    assert!(near(
        place(BodyMode::Sweep, 1.0, 6.0).unwrap(),
        Vec3::new(1.5, HEIGHT, 0.0)
    ));
    assert!(near(
        place(BodyMode::Sweep, 1.0, 10.0).unwrap(),
        Vec3::new(-SWEEP_HALF, HEIGHT, 0.0)
    ));
    // The orbit: on +X at the start, a quarter turn later on −Z (counter-clockwise from above).
    assert!(near(
        place(BodyMode::Orbit, 1.0, 0.0).unwrap(),
        Vec3::new(ORBIT_RADIUS, HEIGHT, 0.0)
    ));
    let quarter = std::f32::consts::FRAC_PI_2 * ORBIT_RADIUS;
    assert!(near(
        place(BodyMode::Orbit, 1.0, quarter).unwrap(),
        Vec3::new(0.0, HEIGHT, -ORBIT_RADIUS)
    ));
    // Still at speed 0; no path for off and drop.
    assert!(near(
        place(BodyMode::Sweep, 0.0, 5.0).unwrap(),
        Vec3::new(-SWEEP_HALF, HEIGHT, 0.0)
    ));
    assert_eq!(place(BodyMode::Off, 1.0, 1.0), None);
    assert_eq!(place(BodyMode::Drop, 1.0, 1.0), None);
}

// spec: SFX-221
#[test]
fn the_paths_velocity_is_the_change_of_its_place() {
    use simple_effects_editor::config::BodyMode;
    use simple_effects_editor::model::body::{place, velocity};
    let h = 1e-3;
    for mode in [BodyMode::Sweep, BodyMode::Orbit] {
        for speed in [0.5, 1.5, 4.0] {
            // Away from the sweep's turns (every 5 units of path).
            for t in [0.3, 1.1, 2.0, 2.9, 4.4] {
                if mode == BodyMode::Sweep && ((speed * t) % 5.0 < 0.05 || (speed * t) % 5.0 > 4.95)
                {
                    continue;
                }
                let d = (place(mode, speed, t + h).unwrap() - place(mode, speed, t - h).unwrap())
                    / (2.0 * h);
                let v = velocity(mode, speed, t).unwrap();
                assert!((d - v).length() < 2e-2, "{mode:?} {speed} {t}: {d} vs {v}");
                assert!((v.length() - speed).abs() < 1e-4);
            }
        }
    }
    assert_eq!(velocity(BodyMode::Off, 1.0, 1.0), None);
    assert_eq!(velocity(BodyMode::Drop, 1.0, 1.0), None);
}

// spec: SFX-280
#[test]
fn the_node_stands_at_the_preview_height_above_the_scenes_floor() {
    use simple_effects_editor::model::{
        PBR_FLOOR, floor_height, lift, node_height, preview_targets,
    };
    assert_eq!(floor_height(SceneView::Wire), 0.0);
    assert_eq!(floor_height(SceneView::Point), 0.0);
    assert_eq!(floor_height(SceneView::Pbr), PBR_FLOOR);
    assert_eq!(PBR_FLOOR, -1.2);
    let mut s = state();
    assert_eq!(
        (s.scene, s.lift, s.working.preview_height),
        (SceneView::Wire, None, 0.0)
    );
    assert_eq!(node_height(&s), 0.0, "a ground effect on the floor");
    // The effect's own height is a parameter: an edit of the definition, one undo step.
    update(
        &mut s,
        A::SetParam {
            path: "effect.preview_height".into(),
            value: 1.5,
        },
    );
    assert!(s.refused.is_none());
    assert_eq!((s.working.preview_height, lift(&s)), (1.5, 1.5));
    assert!(s.dirty && s.can_undo());
    for (scene, at) in [
        (SceneView::Wire, 1.5),
        (SceneView::Point, 1.5),
        (SceneView::Pbr, 1.5 + PBR_FLOOR),
    ] {
        update(&mut s, A::SetScene(scene));
        assert_eq!(node_height(&s), at, "{scene:?}");
    }
    // The preview points are given relative to the lifted origin's height.
    update(
        &mut s,
        A::SetTarget {
            k: 2,
            point: Some([1.0, 0.5, -3.0]),
        },
    );
    assert_eq!(s.targets[2], Some([1.0, 0.5, -3.0]), "kept as given");
    assert_eq!(
        preview_targets(&s),
        [None, None, Some([1.0, 0.5 + 1.5 + PBR_FLOOR, -3.0]), None]
    );
    update(&mut s, A::SetScene(SceneView::Point));
    // The view setting: a height for the session, not in the definition, no undo step.
    let (working, undo, dirty) = (s.working.clone(), s.undo_depth(), s.dirty);
    let fx = update(&mut s, A::SetLift(Some(0.25)));
    assert!(fx.is_empty() && s.refused.is_none());
    assert_eq!(
        (s.lift, lift(&s), node_height(&s)),
        (Some(0.25), 0.25, 0.25)
    );
    assert_eq!(s.working, working);
    assert_eq!((s.undo_depth(), s.dirty), (undo, dirty));
    // Refused with nothing changed: below the floor, not finite.
    for bad in [-0.5, 1000.5, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let before = s.clone();
        update(&mut s, A::SetLift(Some(bad)));
        assert!(s.refused.is_some(), "{bad}");
        // Only the refusal's message is new.
        s.refused = None;
        s.message = before.message.clone();
        assert_eq!(s, before, "{bad}");
    }
    // It stays while another effect is shown, over that effect's own height.
    update(&mut s, A::SelectEffect(1));
    assert_eq!(s.working.name, thruster_flame::NAME);
    assert_eq!(s.working.preview_height, 1.2, "the flame's nozzle");
    assert_eq!(lift(&s), 0.25);
    // `auto`: the effect's own again.
    update(&mut s, A::SetLift(None));
    assert_eq!((s.lift, lift(&s)), (None, 1.2));
    // Undo and redo move the effect's own height, never the view setting.
    update(&mut s, A::SelectEffect(0));
    assert_eq!(lift(&s), 1.5, "the edit kept with the effect");
    update(
        &mut s,
        A::SetParam {
            path: "effect.preview_height".into(),
            value: 2.0,
        },
    );
    update(&mut s, A::SetLift(Some(4.0)));
    update(&mut s, A::Undo);
    assert_eq!((s.working.preview_height, s.lift), (1.5, Some(4.0)));
    update(&mut s, A::Redo);
    assert_eq!((s.working.preview_height, s.lift), (2.0, Some(4.0)));
    update(&mut s, A::SetLift(None));
    assert_eq!(node_height(&s), 2.0);
}

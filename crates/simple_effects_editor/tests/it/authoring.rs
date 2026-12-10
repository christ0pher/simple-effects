//! The core's authoring actions without an app (spec simple_effects.md SFX-102..SFX-108): each
//! action, its undo and redo, its refusals changing nothing, and the references (control
//! targets, light layers, the selection, the curve editor, the shell's emitter meshes) kept
//! right after a rename, a removal or a move.

use bevy_simple_effects::effects::thruster_flame;
use bevy_simple_effects::simple_effects::animate;
use bevy_simple_effects::simple_effects::io::{emitter_to_ron, to_ron};
use bevy_simple_effects::simple_effects::{
    Control, ControlKind, ControlTarget, EffectDef, Interp, MapMode, Prop, param,
};
use simple_effects_editor::config::EditorConfig;
use simple_effects_editor::model::{
    CameraPlace, CurveEdit, EditorAction as A, EditorState, Effect, KeySpec, MeshKey, try_update,
    update,
};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// `thruster_flame` as these tests were written for it: its two flame emitters, `core` and
/// `glow`, and their two controls. Its heat haze (SFX-245: a third emitter with a control of
/// its own) is taken out, so the lists these tests pin stay two long.
fn flame() -> EffectDef {
    let mut def = thruster_flame::def();
    def.emitters.retain(|e| e.name != "haze");
    def.controls.retain(|c| c.name != "haze");
    for c in &mut def.controls {
        c.targets.retain(|t| !t.path.starts_with("haze."));
    }
    param::validate(&def).unwrap();
    def
}

fn state() -> EditorState {
    let mut lib = BTreeMap::new();
    lib.insert(thruster_flame::NAME.to_string(), flame());
    lib.insert(
        "spark".to_string(),
        EffectDef::new("spark").emitter(bevy_simple_effects::simple_effects::EmitterDef::new("s")),
    );
    EditorState::new(
        &EditorConfig {
            effect: Some(thruster_flame::NAME.into()),
            ..EditorConfig::default()
        },
        lib,
    )
}

fn names(s: &EditorState) -> Vec<&str> {
    s.working.emitters.iter().map(|e| e.name.as_str()).collect()
}

/// Each light layer's emitter by name.
fn followed(def: &EffectDef) -> Vec<Option<String>> {
    def.lights
        .iter()
        .map(|l| l.spread.emitter().map(|e| def.emitters[e].name.clone()))
        .collect()
}

fn targets(def: &EffectDef) -> Vec<String> {
    def.controls
        .iter()
        .flat_map(|c| c.targets.iter().map(|t| t.path.clone()))
        .collect()
}

/// `action` refused: an error, nothing changed (the message aside).
fn refused(s: &mut EditorState, action: A) {
    let before = s.clone();
    let r = try_update(s, action.clone());
    assert!(r.is_err(), "{action:?} applied");
    let mut after = s.clone();
    after.message = before.message.clone();
    assert_eq!(after, before, "{action:?} changed something");
}

/// `action` applies as one undo step (`s` as it left it); on a copy, undo restores the
/// definition and redo the edit.
fn one_step(s: &mut EditorState, action: A) -> Vec<Effect> {
    // Each request or click is its own step: the shell commits after each.
    update(s, A::Commit);
    let def = s.working.clone();
    let depth = s.undo_depth();
    let out = try_update(s, action.clone()).unwrap_or_else(|e| panic!("{action:?}: {e}"));
    assert_ne!(s.working, def, "{action:?} changed nothing");
    assert_eq!(s.undo_depth(), depth + 1, "{action:?}: one undo step");
    let mut probe = s.clone();
    update(&mut probe, A::Undo);
    assert_eq!(probe.working, def, "{action:?}: undo");
    update(&mut probe, A::Redo);
    assert_eq!(probe.working, s.working, "{action:?}: redo");
    out
}

// spec: SFX-102
#[test]
fn switching_and_solo_are_one_undo_step_each() {
    let mut s = state();
    one_step(
        &mut s,
        A::SetParam {
            path: "glow.enabled".into(),
            value: 0.0,
        },
    );
    assert!(!s.working.emitters[1].enabled);
    // Solo: only `core` on; again: every emitter on.
    one_step(&mut s, A::SoloEmitter("glow".into()));
    assert_eq!(
        s.working
            .emitters
            .iter()
            .map(|e| e.enabled)
            .collect::<Vec<_>>(),
        [false, true]
    );
    one_step(&mut s, A::SoloEmitter("glow".into()));
    assert!(s.working.emitters.iter().all(|e| e.enabled));
    assert!(s.message.contains("every emitter on"), "{}", s.message);
    refused(&mut s, A::SoloEmitter("nope".into()));
}

// spec: SFX-103
#[test]
fn an_emitter_added_from_defaults_or_a_template_is_selected() {
    let mut s = state();
    one_step(
        &mut s,
        A::AddEmitter {
            name: "sparks".into(),
            template: None,
            at: None,
        },
    );
    assert_eq!(names(&s), ["core", "glow", "sparks"]);
    assert_eq!(s.emitter, Some(2));
    // A copy of one of its own emitters, placed after it: its mesh is copied too.
    let out = one_step(
        &mut s,
        A::AddEmitter {
            name: "core_2".into(),
            template: Some("core".into()),
            at: Some(1),
        },
    );
    assert!(out.contains(&Effect::MeshKey(MeshKey::Copy {
        from: "core".into(),
        to: "core_2".into()
    })));
    assert_eq!(names(&s), ["core", "core_2", "glow", "sparks"]);
    let mut copy = s.working.emitters[0].clone();
    copy.name = "core_2".into();
    assert_eq!(s.working.emitters[1], copy);
    // The light layers still follow their emitters.
    assert_eq!(
        followed(&s.working),
        followed(&flame()),
        "lights follow by name"
    );
    // From another effect.
    one_step(
        &mut s,
        A::AddEmitter {
            name: "s2".into(),
            template: Some("spark/s".into()),
            at: None,
        },
    );
    assert_eq!(s.working.emitters.last().unwrap().name, "s2");
    // Refused: a taken, reserved or unreachable name, an unknown template.
    for (name, template) in [
        ("glow", None),
        ("quick", None),
        ("a b", None),
        ("", None),
        ("x", Some("nope")),
        ("x", Some("nope/core")),
    ] {
        refused(
            &mut s,
            A::AddEmitter {
                name: name.into(),
                template: template.map(String::from),
                at: None,
            },
        );
    }
}

// spec: SFX-103
#[test]
fn a_rename_moves_targets_selection_curve_and_mesh() {
    let mut s = state();
    update(&mut s, A::SelectEmitter(Some(1)));
    update(&mut s, A::SelectCurve(Some("glow.color".into())));
    update(
        &mut s,
        A::SetParam {
            path: "glow.speed_jitter".into(),
            value: 0.2,
        },
    );
    let out = one_step(
        &mut s,
        A::RenameEmitter {
            from: "glow".into(),
            to: "halo".into(),
        },
    );
    assert!(out.contains(&Effect::MeshKey(MeshKey::Rename {
        from: "glow".into(),
        to: "halo".into()
    })));
    assert_eq!(names(&s), ["core", "halo"]);
    assert!(targets(&s.working).contains(&"halo.quick.color".to_string()));
    assert!(!targets(&s.working).iter().any(|t| t.starts_with("glow.")));
    assert_eq!(s.emitter, Some(1));
    assert_eq!(s.curve.path.as_deref(), Some("halo.color"));
    assert_eq!(s.param.as_deref(), Some("halo.speed_jitter"));
    param::validate(&s.working).unwrap();
    // Refused.
    for to in ["core", "", "x.y", "control"] {
        refused(
            &mut s,
            A::RenameEmitter {
                from: "halo".into(),
                to: to.into(),
            },
        );
    }
    refused(
        &mut s,
        A::RenameEmitter {
            from: "nope".into(),
            to: "z".into(),
        },
    );
    // An undo leaves no selection on a path that is gone.
    update(&mut s, A::Undo);
    assert_eq!(names(&s), ["core", "glow"]);
    assert_eq!(s.curve.path, None, "halo.color is gone");
}

// spec: SFX-103
#[test]
fn a_removal_takes_its_lights_and_targets_and_fixes_the_selection() {
    let mut s = state();
    update(&mut s, A::SelectEmitter(Some(1)));
    update(&mut s, A::SelectCurve(Some("core.size".into())));
    let before = flame();
    let out = one_step(&mut s, A::RemoveEmitter("core".into()));
    assert!(out.contains(&Effect::MeshKey(MeshKey::Remove("core".into()))));
    assert_eq!(names(&s), ["glow"]);
    // Layer 1 followed `core`: gone; layer 0 follows `glow`, now index 0.
    assert_eq!(s.working.lights.len(), before.lights.len() - 1);
    assert_eq!(followed(&s.working), [Some("glow".to_string())]);
    assert!(!targets(&s.working).iter().any(|t| t.starts_with("core.")));
    assert!(s.message.contains("light layers [1]"), "{}", s.message);
    assert_eq!(s.emitter, Some(0), "glow stays selected");
    assert_eq!(s.curve.path, None, "core.size is gone");
    param::validate(&s.working).unwrap();
    // The last emitter stays; an unknown one is refused.
    refused(&mut s, A::RemoveEmitter("glow".into()));
    refused(&mut s, A::RemoveEmitter("core".into()));
}

// spec: SFX-103
#[test]
fn a_move_keeps_the_lights_on_their_emitters_and_the_selection() {
    let mut s = state();
    update(&mut s, A::SelectEmitter(Some(0)));
    let want = followed(&s.working);
    one_step(
        &mut s,
        A::MoveEmitter {
            name: "core".into(),
            to: 1,
        },
    );
    assert_eq!(names(&s), ["glow", "core"]);
    assert_eq!(followed(&s.working), want);
    assert_eq!(s.emitter, Some(1), "core stays selected");
    assert!(s.message.contains("moved emitter core to 1"));
    refused(
        &mut s,
        A::MoveEmitter {
            name: "nope".into(),
            to: 0,
        },
    );
    // A move to where it is changes nothing and is no step.
    let depth = s.undo_depth();
    update(
        &mut s,
        A::MoveEmitter {
            name: "core".into(),
            to: 1,
        },
    );
    assert_eq!(s.undo_depth(), depth);
}

// spec: SFX-104
#[test]
fn the_texts_are_set_and_a_new_name_moves_the_effect() {
    let mut s = state();
    for (path, text) in [
        ("effect.description", "A new description."),
        ("effect.provenance", "original"),
        ("glow.description", "The glow."),
    ] {
        one_step(
            &mut s,
            A::SetText {
                path: path.into(),
                text: text.into(),
            },
        );
        assert_eq!(
            simple_effects_editor::model::text(&s.working, path).unwrap(),
            text
        );
    }
    s.files.insert(
        thruster_flame::NAME.into(),
        PathBuf::from("/fx/tf.effect.ron"),
    );
    let out = one_step(
        &mut s,
        A::SetText {
            path: "effect.name".into(),
            text: "flame".into(),
        },
    );
    // The redo moved it again: the library, the original, the file, the copies, the registry.
    assert!(out.contains(&Effect::Unregister(thruster_flame::NAME.into())));
    assert!(out.contains(&Effect::Rebuild {
        name: "flame".into(),
        seed: s.seed
    }));
    assert_eq!(s.names, ["flame", "spark"]);
    assert_eq!(s.names[s.effect], "flame");
    assert!(s.originals.contains_key("flame") && !s.library.contains_key(thruster_flame::NAME));
    assert_eq!(s.files["flame"], PathBuf::from("/fx/tf.effect.ron"));
    // Undo moves it back.
    update(&mut s, A::Undo);
    assert_eq!(s.working.name, thruster_flame::NAME);
    assert_eq!(s.names, ["spark", thruster_flame::NAME]);
    assert!(s.files.contains_key(thruster_flame::NAME));
    // Refused: another effect's name, an empty one, spaces around it, an unknown text.
    for (path, text) in [
        ("effect.name", "spark"),
        ("effect.name", ""),
        ("effect.name", " x"),
        ("nope.description", "x"),
        ("effect.colour", "x"),
    ] {
        refused(
            &mut s,
            A::SetText {
                path: path.into(),
                text: text.into(),
            },
        );
    }
}

// spec: SFX-104
#[test]
fn a_new_effect_has_one_emitter_and_a_new_file_with_a_directory() {
    let mut s = state();
    let out = try_update(&mut s, A::NewEffect("puff".into())).unwrap();
    assert_eq!(s.working.name, "puff");
    assert_eq!(names(&s), ["core"]);
    assert!(s.names.contains(&"puff".to_string()));
    assert!(!out.iter().any(|e| matches!(e, Effect::SaveFile { .. })));
    assert!(s.message.contains("no effects directory"));
    // With a directory: its file, created (never overwritten).
    s.effects_dir = Some(PathBuf::from("/fx"));
    let out = try_update(&mut s, A::NewEffect("glint".into())).unwrap();
    let Some(Effect::SaveFile {
        path, create, text, ..
    }) = out.iter().find(|e| matches!(e, Effect::SaveFile { .. }))
    else {
        panic!("{out:?}");
    };
    assert_eq!(path, &PathBuf::from("/fx/glint.effect.ron"));
    assert!(*create);
    assert_eq!(text, &to_ron(&s.working).unwrap());
    refused(&mut s, A::NewEffect("glint".into()));
    refused(&mut s, A::NewEffect("".into()));
    s.dir_files.insert(PathBuf::from("/fx/taken.effect.ron"));
    refused(&mut s, A::NewEffect("taken".into()));
}

fn slider(name: &str, target: &str) -> Control {
    Control::slider(name, name, (0.0, 2.0), 1.0).target(ControlTarget::multiply(target))
}

// spec: SFX-105
#[test]
fn named_controls_are_added_edited_and_removed() {
    let mut s = state();
    let n = s.working.controls.len();
    one_step(
        &mut s,
        A::AddControl(slider("glow_size", "glow.quick.size")),
    );
    assert_eq!(s.working.controls.len(), n + 1);
    // It acts at once: off its default, the definition the instance runs moves its target.
    update(
        &mut s,
        A::SetParam {
            path: "control.glow_size".into(),
            value: 2.0,
        },
    );
    let baked = bevy_simple_effects::simple_effects::quick::bake(&s.working).def;
    assert_ne!(baked.emitters[1].size, s.working.emitters[1].size);
    // Edited: a new range, a second target, a new name.
    let mut c = s.working.controls[n].clone();
    c.name = "glow_big".into();
    c.kind = ControlKind::Slider {
        min: 0.5,
        max: 4.0,
        default: 1.0,
        value: 1.0,
    };
    c.targets.push(ControlTarget {
        path: "glow.quick.lifetime".into(),
        mode: MapMode::Divide,
        scale: 1.0,
        offset: 0.5,
    });
    one_step(
        &mut s,
        A::SetControl {
            name: "glow_size".into(),
            control: c.clone(),
        },
    );
    assert_eq!(s.working.controls[n], c);
    one_step(&mut s, A::RemoveControl("glow_big".into()));
    assert_eq!(s.working.controls.len(), n);
    // Refused: a taken name, no target, a target that is not a float, a bad range, unknowns.
    let taken = s.working.controls[0].name.clone();
    for c in [
        slider(&taken, "glow.quick.size"),
        Control::slider("none", "None", (0.0, 1.0), 0.5),
        slider("bad", "glow.capacity"),
        slider("bad", "nope.rate"),
        slider("bad name", "glow.quick.size"),
        Control::slider("bad", "Bad", (2.0, 1.0), 1.5)
            .target(ControlTarget::multiply("glow.speed")),
    ] {
        refused(&mut s, A::AddControl(c));
    }
    refused(
        &mut s,
        A::SetControl {
            name: "nope".into(),
            control: slider("nope", "glow.quick.size"),
        },
    );
    let other = s.working.controls[1].name.clone();
    refused(
        &mut s,
        A::SetControl {
            name: taken.clone(),
            control: slider(&other, "glow.quick.size"),
        },
    );
    refused(&mut s, A::RemoveControl("nope".into()));
}

fn keys(def: &EffectDef, emitter: usize) -> Vec<(f32, f32, Interp)> {
    match &def.emitters[emitter].size {
        Prop::Curve { curve, .. } => curve
            .keys()
            .iter()
            .map(|k| (k.t, k.value, k.interp))
            .collect(),
        other => panic!("{other:?}"),
    }
}

// spec: SFX-106
#[test]
fn a_whole_curve_is_set_and_a_curve_is_copied() {
    let mut s = state();
    let set = |keys: Vec<KeySpec>| A::EditCurve {
        path: "core.size".into(),
        inner: 0,
        edit: CurveEdit::Set { keys, life: false },
    };
    let k = |t: f32, v: f32, interp: Option<Interp>| KeySpec {
        t,
        value: vec![v],
        interp,
    };
    // `core.size` a curve over the particle's age.
    update(
        &mut s,
        A::SetParam {
            path: "core.size.kind".into(),
            value: 1.0,
        },
    );
    one_step(
        &mut s,
        set(vec![
            k(0.0, 0.1, Some(Interp::Smooth)),
            k(0.5, 0.4, None),
            k(1.0, 0.0, Some(Interp::Linear)),
        ]),
    );
    let got = keys(&s.working, 0);
    assert_eq!(got.len(), 3);
    assert_eq!((got[0].0, got[0].1, got[0].2), (0.0, 0.1, Interp::Smooth));
    assert_eq!((got[2].0, got[2].1, got[2].2), (1.0, 0.0, Interp::Linear));
    // A constant becomes a curve first.
    update(
        &mut s,
        A::SetParam {
            path: "glow.size.kind".into(),
            value: 0.0,
        },
    );
    one_step(
        &mut s,
        A::EditCurve {
            path: "glow.size".into(),
            inner: 0,
            edit: CurveEdit::Set {
                life: false,
                keys: vec![k(0.0, 1.0, None), k(1.0, 2.0, None)],
            },
        },
    );
    assert_eq!(keys(&s.working, 1).len(), 2);
    // Refused: a wrong number of components, no key, unsorted times, a non-finite value.
    for bad in [
        vec![KeySpec {
            t: 0.0,
            value: vec![1.0, 2.0],
            interp: None,
        }],
        vec![],
        vec![k(f32::INFINITY, 1.0, None)],
        vec![k(0.0, f32::NAN, None)],
    ] {
        refused(&mut s, set(bad));
    }
    // A copy: the whole property, onto one of the same value type.
    one_step(
        &mut s,
        A::CopyCurve {
            from: "core.size".into(),
            to: "glow.size".into(),
        },
    );
    assert_eq!(s.working.emitters[1].size, s.working.emitters[0].size);
    for (from, to) in [
        ("core.size", "glow.color"),
        ("nope.size", "glow.size"),
        ("core.size", "nope.size"),
    ] {
        refused(
            &mut s,
            A::CopyCurve {
                from: from.into(),
                to: to.into(),
            },
        );
    }
    // SFX-318: a shade ramp takes a curve over the life only; a copy reading another input is
    // refused, one over the life is taken.
    {
        use bevy_simple_effects::simple_effects::glam::Vec4;
        use bevy_simple_effects::simple_effects::prop::{Input, Prop};
        use bevy_simple_effects::simple_effects::{Curve, shade::Shade};
        s.working.emitters[1].appearance.shade = Some(Shade::default());
        let curve = |input| Prop::Curve {
            input,
            curve: Curve::linear(&[(0.0, Vec4::ONE), (1.0, Vec4::splat(0.5))]),
        };
        s.working.emitters[0].color = curve(Input::Intensity);
        let copy = A::CopyCurve {
            from: "core.color".into(),
            to: "glow.shade.ramp".into(),
        };
        refused(&mut s, copy.clone());
        s.working.emitters[0].color = curve(Input::ParticleAgeNorm);
        one_step(&mut s, copy);
        let shade = s.working.emitters[1].appearance.shade.as_ref().unwrap();
        assert_eq!(shade.ramp, curve(Input::ParticleAgeNorm));
    }
}

// spec: SFX-107
#[test]
fn ron_reads_back_and_applies_all_or_none() {
    let mut s = state();
    // The effect: read, edited, applied.
    let text = simple_effects_editor::model::ron(&s, None).unwrap();
    assert_eq!(text, to_ron(&s.working).unwrap());
    let edited = text.replace("light_budget: 32", "light_budget: 31");
    assert_ne!(edited, text, "the budget is in the file");
    one_step(
        &mut s,
        A::ApplyRon {
            emitter: None,
            text: edited,
        },
    );
    assert_eq!(s.working.light_budget, 31);
    // One emitter: replaced, renamed by its RON, or added.
    let glow = simple_effects_editor::model::ron(&s, Some("glow")).unwrap();
    assert_eq!(glow, emitter_to_ron(&s.working.emitters[1]).unwrap());
    let faster = glow.replace("speed_jitter: 0.2", "speed_jitter: 0.45");
    one_step(
        &mut s,
        A::ApplyRon {
            emitter: Some("glow".into()),
            text: faster.clone(),
        },
    );
    assert_eq!(s.working.emitters[1].speed_jitter, 0.45);
    let renamed = faster.replace("name: \"glow\"", "name: \"halo\"");
    one_step(
        &mut s,
        A::ApplyRon {
            emitter: Some("glow".into()),
            text: renamed.clone(),
        },
    );
    assert_eq!(names(&s), ["core", "halo"]);
    assert!(targets(&s.working).contains(&"halo.quick.color".to_string()));
    let added = renamed.replace("name: \"halo\"", "name: \"halo2\"");
    one_step(
        &mut s,
        A::ApplyRon {
            emitter: Some("halo2".into()),
            text: added.clone(),
        },
    );
    assert_eq!(names(&s), ["core", "halo", "halo2"]);
    // Refused: not RON, an invalid value, a name clash, a missing emitter of another name.
    for (emitter, text) in [
        (None, "not ron".to_string()),
        (
            None,
            to_ron(&s.working)
                .unwrap()
                .replace("light_budget: 31", "light_budget: 0"),
        ),
        (
            None,
            to_ron(&s.working).unwrap().replacen(
                &format!("name: \"{}\"", thruster_flame::NAME),
                "name: \"spark\"",
                1,
            ),
        ),
        (Some("halo"), "EmitterDef(name: \"x\")".to_string()),
        (Some("halo"), added.replace("capacity: 256", "capacity: 0")),
        (Some("halo"), added.clone()),
        (Some("nope"), added.clone()),
    ] {
        refused(
            &mut s,
            A::ApplyRon {
                emitter: emitter.map(String::from),
                text,
            },
        );
    }
}

// spec: SFX-108
#[test]
fn the_camera_is_placed_by_an_effect_and_bad_places_are_refused() {
    let mut s = state();
    let place = CameraPlace {
        position: Some([6.0, 2.0, -1.0]),
        look_at: Some([0.0, 0.0, -2.0]),
        fov: Some(35.0),
    };
    let depth = s.undo_depth();
    let out = try_update(&mut s, A::SetCamera(place)).unwrap();
    assert_eq!(out, [Effect::PlaceCamera(place)]);
    assert_eq!(s.undo_depth(), depth, "the view is no undo step");
    for bad in [
        CameraPlace {
            fov: Some(0.0),
            ..CameraPlace::default()
        },
        CameraPlace {
            fov: Some(200.0),
            ..CameraPlace::default()
        },
        CameraPlace {
            position: Some([f32::NAN, 0.0, 0.0]),
            ..CameraPlace::default()
        },
        CameraPlace {
            position: Some([1.0, 1.0, 1.0]),
            look_at: Some([1.0, 1.0, 1.0]),
            fov: None,
        },
    ] {
        refused(&mut s, A::SetCamera(bad));
    }
}

// spec: SFX-102, SFX-103, SFX-104, SFX-105, SFX-106, SFX-107, SFX-108
#[test]
fn the_new_actions_have_json_forms() {
    for a in [
        A::SoloEmitter("core".into()),
        A::AddEmitter {
            name: "x".into(),
            template: Some("spark/s".into()),
            at: Some(1),
        },
        A::RenameEmitter {
            from: "a".into(),
            to: "b".into(),
        },
        A::RemoveEmitter("a".into()),
        A::MoveEmitter {
            name: "a".into(),
            to: 2,
        },
        A::SetText {
            path: "effect.name".into(),
            text: "x".into(),
        },
        A::NewEffect("x".into()),
        A::AddControl(slider("x", "core.speed")),
        A::SetControl {
            name: "x".into(),
            control: slider("y", "core.speed"),
        },
        A::RemoveControl("x".into()),
        A::CopyCurve {
            from: "a.size".into(),
            to: "b.size".into(),
        },
        A::ApplyRon {
            emitter: None,
            text: "EffectDef()".into(),
        },
        A::SetCamera(CameraPlace::default()),
    ] {
        let text = serde_json::to_string(&a).unwrap();
        let back: A = serde_json::from_str(&text).unwrap();
        assert_eq!(back, a, "{text}");
    }
}

// spec: SFX-103
#[test]
fn an_undo_or_redo_of_a_move_or_removal_keeps_the_selected_emitter() {
    // The selection is an emitter, not an index: an undo or redo that moves it keeps it.
    let mut s = state();
    update(&mut s, A::SelectEmitter(Some(0)));
    one_step(
        &mut s,
        A::MoveEmitter {
            name: "core".into(),
            to: 1,
        },
    );
    assert_eq!(s.emitter, Some(1));
    update(&mut s, A::Undo);
    assert_eq!(names(&s), ["core", "glow"]);
    assert_eq!(s.emitter, Some(0), "core is still selected after the undo");
    update(&mut s, A::Redo);
    assert_eq!(s.emitter, Some(1), "and after the redo");
    // A removal before the selected emitter, undone: the selection stays on it.
    let mut s = state();
    update(&mut s, A::SelectEmitter(Some(1)));
    one_step(&mut s, A::RemoveEmitter("core".into()));
    assert_eq!(s.emitter, Some(0));
    update(&mut s, A::Undo);
    assert_eq!(s.emitter, Some(1), "glow is still selected after the undo");
    // An undo that takes the selected emitter away clears the selection.
    update(&mut s, A::Redo);
    one_step(
        &mut s,
        A::AddEmitter {
            name: "extra".into(),
            template: None,
            at: None,
        },
    );
    assert_eq!(s.emitter, Some(1), "the new emitter is selected");
    update(&mut s, A::Undo);
    assert_eq!(s.emitter, None, "extra is gone");
}

// spec: SFX-166
#[test]
fn an_animations_path_is_typed_checked_and_undone() {
    let mut s = state();
    // thruster_flame's core: one animation through the parameter list, then its path typed.
    update(
        &mut s,
        A::SetParam {
            path: "core.animate".into(),
            value: 1.0,
        },
    );
    assert!(s.refused.is_none(), "{:?}", s.refused);
    let first = s.working.emitters[0].animate[0].path.clone();
    let other = animate::animatable_paths(&s.working.emitters[0])
        .into_iter()
        .find(|p| *p != first)
        .expect("a second animatable number");
    let depth = s.undo_depth();
    update(
        &mut s,
        A::SetText {
            path: "core.animate[0].path".into(),
            text: other.clone(),
        },
    );
    assert!(s.refused.is_none(), "{:?}", s.refused);
    assert_eq!(s.working.emitters[0].animate[0].path, other);
    assert_eq!(s.undo_depth(), depth + 1);
    // Not a number of the shape or fields: refused, nothing changed.
    update(
        &mut s,
        A::SetText {
            path: "core.animate[0].path".into(),
            text: "rate".into(),
        },
    );
    assert!(s.refused.is_some());
    assert_eq!(s.working.emitters[0].animate[0].path, other);
    // An animation that does not exist: refused.
    update(
        &mut s,
        A::SetText {
            path: "core.animate[3].path".into(),
            text: other.clone(),
        },
    );
    assert!(s.refused.is_some());
    update(&mut s, A::Undo);
    assert_eq!(s.working.emitters[0].animate[0].path, first);
}

// spec: SFX-166
#[test]
fn ctl_text_sets_an_animations_path() {
    use simple_effects_editor::control::protocol::{Plan, Stats, parse_request, plan};
    let mut s = state();
    update(
        &mut s,
        A::SetParam {
            path: "core.animate".into(),
            value: 1.0,
        },
    );
    let line = r#"{"cmd":"text","path":"core.animate[0].path","text":"shape.radius"}"#;
    let Plan::Apply { actions, .. } = plan(&s, &Stats::default(), parse_request(line).unwrap())
    else {
        panic!("not an edit")
    };
    assert_eq!(
        actions,
        [A::SetText {
            path: "core.animate[0].path".into(),
            text: "shape.radius".into()
        }]
    );
    for a in actions {
        update(&mut s, a);
    }
    assert!(s.refused.is_none(), "{:?}", s.refused);
    assert_eq!(s.working.emitters[0].animate[0].path, "shape.radius");
}

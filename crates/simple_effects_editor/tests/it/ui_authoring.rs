//! The windows' new widgets of SE2d/SE2e driven through AccessKit (spec simple_effects.md
//! SFX-100, SFX-102..SFX-105), in the dock's tabs of SE2s (SFX-161): each sends the action its
//! label names, for the value it shows.

use crate::harness::{Harness, Widget};
use crate::ui_wiring::{choose, state};
use bevy_egui::egui;
use bevy_egui::egui::accesskit::Role;
use bevy_simple_effects::simple_effects::structure::free_name;
use bevy_simple_effects::simple_effects::{Control, ControlKind, ControlTarget, MapMode};
use simple_effects_editor::EditorState;
use simple_effects_editor::model::{DockTab, EditorAction as A, update};

/// The widget of `role` labelled `label` showing `text`, in any panel.
fn field(h: &Harness, role: Role, label: &str, text: &str) -> Widget {
    let v: Vec<Widget> = h
        .widgets()
        .into_iter()
        .filter(|w| w.role == role && w.label == label && w.text.as_deref() == Some(text))
        .collect();
    assert_eq!(
        v.len(),
        1,
        "{role:?} `{label}` showing `{text}`: {}",
        v.len()
    );
    v[0].clone()
}

/// Every widget of `role` labelled `label`, in order, in any panel.
fn all(h: &Harness, role: Role, label: &str) -> Vec<Widget> {
    h.widgets()
        .into_iter()
        .filter(|w| w.role == role && w.label == label)
        .collect()
}

/// A multi-line field's text replaced, sent by Escape (it loses the focus).
fn type_lines(h: &mut Harness, s: &EditorState, w: &Widget, text: &str) -> Vec<A> {
    h.focus(s, w);
    h.select_all(s);
    h.push(egui::Event::Text(text.into()));
    h.frame(s);
    h.escape(s)
}

/// thruster_flame in Advanced with the dock on `tab` (emitter `emitter` selected), every header
/// open.
fn advanced_on(tab: DockTab, emitter: usize) -> (EditorState, Harness) {
    let mut s = state("thruster_flame");
    s.advanced = true;
    s.dock_tab = tab;
    s.emitter = Some(emitter);
    let mut h = Harness::new();
    h.settle(&mut s);
    h.open_all(&s, tab.title());
    (s, h)
}

/// The dock's Effect tab of thruster_flame in Advanced.
fn advanced() -> (EditorState, Harness) {
    advanced_on(DockTab::Effect, 0)
}

// spec: SFX-100, SFX-102
#[test]
fn the_simple_panel_switches_and_solos_each_emitter() {
    let mut s = state("thruster_flame");
    let mut h = Harness::new();
    h.settle(&mut s);
    for e in ["core", "glow", "haze"] {
        let w = h.get("Emitters", Role::CheckBox, e);
        assert_eq!(w.toggled, Some(true), "{e} shows on");
        let out = h.click(&s, &w);
        assert!(
            out.contains(&A::SetParam {
                path: format!("{e}.enabled"),
                value: 0.0
            }),
            "{out:?}"
        );
    }
    let solos = all(&h, Role::Button, "solo");
    assert_eq!(solos.len(), 3);
    for (w, e) in solos.iter().zip(["core", "glow", "haze"]) {
        let out = h.click(&s, w);
        assert!(out.contains(&A::SoloEmitter(e.into())), "{out:?}");
    }
    // Switched off, it shows off; soloed, its solo is lit.
    update(&mut s, A::SoloEmitter("glow".into()));
    h.frame(&s);
    h.frame(&s);
    assert_eq!(
        h.get("Emitters", Role::CheckBox, "core").toggled,
        Some(false)
    );
    assert_eq!(
        h.get("Emitters", Role::CheckBox, "glow").toggled,
        Some(true)
    );
    assert_eq!(
        h.get("Emitters", Role::CheckBox, "haze").toggled,
        Some(false)
    );
    let out = h.click(&s, &h.get("Emitters", Role::CheckBox, "core"));
    assert!(out.contains(&A::SetParam {
        path: "core.enabled".into(),
        value: 1.0
    }));
}

// spec: SFX-100, SFX-103, SFX-161
#[test]
fn the_emitter_list_moves_duplicates_removes_and_adds() {
    // The first emitter selected: it cannot go up; down, duplicate and remove act on it.
    let (s, mut h) = advanced_on(DockTab::Emitters, 0);
    let up = h.get("Emitters", Role::Button, "up");
    let down = h.get("Emitters", Role::Button, "down");
    assert!(up.disabled && !down.disabled);
    let out = h.click(&s, &down);
    assert!(out.contains(&A::MoveEmitter {
        name: "core".into(),
        to: 1
    }));
    let out = h.click(&s, &h.get("Emitters", Role::Button, "duplicate"));
    assert!(out.contains(&A::AddEmitter {
        name: free_name(&s.working, "core"),
        template: Some("core".into()),
        at: Some(1)
    }));
    // The second selected (its `edit`): up and remove act on it; the last (the haze, SFX-245)
    // cannot go down.
    let edits = all(&h, Role::Button, "edit");
    assert_eq!(edits.len(), 3);
    let out = h.click(&s, &edits[2]);
    assert!(out.contains(&A::SelectEmitter(Some(2))), "{out:?}");
    let (s, mut h) = advanced_on(DockTab::Emitters, 2);
    let up = h.get("Emitters", Role::Button, "up");
    assert!(!up.disabled && h.get("Emitters", Role::Button, "down").disabled);
    let out = h.click(&s, &up);
    assert!(out.contains(&A::MoveEmitter {
        name: "haze".into(),
        to: 1
    }));
    let out = h.click(&s, &edits[1]);
    assert!(out.contains(&A::SelectEmitter(Some(1))), "{out:?}");
    let (s, mut h) = advanced_on(DockTab::Emitters, 1);
    let up = h.get("Emitters", Role::Button, "up");
    assert!(!up.disabled && !h.get("Emitters", Role::Button, "down").disabled);
    let out = h.click(&s, &up);
    assert!(out.contains(&A::MoveEmitter {
        name: "glow".into(),
        to: 0
    }));
    let out = h.click(&s, &h.get("Emitters", Role::Button, "remove"));
    assert!(out.contains(&A::RemoveEmitter("glow".into())));
    // A new emitter: its name typed, from the defaults, then from a template.
    let add = h.get("Emitters", Role::Button, "add emitter");
    assert!(add.disabled, "no name yet");
    let name = h.get("Emitters", Role::TextInput, "emitter name");
    h.focus(&s, &name);
    h.push(egui::Event::Text("glow".into()));
    h.frame(&s);
    assert!(
        h.get("Emitters", Role::Button, "add emitter").disabled,
        "a taken name"
    );
    h.push(egui::Event::Text("er".into()));
    h.frame(&s);
    let out = h.click(&s, &h.get("Emitters", Role::Button, "add emitter"));
    assert!(out.contains(&A::AddEmitter {
        name: "glower".into(),
        template: None,
        at: None
    }));
    let name = h.get("Emitters", Role::TextInput, "emitter name");
    h.focus(&s, &name);
    h.push(egui::Event::Text("halo".into()));
    h.frame(&s);
    let combo = all(&h, Role::ComboBox, "new")[0].clone();
    assert_eq!(combo.text.as_deref(), Some("defaults"));
    let out = choose(&mut h, &s, &combo, "dust_motes/motes");
    assert!(out.is_empty() || out == [A::Commit], "{out:?}");
    let out = h.click(&s, &h.get("Emitters", Role::Button, "add emitter"));
    assert!(
        out.contains(&A::AddEmitter {
            name: "halo".into(),
            template: Some("dust_motes/motes".into()),
            at: None
        }),
        "{out:?}"
    );
}

// spec: SFX-100, SFX-103, SFX-104
#[test]
fn the_texts_and_an_emitters_name_and_description_are_sent_when_typed() {
    let (s, mut h) = advanced();
    let w = field(&h, Role::TextInput, "name", "thruster_flame");
    let out = h.type_text(&s, &w, "flame");
    assert!(
        out.contains(&A::SetText {
            path: "effect.name".into(),
            text: "flame".into()
        }),
        "{out:?}"
    );
    // Nothing while typing: one edit, one action.
    let w = field(
        &h,
        Role::MultilineTextInput,
        "description",
        &s.working.description,
    );
    h.focus(&s, &w);
    h.push(egui::Event::Text("x".into()));
    assert!(h.frame(&s).iter().all(|a| matches!(a, A::Commit)));
    let out = h.escape(&s);
    assert!(
        out.contains(&A::SetText {
            path: "effect.description".into(),
            text: format!("{}x", s.working.description)
        }),
        "{out:?}"
    );
    let w = field(
        &h,
        Role::MultilineTextInput,
        "provenance",
        &s.working.provenance,
    );
    let out = type_lines(&mut h, &s, &w, "original");
    assert!(
        out.contains(&A::SetText {
            path: "effect.provenance".into(),
            text: "original".into()
        }),
        "{out:?}"
    );
    // The new effect is in the Effect tab too.
    let w = h.get("Effect", Role::TextInput, "new effect");
    h.focus(&s, &w);
    h.push(egui::Event::Text("puff".into()));
    h.frame(&s);
    let out = h.click(&s, &h.get("Effect", Role::Button, "new effect"));
    assert!(out.contains(&A::NewEffect("puff".into())), "{out:?}");
    // An emitter's name and description: the Emitters tab, with it selected.
    let (s, mut h) = advanced_on(DockTab::Emitters, 1);
    let w = field(&h, Role::TextInput, "name", "glow");
    let out = h.type_text(&s, &w, "halo");
    assert!(
        out.contains(&A::RenameEmitter {
            from: "glow".into(),
            to: "halo".into()
        }),
        "{out:?}"
    );
    let glow = s.working.emitters[1].description.clone();
    let w = field(&h, Role::MultilineTextInput, "description", &glow);
    let out = type_lines(&mut h, &s, &w, "The halo.");
    assert!(
        out.contains(&A::SetText {
            path: "glow.description".into(),
            text: "The halo.".into()
        }),
        "{out:?}"
    );
}

// spec: SFX-288
#[test]
fn what_is_typed_is_shown_and_sent_when_its_field_goes() {
    let (mut s, mut h) = advanced();
    let before = s.working.description.clone();
    let w = field(&h, Role::MultilineTextInput, "description", &before);
    h.focus(&s, &w);
    h.push(egui::Event::Text("x".into()));
    assert!(h.frame(&s).iter().all(|a| matches!(a, A::Commit)));
    // While it has the focus the field shows the draft, not the value.
    let typed = format!("{before}x");
    field(&h, Role::MultilineTextInput, "description", &typed);
    assert_eq!(h.scratch.drafts().text("effect.description"), Some(&*typed));
    // The dock shows another tab (an agent's `view`, or a key): the field is not drawn, so
    // its draft is sent at the end of that frame, once.
    s.dock_tab = DockTab::View;
    let out = h.frame(&s);
    assert_eq!(
        out.iter()
            .filter(|a| !matches!(a, A::Commit))
            .collect::<Vec<_>>(),
        [&A::SetText {
            path: "effect.description".into(),
            text: typed.clone()
        }],
    );
    assert!(h.scratch.drafts().is_empty());
    assert!(h.frame(&s).iter().all(|a| matches!(a, A::Commit)));
    // The windows hidden (`ui` off) send an emitter's name being typed.
    let (mut s, mut h) = advanced_on(DockTab::Emitters, 1);
    let w = field(&h, Role::TextInput, "name", "glow");
    h.focus(&s, &w);
    h.push(egui::Event::Text("y".into()));
    h.frame(&s);
    s.ui = false;
    let out = h.frame(&s);
    assert!(
        out.contains(&A::RenameEmitter {
            from: "glow".into(),
            to: "glowy".into()
        }),
        "{out:?}"
    );
}

/// The `SetControl` of `name` among `out`.
fn set_control(out: &[A], name: &str) -> Control {
    out.iter()
        .find_map(|a| match a {
            A::SetControl { name: n, control } if n == name => Some(control.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no SetControl of {name}: {out:?}"))
}

// spec: SFX-100, SFX-105
#[test]
fn the_control_editor_edits_each_field_of_each_control() {
    let (mut s, mut h) = advanced();
    // `color`, `length` and (SFX-245) `haze`.
    let controls = s.working.controls.clone();
    assert_eq!(controls.len(), 3);
    // Texts: name, title, unit (single line), description.
    for (label, get) in [
        (
            "name",
            (|c: &Control| c.name.clone()) as fn(&Control) -> String,
        ),
        ("title", |c| c.title.clone()),
    ] {
        for c in &controls {
            let w = field(&h, Role::TextInput, label, &get(c));
            let out = h.type_text(&s, &w, "zz");
            assert_eq!(
                get(&set_control(&out, &c.name)),
                "zz",
                "{label} of {}",
                c.name
            );
        }
    }
    // The other fields on the colour and one slider (`length`): the haze's control, a second
    // slider with the same fields, removed, so each label below names one widget.
    update(&mut s, A::RemoveControl("haze".into()));
    let mut h = Harness::new();
    h.settle(&mut s);
    h.open_all(&s, DockTab::Effect.title());
    let controls = s.working.controls.clone();
    assert_eq!(controls.len(), 2);
    let (color, slider) = (&controls[0], &controls[1]);
    assert!(matches!(color.kind, ControlKind::Color { .. }));
    let ControlKind::Slider {
        min, max, default, ..
    } = slider.kind
    else {
        panic!()
    };
    let w = all(&h, Role::TextInput, "unit")
        .into_iter()
        .find(|w| w.text.as_deref() == Some(slider.unit.as_str()))
        .unwrap();
    let out = h.type_text(&s, &w, "units");
    assert_eq!(set_control(&out, &slider.name).unit, "units");
    let w = field(
        &h,
        Role::MultilineTextInput,
        "description",
        &slider.description,
    );
    let out = type_lines(&mut h, &s, &w, "Longer.");
    assert_eq!(set_control(&out, &slider.name).description, "Longer.");
    // The slider's range and default.
    let (lo, hi, at) = (min + 0.01, max + 1.0, default + 0.01);
    for (label, v, want) in [
        ("min", lo, (lo, max, default)),
        ("max", hi, (min, hi, default)),
        ("default", at, (min, max, at)),
    ] {
        let w = h.get("Effect", Role::SpinButton, label);
        let out = h.set_value(&s, &w, f64::from(v));
        let c = set_control(&out, &slider.name);
        assert_eq!(
            c.kind,
            ControlKind::Slider {
                min: want.0,
                max: want.1,
                default: want.2,
                value: want.2
            },
            "{label}"
        );
    }
    // The colour's default: a picker.
    assert_eq!(all(&h, Role::ColorWell, "default").len(), 1);
    // Each target: its path, its mapping, scale and offset, its removal.
    let t = &slider.targets[0];
    let w = field(&h, Role::TextInput, "target 0", &t.path);
    let out = h.type_text(&s, &w, "quick.size");
    assert_eq!(
        set_control(&out, &slider.name).targets[0].path,
        "effect.quick.size",
        "quick.… is the effect's"
    );
    let combos: Vec<Widget> = all(&h, Role::ComboBox, "target 0");
    assert_eq!(combos.len(), 2, "a mode per control's target 0");
    let out = choose(&mut h, &s, &combos[1], "divide");
    assert_eq!(
        set_control(&out, &slider.name).targets[0].mode,
        MapMode::Divide
    );
    let spins: Vec<Widget> = all(&h, Role::SpinButton, "target 0");
    assert_eq!(
        spins.len(),
        4,
        "scale and offset of each control's target 0"
    );
    let out = h.set_value(&s, &spins[2], 2.5);
    assert_eq!(set_control(&out, &slider.name).targets[0].scale, 2.5);
    let out = h.set_value(&s, &spins[3], 0.75);
    assert_eq!(set_control(&out, &slider.name).targets[0].offset, 0.75);
    let removes = all(&h, Role::Button, "remove target");
    assert_eq!(removes.len(), color.targets.len() + slider.targets.len());
    let out = h.click(&s, removes.last().unwrap());
    assert_eq!(
        set_control(&out, &slider.name).targets.len(),
        slider.targets.len() - 1
    );
    // A new target by path.
    let w = all(&h, Role::TextInput, "target path")[1].clone();
    h.focus(&s, &w);
    h.push(egui::Event::Text("glow.speed".into()));
    h.frame(&s);
    let out = h.click(&s, &all(&h, Role::Button, "add target")[1]);
    let c = set_control(&out, &slider.name);
    assert_eq!(
        c.targets.last().unwrap(),
        &ControlTarget::multiply("glow.speed")
    );
    let out = h.click(&s, &all(&h, Role::Button, "remove control")[0]);
    assert!(out.contains(&A::RemoveControl(color.name.clone())));
    // A new control by name: a slider or a colour.
    let w = h.get("Effect", Role::TextInput, "control name");
    h.focus(&s, &w);
    h.push(egui::Event::Text("size".into()));
    h.frame(&s);
    let out = h.click(&s, &h.get("Effect", Role::Button, "add slider"));
    assert!(
        out.contains(&A::AddControl(
            Control::slider("size", "size", (0.0, 2.0), 1.0)
                .target(ControlTarget::multiply("effect.quick.size"))
        ))
    );
    let w = h.get("Effect", Role::TextInput, "control name");
    h.focus(&s, &w);
    h.push(egui::Event::Text("tint".into()));
    h.frame(&s);
    let out = h.click(&s, &h.get("Effect", Role::Button, "add colour"));
    assert!(
        out.contains(&A::AddControl(
            Control::color("tint", "tint", bevy::math::Vec3::ONE)
                .target(ControlTarget::set("effect.quick.color"))
        ))
    );
}

// spec: SFX-166
#[test]
fn an_animations_path_is_typed_in_the_emitters_tab() {
    let mut s = state("thruster_flame");
    update(
        &mut s,
        A::SetParam {
            path: "core.animate".into(),
            value: 1.0,
        },
    );
    s.advanced = true;
    s.dock_tab = DockTab::Emitters;
    s.emitter = Some(0);
    let mut h = Harness::new();
    h.settle(&mut s);
    let path = s.working.emitters[0].animate[0].path.clone();
    let w = field(&h, Role::TextInput, "animate 0", &path);
    let out = h.type_text(&s, &w, "shape.radius");
    assert!(
        out.contains(&A::SetText {
            path: "core.animate[0].path".into(),
            text: "shape.radius".into()
        }),
        "{out:?}"
    );
}

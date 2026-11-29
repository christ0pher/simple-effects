//! Every widget of the editor's windows, driven through AccessKit as a screen reader would
//! (spec simple_effects.md SFX-100): each sends the action its label names, for the value it
//! shows. `wiring` proves the actions reach the running effect and the render.

use crate::harness::{Harness, Widget, per_preset};
use bevy::color::Color;
use bevy_egui::egui;
use bevy_egui::egui::accesskit::Role;
use bevy_simple_effects::effects::BUILTINS;
use bevy_simple_effects::simple_effects::param::{self, Param, ParamKind};
use bevy_simple_effects::simple_effects::{ControlKind, EffectDef};
use serde_json::json;
use simple_effects_editor::EditorState;
use simple_effects_editor::config::{Aa, EditorConfig, FpsCap, SceneView, TONEMAPS};
use simple_effects_editor::control::protocol::plan_view;
use simple_effects_editor::model::{self, CurveEdit, EditorAction as A, update};
use simple_effects_editor::ui::STATS_EVERY;
use std::collections::BTreeMap;

pub fn state(effect: &str) -> EditorState {
    let lib: BTreeMap<String, EffectDef> = BUILTINS
        .iter()
        .map(|b| (b.name.to_string(), b.def().unwrap()))
        .collect();
    EditorState::new(
        &EditorConfig {
            effect: Some(effect.into()),
            ..EditorConfig::default()
        },
        lib,
    )
}

/// The role a parameter's row shows it with.
fn role_of(p: &Param) -> Role {
    match p.kind {
        ParamKind::Float { .. } => Role::Slider,
        ParamKind::Int { .. } => Role::SpinButton,
        ParamKind::Toggle => Role::CheckBox,
        ParamKind::Choice(_) => Role::ComboBox,
    }
}

/// A row's label: the parameter's title (its label without one).
fn label_of(p: &Param) -> &str {
    if p.title.is_empty() {
        &p.label
    } else {
        &p.title
    }
}

/// Picks the option labelled `name` of the combo box `w` (opened by a click); the actions.
pub fn choose(h: &mut Harness, s: &EditorState, w: &Widget, name: &str) -> Vec<A> {
    let before: Vec<_> = h.widgets().iter().map(|w| w.id).collect();
    let opened = h.click(s, w);
    assert!(opened.is_empty(), "opening `{}` sent {opened:?}", w.label);
    let option = h
        .widgets()
        .into_iter()
        .find(|o| o.role == Role::Button && o.label == name && !before.contains(&o.id))
        .unwrap_or_else(|| panic!("no option `{name}` in `{}`", w.label));
    h.click(s, &option)
}

/// Acts on `w` as its kind takes a new value; the actions and the value asked for.
fn act(h: &mut Harness, s: &EditorState, w: &Widget, kind: ParamKind) -> (Vec<A>, Option<f32>) {
    match kind {
        ParamKind::Float { .. } | ParamKind::Int { .. } => {
            // One up, or one down at the top of its range.
            let x = w.value.unwrap_or(0.0);
            let v = if w.max.is_some_and(|m| x + 1.0 > m) {
                x - 1.0
            } else {
                x + 1.0
            };
            (h.set_value(s, w, v), Some(v as f32))
        }
        ParamKind::Toggle => (h.click(s, w), None),
        ParamKind::Choice(names) => {
            let shown = w.text.clone().unwrap_or_default();
            let k = names
                .iter()
                .position(|n| *n != shown)
                .expect("another choice");
            (choose(h, s, w, names[k]), Some(k as f32))
        }
    }
}

/// Advanced (SFX-161): the effect's own parameters in the dock's Effect tab, each emitter's in
/// the Emitters tab with it selected. On each page every parameter's row, found by its title,
/// sends that parameter's path with the value set and shows the parameter's value; each `curve:`
/// button opens its property.
fn advanced_rows(effect: &str) {
    let mut failures = Vec::new();
    let n = state(effect).working.emitters.len();
    let pages = std::iter::once((model::DockTab::Effect, None))
        .chain((0..n).map(|i| (model::DockTab::Emitters, Some(i))));
    for (tab, emitter) in pages {
        let mut s = state(effect);
        s.advanced = true;
        s.dock_tab = tab;
        if emitter.is_some() {
            s.emitter = emitter;
        }
        let mut h = Harness::new();
        h.settle(&mut s);
        h.open_all(&s, tab.title());
        let list: Vec<Param> = param::params(&s.working)
            .into_iter()
            .filter(|p| p.emitter == emitter)
            .collect();
        let rows: Vec<Widget> = h.in_window(tab.title());
        // No row of another page's parameter shows here.
        let mine: std::collections::BTreeSet<(String, String)> = list
            .iter()
            .map(|p| (format!("{:?}", role_of(p)), label_of(p).to_string()))
            .collect();
        let others: std::collections::BTreeSet<(String, String)> = param::params(&s.working)
            .iter()
            .filter(|p| p.emitter != emitter)
            .map(|p| (format!("{:?}", role_of(p)), label_of(p).to_string()))
            .filter(|k| !mine.contains(k))
            .collect();
        for w in &rows {
            let k = (format!("{:?}", w.role), w.label.clone());
            if others.contains(&k) {
                failures.push(format!(
                    "{tab:?} {emitter:?}: {} `{}` belongs to another page",
                    k.0, k.1
                ));
            }
        }
        advanced_page(&mut h, &s, &rows, &list, &mut failures);
    }
    assert!(failures.is_empty(), "{effect}: {failures:#?}");
}

/// One page of [`advanced_rows`]: `list`'s rows among `rows`.
fn advanced_page(
    h: &mut Harness,
    s: &EditorState,
    rows: &[Widget],
    list: &[Param],
    failures: &mut Vec<String>,
) {
    let mut groups: BTreeMap<(String, String), Vec<&Param>> = BTreeMap::new();
    for p in list {
        groups
            .entry((format!("{:?}", role_of(p)), label_of(p).to_string()))
            .or_default()
            .push(p);
    }
    for ((role, label), ps) in &groups {
        let found: Vec<&Widget> = rows
            .iter()
            .filter(|w| format!("{:?}", w.role) == *role && w.label == *label)
            .collect();
        let mut sent: Vec<String> = Vec::new();
        for w in found {
            // A number with one value (the light's emitter of a one-emitter effect) takes no
            // other: its row sends nothing.
            if let [p] = ps.as_slice()
                && matches!(p.kind, ParamKind::Int { min, max, .. } if min == max)
            {
                let (out, _) = act(h, s, w, p.kind);
                if !out.is_empty() || w.value.map(|x| x as f32) != Some(p.value) {
                    failures.push(format!("`{label}` of one value sent {out:?}"));
                }
                sent.push(p.path.clone());
                continue;
            }
            let (out, v) = act(h, s, w, ps[0].kind);
            let [A::SetParam { path, value }] = out.as_slice() else {
                failures.push(format!("{role} `{label}` sent {out:?}"));
                continue;
            };
            let Some(p) = ps.iter().find(|p| p.path == *path) else {
                failures.push(format!("{role} `{label}` sent another parameter, {path}"));
                continue;
            };
            match (p.kind, v) {
                (ParamKind::Toggle, _) if *value != 1.0 - p.value => {
                    failures.push(format!("`{label}` toggled {path} to {value}"));
                }
                (ParamKind::Toggle, _) => {}
                (_, Some(v)) if *value != v => {
                    failures.push(format!("`{label}` set {v} but sent {value} for {path}"));
                }
                _ => {}
            }
            // It shows the value it edits.
            let shows = match p.kind {
                ParamKind::Choice(names) => {
                    w.text.as_deref() == names.get(p.value as usize).copied()
                }
                ParamKind::Toggle => w.toggled == Some(p.value != 0.0),
                _ => w.value.map(|x| x as f32) == Some(p.value),
            };
            if !shows {
                failures.push(format!(
                    "`{label}` shows {:?}/{:?}/{:?}, {path} is {}",
                    w.value, w.text, w.toggled, p.value
                ));
            }
            // Its range is the parameter's: a float's suggested one (grown to its value), an
            // integer's up to its hard maximum.
            let range = match p.kind {
                ParamKind::Float { min, max } => Some((min.min(p.value), max.max(p.value))),
                ParamKind::Int {
                    min,
                    max,
                    hard: true,
                } => Some((min as f32, max as f32)),
                _ => None,
            };
            if let Some((lo, hi)) = range
                && (w.min.map(|x| x as f32) != Some(lo) || w.max.map(|x| x as f32) != Some(hi))
            {
                failures.push(format!(
                    "`{label}` offers {:?}..{:?}, {path} takes {lo}..{hi}",
                    w.min, w.max
                ));
            }
            sent.push(path.clone());
        }
        let mut want: Vec<String> = ps.iter().map(|p| p.path.clone()).collect();
        want.sort();
        sent.sort();
        if sent != want {
            failures.push(format!(
                "{role} `{label}`: rows for {sent:?}, parameters {want:?}"
            ));
        }
    }
    // Each `curve:` button opens its own property.
    for w in rows.iter().filter(|w| w.label.starts_with("curve: ")) {
        let path = w.label.strip_prefix("curve: ").unwrap().to_string();
        let out = h.click(s, w);
        if out != [A::SelectCurve(Some(path.clone()))] {
            failures.push(format!("`{}` sent {out:?}", w.label));
        }
    }
}

per_preset!(advanced_rows: thruster_flame, sparks, muzzle_flash, laser_beam, dust_motes, smoke_trail, vortex);

// spec: SFX-100
#[test]
fn every_preset_has_its_tests() {
    let names: Vec<&str> = BUILTINS.iter().map(|b| b.name).collect();
    assert_eq!(
        names,
        [
            "thruster_flame",
            "sparks",
            "muzzle_flash",
            "laser_beam",
            "dust_motes",
            "smoke_trail",
            "vortex"
        ],
        "a new preset: add it to the per_preset! lists of ui_wiring and wiring"
    );
}

/// sRGB `u8` as linear, as egui's picker converts it.
fn linear(u: u8) -> f32 {
    Color::srgb_u8(u, 0, 0).to_linear().red
}

/// Opens the colour button `w`, sets its popup's red channel to `red` (sRGB, 0..=255) and
/// closes it; the actions and the popup's (r, g, b) before.
fn pick_red(h: &mut Harness, s: &EditorState, w: &Widget, red: u8) -> (Vec<A>, [f64; 3]) {
    let opened = h.click(s, w);
    assert!(opened.is_empty(), "opening `{}` sent {opened:?}", w.label);
    let spins: Vec<Widget> = h
        .widgets()
        .into_iter()
        .filter(|w| w.path.is_empty() && w.role == Role::SpinButton)
        .collect();
    assert_eq!(spins.len(), 3, "the picker's R, G, B");
    let shown = [0, 1, 2].map(|i| spins[i].value.unwrap());
    let out = h.set_value(s, &spins[0], f64::from(red));
    let closed = h.escape(s);
    assert!(closed.is_empty(), "closing sent {closed:?}");
    (out, shown)
}

/// A colour's three components were sent to `base.{r,g,b}`: red the one picked, green and blue
/// what the picker showed (`shown`, sRGB `u8`).
fn sent_color(out: &[A], base: &str, red: u8, shown: [f64; 3], failures: &mut Vec<String>) {
    let want: Vec<String> = ["r", "g", "b"]
        .iter()
        .map(|c| format!("{base}.{c}"))
        .collect();
    match out {
        [A::SetParams(v)] if v.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>() == want => {
            let close = |x: f32, u: f64| (x - linear(u.round() as u8)).abs() < 1e-4;
            if !close(v[0].1, f64::from(red))
                || !close(v[1].1, shown[1])
                || !close(v[2].1, shown[2])
            {
                failures.push(format!("{base}: picked {red} over {shown:?}, sent {v:?}"));
            }
        }
        _ => failures.push(format!("{base}: the picker sent {out:?}")),
    }
}

/// One widget of the Simple panel, in its order.
#[derive(Debug)]
enum Expect {
    Slider(String),
    Color(String),
    /// A picker another control sets (off).
    Owned,
    Reset(String),
    ResetAll,
}

/// The Simple widgets for `def`, in order (SFX-071, SFX-161): with `emitter` none, the Effect
/// tab's: each named control and its reset, the effect's modifiers (colour with its strength,
/// then the fields), then "reset all"; with an emitter, its part in the Emitters tab: its colour,
/// brightness and size.
fn simple_layout(def: &EffectDef, emitter: Option<usize>) -> Vec<Expect> {
    const FULL: [&str; 9] = [
        "hue",
        "saturation",
        "brightness",
        "size",
        "length",
        "length_lifetime",
        "density",
        "lifetime",
        "light",
    ];
    const EMITTER: [&str; 2] = ["brightness", "size"];
    let mut out = Vec::new();
    for c in def.controls.iter().filter(|_| emitter.is_none()) {
        let at = format!("control.{}", c.name);
        out.push(match c.kind {
            ControlKind::Slider { .. } => Expect::Slider(at.clone()),
            ControlKind::Color { .. } => Expect::Color(at.clone()),
        });
        out.push(Expect::Reset(at));
    }
    let ats: Vec<(String, &[&str])> = match emitter {
        None => vec![("effect".to_string(), &FULL[..])],
        Some(i) => vec![(def.emitters[i].name.clone(), &EMITTER[..])],
    };
    for (at, fields) in ats {
        let base = format!("{at}.quick");
        let owned = def.controls.iter().any(|c| {
            matches!(c.kind, ControlKind::Color { .. })
                && !c.at_default()
                && c.targets.iter().any(|t| t.path == format!("{base}.color"))
        });
        if owned {
            out.push(Expect::Owned);
        } else {
            out.push(Expect::Color(format!("{base}.color")));
            out.push(Expect::Slider(format!("{base}.color_strength")));
            out.push(Expect::Reset(format!("{base}.color")));
        }
        for f in fields {
            out.push(Expect::Slider(format!("{base}.{f}")));
            out.push(Expect::Reset(format!("{base}.{f}")));
        }
    }
    if emitter.is_none() {
        out.push(Expect::ResetAll);
    }
    out
}

/// The Simple widgets of the dock's tab `tab`, in order (not the inputs' sliders).
fn simple_widgets(h: &Harness, tab: &str) -> Vec<Widget> {
    let input = |l: &str| {
        l == "intensity"
            || l == "lod"
            || l.strip_prefix("param")
                .is_some_and(|k| k.parse::<usize>().is_ok())
    };
    h.in_window(tab)
        .into_iter()
        .filter(|w| {
            (matches!(w.role, Role::Slider | Role::ColorWell) && !input(&w.label))
                || (w.role == Role::Button && (w.label == "↺" || w.label == "reset all"))
        })
        .collect()
}

/// Simple (SFX-071, SFX-161): the effect's part in the dock's Effect tab, then each emitter's in
/// the Emitters tab with it selected; on each page its controls at their defaults, then every one
/// off it: each widget sends its own path, shows its value, and each reset puts its own control
/// back.
fn simple_panel(effect: &str) {
    let n = state(effect).working.emitters.len();
    for emitter in std::iter::once(None).chain((0..n).map(Some)) {
        simple_page(effect, emitter);
    }
}

/// One page of [`simple_panel`].
fn simple_page(effect: &str, emitter: Option<usize>) {
    let tab = match emitter {
        None => model::DockTab::Effect,
        Some(_) => model::DockTab::Emitters,
    };
    let mut failures = Vec::new();
    let mut s = state(effect);
    s.dock_tab = tab;
    if emitter.is_some() {
        s.emitter = emitter;
    }
    let mut h = Harness::new();
    h.settle(&mut s);
    h.open_all(&s, tab.title());
    let list = param::params(&s.working);
    let value = |path: &str| list.iter().find(|p| p.path == path).map(|p| p.value);
    let layout = simple_layout(&s.working, emitter);
    let ws = simple_widgets(&h, tab.title());
    assert_eq!(
        ws.len(),
        layout.len(),
        "{effect}: widgets {:?}, layout {layout:?}",
        ws.iter().map(|w| &w.label).collect::<Vec<_>>()
    );
    for (w, e) in ws.iter().zip(&layout) {
        match e {
            Expect::Slider(path) => {
                let p = list.iter().find(|p| p.path == *path).unwrap();
                if w.value.map(|x| x as f32) != Some(p.value) {
                    failures.push(format!("{path}: shows {:?}, is {}", w.value, p.value));
                }
                let (lo, hi) = (w.min.unwrap(), w.max.unwrap());
                let v = if (w.value.unwrap() - hi).abs() > 1e-6 {
                    hi
                } else {
                    lo
                };
                let out = h.set_value(&s, w, (w.value.unwrap() + v) * 0.5);
                let want = ((w.value.unwrap() + v) * 0.5) as f32;
                if out
                    != [A::SetParam {
                        path: path.clone(),
                        value: want,
                    }]
                {
                    failures.push(format!("{path}: the slider sent {out:?}, not {want}"));
                }
                // Its label is the parameter's title (a control's own title).
                let title = match path.strip_prefix("control.") {
                    Some(n) => s
                        .working
                        .controls
                        .iter()
                        .find(|c| c.name == n)
                        .unwrap()
                        .title
                        .clone(),
                    None if path.ends_with("color_strength") => "colour strength".into(),
                    None => p.title.clone(),
                };
                if w.label != title {
                    failures.push(format!("{path}: labelled `{}`, not `{title}`", w.label));
                }
            }
            Expect::Color(base) => {
                let (out, shown) = pick_red(&mut h, &s, w, 64);
                // The picker shows the colour as it is (linear RGB, clamped to 0..=1).
                for (i, c) in ["r", "g", "b"].iter().enumerate() {
                    let v = value(&format!("{base}.{c}")).unwrap().clamp(0.0, 1.0);
                    // Within half a step of the picker's 8 bits.
                    if (linear(shown[i] as u8) - v).abs() > 5e-3 {
                        failures.push(format!("{base}.{c}: shows {}, is {v}", shown[i]));
                    }
                }
                sent_color(&out, base, 64, shown, &mut failures);
            }
            Expect::Owned => failures.push(format!("{effect}: a picker owned at the defaults")),
            Expect::Reset(_) | Expect::ResetAll => {
                if !w.disabled {
                    failures.push(format!("{e:?}: on at the defaults"));
                }
            }
        }
    }
    // Every control and modifier off its default: each reset sends its own path, "reset all"
    // all of them.
    for c in s.working.controls.clone() {
        let at = format!("control.{}", c.name);
        let edit = match c.kind {
            ControlKind::Slider {
                min, max, value, ..
            } => A::SetParam {
                path: at,
                value: if value == max { min } else { max },
            },
            ControlKind::Color { .. } => A::SetParams(vec![
                (format!("{at}.r"), 0.1),
                (format!("{at}.g"), 0.9),
                (format!("{at}.b"), 0.2),
            ]),
        };
        assert!(model::try_update(&mut s, edit).is_ok());
    }
    for path in model::quick_roots(&s.working)
        .into_iter()
        .filter(|p| !p.starts_with("control."))
    {
        for (f, v) in [
            ("color.r", 0.5),
            ("hue", 30.0),
            ("saturation", 0.5),
            ("brightness", 2.0),
            ("size", 2.0),
            ("length", 2.0),
            ("length_lifetime", 0.5),
            ("density", 2.0),
            ("lifetime", 2.0),
            ("light", 2.0),
        ] {
            update(
                &mut s,
                A::SetParam {
                    path: format!("{path}.{f}"),
                    value: v,
                },
            );
        }
    }
    h.frame(&s);
    h.frame(&s);
    let layout = simple_layout(&s.working, emitter);
    let ws = simple_widgets(&h, tab.title());
    assert_eq!(ws.len(), layout.len(), "{effect}: off its defaults");
    for (w, e) in ws.iter().zip(&layout) {
        match e {
            Expect::Reset(path) => {
                let out = h.click(&s, w);
                if out != [A::ResetParam(path.clone())] {
                    failures.push(format!("the reset of {path} sent {out:?}"));
                }
            }
            Expect::ResetAll => {
                let out = h.click(&s, w);
                if out != [A::ResetQuick] {
                    failures.push(format!("reset all sent {out:?}"));
                }
            }
            Expect::Owned if w.role != Role::ColorWell || !w.disabled => {
                failures.push(format!(
                    "an owned picker is {:?} (disabled {})",
                    w.role, w.disabled
                ));
            }
            _ => {}
        }
    }
    assert!(failures.is_empty(), "{effect} {emitter:?}: {failures:#?}");
}

per_preset!(simple_panel: thruster_flame, sparks, muzzle_flash, laser_beam, dust_motes, smoke_trail, vortex);

/// Clicks `label` (a button of `window`) and expects `want`.
fn button(
    h: &mut Harness,
    s: &EditorState,
    window: &str,
    label: &str,
    want: &[A],
    f: &mut Vec<String>,
) {
    let w = h.get(window, Role::Button, label);
    let out = h.click(s, &w);
    if out != want {
        f.push(format!("{window}: `{label}` sent {out:?}, not {want:?}"));
    }
}

/// Sets the slider (or drag value) `w` to `v` and expects `want`.
fn slide(h: &mut Harness, s: &EditorState, w: &Widget, v: f64, want: A, f: &mut Vec<String>) {
    let out = h.set_value(s, w, v);
    if out != [want.clone()] {
        f.push(format!("`{}` to {v} sent {out:?}, not {want:?}", w.label));
    }
}

/// The toolbar and the dock's Effect tab (SFX-161): the effect and its files, save, reload, save
/// as, the tool buttons, undo and redo, the descriptions, the inputs, time, pause, step, motion
/// and Simple/Advanced.
// spec: SFX-100
#[test]
fn effect_window_header() {
    let mut f = Vec::new();
    let dir = std::path::PathBuf::from("/fx");
    let mut s = state("sparks");
    s.effects_dir = Some(dir.clone());
    for b in BUILTINS {
        s.files.insert(b.name.into(), dir.join(b.file));
        s.dir_files.insert(dir.join(b.file));
    }
    s.dir_files.insert(dir.join("broken.effect.ron"));
    update(
        &mut s,
        A::SetParam {
            path: "sparks.capacity".into(),
            value: 300.0,
        },
    );
    update(&mut s, A::Undo);
    s.pending = Some(s.working.clone());
    s.dock_tab = model::DockTab::Effect;
    let mut h = Harness::new();
    h.settle(&mut s);
    h.open_all(&s, "Effect");
    let w = "Toolbar|Effect";
    // The effect picker: another effect by its label.
    let combo = h
        .in_window(w)
        .into_iter()
        .find(|x| x.role == Role::ComboBox)
        .unwrap();
    if combo.text.as_deref() != Some(model::effect_label(&s, "sparks").as_str()) {
        f.push(format!("the effect picker shows {:?}", combo.text));
    }
    let k = s.names.iter().position(|n| n == "vortex").unwrap();
    let out = choose(&mut h, &s, &combo, &model::effect_label(&s, "vortex"));
    if out != [A::SelectEffect(k)] {
        f.push(format!("picking vortex sent {out:?}"));
    }
    // The files: another one opens; the shown one and one that did not load send nothing.
    button(
        &mut h,
        &s,
        w,
        "vortex.effect.ron",
        &[A::Open("vortex.effect.ron".into())],
        &mut f,
    );
    let shown = model::effect_label(&s, "sparks");
    button(
        &mut h,
        &s,
        w,
        shown.split_once(" — ").unwrap().1,
        &[],
        &mut f,
    );
    button(
        &mut h,
        &s,
        w,
        "broken.effect.ron (did not load)",
        &[],
        &mut f,
    );
    button(&mut h, &s, w, "take the file", &[A::Reload], &mut f);
    button(&mut h, &s, w, "keep my edits", &[A::KeepEdits], &mut f);
    button(&mut h, &s, w, "save", &[A::Save], &mut f);
    button(&mut h, &s, w, "reload", &[A::Reload], &mut f);
    // Save as: the name typed, then the button.
    let name = h.get(w, Role::TextInput, "new name");
    h.focus(&s, &name);
    h.push(egui::Event::Text("sparks_b".into()));
    h.frame(&s);
    button(
        &mut h,
        &s,
        w,
        "save as",
        &[A::SaveAs("sparks_b".into())],
        &mut f,
    );
    for (label, a) in [
        ("restart", A::Restart),
        ("seed +", A::NextSeed),
        ("export", A::Export),
        ("load", A::Load(None)),
        ("revert", A::Revert),
        ("curves", A::ToggleCurveEditor),
        ("redo", A::Redo),
        ("pause", A::TogglePause),
        ("step", A::Step),
        ("motion: Still", A::NextMotion),
        ("Advanced", A::SetAdvanced(true)),
    ] {
        button(&mut h, &s, w, label, &[a], &mut f);
    }
    // The tab shown already sends nothing.
    button(&mut h, &s, w, "Simple", &[], &mut f);
    let undo = h.get(w, Role::Button, "undo");
    if !undo.disabled {
        f.push("undo is on without an undo step".into());
    }
    let docs = h.get(w, Role::CheckBox, "explain parameters");
    let out = h.click(&s, &docs);
    if out != [A::SetShowDocs(!s.show_docs)] {
        f.push(format!("explain parameters sent {out:?}"));
    }
    let slider = h.get(w, Role::Slider, "intensity");
    slide(&mut h, &s, &slider, 0.25, A::SetIntensity(0.25), &mut f);
    let slider = h.get(w, Role::Slider, "lod");
    slide(&mut h, &s, &slider, 0.5, A::SetLod(0.5), &mut f);
    for k in 0..bevy_simple_effects::simple_effects::MAX_PARAMS {
        let slider = h.get(w, Role::Slider, &format!("param{k}"));
        let v = 0.1 * (k + 1) as f64;
        slide(
            &mut h,
            &s,
            &slider,
            v,
            A::SetInput { k, value: v as f32 },
            &mut f,
        );
    }
    // The time scale: the drag value before "pause".
    let all = h.in_window(w);
    let pause = all.iter().position(|x| x.label == "pause").unwrap();
    let time = &all[pause - 1];
    assert_eq!(time.role, Role::SpinButton);
    if time.value != Some(f64::from(s.time_scale)) {
        f.push(format!("time × shows {:?}", time.value));
    }
    slide(&mut h, &s, time, 2.0, A::SetTimeScale(2.0), &mut f);
    assert!(f.is_empty(), "{f:#?}");
}

/// The toolbar's frame cap and scene and the dock's View tab (SFX-161): the effect's light, the
/// gizmos, the probe, the copies and the camera's render settings, each sending its setting with
/// the rest kept.
// spec: SFX-208, SFX-217
#[test]
fn the_view_tabs_sliders_keep_larger_values_from_ctl() {
    // Values ctl and the flags allow beyond the sliders' ranges (ambient to 100, lamp to 10,
    // body speed to 20): drawing the View tab sends nothing (egui's default clamping wrote the
    // slider's end back and marked it changed, every frame).
    let mut s = state("thruster_flame");
    s.dock_tab = model::DockTab::View;
    s.ambient = 50.0;
    s.lamp = 8.0;
    s.body.speed = 15.0;
    let mut h = Harness::new();
    h.settle(&mut s);
    h.open_all(&s, "View");
    for _ in 0..3 {
        let out = h.frame(&s);
        assert!(out.is_empty(), "the View tab sent {out:?} without input");
    }
    assert_eq!((s.ambient, s.lamp, s.body.speed), (50.0, 8.0, 15.0));
}

// spec: SFX-100, SFX-101
#[test]
fn view_window() {
    let mut f = Vec::new();
    let mut s = state("thruster_flame");
    s.dock_tab = model::DockTab::View;
    let mut h = Harness::new();
    h.settle(&mut s);
    h.open_all(&s, "View");
    let w = "Toolbar|View";
    for cap in FpsCap::ALL {
        let want: Vec<A> = if cap == s.fps {
            vec![]
        } else {
            vec![A::SetFps(cap)]
        };
        button(&mut h, &s, w, cap.name(), &want, &mut f);
    }
    button(&mut h, &s, w, "wire", &[], &mut f);
    button(&mut h, &s, w, "PBR", &[A::SetScene(SceneView::Pbr)], &mut f);
    let check = |h: &mut Harness, label: &str, want: A, f: &mut Vec<String>| {
        let c = h.get(w, Role::CheckBox, label);
        let out = h.click(&s, &c);
        if out != [want.clone()] {
            f.push(format!("`{label}` sent {out:?}, not {want:?}"));
        }
    };
    check(&mut h, "effect light", A::SetLight(!s.light), &mut f);
    check(
        &mut h,
        "light gizmos (G)",
        A::SetLightDebug(!s.light_debug),
        &mut f,
    );
    check(
        &mut h,
        "shape gizmos (J)",
        A::SetShapeDebug(!s.shape_debug),
        &mut f,
    );
    let probe = |edit: &dyn Fn(&mut simple_effects_editor::ProbeConfig)| {
        let mut p = s.probe;
        edit(&mut p);
        A::SetProbe(p)
    };
    check(&mut h, "reflection probe", probe(&|p| p.on = !p.on), &mut f);
    check(
        &mut h,
        "follow the flame",
        probe(&|p| p.follow = !p.follow),
        &mut f,
    );
    check(
        &mut h,
        "refresh on bursts",
        probe(&|p| p.refresh_on_burst = !p.refresh_on_burst),
        &mut f,
    );
    for r in [64u32, 256, 512] {
        button(
            &mut h,
            &s,
            w,
            &r.to_string(),
            &[probe(&|p| p.resolution = r)],
            &mut f,
        );
    }
    button(&mut h, &s, w, "128", &[], &mut f);
    let sl = |h: &Harness, label: &str| h.get(w, Role::Slider, label);
    let x = sl(&h, "light ×");
    slide(&mut h, &s, &x, 2.5, A::SetLightScale(2.5), &mut f);
    let x = sl(&h, "every n frames");
    slide(
        &mut h,
        &s,
        &x,
        2.0,
        probe(&|p| p.every_n_frames = 2),
        &mut f,
    );
    let x = sl(&h, "box size");
    slide(&mut h, &s, &x, 5.0, probe(&|p| p.extent = 5.0), &mut f);
    let x = sl(&h, "copies");
    slide(&mut h, &s, &x, 16.0, A::SetCopies(16), &mut f);
    // Near and far: the two drag values after "centre down plume" (off until it follows).
    let all = h.in_window(w);
    let plume = all
        .iter()
        .position(|x| x.label == "centre down plume")
        .unwrap();
    if !all[plume].disabled {
        f.push("centre down plume is on while the probe does not follow".into());
    }
    let near_far: Vec<Widget> = all[plume..]
        .iter()
        .filter(|x| x.role == Role::SpinButton && x.label.is_empty())
        .take(2)
        .cloned()
        .collect();
    if near_far[0].value != Some(f64::from(s.probe.near))
        || near_far[1].value != Some(f64::from(s.probe.far))
    {
        f.push(format!(
            "near/far show {:?} {:?}",
            near_far[0].value, near_far[1].value
        ));
    }
    slide(
        &mut h,
        &s,
        &near_far[0],
        0.25,
        probe(&|p| p.near = 0.25),
        &mut f,
    );
    slide(
        &mut h,
        &s,
        &near_far[1],
        50.0,
        probe(&|p| p.far = 50.0),
        &mut f,
    );
    let render = |edit: &dyn Fn(&mut simple_effects_editor::RenderConfig)| {
        let mut r = s.render.clone();
        edit(&mut r);
        A::SetRender(r)
    };
    check(&mut h, "bloom", render(&|r| r.bloom = !r.bloom), &mut f);
    for (label, v, edit) in [
        (
            "intensity",
            0.5,
            &(|r: &mut simple_effects_editor::RenderConfig| r.bloom_intensity = 0.5)
                as &dyn Fn(&mut _),
        ),
        (
            "threshold",
            1.0,
            &|r: &mut simple_effects_editor::RenderConfig| r.bloom_threshold = 1.0,
        ),
        (
            "softness",
            0.5,
            &|r: &mut simple_effects_editor::RenderConfig| r.bloom_threshold_softness = 0.5,
        ),
        (
            "exposure EV100",
            12.0,
            &|r: &mut simple_effects_editor::RenderConfig| r.exposure = 12.0,
        ),
    ] {
        let x = sl(&h, label);
        slide(&mut h, &s, &x, v, render(edit), &mut f);
    }
    button(&mut h, &s, w, "energy conserving", &[], &mut f);
    button(
        &mut h,
        &s,
        w,
        "additive",
        &[render(&|r| r.bloom_additive = true)],
        &mut f,
    );
    let tm = h.get(w, Role::ComboBox, "tonemapping");
    if tm.text.as_deref() != Some(TONEMAPS[s.render.tonemap]) {
        f.push(format!("tonemapping shows {:?}", tm.text));
    }
    let out = choose(&mut h, &s, &tm, "agx");
    let agx = TONEMAPS.iter().position(|t| *t == "agx").unwrap();
    if out != [render(&|r| r.tonemap = agx)] {
        f.push(format!("tonemapping agx sent {out:?}"));
    }
    let aa = h.get(w, Role::ComboBox, "anti-aliasing");
    if aa.text.as_deref() != Some(s.render.aa.name()) {
        f.push(format!("anti-aliasing shows {:?}", aa.text));
    }
    let out = choose(&mut h, &s, &aa, "fxaa");
    if out != [render(&|r| r.aa = Aa::Fxaa)] {
        f.push(format!("anti-aliasing fxaa sent {out:?}"));
    }
    // The background is sRGB: the picker shows it as it is and sends the sRGB value picked.
    let bg = h.get(w, Role::ColorWell, "background");
    let (out, shown) = pick_red(&mut h, &s, &bg, 128);
    for i in 0..3 {
        if (shown[i] / 255.0 - f64::from(s.render.background[i])).abs() > 1.0 / 255.0 {
            f.push(format!(
                "the background picker shows {shown:?}, it is {:?}",
                s.render.background
            ));
        }
    }
    match out.as_slice() {
        [A::SetRender(r)]
            if (r.background[0] - 128.0 / 255.0).abs() < 1e-3
                && (r.background[1] - s.render.background[1]).abs() < 2e-3
                && (r.background[2] - s.render.background[2]).abs() < 2e-3
                && simple_effects_editor::RenderConfig {
                    background: s.render.background,
                    ..r.clone()
                } == s.render => {}
        _ => f.push(format!("the background picker sent {out:?}")),
    }
    // With the probe following the flame its centre is on.
    s.probe.follow = true;
    h.frame(&s);
    let x = sl(&h, "centre down plume");
    let mut p = s.probe;
    p.along = 3.0;
    slide(&mut h, &s, &x, 3.0, A::SetProbe(p), &mut f);
    assert!(f.is_empty(), "{f:#?}");
}

/// The Curves window over `path` (inner curve `inner`, key `key` selected).
fn curves_at(effect: &str, path: &str, inner: usize, key: Option<usize>) -> (EditorState, Harness) {
    let mut s = state(effect);
    update(&mut s, A::SelectCurve(Some(path.into())));
    update(&mut s, A::SelectInner(inner));
    update(&mut s, A::SelectKey(key));
    let mut h = Harness::new();
    h.settle(&mut s);
    (s, h)
}

/// The Curves window's widgets of `role` whose text starts with `prefix`.
fn combo(h: &Harness, prefix: &str) -> Widget {
    h.in_window("Curves")
        .into_iter()
        .find(|w| {
            w.role == Role::ComboBox && w.text.as_deref().is_some_and(|t| t.starts_with(prefix))
        })
        .unwrap_or_else(|| panic!("no combo `{prefix}…`"))
}

/// The drag values of the Curves window in order.
fn spins(h: &Harness) -> Vec<Widget> {
    h.in_window("Curves")
        .into_iter()
        .filter(|w| w.role == Role::SpinButton)
        .collect()
}

fn expect(out: Vec<A>, want: &[A], what: &str, f: &mut Vec<String>) {
    if out != want {
        f.push(format!("{what} sent {out:?}, not {want:?}"));
    }
}

/// A curve of curves (thruster_flame's `core.color`, inner curve 1, key 1): the property, its
/// kind, the recolour tools, the inputs and blend, the inner curves, the loops and the table,
/// the keys' buttons, the key's numbers, interpolation and tangents, and the colour key.
// spec: SFX-100
#[test]
fn curve_window_curve_of_curves() {
    use bevy_simple_effects::simple_effects::{Interp, Loop, LoopSide, TangentPreset};
    let mut f = Vec::new();
    let path = "core.color";
    let (s, mut h) = curves_at("thruster_flame", path, 1, Some(1));
    let w = "Curves";
    let p = |q: &str| param::get(&s.working, q).unwrap();
    let prop = h.get(w, Role::ComboBox, "property");
    if prop.text.as_deref() != Some(path) {
        f.push(format!("the property picker shows {:?}", prop.text));
    }
    let out = choose(&mut h, &s, &prop, "core.size");
    expect(
        out,
        &[A::SelectCurve(Some("core.size".into()))],
        "picking core.size",
        &mut f,
    );
    button(&mut h, &s, w, "curve2", &[], &mut f);
    for (k, name) in [(0.0, "const"), (1.0, "curve")] {
        button(
            &mut h,
            &s,
            w,
            name,
            &[A::SetParam {
                path: format!("{path}.kind"),
                value: k,
            }],
            &mut f,
        );
    }
    // Recolour: the picked colour, every emitter's with the box.
    let well = h
        .in_window(w)
        .into_iter()
        .find(|x| x.role == Role::ColorWell)
        .unwrap();
    let (out, shown) = pick_red(&mut h, &s, &well, 64);
    expect(out, &[], "the recolour picker", &mut f);
    let all = h.get(w, Role::CheckBox, "all emitters");
    expect(h.click(&s, &all), &[], "all emitters", &mut f);
    match h
        .click(&s, &h.get(w, Role::Button, "recolour all keys"))
        .as_slice()
    {
        [
            A::RecolorCurve {
                path: q,
                rgb,
                all_emitters: true,
            },
        ] if q == path
            && (rgb[0] - linear(64)).abs() < 1e-4
            && (rgb[1] - linear(shown[1] as u8)).abs() < 1e-4 => {}
        out => f.push(format!("recolour all keys sent {out:?}")),
    }
    // The inputs and the blend.
    let inputs = param::INPUTS;
    for (which, current) in [
        ("outer", p(&format!("{path}.outer"))),
        ("inner", p(&format!("{path}.inner"))),
    ] {
        let c = combo(&h, &format!("{which}: "));
        if c.text.as_deref() != Some(format!("{which}: {}", inputs[current as usize]).as_str()) {
            f.push(format!("{which} shows {:?}", c.text));
        }
        let k = if current == 1.0 { 0 } else { 1 };
        let out = choose(&mut h, &s, &c, inputs[k]);
        expect(
            out,
            &[A::SetParam {
                path: format!("{path}.{which}"),
                value: k as f32,
            }],
            which,
            &mut f,
        );
    }
    let blend = combo(&h, "blend: ");
    let out = choose(&mut h, &s, &blend, "smooth");
    let smooth = param::BLEND_INTERPS
        .iter()
        .position(|n| *n == "smooth")
        .unwrap();
    expect(
        out,
        &[A::SetParam {
            path: format!("{path}.blend"),
            value: smooth as f32,
        }],
        "blend",
        &mut f,
    );
    // The inner curves: each selects itself; its outer key; add, remove; key 1 to all.
    let n = p(&format!("{path}.curves")) as usize;
    for k in 0..n {
        let b = h
            .in_window(w)
            .into_iter()
            .find(|x| x.role == Role::Button && x.label.starts_with(&format!("#{k} @ ")))
            .unwrap();
        expect(
            h.click(&s, &b),
            &[A::SelectInner(k)],
            &format!("inner #{k}"),
            &mut f,
        );
    }
    let at = spins(&h)
        .into_iter()
        .find(|x| x.value == Some(f64::from(p(&format!("{path}.curves[1].at")))))
        .expect("the selected inner curve's outer key");
    slide(&mut h, &s, &at, 0.7, A::MoveInnerCurve { at: 0.7 }, &mut f);
    let add = if n > 2 {
        (p(&format!("{path}.curves[1].at")) + p(&format!("{path}.curves[2].at"))) * 0.5
    } else {
        p(&format!("{path}.curves[1].at")) + 0.5 * (1.0 - 0.0)
    };
    button(
        &mut h,
        &s,
        w,
        "+ curve",
        &[A::AddInnerCurve { at: add }],
        &mut f,
    );
    button(&mut h, &s, w, "- curve", &[A::RemoveInnerCurve], &mut f);
    button(
        &mut h,
        &s,
        w,
        "key 1 to all inner curves",
        &[A::KeyToInnerCurves {
            path: path.into(),
            inner: 1,
            key: 1,
        }],
        &mut f,
    );
    // The loops and the table of inner curve 1.
    for (side, name) in [(LoopSide::Before, "before"), (LoopSide::After, "after")] {
        let c = combo(&h, &format!("{name}: "));
        let out = choose(&mut h, &s, &c, "repeat");
        let want = A::EditCurve {
            path: path.into(),
            inner: 1,
            edit: CurveEdit::Loop {
                side,
                mode: Loop::Repeat,
            },
        };
        expect(out, &[want], name, &mut f);
    }
    let bake_path = format!("{path}.curves[1].bake");
    let table = table_spin(&h);
    slide(
        &mut h,
        &s,
        &table,
        32.0,
        A::SetParam {
            path: bake_path,
            value: 32.0,
        },
        &mut f,
    );
    // The keys: add between keys 1 and 2, delete key 1.
    let t1 = p(&format!("{path}.curves[1].keys[1].t"));
    let t2 = param::get(&s.working, &format!("{path}.curves[1].keys[2].t"));
    let add_t = match t2 {
        Some(t2) => (t1 + t2) * 0.5,
        None => t1 + 0.1,
    };
    button(&mut h, &s, w, "+ key", &[A::AddKey { t: add_t }], &mut f);
    button(&mut h, &s, w, "delete", &[A::DeleteKey { key: 1 }], &mut f);
    // Key 1's time and components.
    let key = |c: &str| p(&format!("{path}.curves[1].keys[1].{c}"));
    let value: Vec<f32> = ["r", "g", "b", "a"]
        .iter()
        .map(|c| key(&format!("value.{c}")))
        .collect();
    let row: Vec<Widget> = spins(&h)
        .into_iter()
        .filter(|x| x.label == "key 1")
        .collect();
    assert_eq!(row.len(), 5, "key 1: t, r, g, b, a");
    if row[0].value != Some(f64::from(key("t"))) {
        f.push(format!("key 1's t shows {:?}", row[0].value));
    }
    slide(
        &mut h,
        &s,
        &row[0],
        0.5,
        A::MoveKey {
            key: 1,
            t: 0.5,
            value: value.clone(),
        },
        &mut f,
    );
    for c in 0..4 {
        if row[c + 1].value != Some(f64::from(value[c])) {
            f.push(format!(
                "key 1's component {c} shows {:?}",
                row[c + 1].value
            ));
        }
        let mut v = value.clone();
        v[c] = 0.25;
        slide(
            &mut h,
            &s,
            &row[c + 1],
            0.25,
            A::MoveKey {
                key: 1,
                t: key("t"),
                value: v,
            },
            &mut f,
        );
    }
    let names = param::INTERPS;
    let current = names[key("interp") as usize];
    let interp = h
        .in_window(w)
        .into_iter()
        .find(|x| x.role == Role::ComboBox && x.label == "key 1")
        .expect("key 1's interpolation");
    if interp
        .text
        .as_deref()
        .map(|t| t.replace(' ', "_").replace('é', "e"))
        != Some(current.to_string())
    {
        f.push(format!(
            "key 1's interpolation shows {:?}, is {current}",
            interp.text
        ));
    }
    let out = choose(&mut h, &s, &interp, "hermite");
    expect(
        out,
        &[A::SetInterp {
            key: 1,
            interp: Interp::Hermite,
        }],
        "interpolation",
        &mut f,
    );
    for (preset, name) in [
        (TangentPreset::Auto, "auto"),
        (TangentPreset::Flat, "flat"),
        (TangentPreset::Linear, "linear"),
        (TangentPreset::CatmullRom, "catmull-rom"),
    ] {
        let want = A::EditCurve {
            path: path.into(),
            inner: 1,
            edit: CurveEdit::Tangents {
                key: Some(1),
                preset,
            },
        };
        button(&mut h, &s, w, name, &[want], &mut f);
    }
    let want = A::EditCurve {
        path: path.into(),
        inner: 1,
        edit: CurveEdit::Tangents {
            key: None,
            preset: TangentPreset::Auto,
        },
    };
    button(&mut h, &s, w, "all auto", &[want], &mut f);
    // The colour key: its picker (linear RGB over the HDR multiplier), the multiplier, alpha.
    let scale = value[0].max(value[1]).max(value[2]).max(1.0);
    let rgb = [value[0] / scale, value[1] / scale, value[2] / scale];
    let wells: Vec<Widget> = h
        .in_window(w)
        .into_iter()
        .filter(|x| x.role == Role::ColorWell)
        .collect();
    let (out, _) = pick_red(&mut h, &s, &wells[1], 64);
    match out.as_slice() {
        [
            A::PickColor {
                key: 1,
                rgb: got,
                hdr,
                alpha,
            },
        ] if (got[0] - linear(64)).abs() < 1e-4
            && (got[1] - rgb[1]).abs() < 5e-3
            && (got[2] - rgb[2]).abs() < 5e-3
            && *hdr == scale
            && *alpha == value[3] => {}
        out => f.push(format!("the key's picker sent {out:?}")),
    }
    let hdr = spins(&h)
        .into_iter()
        .find(|x| x.label == "colour")
        .expect("the HDR multiplier");
    slide(
        &mut h,
        &s,
        &hdr,
        2.0,
        A::PickColor {
            key: 1,
            rgb,
            hdr: 2.0,
            alpha: value[3],
        },
        &mut f,
    );
    let alpha = h.get(w, Role::Slider, "alpha");
    slide(
        &mut h,
        &s,
        &alpha,
        0.3,
        A::PickColor {
            key: 1,
            rgb,
            hdr: scale,
            alpha: 0.3,
        },
        &mut f,
    );
    assert!(f.is_empty(), "{f:#?}");
}

/// The sampling table's drag value: the one after the loop modes.
fn table_spin(h: &Harness) -> Widget {
    let all = h.in_window("Curves");
    let after = all
        .iter()
        .position(|w| {
            w.role == Role::ComboBox && w.text.as_deref().is_some_and(|t| t.starts_with("after: "))
        })
        .unwrap();
    all[after..]
        .iter()
        .find(|w| w.role == Role::SpinButton)
        .cloned()
        .unwrap()
}

/// A curve (sparks' `sparks.size`) and two constants (muzzle_flash's light colour and flare
/// lifetime): the input, the table, the constants' components.
// spec: SFX-100
#[test]
fn curve_window_curve_and_constants() {
    let mut f = Vec::new();
    let (s, mut h) = curves_at("sparks", "sparks.size", 0, None);
    let c = combo(&h, "input: ");
    if c.text.as_deref() != Some("input: particle_age") {
        f.push(format!("the input shows {:?}", c.text));
    }
    let out = choose(&mut h, &s, &c, "intensity");
    expect(
        out,
        &[A::SetParam {
            path: "sparks.size.input".into(),
            value: 0.0,
        }],
        "input",
        &mut f,
    );
    let table = table_spin(&h);
    // One sample is no table: from none the step goes to 2.
    slide(
        &mut h,
        &s,
        &table,
        1.0,
        A::SetParam {
            path: "sparks.size.bake".into(),
            value: 2.0,
        },
        &mut f,
    );
    slide(
        &mut h,
        &s,
        &table,
        16.0,
        A::SetParam {
            path: "sparks.size.bake".into(),
            value: 16.0,
        },
        &mut f,
    );
    button(
        &mut h,
        &s,
        "Curves",
        "+ key",
        &[A::AddKey { t: 0.5 }],
        &mut f,
    );
    for (path, comps) in [
        ("lights[0].color", &["x", "y", "z"][..]),
        ("flare.lifetime", &[""][..]),
    ] {
        let (s, mut h) = curves_at("muzzle_flash", path, 0, None);
        let row: Vec<Widget> = spins(&h)
            .into_iter()
            .filter(|w| w.label == "constant")
            .collect();
        assert_eq!(row.len(), comps.len(), "{path}");
        for (w, c) in row.iter().zip(comps) {
            let q = if c.is_empty() {
                path.to_string()
            } else {
                format!("{path}.{c}")
            };
            if w.value.map(|x| x as f32) != param::get(&s.working, &q) {
                f.push(format!("{q} shows {:?}", w.value));
            }
            slide(
                &mut h,
                &s,
                w,
                0.5,
                A::SetParam {
                    path: q,
                    value: 0.5,
                },
                &mut f,
            );
        }
    }
    assert!(f.is_empty(), "{f:#?}");
}

/// The curve plot of `sparks.size` (keys (0, 0.03) and (1, 0.015), over a particle's age): a
/// click off the keys selects none, a double click adds a key where it is, a right click deletes
/// the key under it, a drag moves a key, and a drag of a Hermite key's handle sets its tangent.
// spec: SFX-100
#[test]
fn curve_window_plot() {
    use bevy_simple_effects::simple_effects::param::PropMut;
    use bevy_simple_effects::simple_effects::{Prop, TangentSide};
    use egui::PointerButton::{Primary, Secondary};
    let mut f = Vec::new();
    let path = "sparks.size";
    let (mut s, mut h) = curves_at("sparks", path, 0, None);
    let plot = h
        .in_window("Curves")
        .into_iter()
        .find(|w| w.role == Role::Unknown && (w.rect.height() - 214.0).abs() < 1.0)
        .expect("the plot");
    // The plot's mapping (the axis strip under it holds the time labels).
    let r = egui::Rect::from_min_max(
        plot.rect.min,
        egui::pos2(plot.rect.max.x, plot.rect.max.y - 14.0),
    );
    let (y0, y1) = (0.0 - 0.03 * 0.08, 0.03 + 0.03 * 0.08);
    let at = |t: f32, v: f32| {
        egui::pos2(
            r.left() + t * r.width(),
            r.bottom() - (v - y0) / (y1 - y0) * r.height(),
        )
    };
    let t_at = |x: f32| (x - r.left()) / r.width();
    let v_at = |y: f32| y0 + (r.bottom() - y) / r.height() * (y1 - y0);
    let click = |h: &mut Harness, s: &EditorState, p: egui::Pos2, b: egui::PointerButton| {
        let mut out = h.button(s, p, b, true);
        out.extend(h.button(s, p, b, false));
        out
    };
    // A click off the keys.
    let empty = at(0.25, y1 - 0.001);
    expect(
        click(&mut h, &s, empty, Primary),
        &[A::SelectKey(None), A::Commit],
        "a click off the keys",
        &mut f,
    );
    // A double click there adds a key at its time.
    let out = click(&mut h, &s, empty, Primary);
    match out.as_slice() {
        [A::SelectKey(None), A::AddKey { t }, A::Commit] if (t - t_at(empty.x)).abs() < 1e-4 => {}
        _ => f.push(format!("a double click sent {out:?}")),
    }
    for _ in 0..30 {
        h.frame(&s);
    }
    // A right click on key 1 deletes it.
    let out = click(&mut h, &s, at(1.0, 0.015), Secondary);
    expect(
        out,
        &[A::DeleteKey { key: 1 }, A::Commit],
        "a right click on key 1",
        &mut f,
    );
    // A drag of key 0: it is selected, then moved with the pointer.
    let from = at(0.0, 0.03);
    let to = at(0.3, 0.02);
    let mut out = h.button(&s, from, Primary, true);
    out.extend(h.move_to(&s, from + egui::vec2(20.0, 0.0)));
    if !out.contains(&A::SelectKey(Some(0))) {
        f.push(format!("starting a drag of key 0 sent {out:?}"));
    }
    update(&mut s, A::SelectKey(Some(0)));
    let out = h.move_to(&s, to);
    match out.as_slice() {
        [A::MoveKey { key: 0, t, value }]
            if (t - t_at(to.x)).abs() < 1e-4 && (value[0] - v_at(to.y)).abs() < 1e-5 => {}
        _ => f.push(format!("dragging key 0 to {to:?} sent {out:?}")),
    }
    let out = h.button(&s, to, Primary, false);
    expect(
        out,
        &[],
        "the drag's end (nothing merged in this state)",
        &mut f,
    );
    // A Hermite key 0: its out-handle dragged sets its tangent.
    update(
        &mut s,
        A::SetParam {
            path: format!("{path}.keys[0].interp"),
            value: 7.0,
        },
    );
    for _ in 0..3 {
        h.frame(&s);
    }
    let mut def = s.working.clone();
    let (dt, dv) = param::props_mut(&mut def)
        .into_iter()
        .find_map(|e| match (e.path == path, e.prop) {
            (true, PropMut::Scalar(Prop::Curve { curve, .. })) => curve.handle(0, TangentSide::Out),
            _ => None,
        })
        .expect("key 0's out-handle");
    let handle = at(dt, 0.03 + dv);
    let to = at(dt + 0.1, 0.025);
    h.button(&s, handle, Primary, true);
    h.move_to(&s, handle + egui::vec2(20.0, 0.0));
    let out = h.move_to(&s, to);
    match out.as_slice() {
        [
            A::EditCurve {
                path: q,
                inner: 0,
                edit:
                    CurveEdit::Tangent {
                        key: 0,
                        side: TangentSide::Out,
                        dt,
                        dv,
                    },
            },
        ] if q == path
            && (dt - (t_at(to.x) - 0.0)).abs() < 1e-4
            && (dv[0] - (v_at(to.y) - 0.03)).abs() < 1e-5 => {}
        _ => f.push(format!("dragging key 0's handle sent {out:?}")),
    }
    h.button(&s, to, Primary, false);
    assert!(f.is_empty(), "{f:#?}");
}

/// After an undo removes the selected inner curve, the curve editor shows the inner curve its
/// edits go to: a key's time edited there moves that curve's key.
// spec: SFX-100
#[test]
fn curve_window_after_an_undo_edits_the_inner_curve_it_shows() {
    let path = "core.color";
    let (mut s, mut h) = curves_at("thruster_flame", path, 1, None);
    let n = param::get(&s.working, &format!("{path}.curves")).unwrap() as usize;
    let last = param::get(&s.working, &format!("{path}.curves[{}].at", n - 1)).unwrap();
    update(&mut s, A::SelectInner(n - 1));
    model::try_update(&mut s, A::AddInnerCurve { at: last + 1.0 }).unwrap();
    assert_eq!(s.curve.inner, n);
    model::try_update(&mut s, A::Undo).unwrap();
    update(&mut s, A::SelectKey(Some(0)));
    h.frame(&s);
    h.frame(&s);
    let shown = h
        .in_window("Curves")
        .into_iter()
        .find(|w| w.role == Role::Button && w.label.starts_with(&format!("#{} @ ", n - 1)))
        .unwrap();
    let t = spins(&h)
        .into_iter()
        .find(|w| w.label == "key 0")
        .expect("key 0's time");
    let out = h.set_value(&s, &t, 0.05);
    let [a @ A::MoveKey { .. }] = out.as_slice() else {
        panic!("the key's time sent {out:?}");
    };
    let before = s.working.clone();
    model::try_update(&mut s, a.clone()).expect("the edit goes to the inner curve shown");
    let key = |d: &EffectDef| param::get(d, &format!("{path}.curves[{}].keys[0].t", n - 1));
    assert_ne!(key(&s.working), key(&before), "{shown:?}");
}

/// The sizes' sliders are logarithmic and nothing else's (SFX-111), in every preset.
// spec: SFX-111
#[test]
fn the_size_sliders_are_logarithmic() {
    for b in BUILTINS {
        let def = b.def().unwrap();
        for p in param::params(&def) {
            let size_value = matches!(p.kind, ParamKind::Float { .. })
                && (p.path.ends_with(".quick.size")
                    || p.label == "size"
                    || (p.label.starts_with("size.") && p.label.ends_with(".value")));
            assert_eq!(
                simple_effects_editor::ui::logarithmic(&p),
                size_value,
                "{}: {}",
                b.name,
                p.path
            );
        }
    }
}

// spec: SFX-138
#[test]
fn the_particles_window_lists_the_emitters_particles_and_steps() {
    use bevy_simple_effects::simple_effects::{EffectInstance, Inputs, glam::Affine3A};
    let mut s = state("thruster_flame");
    s.show_particles = true;
    let mut fx = EffectInstance::new(std::sync::Arc::new(s.working.clone()), 0);
    for _ in 0..30 {
        fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
    }
    let mut h = Harness::new();
    h.stats.batches = fx.batches().to_vec();
    h.settle(&mut s);
    let ws: Vec<Widget> = h
        .widgets()
        .into_iter()
        .filter(|w| w.path.iter().any(|p| p == "Particles"))
        .collect();
    let texts: Vec<String> = ws
        .iter()
        .flat_map(|w| [w.label.clone(), w.text.clone().unwrap_or_default()])
        .collect();
    let live = fx.batches()[0].count;
    assert!(
        texts.iter().any(|t| t.contains(&format!("{live} / "))),
        "the live count: {texts:?}"
    );
    assert!(texts.iter().any(|t| t == "speed"), "the columns: {texts:?}");
    let button = |label: &str| ws.iter().find(|w| w.label == label).cloned().unwrap();
    assert!(h.click(&s, &button("step")).contains(&A::Step));
    assert!(h.click(&s, &button("pause")).contains(&A::SetPaused(true)));
}

/// The widget of the toolbar showing `text` (a label's own text or its row's).
fn toolbar_shows(h: &Harness, text: &str) -> bool {
    h.in_window("Toolbar")
        .iter()
        .any(|w| w.label.contains(text) || w.text.as_deref().is_some_and(|t| t.contains(text)))
}

// spec: SFX-161
#[test]
fn the_dock_switches_tabs_the_toolbar_holds_its_numbers_and_the_view_is_what_is_left() {
    let mut s = state("thruster_flame");
    let mut h = Harness::new();
    h.stats.fps = 59.9;
    h.stats.frame_ms = 16.7;
    h.settle(&mut s);
    // The tabs: the shown one sends nothing, another its switch; its contents name the tab.
    for tab in model::DockTab::ALL {
        let want: Vec<A> = if tab == s.dock_tab {
            vec![]
        } else {
            vec![A::SetDockTab(tab)]
        };
        let out = h.click(&s, &h.get("Dock", Role::Button, tab.title()));
        assert_eq!(out, want, "{tab:?}");
        let mut t = state("thruster_flame");
        t.dock_tab = tab;
        let mut g = Harness::new();
        g.settle(&mut t);
        assert!(
            !g.in_window(tab.title()).is_empty(),
            "{tab:?} shows nothing"
        );
        for other in model::DockTab::ALL.into_iter().filter(|o| *o != tab) {
            assert!(
                g.in_window(other.title()).is_empty(),
                "{other:?} shown with {tab:?}"
            );
        }
    }
    // The FPS with the frame time beside it, held for half a second.
    assert!(toolbar_shows(&h, "59.9 fps") && toolbar_shows(&h, "16.70 ms"));
    h.stats.fps = 30.0;
    h.stats.frame_ms = 33.3;
    h.frame(&s);
    assert!(
        toolbar_shows(&h, "59.9 fps"),
        "taken again within STATS_EVERY"
    );
    for _ in 0..(STATS_EVERY * 60.0) as usize + 1 {
        h.frame(&s);
    }
    assert!(toolbar_shows(&h, "30.0 fps") && toolbar_shows(&h, "33.30 ms"));
    // The 3D view is what the toolbar and the dock leave.
    let free = h.scratch.free.expect("the panels leave the view a place");
    let save = h.get("Toolbar", Role::Button, "save");
    let tab = h.get("Dock", Role::Button, "Emitters");
    assert!(save.rect.max.y <= free.min.y, "{:?} {free:?}", save.rect);
    assert!(tab.rect.min.y >= free.max.y, "{:?} {free:?}", tab.rect);
    assert!(free.width() > 0.0 && free.height() > 0.0);
    // `ctl view dock_tab=…`.
    assert_eq!(
        plan_view(&s, &[("dock_tab".into(), json!("view"))]).unwrap(),
        [A::SetDockTab(model::DockTab::View)]
    );
    assert!(plan_view(&s, &[("dock_tab".into(), json!("side"))]).is_err());
}

// spec: SFX-162
#[test]
fn hovering_an_emitters_row_sends_its_index_once_and_leaving_the_rows_none() {
    let mut s = state("thruster_flame");
    let mut h = Harness::new();
    h.settle(&mut s);
    let glow = h.get("Emitters", Role::CheckBox, "glow");
    let out = h.move_to(&s, glow.rect.center());
    assert!(out.contains(&A::HoverEmitter(Some(1))), "{out:?}");
    update(&mut s, A::HoverEmitter(Some(1)));
    // Still over it: nothing more.
    let out = h.move_to(&s, glow.rect.center() + egui::vec2(1.0, 0.0));
    assert!(
        !out.iter().any(|a| matches!(a, A::HoverEmitter(_))),
        "{out:?}"
    );
    let core = h.get("Emitters", Role::CheckBox, "core");
    let out = h.move_to(&s, core.rect.center());
    assert!(out.contains(&A::HoverEmitter(Some(0))), "{out:?}");
    update(&mut s, A::HoverEmitter(Some(0)));
    // Off the rows, into the view.
    let free = h.scratch.free.unwrap();
    let out = h.move_to(&s, free.center());
    assert!(out.contains(&A::HoverEmitter(None)), "{out:?}");
    // A hover set over `ctl` stays while the pointer stays away from the rows.
    update(&mut s, A::HoverEmitter(Some(1)));
    let out = h.move_to(&s, free.center() + egui::vec2(3.0, 3.0));
    assert!(
        !out.iter().any(|a| matches!(a, A::HoverEmitter(_))),
        "{out:?}"
    );
}

// spec: SFX-161
#[test]
fn the_viewport_is_the_free_area_in_pixels_and_the_wheel_over_a_panel_is_theirs() {
    use bevy::math::UVec2;
    use simple_effects_editor::ui::{over_panels, viewport_for};
    let free = egui::Rect::from_min_max(egui::pos2(0.0, 40.5), egui::pos2(1280.0, 500.25));
    // At 2 pixels a point: rounded, in physical pixels.
    let v = viewport_for(Some(free), 2.0, UVec2::new(2560, 1440), true).unwrap();
    assert_eq!(v.physical_position, UVec2::new(0, 81));
    assert_eq!(v.physical_size, UVec2::new(2560, 1001 - 81));
    // Clamped to the window.
    let wide = egui::Rect::from_min_max(egui::pos2(-5.0, 10.0), egui::pos2(2000.0, 900.0));
    let v = viewport_for(Some(wide), 1.0, UVec2::new(1280, 720), true).unwrap();
    assert_eq!(
        (v.physical_position, v.physical_size),
        (UVec2::new(0, 10), UVec2::new(1280, 710))
    );
    // The whole window without panels, without their own camera (offscreen), or for nothing left.
    assert!(viewport_for(None, 1.0, UVec2::new(1280, 720), true).is_none());
    assert!(viewport_for(Some(free), 1.0, UVec2::new(1280, 720), false).is_none());
    let empty = egui::Rect::from_min_max(egui::pos2(10.0, 10.0), egui::pos2(10.0, 400.0));
    assert!(viewport_for(Some(empty), 1.0, UVec2::new(1280, 720), true).is_none());
    // The pointer outside the free area is the panels'; inside, or without panels, the view's.
    assert!(over_panels(Some(free), Some(egui::pos2(100.0, 20.0))));
    assert!(over_panels(Some(free), Some(egui::pos2(100.0, 700.0))));
    assert!(!over_panels(Some(free), Some(egui::pos2(100.0, 200.0))));
    assert!(!over_panels(None, Some(egui::pos2(100.0, 20.0))));
    assert!(!over_panels(Some(free), None));
}

// spec: SFX-230
#[test]
fn the_seek_slider_shows_the_time_since_the_start_without_the_prewarm() {
    let mut s = state("thruster_flame");
    s.dock_tab = model::DockTab::Effect;
    let mut h = Harness::new();
    // A prewarmed effect half a second after its start: five and a half seconds old.
    h.stats.age = 5.5;
    h.stats.elapsed = 0.5;
    h.settle(&mut s);
    let seek = h.get("Toolbar|Effect", Role::Slider, "seek");
    assert_eq!(seek.value, Some(0.5));
    // Dragging it seeks to the time dragged to.
    let out = h.set_value(&s, &seek, 2.0);
    assert_eq!(out, [A::Seek(2.0)]);
}

// spec: SFX-230
#[test]
fn the_curve_marker_reads_the_age_with_the_prewarm() {
    let mut s = state("thruster_flame");
    s.intensity = 0.25;
    let mut h = Harness::new();
    // A prewarmed effect half a second after its start: five and a half seconds old.
    h.stats.age = 5.5;
    h.stats.elapsed = 0.5;
    // The marker reads the age its curves read, not the time since the start.
    let live = simple_effects_editor::ui::live_values(&s, &h.stats);
    assert_eq!((live.age, live.intensity), (5.5, 0.25));
}

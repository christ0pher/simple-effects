//! The curve editor (shell): an egui painter widget over any property of the working
//! definition (`simple_effects::param::props_mut`). It only reads the core's state and sends
//! [`EditorAction`](crate::EditorAction)s: keys are dragged (time and value), added (double click, or `+ key`),
//! deleted (right click, or `delete`), edited numerically, and each key picks the interpolation
//! of the segment it starts. A curve of curves shows its inner curves with their outer keys
//! (added, removed, moved) and the blended curve at the live outer value. Colours get a gradient
//! strip and a colour picker (with an HDR multiplier) on the selected key. A marker shows the
//! live value. The core applies the edits with `Curve`'s own operations (SFX-025).

use crate::model::{Comps, CurveEdit, EditorAction as A, EditorState};
use bevy_egui::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use bevy_simple_effects::simple_effects::glam::{Vec3, Vec4};
use bevy_simple_effects::simple_effects::param::{self, PropMut, input_range};
use bevy_simple_effects::simple_effects::{
    Ctx, Curve, Curve2, EffectDef, Input, Interp, Loop, LoopSide, MAX_PARAMS, Prop, TangentPreset,
    TangentSide,
};

/// The height of the strip under the plot that holds the time axis's labels.
const AXIS_STRIP: f32 = 14.0;

/// The widget's own state between frames (presentation only): the component being dragged and
/// the value range frozen during the drag.
#[derive(Debug, Clone, Default)]
pub struct CurveView {
    drag: Option<usize>,
    /// A tangent handle being dragged: key, side, component (SFX-053).
    handle: Option<(usize, TangentSide, usize)>,
    frozen: Option<(f32, f32)>,
    /// The recolour picker's colour and whether it takes every emitter (SFX-068).
    recolor: Option<[f32; 3]>,
    recolor_all: bool,
}

/// The live values the marker shows.
#[derive(Debug, Clone, Copy)]
pub struct Live {
    pub intensity: f32,
    pub lod: f32,
    pub params: [f32; MAX_PARAMS],
    /// The edited instance's age in seconds.
    pub age: f32,
}

impl Live {
    fn ctx(&self) -> Ctx {
        Ctx {
            intensity: self.intensity,
            lod: self.lod,
            node_age: self.age,
            particle_age_norm: 0.0,
            particle_speed: 0.0,
            params: self.params,
            strip: 0.0,
        }
    }

    /// The input's live value: a particle's age is shown as a particle born each lifetime
    /// (`lifetime` of the property's emitter at the live inputs).
    fn value(&self, input: Input, lifetime: f32) -> f32 {
        match input {
            Input::Intensity => self.intensity,
            Input::Lod => self.lod,
            Input::NodeAge => self.age,
            Input::ParticleAgeNorm => {
                if lifetime > 0.0 {
                    (self.age / lifetime).fract()
                } else {
                    0.0
                }
            }
            Input::Param(k) => self.params.get(k as usize).copied().unwrap_or(0.0),
            Input::Speed | Input::Strip => 0.0,
        }
    }
}

/// A component's line colour.
trait Colors: Comps {
    const COLORS: &'static [Color32];
}

const SCALAR: &[Color32] = &[Color32::from_rgb(240, 200, 90)];
const XYZ: &[Color32] = &[
    Color32::from_rgb(235, 90, 90),
    Color32::from_rgb(110, 210, 110),
    Color32::from_rgb(100, 150, 240),
];
const RGBA: &[Color32] = &[
    Color32::from_rgb(235, 90, 90),
    Color32::from_rgb(110, 210, 110),
    Color32::from_rgb(100, 150, 240),
    Color32::from_rgb(220, 220, 220),
];

impl Colors for f32 {
    const COLORS: &'static [Color32] = SCALAR;
}

impl Colors for Vec3 {
    const COLORS: &'static [Color32] = XYZ;
}

impl Colors for Vec4 {
    const COLORS: &'static [Color32] = RGBA;
}

const INTERPS: [(Interp, &str); 9] = [
    (Interp::Step, "step"),
    (Interp::Linear, "linear"),
    (Interp::EaseIn, "ease in"),
    (Interp::EaseOut, "ease out"),
    (Interp::Smooth, "smooth"),
    (Interp::EaseByRise, "ease by rise"),
    (Interp::EaseByFall, "ease by fall"),
    (Interp::Hermite, "hermite"),
    (Interp::Bezier, "bézier"),
];

const LOOPS: [(Loop, &str); 5] = [
    (Loop::Clamp, "clamp"),
    (Loop::Repeat, "repeat"),
    (Loop::RepeatOffset, "repeat + offset"),
    (Loop::PingPong, "ping-pong"),
    (Loop::Extrapolate, "extrapolate"),
];

const PRESETS: [(TangentPreset, &str, &str); 4] = [
    (
        TangentPreset::Auto,
        "auto",
        "Catmull-Rom slopes that follow the neighbours",
    ),
    (TangentPreset::Flat, "flat", "both slopes 0"),
    (
        TangentPreset::Linear,
        "linear",
        "the slopes toward the neighbouring keys",
    ),
    (
        TangentPreset::CatmullRom,
        "catmull-rom",
        "the Catmull-Rom slopes, stored (they stay when keys move)",
    ),
];

/// Shows the editor of the core's selected property; the user's edits go into `out`.
pub fn show(
    ui: &mut egui::Ui,
    view: &mut CurveView,
    state: &EditorState,
    live: &Live,
    out: &mut Vec<A>,
) {
    let mut def = state.working.clone();
    let paths: Vec<String> = param::props_mut(&mut def)
        .into_iter()
        .map(|e| e.path)
        .collect();
    if paths.is_empty() {
        ui.label("this effect has no properties");
        return;
    }
    let path = match &state.curve.path {
        Some(p) if paths.contains(p) => p.clone(),
        _ => {
            let p = paths
                .iter()
                .find(|p| p.ends_with(".color"))
                .unwrap_or(&paths[0])
                .clone();
            out.push(A::SelectCurve(Some(p.clone())));
            p
        }
    };
    ui.horizontal(|ui| {
        ui.label("property");
        let mut pick = path.clone();
        egui::ComboBox::from_id_salt("curve_prop")
            .selected_text(&pick)
            .width(200.0)
            .show_ui(ui, |ui| {
                for p in &paths {
                    ui.selectable_value(&mut pick, p.clone(), p);
                }
            });
        if pick != path {
            out.push(A::SelectCurve(Some(pick)));
        }
        // The property's kind: constant, curve, curve of curves (param's conversions).
        let kind_path = format!("{path}.kind");
        if let Some(kind) = param::get(&def, &kind_path) {
            let mut k = kind as usize;
            for (i, name) in param::PROP_KINDS.iter().enumerate() {
                ui.selectable_value(&mut k, i, *name);
            }
            if k != kind as usize {
                out.push(A::SetParam {
                    path: kind_path,
                    value: k as f32,
                });
            }
        }
        if ui
            .add_enabled(state.can_undo(), egui::Button::new("undo"))
            .clicked()
        {
            out.push(A::Undo);
        }
        if ui
            .add_enabled(state.can_redo(), egui::Button::new("redo"))
            .clicked()
        {
            out.push(A::Redo);
        }
    });
    // SFX-068: recolour every key (every inner curve's; every emitter's with the box).
    if path.ends_with(".color") {
        ui.horizontal(|ui| {
            let mut rgb = view.recolor.unwrap_or([0.2, 1.0, 0.3]);
            egui::color_picker::color_edit_button_rgb(ui, &mut rgb);
            view.recolor = Some(rgb);
            ui.checkbox(&mut view.recolor_all, "all emitters");
            if ui
                .button("recolour all keys")
                .on_hover_text(
                    "Every key of this colour (every inner curve's) takes the picked colour's \
                     hue at its own peak (brightest channel), alpha kept; with `all emitters` every \
                     emitter's colour. An edit of the keys (undo reverts it); the Simple \
                     panel's colour does the same without touching them.",
                )
                .clicked()
            {
                out.push(A::RecolorCurve {
                    path: path.clone(),
                    rgb,
                    all_emitters: view.recolor_all,
                });
            }
        });
    }
    let lifetime = emitter_lifetime(&def, &path, live);
    let weights = crate::model::inner_weights(state, &path);
    let warning = crate::model::inner_warning(state);
    let Some(entry) = param::props_mut(&mut def)
        .into_iter()
        .find(|e| e.path == path)
    else {
        return;
    };
    let ctx = Ctxt {
        path: &path,
        ranges: entry.ranges,
        color: entry.color,
        live,
        lifetime,
        sel_inner: state.curve.inner,
        sel_key: state.curve.key,
        weights: weights.as_ref(),
        warning: warning.as_deref(),
    };
    match entry.prop {
        PropMut::Scalar(p) => prop(ui, view, &ctx, p, out),
        PropMut::Vec3(p) => prop(ui, view, &ctx, p, out),
        PropMut::Vec4(p) => prop(ui, view, &ctx, p, out),
    }
}

/// What one frame of the widget knows.
struct Ctxt<'a> {
    path: &'a str,
    ranges: &'static [(f32, f32)],
    color: bool,
    live: &'a Live,
    lifetime: f32,
    sel_inner: usize,
    sel_key: Option<usize>,
    /// The inner curves' weights at the live inputs (SFX-069).
    weights: Option<&'a crate::model::InnerWeights>,
    /// The selected inner curve has no weight now (SFX-069).
    warning: Option<&'a str>,
}

/// The lifetime of the emitter a property belongs to, at the live inputs.
fn emitter_lifetime(def: &EffectDef, path: &str, live: &Live) -> f32 {
    let name = path.split('.').next().unwrap_or("");
    def.emitters
        .iter()
        .find(|e| e.name == name)
        .map_or(1.0, |e| e.lifetime.eval(&live.ctx()))
}

/// A choice of input, sent as the parameter `path`.
fn input_combo(ui: &mut egui::Ui, label: &str, path: String, input: Input, out: &mut Vec<A>) {
    let names = param::INPUTS;
    let mut i = param::input_index(input);
    let before = i;
    egui::ComboBox::from_id_salt(format!("input_{label}"))
        .selected_text(format!("{label}: {}", names[i]))
        .show_ui(ui, |ui| {
            for (k, n) in names.iter().enumerate() {
                ui.selectable_value(&mut i, k, *n);
            }
        });
    if i != before {
        out.push(A::SetParam {
            path,
            value: i as f32,
        });
    }
}

fn prop<T: Colors>(
    ui: &mut egui::Ui,
    view: &mut CurveView,
    c: &Ctxt<'_>,
    p: &Prop<T>,
    out: &mut Vec<A>,
) {
    match p {
        Prop::Const(v) => {
            ui.horizontal(|ui| {
                ui.label("constant");
                for (i, name) in T::NAMES.iter().enumerate() {
                    let mut x = v.get(i);
                    if ui
                        .add(
                            egui::DragValue::new(&mut x)
                                .speed(0.01)
                                .prefix(format!("{name} ")),
                        )
                        .changed()
                    {
                        let path = if T::NAMES.len() == 1 {
                            c.path.to_string()
                        } else {
                            format!("{}.{name}", c.path)
                        };
                        out.push(A::SetParam { path, value: x });
                    }
                }
            });
            ui.label("Pick `curve` or `curve2` above to animate it.");
        }
        Prop::Curve { input, curve } => {
            input_combo(ui, "input", format!("{}.input", c.path), *input, out);
            let x_live = c.live.value(*input, c.lifetime);
            curve_widget(ui, view, c, curve, 0, *input, Some(x_live), &[], None, out);
        }
        Prop::Curve2 {
            outer,
            inner,
            curves,
        } => {
            ui.horizontal(|ui| {
                input_combo(ui, "outer", format!("{}.outer", c.path), *outer, out);
                input_combo(ui, "inner", format!("{}.inner", c.path), *inner, out);
                // SFX-054: how the inner curves blend.
                let names = param::BLEND_INTERPS;
                let current = param::interp_index(curves.blend()).min(names.len() - 1);
                let mut b = current;
                egui::ComboBox::from_id_salt("curve2_blend")
                    .selected_text(format!("blend: {}", names[b]))
                    .show_ui(ui, |ui| {
                        for (k, name) in names.iter().enumerate() {
                            ui.selectable_value(&mut b, k, *name);
                        }
                    });
                if b != current {
                    out.push(A::SetParam {
                        path: format!("{}.blend", c.path),
                        value: b as f32,
                    });
                }
                // SFX-160: the outer value's loops.
                let (before, after) = curves.outer_loops();
                for (name, label, mode) in [
                    ("outer_before", "outer before", before),
                    ("outer_after", "outer after", after),
                ] {
                    let names = param::OUTER_LOOPS;
                    let current = param::outer_loop_index(mode);
                    let mut m = current;
                    egui::ComboBox::from_id_salt(format!("curve2_{name}"))
                        .selected_text(format!("{label}: {}", names[m]))
                        .show_ui(ui, |ui| {
                            for (k, n) in names.iter().enumerate() {
                                ui.selectable_value(&mut m, k, *n);
                            }
                        });
                    if m != current {
                        out.push(A::SetParam {
                            path: format!("{}.{name}", c.path),
                            value: m as f32,
                        });
                    }
                }
            });
            let o = c.live.value(*outer, c.lifetime);
            let j = c.sel_inner.min(curves.curves().len() - 1);
            outer_keys(ui, curves, j, *outer, o, c.weights, out);
            if let Some(w) = c.warning {
                ui.label(egui::RichText::new(format!("⚠ {w}")).color(Color32::YELLOW));
            }
            if let Some(k) = c.sel_key.filter(|k| *k < curves.curves()[j].1.keys().len())
                && curves.curves().len() > 1
                && ui
                    .button(format!("key {k} to all inner curves"))
                    .on_hover_text(
                        "Puts this key's value on every other inner curve: on their key at the \
                         same time, or a new key there (SFX-068).",
                    )
                    .clicked()
            {
                out.push(A::KeyToInnerCurves {
                    path: c.path.to_string(),
                    inner: j,
                    key: k,
                });
            }
            let others: Vec<Curve<T>> = curves
                .curves()
                .iter()
                .enumerate()
                .filter(|(k, _)| *k != j)
                .map(|(_, c)| c.1.clone())
                .collect();
            let x_live = c.live.value(*inner, c.lifetime);
            curve_widget(
                ui,
                view,
                c,
                &curves.curves()[j].1,
                j,
                *inner,
                Some(x_live),
                &others,
                Some((curves, o)),
                out,
            );
        }
    }
}

/// The outer keys of a curve of curves: one button per inner curve (select), its key, add and
/// remove.
fn outer_keys<T: Colors>(
    ui: &mut egui::Ui,
    curves: &Curve2<T>,
    j: usize,
    outer: Input,
    live_outer: f32,
    weights: Option<&crate::model::InnerWeights>,
    out: &mut Vec<A>,
) {
    ui.horizontal_wrapped(|ui| {
        let name = crate::model::input_name(outer);
        ui.label(format!("inner curves ({name} now {live_outer:.2}):"));
        for (k, (at, _)) in curves.curves().iter().enumerate() {
            // SFX-069: each inner curve's weight at the live outer value.
            let w = weights.and_then(|w| w.curves.get(k)).map(|c| c.1);
            let text = match w {
                Some(w) => format!("#{k} @ {at:.2}, weight {w:.2}"),
                None => format!("#{k} @ {at:.2}"),
            };
            let label = if w == Some(0.0) {
                egui::RichText::new(text).weak()
            } else {
                egui::RichText::new(text)
            };
            if ui
                .selectable_label(j == k, label)
                .on_hover_text(format!(
                    "Inner curve {k} at {name} {at:.2}; its share of the value at {name} \
                     {:.2} now: {}",
                    weights.map_or(live_outer, |w| w.live),
                    w.map_or("?".into(), |w| format!("{w:.2}"))
                ))
                .clicked()
            {
                out.push(A::SelectInner(k));
            }
        }
        let mut at = curves.curves()[j].0;
        if ui
            .add(egui::DragValue::new(&mut at).speed(0.01).prefix("at "))
            .changed()
        {
            out.push(A::MoveInnerCurve { at });
        }
        if ui.button("+ curve").clicked() {
            let (lo, hi) = input_range(outer);
            let cur = curves.curves()[j].0;
            let at = match curves.curves().get(j + 1) {
                Some(next) => (cur + next.0) * 0.5,
                None => cur + (hi - lo) * 0.5,
            };
            out.push(A::AddInnerCurve { at });
        }
        if ui
            .add_enabled(curves.curves().len() > 1, egui::Button::new("- curve"))
            .clicked()
        {
            out.push(A::RemoveInnerCurve);
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn curve_widget<T: Colors>(
    ui: &mut egui::Ui,
    view: &mut CurveView,
    c: &Ctxt<'_>,
    curve: &Curve<T>,
    inner: usize,
    input: Input,
    x_live: Option<f32>,
    others: &[Curve<T>],
    blended: Option<(&Curve2<T>, f32)>,
    out: &mut Vec<A>,
) {
    let n = T::NAMES.len();
    let sel = c.sel_key.filter(|k| *k < curve.keys().len());
    // The x range: the input's, grown to the keys.
    let (mut x0, mut x1) = input_range(input);
    for k in curve.keys() {
        x0 = x0.min(k.t);
        x1 = x1.max(k.t);
    }
    if x1 - x0 < 1e-6 {
        x1 = x0 + 1.0;
    }
    // SFX-052: a looping side shows one more span of the keys, drawn fainter.
    let (k0, kl) = (curve.keys()[0].t, curve.keys()[curve.keys().len() - 1].t);
    let key_span = (kl - k0).max((x1 - x0) * 0.25);
    if curve.before() != Loop::Clamp {
        x0 = x0.min(k0 - key_span);
    }
    if curve.after() != Loop::Clamp {
        x1 = x1.max(kl + key_span);
    }
    // The y range: the keys' and the drawn curve's (all curves shown), from the suggested
    // floor; frozen while dragging.
    let (y0, y1) = view.frozen.unwrap_or_else(|| {
        let mut lo = c.ranges[0].0;
        let mut hi = f32::NEG_INFINITY;
        let mut grow = |cv: &Curve<T>| {
            for k in cv.keys() {
                for i in 0..n {
                    let v = k.value.get(i);
                    if v.is_finite() {
                        lo = lo.min(v);
                        hi = hi.max(v);
                    }
                }
            }
        };
        grow(curve);
        others.iter().for_each(&mut grow);
        for s in 0..=64 {
            let v = curve.eval(x0 + (x1 - x0) * s as f32 / 64.0);
            for i in 0..n {
                let v = v.get(i);
                if v.is_finite() {
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
        }
        if !hi.is_finite() || hi - lo < 1e-3 {
            hi = lo + 1.0;
        }
        let pad = (hi - lo) * 0.08;
        (lo - pad, hi + pad)
    });

    let width = ui.available_width().max(200.0);
    // The plot, and a strip under it for the time axis's labels (so they never sit on the value
    // labels at the plot's corners).
    let (response, painter) = ui.allocate_painter(Vec2::new(width, 214.0), Sense::click_and_drag());
    let rect = Rect::from_min_max(
        response.rect.min,
        Pos2::new(response.rect.max.x, response.rect.max.y - AXIS_STRIP),
    );
    let to_screen = |t: f32, v: f32| -> Pos2 {
        Pos2::new(
            rect.left() + (t - x0) / (x1 - x0) * rect.width(),
            rect.bottom() - (v - y0) / (y1 - y0) * rect.height(),
        )
    };
    let from_screen = |p: Pos2| -> (f32, f32) {
        (
            x0 + (p.x - rect.left()) / rect.width() * (x1 - x0),
            y0 + (rect.bottom() - p.y) / rect.height() * (y1 - y0),
        )
    };
    painter.rect_filled(rect, 4.0, Color32::from_rgb(22, 24, 30));
    for q in 0..=4 {
        let t = x0 + (x1 - x0) * q as f32 / 4.0;
        let a = to_screen(t, y0);
        painter.line_segment(
            [a, to_screen(t, y1)],
            Stroke::new(1.0, Color32::from_gray(45)),
        );
        painter.text(
            Pos2::new(
                if q == 4 { a.x - 2.0 } else { a.x + 2.0 },
                rect.bottom() + 1.0,
            ),
            if q == 4 {
                egui::Align2::RIGHT_TOP
            } else {
                egui::Align2::LEFT_TOP
            },
            format!("{t:.2}"),
            egui::FontId::monospace(10.0),
            Color32::from_gray(120),
        );
    }
    if y0 < 0.0 && y1 > 0.0 {
        painter.line_segment(
            [to_screen(x0, 0.0), to_screen(x1, 0.0)],
            Stroke::new(1.0, Color32::from_gray(70)),
        );
    }
    for (v, top) in [(y1, true), (y0, false)] {
        painter.text(
            if top {
                rect.left_top() + Vec2::new(2.0, 2.0)
            } else {
                rect.left_bottom() + Vec2::new(2.0, -2.0)
            },
            if top {
                egui::Align2::LEFT_TOP
            } else {
                egui::Align2::LEFT_BOTTOM
            },
            format!("{v:.2}"),
            egui::FontId::monospace(10.0),
            Color32::from_gray(120),
        );
    }
    let samples = 120;
    let line = |f: &dyn Fn(f32) -> T, i: usize, stroke: Stroke| {
        let pts: Vec<Pos2> = (0..=samples)
            .map(|s| {
                let t = x0 + (x1 - x0) * s as f32 / samples as f32;
                to_screen(t, f(t).get(i))
            })
            .collect();
        painter.add(Shape::line(pts, stroke));
    };
    for other in others {
        for i in 0..n {
            line(
                &|t| other.eval(t),
                i,
                Stroke::new(1.0, T::COLORS[i].gamma_multiply(0.3)),
            );
        }
    }
    if let Some((c2, o)) = blended {
        for i in 0..n {
            line(
                &|t| c2.eval(o, t),
                i,
                Stroke::new(1.0, Color32::WHITE.gamma_multiply(0.45)),
            );
        }
    }
    // The curve: solid over its keys, fainter where a loop mode draws it.
    for i in 0..n {
        line(
            &|t| curve.eval(t),
            i,
            Stroke::new(1.0, T::COLORS[i].gamma_multiply(0.45)),
        );
        let inside: Vec<Pos2> = (0..=samples)
            .map(|s| k0 + (kl - k0) * s as f32 / samples as f32)
            .map(|t| to_screen(t, curve.eval(t).get(i)))
            .collect();
        painter.add(Shape::line(inside, Stroke::new(2.0, T::COLORS[i])));
    }
    for (x, show) in [
        (k0, curve.before() != Loop::Clamp),
        (kl, curve.after() != Loop::Clamp),
    ] {
        if show {
            painter.line_segment(
                [to_screen(x, y0), to_screen(x, y1)],
                Stroke::new(1.0, Color32::from_rgb(90, 110, 150)),
            );
        }
    }
    // The live marker: the input's value and the (blended) curve's values there.
    if let Some(x) = x_live {
        let xs = x.clamp(x0, x1);
        let marker = Color32::from_rgb(255, 120, 200);
        painter.line_segment(
            [to_screen(xs, y0), to_screen(xs, y1)],
            Stroke::new(1.0, marker),
        );
        let v = match blended {
            Some((c2, o)) => c2.eval(o, xs),
            None => curve.eval(xs),
        };
        for i in 0..n {
            painter.circle_filled(to_screen(xs, v.get(i)), 3.5, marker);
        }
        painter.text(
            rect.right_top() + Vec2::new(-4.0, 4.0),
            egui::Align2::RIGHT_TOP,
            format!(
                "live {xs:.2}: {}",
                (0..n)
                    .map(|i| format!("{:.3}", v.get(i)))
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
            egui::FontId::monospace(11.0),
            Color32::from_rgb(255, 160, 220),
        );
    }
    // Tangent handles (SFX-053): the out-handle of a key starting a Hermite or Bézier segment,
    // the in-handle of a key ending one.
    // A drag takes what was under the press: egui starts it only once the pointer has moved past
    // its click distance, by then as far from the key as a key's reach.
    let pointer = if response.drag_started() {
        ui.input(|i| i.pointer.press_origin())
            .or(response.interact_pointer_pos())
    } else {
        response.hover_pos().or(response.interact_pointer_pos())
    };
    let mut hovered_handle = None;
    let cubic = |k: usize| {
        curve
            .keys()
            .get(k)
            .is_some_and(|key| matches!(key.interp, Interp::Hermite | Interp::Bezier))
    };
    for (k, key) in curve.keys().iter().enumerate() {
        for side in [TangentSide::In, TangentSide::Out] {
            let shown = match side {
                TangentSide::In => k > 0 && cubic(k - 1),
                TangentSide::Out => cubic(k),
            };
            let Some((dt, dv)) = shown.then(|| curve.handle(k, side)).flatten() else {
                continue;
            };
            for i in 0..n {
                let a = to_screen(key.t, key.value.get(i));
                let b = to_screen(key.t + dt, key.value.get(i) + dv.get(i));
                let selected = sel == Some(k);
                let color = if selected {
                    Color32::WHITE
                } else {
                    T::COLORS[i].gamma_multiply(0.7)
                };
                painter.line_segment([a, b], Stroke::new(1.0, color));
                painter.rect_filled(Rect::from_center_size(b, Vec2::splat(7.0)), 1.0, color);
                if let Some(m) = pointer
                    && m.distance(b) < 7.0
                {
                    hovered_handle = Some((k, side, i));
                }
            }
        }
    }
    // Key handles.
    let mut hovered = None;
    for (k, key) in curve.keys().iter().enumerate() {
        for i in 0..n {
            let p = to_screen(key.t, key.value.get(i));
            let selected = sel == Some(k);
            if let Some(m) = pointer
                && m.distance(p) < 7.0
            {
                hovered = Some((k, i));
            }
            painter.circle(
                p,
                if selected { 5.5 } else { 4.0 },
                T::COLORS[i],
                Stroke::new(
                    if selected { 2.0 } else { 1.0 },
                    if selected {
                        Color32::WHITE
                    } else {
                        Color32::BLACK
                    },
                ),
            );
        }
    }
    if response.drag_started()
        && let Some((k, side, i)) = hovered_handle
    {
        view.handle = Some((k, side, i));
        view.frozen = Some((y0, y1));
        out.push(A::SelectKey(Some(k)));
    } else if response.drag_started()
        && let Some((k, i)) = hovered
    {
        view.drag = Some(i);
        view.frozen = Some((y0, y1));
        out.push(A::SelectKey(Some(k)));
    }
    if response.dragged()
        && let (Some((k, side, i)), Some(m)) = (view.handle, response.interact_pointer_pos())
        && let Some(key) = curve.keys().get(k)
    {
        // The handle at the pointer: its time offset kept on its side of the key, the other
        // components' slopes kept.
        let (t, v) = from_screen(m);
        let min = (x1 - x0) * 1e-3;
        let dt = match side {
            TangentSide::In => (t - key.t).min(-min),
            TangentSide::Out => (t - key.t).max(min),
        };
        let tangents = curve.tangents(k);
        let slope = match side {
            TangentSide::In => tangents.in_slope,
            TangentSide::Out => tangents.out_slope,
        };
        let dv: Vec<f32> = (0..n)
            .map(|c| {
                if c == i {
                    v - key.value.get(c)
                } else {
                    slope.get(c) * dt
                }
            })
            .collect();
        out.push(A::EditCurve {
            path: c.path.to_string(),
            inner,
            edit: CurveEdit::Tangent {
                key: k,
                side,
                dt,
                dv,
            },
        });
    }
    // Not on the drag's first frame: `sel` is still the key selected before it (the core takes
    // the `SelectKey` above next frame), and moving it would drop that key at the pointer.
    if response.dragged()
        && !response.drag_started()
        && view.handle.is_none()
        && let (Some(i), Some(k), Some(m)) = (view.drag, sel, response.interact_pointer_pos())
    {
        let (t, v) = from_screen(m);
        let mut value: Vec<f32> = (0..n).map(|c| curve.keys()[k].value.get(c)).collect();
        value[i] = v;
        out.push(A::MoveKey { key: k, t, value });
    }
    if response.drag_stopped() {
        view.drag = None;
        view.handle = None;
        view.frozen = None;
    }
    if response.clicked() {
        out.push(A::SelectKey(hovered.map(|(k, _)| k)));
    }
    if response.secondary_clicked()
        && let Some((k, _)) = hovered
    {
        out.push(A::DeleteKey { key: k });
    }
    if response.double_clicked()
        && hovered.is_none()
        && hovered_handle.is_none()
        && let Some(m) = response.interact_pointer_pos()
    {
        out.push(A::AddKey {
            t: from_screen(m).0,
        });
    }
    if c.color && n == 4 {
        gradient(ui, curve, x0, x1);
    }
    ui.label(
        egui::RichText::new(
            "drag a key: time and value · drag a square: its tangent · double-click: add · \
             right-click a key: delete",
        )
        .small()
        .weak(),
    );
    // SFX-052, SFX-055: the loop modes and the sampling table.
    ui.horizontal_wrapped(|ui| {
        for (side, label) in [(LoopSide::Before, "before"), (LoopSide::After, "after")] {
            let mut mode = curve.loop_mode(side);
            egui::ComboBox::from_id_salt(format!("loop_{label}"))
                .selected_text(format!(
                    "{label}: {}",
                    LOOPS.iter().find(|l| l.0 == mode).map_or("?", |l| l.1)
                ))
                .show_ui(ui, |ui| {
                    for (l, name) in LOOPS {
                        ui.selectable_value(&mut mode, l, name);
                    }
                })
                .response
                .on_hover_text(
                    "What the curve does outside its keys: hold, repeat, repeat shifted by \
                     the rise, mirror back and forth, or go on along the end slope.",
                );
            if mode != curve.loop_mode(side) {
                out.push(A::EditCurve {
                    path: c.path.to_string(),
                    inner,
                    edit: CurveEdit::Loop { side, mode },
                });
            }
        }
        let before = curve.bake();
        let mut bake = before;
        let bake_path = if blended.is_some() {
            format!("{}.curves[{inner}].bake", c.path)
        } else {
            format!("{}.bake", c.path)
        };
        if ui
            .add(
                egui::DragValue::new(&mut bake)
                    .range(0..=bevy_simple_effects::simple_effects::MAX_BAKE)
                    .prefix("table "),
            )
            .on_hover_text(
                "Samples of a lookup table the curve is read from (0: none); cheaper per \
                 particle at a small error.",
            )
            .changed()
        {
            // One sample is no table: a step from none goes to 2, from 2 to none.
            if bake == 1 {
                bake = if before == 0 { 2 } else { 0 };
            }
            out.push(A::SetParam {
                path: bake_path,
                value: bake as f32,
            });
        }
        if curve.is_baked() {
            ui.label(
                egui::RichText::new(format!("max error {:.2e}", curve.table_max_error(512)))
                    .small(),
            );
        }
    });
    ui.horizontal(|ui| {
        if ui.button("+ key").clicked() {
            let t = match sel {
                Some(k) if k + 1 < curve.keys().len() => {
                    (curve.keys()[k].t + curve.keys()[k + 1].t) * 0.5
                }
                Some(k) => curve.keys()[k].t + (x1 - x0) * 0.1,
                None => (x0 + x1) * 0.5,
            };
            out.push(A::AddKey { t });
        }
        if let Some(k) = sel
            && ui
                .add_enabled(curve.keys().len() > 1, egui::Button::new("delete"))
                .clicked()
        {
            out.push(A::DeleteKey { key: k });
        }
        ui.label(format!("{} keys", curve.keys().len()));
    });
    let Some(k) = sel else {
        return;
    };
    let key = curve.keys()[k];
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("key {k}"));
        let mut t = key.t;
        let mut value: Vec<f32> = (0..n).map(|i| key.value.get(i)).collect();
        let mut edited = ui
            .add(egui::DragValue::new(&mut t).speed(0.005).prefix("t "))
            .changed();
        for (i, x) in value.iter_mut().enumerate() {
            edited |= ui
                .add(
                    egui::DragValue::new(x)
                        .speed(0.01)
                        .prefix(format!("{} ", T::NAMES[i])),
                )
                .changed();
        }
        if edited {
            out.push(A::MoveKey { key: k, t, value });
        }
        let mut interp = key.interp;
        egui::ComboBox::from_id_salt("key_interp")
            .selected_text(INTERPS.iter().find(|i| i.0 == interp).map_or("?", |i| i.1))
            .show_ui(ui, |ui| {
                for (i, name) in INTERPS {
                    ui.selectable_value(&mut interp, i, name);
                }
            });
        if interp != key.interp {
            out.push(A::SetInterp { key: k, interp });
        }
    });
    // SFX-053: the key's tangents.
    ui.horizontal_wrapped(|ui| {
        let t = curve.tangents(k);
        ui.label(format!(
            "tangents {}: in {} · out {}",
            if key.tangents.is_some() {
                "explicit"
            } else {
                "auto"
            },
            (0..n)
                .map(|i| format!("{:.2}", t.in_slope.get(i)))
                .collect::<Vec<_>>()
                .join(" "),
            (0..n)
                .map(|i| format!("{:.2}", t.out_slope.get(i)))
                .collect::<Vec<_>>()
                .join(" "),
        ));
        for (preset, name, hint) in PRESETS {
            if ui.small_button(name).on_hover_text(hint).clicked() {
                out.push(A::EditCurve {
                    path: c.path.to_string(),
                    inner,
                    edit: CurveEdit::Tangents {
                        key: Some(k),
                        preset,
                    },
                });
            }
        }
        if ui
            .small_button("all auto")
            .on_hover_text("every key's tangents automatic")
            .clicked()
        {
            out.push(A::EditCurve {
                path: c.path.to_string(),
                inner,
                edit: CurveEdit::Tangents {
                    key: None,
                    preset: TangentPreset::Auto,
                },
            });
        }
    });
    if c.color && n == 4 {
        color_key(
            ui,
            k,
            [
                key.value.get(0),
                key.value.get(1),
                key.value.get(2),
                key.value.get(3),
            ],
            out,
        );
    }
}

/// A colour picker for a linear HDR colour key: the colour in `0..=1` times an HDR multiplier
/// (the largest channel above 1), and the alpha.
fn color_key(ui: &mut egui::Ui, key: usize, c: [f32; 4], out: &mut Vec<A>) {
    ui.horizontal(|ui| {
        let scale = c[0].max(c[1]).max(c[2]).max(1.0);
        let mut rgb = [c[0] / scale, c[1] / scale, c[2] / scale];
        let mut hdr = scale;
        let mut alpha = c[3];
        ui.label("colour");
        // Only an edit takes the picker's colour: its round trip is not exact, and an HDR or
        // alpha edit would move the colour with it.
        let mut picked = rgb;
        let mut changed = egui::color_picker::color_edit_button_rgb(ui, &mut picked).changed();
        if changed {
            rgb = picked;
        }
        changed |= ui
            .add(
                egui::DragValue::new(&mut hdr)
                    .range(1.0..=64.0)
                    .speed(0.02)
                    .prefix("HDR ×"),
            )
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut alpha, 0.0..=1.0).text("alpha"))
            .changed();
        if changed {
            out.push(A::PickColor {
                key,
                rgb,
                hdr,
                alpha,
            });
        }
    });
}

/// The colour over the curve: each slice the colour (clamped) over a dark checker, blended by
/// its alpha.
fn gradient<T: Colors>(ui: &mut egui::Ui, curve: &Curve<T>, x0: f32, x1: f32) {
    let width = ui.available_width().max(200.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let slices = 96;
    for s in 0..slices {
        let a = s as f32 / slices as f32;
        let b = (s + 1) as f32 / slices as f32;
        let v = curve.eval(x0 + (x1 - x0) * (a + b) * 0.5);
        let alpha = v.get(3).clamp(0.0, 1.0);
        let checker = if (s / 4) % 2 == 0 { 0.03 } else { 0.08 };
        let mix = |c: f32| -> u8 {
            let lin = c.clamp(0.0, 1.0) * alpha + checker * (1.0 - alpha);
            (linear_to_srgb(lin) * 255.0).round() as u8
        };
        let r = Rect::from_min_max(
            Pos2::new(rect.left() + a * rect.width(), rect.top()),
            Pos2::new(rect.left() + b * rect.width() + 0.5, rect.bottom()),
        );
        painter.rect_filled(
            r,
            0.0,
            Color32::from_rgb(mix(v.get(0)), mix(v.get(1)), mix(v.get(2))),
        );
    }
}

fn linear_to_srgb(x: f32) -> f32 {
    if x <= 0.003_130_8 {
        x * 12.92
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

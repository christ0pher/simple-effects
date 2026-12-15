//! The egui panels and windows (shell): they read the core's state and send [`EditorAction`](crate::EditorAction)s,
//! nothing else (SFX-161). The `Toolbar` at the top holds the effect, its file and history,
//! playback, the scene and the frame's numbers; the dock under the 3D view has the tabs
//! `Emitters` (one row per emitter and the selected one's settings, its parameters derived from
//! its definition, `simple_effects::param`), `Effect` (the files, the inputs and the effect-wide
//! controls or parameters) and `View` (the render settings and the keys); `Particles` and
//! `Curves` stay floating windows.

use crate::config::{Aa, FpsCap, SceneView, TONEMAPS};
use crate::curve_editor::{self, CurveView, Live};
use crate::model::drafts::Drafts;
use crate::model::{self, DockTab, EditorAction as A, EditorState};
use crate::scene::EffectCopy;
use crate::{Actions, EguiFocus, Model};
use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};
use bevy_simple_effects::simple_effects::doc;
use bevy_simple_effects::simple_effects::glam::Vec3;
use bevy_simple_effects::simple_effects::param::{self, Param, ParamKind};
use bevy_simple_effects::simple_effects::{ControlKind, Input};
use bevy_simple_effects::{EffectState, EmitterDraw};
use std::collections::BTreeMap;

/// The windows' own state between frames (a resource: the shell sends the drafts before
/// another source acts, SFX-288).
#[derive(Default, Resource)]
pub struct UiScratch {
    curve: CurveView,
    /// The Particles window's order (the window's own, not the effect's: SFX-138).
    particle_sort: crate::particles::Sort,
    /// The texts being typed: a name or path for a button (`save_as`, `new_effect`,
    /// `add_emitter`, …), and the fields' drafts (SFX-288).
    texts: Texts,
    /// What the panels leave of the window for the 3D view (SFX-161), none without them.
    pub free: Option<egui::Rect>,
    /// The emitter row the pointer was over last frame (SFX-162): a change is sent, so a hover
    /// set over `ctl` stays until the pointer moves over or off the rows.
    hover_seen: Option<usize>,
    /// The FPS and frame time the toolbar shows, and when they were taken (SFX-161).
    shown: (f64, f64),
    shown_at: Option<f64>,
}

/// The windows' texts being typed: the buttons' inputs by field, and the fields' edits not
/// sent yet.
#[derive(Default)]
struct Texts {
    inputs: BTreeMap<String, String>,
    drafts: Drafts,
}

impl UiScratch {
    /// The fields' edits not sent yet (SFX-288).
    pub fn drafts(&mut self) -> &mut Drafts {
        &mut self.texts.drafts
    }

    /// A field's edit waits to be sent before another source acts (SFX-288).
    pub fn drafts_waiting(&self) -> bool {
        self.texts.drafts.waiting()
    }
}

/// What the panels show of the running app: frame statistics and the effects' draws.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ViewStats {
    /// Measured frames per second (smoothed).
    pub fps: f64,
    /// Frame time in milliseconds (smoothed).
    pub frame_ms: f64,
    /// Live particles over every draw.
    pub live: u32,
    /// The draws' capacities summed.
    pub capacity: u32,
    /// The draws not hidden.
    pub draws: usize,
    /// Effect instances shown (the copies).
    pub effects: usize,
    /// The edited instance's age in seconds, its prewarm counted: what its curves over the
    /// effect's age read (the curve editor's marker, the Particles window).
    pub age: f32,
    /// The seconds since the edited instance started, its prewarm not counted (SFX-230): the
    /// editor's time (the seek slider).
    pub elapsed: f32,
    /// Each emitter's live particles and capacity in the edited instance (the dock, SFX-161).
    pub emitters: Vec<(u32, u32)>,
    /// The edited instance's batches after the last update, one per emitter (read while the
    /// Particles window is open, SFX-138).
    pub batches: Vec<bevy_simple_effects::simple_effects::RenderBatch>,
}

/// The windows for one frame of `ctx`: they read `s` and return the user's actions (with the
/// [`EditorAction::Commit`](model::EditorAction::Commit) that closes a drag). The shell's
/// [`panels`] system runs it on the app's egui context.
pub fn windows(
    ctx: &egui::Context,
    s: &EditorState,
    scratch: &mut UiScratch,
    stats: &ViewStats,
) -> Vec<A> {
    let mut out = Vec::new();
    scratch.free = None;
    if s.ui {
        let live = live_values(s, stats);
        // SFX-161: the panels around the view, outermost first: toolbar, dock, sides.
        let mut root = egui::Ui::new(
            ctx.clone(),
            egui::Id::new("editor_panels"),
            egui::UiBuilder::new()
                .layer_id(egui::LayerId::background())
                .max_rect(ctx.content_rect()),
        );
        // SFX-161: the frame's numbers shown, taken at most every `STATS_EVERY`.
        let now = ctx.input(|i| i.time);
        if scratch.shown_at.is_none_or(|t| now - t >= STATS_EVERY) {
            scratch.shown = (stats.fps, stats.frame_ms);
            scratch.shown_at = Some(now);
        }
        toolbar(&mut root, s, stats, scratch.shown, &mut out);
        dock(
            &mut root,
            s,
            stats,
            &mut scratch.texts,
            &mut scratch.hover_seen,
            &mut out,
        );
        scratch.free = Some(root.available_rect_before_wrap());
        if s.show_particles {
            particles_window(ctx, s, stats, &mut scratch.particle_sort, &mut out);
        }
        if s.show_curve {
            let mut open = true;
            egui::Window::new("Curves")
                .default_pos([380.0, 430.0])
                .default_width(560.0)
                .open(&mut open)
                .show(ctx, |ui| {
                    curve_editor::show(ui, &mut scratch.curve, s, &live, &mut out);
                });
            if !open {
                out.push(A::ToggleCurveEditor);
            }
        }
    }
    // SFX-288: the drafts of fields this frame did not draw are sent (not from a pass egui
    // discards: the pass after it draws the fields again).
    if ctx.will_discard() {
        scratch.texts.drafts.forget_frame();
    } else {
        out.extend(scratch.texts.drafts.end_frame());
    }
    // SFX-071: a drag (or a click) that ended closes its undo step.
    if ctx.input(|i| i.pointer.any_released()) && (s.merging() || !out.is_empty()) {
        out.push(A::Commit);
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn panels(
    mut contexts: EguiContexts,
    model: Res<Model>,
    mut actions: ResMut<Actions>,
    mut focus: ResMut<EguiFocus>,
    mut scratch: ResMut<UiScratch>,
    diagnostics: Res<DiagnosticsStore>,
    draws: Query<(&EmitterDraw, Option<&Visibility>)>,
    copies: Query<(&EffectCopy, &EffectState, &GlobalTransform)>,
    hide: Option<Res<crate::control::server::HideWindows>>,
    mut cameras: Query<(&mut Camera, &GlobalTransform), With<crate::scene::MainCamera>>,
    window: Query<&Window, With<bevy::window::PrimaryWindow>>,
    egui_camera: Option<Res<crate::scene::EguiCamera>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    // SFX-109: a viewport screenshot is being taken: no windows this frame.
    if hide.is_some_and(|h| h.0 > 0) {
        focus.pointer = false;
        focus.keyboard = false;
        set_viewport(&mut cameras, None, &window, egui_camera.is_some());
        return Ok(());
    }
    let smoothed = |d| diagnostics.get(d).and_then(|d| d.smoothed()).unwrap_or(0.0);
    let first = copies
        .iter()
        .find(|(c, _, _)| c.0 == 0)
        .map(|(_, st, _)| view_times(&st.0));
    let stats = ViewStats {
        fps: smoothed(&FrameTimeDiagnosticsPlugin::FPS),
        frame_ms: smoothed(&FrameTimeDiagnosticsPlugin::FRAME_TIME),
        live: draws.iter().map(|d| d.0.live).sum(),
        capacity: draws.iter().map(|d| d.0.capacity).sum(),
        draws: draws.iter().filter(|d| drawn(d.1)).count(),
        effects: copies.iter().count(),
        age: first.map_or(0.0, |t| t.0),
        elapsed: first.map_or(0.0, |t| t.1),
        emitters: copies
            .iter()
            .find(|(c, _, _)| c.0 == 0)
            .map(|(_, st, _)| {
                st.0.batches()
                    .iter()
                    .map(|b| (b.count, b.capacity))
                    .collect()
            })
            .unwrap_or_default(),
        batches: match (
            model.0.show_particles,
            copies.iter().find(|(c, _, _)| c.0 == 0),
        ) {
            (true, Some((_, st, _))) => st.0.batches().to_vec(),
            _ => Vec::new(),
        },
    };
    let out = windows(ctx, &model.0, &mut scratch, &stats);
    // SFX-161: the 3D view in what the panels leave (with the windows' own egui camera).
    set_viewport(&mut cameras, scratch.free, &window, egui_camera.is_some());
    // SFX-162: the hovered emitter's name where it is (while its rows are shown).
    if let (Some(i), Some(free)) = (model::shown_hover(&model.0), scratch.free)
        && let Some((_, st, t)) = copies.iter().find(|(c, _, _)| c.0 == 0)
        && let Some(e) = st.0.running().emitters.get(i)
        && let Some((_, origin)) = crate::gizmos::highlight(st.0.running(), t.affine(), i, None)
        && let Ok((camera, view)) = cameras.single()
        && let Ok(at) = camera.world_to_viewport(view, origin)
    {
        let painter = ctx
            .layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("hovered_emitter"),
            ))
            .with_clip_rect(free);
        let c = crate::scene::HIGHLIGHT_COLOR.to_srgba().to_u8_array();
        let color = egui::Color32::from_rgb(c[0], c[1], c[2]);
        let pos = egui::pos2(at.x + 10.0, at.y - 10.0);
        let galley =
            painter.layout_no_wrap(e.name.clone(), egui::FontId::proportional(14.0), color);
        let rect = egui::Align2::LEFT_BOTTOM
            .anchor_size(pos, galley.size())
            .expand(3.0);
        painter.rect_filled(rect, 3.0, egui::Color32::from_black_alpha(170));
        painter.galley(rect.min + egui::vec2(3.0, 3.0), galley, color);
    }
    // SFX-161: the panels sit on egui's background layer, which egui does not count as over
    // its windows: the pointer outside the 3D view's area is the panels' too (the wheel over a
    // panel scrolls it, it does not zoom the view).
    let over_panels = over_panels(scratch.free, ctx.input(|i| i.pointer.latest_pos()));
    focus.pointer = ctx.egui_wants_pointer_input() || ctx.is_pointer_over_egui() || over_panels;
    focus.keyboard = ctx.egui_wants_keyboard_input();
    for a in out {
        actions.send(a);
    }
    Ok(())
}

/// SFX-161 (pure): the main camera's viewport, in physical pixels, for the panels' `free` area
/// (logical points) of a window `full` physical pixels large at `scale` pixels per point: none
/// without panels, without their own egui camera, or for an empty area (the whole window).
pub fn viewport_for(
    free: Option<egui::Rect>,
    scale: f32,
    full: UVec2,
    own_camera: bool,
) -> Option<bevy::camera::Viewport> {
    let r = free.filter(|_| own_camera)?;
    let min = (Vec2::new(r.min.x, r.min.y) * scale)
        .round()
        .as_uvec2()
        .min(full);
    let max = (Vec2::new(r.max.x, r.max.y) * scale)
        .round()
        .as_uvec2()
        .min(full);
    let size = max.saturating_sub(min);
    (size.x > 0 && size.y > 0).then(|| bevy::camera::Viewport {
        physical_position: min,
        physical_size: size,
        ..default()
    })
}

/// SFX-161 (pure): whether the pointer at `at` is over the panels: anywhere outside the 3D view's
/// `free` area while the panels are shown (none: no panels).
pub fn over_panels(free: Option<egui::Rect>, at: Option<egui::Pos2>) -> bool {
    match (free, at) {
        (Some(free), Some(at)) => !free.contains(at),
        _ => false,
    }
}

/// SFX-161: the main camera draws into what [`viewport_for`] gives.
fn set_viewport(
    cameras: &mut Query<(&mut Camera, &GlobalTransform), With<crate::scene::MainCamera>>,
    free: Option<egui::Rect>,
    window: &Query<&Window, With<bevy::window::PrimaryWindow>>,
    own_camera: bool,
) {
    let Ok(window) = window.single() else {
        return;
    };
    let full = UVec2::new(window.physical_width(), window.physical_height());
    let viewport = viewport_for(free, window.scale_factor(), full, own_camera);
    for (mut camera, _) in cameras.iter_mut() {
        let same = match (&camera.viewport, &viewport) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                a.physical_position == b.physical_position && a.physical_size == b.physical_size
            }
            _ => false,
        };
        if !same {
            camera.viewport = viewport.clone();
        }
    }
}

/// Whether a draw draws: not hidden (an emitter switched off hides its draw, SFX-102, and so does
/// one with nothing to draw or whose effect is hidden, SFX-283).
pub fn drawn(v: Option<&Visibility>) -> bool {
    v != Some(&Visibility::Hidden)
}

/// SFX-083: the effects directory's files with their effects; a click opens one.
fn file_list(ui: &mut egui::Ui, s: &EditorState, dir: &std::path::Path, out: &mut Vec<A>) {
    let effect_of = |p: &std::path::PathBuf| {
        s.files
            .iter()
            .find(|(_, q)| *q == p)
            .map(|(n, _)| n.as_str())
    };
    egui::CollapsingHeader::new(format!("effect files ({})", s.dir_files.len()))
        .default_open(true)
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(format!(
                    "{}{}",
                    dir.display(),
                    if s.hot_reload {
                        " · outside edits show live"
                    } else {
                        ""
                    }
                ))
                .small()
                .weak(),
            )
            .on_hover_text(
                "Edit a file in a text editor (or let an agent) and the effect updates; a save \
                 writes the shown effect back to its file.",
            );
            for path in &s.dir_files {
                let file = path
                    .file_name()
                    .map_or(String::new(), |f| f.to_string_lossy().into_owned());
                let effect = effect_of(path);
                let shown = effect.is_some_and(|e| e == s.working.name);
                let text = match effect {
                    Some(e) if e == file.trim_end_matches(".effect.ron") => {
                        model::effect_label(s, e)
                            .split_once(" — ")
                            .map_or(file.clone(), |(_, rest)| rest.to_string())
                    }
                    Some(e) => format!("{file} ({e})"),
                    None => format!("{file} (did not load)"),
                };
                if ui.selectable_label(shown, text).clicked() && !shown && effect.is_some() {
                    out.push(A::Open(file));
                }
            }
        });
}

/// A text field whose edit `send` makes is sent when it loses the focus (Enter, Escape, a
/// click elsewhere): one edit, one action (SFX-104); what is typed meanwhile is its draft,
/// sent sooner when the field goes or another source acts (SFX-288). `None` while typing or
/// unchanged.
fn text_field(
    ui: &mut egui::Ui,
    texts: &mut Texts,
    key: &str,
    current: &str,
    multiline: bool,
    send: impl FnOnce(String) -> A,
) -> Option<A> {
    let mut buf = texts
        .drafts
        .text(key)
        .map_or_else(|| current.to_string(), str::to_string);
    let edit = if multiline {
        egui::TextEdit::multiline(&mut buf).desired_rows(2)
    } else {
        egui::TextEdit::singleline(&mut buf)
    };
    let r = ui.add(edit.desired_width(ui.available_width().min(260.0)));
    texts.drafts.field(key, r.has_focus(), buf, current, send)
}

/// A text field for a button's input (a new name, a path): what is typed so far.
fn input_field(ui: &mut egui::Ui, texts: &mut Texts, key: &str, hint: &str, width: f32) -> String {
    let buf = texts.inputs.entry(key.to_string()).or_default();
    ui.add(
        egui::TextEdit::singleline(buf)
            .hint_text(hint)
            .desired_width(width),
    );
    buf.trim().to_string()
}

/// A labelled row of a text field sending `SetText` of `path` (SFX-104).
fn text_row(
    ui: &mut egui::Ui,
    texts: &mut Texts,
    label: &str,
    path: &str,
    current: &str,
    multiline: bool,
    out: &mut Vec<A>,
) {
    ui.horizontal(|ui| {
        ui.label(label);
        let send = |text| A::SetText {
            path: path.to_string(),
            text,
        };
        out.extend(text_field(ui, texts, path, current, multiline, send));
    });
}

/// The live values the curve editor's marker shows (SFX-230): the inputs, and the effect's age
/// with its prewarm counted (what its curves over the effect's age read), not the time since
/// its start.
pub fn live_values(s: &EditorState, stats: &ViewStats) -> Live {
    Live {
        intensity: s.intensity,
        lod: s.lod,
        params: s.params,
        age: stats.age,
    }
}

/// An instance's two times for the panels (SFX-230): its age, which its curves over the
/// effect's age read (its prewarm counted), and the seconds since it started (the editor's
/// time: what a seek sets).
pub fn view_times(fx: &bevy_simple_effects::simple_effects::EffectInstance) -> (f32, f32) {
    (fx.age(), fx.elapsed())
}

/// The seek slider's explanation (SFX-140).
const SEEK_HOVER: &str = "Drag to see the effect at any moment after its start (played again \
                          from its definition and seed at 1/60 s steps, so the same moment always \
                          looks the same); it pauses there.";

/// The seek slider's end without an effect duration, in seconds (SFX-140).
pub const SEEK_RANGE: f32 = 10.0;

/// A panel's contents under an AccessKit node of role `Window` named `name` (SFX-161), so a
/// screen reader (and the tests) find every widget by its panel, as in a window.
fn named(ui: &mut egui::Ui, name: &str, add: impl FnOnce(&mut egui::Ui)) {
    let id = egui::Id::new(("panel", name));
    let r = ui.interact(ui.max_rect(), id, egui::Sense::hover());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Window, true, name));
    ui.scope_builder(egui::UiBuilder::new().accessibility_parent(id), add);
}

/// The dock's default height (SFX-161).
pub const DOCK_HEIGHT: f32 = 300.0;
/// How often the toolbar takes the frame's numbers it shows, in seconds (SFX-161).
pub const STATS_EVERY: f64 = 0.5;
/// The narrowest column of an emitter's parameter groups in the dock (SFX-161).
pub const COLUMN_WIDTH: f32 = 320.0;

/// SFX-161: the toolbar: the effect, its file and history, playback, Simple/Advanced, the scene,
/// the fps cap and the frame's numbers.
fn toolbar(
    root: &mut egui::Ui,
    s: &EditorState,
    stats: &ViewStats,
    (fps, frame_ms): (f64, f64),
    out: &mut Vec<A>,
) {
    egui::Panel::top("toolbar").show(root, |ui| {
        named(ui, "Toolbar", |ui| {
            ui.horizontal_wrapped(|ui| {
                effect_picker(ui, s, out);
                ui.separator();
                let has_file = s.files.contains_key(&s.working.name);
                if ui
                    .add_enabled(has_file, egui::Button::new("save"))
                    .on_hover_text(if s.shipped {
                        "Write the effect to its file (Ctrl+S); a shipped preset's previous \
                         version is kept in the export directory's backups."
                    } else {
                        "Write the effect to its file (Ctrl+S)."
                    })
                    .clicked()
                {
                    out.push(A::Save);
                }
                if ui
                    .add_enabled(has_file, egui::Button::new("reload"))
                    .on_hover_text(
                        "Read its file again, replacing the edits (undo brings them back).",
                    )
                    .clicked()
                {
                    out.push(A::Reload);
                }
                for (label, on, action) in [
                    ("undo", s.can_undo(), A::Undo),
                    ("redo", s.can_redo(), A::Redo),
                    ("revert", true, A::Revert),
                ] {
                    if ui.add_enabled(on, egui::Button::new(label)).clicked() {
                        out.push(action);
                    }
                }
                ui.separator();
                if ui.button("restart").clicked() {
                    out.push(A::Restart);
                }
                let mut x = s.time_scale;
                if ui
                    .add(
                        egui::DragValue::new(&mut x)
                            .range(1.0 / 64.0..=8.0)
                            .speed(0.01)
                            .prefix("time ×"),
                    )
                    .changed()
                {
                    out.push(A::SetTimeScale(x));
                }
                if ui
                    .button(if s.paused { "resume" } else { "pause" })
                    .clicked()
                {
                    out.push(A::TogglePause);
                }
                if ui.button("step").clicked() {
                    out.push(A::Step);
                }
                if ui.button(format!("motion: {:?}", s.motion)).clicked() {
                    out.push(A::NextMotion);
                }
                ui.separator();
                // SFX-140: scrub through the effect's time.
                let end = s
                    .working
                    .duration
                    .filter(|d| d.is_finite() && *d > 0.0)
                    .unwrap_or(SEEK_RANGE);
                // SFX-230: the time since its start, without its prewarm.
                let mut t = stats.elapsed.clamp(0.0, end);
                let seek = egui::Slider::new(&mut t, 0.0..=end)
                    .text("seek")
                    .suffix(" s");
                if ui.add(seek).on_hover_text(SEEK_HOVER).changed() {
                    out.push(A::Seek(t));
                }
                ui.separator();
                // SFX-071: the Simple panel by default, the full tree on "advanced".
                if ui.selectable_label(!s.advanced, "Simple").clicked() && s.advanced {
                    out.push(A::SetAdvanced(false));
                }
                if ui
                    .selectable_label(s.advanced, "Advanced")
                    .on_hover_text("Every parameter of the definition, by emitter and property.")
                    .clicked()
                    && !s.advanced
                {
                    out.push(A::SetAdvanced(true));
                }

                ui.separator();
                for (v, name) in [
                    (SceneView::Wire, "wire"),
                    (SceneView::Pbr, "PBR"),
                    (SceneView::Point, "point"),
                ] {
                    if ui.selectable_label(s.scene == v, name).clicked() && s.scene != v {
                        out.push(A::SetScene(v));
                    }
                }
                ui.separator();
                ui.label("fps").on_hover_text(
                    "The window's frame-rate cap: vsync off and the editor's own limiter \
                     (uncapped: as fast as it goes).",
                );
                for f in FpsCap::ALL {
                    if ui.selectable_label(s.fps == f, f.name()).clicked() && s.fps != f {
                        out.push(A::SetFps(f));
                    }
                }
                ui.separator();
                let target = s
                    .fps
                    .target()
                    .map_or("uncapped".to_string(), |n| n.to_string());
                ui.label(egui::RichText::new(format!("{fps:.1} fps")).strong())
                    .on_hover_text(format!(
                        "measured (smoothed, shown every {STATS_EVERY} s); the cap's target: \
                         {target}"
                    ));
                ui.label(format!("{frame_ms:.2} ms"))
                    .on_hover_text("the frame time (smoothed, shown with the FPS)");
                ui.label(format!("{} / {} particles", stats.live, stats.capacity))
                    .on_hover_text("live particles over every draw / the draws' capacities");
                ui.label(format!("{} draws", stats.draws))
                    .on_hover_text(format!("{} effects shown", stats.effects));
            });
        });
    });
}

/// The effect picker with its files' labels and `edited` (SFX-083).
fn effect_picker(ui: &mut egui::Ui, s: &EditorState, out: &mut Vec<A>) {
    // SFX-083: the effects with their files (`code` for one without).
    {
        let mut i = s.effect;
        let shown = s
            .names
            .get(s.effect)
            .map_or("-".to_string(), |n| model::effect_label(s, n));
        egui::ComboBox::from_id_salt("effect")
            .selected_text(shown)
            .width(260.0)
            .show_ui(ui, |ui| {
                for (k, n) in s.names.iter().enumerate() {
                    ui.selectable_value(&mut i, k, model::effect_label(s, n));
                }
            });
        if i != s.effect {
            out.push(A::SelectEffect(i));
        }
        if s.dirty {
            ui.label(egui::RichText::new("edited").color(egui::Color32::YELLOW));
        }
    }
}

/// SFX-161: the dock's Effect tab in three columns: the effect files; the file actions and the
/// effect's texts; its inputs, then the effect-wide controls (Simple) or its own parameters and
/// controls (Advanced).
fn effect_tab(ui: &mut egui::Ui, s: &EditorState, texts: &mut Texts, out: &mut Vec<A>) {
    dock_columns(ui, &[280.0, 330.0], "effect_tab", |k, ui| match k {
        0 => {
            if let Some(dir) = &s.effects_dir {
                file_list(ui, s, dir, out);
            }
            // SFX-084: the file changed outside while there are unsaved edits.
            if s.pending.is_some() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new("its file changed on disk")
                            .color(egui::Color32::LIGHT_RED),
                    );
                    if ui
                        .button("take the file")
                        .on_hover_text("Replace your edits with the file (undo brings them back).")
                        .clicked()
                    {
                        out.push(A::Reload);
                    }
                    if ui
                        .button("keep my edits")
                        .on_hover_text("Keep editing; a save overwrites the file.")
                        .clicked()
                    {
                        out.push(A::KeepEdits);
                    }
                });
            }
        }
        1 => {
            ui.horizontal_wrapped(|ui| {
                if s.effects_dir.is_some() {
                    let name = input_field(ui, texts, "save_as", "new name", 90.0);
                    if ui
                        .add_enabled(!name.is_empty(), egui::Button::new("save as"))
                        .on_hover_text("A new effect of this name in a new file of the directory.")
                        .clicked()
                    {
                        out.push(A::SaveAs(name));
                        texts.inputs.remove("save_as");
                    }
                }
            });
            // SFX-104: a new effect from nothing.
            ui.horizontal(|ui| {
                let name = input_field(ui, texts, "new_effect", "new effect", 120.0);
                if ui
                    .add_enabled(!name.is_empty(), egui::Button::new("new effect"))
                    .on_hover_text(
                        "A new effect of this name with one default emitter (and its file in the \
                                 effects directory).",
                    )
                    .clicked()
                {
                    out.push(A::NewEffect(name));
                    texts.inputs.remove("new_effect");
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (label, action) in [
                    ("seed +", A::NextSeed),
                    ("export", A::Export),
                    ("load", A::Load(None)),
                    ("curves", A::ToggleCurveEditor),
                ] {
                    if ui.button(label).clicked() {
                        out.push(action);
                    }
                }
            });
            if !s.message.is_empty() {
                ui.label(egui::RichText::new(&s.message).small().weak());
            }
            let mut docs = s.show_docs;
            if ui
                .checkbox(&mut docs, "explain parameters")
                .on_hover_text(
                    "Show each parameter's description under it (hover always shows it).",
                )
                .changed()
            {
                out.push(A::SetShowDocs(docs));
            }
            if !s.working.provenance.is_empty() {
                ui.label(egui::RichText::new("provenance (hover)").small().weak())
                    .on_hover_text(&s.working.provenance);
            }
            if !s.working.description.is_empty() {
                if s.show_docs {
                    note(ui, &s.working.description);
                } else {
                    ui.label(
                        egui::RichText::new("about this effect (hover)")
                            .small()
                            .weak(),
                    )
                    .on_hover_text(&s.working.description);
                }
            }
        }
        _ => {
            let mut x = s.intensity;
            let r = ui
                .add(egui::Slider::new(&mut x, 0.0..=1.0).text("intensity"))
                .on_hover_text(input_hover(Input::Intensity));
            if r.changed() {
                out.push(A::SetIntensity(x));
            }
            if s.show_docs {
                note(ui, doc::input(Input::Intensity).description);
            }
            let mut x = s.lod;
            let r = ui
                .add(egui::Slider::new(&mut x, 0.0..=1.0).text("lod"))
                .on_hover_text(input_hover(Input::Lod));
            if r.changed() {
                out.push(A::SetLod(x));
            }
            if s.show_docs {
                note(ui, doc::input(Input::Lod).description);
            }
            egui::CollapsingHeader::new("params")
                .id_salt("inputs")
                .show(ui, |ui| {
                    for (k, v) in s.params.iter().enumerate() {
                        let mut x = *v;
                        if ui
                            .add(egui::Slider::new(&mut x, 0.0..=1.0).text(format!("param{k}")))
                            .on_hover_text(input_hover(Input::Param(k as u8)))
                            .changed()
                        {
                            out.push(A::SetInput { k, value: x });
                        }
                    }
                });
            ui.separator();
            if s.advanced {
                effect_params(ui, s, texts, out);
            } else {
                effect_simple(ui, s, out);
            }
        }
    });
}

/// Columns side by side in the dock (SFX-161): the first ones `widths` wide (at most 40% of the
/// dock each), the last the rest, each scrolled on its own, a line between them. Plain columns,
/// not nested panels, so nothing draws over the dock's frame.
fn dock_columns(
    ui: &mut egui::Ui,
    widths: &[f32],
    salt: &str,
    mut add: impl FnMut(usize, &mut egui::Ui),
) {
    let height = ui.available_height();
    let total = ui.available_width();
    ui.horizontal_top(|ui| {
        for k in 0..=widths.len() {
            if k > 0 {
                ui.separator();
            }
            let width = match widths.get(k) {
                Some(w) => w.min(total * 0.4),
                None => ui.available_width(),
            };
            ui.allocate_ui_with_layout(
                egui::vec2(width, height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(width);
                    egui::ScrollArea::vertical()
                        .id_salt((salt, k))
                        .auto_shrink([false, false])
                        .max_height(height)
                        .show(ui, |ui| add(k, ui));
                },
            );
        }
    });
}

/// The Effect panel's Simple part (SFX-071, SFX-161): the effect's named controls, then the
/// effect-wide modifiers; a reset per control and for all. Each emitter's colour, brightness and
/// size are in the Emitters dock.
fn effect_simple(ui: &mut egui::Ui, s: &EditorState, out: &mut Vec<A>) {
    let list = param::params(&s.working);
    let find = |path: &str| list.iter().find(|p| p.path == path);
    if !s.working.controls.is_empty() {
        ui.label(egui::RichText::new("Effect controls").strong())
            .on_hover_text("The controls this effect declares for itself.");
        for c in &s.working.controls {
            let path = format!("control.{}", c.name);
            ui.horizontal(|ui| {
                match c.kind {
                    ControlKind::Slider {
                        min, max, value, ..
                    } => {
                        let mut v = value;
                        let mut slider = egui::Slider::new(&mut v, min..=max).text(&c.title);
                        // SFX-272: a whole slider steps by 1.
                        if c.whole {
                            slider = slider.integer();
                        }
                        if !c.unit.is_empty() && c.unit != "×" {
                            slider = slider.suffix(format!(" {}", c.unit));
                        }
                        let r = ui.add(slider).on_hover_text(control_hover(c, &path));
                        if r.changed() {
                            out.push(A::SetParam {
                                path: path.clone(),
                                value: v,
                            });
                        }
                    }
                    ControlKind::Color { value, .. } => {
                        let mut rgb = value.clamp(Vec3::ZERO, Vec3::ONE).to_array();
                        let r = egui::color_picker::color_edit_button_rgb(ui, &mut rgb);
                        if r.changed() {
                            out.push(A::SetParams(
                                ["r", "g", "b"]
                                    .iter()
                                    .zip(rgb)
                                    .map(|(c, v)| (format!("{path}.{c}"), v))
                                    .collect(),
                            ));
                        }
                        ui.label(&c.title).on_hover_text(control_hover(c, &path));
                    }
                }
                reset_button(ui, !c.at_default(), &path, out);
            });
            if s.show_docs && !c.description.is_empty() {
                note(ui, &c.description);
            }
        }
        ui.separator();
    }
    ui.label(egui::RichText::new("Whole effect").strong())
        .on_hover_text(
            "Non-destructive modifiers on every emitter and light layer (effect.quick): the \
         definition's keys stay as authored, the export carries the modifiers.",
        );
    quick_rows(ui, s, &find, "effect", &FULL, out);
    ui.separator();
    let any = !bevy_simple_effects::simple_effects::quick::is_plain(&s.working)
        || !s.working.quick.is_neutral()
        || s.working.emitters.iter().any(|e| !e.quick.is_neutral());
    if ui
        .add_enabled(any, egui::Button::new("reset all"))
        .on_hover_text("Every simple control and modifier back to its default (one undo step).")
        .clicked()
    {
        out.push(A::ResetQuick);
    }
    ui.label(
        egui::RichText::new("The emitters are in the dock below; Advanced shows every parameter, the curve editor (C) every key.")
            .small()
            .weak(),
    );
}

/// An emitter's on/off checkbox labelled `label` (SFX-102).
fn enabled_box(ui: &mut egui::Ui, name: &str, on: bool, hover: &str, out: &mut Vec<A>) {
    let mut v = on;
    let r = ui.checkbox(&mut v, name);
    let r = if hover.is_empty() {
        r
    } else {
        r.on_hover_text(hover)
    };
    if r.changed() {
        out.push(A::SetParam {
            path: format!("{name}.enabled"),
            value: if v { 1.0 } else { 0.0 },
        });
    }
}

/// An emitter's solo button, lit while it is the only one on (SFX-102).
fn solo_button(ui: &mut egui::Ui, s: &EditorState, name: &str, out: &mut Vec<A>) {
    let alone = s
        .working
        .emitters
        .iter()
        .all(|e| e.enabled == (e.name == name));
    if ui
        .selectable_label(alone, "solo")
        .on_hover_text("Only this emitter on; again: every emitter on.")
        .clicked()
    {
        out.push(A::SoloEmitter(name.to_string()));
    }
}

/// The modifiers the Simple panel shows for the whole effect.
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

/// The modifiers it shows per emitter.
const EMITTER: [&str; 2] = ["brightness", "size"];

/// One set of modifiers (`at.quick.*`): the colour with its strength, then `fields`.
fn quick_rows<'a>(
    ui: &mut egui::Ui,
    s: &EditorState,
    find: &impl Fn(&str) -> Option<&'a Param>,
    at: &str,
    fields: &[&str],
    out: &mut Vec<A>,
) {
    let q = if at == "effect" {
        s.working.quick
    } else {
        match s.working.emitters.iter().find(|e| e.name == at) {
            Some(e) => e.quick,
            None => return,
        }
    };
    let base = format!("{at}.quick");
    // A colour control off its default sets this colour at bake time (SFX-066): its picker
    // then shows the control's colour and is off, so two widgets never hold one value.
    let owner = s.working.controls.iter().find(|c| {
        matches!(c.kind, ControlKind::Color { .. })
            && !c.at_default()
            && c.targets.iter().any(|t| t.path == format!("{base}.color"))
    });
    ui.horizontal(|ui| {
        if let Some(c) = owner {
            let ControlKind::Color { value, .. } = c.kind else {
                return;
            };
            let mut rgb = value.clamp(Vec3::ZERO, Vec3::ONE).to_array();
            ui.add_enabled_ui(false, |ui| {
                egui::color_picker::color_edit_button_rgb(ui, &mut rgb);
            });
            ui.label(format!("set by \"{}\" (control.{})", c.title, c.name))
                .on_hover_text(
                    "This colour comes from the effect's colour control while it is off its \
                     default; reset the control to set it here.",
                );
            return;
        }
        let mut rgb = q.color.clamp(Vec3::ZERO, Vec3::ONE).to_array();
        let r = egui::color_picker::color_edit_button_rgb(ui, &mut rgb);
        if r.changed() {
            out.push(A::SetParams(
                ["r", "g", "b"]
                    .iter()
                    .zip(rgb)
                    .map(|(c, v)| (format!("{base}.color.{c}"), v))
                    .collect(),
            ));
        }
        let mut k = q.color_strength;
        let hover = find(&format!("{base}.color.r"))
            .map(param_hover)
            .unwrap_or_default();
        if ui
            .add(egui::Slider::new(&mut k, 0.0..=1.0).text("colour strength"))
            .on_hover_text(hover)
            .changed()
        {
            out.push(A::SetParam {
                path: format!("{base}.color_strength"),
                value: k,
            });
        }
        let changed = q.color_strength != 0.0 || q.color != Vec3::ONE;
        reset_button(ui, changed, &format!("{base}.color"), out);
    });
    for f in fields {
        let path = format!("{base}.{f}");
        let Some(p) = find(&path) else { continue };
        ui.horizontal(|ui| {
            let mut v = p.value;
            let (lo, hi) = p.typical.unwrap_or((0.0, 4.0));
            let range = lo.min(v)..=hi.max(v);
            let r = ui
                .add(size_scale(
                    p,
                    egui::Slider::new(&mut v, range)
                        .clamping(egui::SliderClamping::Never)
                        .text(&p.title),
                ))
                .on_hover_text(param_hover(p));
            if r.changed() {
                out.push(A::SetParam {
                    path: path.clone(),
                    value: v,
                });
            }
            let off = model::neutral(f).is_some_and(|n| p.value != n);
            reset_button(ui, off, &path, out);
        });
        if s.show_docs {
            note(ui, &p.description);
        }
    }
}

/// A control's hover text.
fn control_hover(c: &bevy_simple_effects::simple_effects::Control, path: &str) -> String {
    let mut t = format!("{}\n{}", c.title, c.description);
    if !c.unit.is_empty() {
        t.push_str(&format!("\nunit: {}", c.unit));
    }
    t.push_str(&format!("\npath: {path}"));
    t
}

/// The reset button of a simple control (SFX-071), enabled when it is off its default.
fn reset_button(ui: &mut egui::Ui, enabled: bool, path: &str, out: &mut Vec<A>) {
    if ui
        .add_enabled(enabled, egui::Button::new("↺").small())
        .on_hover_text("back to the default")
        .clicked()
    {
        out.push(A::ResetParam(path.to_string()));
    }
}

/// SFX-104: the effect's name, description and provenance.
fn effect_texts(ui: &mut egui::Ui, s: &EditorState, texts: &mut Texts, out: &mut Vec<A>) {
    egui::CollapsingHeader::new("texts")
        .id_salt("texts")
        .default_open(false)
        .show(ui, |ui| {
            let d = &s.working;
            text_row(ui, texts, "name", "effect.name", &d.name, false, out);
            text_row(
                ui,
                texts,
                "description",
                "effect.description",
                &d.description,
                true,
                out,
            );
            text_row(
                ui,
                texts,
                "provenance",
                "effect.provenance",
                &d.provenance,
                true,
                out,
            );
            // SFX-327: the family (the name of its particles version; empty: its own).
            text_row(ui, texts, "family", "effect.family", &d.family, false, out);
        });
}

/// SFX-161: the dock under the 3D view: its tabs, then the shown tab's contents.
fn dock(
    root: &mut egui::Ui,
    s: &EditorState,
    stats: &ViewStats,
    texts: &mut Texts,
    hover_seen: &mut Option<usize>,
    out: &mut Vec<A>,
) {
    egui::Panel::bottom("dock")
        .resizable(true)
        .default_size(DOCK_HEIGHT)
        .min_size(120.0)
        .show(root, |ui| {
            named(ui, "Dock", |ui| {
                ui.horizontal(|ui| {
                    for tab in DockTab::ALL {
                        if ui
                            .selectable_label(s.dock_tab == tab, tab.title())
                            .clicked()
                            && s.dock_tab != tab
                        {
                            out.push(A::SetDockTab(tab));
                        }
                    }
                });
                ui.separator();
            });
            named(ui, s.dock_tab.title(), |ui| match s.dock_tab {
                DockTab::Emitters => emitters_tab(ui, s, stats, texts, hover_seen, out),
                DockTab::Effect => effect_tab(ui, s, texts, out),
                DockTab::View => {
                    egui::ScrollArea::vertical()
                        .id_salt("view_tab")
                        .show(ui, |ui| view_settings(ui, s, out));
                }
            });
        });
}

/// SFX-161: the dock's Emitters tab: a row per emitter (on/off, solo, live particles, edit), the
/// selected one's moves and the new emitter row at the left; the selected emitter's settings at
/// the right. SFX-162: the row under the pointer is the hovered emitter.
fn emitters_tab(
    ui: &mut egui::Ui,
    s: &EditorState,
    stats: &ViewStats,
    texts: &mut Texts,
    hover_seen: &mut Option<usize>,
    out: &mut Vec<A>,
) {
    let n = s.working.emitters.len();
    let sel = s.emitter.filter(|i| *i < n).unwrap_or(0);
    dock_columns(ui, &[330.0], "emitters_tab", |k, ui| match k {
        0 => emitter_rows(ui, s, stats, sel, texts, hover_seen, out),
        _ => emitter_settings(ui, s, sel, texts, out),
    });
}

/// The dock's rows (SFX-161, SFX-162).
fn emitter_rows(
    ui: &mut egui::Ui,
    s: &EditorState,
    stats: &ViewStats,
    sel: usize,
    texts: &mut Texts,
    hover_seen: &mut Option<usize>,
    out: &mut Vec<A>,
) {
    let n = s.working.emitters.len();
    let mut hovered = None;
    for (i, e) in s.working.emitters.iter().enumerate() {
        let row = ui.horizontal(|ui| {
            // SFX-102: on or off, or alone.
            enabled_box(ui, &e.name, e.enabled, &e.description, out);
            solo_button(ui, s, &e.name, out);
            if let Some((live, capacity)) = stats.emitters.get(i) {
                ui.label(
                    egui::RichText::new(format!("{live}/{capacity}"))
                        .small()
                        .weak(),
                )
                .on_hover_text("its live particles / its capacity");
            }
            if ui
                .selectable_label(i == sel, "edit")
                .on_hover_text("Its settings at the right.")
                .clicked()
            {
                out.push(A::SelectEmitter(Some(i)));
            }
        });
        if ui.rect_contains_pointer(row.response.rect) {
            hovered = Some(i);
        }
    }
    if hovered != *hover_seen {
        *hover_seen = hovered;
        out.push(A::HoverEmitter(hovered));
    }
    ui.separator();
    if let Some(e) = s.working.emitters.get(sel) {
        let i = sel;
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(&e.name).strong());
            let name = e.name.clone();
            for (label, on, action, hover) in [
                (
                    "up",
                    i > 0,
                    A::MoveEmitter {
                        name: name.clone(),
                        to: i.saturating_sub(1),
                    },
                    "move up (drawn earlier)",
                ),
                (
                    "down",
                    i + 1 < n,
                    A::MoveEmitter {
                        name: name.clone(),
                        to: i + 1,
                    },
                    "move down",
                ),
                (
                    "duplicate",
                    true,
                    A::AddEmitter {
                        name: bevy_simple_effects::simple_effects::structure::free_name(
                            &s.working, &name,
                        ),
                        template: Some(name.clone()),
                        at: Some(i + 1),
                    },
                    "a copy after it",
                ),
                (
                    "remove",
                    n > 1,
                    A::RemoveEmitter(name.clone()),
                    "remove it, with the light layers that follow it and the control \
                     targets on it (undo brings them back)",
                ),
            ] {
                if ui
                    .add_enabled(on, egui::Button::new(label).small())
                    .on_hover_text(hover)
                    .clicked()
                {
                    out.push(action);
                }
            }
        });
    }
    ui.horizontal(|ui| {
        ui.label("new");
        let name = input_field(ui, texts, "add_emitter", "emitter name", 80.0);
        let mut template = texts
            .inputs
            .get("add_emitter_from")
            .cloned()
            .unwrap_or_default();
        egui::ComboBox::from_id_salt("add_emitter_from")
            .selected_text(if template.is_empty() {
                "defaults"
            } else {
                &template
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut template, String::new(), "defaults");
                for e in &s.working.emitters {
                    ui.selectable_value(&mut template, e.name.clone(), &e.name);
                }
                for (effect, def) in s.library.iter().filter(|(n, _)| **n != s.working.name) {
                    for e in &def.emitters {
                        let t = format!("{effect}/{}", e.name);
                        ui.selectable_value(&mut template, t.clone(), t);
                    }
                }
            });
        texts
            .inputs
            .insert("add_emitter_from".into(), template.clone());
        let problem = model::emitter_name_problem(s, &name);
        if ui
            .add_enabled(
                !name.is_empty() && problem.is_none(),
                egui::Button::new("add emitter"),
            )
            .on_hover_text(problem.unwrap_or_else(|| {
                "A new emitter at the end, from the defaults or a copy of the chosen one.".into()
            }))
            .clicked()
        {
            out.push(A::AddEmitter {
                name,
                template: (!template.is_empty()).then_some(template),
                at: None,
            });
            texts.inputs.remove("add_emitter");
        }
    });
}

/// SFX-105: the named controls' definitions: texts, range or default colour, targets (path,
/// mapping, scale, offset), a new target, removal; a new slider or colour control.
fn control_editor(ui: &mut egui::Ui, s: &EditorState, texts: &mut Texts, out: &mut Vec<A>) {
    use bevy_simple_effects::simple_effects::{Control, ControlTarget, MapMode};
    egui::CollapsingHeader::new("edit controls")
        .id_salt("edit_controls")
        .default_open(true)
        .show(ui, |ui| {
            // A short list opens each control; a long one shows their names.
            let open = s.working.controls.len() <= 3;
            for c in &s.working.controls {
                let set = |out: &mut Vec<A>, control: Control| {
                    out.push(A::SetControl {
                        name: c.name.clone(),
                        control,
                    })
                };
                egui::CollapsingHeader::new(format!("control {}", c.name))
                    .id_salt(format!("control/{}", c.name))
                    .default_open(open)
                    .show(ui, |ui| {
                        let key = |f: &str| format!("control/{}/{f}", c.name);
                        for (label, f, multi) in [
                            ("name", "name", false),
                            ("title", "title", false),
                            ("unit", "unit", false),
                            ("description", "description", true),
                        ] {
                            ui.horizontal(|ui| {
                                ui.label(label);
                                let current = match f {
                                    "name" => &c.name,
                                    "title" => &c.title,
                                    "unit" => &c.unit,
                                    _ => &c.description,
                                };
                                let send = |t| {
                                    let mut n = c.clone();
                                    *match f {
                                        "name" => &mut n.name,
                                        "title" => &mut n.title,
                                        "unit" => &mut n.unit,
                                        _ => &mut n.description,
                                    } = t;
                                    A::SetControl {
                                        name: c.name.clone(),
                                        control: n,
                                    }
                                };
                                out.extend(text_field(ui, texts, &key(f), current, multi, send));
                            });
                        }
                        match c.kind {
                            ControlKind::Slider {
                                min, max, default, ..
                            } => {
                                for (label, i) in [("min", 0), ("max", 1), ("default", 2)] {
                                    ui.horizontal(|ui| {
                                        ui.label(label);
                                        let mut v = [min, max, default][i];
                                        if ui
                                            .add(egui::DragValue::new(&mut v).speed(if c.whole {
                                                1.0
                                            } else {
                                                0.01
                                            }))
                                            .changed()
                                        {
                                            let mut x = [min, max, default];
                                            x[i] = v;
                                            let mut n = c.clone();
                                            n.kind = ControlKind::Slider {
                                                min: x[0],
                                                max: x[1],
                                                default: x[2],
                                                value: x[2],
                                            };
                                            set(out, n);
                                        }
                                    });
                                }
                                // SFX-272: a slider of whole numbers.
                                let mut whole = c.whole;
                                if ui
                                    .checkbox(&mut whole, "whole numbers")
                                    .on_hover_text(
                                        "The slider holds whole numbers only (a count of \
                                         particles or discs); turned on, its min, max and \
                                         default are rounded.",
                                    )
                                    .changed()
                                {
                                    set(out, c.with_whole(whole));
                                }
                                // SFX-277: the slider's spread per instance.
                                ui.horizontal(|ui| {
                                    ui.label("vary ±");
                                    let mut a = c.vary.amount;
                                    if ui
                                        .add(
                                            egui::DragValue::new(&mut a)
                                                .speed(0.01)
                                                .range(0.0..=(max - min).max(0.0)),
                                        )
                                        .on_hover_text(
                                            "How far each instance's value may lie to either side \
                                             of the value it is given, in the slider's units: \
                                             each instance rolls one of the effect's variants \
                                             from its seed. 0: every instance the same.",
                                        )
                                        .changed()
                                    {
                                        let mut n = c.clone();
                                        n.vary.amount = a;
                                        set(out, n);
                                    }
                                });
                            }
                            ControlKind::Color { default, .. } => {
                                ui.horizontal(|ui| {
                                    ui.label("default");
                                    let mut rgb = default.clamp(Vec3::ZERO, Vec3::ONE).to_array();
                                    if egui::color_picker::color_edit_button_rgb(ui, &mut rgb)
                                        .changed()
                                    {
                                        let mut n = c.clone();
                                        let d = Vec3::from_array(rgb);
                                        n.kind = ControlKind::Color {
                                            default: d,
                                            value: d,
                                        };
                                        set(out, n);
                                    }
                                });
                                // SFX-277: the colour's spread per instance.
                                for (label, i, top, tip) in [
                                    (
                                        "vary hue ±",
                                        0,
                                        180.0,
                                        "Degrees each instance's colour may turn in hue to either \
                                         side, keeping its brightness (rolled per instance from \
                                         its seed).",
                                    ),
                                    (
                                        "vary saturation ±",
                                        1,
                                        1.0,
                                        "How much more or less saturated each instance's colour \
                                         may be: its saturation times 1 ± this.",
                                    ),
                                ] {
                                    ui.horizontal(|ui| {
                                        ui.label(label);
                                        let mut x = [c.vary.hue, c.vary.saturation][i];
                                        if ui
                                            .add(
                                                egui::DragValue::new(&mut x)
                                                    .speed(if i == 0 { 0.5 } else { 0.01 })
                                                    .range(0.0..=top),
                                            )
                                            .on_hover_text(tip)
                                            .changed()
                                        {
                                            let mut n = c.clone();
                                            *[&mut n.vary.hue, &mut n.vary.saturation][i] = x;
                                            set(out, n);
                                        }
                                    });
                                }
                            }
                        }
                        for (k, t) in c.targets.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(format!("target {k}"));
                                let edit = |out: &mut Vec<A>, f: &dyn Fn(&mut ControlTarget)| {
                                    let mut n = c.clone();
                                    f(&mut n.targets[k]);
                                    set(out, n);
                                };
                                let send = |p: String| {
                                    let mut n = c.clone();
                                    n.targets[k].path = model::alias(&p);
                                    A::SetControl {
                                        name: c.name.clone(),
                                        control: n,
                                    }
                                };
                                out.extend(text_field(
                                    ui,
                                    texts,
                                    &key(&format!("target{k}")),
                                    &t.path,
                                    false,
                                    send,
                                ));
                                let modes = [
                                    (MapMode::Multiply, "multiply"),
                                    (MapMode::Divide, "divide"),
                                    (MapMode::Set, "set"),
                                ];
                                let mut mode = t.mode;
                                egui::ComboBox::from_id_salt(key(&format!("mode{k}")))
                                    .selected_text(
                                        modes.iter().find(|m| m.0 == t.mode).map_or("?", |m| m.1),
                                    )
                                    .show_ui(ui, |ui| {
                                        for (m, name) in modes {
                                            ui.selectable_value(&mut mode, m, name);
                                        }
                                    });
                                if mode != t.mode {
                                    edit(out, &|t| t.mode = mode);
                                }
                                let (mut scale, mut offset) = (t.scale, t.offset);
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut scale)
                                            .speed(0.01)
                                            .prefix("scale "),
                                    )
                                    .changed()
                                {
                                    edit(out, &|t| t.scale = scale);
                                }
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut offset)
                                            .speed(0.01)
                                            .prefix("offset "),
                                    )
                                    .changed()
                                {
                                    edit(out, &|t| t.offset = offset);
                                }
                                if ui
                                    .add_enabled(
                                        c.targets.len() > 1,
                                        egui::Button::new("remove target").small(),
                                    )
                                    .on_hover_text("A control moves at least one target.")
                                    .clicked()
                                {
                                    let mut n = c.clone();
                                    n.targets.remove(k);
                                    set(out, n);
                                }
                            });
                        }
                        ui.horizontal(|ui| {
                            ui.label("new target");
                            let path =
                                input_field(ui, texts, &key("new_target"), "target path", 160.0);
                            if ui
                                .add_enabled(!path.is_empty(), egui::Button::new("add target"))
                                .on_hover_text(
                                    "A float or whole-number parameter's path (see Advanced \
                                     and ctl params), or a modifier colour for a colour \
                                     control.",
                                )
                                .clicked()
                            {
                                let mut n = c.clone();
                                n.targets.push(ControlTarget::multiply(model::alias(&path)));
                                set(out, n);
                                texts.inputs.remove(&key("new_target"));
                            }
                        });
                        if ui.button("remove control").clicked() {
                            out.push(A::RemoveControl(c.name.clone()));
                        }
                    });
            }
            ui.horizontal(|ui| {
                ui.label("new control");
                let name = input_field(ui, texts, "add_control", "control name", 90.0);
                for (label, control) in [
                    (
                        "add slider",
                        Control::slider(&name, &name, (0.0, 2.0), 1.0)
                            .target(ControlTarget::multiply("effect.quick.size")),
                    ),
                    (
                        "add colour",
                        Control::color(&name, &name, Vec3::ONE)
                            .target(ControlTarget::set("effect.quick.color")),
                    ),
                ] {
                    if ui
                        .add_enabled(!name.is_empty(), egui::Button::new(label))
                        .on_hover_text(
                            "A new control of this name (a slider on the effect's size, a colour \
                             on its colour); change its targets above.",
                        )
                        .clicked()
                    {
                        out.push(A::AddControl(control));
                        texts.inputs.remove("add_control");
                    }
                }
            });
        });
}

/// A property group of the parameter tree (SFX-023) as a collapsing header: its curves' buttons,
/// its plain rows, then its keys collapsed.
fn group_header(
    ui: &mut egui::Ui,
    s: &EditorState,
    mine: &[&Param],
    curves: &[(Option<usize>, &'static str, String)],
    emitter: Option<usize>,
    group: &'static str,
    out: &mut Vec<A>,
) {
    let id = format!("{emitter:?}/{group}");
    egui::CollapsingHeader::new(group)
        .id_salt(&id)
        .default_open(matches!(group, "rate" | "size" | "color" | "effect"))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (_, _, path) in curves
                    .iter()
                    .filter(|(e, g, _)| *e == emitter && *g == group)
                {
                    if ui.small_button(format!("curve: {path}")).clicked() {
                        out.push(A::SelectCurve(Some(path.clone())));
                    }
                }
            });
            let (keys, plain): (Vec<&&Param>, Vec<&&Param>) = mine
                .iter()
                .filter(|p| p.group == group)
                .partition(|p| p.label.contains("keys[") || p.label.contains("curves["));
            for p in plain {
                row(ui, p, s, out);
            }
            if !keys.is_empty() {
                egui::CollapsingHeader::new(format!("keys ({})", keys.len()))
                    .id_salt(format!("{id}/keys"))
                    .default_open(false)
                    .show(ui, |ui| {
                        for p in keys {
                            row(ui, p, s, out);
                        }
                    });
            }
        });
}

/// The parameters of `emitter` (none: the effect's own) and their groups in order, the curves'
/// paths by emitter and group.
#[allow(clippy::type_complexity)]
fn param_groups(
    s: &EditorState,
    emitter: Option<usize>,
) -> (
    Vec<Param>,
    Vec<&'static str>,
    Vec<(Option<usize>, &'static str, String)>,
) {
    let list: Vec<Param> = param::params(&s.working)
        .into_iter()
        .filter(|p| p.emitter == emitter)
        .collect();
    let mut def = s.working.clone();
    let curves = param::props_mut(&mut def)
        .into_iter()
        .map(|e| (e.emitter, e.group, e.path))
        .collect();
    let mut groups: Vec<&'static str> = Vec::new();
    for p in &list {
        if !groups.contains(&p.group) {
            groups.push(p.group);
        }
    }
    (list, groups, curves)
}

/// The Effect panel's Advanced part (SFX-161): the effect's texts, its named controls' editor
/// and its own parameter groups (not an emitter's).
fn effect_params(ui: &mut egui::Ui, s: &EditorState, texts: &mut Texts, out: &mut Vec<A>) {
    effect_texts(ui, s, texts, out);
    control_editor(ui, s, texts, out);
    let (list, groups, curves) = param_groups(s, None);
    let mine: Vec<&Param> = list.iter().collect();
    for group in groups {
        group_header(ui, s, &mine, &curves, None, group, out);
    }
}

/// The selected emitter in the dock (SFX-161): its name and description, then its colour,
/// brightness and size (Simple) or its parameter groups side by side in columns (Advanced).
fn emitter_settings(
    ui: &mut egui::Ui,
    s: &EditorState,
    i: usize,
    texts: &mut Texts,
    out: &mut Vec<A>,
) {
    let Some(e) = s.working.emitters.get(i) else {
        return;
    };
    // SFX-103, SFX-104: its name and description side by side.
    ui.horizontal(|ui| {
        ui.label("name");
        let send = |to| A::RenameEmitter {
            from: e.name.clone(),
            to,
        };
        let key = format!("emitter/{}/name", e.name);
        out.extend(text_field(ui, texts, &key, &e.name, false, send));
        ui.horizontal(|ui| {
            let path = format!("{}.description", e.name);
            ui.label("description").on_hover_text(&e.description);
            let send = |text| A::SetText {
                path: path.clone(),
                text,
            };
            out.extend(text_field(ui, texts, &path, &e.description, true, send));
        });
    });
    if s.show_docs && !e.description.is_empty() {
        note(ui, &e.description);
    }
    ui.separator();
    if !s.advanced {
        let list = param::params(&s.working);
        let find = |path: &str| list.iter().find(|p| p.path == path);
        quick_rows(ui, s, &find, &e.name, &EMITTER, out);
        return;
    }
    let (list, groups, curves) = param_groups(s, Some(i));
    let mine: Vec<&Param> = list.iter().collect();
    // SFX-102: the emitter's on/off at its top, not under a header.
    for p in mine.iter().filter(|p| p.group == "emitter") {
        row(ui, p, s, out);
    }
    // SFX-166: each animation's path, typed (sent when the field loses the focus).
    for (k, a) in e.animate.iter().enumerate() {
        text_row(
            ui,
            texts,
            &format!("animate {k}"),
            &format!("{}.animate[{k}].path", e.name),
            &a.path,
            false,
            out,
        );
    }
    let groups: Vec<&'static str> = groups.into_iter().filter(|g| *g != "emitter").collect();
    let columns =
        ((ui.available_width() / COLUMN_WIDTH).floor() as usize).clamp(1, groups.len().max(1));
    ui.columns(columns, |cols| {
        for (k, group) in groups.iter().enumerate() {
            group_header(
                &mut cols[k % columns],
                s,
                &mine,
                &curves,
                Some(i),
                group,
                out,
            );
        }
    });
}

/// Whether `p`'s slider is logarithmic (SFX-111): an emitter's size (its constant or a key's
/// value) and the size modifiers, so a spark of 0.02 and a cloud of 20 both take a fine step at
/// their own scale.
pub fn logarithmic(p: &Param) -> bool {
    matches!(p.kind, ParamKind::Float { .. })
        && ((p.group == "size" && (p.label == "size" || p.label.ends_with(".value")))
            || p.path.ends_with(".quick.size"))
}

fn size_scale<'a>(p: &Param, slider: egui::Slider<'a>) -> egui::Slider<'a> {
    if logarithmic(p) {
        slider.logarithmic(true).smallest_positive(1e-3)
    } else {
        slider
    }
}

/// A description under a widget: small, wrapped.
fn note(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(egui::RichText::new(text).small().weak()).wrap());
}

/// An input's hover text (SFX-032).
fn input_hover(i: Input) -> String {
    let d = doc::input(i);
    format!("{}\n{}\nunit: {}", d.title, d.description, d.unit)
}

/// A parameter's hover text (SFX-032): title, description, the effect's note, unit, typical
/// range and path.
pub fn param_hover(p: &Param) -> String {
    let mut t = format!("{}\n{}", p.title, p.description);
    if let Some(n) = &p.note {
        t.push_str(&format!("\n\nThis effect: {n}"));
    }
    let mut facts = Vec::new();
    if !p.unit.is_empty() {
        facts.push(format!("unit: {}", p.unit));
    }
    if let Some((lo, hi)) = p.typical {
        facts.push(format!("typical {} .. {}", fmt(lo), fmt(hi)));
    }
    if let ParamKind::Choice(names) = p.kind {
        facts.push(format!("one of: {}", names.join(", ")));
    }
    if !facts.is_empty() {
        t.push_str(&format!("\n{}", facts.join(" · ")));
    }
    t.push_str(&format!("\npath: {}", p.path));
    t
}

fn fmt(x: f32) -> String {
    if x.abs() >= 1000.0 {
        format!("{x:.0}")
    } else {
        format!("{x}")
    }
}

/// One parameter's widget; a change is a `SetParam`. Its label is its title; hovering explains
/// it, and with the descriptions shown it is explained under it.
fn row(ui: &mut egui::Ui, p: &Param, s: &EditorState, out: &mut Vec<A>) {
    let label = if p.title.is_empty() {
        p.label.as_str()
    } else {
        p.title.as_str()
    };
    let hover = param_hover(p);
    let highlight = s.param.as_deref() == Some(p.path.as_str());
    let mut send = |value: f32| {
        out.push(A::SetParam {
            path: p.path.clone(),
            value,
        })
    };
    let response = ui.horizontal(|ui| {
        let text = if highlight {
            egui::RichText::new(label).strong()
        } else {
            egui::RichText::new(label)
        };
        match p.kind {
            ParamKind::Float { min, max } => {
                let mut v = p.value;
                let (lo, hi) = (min.min(v), max.max(v));
                if ui
                    .add(size_scale(
                        p,
                        egui::Slider::new(&mut v, lo..=hi)
                            .clamping(egui::SliderClamping::Never)
                            .text(text),
                    ))
                    .changed()
                {
                    send(v);
                }
            }
            ParamKind::Int { min, max, hard } => {
                let mut v = p.value as i64;
                // A hard maximum is the range's end; a suggested one leaves room above it.
                let top = if hard {
                    i64::from(max)
                } else {
                    i64::from(max.max(p.value as u32)) * 4
                };
                if ui
                    .add(
                        egui::DragValue::new(&mut v)
                            .range(i64::from(min)..=top)
                            .speed(0.2),
                    )
                    .changed()
                {
                    send(v as f32);
                }
                ui.label(text);
            }
            ParamKind::Toggle => {
                let mut on = p.value != 0.0;
                if ui.checkbox(&mut on, text).changed() {
                    send(if on { 1.0 } else { 0.0 });
                }
            }
            ParamKind::Choice(names) => {
                let mut i = p.value as usize;
                let before = i;
                egui::ComboBox::from_id_salt(&p.path)
                    .selected_text(names.get(i).copied().unwrap_or("?"))
                    .show_ui(ui, |ui| {
                        for (k, n) in names.iter().enumerate() {
                            ui.selectable_value(&mut i, k, *n);
                        }
                    });
                ui.label(text);
                if i != before {
                    send(i as f32);
                }
            }
        }
    });
    response.response.on_hover_text(hover);
    if s.show_docs {
        let mut text = p.description.clone();
        if let Some(n) = &p.note {
            text.push_str(&format!(" This effect: {n}"));
        }
        if !p.unit.is_empty() {
            text.push_str(&format!(" [{}]", p.unit));
        }
        note(ui, &text);
    }
}

/// The most rows the Particles window lists (the rest are counted).
pub const PARTICLE_ROWS: usize = 500;

/// SFX-138: the selected emitter's particles (the first emitter's without a selection) of the
/// edited instance as a table, sorted by a column the window keeps, with pause, resume and step.
fn particles_window(
    ctx: &egui::Context,
    s: &EditorState,
    stats: &ViewStats,
    sort: &mut crate::particles::Sort,
    out: &mut Vec<A>,
) {
    use bevy_simple_effects::simple_effects::PARTICLE_COLUMNS;
    let mut open = true;
    let index = s.emitter.unwrap_or(0);
    let name = s
        .working
        .emitters
        .get(index)
        .map_or("-", |e| e.name.as_str());
    egui::Window::new("Particles")
        .default_pos([380.0, 60.0])
        .default_width(640.0)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("emitter {name}"))
                    .on_hover_text("Select another emitter in the dock's Emitters tab.");
                if s.paused {
                    if ui.button("resume").clicked() {
                        out.push(A::SetPaused(false));
                    }
                } else if ui.button("pause").clicked() {
                    out.push(A::SetPaused(true));
                }
                if ui
                    .button("step")
                    .on_hover_text("One frame on, then paused.")
                    .clicked()
                {
                    out.push(A::Step);
                }
                ui.label(format!("age {:.3} s", stats.age));
            });
            let batch = stats.batches.iter().find(|b| b.emitter == index);
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("particle_sort")
                    .selected_text(format!("sort by {}", sort.column))
                    .show_ui(ui, |ui| {
                        for c in PARTICLE_COLUMNS {
                            ui.selectable_value(&mut sort.column, c.to_string(), *c);
                        }
                    });
                ui.checkbox(&mut sort.descending, "descending");
                if let Some(b) = batch {
                    ui.label(format!("{} / {} live", b.count, b.capacity));
                }
            });
            let Some(batch) = batch else {
                ui.label("no particles yet");
                return;
            };
            let rows = crate::particles::sorted(batch.rows(), sort).unwrap_or_default();
            egui::ScrollArea::both().max_height(360.0).show(ui, |ui| {
                egui::Grid::new("particles")
                    .striped(true)
                    .num_columns(11)
                    .show(ui, |ui| {
                        for h in [
                            "#", "age", "life", "x", "y", "z", "speed", "size", "colour", "rot",
                            "seed",
                        ] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        for r in rows.iter().take(PARTICLE_ROWS) {
                            ui.label(r.index.to_string());
                            ui.label(format!("{:.3}", r.age));
                            ui.label(format!("{:.0}%", r.age_norm * 100.0));
                            for v in r.position.to_array() {
                                ui.label(format!("{v:.3}"));
                            }
                            ui.label(format!("{:.3}", r.velocity.length()));
                            ui.label(format!("{:.3}", r.size));
                            ui.horizontal(|ui| {
                                let [cr, cg, cb, ca] = r.color;
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(12.0, 12.0),
                                    egui::Sense::hover(),
                                );
                                let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0) as u8;
                                ui.painter().rect_filled(
                                    rect,
                                    2.0,
                                    egui::Color32::from_rgb(byte(cr), byte(cg), byte(cb)),
                                );
                                ui.label(format!("{cr:.2} {cg:.2} {cb:.2} {ca:.2}"));
                            });
                            ui.label(format!("{:.2}", r.rotation));
                            ui.label(format!("{:08x}", r.seed));
                            ui.end_row();
                        }
                    });
                if rows.len() > PARTICLE_ROWS {
                    ui.label(format!("… {} more", rows.len() - PARTICLE_ROWS));
                }
            });
        });
    if !open {
        out.push(A::SetParticles(false));
    }
}

/// SFX-207: the lit scenes' floor: a texture set of the textures folder on an uneven floor, its
/// tile and relief, and a rescan of the folder.
fn floor_settings(ui: &mut egui::Ui, s: &EditorState, out: &mut Vec<A>) {
    let mut f = s.floor.clone();
    ui.horizontal(|ui| {
        ui.label("floor").on_hover_text(format!(
            "The PBR and point scenes' floor: a texture set (base colour, normal, roughness, \
             metal, height maps) from {} on an uneven floor, or flat. Add sets as folders of \
             images named like name_diff_2k.jpg, name_nor_gl_2k.exr, name_rough_2k.exr, \
             name_disp_2k.png, then rescan.",
            s.textures_dir.display()
        ));
        egui::ComboBox::from_id_salt("floor")
            .selected_text(f.texture.as_deref().unwrap_or("flat"))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut f.texture, None, "flat");
                for t in &s.texture_sets {
                    ui.selectable_value(&mut f.texture, Some(t.name.clone()), &t.name);
                }
            });
        if ui
            .button("rescan")
            .on_hover_text("List the textures folder again.")
            .clicked()
        {
            out.push(A::RescanTextures);
        }
    });
    ui.add_enabled_ui(f.texture.is_some(), |ui| {
        ui.add(
            egui::Slider::new(&mut f.tile, 0.25..=8.0)
                .logarithmic(true)
                .text("tile m"),
        )
        .on_hover_text("Metres per texture repeat.");
        ui.add(egui::Slider::new(&mut f.relief, 0.0..=0.6).text("relief m"))
            .on_hover_text(
                "How uneven the floor is: metres from the height map's lowest to its highest \
                 value (0 flat). Particles still bounce on the effect's own planes.",
            );
    });
    if f != s.floor {
        out.push(A::SetFloor(f));
    }
}

/// The dock's View tab (SFX-030, SFX-036, SFX-161).
fn view_settings(ui: &mut egui::Ui, s: &EditorState, out: &mut Vec<A>) {
    {
        {
            egui::Grid::new("stats").num_columns(2).show(ui, |ui| {
                ui.label("seed");
                ui.label(format!("{}", s.seed));
                ui.end_row();
                ui.label("lights").on_hover_text(
                    "The effect's lights (over its layers) / its light budget; a cone emitter's \
                     spot counts as one.",
                );
                ui.label(format!(
                    "{} / {} ({} layers)",
                    s.working.light_count(),
                    s.working.light_budget,
                    s.working.lights.len()
                ));
                ui.end_row();
            });
            ui.separator();
            floor_settings(ui, s, out);
            lift_settings(ui, s, out);
            // SFX-208: the scenes' own light, down to a dark surrounding.
            let mut ambient = s.ambient;
            if ui
                .add(
                    egui::Slider::new(&mut ambient, 0.0..=4.0)
                        .text("ambient ×")
                        // A larger value from ctl or a flag stays as it is.
                        .clamping(egui::SliderClamping::Never),
                )
                .on_hover_text(
                    "The scenes' ambient and sky light (0: dark). With lamp × 0 only the \
                     effect's own lights light the scene.",
                )
                .changed()
            {
                out.push(A::SetAmbient(ambient));
            }
            let mut lamp = s.lamp;
            if ui
                .add(
                    egui::Slider::new(&mut lamp, 0.0..=4.0)
                        .text("lamp ×")
                        .clamping(egui::SliderClamping::Never),
                )
                .on_hover_text("The point scene's lamp and the PBR scene's sun (0: off).")
                .changed()
            {
                out.push(A::SetLamp(lamp));
            }
            body_settings(ui, s, out);
            ui.separator();
            let mut on = s.light;
            if ui.checkbox(&mut on, "effect light").changed() {
                out.push(A::SetLight(on));
            }
            let mut x = s.light_scale;
            if ui
                .add(egui::Slider::new(&mut x, 0.0..=8.0).text("light ×"))
                .changed()
            {
                out.push(A::SetLightScale(x));
            }
            let mut debug = s.light_debug;
            if ui
                .checkbox(&mut debug, "light gizmos (G)")
                .on_hover_text(
                    "Draw each effect light: a cross at its place (grey while dark), its radius \
                     and range as spheres, a spot's direction, cones and range, in the light's \
                     colour, to match the lights to the particles.",
                )
                .changed()
            {
                out.push(A::SetLightDebug(debug));
            }
            let mut shapes = s.shape_debug;
            if ui
                .checkbox(&mut shapes, "shape gizmos (J)")
                .on_hover_text(
                    "Draw where each emitter's particles start (its shape's outline at the \
                     emitter) and every field's influence: arrows for gravity, air, a vortex's \
                     axis and swirl, a sphere for a radial field's radius, a grid for a plane, \
                     the bounds and kill regions.",
                )
                .changed()
            {
                out.push(A::SetShapeDebug(shapes));
            }
            let mut particles = s.show_particles;
            if ui
                .checkbox(&mut particles, "particles (N)")
                .on_hover_text(
                    "The Particles window: the selected emitter's particles as a table (place, \
                     speed, size, colour, age, life, seed), sortable; pause and step to follow \
                     them frame by frame.",
                )
                .changed()
            {
                out.push(A::SetParticles(particles));
            }
            let mut p = s.probe;
            ui.checkbox(&mut p.on, "reflection probe").on_hover_text(
                "PBR scene: a live cube of the scene around the flame, particles included, so \
                 nearby metal reflects them (six extra views per update).",
            );
            ui.add_enabled_ui(p.on, |ui| {
                ui.horizontal(|ui| {
                    ui.label("resolution");
                    for r in [64u32, 128, 256, 512] {
                        ui.selectable_value(&mut p.resolution, r, r.to_string());
                    }
                });
                ui.add(egui::Slider::new(&mut p.every_n_frames, 1..=8).text("every n frames"))
                    .on_hover_text(
                        "The whole cube renders once in n frames, its six faces taking turns \
                         (about 6/n a frame, so every frame costs about the same): the cost \
                         control with the resolution. 1 renders all six every frame.",
                    );
                ui.checkbox(&mut p.refresh_on_burst, "refresh on bursts")
                    .on_hover_text(
                        "On a frame an effect within the probe's reach starts, restarts, takes \
                         a new definition or bursts, render all six faces at once, so a flash of \
                         a frame or two is reflected; then the turns go on.",
                    );
                ui.add(
                    egui::Slider::new(&mut p.extent, 0.1..=40.0)
                        .text("box size")
                        .clamping(egui::SliderClamping::Never),
                )
                .on_hover_text("The side of the box the probe lights.");
                ui.checkbox(&mut p.follow, "follow the flame")
                    .on_hover_text(
                        "Centre the probe down the plume instead of on the chrome sphere.",
                    );
                ui.add_enabled(
                    p.follow,
                    egui::Slider::new(&mut p.along, -2.0..=6.0).text("centre down plume"),
                );
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut p.near)
                            .speed(0.01)
                            .prefix("near "),
                    );
                    ui.add(egui::DragValue::new(&mut p.far).speed(1.0).prefix("far "));
                });
            });
            if p != s.probe {
                out.push(A::SetProbe(p));
            }
            let mut n = s.copies;
            if ui
                .add(
                    egui::Slider::new(&mut n, 1..=1024)
                        .logarithmic(true)
                        .text("copies"),
                )
                .changed()
            {
                out.push(A::SetCopies(n));
            }
            ui.separator();
            let mut r = s.render.clone();
            ui.checkbox(&mut r.bloom, "bloom");
            ui.add_enabled_ui(r.bloom, |ui| {
                ui.add(egui::Slider::new(&mut r.bloom_intensity, 0.0..=1.0).text("intensity"));
                ui.add(egui::Slider::new(&mut r.bloom_threshold, 0.0..=4.0).text("threshold"));
                ui.add(
                    egui::Slider::new(&mut r.bloom_threshold_softness, 0.0..=1.0).text("softness"),
                );
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut r.bloom_additive, false, "energy conserving");
                    ui.selectable_value(&mut r.bloom_additive, true, "additive");
                });
            });
            egui::ComboBox::from_label("tonemapping")
                .selected_text(TONEMAPS[r.tonemap.min(TONEMAPS.len() - 1)])
                .show_ui(ui, |ui| {
                    for (i, t) in TONEMAPS.iter().enumerate() {
                        ui.selectable_value(&mut r.tonemap, i, *t);
                    }
                });
            ui.add(
                egui::Slider::new(&mut r.exposure, 4.0..=16.0)
                    .text("exposure EV100")
                    .clamping(egui::SliderClamping::Never),
            );
            ui.horizontal(|ui| {
                ui.label("background");
                // The setting is sRGB (the clear colour is `Color::srgb` of it); egui's picker
                // edits linear RGB. Only an edit writes it back: the picker's round trip is not
                // exact, and a value that drifts would apply the render settings every frame.
                let lin = Color::srgb_from_array(r.background).to_linear();
                let mut rgb = [lin.red, lin.green, lin.blue];
                if egui::color_picker::color_edit_button_rgb(ui, &mut rgb).changed() {
                    r.background = Color::linear_rgb(rgb[0], rgb[1], rgb[2])
                        .to_srgba()
                        .to_f32_array_no_alpha();
                }
            });
            egui::ComboBox::from_label("anti-aliasing")
                .selected_text(r.aa.name())
                .show_ui(ui, |ui| {
                    for a in Aa::ALL {
                        ui.selectable_value(&mut r.aa, a, a.name());
                    }
                });
            if r != s.render {
                out.push(A::SetRender(r));
            }
            egui::CollapsingHeader::new("keys")
                .default_open(false)
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(KEYS).small().monospace());
                });
        }
    }
}

/// The keys, as the README lists them.
pub const KEYS: &str = "\
Up/Down    intensity     Left/Right  LOD
[ ]        time scale    Space       pause
.          step          R           restart
S          next seed     M           motion
Tab        next effect   H           hide windows
V          wire / PBR    L           effect light
B          bloom         T           tonemapping
A          anti-alias    = / -       copies x2 / /2
C          curve editor  E           export
P          probe         F           fps cap
D          descriptions  G           light gizmos
O          reload files  Z           revert
Ctrl+Z     undo          Ctrl+Shift+Z / Ctrl+Y  redo
drag       orbit         wheel       zoom";

/// SFX-280: how high above the floor the preview node stands: the effect's own height
/// (`auto`), or one for the session.
fn lift_settings(ui: &mut egui::Ui, s: &EditorState, out: &mut Vec<A>) {
    let auto = s.lift.is_none();
    ui.horizontal(|ui| {
        let mut on = auto;
        if ui
            .checkbox(
                &mut on,
                format!("lift: the effect's ({})", s.working.preview_height),
            )
            .on_hover_text(
                "How high above the scene's floor the effect's origin is shown: the effect's \
                 own preview height (effect.preview_height, saved with it), or off for a \
                 height of this session only (not saved, no undo step). The camera moves \
                 with it.",
            )
            .changed()
        {
            out.push(A::SetLift(if on {
                None
            } else {
                Some(crate::model::lift(s))
            }));
        }
        let mut h = crate::model::lift(s);
        if ui
            .add_enabled(
                !auto,
                egui::DragValue::new(&mut h)
                    .speed(0.05)
                    .range(0.0..=bevy_simple_effects::simple_effects::MAX_PREVIEW_HEIGHT)
                    .suffix(" up"),
            )
            .changed()
        {
            out.push(A::SetLift(Some(h)));
        }
    });
}

/// SFX-217: the test body's row: how it moves, its speed and size.
fn body_settings(ui: &mut egui::Ui, s: &EditorState, out: &mut Vec<A>) {
    use crate::config::{BODY_SIZE_MAX, BODY_SIZE_MIN, BodyMode, PHYSICS};
    let mut b = s.body;
    ui.horizontal(|ui| {
        ui.label("body").on_hover_text(
            "A sphere moving through the effect, as an obstacle its particles react to.",
        );
        egui::ComboBox::from_id_salt("test_body")
            .selected_text(b.mode.name())
            .show_ui(ui, |ui| {
                for m in BodyMode::ALL {
                    if m == BodyMode::Drop && !PHYSICS {
                        continue;
                    }
                    ui.selectable_value(&mut b.mode, m, m.name());
                }
            });
    });
    // Not clamped: a faster speed from ctl or a flag (up to BODY_SPEED_MAX) stays as it is.
    ui.add(
        egui::Slider::new(&mut b.speed, 0.0..=6.0)
            .text("body speed")
            .clamping(egui::SliderClamping::Never),
    );
    ui.add(
        egui::Slider::new(&mut b.size, BODY_SIZE_MIN..=BODY_SIZE_MAX)
            .text("body size")
            .clamping(egui::SliderClamping::Never),
    );
    if b != s.body {
        out.push(A::SetBody(b));
    }
}

//! The editor's windows driven headlessly: an egui context with AccessKit on, the windows of
//! `simple_effects_editor::ui::windows` run frame by frame, widgets found in the AccessKit tree
//! by role and label and acted on with AccessKit requests (click, set value), as a screen reader
//! would. What a frame returns is the actions the shell would send.

use bevy_egui::egui::{self, accesskit};
use simple_effects_editor::EditorState;
use simple_effects_editor::model::EditorAction;
use simple_effects_editor::ui::{UiScratch, ViewStats, windows};
use std::collections::BTreeMap;

/// One widget of the last frame.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct Widget {
    pub id: accesskit::NodeId,
    pub role: accesskit::Role,
    /// Its own label, else the text of the label beside it in its row.
    pub label: String,
    pub value: Option<f64>,
    /// A combo box's shown choice, a label's text.
    pub text: Option<String>,
    pub disabled: bool,
    pub toggled: Option<bool>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// Its rectangle on the screen.
    pub rect: egui::Rect,
    /// The windows around it, outermost first.
    pub path: Vec<String>,
}

pub struct Harness {
    pub ctx: egui::Context,
    pub scratch: UiScratch,
    pub stats: ViewStats,
    events: Vec<egui::Event>,
    nodes: BTreeMap<accesskit::NodeId, accesskit::Node>,
    root: Option<accesskit::NodeId>,
    pub size: egui::Vec2,
    /// The input's time, a 60th of a second per frame.
    time: f64,
}

impl Default for Harness {
    fn default() -> Self {
        Harness::new()
    }
}

#[allow(dead_code)]
impl Harness {
    pub fn new() -> Self {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        // Headers open and close at once.
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        Harness {
            ctx,
            scratch: UiScratch::default(),
            stats: ViewStats::default(),
            events: Vec::new(),
            nodes: BTreeMap::new(),
            root: None,
            size: egui::vec2(2400.0, 16000.0),
            time: 0.0,
        }
    }

    /// One frame of the windows over `s`: the actions they send.
    pub fn frame(&mut self, s: &EditorState) -> Vec<EditorAction> {
        self.time += 1.0 / 60.0;
        let raw = egui::RawInput {
            time: Some(self.time),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
            events: std::mem::take(&mut self.events),
            ..Default::default()
        };
        let mut out = Vec::new();
        let mut full = self.ctx.run_ui(raw, |ui| {
            out = windows(ui.ctx(), s, &mut self.scratch, &self.stats);
        });
        full.textures_delta.clear();
        if let Some(update) = full.platform_output.accesskit_update {
            if update.tree.is_some() {
                self.nodes.clear();
            }
            for (id, node) in update.nodes {
                self.nodes.insert(id, node);
            }
            if let Some(tree) = update.tree {
                self.root = Some(tree.root);
            }
        }
        out
    }

    /// Frames until the layout settles (windows size themselves on their first frames): no
    /// action without input, but the curve editor's pick of a property when none is selected
    /// (applied to `s`).
    pub fn settle(&mut self, s: &mut EditorState) {
        for _ in 0..4 {
            for a in self.frame(s) {
                assert!(
                    matches!(a, EditorAction::SelectCurve(_)) && s.curve.path.is_none(),
                    "the windows sent {a:?} without input"
                );
                simple_effects_editor::model::update(s, a);
            }
        }
    }

    /// Every widget of the last frame in tree order.
    pub fn widgets(&self) -> Vec<Widget> {
        let mut out = Vec::new();
        if let Some(root) = self.root {
            self.walk(root, &mut Vec::new(), None, &mut out);
        }
        out
    }

    /// A node's text: its label, else its value, else its text runs'.
    fn text(&self, n: &accesskit::Node) -> Option<String> {
        if let Some(l) = n.label().filter(|l| !l.is_empty()) {
            return Some(l.to_string());
        }
        if let Some(v) = n.value().filter(|v| !v.is_empty()) {
            return Some(v.to_string());
        }
        let runs: String = n
            .children()
            .iter()
            .filter_map(|c| self.nodes.get(c))
            .filter(|c| c.role() == accesskit::Role::TextRun)
            .filter_map(|c| c.value())
            .collect();
        (!runs.is_empty()).then_some(runs)
    }

    fn walk(
        &self,
        id: accesskit::NodeId,
        path: &mut Vec<String>,
        outer_label: Option<String>,
        out: &mut Vec<Widget>,
    ) {
        let Some(node) = self.nodes.get(&id) else {
            return;
        };
        let children: Vec<accesskit::NodeId> = node.children().to_vec();
        // A row's label: its first Label, else the label of the row it sits in, for its
        // unlabelled widgets (a drag value, a colour button, a combo box).
        let row_label = children
            .iter()
            .filter_map(|c| self.nodes.get(c))
            .find(|n| n.role() == accesskit::Role::Label)
            .and_then(|n| self.text(n))
            .or(outer_label);
        for c in &children {
            let Some(n) = self.nodes.get(c) else {
                continue;
            };
            if n.role() == accesskit::Role::TextRun {
                continue;
            }
            let own = n.label().map(str::to_string).filter(|l| !l.is_empty());
            let label = match n.role() {
                accesskit::Role::Label => self.text(n),
                accesskit::Role::SpinButton
                | accesskit::Role::ColorWell
                | accesskit::Role::ComboBox => own.clone().or_else(|| row_label.clone()),
                // A text field: its hint (what to type), else its row's label.
                accesskit::Role::TextInput | accesskit::Role::MultilineTextInput => own
                    .clone()
                    .or_else(|| n.placeholder().filter(|p| !p.is_empty()).map(String::from))
                    .or_else(|| row_label.clone()),
                _ => own.clone(),
            };
            out.push(Widget {
                id: *c,
                role: n.role(),
                label: label.unwrap_or_default(),
                value: n.numeric_value(),
                text: n.value().map(str::to_string),
                disabled: n.is_disabled(),
                toggled: n.toggled().map(|t| t == accesskit::Toggled::True),
                min: n.min_numeric_value(),
                max: n.max_numeric_value(),
                rect: n.bounds().map_or(egui::Rect::NOTHING, |b| {
                    egui::Rect::from_min_max(
                        egui::pos2(b.x0 as f32, b.y0 as f32),
                        egui::pos2(b.x1 as f32, b.y1 as f32),
                    )
                }),
                path: path.clone(),
            });
            let pushed = n.role() == accesskit::Role::Window;
            if pushed {
                path.push(own.clone().unwrap_or_default());
            }
            self.walk(*c, path, row_label.clone(), out);
            if pushed {
                path.pop();
            }
        }
    }

    fn request(
        &mut self,
        w: &Widget,
        action: accesskit::Action,
        data: Option<accesskit::ActionData>,
    ) {
        self.events.push(egui::Event::AccessKitActionRequest(
            accesskit::ActionRequest {
                action,
                target_tree: accesskit::TreeId::ROOT,
                target_node: w.id,
                data,
            },
        ));
    }

    /// Clicks `w` and runs a frame.
    pub fn click(&mut self, s: &EditorState, w: &Widget) -> Vec<EditorAction> {
        self.request(w, accesskit::Action::Click, None);
        self.frame(s)
    }

    /// Gives `w` the keyboard focus (a text field) and runs a frame.
    pub fn focus(&mut self, s: &EditorState, w: &Widget) -> Vec<EditorAction> {
        self.request(w, accesskit::Action::Focus, None);
        self.frame(s)
    }

    /// Sets `w`'s value (a slider or drag value) and runs a frame.
    pub fn set_value(&mut self, s: &EditorState, w: &Widget, v: f64) -> Vec<EditorAction> {
        self.request(
            w,
            accesskit::Action::SetValue,
            Some(accesskit::ActionData::NumericValue(v)),
        );
        self.frame(s)
    }

    /// Opens every collapsing header of `window`: each button that sends nothing and changes
    /// the tree when clicked is one (clicked again if that closed it), until no button is left
    /// to try.
    pub fn open_all(&mut self, s: &EditorState, window: &str) {
        let key = |w: &Widget, k: usize| format!("{}/{}#{k}", w.path.join("/"), w.label);
        let keys = |ws: &[Widget]| -> Vec<(String, Widget)> {
            let mut seen: BTreeMap<String, usize> = BTreeMap::new();
            ws.iter()
                .filter(|w| w.role == accesskit::Role::Button && !w.disabled)
                .filter(|w| w.path.first().map(String::as_str) == Some(window))
                .map(|w| {
                    let n = seen
                        .entry(format!("{}/{}", w.path.join("/"), w.label))
                        .or_default();
                    *n += 1;
                    (key(w, *n), w.clone())
                })
                .collect()
        };
        let mut tried = std::collections::BTreeSet::new();
        loop {
            let ws = self.widgets();
            let Some((k, w)) = keys(&ws).into_iter().find(|(k, _)| !tried.contains(k)) else {
                return;
            };
            tried.insert(k);
            let before = ws.len();
            let out = self.click(s, &w);
            self.frame(s);
            let after = self.widgets().len();
            // An emitter's header also selects its emitter.
            let header = out
                .iter()
                .all(|a| matches!(a, EditorAction::SelectEmitter(_)));
            if header && after < before {
                // An open header: open it again.
                self.click(s, &w);
                self.frame(s);
            }
        }
    }

    /// Types `text` into the text field `w` and presses Enter (a single-line field then loses
    /// the focus and sends its edit); runs the frames, returns the last one's actions.
    pub fn type_text(&mut self, s: &EditorState, w: &Widget, text: &str) -> Vec<EditorAction> {
        self.focus(s, w);
        self.select_all(s);
        self.push(egui::Event::Text(text.into()));
        self.frame(s);
        self.key(s, egui::Key::Enter)
    }

    /// Selects every character of the focused text field (Cmd/Ctrl+A); runs a frame.
    pub fn select_all(&mut self, s: &EditorState) -> Vec<EditorAction> {
        for pressed in [true, false] {
            self.events.push(egui::Event::Key {
                key: egui::Key::A,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            });
        }
        self.frame(s)
    }

    /// A key pressed and released; runs a frame.
    pub fn key(&mut self, s: &EditorState, key: egui::Key) -> Vec<EditorAction> {
        for pressed in [true, false] {
            self.events.push(egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        self.frame(s)
    }

    /// Queues raw input for the next frame.
    pub fn push(&mut self, e: egui::Event) {
        self.events.push(e);
    }

    /// Escape: closes an open popup. Runs a frame.
    pub fn escape(&mut self, s: &EditorState) -> Vec<EditorAction> {
        for pressed in [true, false] {
            self.events.push(egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        self.frame(s)
    }

    /// A pointer button at `at` (moved there first); runs a frame.
    pub fn button(
        &mut self,
        s: &EditorState,
        at: egui::Pos2,
        button: egui::PointerButton,
        pressed: bool,
    ) -> Vec<EditorAction> {
        self.events.push(egui::Event::PointerMoved(at));
        self.events.push(egui::Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        self.frame(s)
    }

    /// The pointer moved to `at`; runs a frame.
    pub fn move_to(&mut self, s: &EditorState, at: egui::Pos2) -> Vec<EditorAction> {
        self.events.push(egui::Event::PointerMoved(at));
        self.frame(s)
    }

    /// The widgets of `window` in tree order.
    /// `window` may name several, `|` between them (the toolbar and a dock tab, SFX-161).
    pub fn in_window(&self, window: &str) -> Vec<Widget> {
        let names: Vec<&str> = window.split('|').collect();
        self.widgets()
            .into_iter()
            .filter(|w| w.path.first().is_some_and(|p| names.contains(&p.as_str())))
            .collect()
    }

    /// The one widget of `role` labelled `label` in `window`.
    pub fn get(&self, window: &str, role: accesskit::Role, label: &str) -> Widget {
        let mut v: Vec<Widget> = self
            .in_window(window)
            .into_iter()
            .filter(|w| w.role == role && w.label == label)
            .collect();
        assert_eq!(
            v.len(),
            1,
            "{window}: {role:?} `{label}`: {} found",
            v.len()
        );
        v.remove(0)
    }

    pub fn find(&self, role: accesskit::Role, label: &str) -> Vec<Widget> {
        self.widgets()
            .into_iter()
            .filter(|w| w.role == role && w.label == label)
            .collect()
    }

    /// The one widget of `role` labelled `label`.
    pub fn one(&self, role: accesskit::Role, label: &str) -> Widget {
        let mut v = self.find(role, label);
        assert_eq!(
            v.len(),
            1,
            "{role:?} `{label}`: {} found ({:?})",
            v.len(),
            self.widgets()
                .iter()
                .filter(|w| w.role == role)
                .map(|w| w.label.clone())
                .collect::<Vec<_>>()
        );
        v.remove(0)
    }

    /// A text dump of the tree (for debugging a test).
    pub fn dump(&self) -> String {
        self.widgets()
            .iter()
            .map(|w| {
                format!(
                    "{}{:?} `{}` {:?}{}",
                    "  ".repeat(w.path.len()),
                    w.role,
                    w.label,
                    w.value,
                    if w.disabled { " disabled" } else { "" }
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// One test per shipped preset: `per_preset!(check: a, b)` makes the module `check` with
/// the tests `a` and `b` calling `check("a")` and `check("b")`.
macro_rules! per_preset {
    ($check:ident: $($name:ident),*) => {
        mod $check {
            $(
                // spec: SFX-100
                #[test]
                fn $name() {
                    super::$check(stringify!($name));
                }
            )*
        }
    };
}
pub(crate) use per_preset;

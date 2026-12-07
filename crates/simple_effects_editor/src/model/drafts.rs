//! What is typed in the windows' text fields and not sent yet (SFX-288), pure: the windows
//! report each field they draw, the shell asks for the drafts to send. No egui here.

use super::EditorAction;
use std::collections::{BTreeMap, BTreeSet};

/// One field's text not sent yet, with the action that sends it.
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    /// What the field holds.
    pub text: String,
    /// The edit that sends it, made from the state the field showed.
    pub action: EditorAction,
    /// Its edit was refused, or the state changed under it without it (an agent's undo or
    /// redo): it is made again when its field is drawn, and dropped, not sent, when its field
    /// goes.
    pub stale: bool,
}

/// The windows' drafts by field key, and the fields drawn in the frame going on.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drafts {
    open: BTreeMap<String, Draft>,
    drawn: BTreeSet<String>,
}

impl Drafts {
    /// The text the field `key` holds, while it has a draft.
    pub fn text(&self, key: &str) -> Option<&str> {
        self.open.get(key).map(|d| d.text.as_str())
    }

    /// No draft is kept.
    pub fn is_empty(&self) -> bool {
        self.open.is_empty()
    }

    /// A draft not stale waits: another source's action sends it first.
    pub fn waiting(&self) -> bool {
        self.open.values().any(|d| !d.stale)
    }

    /// The field `key` drawn this frame, holding `typed` for the value `current`, with the
    /// focus or not; `action` makes the edit that sends a text. The edit to send now: the
    /// field's text when it is drawn without the focus and differs from the value. With the
    /// focus a text that differs is kept as the field's draft; one equal to the value is none.
    pub fn field(
        &mut self,
        key: &str,
        focused: bool,
        typed: String,
        current: &str,
        action: impl FnOnce(String) -> EditorAction,
    ) -> Option<EditorAction> {
        self.drawn.insert(key.to_string());
        if typed == current {
            self.open.remove(key);
            return None;
        }
        if focused {
            let action = action(typed.clone());
            self.open.insert(
                key.to_string(),
                Draft {
                    text: typed,
                    action,
                    stale: false,
                },
            );
            return None;
        }
        self.open.remove(key);
        Some(action(typed))
    }

    /// The end of a frame of the windows: the edits of the drafts whose field was not drawn
    /// in it, in key order (a stale one dropped, not sent); the frame's record of drawn fields
    /// cleared.
    pub fn end_frame(&mut self) -> Vec<EditorAction> {
        let drawn = std::mem::take(&mut self.drawn);
        let gone: Vec<String> = self
            .open
            .keys()
            .filter(|k| !drawn.contains(*k))
            .cloned()
            .collect();
        gone.into_iter()
            .filter_map(|k| self.open.remove(&k))
            .filter(|d| !d.stale)
            .map(|d| d.action)
            .collect()
    }

    /// A frame whose output is thrown away (a pass egui discards): its record of drawn fields
    /// cleared, nothing sent.
    pub fn forget_frame(&mut self) {
        self.drawn.clear();
    }

    /// Every draft not stale, taken to be sent before another source acts, in key order.
    pub fn take(&mut self) -> Vec<(String, Draft)> {
        let (stale, fresh): (Vec<_>, Vec<_>) = std::mem::take(&mut self.open)
            .into_iter()
            .partition(|(_, d)| d.stale);
        self.open = stale.into_iter().collect();
        fresh
    }

    /// A draft taken and refused, kept stale: its field still shows it.
    pub fn restore(&mut self, key: String, draft: Draft) {
        self.open.insert(
            key,
            Draft {
                stale: true,
                ..draft
            },
        );
    }

    /// The state changed under the drafts without them (an agent's undo or redo): each is
    /// stale until its field is drawn again.
    pub fn hold(&mut self) {
        for d in self.open.values_mut() {
            d.stale = true;
        }
    }
}

//! The windows' drafts, pure (spec simple_effects.md SFX-288): what a text field holds while
//! it has the focus, and when it is sent.

use simple_effects_editor::Drafts;
use simple_effects_editor::model::EditorAction as A;

fn set(text: String) -> A {
    A::SetText {
        path: "effect.description".into(),
        text,
    }
}

// spec: SFX-288
#[test]
fn a_focused_field_keeps_a_draft_and_sends_it_when_drawn_without_the_focus() {
    let mut d = Drafts::default();
    // Typing: nothing sent, the draft held and shown.
    assert_eq!(d.field("k", true, "ab".into(), "a", set), None);
    assert_eq!(d.text("k"), Some("ab"));
    assert_eq!(d.end_frame(), vec![]);
    // Typed back to the value: no draft.
    assert_eq!(d.field("k", true, "a".into(), "a", set), None);
    assert_eq!(d.text("k"), None);
    assert!(d.is_empty());
    // Drawn without the focus: its edit, once.
    d.field("k", true, "abc".into(), "a", set);
    d.end_frame();
    assert_eq!(
        d.field("k", false, "abc".into(), "a", set),
        Some(set("abc".into()))
    );
    assert!(d.is_empty());
    assert_eq!(d.field("k", false, "a".into(), "a", set), None);
}

// spec: SFX-288
#[test]
fn a_draft_whose_field_was_not_drawn_is_sent_at_the_end_of_the_frame() {
    let mut d = Drafts::default();
    d.field("a", true, "x".into(), "", set);
    d.field("b", true, "y".into(), "", |t| A::SetText {
        path: "b".into(),
        text: t,
    });
    assert_eq!(d.end_frame(), vec![]);
    // Only `b` drawn: `a` goes.
    d.field("b", true, "yz".into(), "", |t| A::SetText {
        path: "b".into(),
        text: t,
    });
    assert_eq!(d.end_frame(), vec![set("x".into())]);
    assert_eq!(d.text("a"), None);
    assert_eq!(d.text("b"), Some("yz"));
    // Nothing drawn: `b` goes too, then nothing is left to send.
    assert_eq!(
        d.end_frame(),
        vec![A::SetText {
            path: "b".into(),
            text: "yz".into()
        }]
    );
    assert_eq!(d.end_frame(), vec![]);
}

// spec: SFX-288
#[test]
fn drafts_are_taken_for_another_source_and_a_refused_one_restored() {
    let mut d = Drafts::default();
    d.field("b", true, "2".into(), "", set);
    d.field("a", true, "1".into(), "", set);
    let taken = d.take();
    assert_eq!(
        taken
            .iter()
            .map(|(k, x)| (k.as_str(), x.text.as_str()))
            .collect::<Vec<_>>(),
        [("a", "1"), ("b", "2")],
        "in key order"
    );
    assert_eq!(taken[0].1.action, set("1".into()));
    assert!(d.is_empty());
    let (k, draft) = taken.into_iter().next().unwrap();
    d.restore(k, draft);
    assert_eq!(d.text("a"), Some("1"));
}

// spec: SFX-288
#[test]
fn a_discarded_pass_sends_nothing_and_forgets_what_it_drew() {
    let mut d = Drafts::default();
    d.field("k", true, "x".into(), "", set);
    d.end_frame();
    // A pass egui throws away drew the field; the pass after it does not: sent then.
    d.field("k", true, "x".into(), "", set);
    d.forget_frame();
    assert_eq!(d.text("k"), Some("x"));
    assert_eq!(d.end_frame(), vec![set("x".into())]);
}

// spec: SFX-288
#[test]
fn a_stale_draft_is_not_sent_and_is_made_anew_when_its_field_is_drawn() {
    let mut d = Drafts::default();
    d.field("k", true, "x".into(), "", set);
    assert!(d.waiting());
    // Taken, refused, restored: stale, still shown, not taken again.
    let (k, draft) = d.take().into_iter().next().unwrap();
    d.restore(k, draft);
    assert_eq!(d.text("k"), Some("x"));
    assert!(!d.waiting());
    assert_eq!(d.take(), vec![]);
    // Its field drawn with the focus: made anew from the state shown, fresh.
    d.end_frame();
    d.field("k", true, "x".into(), "", |t| A::SetText {
        path: "other".into(),
        text: t,
    });
    assert!(d.waiting());
    // Held (an agent's undo under it), then its field gone: dropped, not sent.
    d.end_frame();
    d.hold();
    assert_eq!(d.text("k"), Some("x"));
    assert_eq!(d.end_frame(), vec![]);
    assert!(d.is_empty());
}

// spec: SFX-288
#[test]
fn a_request_waits_for_the_drafts_unless_it_only_undoes_or_redoes() {
    use simple_effects_editor::control::protocol::{After, Plan, defers};
    let apply = |actions: Vec<A>| Plan::Apply {
        actions,
        after: After::Changed,
    };
    let set = apply(vec![A::SetCopies(2)]);
    let undo = apply(vec![A::Undo, A::Redo]);
    let step = Plan::Step { frames: 1 };
    let quit = Plan::Quit;
    // A draft waits: a change waits for it; an undo or a redo alone does not.
    assert!(defers(&set, true, false, false));
    assert!(!defers(&undo, true, false, false));
    assert!(!defers(&step, true, false, false));
    // No draft: nothing waits.
    assert!(!defers(&set, false, false, false));
    // After one waits, every later change or step waits too, in order.
    assert!(defers(&undo, false, true, false));
    assert!(defers(&step, false, true, false));
    assert!(!defers(&quit, true, true, false));
    // Held once: planned now.
    assert!(!defers(&set, true, true, true));
}

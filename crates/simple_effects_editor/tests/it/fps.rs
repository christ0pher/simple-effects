//! The frame limiter's deadlines (spec simple_effects.md SFX-035).

use simple_effects_editor::fps::FrameLimiter;
use std::time::{Duration, Instant};

// spec: SFX-035
#[test]
fn deadlines_keep_a_steady_cadence_and_start_over_when_late() {
    let p = Duration::from_millis(10);
    let t0 = Instant::now();
    let mut l = FrameLimiter::new(Some(p), true);
    // The first frame starts the cadence now.
    assert_eq!(l.deadline(t0), Some(t0));
    // A fast frame waits to the next period.
    assert_eq!(l.deadline(t0 + Duration::from_millis(3)), Some(t0 + p));
    // A slightly late frame does not wait, and the cadence stays.
    assert_eq!(
        l.deadline(t0 + Duration::from_millis(21)),
        Some(t0 + Duration::from_millis(21))
    );
    assert_eq!(
        l.deadline(t0 + Duration::from_millis(22)),
        Some(t0 + Duration::from_millis(30))
    );
    // More than a period behind: the cadence starts over at now.
    let late = t0 + Duration::from_millis(80);
    assert_eq!(l.deadline(late), Some(late));
    assert_eq!(l.deadline(late + Duration::from_millis(1)), Some(late + p));
    // Uncapped: no deadline; a new period starts over.
    l.set_period(None);
    assert_eq!(l.deadline(late), None);
    l.set_period(Some(p));
    assert_eq!(l.deadline(late), Some(late));
}

// spec: SFX-035
#[test]
fn a_limited_loop_runs_at_its_rate() {
    let p = Duration::from_millis(5);
    let mut l = FrameLimiter::new(Some(p), true);
    let start = Instant::now();
    for _ in 0..21 {
        if let Some(d) = l.deadline(Instant::now()) {
            simple_effects_editor::fps::wait_until(d);
        }
    }
    let took = start.elapsed();
    // 20 periods after the first frame, within a generous margin for a loaded machine.
    assert!(took >= Duration::from_millis(99), "{took:?}");
    assert!(took < Duration::from_millis(400), "{took:?}");
}

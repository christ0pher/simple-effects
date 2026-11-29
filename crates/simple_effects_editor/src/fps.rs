//! The window's frame-rate cap (spec `simple_effects.md` SFX-035): vsync off and a small
//! limiter of the editor's own at the end of each frame, which sleeps, then spins to the
//! frame's deadline (`std::time`, no platform code). [`FrameLimiter::deadline`] is the pure
//! part: the deadlines keep a steady cadence and start over when the app falls a frame behind.

use bevy::prelude::*;
use std::time::{Duration, Instant};

/// The limiter's state: the period it holds and the last deadline.
#[derive(Resource, Debug, Clone, Default)]
pub struct FrameLimiter {
    period: Option<Duration>,
    last: Option<Instant>,
    /// Off: offscreen and headless runs (their clock is manual).
    pub enabled: bool,
}

/// What the spin leaves to the end of a wait: the sleep stops this early.
pub const SPIN: Duration = Duration::from_micros(1500);

impl FrameLimiter {
    pub fn new(period: Option<Duration>, enabled: bool) -> Self {
        FrameLimiter {
            period,
            last: None,
            enabled,
        }
    }

    pub fn period(&self) -> Option<Duration> {
        self.period
    }

    /// A new target (none: uncapped); the cadence starts over.
    pub fn set_period(&mut self, period: Option<Duration>) {
        if self.period != period {
            self.period = period;
            self.last = None;
        }
    }

    /// The instant this frame should end at, `now` or later, given it ends `now` (SFX-035): the
    /// last deadline plus the period; the first frame, and a frame more than a period late,
    /// start the cadence at `now`. None without a period.
    pub fn deadline(&mut self, now: Instant) -> Option<Instant> {
        let p = self.period?;
        let next = match self.last {
            Some(last) if last + p + p >= now => last + p,
            _ => now,
        };
        self.last = Some(next);
        Some(next.max(now))
    }
}

/// Waits until `deadline`: a sleep to [`SPIN`] before it, then a spin.
pub fn wait_until(deadline: Instant) {
    let now = Instant::now();
    if deadline > now + SPIN {
        std::thread::sleep(deadline - now - SPIN);
    }
    while Instant::now() < deadline {
        std::hint::spin_loop();
    }
}

/// The last system of a frame: hold the frame to the limiter's period.
pub fn limit_frame(mut limiter: ResMut<FrameLimiter>) {
    if !limiter.enabled {
        return;
    }
    if let Some(deadline) = limiter.deadline(Instant::now()) {
        wait_until(deadline);
    }
}

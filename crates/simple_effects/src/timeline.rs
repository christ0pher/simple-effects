//! Timeline scrubbing (spec `simple_effects.md` SFX-139): an effect played from its start at a
//! fixed step, with a snapshot of the instance every few steps, so any moment can be shown
//! again quickly and exactly. A seek to a moment is the instance a fresh one becomes after the
//! same number of steps, bit for bit: a snapshot is a clone, and the rest is played as before.

use crate::effect::{EffectInstance, Inputs};
use glam::Affine3A;

/// Snapshots of one effect played at a fixed step from its start.
#[derive(Debug, Clone)]
pub struct Timeline {
    /// Seconds per step.
    dt: f32,
    /// Steps between snapshots.
    every: u32,
    /// `snapshots[k]` is the instance after `k · every` steps.
    snapshots: Vec<EffectInstance>,
    /// The snapshots kept at most (the oldest stays, the later ones are made again).
    limit: usize,
}

impl Timeline {
    /// A timeline of `start` (the instance as it is before its first update; its definition and
    /// seed decide everything) played `dt` seconds a step, a snapshot every `every` steps (at
    /// least 1), at most `limit` snapshots kept (at least 1).
    pub fn new(start: EffectInstance, dt: f32, every: u32, limit: usize) -> Self {
        Timeline {
            dt,
            every: every.max(1),
            snapshots: vec![start],
            limit: limit.max(1),
        }
    }

    pub fn dt(&self) -> f32 {
        self.dt
    }

    /// The steps a seek to `seconds` plays: `round(seconds / dt)`, at least 0.
    pub fn steps(&self, seconds: f32) -> u32 {
        (seconds / self.dt).round().max(0.0) as u32
    }

    /// The snapshots made so far.
    pub fn snapshots(&self) -> usize {
        self.snapshots.len()
    }

    /// The instance after [`Self::steps`]`(seconds)` steps, each `update(dt, inputs,
    /// transform(time after the step))`: from the latest snapshot at or before it, recording
    /// new snapshots on the way (within the limit).
    pub fn seek(
        &mut self,
        seconds: f32,
        inputs: &Inputs,
        transform: impl Fn(f32) -> Affine3A,
    ) -> EffectInstance {
        let n = self.steps(seconds);
        let k = ((n / self.every) as usize).min(self.snapshots.len() - 1);
        let mut fx = self.snapshots[k].clone();
        let mut done = k as u32 * self.every;
        while done < n {
            done += 1;
            fx.update(self.dt, inputs, transform(done as f32 * self.dt));
            if done.is_multiple_of(self.every)
                && (done / self.every) as usize == self.snapshots.len()
                && self.snapshots.len() < self.limit
            {
                self.snapshots.push(fx.clone());
            }
        }
        fx
    }
}

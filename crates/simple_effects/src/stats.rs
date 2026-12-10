//! Numbers about an effect without drawing it (spec `simple_effects.md` SFX-304, SFX-305): a
//! headless run of a definition at fixed steps, summarised per emitter (how many particles
//! live, whether the pool fills, where they go, when the effect empties) with a fingerprint of
//! everything it would draw, so an agent or a test can judge an effect from numbers and see
//! whether a change changed anything. Pure and deterministic (SFX-012): the same definition,
//! configuration and seed give the same stats.

use crate::effect::{EffectDef, EffectInstance, Inputs};
use crate::emitter::Space;
use crate::prop::Prop;
use crate::quick::ControlValues;
use glam::{Affine3A, Vec3, Vec4};
use std::sync::Arc;

/// How a run is made.
#[derive(Debug, Clone, PartialEq)]
pub struct RunConfig {
    /// How long it runs, seconds ([`default_seconds`] for a definition's own length).
    pub seconds: f32,
    /// The step, seconds.
    pub dt: f32,
    pub seed: u64,
    pub inputs: Inputs,
    /// The definition's controls at these values (empty: their defaults).
    pub controls: ControlValues,
    /// The effect's velocity, units a second: the instance moves along it from the origin
    /// (zero: it stands still). Emitters that emit by distance need it.
    pub motion: Vec3,
}

/// The default step: 1/60 s.
pub const DT: f32 = 1.0 / 60.0;
/// The longest run [`default_seconds`] gives.
pub const MAX_SECONDS: f32 = 20.0;
/// A loop's default run.
pub const LOOP_SECONDS: f32 = 6.0;
/// How often [`Stats::live_curve`] samples, seconds.
pub const CURVE_STEP: f32 = 0.1;

impl RunConfig {
    /// A run of `def`'s own length ([`default_seconds`]) at 1/60 s, seed 1, full intensity.
    pub fn of(def: &EffectDef) -> Self {
        RunConfig {
            seconds: default_seconds(def),
            dt: DT,
            seed: 1,
            inputs: Inputs::default(),
            controls: ControlValues::default(),
            motion: Vec3::ZERO,
        }
    }
}

/// The largest value a property can take by its keys (a constant's value; the largest key of
/// a curve or of any inner curve). Curves between keys are taken not to overshoot them.
pub fn peak(p: &Prop<f32>) -> f32 {
    match p {
        Prop::Const(v) => *v,
        Prop::Curve { curve, .. } => curve
            .keys()
            .iter()
            .map(|k| k.value)
            .fold(f32::MIN, f32::max),
        Prop::Curve2 { curves, .. } => curves
            .curves()
            .iter()
            .flat_map(|(_, c)| c.keys().iter().map(|k| k.value))
            .fold(f32::MIN, f32::max),
    }
}

/// The largest value of each component a colour property can take by its keys.
pub fn peak4(p: &Prop<Vec4>) -> Vec4 {
    let all: Vec<Vec4> = match p {
        Prop::Const(v) => vec![*v],
        Prop::Curve { curve, .. } => curve.keys().iter().map(|k| k.value).collect(),
        Prop::Curve2 { curves, .. } => curves
            .curves()
            .iter()
            .flat_map(|(_, c)| c.keys().iter().map(|k| k.value))
            .collect(),
    };
    all.into_iter().fold(Vec4::splat(f32::MIN), Vec4::max)
}

/// The longest a particle of `def` lives by its keys: each emitter's lifetime peak times
/// `1 + lifetime_jitter`, the largest of them (0 without emitters).
pub fn longest_life(def: &EffectDef) -> f32 {
    def.emitters
        .iter()
        .map(|e| peak(&e.lifetime).max(0.0) * (1.0 + e.lifetime_jitter.max(0.0)))
        .fold(0.0, f32::max)
}

/// A run's default length: a one-shot's duration plus its longest life plus half a second, a
/// loop's [`LOOP_SECONDS`] (plus its prewarm is not needed: the first update plays it); at most
/// [`MAX_SECONDS`].
pub fn default_seconds(def: &EffectDef) -> f32 {
    match def.duration {
        Some(d) => (d + longest_life(def) + 0.5).min(MAX_SECONDS),
        None => LOOP_SECONDS,
    }
}

/// One emitter's numbers over a run.
#[derive(Debug, Clone, PartialEq)]
pub struct EmitterStats {
    pub name: String,
    pub enabled: bool,
    pub capacity: u32,
    /// The most particles alive after a step.
    pub peak_live: u32,
    /// The mean of the live particles over the steps.
    pub mean_live: f32,
    /// The steps that ended with the pool full (a full pool refuses the next births).
    pub full_steps: u32,
    /// The time of the first and the last step that ended with particles alive.
    pub first_live: Option<f32>,
    pub last_live: Option<f32>,
    /// The most quads drawn after a step (ribbon joints, a beam's segments: no particles).
    pub peak_drawn: u32,
    /// The box of every live particle's position over the run, in the effect's frame.
    pub bounds: Option<(Vec3, Vec3)>,
    /// Particle-steps with the particle below the floor (`y < -preview_height - 0.01`), and all
    /// particle-steps.
    pub below_floor: u64,
    pub particle_steps: u64,
}

/// A run's numbers (SFX-304).
#[derive(Debug, Clone, PartialEq)]
pub struct Stats {
    pub seconds: f32,
    pub steps: u32,
    /// The run's motion (`RunConfig::motion`).
    pub motion: Vec3,
    /// When the effect finished (a one-shot over and every particle dead), if it did.
    pub finished_at: Option<f32>,
    /// The most particles alive in all emitters after a step.
    pub peak_live: u32,
    /// The most lights the effect cast after a step.
    pub peak_lights: u32,
    /// All emitters' live particles every [`CURVE_STEP`] seconds, each at the step nearest it
    /// (the first whose time is past it less half a step).
    pub live_curve: Vec<u32>,
    pub emitters: Vec<EmitterStats>,
    /// A hash (FNV-1a, 64 bits) of how each emitter is drawn (its appearance as the instance
    /// runs it, controls applied: look, look parameters, facing, blend, …) and of every step's
    /// drawn data (each batch's count and floats' bits) and lights (count, intensity and
    /// position bits): equal runs draw the same.
    pub fingerprint: u64,
}

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv(h: &mut u64, word: u32) {
    for b in word.to_le_bytes() {
        *h ^= u64::from(b);
        *h = h.wrapping_mul(FNV_PRIME);
    }
}

/// Runs `def` headless as `cfg` says, from a fresh instance at the origin (moving along
/// `cfg.motion`), and returns its numbers (SFX-304). Positions are taken in the effect's frame
/// at its start (a moving effect's particles trail behind it). Pure.
pub fn run(def: &EffectDef, cfg: &RunConfig) -> Stats {
    let def = Arc::new(def.clone());
    let mut inst = EffectInstance::with_controls(def.clone(), cfg.seed, cfg.controls.clone());
    let dt = if cfg.dt.is_finite() && cfg.dt > 0.0 {
        cfg.dt
    } else {
        DT
    };
    let steps = ((cfg.seconds.max(0.0) / dt).round() as u32).max(1);
    let floor = -def.preview_height - 0.01;
    let n = def.emitters.len();
    let mut emitters: Vec<EmitterStats> = def
        .emitters
        .iter()
        .map(|e| EmitterStats {
            name: e.name.clone(),
            enabled: e.enabled,
            capacity: e.capacity,
            peak_live: 0,
            mean_live: 0.0,
            full_steps: 0,
            first_live: None,
            last_live: None,
            peak_drawn: 0,
            bounds: None,
            below_floor: 0,
            particle_steps: 0,
        })
        .collect();
    let mut sums = vec![0u64; n];
    let mut stats = Stats {
        seconds: steps as f32 * dt,
        steps,
        motion: cfg.motion,
        finished_at: None,
        peak_live: 0,
        peak_lights: 0,
        live_curve: Vec::new(),
        emitters: Vec::new(),
        fingerprint: FNV_OFFSET,
    };
    for e in &inst.running().emitters {
        for b in format!("{:?}", e.appearance).bytes() {
            stats.fingerprint ^= u64::from(b);
            stats.fingerprint = stats.fingerprint.wrapping_mul(FNV_PRIME);
        }
    }
    let mut next_sample = CURVE_STEP;
    for step in 1..=steps {
        let t = step as f32 * dt;
        let place = Affine3A::from_translation(cfg.motion * t);
        inst.update(dt, &cfg.inputs, place);
        let mut total = 0u32;
        for (e, s) in emitters.iter_mut().enumerate() {
            let pool = inst.pool(e);
            let live = pool.len() as u32;
            total += live;
            sums[e] += u64::from(live);
            s.peak_live = s.peak_live.max(live);
            if live > 0 {
                s.first_live.get_or_insert(t);
                s.last_live = Some(t);
                if live as usize >= pool.capacity() {
                    s.full_steps += 1;
                }
            }
            for p in &pool.position {
                let (lo, hi) = s.bounds.get_or_insert((*p, *p));
                *lo = lo.min(*p);
                *hi = hi.max(*p);
                s.particle_steps += 1;
                if p.y < floor {
                    s.below_floor += 1;
                }
            }
        }
        for b in inst.batches() {
            if let Some(s) = emitters.get_mut(b.emitter) {
                s.peak_drawn = s.peak_drawn.max(b.count);
            }
            fnv(&mut stats.fingerprint, b.emitter as u32);
            fnv(&mut stats.fingerprint, b.count);
            for v in &b.data {
                fnv(&mut stats.fingerprint, v.to_bits());
            }
        }
        let lights = inst.lights();
        fnv(&mut stats.fingerprint, lights.len() as u32);
        for l in lights {
            fnv(&mut stats.fingerprint, l.intensity.to_bits());
            for c in l.position.to_array() {
                fnv(&mut stats.fingerprint, c.to_bits());
            }
        }
        stats.peak_lights = stats.peak_lights.max(lights.len() as u32);
        stats.peak_live = stats.peak_live.max(total);
        if t + dt * 0.5 >= next_sample {
            stats.live_curve.push(total);
            next_sample += CURVE_STEP;
        }
        if stats.finished_at.is_none() && inst.is_finished() {
            stats.finished_at = Some(t);
        }
    }
    for (s, sum) in emitters.iter_mut().zip(sums) {
        s.mean_live = sum as f32 / steps as f32;
    }
    stats.emitters = emitters;
    stats
}

/// Where most of an effect's particles are at `moments` (seconds) of a run like [`run`]'s
/// (SFX-309): every live particle at those steps, per axis from the `(1 - share) / 2` to the
/// `(1 + share) / 2` quantile (nearest rank) of their places, so a few strays do not set the
/// box, joined with the whole box of every shaded mesh emitter's particles then, their meshes'
/// reach included (a shaded surface is few and large: its centre is not where it is seen); in
/// the world (a local emitter's particles through the instance's place); `None` when none is
/// alive then. Pure.
pub fn spread(
    def: &EffectDef,
    cfg: &RunConfig,
    moments: &[f32],
    share: f32,
) -> Option<(Vec3, Vec3)> {
    let def = Arc::new(def.clone());
    let mut inst = EffectInstance::with_controls(def.clone(), cfg.seed, cfg.controls.clone());
    let dt = if cfg.dt.is_finite() && cfg.dt > 0.0 {
        cfg.dt
    } else {
        DT
    };
    let mut at: Vec<u32> = moments
        .iter()
        .map(|t| (t.max(0.0) / dt).round() as u32)
        .collect();
    at.sort_unstable();
    at.dedup();
    let last = at.last().copied()?;
    let mut places: Vec<Vec3> = Vec::new();
    let mut meshes: Option<(Vec3, Vec3)> = None;
    for step in 1..=last.max(1) {
        let t = step as f32 * dt;
        let frame = Affine3A::from_translation(cfg.motion * t);
        inst.update(dt, &cfg.inputs, frame);
        if at.binary_search(&step).is_ok() {
            for (e, emitter) in def.emitters.iter().enumerate() {
                // In the world, where the camera is: a local emitter's particles through the
                // instance's place.
                let pool = &inst.pool(e).position;
                match emitter.space {
                    Space::World => places.extend(pool.iter().copied()),
                    Space::Local => places.extend(pool.iter().map(|p| frame.transform_point3(*p))),
                }
                // A shaded surface is drawn whole: few and large, its centre is not where it
                // is seen (lit meshes, debris, stay points, so a stray does not set the box).
                let appearance = &emitter.appearance;
                if appearance.mesh.is_none() || appearance.shade.is_none() {
                    continue;
                }
                if let Some((a, b)) = inst.batches().get(e).and_then(|b| b.bounds) {
                    meshes = Some(match meshes {
                        None => (a, b),
                        Some((lo, hi)) => (lo.min(a), hi.max(b)),
                    });
                }
            }
        }
    }
    if places.is_empty() {
        return None;
    }
    let share = share.clamp(0.0, 1.0);
    let axis = |f: fn(&Vec3) -> f32| {
        let mut v: Vec<f32> = places.iter().map(f).collect();
        v.sort_by(f32::total_cmp);
        let rank = |q: f32| v[((q * (v.len() - 1) as f32).round() as usize).min(v.len() - 1)];
        (rank((1.0 - share) * 0.5), rank((1.0 + share) * 0.5))
    };
    let (x, y, z) = (axis(|p| p.x), axis(|p| p.y), axis(|p| p.z));
    let (lo, hi) = (Vec3::new(x.0, y.0, z.0), Vec3::new(x.1, y.1, z.1));
    Some(match meshes {
        Some((a, b)) if a.is_finite() && b.is_finite() => (lo.min(a), hi.max(b)),
        _ => (lo, hi),
    })
}

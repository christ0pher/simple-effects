//! Variations of a definition for an agent to choose from (spec docs/spec.md SFX-311):
//! a parameter swept over values (a wedge, as in Houdini's PDG), and random mutations of the
//! tunable numbers within their typical ranges. Pure and deterministic: the same definition,
//! seed and amount give the same variations.

use crate::effect::EffectDef;
use crate::param::{self, Param, ParamError, ParamKind};
use crate::rng::Rng;

/// `def` with `path` set to each of `steps` values from `from` to `to` (evenly, both ends
/// included; one step: `from`), each checked by [`param::validate`] (SFX-311).
pub fn sweep(
    def: &EffectDef,
    path: &str,
    from: f32,
    to: f32,
    steps: u32,
) -> Result<Vec<(f32, EffectDef)>, ParamError> {
    let steps = steps.max(1);
    (0..steps)
        .map(|k| {
            let t = if steps == 1 {
                0.0
            } else {
                k as f32 / (steps - 1) as f32
            };
            let v = from + (to - from) * t;
            let mut d = def.clone();
            param::set(&mut d, path, v)?;
            param::validate(&d).map_err(|e| ParamError::Invalid {
                path: path.to_string(),
                reason: e.first().map(|e| e.to_string()).unwrap_or_default(),
            })?;
            Ok((v, d))
        })
        .collect()
}

/// The range [`mutate`] moves a parameter in: its typical range, else its kind's suggested
/// one.
pub fn range(p: &Param) -> Option<(f32, f32)> {
    let r = match p.kind {
        ParamKind::Float { min, max } => p.typical.or(Some((min, max))),
        _ => None,
    };
    r.filter(|(lo, hi)| hi > lo && lo.is_finite() && hi.is_finite())
}

/// Whether a parameter is one [`mutate`] may change (SFX-311): a non-structural number with a
/// [`range`], not a key's time or a burst's (they order keys and moments), not the effect's
/// own timing or its preview's place, not a control's, not the simple panel's (`quick`: a
/// view over the others).
pub fn mutable(p: &Param) -> bool {
    let last = p.path.rsplit('.').next().unwrap_or("");
    !p.structural
        && range(p).is_some()
        && !matches!(
            last,
            "t" | "time" | "preview_height" | "prewarm" | "duration"
        )
        && !p.path.starts_with("control.")
        && !p.path.starts_with("effect.")
        && !p.path.contains(".quick.")
}

/// `def` with about `share` of its [`mutable`] numbers each moved by up to `amount` of its
/// [`range`]'s width (uniformly either way) and kept inside that range (or where it was, if it
/// was outside), drawn from
/// `Rng::new(seed, 0x5eed)` in parameter order (SFX-311). A result that would not validate
/// keeps the number it had. Returns the variation and the paths it changed.
pub fn mutate(def: &EffectDef, seed: u64, amount: f32, share: f32) -> (EffectDef, Vec<String>) {
    let mut rng = Rng::new(seed, 0x5eed);
    let mut d = def.clone();
    let mut changed = Vec::new();
    for p in param::params(def).into_iter().filter(mutable) {
        let pick = rng.next_f32();
        let u = rng.range(-1.0, 1.0);
        if pick >= share {
            continue;
        }
        let (lo, hi) = range(&p).unwrap_or((p.value, p.value));
        let v = (p.value + u * amount * (hi - lo)).clamp(lo.min(p.value), hi.max(p.value));
        if v == p.value {
            continue;
        }
        let before = d.clone();
        if param::set(&mut d, &p.path, v).is_ok() && param::validate(&d).is_ok() {
            changed.push(p.path.clone());
        } else {
            d = before;
        }
    }
    (d, changed)
}

//! Whole-effect edits by intent (spec docs/spec.md SFX-313): `rescale` (everything bigger or
//! smaller, the same in its own time), `retime` (everything slower or faster, the same in its
//! own space), `make_loop` and `make_one_shot`. They act through the parameter tree, by each
//! parameter's unit, so a new parameter with a unit follows without code here. Pure.

use crate::effect::EffectDef;
use crate::param::{self, ParamKind};
use crate::quick::{ControlKind, MapMode};
use std::collections::BTreeMap;

/// How a unit scales with a length factor `f` (SFX-313): its power of `f`, `None` when the
/// unit is not a length's. A noise's scroll (`noise units/s`) is in the noise's own units,
/// which a rescale stretches with its frequency, so it is not a length; nor is a mesh's
/// `per unit` (per unit of the mesh, which the particle's size scales).
pub fn length_power(unit: &str) -> Option<i32> {
    Some(match base(unit) {
        "units" | "units/s" | "units/s²" | "units above the floor" => 1,
        "particles/unit" | "1/unit" | "1/units" => -1,
        // A light's lumens: the same light at f times the distance.
        "lm" => 2,
        _ => return None,
    })
}

/// How a unit scales with a time factor `f` (SFX-313): its power of `f`, `None` when it is not
/// a time's: seconds 1, anything per second (`units/s`, `1/s`, `rad/s`, `turns/s`, …) −1, per
/// second squared −2.
pub fn time_power(unit: &str) -> Option<i32> {
    let u = base(unit);
    if u == "s" {
        Some(1)
    } else if u.ends_with("/s²") {
        Some(-2)
    } else if u.ends_with("/s") {
        Some(-1)
    } else {
        None
    }
}

/// A unit without its note in brackets (`s (0 = forever)` is `s`).
fn base(unit: &str) -> &str {
    unit.split(" (").next().unwrap_or(unit).trim()
}

/// The unit a parameter's number is in, with what its documentation leaves to the definition
/// resolved: an animated value's is its number's, a radial field's strength is `1/s` with an
/// approach and `units/s²` without.
fn resolve(
    unit: &str,
    path: &str,
    def: &EffectDef,
    units: &BTreeMap<String, (String, f32)>,
) -> String {
    if unit == "as its number" {
        // `E.animate[i].value…`: the unit of `E.<the animation's path>`.
        let animated = path.split_once(".animate[").and_then(|(name, rest)| {
            let i: usize = rest.split(']').next()?.parse().ok()?;
            let e = def.emitters.iter().find(|e| e.name == name)?;
            Some(format!("{name}.{}", e.animate.get(i)?.path))
        });
        return animated
            .and_then(|a| units.get(&a))
            .map(|(u, _)| u.clone())
            .unwrap_or_default();
    }
    if unit.starts_with("units/s² (approach") {
        let approach = path
            .find(".strength")
            .and_then(|i| units.get(&format!("{}.approach", &path[..i])))
            .map_or(0.0, |(_, v)| *v);
        return if approach > 0.0 { "1/s" } else { "units/s²" }.into();
    }
    unit.to_string()
}

/// The power of `f` a parameter's number scales with, by `power` over its resolved unit; a
/// curve's slope (`A per B`) is A's power less B's.
fn power_of(
    unit: &str,
    path: &str,
    def: &EffectDef,
    units: &BTreeMap<String, (String, f32)>,
    power: fn(&str) -> Option<i32>,
) -> Option<i32> {
    match unit.rsplit_once(" per ") {
        Some((a, b)) if !a.is_empty() => {
            let (pa, pb) = (power(&resolve(a, path, def, units)), power(b));
            (pa.is_some() || pb.is_some()).then(|| pa.unwrap_or(0) - pb.unwrap_or(0))
        }
        _ => power(&resolve(unit, path, def, units)),
    }
}

/// Whether `path` is the size of an emitter whose size is in pixels (`screen_size`): not a
/// length of the world.
fn pixel_size(def: &EffectDef, path: &str) -> bool {
    def.emitters.iter().any(|e| {
        e.appearance.screen_size
            && path
                .strip_prefix(&e.name)
                .and_then(|r| r.strip_prefix(".size"))
                .is_some_and(|r| r.is_empty() || r.starts_with('.') || r.starts_with('['))
    })
}

fn scale_by(def: &EffectDef, f: f32, power: fn(&str) -> Option<i32>) -> Result<EffectDef, String> {
    if !(f.is_finite() && f > 0.0) {
        return Err(format!("the factor must be above 0, not {f}"));
    }
    let list = param::params(def);
    let units: BTreeMap<String, (String, f32)> = list
        .iter()
        .map(|p| (p.path.clone(), (p.unit.clone(), p.value)))
        .collect();
    let mut out = def.clone();
    // Growing, the later of an ordered pair (a curve's keys, a range's ends) moves first, so
    // neither is held by the other's old place; shrinking, the earlier.
    let order: Vec<&param::Param> = if f > 1.0 {
        list.iter().rev().collect()
    } else {
        list.iter().collect()
    };
    for p in order {
        if p.structural
            || !matches!(p.kind, ParamKind::Float { .. })
            || p.value == 0.0
            || p.path.starts_with("control.")
            || pixel_size(def, &p.path)
        {
            continue;
        }
        let Some(k) = power_of(&p.unit, &p.path, def, &units, power) else {
            continue;
        };
        if k == 0 {
            continue;
        }
        let v = p.value * f.powi(k);
        param::set(&mut out, &p.path, v).map_err(|e| format!("{}: {e}", p.path))?;
    }
    // Controls (SFX-066): a slider's numbers in its own unit, and its targets' mappings so that
    // each target, at any slider value, is the old one at the matching value scaled as its
    // own unit says.
    for c in &mut out.controls {
        let ControlKind::Slider {
            min,
            max,
            default,
            value,
        } = &mut c.kind
        else {
            continue;
        };
        let cp = power(base(&c.unit)).unwrap_or(0);
        let fc = f.powi(cp);
        for x in [min, max, default, value] {
            *x *= fc;
        }
        c.vary.amount *= fc;
        for t in &mut c.targets {
            let tp = units
                .get(&t.path)
                .and_then(|(u, _)| power_of(u, &t.path, def, &units, power))
                .unwrap_or(0);
            match t.mode {
                MapMode::Set => {
                    t.scale *= f.powi(tp - cp);
                    t.offset *= f.powi(tp);
                }
                MapMode::Multiply | MapMode::Divide => t.scale /= fc,
            }
        }
    }
    Ok(out)
}

/// `def` `f` times as big (SFX-313): every length (`units`, `units/s`, `units/s²`, the
/// preview's height) times `f`, every per-length (`particles/unit`, `1/unit`) over `f`, every
/// light's lumens times `f²`, a curve's slopes by their value's and input's units; a slider
/// control's numbers by its own unit and its targets' mappings to match.
pub fn rescale(def: &EffectDef, f: f32) -> Result<EffectDef, String> {
    scale_by(def, f, length_power)
}

/// `def` taking `f` times as long (SFX-313): every time in seconds (lifetimes, durations,
/// burst times and repeats, prewarm, smoothing, stretch, keys over seconds) times `f`, every
/// rate per second over `f`, every acceleration over `f²`; slopes and controls as
/// [`rescale`]. Keys over a particle's life fraction keep their places.
pub fn retime(def: &EffectDef, f: f32) -> Result<EffectDef, String> {
    scale_by(def, f, time_power)
}

/// The longest a particle of `def` lives (its emitters' peak lifetimes with their jitter).
fn longest_life(def: &EffectDef) -> f32 {
    crate::stats::longest_life(def)
}

/// `def` as a loop (SFX-313): no duration, and every burst that fires once repeats every
/// `period` seconds: the effect's old duration, else its longest life and latest burst, at
/// least a tenth of a second.
pub fn make_loop(def: &EffectDef) -> EffectDef {
    let mut out = def.clone();
    let latest = def
        .emitters
        .iter()
        .flat_map(|e| e.bursts.iter().map(|b| b.time))
        .fold(0.0f32, f32::max);
    let period = def.duration.unwrap_or(longest_life(def) + latest).max(0.1);
    out.duration = None;
    for e in &mut out.emitters {
        for b in &mut e.bursts {
            if b.repeat.is_none() {
                b.repeat = Some(period);
            }
        }
    }
    out
}

/// `def` as a one-shot of `duration` seconds (SFX-313): its emission stops then and it ends
/// when its last particle dies; bursts keep their repeats (they stop with it).
pub fn make_one_shot(def: &EffectDef, duration: f32) -> Result<EffectDef, String> {
    if !(duration.is_finite() && duration > 0.0) {
        return Err(format!("the duration must be above 0, not {duration}"));
    }
    let mut out = def.clone();
    out.duration = Some(duration);
    Ok(out)
}

//! An emitter's animations (spec `simple_effects.md` SFX-165): numbers of its shape and fields
//! driven by properties each update, as alchemy's ramps over a node's age drive every number of
//! its emitters and fields. Pure: the definition never changes; an update runs on a copy.

use crate::effect::EffectDef;
use crate::emitter::{EmitterDef, FieldSpace, Space};
use crate::field::Field;
use crate::param::{self, ParamKind};
use crate::prop::Ctx;
use glam::Quat;
use std::borrow::Cow;

/// Whether `path` (without the emitter's name) names a number of `def`'s shape or fields an
/// animation may drive (SFX-165): a `Float` or `Int` parameter whose path starts with `shape.`
/// or `fields[`, or its offset or orientation (SFX-167), not a key's or an inner curve's.
pub fn animatable(def: &EmitterDef, path: &str) -> bool {
    animatable_paths(def).iter().any(|p| p == path)
}

/// Every path an animation of `def` may drive, in the parameter list's order (SFX-165).
pub fn animatable_paths(def: &EmitterDef) -> Vec<String> {
    let alone = EffectDef::new("animate").emitter(def.clone());
    let prefix = format!("{}.", def.name);
    param::numbers(&alone)
        .into_iter()
        .filter(|p| matches!(p.kind, ParamKind::Float { .. } | ParamKind::Int { .. }))
        .filter_map(|p| p.path.strip_prefix(&prefix).map(str::to_string))
        .filter(|p| {
            p.starts_with("shape.")
                || p.starts_with("fields[")
                || p.starts_with("offset.")
                || p.starts_with("orientation.")
                || p.starts_with("strip.")
        })
        .filter(|p| !p.contains(".keys[") && !p.contains(".curves["))
        .collect()
}

/// `def` as one update runs it (SFX-165): with no animations itself, else a copy with each
/// animation's value at `ctx` set into its number, in order (a value `param::set` refuses
/// leaves the number as it was).
pub fn apply<'a>(def: &'a EmitterDef, ctx: &Ctx) -> Cow<'a, EmitterDef> {
    if def.animate.is_empty() {
        return Cow::Borrowed(def);
    }
    let mut alone = EffectDef::new("animate").emitter(def.clone());
    for a in &def.animate {
        let v = a.value.eval(ctx);
        param::set_number(&mut alone, &format!("{}.{}", def.name, a.path), v);
    }
    Cow::Owned(alone.emitters.remove(0))
}

/// The emitter as one update runs it, when that differs from `def` (SFX-165, SFX-168): its
/// animations applied, then, with `field_space: Effect` (and not `Space::Local`), its gravity
/// and air wind turned by `rotation`, the instance's. None: the update runs `def` itself.
pub fn for_update(def: &EmitterDef, ctx: &Ctx, rotation: Quat) -> Option<EmitterDef> {
    for_update_with(def, ctx, rotation, &[None; crate::target::MAX_TARGETS])
}

/// [`for_update`] of an instance with target points (SFX-235): after the animations, the
/// emitter's followed vectors are set to their `targets` (in the instance's space; those
/// given).
pub fn for_update_with(
    def: &EmitterDef,
    ctx: &Ctx,
    rotation: Quat,
    targets: &crate::target::Targets,
) -> Option<EmitterDef> {
    let turn = def.field_space == FieldSpace::Effect
        && def.space != Space::Local
        && def
            .fields
            .iter()
            .any(|f| matches!(f, Field::Gravity(_) | Field::Air { .. }));
    let follow = crate::target::follows(def, targets);
    if def.animate.is_empty() && !turn && !follow {
        return None;
    }
    let mut copy = apply(def, ctx).into_owned();
    if follow {
        crate::target::apply(&mut copy, targets);
    }
    if turn {
        for f in copy.fields.iter_mut() {
            match f {
                Field::Gravity(g) => *g = rotation * *g,
                Field::Air { wind, .. } => *wind = rotation * *wind,
                _ => {}
            }
        }
    }
    Some(copy)
}

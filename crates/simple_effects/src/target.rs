//! Target points (spec `simple_effects.md` SFX-235): up to [`MAX_TARGETS`] points in the world
//! an instance is given, and the vectors of an emitter that follow them ([`Follow`]): its
//! offset, its beam's far end, a field's centre. Pure: the definition never changes; an update
//! runs on a copy (as with animations, SFX-165), and without a target the authored vector
//! applies.

use crate::emitter::{EmitterDef, Strip};
use crate::field::Field;
use glam::{Affine3A, Vec3};

/// The target points an instance has (SFX-235).
pub const MAX_TARGETS: usize = 4;

/// An instance's target points, in the world or (for an update) in its own space; `None`: not
/// given.
pub type Targets = [Option<Vec3>; MAX_TARGETS];

/// A vector of an emitter that can follow a target (SFX-235); all are points in the
/// instance's space.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FollowPoint {
    /// The emitter's `offset`: where it emits, where its trail or beam starts.
    Offset,
    /// A beam's far end (`Strip::Beam`'s `to`).
    BeamEnd,
    /// The `center` of field `i` (a radial, vortex, dust or orbit field).
    FieldCenter(u32),
}

/// One vector of an emitter following one of the instance's targets (SFX-235).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Follow {
    pub point: FollowPoint,
    /// The target's index, below [`MAX_TARGETS`].
    #[cfg_attr(feature = "serde", serde(default))]
    pub target: u32,
}

/// The vector of `def` that `point` names; none when the emitter does not have it (no beam,
/// no such field, a field without a centre).
pub fn vector_mut(def: &mut EmitterDef, point: FollowPoint) -> Option<&mut Vec3> {
    match point {
        FollowPoint::Offset => Some(&mut def.offset),
        FollowPoint::BeamEnd => match &mut def.strip {
            Strip::Beam { to, .. } => Some(to),
            _ => None,
        },
        FollowPoint::FieldCenter(i) => match def.fields.get_mut(i as usize)? {
            Field::Radial { center, .. }
            | Field::Vortex { center, .. }
            | Field::Dust { center, .. }
            | Field::Orbit { center, .. } => Some(center),
            _ => None,
        },
    }
}

/// Whether `def` has the vector `point` names.
pub fn has(def: &EmitterDef, point: FollowPoint) -> bool {
    match point {
        FollowPoint::Offset => true,
        FollowPoint::BeamEnd => matches!(def.strip, Strip::Beam { .. }),
        FollowPoint::FieldCenter(i) => matches!(
            def.fields.get(i as usize),
            Some(
                Field::Radial { .. }
                    | Field::Vortex { .. }
                    | Field::Dust { .. }
                    | Field::Orbit { .. }
            )
        ),
    }
}

/// The follow's target among `targets`, when it is given.
fn given(follow: &Follow, targets: &Targets) -> Option<Vec3> {
    targets.get(follow.target as usize).copied().flatten()
}

/// Whether a follow of `def` moves one of its vectors with these `targets` (SFX-235): its
/// target is given and the emitter has the vector. False: an update runs `def` as it is.
pub fn follows(def: &EmitterDef, targets: &Targets) -> bool {
    def.follow
        .iter()
        .any(|f| given(f, targets).is_some() && has(def, f.point))
}

/// Sets each followed vector of `def` whose target is given to that target, in list order
/// (SFX-235); `targets` are in the instance's space ([`to_local`]).
pub fn apply(def: &mut EmitterDef, targets: &Targets) {
    for k in 0..def.follow.len() {
        let follow = def.follow[k];
        if let (Some(p), Some(v)) = (given(&follow, targets), vector_mut(def, follow.point)) {
            *v = p;
        }
    }
}

/// World `targets` in the space of an instance whose transform's inverse is `inverse`
/// (SFX-235).
pub fn to_local(targets: &Targets, inverse: &Affine3A) -> Targets {
    targets.map(|t| t.map(|p| inverse.transform_point3(p)))
}

/// The targets as an instance keeps them (SFX-235): one that is not finite is not given.
pub fn finite(targets: Targets) -> Targets {
    targets.map(|t| t.filter(|p| p.is_finite()))
}

/// The follows of `def` that are not valid, each with why (SFX-236): a target not below
/// [`MAX_TARGETS`], a vector the emitter does not have, a second follow of one vector.
pub fn problems(def: &EmitterDef) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (k, f) in def.follow.iter().enumerate() {
        if f.target as usize >= MAX_TARGETS {
            out.push((
                k,
                format!(
                    "target {} (an instance has targets 0..{MAX_TARGETS})",
                    f.target
                ),
            ));
        }
        let missing = match f.point {
            FollowPoint::BeamEnd => "the emitter's strip is not a beam".to_string(),
            FollowPoint::FieldCenter(i) => {
                format!(
                    "the emitter has no field {i} with a centre (radial, vortex, dust or orbit)"
                )
            }
            FollowPoint::Offset => String::new(),
        };
        if !has(def, f.point) {
            out.push((k, missing));
        }
        if def.follow[..k].iter().any(|o| o.point == f.point) {
            out.push((k, format!("a second follow of {:?}", f.point)));
        }
    }
    out
}

/// The target the vector `point` follows in a follow list, when one does (the last follow of
/// it wins).
pub fn target_of(follow: &[Follow], point: FollowPoint) -> Option<u32> {
    follow
        .iter()
        .rev()
        .find(|f| f.point == point)
        .map(|f| f.target)
}

/// Makes the vector `point` follow `target` in a follow list, or (none) follow nothing: its
/// one follow added, changed or removed (SFX-236).
pub fn set_target(follow: &mut Vec<Follow>, point: FollowPoint, target: Option<u32>) {
    let first = follow.iter().position(|f| f.point == point);
    match (first, target) {
        (Some(i), Some(target)) => {
            follow[i].target = target;
            // One follow per vector: later ones of it go.
            let mut k = 0;
            follow.retain(|f| {
                k += 1;
                f.point != point || k == i + 1
            });
        }
        (None, Some(target)) => follow.push(Follow { point, target }),
        (_, None) => follow.retain(|f| f.point != point),
    }
}

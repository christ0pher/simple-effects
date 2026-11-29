//! Closed motion (spec docs/spec.md SFX-180..SFX-182): an emitter whose particles move by the
//! exact solution of `dv/dt = A − K·v` instead of a step-by-step integration, so a particle's
//! state depends only on its birth state and its age.

use crate::emitter::{EmitterDef, Motion};
use crate::field::Field;
use crate::prop::Prop;
use glam::Vec3;

/// Below this `K·t` the flow uses its series (SFX-180).
pub const SERIES_BELOW: f32 = 0.1;

/// The forces of a closed emitter (SFX-180): `K` (the drags' `k` plus the airs' rates), the
/// gravity fields' sum (scaled by a particle's response) and `Σ rate·wind`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pull {
    pub k: f32,
    pub gravity: Vec3,
    pub wind: Vec3,
}

impl Pull {
    /// The pull of `def`'s fields (only meaningful when [`unsupported`] is empty).
    pub fn of(def: &EmitterDef) -> Pull {
        let mut out = Pull::default();
        for field in &def.fields {
            match field {
                Field::Gravity(g) => out.gravity += *g,
                Field::LinearDrag(k) => out.k += *k,
                Field::Air {
                    wind,
                    rate: Prop::Const(r),
                } => {
                    out.k += *r;
                    out.wind += *wind * *r;
                }
                _ => {}
            }
        }
        out
    }

    /// `A` for a particle of response `r` (SFX-116: gravity only).
    pub fn a(&self, response: f32) -> Vec3 {
        self.gravity * response + self.wind
    }
}

/// The indices of `def`'s fields that keep it from moving closed (SFX-180), in order; empty when
/// it can. An animated field's number counts against its field.
pub fn unsupported(def: &EmitterDef) -> Vec<usize> {
    let animated = |i: usize| {
        def.animate
            .iter()
            .any(|a| a.path.starts_with(&format!("fields[{i}]")))
    };
    def.fields
        .iter()
        .enumerate()
        .filter(|(i, f)| {
            animated(*i)
                || !match f {
                    Field::Gravity(_) => true,
                    Field::LinearDrag(k) => *k >= 0.0,
                    Field::Air {
                        rate: Prop::Const(r),
                        ..
                    } => *r >= 0.0,
                    Field::Plane { .. } | Field::Kill { .. } | Field::Dust { .. } => true,
                    _ => false,
                }
        })
        .map(|(i, _)| i)
        .collect()
}

/// Whether `def` moves closed: `Motion::Closed` and nothing [`unsupported`].
pub fn is_closed(def: &EmitterDef) -> bool {
    def.motion == Motion::Closed && unsupported(def).is_empty()
}

/// `φ(x) = (1 − e^{−x})/x` and `h(x) = (x − 1 + e^{−x})/x²` for `x ≥ 0` (SFX-180): by their
/// series below [`SERIES_BELOW`] (to `x⁶`, in Horner form), else directly.
pub fn phi_h(x: f32) -> (f32, f32) {
    if x < SERIES_BELOW {
        let phi = 1.0
            - x * (1.0 / 2.0
                - x * (1.0 / 6.0
                    - x * (1.0 / 24.0 - x * (1.0 / 120.0 - x * (1.0 / 720.0 - x / 5040.0)))));
        let h = 0.5
            - x * (1.0 / 6.0
                - x * (1.0 / 24.0
                    - x * (1.0 / 120.0 - x * (1.0 / 720.0 - x * (1.0 / 5040.0 - x / 40320.0)))));
        (phi, h)
    } else {
        let e = (-x).exp_m1();
        (-e / x, (x + e) / (x * x))
    }
}

/// A particle at `p` moving at `v` after `t` under `dv/dt = a − k·v` (SFX-180, pure):
/// `v' = v·e^{−kt} + a·t·φ(kt)`, `p' = p + v·t·φ(kt) + a·t²·h(kt)`.
pub fn flow(p: Vec3, v: Vec3, t: f32, k: f32, a: Vec3) -> (Vec3, Vec3) {
    let x = (k * t).max(0.0);
    let (phi, h) = phi_h(x);
    (
        p + v * (t * phi) + a * (t * t * h),
        v * (-x).exp() + a * (t * phi),
    )
}

/// A closed emitter's particle `age` after it was at `position` moving at `velocity`, of seed
/// `seed` (its response, SFX-116) (SFX-181, pure).
pub fn state_at(
    def: &EmitterDef,
    position: Vec3,
    velocity: Vec3,
    seed: u32,
    age: f32,
) -> (Vec3, Vec3) {
    let pull = Pull::of(def);
    let r = crate::field::response(seed, def.response_jitter);
    flow(position, velocity, age, pull.k, pull.a(r))
}

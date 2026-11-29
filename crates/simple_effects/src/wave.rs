//! Glow waves (SFX-117): bands of brightness that sweep through an emitter's particles by
//! where they are, outward from a centre, around an axis, or both (a spiral). Pure: the
//! instance multiplies each particle's colour by [`GlowWave::gain`] as it packs the batch, so
//! every look draws the waves without a shader of its own.

use glam::Vec3;

/// An emitter's glow wave. Off by default ([`GlowWave::is_off`]): `depth` 0 and `peak` 1.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct GlowWave {
    /// How dark the trough between two bands is: 0 never dims, 1 to black.
    pub depth: f32,
    /// The brightness factor at a band's crest.
    pub peak: f32,
    /// The crest's exponent: 1 wide soft bands, higher thin bright ones.
    pub sharpness: f32,
    /// Bands passing a point per second (negative: inward or backward).
    pub rate: f32,
    /// Bands per unit of distance from the axis: they sweep outward.
    pub radial: f32,
    /// Bands per turn around the axis: they sweep around it (with `radial`, a spiral). Rounded
    /// to a whole number, so the bands meet themselves without a seam.
    pub turns: f32,
    /// The waves' centre in the effect's local space.
    pub center: Vec3,
    /// The axis the distance and the turn are measured about (local space).
    pub axis: Vec3,
}

impl Default for GlowWave {
    fn default() -> Self {
        Self {
            depth: 0.0,
            peak: 1.0,
            sharpness: 2.0,
            rate: 0.5,
            radial: 0.5,
            turns: 0.0,
            center: Vec3::ZERO,
            axis: Vec3::Z,
        }
    }
}

impl GlowWave {
    /// No wave: the gain is 1 everywhere.
    pub fn is_off(&self) -> bool {
        self.depth == 0.0 && self.peak == 1.0
    }

    /// The brightness factor at local point `p` at effect time `time` (SFX-117): with `r` the
    /// distance from the axis through `center`, `θ` the angle around it (from
    /// `axis.any_orthonormal_pair()`), the phase `φ = fract(rate·time − radial·r −
    /// round(turns)·θ/2π)` and the pulse `0.5 − 0.5·cos(2π·φ)`, the gain is
    /// `look::twinkle_gain(pulse, depth, sharpness, peak)`. Exactly 1 when off.
    pub fn gain(&self, p: Vec3, time: f32) -> f32 {
        if self.is_off() {
            return 1.0;
        }
        let a = self.axis.normalize_or(Vec3::Z);
        let rel = p - self.center;
        let perp = rel - a * rel.dot(a);
        let (u, v) = a.any_orthonormal_pair();
        let theta = perp.dot(v).atan2(perp.dot(u));
        let phase = (self.rate * time
            - self.radial * perp.length()
            - self.turns.round_ties_even() * theta / std::f32::consts::TAU)
            .rem_euclid(1.0);
        let pulse = 0.5 - 0.5 * (std::f32::consts::TAU * phase).cos();
        crate::look::twinkle_gain(pulse, self.depth, self.sharpness, self.peak)
    }
}

/// Left out of files and snippets only when every value is the default, so a value edited
/// while the wave is off is kept.
pub(crate) fn is_default(w: &GlowWave) -> bool {
    *w == GlowWave::default()
}

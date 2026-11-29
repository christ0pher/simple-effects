//! Colours from a formula (SFX-120, SFX-121): a cosine palette picked per particle by its seed
//! and age, and a blackbody's colour from a temperature. Pure: the instance mixes them into
//! each particle's colour as it packs the batch, so every look shows them. Both keep the
//! colour's peak channel (its brightness, HDR included) and take only its hue, as SFX-063's
//! recolouring does.

use crate::prop::{Ctx, Prop};
use glam::Vec3;

/// A cosine palette, `base + swing·cos(2π·(cycles·t + phase))` per channel (after Inigo Quilez's article on
/// palettes; the formula only). Off while `amount` is 0, the default.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct Palette {
    /// How much of the palette's hue the colour takes (0 none, 1 all).
    pub amount: f32,
    /// How much each particle's seed moves it along the palette (1: a random spot each).
    pub seed: f32,
    /// How much its age (0..1 over its life) moves it along the palette.
    pub age: f32,
    /// Each channel's middle value.
    pub base: Vec3,
    /// How far each channel swings around its middle.
    pub swing: Vec3,
    /// How many times each channel cycles along the palette.
    pub cycles: Vec3,
    /// Where each channel's cycle starts (in turns).
    pub phase: Vec3,
}

impl Default for Palette {
    /// Off; a rainbow (the three channels a third of a turn apart) once it has an amount.
    fn default() -> Self {
        Self {
            amount: 0.0,
            seed: 1.0,
            age: 0.0,
            base: Vec3::splat(0.5),
            swing: Vec3::splat(0.5),
            cycles: Vec3::ONE,
            phase: Vec3::new(0.0, 1.0 / 3.0, 2.0 / 3.0),
        }
    }
}

impl Palette {
    /// The palette's colour at `t`: `base + swing·cos(2π·(cycles·t + phase))`, clamped at 0.
    pub fn at(&self, t: f32) -> Vec3 {
        let arg = (self.cycles * t + self.phase) * std::f32::consts::TAU;
        (self.base + self.swing * Vec3::new(arg.x.cos(), arg.y.cos(), arg.z.cos())).max(Vec3::ZERO)
    }

    /// Where particle `seed` at `age_norm` sits: `seed·hash01(seed ^ 0x27d4_eb2f) +
    /// age·age_norm`.
    pub fn t(&self, seed: u32, age_norm: f32) -> f32 {
        let h = (crate::rng::hash_u32(seed ^ 0x27d4_eb2f) >> 8) as f32 * (1.0 / 16_777_216.0);
        self.seed * h + self.age * age_norm
    }
}

/// A blackbody's colour from its temperature in kelvin, over any input (a curve over the
/// particle's age cools it). Off while `amount` is 0, the default.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct Blackbody {
    /// How much of the blackbody's hue the colour takes (0 none, 1 all).
    pub amount: f32,
    /// The temperature in kelvin (1000 deep red, 3000 orange, 6500 white, 15000 blue-white).
    pub temperature: Prop<f32>,
}

impl Default for Blackbody {
    fn default() -> Self {
        Self {
            amount: 0.0,
            temperature: Prop::Const(6500.0),
        }
    }
}

/// The wavelengths (metres) a blackbody's red, green and blue are measured at.
pub const BLACKBODY_WAVELENGTHS: [f32; 3] = [610e-9, 550e-9, 465e-9];

/// The second radiation constant `h·c/k` in metre-kelvin.
const C2: f32 = 1.4388e-2;

/// A blackbody's hue at `kelvin` (clamped to 500..40000) with its peak channel 1 (SFX-121):
/// Planck's radiance at [`BLACKBODY_WAVELENGTHS`] over its radiance there at 6500 K (so 6500 K
/// is white), `(e^(C2/λ·6500) − 1) / (e^(C2/λ·T) − 1)` per channel, divided by the largest.
pub fn blackbody(kelvin: f32) -> Vec3 {
    let t = if kelvin.is_nan() {
        6500.0
    } else {
        kelvin.clamp(500.0, 40_000.0)
    };
    let ratio = |l: f32| (C2 / (l * 6500.0)).exp_m1() / (C2 / (l * t)).exp_m1();
    let [r, g, b] = BLACKBODY_WAVELENGTHS.map(ratio);
    let v = Vec3::new(r, g, b);
    v / v.max_element()
}

/// `rgb` with `hue`'s colour at its own peak, by `amount` (clamped to 0..1).
fn toward(rgb: Vec3, hue: Vec3, amount: f32) -> Vec3 {
    let m = hue.max_element();
    if m.is_nan() || m <= 0.0 {
        return rgb;
    }
    rgb.lerp(hue / m * rgb.max_element(), amount.clamp(0.0, 1.0))
}

/// A particle's colour after the blackbody, then the palette (SFX-120, SFX-121); `ctx` holds
/// its age for the temperature's curve. Unchanged (bit for bit) when both are off.
pub fn apply(rgb: Vec3, bb: &Blackbody, pal: &Palette, ctx: &Ctx, seed: u32) -> Vec3 {
    let mut out = rgb;
    if bb.amount != 0.0 {
        out = toward(out, blackbody(bb.temperature.eval(ctx)), bb.amount);
    }
    if pal.amount != 0.0 {
        out = toward(out, pal.at(pal.t(seed, ctx.particle_age_norm)), pal.amount);
    }
    out
}

pub(crate) fn is_default_palette(p: &Palette) -> bool {
    *p == Palette::default()
}

pub(crate) fn is_default_blackbody(b: &Blackbody) -> bool {
    *b == Blackbody::default()
}

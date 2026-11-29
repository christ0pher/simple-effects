//! The effect's random numbers: PCG32 (O'Neill's `pcg32`, XSH-RR output), one stream per
//! emitter of an instance (spec `simple_effects.md` SFX-012). Small, seedable, with no
//! dependency; the same seed and stream give the same sequence on every run.

use glam::Vec3;
use std::f32::consts::TAU;

/// A PCG32 generator: 64-bit state, a stream selector, 32-bit outputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Rng {
    state: u64,
    inc: u64,
}

const MULTIPLIER: u64 = 6_364_136_223_846_793_005;

impl Rng {
    /// The generator of `seed` on `stream` (PCG's `pcg32_srandom_r`).
    pub fn new(seed: u64, stream: u64) -> Self {
        let mut rng = Rng {
            state: 0,
            inc: (stream << 1) | 1,
        };
        rng.next_u32();
        rng.state = rng.state.wrapping_add(seed);
        rng.next_u32();
        rng
    }

    /// The next 32 random bits.
    pub fn next_u32(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(MULTIPLIER).wrapping_add(self.inc);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    /// A float in `[0, 1)`: the top 24 bits, so every value is exact.
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 * (1.0 / 16_777_216.0)
    }

    /// A float in `[lo, hi)` (or `lo` when `hi <= lo`).
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        let u = self.next_f32();
        if hi <= lo { lo } else { lo + (hi - lo) * u }
    }

    /// A float in `[-1, 1)`.
    pub fn signed(&mut self) -> f32 {
        self.next_f32() * 2.0 - 1.0
    }

    /// A direction uniform on the unit sphere.
    pub fn unit_vector(&mut self) -> Vec3 {
        let z = self.signed();
        let phi = TAU * self.next_f32();
        let r = (1.0 - z * z).max(0.0).sqrt();
        Vec3::new(r * phi.cos(), r * phi.sin(), z)
    }

    /// A point uniform in the unit disc of the XY plane.
    pub fn unit_disc(&mut self) -> Vec3 {
        let r = self.next_f32().sqrt();
        let a = TAU * self.next_f32();
        Vec3::new(r * a.cos(), r * a.sin(), 0.0)
    }
}

/// A 32-bit integer hash (PCG's output permutation of one LCG step), for per-particle values
/// derived from a particle's seed. The WGSL side has the same function (`particle_hash`).
pub fn hash_u32(x: u32) -> u32 {
    let state = x.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277_803_737);
    (word >> 22) ^ word
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcg32_reference_sequence() {
        // pcg32_srandom_r(42, 54): the first outputs of PCG's own demo (pcg32-demo.c).
        let mut rng = Rng::new(42, 54);
        let got: Vec<u32> = (0..6).map(|_| rng.next_u32()).collect();
        assert_eq!(
            got,
            vec![
                0xa15c02b7, 0x7b47f409, 0xba1d3330, 0x83d2f293, 0xbfa4784b, 0xcbed606e
            ]
        );
    }

    #[test]
    fn floats_stay_in_range() {
        let mut rng = Rng::new(7, 0);
        for _ in 0..10_000 {
            let f = rng.next_f32();
            assert!((0.0..1.0).contains(&f));
            let v = rng.unit_vector();
            assert!((v.length() - 1.0).abs() < 1e-5);
            assert!(rng.unit_disc().length() <= 1.0 + 1e-6);
        }
    }
}

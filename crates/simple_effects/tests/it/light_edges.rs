//! Light layers on degenerate inputs: one particle, particles at one point, a zero-scale
//! transform, more groups than particles, a zero and a huge time step (spec simple_effects.md
//! SFX-042, SFX-043, SFX-045).

use simple_effects::glam::{Affine3A, Vec3};
use simple_effects::light::bin;
use simple_effects::*;
use std::sync::Arc;

fn finite(s: &LightSample) -> bool {
    s.position.is_finite()
        && s.color.is_finite()
        && s.intensity.is_finite()
        && s.range.is_finite()
        && s.radius.is_finite()
        && s.spot
            .is_none_or(|c| c.direction.is_finite() && c.inner.is_finite())
}

fn spreads() -> Vec<LightSpread> {
    vec![
        LightSpread::Bins {
            emitter: 0,
            binning: Binning::EqualCount,
            weight: BinWeight::Mean,
            radius_scale: 1.0,
        },
        LightSpread::Bins {
            emitter: 0,
            binning: Binning::EqualLength,
            weight: BinWeight::Sum,
            radius_scale: 1.0,
        },
        LightSpread::PerParticle {
            emitter: 0,
            every: 1,
            radius_scale: 1.0,
        },
        LightSpread::Emitter {
            emitter: 0,
            shape: LightShape::Cone,
            softness: Prop::Const(0.2),
            falloff: Prop::Const(0.1),
            reach: true,
        },
    ]
}

/// One particle at a time (capacity 1, speed 0) under a zero-scale transform, 16 groups.
fn degenerate(spread: LightSpread) -> EffectDef {
    EffectDef::new("edge")
        .emitter(
            EmitterDef::new("e")
                .rate(1000.0)
                .capacity(1)
                .lifetime(0.5, 0.0)
                .speed(0.0, 0.0)
                .size(0.5),
        )
        .light(LightDef {
            count: 16,
            spread,
            smoothing: 0.1,
            ..LightDef::default()
        })
}

// spec: SFX-006
// spec: SFX-042
// spec: SFX-043
// spec: SFX-045
#[test]
fn degenerate_inputs_keep_every_light_finite_and_counted() {
    let zero = Affine3A::from_scale(Vec3::ZERO);
    for spread in spreads() {
        let def = degenerate(spread.clone());
        let n = def.light_count();
        let mut fx = EffectInstance::new(Arc::new(def), 3);
        for dt in [0.0, 1.0 / 60.0, 0.0, 1e30, f32::INFINITY, 1.0 / 60.0] {
            fx.update(dt, &Inputs::default(), zero);
            assert_eq!(fx.lights().len(), n, "{spread:?} dt {dt}");
            // A zero-scale frame turns by the identity: its particles stay finite.
            assert!(fx.batches().iter().all(|b| {
                b.data
                    .chunks(16)
                    .all(|p| p[..12].iter().all(|x| x.is_finite()))
            }));
            for s in fx.lights() {
                assert!(finite(s), "{spread:?} dt {dt}: {s:?}");
                assert!(s.intensity >= 0.0 && s.radius >= 0.0);
            }
        }
    }
}

// spec: SFX-042
#[test]
fn particles_at_one_point_bin_without_nan() {
    let at = Vec3::new(1.0, 2.0, 3.0);
    let mut data = Vec::new();
    for _ in 0..5 {
        data.extend_from_slice(&[
            at.x, at.y, at.z, 0.5, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0,
        ]);
    }
    let batch = RenderBatch {
        emitter: 0,
        custom: 0,
        axis: false,
        capacity: 5,
        count: 5,
        data,
        bounds: None,
        unbounded: false,
    };
    // A zero axis: every particle at `t = 0`.
    for axis in [Vec3::NEG_Z, Vec3::ZERO] {
        let g = bin(&batch, Vec3::ZERO, axis, 8, Binning::EqualLength);
        assert_eq!(g[0], vec![0, 1, 2, 3, 4]);
        assert!(g[1..].iter().all(Vec::is_empty));
        let g = bin(&batch, Vec3::ZERO, axis, 8, Binning::EqualCount);
        assert_eq!(g.iter().map(Vec::len).sum::<usize>(), 5);
    }
}

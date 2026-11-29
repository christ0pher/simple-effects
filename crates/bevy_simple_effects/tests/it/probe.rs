//! The reflection probe's settings and its parts (spec simple_effects.md SFX-034); its picture
//! is in `gpu.rs`.

use bevy::prelude::*;
use bevy_simple_effects::{
    ALL_FACES, EffectReflectionProbe, ParticleEffect, ProbeAnchor, ReflectionProbeParts,
    SimpleEffectsPlugin, face_schedule,
};

// spec: SFX-034
#[test]
fn the_probes_cost_controls_are_its_resolution_and_rate() {
    let p = |resolution, every_n_frames| EffectReflectionProbe {
        resolution,
        every_n_frames,
        ..default()
    };
    assert_eq!(p(100, 1).face_size(), 128);
    assert_eq!(p(1, 1).face_size(), 32);
    assert_eq!(p(1 << 20, 1).face_size(), 2048);
    assert_eq!(p(256, 1).face_size(), 256);
    assert_eq!(p(128, 0).period(), 1);
    // The light reads a texel back at the cameras' exposure: intensity / exposure.
    let d = EffectReflectionProbe::default();
    let e = bevy::camera::Exposure {
        ev100: d.exposure_ev100,
    }
    .exposure();
    assert!((d.light_intensity() - 1.0 / e).abs() < 1e-3 / e);
    let off = EffectReflectionProbe {
        intensity: -1.0,
        ..default()
    };
    assert_eq!(off.light_intensity(), 0.0);
}

// spec: SFX-034
#[test]
fn a_headless_app_makes_no_probe_parts() {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        SimpleEffectsPlugin::headless(),
    ));
    let fx = app
        .world_mut()
        .spawn((
            ParticleEffect::named("thruster_flame"),
            EffectReflectionProbe::default(),
        ))
        .id();
    app.update();
    app.update();
    assert!(
        app.world()
            .get::<ReflectionProbeParts>(fx)
            .is_none_or(|p| p.iter().next().is_none())
    );
}

/// The faces of frames `0..n` of a period `n` (bit `f`: face `f`).
fn period_faces(n: u32) -> Vec<u8> {
    (0..u64::from(n)).map(|k| face_schedule(k, n)).collect()
}

// spec: SFX-101
#[test]
fn the_faces_take_turns_each_once_per_period() {
    // n = 1: all six every frame, as before the turns.
    for k in 0..10 {
        assert_eq!(face_schedule(k, 1), ALL_FACES);
        assert_eq!(face_schedule(k, 0), ALL_FACES, "0 is 1");
    }
    // The documented spreads, in wgpu's layer order.
    assert_eq!(period_faces(2), [0b00_0111, 0b11_1000]);
    assert_eq!(period_faces(3), [0b00_0011, 0b00_1100, 0b11_0000]);
    assert_eq!(
        period_faces(4),
        [0b00_0011, 0b00_0100, 0b01_1000, 0b10_0000]
    );
    assert_eq!(
        period_faces(5),
        [0b00_0011, 0b00_0100, 0b00_1000, 0b01_0000, 0b10_0000]
    );
    assert_eq!(
        period_faces(6),
        [0b1, 0b10, 0b100, 0b1000, 0b1_0000, 0b10_0000]
    );
    for n in 1..=8u32 {
        let per = period_faces(n);
        // Each face exactly once per period, and so in every window of n frames.
        for f in 0..6 {
            assert_eq!(
                per.iter().filter(|m| *m & (1 << f) != 0).count(),
                1,
                "n {n} face {f}"
            );
            for start in 0..20u64 {
                let hits = (start..start + u64::from(n))
                    .filter(|&k| face_schedule(k, n) & (1 << f) != 0)
                    .count();
                assert_eq!(hits, 1, "n {n} face {f} from frame {start}");
            }
        }
        // As even as it goes: at most ceil(6 / n) and at least floor(6 / n) a frame.
        let counts: Vec<u32> = per.iter().map(|m| m.count_ones()).collect();
        let (lo, hi) = (6 / n, 6u32.div_ceil(n));
        assert!(
            counts.iter().all(|c| (lo..=hi).contains(c)),
            "n {n}: {counts:?}"
        );
        // The pattern repeats with the period.
        for k in 0..30u64 {
            assert_eq!(face_schedule(k, n), face_schedule(k + u64::from(n), n));
        }
    }
}

// spec: SFX-101
#[test]
fn a_flash_in_reach_renders_every_face_and_the_turns_go_on() {
    let p = EffectReflectionProbe::default();
    // The first frame renders the whole cube (it starts black), then the turns.
    assert_eq!(p.faces_on(0, false), ALL_FACES);
    assert_eq!(p.faces_on(1, false), face_schedule(1, 3));
    // A flash renders all six; the next frame is the turn's as without it.
    assert_eq!(p.faces_on(4, true), ALL_FACES);
    assert_eq!(p.faces_on(5, false), face_schedule(5, 3));
    // Off: a flash changes nothing.
    let off = EffectReflectionProbe {
        refresh_on_burst: false,
        ..default()
    };
    for k in 1..10 {
        assert_eq!(off.faces_on(k, true), face_schedule(k, 3));
    }
    // The reach: the cameras' far plane from the probe's centre.
    let p = EffectReflectionProbe {
        near: 0.1,
        far: 20.0,
        ..default()
    };
    assert!(p.reaches(Vec3::ZERO, Vec3::new(0.0, 0.0, 20.0)));
    assert!(!p.reaches(Vec3::ZERO, Vec3::new(0.0, 20.1, 0.0)));
    let short = EffectReflectionProbe {
        near: 1.0,
        far: 0.5,
        ..default()
    };
    assert_eq!(
        short.far_plane(),
        2.0,
        "beyond the near plane, as the cameras"
    );
    assert!(short.reaches(Vec3::ZERO, Vec3::X * 1.5));
}

// spec: SFX-101
#[test]
fn the_probes_defaults_stagger_over_three_frames_and_refresh_on_bursts() {
    let d = EffectReflectionProbe::default();
    assert_eq!(d.every_n_frames, 3);
    assert_eq!(d.period(), 3);
    assert!(d.refresh_on_burst);
    assert_eq!(d.resolution, 128);
    assert_eq!(d.anchor, ProbeAnchor::Effect(Vec3::ZERO));
}

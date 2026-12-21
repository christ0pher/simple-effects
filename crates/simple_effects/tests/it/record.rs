//! Emitters kept as birth records (spec docs/spec.md SFX-354, SFX-355).

use glam::{Affine3A, Quat, Vec3, Vec4};
use simple_effects::closed::is_closed;
use simple_effects::emitter::Motion;
use simple_effects::record::{self, Records, Table, pack_direction, unpack_direction};
use simple_effects::{
    Burst, Curve, Curve2, EffectDef, EffectInstance, EmitterDef, Facing, Field, Input, Inputs,
    Prop, Shape, Space,
};
use std::sync::Arc;

fn fade() -> Prop<Vec4> {
    let curve = |r: f32| {
        Curve::new(vec![
            simple_effects::Key::new(0.0, Vec4::new(r, 0.5, 0.2, 1.0)),
            simple_effects::Key::new(1.0, Vec4::new(0.1, 0.0, r, 0.0)),
        ])
    };
    Prop::Curve2 {
        outer: Input::Intensity,
        inner: Input::ParticleAgeNorm,
        curves: Curve2::new(vec![
            (0.0, curve(0.2)),
            (0.5, curve(1.0)),
            (1.0, curve(3.0)),
        ]),
    }
}

/// A stream and a burst, in the effect's frame and in the world, pulled, blown and slowed.
fn effect(space: Space) -> EffectDef {
    let emitter = |name: &str| {
        let mut e = EmitterDef::new(name)
            .shape(Shape::Cone {
                half_angle: 0.6,
                radius: 0.3,
                inner_angle: 0.0,
                min_distance: 0.0,
                max_distance: 0.0,
                sampling: Default::default(),
            })
            .lifetime(0.7, 0.3)
            .speed(3.0, 0.4)
            .size(0.3)
            .capacity(400)
            .appearance("soft_glow", Facing::Velocity { stretch: 0.2 });
        e.space = space;
        e.color = fade();
        e.offset = Vec3::new(0.2, 0.0, -0.4);
        e.inherit_velocity = 0.5;
        e.response_jitter = 0.3;
        e.motion = Motion::Closed;
        e.fields = vec![
            Field::Gravity(Vec3::new(0.0, -4.0, 0.0)),
            Field::LinearDrag(0.8),
            Field::Air {
                wind: Vec3::new(1.0, 0.0, 0.0),
                rate: Prop::Const(0.5),
            },
        ];
        e
    };
    let mut stream = emitter("stream").rate(0.0);
    stream.rate = Prop::Curve {
        input: Input::Intensity,
        curve: Curve::new(vec![
            simple_effects::Key::new(0.0, 20.0),
            simple_effects::Key::new(1.0, 300.0),
        ]),
    };
    EffectDef::new("fx")
        .emitter(stream)
        .emitter(emitter("burst").rate(0.0).burst(Burst {
            time: 0.1,
            count: 40,
            repeat: Some(0.5),
            ..Default::default()
        }))
}

fn at(frame: u32) -> Affine3A {
    let t = frame as f32 / 60.0;
    Affine3A::from_scale_rotation_translation(
        Vec3::splat(1.5),
        Quat::from_rotation_y(t * 2.0),
        Vec3::new(t * 4.0, 0.0, t),
    )
}

fn inputs(frame: u32) -> Inputs {
    Inputs {
        intensity: (frame as f32 * 0.07).sin().abs(),
        ..Default::default()
    }
}

fn pair(def: EffectDef) -> (EffectInstance, EffectInstance) {
    let def = Arc::new(def);
    let sim = EffectInstance::new(def.clone(), 9);
    let mut rec = EffectInstance::new(def, 9);
    rec.set_recording(true);
    (sim, rec)
}

fn close(a: &[f32], b: &[f32], by: f32) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= by)
}

// spec: SFX-354, SFX-355
#[test]
fn a_recorded_emitter_holds_what_the_simulated_one_does() {
    for space in [Space::Local, Space::World] {
        let (mut sim, mut rec) = pair(effect(space));
        let mut most = 0;
        for frame in 0..180 {
            for fx in [&mut sim, &mut rec] {
                fx.update(1.0 / 60.0, &inputs(frame), at(frame));
            }
            for e in 0..2 {
                let def = sim.running().emitters[e].clone();
                assert!(is_closed(&def));
                let (batch, records) = (&sim.batches()[e], rec.records(e).expect("recorded"));
                assert_eq!(batch.count as usize, records.live(), "frame {frame}");
                assert_eq!(rec.live_of(e), records.live());
                assert!(rec.batches()[e].data.is_empty());
                assert_eq!(rec.batches()[e].count, batch.count);
                most = most.max(records.live());
                let table = Table::of(&def);
                let places = record::places(&def, records);
                for (i, want) in batch.data.as_chunks::<16>().0.iter().enumerate() {
                    let got = record::particle(&def, &table, records, i);
                    // All but the rotation, which is the seed's.
                    assert!(
                        close(&got[..12], &want[..12], 3e-3)
                            && close(&got[13..15], &want[13..15], 2e-4),
                        "{space:?} frame {frame} emitter {e} particle {i}: {got:?} {want:?}"
                    );
                    assert_eq!(got[15].to_bits(), want[15].to_bits());
                    assert!(close(&places[i].to_array(), &want[..3], 3e-3));
                }
            }
        }
        assert!(most > 100, "{most}");
    }
}

// spec: SFX-354
#[test]
fn the_box_of_a_recorded_emitter_holds_every_quad() {
    for space in [Space::Local, Space::World] {
        let (mut sim, mut rec) = pair(effect(space));
        for frame in 0..120 {
            for fx in [&mut sim, &mut rec] {
                fx.update(1.0 / 60.0, &inputs(frame), at(frame));
            }
            for e in 0..2 {
                let (want, got) = (sim.batches()[e].bounds, rec.batches()[e].bounds);
                assert_eq!(want.is_some(), got.is_some());
                if let (Some((a, b)), Some((lo, hi))) = (want, got) {
                    let by = Vec3::splat(1e-3);
                    assert!(
                        (lo - by).cmple(a).all() && (hi + by).cmpge(b).all(),
                        "frame {frame}"
                    );
                    assert!((hi - lo).max_element() < 60.0);
                }
            }
        }
    }
}

// spec: SFX-354
#[test]
fn recorded_effects_end_restart_and_switch_off_as_simulated_ones() {
    let mut def = effect(Space::Local).duration(0.4);
    def.emitters[0].rate = Prop::Const(100.0);
    let (mut sim, mut rec) = pair(def);
    let mut cache = simple_effects::quick::BakeCache::default();
    for round in 0..3u64 {
        for frame in 0..100 {
            for fx in [&mut sim, &mut rec] {
                fx.update(1.0 / 60.0, &inputs(frame), at(0));
            }
            assert_eq!(sim.live(), rec.live(), "round {round} frame {frame}");
            assert_eq!(sim.is_finished(), rec.is_finished());
            assert_eq!(sim.flashed(), rec.flashed());
        }
        assert!(rec.is_finished());
        assert!(rec.sleeps(1.0 / 60.0, &inputs(0), at(0)));
        for fx in [&mut sim, &mut rec] {
            fx.restart_with(round + 20, Default::default(), &mut cache);
        }
        assert!(rec.recording() && rec.records(0).is_some());
    }
    // Switched off, its particles are gone at once.
    let mut off = (**rec.def()).clone();
    off.emitters[0].enabled = false;
    rec.update(0.1, &inputs(0), at(0));
    assert!(rec.live_of(0) > 0);
    assert!(rec.set_def(Arc::new(off)));
    rec.update(0.1, &inputs(0), at(0));
    assert_eq!(rec.live_of(0), 0);
}

// spec: SFX-354
#[test]
fn only_emitters_moved_by_steady_pulls_are_recorded() {
    let can = |change: &dyn Fn(&mut EmitterDef)| {
        let mut def = effect(Space::World);
        change(&mut def.emitters[0]);
        record::recordable(&def, 0)
    };
    assert!(can(&|_| {}));
    assert!(can(&|e| e.motion = Motion::Stepped));
    assert!(!record::recordable(&effect(Space::World), 7));
    assert!(!can(
        &|e| e.appearance.facing = Facing::Ribbon { max_link: 1.0 }
    ));
    assert!(!can(&|e| e.appearance.facing = Facing::Perp {
        viewing_angle_fade: 0.0
    }));
    assert!(!can(&|e| e.events.death = true));
    assert!(!can(&|e| e.fields.push(Field::Jitter {
        strength: Prop::Const(1.0),
        rate: Prop::Const(1.0)
    })));
    assert!(!can(&|e| e.blackbody.amount = 1.0));
    assert!(!can(
        &|e| e.lod_mode = simple_effects::emitter::LodMode::Pause
    ));
    assert!(!can(&|e| e.size = Prop::Curve2 {
        outer: Input::Speed,
        inner: Input::ParticleAgeNorm,
        curves: Curve2::new(vec![
            (0.0, Curve::constant(1.0)),
            (1.0, Curve::constant(2.0))
        ]),
    }));
}

// spec: SFX-354
#[test]
fn a_direction_keeps_its_way_in_32_bits() {
    let mut rng = simple_effects::Rng::new(3, 0);
    for _ in 0..20_000 {
        let d = rng.unit_vector();
        let back = unpack_direction(pack_direction(d * 7.0));
        assert!(d.distance(back) < 1e-4, "{d} {back}");
    }
    for d in [
        Vec3::X,
        Vec3::Y,
        Vec3::Z,
        Vec3::NEG_X,
        Vec3::NEG_Y,
        Vec3::NEG_Z,
    ] {
        assert!(d.distance(unpack_direction(pack_direction(d))) < 1e-4);
    }
    assert!(unpack_direction(pack_direction(Vec3::ZERO)).is_finite());
    assert_eq!(Records::new(3).room(), 3);
}

// spec: SFX-355
#[test]
fn a_tables_row_keeps_every_key_and_jump_of_its_curve() {
    use simple_effects::{Interp, Key};
    let key = |t: f32, v: f32, interp: Interp| Key {
        interp,
        ..Key::new(t, v)
    };
    // A flare's: a flash six times its size in the first hundredth, blinks at the end.
    let flash = [
        (0.0, 6.89),
        (0.001, 40.12),
        (0.01, 6.16),
        (0.2072, 2.18),
        (0.8716, 0.0),
        (0.8748, 1.68),
        (0.878, 0.55),
        (1.0, 0.0),
    ]
    .map(|(t, v)| key(t, v, Interp::Smooth));
    let steps =
        [(0.0, 1.0), (0.3, 5.0), (0.3004, 0.5), (1.0, 2.0)].map(|(t, v)| key(t, v, Interp::Step));
    let many = (0..100).map(|k| key(k as f32 / 99.0, (k % 7) as f32, Interp::Linear));
    for keys in [flash.to_vec(), steps.to_vec(), many.collect()] {
        let curve = Curve::new(keys);
        let mut def = EmitterDef::new("e").appearance("soft_glow", Facing::Camera);
        def.size = Prop::Curve {
            input: Input::ParticleAgeNorm,
            curve: curve.clone(),
        };
        assert!(record::recordable(
            &EffectDef::new("fx").emitter(def.clone()),
            0
        ));
        let table = Table::of(&def);
        let peak = curve.keys().iter().fold(0.0f32, |m, k| m.max(k.value));
        for k in curve.keys() {
            assert_eq!(table.sample(0, 0, k.t).x, curve.eval(k.t), "key at {}", k.t);
        }
        for i in 0..=20_000 {
            let x = i as f32 / 20_000.0;
            let (row, want) = (table.sample(0, 0, x).x, curve.eval(x));
            assert!((row - want).abs() <= peak * 0.003, "{x}: {row} for {want}");
        }
    }
    // More keys than a row holds: simulated as before.
    let mut def = EmitterDef::new("e").appearance("soft_glow", Facing::Camera);
    def.size = Prop::Curve {
        input: Input::ParticleAgeNorm,
        curve: Curve::new((0..200).map(|k| Key::new(k as f32 / 199.0, 1.0)).collect()),
    };
    assert!(!record::recordable(&EffectDef::new("fx").emitter(def), 0));
}

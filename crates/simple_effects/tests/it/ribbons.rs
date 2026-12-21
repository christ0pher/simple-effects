//! Ribbons and trails (spec docs/spec.md SFX-183..SFX-185).

use simple_effects::glam::{Affine3A, Vec3, Vec4};
use simple_effects::ribbon::{self, RibbonUv, uv_v};
use simple_effects::{
    Curve, EffectDef, EffectInstance, EmitterDef, Facing, Input, Inputs, Prop, Strip, codegen, io,
    param,
};
use std::sync::Arc;

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

// spec: SFX-183
#[test]
fn a_joint_s_place_runs_from_the_source_to_the_tail_by_length() {
    // Oldest first: the last joint is the source.
    let p = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(3.0, 0.0, 0.0),
        Vec3::new(4.0, 0.0, 0.0),
    ];
    let s = ribbon::strip(&p, 0.0);
    assert_eq!(s[2], (0.0, 0.0));
    assert!(close(s[1].0, 0.25) && close(s[1].1, 1.0));
    assert!(close(s[0].0, 1.0) && close(s[0].1, 4.0));
    // Broken by max_link: each run by itself, a lone joint at 0.
    let p = [
        Vec3::ZERO,
        Vec3::X,
        Vec3::X * 10.0,
        Vec3::X * 11.0,
        Vec3::X * 30.0,
    ];
    let s = ribbon::strip(&p, 2.0);
    assert_eq!(
        s.iter().map(|x| x.0).collect::<Vec<_>>(),
        [1.0, 0.0, 1.0, 0.0, 0.0]
    );
    assert!(ribbon::strip(&[], 0.0).is_empty());
}

// spec: SFX-185
#[test]
fn the_texture_runs_along_the_band_by_its_mode() {
    assert_eq!(uv_v(RibbonUv::Profile, 0.3, 7.0), 0.5);
    assert_eq!(uv_v(RibbonUv::Stretch, 0.3, 7.0), 0.3);
    assert_eq!(uv_v(RibbonUv::Tile { per_unit: 2.0 }, 0.3, 7.0), 3.5);
    assert_eq!(uv_v(RibbonUv::Tile { per_unit: 0.0 }, 0.3, 7.0), 0.3);
}

fn ribbon(strip: Strip) -> EmitterDef {
    let mut e = EmitterDef::new("r")
        .rate(Prop::Const(50.0))
        .lifetime(Prop::Const(3.0), 0.0)
        .capacity(64)
        .strip(strip);
    e.appearance.facing = Facing::Ribbon { max_link: 0.0 };
    e
}

/// The batch's rows and each row's place along the band (its last vec4).
fn rows(fx: &EffectInstance) -> Vec<(Vec3, f32, f32, f32, f32)> {
    let b = &fx.batches()[0];
    assert!(b.axis);
    (0..b.count as usize)
        .map(|i| {
            let p = b.particle(i);
            let n = p.len();
            (Vec3::new(p[0], p[1], p[2]), p[7], p[13], p[n - 4], p[n - 3])
        })
        .collect()
}

// spec: SFX-184
#[test]
fn a_trail_follows_the_emitter_and_forgets_after_its_length() {
    let e = ribbon(Strip::Trail {
        length: 1.0,
        spacing: 0.5,
    });
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), 1);
    let at = |x: f32| Affine3A::from_translation(Vec3::new(x, 0.0, 0.0));
    // Moving +x by 0.2 each tenth of a second: recorded every 0.5 units, the band ends at the
    // emitter.
    for k in 1..=10 {
        fx.update(0.1, &Inputs::default(), at(0.2 * k as f32));
    }
    let r = rows(&fx);
    assert_eq!(fx.live(), 0, "no particles of its own");
    let xs: Vec<f32> = r.iter().map(|x| x.0.x).collect();
    // Records at 0.2, 0.8, 1.4 (each ≥ 0.5 from the last), then the current origin 2.0.
    assert_eq!(xs.len(), 4, "{xs:?}");
    assert!(close(xs[0], 0.2) && close(xs[1], 0.8) && close(xs[2], 1.4) && close(xs[3], 2.0));
    // Ages: now − recorded; the attached end 0; lifetime the length.
    assert!(close(r[0].2, 0.9) && close(r[3].2, 0.0));
    // The source (the emitter) is 0 along the band, the oldest 1.
    assert!(close(r[3].3, 0.0) && close(r[0].3, 1.0) && close(r[0].4, 1.8));
    // After the length has passed without moving, only the last record and the emitter.
    for _ in 0..12 {
        fx.update(0.1, &Inputs::default(), at(2.0));
    }
    let r = rows(&fx);
    assert!(r.len() <= 2, "{}", r.len());
    // Switched off, the trail is gone; on again it starts afresh.
    let mut off = (**fx.def()).clone();
    off.emitters[0].enabled = false;
    fx.set_def(Arc::new(off.clone()));
    fx.update(0.1, &Inputs::default(), at(2.0));
    assert_eq!(fx.batches()[0].count, 0);
}

// spec: SFX-184
#[test]
fn a_trail_holds_at_most_its_capacity() {
    let mut e = ribbon(Strip::Trail {
        length: 100.0,
        spacing: 0.0,
    });
    e.capacity = 8;
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), 1);
    for k in 0..50 {
        fx.update(
            0.1,
            &Inputs::default(),
            Affine3A::from_translation(Vec3::X * k as f32),
        );
    }
    assert!(fx.batches()[0].count <= 8);
}

// spec: SFX-184, SFX-183
#[test]
fn a_beam_runs_from_the_emitter_to_its_end_with_curves_along_it() {
    let mut e = ribbon(Strip::Beam {
        to: Vec3::new(0.0, 0.0, -4.0),
        segments: 4,
    });
    // Narrowing and fading along the band.
    e.size = Prop::Curve {
        input: Input::Strip,
        curve: Curve::linear(&[(0.0, 1.0), (1.0, 0.2)]),
    };
    e.color = Prop::Curve {
        input: Input::Strip,
        curve: Curve::linear(&[(0.0, Vec4::ONE), (1.0, Vec4::ZERO)]),
    };
    let t = Affine3A::from_translation(Vec3::new(1.0, 2.0, 3.0));
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), 1);
    fx.update(0.1, &Inputs::default(), t);
    let r = rows(&fx);
    assert_eq!(r.len(), 5);
    assert_eq!(fx.live(), 0);
    // Oldest first: the end, then towards the emitter (the source, last).
    assert!(
        (r[0].0 - Vec3::new(1.0, 2.0, -1.0)).length() < 1e-5,
        "{}",
        r[0].0
    );
    assert!((r[4].0 - Vec3::new(1.0, 2.0, 3.0)).length() < 1e-5);
    for (k, x) in r.iter().enumerate() {
        let s = 1.0 - k as f32 / 4.0;
        assert!(close(x.3, s) && close(x.4, 4.0 * s), "{k}: {x:?}");
        assert!(close(x.1, 1.0 - 0.8 * s), "size {k}");
    }
    // The beam's end follows an animation (FX2b).
    let mut def = (**fx.def()).clone();
    def.emitters[0] = def.emitters[0].clone().animate(
        "strip.to.z",
        Prop::Curve {
            input: Input::NodeAge,
            curve: Curve::linear(&[(0.0, -4.0), (1.0, -8.0)]),
        },
    );
    let mut fx = EffectInstance::new(Arc::new(def), 1);
    for _ in 0..10 {
        fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
    }
    let r = rows(&fx);
    assert!((r[0].0.z + 8.0).abs() < 1e-3, "{}", r[0].0);
}

// spec: SFX-183
#[test]
fn particle_ribbons_carry_their_place_and_others_read_zero() {
    let mut fx = EffectInstance::new(
        Arc::new(EffectDef::new("t").emitter(ribbon(Strip::Particles))),
        1,
    );
    for _ in 0..10 {
        fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
    }
    let r = rows(&fx);
    assert!(r.len() > 5);
    // Their places are those ribbon::strip gives their packed positions.
    let ps: Vec<Vec3> = r.iter().map(|x| x.0).collect();
    for (x, (s, d)) in r.iter().zip(ribbon::strip(&ps, 0.0)) {
        assert!(close(x.3, s) && close(x.4, d));
    }
    // A camera-facing emitter has no extra vec4 and its strip input reads 0.
    let mut e = EmitterDef::new("q").rate(Prop::Const(50.0)).capacity(16);
    e.size = Prop::Curve {
        input: Input::Strip,
        curve: Curve::linear(&[(0.0, 0.7), (1.0, 0.1)]),
    };
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), 1);
    fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
    let b = &fx.batches()[0];
    assert!(!b.axis && b.count > 0);
    assert!(close(b.particle(0)[7], 0.7));
}

// spec: SFX-184, SFX-185, SFX-183, SFX-358
#[test]
fn strips_and_textures_are_parameters_files_and_code() {
    let mut def = EffectDef::new("t").emitter(ribbon(Strip::Particles));
    let text = io::to_ron(&def).unwrap();
    assert!(
        !text.contains("strip") && !text.contains("ribbon_uv"),
        "{text}"
    );
    let list = param::params(&def);
    for p in ["r.strip", "r.ribbon_uv"] {
        let q = list.iter().find(|q| q.path == p).unwrap();
        assert!(!q.title.is_empty() && !q.description.is_empty(), "{p}");
    }
    assert!(param::set(&mut def, "r.strip", 1.0).unwrap());
    assert_eq!(
        def.emitters[0].strip,
        Strip::Trail {
            length: 1.0,
            spacing: 0.05
        }
    );
    param::set(&mut def, "r.strip.length", 2.5).unwrap();
    assert!(param::set(&mut def, "r.ribbon_uv", 2.0).unwrap());
    param::set(&mut def, "r.ribbon_uv.per_unit", 0.5).unwrap();
    let text = io::to_ron(&def).unwrap();
    assert!(
        text.contains("strip: Trail(") && text.contains("ribbon_uv: Tile("),
        "{text}"
    );
    assert_eq!(io::from_ron(&text).unwrap(), def);
    let code = codegen::to_rust(&def);
    assert!(
        code.contains("strip: Strip::Trail { length: 2.5, spacing: 0.05 }"),
        "{code}"
    );
    assert!(
        code.contains("ribbon_uv: RibbonUv::Tile { per_unit: 0.5 }"),
        "{code}"
    );
    assert!(param::set(&mut def, "r.strip", 2.0).unwrap());
    let list = param::params(&def);
    for p in ["r.strip.to.z", "r.strip.segments"] {
        assert!(list.iter().any(|q| q.path == p), "{p}");
    }
    assert!(param::INPUTS.contains(&"strip"));
    // SFX-358.
    assert!(!text.contains("ribbon_lead") && !code.contains("ribbon_lead"));
    assert!(param::set(&mut def, "r.ribbon_lead", 1.0).unwrap());
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("ribbon_lead: true"), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    assert!(codegen::to_rust(&def).contains("ribbon_lead: true"));
    // Only a ribbon has them.
    let plain = EffectDef::new("t").emitter(EmitterDef::new("q"));
    assert!(!param::params(&plain).iter().any(|q| q.path == "q.strip"));
}

// spec: SFX-184
#[test]
fn a_beam_below_a_capacity_of_two_draws_nothing() {
    for cap in [0, 1] {
        let mut e = ribbon(Strip::Beam {
            to: Vec3::Z,
            segments: 8,
        });
        e.capacity = cap;
        let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), 1);
        fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
        assert_eq!(fx.batches()[0].count, 0, "capacity {cap}");
    }
    // Capacity 3: two segments.
    let mut e = ribbon(Strip::Beam {
        to: Vec3::Z,
        segments: 8,
    });
    e.capacity = 3;
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), 1);
    fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(fx.batches()[0].count, 3);
}

// spec: SFX-184
#[test]
fn a_trail_s_records_keep_their_seeds_and_go_with_its_mode() {
    let trail = ribbon(Strip::Trail {
        length: 0.35,
        spacing: 0.0,
    });
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(trail.clone())), 1);
    let seeds_at = |fx: &mut EffectInstance, x: f32| {
        fx.update(
            0.1,
            &Inputs::default(),
            Affine3A::from_translation(Vec3::X * x),
        );
        let b = &fx.batches()[0];
        (0..b.count as usize)
            .map(|i| (b.particle(i)[0], b.particle(i)[15].to_bits()))
            .collect::<Vec<_>>()
    };
    let mut seen = std::collections::BTreeMap::new();
    for k in 0..10 {
        for (x, seed) in seeds_at(&mut fx, k as f32) {
            // A record at a place keeps the seed it had.
            assert_eq!(*seen.entry(x.to_bits()).or_insert(seed), seed, "at {x}");
        }
    }
    // Another strip and back: the old records are gone.
    let mut beam = trail.clone();
    beam.strip = Strip::Beam {
        to: Vec3::Z,
        segments: 2,
    };
    fx.set_def(Arc::new(EffectDef::new("t").emitter(beam)));
    fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
    fx.set_def(Arc::new(EffectDef::new("t").emitter(trail)));
    fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(fx.batches()[0].count, 1, "only the new record");
}

// spec: SFX-184
#[test]
fn a_local_trail_moves_with_its_instance_and_a_seek_restores_it() {
    let mut e = ribbon(Strip::Trail {
        length: 1.0,
        spacing: 0.1,
    })
    .animate(
        "offset.x",
        Prop::Curve {
            input: Input::NodeAge,
            curve: Curve::linear(&[(0.0, 0.0), (1.0, 2.0)]),
        },
    );
    e.space = simple_effects::Space::Local;
    let def = Arc::new(EffectDef::new("t").emitter(e));
    let mut fx = EffectInstance::new(def.clone(), 1);
    for _ in 0..8 {
        fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
    }
    let here: Vec<Vec3> = rows(&fx).iter().map(|r| r.0).collect();
    // The instance moved: the whole local trail moves with it.
    let moved = Affine3A::from_translation(Vec3::new(0.0, 5.0, 0.0));
    let mut fx2 = fx.clone();
    fx2.update(0.0, &Inputs::default(), moved);
    let there: Vec<Vec3> = rows(&fx2).iter().map(|r| r.0).collect();
    // (A step of 0 adds the attached head at the last record's place.)
    assert!(there.len() == here.len() || there.len() == here.len() + 1);
    for (a, b) in here.iter().zip(&there) {
        assert!((*b - *a - Vec3::new(0.0, 5.0, 0.0)).length() < 1e-5);
    }
    // A seek replays it bit for bit (SFX-139).
    let mut timeline = simple_effects::Timeline::new(EffectInstance::new(def, 1), 0.1, 3, 8);
    let sought = timeline.seek(0.8, &Inputs::default(), |_| Affine3A::IDENTITY);
    assert_eq!(sought.batches(), fx.batches());
}

// spec: SFX-183, SFX-185
#[test]
fn a_ribbon_with_channels_keeps_its_place_last_and_switching_facing_restarts() {
    let mut e = ribbon(Strip::Particles);
    e.custom = vec![simple_effects::CustomChannel {
        name: "heat".into(),
        value: Prop::Const(Vec4::new(9.0, 9.0, 9.0, 9.0)),
        description: String::new(),
    }];
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e.clone())), 1);
    for _ in 0..5 {
        fx.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
    }
    let b = &fx.batches()[0];
    assert_eq!(b.layout().stride_vec4s(), 6);
    let p = b.particle(0);
    assert_eq!(&p[16..20], &[9.0; 4]);
    assert!(p[20] >= 0.0 && p[20] <= 1.0 && p[22] == 0.0 && p[23] == 0.0);
    // Camera ↔ ribbon changes the stride: a new start; perp ↔ ribbon keeps it.
    let mut camera = e.clone();
    camera.appearance.facing = Facing::Camera;
    assert!(!fx.set_def(Arc::new(EffectDef::new("t").emitter(camera))));
    let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e.clone())), 1);
    let mut perp = e;
    perp.appearance.facing = Facing::Perp {
        viewing_angle_fade: 0.0,
    };
    assert!(fx.set_def(Arc::new(EffectDef::new("t").emitter(perp))));
    // The input's choice reads and writes Strip.
    let mut def = EffectDef::new("t").emitter(EmitterDef::new("q").size(Prop::Curve {
        input: Input::Intensity,
        curve: Curve::linear(&[(0.0, 1.0), (1.0, 2.0)]),
    }));
    let k = param::INPUTS.iter().position(|n| *n == "strip").unwrap() as f32;
    param::set(&mut def, "q.size.input", k).unwrap();
    assert!(matches!(
        def.emitters[0].size,
        Prop::Curve {
            input: Input::Strip,
            ..
        }
    ));
    assert_eq!(param::get(&def, "q.size.input"), Some(k));
}

// spec: SFX-358
#[test]
fn a_particle_ribbon_with_a_lead_reaches_its_moving_source() {
    use simple_effects::ribbon::lead;
    // Halfway between two births the source is half a step further on.
    let p = lead((Vec3::X, 0.05), (Vec3::ZERO, 0.15)).unwrap();
    assert!(p.distance(Vec3::X * 1.5) < 1e-5, "{p}");
    assert_eq!(lead((Vec3::X, 0.1), (Vec3::ZERO, 0.1)), None);

    let run = |on: bool, capacity: u32| {
        let mut e = ribbon(Strip::Particles)
            .rate(Prop::Const(10.0))
            .lifetime(Prop::Const(1.0), 0.0)
            .speed(Prop::Const(0.0), 0.0)
            .capacity(capacity);
        e.size = Prop::Curve {
            input: Input::ParticleAgeNorm,
            curve: Curve::linear(&[(0.0, 1.0), (1.0, 0.0)]),
        };
        e.appearance.ribbon_lead = on;
        let mut fx = EffectInstance::new(Arc::new(EffectDef::new("t").emitter(e)), 1);
        let mut seen = Vec::new();
        for k in 1..=60 {
            let x = k as f32 * 0.5;
            let at = Affine3A::from_translation(Vec3::X * x);
            fx.update(1.0 / 60.0, &Inputs::default(), at);
            seen.push((x, rows(&fx)));
        }
        seen
    };
    let (off, on) = (run(false, 64), run(true, 64));
    let mut gap = 0.0f32;
    for ((x, a), (_, b)) in off.iter().zip(&on) {
        if a.len() < 2 {
            assert_eq!(a, b);
            continue;
        }
        // The same particles, then the lead at the source, as large as the newest one.
        assert_eq!(b.len(), a.len() + 1);
        for (p, q) in a.iter().zip(b) {
            assert_eq!((p.0, p.1, p.2), (q.0, q.1, q.2));
        }
        let (newest, tip) = (a[a.len() - 1], b[b.len() - 1]);
        assert!((tip.0.x - x).abs() < 0.05, "{} {x}", tip.0.x);
        assert_eq!((tip.1, tip.2), (newest.1, newest.2));
        gap = gap.max(x - newest.0.x);
    }
    assert!(
        gap > 2.0,
        "without it the band ends behind the source: {gap}"
    );
    // A full pool: the oldest particle gives its row.
    for ((_, a), (x, b)) in run(false, 4).iter().zip(&run(true, 4)) {
        assert!(b.len() <= 4);
        if a.len() == 4 {
            assert_eq!(b.len(), 4);
            assert_eq!(b[0].0, a[1].0);
            assert!((b[3].0.x - x).abs() < 4.0);
        }
    }
}

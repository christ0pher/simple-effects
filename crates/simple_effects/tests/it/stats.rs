//! Headless runs' numbers (spec docs/spec.md SFX-304).

use simple_effects::glam::{Vec3, Vec4};
use simple_effects::stats::{self, RunConfig};
use simple_effects::{Burst, EffectDef, EmitterDef, Field, Prop, param};

fn one(e: EmitterDef) -> EffectDef {
    let mut def = EffectDef::new("t");
    def.emitters.push(e);
    def
}

fn cfg(def: &EffectDef, seconds: f32) -> RunConfig {
    let mut c = RunConfig::of(def);
    c.seconds = seconds;
    c
}

// spec: SFX-304
#[test]
fn equal_runs_give_equal_stats_and_another_seed_another_fingerprint() {
    let def = one(EmitterDef::new("e"));
    let c = cfg(&def, 2.0);
    assert_eq!(stats::run(&def, &c), stats::run(&def, &c));
    let mut other = c.clone();
    other.seed = 2;
    assert_ne!(
        stats::run(&def, &c).fingerprint,
        stats::run(&def, &other).fingerprint
    );
}

// spec: SFX-304
#[test]
fn a_steady_loop_holds_rate_times_lifetime() {
    // 10 a second living 1 s: about 10 alive once it is steady.
    let def = one(EmitterDef::new("e"));
    let s = stats::run(&def, &cfg(&def, 3.0));
    assert_eq!(s.steps, 180);
    assert!((s.seconds - 3.0).abs() < 1e-4);
    assert_eq!(s.live_curve.len(), 30, "one sample every 0.1 s");
    let e = &s.emitters[0];
    assert!((10..=11).contains(&e.peak_live), "{}", e.peak_live);
    assert_eq!(e.peak_drawn, e.peak_live);
    assert!(e.first_live.unwrap() <= 0.1 + 1e-4);
    assert_eq!(e.last_live, Some(s.seconds));
    assert_eq!(e.full_steps, 0);
    assert!(s.finished_at.is_none(), "a loop never finishes");
    // Speed 1 for at most 1 s from the origin: inside the unit ball, give or take a step.
    let (lo, hi) = e.bounds.unwrap();
    assert!(
        lo.min_element() >= -1.05 && hi.max_element() <= 1.05,
        "{lo} {hi}"
    );
    assert_eq!(s.peak_live, e.peak_live);
}

// spec: SFX-304
#[test]
fn a_one_shot_finishes_after_its_duration_and_longest_life() {
    let mut def = one(EmitterDef::new("e"));
    def.duration = Some(0.5);
    assert_eq!(stats::longest_life(&def), 1.0);
    assert_eq!(stats::default_seconds(&def), 2.0);
    let s = stats::run(&def, &RunConfig::of(&def));
    let t = s.finished_at.expect("over");
    assert!((1.4..=1.6).contains(&t), "{t}");
    assert_eq!(s.live_curve.last(), Some(&0));
    // A loop runs 6 s; a very long life is held to 20 s.
    def.duration = None;
    assert_eq!(stats::default_seconds(&def), stats::LOOP_SECONDS);
    def.duration = Some(1.0);
    def.emitters[0].lifetime = Prop::Const(100.0);
    def.emitters[0].lifetime_jitter = 0.5;
    assert_eq!(stats::longest_life(&def), 150.0);
    assert_eq!(stats::default_seconds(&def), stats::MAX_SECONDS);
}

// spec: SFX-304
#[test]
fn a_small_pool_fills() {
    let mut e = EmitterDef::new("e");
    e.capacity = 4;
    let def = one(e);
    let s = stats::run(&def, &cfg(&def, 2.0));
    assert_eq!(s.emitters[0].peak_live, 4);
    assert!(s.emitters[0].full_steps > 0);
}

// spec: SFX-304
#[test]
fn falling_particles_are_below_the_floor() {
    let mut e = EmitterDef::new("e");
    e.speed = Prop::Const(0.0);
    e.fields.push(Field::Gravity(Vec3::new(0.0, -20.0, 0.0)));
    let mut def = one(e);
    let s = stats::run(&def, &cfg(&def, 2.0));
    let st = &s.emitters[0];
    assert!(st.below_floor > st.particle_steps / 2, "{st:?}");
    // Lifted 100 units above the floor, none reach it.
    def.preview_height = 100.0;
    let s = stats::run(&def, &cfg(&def, 2.0));
    assert_eq!(s.emitters[0].below_floor, 0);
    assert!(s.emitters[0].particle_steps > 0);
}

// spec: SFX-304
#[test]
fn emission_by_distance_needs_motion() {
    let mut e = EmitterDef::new("e");
    e.rate = Prop::Const(0.0);
    e.per_distance = Prop::Const(2.0);
    let def = one(e);
    let still = stats::run(&def, &cfg(&def, 1.0));
    assert_eq!(still.emitters[0].peak_drawn, 0);
    let mut c = cfg(&def, 1.0);
    c.motion = Vec3::new(0.0, 0.0, 4.0);
    let moving = stats::run(&def, &c);
    assert_eq!(moving.motion, c.motion);
    // 4 units at 2 a unit: about 8, all alive (life 1 s).
    let n = moving.emitters[0].peak_live;
    assert!((7..=9).contains(&n), "{n}");
}

// spec: SFX-304
#[test]
fn the_fingerprint_sees_what_is_drawn_only() {
    let def = one(EmitterDef::new("e"));
    let c = cfg(&def, 1.0);
    let base = stats::run(&def, &c).fingerprint;
    let mut texts = def.clone();
    texts.description = "words".into();
    texts.emitters[0].description = "more words".into();
    assert_eq!(stats::run(&texts, &c).fingerprint, base);
    let mut red = def.clone();
    red.emitters[0].color = Prop::Const(Vec4::new(1.0, 0.0, 0.0, 1.0));
    assert_ne!(stats::run(&red, &c).fingerprint, base);
    // A look parameter is drawn by a uniform, not in the batch: still seen.
    let mut a = def.clone();
    a.emitters[0].appearance.look = "glow".into();
    let mut b = a.clone();
    param::set(&mut b, "e.look.width", 3.0).unwrap();
    assert_ne!(
        stats::run(&a, &c).fingerprint,
        stats::run(&b, &c).fingerprint
    );
}

// spec: SFX-304
#[test]
fn peaks_by_keys() {
    let mut e = EmitterDef::new("e");
    assert_eq!(stats::peak(&e.rate), 10.0);
    e.bursts.push(Burst {
        time: 0.0,
        count: 1,
        repeat: None,
        repeat_jitter: 0.0,
        count_jitter: 0.0,
    });
    let mut def = one(e);
    param::set(&mut def, "e.size.kind", 1.0).unwrap();
    param::set(&mut def, "e.size.keys", 3.0).unwrap();
    param::set(&mut def, "e.size.keys[1].value", 7.0).unwrap();
    assert_eq!(stats::peak(&def.emitters[0].size), 7.0);
    assert_eq!(stats::peak4(&def.emitters[0].color), Vec4::ONE);
}

// spec: SFX-309
#[test]
fn spread_frames_most_particles_and_skips_strays() {
    // Particles fly out at speed 1 in every direction: after 1 s near the unit sphere.
    let def = one(EmitterDef::new("e"));
    let c = cfg(&def, 2.0);
    let (lo, hi) = stats::spread(&def, &c, &[1.0, 2.0], 1.0).unwrap();
    assert!(
        lo.min_element() >= -1.05 && hi.max_element() <= 1.05,
        "{lo} {hi}"
    );
    let (lo9, hi9) = stats::spread(&def, &c, &[1.0, 2.0], 0.9).unwrap();
    assert!(lo9.cmpge(lo).all() && hi9.cmple(hi).all());
    assert!((hi9 - lo9).length() < (hi - lo).length());
    // Nothing alive yet, or ever: none.
    let mut off = def.clone();
    off.emitters[0].rate = Prop::Const(0.0);
    assert!(stats::spread(&off, &c, &[1.0], 0.9).is_none());
    assert!(stats::spread(&def, &c, &[], 0.9).is_none());
}

// spec: SFX-309
#[test]
fn spread_frames_a_shaded_surface_whole_and_in_the_world() {
    use simple_effects::emitter::Space;
    use simple_effects::{MeshShape, ParticleMesh, Shade};
    // One still shaded globe 6 units across at the origin: its centre is a point, its drawing
    // a ball of radius 3, and the box is the drawing's.
    let mut e = EmitterDef::new("globe");
    e.rate = Prop::Const(0.0);
    e.bursts = vec![Burst {
        time: 0.0,
        count: 1,
        ..Default::default()
    }];
    e.speed = Prop::Const(0.0);
    e.lifetime = Prop::Const(100.0);
    e.size = Prop::Const(6.0);
    e.appearance.mesh = Some(ParticleMesh {
        shape: MeshShape::Globe,
        ..Default::default()
    });
    e.appearance.shade = Some(Shade::default());
    let def = one(e);
    let c = cfg(&def, 2.0);
    let (lo, hi) = stats::spread(&def, &c, &[1.0], 0.9).unwrap();
    let mesh = def.emitters[0].appearance.mesh.as_ref().unwrap();
    let reach = mesh.reach().unwrap() * 6.0;
    assert!(reach >= 3.0);
    assert!(
        (hi - Vec3::splat(reach)).abs().max_element() < 1e-4,
        "{lo} {hi}"
    );
    assert!(
        (lo + Vec3::splat(reach)).abs().max_element() < 1e-4,
        "{lo} {hi}"
    );
    // Lit (unshaded), the same mesh is a point among points, as a quad is: a stray piece of
    // debris does not set the box.
    for unshaded in [true, false] {
        let mut d = def.clone();
        d.emitters[0].appearance.shade = None;
        if !unshaded {
            d.emitters[0].appearance.mesh = None;
        }
        let (plo, phi) = stats::spread(&d, &c, &[1.0], 0.9).unwrap();
        assert!((phi - plo).length() < 1e-4, "{plo} {phi}");
    }
    // Moving at 2 units/s along x, a local emitter's particle is drawn where the instance is
    // (2 units on at 1 s), and its box is there, in the world.
    let mut moving = def.clone();
    moving.emitters[0].appearance.shade = None;
    moving.emitters[0].space = Space::Local;
    let mut mc = c.clone();
    mc.motion = Vec3::new(2.0, 0.0, 0.0);
    let (mlo, mhi) = stats::spread(&moving, &mc, &[1.0], 0.9).unwrap();
    assert!((mlo - Vec3::new(2.0, 0.0, 0.0)).length() < 0.05, "{mlo}");
    assert!((mhi - mlo).length() < 1e-4, "{mlo} {mhi}");
}

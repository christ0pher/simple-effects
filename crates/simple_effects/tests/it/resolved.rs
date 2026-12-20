//! What an emitter's particles share is read once (spec docs/spec.md SFX-353).

use glam::{Affine3A, Quat, Vec3, Vec4};
use simple_effects::{
    Ctx, Curve, EffectDef, EffectInstance, EmitterDef, Facing, Input, Inputs, Interp, Key, Loop,
    MAX_PARAMS, Prop, Space,
};

/// A small generator, so the cases are the same in every run.
struct Dice(u32);

impl Dice {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[(self.next() * all.len() as f32) as usize]
    }
}

const INPUTS: [Input; 7] = [
    Input::Intensity,
    Input::Lod,
    Input::NodeAge,
    Input::Param(1),
    Input::ParticleAgeNorm,
    Input::Speed,
    Input::Strip,
];

fn ctx(dice: &mut Dice) -> Ctx {
    let mut params = [0.0; MAX_PARAMS];
    params[1] = dice.next() * 1.4 - 0.2;
    Ctx {
        intensity: dice.next(),
        lod: dice.next(),
        node_age: dice.next() * 1.4 - 0.2,
        particle_age_norm: 0.0,
        particle_speed: 0.0,
        params,
        strip: 0.0,
    }
}

fn curve(dice: &mut Dice, loops: bool) -> Curve<Vec4> {
    let keys = 1 + (dice.next() * 8.0) as usize;
    let keys = (0..keys)
        .map(|_| {
            let t = (dice.next() * 8.0).round() / 8.0;
            let v = Vec4::new(dice.next(), dice.next() * 9.0, -dice.next(), dice.next());
            let mut key = Key::new(t, v);
            key.interp = dice.of(&Interp::ALL);
            key
        })
        .collect();
    let curve = Curve::new(keys);
    if loops && dice.next() < 0.3 {
        let (before, after) = (dice.of(&Loop::ALL), dice.of(&Loop::ALL));
        curve.with_loops(before, after)
    } else {
        curve
    }
}

/// The largest difference between `prop` read for a particle alone and through `resolve`, over
/// 40 particles of one emitter, and whether every bit was the same.
fn differs(prop: &Prop<Vec4>, dice: &mut Dice) -> (f32, bool) {
    let shared = ctx(dice);
    let resolved = prop.resolve(&shared);
    let (mut most, mut same) = (0.0_f32, true);
    for _ in 0..40 {
        let particle = Ctx {
            particle_age_norm: dice.next() * 1.2 - 0.1,
            particle_speed: dice.next(),
            strip: dice.next(),
            ..shared
        };
        let (alone, once) = (prop.eval(&particle), resolved.eval(&particle));
        most = most.max((alone - once).abs().max_element());
        same &= alone.to_array().map(f32::to_bits) == once.to_array().map(f32::to_bits);
    }
    (most, same)
}

// spec: SFX-353
#[test]
fn a_resolved_curve_gives_each_particle_the_bits_it_gets_alone() {
    let mut dice = Dice(7);
    for case in 0..4000 {
        let prop = Prop::curve(dice.of(&INPUTS), curve(&mut dice, true));
        assert!(differs(&prop, &mut dice).1, "case {case}: {prop:?}");
    }
    let prop = Prop::Const(Vec4::ONE);
    assert!(differs(&prop, &mut dice).1);
}

// spec: SFX-353
#[test]
fn a_resolved_curve_of_curves_differs_by_rounding_at_most() {
    let mut dice = Dice(11);
    let mut same = 0;
    for case in 0..4000 {
        let first = curve(&mut dice, true);
        let twin = dice.next() < 0.5;
        let keys = (0..1 + (dice.next() * 4.0) as usize)
            .map(|k| {
                let inner = if twin {
                    // The same key times and interpolations, other values.
                    let keys = first.keys().iter().map(|key| {
                        let mut key = *key;
                        key.value *= dice.next() * 2.0;
                        key
                    });
                    Curve::new(keys.collect())
                } else {
                    curve(&mut dice, true)
                };
                (k as f32 / 3.0, inner)
            })
            .collect();
        let prop = Prop::curve2(dice.of(&INPUTS), dice.of(&INPUTS), keys);
        let (most, bits) = differs(&prop, &mut dice);
        same += u32::from(bits);
        // Values up to 18; looping curves go on beyond them.
        assert!(most <= 2e-4, "case {case}: {most} {prop:?}");
    }
    assert!(same > 2000, "{same} of 4000 the same bit for bit");
}

/// The loop for ordinary particles packs what the general one does: a custom channel, which the
/// general one alone packs, changes no other number.
// spec: SFX-353
#[test]
fn ordinary_particles_pack_as_by_the_general_loop() {
    for space in [Space::World, Space::Local] {
        for facing in [Facing::Camera, Facing::Velocity { stretch: 0.3 }] {
            let mut e = EmitterDef::new("e")
                .capacity(64)
                .rate(90.0)
                .size(Prop::curve(
                    Input::ParticleAgeNorm,
                    Curve::new(vec![Key::new(0.0, 0.2), Key::new(1.0, 2.0)]),
                ));
            e.space = space;
            e.appearance.facing = facing;
            e.speed = Prop::Const(4.0);
            e.speed_jitter = 0.5;
            e.spin = (-2.0, 2.0);
            e.speed_range = (0.0, 5.0);
            e.color = Prop::curve(
                Input::Speed,
                Curve::new(vec![
                    Key::new(0.0, Vec4::ONE),
                    Key::new(1.0, Vec4::new(0.1, 3.0, 0.5, 0.0)),
                ]),
            );
            let more = e.clone().custom("more", Vec4::ONE);
            let [mut a, mut b] = [e, more].map(|e| {
                EffectInstance::new(std::sync::Arc::new(EffectDef::new("x").emitter(e)), 7)
            });
            let mut packed = 0;
            for k in 0..60 {
                let t = k as f32 * 0.03;
                let at = Affine3A::from_scale_rotation_translation(
                    Vec3::new(1.0, 2.0, 0.5),
                    Quat::from_rotation_y(t),
                    Vec3::new(t, 0.0, -t * 9.0),
                );
                a.update(0.03, &Inputs::default(), at);
                b.update(0.03, &Inputs::default(), at);
                let (a, b) = (&a.batches()[0], &b.batches()[0]);
                assert_eq!(
                    (a.count, a.bounds, a.unbounded),
                    (b.count, b.bounds, b.unbounded)
                );
                let bits = |r: &[f32]| r[..16].iter().map(|x| x.to_bits()).collect::<Vec<_>>();
                for i in 0..a.count as usize {
                    assert_eq!(bits(a.particle(i)), bits(b.particle(i)));
                }
                packed += a.count;
            }
            assert!(packed > 500);
        }
    }
}

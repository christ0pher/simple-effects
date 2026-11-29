//! Drawing an emitter's particles back to front (spec docs/spec.md SFX-186).

use proptest::prelude::*;
use simple_effects::glam::{Affine3A, Vec3};
use simple_effects::sort::{self, ParticleSort, SortView};
use simple_effects::{
    EffectDef, EffectInstance, EmitterDef, Facing, Inputs, Prop, RenderBatch, Shape, codegen, io,
    param,
};

/// A batch of particles at `places` with `custom` channels; each particle's floats are its
/// index plus a fraction, so a moved particle can be told by its data.
fn batch(places: &[Vec3], custom: usize, axis: bool) -> RenderBatch {
    let mut b = RenderBatch {
        custom,
        axis,
        capacity: places.len() as u32,
        count: places.len() as u32,
        bounds: Some((Vec3::splat(-1.0), Vec3::splat(1.0))),
        ..Default::default()
    };
    let stride = b.layout().stride_floats();
    for (i, p) in places.iter().enumerate() {
        b.data.extend_from_slice(&[p.x, p.y, p.z]);
        b.data
            .extend((3..stride).map(|k| i as f32 * 1000.0 + k as f32));
    }
    b
}

// spec: SFX-186
#[test]
fn a_perspective_view_draws_the_farthest_first() {
    let b = batch(
        &[
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 0.0, -5.0),
            Vec3::new(3.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -2.0),
        ],
        0,
        false,
    );
    let view = SortView::Perspective { eye: Vec3::ZERO };
    // Squared distances 1, 25, 9, 4.
    assert_eq!(sort::order(&b, view), [1, 2, 3, 0]);
    // From another eye the order follows it.
    let view = SortView::Perspective {
        eye: Vec3::new(0.0, 0.0, -6.0),
    };
    // 25, 1, 45, 16.
    assert_eq!(sort::order(&b, view), [2, 0, 3, 1]);
}

// spec: SFX-186
#[test]
fn an_orthographic_view_sorts_by_depth_along_its_forward() {
    let b = batch(
        &[
            Vec3::new(9.0, 0.0, -1.0),
            Vec3::new(-9.0, 0.0, -5.0),
            Vec3::new(0.0, 4.0, -3.0),
        ],
        0,
        false,
    );
    // Looking down −Z: depth = −z; the sideways places do not count.
    let view = SortView::Orthographic {
        forward: Vec3::NEG_Z,
    };
    assert_eq!(sort::order(&b, view), [1, 2, 0]);
}

// spec: SFX-186
#[test]
fn equal_keys_keep_the_pool_s_order_and_nan_is_drawn_first() {
    let b = batch(
        &[
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(f32::NAN, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(0.0, 0.0, 2.0),
        ],
        0,
        false,
    );
    let view = SortView::Perspective { eye: Vec3::ZERO };
    assert_eq!(sort::order(&b, view), [2, 4, 0, 1, 3]);
}

// spec: SFX-186
#[test]
fn a_nan_key_of_either_sign_or_from_an_infinity_is_drawn_first() {
    // A negative NaN position: the key is made the positive NaN.
    let b = batch(
        &[
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(-f32::NAN, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 9.0),
        ],
        0,
        false,
    );
    let view = SortView::Perspective { eye: Vec3::ZERO };
    assert_eq!(sort::order(&b, view), [1, 2, 0]);
    assert!(view.key(Vec3::new(-f32::NAN, 0.0, 0.0)).is_sign_positive());
    // An orthographic view of an infinite position: `inf · 0` is a NaN of either sign.
    let b = batch(
        &[
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(f32::INFINITY, 0.0, 0.0),
            Vec3::new(f32::NEG_INFINITY, 0.0, -3.0),
            Vec3::new(0.0, 0.0, -9.0),
        ],
        0,
        false,
    );
    let view = SortView::Orthographic {
        forward: Vec3::NEG_Z,
    };
    assert_eq!(sort::order(&b, view), [1, 2, 3, 0]);
    let k = view.key(Vec3::new(f32::INFINITY, 0.0, 0.0));
    assert!(k.is_nan() && k.is_sign_positive());
}

// spec: SFX-186
#[test]
fn a_sorted_batch_moves_whole_particles_and_keeps_the_rest() {
    for (custom, axis) in [(0, false), (2, false), (1, true), (4, true)] {
        let b = batch(
            &[
                Vec3::new(0.0, 0.0, 1.0),
                Vec3::new(0.0, 0.0, 3.0),
                Vec3::new(0.0, 0.0, 2.0),
            ],
            custom,
            axis,
        );
        let s = sort::sorted(&b, SortView::Perspective { eye: Vec3::ZERO });
        assert_eq!(s.count, b.count);
        assert_eq!(s.layout(), b.layout());
        assert_eq!(s.bounds, b.bounds);
        assert_eq!(s.capacity, b.capacity);
        assert_eq!(s.emitter, b.emitter);
        assert_eq!(s.data.len(), b.data.len());
        for (to, from) in [1, 2, 0].into_iter().enumerate() {
            assert_eq!(s.particle(to), b.particle(from), "{custom} {axis}");
        }
    }
    // An empty batch stays empty.
    let e = batch(&[], 0, false);
    assert_eq!(
        sort::sorted(&e, SortView::Perspective { eye: Vec3::ZERO }),
        e
    );
}

// spec: SFX-186
#[test]
fn only_a_sorting_emitter_that_is_not_a_ribbon_wants_it() {
    let mut e = EmitterDef::new("smoke");
    assert!(!sort::wants(&e.appearance));
    e.appearance.sort = ParticleSort::BackToFront;
    assert!(sort::wants(&e.appearance));
    e.appearance.facing = Facing::Ribbon { max_link: 0.0 };
    assert!(!sort::wants(&e.appearance));
    e.appearance.facing = Facing::Velocity { stretch: 1.0 };
    assert!(sort::wants(&e.appearance));
}

// spec: SFX-186
#[test]
fn the_effect_s_own_batches_stay_in_the_pool_s_order() {
    let mut e = EmitterDef::new("smoke")
        .rate(Prop::Const(200.0))
        .lifetime(Prop::Const(5.0), 0.0)
        .capacity(64)
        .shape(Shape::Sphere {
            radius: 2.0,
            inner_radius: 0.0,
            surface: false,
            sampling: Default::default(),
        });
    let plain = EffectDef::new("t").emitter(e.clone());
    e.appearance.sort = ParticleSort::BackToFront;
    let sorting = EffectDef::new("t").emitter(e);
    let run = |def: EffectDef| {
        let mut fx = EffectInstance::new(def.into(), 7);
        for _ in 0..20 {
            fx.update(1.0 / 30.0, &Inputs::default(), Affine3A::IDENTITY);
        }
        fx.batches()[0].clone()
    };
    let (a, b) = (run(plain), run(sorting));
    assert!(a.count > 10);
    assert_eq!(a, b);
    // Ages run oldest first.
    let ages: Vec<f32> = (0..b.count as usize).map(|i| b.particle(i)[13]).collect();
    assert!(ages.windows(2).all(|w| w[0] >= w[1]), "{ages:?}");
}

// spec: SFX-186
#[test]
fn the_sort_is_a_choice_left_out_of_files_when_off() {
    let mut def = EffectDef::new("t").emitter(EmitterDef::new("smoke"));
    let text = io::to_ron(&def).unwrap();
    assert!(!text.contains("sort"), "{text}");
    assert_eq!(param::SORTS, ["off", "back_to_front"]);
    let list = param::params(&def);
    let p = list.iter().find(|p| p.path == "smoke.sort").unwrap();
    assert_eq!(p.value, 0.0);
    assert!(!p.title.is_empty() && p.description.contains("back to front"));
    assert!(!param::set(&mut def, "smoke.sort", 1.0).unwrap());
    assert_eq!(def.emitters[0].appearance.sort, ParticleSort::BackToFront);
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("sort: BackToFront"), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    assert!(codegen::to_rust(&def).contains("sort: ParticleSort::BackToFront"));
    assert!(!param::set(&mut def, "smoke.sort", 0.0).unwrap());
    assert!(!io::to_ron(&def).unwrap().contains("sort"));
}

proptest! {
    // spec: SFX-186
    #[test]
    fn the_order_is_a_permutation_with_keys_descending(
        places in proptest::collection::vec((-50.0f32..50.0, -50.0f32..50.0, -50.0f32..50.0), 0..200),
        eye in (-60.0f32..60.0, -60.0f32..60.0, -60.0f32..60.0),
        ortho in any::<bool>(),
    ) {
        let places: Vec<Vec3> = places.into_iter().map(|(x, y, z)| Vec3::new(x, y, z)).collect();
        let b = batch(&places, 1, false);
        let eye = Vec3::new(eye.0, eye.1, eye.2);
        let view = if ortho {
            SortView::Orthographic { forward: eye.normalize_or(Vec3::NEG_Z) }
        } else {
            SortView::Perspective { eye }
        };
        let order = sort::order(&b, view);
        let mut seen = order.clone();
        seen.sort_unstable();
        prop_assert_eq!(seen, (0..places.len() as u32).collect::<Vec<_>>());
        for w in order.windows(2) {
            let (ka, kb) = (view.key(places[w[0] as usize]), view.key(places[w[1] as usize]));
            prop_assert!(ka > kb || (ka == kb && w[0] < w[1]));
        }
        // The same batch and view, the same order.
        prop_assert_eq!(sort::order(&b, view), order);
    }
}

// spec: SFX-188
#[test]
fn key_bits_order_as_total_cmp_with_nan_positive() {
    let keys = [
        f32::NEG_INFINITY,
        -1e30,
        -2.0,
        -1e-40,
        -0.0,
        0.0,
        1e-40,
        3.0,
        1e30,
        f32::INFINITY,
        f32::NAN,
    ];
    for w in keys.windows(2) {
        assert!(sort::key_bits(w[0]) < sort::key_bits(w[1]), "{w:?}");
    }
    assert_eq!(sort::key_bits(-f32::NAN), sort::key_bits(f32::NAN));
    // A dead slot is below every key, −∞ included, and padding below that.
    assert_eq!(sort::key_bits(f32::NEG_INFINITY), 0x007f_ffff);
    assert!(sort::key_bits(f32::NEG_INFINITY) > sort::DEAD_KEY_BITS);
    const { assert!(sort::DEAD_KEY_BITS > sort::PAD_KEY_BITS) };
}

// spec: SFX-188
#[test]
fn the_networks_stages_grow_by_prefix() {
    assert_eq!(sort::bitonic_size(0), 2);
    assert_eq!(sort::bitonic_size(1), 2);
    assert_eq!(sort::bitonic_size(5), 8);
    assert_eq!(sort::bitonic_size(64), 64);
    assert_eq!(sort::bitonic_stages(2), [(1, 2)]);
    assert_eq!(
        sort::bitonic_stages(8),
        [(1, 2), (2, 4), (1, 4), (4, 8), (2, 8), (1, 8)]
    );
    let big = sort::bitonic_stages(1 << 12);
    assert_eq!(big.len(), 12 * 13 / 2);
    for m in 1..16 {
        assert_eq!(
            sort::bitonic_stage_count(1 << m),
            sort::bitonic_stages(1 << m).len()
        );
    }
    for m in 1..12 {
        let small = sort::bitonic_stages(1 << m);
        assert_eq!(small[..], big[..small.len()]);
    }
}

proptest! {
    // spec: SFX-188
    #[test]
    fn the_network_sorts_as_the_pairs_sort(
        keys in proptest::collection::vec(prop_oneof![
            (-5i32..5).prop_map(|k| k as f32),
            any::<f32>(),
            Just(f32::NEG_INFINITY),
            Just(-f32::NAN),
        ], 0..300),
    ) {
        let view = SortView::Orthographic { forward: Vec3::Z };
        let places: Vec<Vec3> = keys.iter().map(|k| Vec3::new(0.0, 0.0, *k)).collect();
        let n = sort::bitonic_size(keys.len() as u32) as usize;
        let mut entries: Vec<(u32, u32)> = (0..n as u32)
            .map(|i| places.get(i as usize).map_or((0, i), |p| (sort::key_bits(view.key(*p)), i)))
            .collect();
        let mut want = entries.clone();
        want.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        sort::bitonic_sort(&mut entries);
        prop_assert_eq!(&entries, &want);
        // The real entries in the CPU order (SFX-186) come first, as `order` gives them.
        let b = batch(&places, 0, false);
        let cpu = sort::order(&b, view);
        let gpu: Vec<u32> = entries.iter().map(|e| e.1).filter(|s| (*s as usize) < keys.len()).collect();
        prop_assert_eq!(gpu, cpu);
    }
}

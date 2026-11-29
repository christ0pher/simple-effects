//! The low-resolution particle pass's data and arithmetic (spec docs/spec.md SFX-177, SFX-178).

use simple_effects::low_res::{LOW_RES_EDGE, is_edge, low_res_depth, upsample_weights};
use simple_effects::{EffectDef, EmitterDef, Resolution, Rng, codegen, io, param};

// spec: SFX-177
#[test]
fn the_resolution_is_a_choice_left_out_of_files_when_full() {
    assert_eq!(
        [Resolution::Full, Resolution::Half, Resolution::Quarter].map(Resolution::divisor),
        [1, 2, 4]
    );
    let mut def = EffectDef::new("t").emitter(EmitterDef::new("smoke"));
    let text = io::to_ron(&def).unwrap();
    assert!(!text.contains("resolution"), "{text}");
    let list = param::params(&def);
    let p = list.iter().find(|p| p.path == "smoke.resolution").unwrap();
    assert_eq!(p.value, 0.0);
    assert!(!p.title.is_empty() && p.description.contains("depth prepass"));
    assert_eq!(param::RESOLUTIONS, ["full", "half", "quarter"]);
    // Not structural: the parameter list keeps its shape.
    assert!(!param::set(&mut def, "smoke.resolution", 2.0).unwrap());
    assert_eq!(def.emitters[0].appearance.resolution, Resolution::Quarter);
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("resolution: Quarter"), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    assert!(codegen::to_rust(&def).contains("resolution: Resolution::Quarter"));
    // Back to full: out of the file again.
    assert!(!param::set(&mut def, "smoke.resolution", 0.0).unwrap());
    assert!(!io::to_ron(&def).unwrap().contains("resolution"));
}

// spec: SFX-178
#[test]
fn the_low_resolution_depth_is_the_farthest_of_its_block() {
    // Reverse Z: smaller is farther.
    assert_eq!(low_res_depth(&[0.5, 0.2, 0.9, 0.3]), 0.2);
    assert_eq!(low_res_depth(&[0.7]), 0.7);
    assert_eq!(low_res_depth(&[f32::NAN, 0.4]), 0.4);
    assert_eq!(low_res_depth(&[]), 0.0);
    assert_eq!(low_res_depth(&[f32::NAN]), 0.0);
}

// spec: SFX-178
#[test]
fn the_upsample_blends_on_flat_depth_and_takes_the_nearest_at_edges() {
    // Flat: bilinear.
    let w = upsample_weights(0.5, [0.5; 4], [0.25, 0.75], LOW_RES_EDGE);
    let want = [0.75 * 0.25, 0.25 * 0.25, 0.75 * 0.75, 0.25 * 0.75];
    for k in 0..4 {
        assert!((w[k] - want[k]).abs() < 1e-6, "{w:?}");
    }
    // Within the threshold still bilinear.
    let w = upsample_weights(0.5, [0.5, 0.54, 0.47, 0.5], [0.5, 0.5], LOW_RES_EDGE);
    assert_eq!(w, [0.25; 4]);
    // An edge: a near wall (0.9) over far ground (0.1); a pixel of the wall takes the wall's
    // texel, one of the ground the ground's.
    assert_eq!(
        upsample_weights(0.9, [0.1, 0.9, 0.1, 0.88], [0.0, 0.0], LOW_RES_EDGE),
        [0.0, 1.0, 0.0, 0.0]
    );
    assert_eq!(
        upsample_weights(0.1, [0.9, 0.9, 0.1, 0.1], [0.9, 0.1], LOW_RES_EDGE),
        [0.0, 0.0, 1.0, 0.0]
    );
    // Properties: weights in [0, 1] summing to 1.
    let mut rng = Rng::new(3, 0);
    for _ in 0..5000 {
        let full = rng.next_f32();
        let low = [
            rng.next_f32(),
            rng.next_f32(),
            rng.next_f32(),
            rng.next_f32(),
        ];
        let frac = [rng.next_f32(), rng.next_f32()];
        let w = upsample_weights(full, low, frac, LOW_RES_EDGE);
        assert!(w.iter().all(|x| (0.0..=1.0).contains(x)), "{w:?}");
        assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-5, "{w:?}");
    }
}

// spec: SFX-212
#[test]
fn an_edge_is_where_the_upsample_does_not_blend() {
    let t = LOW_RES_EDGE;
    // Flat depth: no edge.
    assert!(!is_edge(0.5, [0.5; 4], t));
    assert!(!is_edge(0.5, [0.46, 0.54, 0.5, 0.5], t));
    // One texel too far: an edge.
    assert!(is_edge(0.5, [0.5, 0.5, 0.5, 0.2], t));
    // A thin bar in front (larger, reverse Z) of a far background.
    assert!(is_edge(0.9, [0.1; 4], t));
    // NaN depths are never within the limit.
    assert!(is_edge(0.5, [f32::NAN, 0.5, 0.5, 0.5], t));
    // Exactly where the weights stop being bilinear.
    let mut rng = Rng::new(9, 0);
    for _ in 0..2000 {
        let full = rng.next_f32();
        let low = [0; 4].map(|_| full + (rng.next_f32() - 0.5) * 0.2 * full);
        let w = upsample_weights(full, low, [0.3, 0.6], t);
        let bilinear = (w[0] - 0.7 * 0.4).abs() < 1e-6 && (w[3] - 0.3 * 0.6).abs() < 1e-6;
        assert_eq!(is_edge(full, low, t), !bilinear, "{full} {low:?} {w:?}");
    }
}

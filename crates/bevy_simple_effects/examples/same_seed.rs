//! Determinism (`docs/guide`, chapter "Determinism and the spec"; spec `docs/spec.md` SFX-012,
//! SFX-251): the same definition, seed and updates give bit-identical particles. It runs the
//! core alone, without an app or a window, and prints one line.
//!
//! ```text
//! cargo run -p bevy_simple_effects --example same_seed
//! ```

// ANCHOR: imports
use bevy_simple_effects::effects;
use bevy_simple_effects::simple_effects::glam::{Affine3A, Vec3};
use bevy_simple_effects::simple_effects::{EffectInstance, Inputs};
use std::sync::Arc;
// ANCHOR_END: imports

// ANCHOR: run
/// Every emitter's packed particles after two seconds of `thruster_flame`, as bits.
fn run(seed: u64) -> Vec<u32> {
    let def = Arc::new(effects::thruster_flame::def());
    let mut fx = EffectInstance::new(def, seed);
    let inputs = Inputs {
        intensity: 0.7,
        ..Inputs::default()
    };
    for frame in 0..120 {
        // The effect moves along X: its transform is one of the update's arguments.
        let at = Affine3A::from_translation(Vec3::new(frame as f32 * 0.05, 0.0, 0.0));
        fx.update(1.0 / 60.0, &inputs, at);
    }
    fx.batches()
        .iter()
        .flat_map(|batch| batch.data.iter().map(|x| x.to_bits()))
        .collect()
}

fn main() {
    let (a, b, other) = (run(7), run(7), run(8));
    assert!(!a.is_empty());
    assert_eq!(a, b, "the same seed and updates: the same particles");
    assert_ne!(a, other, "another seed: other particles");
    println!(
        "{} numbers, bit for bit the same in both runs of seed 7",
        a.len()
    );
}
// ANCHOR_END: run

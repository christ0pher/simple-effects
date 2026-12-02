//! The preview height (spec docs/spec.md SFX-279): how high above the floor a preview shows an
//! effect's origin, a viewing hint in the definition that no particle reads; the parameter,
//! its explanation, files and code.

use proptest::prelude::*;
use simple_effects::glam::{Affine3A, Quat, Vec3};
use simple_effects::{
    EffectDef, EffectInstance, EmitterDef, Field, Inputs, MAX_PREVIEW_HEIGHT, Prop, Shape, Space,
    codegen, io, param,
};
use std::sync::Arc;

fn sample() -> EffectDef {
    EffectDef::new("hover")
        .describe("A sample in the air.")
        .emitter(
            EmitterDef::new("spray")
                .shape(Shape::sphere(0.3, false))
                .rate(Prop::Const(40.0))
                .lifetime(Prop::Const(1.2), 0.1)
                .speed(Prop::Const(1.5), 0.2)
                .capacity(128)
                .field(Field::Gravity(Vec3::new(0.0, -9.8, 0.0)))
                .field(Field::noise(0.8, 1.5)),
        )
        .emitter(EmitterDef {
            space: Space::World,
            ..EmitterDef::new("trail")
                .rate(Prop::Const(25.0))
                .lifetime(Prop::Const(0.8), 0.1)
                .speed(Prop::Const(0.5), 0.2)
                .capacity(64)
        })
}

/// What an instance shows and keeps, as bits: each batch's count and floats, each pool's ages,
/// places and velocities.
fn bits(fx: &EffectInstance) -> Vec<Vec<u32>> {
    let v = |p: Vec3| p.to_array().map(f32::to_bits);
    let mut out = Vec::new();
    for (e, b) in fx.batches().iter().enumerate() {
        let mut row = vec![b.count];
        row.extend(b.data.iter().map(|x| x.to_bits()));
        let pool = fx.pool(e);
        for i in 0..pool.len() {
            row.push(pool.age[i].to_bits());
            row.extend(v(pool.position[i]));
            row.extend(v(pool.velocity[i]));
        }
        out.push(row);
    }
    out
}

// spec: SFX-279
#[test]
fn the_preview_height_is_a_parameter_with_its_explanation() {
    let mut def = sample();
    let list = param::params(&def);
    let at = list
        .iter()
        .position(|p| p.path == "effect.preview_height")
        .unwrap();
    assert_eq!(list[at - 1].path, "effect.variants");
    let p = &list[at];
    assert_eq!(
        p.kind,
        param::ParamKind::Float {
            min: 0.0,
            max: 10.0
        }
    );
    assert_eq!((p.value, p.structural, p.group), (0.0, false, "effect"));
    assert_eq!(p.title, "Preview height");
    assert!(
        p.description.contains("editor and the gallery")
            && p.description.contains("particles are the same")
            && p.unit.contains("above the floor"),
        "{p:?}"
    );
    assert_eq!(
        param::set(&mut def, "effect.preview_height", 1.2),
        Ok(false)
    );
    assert_eq!(def.preview_height, 1.2);
    assert_eq!(param::get(&def, "effect.preview_height"), Some(1.2));
    // Past the slider's typical range is taken (a space effect hangs higher).
    assert_eq!(
        param::set(&mut def, "effect.preview_height", 40.0),
        Ok(false)
    );
    assert_eq!(def.preview_height, 40.0);
    // Refused: below the floor, above the highest, not finite. Nothing changes.
    assert_eq!(MAX_PREVIEW_HEIGHT, 1000.0);
    assert_eq!(
        param::set(&mut def, "effect.preview_height", MAX_PREVIEW_HEIGHT),
        Ok(false)
    );
    assert_eq!(
        param::set(&mut def, "effect.preview_height", 40.0),
        Ok(false)
    );
    for bad in [-0.5, 1000.5, f32::NAN, f32::INFINITY] {
        let before = def.clone();
        assert!(
            param::set(&mut def, "effect.preview_height", bad).is_err(),
            "{bad}"
        );
        assert_eq!(def, before);
    }
    assert_eq!(
        param::set(&mut def, "effect.preview_height", 0.0),
        Ok(false)
    );
    assert_eq!(def, sample());
    // Validation names it.
    assert!(param::validate(&sample().preview_height(3.4)).is_ok());
    let errors = param::validate(&sample().preview_height(-1.0)).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|e| e.path == "effect.preview_height" && e.message.contains("negative")),
        "{errors:?}"
    );
    let errors = param::validate(&sample().preview_height(1e6)).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|e| e.path == "effect.preview_height" && e.message.contains("above")),
        "{errors:?}"
    );
    let errors = param::validate(&sample().preview_height(f32::NAN)).unwrap_err();
    assert!(errors.iter().any(|e| e.path == "effect.preview_height"));
}

// spec: SFX-279
#[test]
fn files_and_code_hold_a_preview_height_only_when_there_is_one() {
    assert_eq!(EffectDef::default().preview_height, 0.0);
    // None: nothing written, and what is written reads back without one.
    let plain = sample();
    let text = io::to_ron(&plain).unwrap();
    assert!(!text.contains("preview_height"), "{text}");
    assert_eq!(io::from_ron(&text).unwrap().preview_height, 0.0);
    assert!(!codegen::to_rust(&plain).contains("preview_height"));
    // One: written after the duration (and a prewarm), read back.
    let raised = sample().prewarm(1.0).preview_height(1.5);
    let text = io::to_ron(&raised).unwrap();
    assert!(
        text.contains("    duration: None,\n    prewarm: 1.0,\n    preview_height: 1.5,\n"),
        "{text}"
    );
    assert_eq!(io::from_ron(&text).unwrap(), raised);
    let rust = codegen::to_rust(&raised);
    assert!(rust.contains("        preview_height: 1.5,\n"), "{rust}");
    assert!(rust.contains("..Default::default()"));
    // A file from before the field reads as it did, and writes back as it was.
    let old = io::to_ron(&plain).unwrap();
    assert_eq!(io::to_ron(&io::from_ron(&old).unwrap()).unwrap(), old);
    let without = text.replace("    preview_height: 1.5,\n", "");
    assert_eq!(io::from_ron(&without).unwrap(), sample().prewarm(1.0));
}

/// The checked-in snippet of [`snippet_def`]. Regenerate with `SIMPLE_EFFECTS_BLESS=1`.
const SNIPPET: &str = include_str!("snippets/preview_height.rs.txt");
const SNIPPET_PATH: &str = "tests/it/snippets/preview_height.rs.txt";

mod snippet {
    #[allow(unused_imports)]
    use simple_effects::glam::{Vec3, Vec4};
    use simple_effects::*;
    include!("snippets/preview_height.rs.txt");
}

fn snippet_def() -> EffectDef {
    EffectDef::new("raised")
        .emitter(EmitterDef::new("glow").capacity(8))
        .preview_height(1.25)
}

// spec: SFX-279
#[test]
fn the_preview_height_round_trips_through_the_rust_snippet() {
    let def = snippet_def();
    let text = codegen::to_rust(&def);
    if std::env::var_os("SIMPLE_EFFECTS_BLESS").is_some() {
        std::fs::write(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(SNIPPET_PATH),
            &text,
        )
        .unwrap();
        return;
    }
    assert_eq!(
        text, SNIPPET,
        "the snippet is stale: run with SIMPLE_EFFECTS_BLESS=1"
    );
    assert_eq!(snippet::def(), def);
}

/// Somewhere that is not the origin, turned.
fn place(t: f32) -> Affine3A {
    Affine3A::from_rotation_translation(
        Quat::from_rotation_y(0.4 + t),
        Vec3::new(2.0 * t, 1.0, -3.0),
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    // spec: SFX-279, SFX-012
    #[test]
    fn no_particle_reads_the_preview_height(height in 0.0f32..50.0, seed in any::<u64>()) {
        // Two instances of definitions that differ only in the height: bit for bit the same
        // particles and batches, step for step, wherever the entity is.
        let a = Arc::new(sample());
        let b = Arc::new(sample().preview_height(height));
        let mut x = EffectInstance::new(a, seed);
        let mut y = EffectInstance::new(b, seed);
        let inputs = Inputs { intensity: 0.8, ..Inputs::default() };
        for k in 0..40 {
            let at = place(k as f32 / 60.0);
            x.update(1.0 / 60.0, &inputs, at);
            y.update(1.0 / 60.0, &inputs, at);
            prop_assert_eq!(bits(&x), bits(&y));
        }
    }
}

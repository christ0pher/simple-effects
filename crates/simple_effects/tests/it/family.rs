//! Two styles of an effect (spec docs/spec.md SFX-327, SFX-328): the style and family of a
//! definition, how families are grouped and checked, and the contract two versions keep.

use simple_effects::family::{self, STYLES, contract, problems, versions};
use simple_effects::glam::Vec3;
use simple_effects::quick::Control;
use simple_effects::{EffectDef, EmitterDef, Style, codegen, io, param};

fn effect(name: &str) -> EffectDef {
    EffectDef::new(name).emitter(EmitterDef::new("e").rate(10.0))
}

fn shader(name: &str, family: &str) -> EffectDef {
    effect(name).style(Style::Shader).family(family)
}

// spec: SFX-327
#[test]
fn a_style_and_a_family_are_data() {
    let plain = effect("shield");
    assert_eq!(plain.style, Style::Particles);
    assert_eq!(plain.family, "");
    assert_eq!(plain.family_name(), "shield");
    // Left out of files at the defaults: old files read the same.
    let text = io::to_ron(&plain).unwrap();
    assert!(
        !text.contains("style") && !text.contains("family"),
        "{text}"
    );
    assert_eq!(io::from_ron(&text).unwrap(), plain);
    // Written and read back otherwise.
    let twin = shader("shield_shader", "shield");
    assert_eq!(twin.family_name(), "shield");
    let text = io::to_ron(&twin).unwrap();
    assert!(
        text.contains("style: Shader") && text.contains("family: \"shield\""),
        "{text}"
    );
    assert_eq!(io::from_ron(&text).unwrap(), twin);
    // The names.
    assert_eq!(STYLES, ["particles", "shader"]);
    for s in family::STYLE_LIST {
        assert_eq!(Style::named(s.name()), Some(s));
    }
    assert_eq!(Style::named("volume"), None);
    // The Rust export writes them when they are not the defaults.
    let rust = codegen::to_rust(&twin);
    assert!(rust.contains("style: Style::Shader,"), "{rust}");
    assert!(rust.contains("family: \"shield\".into(),"), "{rust}");
    let rust = codegen::to_rust(&plain);
    assert!(
        !rust.contains("style:") && !rust.contains("family:"),
        "{rust}"
    );
    // Compared by `diff`: the style as a parameter, the family as a text.
    let changes = simple_effects::diff::diff(&effect("shield_shader"), &twin);
    let paths: Vec<&str> = changes.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(paths, ["effect.family", "effect.style"], "{changes:?}");
}

// spec: SFX-327
#[test]
fn the_style_is_a_parameter_with_its_doc() {
    let mut def = effect("shield");
    let p = param::params(&def)
        .into_iter()
        .find(|p| p.path == "effect.style")
        .expect("effect.style");
    assert!(!p.title.is_empty() && !p.description.is_empty());
    assert!(!p.description.contains("  "), "{}", p.description);
    assert_eq!(p.value, 0.0);
    assert!(param::set(&mut def, "effect.style", 1.0).is_ok());
    assert_eq!(def.style, Style::Shader);
    // Another choice is refused, nothing changed.
    let before = def.clone();
    assert!(param::set(&mut def, "effect.style", 2.0).is_err());
    assert_eq!(def, before);
    // No particle reads it: the same particles in either style.
    let run = |d: &EffectDef| {
        let mut i = simple_effects::EffectInstance::new(std::sync::Arc::new(d.clone()), 7);
        for _ in 0..30 {
            i.update(
                1.0 / 60.0,
                &Default::default(),
                simple_effects::glam::Affine3A::IDENTITY,
            );
        }
        i.pool(0).position.clone()
    };
    assert_eq!(run(&def), run(&effect("shield")));
}

// spec: SFX-327
#[test]
fn families_are_grouped_and_checked() {
    let defs = [
        effect("shield"),
        shader("shield_shader", "shield"),
        effect("portal"),
        effect("lone"),
        shader("portal_shader", "portal"),
    ];
    let v = versions(defs.iter());
    assert_eq!(
        v.keys().map(String::as_str).collect::<Vec<_>>(),
        ["lone", "portal", "shield"]
    );
    let shield = &v["shield"];
    assert_eq!(shield[&Style::Particles][0].name, "shield");
    assert_eq!(shield[&Style::Shader][0].name, "shield_shader");
    assert_eq!(v["lone"].len(), 1);
    assert!(problems(defs.iter()).is_empty());
    // Two shader versions of one family.
    let two = [
        effect("shield"),
        shader("a", "shield"),
        shader("b", "shield"),
    ];
    let p = problems(two.iter());
    assert_eq!(p.len(), 1, "{p:?}");
    assert_eq!(p[0].0, "b.style");
    // A family named after a shader version.
    let wrong = [shader("glow", ""), shader("glow_two", "glow")];
    let paths: Vec<String> = problems(wrong.iter()).into_iter().map(|p| p.0).collect();
    assert!(paths.contains(&"glow_two.family".to_string()), "{paths:?}");
    // A family named after a particles effect of another family.
    let other = [effect("glow").family("x"), shader("glow_shader", "glow")];
    let paths: Vec<String> = problems(other.iter()).into_iter().map(|p| p.0).collect();
    assert_eq!(paths, ["glow_shader.family"]);
    // A shader version alone (its particles version not loaded) is no problem.
    assert!(problems([shader("x_shader", "x")].iter()).is_empty());
}

// spec: SFX-328
#[test]
fn two_versions_keep_one_contract() {
    let slider = || Control::slider("radius", "Radius", (0.5, 2.5), 1.0);
    let color = || Control::color("color", "Colour", Vec3::new(0.3, 0.7, 1.0));
    let with = |name: &str, controls: Vec<Control>, duration: Option<f32>| {
        let mut d = effect(name);
        d.controls = controls;
        d.duration = duration;
        d
    };
    let a = with("a", vec![color(), slider()], None);
    assert!(contract(&a, &with("b", vec![color(), slider()], None)).is_empty());
    // Another order, another control, a missing one.
    assert_eq!(
        contract(&a, &with("b", vec![slider(), color()], None)).len(),
        1
    );
    assert_eq!(contract(&a, &with("b", vec![color()], None)).len(), 1);
    // A slider's range, default or whole numbers; a colour's default; a kind.
    let changed = |f: &dyn Fn(&mut Control)| {
        let mut s = slider();
        f(&mut s);
        contract(&a, &with("b", vec![color(), s], None))
    };
    use simple_effects::quick::ControlKind;
    assert_eq!(
        changed(&|c| if let ControlKind::Slider { max, .. } = &mut c.kind {
            *max = 3.0
        })
        .len(),
        1
    );
    assert_eq!(
        changed(
            &|c| if let ControlKind::Slider { default, .. } = &mut c.kind {
                *default = 1.5
            }
        )
        .len(),
        1
    );
    assert_eq!(changed(&|c| c.whole = true).len(), 1);
    // A value or a title is the version's own.
    assert!(
        changed(
            &|c| if let ControlKind::Slider { value, .. } = &mut c.kind {
                *value = 2.0
            }
        )
        .is_empty()
    );
    assert!(changed(&|c| c.title = "Size".into()).is_empty());
    let mut other = color();
    if let ControlKind::Color { default, .. } = &mut other.kind {
        *default = Vec3::ONE;
    }
    assert_eq!(
        contract(&a, &with("b", vec![other, slider()], None)).len(),
        1
    );
    let kind = Control::slider("color", "Colour", (0.0, 1.0), 0.5);
    assert_eq!(
        contract(&a, &with("b", vec![kind, slider()], None)).len(),
        1
    );
    // One loops, the other ends.
    let ends = |d: f32| with("b", vec![color(), slider()], Some(d));
    assert_eq!(contract(&a, &ends(2.0)).len(), 1);
    // Durations: within max(0.25 s, 10 % of the longer).
    let one_shot = with("a", vec![color(), slider()], Some(2.0));
    assert!(contract(&one_shot, &ends(2.2)).is_empty());
    assert!(contract(&one_shot, &ends(2.25)).is_empty());
    assert_eq!(contract(&one_shot, &ends(2.3)).len(), 1);
    let long = with("a", vec![color(), slider()], Some(10.0));
    assert!(contract(&long, &ends(9.0)).is_empty());
    assert_eq!(contract(&long, &ends(8.9)).len(), 1);
    // Symmetric.
    assert_eq!(contract(&ends(2.3), &one_shot).len(), 1);
}

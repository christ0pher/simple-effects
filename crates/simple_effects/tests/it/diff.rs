//! Definitions compared by parameter (spec docs/spec.md SFX-307).

use simple_effects::diff::{Change, diff};
use simple_effects::{EffectDef, EmitterDef, param};

fn def() -> EffectDef {
    let mut d = EffectDef::new("t");
    d.emitters.push(EmitterDef::new("a"));
    d
}

// spec: SFX-307
#[test]
fn a_definition_equals_itself() {
    assert_eq!(diff(&def(), &def()), []);
}

// spec: SFX-307
#[test]
fn one_parameter_is_one_change() {
    let a = def();
    let mut b = def();
    param::set(&mut b, "a.capacity", 99.0).unwrap();
    assert_eq!(
        diff(&a, &b),
        [Change {
            path: "a.capacity".into(),
            before: Some("64".into()),
            after: Some("99".into()),
        }]
    );
    // A choice by name.
    let mut c = def();
    param::set(&mut c, "a.shape", 1.0).unwrap();
    let ch = diff(&a, &c);
    let shape = ch.iter().find(|c| c.path == "a.shape").unwrap();
    assert_eq!(shape.before.as_deref(), Some("point"));
    assert_eq!(shape.after.as_deref(), Some("sphere"));
    // The sphere's own parameters are on one side only.
    assert!(
        ch.iter()
            .any(|c| c.path.starts_with("a.shape.") && c.before.is_none())
    );
}

// spec: SFX-307
#[test]
fn emitters_and_texts() {
    let a = def();
    let mut b = def();
    b.description = "new".into();
    b.emitters.push(EmitterDef::new("b"));
    b.emitters[0].appearance.look = "glow".into();
    let ch = diff(&a, &b);
    assert!(ch.contains(&Change {
        path: "b".into(),
        before: None,
        after: Some("emitter".into()),
    }));
    assert!(ch.contains(&Change {
        path: "effect.description".into(),
        before: Some(String::new()),
        after: Some("new".into()),
    }));
    assert!(ch.contains(&Change {
        path: "a.look".into(),
        before: Some("soft_glow".into()),
        after: Some("glow".into()),
    }));
    let mut paths: Vec<&str> = ch.iter().map(|c| c.path.as_str()).collect();
    let n = paths.len();
    paths.sort();
    assert_eq!(paths.len(), n);
    assert!(
        ch.windows(2).all(|w| w[0].path <= w[1].path),
        "sorted by path"
    );
    // Every other change is the new emitter's (its parameters, its texts) or the new look's
    // parameters.
    for c in &ch {
        assert!(
            c.path == "effect.description"
                || c.path == "a.look"
                || (c.path.starts_with("a.look.") && c.before.is_none())
                || c.path.starts_with('b'),
            "{c:?}"
        );
    }
}

// spec: SFX-307
#[test]
fn controls_channels_and_links() {
    use simple_effects::quick::{Control, ControlTarget, MapMode};
    let mut a = def();
    let mut c = Control::slider("size", "Size", (0.5, 2.0), 1.0);
    c.targets.push(ControlTarget::multiply("a.quick.size"));
    a.controls.push(c);
    let changed = |f: &dyn Fn(&mut EffectDef)| {
        let mut b = a.clone();
        f(&mut b);
        diff(&a, &b).into_iter().map(|c| c.path).collect::<Vec<_>>()
    };
    assert_eq!(
        changed(&|b| b.controls[0].targets[0].path = "a.quick.speed".into()),
        ["control.size.targets"]
    );
    assert_eq!(
        changed(&|b| b.controls[0].targets[0].mode = MapMode::Set),
        ["control.size.targets"]
    );
    assert_eq!(
        changed(&|b| b.controls[0].targets[0].scale = 2.0),
        ["control.size.targets"]
    );
    assert_eq!(
        changed(&|b| b.controls[0].unit = "units".into()),
        ["control.size.unit"]
    );
    assert_eq!(
        changed(&|b| {
            if let simple_effects::quick::ControlKind::Slider { max, .. } = &mut b.controls[0].kind
            {
                *max = 3.0;
            }
        }),
        ["control.size.range"]
    );
    assert_eq!(
        changed(&|b| b.emitters[0].appearance.texture2 = "noise.png".into()),
        ["a.texture2"]
    );
    let c = changed(&|b| {
        b.emitters[0].custom.push(simple_effects::CustomChannel {
            name: "heat".into(),
            value: simple_effects::Prop::Const(simple_effects::glam::Vec4::ZERO),
            description: String::new(),
        })
    });
    assert!(c.contains(&"a.custom".to_string()), "{c:?}");
}

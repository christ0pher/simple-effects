//! The capability catalogue, the blocks a definition uses and suggestions (spec docs/spec.md
//! SFX-300, SFX-301, SFX-303).

use simple_effects::kit::{self, Capability};
use simple_effects::{EffectDef, EmitterDef, io, look, param};
use std::collections::BTreeSet;

fn presets() -> Vec<EffectDef> {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../bevy_simple_effects/assets/effects"
    );
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .expect("the presets' directory")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.to_string_lossy().ends_with(".effect.ron"))
        .collect();
    files.sort();
    assert!(files.len() > 50, "the presets are there");
    files
        .iter()
        .map(|p| io::from_ron(&std::fs::read_to_string(p).expect("readable")).expect("valid"))
        .collect()
}

// spec: SFX-300
#[test]
fn every_kind_lists_exactly_its_choices_in_order() {
    let all = kit::catalogue();
    let kinds: Vec<&str> = kit::KINDS.iter().map(|(k, _)| *k).collect();
    // The kinds appear in KINDS' order.
    let order: Vec<&str> = all.iter().map(|c| c.kind).fold(Vec::new(), |mut v, k| {
        if v.last() != Some(&k) {
            v.push(k);
        }
        v
    });
    assert_eq!(order, kinds);
    for kind in kinds.iter().filter(|k| **k != "feature") {
        let names: Vec<&str> = all
            .iter()
            .filter(|c| c.kind == *kind)
            .map(|c| c.name.as_str())
            .collect();
        let want: Vec<&str> = kit::choices(kind)
            .iter()
            .copied()
            .filter(|n| !(*kind == "field" && *n == "custom"))
            .collect();
        assert!(!want.is_empty(), "{kind} has choices");
        assert_eq!(names, want, "{kind}");
    }
    let features: Vec<&str> = all
        .iter()
        .filter(|c| c.kind == "feature")
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(
        features,
        [
            "bursts",
            "per_distance",
            "lod_scale",
            "max_live",
            "animate",
            "mesh",
            "self_shadow",
            "shade",
            "bodies",
            "obstacles",
            "events",
            "spawn_effects",
            "near_fade",
            "soft",
            "lit",
            "rounded",
            "screen_size",
            "prewarm",
            "lights",
        ]
    );
}

// spec: SFX-300
#[test]
fn every_capability_is_described_set_and_unique() {
    let all = kit::catalogue();
    let keys: BTreeSet<String> = all.iter().map(Capability::key).collect();
    assert_eq!(keys.len(), all.len(), "keys are unique");
    for c in &all {
        assert!(!c.description.trim().is_empty(), "{} is described", c.key());
        let (path, value) = c.set.split_once('=').expect("PATH=VALUE");
        assert!(!value.is_empty(), "{}", c.key());
        assert!(
            ["EMITTER.", "effect.", "lights[I].", "PROP."]
                .iter()
                .any(|p| path.starts_with(p)),
            "{}: {}",
            c.key(),
            c.set
        );
        for p in &c.params {
            assert!(!p.name.is_empty(), "{}", c.key());
            assert!(!p.title.is_empty(), "{}.{}", c.key(), p.name);
        }
    }
}

// spec: SFX-300
#[test]
fn a_blocks_parameters_are_the_parameter_trees() {
    let names = |key: &str| -> Vec<String> {
        kit::find(key)
            .unwrap_or_else(|| panic!("{key}"))
            .params
            .into_iter()
            .map(|p| p.name)
            .collect()
    };
    let sphere = names("shape.sphere");
    assert!(sphere.contains(&"radius".to_string()), "{sphere:?}");
    assert!(sphere.contains(&"inner_radius".to_string()), "{sphere:?}");
    assert!(names("shape.point").is_empty(), "a point has no parameters");
    let orbit = names("field.orbit");
    assert!(orbit.iter().any(|n| n == "radius"), "{orbit:?}");
    assert!(
        !orbit.iter().any(|n| n == "kind"),
        "the kind itself is the block"
    );
    // A look's are its catalogue entry's.
    let wisp: Vec<&str> = look::find("wisp")
        .unwrap()
        .params
        .iter()
        .map(|p| p.name)
        .collect();
    assert_eq!(names("look.wisp"), wisp);
    assert!(names("look.soft_glow").is_empty());
    // A feature's: the mesh's shape is a choice of the mesh shapes, a cube by default.
    let mesh = kit::find("feature.mesh").unwrap();
    let shape = mesh
        .params
        .iter()
        .find(|p| p.name == "shape")
        .expect("mesh.shape");
    assert_eq!(shape.choices, simple_effects::mesh_particle::MESH_SHAPES);
    assert_eq!(shape.default, 0.0);
    // The same numbers the parameter tree gives a probe with the block chosen.
    let mut def = EffectDef::new("x");
    def.emitters.push(EmitterDef::new("e"));
    param::set(&mut def, "e.shape", 1.0).unwrap();
    let tree: Vec<_> = param::params(&def)
        .into_iter()
        .filter(|p| p.path.starts_with("e.shape."))
        .collect();
    let cap = kit::find("shape.sphere").unwrap();
    assert_eq!(cap.params.len(), tree.len());
    for (c, t) in cap.params.iter().zip(&tree) {
        assert_eq!(format!("e.shape.{}", c.name), t.path);
        assert_eq!(c.title, t.title);
        assert_eq!(c.description, t.description);
        assert_eq!(c.default, t.value);
        assert_eq!(c.typical, t.typical);
    }
}

// spec: SFX-300
#[test]
fn every_features_switch_is_a_parameter_of_the_probe() {
    for c in kit::catalogue().iter().filter(|c| c.kind == "feature") {
        let (path, value) = c.set.split_once('=').unwrap();
        let value: f32 = value.parse().unwrap();
        let mut def = EffectDef::new("x");
        def.emitters.push(EmitterDef::new("e"));
        let path = path.replace("EMITTER", "e");
        param::set(&mut def, &path, value).unwrap_or_else(|e| panic!("{}: {e}", c.key()));
        assert_eq!(param::get(&def, &path), Some(value), "{}", c.key());
    }
}

// spec: SFX-300
#[test]
fn find_takes_a_key_or_a_bare_name_of_one_kind() {
    assert_eq!(kit::find("look.wisp").unwrap().key(), "look.wisp");
    assert_eq!(kit::find("wisp").unwrap().key(), "look.wisp");
    assert_eq!(kit::find("orbit").unwrap().key(), "field.orbit");
    // `sphere` is a shape, a mesh shape and a light shape.
    assert!(kit::find("sphere").is_none());
    assert!(kit::find("look.nothing").is_none());
}

fn probe() -> EffectDef {
    let field = |name: &str| param::FIELDS.iter().position(|n| *n == name).unwrap() as f32;
    let mut def = EffectDef::new("probe");
    let mut a = EmitterDef::new("a");
    a.appearance.look = "default".into(); // the soft glow's alias
    let mut b = EmitterDef::new("b");
    b.appearance.look = "wisp".into();
    b.appearance.soft = 0.5;
    def.emitters = vec![a, b];
    param::set(&mut def, "a.fields", 2.0).unwrap();
    param::set(&mut def, "a.fields[0].kind", field("orbit")).unwrap();
    param::set(&mut def, "a.fields[1].kind", field("drag")).unwrap();
    def.prewarm = 2.0;
    def
}

// spec: SFX-301
#[test]
fn uses_lists_each_owners_blocks() {
    let def = probe();
    let uses = kit::uses(&def);
    assert_eq!(
        uses.iter().map(|(o, _)| o.clone()).collect::<Vec<_>>(),
        [None, Some("a".to_string()), Some("b".to_string())]
    );
    let (_, effect) = &uses[0];
    assert!(
        effect.contains(&"feature.prewarm".to_string()),
        "{effect:?}"
    );
    let (_, a) = &uses[1];
    for k in [
        "look.soft_glow",
        "field.orbit",
        "field.drag",
        "shape.point",
        "facing.camera",
        "blend.add",
    ] {
        assert!(a.contains(&k.to_string()), "{k} in {a:?}");
    }
    assert!(!a.contains(&"look.default".to_string()), "aliases resolved");
    let (_, b) = &uses[2];
    assert!(b.contains(&"look.wisp".to_string()));
    assert!(b.contains(&"feature.soft".to_string()));
    assert!(!b.iter().any(|k| k.starts_with("field.")), "{b:?}");
    for (_, keys) in &uses {
        let mut sorted = keys.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(&sorted, keys, "sorted, each once");
    }
}

// spec: SFX-301
#[test]
fn users_and_uses_all() {
    let def = probe();
    assert_eq!(kit::users(&def, "field.orbit"), [Some("a".to_string())]);
    assert_eq!(kit::users(&def, "wisp"), [Some("b".to_string())]);
    assert_eq!(kit::users(&def, "feature.prewarm"), [None]);
    assert!(kit::users(&def, "look.flame").is_empty());
    assert!(kit::uses_all(
        &def,
        &["wisp", "field.drag", "feature.prewarm"]
    ));
    assert!(!kit::uses_all(&def, &["wisp", "field.vortex"]));
}

// spec: SFX-301
#[test]
fn every_presets_emitters_show_their_look_and_shape() {
    let known: BTreeSet<String> = kit::catalogue().iter().map(Capability::key).collect();
    for def in presets() {
        let uses = kit::uses(&def);
        for (e, (owner, keys)) in def.emitters.iter().zip(uses.iter().skip(1)) {
            assert_eq!(owner.as_deref(), Some(e.name.as_str()));
            let look = look::find(&e.appearance.look).unwrap().name;
            assert!(
                keys.contains(&format!("look.{look}")),
                "{}.{}",
                def.name,
                e.name
            );
            assert!(
                keys.iter().any(|k| k.starts_with("shape.")),
                "{}.{}: {keys:?}",
                def.name,
                e.name
            );
            // Every key names a block of the catalogue.
            for k in keys {
                assert!(known.contains(k), "{}.{}: {k}", def.name, e.name);
            }
        }
    }
}

// spec: SFX-303
#[test]
fn distance_counts_edits() {
    assert_eq!(kit::distance("kitten", "sitting"), 3);
    assert_eq!(kit::distance("", "abc"), 3);
    assert_eq!(kit::distance("orbit", "orbit"), 0);
    assert_eq!(kit::distance("orbt", "orbit"), 1);
    assert_eq!(kit::distance("äb", "ab"), 1, "by characters");
}

// spec: SFX-303
#[test]
fn suggestions_are_near_or_containing() {
    let cands = [
        "field.orbit",
        "orbit",
        "drag",
        "shape.radius",
        "radius",
        "look.wisp",
        "wisp",
    ];
    assert_eq!(kit::suggest("orbt", cands), ["orbit"]);
    assert_eq!(kit::suggest("wsp", cands), ["wisp"]);
    // Containing it, or the same last part.
    assert_eq!(kit::suggest("radius", cands), ["shape.radius"]);
    assert_eq!(
        kit::suggest("emitter.radius", cands),
        ["shape.radius", "radius"]
    );
    // Too short to contain: only by distance.
    assert!(kit::suggest("zz", cands).is_empty());
    // Never the term, at most five, nearest first then by name.
    let many = ["aa", "ab", "ac", "ad", "ae", "af", "a"];
    let got = kit::suggest("a", many);
    assert_eq!(got, ["aa", "ab", "ac", "ad", "ae"]);
    assert!(!kit::suggest("drag", cands).contains(&"drag".to_string()));
    // Longer terms allow three edits.
    assert_eq!(
        kit::suggest("shapeeradiuz", ["shape.radius"]),
        ["shape.radius"]
    );
}

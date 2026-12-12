//! Two definitions compared by parameter (spec `simple_effects.md` SFX-307): what an edit
//! changed, as paths with their values before and after, not as lines of text. Pure.

use crate::effect::EffectDef;
use crate::param::{self, Param, ParamKind};
use crate::quick::ControlKind;
use std::collections::BTreeMap;

/// One difference: a path and its value on each side (`None`: the path is not on that side).
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub path: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// A parameter's value as text: a choice by its name, a toggle on/off, a number as Rust
/// prints an `f32` (the shortest text that reads back the same).
pub fn value_text(p: &Param) -> String {
    match p.kind {
        ParamKind::Choice(names) => names
            .get(p.value as usize)
            .map_or_else(|| p.value.to_string(), |n| n.to_string()),
        ParamKind::Toggle => if p.value != 0.0 { "on" } else { "off" }.to_string(),
        _ => p.value.to_string(),
    }
}

fn texts(def: &EffectDef) -> BTreeMap<String, String> {
    let mut t = BTreeMap::new();
    t.insert("effect.name".to_string(), def.name.clone());
    t.insert("effect.description".to_string(), def.description.clone());
    t.insert("effect.provenance".to_string(), def.provenance.clone());
    // SFX-327: the family a version belongs to.
    t.insert("effect.family".to_string(), def.family.clone());
    for e in &def.emitters {
        t.insert(format!("{}.description", e.name), e.description.clone());
        t.insert(format!("{}.look", e.name), e.appearance.look.clone());
        t.insert(format!("{}.texture", e.name), e.appearance.texture.clone());
        t.insert(
            format!("{}.texture2", e.name),
            e.appearance.texture2.clone(),
        );
        if let Some(tr) = &e.trigger {
            t.insert(format!("{}.trigger.parent", e.name), tr.parent.clone());
        }
        let custom: Vec<&str> = e.custom.iter().map(|c| c.name.as_str()).collect();
        t.insert(format!("{}.custom", e.name), custom.join(", "));
        for (i, a) in e.animate.iter().enumerate() {
            t.insert(format!("{}.animate[{i}].path", e.name), a.path.clone());
        }
        for (i, sp) in e.spawn_effects.iter().enumerate() {
            t.insert(
                format!("{}.spawn_effects[{i}].effect", e.name),
                sp.effect.clone(),
            );
        }
    }
    for c in &def.controls {
        t.insert(format!("control.{}.title", c.name), c.title.clone());
        t.insert(
            format!("control.{}.description", c.name),
            c.description.clone(),
        );
        t.insert(format!("control.{}.unit", c.name), c.unit.clone());
        if let ControlKind::Slider {
            min, max, default, ..
        } = c.kind
        {
            t.insert(
                format!("control.{}.range", c.name),
                format!("{min}..{max}, default {default}"),
            );
        }
        if let ControlKind::Color { default, .. } = c.kind {
            t.insert(
                format!("control.{}.default", c.name),
                format!("{}, {}, {}", default.x, default.y, default.z),
            );
        }
        // The targets, each as `PATH MODE × SCALE + OFFSET`.
        let targets: Vec<String> = c
            .targets
            .iter()
            .map(|x| format!("{} {:?} × {} + {}", x.path, x.mode, x.scale, x.offset))
            .collect();
        t.insert(format!("control.{}.targets", c.name), targets.join("; "));
    }
    t
}

/// Every difference between `a` and `b` (SFX-307): the emitters added and removed (by name,
/// `+`/`-` as the value), the parameters whose values differ or that exist on one side only (by
/// path, values as [`value_text`]), and the texts (names, descriptions, provenance, looks,
/// textures, a child's parent, custom channels, animated paths, spawned effects; the controls'
/// titles, descriptions, units, ranges and defaults, and targets) that differ; sorted by path. Equal definitions have none.
pub fn diff(a: &EffectDef, b: &EffectDef) -> Vec<Change> {
    let mut out = Vec::new();
    let names =
        |d: &EffectDef| -> Vec<String> { d.emitters.iter().map(|e| e.name.clone()).collect() };
    let (na, nb) = (names(a), names(b));
    for n in &na {
        if !nb.contains(n) {
            out.push(Change {
                path: n.clone(),
                before: Some("emitter".into()),
                after: None,
            });
        }
    }
    for n in &nb {
        if !na.contains(n) {
            out.push(Change {
                path: n.clone(),
                before: None,
                after: Some("emitter".into()),
            });
        }
    }
    let pa: BTreeMap<String, String> = param::params(a)
        .iter()
        .map(|p| (p.path.clone(), value_text(p)))
        .collect();
    let pb: BTreeMap<String, String> = param::params(b)
        .iter()
        .map(|p| (p.path.clone(), value_text(p)))
        .collect();
    let (ta, tb) = (texts(a), texts(b));
    for (ma, mb) in [(&pa, &pb), (&ta, &tb)] {
        let mut keys: Vec<&String> = ma.keys().chain(mb.keys()).collect();
        keys.sort();
        keys.dedup();
        for k in keys {
            let (x, y) = (ma.get(k), mb.get(k));
            if x != y {
                out.push(Change {
                    path: k.clone(),
                    before: x.cloned(),
                    after: y.cloned(),
                });
            }
        }
    }
    out.sort_by(|x, y| x.path.cmp(&y.path));
    out
}

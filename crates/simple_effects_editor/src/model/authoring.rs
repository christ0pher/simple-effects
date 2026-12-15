//! The core's authoring actions (spec `simple_effects.md` SFX-102..SFX-108): emitters switched,
//! soloed, added, duplicated, renamed, removed and moved; the effect's and emitters' texts; a
//! new effect; named controls made, edited and removed; a curve copied; RON applied; the camera
//! placed. Each is an edit of the working definition (one undo step) or a refusal that changes
//! nothing; the selection, the curve editor and the shell's per-emitter state follow the
//! emitters by name.

use super::{EditorState, Effect, edit};
use bevy_simple_effects::simple_effects::glam::{Vec3, Vec4};
use bevy_simple_effects::simple_effects::param::{self, PropMut};
use bevy_simple_effects::simple_effects::structure::{index_of, name_problem};
use bevy_simple_effects::simple_effects::{Control, EffectDef, EmitterDef, Prop, io, look};
use serde::{Deserialize, Serialize};

/// What the shell does with an effect entity's emitter meshes (`EmitterMeshes`, by emitter
/// name) when an emitter is renamed, duplicated or removed (SFX-103).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeshKey {
    Rename { from: String, to: String },
    Copy { from: String, to: String },
    Remove(String),
}

/// Where the camera goes (SFX-108): what is left out stays; the field of view in degrees.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct CameraPlace {
    #[serde(default)]
    pub position: Option<[f32; 3]>,
    #[serde(default)]
    pub look_at: Option<[f32; 3]>,
    #[serde(default)]
    pub fov: Option<f32>,
}

/// The field of view the camera takes, in degrees (SFX-108).
pub const FOV_RANGE: std::ops::RangeInclusive<f32> = 1.0..=170.0;

/// One key of a curve set at once (SFX-106): its time, its components (all of the value's),
/// its interpolation (the first key's of the curve it replaces when left out).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeySpec {
    pub t: f32,
    pub value: Vec<f32>,
    #[serde(default)]
    pub interp: Option<bevy_simple_effects::simple_effects::Interp>,
}

/// The selected emitter's name, to find it again after a change.
fn selected(s: &EditorState) -> Option<String> {
    s.emitter
        .and_then(|i| s.working.emitters.get(i))
        .map(|e| e.name.clone())
}

/// The emitter selection on `name` (none when it is gone).
fn reselect(s: &mut EditorState, name: Option<&str>) {
    s.emitter = name.and_then(|n| s.working.emitters.iter().position(|e| e.name == n));
}

/// A path under `from.` moved to `to.` (SFX-103).
fn repath(p: &mut Option<String>, from: &str, to: &str) {
    if let Some(rest) = p
        .as_deref()
        .and_then(|p| p.strip_prefix(&format!("{from}.")))
    {
        *p = Some(format!("{to}.{rest}"));
    }
}

/// The definition checked (SFX-024): every problem, joined.
fn check(def: &EffectDef) -> Result<(), String> {
    param::validate(def).map_err(|e| {
        e.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")
    })
}

/// The definition's looks among the app's (none known: not checked, SFX-076).
fn check_looks(def: &EffectDef, looks: &[String]) -> Result<(), String> {
    if looks.is_empty() {
        return Ok(());
    }
    let known: Vec<&str> = looks.iter().map(String::as_str).collect();
    let unknown = look::unknown_looks(def, &known);
    if unknown.is_empty() {
        Ok(())
    } else {
        Err(unknown
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; "))
    }
}

/// Whether the last edit applied (it was not refused).
fn applied(s: &EditorState) -> bool {
    s.refused.is_none()
}

/// SFX-102: `name` alone on, or every emitter on when it is alone already.
pub(super) fn solo(s: &mut EditorState, name: &str) -> Vec<Effect> {
    let mut alone = false;
    let out = edit(s, &format!("solo {name}"), |def, _| {
        let i = index_of(def, name)?;
        alone = def
            .emitters
            .iter()
            .enumerate()
            .all(|(j, e)| e.enabled == (j == i));
        for (j, e) in def.emitters.iter_mut().enumerate() {
            e.enabled = alone || j == i;
        }
        Ok(())
    });
    if applied(s) {
        s.message = if alone {
            "every emitter on".into()
        } else {
            format!("{name} alone (solo again: every emitter on)")
        };
    }
    out
}

/// An emitter as a template names it (SFX-103): `EMITTER` of the shown effect, or
/// `EFFECT/EMITTER` of any effect the editor has.
fn template(s: &EditorState, name: &str) -> Result<EmitterDef, String> {
    let (def, emitter) = match name.split_once('/') {
        Some((effect, e)) if effect != s.working.name => {
            let def = s
                .library
                .get(effect)
                .ok_or_else(|| format!("no effect `{effect}` (effects: {})", s.names.join(", ")))?;
            (def, e)
        }
        Some((_, e)) => (&s.working, e),
        None => (&s.working, name),
    };
    Ok(def.emitters[index_of(def, emitter)?].clone())
}

/// SFX-103: a new emitter `name` (from `template`, else [`EmitterDef::new`]'s defaults) at
/// `at` (the end without it), selected. A copy of one of the shown effect's emitters copies its
/// mesh too.
pub(super) fn add(
    s: &mut EditorState,
    name: &str,
    from: Option<&str>,
    at: Option<usize>,
) -> Vec<Effect> {
    let e = match from {
        Some(t) => match template(s, t) {
            Ok(e) => e,
            Err(why) => return s.refuse(why),
        },
        None => EmitterDef::new(name),
    };
    let own = from.filter(|t| !t.contains('/')).map(str::to_string);
    let mut out = edit(s, &format!("add emitter {name}"), |def, _| {
        let e = EmitterDef {
            name: name.to_string(),
            ..e
        };
        def.insert_emitter(at.unwrap_or(def.emitters.len()), e)?;
        Ok(())
    });
    if applied(s) {
        reselect(s, Some(name));
        s.message = format!("added emitter {name}");
        if let Some(from) = own {
            out.push(Effect::MeshKey(MeshKey::Copy {
                from,
                to: name.to_string(),
            }));
        }
    }
    out
}

/// SFX-103: emitter `from` renamed `to`, its control targets, the selection and its mesh with it.
pub(super) fn rename(s: &mut EditorState, from: &str, to: &str) -> Vec<Effect> {
    let mut param = s.param.clone();
    let mut out = edit(s, &format!("rename emitter {from}"), |def, sel| {
        def.rename_emitter(index_of(def, from)?, to)?;
        repath(&mut sel.path, from, to);
        repath(&mut param, from, to);
        Ok(())
    });
    if applied(s) && from != to {
        s.param = param;
        s.message = format!("renamed emitter {from} to {to}");
        out.push(Effect::MeshKey(MeshKey::Rename {
            from: from.to_string(),
            to: to.to_string(),
        }));
    }
    out
}

/// SFX-103: emitter `name` removed with the light layers that follow it and the control targets
/// on it; the last emitter stays.
pub(super) fn remove(s: &mut EditorState, name: &str) -> Vec<Effect> {
    if s.working.emitters.len() <= 1 && index_of(&s.working, name).is_ok() {
        return s.refuse(format!(
            "`{name}` is {}'s only emitter: add another first",
            s.working.name
        ));
    }
    let keep = selected(s).filter(|n| n != name);
    let mut removed = None;
    let mut out = edit(s, &format!("remove emitter {name}"), |def, _| {
        removed = def.remove_emitter(index_of(def, name)?);
        Ok(())
    });
    if let (true, Some(r)) = (applied(s), removed) {
        reselect(s, keep.as_deref());
        // The curve editor lost its property with the emitter (`fit_curve`); so does the
        // highlight.
        if s.param
            .as_deref()
            .is_some_and(|p| p.starts_with(&format!("{name}.")))
        {
            s.param = None;
        }
        let mut with = Vec::new();
        if !r.lights.is_empty() {
            with.push(format!("light layers {:?}", r.lights));
        }
        if !r.targets.is_empty() {
            with.push(format!("control targets {}", r.targets.join(", ")));
        }
        if !r.controls.is_empty() {
            with.push(format!("controls {}", r.controls.join(", ")));
        }
        if !r.children.is_empty() {
            with.push(format!(
                "the trigger of its children {}",
                r.children.join(", ")
            ));
        }
        s.message = if with.is_empty() {
            format!("removed emitter {name}")
        } else {
            format!("removed emitter {name} with {}", with.join("; "))
        };
        out.push(Effect::MeshKey(MeshKey::Remove(name.to_string())));
    }
    out
}

/// SFX-103: emitter `name` to index `to` (the last at most), the selection with it.
pub(super) fn move_to(s: &mut EditorState, name: &str, to: usize) -> Vec<Effect> {
    let keep = selected(s);
    let out = edit(s, &format!("move emitter {name}"), |def, _| {
        def.move_emitter(index_of(def, name)?, to).map(|_| ())
    });
    if applied(s) {
        reselect(s, keep.as_deref());
        let at = index_of(&s.working, name).unwrap_or(to);
        s.message = format!("moved emitter {name} to {at}");
    }
    out
}

/// The texts `set_text` takes, besides `<emitter>.description`.
pub const TEXTS: &[&str] = &[
    "effect.name",
    "effect.description",
    "effect.provenance",
    "effect.family",
];

/// A text of the definition by its path (SFX-104): [`TEXTS`] or `<emitter>.description`.
pub fn text(def: &EffectDef, path: &str) -> Result<String, String> {
    Ok(match path {
        "effect.name" => def.name.clone(),
        "effect.description" => def.description.clone(),
        "effect.provenance" => def.provenance.clone(),
        // SFX-327: the family (the name of its particles version; empty: its own).
        "effect.family" => def.family.clone(),
        _ => match path.strip_suffix(".description") {
            Some(e) => def.emitters[index_of(def, e)?].description.clone(),
            // SFX-191: a spawn rule's effect name.
            None => match spawn_path(path) {
                Some((e, k)) => def.emitters[index_of(def, e)?]
                    .spawn_effects
                    .get(k)
                    .map(|r| r.effect.clone())
                    .ok_or_else(|| no_text(path))?,
                // SFX-193: a mesh particle's asset path.
                None => match path.strip_suffix(".mesh.path") {
                    Some(e) => def.emitters[index_of(def, e)?]
                        .appearance
                        .mesh
                        .as_ref()
                        .map(|m| m.path.clone())
                        .ok_or_else(|| format!("{e} draws no mesh (set {e}.mesh=1 first)"))?,
                    None => return Err(no_text(path)),
                },
            },
        },
    })
}

fn no_text(path: &str) -> String {
    format!(
        "no text `{path}` ({}, EMITTER.description, EMITTER.animate[K].path, \
         EMITTER.spawn_effects[K].effect or EMITTER.mesh.path)",
        TEXTS.join(", ")
    )
}

/// SFX-104: a text of the definition. A new effect name renames the effect (its file stays
/// its file): not empty, without spaces around it, no other effect's.
pub(super) fn set_text(s: &mut EditorState, path: &str, value: &str) -> Vec<Effect> {
    // SFX-191: a spawn rule names an effect the editor knows (or none).
    if spawn_path(path).is_some()
        && !value.is_empty()
        && value != s.working.name
        && !s.library.contains_key(value)
    {
        let mut known: Vec<&str> = s.library.keys().map(String::as_str).collect();
        known.sort_unstable();
        return s.refuse(format!(
            "no effect named `{value}` (known: {})",
            known.join(", ")
        ));
    }
    // SFX-327: a family is an effect's name: no spaces around it.
    if path == "effect.family" && value.trim() != value {
        return s.refuse(format!(
            "a family's name has no spaces around it: `{value}`"
        ));
    }
    if path == "effect.name" {
        let taken = value != s.working.name && s.library.contains_key(value);
        if value.trim().is_empty() || value.trim() != value {
            return s.refuse(format!(
                "an effect's name is not empty and has no spaces around it: `{value}`"
            ));
        }
        if taken {
            return s.refuse(format!("an effect named `{value}` exists"));
        }
    }
    edit(s, &format!("text {path}"), |def, _| {
        let slot = match path {
            "effect.name" => &mut def.name,
            "effect.description" => &mut def.description,
            "effect.provenance" => &mut def.provenance,
            "effect.family" => &mut def.family,
            _ => match path.strip_suffix(".description") {
                Some(e) => {
                    let i = index_of(def, e)?;
                    &mut def.emitters[i].description
                }
                // SFX-166: an animation's path (checked with the definition, SFX-165).
                None => match animate_path(path) {
                    Some((e, k)) => {
                        let i = index_of(def, e)?;
                        let emitter = &def.emitters[i];
                        if !bevy_simple_effects::simple_effects::animate::animatable(emitter, value)
                        {
                            return Err(format!(
                                "`{value}` is not a number of {e}'s shape or fields (animatable: {})",
                                bevy_simple_effects::simple_effects::animate::animatable_paths(
                                    emitter
                                )
                                .join(", ")
                            ));
                        }
                        match def.emitters[i].animate.get_mut(k) {
                            Some(a) => &mut a.path,
                            None => return Err(no_text(path)),
                        }
                    }
                    None => match spawn_path(path) {
                        Some((e, k)) => {
                            let i = index_of(def, e)?;
                            match def.emitters[i].spawn_effects.get_mut(k) {
                                Some(r) => &mut r.effect,
                                None => return Err(no_text(path)),
                            }
                        }
                        // SFX-193: a mesh particle's asset path.
                        None => match path.strip_suffix(".mesh.path") {
                            Some(e) => {
                                let i = index_of(def, e)?;
                                match def.emitters[i].appearance.mesh.as_mut() {
                                    Some(m) => &mut m.path,
                                    None => {
                                        return Err(format!(
                                            "{e} draws no mesh (set {e}.mesh=1 first)"
                                        ));
                                    }
                                }
                            }
                            None => return Err(no_text(path)),
                        },
                    },
                },
            },
        };
        *slot = value.to_string();
        Ok(())
    })
}

/// `E.spawn_effects[K].effect` as the emitter's name and `K` (SFX-191).
fn spawn_path(path: &str) -> Option<(&str, usize)> {
    let rest = path.strip_suffix("].effect")?;
    let (e, k) = rest.rsplit_once(".spawn_effects[")?;
    Some((e, k.parse().ok()?))
}

/// `E.animate[K].path` as the emitter's name and `K` (SFX-166).
fn animate_path(path: &str) -> Option<(&str, usize)> {
    let rest = path.strip_suffix("].path")?;
    let (e, k) = rest.rsplit_once(".animate[")?;
    Some((e, k.parse().ok()?))
}

/// SFX-104: a new effect `name` with one default emitter `core`, shown; with an effects
/// directory also a new file `NAME.effect.ron` in it.
pub(super) fn new_effect(s: &mut EditorState, name: &str) -> Vec<Effect> {
    if s.library.contains_key(name) {
        return s.refuse(format!("an effect named `{name}` exists: use another name"));
    }
    let def = EffectDef::new(name).emitter(EmitterDef::new("core"));
    let write = s.effects_dir.is_some();
    match super::create(s, def, write) {
        Ok(out) => {
            if !write {
                s.message = format!(
                    "new effect {name} (no effects directory: export or save_as with \
                     --effects-dir to keep it)"
                );
            }
            out
        }
        Err(why) => s.refuse(why),
    }
}

/// SFX-105: a named control added (a new name, the whole definition valid with it).
pub(super) fn add_control(s: &mut EditorState, c: Control) -> Vec<Effect> {
    let name = c.name.clone();
    edit(s, &format!("add control {name}"), |def, _| {
        if def.controls.iter().any(|o| o.name == name) {
            return Err(format!("a control named `{name}` exists"));
        }
        def.controls.push(c);
        check(def)
    })
}

/// SFX-105: the control `name` replaced by `c` (renamed when `c` has another name).
pub(super) fn set_control(s: &mut EditorState, name: &str, c: Control) -> Vec<Effect> {
    edit(s, &format!("control {name}"), |def, _| {
        let i = control_index(def, name)?;
        if c.name != name && def.controls.iter().any(|o| o.name == c.name) {
            return Err(format!("a control named `{}` exists", c.name));
        }
        def.controls[i] = c;
        check(def)
    })
}

/// SFX-105: the control `name` removed.
pub(super) fn remove_control(s: &mut EditorState, name: &str) -> Vec<Effect> {
    edit(s, &format!("remove control {name}"), |def, _| {
        let i = control_index(def, name)?;
        def.controls.remove(i);
        Ok(())
    })
}

/// The index of the control `name`, or why there is none.
pub fn control_index(def: &EffectDef, name: &str) -> Result<usize, String> {
    def.controls
        .iter()
        .position(|c| c.name == name)
        .ok_or_else(|| {
            format!(
                "no control `{name}` (controls: {})",
                def.controls
                    .iter()
                    .map(|c| c.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
}

/// A property's value as a copy, by its value type.
enum Owned {
    Scalar(Prop<f32>),
    Vec3(Prop<Vec3>),
    Vec4(Prop<Vec4>),
}

fn kind_name(p: &PropMut<'_>) -> &'static str {
    match p {
        PropMut::Scalar(_) => "a number",
        PropMut::Vec3(_) => "a vector",
        PropMut::Vec4(_) => "a colour",
    }
}

/// SFX-106: the property at `from` (constant, curve or curve of curves, its inputs, loops and
/// tables) onto the property at `to`, of the same value type.
pub(super) fn copy_curve(s: &mut EditorState, from: &str, to: &str) -> Vec<Effect> {
    edit(s, &format!("copy curve {from} {to}"), |def, _| {
        let find = |def: &mut EffectDef, path: &str| -> Result<Owned, String> {
            let e = param::props_mut(def)
                .into_iter()
                .find(|e| e.path == path)
                .ok_or_else(|| format!("no property `{path}`"))?;
            Ok(match e.prop {
                PropMut::Scalar(p) => Owned::Scalar(p.clone()),
                PropMut::Vec3(p) => Owned::Vec3(p.clone()),
                PropMut::Vec4(p) => Owned::Vec4(p.clone()),
            })
        };
        let value = find(def, from)?;
        let target = param::props_mut(def)
            .into_iter()
            .find(|e| e.path == to)
            .ok_or_else(|| format!("no property `{to}`"))?;
        match (target.prop, value) {
            (PropMut::Scalar(p), Owned::Scalar(v)) => *p = v,
            (PropMut::Vec3(p), Owned::Vec3(v)) => *p = v,
            (PropMut::Vec4(p), Owned::Vec4(v)) => *p = v,
            (p, _) => {
                return Err(format!(
                    "`{to}` holds {}, `{from}` another kind of value",
                    kind_name(&p)
                ));
            }
        }
        // SFX-342: a copy the target cannot take (a shade ramp reading another input) is
        // refused.
        if let Err(errors) = param::validate(def)
            && let Some(e) = errors.iter().find(|e| e.path == to)
        {
            return Err(format!("`{to}`: {}", e.message));
        }
        Ok(())
    })
}

/// The definition (`emitter` none) or one emitter as RON (SFX-107).
pub fn ron(s: &EditorState, emitter: Option<&str>) -> Result<String, String> {
    match emitter {
        None => io::to_ron(&s.working),
        Some(name) => io::emitter_to_ron(&s.working.emitters[index_of(&s.working, name)?]),
    }
    .map_err(|e| e.to_string())
}

/// SFX-107: RON applied all or none: a whole effect (its name renames the shown effect when it
/// differs) or, with `emitter`, one emitter (the emitter of that name replaced, renamed when
/// the RON names it otherwise, or added at the end when there is none). The result is checked
/// as a file is (values, names, references, the app's looks).
pub(super) fn apply_ron(s: &mut EditorState, emitter: Option<&str>, text: &str) -> Vec<Effect> {
    let looks = s.looks.clone();
    match emitter {
        None => {
            let def = match super::parse_file(std::path::Path::new("RON"), text, &looks) {
                Ok(d) => d,
                Err(why) => return s.refuse(why),
            };
            if def.name != s.working.name && s.library.contains_key(&def.name) {
                let why = format!(
                    "the RON names effect `{}`, which exists: give it the shown effect's name \
                     `{}` or a new one",
                    def.name, s.working.name
                );
                return s.refuse(why);
            }
            edit(s, "apply RON", |d, _| {
                *d = def;
                Ok(())
            })
        }
        Some(name) => {
            let e = match io::emitter_from_ron(text) {
                Ok(e) => e,
                Err(why) => return s.refuse(why.to_string()),
            };
            let new = e.name.clone();
            let mut param = s.param.clone();
            let out = edit(s, &format!("apply RON {name}"), |def, sel| {
                match index_of(def, name) {
                    Ok(i) => {
                        def.rename_emitter(i, &new)?;
                        def.emitters[i] = e;
                        repath(&mut sel.path, name, &new);
                        repath(&mut param, name, &new);
                    }
                    Err(_) => {
                        if name != new {
                            return Err(format!(
                                "no emitter `{name}` to replace, and the RON's is `{new}`"
                            ));
                        }
                        def.insert_emitter(def.emitters.len(), e)?;
                    }
                }
                check(def)?;
                check_looks(def, &looks)
            });
            if applied(s) {
                s.param = param;
            }
            out
        }
    }
}

/// What is wrong with a camera placement (SFX-108, SFX-318): a point not finite, a field of
/// view outside [`FOV_RANGE`], a camera looking at its own position; none for one to take.
pub fn camera_problem(place: &CameraPlace) -> Option<String> {
    let finite = |v: Option<[f32; 3]>| v.is_none_or(|v| v.iter().all(|c| c.is_finite()));
    if !finite(place.position) || !finite(place.look_at) {
        return Some("the camera's position and target must be finite".into());
    }
    if let Some(f) = place.fov
        && !FOV_RANGE.contains(&f)
    {
        return Some(format!(
            "a field of view of {}..={} degrees, not {f}",
            FOV_RANGE.start(),
            FOV_RANGE.end()
        ));
    }
    if let (Some(p), Some(t)) = (place.position, place.look_at)
        && p == t
    {
        return Some("the camera cannot look at its own position".into());
    }
    None
}

/// SFX-108: the camera placed, unless [`camera_problem`] refuses it.
pub(super) fn camera(s: &mut EditorState, place: CameraPlace) -> Vec<Effect> {
    if let Some(problem) = camera_problem(&place) {
        return s.refuse(problem);
    }
    vec![Effect::PlaceCamera(place)]
}

/// SFX-102: `name`'s problem as a new emitter name of the shown effect, if any.
pub fn emitter_name_problem(s: &EditorState, name: &str) -> Option<String> {
    name_problem(&s.working.emitters, name, None)
}

//! An effect's emitters added, removed, renamed and moved with everything that refers to them
//! kept right (spec `simple_effects.md` SFX-103): the light layers name an emitter by index
//! (`LightSpread::emitter`), the named controls' targets by name (`<emitter>.…`), child
//! emitters their parent by name (`Trigger::parent`, SFX-141). Editors and
//! converters use these instead of editing `EffectDef::emitters` by hand.

use crate::effect::EffectDef;
use crate::emitter::EmitterDef;

/// The names an emitter cannot have: `quick.…` is the effect's modifiers in typed paths,
/// `control.…` the named controls, the others the effect's own paths.
pub const RESERVED: &[&str] = &["effect", "light", "lights", "quick", "control"];

/// Why `name` cannot name an emitter beside `emitters` (the emitter `except` aside, the one
/// being renamed), or `None`: a name is ASCII letters, digits, `_` and `-` (paths split at `.`
/// and `[`), not one of [`RESERVED`], and no other emitter's.
pub fn name_problem(emitters: &[EmitterDef], name: &str, except: Option<usize>) -> Option<String> {
    if name.is_empty() {
        return Some("an emitter needs a name".into());
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Some(format!(
            "an emitter's name is ASCII letters, digits, _ and -, not `{name}`"
        ));
    }
    if RESERVED.contains(&name) {
        return Some(format!("the name `{name}` is reserved"));
    }
    if emitters
        .iter()
        .enumerate()
        .any(|(i, e)| e.name == name && Some(i) != except)
    {
        return Some(format!("a second emitter named `{name}`"));
    }
    None
}

/// The index of the emitter `name`, or why there is none.
pub fn index_of(def: &EffectDef, name: &str) -> Result<usize, String> {
    def.emitters
        .iter()
        .position(|e| e.name == name)
        .ok_or_else(|| {
            format!(
                "no emitter `{name}` in {} (emitters: {})",
                def.name,
                def.emitters
                    .iter()
                    .map(|e| e.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
}

/// A free name for a copy of `base`: `base_2`, `base_3`, …
pub fn free_name(def: &EffectDef, base: &str) -> String {
    (2..)
        .map(|k| format!("{base}_{k}"))
        .find(|n| name_problem(&def.emitters, n, None).is_none())
        .expect("a free name")
}

/// A light layer's path `lights[k]…` as `k` and what follows the index.
fn light_layer(path: &str) -> Option<(usize, &str)> {
    let (k, rest) = path.strip_prefix("lights[")?.split_once(']')?;
    Some((k.parse().ok()?, rest))
}

/// What [`EffectDef::remove_emitter`] took with the emitter.
#[derive(Debug, Clone, PartialEq)]
pub struct Removed {
    pub emitter: EmitterDef,
    /// The light layers that followed it, by their index before the removal.
    pub lights: Vec<usize>,
    /// The control targets on it, as `control.path`.
    pub targets: Vec<String>,
    /// The controls left without a target, removed.
    pub controls: Vec<String>,
    /// The child emitters it was the parent of, now ordinary emitters (SFX-141).
    pub children: Vec<String>,
}

impl EffectDef {
    /// Each light layer's emitter index through `map`; a layer whose emitter maps to `None` is
    /// removed. The removed layers' indices.
    fn remap_lights(&mut self, map: impl Fn(usize) -> Option<usize>) -> Vec<usize> {
        let mut removed = Vec::new();
        let mut i = 0;
        self.lights.retain_mut(|l| {
            let keep = match l.spread.emitter_mut() {
                Some(e) => match map(*e) {
                    Some(n) => {
                        *e = n;
                        true
                    }
                    None => false,
                },
                None => true,
            };
            if !keep {
                removed.push(i);
            }
            i += 1;
            keep
        });
        removed
    }

    /// Puts `e` at index `at` (at most the end), its index; the light layers following the
    /// emitters from `at` on follow them to their new indices. Refused (nothing changed) for a
    /// name [`name_problem`] refuses.
    pub fn insert_emitter(&mut self, at: usize, e: EmitterDef) -> Result<usize, String> {
        if let Some(why) = name_problem(&self.emitters, &e.name, None) {
            return Err(why);
        }
        let at = at.min(self.emitters.len());
        self.emitters.insert(at, e);
        self.remap_lights(|i| Some(if i >= at { i + 1 } else { i }));
        Ok(at)
    }

    /// Removes emitter `i` with the light layers that follow it and the control targets on it
    /// or on those layers (a control left without targets is removed too); the layers following
    /// later emitters follow them to their new indices, and so do the control targets on later
    /// layers (`lights[k].…`). `None` for no emitter `i`.
    pub fn remove_emitter(&mut self, i: usize) -> Option<Removed> {
        if i >= self.emitters.len() {
            return None;
        }
        let emitter = self.emitters.remove(i);
        // SFX-141: its children lose their trigger.
        let mut children = Vec::new();
        for e in &mut self.emitters {
            if e.trigger.as_ref().is_some_and(|t| t.parent == emitter.name) {
                e.trigger = None;
                children.push(e.name.clone());
            }
        }
        let lights = self.remap_lights(|e| match e.cmp(&i) {
            std::cmp::Ordering::Less => Some(e),
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Greater => Some(e - 1),
        });
        let prefix = format!("{}.", emitter.name);
        let mut targets = Vec::new();
        let mut controls = Vec::new();
        self.controls.retain_mut(|c| {
            c.targets.retain_mut(|t| {
                // A target on a light layer names it by index: on a removed layer it goes, on a
                // later one it follows the layer to its new index.
                let layer = light_layer(&t.path);
                let on =
                    t.path.starts_with(&prefix) || layer.is_some_and(|(k, _)| lights.contains(&k));
                if on {
                    targets.push(format!("control.{}: {}", c.name, t.path));
                } else if let Some((k, rest)) = layer {
                    let k = k - lights.iter().filter(|r| **r < k).count();
                    t.path = format!("lights[{k}]{rest}");
                }
                !on
            });
            let keep = !c.targets.is_empty();
            if !keep {
                controls.push(c.name.clone());
            }
            keep
        });
        Some(Removed {
            emitter,
            lights,
            targets,
            controls,
            children,
        })
    }

    /// Renames emitter `i` to `name`; the control targets on it take the new name. Refused
    /// (nothing changed) for no emitter `i` or a name [`name_problem`] refuses.
    pub fn rename_emitter(&mut self, i: usize, name: &str) -> Result<(), String> {
        let old = self
            .emitters
            .get(i)
            .map(|e| e.name.clone())
            .ok_or_else(|| format!("no emitter {i}"))?;
        if old == name {
            return Ok(());
        }
        if let Some(why) = name_problem(&self.emitters, name, Some(i)) {
            return Err(why);
        }
        self.emitters[i].name = name.to_string();
        // SFX-141: its children follow it.
        for t in self.emitters.iter_mut().filter_map(|e| e.trigger.as_mut()) {
            if t.parent == old {
                t.parent = name.to_string();
            }
        }
        let prefix = format!("{old}.");
        for t in self.controls.iter_mut().flat_map(|c| c.targets.iter_mut()) {
            if let Some(rest) = t.path.strip_prefix(&prefix) {
                t.path = format!("{name}.{rest}");
            }
        }
        Ok(())
    }

    /// Moves emitter `from` to index `to` (at most the last); the light layers follow their
    /// emitters to their new indices. Refused for no emitter `from`.
    pub fn move_emitter(&mut self, from: usize, to: usize) -> Result<usize, String> {
        if from >= self.emitters.len() {
            return Err(format!("no emitter {from}"));
        }
        let to = to.min(self.emitters.len() - 1);
        let e = self.emitters.remove(from);
        self.emitters.insert(to, e);
        self.remap_lights(|i| {
            Some(if i == from {
                to
            } else if from < to && i > from && i <= to {
                i - 1
            } else if to < from && i >= to && i < from {
                i + 1
            } else {
                i
            })
        });
        Ok(to)
    }
}

//! `simple_effects_editor kit …` (spec `simple_effects.md` SFX-302): the library's command line
//! for agents that needs no running editor. It reads the capability catalogue
//! ([`bevy_simple_effects::simple_effects::kit`]) and the effect files of a directory, and answers in JSON: what
//! building blocks exist, what a parameter means, which presets use a block (with their emitters
//! as RON, to learn from), which presets use a set of blocks. [`run`] is the pure part (the
//! arguments and the loaded effects in, the reply out); [`main`] reads the directory and prints.

use bevy_simple_effects::simple_effects;
use bevy_simple_effects::simple_effects::kit::{self, Capability};
use bevy_simple_effects::simple_effects::{EffectDef, io};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// `kit --help`.
pub const KIT_HELP: &str = "simple_effects_editor kit: the library's capabilities, for agents
(needs no running editor; every reply is compact text: `key: value` lines, arrays as
`key[N]: a,b` and tables as `key[N]{col,…}:` with a row each, multi-line text as a block
under `key: |`; --json for one JSON line instead)

USAGE: simple_effects_editor kit [--effects-dir DIR] [--recipes-dir DIR] COMMAND [ARGS]
       (--effects-dir: the effect files to search; by default the editor's: the library's
       presets in a checkout, else ./assets/effects, else the built-in effects; .ron files
       named on the line come first. --recipes-dir: the recipes; by default the `recipes`
       beside the effects, else the shipped ones)

  caps                                the kinds of building blocks, each with its names
  caps KIND                           every block of a kind with what it does (look, shape,
                                      field, facing, blend, …, feature)
  caps KEY                            one block in full: where it is set, what it does, its
                                      parameters (default, typical range, unit, choices)
                                      (KEY: kind.name, or a name only one kind has: wisp)
  explain TERM                        a block, or a parameter by its key or path (capacity,
                                      shape.radius, core.bursts[0].count): title, unit,
                                      what it does
  examples KEY [--limit N]            the effects' emitters that use a block, as RON with
                                      their descriptions (3 unless --limit; 0: all)
  find KEY…                           the effects that use every block named
  effects                             the effects of the directory with their descriptions
  check TARGET…                       read and validate effects: ok, or each error at its
                                      FILE:LINE (TARGET: an effect's name in the directory,
                                      or a .ron file)
  lint TARGET [RUN] [--no-controls]   mistakes with a reason and a fix each: an emitter that
                                      draws nothing, a full pool, a one-shot that never ends,
                                      a control that changes nothing, …; and the run's stats
  stats TARGET [RUN]                  a headless run: live particles over time, per emitter
                                      peak/mean live, full pool steps, bounds, when it ends,
                                      a fingerprint of what it draws
  diff A B                            two effects by parameter path: before and after
  golden                              every effect's reference numbers (its own run: steps,
                                      when it ends, peak live, per emitter peak and mean live)
  sweep TARGET PATH FROM..TO [--steps N] [RUN]
                                      a wedge: PATH at N values (default 5), each run's numbers
  explore TARGET [--n N] [--amount A] [--share S] [--from SEED] [RUN]
                                      N variations (default 6): about S (0.3) of the tunable
                                      numbers moved by up to A (0.2) of their range; each one's
                                      changes and numbers (--out DIR writes them, the effect
                                      as it is too, as files: all or none)
  render TARGET… --sheet OUT.png [RUN]
                                      a contact sheet (needs a GPU): a row per effect (one
                                      camera for all: compare), a tile per moment and angle,
                                      each tile's pixel numbers (coverage, brightness, centre)
                                      (sweep and explore take --sheet too: a row per value or
                                      variation; SHEET: --frames N (4), --times A,B,…,
                                      --angles front,side,top,three (front), --tile PX (256))
                                      (RUN: --seconds S, --intensity X, --seed N, --move
                                      X,Y,Z: the effect moving, units/s; lint moves an
                                      effect that emits by distance at 0,0,4 by itself)
  recipes                             the recipes: emitters kept as data, each with what it is
  recipe NAME [--as X] [KNOBS] [--ron] an emitter from a recipe as RON (KNOBS: --size, --density,
                                      --lifetime, --length, --brightness, --hue X; --color
                                      R,G,B; --at X,Y,Z); --ron prints the RON alone, for
                                      `ctl apply - --emitter X`
  palettes                            the colour ramps and curve shapes (`ctl curve PATH preset`)
  new NAME --archetype A [--scale S] [--duration D] [--color R,G,B] [--palette P]
                                      a starting effect of recipes with colour, size and amount
                                      controls (A: impact, loop, trail, aura, projectile, beam,
                                      area; P: a colour ramp for its glowing emitters; --out
                                      FILE writes it, never over a file; --ron prints it alone)
  rescale TARGET F                    the effect F times as big (lengths, speeds, sizes)
  retime TARGET F                     the effect taking F times as long (times and rates)
  loop TARGET                         the effect as a loop (bursts repeat)
  one_shot TARGET SECONDS             the effect as a one-shot of SECONDS
                                      (these four reply with the changes and the RON; --out
                                      FILE writes it, never over a file; --ron prints it alone)
  guide                               the agents' guide (AGENTS.md)

An unknown name is refused with the nearest known ones (\"suggestions\").";

/// The commands of `kit` (SFX-302).
pub const COMMANDS: [&str; 22] = [
    "caps", "explain", "examples", "find", "effects", "check", "lint", "stats", "diff", "golden",
    "sweep", "explore", "render", "recipes", "recipe", "palettes", "new", "rescale", "retime",
    "loop", "one_shot", "guide",
];

/// One effect file as `kit` read it: its file name and the definition, or why it did not load.
pub type Loaded = (String, Result<EffectDef, String>);

/// One recipe file as `kit` read it: its file name and the emitter, or why it did not load.
pub type LoadedRecipe = (String, Result<simple_effects::EmitterDef, String>);

/// A refusal: the message and the nearest known names.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub error: String,
    pub suggestions: Vec<String>,
    /// More of the reply (a check's files).
    pub details: Option<Value>,
}

impl Refusal {
    fn new(error: impl Into<String>) -> Self {
        Refusal {
            error: error.into(),
            suggestions: Vec::new(),
            details: None,
        }
    }

    fn with_details(mut self, details: Value) -> Self {
        self.details = Some(details);
        self
    }

    /// The reply line: `{"ok":false,"error":…,"suggestions":[…]}` (no suggestions: left out).
    pub fn to_json(&self) -> Value {
        let mut v = json!({"ok": false, "error": self.error});
        if !self.suggestions.is_empty() {
            v["suggestions"] = json!(self.suggestions);
        }
        if let Some(Value::Object(m)) = &self.details {
            for (k, x) in m {
                v[k] = x.clone();
            }
        }
        v
    }
}

fn cap_json(c: &Capability, full: bool) -> Value {
    let mut v = json!({
        "key": c.key(),
        "kind": c.kind,
        "name": c.name,
        "set": c.set,
        "description": c.description,
    });
    if full {
        v["params"] = c
            .params
            .iter()
            .map(|p| {
                let mut q = json!({
                    "name": p.name,
                    "title": p.title,
                    "description": p.description,
                    "unit": p.unit,
                    "default": p.default,
                });
                if let Some((lo, hi)) = p.typical {
                    q["typical"] = json!([lo, hi]);
                }
                if !p.choices.is_empty() {
                    q["choices"] = json!(p.choices);
                    q["default"] = json!(p.choices.get(p.default as usize));
                }
                q
            })
            .collect();
    } else {
        v["params"] = json!(c.params.len());
    }
    v
}

fn unknown_capability(key: &str, all: &[Capability]) -> Refusal {
    let keys: Vec<String> = all.iter().map(Capability::key).collect();
    let mut cands: Vec<&str> = keys.iter().map(String::as_str).collect();
    cands.extend(kit::KINDS.iter().map(|(k, _)| *k));
    let ambiguous: Vec<String> = all
        .iter()
        .filter(|c| c.name == key)
        .map(Capability::key)
        .collect();
    if ambiguous.len() > 1 {
        return Refusal {
            error: format!("`{key}` is a block of several kinds: name one"),
            suggestions: ambiguous,
            details: None,
        };
    }
    Refusal {
        error: format!("no capability `{key}`"),
        suggestions: kit::suggest(
            key,
            cands
                .iter()
                .copied()
                .chain(all.iter().map(|c| c.name.as_str())),
        ),
        details: None,
    }
}

/// The capability a key means, or a refusal with suggestions.
fn capability(key: &str, all: &[Capability]) -> Result<Capability, Refusal> {
    kit::find(key).ok_or_else(|| unknown_capability(key, all))
}

fn caps(rest: &[String]) -> Result<Value, Refusal> {
    let all = kit::catalogue();
    match rest {
        [] => Ok(json!({
            "ok": true,
            "kinds": kit::KINDS.iter().map(|(kind, what)| json!({
                "kind": kind,
                "description": what,
                "names": all.iter().filter(|c| c.kind == *kind).map(|c| c.name.clone()).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        })),
        [k] if kit::KINDS.iter().any(|(kind, _)| kind == k) => Ok(json!({
            "ok": true,
            "kind": k,
            "caps": all.iter().filter(|c| c.kind == k).map(|c| cap_json(c, false)).collect::<Vec<_>>(),
        })),
        [k] => capability(k, &all).map(|c| json!({"ok": true, "cap": cap_json(&c, true)})),
        _ => Err(Refusal::new("caps takes at most one KIND or KEY")),
    }
}

/// A parameter's key for its explanation: indices dropped and, when the first part is not a
/// key of its own, the emitter's name (`core.shape.radius` → `shape.radius`).
fn doc_keys(term: &str) -> Vec<String> {
    let mut plain = String::new();
    let mut depth = 0;
    for ch in term.chars() {
        match ch {
            '[' => depth += 1,
            ']' => depth -= 1,
            c if depth == 0 => plain.push(c),
            _ => {}
        }
    }
    let mut keys = vec![plain.clone()];
    if let Some((_, rest)) = plain.split_once('.') {
        keys.push(rest.to_string());
    }
    keys
}

fn explain(rest: &[String]) -> Result<Value, Refusal> {
    let [term] = rest else {
        return Err(Refusal::new("explain takes one TERM"));
    };
    let all = kit::catalogue();
    if let Some(c) = kit::find(term) {
        return Ok(json!({"ok": true, "cap": cap_json(&c, true)}));
    }
    for key in doc_keys(term) {
        let d = bevy_simple_effects::simple_effects::doc::base(&key);
        if d.title != "Value" {
            return Ok(json!({
                "ok": true,
                "param": {"key": key, "title": d.title, "unit": d.unit, "description": d.description},
            }));
        }
    }
    // Every name a parameter of a block has, and the blocks' keys, as suggestions.
    let mut cands: Vec<String> = all.iter().map(Capability::key).collect();
    for c in &all {
        for p in &c.params {
            let name = p.name.trim_start_matches("EMITTER.");
            cands.push(name.to_string());
            if let Some(prefix) = c.set.split('=').next() {
                let prefix = prefix.trim_start_matches("EMITTER.");
                if !prefix.contains('[') {
                    cands.push(format!("{prefix}.{name}"));
                }
            }
        }
    }
    cands.sort();
    cands.dedup();
    Err(Refusal {
        error: format!("nothing is called `{term}`"),
        suggestions: kit::suggest(term, cands.iter().map(String::as_str)),
        details: None,
    })
}

fn option(rest: &mut Vec<String>, name: &str) -> Result<Option<String>, Refusal> {
    match rest.iter().position(|a| a == name) {
        None => Ok(None),
        Some(i) if i + 1 < rest.len() => {
            let v = rest.remove(i + 1);
            rest.remove(i);
            Ok(Some(v))
        }
        Some(_) => Err(Refusal::new(format!("{name} needs a value"))),
    }
}

fn loaded_defs(effects: &[Loaded]) -> impl Iterator<Item = (&str, &EffectDef)> {
    effects
        .iter()
        .filter_map(|(f, d)| d.as_ref().ok().map(|d| (f.as_str(), d)))
}

fn examples(rest: &[String], effects: &[Loaded]) -> Result<Value, Refusal> {
    let mut rest = rest.to_vec();
    let limit = match option(&mut rest, "--limit")? {
        None => 3,
        Some(v) => v
            .parse::<usize>()
            .map_err(|_| Refusal::new(format!("--limit takes a whole number, not {v}")))?,
    };
    let [key] = rest.as_slice() else {
        return Err(Refusal::new("examples takes one KEY"));
    };
    let all = kit::catalogue();
    let cap = capability(key, &all)?;
    let key = cap.key();
    let mut found = Vec::new();
    for (file, def) in loaded_defs(effects) {
        for owner in kit::users(def, &key) {
            let entry = match &owner {
                Some(name) => {
                    let e = def.emitters.iter().find(|e| &e.name == name);
                    json!({
                        "effect": def.name,
                        "file": file,
                        "emitter": name,
                        "description": e.map(|e| e.description.clone()).unwrap_or_default(),
                        "ron": e.and_then(|e| io::emitter_to_ron(e).ok()),
                    })
                }
                None => json!({
                    "effect": def.name,
                    "file": file,
                    "description": def.description,
                }),
            };
            found.push(entry);
        }
    }
    let total = found.len();
    if limit > 0 {
        found.truncate(limit);
    }
    Ok(json!({"ok": true, "cap": key, "total": total, "examples": found}))
}

fn first_sentence(text: &str) -> String {
    match text.find(". ") {
        Some(i) => text[..=i].to_string(),
        None => text.to_string(),
    }
}

fn find(rest: &[String], effects: &[Loaded]) -> Result<Value, Refusal> {
    if rest.is_empty() {
        return Err(Refusal::new("find takes one KEY or more"));
    }
    let all = kit::catalogue();
    let mut keys = Vec::new();
    for k in rest {
        keys.push(capability(k, &all)?.key());
    }
    let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    let hits: Vec<Value> = loaded_defs(effects)
        .filter(|(_, d)| kit::uses_all(d, &refs))
        .map(|(file, d)| {
            let emitters: Vec<Value> = refs
                .iter()
                .map(|k| {
                    json!({
                        "cap": k,
                        "emitters": kit::users(d, k).into_iter().map(|o| o.unwrap_or_else(|| "effect".into())).collect::<Vec<_>>(),
                    })
                })
                .collect();
            json!({
                "effect": d.name,
                "file": file,
                "description": first_sentence(&d.description),
                "uses": emitters,
            })
        })
        .collect();
    Ok(json!({"ok": true, "caps": keys, "effects": hits}))
}

fn effects_list(effects: &[Loaded]) -> Value {
    json!({
        "ok": true,
        "effects": effects.iter().map(|(file, d)| match d {
            Ok(d) => {
                let mut v = json!({
                    "effect": d.name,
                    "file": file,
                    "emitters": d.emitters.len(),
                    "description": first_sentence(&d.description),
                });
                // SFX-330: a shader version names its style and family.
                if d.style != simple_effects::Style::Particles {
                    v["style"] = json!(d.style.name());
                    v["family"] = json!(d.family_name());
                }
                v
            }
            Err(e) => json!({"file": file, "error": e}),
        }).collect::<Vec<_>>(),
    })
}

/// The effect a target names among the effects read: a file name (or path) as read, else an
/// effect's name.
fn target<'a>(name: &str, effects: &'a [Loaded]) -> Result<&'a Loaded, Refusal> {
    effects
        .iter()
        .find(|(f, _)| f == name)
        .or_else(|| {
            effects
                .iter()
                .find(|(_, d)| d.as_ref().is_ok_and(|d| d.name == name))
        })
        .ok_or_else(|| {
            let names: Vec<String> = effects
                .iter()
                .filter_map(|(_, d)| d.as_ref().ok().map(|d| d.name.clone()))
                .collect();
            Refusal {
                error: format!("no effect or file `{name}`"),
                suggestions: kit::suggest(name, names.iter().map(String::as_str)),
                details: None,
            }
        })
}

fn def_of<'a>(name: &str, effects: &'a [Loaded]) -> Result<&'a EffectDef, Refusal> {
    let (file, def) = target(name, effects)?;
    def.as_ref()
        .map_err(|e| Refusal::new(format!("{file} does not read: {e}")))
}

fn check(rest: &[String], effects: &[Loaded]) -> Result<Value, Refusal> {
    if rest.is_empty() {
        return Err(Refusal::new("check takes one TARGET or more"));
    }
    let mut files = Vec::new();
    let mut ok = true;
    for name in rest {
        let (file, def) = target(name, effects)?;
        match def {
            Ok(d) => files.push(json!({"file": file, "effect": d.name, "ok": true})),
            Err(e) => {
                ok = false;
                files.push(json!({
                    "file": file,
                    "ok": false,
                    "errors": e.lines().collect::<Vec<_>>(),
                }));
            }
        }
    }
    if ok {
        Ok(json!({"ok": true, "files": files}))
    } else {
        Err(Refusal {
            error: "an effect does not read".into(),
            suggestions: Vec::new(),
            details: None,
        }
        .with_details(json!({"files": files})))
    }
}

/// The run options of `lint` and `stats`, taken out of `rest`.
fn run_config(
    rest: &mut Vec<String>,
    mut cfg: simple_effects::stats::RunConfig,
) -> Result<simple_effects::stats::RunConfig, Refusal> {
    let num = |name: &str, v: String| -> Result<f32, Refusal> {
        v.parse::<f32>()
            .ok()
            .filter(|x| x.is_finite())
            .ok_or_else(|| Refusal::new(format!("{name} takes a number, not {v}")))
    };
    if let Some(v) = option(rest, "--seconds")? {
        let s = num("--seconds", v)?;
        if !(0.0..=120.0).contains(&s) {
            return Err(Refusal::new("--seconds takes 0..=120"));
        }
        cfg.seconds = s;
    }
    if let Some(v) = option(rest, "--intensity")? {
        cfg.inputs.intensity = num("--intensity", v)?;
    }
    if let Some(v) = option(rest, "--move")? {
        let parts: Vec<f32> = v
            .split(',')
            .map(|x| x.trim().parse())
            .collect::<Result<_, _>>()
            .map_err(|_| Refusal::new(format!("--move takes X,Y,Z, not {v}")))?;
        match parts.as_slice() {
            [x, y, z] if parts.iter().all(|c| c.is_finite()) => {
                cfg.motion = simple_effects::glam::Vec3::new(*x, *y, *z)
            }
            _ => return Err(Refusal::new(format!("--move takes X,Y,Z, not {v}"))),
        }
    }
    if let Some(v) = option(rest, "--seed")? {
        cfg.seed = v
            .parse::<u64>()
            .map_err(|_| Refusal::new(format!("--seed takes a whole number, not {v}")))?;
    }
    Ok(cfg)
}

fn v3(v: simple_effects::glam::Vec3) -> Value {
    json!([v.x, v.y, v.z])
}

/// A run's numbers as JSON (SFX-304).
pub fn stats_json(s: &simple_effects::stats::Stats) -> Value {
    json!({
        "seconds": (s.seconds * 1000.0).round() / 1000.0,
        "steps": s.steps,
        "motion": v3(s.motion),
        "finished_at": s.finished_at,
        "peak_live": s.peak_live,
        "peak_lights": s.peak_lights,
        "live_every_0.1s": s.live_curve,
        "fingerprint": format!("{:016x}", s.fingerprint),
        "emitters": s.emitters.iter().map(|e| json!({
            "name": e.name,
            "enabled": e.enabled,
            "capacity": e.capacity,
            "peak_live": e.peak_live,
            "mean_live": (e.mean_live * 100.0).round() / 100.0,
            "full_steps": e.full_steps,
            "first_live": e.first_live,
            "last_live": e.last_live,
            "peak_drawn": e.peak_drawn,
            "bounds": e.bounds.map(|(lo, hi)| json!({"min": v3(lo), "max": v3(hi)})),
            "below_floor": if e.particle_steps > 0 { e.below_floor as f64 / e.particle_steps as f64 } else { 0.0 },
        })).collect::<Vec<_>>(),
    })
}

fn stats(rest: &[String], effects: &[Loaded]) -> Result<Value, Refusal> {
    let mut rest = rest.to_vec();
    let [name, ..] = rest.as_slice() else {
        return Err(Refusal::new("stats takes one TARGET"));
    };
    let def = def_of(&name.clone(), effects)?;
    rest.remove(0);
    let cfg = run_config(&mut rest, simple_effects::stats::RunConfig::of(def))?;
    if !rest.is_empty() {
        return Err(Refusal::new(format!("stats: unexpected `{}`", rest[0])));
    }
    let s = simple_effects::stats::run(def, &cfg);
    Ok(
        json!({"ok": true, "effect": def.name, "intensity": cfg.inputs.intensity, "seed": cfg.seed, "stats": stats_json(&s)}),
    )
}

fn lint(rest: &[String], effects: &[Loaded]) -> Result<Value, Refusal> {
    let mut rest = rest.to_vec();
    let [name, ..] = rest.as_slice() else {
        return Err(Refusal::new("lint takes one TARGET"));
    };
    let def = def_of(&name.clone(), effects)?;
    rest.remove(0);
    let controls = match rest.iter().position(|a| a == "--no-controls") {
        Some(i) => {
            rest.remove(i);
            false
        }
        None => true,
    };
    let run = run_config(&mut rest, simple_effects::lint::LintConfig::of(def).run)?;
    if !rest.is_empty() {
        return Err(Refusal::new(format!("lint: unexpected `{}`", rest[0])));
    }
    let (findings, s) =
        simple_effects::lint::lint(def, &simple_effects::lint::LintConfig { run, controls });
    let count = |sev| findings.iter().filter(|f| f.severity == sev).count();
    Ok(json!({
        "ok": true,
        "effect": def.name,
        "warnings": count(simple_effects::lint::Severity::Warning),
        "notes": count(simple_effects::lint::Severity::Note),
        "findings": findings.iter().map(|f| json!({
            "lint": f.lint,
            "severity": f.severity.name(),
            "path": f.path,
            "message": f.message,
            "fix": f.fix,
        })).collect::<Vec<_>>(),
        "stats": stats_json(&s),
    }))
}

fn diff(rest: &[String], effects: &[Loaded]) -> Result<Value, Refusal> {
    let [a, b] = rest else {
        return Err(Refusal::new("diff takes two TARGETs"));
    };
    let (da, db) = (def_of(a, effects)?, def_of(b, effects)?);
    let changes = simple_effects::diff::diff(da, db);
    Ok(json!({
        "ok": true,
        "a": da.name,
        "b": db.name,
        "changes": changes.iter().map(|c| json!({"path": c.path, "before": c.before, "after": c.after})).collect::<Vec<_>>(),
    }))
}

/// What a picture or a comparison shows (SFX-309, SFX-311): its rows (a label and a
/// definition each), the run they share and the reply without the picture.
#[derive(Debug, Clone)]
pub struct Rows {
    pub rows: Vec<(String, EffectDef)>,
    pub cfg: simple_effects::stats::RunConfig,
    pub reply: Value,
}

fn summary(s: &simple_effects::stats::Stats) -> Value {
    json!({
        "peak_live": s.peak_live,
        "finished_at": s.finished_at,
        "fingerprint": format!("{:016x}", s.fingerprint),
        "peak_live_by_emitter": s.emitters.iter().map(|e| (e.name.clone(), json!(e.peak_live))).collect::<serde_json::Map<_, _>>(),
    })
}

fn number(name: &str, v: &str) -> Result<f32, Refusal> {
    v.parse::<f32>()
        .ok()
        .filter(|x| x.is_finite())
        .ok_or_else(|| Refusal::new(format!("{name} takes a number, not {v}")))
}

fn whole(name: &str, v: &str, range: std::ops::RangeInclusive<u32>) -> Result<u32, Refusal> {
    v.parse::<u32>()
        .ok()
        .filter(|n| range.contains(n))
        .ok_or_else(|| {
            Refusal::new(format!(
                "{name} takes {}..={}, not {v}",
                range.start(),
                range.end()
            ))
        })
}

/// The run a picture of `def` shows by default (SFX-309): its own (`RunConfig::of`), until it
/// finishes when it is a one-shot that does.
fn picture_config(def: &EffectDef) -> simple_effects::stats::RunConfig {
    let mut cfg = simple_effects::stats::RunConfig::of(def);
    if let Some(t) = simple_effects::stats::run(def, &cfg).finished_at {
        cfg.seconds = t;
    }
    cfg
}

/// The rows of `render`, `sweep` or `explore` (SFX-309, SFX-311). Pure.
pub fn rows(args: &[String], effects: &[Loaded]) -> Result<Rows, Refusal> {
    let Some((cmd, rest)) = args.split_first() else {
        return Err(Refusal::new("kit needs a command (kit --help)"));
    };
    let mut rest = rest.to_vec();
    match cmd.as_str() {
        "render" => {
            let n = rest.iter().take_while(|a| !a.starts_with("--")).count();
            if n == 0 {
                return Err(Refusal::new("render takes one TARGET or more"));
            }
            let targets: Vec<String> = rest.drain(..n).collect();
            let defs = targets
                .iter()
                .map(|t| def_of(t, effects).cloned())
                .collect::<Result<Vec<_>, _>>()?;
            let cfg = run_config(&mut rest, picture_config(&defs[0]))?;
            if let Some(a) = rest.first() {
                return Err(Refusal::new(format!("render: unexpected `{a}`")));
            }
            let reply = json!({
                "ok": true,
                "effects": defs.iter().map(|d| &d.name).collect::<Vec<_>>(),
                "rows": defs.iter().map(|d| json!({"label": d.name, "stats": summary(&simple_effects::stats::run(d, &cfg))})).collect::<Vec<_>>(),
            });
            Ok(Rows {
                rows: defs.into_iter().map(|d| (d.name.clone(), d)).collect(),
                cfg,
                reply,
            })
        }
        "sweep" => {
            let [target, path, range, ..] = rest.as_slice() else {
                return Err(Refusal::new("sweep takes TARGET PATH FROM..TO"));
            };
            let def = def_of(target, effects)?.clone();
            let (path, range) = (path.clone(), range.clone());
            rest.drain(..3);
            let Some((from, to)) = range.split_once("..") else {
                return Err(Refusal::new(format!("sweep takes FROM..TO, not {range}")));
            };
            let (from, to) = (number("FROM", from)?, number("TO", to)?);
            let steps = match option(&mut rest, "--steps")? {
                Some(v) => whole("--steps", &v, 1..=16)?,
                None => 5,
            };
            let cfg = run_config(&mut rest, picture_config(&def))?;
            if let Some(a) = rest.first() {
                return Err(Refusal::new(format!("sweep: unexpected `{a}`")));
            }
            let all =
                simple_effects::explore::sweep(&def, &path, from, to, steps).map_err(|e| {
                    let known: Vec<String> = simple_effects::param::params(&def)
                        .into_iter()
                        .map(|p| p.path)
                        .collect();
                    Refusal {
                        error: e.to_string(),
                        suggestions: kit::suggest(&path, known.iter().map(String::as_str)),
                        details: None,
                    }
                })?;
            let reply = json!({
                "ok": true,
                "effect": def.name,
                "path": path,
                "rows": all.iter().map(|(v, d)| json!({
                    "label": format!("{path}={v}"),
                    "value": v,
                    "stats": summary(&simple_effects::stats::run(d, &cfg)),
                })).collect::<Vec<_>>(),
            });
            Ok(Rows {
                rows: all
                    .into_iter()
                    .enumerate()
                    .map(|(k, (v, mut d))| {
                        d.name = format!("{}_{k}", def.name);
                        (format!("{path}={v}"), d)
                    })
                    .collect(),
                cfg,
                reply,
            })
        }
        "explore" => {
            let [target, ..] = rest.as_slice() else {
                return Err(Refusal::new("explore takes one TARGET"));
            };
            let def = def_of(&target.clone(), effects)?.clone();
            rest.remove(0);
            let n = match option(&mut rest, "--n")? {
                Some(v) => whole("--n", &v, 1..=16)?,
                None => 6,
            };
            let amount = match option(&mut rest, "--amount")? {
                Some(v) => number("--amount", &v)?.clamp(0.0, 1.0),
                None => 0.2,
            };
            let share = match option(&mut rest, "--share")? {
                Some(v) => number("--share", &v)?.clamp(0.0, 1.0),
                None => 0.3,
            };
            let from = match option(&mut rest, "--from")? {
                Some(v) => v
                    .parse::<u64>()
                    .map_err(|_| Refusal::new(format!("--from takes a whole number, not {v}")))?,
                None => 1,
            };
            let cfg = run_config(&mut rest, picture_config(&def))?;
            if let Some(a) = rest.first() {
                return Err(Refusal::new(format!("explore: unexpected `{a}`")));
            }
            let mut rows = vec![(format!("{} (as it is)", def.name), def.clone())];
            let mut out = vec![json!({
                "label": rows[0].0,
                "seed": null,
                "changes": [],
                "stats": summary(&simple_effects::stats::run(&def, &cfg)),
            })];
            for k in 0..n as u64 {
                let seed = from.wrapping_add(k);
                let (mut v, _) = simple_effects::explore::mutate(&def, seed, amount, share);
                v.name = format!("{}_{seed}", def.name);
                let changes: Vec<Value> = simple_effects::diff::diff(&def, &v)
                    .iter()
                    .filter(|c| c.path != "effect.name")
                    .map(|c| json!({"path": c.path, "before": c.before, "after": c.after}))
                    .collect();
                let label = format!("{} (seed {seed})", def.name);
                out.push(json!({
                    "label": label,
                    "name": v.name,
                    "seed": seed,
                    "changes": changes,
                    "stats": summary(&simple_effects::stats::run(&v, &cfg)),
                }));
                rows.push((label, v));
            }
            Ok(Rows {
                rows,
                cfg,
                reply: json!({"ok": true, "effect": def.name, "amount": amount, "share": share, "rows": out}),
            })
        }
        other => Err(Refusal::new(format!("{other} has no rows"))),
    }
}

/// One effect's reference numbers (SFX-308): its own run (`RunConfig::of`), the counts only
/// (a fingerprint's float bits may differ between platforms), means to two decimals.
pub fn golden_entry(def: &EffectDef) -> Value {
    let s = simple_effects::stats::run(def, &simple_effects::stats::RunConfig::of(def));
    let r2 = |x: f32| (f64::from(x) * 100.0).round() / 100.0;
    json!({
        "effect": def.name,
        "steps": s.steps,
        "finished_at": s.finished_at.map(r2),
        "peak_live": s.peak_live,
        "emitters": s.emitters.iter().map(|e| json!({
            "name": e.name,
            "peak_live": e.peak_live,
            "mean_live": r2(e.mean_live),
        })).collect::<Vec<_>>(),
    })
}

/// Whether a reference entry still holds for an effect's numbers now (SFX-308): the same
/// effect, steps and emitters (by name, in order); each peak and mean live within 10 % or 2
/// particles of the reference; both finished within 0.2 s of each other, or neither.
pub fn golden_matches(reference: &Value, now: &Value) -> Result<(), String> {
    let close = |a: f64, b: f64| (a - b).abs() <= (0.1 * a.abs().max(b.abs())).max(2.0);
    let field = |v: &Value, k: &str| v[k].as_f64().unwrap_or(f64::NAN);
    if reference["effect"] != now["effect"] || reference["steps"] != now["steps"] {
        return Err(format!(
            "effect or steps: {} {} → {} {}",
            reference["effect"], reference["steps"], now["effect"], now["steps"]
        ));
    }
    match (
        reference["finished_at"].as_f64(),
        now["finished_at"].as_f64(),
    ) {
        (None, None) => {}
        (Some(a), Some(b)) if (a - b).abs() <= 0.2 => {}
        (a, b) => return Err(format!("finished_at {a:?} → {b:?}")),
    }
    if !close(field(reference, "peak_live"), field(now, "peak_live")) {
        return Err(format!(
            "peak_live {} → {}",
            reference["peak_live"], now["peak_live"]
        ));
    }
    let (ra, na) = (
        reference["emitters"]
            .as_array()
            .cloned()
            .unwrap_or_default(),
        now["emitters"].as_array().cloned().unwrap_or_default(),
    );
    if ra.len() != na.len() {
        return Err(format!("{} emitters → {}", ra.len(), na.len()));
    }
    for (r, n) in ra.iter().zip(&na) {
        if r["name"] != n["name"] {
            return Err(format!("emitter {} → {}", r["name"], n["name"]));
        }
        for k in ["peak_live", "mean_live"] {
            if !close(field(r, k), field(n, k)) {
                return Err(format!("{}.{k} {} → {}", r["name"], r[k], n[k]));
            }
        }
    }
    Ok(())
}

fn vec3_arg(name: &str, v: &str) -> Result<simple_effects::glam::Vec3, Refusal> {
    let parts: Vec<f32> = v
        .split(',')
        .map(|x| x.trim().parse::<f32>())
        .collect::<Result<_, _>>()
        .map_err(|_| Refusal::new(format!("{name} takes X,Y,Z, not {v}")))?;
    match parts.as_slice() {
        [x, y, z] if parts.iter().all(|c| c.is_finite()) => {
            Ok(simple_effects::glam::Vec3::new(*x, *y, *z))
        }
        _ => Err(Refusal::new(format!("{name} takes X,Y,Z, not {v}"))),
    }
}

fn recipe_names(recipes: &[LoadedRecipe]) -> Vec<String> {
    recipes
        .iter()
        .filter_map(|(_, r)| r.as_ref().ok().map(|e| e.name.clone()))
        .collect()
}

fn recipe_of(name: &str, recipes: &[LoadedRecipe]) -> Result<simple_effects::EmitterDef, Refusal> {
    match recipes
        .iter()
        .find(|(f, r)| f == name || r.as_ref().is_ok_and(|e| e.name == name))
    {
        Some((file, Ok(e))) => {
            let _ = file;
            Ok(e.clone())
        }
        Some((file, Err(e))) => Err(Refusal::new(format!("{file} does not read: {e}"))),
        None => {
            let names = recipe_names(recipes);
            Err(Refusal {
                error: format!("no recipe `{name}`"),
                suggestions: kit::suggest(name, names.iter().map(String::as_str)),
                details: None,
            })
        }
    }
}

fn recipes_list(recipes: &[LoadedRecipe]) -> Value {
    json!({
        "ok": true,
        "knobs": simple_effects::recipe::KNOBS.iter().map(|(k, d)| json!({"name": k, "description": d})).collect::<Vec<_>>(),
        "recipes": recipes.iter().map(|(file, r)| match r {
            Ok(e) => json!({"name": e.name, "file": file, "description": e.description}),
            Err(err) => json!({"file": file, "error": err}),
        }).collect::<Vec<_>>(),
    })
}

fn recipe(rest: &[String], recipes: &[LoadedRecipe]) -> Result<Value, Refusal> {
    let mut rest = rest.to_vec();
    let [name, ..] = rest.as_slice() else {
        return Err(Refusal::new("recipe takes a NAME (kit recipes)"));
    };
    let base = recipe_of(&name.clone(), recipes)?;
    rest.remove(0);
    let as_name = option(&mut rest, "--as")?.unwrap_or_else(|| base.name.clone());
    let mut knobs = Vec::new();
    while let Some(flag) = rest.first().cloned() {
        let Some(k) = flag.strip_prefix("--") else {
            return Err(Refusal::new(format!("recipe: unexpected `{flag}`")));
        };
        let Some(v) = rest.get(1).cloned() else {
            return Err(Refusal::new(format!("{flag} needs a value")));
        };
        rest.drain(..2);
        let known: Vec<&str> = simple_effects::recipe::KNOBS
            .iter()
            .map(|(n, _)| *n)
            .collect();
        let value = match k {
            "color" | "at" => simple_effects::recipe::KnobValue::Vec3(vec3_arg(&flag, &v)?),
            k if known.contains(&k) => {
                simple_effects::recipe::KnobValue::Number(number(&flag, &v)?)
            }
            k => {
                return Err(Refusal {
                    error: format!("no knob `{k}`"),
                    suggestions: kit::suggest(k, known),
                    details: None,
                });
            }
        };
        knobs.push((k.to_string(), value));
    }
    let e = simple_effects::recipe::instantiate(&base, &as_name, &knobs).map_err(Refusal::new)?;
    let ron = io::emitter_to_ron(&e).map_err(|err| Refusal::new(err.to_string()))?;
    Ok(json!({"ok": true, "recipe": base.name, "emitter": e.name, "ron": ron}))
}

fn palettes() -> Value {
    use simple_effects::ramp;
    json!({
        "ok": true,
        "palettes": ramp::PALETTES.iter().map(|p| json!({"name": p.name, "description": p.description, "keys": p.keys.iter().map(|(t, v)| json!([t, v])).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "profiles": ramp::PROFILES.iter().map(|p| json!({"name": p.name, "description": p.description, "keys": p.keys.iter().map(|(t, v)| json!([t, v])).collect::<Vec<_>>()})).collect::<Vec<_>>(),
    })
}

fn ron_reply(base: Option<&EffectDef>, def: &EffectDef) -> Result<Value, Refusal> {
    let ron = io::to_ron(def).map_err(|e| Refusal::new(e.to_string()))?;
    let mut v = json!({"ok": true, "effect": def.name, "ron": ron});
    if let Some(b) = base {
        v["changes"] = json!(
            simple_effects::diff::diff(b, def)
                .iter()
                .map(|c| json!({"path": c.path, "before": c.before, "after": c.after}))
                .collect::<Vec<_>>()
        );
    }
    Ok(v)
}

fn new_effect(rest: &[String], recipes: &[LoadedRecipe]) -> Result<Value, Refusal> {
    let mut rest = rest.to_vec();
    let [name, ..] = rest.as_slice() else {
        return Err(Refusal::new("new takes a NAME and --archetype A"));
    };
    let name = name.clone();
    rest.remove(0);
    let names: Vec<&str> = simple_effects::recipe::ARCHETYPES
        .iter()
        .map(|a| a.name)
        .collect();
    let arch = match option(&mut rest, "--archetype")? {
        Some(a) => simple_effects::recipe::archetype(&a).ok_or_else(|| Refusal {
            error: format!("no archetype `{a}`"),
            suggestions: kit::suggest(&a, names.iter().copied()),
            details: None,
        })?,
        None => {
            return Err(Refusal::new(format!(
                "new needs --archetype ({})",
                names.join(", ")
            )));
        }
    };
    let scale = option(&mut rest, "--scale")?
        .map(|v| number("--scale", &v))
        .transpose()?
        .unwrap_or(1.0);
    let duration = option(&mut rest, "--duration")?
        .map(|v| number("--duration", &v))
        .transpose()?;
    let color = option(&mut rest, "--color")?
        .map(|v| vec3_arg("--color", &v))
        .transpose()?;
    let palette = match option(&mut rest, "--palette")? {
        Some(p) => Some(simple_effects::ramp::palette(&p).ok_or_else(|| Refusal {
            error: format!("no colour ramp `{p}`"),
            suggestions: kit::suggest(&p, simple_effects::ramp::PALETTES.iter().map(|p| p.name)),
            details: None,
        })?),
        None => None,
    };
    if let Some(a) = rest.first() {
        return Err(Refusal::new(format!("new: unexpected `{a}`")));
    }
    let lookup = |r: &str| recipe_of(r, recipes).ok();
    let mut def = simple_effects::recipe::build(arch, &name, &lookup, scale, duration, color)
        .map_err(Refusal::new)?;
    if let Some(p) = palette {
        simple_effects::recipe::paint(&mut def, p);
    }
    let mut v = ron_reply(None, &def)?;
    v["archetype"] = json!(arch.name);
    v["moves"] = json!(arch.moves);
    v["emitters"] = json!(def.emitters.iter().map(|e| &e.name).collect::<Vec<_>>());
    Ok(v)
}

fn intent(cmd: &str, rest: &[String], effects: &[Loaded]) -> Result<Value, Refusal> {
    let def = match rest {
        [t, ..] => def_of(t, effects)?,
        [] => return Err(Refusal::new(format!("{cmd} takes a TARGET"))),
    };
    let out = match (cmd, &rest[1..]) {
        ("rescale", [f]) => simple_effects::intent::rescale(def, number("F", f)?),
        ("retime", [f]) => simple_effects::intent::retime(def, number("F", f)?),
        ("loop", []) => Ok(simple_effects::intent::make_loop(def)),
        ("one_shot", [s]) => simple_effects::intent::make_one_shot(def, number("SECONDS", s)?),
        ("rescale" | "retime", _) => return Err(Refusal::new(format!("{cmd} TARGET F"))),
        ("one_shot", _) => return Err(Refusal::new("one_shot TARGET SECONDS")),
        _ => return Err(Refusal::new(format!("{cmd} TARGET"))),
    }
    .map_err(Refusal::new)?;
    ron_reply(Some(def), &out)
}

/// The reply to a `kit` command line with the recipes as well (SFX-314). Pure.
pub fn run_with(
    args: &[String],
    effects: &[Loaded],
    recipes: &[LoadedRecipe],
) -> Result<Value, Refusal> {
    let Some((cmd, rest)) = args.split_first() else {
        return run(args, effects);
    };
    match cmd.as_str() {
        "recipes" if rest.is_empty() => Ok(recipes_list(recipes)),
        "recipes" => Err(Refusal::new("recipes takes no arguments")),
        "recipe" => recipe(rest, recipes),
        "palettes" if rest.is_empty() => Ok(palettes()),
        "palettes" => Err(Refusal::new("palettes takes no arguments")),
        "new" => new_effect(rest, recipes),
        "rescale" | "retime" | "loop" | "one_shot" => intent(cmd, rest, effects),
        _ => run(args, effects),
    }
}

/// The reply to a `kit` command line (without `kit` and without `--effects-dir`), given the
/// effects read (SFX-302). Pure.
pub fn run(args: &[String], effects: &[Loaded]) -> Result<Value, Refusal> {
    let Some((cmd, rest)) = args.split_first() else {
        return Err(Refusal::new("kit needs a command (kit --help)"));
    };
    match cmd.as_str() {
        "caps" => caps(rest),
        "explain" => explain(rest),
        "examples" => examples(rest, effects),
        "find" => find(rest, effects),
        "effects" if rest.is_empty() => Ok(effects_list(effects)),
        "effects" => Err(Refusal::new("effects takes no arguments")),
        "check" => check(rest, effects),
        "lint" => lint(rest, effects),
        "stats" => stats(rest, effects),
        "diff" => diff(rest, effects),
        "golden" if rest.is_empty() => Ok(json!({
            "ok": true,
            "effects": loaded_defs(effects).map(|(_, d)| golden_entry(d)).collect::<Vec<_>>(),
        })),
        "golden" => Err(Refusal::new("golden takes no arguments")),
        "sweep" | "explore" => rows(args, effects).map(|r| r.reply),
        "render" => rows(args, effects)
            .and_then(|_| Err(Refusal::new("render needs --sheet OUT.png (and a GPU)"))),
        other => Err(Refusal {
            error: format!("unknown kit command `{other}`"),
            suggestions: kit::suggest(other, COMMANDS),
            details: None,
        }),
    }
}

/// The effect files of a directory, sorted by name, each read with the built-in looks
/// (`*.effect.ron`; an unreadable directory gives none).
pub fn read_dir(dir: &Path) -> Vec<Loaded> {
    let looks = bevy_simple_effects::effects::builtin_looks();
    let known: Vec<&str> = looks.iter().map(String::as_str).collect();
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| {
            r.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.to_string_lossy().ends_with(".effect.ron"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let def = std::fs::read_to_string(&p)
                .map_err(|e| e.to_string())
                .and_then(|text| {
                    io::from_ron_with_looks(&text, &known).map_err(|e| io::report(&name, &text, &e))
                });
            (name, def)
        })
        .collect()
}

/// The recipes of a directory, sorted by name (`*.recipe.ron`, each an `EmitterDef`; an
/// unreadable directory gives none).
pub fn read_recipes(dir: &Path) -> Vec<LoadedRecipe> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| {
            r.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.to_string_lossy().ends_with(".recipe.ron"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let e = std::fs::read_to_string(&p)
                .map_err(|e| e.to_string())
                .and_then(|text| io::emitter_from_ron(&text).map_err(|e| format!("{name}: {e}")));
            (name, e)
        })
        .collect()
}

/// The recipes built into the binary ([`bevy_simple_effects::effects::RECIPES`]): what `kit`
/// reads without a recipes directory (SFX-314).
pub fn builtin_recipes() -> Vec<LoadedRecipe> {
    bevy_simple_effects::effects::RECIPES
        .iter()
        .map(|(name, text)| {
            let e = io::emitter_from_ron(text).map_err(|e| format!("{name}: {e}"));
            (name.to_string(), e)
        })
        .collect()
}

/// One effect file read with the built-in looks.
pub fn read_file(p: &Path) -> Result<EffectDef, String> {
    let looks = bevy_simple_effects::effects::builtin_looks();
    let known: Vec<&str> = looks.iter().map(String::as_str).collect();
    let name = p.display().to_string();
    std::fs::read_to_string(p)
        .map_err(|e| format!("{name}: {e}"))
        .and_then(|text| {
            io::from_ron_with_looks(&text, &known).map_err(|e| io::report(&name, &text, &e))
        })
}

/// Writes each row's definition as `DIR/NAME.effect.ron` (making `DIR`); the paths written. A
/// file that is there already is not overwritten: the write stops there.
pub fn write_rows(dir: &Path, rows: &[(String, EffectDef)]) -> Result<Vec<String>, String> {
    // Every name is checked before anything is written: all files or none.
    let mut files = Vec::new();
    for (_, d) in rows {
        let p = dir.join(format!("{}.effect.ron", d.name));
        if p.exists() || files.iter().any(|(q, _)| *q == p) {
            return Err(format!("{} is there already: not overwritten", p.display()));
        }
        let text = io::to_ron(d).map_err(|e| format!("{}: {e}", d.name))?;
        files.push((p, text));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    files
        .into_iter()
        .map(|(p, text)| {
            std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))?;
            Ok(p.display().to_string())
        })
        .collect()
}

/// The built-in effects, as `kit` reads them without a directory.
pub fn builtins() -> Vec<Loaded> {
    bevy_simple_effects::effects::BUILTINS
        .iter()
        .map(|b| (b.file.to_string(), b.def()))
        .collect()
}

/// The effects a `kit` command line sees: the `.ron` files it names (by the path as given)
/// first, so a name finds the file on the line before the directory's of that name (SFX-305),
/// then the effects directory's (`dir`, else the built-in effects).
pub fn effects_for(args: &[String], dir: Option<&Path>) -> Vec<Loaded> {
    let mut effects: Vec<Loaded> = args
        .iter()
        .skip(1)
        .filter(|a| a.ends_with(".ron") && Path::new(a.as_str()).is_file())
        .map(|a| (a.clone(), read_file(Path::new(a))))
        .collect();
    effects.extend(match dir {
        Some(d) => read_dir(d),
        None => builtins(),
    });
    effects
}

/// `simple_effects_editor kit …`: prints the reply (compact text, SFX-341, or with `--json` one
/// JSON line) and returns the exit code (0, or 1 for a refusal).
pub fn main(args: Vec<String>) -> i32 {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("{KIT_HELP}");
        return 0;
    }
    let mut args = args;
    let json = match args.iter().position(|a| a == "--json") {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    };
    let show = |v: &Value| {
        if json {
            println!("{v}");
        } else {
            print!("{}", crate::kit_text::encode(v));
        }
    };
    let dir = match option(&mut args, "--effects-dir") {
        Ok(Some(d)) => (d != "none").then(|| PathBuf::from(d)),
        Ok(None) => std::env::current_dir().ok().and_then(|cwd| {
            crate::config::default_effects_dir(
                Path::new(bevy_simple_effects::effects::DIR),
                &cwd,
                |p| p.is_dir(),
            )
        }),
        Err(r) => {
            show(&r.to_json());
            return 1;
        }
    };
    if args.len() == 1 && args[0] == "guide" {
        println!("{}", crate::control::cli::GUIDE);
        return 0;
    }
    let recipes_dir = match option(&mut args, "--recipes-dir") {
        Ok(Some(d)) => Some(PathBuf::from(d)),
        Ok(None) => dir
            .as_ref()
            .and_then(|d| d.parent().map(|p| p.join("recipes")))
            .filter(|p| p.is_dir())
            .or_else(|| {
                Some(PathBuf::from(bevy_simple_effects::effects::RECIPES_DIR))
                    .filter(|p| p.is_dir())
            }),
        Err(r) => {
            show(&r.to_json());
            return 1;
        }
    };
    let recipes = recipes_dir
        .as_deref()
        .map(read_recipes)
        .unwrap_or_else(builtin_recipes);
    let raw_ron = match args.iter().position(|a| a == "--ron") {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    };
    let effects = effects_for(&args, dir.as_deref());
    let sheet = match crate::sheet::SheetOptions::take(&mut args) {
        Ok(s) => s,
        Err(e) => {
            show(&Refusal::new(e).to_json());
            return 1;
        }
    };
    let out_dir = match option(&mut args, "--out") {
        Ok(d) => d.map(PathBuf::from),
        Err(r) => {
            show(&r.to_json());
            return 1;
        }
    };
    let cmd = args.first().map(String::as_str).unwrap_or_default();
    let pictured = matches!(cmd, "render" | "sweep" | "explore");
    let writes = matches!(
        cmd,
        "new" | "rescale" | "retime" | "loop" | "one_shot" | "recipe"
    );
    if sheet.is_some() && !pictured {
        show(&Refusal::new("--sheet is for render, sweep and explore").to_json());
        return 1;
    }
    if (out_dir.is_some() && !(pictured || writes)) || (raw_ron && cmd != "recipe" && !writes) {
        show(&Refusal::new("--out is for render, sweep, explore and the commands that make RON; --ron for those").to_json());
        return 1;
    }
    let reply = if pictured {
        rows(&args, &effects).and_then(|r| {
            let mut v = r.reply.clone();
            if let Some(dir) = &out_dir {
                v["files"] = json!(write_rows(dir, &r.rows).map_err(Refusal::new)?);
            }
            if let Some(opts) = &sheet {
                v["sheet"] = crate::sheet::render(&r.rows, &r.cfg, opts).map_err(Refusal::new)?;
            } else if args[0] == "render" {
                return Err(Refusal::new("render needs --sheet OUT.png (and a GPU)"));
            }
            Ok(v)
        })
    } else {
        run_with(&args, &effects, &recipes).and_then(|mut v| {
            if let (Some(file), Some(ron)) = (&out_dir, v["ron"].as_str()) {
                if file.exists() {
                    return Err(Refusal::new(format!(
                        "{} is there already: not overwritten",
                        file.display()
                    )));
                }
                std::fs::write(file, ron)
                    .map_err(|e| Refusal::new(format!("{}: {e}", file.display())))?;
                v["file"] = json!(file.display().to_string());
            }
            Ok(v)
        })
    };
    match reply {
        Ok(v) if raw_ron && v["ron"].is_string() => {
            print!("{}", v["ron"].as_str().unwrap_or_default());
            0
        }
        Ok(mut v) => {
            if let Some(d) = &dir {
                v["dir"] = json!(d.display().to_string());
            }
            if let Some(d) = &recipes_dir
                && matches!(cmd, "recipes" | "recipe" | "new")
            {
                v["recipes_dir"] = json!(d.display().to_string());
            }
            show(&v);
            0
        }
        Err(r) => {
            show(&r.to_json());
            1
        }
    }
}

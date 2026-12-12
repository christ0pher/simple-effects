//! The control protocol, pure (spec `simple_effects.md` SFX-037..SFX-039): requests as JSON,
//! what each one plans against the editor's state (a reply now, or actions for
//! [`crate::model::update`] and a reply after them), the value forms of `set` and `view`, and
//! the snapshots whose differences are a reply's or a watch event's `changed`. No sockets, no
//! ECS: the shell (`control::server`) moves the requests and replies.

use crate::config::{Aa, FpsCap, Motion, SceneView, TONEMAPS};
use crate::model::{CurveEdit, EditorAction, EditorState, KeySpec, try_update};
use bevy_simple_effects::simple_effects::glam::Vec3;
use bevy_simple_effects::simple_effects::param::{
    self, BLEND_INTERPS, INTERPS, LOOPS, OUTER_LOOPS, Param, ParamKind, interp_index, loop_index,
    outer_loop_index,
};
use bevy_simple_effects::simple_effects::{
    Interp, LightKind, LightSample, Loop, LoopSide, Prop, TangentPreset, TangentSide,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Who sent an action: the user (the windows, the keys, the command line), an agent (the
/// control server) or the effects directory (a file loaded or edited outside, SFX-084).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    #[default]
    User,
    Agent,
    File,
}

/// Whose actions a `watch` streams.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WatchSource {
    User,
    Agent,
    File,
    #[default]
    All,
}

impl WatchSource {
    pub fn takes(self, s: Source) -> bool {
        match self {
            WatchSource::All => true,
            WatchSource::User => s == Source::User,
            WatchSource::Agent => s == Source::Agent,
            WatchSource::File => s == Source::File,
        }
    }
}

/// A curve command's operation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum CurveRequest {
    Add {
        t: f32,
        #[serde(default)]
        value: Option<Vec<f32>>,
    },
    Move {
        key: usize,
        t: f32,
        value: Vec<f32>,
    },
    Remove {
        key: usize,
    },
    Interp {
        key: usize,
        mode: String,
    },
    /// Key `key`'s tangent on `side` (`in`/`out`) from a handle at `(x, y)` from the key: slope
    /// `y / x`, Bézier weight `|x|` over the segment (SFX-053).
    Tangent {
        key: usize,
        side: String,
        x: f32,
        y: Vec<f32>,
    },
    /// Tangents from a preset (`auto`, `flat`, `linear`, `catmull_rom`) on key `key` or every key.
    Auto {
        #[serde(default)]
        key: Option<usize>,
        mode: String,
    },
    /// The loop mode `before` or `after` the keys (SFX-052).
    Loop {
        side: String,
        mode: String,
    },
    /// Every key (every inner curve's; every emitter's with `all_emitters`) to this colour's
    /// hue at its own peak (brightest channel), alpha kept (SFX-068).
    Recolor {
        rgb: Vec<f32>,
        #[serde(default)]
        all_emitters: bool,
    },
    /// Key `key` of the inner curve onto every other inner curve (SFX-068).
    ToInner {
        key: usize,
    },
    /// Every key at once (SFX-106): `{t, value, interp?}` each, the interpolation by name;
    /// `life`: over the particle's life, linear, clamped (a named ramp or shape, SFX-312).
    Set {
        keys: Vec<KeyRequest>,
        #[serde(default)]
        life: bool,
    },
    Get,
}

/// One key of a `curve … set` (SFX-106).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyRequest {
    pub t: f32,
    pub value: Vec<f32>,
    #[serde(default)]
    pub interp: Option<String>,
}

/// What a `control add|set` gives (SFX-105): each field left out is the control's own (`set`)
/// or the default (`add`: a slider from 0 to 2 at 1, its title its name).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlSpec {
    /// A new name (`set`).
    #[serde(default)]
    pub rename: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub unit: Option<String>,
    /// `slider` or `color`.
    #[serde(default)]
    pub kind: Option<String>,
    /// A slider's `[min, max]`.
    #[serde(default)]
    pub range: Option<[f32; 2]>,
    /// A slider's default (one number) or a colour's (`[r, g, b]`).
    #[serde(default)]
    pub default: Option<Vec<f32>>,
    /// Targets added, or with a path it has already, changed.
    #[serde(default)]
    pub targets: Vec<TargetRequest>,
    /// Targets removed by path.
    #[serde(default)]
    pub remove_targets: Vec<String>,
    /// A slider of whole numbers or not (SFX-272); turned on, its numbers are rounded.
    #[serde(default)]
    pub whole: Option<bool>,
    /// A slider's spread, in its units, to either side (SFX-273, SFX-277).
    #[serde(default)]
    pub vary: Option<f32>,
    /// A colour's hue spread, degrees to either side (SFX-273, SFX-277).
    #[serde(default)]
    pub vary_hue: Option<f32>,
    /// A colour's saturation spread, a share to either side (SFX-273, SFX-277).
    #[serde(default)]
    pub vary_saturation: Option<f32>,
}

/// One target of a `control add|set` (SFX-105).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetRequest {
    pub path: String,
    /// `multiply` (the default), `divide` or `set`.
    #[serde(default)]
    pub map: Option<String>,
    #[serde(default)]
    pub scale: Option<f32>,
    #[serde(default)]
    pub offset: Option<f32>,
}

/// The names of the tangent presets, in [`TANGENT_PRESET_OF`]'s order.
pub const TANGENT_PRESETS: &[&str] = &["auto", "flat", "linear", "catmull_rom"];
pub const TANGENT_PRESET_OF: [TangentPreset; 4] = [
    TangentPreset::Auto,
    TangentPreset::Flat,
    TangentPreset::Linear,
    TangentPreset::CatmullRom,
];

fn named<T: Copy>(what: &str, names: &[&str], of: &[T], name: &str) -> Result<T, String> {
    names
        .iter()
        .position(|m| *m == name)
        .map(|i| of[i])
        .ok_or_else(|| format!("no {what} `{name}` (one of {})", names.join(", ")))
}

fn one() -> u32 {
    1
}

/// One request line: `{"cmd":"…", …}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Request {
    Status,
    Effects,
    Select {
        name: String,
    },
    /// SFX-330: the shown effect's family's version in a style (`particles`, `shader`).
    Style {
        style: String,
    },
    Params {
        #[serde(default)]
        emitter: Option<String>,
        #[serde(default)]
        filter: Option<String>,
    },
    Get {
        paths: Vec<String>,
    },
    /// `[path, value]` pairs, applied all or none; a value is a number, a choice's name, or
    /// `on`/`off`/`true`/`false` for a toggle.
    Set {
        values: Vec<(String, Value)>,
    },
    /// A curve's edit; `inner` left out is the inner curve nearest the live input, as the
    /// curve editor opens on (SFX-069, SFX-085).
    Curve {
        path: String,
        #[serde(default)]
        inner: Option<usize>,
        edit: CurveRequest,
    },
    /// `[key, value]` pairs (all or none); none lists the view settings.
    View {
        #[serde(default)]
        set: Vec<(String, Value)>,
    },
    Intensity {
        value: f32,
    },
    Lod {
        value: f32,
    },
    Restart,
    /// Every copy at the next seed (SFX-277): other particles, other variants.
    NextSeed,
    Pause,
    Resume,
    Step {
        #[serde(default = "one")]
        frames: u32,
    },
    /// The effect as it is `seconds` after its start, paused (SFX-140).
    Seek {
        seconds: f32,
    },
    Export {
        #[serde(default)]
        dir: Option<PathBuf>,
    },
    Load {
        file: PathBuf,
    },
    Undo,
    Redo,
    Revert,
    /// The shown effect back to its file (SFX-083).
    Save,
    /// The shown effect as a new effect and file `NAME.effect.ron` of the effects directory.
    SaveAs {
        name: String,
    },
    /// An effect by name, a file of the directory, or any effect file (SFX-085).
    Open {
        target: String,
    },
    /// The effects directory's files and the effects without one (SFX-085).
    List,
    /// The shown effect's file again (the outside version waiting, else read); edits replaced.
    Reload,
    /// Drops a waiting outside version of the shown effect's file; the edits stay.
    Keep,
    /// The next frame as a PNG; `viewport`: without the editor's windows; `crop`: only the
    /// rectangle `[x, y, width, height]` of it, in pixels (SFX-109).
    Screenshot {
        path: PathBuf,
        #[serde(default)]
        viewport: bool,
        #[serde(default)]
        crop: Option<[u32; 4]>,
    },
    /// An emitter switched (`on`, `off`, `solo`) or changed (`add`, `duplicate`, `rename`,
    /// `remove`, `move`): `to` is a rename's or a duplicate's new name or a move's index, `up`
    /// or `down` (SFX-102, SFX-103).
    Emitter {
        op: String,
        name: String,
        #[serde(default)]
        to: Option<String>,
        #[serde(default)]
        template: Option<String>,
        #[serde(default)]
        at: Option<usize>,
    },
    /// A text read, or set to `text` (SFX-104).
    Text {
        path: String,
        #[serde(default)]
        text: Option<String>,
    },
    /// A new effect with one default emitter (SFX-104).
    New {
        name: String,
    },
    /// A named control made (`add`), changed (`set`) or removed (`remove`) (SFX-105).
    Control {
        op: String,
        name: String,
        #[serde(default)]
        spec: ControlSpec,
    },
    /// The property at `from` copied onto `to` (SFX-106).
    CurveCopy {
        from: String,
        to: String,
    },
    /// The shown effect, or one emitter, as RON (SFX-107).
    Ron {
        #[serde(default)]
        emitter: Option<String>,
    },
    /// RON applied, all or none: the whole effect, or one emitter (SFX-107).
    Apply {
        text: String,
        #[serde(default)]
        emitter: Option<String>,
    },
    /// Edit requests applied in order as one undo step, all or none (SFX-316).
    Run {
        requests: Vec<Request>,
    },
    /// The camera read, or placed: what is left out stays; `fov` in degrees (SFX-108).
    Camera {
        #[serde(default)]
        position: Option<[f32; 3]>,
        #[serde(default)]
        look_at: Option<[f32; 3]>,
        #[serde(default)]
        fov: Option<f32>,
    },
    /// One raw action in its JSON form (`schema` lists them).
    Act {
        action: Value,
    },
    Schema,
    /// The edited effect's lights after the last frame (SFX-048).
    Lights,
    /// The edited effect's particles after the last frame (copy 0), one emitter's or each
    /// one's, sorted and paged (SFX-137).
    Particles {
        #[serde(default)]
        emitter: Option<String>,
        #[serde(default)]
        sort: Option<String>,
        #[serde(default)]
        descending: bool,
        #[serde(default)]
        offset: usize,
        #[serde(default)]
        limit: Option<usize>,
    },
    /// The simple controls: the named controls, the effect's and each emitter's modifiers
    /// (SFX-072).
    Quick,
    /// A simple control back to its default (`effect.quick.size`, `core.quick.color`,
    /// `control.length`), or `all` of them (SFX-072).
    Reset {
        path: String,
    },
    Watch {
        #[serde(default)]
        source: WatchSource,
        #[serde(default)]
        count: Option<u64>,
    },
    Quit,
}

/// A request line parsed, or the error reply's message.
pub fn parse_request(line: &str) -> Result<Request, String> {
    serde_json::from_str(line).map_err(|e| format!("not a request ({e}): {line}"))
}

/// The camera as `camera` and `status` give it (SFX-108).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CameraView {
    pub position: Vec3,
    pub look_at: Vec3,
    /// The vertical field of view in degrees.
    pub fov: f32,
}

/// What an emitter costs now, over every copy (SFX-110).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EmitterCost {
    pub name: String,
    pub enabled: bool,
    pub live: u32,
    pub capacity: u32,
    /// Its draws not hidden (one per copy while on).
    pub draws: usize,
    /// The screen its quads cover, in screens (`crate::cost::overdraw`).
    pub overdraw: f32,
    /// One update of copy 0 with only this emitter on, in microseconds (the fastest of a few).
    pub cpu_us: Option<f32>,
}

/// What the shell reads from the app for `status` and `lights`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    pub frame: u64,
    /// Bevy's smoothed FPS (none without the frame time diagnostics).
    pub fps: Option<f64>,
    pub live: u32,
    pub capacity: u32,
    pub draws: usize,
    pub effects: usize,
    /// The seconds since the edited effect started (its `elapsed()`, SFX-230: what a seek
    /// sets; a prewarm is not counted).
    pub age: f32,
    /// Copy 0's variant of the effect's spreads (SFX-277); none without one.
    pub variant: Option<u32>,
    /// The edited effect's lights after the last update (copy 0), in sample order.
    pub lights: Vec<LightSample>,
    /// The camera (none in an app without the editor's camera).
    pub camera: Option<CameraView>,
    /// Each emitter's cost, for `status` (the shell measures it for `status` only).
    pub emitters: Vec<EmitterCost>,
    /// The viewport the overdraw is estimated for, in pixels.
    pub viewport: (u32, u32),
    /// Copy 0's batches after the last update, one per emitter (read for `particles` only).
    pub batches: Vec<bevy_simple_effects::simple_effects::RenderBatch>,
}

/// What a reply after actions holds.
#[derive(Debug, Clone, PartialEq)]
pub enum After {
    /// `changed`: every value the actions changed.
    Changed,
    /// `changed` and these parameters' values.
    Values(Vec<String>),
    /// `changed` and the curve at this path.
    Curve { path: String, inner: usize },
    /// `changed` and the state's message (export, load).
    Message,
    /// `changed` and the camera as the shell placed it (SFX-108).
    Camera,
}

/// What a request does.
#[derive(Debug, Clone, PartialEq)]
pub enum Plan {
    /// Reply now.
    Reply(Value),
    /// Run these actions (as the agent's), then reply.
    Apply {
        actions: Vec<EditorAction>,
        after: After,
    },
    /// Run `frames` frames and reply after them.
    Step {
        frames: u32,
    },
    Screenshot {
        path: PathBuf,
        viewport: bool,
        crop: Option<[u32; 4]>,
    },
    Watch {
        source: WatchSource,
        count: Option<u64>,
    },
    Quit,
}

/// SFX-288: whether a planned request waits a frame for the windows' drafts: one that changes
/// or acts on the state (not an undo or a redo alone, which leave the drafts as they are)
/// while a draft waits, and every one after it in the frame (`deferring`), so the order
/// holds. A request already held once is planned now.
pub fn defers(plan: &Plan, drafts_waiting: bool, deferring: bool, held: bool) -> bool {
    if held {
        return false;
    }
    match plan {
        Plan::Apply { actions, .. } => {
            deferring
                || (drafts_waiting
                    && !actions
                        .iter()
                        .all(|a| matches!(a, EditorAction::Undo | EditorAction::Redo)))
        }
        Plan::Step { .. } => deferring,
        _ => false,
    }
}

/// An `f32` as JSON with its shortest decimal (`0.3`, not `0.30000001192092896`).
pub fn num(x: f32) -> Value {
    if x.is_finite() {
        x.to_string()
            .parse::<f64>()
            .ok()
            .and_then(serde_json::Number::from_f64)
            .map_or(Value::Null, Value::Number)
    } else {
        Value::Null
    }
}

/// An action as JSON, its numbers with their shortest decimals.
pub fn action_json(a: &EditorAction) -> Value {
    serde_json::to_string(a)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null)
}

/// An error reply.
pub fn error(why: impl std::fmt::Display) -> Value {
    json!({"ok": false, "error": why.to_string()})
}

fn kind_name(k: &ParamKind) -> &'static str {
    match k {
        ParamKind::Float { .. } => "float",
        ParamKind::Int { .. } => "int",
        ParamKind::Toggle => "toggle",
        ParamKind::Choice(_) => "choice",
    }
}

/// A parameter as the `params` reply lists it.
pub fn param_json(p: &Param, s: &EditorState) -> Value {
    let mut o = Map::new();
    o.insert("path".into(), json!(p.path));
    o.insert("title".into(), json!(p.title));
    o.insert("kind".into(), json!(kind_name(&p.kind)));
    o.insert("value".into(), num(p.value));
    // An integer never above its range's end (a list's length, a table, a count, an index).
    if let ParamKind::Int {
        max, hard: true, ..
    } = p.kind
    {
        o.insert("hard_max".into(), json!(max));
    }
    if let ParamKind::Choice(names) = p.kind {
        o.insert(
            "choice".into(),
            json!(names.get(p.value as usize).copied().unwrap_or("?")),
        );
        o.insert("allowed".into(), json!(names));
    }
    if let ParamKind::Toggle = p.kind {
        o.insert("allowed".into(), json!(["off", "on"]));
    }
    if let Some((lo, hi)) = p.typical {
        o.insert("range".into(), json!([num(lo), num(hi)]));
    }
    o.insert("unit".into(), json!(p.unit));
    o.insert("description".into(), json!(p.description));
    if let Some(n) = &p.note {
        o.insert("note".into(), json!(n));
    }
    o.insert("structural".into(), json!(p.structural));
    o.insert(
        "emitter".into(),
        json!(
            p.emitter
                .and_then(|e| s.working.emitters.get(e))
                .map(|e| e.name.clone())
        ),
    );
    Value::Object(o)
}

/// A value of a `set` pair for parameter `p`: a number, a choice's name, a toggle's
/// `on`/`off`/`true`/`false`, or a number as text.
pub fn resolve(p: &Param, v: &Value) -> Result<f32, String> {
    let bad = || {
        format!(
            "`{}`: not a value for a {}: {v}",
            p.path,
            kind_name(&p.kind)
        )
    };
    match v {
        Value::Number(n) => n.as_f64().map(|x| x as f32).ok_or_else(bad),
        Value::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
        Value::String(t) => {
            if let ParamKind::Choice(names) = p.kind
                && let Some(i) = names.iter().position(|n| n == t)
            {
                return Ok(i as f32);
            }
            match t.as_str() {
                "on" | "true" if p.kind == ParamKind::Toggle => return Ok(1.0),
                "off" | "false" if p.kind == ParamKind::Toggle => return Ok(0.0),
                _ => {}
            }
            t.trim().parse::<f32>().map_err(|_| match p.kind {
                ParamKind::Choice(names) => {
                    format!(
                        "`{}`: no choice `{t}` (one of {})",
                        p.path,
                        names.join(", ")
                    )
                }
                _ => bad(),
            })
        }
        _ => Err(bad()),
    }
}

/// `set`'s actions (SFX-038): each pair against the state as the earlier pairs left it, checked
/// on a copy; any refusal refuses them all.
pub fn plan_set(s: &EditorState, values: &[(String, Value)]) -> Result<Vec<EditorAction>, String> {
    if values.is_empty() {
        return Err("set needs PATH=VALUE pairs".into());
    }
    let mut copy = s.clone();
    let mut actions = Vec::new();
    for (path, v) in values {
        let paths = crate::model::expand(&copy.working, path);
        if paths.is_empty() {
            return Err(format!(
                "no parameter `{path}` in {} (see `params` and `quick`)",
                copy.working.name
            ));
        }
        let list = param::params(&copy.working);
        let comps = components(v, paths.len())
            .map_err(|why| format!("`{path}` ({}): {why}", paths.join(", ")))?;
        let mut pairs = Vec::new();
        for (p, v) in paths.iter().zip(&comps) {
            let p = list
                .iter()
                .find(|q| q.path == *p)
                .ok_or_else(|| format!("no parameter `{p}`"))?;
            pairs.push((p.path.clone(), resolve(p, v)?));
        }
        // SFX-072: a vector is one action (one undo step).
        let action = if pairs.len() == 1 {
            let (path, value) = pairs.pop().expect("one");
            EditorAction::SetParam { path, value }
        } else {
            EditorAction::SetParams(pairs)
        };
        try_update(&mut copy, action.clone())?;
        actions.push(action);
    }
    Ok(actions)
}

/// The values of a `set` pair for `n` parameters (SFX-072): one value for one, or `n`
/// components as `R,G,B` text or a JSON array.
fn components(v: &Value, n: usize) -> Result<Vec<Value>, String> {
    let list: Vec<Value> = match v {
        Value::Array(a) => a.clone(),
        Value::String(t) if t.contains(',') => t
            .split(',')
            .map(|c| Value::String(c.trim().to_string()))
            .collect(),
        other => vec![other.clone()],
    };
    if list.len() == n {
        Ok(list)
    } else if n > 1 {
        Err(format!("give {n} components (e.g. 0,1,0), not {v}"))
    } else {
        Err(format!("one value, not {v}"))
    }
}

/// The paths `set` and `get` act on for typed paths, expanded (SFX-072).
pub fn expanded(s: &EditorState, paths: &[String]) -> Vec<String> {
    paths
        .iter()
        .flat_map(|p| crate::model::expand(&s.working, p))
        .collect()
}

/// A named control as JSON: name, path, title, description, unit, whether it is whole
/// (SFX-272), its spread (SFX-277), kind, value, default, range and targets (SFX-072,
/// SFX-105).
pub fn control_json(c: &bevy_simple_effects::simple_effects::Control) -> Value {
    use bevy_simple_effects::simple_effects::ControlKind;
    let mut o = json!({
        "name": c.name,
        "path": format!("control.{}", c.name),
        "title": c.title,
        "description": c.description,
        "unit": c.unit,
        "at_default": c.at_default(),
        "whole": c.whole,
        "vary": json!({
            "amount": num(c.vary.amount),
            "hue": num(c.vary.hue),
            "saturation": num(c.vary.saturation),
        }),
        "targets": c.targets.iter().map(|t| json!({
            "path": t.path,
            "mode": format!("{:?}", t.mode).to_lowercase(),
            "scale": num(t.scale),
            "offset": num(t.offset),
        })).collect::<Vec<_>>(),
    });
    match c.kind {
        ControlKind::Slider {
            min,
            max,
            default,
            value,
        } => {
            o["kind"] = json!("slider");
            o["value"] = num(value);
            o["default"] = num(default);
            o["range"] = json!([num(min), num(max)]);
        }
        ControlKind::Color { default, value } => {
            o["kind"] = json!("color");
            o["value"] = v3(value);
            o["default"] = v3(default);
        }
    }
    o
}

/// The `quick` reply (SFX-072): the named controls, the effect's modifiers and each emitter's,
/// each with its path, value, range, unit and description.
pub fn quick_json(s: &EditorState) -> Value {
    let list = param::params(&s.working);
    let controls: Vec<Value> = s.working.controls.iter().map(control_json).collect();
    let mods = |at: &str| -> Vec<Value> {
        let base = format!("{at}.quick.");
        let mut out: Vec<Value> = Vec::new();
        let color: Vec<&Param> = list
            .iter()
            .filter(|p| p.path.starts_with(&format!("{base}color.")))
            .collect();
        if let Some(r) = color.first() {
            out.push(json!({
                "path": format!("{base}color"),
                "title": "Colour",
                "kind": "color",
                "value": color.iter().map(|p| num(p.value)).collect::<Vec<_>>(),
                "unit": r.unit,
                "description": r.description,
            }));
        }
        out.extend(
            list.iter()
                .filter(|p| {
                    p.path.starts_with(&base) && !p.path.starts_with(&format!("{base}color."))
                })
                .map(|p| param_json(p, s)),
        );
        out
    };
    let emitters: Map<String, Value> = s
        .working
        .emitters
        .iter()
        .map(|e| (e.name.clone(), json!(mods(&e.name))))
        .collect();
    json!({
        "ok": true,
        "effect": s.working.name,
        "controls": controls,
        "quick": mods("effect"),
        "emitters": emitters,
        "hint": "set control.NAME=V, quick.FIELD=V (the effect's), EMITTER.quick.FIELD=V; \
                 colours as R,G,B (linear 0..1); reset PATH|all",
    })
}

/// A value as text: a string as is, a whole number without its `.0` (`fps=60` from the
/// command line arrives as `60.0`).
fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => match n.as_f64() {
            Some(x) if x.fract() == 0.0 && x.abs() < 1e15 => format!("{}", x as i64),
            _ => n.to_string(),
        },
        other => other.to_string(),
    }
}

fn number(key: &str, v: &Value) -> Result<f32, String> {
    let x = match v {
        Value::Number(n) => n.as_f64().map(|x| x as f32),
        Value::String(s) => s.trim().parse::<f32>().ok(),
        _ => None,
    }
    .ok_or_else(|| format!("view {key}: not a number: {v}"))?;
    if x.is_finite() {
        Ok(x)
    } else {
        Err(format!("view {key}: not a finite number: {v}"))
    }
}

fn whole(key: &str, v: &Value) -> Result<u32, String> {
    let x = number(key, v)?;
    if x < 0.0 || x.fract() != 0.0 {
        return Err(format!("view {key}: not a whole number: {v}"));
    }
    Ok(x as u32)
}

fn toggle(key: &str, v: &Value) -> Result<bool, String> {
    match v {
        Value::Bool(b) => Ok(*b),
        _ => match text(v).as_str() {
            "on" | "true" | "1" => Ok(true),
            "off" | "false" | "0" => Ok(false),
            t => Err(format!("view {key}: on|off, not {t}")),
        },
    }
}

/// The view settings `view` lists and sets: key, allowed values.
pub const VIEW_KEYS: &[(&str, &str)] = &[
    ("scene", "wire|pbr|point"),
    (
        "floor",
        "flat|rescan|a texture set of the textures folder (the lit scenes' floor)",
    ),
    ("floor_tile", "metres per texture repeat, > 0"),
    (
        "ambient",
        "0..100: × the scenes' ambient and sky light (0 dark)",
    ),
    ("lamp", "0..10: × the lit scenes' lamp and sun (0 off)"),
    (
        "body",
        "off|sweep|orbit|drop (a test body through the effect; drop: an Avian ball)",
    ),
    ("body_speed", "0..20 units/s"),
    ("body_size", "0.05..2: its radius"),
    ("floor_relief", "metres, >= 0 (0 flat)"),
    ("light", "on|off"),
    ("light_scale", "number >= 0"),
    ("light_debug", "on|off (the lights as gizmos)"),
    (
        "particles",
        "on|off (the Particles window: the emitter's particles)",
    ),
    ("shape_debug", "on|off (the shapes and fields as gizmos)"),
    (
        "dock_tab",
        "emitters|effect|view (the dock's tab under the view)",
    ),
    ("probe", "on|off"),
    ("probe_resolution", "32..2048 (power of two)"),
    (
        "probe_every",
        "1..60 frames (the whole cube in n, the faces in turns)",
    ),
    (
        "probe_refresh_on_burst",
        "on|off (all six faces on a start or a burst)",
    ),
    ("probe_near", "number > 0"),
    ("probe_far", "number > near"),
    ("probe_extent", "number > 0"),
    ("probe_follow", "on|off (off: on the chrome sphere)"),
    ("probe_along", "number (following: down the plume)"),
    ("bloom", "on|off"),
    ("bloom_intensity", "number >= 0"),
    ("bloom_threshold", "number >= 0"),
    ("bloom_softness", "0..1"),
    ("bloom_composite", "energy|additive"),
    (
        "tonemap",
        "none|reinhard|reinhard_luminance|aces|agx|boring|tony_mc_mapface|blender_filmic|linear",
    ),
    ("exposure", "EV100"),
    ("background", "R,G,B (sRGB 0..1)"),
    ("aa", "off|msaa4|msaa8|fxaa|smaa"),
    ("fps", "30|60|120|uncapped"),
    ("copies", "1..1024"),
    ("time_scale", "1/64..8"),
    ("motion", "still|line|circle"),
    (
        "target0",
        "X,Y,Z|off (a preview point in the world for what follows target 0)",
    ),
    ("target1", "X,Y,Z|off"),
    ("target2", "X,Y,Z|off"),
    ("target3", "X,Y,Z|off"),
    (
        "variance",
        "on|off (each copy its variant of the controls' spreads; off: the authored centre)",
    ),
    (
        "lift",
        "auto|Y (the effect's origin Y above the scene's floor; auto: its preview_height)",
    ),
    ("ui", "on|off"),
    ("docs", "on|off"),
];

fn on(b: bool) -> &'static str {
    if b { "on" } else { "off" }
}

/// A preview target as `view` shows and takes it (SFX-240): `X,Y,Z`, or `off`.
fn target_text(point: Option<[f32; 3]>) -> String {
    match point {
        Some([x, y, z]) => format!("{x},{y},{z}"),
        None => "off".into(),
    }
}

/// A preview target from its text (SFX-240): `off`, or three finite numbers `X,Y,Z`.
fn parse_target(key: &str, t: &str) -> Result<Option<[f32; 3]>, String> {
    if t == "off" {
        return Ok(None);
    }
    let parts: Vec<f32> = t
        .split(',')
        .map(|c| c.trim().parse::<f32>())
        .collect::<Result<_, _>>()
        .map_err(|_| format!("view {key}: X,Y,Z or off, not {t}"))?;
    match parts[..] {
        [x, y, z] if parts.iter().all(|c| c.is_finite()) => Ok(Some([x, y, z])),
        _ => Err(format!(
            "view {key}: three finite numbers X,Y,Z or off, not {t}"
        )),
    }
}

/// The view settings' current values (SFX-038).
pub fn view_values(s: &EditorState) -> BTreeMap<&'static str, Value> {
    let r = &s.render;
    let p = &s.probe;
    let scene = match s.scene {
        SceneView::Wire => "wire",
        SceneView::Pbr => "pbr",
        SceneView::Point => "point",
    };
    BTreeMap::from([
        ("scene", json!(scene)),
        ("floor", json!(s.floor.texture.as_deref().unwrap_or("flat"))),
        ("floor_tile", num(s.floor.tile)),
        ("ambient", num(s.ambient)),
        ("lamp", num(s.lamp)),
        ("body", json!(s.body.mode.name())),
        ("body_speed", num(s.body.speed)),
        ("body_size", num(s.body.size)),
        ("floor_relief", num(s.floor.relief)),
        ("light", json!(on(s.light))),
        ("light_scale", num(s.light_scale)),
        ("light_debug", json!(on(s.light_debug))),
        ("shape_debug", json!(on(s.shape_debug))),
        ("particles", json!(on(s.show_particles))),
        ("dock_tab", json!(s.dock_tab.name())),
        ("probe", json!(on(p.on))),
        ("probe_resolution", json!(p.resolution)),
        ("probe_every", json!(p.every_n_frames)),
        ("probe_refresh_on_burst", json!(on(p.refresh_on_burst))),
        ("probe_near", num(p.near)),
        ("probe_far", num(p.far)),
        ("probe_extent", num(p.extent)),
        ("probe_follow", json!(on(p.follow))),
        ("probe_along", num(p.along)),
        ("bloom", json!(on(r.bloom))),
        ("bloom_intensity", num(r.bloom_intensity)),
        ("bloom_threshold", num(r.bloom_threshold)),
        ("bloom_softness", num(r.bloom_threshold_softness)),
        (
            "bloom_composite",
            json!(if r.bloom_additive {
                "additive"
            } else {
                "energy"
            }),
        ),
        (
            "tonemap",
            json!(TONEMAPS.get(r.tonemap).copied().unwrap_or("?")),
        ),
        ("exposure", num(r.exposure)),
        (
            "background",
            json!(format!(
                "{},{},{}",
                r.background[0], r.background[1], r.background[2]
            )),
        ),
        ("aa", json!(r.aa.name())),
        ("fps", json!(s.fps.name())),
        ("copies", json!(s.copies)),
        ("time_scale", num(s.time_scale)),
        ("motion", json!(s.motion.name())),
        ("target0", json!(target_text(s.targets[0]))),
        ("target1", json!(target_text(s.targets[1]))),
        ("target2", json!(target_text(s.targets[2]))),
        ("target3", json!(target_text(s.targets[3]))),
        ("variance", json!(on(s.variance))),
        ("lift", s.lift.map_or(json!("auto"), num)),
        ("ui", json!(on(s.ui))),
        ("docs", json!(on(s.show_docs))),
    ])
}

/// The `view` listing: each key with its value and allowed values.
pub fn view_list(s: &EditorState) -> Value {
    let values = view_values(s);
    let list: Vec<Value> = VIEW_KEYS
        .iter()
        .map(|(k, allowed)| {
            // The floor's sets are the folder's, as last listed (SFX-207).
            let allowed = if *k == "floor" {
                std::iter::once("flat")
                    .chain(std::iter::once("rescan"))
                    .chain(s.texture_sets.iter().map(|t| t.name.as_str()))
                    .collect::<Vec<_>>()
                    .join("|")
            } else {
                allowed.to_string()
            };
            json!({"key": k, "value": values[k], "allowed": allowed})
        })
        .collect();
    json!({"ok": true, "view": list})
}

/// `view`'s actions (SFX-038): every pair checked first, then one action per setting group.
pub fn plan_view(s: &EditorState, pairs: &[(String, Value)]) -> Result<Vec<EditorAction>, String> {
    use EditorAction as A;
    let mut render = s.render.clone();
    let mut probe = s.probe;
    let mut floor = s.floor.clone();
    let mut body = s.body;
    let mut rescan = false;
    let mut actions = Vec::new();
    for (key, v) in pairs {
        let k = key.as_str();
        match k {
            "scene" => actions.push(A::SetScene(match text(v).as_str() {
                "wire" => SceneView::Wire,
                "pbr" => SceneView::Pbr,
                "point" => SceneView::Point,
                t => return Err(format!("view scene: wire|pbr|point, not {t}")),
            })),
            "floor" => match text(v).as_str() {
                "flat" => floor.texture = None,
                // Alone: what the listing finds is only known after it.
                "rescan" if pairs.len() > 1 => {
                    return Err("view floor=rescan goes alone (the sets are known after it)".into());
                }
                "rescan" => rescan = true,
                name => floor.texture = Some(name.to_string()),
            },
            "floor_tile" => floor.tile = positive(k, v)?,
            "ambient" | "lamp" => {
                let x = number(k, v)?;
                let max = if k == "ambient" {
                    crate::config::AMBIENT_MAX
                } else {
                    crate::config::LAMP_MAX
                };
                if let Some(p) = crate::config::scene_light_problem(k, x, max) {
                    return Err(format!("view {p}"));
                }
                actions.push(if k == "ambient" {
                    A::SetAmbient(x)
                } else {
                    A::SetLamp(x)
                });
            }
            "floor_relief" => floor.relief = non_negative(k, v)?,
            "body" => {
                let t = text(v);
                body.mode = crate::config::BodyMode::parse(&t)
                    .ok_or_else(|| format!("view body: off|sweep|orbit|drop, not {t}"))?;
            }
            "body_speed" => body.speed = number(k, v)?,
            "body_size" => body.size = number(k, v)?,
            "light" => actions.push(A::SetLight(toggle(k, v)?)),
            "light_scale" => {
                let x = number(k, v)?;
                if x < 0.0 {
                    return Err(format!("view light_scale: negative {x}"));
                }
                actions.push(A::SetLightScale(x));
            }
            "light_debug" => actions.push(A::SetLightDebug(toggle(k, v)?)),
            "shape_debug" => actions.push(A::SetShapeDebug(toggle(k, v)?)),
            "particles" => actions.push(A::SetParticles(toggle(k, v)?)),
            "dock_tab" => {
                let t = text(v);
                match crate::model::DockTab::ALL.iter().find(|d| d.name() == t) {
                    Some(d) => actions.push(A::SetDockTab(*d)),
                    None => return Err(format!("view dock_tab: emitters|effect|view, not {t}")),
                }
            }
            "probe" => probe.on = toggle(k, v)?,
            "probe_resolution" => {
                let n = whole(k, v)?;
                if !(32..=2048).contains(&n) || !n.is_power_of_two() {
                    return Err(format!(
                        "view probe_resolution: a power of two in 32..=2048, not {n}"
                    ));
                }
                probe.resolution = n;
            }
            "probe_every" => {
                let n = whole(k, v)?;
                if !(1..=60).contains(&n) {
                    return Err(format!("view probe_every: 1..=60, not {n}"));
                }
                probe.every_n_frames = n;
            }
            "probe_refresh_on_burst" => probe.refresh_on_burst = toggle(k, v)?,
            "probe_near" => probe.near = positive(k, v)?,
            "probe_far" => probe.far = positive(k, v)?,
            "probe_extent" => probe.extent = positive(k, v)?,
            "probe_follow" => probe.follow = toggle(k, v)?,
            "probe_along" => probe.along = number(k, v)?,
            "bloom" => render.bloom = toggle(k, v)?,
            "bloom_intensity" => render.bloom_intensity = non_negative(k, v)?,
            "bloom_threshold" => render.bloom_threshold = non_negative(k, v)?,
            "bloom_softness" => {
                let x = number(k, v)?;
                if !(0.0..=1.0).contains(&x) {
                    return Err(format!("view bloom_softness: 0..1, not {x}"));
                }
                render.bloom_threshold_softness = x;
            }
            "bloom_composite" => {
                render.bloom_additive = match text(v).as_str() {
                    "energy" => false,
                    "additive" => true,
                    t => return Err(format!("view bloom_composite: energy|additive, not {t}")),
                }
            }
            "tonemap" => {
                let t = text(v);
                render.tonemap = TONEMAPS
                    .iter()
                    .position(|n| *n == t)
                    .ok_or(format!("view tonemap: no tonemapping {t}"))?;
            }
            "exposure" => render.exposure = number(k, v)?,
            "background" => {
                let t = text(v);
                let parts: Vec<f32> = t
                    .split(',')
                    .map(|c| c.trim().parse::<f32>())
                    .collect::<Result<_, _>>()
                    .map_err(|_| format!("view background: R,G,B, not {t}"))?;
                if parts.len() != 3 || parts.iter().any(|c| !(0.0..=1.0).contains(c)) {
                    return Err(format!("view background: three of 0..1, not {t}"));
                }
                render.background = [parts[0], parts[1], parts[2]];
            }
            "aa" => {
                let t = text(v);
                render.aa = *Aa::ALL
                    .iter()
                    .find(|a| a.name() == t)
                    .ok_or(format!("view aa: no anti-aliasing {t}"))?;
            }
            "fps" => actions.push(A::SetFps(
                FpsCap::parse(&text(v)).ok_or(format!("view fps: 30|60|120|uncapped, not {v}"))?,
            )),
            "copies" => {
                let n = whole(k, v)?;
                if !(1..=1024).contains(&n) {
                    return Err(format!("view copies: 1..=1024, not {n}"));
                }
                actions.push(A::SetCopies(n));
            }
            "time_scale" => {
                let x = number(k, v)?;
                if !(1.0 / 64.0..=8.0).contains(&x) {
                    return Err(format!("view time_scale: 1/64..8, not {x}"));
                }
                actions.push(A::SetTimeScale(x));
            }
            "motion" => {
                let t = text(v);
                actions.push(A::SetMotion(
                    *Motion::ALL
                        .iter()
                        .find(|m| m.name() == t)
                        .ok_or(format!("view motion: still|line|circle, not {t}"))?,
                ));
            }
            "target0" | "target1" | "target2" | "target3" => {
                let n = k.as_bytes()[k.len() - 1] - b'0';
                actions.push(A::SetTarget {
                    k: usize::from(n),
                    point: parse_target(k, &text(v))?,
                });
            }
            "variance" => actions.push(A::SetVariance(toggle(k, v)?)),
            "lift" => actions.push(A::SetLift(if text(v) == "auto" {
                None
            } else {
                let h = number(k, v)?;
                let top = bevy_simple_effects::simple_effects::MAX_PREVIEW_HEIGHT;
                if !(h.is_finite() && (0.0..=top).contains(&h)) {
                    return Err(format!(
                        "view lift: auto or a height of 0 to {top}, not {h}"
                    ));
                }
                Some(h)
            })),
            "ui" => actions.push(A::SetUi(toggle(k, v)?)),
            "docs" => actions.push(A::SetShowDocs(toggle(k, v)?)),
            other => {
                return Err(format!(
                    "no view setting `{other}` (one of {})",
                    VIEW_KEYS
                        .iter()
                        .map(|(k, _)| *k)
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
    }
    if probe.far <= probe.near {
        return Err(format!(
            "view probe_far {} must be beyond probe_near {}",
            probe.far, probe.near
        ));
    }
    if render != s.render {
        actions.push(A::SetRender(render));
    }
    if probe != s.probe {
        actions.push(A::SetProbe(probe));
    }
    // Checked here too, so a refused floor changes nothing else (all or none).
    if let Some(name) = &floor.texture
        && floor.texture != s.floor.texture
        && !s.texture_sets.iter().any(|t| &t.name == name)
    {
        return Err(format!(
            "view floor: no texture set {name} (flat|rescan|{})",
            s.texture_sets
                .iter()
                .map(|t| t.name.as_str())
                .collect::<Vec<_>>()
                .join("|")
        ));
    }
    if rescan {
        actions.push(A::RescanTextures);
    }
    // SFX-217: the test body, checked first.
    if body != s.body {
        if let Some(p) = body.problem(crate::config::PHYSICS) {
            return Err(format!("view {p}"));
        }
        actions.push(A::SetBody(body));
    }
    if floor != s.floor {
        actions.push(A::SetFloor(floor));
    }
    Ok(actions)
}

fn positive(key: &str, v: &Value) -> Result<f32, String> {
    let x = number(key, v)?;
    if x > 0.0 {
        Ok(x)
    } else {
        Err(format!("view {key}: must be positive, not {x}"))
    }
}

fn non_negative(key: &str, v: &Value) -> Result<f32, String> {
    let x = number(key, v)?;
    if x >= 0.0 {
        Ok(x)
    } else {
        Err(format!("view {key}: must not be negative, not {x}"))
    }
}

/// Everything a reply's or a watch event's `changed` compares (SFX-039): every parameter by its
/// path, the view settings as `view.<key>`, and the effect, inputs, pause and seed.
pub fn snapshot(s: &EditorState) -> BTreeMap<String, Value> {
    let mut out: BTreeMap<String, Value> = param::params(&s.working)
        .into_iter()
        .map(|p| (p.path, num(p.value)))
        .collect();
    for (k, v) in view_values(s) {
        out.insert(format!("view.{k}"), v);
    }
    out.insert("effect".into(), json!(s.working.name));
    // SFX-104, SFX-105: the texts and the named controls' definitions.
    for path in crate::model::TEXTS.iter().skip(1) {
        let text = crate::model::text(&s.working, path).unwrap_or_default();
        out.insert(format!("text.{path}"), json!(text));
    }
    for e in &s.working.emitters {
        out.insert(format!("text.{}.description", e.name), json!(e.description));
    }
    for c in &s.working.controls {
        out.insert(format!("controls.{}", c.name), control_json(c));
    }
    out.insert("intensity".into(), num(s.intensity));
    out.insert("lod".into(), num(s.lod));
    for (k, v) in s.params.iter().enumerate() {
        out.insert(format!("input.param{k}"), num(*v));
    }
    out.insert("paused".into(), json!(s.paused));
    out.insert("seed".into(), json!(s.seed));
    out.insert("emitter".into(), json!(s.emitter));
    out.insert("dirty".into(), json!(s.dirty));
    out.insert("changed_on_disk".into(), json!(s.pending.is_some()));
    out.insert(
        "file".into(),
        json!(
            s.files
                .get(&s.working.name)
                .map(|p| p.display().to_string())
        ),
    );
    out
}

/// What changed from `before` to `after`: each new or changed key with its new value, each
/// removed key as `null` (SFX-039).
pub fn diff(
    before: &BTreeMap<String, Value>,
    after: &BTreeMap<String, Value>,
) -> Map<String, Value> {
    let mut out = Map::new();
    for (k, v) in after {
        if before.get(k) != Some(v) {
            out.insert(k.clone(), v.clone());
        }
    }
    for k in before.keys() {
        if !after.contains_key(k) {
            out.insert(k.clone(), Value::Null);
        }
    }
    out
}

/// The `status` reply.
pub fn status(s: &EditorState, stats: &Stats) -> Value {
    json!({
        "ok": true,
        "effect": s.working.name,
        "effects": s.names,
        "intensity": num(s.intensity),
        "lod": num(s.lod),
        "scene": view_values(s)["scene"],
        "fps": {"target": s.fps.name(), "measured": stats.fps.map(|f| (f * 10.0).round() / 10.0)},
        "particles": {"live": stats.live, "capacity": stats.capacity},
        "draws": stats.draws,
        "copies": s.copies,
        "age": num(stats.age),
        "frame": stats.frame,
        "paused": s.paused,
        "time_scale": num(s.time_scale),
        "seed": s.seed,
        "variant": stats.variant,
        "variance": on(s.variance),
        "lift": num(crate::model::lift(s)),
        "dirty": s.dirty,
        "file": s.files.get(&s.working.name).map(|p| p.display().to_string()),
        "changed_on_disk": s.pending.is_some(),
        "undo": s.undo_depth(),
        "redo": s.redo_depth(),
        "emitter": s.emitter.and_then(|e| s.working.emitters.get(e)).map(|e| e.name.clone()),
        "lights": {
            "count": s.working.light_count(),
            "requested": s.working.lights_requested(),
            "budget": s.working.light_budget,
            "layers": s.working.lights.len(),
        },
        "message": s.message,
        "camera": stats.camera.map(|c| camera_json(&c)),
        "viewport": [stats.viewport.0, stats.viewport.1],
        "emitters": stats.emitters.iter().map(|e| json!({
            "name": e.name,
            "enabled": e.enabled,
            "particles": {"live": e.live, "capacity": e.capacity},
            "draws": e.draws,
            "overdraw": num((e.overdraw * 1000.0).round() / 1000.0),
            "cpu_us": e.cpu_us.map(|t| num(t.round())),
        })).collect::<Vec<_>>(),
    })
}

/// The camera as JSON (SFX-108).
pub fn camera_json(c: &CameraView) -> Value {
    json!({
        "position": v3(c.position),
        "look_at": v3(c.look_at),
        "fov": num((c.fov * 100.0).round() / 100.0),
    })
}

fn v3(v: Vec3) -> Value {
    json!([num(v.x), num(v.y), num(v.z)])
}

/// The `lights` reply (SFX-048): each light of the edited effect after the last frame, its
/// layer, kind, place, colour, intensity, range, radius and a spot's cone.
pub fn lights_json(s: &EditorState, stats: &Stats) -> Value {
    let mut layer_of = Vec::new();
    for (i, l) in s.working.lights.iter().enumerate() {
        for _ in 0..l.light_count(&s.working.emitters) {
            layer_of.push(i);
        }
    }
    let list: Vec<Value> = stats
        .lights
        .iter()
        .enumerate()
        .map(|(k, l)| {
            json!({
                "index": k,
                "layer": layer_of.get(k),
                "kind": match l.kind() { LightKind::Point => "point", LightKind::Spot => "spot" },
                "position": v3(l.position),
                "color": v3(l.color),
                "intensity": num(l.intensity),
                "range": num(l.range),
                "radius": num(l.radius),
                "spot": l.spot.map(|c| json!({
                    "direction": v3(c.direction),
                    "inner": num(c.inner),
                    "outer": num(c.outer),
                })),
            })
        })
        .collect();
    json!({
        "ok": true,
        "effect": s.working.name,
        "budget": s.working.light_budget,
        "count": list.len(),
        "lights": list,
    })
}

/// The rows a `particles` reply holds per emitter when the request names no `limit`.
pub const PARTICLES_LIMIT: usize = 20;

/// The `particles` reply (SFX-137): the frame, the effect's age and, for the named emitter
/// (or each one), its page of rows.
pub fn particles_json(
    s: &EditorState,
    stats: &Stats,
    emitter: Option<&str>,
    sort: &crate::particles::Sort,
    offset: usize,
    limit: usize,
) -> Result<Value, String> {
    let names: Vec<&str> = s.working.emitters.iter().map(|e| e.name.as_str()).collect();
    if let Some(e) = emitter
        && !names.contains(&e)
    {
        return Err(format!("no emitter {e} ({})", names.join(", ")));
    }
    let mut list = Vec::new();
    for b in &stats.batches {
        let Some(name) = names.get(b.emitter) else {
            continue;
        };
        if emitter.is_some_and(|e| e != *name) {
            continue;
        }
        list.push(crate::particles::emitter_json(
            name, b, sort, offset, limit,
        )?);
    }
    Ok(json!({
        "ok": true,
        "effect": s.working.name,
        "frame": stats.frame,
        "age": stats.age,
        "paused": s.paused,
        "sort": sort.column,
        "descending": sort.descending,
        "emitters": list,
    }))
}

/// `extra`'s fields into `v` (both objects).
fn merge(v: &mut Value, extra: Value) {
    if let (Some(v), Value::Object(extra)) = (v.as_object_mut(), extra) {
        v.extend(extra);
    }
}

/// A curve's keys as JSON, for `curve … get`.
pub fn curve_json(s: &EditorState, path: &str, inner: usize) -> Result<Value, String> {
    let mut def = s.working.clone();
    let entry = param::props_mut(&mut def)
        .into_iter()
        .find(|e| e.path == path)
        .ok_or_else(|| format!("no property `{path}` (a curve's path, e.g. core.color)"))?;
    fn keys<T: crate::model::Comps>(p: &Prop<T>, inner: usize) -> Result<Value, String> {
        let comps = |v: T| {
            (0..T::NAMES.len())
                .map(|i| num(v.get(i)))
                .collect::<Vec<_>>()
        };
        // A key with its tangents as they act (SFX-050) and its handles (SFX-053).
        let curve_keys = |c: &bevy_simple_effects::simple_effects::Curve<T>| -> Vec<Value> {
            c.keys()
                .iter()
                .enumerate()
                .map(|(i, k)| {
                    let t = c.tangents(i);
                    let handle = |side| {
                        c.handle(i, side).map_or(
                            Value::Null,
                            |(dt, dv)| json!({"x": num(dt), "y": comps(dv)}),
                        )
                    };
                    json!({
                        "t": num(k.t),
                        "value": comps(k.value),
                        "interp": INTERPS[interp_index(k.interp)],
                        "tangents": if k.tangents.is_some() { "explicit" } else { "auto" },
                        "in_slope": comps(t.in_slope),
                        "out_slope": comps(t.out_slope),
                        "in_weight": num(t.in_weight),
                        "out_weight": num(t.out_weight),
                        "in_handle": handle(TangentSide::In),
                        "out_handle": handle(TangentSide::Out),
                    })
                })
                .collect()
        };
        let loops = |c: &bevy_simple_effects::simple_effects::Curve<T>| {
            json!({
                "before": LOOPS[loop_index(c.before())],
                "after": LOOPS[loop_index(c.after())],
                "bake": c.bake(),
                "table_error": num(c.table_max_error(256)),
            })
        };
        Ok(match p {
            Prop::Const(v) => json!({
                "kind": "const",
                "value": (0..T::NAMES.len()).map(|i| num(v.get(i))).collect::<Vec<_>>(),
            }),
            Prop::Curve { input, curve } => {
                let mut v = json!({
                    "kind": "curve",
                    "input": format!("{input:?}"),
                    "keys": curve_keys(curve),
                });
                merge(&mut v, loops(curve));
                v
            }
            Prop::Curve2 {
                outer,
                inner: i,
                curves,
            } => {
                let (at, c) = curves
                    .curves()
                    .get(inner)
                    .ok_or_else(|| format!("no inner curve {inner}"))?;
                let mut v = json!({
                    "kind": "curve2",
                    "outer": format!("{outer:?}"),
                    "inner_input": format!("{i:?}"),
                    "blend": BLEND_INTERPS
                        .get(interp_index(curves.blend()))
                        .copied()
                        .unwrap_or("smooth"),
                    // SFX-160: the outer value's loops.
                    "outer_before": OUTER_LOOPS[outer_loop_index(curves.outer_loops().0)],
                    "outer_after": OUTER_LOOPS[outer_loop_index(curves.outer_loops().1)],
                    "curves": curves.curves().iter().map(|c| num(c.0)).collect::<Vec<_>>(),
                    "inner": inner,
                    "at": num(*at),
                    "keys": curve_keys(c),
                });
                merge(&mut v, loops(c));
                v
            }
        })
    }
    let mut v = match entry.prop {
        param::PropMut::Scalar(p) => keys(p, inner)?,
        param::PropMut::Vec3(p) => keys(p, inner)?,
        param::PropMut::Vec4(p) => keys(p, inner)?,
    };
    v["path"] = json!(path);
    // SFX-069: a curve of curves' weights at the live inputs, and the zero-weight warning.
    if let Some(w) = crate::model::inner_weights(s, path) {
        v["live_outer"] = num(w.live);
        v["weights"] = json!(w.curves.iter().map(|c| num(c.1)).collect::<Vec<_>>());
        let j = inner.min(w.curves.len().saturating_sub(1));
        if w.curves[j].1 == 0.0 {
            let mut probe = s.clone();
            probe.curve.path = Some(path.to_string());
            probe.curve.inner = j;
            v["warning"] = json!(crate::model::inner_warning(&probe));
        }
    }
    Ok(v)
}

/// The action forms `act` takes, with what each does (the `schema` reply). Every entry parses
/// as an [`EditorAction`] (tested).
pub const ACTION_FORMS: &[(&str, &str)] = &[
    (
        r#"{"set_param":{"path":"core.rate","value":300.0}}"#,
        "set a parameter by path",
    ),
    (
        r#"{"add_key":{"t":0.5}}"#,
        "add a key on the curve editor's curve",
    ),
    (
        r#"{"move_key":{"key":1,"t":0.4,"value":[1.0,0.5,0.2,1.0]}}"#,
        "move a key of the curve editor's curve",
    ),
    (
        r#"{"delete_key":{"key":1}}"#,
        "delete a key of the curve editor's curve",
    ),
    (
        r#"{"set_interp":{"key":0,"interp":"Smooth"}}"#,
        "a segment's interpolation (Step, Linear, EaseIn, EaseOut, Smooth, EaseByRise, \
         EaseByFall, Hermite, Bezier)",
    ),
    (
        r#"{"pick_color":{"key":0,"rgb":[1.0,0.5,0.0],"hdr":2.0,"alpha":1.0}}"#,
        "a colour key from a picker",
    ),
    (
        r#"{"add_inner_curve":{"at":0.5}}"#,
        "a curve of curves: copy the selected inner curve to an outer key",
    ),
    (r#""remove_inner_curve""#, "remove the selected inner curve"),
    (
        r#"{"move_inner_curve":{"at":0.7}}"#,
        "move the selected inner curve's outer key",
    ),
    (
        r#"{"edit_curve":{"path":"core.color","inner":0,"edit":{"add":{"t":0.5,"value":null}}}}"#,
        "edit any curve by path (add/move/remove/interp)",
    ),
    (
        r#"{"edit_curve":{"path":"core.size","inner":0,"edit":{"tangent":{"key":1,"side":"out","dt":0.1,"dv":[0.05]}}}}"#,
        "a key's tangent from a handle offset (slope dv/dt, Bézier weight |dt|/segment)",
    ),
    (
        r#"{"edit_curve":{"path":"core.size","inner":0,"edit":{"tangents":{"key":null,"preset":"auto"}}}}"#,
        "tangent presets on a key or every key (auto, flat, linear, catmull_rom)",
    ),
    (
        r#"{"edit_curve":{"path":"core.size","inner":0,"edit":{"loop":{"side":"after","mode":"PingPong"}}}}"#,
        "a curve's loop mode before or after its keys (Clamp, Repeat, RepeatOffset, PingPong, Extrapolate)",
    ),
    (r#"{"select_effect":0}"#, "select an effect by index"),
    (r#""next_effect""#, "the next effect"),
    (
        r#"{"select_emitter":1}"#,
        "select an emitter by index (or null)",
    ),
    (
        r#"{"select_emitter_named":"glow"}"#,
        "select an emitter by name",
    ),
    (
        r#"{"select_curve":"core.color"}"#,
        "open a property in the curve editor (or null)",
    ),
    (r#"{"select_inner":1}"#, "select an inner curve"),
    (r#"{"select_key":1}"#, "select a key (or null)"),
    (r#"{"set_intensity":0.5}"#, "the intensity input"),
    (r#"{"set_lod":1.0}"#, "the LOD input"),
    (r#"{"set_input":{"k":0,"value":0.5}}"#, "app parameter k"),
    (
        r#"{"set_target":{"k":0,"point":[1.0,2.0,3.0]}}"#,
        "the preview point of target k in the world (or null: not given)",
    ),
    (
        r#"{"set_variance":false}"#,
        "the copies' variants of the controls' spreads on, or off (the authored centre)",
    ),
    (
        r#"{"set_lift":1.5}"#,
        "the preview node this high above the scene's floor (or null: the effect's own)",
    ),
    (r#"{"set_time_scale":0.5}"#, "time scale"),
    (r#""toggle_pause""#, "pause or resume"),
    (r#"{"set_paused":true}"#, "pause (true) or resume (false)"),
    (r#""step""#, "one frame, then pause"),
    (r#"{"step_frames":10}"#, "n frames, then pause"),
    (r#""restart""#, "restart the effect"),
    (r#""next_seed""#, "the next seed"),
    (r#""next_motion""#, "the next emitter motion"),
    (
        r#"{"set_motion":"circle"}"#,
        "the emitter's motion (still, line, circle)",
    ),
    (r#""toggle_ui""#, "hide or show the windows"),
    (r#"{"set_ui":true}"#, "show (true) or hide the windows"),
    (r#""toggle_curve_editor""#, "the curve editor"),
    (r#"{"set_scene":"pbr"}"#, "the scene (wire, pbr, point)"),
    (r#""toggle_scene""#, "wire / PBR"),
    (r#"{"set_light":true}"#, "the effect's light"),
    (r#""toggle_light""#, "the effect's light on or off"),
    (r#"{"set_light_scale":2.0}"#, "the light's factor"),
    (
        r#"{"set_render":{"bloom":true,"bloom_intensity":0.15,"bloom_threshold":0.0,"bloom_threshold_softness":0.0,"bloom_additive":false,"tonemap":6,"exposure":9.7,"background":[0.012,0.014,0.024],"aa":"msaa4"}}"#,
        "every render setting",
    ),
    (r#""toggle_bloom""#, "bloom on or off"),
    (r#""next_tonemap""#, "the next tonemapping"),
    (r#""next_aa""#, "the next anti-aliasing"),
    (r#"{"set_copies":16}"#, "stress copies (1..1024)"),
    (
        r#"{"set_fps":"fps30"}"#,
        "the frame-rate cap (fps30, fps60, fps120, uncapped)",
    ),
    (
        r#"{"set_probe":{"on":true,"resolution":128,"every_n_frames":3,"refresh_on_burst":true,"near":0.05,"far":100.0,"extent":3.0,"follow":false,"along":1.5}}"#,
        "the reflection probe",
    ),
    (r#""toggle_probe""#, "the reflection probe on or off"),
    (
        r#""toggle_probe_refresh_on_burst""#,
        "the probe's whole-cube refresh on a start or a burst on or off",
    ),
    (r#""toggle_docs""#, "the descriptions inline"),
    (r#"{"set_show_docs":true}"#, "show the descriptions inline"),
    (
        r#"{"set_light_debug":true}"#,
        "draw the effect's lights as gizmos",
    ),
    (r#""toggle_light_debug""#, "the light gizmos on or off"),
    (
        r#"{"set_shape_debug":true}"#,
        "draw the emitters' shapes and the fields as gizmos",
    ),
    (
        r#""toggle_shape_debug""#,
        "the shape and field gizmos on or off",
    ),
    (
        r#"{"set_particles":true}"#,
        "show or hide the Particles window (SFX-138)",
    ),
    (r#""toggle_particles""#, "the Particles window on or off"),
    (
        r#"{"set_dock_tab":"view"}"#,
        "the dock's tab under the view: emitters, effect or view (SFX-161)",
    ),
    (
        r#"{"hover_emitter":0}"#,
        "show emitter 0 in the view as if its row were hovered: its shape, its particles' box \
         and its name (SFX-162); null: none",
    ),
    (
        r#"{"seek":1.5}"#,
        "the effect as it is 1.5 s after its start, paused (SFX-140)",
    ),
    (r#""export""#, "export NAME.ron and NAME.rs"),
    (
        r#"{"set_export_dir":"target/simple_effects_editor"}"#,
        "the export directory",
    ),
    (
        r#"{"load":["effect.ron"]}"#,
        "load these files (null: the --load files again)",
    ),
    (
        r#""revert""#,
        "back to the definition as registered or loaded",
    ),
    (r#""undo""#, "undo"),
    (r#""redo""#, "redo"),
    (r#""refresh""#, "apply every setting again"),
    (
        r#"{"set_params":[["effect.quick.color.r",0.0],["effect.quick.color.g",1.0],["effect.quick.color.b",0.0]]}"#,
        "several parameters at once, one undo step",
    ),
    (
        r#"{"reset_param":"effect.quick.size"}"#,
        "a modifier (X.quick.FIELD, X.quick.color) or a named control (control.NAME) back to its default",
    ),
    (
        r#""reset_quick""#,
        "every modifier and named control back to its default",
    ),
    (
        r#""commit""#,
        "end the edit being merged (a drag ended): the next is its own undo step",
    ),
    (
        r#"{"group":["commit",{"set_intensity":0.5}]}"#,
        "these actions in order as one undo step (ctl run sends its edits so)",
    ),
    (r#""save""#, "the shown effect back to its file"),
    (
        r#"{"save_as":"NAME"}"#,
        "the shown effect as a new effect and file NAME.effect.ron of the effects directory",
    ),
    (
        r#"{"open":"NAME|FILE"}"#,
        "an effect by name, a file of the effects directory, or any effect file",
    ),
    (
        r#""reload""#,
        "the shown effect's file again (its outside version if one waits); edits replaced",
    ),
    (
        r#""keep_edits""#,
        "drop a waiting outside version of the shown effect's file; the edits stay",
    ),
    (
        r#"{"set_advanced":true}"#,
        "the full parameter tree (true) or the Simple panel",
    ),
    (r#""toggle_advanced""#, "Simple panel / full tree"),
    (
        r#"{"recolor_curve":{"path":"core.color","rgb":[0.0,1.0,0.0],"all_emitters":false}}"#,
        "recolour every key of a colour (all inner curves), keeping each key's peak and alpha",
    ),
    (
        r#"{"key_to_inner_curves":{"path":"core.color","inner":1,"key":0}}"#,
        "a curve of curves: one key onto every other inner curve",
    ),
    (
        r#"{"set_param":{"path":"core.enabled","value":0.0}}"#,
        "an emitter off (1: on)",
    ),
    (
        r#"{"solo_emitter":"core"}"#,
        "an emitter alone on; again when alone: every emitter on",
    ),
    (
        r#"{"add_emitter":{"name":"sparks","template":"core","at":1}}"#,
        "a new emitter (template EMITTER or EFFECT/EMITTER, null: defaults; at null: the end)",
    ),
    (
        r#"{"rename_emitter":{"from":"core","to":"flame"}}"#,
        "rename an emitter (its control targets follow)",
    ),
    (
        r#"{"remove_emitter":"glow"}"#,
        "remove an emitter with the light layers following it and the control targets on it",
    ),
    (
        r#"{"move_emitter":{"name":"glow","to":0}}"#,
        "move an emitter to an index",
    ),
    (
        r#"{"set_text":{"path":"effect.description","text":"…"}}"#,
        "a text: effect.name (renames), effect.description, effect.provenance, effect.family, \
         EMITTER.description",
    ),
    (
        r#"{"new_effect":"my_effect"}"#,
        "a new effect with one emitter (and its file with an effects directory)",
    ),
    (
        r#"{"add_control":{"name":"size","title":"Size","description":"","unit":"×","kind":{"Slider":{"min":0.0,"max":2.0,"default":1.0,"value":1.0}},"targets":[{"path":"effect.quick.size","mode":"Multiply","scale":1.0,"offset":0.0}]}}"#,
        "add a named control",
    ),
    (
        r#"{"set_control":{"name":"size","control":{"name":"size","title":"Size","description":"","unit":"×","kind":{"Slider":{"min":0.0,"max":4.0,"default":1.0,"value":1.0}},"targets":[{"path":"effect.quick.size","mode":"Multiply","scale":1.0,"offset":0.0}]}}}"#,
        "replace a named control",
    ),
    (r#"{"remove_control":"size"}"#, "remove a named control"),
    (
        r#"{"copy_curve":{"from":"core.size","to":"glow.size"}}"#,
        "a property copied onto another of its value type",
    ),
    (
        r#"{"apply_ron":{"emitter":null,"text":"EffectDef(…)"}}"#,
        "RON applied, all or none: the effect, or with emitter one emitter",
    ),
    (
        r#"{"set_camera":{"position":[6.0,2.0,-1.0],"look_at":[0.0,0.0,-2.0],"fov":45.0}}"#,
        "place the camera (each left out stays; fov in degrees)",
    ),
    (
        r#"{"edit_curve":{"path":"core.size","inner":0,"edit":{"set":{"keys":[{"t":0.0,"value":[0.1],"interp":"Smooth"},{"t":1.0,"value":[0.0],"interp":null}]}}}}"#,
        "every key of a curve at once",
    ),
];

/// The `list` reply (SFX-085): the effects directory, its files with their effects (the shown
/// one marked, with its unsaved edits and a waiting outside version), and the effects
/// without a file.
pub fn files_json(s: &EditorState) -> Value {
    let by_path: BTreeMap<&PathBuf, &String> = s.files.iter().map(|(n, p)| (p, n)).collect();
    let in_dir = |p: &PathBuf| {
        s.effects_dir
            .as_ref()
            .is_some_and(|d| p.parent() == Some(d))
    };
    let mut paths: Vec<&PathBuf> = s.dir_files.iter().collect();
    for p in s.files.values() {
        if !paths.contains(&p) {
            paths.push(p);
        }
    }
    let files: Vec<Value> = paths
        .into_iter()
        .map(|p| {
            let effect = by_path.get(p).copied();
            let shown = effect.is_some_and(|n| *n == s.working.name);
            json!({
                "file": p.file_name().map(|f| f.to_string_lossy().into_owned()),
                "path": p.display().to_string(),
                "in_dir": in_dir(p),
                "effect": effect,
                "shown": shown,
                "dirty": shown && s.dirty,
                "changed_on_disk": shown && s.pending.is_some(),
            })
        })
        .collect();
    let code: Vec<&String> = s
        .names
        .iter()
        .filter(|n| !s.files.contains_key(*n))
        .collect();
    json!({
        "ok": true,
        "dir": s.effects_dir.as_ref().map(|d| d.display().to_string()),
        "hot_reload": s.hot_reload,
        "shipped": s.shipped,
        "files": files,
        "without_file": code,
        "shown": s.working.name,
    })
}

/// The `schema` reply: the request forms and the action forms.
pub fn schema() -> Value {
    json!({
        "ok": true,
        "requests": [
            {"cmd": "status"}, {"cmd": "effects"}, {"cmd": "select", "name": "NAME"},
            {"cmd": "style", "style": "particles|shader"},
            {"cmd": "params", "emitter": "E|null", "filter": "TEXT|null"},
            {"cmd": "get", "paths": ["PATH"]},
            {"cmd": "set", "values": [["PATH", "VALUE"]]},
            {"cmd": "curve", "path": "PATH", "inner": "J|null (the inner curve nearest the live input)", "edit": {"op": "add|move|remove|interp|get", "t": 0.5, "key": 0, "value": [1.0], "mode": "linear"}},
            {"cmd": "curve", "path": "PATH", "inner": 0, "edit": {"op": "tangent", "key": 0, "side": "in|out", "x": 0.1, "y": [0.2]}},
            {"cmd": "curve", "path": "PATH", "inner": 0, "edit": {"op": "auto", "key": "I|null", "mode": "auto|flat|linear|catmull_rom"}},
            {"cmd": "curve", "path": "PATH", "inner": 0, "edit": {"op": "loop", "side": "before|after", "mode": "clamp|repeat|repeat_offset|ping_pong|extrapolate"}},
            {"cmd": "view", "set": [["KEY", "VALUE"]]},
            {"cmd": "intensity", "value": 0.5}, {"cmd": "lod", "value": 1.0},
            {"cmd": "restart"}, {"cmd": "next_seed"}, {"cmd": "pause"}, {"cmd": "resume"}, {"cmd": "step", "frames": 1},
            {"cmd": "export", "dir": "DIR|null"}, {"cmd": "load", "file": "FILE.ron"},
            {"cmd": "undo"}, {"cmd": "redo"}, {"cmd": "revert"},
            {"cmd": "save"}, {"cmd": "save_as", "name": "NAME"}, {"cmd": "open", "target": "NAME|FILE"},
            {"cmd": "list"}, {"cmd": "reload"}, {"cmd": "keep"},
            {"cmd": "screenshot", "path": "OUT.png"},
            {"cmd": "curve", "path": "PATH", "inner": 0, "edit": {"op": "recolor", "rgb": [0.0, 1.0, 0.0], "all_emitters": false}},
            {"cmd": "curve", "path": "PATH", "inner": 0, "edit": {"op": "to_inner", "key": 0}},
            {"cmd": "quick"}, {"cmd": "reset", "path": "PATH|all"},
            {"cmd": "screenshot", "path": "OUT.png", "viewport": true, "crop": [0, 0, 320, 180]},
            {"cmd": "emitter", "op": "on|off|solo|add|duplicate|rename|remove|move", "name": "NAME", "to": "NEW|INDEX|up|down|null", "template": "EMITTER|EFFECT/EMITTER|null", "at": "I|null"},
            {"cmd": "text", "path": "effect.name|effect.description|effect.provenance|effect.family|EMITTER.description", "text": "TEXT|null"},
            {"cmd": "new", "name": "NAME"},
            {"cmd": "control", "op": "add|set|remove", "name": "NAME", "spec": {"rename": null, "title": "T", "description": "D", "unit": "U", "kind": "slider|color", "range": [0.0, 2.0], "default": [1.0], "whole": false, "vary": 0.0, "vary_hue": 0.0, "vary_saturation": 0.0, "targets": [{"path": "PATH", "map": "multiply|divide|set", "scale": 1.0, "offset": 0.0}], "remove_targets": ["PATH"]}},
            {"cmd": "curve", "path": "PATH", "inner": 0, "edit": {"op": "set", "keys": [{"t": 0.0, "value": [1.0], "interp": "linear|null"}]}},
            {"cmd": "curve_copy", "from": "PATH", "to": "PATH"},
            {"cmd": "ron", "emitter": "NAME|null"},
            {"cmd": "apply", "text": "RON", "emitter": "NAME|null"},
            {"cmd": "run", "requests": ["REQUEST"]},
            {"cmd": "camera", "position": [6.0, 2.0, -1.0], "look_at": [0.0, 0.0, -2.0], "fov": 45.0},
            {"cmd": "act", "action": "ACTION"}, {"cmd": "schema"}, {"cmd": "lights"},
            {"cmd": "seek", "seconds": 1.5},
            {"cmd": "particles", "emitter": "NAME|null", "sort": "index|age|life|lifetime|x|y|z|speed|size|r|g|b|a|rotation|seed", "descending": false, "offset": 0, "limit": 20},
            {"cmd": "watch", "source": "user|agent|file|all", "count": "N|null"},
            {"cmd": "quit"}
        ],
        "actions": ACTION_FORMS.iter().map(|(form, what)| json!({
            "action": serde_json::from_str::<Value>(form).unwrap_or(Value::Null),
            "does": what,
        })).collect::<Vec<_>>(),
    })
}

/// What a request does against the state (SFX-037): a reply now, actions then a reply, a step,
/// a screenshot, a watch or quitting. A request that cannot apply is an error reply now and
/// changes nothing.
pub fn plan(s: &EditorState, stats: &Stats, req: Request) -> Plan {
    match plan_inner(s, stats, req) {
        Ok(p) => p,
        Err(e) => Plan::Reply(error(e)),
    }
}

fn apply(actions: Vec<EditorAction>, after: After) -> Result<Plan, String> {
    Ok(Plan::Apply { actions, after })
}

/// A run's actions (SFX-316): each request planned against the state the ones before it leave
/// (on a copy), every one an edit; the first that is refused or is not an edit refuses the
/// run, naming it (1-based). Nothing changes until all of them plan.
fn plan_run(s: &EditorState, stats: &Stats, requests: Vec<Request>) -> Result<Plan, String> {
    if requests.is_empty() {
        return Err("run: no requests".into());
    }
    let mut scratch = s.clone();
    let mut all = Vec::new();
    for (i, r) in requests.into_iter().enumerate() {
        let n = i + 1;
        if matches!(r, Request::Run { .. }) {
            return Err(format!("request {n}: a run inside a run"));
        }
        match plan_inner(&scratch, stats, r).map_err(|e| format!("request {n}: {e}"))? {
            Plan::Apply { actions, .. } => {
                if let Some(a) = actions.iter().find(|a| !a.is_edit()) {
                    return Err(format!(
                        "request {n}: not an edit ({}; run takes edits only)",
                        a.name()
                    ));
                }
                for a in &actions {
                    try_update(&mut scratch, a.clone()).map_err(|e| format!("request {n}: {e}"))?;
                }
                all.extend(actions);
            }
            Plan::Reply(v) if v["ok"] == false => {
                return Err(format!(
                    "request {n}: {}",
                    v["error"].as_str().unwrap_or("refused")
                ));
            }
            _ => return Err(format!("request {n}: not an edit (run takes edits only)")),
        }
    }
    apply(vec![EditorAction::Group(all)], After::Changed)
}

/// One action, refused now (nothing changed) when it would be refused.
fn checked(s: &EditorState, action: EditorAction, after: After) -> Result<Plan, String> {
    try_update(&mut s.clone(), action.clone())?;
    apply(vec![action], after)
}

/// The `emitter` request's action (SFX-102, SFX-103).
fn plan_emitter(
    s: &EditorState,
    op: &str,
    name: &str,
    to: Option<String>,
    template: Option<String>,
    at: Option<usize>,
) -> Result<EditorAction, String> {
    use EditorAction as A;
    use bevy_simple_effects::simple_effects::structure::{free_name, index_of};
    let def = &s.working;
    let needs = |what: &str| format!("emitter {op} NAME needs {what}");
    Ok(match op {
        "on" | "off" => A::SetParam {
            path: format!("{}.enabled", def.emitters[index_of(def, name)?].name),
            value: if op == "on" { 1.0 } else { 0.0 },
        },
        "solo" => A::SoloEmitter(name.to_string()),
        "add" => A::AddEmitter {
            name: name.to_string(),
            template,
            at,
        },
        "duplicate" => A::AddEmitter {
            name: to.unwrap_or_else(|| free_name(def, name)),
            template: Some(name.to_string()),
            at: Some(index_of(def, name)? + 1),
        },
        "rename" => A::RenameEmitter {
            from: name.to_string(),
            to: to.ok_or_else(|| needs("a new name"))?,
        },
        "remove" => A::RemoveEmitter(name.to_string()),
        "move" => {
            let i = index_of(def, name)?;
            let last = def.emitters.len() - 1;
            let to = match to.as_deref().ok_or_else(|| needs("INDEX|up|down"))? {
                "up" if i > 0 => i - 1,
                "down" if i < last => i + 1,
                "up" | "down" => return Err(format!("`{name}` cannot move further")),
                n => n
                    .parse::<usize>()
                    .map_err(|_| format!("emitter move: INDEX|up|down, not {n}"))?,
            };
            A::MoveEmitter {
                name: name.to_string(),
                to,
            }
        }
        other => {
            return Err(format!(
                "emitter: no operation {other} (on, off, solo, add, duplicate, rename, remove, \
                 move)"
            ));
        }
    })
}

/// The `control` request's action (SFX-105): `add` a control from `spec` (a slider from 0 to 2
/// at 1 by default), `set` the control `name` with `spec`'s fields over its own, `remove` it.
fn plan_control(
    s: &EditorState,
    op: &str,
    name: &str,
    spec: ControlSpec,
) -> Result<EditorAction, String> {
    use EditorAction as A;
    use bevy_simple_effects::simple_effects::{Control, ControlKind, ControlTarget, MapMode, Vary};
    let mut c = match op {
        "add" => Control::slider(name, name, (0.0, 2.0), 1.0),
        "set" => s.working.controls[crate::model::control_index(&s.working, name)?].clone(),
        "remove" => return Ok(A::RemoveControl(name.to_string())),
        other => return Err(format!("control: no operation {other} (add, set, remove)")),
    };
    let before = c.clone();
    if let Some(n) = spec.rename {
        c.name = n;
    }
    if let Some(t) = spec.title {
        c.title = t;
    }
    if let Some(d) = spec.description {
        c.description = d;
    }
    if let Some(u) = spec.unit {
        c.unit = u;
    }
    let default = |k: usize| -> Result<Option<Vec<f32>>, String> {
        match &spec.default {
            Some(v) if v.len() != k => {
                Err(format!("control default: {k} number(s), not {}", v.len()))
            }
            other => Ok(other.clone()),
        }
    };
    // A `set` of the texts or targets keeps the control's value (the effect's look), as the
    // windows' fields do; a new kind, range or default puts it at the default.
    let keep =
        (spec.kind.is_none() && spec.range.is_none() && spec.default.is_none()).then_some(c.kind);
    let kind = spec.kind.as_deref().unwrap_or(match c.kind {
        ControlKind::Slider { .. } => "slider",
        ControlKind::Color { .. } => "color",
    });
    c.kind = match (kind, c.kind) {
        (
            "slider",
            ControlKind::Slider {
                min,
                max,
                default: d,
                ..
            },
        ) => {
            let (min, max) = spec.range.map_or((min, max), |[a, b]| (a, b));
            let d = default(1)?.map_or(d, |v| v[0]);
            ControlKind::Slider {
                min,
                max,
                default: d,
                value: d,
            }
        }
        ("slider", ControlKind::Color { .. }) => {
            let (min, max) = spec.range.map_or((0.0, 2.0), |[a, b]| (a, b));
            let d = default(1)?.map_or(min.max(1.0f32.min(max)), |v| v[0]);
            ControlKind::Slider {
                min,
                max,
                default: d,
                value: d,
            }
        }
        ("color", kind) => {
            let old = match kind {
                ControlKind::Color { default, .. } => default,
                ControlKind::Slider { .. } => Vec3::ONE,
            };
            let d = default(3)?.map_or(old, |v| Vec3::new(v[0], v[1], v[2]));
            ControlKind::Color {
                default: d,
                value: d,
            }
        }
        (other, _) => return Err(format!("control kind: slider|color, not {other}")),
    };
    if let Some(kind) = keep {
        c.kind = kind;
    }
    // SFX-273: a new kind drops the old kind's spread.
    if std::mem::discriminant(&c.kind) != std::mem::discriminant(&before.kind) {
        c.vary = Vary::NONE;
    }
    if let Some(on) = spec.whole {
        c = c.with_whole(on);
    }
    // SFX-277: the spreads given.
    if let Some(a) = spec.vary {
        c.vary.amount = a;
    }
    if let Some(h) = spec.vary_hue {
        c.vary.hue = h;
    }
    if let Some(s) = spec.vary_saturation {
        c.vary.saturation = s;
    }
    for path in &spec.remove_targets {
        let before = c.targets.len();
        c.targets.retain(|t| t.path != *path);
        if c.targets.len() == before {
            return Err(format!("control {name} has no target `{path}`"));
        }
    }
    for t in spec.targets {
        let mode = match t.map.as_deref() {
            None => None,
            Some("multiply") => Some(MapMode::Multiply),
            Some("divide") => Some(MapMode::Divide),
            Some("set") => Some(MapMode::Set),
            Some(m) => return Err(format!("control map: multiply|divide|set, not {m}")),
        };
        let path = crate::model::alias(&t.path);
        match c.targets.iter_mut().find(|o| o.path == path) {
            Some(o) => {
                o.mode = mode.unwrap_or(o.mode);
                o.scale = t.scale.unwrap_or(o.scale);
                o.offset = t.offset.unwrap_or(o.offset);
            }
            None => c.targets.push(ControlTarget {
                path,
                mode: mode.unwrap_or_default(),
                scale: t.scale.unwrap_or(1.0),
                offset: t.offset.unwrap_or(0.0),
            }),
        }
    }
    Ok(match op {
        "add" => A::AddControl(c),
        _ => A::SetControl {
            name: name.to_string(),
            control: c,
        },
    })
}

fn plan_inner(s: &EditorState, stats: &Stats, req: Request) -> Result<Plan, String> {
    use EditorAction as A;
    Ok(match req {
        Request::Status => Plan::Reply(status(s, stats)),
        Request::Lights => Plan::Reply(lights_json(s, stats)),
        Request::Particles {
            emitter,
            sort,
            descending,
            offset,
            limit,
        } => Plan::Reply(particles_json(
            s,
            stats,
            emitter.as_deref(),
            &crate::particles::Sort {
                column: sort.unwrap_or_else(|| "index".into()),
                descending,
            },
            offset,
            limit.unwrap_or(PARTICLES_LIMIT),
        )?),
        Request::Effects => Plan::Reply(json!({
            "ok": true,
            "effects": s.names.iter().map(|n| json!({
                "name": n,
                "description": s.library.get(n).map(|d| d.description.clone()).unwrap_or_default(),
                "provenance": s.library.get(n).map(|d| d.provenance.clone()).unwrap_or_default(),
                // SFX-330: which version of which family.
                "style": s.library.get(n).map(|d| d.style.name()).unwrap_or("particles"),
                "family": s.library.get(n).map(|d| d.family_name().to_string()).unwrap_or_else(|| n.clone()),
                "file": s.files.get(n).map(|p| p.display().to_string()),
                "emitters": s.library.get(n).map(|d| d.emitters.iter().map(|e| json!({
                    "name": e.name, "description": e.description,
                })).collect::<Vec<_>>()).unwrap_or_default(),
            })).collect::<Vec<_>>(),
            "selected": s.working.name,
        })),
        Request::Style { style } => {
            use bevy_simple_effects::simple_effects::Style;
            let want = Style::named(&style)
                .ok_or_else(|| format!("no style `{style}` (particles, shader)"))?;
            let family = s.working.family_name().to_string();
            // The shown effect as it is now, the others as the library holds them.
            let def_of = |n: &str| {
                if *n == s.working.name {
                    Some(&s.working)
                } else {
                    s.library.get(n)
                }
            };
            let mut has = Vec::new();
            let mut found = None;
            for (i, n) in s.names.iter().enumerate() {
                if let Some(d) = def_of(n)
                    && d.family_name() == family
                {
                    has.push(format!("{} ({})", d.style.name(), n));
                    if d.style == want && found.is_none() {
                        found = Some(i);
                    }
                }
            }
            let i = found.ok_or_else(|| {
                format!(
                    "the family `{family}` has no {} version (it has: {})",
                    want.name(),
                    has.join(", ")
                )
            })?;
            return apply(vec![A::SelectEffect(i)], After::Changed);
        }
        Request::Select { name } => {
            let i =
                s.names.iter().position(|n| *n == name).ok_or_else(|| {
                    format!("no effect `{name}` (effects: {})", s.names.join(", "))
                })?;
            return apply(vec![A::SelectEffect(i)], After::Changed);
        }
        Request::Params { emitter, filter } => {
            let e = match &emitter {
                None => None,
                Some(name) => Some(
                    s.working
                        .emitters
                        .iter()
                        .position(|e| e.name == *name)
                        .ok_or_else(|| format!("no emitter `{name}` in {}", s.working.name))?,
                ),
            };
            let list: Vec<Value> = param::params(&s.working)
                .iter()
                .filter(|p| e.is_none() || p.emitter == e)
                .filter(|p| {
                    filter.as_ref().is_none_or(|f| {
                        let f = f.to_lowercase();
                        p.path.to_lowercase().contains(&f) || p.title.to_lowercase().contains(&f)
                    })
                })
                .map(|p| param_json(p, s))
                .collect();
            Plan::Reply(json!({
                "ok": true,
                "effect": s.working.name,
                "description": s.working.description,
                "count": list.len(),
                "params": list,
            }))
        }
        Request::Get { paths } => {
            if paths.is_empty() {
                return Err("get needs paths".into());
            }
            let list = param::params(&s.working);
            let mut values = Map::new();
            let mut choices = Map::new();
            for path in &paths {
                // SFX-072: `quick.…` is the effect's; a vector path gives its components.
                let found = crate::model::expand(&s.working, path);
                let ps: Vec<&Param> = found
                    .iter()
                    .filter_map(|f| list.iter().find(|p| p.path == *f))
                    .collect();
                let Some(p) = ps.first() else {
                    return Err(format!("no parameter `{path}` (see `params` and `quick`)"));
                };
                if ps.len() > 1 {
                    values.insert(
                        path.clone(),
                        json!(ps.iter().map(|p| num(p.value)).collect::<Vec<_>>()),
                    );
                    continue;
                }
                values.insert(path.clone(), num(p.value));
                if let ParamKind::Choice(names) = p.kind {
                    choices.insert(path.clone(), json!(names.get(p.value as usize)));
                }
            }
            Plan::Reply(json!({"ok": true, "values": values, "choices": choices}))
        }
        Request::Set { values } => {
            let actions = plan_set(s, &values)?;
            let typed: Vec<String> = values.iter().map(|(p, _)| p.clone()).collect();
            return apply(actions, After::Values(expanded(s, &typed)));
        }
        Request::Quick => Plan::Reply(quick_json(s)),
        Request::Reset { path } => {
            let action = if path == "all" {
                A::ResetQuick
            } else {
                A::ResetParam(path)
            };
            try_update(&mut s.clone(), action.clone())?;
            return apply(vec![action], After::Changed);
        }
        Request::Curve { path, inner, edit } => {
            // SFX-085: as the curve editor opens it, on the inner curve nearest the live input.
            let inner = inner.unwrap_or_else(|| {
                crate::model::auto_inner(&s.working, &path, s.intensity, s.lod, &s.params)
            });
            let edit = match edit {
                CurveRequest::Get => {
                    return Ok(Plan::Reply(
                        json!({"ok": true, "curve": curve_json(s, &path, inner)?}),
                    ));
                }
                CurveRequest::Add { t, value } => CurveEdit::Add { t, value },
                CurveRequest::Move { key, t, value } => CurveEdit::Move { key, t, value },
                CurveRequest::Remove { key } => CurveEdit::Remove { key },
                CurveRequest::Interp { key, mode } => CurveEdit::Interp {
                    key,
                    interp: named("interpolation", INTERPS, &Interp::ALL, &mode)?,
                },
                CurveRequest::Tangent { key, side, x, y } => CurveEdit::Tangent {
                    key,
                    side: named(
                        "tangent side",
                        &["in", "out"],
                        &[TangentSide::In, TangentSide::Out],
                        &side,
                    )?,
                    dt: x,
                    dv: y,
                },
                CurveRequest::Auto { key, mode } => CurveEdit::Tangents {
                    key,
                    preset: named("tangent preset", TANGENT_PRESETS, &TANGENT_PRESET_OF, &mode)?,
                },
                CurveRequest::Loop { side, mode } => CurveEdit::Loop {
                    side: named(
                        "loop side",
                        &["before", "after"],
                        &[LoopSide::Before, LoopSide::After],
                        &side,
                    )?,
                    mode: named("loop mode", LOOPS, &Loop::ALL, &mode)?,
                },
                // SFX-068: the colour tools are their own actions.
                CurveRequest::Recolor { rgb, all_emitters } => {
                    let [r, g, b] = rgb[..] else {
                        return Err(format!("recolor takes R,G,B, not {rgb:?}"));
                    };
                    let action = A::RecolorCurve {
                        path: path.clone(),
                        rgb: [r, g, b],
                        all_emitters,
                    };
                    try_update(&mut s.clone(), action.clone())?;
                    return apply(vec![action], After::Curve { path, inner });
                }
                CurveRequest::Set { keys, life } => CurveEdit::Set {
                    life,
                    keys: keys
                        .into_iter()
                        .map(|k| {
                            Ok(KeySpec {
                                t: k.t,
                                value: k.value,
                                interp: k
                                    .interp
                                    .map(|m| named("interpolation", INTERPS, &Interp::ALL, &m))
                                    .transpose()?,
                            })
                        })
                        .collect::<Result<_, String>>()?,
                },
                CurveRequest::ToInner { key } => {
                    let action = A::KeyToInnerCurves {
                        path: path.clone(),
                        inner,
                        key,
                    };
                    try_update(&mut s.clone(), action.clone())?;
                    return apply(vec![action], After::Curve { path, inner });
                }
            };
            let action = A::EditCurve {
                path: path.clone(),
                inner,
                edit,
            };
            try_update(&mut s.clone(), action.clone())?;
            return apply(vec![action], After::Curve { path, inner });
        }
        Request::View { set } => {
            if set.is_empty() {
                return Ok(Plan::Reply(view_list(s)));
            }
            let actions = plan_view(s, &set)?;
            let mut copy = s.clone();
            for a in &actions {
                try_update(&mut copy, a.clone())?;
            }
            return apply(actions, After::Changed);
        }
        Request::Intensity { value } => {
            if !value.is_finite() {
                return Err(format!("intensity: not a finite number {value}"));
            }
            return apply(vec![A::SetIntensity(value)], After::Changed);
        }
        Request::Lod { value } => {
            if !value.is_finite() {
                return Err(format!("lod: not a finite number {value}"));
            }
            return apply(vec![A::SetLod(value)], After::Changed);
        }
        Request::Restart => return apply(vec![A::Restart], After::Changed),
        Request::NextSeed => return apply(vec![A::NextSeed], After::Changed),
        Request::Pause => return apply(vec![A::SetPaused(true)], After::Changed),
        Request::Seek { seconds } => {
            if !seconds.is_finite() || seconds < 0.0 {
                return Err(format!("seek: not a time: {seconds}"));
            }
            return apply(vec![A::Seek(seconds)], After::Changed);
        }
        Request::Resume => return apply(vec![A::SetPaused(false)], After::Changed),
        Request::Step { frames } => {
            if frames == 0 || frames > 100_000 {
                return Err(format!("step: 1..=100000 frames, not {frames}"));
            }
            Plan::Step { frames }
        }
        Request::Export { dir } => {
            let mut actions = Vec::new();
            if let Some(d) = dir {
                actions.push(A::SetExportDir(d));
            }
            actions.push(A::Export);
            return apply(actions, After::Message);
        }
        Request::Load { file } => return apply(vec![A::Load(Some(vec![file]))], After::Message),
        Request::Undo => {
            if !s.can_undo() {
                return Err("nothing to undo".into());
            }
            return apply(vec![A::Undo], After::Changed);
        }
        Request::Redo => {
            if !s.can_redo() {
                return Err("nothing to redo".into());
            }
            return apply(vec![A::Redo], After::Changed);
        }
        Request::Revert => return apply(vec![A::Revert], After::Changed),
        Request::Save => {
            try_update(&mut s.clone(), A::Save)?;
            return apply(vec![A::Save], After::Message);
        }
        Request::SaveAs { name } => {
            let action = A::SaveAs(name);
            try_update(&mut s.clone(), action.clone())?;
            return apply(vec![action], After::Message);
        }
        Request::Open { target } => {
            let action = A::Open(target);
            try_update(&mut s.clone(), action.clone())?;
            return apply(vec![action], After::Message);
        }
        Request::List => Plan::Reply(files_json(s)),
        Request::Reload => {
            try_update(&mut s.clone(), A::Reload)?;
            return apply(vec![A::Reload], After::Message);
        }
        Request::Keep => return apply(vec![A::KeepEdits], After::Message),
        Request::Screenshot {
            path,
            viewport,
            crop,
        } => {
            if let Some([_, _, w, h]) = crop
                && (w == 0 || h == 0)
            {
                return Err(format!("crop: an empty rectangle {crop:?}"));
            }
            Plan::Screenshot {
                path,
                viewport,
                crop,
            }
        }
        Request::Emitter {
            op,
            name,
            to,
            template,
            at,
        } => {
            let after = if matches!(op.as_str(), "on" | "off") {
                After::Changed
            } else {
                After::Message
            };
            let action = plan_emitter(s, &op, &name, to, template, at)?;
            return checked(s, action, after);
        }
        Request::Text { path, text: None } => Plan::Reply(
            json!({"ok": true, "path": path, "text": crate::model::text(&s.working, &path)?}),
        ),
        Request::Text {
            path,
            text: Some(text),
        } => return checked(s, A::SetText { path, text }, After::Changed),
        Request::New { name } => return checked(s, A::NewEffect(name), After::Message),
        Request::Control { op, name, spec } => {
            let action = plan_control(s, &op, &name, spec)?;
            return checked(s, action, After::Changed);
        }
        Request::CurveCopy { from, to } => {
            let action = A::CopyCurve {
                from,
                to: to.clone(),
            };
            let inner = crate::model::auto_inner(&s.working, &to, s.intensity, s.lod, &s.params);
            return checked(s, action, After::Curve { path: to, inner });
        }
        Request::Ron { emitter } => Plan::Reply(json!({
            "ok": true,
            "emitter": emitter,
            "ron": crate::model::ron(s, emitter.as_deref())?,
        })),
        Request::Apply { text, emitter } => {
            return checked(s, A::ApplyRon { emitter, text }, After::Changed);
        }
        Request::Run { requests } => return plan_run(s, stats, requests),
        Request::Camera {
            position: None,
            look_at: None,
            fov: None,
        } => Plan::Reply(json!({
            "ok": true,
            "camera": stats.camera.map(|c| camera_json(&c)),
        })),
        Request::Camera {
            position,
            look_at,
            fov,
        } => {
            // What is left out stays: the camera must not end up looking at its own position.
            if let Some(c) = stats.camera {
                let at = position.unwrap_or(c.position.to_array());
                let to = look_at.unwrap_or(c.look_at.to_array());
                if at == to {
                    return Err("the camera cannot look at its own position".into());
                }
            }
            let place = crate::model::CameraPlace {
                position,
                look_at,
                fov,
            };
            return checked(s, A::SetCamera(place), After::Camera);
        }
        Request::Act { action } => {
            let a: EditorAction = serde_json::from_value(action.clone())
                .map_err(|e| format!("not an action ({e}): {action}; see `schema`"))?;
            if matches!(
                a,
                A::Wrote(_)
                    | A::Loaded(_)
                    | A::Saved(_)
                    | A::FileChanged { .. }
                    | A::FileFailed { .. }
                    | A::FileText { .. }
            ) {
                return Err(
                    "wrote/loaded/saved/file_changed/file_failed/file_text are the shell's \
                     results, not actions to send"
                        .into(),
                );
            }
            try_update(&mut s.clone(), a.clone())?;
            return apply(vec![a], After::Changed);
        }
        Request::Schema => Plan::Reply(schema()),
        Request::Watch { source, count } => Plan::Watch { source, count },
        Request::Quit => Plan::Quit,
    })
}

/// Whether a plan's actions all apply to `s`, checked in order on a copy (SFX-037, SFX-038):
/// the shell runs this again just before it runs them, as the state may have changed since
/// the plan.
pub fn check(s: &EditorState, actions: &[EditorAction]) -> Result<(), String> {
    let mut copy = s.clone();
    for a in actions {
        try_update(&mut copy, a.clone())?;
    }
    Ok(())
}

/// The reply after a plan's actions ran (SFX-037): `changed` from `before`, plus what `after`
/// asks; `refused` (the first refusal while running, which the plan's checks make rare) is an
/// error reply.
pub fn reply_after(
    before: &BTreeMap<String, Value>,
    s: &EditorState,
    after: &After,
    refused: Option<String>,
) -> Value {
    if let Some(why) = refused {
        return error(why);
    }
    let changed = diff(before, &snapshot(s));
    let mut out = json!({"ok": true, "changed": changed});
    match after {
        After::Changed => {}
        After::Values(paths) => {
            let list = param::params(&s.working);
            let values: Map<String, Value> = paths
                .iter()
                .filter_map(|p| {
                    list.iter()
                        .find(|q| q.path == *p)
                        .map(|q| (p.clone(), num(q.value)))
                })
                .collect();
            out["values"] = Value::Object(values);
        }
        After::Curve { path, inner } => {
            out["curve"] = curve_json(s, path, *inner).unwrap_or(Value::Null);
        }
        After::Message => out["message"] = json!(s.message),
        // The shell adds the camera as it placed it.
        After::Camera => {}
    }
    out
}

/// A watch event for one applied action (SFX-039).
pub fn event(
    frame: u64,
    source: Source,
    action: &EditorAction,
    changed: Map<String, Value>,
) -> Value {
    json!({
        "event": "action",
        "frame": frame,
        "source": source,
        "action": action_json(action),
        "changed": changed,
    })
}

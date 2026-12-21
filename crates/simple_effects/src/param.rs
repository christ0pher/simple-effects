//! An effect definition's editable parameters (spec `simple_effects.md` SFX-023): every number,
//! choice and list length of an [`EffectDef`] as a flat list of named [`Param`]s, derived from
//! the definition's data (no per-effect code), and [`set`] to change one by its path. Editors
//! (the `simple_effects_editor` crate), command lines and tests use it; [`validate`] checks a
//! definition with the same walk (SFX-024).
//!
//! # Paths
//!
//! `<emitter>.<property>…` for an emitter's values (the emitter by name), `effect.<…>` for the
//! effect's own and `lights[i].<…>` for its light layer `i`. A property ([`Prop`]) at `p` has `p.kind`
//! (`const`/`curve`/`curve2`); a constant is `p` (a scalar) or `p.x`… / `p.r`… (vectors,
//! colours); a curve `p.input`, `p.keys` (the number of keys), `p.keys[i].t`,
//! `p.keys[i].value[.c]`, `p.keys[i].interp`; a curve of curves `p.outer`, `p.inner`, `p.curves`
//! (their number), `p.curves[j].at` (the outer key) and `p.curves[j].keys…`. Examples:
//! `core.rate.keys[1].value`, `glow.color.curves[1].keys[0].value.a`, `core.shape.half_angle`,
//! `core.bursts[0].count`, `core.fields[0].kind`, `effect.duration`, `effect.lights`,
//! `lights[0].intensity`, `lights[1].spread.binning`.

use crate::batch::MAX_CUSTOM;
use crate::curve::{Curve, Interp, Key, Lerp, Loop};
use crate::effect::EffectDef;
use crate::emitter::{
    Blend, Burst, EmitterDef, EndOnFade, Facing, QuadLength, Simulation, Space, VelocityAnchor,
};
use crate::field::{Bounds, Field};
use crate::light::{
    BinWeight, Binning, LightDef, LightShape, LightSpread, MAX_LIGHT_BUDGET, MAX_LIGHT_LAYERS,
    MAX_LIGHTS,
};
use crate::prop::{Curve2, Input, MAX_PARAMS, Prop};
use crate::quick::{Control, ControlKind, Quick};
use crate::shape::{Aim, MeshSurface, Sampling, Shape};
use glam::{Vec3, Vec4};
use std::f32::consts::{PI, TAU};

/// What a parameter holds, with the range an editor offers (values outside it are allowed,
/// except below an integer's `min`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParamKind {
    /// A number; `min..=max` is the suggested range.
    Float { min: f32, max: f32 },
    /// A whole number; `min` is a hard lower bound, `max` the upper: hard (never more) with
    /// `hard` (lists' lengths, table sizes, counts and indices), else suggested.
    Int { min: u32, max: u32, hard: bool },
    /// On (`1`) or off (`0`).
    Toggle,
    /// One of the names; the value is the index.
    Choice(&'static [&'static str]),
}

/// One editable value of a definition (SFX-023).
#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    /// The path [`set`] takes.
    pub path: String,
    /// The emitter's index, `None` for the effect's own values.
    pub emitter: Option<usize>,
    /// The property it belongs to (`rate`, `color`, `shape`, …; `effect`, `light 0`, …).
    pub group: &'static str,
    /// The path without the emitter (or `effect.`/`light.`) prefix.
    pub label: String,
    pub kind: ParamKind,
    /// The current value as a number (an index for a choice, `0`/`1` for a toggle, `0` for an
    /// unset optional time).
    pub value: f32,
    /// Whether setting it changes which parameters exist (a kind, a list's length).
    pub structural: bool,
    /// A readable name (SFX-032), e.g. `Rate · key 1`.
    pub title: String,
    /// What it is and does (SFX-032).
    pub description: String,
    /// Its unit (`s`, `particles/s`, `linear RGBA`, …); empty for choices.
    pub unit: String,
    /// A typical range (the kind's suggested range); none for toggles and choices.
    pub typical: Option<(f32, f32)>,
    /// The definition's own note on it (a custom channel's description, SFX-033).
    pub note: Option<String>,
}

/// Why [`set`] refused.
#[derive(Debug, Clone, PartialEq)]
pub enum ParamError {
    /// No parameter has this path.
    Unknown(String),
    /// The value does not fit the parameter.
    Invalid { path: String, reason: String },
}

impl std::fmt::Display for ParamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParamError::Unknown(p) => write!(f, "no parameter `{p}`"),
            ParamError::Invalid { path, reason } => write!(f, "`{path}`: {reason}"),
        }
    }
}

impl std::error::Error for ParamError {}

/// One problem [`validate`] found.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidationError {
    pub path: String,
    pub message: String,
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

/// The parameter choices' names.
pub const PROP_KINDS: &[&str] = &["const", "curve", "curve2"];
pub const INPUTS: &[&str] = &[
    "intensity",
    "lod",
    "node_age",
    "particle_age",
    "param0",
    "param1",
    "param2",
    "param3",
    "param4",
    "param5",
    "param6",
    "param7",
    "speed",
    "strip",
];
pub const INTERPS: &[&str] = &[
    "step",
    "linear",
    "ease_in",
    "ease_out",
    "smooth",
    "ease_by_rise",
    "ease_by_fall",
    "hermite",
    "bezier",
];
/// A curve of curves' blend modes (the blending interpolations, SFX-054).
pub const BLEND_INTERPS: &[&str] = &[
    "step",
    "linear",
    "ease_in",
    "ease_out",
    "smooth",
    "ease_by_rise",
    "ease_by_fall",
];
/// The loop modes before the first key and after the last (SFX-052).
pub const LOOPS: &[&str] = &[
    "clamp",
    "repeat",
    "repeat_offset",
    "ping_pong",
    "extrapolate",
];
/// A curve of curves' outer loop modes (SFX-159): the repeating modes that map an outer value
/// back into the outer keys, in the order of [`OUTER_LOOP_MODES`].
pub const OUTER_LOOPS: &[&str] = &["clamp", "repeat", "ping_pong"];
/// The loop modes of [`OUTER_LOOPS`].
pub const OUTER_LOOP_MODES: [Loop; 3] = [Loop::Clamp, Loop::Repeat, Loop::PingPong];
/// A key's tangents: automatic (Catmull-Rom) or stored (SFX-050).
pub const TANGENT_MODES: &[&str] = &["auto", "explicit"];
pub const SHAPES: &[&str] = &["point", "sphere", "cone", "box", "disc", "line", "mesh"];
/// Which way a box's, disc's, line's or mesh's particles head (SFX-088).
pub const AIMS: &[&str] = &["cone", "outward"];
/// How a shape draws its radii and angles (SFX-087).
pub const SAMPLINGS: &[&str] = &["uniform", "linear"];
/// Where a field acts (SFX-094).
pub const BOUNDS: &[&str] = &["everywhere", "sphere", "box"];
pub const FACINGS: &[&str] = &["camera", "velocity", "ribbon", "axis", "perp"];
/// Where an emitter's particles live (SFX-144).
pub const SPACES: &[&str] = &["world", "local"];
/// The frames an emitter's gravity and wind point in (SFX-168).
pub const FIELD_SPACES: &[&str] = &["world", "effect"];
/// How an emitter counts and places its particles (SFX-169).
pub const EMISSIONS: &[&str] = &["carry", "alchemy"];
/// What a ribbon runs through (SFX-184).
pub const STRIPS: &[&str] = &["particles", "trail", "beam"];
/// A ribbon's texture along its band (SFX-185).
pub const RIBBON_UVS: &[&str] = &["profile", "stretch", "tile"];
/// How an emitter's particles move (SFX-180).
pub const MOTIONS: &[&str] = &["stepped", "closed"];
/// What a vector follows (SFX-236): nothing, or one of the instance's target points.
pub const FOLLOWS: &[&str] = &["off", "target0", "target1", "target2", "target3"];

/// Where an emitter's particles are simulated (SFX-146).
pub const SIMULATIONS: &[&str] = &["cpu", "gpu"];
/// How an emitter takes the level of detail (SFX-347).
pub const LOD_MODES: &[&str] = &["scale", "pause"];

/// What a child emitter spawns at (SFX-141): none (an ordinary emitter), or its parent's
/// particles' births, deaths or intervals.
pub const TRIGGERS: &[&str] = &["none", "birth", "death", "every"];
pub const BLENDS: &[&str] = &["add", "premultiplied", "alpha"];
/// The resolutions an emitter's draw renders at (SFX-177).
pub const RESOLUTIONS: &[&str] = &["full", "half", "quarter"];
/// The smallest body radius (SFX-218), units.
pub const MIN_BODY_RADIUS: f32 = 1e-4;

/// Where a self-shadowing emitter's light comes from (SFX-209).
pub const SHADOW_LIGHTS: &[&str] = &["direction", "point"];
/// The events an effect spawn rule follows (SFX-191).
pub const SPAWN_ON: &[&str] = &["birth", "death", "burst"];
/// The most effect spawn rules an emitter has (SFX-191).
pub const MAX_SPAWN_RULES: u32 = 8;

/// The orders an emitter's particles are drawn in (SFX-186).
pub const SORTS: &[&str] = &["off", "back_to_front"];
/// Where a velocity-facing quad sits on its particle (SFX-157).
pub const ANCHORS: &[&str] = &["centre", "tail", "head"];
pub const SPREADS: &[&str] = &[
    "point",
    "axis",
    "particles",
    "emitter",
    "bins",
    "per_particle",
];
pub const LIGHT_SHAPES: &[&str] = &["auto", "cone", "sphere", "disc", "tube"];
pub const BINNINGS: &[&str] = &["equal_count", "equal_length"];
pub const BIN_WEIGHTS: &[&str] = &["sum", "mean"];
/// The groups of the light layers' parameters (`Param::group`), by layer.
pub const LIGHT_GROUPS: [&str; MAX_LIGHT_LAYERS] = [
    "light 0", "light 1", "light 2", "light 3", "light 4", "light 5", "light 6", "light 7",
];
/// A custom field can be listed but not chosen (it needs a function).
pub const FIELDS: &[&str] = &[
    "gravity", "drag", "air", "radial", "vortex", "noise", "jitter", "plane", "kill", "custom",
    "dust", "orbit",
];

/// The longest lists [`set`] makes.
pub const MAX_KEYS: u32 = 64;
pub const MAX_BURSTS: u32 = 64;
pub const MAX_FIELDS: u32 = 16;
/// The most animations an emitter has (SFX-165).
pub const MAX_ANIMATE: u32 = 32;
pub const MAX_CAPACITY: u32 = 1 << 20;

/// The parameters without the emitters' animations and their explanations (SFX-165): what an
/// animation may drive.
pub(crate) fn numbers(def: &EffectDef) -> Vec<Param> {
    let mut copy = def.clone();
    let mut w = Walker::new(Mode::List(Vec::new()));
    w.skip_animate = true;
    walk(&mut copy, &mut w);
    match w.mode {
        Mode::List(list) => list,
        _ => unreachable!(),
    }
}

/// Sets the number at `path` as [`set`] does, without walking the animations (SFX-165: an
/// update's animation sets a shape's or field's number); a refused value leaves it.
pub(crate) fn set_number(def: &mut EffectDef, path: &str, value: f32) {
    let make = |_: f32| value;
    let mut w = Walker::new(Mode::Set {
        path,
        value: &make,
        result: None,
    });
    w.skip_animate = true;
    walk(def, &mut w);
}

/// Every parameter of `def`, in a fixed order: the effect's (`effect.duration`,
/// `effect.prewarm`, `effect.lights`, `effect.light_budget`, `effect.variants`,
/// `effect.preview_height`, then each layer's `lights[i].…`), then each
/// emitter's in definition order (SFX-023, SFX-040).
pub fn params(def: &EffectDef) -> Vec<Param> {
    let mut copy = def.clone();
    let mut w = Walker::new(Mode::List(Vec::new()));
    walk(&mut copy, &mut w);
    match w.mode {
        Mode::List(mut list) => {
            crate::doc::describe(def, &mut list);
            list
        }
        _ => unreachable!(),
    }
}

/// The value of the parameter at `path`: the one [`params`] lists there (the first of that
/// path), read by a walk that lists and explains nothing and goes only under `path` (SFX-348).
pub fn get(def: &EffectDef, path: &str) -> Option<f32> {
    get_in(&mut def.clone(), path)
}

/// Sets the parameter at `path` to `value` (SFX-023): a float as given (non-finite refused; a
/// key's time or a curve of curves' outer key clamped between its neighbours' so the order and
/// the indices stay), an integer rounded and at least its `min` (a list's length at most its
/// `max`), a toggle on for any non-zero value, a choice by its rounded index. Returns whether the
/// parameter list changed shape (a structural parameter). An error changes nothing.
pub fn set(def: &mut EffectDef, path: &str, value: f32) -> Result<bool, ParamError> {
    set_by(def, path, &|_| value)
}

/// [`set`] with the value made from the parameter's current one, `value(current)`, in the one
/// walk (what a control's target does, SFX-066): exactly [`get`] and then [`set`] of
/// `value(current)`; an unknown path is an error and `value` is not called.
pub fn set_by(
    def: &mut EffectDef,
    path: &str,
    value: &dyn Fn(f32) -> f32,
) -> Result<bool, ParamError> {
    let mut copy = def.clone();
    let mut w = Walker::new(Mode::Set {
        path,
        value,
        result: None,
    });
    walk(&mut copy, &mut w);
    let Mode::Set { result, .. } = w.mode else {
        unreachable!()
    };
    match result {
        None => Err(ParamError::Unknown(path.to_string())),
        Some(Err(reason)) => Err(ParamError::Invalid {
            path: path.to_string(),
            reason,
        }),
        Some(Ok(structural)) => {
            drop_dangling(&mut copy);
            // SFX-044: never more lights than the budget.
            let asked = copy.lights_requested();
            if asked > copy.light_budget as usize {
                return Err(ParamError::Invalid {
                    path: path.to_string(),
                    reason: format!(
                        "the light layers would cast {asked} lights, over the budget of {} \
                         (raise effect.light_budget or lower a count)",
                        copy.light_budget
                    ),
                });
            }
            *def = copy;
            Ok(structural)
        }
    }
}

/// What [`set_by`] does after a set: the animations driving a number the definition no longer
/// has are dropped (SFX-165), and the follows of a vector it no longer has (SFX-236).
fn drop_dangling(def: &mut EffectDef) {
    for e in def.emitters.iter_mut().filter(|e| !e.animate.is_empty()) {
        let paths = crate::animate::animatable_paths(e);
        e.animate.retain(|a| paths.contains(&a.path));
    }
    for e in def.emitters.iter_mut().filter(|e| !e.follow.is_empty()) {
        let mut has = e
            .follow
            .iter()
            .map(|f| crate::target::has(e, f.point))
            .collect::<Vec<_>>()
            .into_iter();
        e.follow.retain(|_| has.next().unwrap_or(true));
    }
}

/// Sets each of `sets` in order, each as [`set_by`] does with a refusal skipped: the definition
/// `for (path, value) in sets { let _ = set_by(def, path, value); }` gives, bit for bit, made
/// faster (SFX-348). A float that is not structural is set in place by a walk that goes only
/// under its path, with no copy; the checks [`set_by`] makes after a set run once, as such a
/// set changes nothing they read (which emitters, fields, shapes and lights exist), except
/// before a set of an animation's number, whose index counts what they leave. Any other
/// parameter is set by [`set_by`] itself, the checks made first when an earlier float was set
/// since. A definition over its light budget is set wholly by [`set_by`] (it refuses each).
pub fn set_all<'a>(
    def: &mut EffectDef,
    sets: impl IntoIterator<Item = (&'a str, &'a dyn Fn(f32) -> f32)>,
) {
    let sets = sets.into_iter();
    if def.lights_requested() > def.light_budget as usize {
        for (path, value) in sets {
            let _ = set_by(def, path, value);
        }
        return;
    }
    // Whether a float was set since the checks last ran.
    let mut unchecked = false;
    for (path, value) in sets {
        // An animation's index counts the animations the checks left (set_by ran them after
        // the last set): they run first.
        if unchecked && path.contains(".animate[") {
            drop_dangling(def);
            unchecked = false;
        }
        let mut w = Walker::new(Mode::Set {
            path,
            value,
            result: None,
        });
        w.prune = true;
        w.fast = true;
        walk(def, &mut w);
        if w.slow {
            if unchecked {
                drop_dangling(def);
                unchecked = false;
            }
            let _ = set_by(def, path, value);
        } else if let Mode::Set {
            result: Some(Ok(_)),
            ..
        } = w.mode
        {
            unchecked = true;
        }
    }
    if unchecked {
        drop_dangling(def);
    }
}

/// [`get`] by a walk of `def` itself that goes only under `path` (SFX-348): the same value.
pub(crate) fn get_in(def: &mut EffectDef, path: &str) -> Option<f32> {
    let mut w = Walker::new(Mode::Get { path, found: None });
    w.prune = true;
    walk(def, &mut w);
    match w.mode {
        Mode::Get { found, .. } => found,
        _ => unreachable!(),
    }
}

/// Whether `path` is `base` or lies under it (`base.…` or `base[…`).
fn under(path: &str, base: &str) -> bool {
    path.strip_prefix(base)
        .is_some_and(|r| r.is_empty() || r.starts_with('.') || r.starts_with('['))
}

/// Checks a definition (SFX-024, SFX-044): every number finite, emitter names unique,
/// non-empty, of ASCII letters, digits, `_` and `-` and none of
/// [`crate::structure::RESERVED`] (SFX-103); at most [`MAX_LIGHT_LAYERS`] light
/// layers, each of `1..=MAX_LIGHTS` lights following an emitter that exists, a smoothing not
/// negative, a per-particle `every` of at least 1, a budget in `1..=MAX_LIGHT_BUDGET` the
/// layers fit in; capacities at least 1 and at most [`MAX_CAPACITY`], at most
/// [`MAX_CUSTOM`] custom channels with unique non-empty names, burst repeats positive,
/// a duration, a prewarm and a preview height not negative. (Curves are checked when they are built or read.)
pub fn validate(def: &EffectDef) -> Result<(), Vec<ValidationError>> {
    let mut errors = Vec::new();
    let mut err = |path: String, message: String| errors.push(ValidationError { path, message });
    for p in params(def) {
        if !p.value.is_finite() {
            err(p.path, format!("not a finite number ({})", p.value));
        }
    }
    if let Some(d) = def.duration
        && (d.is_nan() || d < 0.0)
    {
        err("effect.duration".into(), format!("negative duration {d}"));
    }
    // SFX-230 (a NaN is reported above, with every number).
    if def.prewarm < 0.0 {
        err(
            "effect.prewarm".into(),
            format!("negative prewarm {}", def.prewarm),
        );
    }
    if def.lights.len() > MAX_LIGHT_LAYERS {
        err(
            "effect.lights".into(),
            format!(
                "{} light layers, at most {MAX_LIGHT_LAYERS}",
                def.lights.len()
            ),
        );
    }
    if def.light_budget == 0 || def.light_budget > MAX_LIGHT_BUDGET {
        err(
            "effect.light_budget".into(),
            format!("budget {} not in 1..={MAX_LIGHT_BUDGET}", def.light_budget),
        );
    } else if def.lights_requested() > def.light_budget as usize {
        err(
            "effect.light_budget".into(),
            format!(
                "the light layers cast {} lights, over the budget of {}",
                def.lights_requested(),
                def.light_budget
            ),
        );
    }
    // SFX-279 (a NaN is reported above, with every number).
    if def.preview_height < 0.0 {
        err(
            "effect.preview_height".into(),
            format!("negative preview height {}", def.preview_height),
        );
    } else if def.preview_height > crate::effect::MAX_PREVIEW_HEIGHT {
        err(
            "effect.preview_height".into(),
            format!(
                "preview height {} above {}",
                def.preview_height,
                crate::effect::MAX_PREVIEW_HEIGHT
            ),
        );
    }
    // SFX-273: how many variants the instances take.
    if def.variants == 0 || def.variants > crate::quick::MAX_VARIANTS {
        err(
            "effect.variants".into(),
            format!(
                "{} variants, not in 1..={}",
                def.variants,
                crate::quick::MAX_VARIANTS
            ),
        );
    }
    for (i, l) in def.lights.iter().enumerate() {
        let at = format!("lights[{i}]");
        if l.count == 0 || l.count > MAX_LIGHTS {
            err(
                format!("{at}.count"),
                format!("{} lights, not in 1..={MAX_LIGHTS}", l.count),
            );
        }
        if let Some(emitter) = l.spread.emitter()
            && emitter >= def.emitters.len()
        {
            err(
                format!("{at}.spread.emitter"),
                format!("no emitter {emitter} ({} emitters)", def.emitters.len()),
            );
        }
        if l.smoothing.is_nan() || l.smoothing < 0.0 {
            err(
                format!("{at}.smoothing"),
                format!("negative smoothing {}", l.smoothing),
            );
        }
        if let LightSpread::PerParticle { every: 0, .. } = l.spread {
            err(
                format!("{at}.spread.every"),
                "every must be at least 1".into(),
            );
        }
    }
    for (i, e) in def.emitters.iter().enumerate() {
        let at = format!("emitters[{i}]");
        // SFX-342: the shade stack's lists and steps.
        if let Some(sh) = &e.appearance.shade {
            for p in crate::shade::problems(sh, &format!("{}.shade", e.name)) {
                err(p.path, p.message);
            }
        }
        // SFX-103: a name paths can reach (`quick.…` and `control.…` are reserved, SFX-066,
        // SFX-072), not an earlier emitter's.
        if let Some(why) = crate::structure::name_problem(&def.emitters[..i], &e.name, None) {
            err(at.clone(), why);
        }
        if e.capacity == 0 || e.capacity > MAX_CAPACITY {
            err(
                format!("{}.capacity", e.name),
                format!("capacity {} not in 1..={MAX_CAPACITY}", e.capacity),
            );
        }
        // SFX-193: a mesh is not drawn along a ribbon, and its scale is positive.
        if let Some(m) = &e.appearance.mesh {
            if matches!(e.appearance.facing, Facing::Ribbon { .. }) {
                err(
                    format!("{}.mesh", e.name),
                    "mesh particles are not drawn as a ribbon (its facing is ribbon)".into(),
                );
            }
            if !m.scale.cmpgt(Vec3::ZERO).all() {
                err(
                    format!("{}.mesh.scale", e.name),
                    format!("each axis of the scale is above 0 ({})", m.scale),
                );
            }
            // SFX-324: a surface's numbers in their ranges (only a surface reads them).
            if crate::surface::is_surface(m.shape) {
                for (path, message) in m.surface.problems(&format!("{}.mesh.surface", e.name)) {
                    err(path, message);
                }
            }
        }
        if e.custom.len() > MAX_CUSTOM {
            err(
                format!("{}.custom", e.name),
                format!("{} custom channels, at most {MAX_CUSTOM}", e.custom.len()),
            );
        }
        for (c, ch) in e.custom.iter().enumerate() {
            if ch.name.is_empty() || e.custom[..c].iter().any(|o| o.name == ch.name) {
                err(
                    format!("{}.custom[{c}]", e.name),
                    format!("custom channel name `{}` empty or repeated", ch.name),
                );
            }
        }
        if let Some(t) = &e.trigger {
            if t.parent == e.name || !def.emitters.iter().any(|o| o.name == t.parent) {
                err(
                    format!("{}.trigger.parent", e.name),
                    format!(
                        "trigger parent `{}` must be another emitter of the effect",
                        t.parent
                    ),
                );
            }
            if let crate::emitter::TriggerEvent::Every { interval } = t.event
                && (interval.is_nan() || interval <= 0.0)
            {
                err(
                    format!("{}.trigger.interval", e.name),
                    format!("interval {interval} must be positive"),
                );
            }
        }
        if !(0.0..=1.0).contains(&e.response_jitter) {
            err(
                format!("{}.response_jitter", e.name),
                format!("response_jitter {} must be within 0..1", e.response_jitter),
            );
        }
        for (b, burst) in e.bursts.iter().enumerate() {
            if let Some(r) = burst.repeat
                && (r.is_nan() || r <= 0.0)
            {
                err(
                    format!("{}.bursts[{b}].repeat", e.name),
                    format!("repeat {r} must be positive (leave it out for none)"),
                );
            }
            for (name, j) in [
                ("repeat_jitter", burst.repeat_jitter),
                ("count_jitter", burst.count_jitter),
            ] {
                if !(0.0..=1.0).contains(&j) {
                    err(
                        format!("{}.bursts[{b}].{name}", e.name),
                        format!("{name} {j} must be within 0..1"),
                    );
                }
            }
        }
    }
    // SFX-062: the modifiers within their bounds.
    let quicks = std::iter::once(("effect".to_string(), &def.quick))
        .chain(def.emitters.iter().map(|e| (e.name.clone(), &e.quick)));
    for (at, q) in quicks {
        for (name, x, (lo, hi)) in quick_bounds(q) {
            if !(lo..=hi).contains(&x) {
                err(
                    format!("{at}.quick.{name}"),
                    format!("{x} is not in {lo}..={hi}"),
                );
            }
        }
    }
    // SFX-066: the controls: names, ranges, values and targets.
    let list = params(def);
    for (i, c) in def.controls.iter().enumerate() {
        let at = format!("controls[{i}]");
        if c.name.is_empty()
            || !c
                .name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            err(
                at.clone(),
                format!(
                    "a control's name is ASCII letters, digits and _, not `{}`",
                    c.name
                ),
            );
        }
        if def.controls[..i].iter().any(|o| o.name == c.name) {
            err(at.clone(), format!("a second control named `{}`", c.name));
        }
        match c.kind {
            ControlKind::Slider {
                min,
                max,
                default,
                value,
            } => {
                if !(min.is_finite() && max.is_finite() && min < max) {
                    err(
                        at.clone(),
                        format!("range {min}..{max} is not finite and rising"),
                    );
                } else {
                    for (what, x) in [("default", default), ("value", value)] {
                        if !(min..=max).contains(&x) {
                            err(at.clone(), format!("{what} {x} is not in {min}..={max}"));
                        }
                    }
                }
                // SFX-272: a whole slider's numbers are whole.
                if c.whole {
                    for (what, x) in [
                        ("min", min),
                        ("max", max),
                        ("default", default),
                        ("value", value),
                    ] {
                        if x.fract() != 0.0 {
                            err(
                                at.clone(),
                                format!("a whole slider's {what} {x} is not a whole number"),
                            );
                        }
                    }
                }
            }
            ControlKind::Color { default, value } => {
                if !(default.is_finite() && value.is_finite()) {
                    err(at.clone(), "a colour must be finite".into());
                }
                if c.whole {
                    err(at.clone(), "a colour control cannot be whole".into());
                }
            }
        }
        // SFX-273: a spread of the control's kind, finite, not negative, within its bounds.
        let v = c.vary;
        let vat = format!("{at}.vary");
        let bad = |x: f32| !(x.is_finite() && x >= 0.0);
        if bad(v.amount) || bad(v.hue) || bad(v.saturation) {
            err(vat.clone(), "a spread is finite and not negative".into());
        }
        match c.kind {
            ControlKind::Slider { min, max, .. } => {
                if v.hue != 0.0 || v.saturation != 0.0 {
                    err(
                        vat.clone(),
                        "a slider varies by `amount`, not by `hue` or `saturation`".into(),
                    );
                }
                if v.amount > max - min {
                    err(
                        vat.clone(),
                        format!("amount {} is wider than the range {min}..{max}", v.amount),
                    );
                }
            }
            ControlKind::Color { .. } => {
                if v.amount != 0.0 {
                    err(
                        vat.clone(),
                        "a colour varies by `hue` and `saturation`, not by `amount`".into(),
                    );
                }
                if v.hue > 180.0 {
                    err(vat.clone(), format!("hue {} is above 180 degrees", v.hue));
                }
                if v.saturation > 1.0 {
                    err(
                        vat.clone(),
                        format!("saturation {} is above 1", v.saturation),
                    );
                }
            }
        }
        if c.targets.is_empty() {
            err(at.clone(), "a control moves at least one target".into());
        }
        for (k, t) in c.targets.iter().enumerate() {
            let tat = format!("{at}.targets[{k}]");
            if !(t.scale.is_finite() && t.offset.is_finite()) {
                err(tat.clone(), "scale and offset must be finite".into());
            }
            let float = |path: &str| {
                list.iter().any(|p| {
                    p.path == path
                        && matches!(p.kind, ParamKind::Float { .. })
                        && !p.structural
                        && !p.path.starts_with("control.")
                })
            };
            // SFX-271: a whole-number parameter without a hard maximum (no index, table size,
            // light count or budget), and not a capacity (the pool's size).
            let whole = |path: &str| {
                list.iter().any(|p| {
                    p.path == path
                        && matches!(p.kind, ParamKind::Int { hard: false, .. })
                        && !p.structural
                        && !(p.emitter.is_some() && p.label == "capacity")
                })
            };
            let ok = match c.kind {
                ControlKind::Slider { .. } => float(&t.path) || whole(&t.path),
                ControlKind::Color { .. } => {
                    t.path.ends_with(".quick.color")
                        && ["r", "g", "b"]
                            .iter()
                            .all(|comp| float(&format!("{}.{comp}", t.path)))
                }
            };
            if !ok {
                let why = match c.kind {
                    ControlKind::Slider { .. } => format!(
                        "`{}` is not a float or whole-number parameter (see params; controls, \
                         lists' lengths, capacities, indices and light counts cannot be \
                         targets)",
                        t.path
                    ),
                    ControlKind::Color { .. } => format!(
                        "`{}` is not a modifier colour (`effect.quick.color` or \
                         `<emitter>.quick.color`)",
                        t.path
                    ),
                };
                err(tat, why);
            }
        }
    }
    // SFX-165: an animation drives a number of its emitter's shape or fields.
    for e in &def.emitters {
        for (i, a) in e.animate.iter().enumerate() {
            if !crate::animate::animatable(e, &a.path) {
                err(
                    format!("{}.animate[{i}].path", e.name),
                    format!(
                        "`{}` is not a number of the emitter's shape or fields (animatable: {})",
                        a.path,
                        crate::animate::animatable_paths(e).join(", ")
                    ),
                );
            }
        }
    }
    // SFX-236: a follow names a vector its emitter has and a target an instance has, once.
    for e in &def.emitters {
        for (k, why) in crate::target::problems(e) {
            err(format!("{}.follow[{k}]", e.name), why);
        }
    }
    // SFX-054: a curve of curves blends with a blending mode; SFX-159: its outer value loops
    // only by a mode that maps it back into the outer keys.
    let mut copy = def.clone();
    for entry in props_mut(&mut copy) {
        let modes = match entry.prop {
            PropMut::Scalar(Prop::Curve2 { curves, .. }) => {
                Some((curves.blend(), curves.outer_loops()))
            }
            PropMut::Vec3(Prop::Curve2 { curves, .. }) => {
                Some((curves.blend(), curves.outer_loops()))
            }
            PropMut::Vec4(Prop::Curve2 { curves, .. }) => {
                Some((curves.blend(), curves.outer_loops()))
            }
            _ => None,
        };
        let Some((b, (before, after))) = modes else {
            continue;
        };
        if !b.is_blending() {
            err(
                format!("{}.blend", entry.path),
                format!("a curve of curves cannot blend by {b:?} (a blending mode only)"),
            );
        }
        for (name, mode) in [("outer_before", before), ("outer_after", after)] {
            if !OUTER_LOOP_MODES.contains(&mode) {
                err(
                    format!("{}.{name}", entry.path),
                    format!(
                        "a curve of curves' outer value cannot loop by {mode:?} (clamp, repeat \
                         or ping_pong)"
                    ),
                );
            }
        }
    }
    // SFX-076: a built-in look's numbers by its own names.
    errors.extend(crate::look::check_params(def));
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// Each modifier's name, value and hard bounds (SFX-062).
fn quick_bounds(q: &Quick) -> [(&'static str, f32, (f32, f32)); 13] {
    use crate::quick::bounds::*;
    [
        ("color.r", q.color.x, COLOR),
        ("color.g", q.color.y, COLOR),
        ("color.b", q.color.z, COLOR),
        ("color_strength", q.color_strength, STRENGTH),
        ("hue", q.hue, HUE),
        ("saturation", q.saturation, SATURATION),
        ("brightness", q.brightness, FACTOR),
        ("size", q.size, FACTOR),
        ("length", q.length, FACTOR),
        ("length_lifetime", q.length_lifetime, SHARE),
        ("density", q.density, FACTOR),
        ("lifetime", q.lifetime, FACTOR),
        ("light", q.light, FACTOR),
    ]
}

enum Mode<'p> {
    List(Vec<Param>),
    /// Reads the first value at `path`.
    Get {
        path: &'p str,
        found: Option<f32>,
    },
    /// Sets the value at `path` to `value(its current value)`.
    Set {
        path: &'p str,
        value: &'p dyn Fn(f32) -> f32,
        result: Option<Result<bool, String>>,
    },
}

struct Walker<'p> {
    mode: Mode<'p>,
    /// Leaves the emitters' animations out (SFX-165: the numbers an animation may drive are
    /// listed, and set each update, without them).
    skip_animate: bool,
    emitter: Option<usize>,
    /// The path prefix the labels drop (`core.`, `effect.`, `light.`).
    prefix: String,
    group: &'static str,
    /// Leaves the properties' inputs out of the list (a shade stack's ramp, SFX-342: its inputs
    /// have one value; `get` and `set` still reach them).
    fixed_inputs: bool,
    /// A read or set goes only under its path ([`Walker::enters`], SFX-348).
    prune: bool,
    /// A set takes only a float that is not structural; another target is left, and `slow`
    /// says so ([`set_all`], SFX-348).
    fast: bool,
    slow: bool,
}

impl<'p> Walker<'p> {
    fn new(mode: Mode<'p>) -> Self {
        Walker {
            mode,
            skip_animate: false,
            emitter: None,
            prefix: String::new(),
            group: "effect",
            fixed_inputs: false,
            prune: false,
            fast: false,
            slow: false,
        }
    }

    /// Whether the walk is a pruned read or set of a path under `name.section`: then nothing
    /// else of `name` need be walked (SFX-348).
    fn only_in(&self, name: &str, section: &str) -> bool {
        self.prune
            && match &self.mode {
                Mode::List(_) => false,
                Mode::Get { path, .. } | Mode::Set { path, .. } => path
                    .strip_prefix(name)
                    .and_then(|r| r.strip_prefix('.'))
                    .is_some_and(|r| under(r, section)),
            }
    }

    /// Whether the walk goes under `name.section` for one of `sections` ([`Walker::enters`]
    /// without making the path).
    fn enters_in(&self, name: &str, sections: &[&str]) -> bool {
        !self.prune
            || match &self.mode {
                Mode::List(_) => true,
                Mode::Get { path, .. } | Mode::Set { path, .. } => path
                    .strip_prefix(name)
                    .and_then(|r| r.strip_prefix('.'))
                    .is_some_and(|r| sections.iter().any(|s| under(r, s))),
            }
    }

    /// Whether the walk goes under `base` (every path it holds is `base` or under it): always,
    /// except for a pruned read or set of a path elsewhere (SFX-348). A part it leaves is as a
    /// walk would leave it: a walk changes only what it reads or sets.
    fn enters(&self, base: &str) -> bool {
        if !self.prune {
            return true;
        }
        match &self.mode {
            Mode::List(_) => true,
            Mode::Get { path, .. } | Mode::Set { path, .. } => under(path, base),
        }
    }

    /// Lists the parameter, or returns the value to set when it is the target.
    fn hit(&mut self, path: String, kind: ParamKind, value: f32, structural: bool) -> Option<f32> {
        match &mut self.mode {
            Mode::List(list) => {
                let label = path.strip_prefix(&self.prefix).unwrap_or(&path).to_string();
                list.push(Param {
                    path,
                    emitter: self.emitter,
                    group: self.group,
                    label,
                    kind,
                    value,
                    structural,
                    title: String::new(),
                    description: String::new(),
                    unit: String::new(),
                    typical: None,
                    note: None,
                });
                None
            }
            Mode::Get {
                path: target,
                found,
            } => {
                if found.is_none() && *target == path {
                    *found = Some(value);
                }
                None
            }
            Mode::Set {
                path: target,
                value: make,
                result,
            } => {
                if result.is_some() || self.slow || *target != path {
                    return None;
                }
                if self.fast && (structural || !matches!(kind, ParamKind::Float { .. })) {
                    self.slow = true;
                    return None;
                }
                let v = make(value);
                // SFX-023, SFX-271: a non-finite float or integer is refused.
                if matches!(kind, ParamKind::Float { .. } | ParamKind::Int { .. }) && !v.is_finite()
                {
                    *result = Some(Err(format!("not a finite number ({v})")));
                    return None;
                }
                *result = Some(Ok(structural));
                Some(v)
            }
        }
    }

    /// Whether the walk sets a value (then edited curves rebuild their tables).
    fn setting(&self) -> bool {
        matches!(self.mode, Mode::Set { .. })
    }

    /// Whether the walk sets the value at `path`.
    fn targets(&self, path: &str) -> bool {
        matches!(&self.mode, Mode::Set { path: target, .. } if *target == path)
    }

    fn fail(&mut self, reason: String) {
        if let Mode::Set { result, .. } = &mut self.mode {
            *result = Some(Err(reason));
        }
    }

    fn float(&mut self, path: String, (min, max): (f32, f32), x: &mut f32) {
        if let Some(v) = self.hit(path, ParamKind::Float { min, max }, *x, false) {
            *x = v;
        }
    }

    /// A float refused outside `hard` (SFX-062); whether it was set.
    fn bounded(
        &mut self,
        path: String,
        typical: (f32, f32),
        hard: (f32, f32),
        x: &mut f32,
    ) -> bool {
        let Some(v) = self.hit(
            path,
            ParamKind::Float {
                min: typical.0,
                max: typical.1,
            },
            *x,
            false,
        ) else {
            return false;
        };
        if v < hard.0 || v > hard.1 {
            self.fail(format!("{v} is not in {}..={}", hard.0, hard.1));
            return false;
        }
        *x = v;
        true
    }

    /// An integer; with `hard_max` the maximum is enforced.
    fn int(&mut self, path: String, min: u32, max: u32, hard_max: bool, x: &mut u32) -> bool {
        let kind = ParamKind::Int {
            min,
            max,
            hard: hard_max,
        };
        match self.hit(path, kind, *x as f32, false) {
            Some(v) => {
                let n = int_of(v, min, if hard_max { max } else { u32::MAX });
                *x = n;
                true
            }
            None => false,
        }
    }

    /// A list's length: the new length when it is the target.
    fn len(&mut self, path: String, min: u32, max: u32, len: usize) -> Option<usize> {
        let kind = ParamKind::Int {
            min,
            max,
            hard: true,
        };
        self.hit(path, kind, len as f32, true)
            .map(|v| int_of(v, min, max) as usize)
    }

    fn toggle(&mut self, path: String, structural: bool, x: &mut bool) -> bool {
        match self.hit(path, ParamKind::Toggle, f32::from(u8::from(*x)), structural) {
            Some(v) => {
                *x = v != 0.0;
                true
            }
            None => false,
        }
    }

    /// A choice: the new index when it is the target and valid.
    fn choice(
        &mut self,
        path: String,
        names: &'static [&'static str],
        current: usize,
        structural: bool,
    ) -> Option<usize> {
        let v = self.hit(path, ParamKind::Choice(names), current as f32, structural)?;
        let i = v.round();
        if i >= 0.0 && (i as usize) < names.len() {
            Some(i as usize)
        } else {
            self.fail(format!("no choice {v} (0..{})", names.len()));
            None
        }
    }
}

fn int_of(v: f32, min: u32, max: u32) -> u32 {
    if v.is_nan() {
        return min;
    }
    (v.round().max(0.0).min(u32::MAX as f32) as u32).clamp(min, max)
}

/// A value a property holds, by component.
trait Value: Lerp {
    const NAMES: &'static [&'static str];
    fn comp(&mut self, i: usize) -> &mut f32;
}

impl Value for f32 {
    const NAMES: &'static [&'static str] = &[""];
    fn comp(&mut self, _: usize) -> &mut f32 {
        self
    }
}

impl Value for Vec3 {
    const NAMES: &'static [&'static str] = &["x", "y", "z"];
    fn comp(&mut self, i: usize) -> &mut f32 {
        &mut self[i]
    }
}

impl Value for Vec4 {
    const NAMES: &'static [&'static str] = &["r", "g", "b", "a"];
    fn comp(&mut self, i: usize) -> &mut f32 {
        &mut self[i]
    }
}

fn sub(base: &str, name: &str) -> String {
    if name.is_empty() {
        base.to_string()
    } else {
        format!("{base}.{name}")
    }
}

fn value<T: Value>(w: &mut Walker, base: &str, v: &mut T, ranges: &[(f32, f32)]) {
    for (i, name) in T::NAMES.iter().enumerate() {
        let range = ranges[i.min(ranges.len() - 1)];
        w.float(sub(base, name), range, v.comp(i));
    }
}

/// An input's index in [`INPUTS`].
pub fn input_index(input: Input) -> usize {
    match input {
        Input::Intensity => 0,
        Input::Lod => 1,
        Input::NodeAge => 2,
        Input::ParticleAgeNorm => 3,
        Input::Param(k) => 4 + (k as usize).min(MAX_PARAMS - 1),
        Input::Speed => 4 + MAX_PARAMS,
        Input::Strip => 5 + MAX_PARAMS,
    }
}

fn input_of(i: usize) -> Input {
    match i {
        0 => Input::Intensity,
        1 => Input::Lod,
        2 => Input::NodeAge,
        3 => Input::ParticleAgeNorm,
        k if k >= 5 + MAX_PARAMS => Input::Strip,
        k if k >= 4 + MAX_PARAMS => Input::Speed,
        k => Input::Param((k - 4) as u8),
    }
}

/// The suggested range of an input's values.
pub fn input_range(input: Input) -> (f32, f32) {
    match input {
        Input::NodeAge => (0.0, 10.0),
        _ => (0.0, 1.0),
    }
}

fn input(w: &mut Walker, path: String, x: &mut Input) {
    if w.fixed_inputs && matches!(w.mode, Mode::List(_)) {
        return;
    }
    if let Some(i) = w.choice(path, INPUTS, input_index(*x), false) {
        *x = input_of(i);
    }
}

/// An interpolation's index in [`INTERPS`] (and [`Interp::ALL`]).
pub fn interp_index(i: Interp) -> usize {
    Interp::ALL.iter().position(|x| *x == i).unwrap_or(1)
}

/// An outer loop mode's index in [`OUTER_LOOPS`] (`0`, clamp, for a mode it does not offer).
pub fn outer_loop_index(l: Loop) -> usize {
    OUTER_LOOP_MODES.iter().position(|x| *x == l).unwrap_or(0)
}

/// A loop mode's index in [`LOOPS`] (and [`Loop::ALL`]).
pub fn loop_index(l: Loop) -> usize {
    Loop::ALL.iter().position(|x| *x == l).unwrap_or(0)
}

/// A property's kind changed (SFX-023): a constant becomes a curve of two equal keys over
/// `default_input` (`0` and the input range's end) and a curve of curves of two equal curves
/// (outer `Intensity` at `0` and `1`); a curve becomes the constant of its first key or the curve
/// of curves of two copies; a curve of curves becomes its first inner curve or that curve's
/// first key.
fn convert<T: Value>(p: &mut Prop<T>, kind: usize, default_input: Input) {
    let first = |p: &Prop<T>| -> T {
        match p {
            Prop::Const(v) => *v,
            Prop::Curve { curve, .. } => curve.keys()[0].value,
            Prop::Curve2 { curves, .. } => curves.curves()[0].1.keys()[0].value,
        }
    };
    let as_curve = |p: &Prop<T>| -> (Input, Curve<T>) {
        match p {
            Prop::Const(v) => {
                let end = input_range(default_input).1;
                (default_input, Curve::linear(&[(0.0, *v), (end, *v)]))
            }
            Prop::Curve { input, curve } => (*input, curve.clone()),
            Prop::Curve2 { inner, curves, .. } => (*inner, curves.curves()[0].1.clone()),
        }
    };
    *p = match (kind, &*p) {
        (0, _) => Prop::Const(first(p)),
        (1, Prop::Curve { .. }) | (2, Prop::Curve2 { .. }) => return,
        (1, _) => {
            let (input, curve) = as_curve(p);
            Prop::Curve { input, curve }
        }
        _ => {
            let (inner, curve) = as_curve(p);
            let outer = if inner == Input::Intensity {
                Input::NodeAge
            } else {
                Input::Intensity
            };
            let end = input_range(outer).1;
            Prop::Curve2 {
                outer,
                inner,
                curves: Curve2::new(vec![(0.0, curve.clone()), (end, curve)]),
            }
        }
    };
}

fn prop<T: Value>(
    w: &mut Walker,
    base: &str,
    p: &mut Prop<T>,
    ranges: &[(f32, f32)],
    default_input: Input,
) {
    if !w.enters(base) {
        return;
    }
    let kind = match p {
        Prop::Const(_) => 0,
        Prop::Curve { .. } => 1,
        Prop::Curve2 { .. } => 2,
    };
    if let Some(k) = w.choice(format!("{base}.kind"), PROP_KINDS, kind, true) {
        convert(p, k, default_input);
    }
    match p {
        Prop::Const(v) => value(w, base, v, ranges),
        Prop::Curve { input: i, curve } => {
            input(w, format!("{base}.input"), i);
            keys(w, base, curve, ranges, *i);
        }
        Prop::Curve2 {
            outer,
            inner,
            curves,
        } => {
            input(w, format!("{base}.outer"), outer);
            input(w, format!("{base}.inner"), inner);
            // SFX-054: how the inner curves blend.
            let blend = interp_index(curves.blend()).min(BLEND_INTERPS.len() - 1);
            if let Some(b) = w.choice(format!("{base}.blend"), BLEND_INTERPS, blend, false) {
                curves.set_blend(Interp::BLENDING[b]);
            }
            // SFX-159: the outer value's loops.
            let (before, after) = curves.outer_loops();
            for (side, name, mode) in [
                (crate::curve::LoopSide::Before, "outer_before", before),
                (crate::curve::LoopSide::After, "outer_after", after),
            ] {
                let current = outer_loop_index(mode);
                if let Some(m) = w.choice(format!("{base}.{name}"), OUTER_LOOPS, current, false) {
                    curves.set_outer_loop(side, OUTER_LOOP_MODES[m]);
                }
            }
            let (outer, inner) = (*outer, *inner);
            let list = curves.curves_mut();
            if let Some(n) = w.len(format!("{base}.curves"), 1, MAX_KEYS, list.len()) {
                resize_curves(list, n, outer);
            }
            for j in 0..list.len() {
                let at = format!("{base}.curves[{j}]");
                let lo = if j > 0 { list[j - 1].0 } else { f32::MIN };
                let hi = list.get(j + 1).map_or(f32::MAX, |c| c.0);
                let mut k = list[j].0;
                w.float(format!("{at}.at"), input_range(outer), &mut k);
                list[j].0 = k.clamp(lo, hi);
                keys(w, &at, &mut list[j].1, ranges, inner);
            }
        }
    }
}

/// More inner curves: a copy of the one before the last at the middle of the last two outer
/// keys (a copy of the only one at its key plus the range's length); fewer: the last ones go.
fn resize_curves<T: Value>(list: &mut Vec<(f32, Curve<T>)>, n: usize, outer: Input) {
    while list.len() > n {
        list.pop();
    }
    while list.len() < n {
        let len = list.len();
        if len >= 2 {
            let (a, b) = (list[len - 2].0, list[len - 1].0);
            let copy = list[len - 2].1.clone();
            list.insert(len - 1, ((a + b) * 0.5, copy));
        } else {
            let (lo, hi) = input_range(outer);
            let copy = list[0].1.clone();
            list.push((list[0].0 + (hi - lo), copy));
        }
    }
}

fn keys<T: Value>(
    w: &mut Walker,
    base: &str,
    curve: &mut Curve<T>,
    ranges: &[(f32, f32)],
    input: Input,
) {
    // SFX-052, SFX-055: the loop modes and the sampling table.
    for (side, name) in [
        (crate::curve::LoopSide::Before, "before"),
        (crate::curve::LoopSide::After, "after"),
    ] {
        let current = loop_index(curve.loop_mode(side));
        if let Some(m) = w.choice(format!("{base}.{name}"), LOOPS, current, false) {
            curve.set_loop(side, Loop::ALL[m]);
        }
    }
    let mut bake = curve.bake();
    if w.int(
        format!("{base}.bake"),
        0,
        crate::curve::MAX_BAKE,
        true,
        &mut bake,
    ) {
        // A table of one sample would be kept and do nothing (SFX-055).
        if bake == 1 {
            w.fail("a table takes 2 samples or more (0: none)".into());
        } else {
            curve.set_bake(bake);
        }
    }
    if let Some(n) = w.len(format!("{base}.keys"), 1, MAX_KEYS, curve.keys().len()) {
        resize_keys(curve, n, input);
    }
    let len = curve.keys().len();
    for i in 0..len {
        let at = format!("{base}.keys[{i}]");
        // The tangents as they act, for a key whose automatic ones become explicit.
        let acting = curve.tangents(i);
        let keys = curve.keys_mut();
        let lo = if i > 0 { keys[i - 1].t } else { f32::MIN };
        let hi = keys.get(i + 1).map_or(f32::MAX, |k| k.t);
        let mut t = keys[i].t;
        w.float(format!("{at}.t"), input_range(input), &mut t);
        keys[i].t = t.clamp(lo, hi);
        value(w, &format!("{at}.value"), &mut keys[i].value, ranges);
        if let Some(k) = w.choice(
            format!("{at}.interp"),
            INTERPS,
            interp_index(keys[i].interp),
            false,
        ) {
            keys[i].interp = Interp::ALL[k];
        }
        // SFX-050, SFX-051: automatic or explicit tangents, and the explicit ones' values.
        let mode = usize::from(keys[i].tangents.is_some());
        if let Some(m) = w.choice(format!("{at}.tangents"), TANGENT_MODES, mode, true) {
            keys[i].tangents = (m == 1).then_some(keys[i].tangents.unwrap_or(acting));
        }
        if let Some(tan) = keys[i].tangents.as_mut() {
            let slopes = slope_ranges(ranges);
            value(w, &format!("{at}.in_slope"), &mut tan.in_slope, &slopes);
            value(w, &format!("{at}.out_slope"), &mut tan.out_slope, &slopes);
            w.float(format!("{at}.in_weight"), (0.0, 1.0), &mut tan.in_weight);
            w.float(format!("{at}.out_weight"), (0.0, 1.0), &mut tan.out_weight);
            tan.in_weight = tan.in_weight.clamp(0.0, 1.0);
            tan.out_weight = tan.out_weight.clamp(0.0, 1.0);
        }
    }
    if w.setting() {
        curve.rebake();
    }
}

/// The suggested range of a slope: the value range's width per unit, both ways.
fn slope_ranges(ranges: &[(f32, f32)]) -> Vec<(f32, f32)> {
    ranges
        .iter()
        .map(|(lo, hi)| {
            let w = (hi - lo).abs().max(1.0) * 4.0;
            (-w, w)
        })
        .collect()
}

/// More keys: one at the middle of the last segment with the curve's value there and the
/// segment's interpolation (after a single key: one at the input range's end, or one range
/// further, with its value); fewer: the last keys go.
fn resize_keys<T: Value>(curve: &mut Curve<T>, n: usize, input: Input) {
    while curve.keys().len() > n {
        curve.keys_mut().pop();
    }
    while curve.keys().len() < n {
        let len = curve.keys().len();
        if len >= 2 {
            let (a, b) = (curve.keys()[len - 2], curve.keys()[len - 1]);
            let t = (a.t + b.t) * 0.5;
            let v = curve.eval_direct(t);
            curve.keys_mut().insert(len - 1, Key::with(t, v, a.interp));
        } else {
            let k = curve.keys()[0];
            let (lo, hi) = input_range(input);
            let t = if k.t < hi { hi } else { k.t + (hi - lo) };
            curve.keys_mut().push(Key::with(t, k.value, k.interp));
        }
    }
}

fn opt_time(w: &mut Walker, path: String, range: (f32, f32), x: &mut Option<f32>) {
    let mut v = x.unwrap_or(0.0);
    if w.hit(
        path,
        ParamKind::Float {
            min: range.0,
            max: range.1,
        },
        v,
        false,
    )
    .inspect(|n| v = *n)
    .is_some()
    {
        *x = (v > 0.0).then_some(v);
    }
}

const COLOR: &[(f32, f32)] = &[(0.0, 8.0), (0.0, 8.0), (0.0, 8.0), (0.0, 1.0)];

fn walk(def: &mut EffectDef, w: &mut Walker) {
    w.emitter = None;
    w.prefix = "effect.".into();
    w.group = "effect";
    if w.enters("effect") {
        effect_numbers(def, w);
    }
    w.group = "controls";
    if w.enters("control") {
        for c in def.controls.iter_mut() {
            control(w, c);
        }
    }
    let emitters = def.emitters.len();
    if w.enters("lights") {
        for (i, light) in def.lights.iter_mut().enumerate() {
            w.prefix = format!("lights[{i}].");
            w.group = LIGHT_GROUPS[i.min(MAX_LIGHT_LAYERS - 1)];
            light_layer(w, &format!("lights[{i}]"), light, emitters);
        }
    }
    emitters_walk(def, w);
}

/// The effect's own numbers (each `effect.…`) and modifiers, in [`walk`]'s order.
fn effect_numbers(def: &mut EffectDef, w: &mut Walker) {
    opt_time(w, "effect.duration".into(), (0.0, 10.0), &mut def.duration);
    // SFX-230: the seconds already played at the start.
    w.bounded(
        "effect.prewarm".into(),
        (0.0, 10.0),
        (0.0, f32::MAX),
        &mut def.prewarm,
    );
    // SFX-040, SFX-044: the light layers and the budget.
    if let Some(n) = w.len(
        "effect.lights".into(),
        0,
        MAX_LIGHT_LAYERS as u32,
        def.lights.len(),
    ) {
        def.lights.truncate(n);
        while def.lights.len() < n {
            def.lights.push(LightDef::default());
        }
    }
    w.int(
        "effect.light_budget".into(),
        1,
        MAX_LIGHT_BUDGET,
        true,
        &mut def.light_budget,
    );
    // SFX-273: how many rolls of the controls' spreads the instances take.
    w.int(
        "effect.variants".into(),
        1,
        crate::quick::MAX_VARIANTS,
        true,
        &mut def.variants,
    );
    // SFX-279: how high above the floor a preview shows the origin (no particle reads it).
    w.bounded(
        "effect.preview_height".into(),
        (0.0, 10.0),
        (0.0, crate::effect::MAX_PREVIEW_HEIGHT),
        &mut def.preview_height,
    );
    // SFX-327: which version of its family it is (no particle reads it).
    if let Some(k) = w.choice(
        "effect.style".into(),
        crate::family::STYLES,
        def.style.index(),
        false,
    ) {
        def.style = crate::family::STYLE_LIST[k];
    }
    // SFX-062: the effect-wide modifiers (SFX-066: the named controls come next, in `walk`).
    w.group = "quick";
    quick(w, "effect", &mut def.quick);
}

/// Each emitter's parameters, in [`walk`]'s order.
fn emitters_walk(def: &mut EffectDef, w: &mut Walker) {
    // The names a trigger picks its parent from, when an emitter is walked whole.
    let names: Vec<String> = if def
        .emitters
        .iter()
        .any(|e| w.enters(&e.name) && !w.only_in(&e.name, "quick"))
    {
        def.emitters.iter().map(|e| e.name.clone()).collect()
    } else {
        Vec::new()
    };
    for (i, e) in def.emitters.iter_mut().enumerate() {
        if !w.enters(&e.name) {
            continue;
        }
        w.emitter = Some(i);
        let name = e.name.clone();
        w.prefix = format!("{name}.");
        // SFX-348: a read or set of its modifiers goes to them alone (nothing else is under
        // `name.quick`).
        if w.only_in(&name, "quick") {
            w.group = "quick";
            quick(w, &name, &mut e.quick);
            continue;
        }
        emitter(w, &name, e);
        trigger(w, &name, e, &names);
        // SFX-189: the events it reports.
        w.group = "events";
        w.toggle(format!("{name}.events.birth"), false, &mut e.events.birth);
        w.toggle(format!("{name}.events.death"), false, &mut e.events.death);
        w.toggle(format!("{name}.events.burst"), false, &mut e.events.burst);
        // SFX-191: the effects spawned at its events.
        w.group = "spawn_effects";
        if let Some(len) = w.len(
            format!("{name}.spawn_effects"),
            0,
            MAX_SPAWN_RULES,
            e.spawn_effects.len(),
        ) {
            e.spawn_effects
                .resize(len, crate::emitter::EffectSpawn::default());
        }
        for (i, rule) in e.spawn_effects.iter_mut().enumerate() {
            use crate::emitter::SpawnOn;
            let on = match rule.on {
                SpawnOn::Birth => 0,
                SpawnOn::Death => 1,
                SpawnOn::Burst => 2,
            };
            if let Some(k) = w.choice(format!("{name}.spawn_effects[{i}].on"), SPAWN_ON, on, false)
            {
                rule.on = [SpawnOn::Birth, SpawnOn::Death, SpawnOn::Burst][k];
            }
            w.int(
                format!("{name}.spawn_effects[{i}].every"),
                1,
                1000,
                false,
                &mut rule.every,
            );
            w.int(
                format!("{name}.spawn_effects[{i}].limit"),
                0,
                64,
                false,
                &mut rule.limit,
            );
        }
    }
}

/// A child emitter's trigger (SFX-141): `trigger` (none, birth, death, every), and with one its
/// parent by index among `names`, its count and an interval's length.
fn trigger(w: &mut Walker, n: &str, e: &mut EmitterDef, names: &[String]) {
    use crate::emitter::{Trigger, TriggerEvent};
    w.group = "trigger";
    let kind = match e.trigger.as_ref().map(|t| t.event) {
        None => 0,
        Some(TriggerEvent::Birth) => 1,
        Some(TriggerEvent::Death) => 2,
        Some(TriggerEvent::Every { .. }) => 3,
    };
    if let Some(k) = w.choice(format!("{n}.trigger"), TRIGGERS, kind, true)
        && k != kind
    {
        let event = match k {
            1 => Some(TriggerEvent::Birth),
            2 => Some(TriggerEvent::Death),
            3 => Some(TriggerEvent::Every { interval: 0.1 }),
            _ => None,
        };
        e.trigger = event.map(|event| match e.trigger.take() {
            Some(t) => Trigger { event, ..t },
            // The first other emitter as the parent.
            None => Trigger {
                parent: names.iter().find(|m| *m != n).cloned().unwrap_or_default(),
                event,
                count: 1,
                every: 1,
            },
        });
    }
    let Some(t) = e.trigger.as_mut() else {
        return;
    };
    let max = names.len().saturating_sub(1) as u32;
    let mut parent = names.iter().position(|m| *m == t.parent).unwrap_or(0) as u32;
    if w.int(format!("{n}.trigger.parent"), 0, max, true, &mut parent)
        && let Some(m) = names.get(parent as usize)
    {
        t.parent = m.clone();
    }
    w.int(format!("{n}.trigger.count"), 0, 16, false, &mut t.count);
    // SFX-270: every Nth event.
    w.int(format!("{n}.trigger.every"), 1, 16, false, &mut t.every);
    if let TriggerEvent::Every { interval } = &mut t.event {
        w.float(format!("{n}.trigger.interval"), (0.01, 1.0), interval);
    }
}

/// One light layer's parameters (SFX-031, SFX-040..SFX-045) under `at` (`lights[i]`).
fn light_layer(w: &mut Walker, at: &str, light: &mut LightDef, emitters: usize) {
    if !w.enters(at) {
        return;
    }
    value(
        w,
        &format!("{at}.offset"),
        &mut light.offset,
        &[(-5.0, 5.0)],
    );
    prop(
        w,
        &format!("{at}.color"),
        &mut light.color,
        &[(0.0, 4.0)],
        Input::Intensity,
    );
    prop(
        w,
        &format!("{at}.intensity"),
        &mut light.intensity,
        &[(0.0, 1_000_000.0)],
        Input::Intensity,
    );
    prop(
        w,
        &format!("{at}.range"),
        &mut light.range,
        &[(0.0, 50.0)],
        Input::Intensity,
    );
    prop(
        w,
        &format!("{at}.radius"),
        &mut light.radius,
        &[(0.0, 2.0)],
        Input::Intensity,
    );
    // SFX-031: how many lights and where.
    w.int(format!("{at}.count"), 1, MAX_LIGHTS, true, &mut light.count);
    w.float(format!("{at}.smoothing"), (0.0, 0.5), &mut light.smoothing);
    if light.smoothing < 0.0 {
        light.smoothing = 0.0;
    }
    let spread = match light.spread {
        LightSpread::Point => 0,
        LightSpread::Axis { .. } => 1,
        LightSpread::Particles { .. } => 2,
        LightSpread::Emitter { .. } => 3,
        LightSpread::Bins { .. } => 4,
        LightSpread::PerParticle { .. } => 5,
    };
    if let Some(k) = w.choice(format!("{at}.spread"), SPREADS, spread, true)
        && k != spread
    {
        light.spread = match k {
            0 => LightSpread::Point,
            1 => LightSpread::Axis {
                length: Prop::Const(2.0),
            },
            2 => LightSpread::Particles { emitter: 0 },
            3 => LightSpread::Emitter {
                emitter: 0,
                shape: LightShape::Auto,
                softness: Prop::Const(0.15),
                falloff: Prop::Const(0.3),
                reach: true,
            },
            4 => LightSpread::Bins {
                emitter: 0,
                binning: Binning::EqualCount,
                weight: BinWeight::Mean,
                radius_scale: 1.0,
            },
            _ => LightSpread::PerParticle {
                emitter: 0,
                every: 8,
                radius_scale: 0.5,
            },
        };
    }
    let max = emitters.saturating_sub(1) as u32;
    let emitter_index = |w: &mut Walker, emitter: &mut usize| {
        let mut e = *emitter as u32;
        if w.int(format!("{at}.spread.emitter"), 0, max, true, &mut e) {
            *emitter = e as usize;
        }
    };
    match &mut light.spread {
        LightSpread::Point => {}
        LightSpread::Axis { length } => prop(
            w,
            &format!("{at}.spread.length"),
            length,
            &[(0.0, 10.0)],
            Input::Intensity,
        ),
        LightSpread::Particles { emitter } => emitter_index(w, emitter),
        LightSpread::Emitter {
            emitter,
            shape,
            softness,
            falloff,
            reach,
        } => {
            emitter_index(w, emitter);
            let i = match shape {
                LightShape::Auto => 0,
                LightShape::Cone => 1,
                LightShape::Sphere => 2,
                LightShape::Disc => 3,
                LightShape::Tube => 4,
            };
            if let Some(k) = w.choice(format!("{at}.spread.shape"), LIGHT_SHAPES, i, false) {
                *shape = [
                    LightShape::Auto,
                    LightShape::Cone,
                    LightShape::Sphere,
                    LightShape::Disc,
                    LightShape::Tube,
                ][k];
            }
            prop(
                w,
                &format!("{at}.spread.softness"),
                softness,
                &[(0.0, 1.0)],
                Input::Intensity,
            );
            prop(
                w,
                &format!("{at}.spread.falloff"),
                falloff,
                &[(0.0, 1.0)],
                Input::Intensity,
            );
            w.toggle(format!("{at}.spread.reach"), false, reach);
        }
        LightSpread::Bins {
            emitter,
            binning,
            weight,
            radius_scale,
        } => {
            emitter_index(w, emitter);
            let b = match binning {
                Binning::EqualCount => 0,
                Binning::EqualLength => 1,
            };
            if let Some(k) = w.choice(format!("{at}.spread.binning"), BINNINGS, b, false) {
                *binning = [Binning::EqualCount, Binning::EqualLength][k];
            }
            let g = match weight {
                BinWeight::Sum => 0,
                BinWeight::Mean => 1,
            };
            if let Some(k) = w.choice(format!("{at}.spread.weight"), BIN_WEIGHTS, g, false) {
                *weight = [BinWeight::Sum, BinWeight::Mean][k];
            }
            w.float(
                format!("{at}.spread.radius_scale"),
                (0.0, 3.0),
                radius_scale,
            );
        }
        LightSpread::PerParticle {
            emitter,
            every,
            radius_scale,
        } => {
            emitter_index(w, emitter);
            w.int(format!("{at}.spread.every"), 1, 64, false, every);
            w.float(
                format!("{at}.spread.radius_scale"),
                (0.0, 3.0),
                radius_scale,
            );
        }
    }
}

fn emitter(w: &mut Walker, n: &str, e: &mut EmitterDef) {
    // SFX-102: on or off.
    w.group = "emitter";
    w.toggle(format!("{n}.enabled"), false, &mut e.enabled);

    w.group = "offset";
    value(w, &format!("{n}.offset"), &mut e.offset, &[(-5.0, 5.0)]);
    // SFX-236: the offset may follow one of the instance's target points.
    follow_choice(
        w,
        format!("{n}.offset.follow"),
        &mut e.follow,
        crate::target::FollowPoint::Offset,
    );
    // SFX-167: the shape's rotation in degrees.
    value(
        w,
        &format!("{n}.orientation"),
        &mut e.orientation,
        &[(-180.0, 180.0)],
    );
    // SFX-144: where the particles live (structural: a change restarts the instance).
    let space = usize::from(e.space == Space::Local);
    if let Some(k) = w.choice(format!("{n}.space"), SPACES, space, true) {
        e.space = [Space::World, Space::Local][k];
    }
    // SFX-146: where the particles are simulated (structural: a change restarts the instance).
    let simulation = usize::from(e.simulation == Simulation::Gpu);
    if let Some(k) = w.choice(format!("{n}.simulation"), SIMULATIONS, simulation, true) {
        e.simulation = [Simulation::Cpu, Simulation::Gpu][k];
    }

    w.group = "shape";
    shape(w, n, &mut e.shape);

    w.group = "rate";
    prop(
        w,
        &format!("{n}.rate"),
        &mut e.rate,
        &[(0.0, 2000.0)],
        Input::Intensity,
    );
    // SFX-090: emission by distance travelled.
    prop(
        w,
        &format!("{n}.per_distance"),
        &mut e.per_distance,
        &[(0.0, 50.0)],
        Input::Intensity,
    );
    // SFX-169: alchemy's emission arithmetic.
    let emission = usize::from(e.emission == crate::emitter::Emission::Alchemy);
    if let Some(k) = w.choice(format!("{n}.emission"), EMISSIONS, emission, false) {
        e.emission = [
            crate::emitter::Emission::Carry,
            crate::emitter::Emission::Alchemy,
        ][k];
    }
    // SFX-163: the LOD factor as a property (on: a linear curve over the LOD, as without it).
    let mut on = e.lod_scale.is_some();
    if w.toggle(format!("{n}.lod_scale"), true, &mut on) {
        e.lod_scale = if on {
            Some(e.lod_scale.take().unwrap_or_else(|| {
                Prop::curve(
                    Input::Lod,
                    Curve::from_points(Interp::Linear, &[(0.0, 0.0), (1.0, 1.0)]),
                )
            }))
        } else {
            None
        };
    }
    if let Some(p) = &mut e.lod_scale {
        prop(
            w,
            &format!("{n}.lod_scale.value"),
            p,
            &[(0.0, 1.0)],
            Input::Lod,
        );
    }
    // SFX-347: all or nothing, paused at 0.
    let mode = usize::from(e.lod_mode == crate::emitter::LodMode::Pause);
    if let Some(k) = w.choice(format!("{n}.lod_mode"), LOD_MODES, mode, false) {
        e.lod_mode = [
            crate::emitter::LodMode::Scale,
            crate::emitter::LodMode::Pause,
        ][k];
    }
    // SFX-164: a cap on the live particles (on: the capacity).
    let mut on = e.max_live.is_some();
    if w.toggle(format!("{n}.max_live"), true, &mut on) {
        let capacity = e.capacity as f32;
        e.max_live = if on {
            Some(e.max_live.take().unwrap_or(Prop::Const(capacity)))
        } else {
            None
        };
    }
    if let Some(p) = &mut e.max_live {
        prop(
            w,
            &format!("{n}.max_live.value"),
            p,
            &[(0.0, 4096.0)],
            Input::NodeAge,
        );
    }

    w.group = "bursts";
    if let Some(len) = w.len(format!("{n}.bursts"), 0, MAX_BURSTS, e.bursts.len()) {
        e.bursts.truncate(len);
        while e.bursts.len() < len {
            let time = e.bursts.last().map_or(0.0, |b| b.time + 0.5);
            e.bursts.push(Burst {
                time,
                count: 10,
                repeat: None,
                ..Default::default()
            });
        }
    }
    if w.enters_in(n, &["bursts"]) {
        for (b, burst) in e.bursts.iter_mut().enumerate() {
            let at = format!("{n}.bursts[{b}]");
            w.float(format!("{at}.time"), (0.0, 10.0), &mut burst.time);
            w.int(format!("{at}.count"), 0, 1000, false, &mut burst.count);
            opt_time(w, format!("{at}.repeat"), (0.0, 5.0), &mut burst.repeat);
            w.float(
                format!("{at}.repeat_jitter"),
                (0.0, 1.0),
                &mut burst.repeat_jitter,
            );
            w.float(
                format!("{at}.count_jitter"),
                (0.0, 1.0),
                &mut burst.count_jitter,
            );
        }
    }

    w.group = "capacity";
    w.int(format!("{n}.capacity"), 1, 16384, false, &mut e.capacity);
    if e.capacity > MAX_CAPACITY {
        e.capacity = MAX_CAPACITY;
    }

    w.group = "lifetime";
    prop(
        w,
        &format!("{n}.lifetime"),
        &mut e.lifetime,
        &[(0.0, 5.0)],
        Input::Intensity,
    );
    w.float(
        format!("{n}.lifetime_jitter"),
        (0.0, 1.0),
        &mut e.lifetime_jitter,
    );

    w.group = "speed";
    prop(
        w,
        &format!("{n}.speed"),
        &mut e.speed,
        &[(0.0, 50.0)],
        Input::Intensity,
    );
    w.float(format!("{n}.speed_jitter"), (0.0, 1.0), &mut e.speed_jitter);
    w.float(
        format!("{n}.response_jitter"),
        (0.0, 1.0),
        &mut e.response_jitter,
    );
    w.float(
        format!("{n}.inherit_velocity"),
        (0.0, 2.0),
        &mut e.inherit_velocity,
    );
    // SFX-095: the speeds `speed` curves read as 0..1.
    w.float(
        format!("{n}.speed_range.min"),
        (0.0, 50.0),
        &mut e.speed_range.0,
    );
    w.float(
        format!("{n}.speed_range.max"),
        (0.0, 50.0),
        &mut e.speed_range.1,
    );

    w.group = "size";
    prop(
        w,
        &format!("{n}.size"),
        &mut e.size,
        &[(0.0, 5.0)],
        Input::ParticleAgeNorm,
    );

    w.group = "color";
    prop(
        w,
        &format!("{n}.color"),
        &mut e.color,
        COLOR,
        Input::ParticleAgeNorm,
    );

    w.group = "rotation";
    w.float(format!("{n}.rotation.min"), (-TAU, TAU), &mut e.rotation.0);
    w.float(format!("{n}.rotation.max"), (-TAU, TAU), &mut e.rotation.1);
    w.float(format!("{n}.spin.min"), (-10.0, 10.0), &mut e.spin.0);
    w.float(format!("{n}.spin.max"), (-10.0, 10.0), &mut e.spin.1);

    w.group = "fields";
    // SFX-168: the frame gravity and wind point in.
    let field_space = usize::from(e.field_space == crate::emitter::FieldSpace::Effect);
    if let Some(k) = w.choice(format!("{n}.field_space"), FIELD_SPACES, field_space, false) {
        e.field_space = [
            crate::emitter::FieldSpace::World,
            crate::emitter::FieldSpace::Effect,
        ][k];
    }
    // SFX-180: stepped or by the exact flow.
    let motion = usize::from(e.motion == crate::emitter::Motion::Closed);
    if let Some(k) = w.choice(format!("{n}.motion"), MOTIONS, motion, false) {
        e.motion = [
            crate::emitter::Motion::Stepped,
            crate::emitter::Motion::Closed,
        ][k];
    }
    if let Some(len) = w.len(format!("{n}.fields"), 0, MAX_FIELDS, e.fields.len()) {
        e.fields.truncate(len);
        while e.fields.len() < len {
            e.fields.push(Field::Gravity(Vec3::ZERO));
        }
    }
    for (f, field) in e.fields.iter_mut().enumerate() {
        field_params(
            w,
            &format!("{n}.fields[{f}]"),
            field,
            (&mut e.follow, f as u32),
        );
    }
    // SFX-215: how the particles react to moving obstacles.
    if w.enters_in(n, &["obstacles"]) {
        let mut on = e.obstacles.is_some();
        if w.toggle(format!("{n}.obstacles"), true, &mut on) {
            e.obstacles = match (on, e.obstacles) {
                (true, Some(r)) => Some(r),
                (true, None) => Some(crate::ObstacleResponse::default()),
                (false, _) => None,
            };
        }
        if let Some(r) = &mut e.obstacles {
            w.bounded(
                format!("{n}.obstacles.push"),
                (0.0, 1.0),
                (0.0, 1.0),
                &mut r.push,
            );
            w.bounded(
                format!("{n}.obstacles.drag"),
                (0.0, 20.0),
                (0.0, f32::MAX),
                &mut r.drag,
            );
            w.bounded(
                format!("{n}.obstacles.reach"),
                (0.0, 2.0),
                (0.0, f32::MAX),
                &mut r.reach,
            );
        }
    }
    // SFX-218: each particle a physics body.
    if w.enters_in(n, &["bodies"]) {
        let mut on = e.bodies.is_some();
        if w.toggle(format!("{n}.bodies"), true, &mut on) {
            e.bodies = match (on, e.bodies) {
                (true, Some(b)) => Some(b),
                (true, None) => Some(crate::ParticleBodies::default()),
                (false, _) => None,
            };
        }
        if let Some(b) = &mut e.bodies {
            w.bounded(
                format!("{n}.bodies.radius"),
                (0.005, 0.5),
                (MIN_BODY_RADIUS, f32::MAX),
                &mut b.radius,
            );
            w.bounded(
                format!("{n}.bodies.restitution"),
                (0.0, 1.0),
                (0.0, 1.0),
                &mut b.restitution,
            );
            w.bounded(
                format!("{n}.bodies.friction"),
                (0.0, 2.0),
                (0.0, f32::MAX),
                &mut b.friction,
            );
            w.toggle(format!("{n}.bodies.each_other"), false, &mut b.each_other);
        }
    }

    // SFX-165: numbers of the shape and fields driven by properties; a new one drives the
    // first animatable number (the offset's x, SFX-167) at its value.
    if !w.skip_animate && w.enters_in(n, &["animate"]) {
        w.group = "animate";
        if let Some(len) = w.len(format!("{n}.animate"), 0, MAX_ANIMATE, e.animate.len()) {
            e.animate.truncate(len);
            let paths = if e.animate.len() < len {
                crate::animate::animatable_paths(e)
            } else {
                Vec::new()
            };
            while e.animate.len() < len {
                let Some(path) = paths.first().cloned() else {
                    break;
                };
                let alone = EffectDef::new("animate").emitter(e.clone());
                let value = get(&alone, &format!("{n}.{path}")).unwrap_or(0.0);
                e.animate.push(crate::emitter::Animate {
                    path,
                    value: Prop::Const(value),
                });
            }
        }
        for (i, a) in e.animate.iter_mut().enumerate() {
            prop(
                w,
                &format!("{n}.animate[{i}].value"),
                &mut a.value,
                &[(-100.0, 100.0)],
                Input::NodeAge,
            );
        }
    }

    for ch in e.custom.iter_mut() {
        w.group = "custom";
        prop(
            w,
            &format!("{n}.custom.{}", ch.name),
            &mut ch.value,
            &[(0.0, 1.0)],
            Input::ParticleAgeNorm,
        );
    }

    w.group = "tint";
    if w.enters_in(n, &["palette", "blackbody"]) {
        let at = format!("{n}.palette");
        let pal = &mut e.palette;
        w.float(format!("{at}.amount"), (0.0, 1.0), &mut pal.amount);
        w.float(format!("{at}.seed"), (0.0, 2.0), &mut pal.seed);
        w.float(format!("{at}.age"), (-2.0, 2.0), &mut pal.age);
        value(w, &format!("{at}.base"), &mut pal.base, &[(0.0, 1.0)]);
        value(w, &format!("{at}.swing"), &mut pal.swing, &[(0.0, 1.0)]);
        value(w, &format!("{at}.cycles"), &mut pal.cycles, &[(0.0, 3.0)]);
        value(w, &format!("{at}.phase"), &mut pal.phase, &[(0.0, 1.0)]);
        let at = format!("{n}.blackbody");
        w.float(format!("{at}.amount"), (0.0, 1.0), &mut e.blackbody.amount);
        prop(
            w,
            &format!("{at}.temperature"),
            &mut e.blackbody.temperature,
            &[(1000.0, 15000.0)],
            Input::ParticleAgeNorm,
        );
    }

    w.group = "wave";
    if w.enters_in(n, &["wave"]) {
        let at = format!("{n}.wave");
        let wv = &mut e.wave;
        w.float(format!("{at}.depth"), (0.0, 1.0), &mut wv.depth);
        w.float(format!("{at}.peak"), (0.0, 6.0), &mut wv.peak);
        w.float(format!("{at}.sharpness"), (1.0, 16.0), &mut wv.sharpness);
        w.float(format!("{at}.rate"), (-4.0, 4.0), &mut wv.rate);
        w.float(format!("{at}.radial"), (-4.0, 4.0), &mut wv.radial);
        w.float(format!("{at}.turns"), (-8.0, 8.0), &mut wv.turns);
        value(w, &format!("{at}.center"), &mut wv.center, &[(-5.0, 5.0)]);
        value(w, &format!("{at}.axis"), &mut wv.axis, &[(-1.0, 1.0)]);
    }

    w.group = "appearance";
    // SFX-075: a built-in look by name (a look of the app's own is not one of the choices: its
    // name stays), then its numbers.
    if let Some(current) = crate::look::index(&e.appearance.look)
        && let Some(k) = w.choice(format!("{n}.look"), crate::look::NAMES, current, true)
        && k != current
    {
        e.appearance.look = crate::look::NAMES[k].to_string();
        e.appearance.params.clear();
    }
    look_params(w, n, &mut e.appearance);
    let facing = match e.appearance.facing {
        Facing::Camera => 0,
        Facing::Velocity { .. } => 1,
        Facing::Ribbon { .. } => 2,
        Facing::Axis { .. } => 3,
        Facing::Perp { .. } => 4,
    };
    if let Some(k) = w.choice(format!("{n}.facing"), FACINGS, facing, true)
        && k != facing
    {
        e.appearance.facing = match k {
            0 => Facing::Camera,
            1 => Facing::Velocity { stretch: 0.05 },
            2 => Facing::Ribbon { max_link: 0.0 },
            3 => Facing::Axis {
                normal: Vec3::Y,
                local: false,
            },
            _ => Facing::Perp {
                viewing_angle_fade: 0.0,
            },
        };
    }
    if let Facing::Perp { viewing_angle_fade } = &mut e.appearance.facing {
        w.float(
            format!("{n}.facing.viewing_angle_fade"),
            (0.0, 1.0),
            viewing_angle_fade,
        );
    }
    if let Facing::Axis { normal, local } = &mut e.appearance.facing {
        value(w, &format!("{n}.facing.normal"), normal, &[(-1.0, 1.0)]);
        w.toggle(format!("{n}.facing.local"), false, local);
    }
    w.toggle(
        format!("{n}.screen_size"),
        false,
        &mut e.appearance.screen_size,
    );
    if let Facing::Ribbon { max_link } = &mut e.appearance.facing {
        w.float(format!("{n}.facing.max_link"), (0.0, 5.0), max_link);
        // SFX-184: what the band runs through.
        use crate::emitter::Strip;
        let k = match e.strip {
            Strip::Particles => 0,
            Strip::Trail { .. } => 1,
            Strip::Beam { .. } => 2,
        };
        if let Some(k2) = w.choice(format!("{n}.strip"), STRIPS, k, true)
            && k2 != k
        {
            e.strip = match k2 {
                1 => Strip::Trail {
                    length: 1.0,
                    spacing: 0.05,
                },
                2 => Strip::Beam {
                    to: Vec3::new(0.0, 0.0, -5.0),
                    segments: 16,
                },
                _ => Strip::Particles,
            };
            // SFX-226: a beam's jitter goes with the beam.
            e.beam_jitter = None;
        }
        match &mut e.strip {
            Strip::Particles => {}
            Strip::Trail { length, spacing } => {
                w.float(format!("{n}.strip.length"), (0.0, 10.0), length);
                w.float(format!("{n}.strip.spacing"), (0.0, 2.0), spacing);
            }
            Strip::Beam { to, segments } => {
                value(w, &format!("{n}.strip.to"), to, &[(-20.0, 20.0)]);
                // SFX-236: the far end may follow a target.
                follow_choice(
                    w,
                    format!("{n}.strip.to.follow"),
                    &mut e.follow,
                    crate::target::FollowPoint::BeamEnd,
                );
                w.int(format!("{n}.strip.segments"), 1, 256, false, segments);
                // SFX-226: the beam's jitter and branches.
                let mut on = e.beam_jitter.is_some();
                if w.toggle(format!("{n}.strip.jitter"), true, &mut on) {
                    e.beam_jitter = match (on, e.beam_jitter) {
                        (true, Some(j)) => Some(j),
                        (true, None) => Some(crate::BeamJitter::default()),
                        (false, _) => None,
                    };
                }
                if let Some(j) = &mut e.beam_jitter {
                    let at = format!("{n}.strip.jitter");
                    let up = (0.0, f32::MAX);
                    w.bounded(format!("{at}.amplitude"), (0.0, 2.0), up, &mut j.amplitude);
                    w.bounded(format!("{at}.flicker"), (0.0, 60.0), up, &mut j.flicker);
                    w.bounded(format!("{at}.taper"), (0.0, 0.5), (0.0, 1.0), &mut j.taper);
                    w.bounded(format!("{at}.wander"), (0.0, 2.0), up, &mut j.wander);
                    w.bounded(
                        format!("{at}.wander_scale"),
                        (0.1, 10.0),
                        up,
                        &mut j.wander_scale,
                    );
                    w.float(
                        format!("{at}.wander_speed"),
                        (0.0, 5.0),
                        &mut j.wander_speed,
                    );
                    w.int(format!("{at}.seed"), 0, 64, false, &mut j.seed);
                    let k = &mut j.branches;
                    w.int(format!("{at}.branches.count"), 0, 16, false, &mut k.count);
                    w.bounded(
                        format!("{at}.branches.length"),
                        (0.0, 1.0),
                        (0.0, 1.0),
                        &mut k.length,
                    );
                    w.float(format!("{at}.branches.angle"), (0.0, 90.0), &mut k.angle);
                    w.int(
                        format!("{at}.branches.segments"),
                        1,
                        32,
                        false,
                        &mut k.segments,
                    );
                    w.bounded(format!("{at}.branches.width"), (0.0, 1.0), up, &mut k.width);
                    w.bounded(
                        format!("{at}.branches.brightness"),
                        (0.0, 1.0),
                        up,
                        &mut k.brightness,
                    );
                }
            }
        }
        // SFX-185: the texture along the band.
        use crate::ribbon::RibbonUv;
        let k = match e.appearance.ribbon_uv {
            RibbonUv::Profile => 0,
            RibbonUv::Stretch => 1,
            RibbonUv::Tile { .. } => 2,
        };
        if let Some(k2) = w.choice(format!("{n}.ribbon_uv"), RIBBON_UVS, k, true)
            && k2 != k
        {
            e.appearance.ribbon_uv = match k2 {
                1 => RibbonUv::Stretch,
                2 => RibbonUv::Tile { per_unit: 1.0 },
                _ => RibbonUv::Profile,
            };
        }
        if let RibbonUv::Tile { per_unit } = &mut e.appearance.ribbon_uv {
            w.float(format!("{n}.ribbon_uv.per_unit"), (0.01, 10.0), per_unit);
        }
        // SFX-358: the band through particles goes on to where they are born.
        w.toggle(
            format!("{n}.ribbon_lead"),
            true,
            &mut e.appearance.ribbon_lead,
        );
    }
    w.float(format!("{n}.soft"), (0.0, 2.0), &mut e.appearance.soft);
    w.float(format!("{n}.lit"), (0.0, 1.0), &mut e.appearance.lit);
    w.float(
        format!("{n}.rounded"),
        (0.0, 1.0),
        &mut e.appearance.rounded,
    );
    // SFX-152: the near-camera fade, in particle sizes.
    w.float(
        format!("{n}.near_fade.start"),
        (0.0, 4.0),
        &mut e.appearance.near_fade.start,
    );
    w.float(
        format!("{n}.near_fade.length"),
        (0.0, 4.0),
        &mut e.appearance.near_fade.length,
    );
    if let Facing::Velocity { stretch } = &mut e.appearance.facing {
        w.float(format!("{n}.facing.stretch"), (0.0, 0.5), stretch);
    }
    // SFX-156..SFX-158: how a velocity facing's quad lies along the velocity (kept, and
    // editable, whatever the facing; read only with a velocity facing).
    if w.enters_in(n, &["velocity_axis"]) {
        let axis = &mut e.appearance.velocity_axis;
        w.toggle(format!("{n}.velocity_axis.world"), false, &mut axis.world);
        let anchor = match axis.anchor {
            VelocityAnchor::Centre => 0,
            VelocityAnchor::Tail => 1,
            VelocityAnchor::Head => 2,
        };
        if let Some(k) = w.choice(format!("{n}.velocity_axis.anchor"), ANCHORS, anchor, false) {
            axis.anchor = [
                VelocityAnchor::Centre,
                VelocityAnchor::Tail,
                VelocityAnchor::Head,
            ][k];
        }
        let mut fading = axis.end_on_fade.is_some();
        if w.toggle(format!("{n}.velocity_axis.end_on_fade"), true, &mut fading) {
            axis.end_on_fade = match (fading, axis.end_on_fade) {
                (true, Some(f)) => Some(f),
                (true, None) => Some(EndOnFade::default()),
                (false, _) => None,
            };
        }
        if let Some(f) = &mut axis.end_on_fade {
            let p = format!("{n}.velocity_axis.end_on_fade");
            w.float(format!("{p}.cull"), (0.0, 1.0), &mut f.cull);
            w.float(format!("{p}.fade"), (0.0, 1.0), &mut f.fade);
            w.float(format!("{p}.scale"), (0.0, 50.0), &mut f.scale);
        }
        // SFX-356: the channel is kept, not edited.
        let mut long = axis.length.is_some();
        if w.toggle(format!("{n}.velocity_axis.length"), true, &mut long) {
            axis.length = match (long, axis.length) {
                (true, Some(l)) => Some(l),
                (true, None) => Some(QuadLength::of(1.0)),
                (false, _) => None,
            };
        }
        if let Some(l) = &mut axis.length {
            w.float(
                format!("{n}.velocity_axis.length.ratio"),
                (0.0, 50.0),
                &mut l.ratio,
            );
        }
    }
    let blend = match e.appearance.blend {
        Blend::Add => 0,
        Blend::Premultiplied => 1,
        Blend::Alpha => 2,
    };
    if let Some(k) = w.choice(format!("{n}.blend"), BLENDS, blend, false) {
        e.appearance.blend = [Blend::Add, Blend::Premultiplied, Blend::Alpha][k];
    }
    // SFX-177: the size the draw renders at.
    let resolution = e.appearance.resolution.divisor().trailing_zeros() as usize;
    if let Some(k) = w.choice(format!("{n}.resolution"), RESOLUTIONS, resolution, false) {
        e.appearance.resolution = [
            crate::Resolution::Full,
            crate::Resolution::Half,
            crate::Resolution::Quarter,
        ][k];
    }
    // SFX-186: the order the particles are drawn in.
    let sort = usize::from(e.appearance.sort == crate::ParticleSort::BackToFront);
    if let Some(k) = w.choice(format!("{n}.sort"), SORTS, sort, false) {
        e.appearance.sort = [crate::ParticleSort::Off, crate::ParticleSort::BackToFront][k];
    }
    // SFX-193: mesh particles.
    if w.enters_in(n, &["mesh"]) {
        use crate::mesh_particle::{MESH_ORIENT_LIST, MESH_ORIENTS, MESH_SHAPE_LIST, MESH_SHAPES};
        let mut on = e.appearance.mesh.is_some();
        if w.toggle(format!("{n}.mesh"), true, &mut on) {
            e.appearance.mesh = match (on, e.appearance.mesh.take()) {
                (true, Some(m)) => Some(m),
                (true, None) => Some(crate::ParticleMesh::default()),
                (false, _) => None,
            };
        }
        if let Some(m) = &mut e.appearance.mesh {
            if let Some(k) = w.choice(
                format!("{n}.mesh.shape"),
                MESH_SHAPES,
                m.shape.index(),
                true,
            ) {
                m.shape = MESH_SHAPE_LIST[k];
            }
            let orient = MESH_ORIENT_LIST
                .iter()
                .position(|o| *o == m.orient)
                .unwrap_or(0);
            if let Some(k) = w.choice(format!("{n}.mesh.orient"), MESH_ORIENTS, orient, false) {
                m.orient = MESH_ORIENT_LIST[k];
            }
            value(w, &format!("{n}.mesh.scale"), &mut m.scale, &[(0.01, 10.0)]);
            w.float(format!("{n}.mesh.roughness"), (0.0, 1.0), &mut m.roughness);
            w.float(format!("{n}.mesh.metallic"), (0.0, 1.0), &mut m.metallic);
            w.float(format!("{n}.mesh.emissive"), (0.0, 10.0), &mut m.emissive);
            w.toggle(format!("{n}.mesh.opaque"), false, &mut m.opaque);
            // SFX-197: each particle's own proportions and shade.
            w.float(
                format!("{n}.mesh.scale_jitter"),
                (0.0, 1.0),
                &mut m.scale_jitter,
            );
            w.float(
                format!("{n}.mesh.shade_jitter"),
                (0.0, 1.0),
                &mut m.shade_jitter,
            );
            // SFX-198: a procedural rock surface.
            let mut rock = m.rock.is_some();
            if w.toggle(format!("{n}.mesh.rock"), true, &mut rock) {
                m.rock = match (rock, m.rock) {
                    (true, Some(r)) => Some(r),
                    (true, None) => Some(crate::RockSurface::default()),
                    (false, _) => None,
                };
            }
            if let Some(r) = &mut m.rock {
                w.float(format!("{n}.mesh.rock.scale"), (0.1, 20.0), &mut r.scale);
                w.float(
                    format!("{n}.mesh.rock.contrast"),
                    (0.0, 1.0),
                    &mut r.contrast,
                );
                w.float(format!("{n}.mesh.rock.bumps"), (0.0, 1.0), &mut r.bumps);
            }
            // SFX-332: vertices moved along their normals by noise.
            let mut displace = m.displace.is_some();
            if w.toggle(format!("{n}.mesh.displace"), true, &mut displace) {
                m.displace = match (displace, m.displace) {
                    (true, Some(d)) => Some(d),
                    (true, None) => Some(crate::Displace::default()),
                    (false, _) => None,
                };
            }
            if let Some(d) = &mut m.displace {
                let p = format!("{n}.mesh.displace");
                w.float(format!("{p}.amount"), (-1.0, 1.0), &mut d.amount);
                w.float(format!("{p}.end"), (0.0, 4.0), &mut d.end);
                w.float(format!("{p}.scale"), (0.1, 20.0), &mut d.scale);
                w.int(format!("{p}.octaves"), 1, 4, true, &mut d.octaves);
                w.float(format!("{p}.pan.x"), (-10.0, 10.0), &mut d.pan.x);
                w.float(format!("{p}.pan.y"), (-10.0, 10.0), &mut d.pan.y);
                w.float(format!("{p}.pan.z"), (-10.0, 10.0), &mut d.pan.z);
                w.toggle(format!("{p}.seeded"), false, &mut d.seeded);
            }
            // SFX-336: drawn as a raymarched ball of noise density.
            let mut volume = m.volume.is_some();
            if w.toggle(format!("{n}.mesh.volume"), true, &mut volume) {
                m.volume = match (volume, m.volume) {
                    (true, Some(v)) => Some(v),
                    (true, None) => Some(crate::Volume::default()),
                    (false, _) => None,
                };
            }
            if let Some(v) = &mut m.volume {
                let p = format!("{n}.mesh.volume");
                w.int(
                    format!("{p}.steps"),
                    1,
                    crate::volume::MAX_STEPS,
                    true,
                    &mut v.steps,
                );
                w.float(format!("{p}.density"), (0.0, 50.0), &mut v.density);
                w.float(format!("{p}.scale"), (0.1, 20.0), &mut v.scale);
                w.int(format!("{p}.octaves"), 1, 4, true, &mut v.octaves);
                w.float(format!("{p}.pan.x"), (-10.0, 10.0), &mut v.pan.x);
                w.float(format!("{p}.pan.y"), (-10.0, 10.0), &mut v.pan.y);
                w.float(format!("{p}.pan.z"), (-10.0, 10.0), &mut v.pan.z);
                w.float(format!("{p}.coverage"), (0.0, 1.0), &mut v.coverage);
                w.float(format!("{p}.end"), (0.0, 4.0), &mut v.end);
                w.float(format!("{p}.edge"), (0.0, 1.0), &mut v.edge);
                w.float(format!("{p}.lod"), (0.0, 1000.0), &mut v.lod);
                w.toggle(format!("{p}.seeded"), false, &mut v.seeded);
            }
            // SFX-324: a surface shape's numbers.
            if crate::surface::is_surface(m.shape) {
                use crate::surface::{INNER, RINGS, SEGMENTS, SWEEP, TAPER};
                let p = format!("{n}.mesh.surface");
                let sf = &mut m.surface;
                w.int(
                    format!("{p}.segments"),
                    *SEGMENTS.start(),
                    *SEGMENTS.end(),
                    true,
                    &mut sf.segments,
                );
                w.int(
                    format!("{p}.rings"),
                    *RINGS.start(),
                    *RINGS.end(),
                    true,
                    &mut sf.rings,
                );
                for (name, r, x) in [
                    ("inner", INNER, &mut sf.inner),
                    ("sweep", SWEEP, &mut sf.sweep),
                    ("taper", TAPER, &mut sf.taper),
                ] {
                    let range = (*r.start(), *r.end());
                    w.bounded(format!("{p}.{name}"), range, range, x);
                }
            }
        }
    }
    // SFX-209: self-shadowing.
    if w.enters_in(n, &["self_shadow"]) {
        let mut on = e.appearance.self_shadow.is_some();
        if w.toggle(format!("{n}.self_shadow"), true, &mut on) {
            e.appearance.self_shadow = match (on, e.appearance.self_shadow.take()) {
                (true, Some(s)) => Some(s),
                (true, None) => Some(crate::SelfShadow::default()),
                (false, _) => None,
            };
        }
        if let Some(s) = &mut e.appearance.self_shadow {
            let p = format!("{n}.self_shadow");
            w.bounded(
                format!("{p}.density"),
                (0.0, 8.0),
                (0.0, f32::MAX),
                &mut s.density,
            );
            let kind = usize::from(matches!(s.light, crate::ShadowLight::Point(_)));
            if let Some(k) = w.choice(format!("{p}.light"), SHADOW_LIGHTS, kind, false) {
                let v = s.light.vector();
                s.light = if k == 1 {
                    crate::ShadowLight::Point(v)
                } else {
                    crate::ShadowLight::Direction(v)
                };
            }
            let mut v = s.light.vector();
            value(w, &format!("{p}.light"), &mut v, &[(-5.0, 5.0)]);
            s.light = s.light.with_vector(v);
            w.int(
                format!("{p}.cells"),
                crate::self_shadow::MIN_CELLS,
                crate::self_shadow::MAX_CELLS,
                true,
                &mut s.cells,
            );
        }
    }

    // SFX-342: the shade stack, which replaces the look.
    {
        let mut on = e.appearance.shade.is_some();
        if w.toggle(format!("{n}.shade"), true, &mut on) {
            e.appearance.shade = match (on, e.appearance.shade.take()) {
                (true, Some(s)) => Some(s),
                (true, None) => Some(crate::shade::Shade::default()),
                (false, _) => None,
            };
        }
        if let Some(s) = &mut e.appearance.shade {
            shade_params(w, &format!("{n}.shade"), s);
        }
    }

    // SFX-062: the emitter's modifiers.
    w.group = "quick";
    quick(w, n, &mut e.quick);
}

/// The shade stack's numbers (SFX-342, SFX-319..SFX-322) at `at` (`<emitter>.shade`).
fn shade_params(w: &mut Walker, at: &str, s: &mut crate::shade::Shade) {
    if !w.enters(at) {
        return;
    }
    use crate::shade::{self, MAX_LAYERS, MAX_STEPS};
    let coords = shade::coords_index_of(s.coords);
    if let Some(k) = w.choice(format!("{at}.coords"), shade::COORDS, coords, false) {
        s.coords = shade::coords_of(k);
    }
    w.toggle(format!("{at}.seeded"), false, &mut s.seeded);
    if w.int(format!("{at}.steps"), 0, MAX_STEPS, true, &mut s.steps) && s.steps == 1 {
        w.fail(format!("0 (off) or 2..={MAX_STEPS} steps"));
    }
    if let Some(n) = w.len(format!("{at}.layers"), 1, MAX_LAYERS as u32, s.layers.len()) {
        while s.layers.len() > n {
            s.layers.pop();
        }
        while s.layers.len() < n {
            let copy = s.layers.last().copied().unwrap_or_default();
            s.layers.push(copy);
        }
    }
    for (i, l) in s.layers.iter_mut().enumerate() {
        let p = format!("{at}.layers[{i}]");
        let (source, op) = shade::indices(l);
        if let Some(k) = w.choice(format!("{p}.source"), shade::SOURCES, source, false) {
            l.source = shade::source_of(k);
        }
        if let Some(k) = w.choice(format!("{p}.op"), shade::OPS, op, false) {
            l.op = shade::op_of(k);
        }
        w.float(format!("{p}.scale.x"), (0.1, 32.0), &mut l.scale.x);
        w.float(format!("{p}.scale.y"), (0.1, 32.0), &mut l.scale.y);
        w.float(format!("{p}.rotate"), (-1.0, 1.0), &mut l.rotate);
        w.float(format!("{p}.twist"), (-4.0, 4.0), &mut l.twist);
        w.float(format!("{p}.pan.x"), (-4.0, 4.0), &mut l.pan.x);
        w.float(format!("{p}.pan.y"), (-4.0, 4.0), &mut l.pan.y);
        w.float(format!("{p}.flow"), (0.0, 2.0), &mut l.flow);
        w.float(format!("{p}.low"), (0.0, 1.0), &mut l.low);
        w.float(format!("{p}.high"), (0.0, 1.0), &mut l.high);
    }
    let mut eroding = s.erosion.is_some();
    if w.toggle(format!("{at}.erosion"), true, &mut eroding) {
        s.erosion = match (eroding, s.erosion) {
            (true, Some(e)) => Some(e),
            (true, None) => Some(shade::Erosion::default()),
            (false, _) => None,
        };
    }
    if let Some(e) = &mut s.erosion {
        let p = format!("{at}.erosion");
        w.float(format!("{p}.from"), (0.0, 1.0), &mut e.from);
        w.float(format!("{p}.to"), (0.0, 1.0), &mut e.to);
        let ease = shade::ease_index_of(e.ease);
        if let Some(k) = w.choice(format!("{p}.ease"), shade::EASES, ease, false) {
            e.ease = shade::ease_of(k);
        }
        w.bounded(
            format!("{p}.softness"),
            (0.0, 0.5),
            (0.0, f32::MAX),
            &mut e.softness,
        );
        w.bounded(
            format!("{p}.edge"),
            (0.0, 0.3),
            (0.0, f32::MAX),
            &mut e.edge,
        );
        value(w, &format!("{p}.edge_color"), &mut e.edge_color, COLOR);
        w.toggle(format!("{p}.solid"), false, &mut e.solid);
    }
    let p = format!("{at}.mask");
    w.bounded(
        format!("{p}.radial"),
        (0.0, 1.0),
        (0.0, f32::MAX),
        &mut s.mask.radial,
    );
    w.bounded(
        format!("{p}.edge"),
        (0.0, 1.0),
        (0.0, f32::MAX),
        &mut s.mask.edge,
    );
    w.bounded(
        format!("{p}.intersect"),
        (0.0, 2.0),
        (0.0, f32::MAX),
        &mut s.mask.intersect,
    );
    // SFX-326: the fresnel rim.
    w.bounded(
        format!("{p}.fresnel"),
        (0.0, 8.0),
        (0.0, crate::shade::MAX_FRESNEL),
        &mut s.mask.fresnel,
    );
    w.bounded(
        format!("{p}.fresnel_floor"),
        (0.0, 1.0),
        (0.0, 1.0),
        &mut s.mask.fresnel_floor,
    );
    // A ramp's curves read the stack's value (and the life): their inputs stay particle_age.
    let ramp = format!("{at}.ramp");
    let picks_input = [".input", ".outer", ".inner"]
        .iter()
        .any(|x| w.targets(&format!("{ramp}{x}")));
    w.fixed_inputs = true;
    prop(w, &ramp, &mut s.ramp, COLOR, Input::ParticleAgeNorm);
    w.fixed_inputs = false;
    // A ramp made another kind reads the life on every axis; picking another input is refused;
    // a ramp read from a file with one is left as it is (validation reports it).
    let age = Input::ParticleAgeNorm;
    if w.targets(&format!("{ramp}.kind")) {
        match &mut s.ramp {
            Prop::Const(_) => {}
            Prop::Curve { input, .. } => *input = age,
            Prop::Curve2 { outer, inner, .. } => {
                *outer = age;
                *inner = age;
            }
        }
    }
    let other = match &s.ramp {
        Prop::Const(_) => false,
        Prop::Curve { input, .. } => *input != age,
        Prop::Curve2 { outer, inner, .. } => *outer != age || *inner != age,
    };
    if picks_input && other {
        w.fail("a ramp's curves read particle_age (the value, and the life)".into());
    }
}

/// An emitter's shape (SFX-016, SFX-086..SFX-089) at `<n>.shape`: its kind (a new kind starts
/// from its defaults), then its numbers.
fn shape(w: &mut Walker, n: &str, shape: &mut Shape) {
    if !w.enters(&format!("{n}.shape")) {
        return;
    }
    let kind = match shape {
        Shape::Point => 0,
        Shape::Sphere { .. } => 1,
        Shape::Cone { .. } => 2,
        Shape::Box { .. } => 3,
        Shape::Disc { .. } => 4,
        Shape::Line { .. } => 5,
        Shape::Mesh { .. } => 6,
    };
    if let Some(k) = w.choice(format!("{n}.shape"), SHAPES, kind, true)
        && k != kind
    {
        *shape = match k {
            0 => Shape::Point,
            1 => Shape::sphere(1.0, false),
            2 => Shape::cone(0.3, 0.0),
            3 => Shape::Box {
                half_extents: Vec3::ONE,
                surface: false,
                aim: Aim::ANY,
            },
            4 => Shape::Disc {
                radius: 1.0,
                inner_radius: 0.0,
                aim: Aim::default(),
            },
            5 => Shape::Line {
                start: Vec3::ZERO,
                end: Vec3::new(0.0, 0.0, -2.0),
                aim: Aim::Outward,
            },
            _ => Shape::Mesh {
                mesh: String::new(),
                surface: MeshSurface::octahedron(),
                aim: Aim::Outward,
            },
        };
    }
    let at = format!("{n}.shape");
    match shape {
        Shape::Point => {}
        Shape::Sphere {
            radius,
            surface,
            inner_radius,
            sampling: m,
        } => {
            w.float(format!("{at}.radius"), (0.0, 5.0), radius);
            w.toggle(format!("{at}.surface"), false, surface);
            w.float(format!("{at}.inner_radius"), (0.0, 5.0), inner_radius);
            sampling(w, &format!("{at}.sampling"), m);
        }
        Shape::Cone {
            half_angle,
            radius,
            inner_angle,
            min_distance,
            max_distance,
            sampling: m,
        } => {
            w.float(format!("{at}.half_angle"), (0.0, PI), half_angle);
            w.float(format!("{at}.radius"), (0.0, 5.0), radius);
            w.float(format!("{at}.inner_angle"), (0.0, PI), inner_angle);
            w.float(format!("{at}.min_distance"), (0.0, 5.0), min_distance);
            w.float(format!("{at}.max_distance"), (0.0, 5.0), max_distance);
            sampling(w, &format!("{at}.sampling"), m);
        }
        Shape::Box {
            half_extents,
            surface,
            aim: a,
        } => {
            value(
                w,
                &format!("{at}.half_extents"),
                half_extents,
                &[(0.0, 5.0)],
            );
            w.toggle(format!("{at}.surface"), false, surface);
            aim(w, &at, a);
        }
        Shape::Disc {
            radius,
            inner_radius,
            aim: a,
        } => {
            w.float(format!("{at}.radius"), (0.0, 5.0), radius);
            w.float(format!("{at}.inner_radius"), (0.0, 5.0), inner_radius);
            aim(w, &at, a);
        }
        Shape::Line { start, end, aim: a } => {
            value(w, &format!("{at}.start"), start, &[(-5.0, 5.0)]);
            value(w, &format!("{at}.end"), end, &[(-5.0, 5.0)]);
            aim(w, &at, a);
        }
        Shape::Mesh { aim: a, .. } => aim(w, &at, a),
    }
}

/// A shape's aim (SFX-088) at `<at>.aim`.
fn aim(w: &mut Walker, at: &str, a: &mut Aim) {
    let kind = usize::from(*a == Aim::Outward);
    if let Some(k) = w.choice(format!("{at}.aim"), AIMS, kind, true)
        && k != kind
    {
        *a = if k == 0 { Aim::ANY } else { Aim::Outward };
    }
    if let Aim::Cone {
        min_angle,
        max_angle,
        sampling: sampling_mode,
    } = a
    {
        w.float(format!("{at}.aim.min_angle"), (0.0, PI), min_angle);
        w.float(format!("{at}.aim.max_angle"), (0.0, PI), max_angle);
        sampling(w, &format!("{at}.aim.sampling"), sampling_mode);
    }
}

/// A shape's or aim's sampling (SFX-087) at `path`.
fn sampling(w: &mut Walker, path: &str, m: &mut Sampling) {
    let i = usize::from(*m == Sampling::Linear);
    if let Some(k) = w.choice(path.to_string(), SAMPLINGS, i, false) {
        *m = [Sampling::Uniform, Sampling::Linear][k];
    }
}

/// A field's parameters (SFX-010, SFX-091..SFX-094) at `at` (`<n>.fields[f]`): its kind (a
/// new kind starts from its defaults; a custom one cannot be chosen), then its values.
fn field_params(
    w: &mut Walker,
    at: &str,
    field: &mut Field,
    (follow, index): (&mut Vec<crate::target::Follow>, u32),
) {
    if !w.enters(at) {
        return;
    }
    // SFX-236: a field's centre may follow one of the instance's target points.
    let mut center_follow = |w: &mut Walker| {
        follow_choice(
            w,
            format!("{at}.center.follow"),
            follow,
            crate::target::FollowPoint::FieldCenter(index),
        );
    };
    let kind = match field {
        Field::Gravity(_) => 0,
        Field::LinearDrag(_) => 1,
        Field::Air { .. } => 2,
        Field::Radial { .. } => 3,
        Field::Vortex { .. } => 4,
        Field::Noise { .. } => 5,
        Field::Jitter { .. } => 6,
        Field::Plane { .. } => 7,
        Field::Kill { .. } => 8,
        Field::Custom(_) => 9,
        Field::Dust { .. } => 10,
        Field::Orbit { .. } => 11,
    };
    if let Some(k) = w.choice(format!("{at}.kind"), FIELDS, kind, true)
        && k != kind
    {
        *field = match k {
            0 => Field::Gravity(Vec3::ZERO),
            1 => Field::LinearDrag(1.0),
            2 => Field::Air {
                wind: Vec3::ZERO,
                rate: Prop::Const(1.0),
            },
            3 => Field::radial(Vec3::ZERO, 5.0, 3.0),
            4 => Field::vortex(Vec3::ZERO, Vec3::Y, 5.0, 3.0),
            5 => Field::noise(2.0, 0.5),
            6 => Field::Jitter {
                strength: Prop::Const(1.0),
                rate: Prop::Const(4.0),
            },
            7 => Field::plane(Vec3::ZERO, Vec3::Y, 0.5),
            8 => Field::Kill {
                bounds: Bounds::Sphere {
                    center: Vec3::ZERO,
                    radius: 5.0,
                },
                inside: false,
            },
            // SFX-171: alchemy's dust field.
            10 => Field::Dust {
                center: Vec3::ZERO,
                radius: 5.0,
            },
            // SFX-265: the orbit field.
            11 => Field::orbit(Vec3::ZERO, Vec3::Y, 1.0, 3.0, 4.0),
            _ => {
                w.fail("a custom field needs its function: set it in code".into());
                return;
            }
        };
    }
    let scalar = |w: &mut Walker, name: &str, p: &mut Prop<f32>, range: (f32, f32)| {
        prop(w, &format!("{at}.{name}"), p, &[range], Input::NodeAge);
    };
    match field {
        Field::Gravity(g) => value(w, at, g, &[(-20.0, 20.0)]),
        Field::LinearDrag(k) => w.float(format!("{at}.k"), (0.0, 10.0), k),
        Field::Air { wind, rate } => {
            value(w, &format!("{at}.wind"), wind, &[(-20.0, 20.0)]);
            scalar(w, "rate", rate, (0.0, 10.0));
        }
        Field::Radial {
            center,
            strength,
            radius,
            falloff,
            approach,
            bounds,
        } => {
            value(w, &format!("{at}.center"), center, &[(-5.0, 5.0)]);
            center_follow(w);
            scalar(w, "strength", strength, (-20.0, 20.0));
            w.float(format!("{at}.radius"), (0.0, 10.0), radius);
            keys(
                w,
                &format!("{at}.falloff"),
                falloff,
                &[(0.0, 1.0)],
                Input::ParticleAgeNorm,
            );
            w.float(format!("{at}.approach"), (0.0, 10.0), approach);
            if *approach < 0.0 {
                *approach = 0.0;
            }
            bounds_params(w, at, bounds);
        }
        Field::Vortex {
            center,
            axis,
            strength,
            pull,
            radius,
            falloff,
            bounds,
        } => {
            value(w, &format!("{at}.center"), center, &[(-5.0, 5.0)]);
            center_follow(w);
            value(w, &format!("{at}.axis"), axis, &[(-1.0, 1.0)]);
            scalar(w, "strength", strength, (-20.0, 20.0));
            scalar(w, "pull", pull, (-20.0, 20.0));
            w.float(format!("{at}.radius"), (0.0, 10.0), radius);
            keys(
                w,
                &format!("{at}.falloff"),
                falloff,
                &[(0.0, 1.0)],
                Input::ParticleAgeNorm,
            );
            bounds_params(w, at, bounds);
        }
        Field::Noise {
            strength,
            frequency,
            scroll,
            seed,
            bounds,
        } => {
            scalar(w, "strength", strength, (0.0, 20.0));
            w.float(format!("{at}.frequency"), (0.0, 4.0), frequency);
            value(w, &format!("{at}.scroll"), scroll, &[(-2.0, 2.0)]);
            w.int(format!("{at}.seed"), 0, 1000, false, seed);
            bounds_params(w, at, bounds);
        }
        Field::Jitter { strength, rate } => {
            scalar(w, "strength", strength, (0.0, 20.0));
            scalar(w, "rate", rate, (0.0, 10.0));
        }
        Field::Plane {
            point,
            normal,
            restitution,
            friction,
            kill,
        } => {
            value(w, &format!("{at}.point"), point, &[(-5.0, 5.0)]);
            value(w, &format!("{at}.normal"), normal, &[(-1.0, 1.0)]);
            w.float(format!("{at}.restitution"), (0.0, 1.0), restitution);
            w.float(format!("{at}.friction"), (0.0, 1.0), friction);
            w.toggle(format!("{at}.kill"), false, kill);
        }
        Field::Kill { bounds, inside } => {
            bounds_params(w, at, bounds);
            w.toggle(format!("{at}.inside"), false, inside);
        }
        Field::Custom(c) => value(w, &format!("{at}.params"), &mut c.params, &[(-10.0, 10.0)]),
        Field::Dust { center, radius } => {
            value(w, &format!("{at}.center"), center, &[(-10.0, 10.0)]);
            center_follow(w);
            w.float(format!("{at}.radius"), (0.0, 50.0), radius);
        }
        // SFX-265.
        Field::Orbit {
            center,
            axis,
            radius,
            speed,
            pull,
            band,
            bounds,
        } => {
            value(w, &format!("{at}.center"), center, &[(-5.0, 5.0)]);
            center_follow(w);
            value(w, &format!("{at}.axis"), axis, &[(-1.0, 1.0)]);
            scalar(w, "radius", radius, (0.0, 10.0));
            scalar(w, "speed", speed, (-20.0, 20.0));
            w.float(format!("{at}.pull"), (0.0, 20.0), pull);
            if *pull < 0.0 {
                *pull = 0.0;
            }
            let mut on = band.is_some();
            if w.toggle(format!("{at}.band"), true, &mut on) {
                *band = match (on, *band) {
                    (true, Some(b)) => Some(b),
                    (true, None) => Some((0.0, 0.0)),
                    (false, _) => None,
                };
            }
            if let Some((low, high)) = band {
                w.float(format!("{at}.band.low"), (-5.0, 5.0), low);
                w.float(format!("{at}.band.high"), (-5.0, 5.0), high);
            }
            bounds_params(w, at, bounds);
        }
    }
}

/// Whether a vector follows one of the instance's target points (SFX-236), at `path`: a choice
/// of [`FOLLOWS`]; a target adds or changes the vector's follow in `follow`, `off` removes it.
fn follow_choice(
    w: &mut Walker,
    path: String,
    follow: &mut Vec<crate::target::Follow>,
    point: crate::target::FollowPoint,
) {
    use crate::target::{MAX_TARGETS, set_target, target_of};
    let current = target_of(follow, point).map_or(0, |t| (t as usize + 1).min(MAX_TARGETS));
    if let Some(k) = w.choice(path, FOLLOWS, current, false)
        && k != current
    {
        set_target(follow, point, k.checked_sub(1).map(|t| t as u32));
    }
}

/// A field's bounds (SFX-094) at `<at>.bounds`.
fn bounds_params(w: &mut Walker, at: &str, b: &mut Bounds) {
    let kind = match b {
        Bounds::Everywhere => 0,
        Bounds::Sphere { .. } => 1,
        Bounds::Box { .. } => 2,
    };
    if let Some(k) = w.choice(format!("{at}.bounds"), BOUNDS, kind, true)
        && k != kind
    {
        *b = match k {
            0 => Bounds::Everywhere,
            1 => Bounds::Sphere {
                center: Vec3::ZERO,
                radius: 3.0,
            },
            _ => Bounds::Box {
                center: Vec3::ZERO,
                half_extents: Vec3::splat(2.0),
            },
        };
    }
    match b {
        Bounds::Everywhere => {}
        Bounds::Sphere { center, radius } => {
            value(w, &format!("{at}.bounds.center"), center, &[(-5.0, 5.0)]);
            w.float(format!("{at}.bounds.radius"), (0.0, 10.0), radius);
        }
        Bounds::Box {
            center,
            half_extents,
        } => {
            value(w, &format!("{at}.bounds.center"), center, &[(-5.0, 5.0)]);
            value(
                w,
                &format!("{at}.bounds.half_extents"),
                half_extents,
                &[(0.0, 10.0)],
            );
        }
    }
}

/// A look's numbers (SFX-075) at `<n>.look.<name>`: a built-in look's every number in its
/// order (a number the definition leaves out is its default, and is written once set), a look
/// of the app's own the numbers the definition holds.
fn look_params(w: &mut Walker, n: &str, a: &mut crate::emitter::Appearance) {
    if !w.enters(&format!("{n}.look")) {
        return;
    }
    match crate::look::find(&a.look) {
        Some(spec) => {
            for p in spec.params {
                let path = format!("{n}.look.{}", p.name);
                let target = w.targets(&path);
                let mut v = a.params.get(p.name).copied().unwrap_or(p.default);
                w.float(path, p.range, &mut v);
                if target {
                    a.params.insert(p.name.to_string(), v);
                }
            }
        }
        None => {
            for (name, v) in a.params.iter_mut() {
                let range = (0.0, (v.abs() * 2.0).max(1.0));
                w.float(format!("{n}.look.{name}"), range, v);
            }
        }
    }
}

/// A set of modifiers (SFX-062) under `at` (`effect` or an emitter's name): `at.quick.color.r`…,
/// `at.quick.color_strength`, `at.quick.hue`, `.saturation`, `.brightness`, `.size`, `.length`,
/// `.length_lifetime`, `.density`, `.lifetime`, `.light`. Setting a colour component turns a
/// zero strength to 1, so picking a colour recolours (SFX-063).
fn quick(w: &mut Walker, at: &str, q: &mut Quick) {
    use crate::quick::bounds;
    let base = format!("{at}.quick");
    if !w.enters(&base) {
        return;
    }
    let mut picked = false;
    for (i, c) in ["r", "g", "b"].iter().enumerate() {
        picked |= w.bounded(
            format!("{base}.color.{c}"),
            (0.0, 1.0),
            bounds::COLOR,
            &mut q.color[i],
        );
    }
    if picked && q.color_strength == 0.0 {
        q.color_strength = 1.0;
    }
    w.bounded(
        format!("{base}.color_strength"),
        (0.0, 1.0),
        bounds::STRENGTH,
        &mut q.color_strength,
    );
    w.bounded(
        format!("{base}.hue"),
        (-180.0, 180.0),
        bounds::HUE,
        &mut q.hue,
    );
    w.bounded(
        format!("{base}.saturation"),
        (0.0, 2.0),
        bounds::SATURATION,
        &mut q.saturation,
    );
    for (name, typical, x) in [
        ("brightness", (0.0, 4.0), &mut q.brightness),
        ("size", (0.0, 4.0), &mut q.size),
        ("length", (0.0, 4.0), &mut q.length),
    ] {
        w.bounded(format!("{base}.{name}"), typical, bounds::FACTOR, x);
    }
    w.bounded(
        format!("{base}.length_lifetime"),
        (0.0, 1.0),
        bounds::SHARE,
        &mut q.length_lifetime,
    );
    for (name, x) in [
        ("density", &mut q.density),
        ("lifetime", &mut q.lifetime),
        ("light", &mut q.light),
    ] {
        w.bounded(format!("{base}.{name}"), (0.0, 4.0), bounds::FACTOR, x);
    }
}

/// A named control's value (SFX-066): `control.<name>` for a slider (refused outside its
/// range), `control.<name>.r`/`.g`/`.b` for a colour; then its spread (SFX-273):
/// `control.<name>.vary` for a slider, `control.<name>.vary.hue` and `.vary.saturation` for a
/// colour.
fn control(w: &mut Walker, c: &mut Control) {
    let at = format!("control.{}", c.name);
    if !w.enters(&at) {
        return;
    }
    match &mut c.kind {
        ControlKind::Slider {
            min, max, value, ..
        } => {
            let (lo, hi) = (*min, *max);
            // SFX-272: a whole slider keeps the value rounded (refused outside the range first).
            if w.bounded(at.clone(), (lo, hi), (lo, hi), value) && c.whole {
                *value = value.round().clamp(lo, hi);
            }
            let span = (hi - lo).max(0.0);
            w.bounded(
                format!("{at}.vary"),
                (0.0, span * 0.5),
                (0.0, span),
                &mut c.vary.amount,
            );
        }
        ControlKind::Color { value, .. } => {
            for (i, comp) in ["r", "g", "b"].iter().enumerate() {
                w.bounded(
                    format!("{at}.{comp}"),
                    (0.0, 1.0),
                    crate::quick::bounds::COLOR,
                    &mut value[i],
                );
            }
            w.bounded(
                format!("{at}.vary.hue"),
                (0.0, 30.0),
                (0.0, 180.0),
                &mut c.vary.hue,
            );
            w.bounded(
                format!("{at}.vary.saturation"),
                (0.0, 0.5),
                (0.0, 1.0),
                &mut c.vary.saturation,
            );
        }
    }
}

/// A field's property for [`props_mut`]: its name, ranges and value.
type FieldProp<'a> = (&'static str, &'static [(f32, f32)], &'a mut Prop<f32>);

/// A property of a definition to edit as a curve (SFX-025), by its value type.
#[derive(Debug)]
pub enum PropMut<'a> {
    Scalar(&'a mut Prop<f32>),
    Vec3(&'a mut Prop<Vec3>),
    Vec4(&'a mut Prop<Vec4>),
}

/// One property of [`props_mut`]: its path (the same as [`params`]' prefix), emitter, group,
/// suggested value range per component and whether it is a linear RGBA colour.
#[derive(Debug)]
pub struct PropEntry<'a> {
    pub path: String,
    pub emitter: Option<usize>,
    pub group: &'static str,
    pub ranges: &'static [(f32, f32)],
    pub color: bool,
    pub prop: PropMut<'a>,
}

/// Every property of `def` in [`params`]' order (each light layer's, then each emitter's rate,
/// lifetime, speed, size, colour and custom channels), to edit in place (SFX-025).
pub fn props_mut<'a>(def: &'a mut EffectDef) -> Vec<PropEntry<'a>> {
    let mut out = Vec::new();
    for (i, l) in def.lights.iter_mut().enumerate() {
        let group = LIGHT_GROUPS[i.min(MAX_LIGHT_LAYERS - 1)];
        let LightDef {
            color,
            intensity,
            range,
            radius,
            spread,
            ..
        } = l;
        out.push(PropEntry {
            path: format!("lights[{i}].color"),
            emitter: None,
            group,
            ranges: &[(0.0, 4.0)],
            color: false,
            prop: PropMut::Vec3(color),
        });
        let mut scalar = |what: &str, ranges: &'static [(f32, f32)], p: &'a mut Prop<f32>| {
            out.push(PropEntry {
                path: format!("lights[{i}].{what}"),
                emitter: None,
                group,
                ranges,
                color: false,
                prop: PropMut::Scalar(p),
            })
        };
        scalar("intensity", &[(0.0, 1_000_000.0)], intensity);
        scalar("range", &[(0.0, 50.0)], range);
        scalar("radius", &[(0.0, 2.0)], radius);
        match spread {
            LightSpread::Axis { length } => scalar("spread.length", &[(0.0, 10.0)], length),
            LightSpread::Emitter {
                softness, falloff, ..
            } => {
                scalar("spread.softness", &[(0.0, 1.0)], softness);
                scalar("spread.falloff", &[(0.0, 1.0)], falloff);
            }
            _ => {}
        }
    }
    for (i, e) in def.emitters.iter_mut().enumerate() {
        let EmitterDef {
            name,
            rate,
            per_distance,
            lod_scale,
            max_live,
            animate,
            lifetime,
            speed,
            size,
            color,
            fields,
            custom,
            appearance,
            ..
        } = e;
        let n = name.as_str();
        /// A scalar property at `path` in `group`.
        fn scalar<'a>(
            out: &mut Vec<PropEntry<'a>>,
            path: String,
            i: usize,
            group: &'static str,
            ranges: &'static [(f32, f32)],
            p: &'a mut Prop<f32>,
        ) {
            out.push(PropEntry {
                path,
                emitter: Some(i),
                group,
                ranges,
                color: false,
                prop: PropMut::Scalar(p),
            })
        }
        for (what, group, ranges, p) in [
            ("rate", "rate", &[(0.0, 2000.0)], rate),
            ("per_distance", "rate", &[(0.0, 50.0)], per_distance),
            ("lifetime", "lifetime", &[(0.0, 5.0)], lifetime),
            ("speed", "speed", &[(0.0, 50.0)], speed),
            ("size", "size", &[(0.0, 5.0)], size),
        ] {
            scalar(&mut out, format!("{n}.{what}"), i, group, ranges, p);
        }
        // SFX-163, SFX-164: the optional count factor and live cap.
        if let Some(p) = lod_scale {
            scalar(
                &mut out,
                format!("{n}.lod_scale.value"),
                i,
                "rate",
                &[(0.0, 1.0)],
                p,
            );
        }
        // SFX-165: the animations' values.
        for (k, a) in animate.iter_mut().enumerate() {
            scalar(
                &mut out,
                format!("{n}.animate[{k}].value"),
                i,
                "animate",
                &[(-100.0, 100.0)],
                &mut a.value,
            );
        }
        if let Some(p) = max_live {
            scalar(
                &mut out,
                format!("{n}.max_live.value"),
                i,
                "rate",
                &[(0.0, 4096.0)],
                p,
            );
        }
        out.push(PropEntry {
            path: format!("{n}.color"),
            emitter: Some(i),
            group: "color",
            ranges: COLOR,
            color: true,
            prop: PropMut::Vec4(color),
        });
        // SFX-091..SFX-093: the fields' properties.
        for (f, field) in fields.iter_mut().enumerate() {
            let props: Vec<FieldProp<'a>> = match field {
                Field::Air { rate, .. } => vec![("rate", &[(0.0, 10.0)], rate)],
                Field::Radial { strength, .. } => vec![("strength", &[(-20.0, 20.0)], strength)],
                Field::Noise { strength, .. } => vec![("strength", &[(0.0, 20.0)], strength)],
                Field::Vortex { strength, pull, .. } => vec![
                    ("strength", &[(-20.0, 20.0)], strength),
                    ("pull", &[(-20.0, 20.0)], pull),
                ],
                Field::Jitter { strength, rate } => vec![
                    ("strength", &[(0.0, 20.0)], strength),
                    ("rate", &[(0.0, 10.0)], rate),
                ],
                // SFX-265.
                Field::Orbit { radius, speed, .. } => vec![
                    ("radius", &[(0.0, 10.0)], radius),
                    ("speed", &[(-20.0, 20.0)], speed),
                ],
                _ => Vec::new(),
            };
            for (what, ranges, p) in props {
                scalar(
                    &mut out,
                    format!("{n}.fields[{f}].{what}"),
                    i,
                    "fields",
                    ranges,
                    p,
                );
            }
        }
        // SFX-342: the shade stack's ramp.
        if let Some(sh) = &mut appearance.shade {
            out.push(PropEntry {
                path: format!("{n}.shade.ramp"),
                emitter: Some(i),
                group: "appearance",
                ranges: COLOR,
                color: true,
                prop: PropMut::Vec4(&mut sh.ramp),
            });
        }
        for ch in custom.iter_mut() {
            out.push(PropEntry {
                path: format!("{n}.custom.{}", ch.name),
                emitter: Some(i),
                group: "custom",
                ranges: &[(0.0, 1.0)],
                color: false,
                prop: PropMut::Vec4(&mut ch.value),
            });
        }
    }
    out
}

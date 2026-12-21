//! The capability catalogue (spec `simple_effects.md` SFX-300..SFX-303): every building block an
//! effect is made of (looks, emitter shapes, fields, facings, blends, inputs, curve kinds, the
//! optional parts an emitter or an effect can switch on, …) as plain data, with where it is set,
//! what it does and its parameters, so a command line (`simple_effects_editor kit`) or an agent
//! can learn what exists without reading the sources. [`uses`] says which blocks a definition
//! uses (to find examples among the presets) and [`suggest`] the names nearest a misspelt one.
//!
//! The parameters of a block are not written here: they are the parameter tree's ([`crate::param`],
//! explained by [`crate::doc`]) for a probe emitter with the block chosen, so a new parameter
//! shows up in the catalogue by itself. Pure: no I/O.

use crate::effect::EffectDef;
use crate::emitter::EmitterDef;
use crate::param::{self, ParamKind};
use std::collections::BTreeSet;

/// One parameter of a capability, as the parameter tree explains it.
#[derive(Debug, Clone, PartialEq)]
pub struct CapParam {
    /// The path below the capability's prefix (`radius`, `half_angle`, `scale.x`, …).
    pub name: String,
    pub title: String,
    pub description: String,
    pub unit: String,
    /// The value a new block starts with (an index for a choice, 0/1 for a toggle).
    pub default: f32,
    /// A typical range, none for toggles and choices.
    pub typical: Option<(f32, f32)>,
    /// The names of a choice, empty otherwise.
    pub choices: Vec<String>,
}

/// One building block (SFX-300).
#[derive(Debug, Clone, PartialEq)]
pub struct Capability {
    /// Its group: `look`, `shape`, `field`, `facing`, … (see [`KINDS`]).
    pub kind: &'static str,
    pub name: String,
    /// What it is and does, in a sentence or a few.
    pub description: String,
    /// Where it is set: a parameter path with `EMITTER`, `PROP`, `I` (an index) standing for
    /// the emitter's name, a property's path and a list index (`EMITTER.fields[I].kind=orbit`).
    pub set: String,
    /// Its parameters (empty when it has none).
    pub params: Vec<CapParam>,
}

impl Capability {
    /// `kind.name`, the key [`find`] and the command line take.
    pub fn key(&self) -> String {
        format!("{}.{}", self.kind, self.name)
    }
}

/// The groups of the catalogue in its order, each with what it is.
pub const KINDS: &[(&str, &str)] = &[
    ("look", "What a particle's quad looks like (EMITTER.look)."),
    (
        "shape",
        "Where an emitter's particles start and which way they head (EMITTER.shape).",
    ),
    (
        "field",
        "A force acting on the particles' velocity (EMITTER.fields[I].kind).",
    ),
    ("facing", "How a particle's quad turns (EMITTER.facing)."),
    ("blend", "How particles mix into the image (EMITTER.blend)."),
    (
        "simulation",
        "Where an emitter's particles are simulated (EMITTER.simulation).",
    ),
    (
        "motion",
        "How an emitter's particles move (EMITTER.motion).",
    ),
    (
        "space",
        "Where an emitter's particles live (EMITTER.space).",
    ),
    (
        "field_space",
        "The frame gravity and wind point in (EMITTER.field_space).",
    ),
    (
        "emission",
        "How an emitter counts and places its particles (EMITTER.emission).",
    ),
    ("strip", "What a ribbon runs through (EMITTER.strip)."),
    (
        "ribbon_uv",
        "How a texture runs along a ribbon (EMITTER.ribbon_uv).",
    ),
    (
        "trigger",
        "What a child emitter spawns at (EMITTER.trigger).",
    ),
    (
        "sort",
        "The order an emitter's particles are drawn in (EMITTER.sort).",
    ),
    (
        "resolution",
        "The size an emitter is drawn at (EMITTER.resolution).",
    ),
    (
        "mesh_shape",
        "The mesh a mesh particle draws (EMITTER.mesh.shape).",
    ),
    (
        "shade_source",
        "The pattern a shade layer makes (EMITTER.shade.layers[I].source).",
    ),
    (
        "shade_op",
        "How a shade layer joins the layers before it (EMITTER.shade.layers[I].op).",
    ),
    (
        "light_spread",
        "Where a light layer's lights stand (lights[I].spread).",
    ),
    (
        "light_shape",
        "The shape of an emitter-shaped light layer (lights[I].spread.shape).",
    ),
    ("curve", "How a property's value is given (PROP.kind)."),
    ("input", "What a curve reads on its x axis (PROP.input)."),
    (
        "interp",
        "How a curve runs from one key to the next (PROP.keys[I].interp).",
    ),
    (
        "loop",
        "What a curve does outside its keys (PROP.before, PROP.after).",
    ),
    (
        "feature",
        "An optional part of an emitter or an effect, switched on by its parameter.",
    ),
];

/// One choice's sentence, by kind and name (the looks have theirs in [`crate::look`]).
const CHOICES: &[(&str, &str, &str)] = &[
    (
        "shade_source",
        "noise",
        "Three octaves of value noise, equalised: a threshold of 0.3 cuts about 30%.",
    ),
    (
        "shade_source",
        "cells",
        "The distance to the nearest random point (Voronoi): cracks, caustics, cells.",
    ),
    (
        "shade_source",
        "ridged",
        "Ridged noise: thin bright ridges for lightning, veins and energy.",
    ),
    ("shade_source", "stripes", "Soft bands across x."),
    (
        "shade_source",
        "hexagons",
        "A hexagon grid: 1 at the cells' centres, 0 on their edges.",
    ),
    ("shade_source", "gradient", "x, clamped to 0..1."),
    ("shade_source", "gradient_y", "y, clamped to 0..1."),
    ("shade_source", "solid", "1 everywhere."),
    (
        "shade_op",
        "multiply",
        "The product: patterns cut each other.",
    ),
    ("shade_op", "add", "The sum, clamped to 1."),
    ("shade_op", "max", "The brighter of the two."),
    ("shade_op", "min", "The darker of the two."),
    (
        "shade_op",
        "subtract",
        "The value before minus this one, clamped to 0.",
    ),
    (
        "shade_op",
        "screen",
        "1 - (1 - a)(1 - b): brightens without clipping.",
    ),
    (
        "shape",
        "point",
        "All particles start at the emitter's origin and head in any direction.",
    ),
    (
        "shape",
        "sphere",
        "In or on a ball or a shell (an inner radius), heading outward.",
    ),
    (
        "shape",
        "cone",
        "From a disc, within a cone around the emitter's -Z (an inner angle makes a hollow cone).",
    ),
    (
        "shape",
        "box",
        "In a box or on its faces (by area), heading by its aim.",
    ),
    (
        "shape",
        "disc",
        "On a disc or a ring across the emitter's -Z, heading by its aim.",
    ),
    ("shape", "line", "On a segment, heading by its aim."),
    (
        "shape",
        "mesh",
        "On a triangle list, by area (the adapter fills it from a mesh), heading by its aim.",
    ),
    ("field", "gravity", "A constant acceleration."),
    ("field", "drag", "Slows particles exponentially."),
    (
        "field",
        "air",
        "Velocity approaches a wind (drag toward a moving air).",
    ),
    (
        "field",
        "radial",
        "Pushes particles out from a centre or pulls them in.",
    ),
    ("field", "vortex", "Swirls particles around an axis."),
    ("field", "noise", "Curl-noise turbulence."),
    (
        "field",
        "jitter",
        "Random target velocities: an erratic, buzzing motion.",
    ),
    (
        "field",
        "plane",
        "Bounces particles off a plane or removes them there.",
    ),
    (
        "field",
        "kill",
        "Removes particles outside (or inside) a region.",
    ),
    (
        "field",
        "dust",
        "Freelancer's dust: removes particles outside a sphere and sets the age of those inside by their height through it.",
    ),
    (
        "field",
        "orbit",
        "Holds particles circling an axis at a radius.",
    ),
    (
        "facing",
        "camera",
        "A square facing the camera (the default).",
    ),
    (
        "facing",
        "velocity",
        "Stretched along the particle's motion: streaks, rain, sparks.",
    ),
    (
        "facing",
        "ribbon",
        "One band through the particles in birth order, or along the emitter's path or to a point: trails, beams, lightning.",
    ),
    (
        "facing",
        "axis",
        "Lying in a fixed plane of the world or the effect: ground rings, shockwaves, decals.",
    ),
    (
        "facing",
        "perp",
        "Lying across its motion: outward particles of a sphere tile a shell.",
    ),
    (
        "blend",
        "add",
        "Adds light: glows that never darken (the default).",
    ),
    (
        "blend",
        "premultiplied",
        "Adds light and covers what is behind by its alpha: bright, but not washed out to white.",
    ),
    (
        "blend",
        "alpha",
        "Covers what is behind by its alpha: smoke, dust, solid colour.",
    ),
    (
        "simulation",
        "cpu",
        "The core moves every particle each frame; every feature works.",
    ),
    (
        "simulation",
        "gpu",
        "A compute pass moves, ages and packs the particles: tens of thousands for the CPU cost of their births.",
    ),
    (
        "motion",
        "stepped",
        "The fields push each particle step by step (every field).",
    ),
    (
        "motion",
        "closed",
        "Gravity, drag and air move a particle by their exact solution: the same at any frame rate.",
    ),
    (
        "space",
        "world",
        "Once emitted a particle stays where the world puts it: smoke left behind a moving emitter.",
    ),
    (
        "space",
        "local",
        "Particles live in the effect's frame and move and turn with it.",
    ),
    (
        "field_space",
        "world",
        "Gravity and wind point the same way whatever the effect does.",
    ),
    (
        "field_space",
        "effect",
        "Gravity and wind turn with the effect.",
    ),
    (
        "emission",
        "carry",
        "The rate carries its fraction from frame to frame; bursts fire at their times.",
    ),
    (
        "emission",
        "alchemy",
        "Freelancer's emission arithmetic: the count from the time since the last emit, spread back along the path.",
    ),
    (
        "strip",
        "particles",
        "The band runs through the emitter's live particles, oldest first.",
    ),
    (
        "strip",
        "trail",
        "The band runs along the emitter's own recorded path (no particles).",
    ),
    (
        "strip",
        "beam",
        "The band runs from the emitter to a point in even segments (no particles); can crackle and branch.",
    ),
    (
        "ribbon_uv",
        "profile",
        "Across only: a round look draws the band's soft edge.",
    ),
    ("ribbon_uv", "stretch", "Once over the whole band."),
    ("ribbon_uv", "tile", "Repeating every few units."),
    ("trigger", "none", "An ordinary emitter."),
    (
        "trigger",
        "birth",
        "Spawns where another emitter's particles are born.",
    ),
    (
        "trigger",
        "death",
        "Spawns where another emitter's particles die: sparks bursting into smoke.",
    ),
    (
        "trigger",
        "every",
        "Spawns along another emitter's particles at an interval of their life: a puff trail behind every spark.",
    ),
    (
        "sort",
        "off",
        "The pool's order, oldest first (enough for additive particles).",
    ),
    (
        "sort",
        "back_to_front",
        "The farthest from the camera first: alpha-blended smoke layers by depth.",
    ),
    ("resolution", "full", "Drawn at the camera's size."),
    (
        "resolution",
        "half",
        "Drawn at half the camera's size and blended over the image: cheap large smoke.",
    ),
    (
        "resolution",
        "quarter",
        "Drawn at a quarter of the camera's size.",
    ),
    ("mesh_shape", "cube", "A cube of side 1."),
    ("mesh_shape", "sphere", "A sphere of diameter 1."),
    ("mesh_shape", "tetrahedron", "A tetrahedron."),
    (
        "mesh_shape",
        "shard",
        "A double pyramid 1 long on its Y axis, 0.3 across: splinters, glass.",
    ),
    (
        "mesh_shape",
        "asset",
        "The mesh at the emitter's mesh path (a glTF rock, a leaf).",
    ),
    (
        "mesh_shape",
        "disc",
        "A flat disc facing +Y, its UV as seen from above: portals, telegraphs.",
    ),
    (
        "mesh_shape",
        "ring",
        "A flat ring (an arc with a sweep below 1), UV around and across: slashes, rims.",
    ),
    (
        "mesh_shape",
        "tube",
        "An open tube, a cone with taper 1: pillars, beams, tornadoes, warp tunnels.",
    ),
    (
        "mesh_shape",
        "dome",
        "The upper half of a sphere: domes, blasts from the ground.",
    ),
    (
        "mesh_shape",
        "globe",
        "A sphere with UVs around and up: shields, orbs.",
    ),
    (
        "mesh_shape",
        "torus",
        "A torus: shockwave rings with thickness.",
    ),
    (
        "light_spread",
        "point",
        "All the layer's lights at its offset.",
    ),
    ("light_spread", "axis", "In a line along the effect's -Z."),
    (
        "light_spread",
        "particles",
        "On evenly picked live particles.",
    ),
    (
        "light_spread",
        "emitter",
        "Shaped like an emitter: a spot along a cone, a sphere, a disc or a tube.",
    ),
    (
        "light_spread",
        "bins",
        "Following the particles along the emitter's axis, one light per group.",
    ),
    (
        "light_spread",
        "per_particle",
        "A light on about every Nth particle.",
    ),
    (
        "light_shape",
        "auto",
        "The shape the emitter's own shape suggests.",
    ),
    ("light_shape", "cone", "A spot along a cone."),
    ("light_shape", "sphere", "Point lights on a sphere."),
    ("light_shape", "disc", "Point lights on a disc."),
    ("light_shape", "tube", "Point lights along a tube."),
    ("curve", "const", "One value."),
    (
        "curve",
        "curve",
        "A curve over one input (a particle's age, the intensity, …).",
    ),
    (
        "curve",
        "curve2",
        "A curve per value of a second input, blended between them: a life curve per throttle.",
    ),
    ("interp", "step", "Holds a key's value until the next key."),
    ("interp", "linear", "A straight line to the next key."),
    ("interp", "ease_in", "Starts slowly toward the next key."),
    ("interp", "ease_out", "Arrives slowly at the next key."),
    ("interp", "smooth", "Slow at both ends (smoothstep)."),
    (
        "interp",
        "ease_by_rise",
        "Eases in when the value rises and out when it falls.",
    ),
    (
        "interp",
        "ease_by_fall",
        "Eases out when the value rises and in when it falls.",
    ),
    (
        "interp",
        "hermite",
        "A smooth curve through the keys with tangents (automatic: Catmull-Rom).",
    ),
    ("interp", "bezier", "A cubic Bézier with weighted handles."),
    ("loop", "clamp", "Holds the end key's value."),
    ("loop", "repeat", "Repeats the keys."),
    (
        "loop",
        "repeat_offset",
        "Repeats the keys, each repeat starting where the last ended.",
    ),
    ("loop", "ping_pong", "Runs the keys forward, then back."),
    ("loop", "extrapolate", "Continues the end segment's slope."),
];

/// An optional part: its name, the parameter that switches it on (`EMITTER.…` or `effect.…`),
/// the value that does, the parameter tree's key of its explanation, and the prefix its
/// parameters sit under.
struct Feature {
    name: &'static str,
    set: &'static str,
    on: f32,
    doc: &'static str,
    prefix: &'static str,
}

const FEATURES: &[Feature] = &[
    Feature {
        name: "bursts",
        set: "EMITTER.bursts",
        on: 1.0,
        doc: "bursts",
        prefix: "EMITTER.bursts[0].",
    },
    Feature {
        name: "per_distance",
        set: "EMITTER.per_distance",
        on: 4.0,
        doc: "per_distance",
        prefix: "",
    },
    Feature {
        name: "lod_scale",
        set: "EMITTER.lod_scale",
        on: 1.0,
        doc: "lod_scale",
        prefix: "",
    },
    Feature {
        name: "max_live",
        set: "EMITTER.max_live",
        on: 1.0,
        doc: "max_live",
        prefix: "",
    },
    Feature {
        name: "animate",
        set: "EMITTER.animate",
        on: 1.0,
        doc: "animate",
        prefix: "EMITTER.animate[0].",
    },
    Feature {
        name: "mesh",
        set: "EMITTER.mesh",
        on: 1.0,
        doc: "mesh",
        prefix: "EMITTER.mesh.",
    },
    Feature {
        name: "self_shadow",
        set: "EMITTER.self_shadow",
        on: 1.0,
        doc: "self_shadow",
        prefix: "EMITTER.self_shadow.",
    },
    Feature {
        name: "shade",
        set: "EMITTER.shade",
        on: 1.0,
        doc: "shade",
        prefix: "EMITTER.shade.",
    },
    Feature {
        name: "bodies",
        set: "EMITTER.bodies",
        on: 1.0,
        doc: "bodies",
        prefix: "EMITTER.bodies.",
    },
    Feature {
        name: "obstacles",
        set: "EMITTER.obstacles",
        on: 1.0,
        doc: "obstacles",
        prefix: "EMITTER.obstacles.",
    },
    Feature {
        name: "events",
        set: "EMITTER.events.death",
        on: 1.0,
        doc: "events.death",
        prefix: "EMITTER.events.",
    },
    Feature {
        name: "spawn_effects",
        set: "EMITTER.spawn_effects",
        on: 1.0,
        doc: "spawn_effects",
        prefix: "EMITTER.spawn_effects[0].",
    },
    Feature {
        name: "near_fade",
        set: "EMITTER.near_fade.length",
        on: 1.0,
        doc: "near_fade.length",
        prefix: "EMITTER.near_fade.",
    },
    Feature {
        name: "soft",
        set: "EMITTER.soft",
        on: 0.5,
        doc: "soft",
        prefix: "",
    },
    Feature {
        name: "lit",
        set: "EMITTER.lit",
        on: 1.0,
        doc: "lit",
        prefix: "",
    },
    Feature {
        name: "rounded",
        set: "EMITTER.rounded",
        on: 1.0,
        doc: "rounded",
        prefix: "",
    },
    Feature {
        name: "screen_size",
        set: "EMITTER.screen_size",
        on: 1.0,
        doc: "screen_size",
        prefix: "",
    },
    Feature {
        name: "prewarm",
        set: "effect.prewarm",
        on: 2.0,
        doc: "prewarm",
        prefix: "",
    },
    Feature {
        name: "lights",
        set: "effect.lights",
        on: 1.0,
        doc: "lights",
        prefix: "lights[0].",
    },
];

/// The probe emitter's name: the catalogue's paths say `EMITTER` where it stands.
const PROBE: &str = "e";

fn probe() -> EffectDef {
    let mut def = EffectDef::new("probe");
    def.emitters.push(EmitterDef::new(PROBE));
    def
}

fn path(pattern: &str) -> String {
    pattern.replace("EMITTER", PROBE).replace("[I]", "[0]")
}

fn unpath(path: &str) -> String {
    match path.strip_prefix(&format!("{PROBE}.")) {
        Some(rest) => format!("EMITTER.{rest}"),
        None => path.to_string(),
    }
}

/// The parameters of `def` under `prefix` (but not `skip`), as the parameter tree explains them.
fn params_under(def: &EffectDef, prefix: &str, skip: &str) -> Vec<CapParam> {
    if prefix.is_empty() {
        return Vec::new();
    }
    param::params(def)
        .into_iter()
        .filter(|p| p.path.starts_with(prefix) && p.path != skip)
        .map(|p| CapParam {
            name: p.path[prefix.len()..].to_string(),
            title: p.title,
            description: p.description,
            unit: p.unit,
            default: p.value,
            typical: p.typical,
            choices: match p.kind {
                ParamKind::Choice(names) => names.iter().map(|n| n.to_string()).collect(),
                _ => Vec::new(),
            },
        })
        .collect()
}

/// The choices of a kind, in the parameter tree's order (`field` without `custom`, which needs
/// code; `input` with its eight app parameters).
pub fn choices(kind: &str) -> &'static [&'static str] {
    match kind {
        "look" => crate::look::NAMES,
        "shape" => param::SHAPES,
        "field" => param::FIELDS,
        "facing" => param::FACINGS,
        "blend" => param::BLENDS,
        "simulation" => param::SIMULATIONS,
        "lod_mode" => param::LOD_MODES,
        "motion" => param::MOTIONS,
        "space" => param::SPACES,
        "field_space" => param::FIELD_SPACES,
        "emission" => param::EMISSIONS,
        "strip" => param::STRIPS,
        "ribbon_uv" => param::RIBBON_UVS,
        "trigger" => param::TRIGGERS,
        "sort" => param::SORTS,
        "resolution" => param::RESOLUTIONS,
        "mesh_shape" => crate::mesh_particle::MESH_SHAPES,
        "shade_source" => crate::shade::SOURCES,
        "shade_op" => crate::shade::OPS,
        "light_spread" => param::SPREADS,
        "light_shape" => param::LIGHT_SHAPES,
        "curve" => param::PROP_KINDS,
        "input" => param::INPUTS,
        "interp" => param::INTERPS,
        "loop" => param::LOOPS,
        _ => &[],
    }
}

/// Where a kind's choice is set, and the probe's set-up and parameter prefix for one choice.
fn chosen(kind: &str, name: &str) -> (String, EffectDef, String, String) {
    let mut def = probe();
    let index = choices(kind).iter().position(|n| *n == name).unwrap_or(0) as f32;
    let mut put = |p: &str, v: f32| {
        // A probe's set-up path exists by construction (a test keeps every choice reachable).
        let _ = param::set(&mut def, &path(p), v);
    };
    let (set, prefix, skip) = match kind {
        "look" => ("EMITTER.look", "", ""),
        "shape" => {
            put("EMITTER.shape", index);
            ("EMITTER.shape", "EMITTER.shape.", "")
        }
        "field" => {
            put("EMITTER.fields", 1.0);
            put("EMITTER.fields[I].kind", index);
            (
                "EMITTER.fields[I].kind",
                "EMITTER.fields[I].",
                "EMITTER.fields[I].kind",
            )
        }
        "facing" => {
            put("EMITTER.facing", index);
            ("EMITTER.facing", "EMITTER.facing.", "")
        }
        "strip" => {
            put("EMITTER.facing", 2.0);
            put("EMITTER.strip", index);
            ("EMITTER.strip", "EMITTER.strip.", "")
        }
        "trigger" => {
            put("EMITTER.trigger", index);
            ("EMITTER.trigger", "EMITTER.trigger.", "")
        }
        "mesh_shape" => ("EMITTER.mesh.shape", "", ""),
        "shade_source" | "shade_op" => {
            put("EMITTER.shade", 1.0);
            let set = if kind == "shade_op" {
                "EMITTER.shade.layers[I].op"
            } else {
                "EMITTER.shade.layers[I].source"
            };
            put(set, index);
            (set, "", "")
        }
        "light_spread" => {
            put("effect.lights", 1.0);
            put("lights[I].spread", index);
            (
                "lights[I].spread",
                "lights[I].spread.",
                "lights[I].spread.shape",
            )
        }
        "light_shape" => ("lights[I].spread.shape", "", ""),
        "curve" => ("PROP.kind", "", ""),
        "input" => ("PROP.input", "", ""),
        "interp" => ("PROP.keys[I].interp", "", ""),
        "loop" => ("PROP.before", "", ""),
        k => {
            let set = format!("EMITTER.{k}");
            return (set, def, String::new(), String::new());
        }
    };
    (set.to_string(), def, path(prefix), path(skip))
}

fn choice_description(kind: &str, name: &str) -> String {
    if kind == "look" {
        return crate::look::find(name)
            .map(|l| l.description.to_string())
            .unwrap_or_default();
    }
    if kind == "input" {
        return crate::doc::input_named(name)
            .map(|i| crate::doc::input(i).description.to_string())
            .unwrap_or_default();
    }
    CHOICES
        .iter()
        .find(|(k, n, _)| *k == kind && *n == name)
        .map(|(_, _, d)| d.to_string())
        .unwrap_or_default()
}

fn look_params(name: &str) -> Vec<CapParam> {
    crate::look::find(name)
        .map(|l| {
            l.params
                .iter()
                .map(|p| CapParam {
                    name: p.name.to_string(),
                    title: p.title.to_string(),
                    description: p.description.to_string(),
                    unit: p.unit.to_string(),
                    default: p.default,
                    typical: Some(p.range),
                    choices: Vec::new(),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Every building block, kind by kind in [`KINDS`]' order and each kind's choices in the
/// parameter tree's order (SFX-300). `field.custom` is left out: it needs a function in code.
pub fn catalogue() -> Vec<Capability> {
    let mut out = Vec::new();
    for (kind, _) in KINDS {
        if *kind == "feature" {
            for f in FEATURES {
                let mut def = probe();
                let _ = param::set(&mut def, &path(f.set), f.on);
                let prefix = path(f.prefix);
                let skip = path(f.set);
                let mut params = params_under(&def, &prefix, &skip);
                if f.prefix.is_empty() {
                    params = params_under(&def, &skip, "")
                        .into_iter()
                        .filter(|p| p.name.is_empty() || p.name.starts_with('.'))
                        .map(|mut p| {
                            p.name = p.name.trim_start_matches('.').to_string();
                            p
                        })
                        .filter(|p| !p.name.is_empty())
                        .collect();
                }
                out.push(Capability {
                    kind,
                    name: f.name.to_string(),
                    description: crate::doc::base(f.doc).description.to_string(),
                    set: format!("{}={}", f.set, f.on),
                    params,
                });
            }
            continue;
        }
        for name in choices(kind) {
            if *kind == "field" && *name == "custom" {
                continue;
            }
            let (set, def, prefix, skip) = chosen(kind, name);
            let params = if *kind == "look" {
                look_params(name)
            } else {
                params_under(&def, &prefix, &skip)
            };
            out.push(Capability {
                kind,
                name: name.to_string(),
                description: choice_description(kind, name),
                set: format!("{set}={name}"),
                params: params
                    .into_iter()
                    .map(|mut p| {
                        p.name = unpath(&p.name);
                        p
                    })
                    .collect(),
            });
        }
    }
    out
}

/// The capability of a key (`look.wisp`, `field.orbit`, `feature.mesh`), or of a choice's bare
/// name when only one kind has it (`wisp`, `orbit`).
pub fn find(key: &str) -> Option<Capability> {
    let all = catalogue();
    if let Some(c) = all.iter().find(|c| c.key() == key) {
        return Some(c.clone());
    }
    let mut named = all.into_iter().filter(|c| c.name == key);
    match (named.next(), named.next()) {
        (Some(c), None) => Some(c),
        _ => None,
    }
}

/// The capabilities a definition uses, by emitter (SFX-301): each emitter's look, shape, field
/// kinds, facing, blend, simulation, motion, space, field frame, emission, strip (a ribbon's),
/// trigger, sort, resolution and mesh shape as chosen (the defaults included), the curve kinds,
/// inputs, interpolations and loops of its properties, and the features it has on; the effect's
/// own features under `None`. Keys as [`Capability::key`], sorted, each once per owner.
pub fn uses(def: &EffectDef) -> Vec<(Option<String>, Vec<String>)> {
    let ps = param::params(def);
    let mut out: Vec<(Option<String>, BTreeSet<String>)> = std::iter::once(None)
        .chain(def.emitters.iter().map(|e| Some(e.name.clone())))
        .map(|o| (o, BTreeSet::new()))
        .collect();
    let choice_of = |p: &param::Param| -> Option<&'static str> {
        match p.kind {
            ParamKind::Choice(names) => names.get(p.value as usize).copied(),
            _ => None,
        }
    };
    for p in &ps {
        let slot = p.emitter.map_or(0, |e| e + 1);
        let label = p.label.as_str();
        let set = &mut out[slot].1;
        let mut add = |kind: &str, name: &str| {
            set.insert(format!("{kind}.{name}"));
        };
        let last = label.rsplit('.').next().unwrap_or(label);
        let direct = match label {
            "look" | "shape" | "facing" | "blend" | "simulation" | "motion" | "space"
            | "field_space" | "emission" | "ribbon_uv" | "trigger" | "sort" | "resolution" => {
                Some(label)
            }
            "strip" => Some("strip"),
            "mesh.shape" => Some("mesh_shape"),
            _ => None,
        };
        if let (Some(kind), Some(name)) = (direct, choice_of(p)) {
            add(kind, name);
            continue;
        }
        if label.starts_with("fields[") && label.split('.').count() == 2 && last == "kind" {
            if let Some(name) = choice_of(p) {
                add("field", name);
            }
            continue;
        }
        if p.path.starts_with("lights[") {
            if p.path.ends_with("].spread") {
                if let Some(name) = choice_of(p) {
                    add("light_spread", name);
                }
            } else if p.path.ends_with(".spread.shape")
                && let Some(name) = choice_of(p)
            {
                add("light_shape", name);
            }
            continue;
        }
        match last {
            "kind" if matches!(p.kind, ParamKind::Choice(n) if n == param::PROP_KINDS) => {
                if let Some(name) = choice_of(p) {
                    add("curve", name);
                }
            }
            "input" | "outer" | "inner" => {
                if let Some(name) = choice_of(p) {
                    add("input", name);
                }
            }
            "interp" => {
                if let Some(name) = choice_of(p) {
                    add("interp", name);
                }
            }
            "before" | "after" => {
                if let Some(name) = choice_of(p) {
                    add("loop", name);
                }
            }
            _ => {}
        }
    }
    // The look is text, not a choice, in the parameter tree; features from the data.
    for (i, e) in def.emitters.iter().enumerate() {
        let set = &mut out[i + 1].1;
        let look =
            crate::look::find(&e.appearance.look).map_or(e.appearance.look.as_str(), |l| l.name);
        set.insert(format!("look.{look}"));
        let a = &e.appearance;
        let on = [
            ("bursts", !e.bursts.is_empty()),
            (
                "per_distance",
                e.per_distance != crate::prop::Prop::Const(0.0),
            ),
            ("lod_scale", e.lod_scale.is_some()),
            ("max_live", e.max_live.is_some()),
            ("animate", !e.animate.is_empty()),
            ("mesh", a.mesh.is_some()),
            ("self_shadow", a.self_shadow.is_some()),
            ("shade", a.shade.is_some()),
            ("bodies", e.bodies.is_some()),
            ("obstacles", e.obstacles.is_some()),
            ("events", e.events != Default::default()),
            ("spawn_effects", !e.spawn_effects.is_empty()),
            ("near_fade", a.near_fade != Default::default()),
            ("soft", a.soft > 0.0),
            ("lit", a.lit > 0.0),
            ("rounded", a.rounded > 0.0),
            ("screen_size", a.screen_size),
        ];
        for (name, yes) in on {
            if yes {
                set.insert(format!("feature.{name}"));
            }
        }
    }
    let effect = &mut out[0].1;
    for (name, yes) in [
        ("prewarm", def.prewarm > 0.0),
        ("lights", !def.lights.is_empty()),
    ] {
        if yes {
            effect.insert(format!("feature.{name}"));
        }
    }
    out.into_iter()
        .map(|(o, s)| (o, s.into_iter().collect()))
        .collect()
}

/// Whether a definition uses every key of `keys` (each in any emitter or the effect; a key that
/// names a capability by its bare name, `orbit`, matches any kind of that name) (SFX-301).
pub fn uses_all(def: &EffectDef, keys: &[&str]) -> bool {
    let used: BTreeSet<String> = uses(def).into_iter().flat_map(|(_, k)| k).collect();
    keys.iter().all(|k| {
        used.contains(*k)
            || used
                .iter()
                .any(|u| u.split_once('.').is_some_and(|(_, n)| n == *k))
    })
}

/// The emitters of a definition that use `key` (`None` for the effect's own feature).
pub fn users(def: &EffectDef, key: &str) -> Vec<Option<String>> {
    uses(def)
        .into_iter()
        .filter(|(_, k)| {
            k.iter()
                .any(|u| u == key || u.split_once('.').is_some_and(|(_, n)| n == key))
        })
        .map(|(o, _)| o)
        .collect()
}

/// The edit distance between two strings (insertions, deletions, substitutions), by chars.
pub fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = if ca == cb {
                prev
            } else {
                1 + prev.min(cur).min(row[j])
            };
            prev = cur;
        }
    }
    row[b.len()]
}

/// The most suggestions [`suggest`] gives.
pub const MAX_SUGGESTIONS: usize = 5;

/// The candidates nearest a misspelt `term` (SFX-303): those within an edit distance of 2 (3
/// for terms of 8 or more characters), or containing it or its last dotted part when it is at
/// least 3 characters long; nearest first, ties by name; at most [`MAX_SUGGESTIONS`]; never
/// `term` itself.
pub fn suggest<'a>(term: &str, candidates: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let limit = if term.chars().count() >= 8 { 3 } else { 2 };
    let tail = term.rsplit('.').next().unwrap_or(term);
    let mut scored: Vec<(usize, &str)> = candidates
        .into_iter()
        .filter(|c| *c != term)
        .filter_map(|c| {
            let d = distance(term, c);
            let contains = (term.len() >= 3 && c.contains(term))
                || (tail.len() >= 3 && c.rsplit('.').next().is_some_and(|t| t == tail));
            (d <= limit || contains).then_some((d, c))
        })
        .collect();
    scored.sort();
    scored.dedup();
    scored
        .into_iter()
        .take(MAX_SUGGESTIONS)
        .map(|(_, c)| c.to_string())
        .collect()
}

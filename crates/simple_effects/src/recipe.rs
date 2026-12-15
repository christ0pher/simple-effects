//! Recipes and archetypes (spec docs/spec.md SFX-314, SFX-315): a recipe is one emitter kept
//! as data (`*.recipe.ron`, an `EmitterDef`), taken into an effect with the simple panel's
//! knobs (`quick`: size, colour, density, …) set; an archetype is a starting effect made of
//! recipes with the usual controls (size, colour, amount) wired. Pure: the recipes come in as
//! definitions.

use crate::effect::EffectDef;
use crate::emitter::EmitterDef;
use crate::quick::{Control, ControlTarget, MapMode};
use glam::Vec3;

/// A recipe's knobs (SFX-314): the name, what it sets.
pub const KNOBS: &[(&str, &str)] = &[
    ("size", "× the particles' size (quick.size)"),
    ("density", "× the emission: rate and bursts (quick.density)"),
    ("lifetime", "× the particles' lifetime (quick.lifetime)"),
    ("length", "× how far they reach, by speed (quick.length)"),
    ("brightness", "× the colour's brightness (quick.brightness)"),
    ("hue", "degrees around the colour wheel (quick.hue)"),
    (
        "color",
        "R,G,B: every colour key takes this hue (quick.color, strength 1)",
    ),
    ("at", "X,Y,Z: the emitter's offset"),
];

/// One knob's value.
#[derive(Debug, Clone, PartialEq)]
pub enum KnobValue {
    Number(f32),
    Vec3(Vec3),
}

/// A recipe's emitter, named `name`, with `knobs` set (SFX-314): the numbers into its `quick`
/// (multiplying what the recipe has), a colour into `quick.color` at strength 1, `at` into its
/// offset. Anything a recipe cannot keep alone is dropped: a trigger on a parent, effects it
/// spawns, the events it sends. An unknown knob or a value of the wrong kind is refused.
pub fn instantiate(
    recipe: &EmitterDef,
    name: &str,
    knobs: &[(String, KnobValue)],
) -> Result<EmitterDef, String> {
    if let Some(why) = crate::structure::name_problem(&[], name, None) {
        return Err(why);
    }
    let mut e = recipe.clone();
    e.name = name.to_string();
    e.trigger = None;
    e.spawn_effects.clear();
    e.events = Default::default();
    for (k, v) in knobs {
        let q = &mut e.quick;
        match (k.as_str(), v) {
            ("size", KnobValue::Number(x)) => q.size *= x,
            ("density", KnobValue::Number(x)) => q.density *= x,
            ("lifetime", KnobValue::Number(x)) => q.lifetime *= x,
            ("length", KnobValue::Number(x)) => q.length *= x,
            ("brightness", KnobValue::Number(x)) => q.brightness *= x,
            ("hue", KnobValue::Number(x)) => q.hue += x,
            ("color", KnobValue::Vec3(c)) => {
                q.color = *c;
                q.color_strength = 1.0;
            }
            ("at", KnobValue::Vec3(p)) => e.offset = *p,
            (k, _) if KNOBS.iter().any(|(n, _)| *n == k) => {
                return Err(format!("knob {k}: the wrong kind of value"));
            }
            (k, _) => return Err(format!("no knob `{k}`")),
        }
    }
    Ok(e)
}

/// An archetype (SFX-315): a name, what it is, whether it loops, whether it needs to move to
/// show (a trail), and its recipes (the recipe, the emitter's name, its offset).
pub struct Archetype {
    pub name: &'static str,
    pub description: &'static str,
    pub looping: bool,
    pub moves: bool,
    pub parts: &'static [(&'static str, &'static str, [f32; 3])],
}

/// The archetypes (SFX-315).
pub const ARCHETYPES: &[Archetype] = &[
    Archetype {
        name: "impact",
        description: "a hit: a flash, a burst of sparks, a puff of smoke and a ring on the ground",
        looping: false,
        moves: false,
        parts: &[
            ("flash", "flash", [0.0, 0.0, 0.0]),
            ("spark_burst", "sparks", [0.0, 0.0, 0.0]),
            ("smoke_puff", "smoke", [0.0, 0.0, 0.0]),
            ("shockwave_ring", "ring", [0.0, 0.0, 0.0]),
        ],
    },
    Archetype {
        name: "loop",
        description: "something burning in place: embers, rising smoke and heat haze",
        looping: true,
        moves: false,
        parts: &[
            ("embers", "embers", [0.0, 0.0, 0.0]),
            ("smoke_column", "smoke", [0.0, 0.3, 0.0]),
            ("distortion_haze", "haze", [0.0, 0.3, 0.0]),
        ],
    },
    Archetype {
        name: "trail",
        description: "a moving thing's trail: a ribbon and embers left behind",
        looping: true,
        moves: true,
        parts: &[
            ("ribbon_trail", "trail", [0.0, 0.0, 0.0]),
            ("embers", "embers", [0.0, 0.0, 0.0]),
        ],
    },
    Archetype {
        name: "aura",
        description: "around a body: a ring on the ground, glints and rising motes",
        looping: true,
        moves: false,
        parts: &[
            ("ground_ring", "ring", [0.0, 0.02, 0.0]),
            ("glint", "glints", [0.0, 0.8, 0.0]),
            ("embers", "motes", [0.0, 0.2, 0.0]),
        ],
    },
    Archetype {
        name: "projectile",
        description: "a bolt in flight: a glowing core, its ribbon and shed sparks",
        looping: true,
        moves: true,
        parts: &[
            ("core_glow", "core", [0.0, 0.0, 0.0]),
            ("ribbon_trail", "trail", [0.0, 0.0, 0.0]),
            ("embers", "sparks", [0.0, 0.0, 0.0]),
        ],
    },
    Archetype {
        name: "beam",
        description: "a beam from the origin to its target: a strand and a glow at its start",
        looping: true,
        moves: false,
        parts: &[
            ("beam_strand", "beam", [0.0, 0.0, 0.0]),
            ("core_glow", "source", [0.0, 0.0, 0.0]),
        ],
    },
    Archetype {
        name: "area",
        description: "a marked area: a ring on the ground, dust and glints over it",
        looping: true,
        moves: false,
        parts: &[
            ("ground_ring", "ring", [0.0, 0.02, 0.0]),
            ("ground_dust", "dust", [0.0, 0.0, 0.0]),
            ("glint", "glints", [0.0, 0.5, 0.0]),
        ],
    },
];

pub fn archetype(name: &str) -> Option<&'static Archetype> {
    ARCHETYPES.iter().find(|a| a.name == name)
}

/// An archetype's effect (SFX-315): each part the recipe `recipe(part)` gives (refused when
/// one is missing), named and placed as the archetype says; a one-shot of `duration` seconds
/// (default 1.5) or, for a looping archetype, a loop of that period
/// ([`crate::intent::make_loop`]: bursts that fire once repeat every period); the effect `scale` times as big
/// ([`crate::intent::rescale`]); colour, size and amount controls on the effect's simple panel
/// (`effect.quick.color` set, `effect.quick.size` and `effect.quick.density` multiplied, 0.25
/// to 4); with `color`, that colour at strength 1.
pub fn build(
    arch: &Archetype,
    name: &str,
    recipe: &dyn Fn(&str) -> Option<EmitterDef>,
    scale: f32,
    duration: Option<f32>,
    color: Option<Vec3>,
) -> Result<EffectDef, String> {
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(format!(
            "an effect's name is ASCII letters, digits, _ and - (its file's name), not `{name}`"
        ));
    }
    if let Some(d) = duration
        && !(d.is_finite() && d > 0.0)
    {
        return Err(format!("the duration must be above 0, not {d}"));
    }
    let mut def = EffectDef::new(name);
    def.description = format!(
        "A starting {} ({}), made of recipes by `kit new`: tune it.",
        arch.name, arch.description
    );
    def.provenance = "original: assembled from this library's recipes".into();
    def.preview_height = 1.0;
    for (r, emitter, at) in arch.parts {
        let base = recipe(r).ok_or_else(|| format!("no recipe `{r}`"))?;
        let e = instantiate(
            &base,
            emitter,
            &[("at".into(), KnobValue::Vec3(Vec3::from(*at)))],
        )?;
        def.emitters.push(e);
    }
    def.duration = Some(duration.unwrap_or(1.5));
    if arch.looping {
        def = crate::intent::make_loop(&def);
    }
    let mut def = if (scale - 1.0).abs() > f32::EPSILON {
        crate::intent::rescale(&def, scale)?
    } else {
        def
    };
    let c = color.unwrap_or(Vec3::ONE);
    def.quick.color = c;
    def.quick.color_strength = if color.is_some() { 1.0 } else { 0.0 };
    let target = |path: &str, mode| ControlTarget {
        path: path.into(),
        mode,
        scale: 1.0,
        offset: 0.0,
    };
    def.controls.push(
        Control::color("color", "Colour", c)
            .describe("Every emitter's colour at its own brightness (effect.quick.color).")
            .target(target("effect.quick.color", MapMode::Set)),
    );
    def.controls.push(
        Control::slider("size", "Size", (0.25, 4.0), 1.0)
            .describe("× every particle's size (effect.quick.size).")
            .target(target("effect.quick.size", MapMode::Multiply)),
    );
    def.controls.push(
        Control::slider("amount", "Amount", (0.25, 4.0), 1.0)
            .describe("× how many particles every emitter makes (effect.quick.density).")
            .target(target("effect.quick.density", MapMode::Multiply)),
    );
    Ok(def)
}

/// Every emitter of `def` that glows (added or premultiplied, not alpha blended) coloured by
/// the ramp `palette` over its life, at its colour's own peak brightness (at least 1)
/// (SFX-315).
pub fn paint(def: &mut EffectDef, palette: &crate::ramp::Palette) {
    for e in &mut def.emitters {
        if e.appearance.blend == crate::emitter::Blend::Alpha {
            continue;
        }
        let peak = crate::stats::peak4(&e.color);
        let own = peak.x.max(peak.y).max(peak.z).max(1.0);
        let ramp_peak = palette
            .keys
            .iter()
            .map(|(_, [r, g, b, _])| r.max(*g).max(*b))
            .fold(1.0f32, f32::max);
        e.color = palette.prop(own / ramp_peak);
    }
}

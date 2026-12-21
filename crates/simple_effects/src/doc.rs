//! What every parameter means (spec `simple_effects.md` SFX-032): a readable title, a
//! description of what it is and does, its unit and a typical range, derived from the
//! parameter's path and the definition's data, so an editor or a command line can explain any
//! value of any effect. Effect-specific notes (a custom channel's description) come from the
//! definition itself (SFX-033).

use crate::effect::EffectDef;
use crate::param::{INPUTS, Param, ParamKind};
use crate::prop::Input;
use std::collections::BTreeMap;

/// A property's or value's explanation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Doc {
    pub title: &'static str,
    pub description: &'static str,
    pub unit: &'static str,
}

const fn d(title: &'static str, description: &'static str, unit: &'static str) -> Doc {
    Doc {
        title,
        description,
        unit,
    }
}

/// The meaning of each input a curve can read (the axes of intensity, LOD, ages and params).
pub fn input(i: Input) -> Doc {
    match i {
        Input::Intensity => d(
            "Intensity",
            "How strongly the effect runs, set by the app each frame (a throttle, a charge, a \
             wind strength). Curves over it make the effect grow with it.",
            "0..1",
        ),
        Input::Lod => d(
            "Level of detail",
            "The app's quality factor. It scales every emission count (rate and bursts) and can \
             drive curves, e.g. bigger, fewer particles at a low LOD.",
            "0..1",
        ),
        Input::NodeAge => d(
            "Effect age",
            "Seconds since the effect started (or restarted). Curves over it animate the whole \
             effect in time, e.g. a flash that fades.",
            "s",
        ),
        Input::ParticleAgeNorm => d(
            "Particle age",
            "A particle's age over its lifetime: 0 at birth, 1 when it dies. Curves over it \
             shape each particle's life (size, colour, custom channels).",
            "fraction of life",
        ),
        Input::Param(_) => d(
            "App parameter",
            "A free input the app sets each frame (EffectInputs::params[k]); its meaning is the \
             app's.",
            "app-defined",
        ),
        Input::Speed => d(
            "Particle speed",
            "A particle's speed over its emitter's speed range: 0 at or below the range's start, \
             1 at or above its end. Curves over it make fast particles bigger, longer or \
             brighter (a curve of curves over speed and particle age keeps a life curve per \
             speed).",
            "fraction of the speed range",
        ),
        Input::Strip => d(
            "Along the ribbon",
            "A ribbon joint's place along its band: 0 at the source (the newest joint, or the \
             emitter for a trail or beam) to 1 at the tail, by length. Curves over it taper a \
             trail or fade its colour towards its end; other emitters read 0.",
            "fraction of the band",
        ),
    }
}

/// The input a name of [`INPUTS`] means.
pub fn input_named(name: &str) -> Option<Input> {
    INPUTS.iter().position(|n| *n == name).map(|i| match i {
        0 => Input::Intensity,
        1 => Input::Lod,
        2 => Input::NodeAge,
        3 => Input::ParticleAgeNorm,
        k if k >= 5 + crate::prop::MAX_PARAMS => Input::Strip,
        k if k >= 4 + crate::prop::MAX_PARAMS => Input::Speed,
        k => Input::Param((k - 4) as u8),
    })
}

/// The explanation of a property or plain value by its key (the label up to its sub-parts:
/// `rate`, `shape.half_angle`, `custom`, `light.intensity`, …).
pub fn base(key: &str) -> Doc {
    match key {
        "duration" => d(
            "Duration",
            "How long the emitters emit. After it no particle is born and the effect ends once \
             the last one dies. 0 means forever.",
            "s (0 = forever)",
        ),
        "prewarm" => d(
            "Prewarm",
            "How long the effect has already been playing when it starts, so a loop begins \
             full instead of empty: rain already in the air, snow already on the ground. The \
             first update plays these seconds first, in steps of 1/60 s (at most 600: 10 s), \
             where the effect stands and with its inputs then; nothing those steps would \
             report (events, spawned effects) happens. It costs that many updates at once \
             (the GPU plays those of an emitter it simulates, unless an animation or a curve \
             over the effect's age drives that emitter). Seen when the effect starts: restart \
             it after a change. Does nothing in an effect with a duration.",
            "s (0 = starts empty)",
        ),
        "preview_height" => d(
            "Preview height",
            "How high above the floor the editor and the gallery show the effect's origin: \
             where the origin is meant to be, a hit at a body's middle (about 1), a nozzle, a \
             portal's centre; 0 for an effect on the ground or on a surface. Only previews read \
             it: a game places the effect with its entity's transform and the particles are \
             the same at any height. The editor's view setting lift overrides it for a session.",
            "units above the floor",
        ),
        "style" => d(
            "Style",
            "Which version of its family the effect is: particles (0), or shader (1), a version \
             that draws the same thing mostly with shaded surfaces (the shade stack on quads or \
             surface meshes). A game asks for the family by its particles version's name and \
             plays the version in its preferred style (EffectStyle); both versions keep the \
             same controls, so either can stand in. Set the family's name with the text \
             effect.family (empty: the effect's own name). Nothing in the particles reads it.",
            "particles / shader",
        ),
        "lights" => d(
            "Light layers",
            "How many light layers the effect casts. Each layer is its own set of lights \
             (a spot at the nozzle, lights following the particles, …) with its own colour, \
             intensity and spread; adding one adds a warm point light.",
            "layers",
        ),
        "variants" => d(
            "Variants",
            "How many different looks the instances of the effect take when its controls have a \
             spread (vary): each instance picks one from its seed, and each varied control takes \
             an evenly spaced share of its spread per variant. More variants, more variety; each \
             variant in use is one more baked copy of the effect (instances of one variant share \
             it). 1: every instance the same. Does nothing without a spread.",
            "variants",
        ),
        "light_budget" => d(
            "Light budget",
            "The most lights the effect may cast over all its layers. Lights cost shading \
             time on everything they reach; an edit that would cast more is refused.",
            "lights",
        ),
        "light.offset" => d(
            "Light offset",
            "Where the layer's light (or the first light of a spread) sits in the effect's \
             local space; an emitter-based spread adds it to the emitter's origin. Lights on \
             particles (particles, bins, per_particle) stand on their particles: the offset \
             only places those without one, dark.",
            "units",
        ),
        "light.color" => d(
            "Light colour",
            "The layer's colour, linear RGB. Along an axis or a tube it can change along the \
             plume (a curve over particle age = the place along the axis); on particles or \
             bins it is multiplied by their hue and read at their age.",
            "linear RGB",
        ),
        "light.intensity" => d(
            "Light intensity",
            "The luminous power of the layer's lights together; each of n lights gets 1/n. \
             Bins and particle lights scale their share by their particles' brightness \
             (colour × alpha × size).",
            "lm",
        ),
        "light.range" => d(
            "Light range",
            "How far each light reaches; beyond it the light stops. An emitter-shaped light \
             with reach on adds the particles' reach.",
            "units",
        ),
        "light.radius" => d(
            "Light radius",
            "Each light's size as a spherical area light: softer, wider highlights on metal \
             and softer shadow edges. It does not spread the diffuse light (use more lights \
             for that). Bins and particle lights add their particles' spread or size.",
            "units",
        ),
        "light.count" => d(
            "Light count",
            "How many lights the layer casts: along an axis, over particles, the bins along \
             the plume, the per-particle cap, a disc's ring or a tube's length. A cone or \
             sphere emitter light is always one. More lights cost more to shade.",
            "lights",
        ),
        "light.smoothing" => d(
            "Light smoothing",
            "How long the lights take to follow their targets (an exponential time constant) \
             so lights on moving particles do not flicker; 0 follows at once.",
            "s",
        ),
        "light.spread" => d(
            "Light spread",
            "Where the layer's lights stand: point (all at the offset), axis (in a line along \
             the effect's -Z), particles (on evenly picked live particles), emitter (shaped \
             like an emitter: a spot along a cone, a sphere, disc or tube), bins (following \
             the particles along the emitter's axis, one light per group) or per_particle \
             (a light on about every Nth particle).",
            "",
        ),
        "light.spread.length" => d(
            "Light axis length",
            "How far along -Z the lights reach from the offset (the last light at the end). \
             Can grow with the intensity, like the plume.",
            "units",
        ),
        "light.spread.emitter" => d(
            "Light emitter",
            "The emitter the lights follow or take their shape from (its index in the effect).",
            "emitter index",
        ),
        "light.spread.shape" => d(
            "Light shape",
            "auto (a cone emitter up to 1.2 rad gives a spot, anything else a sphere), cone (a \
             spot light along the emission direction), sphere (one point light with the \
             emitter's radius), disc (lights on a ring) or tube (lights along the particles' \
             path).",
            "",
        ),
        "light.spread.softness" => d(
            "Spot softness",
            "How much wider than the cone's half angle the spot's outer edge is, so the light \
             reaches past the particles' cone and fades out softly.",
            "rad",
        ),
        "light.spread.falloff" => d(
            "Spot falloff",
            "How much narrower than its outer angle the spot's inner (full-strength) cone is: \
             a wider band where the light fades, a softer edge.",
            "rad",
        ),
        "light.spread.reach" => d(
            "Range from reach",
            "Add the particles' reach (speed × lifetime) to the range, so the light reaches as \
             far as the plume does.",
            "on/off",
        ),
        "light.spread.binning" => d(
            "Binning",
            "How the live particles are grouped along the emitter's axis: equal_count (each \
             light the same number of particles) or equal_length (each light an equal part \
             of the plume's length).",
            "",
        ),
        "light.spread.weight" => d(
            "Bin weight",
            "How a group's particles light it: sum (their summed brightness: denser groups \
             are brighter) or mean (their mean brightness: their look, not their number).",
            "",
        ),
        "light.spread.radius_scale" => d(
            "Radius from particles",
            "Adds this times the group's spread (the particles' RMS distance from their \
             centroid) or the particle's size to each light's radius, so it stays as diffuse \
             as what it stands for.",
            "×",
        ),
        "light.spread.every" => d(
            "Every Nth particle",
            "About one particle in N carries a light (those whose seed is a multiple of N, for \
             their whole life), at most the light count.",
            "particles",
        ),
        "enabled" => d(
            "On",
            "Whether the emitter emits and draws. Off, it spawns nothing and its particles are \
             gone at once (the other emitters show alone), its fields have nothing to move and \
             the light layers that follow it are dark; on again it starts from nothing.",
            "",
        ),
        "offset" => d(
            "Offset",
            "The emitter's origin in the effect's local space.",
            "units",
        ),
        "orientation" => d(
            "Orientation",
            "The rotation of the emitter's shape about its origin, Euler angles about x, then y, \
             then z, each about the already-turned axes: a cone turned to emit sideways, a box \
             tilted. 0: unturned.",
            "degrees",
        ),
        "emission" => d(
            "Emission",
            "carry: the rate carries its fraction from frame to frame and bursts fire at their \
             times. alchemy: the count is taken from the time since the emitter last emitted \
             (the fraction dropped), the bursts' counts join it, and the particles spread back \
             over that time and along the path to where it last emitted, inheriting its mean \
             velocity since then (Freelancer's effects).",
            "",
        ),
        "motion" => d(
            "Motion",
            "stepped: the fields push each particle step by step. closed: gravity, drag and air \
             move it by their exact solution, so where it is depends only on where it started \
             and its age, the same at any frame rate (and exactly bounded on the GPU); only \
             with gravity, drag, air of a constant rate, planes, kill regions and dust fields, \
             none animated (otherwise it moves stepped).",
            "",
        ),
        "field_space" => d(
            "Field frame",
            "world: gravity and wind point the same way whatever the effect does. effect: they \
             turn with the effect (smoke blown back along a turning ship, sparks falling toward \
             its floor).",
            "",
        ),
        "shape" => d(
            "Shape",
            "Where particles start and which way they go: point (at the origin, any \
             direction), sphere (in or on a ball or shell, outward), cone (from a disc, within a \
             cone around -Z), box (in or on a box), disc (on a disc or ring across -Z), line (on \
             a segment) or mesh (on a triangle list, by area). Box, disc, line and mesh head by \
             their aim.",
            "",
        ),
        "shape.radius" => d(
            "Shape radius",
            "The sphere's (outer) radius, the radius of the cone's start disc, or the disc's \
             outer radius.",
            "units",
        ),
        "shape.inner_radius" => d(
            "Inner radius",
            "The sphere's or disc's inner radius: particles start between it and the radius \
             (a shell, a ring; equal to the radius: a thin shell or a circle).",
            "units",
        ),
        "shape.surface" => d(
            "Surface only",
            "Start on the sphere's outer surface or the box's six faces (by area) instead of \
             anywhere inside.",
            "on/off",
        ),
        "shape.sampling" => d(
            "Sampling",
            "uniform (evenly over the volume and the solid angle) or linear (radii, distances \
             and angles drawn linearly between their bounds, denser near the centre and the \
             axis; a sphere's directions from a cube, normalised): the latter matches older \
             engines' emitters.",
            "",
        ),
        "shape.half_angle" => d(
            "Cone half angle",
            "How far from the cone's axis (-Z) a particle may head; 0 is a straight jet.",
            "rad",
        ),
        "shape.inner_angle" => d(
            "Cone inner angle",
            "How far from the axis a particle heads at least: between it and the half angle a \
             hollow cone (0: a full cone).",
            "rad",
        ),
        "shape.min_distance" => d(
            "Start distance min",
            "How far along its direction from the start disc a particle starts at least (with \
             the max: a shell sector of a sphere).",
            "units",
        ),
        "shape.max_distance" => d(
            "Start distance max",
            "How far along its direction a particle starts at most; 0 (with the min 0): on the \
             disc.",
            "units",
        ),
        "shape.half_extents" => d(
            "Box half size",
            "Half the box's size along each local axis (the box spans -h..h).",
            "units",
        ),
        "shape.start" => d("Line start", "Where the segment starts, local.", "units"),
        "shape.end" => d("Line end", "Where the segment ends, local.", "units"),
        "shape.aim" => d(
            "Aim",
            "Which way particles head: cone (within a cone of angles around -Z; 0..π is any \
             direction) or outward (along the surface's normal, from the box's centre, from the \
             disc's or line's axis).",
            "",
        ),
        "shape.aim.min_angle" => d(
            "Aim angle min",
            "The smallest angle from -Z a particle heads at.",
            "rad",
        ),
        "shape.aim.max_angle" => d(
            "Aim angle max",
            "The largest angle from -Z a particle heads at (π: any direction).",
            "rad",
        ),
        "shape.aim.sampling" => d(
            "Aim sampling",
            "uniform (evenly over the solid angle) or linear (evenly in the angle: denser \
             around -Z).",
            "",
        ),
        "offset.follow" => d(
            "Offset follows",
            "Whether the emitter's origin follows one of the effect instance's target points \
             (points in the world the app sets per instance, EffectTargets in Bevy): its \
             particles are then born at the target, a trail runs through it, a beam starts \
             there. Off, or while the app gives no such target: the offset as written.",
            "",
        ),
        "strip.to.follow" => d(
            "Beam end follows",
            "Whether the beam's far end follows one of the effect instance's target points (a \
             point in the world the app sets per instance, e.g. the entity an arc strikes): the \
             beam then runs from the emitter's origin to the target, wherever the effect \
             stands and however it is turned. Off, or while the app gives no such target: the \
             beam end as written.",
            "",
        ),
        "fields.center.follow" => d(
            "Field centre follows",
            "Whether this field's centre follows one of the effect instance's target points (a \
             point in the world the app sets per instance): a radial field then pulls toward \
             or pushes away from the target, a vortex turns around it. Off, or while the app \
             gives no such target: the centre as written.",
            "",
        ),
        "animate" => d(
            "Animations",
            "How many of its shape's and fields' numbers are driven by a property each update \
             (e.g. a cone's radius growing over the effect's age): each has a path (the number's \
             parameter without the emitter's name, e.g. shape.radius) and a value.",
            "animations",
        ),
        "animate.value" => d(
            "Animated value",
            "The value its number takes each update: a constant or a curve, usually over \
             node_age (the particle inputs read 0).",
            "as its number",
        ),
        "lod_scale" => d(
            "LOD curve",
            "On: the factor on this emitter's counts (rate, per distance, bursts, child events) \
             is the property below, usually a curve over the LOD input, in place of the LOD \
             itself: e.g. keep a smoke's density until the LOD falls below half, then thin it \
             fast. Off: the LOD (0..1) as it is.",
            "",
        ),
        "lod_scale.value" => d(
            "LOD factor",
            "The factor on this emitter's counts: a curve over the LOD input (0 none, 1 all).",
            "×",
        ),
        "lod_mode" => d(
            "LOD mode",
            "scale: the level of detail (or the LOD curve) scales this emitter's counts, and its \
             particles live out as they would. pause: all or nothing: above 0 it emits as at \
             full detail, and at 0 its particles stop where they are and are not drawn (the \
             effect can sleep), going on when the level rises. For a surface that lives as long \
             as its effect (a shader-first effect's mesh), which a lower count never removes.",
            "",
        ),
        "max_live" => d(
            "Live cap",
            "On: the emitter holds at most this many live particles, a property that can change \
             over the effect's age (e.g. many at the start, few later); an update emits only up \
             to it. Off: the capacity alone.",
            "",
        ),
        "max_live.value" => d(
            "Live cap",
            "The most live particles the emitter may hold now (a curve over node_age to change it \
             over time); never above the capacity.",
            "particles",
        ),
        "per_distance" => d(
            "Per distance",
            "Particles born per unit of distance the emitter travels, before the LOD factor, \
             on top of the rate and the bursts: a trail or smoke as dense however fast its \
             emitter moves, and none while it stands still. Spread evenly along the path.",
            "particles/unit",
        ),
        "speed_range.min" => d(
            "Speed range start",
            "The speed curves over particle speed read as 0.",
            "units/s",
        ),
        "speed_range.max" => d(
            "Speed range end",
            "The speed curves over particle speed read as 1.",
            "units/s",
        ),
        "rate" => d(
            "Rate",
            "Particles born per second, before the LOD factor. The fraction of a particle is \
             carried to the next frame, and a frame's particles are spread along the \
             emitter's path.",
            "particles/s",
        ),
        "bursts" => d(
            "Bursts",
            "How many bursts the emitter fires: a number of particles at once at a time, \
             optionally repeating.",
            "bursts",
        ),
        "bursts.time" => d(
            "Burst time",
            "When the burst fires, in the effect's age.",
            "s",
        ),
        "bursts.count" => d(
            "Burst count",
            "Particles the burst emits at once (times the LOD).",
            "particles",
        ),
        "bursts.repeat" => d(
            "Burst repeat",
            "Fire again every this many seconds after the first time; 0 fires once.",
            "s (0 = once)",
        ),
        "bursts.repeat_jitter" => d(
            "Repeat jitter",
            "How late in its repeat interval each firing may come, at random: 0 on the beat, \
             1 anywhere in the interval. Uneven pulses.",
            "0..1 of repeat",
        ),
        "bursts.count_jitter" => d(
            "Count jitter",
            "How much each firing's count varies at random: count · (1 ± count_jitter).",
            "0..1",
        ),
        "capacity" => d(
            "Capacity",
            "The most live particles the emitter holds; emission stops at it. It sizes the \
             GPU buffer, so changing it rebuilds the effect.",
            "particles",
        ),
        "lifetime" => d(
            "Lifetime",
            "How long a particle lives (with speed: how long the trail is).",
            "s",
        ),
        "lifetime_jitter" => d(
            "Lifetime jitter",
            "Random spread of the lifetime: each particle lives lifetime × (1 ± jitter).",
            "fraction",
        ),
        "speed" => d(
            "Speed",
            "Start speed along the shape's direction.",
            "units/s",
        ),
        "speed_jitter" => d(
            "Speed jitter",
            "Random spread of the speed: speed × (1 ± jitter).",
            "fraction",
        ),
        "palette.amount" => d(
            "Palette",
            "How much each particle's hue comes from a cosine palette base + swing·cos(2π(cycles·t + phase)), \
             t picked by its seed and age (0 off, 1 all); its brightness stays the colour's.",
            "0..1",
        ),
        "palette.seed" => d(
            "Palette by seed",
            "Palette: how far each particle's seed moves it along the palette (1: a random \
             spot each, so neighbours differ).",
            "turns",
        ),
        "palette.age" => d(
            "Palette by age",
            "Palette: how far a particle moves along the palette over its life.",
            "turns",
        ),
        "palette.base" => d(
            "Palette middle",
            "Palette: each channel's middle value.",
            "colour",
        ),
        "palette.swing" => d(
            "Palette swing",
            "Palette: how far each channel swings around its middle.",
            "colour",
        ),
        "palette.cycles" => d(
            "Palette frequency",
            "Palette: how many times each channel cycles along the palette.",
            "cycles",
        ),
        "palette.phase" => d(
            "Palette phase",
            "Palette: where each channel's cycle starts; channels apart in phase give \
             hues.",
            "turns",
        ),
        "blackbody.amount" => d(
            "Blackbody",
            "How much each particle's hue comes from a glowing body's temperature (0 off, 1 \
             all): deep red, orange, white, blue-white; its brightness stays the colour's.",
            "0..1",
        ),
        "blackbody.temperature" => d(
            "Temperature",
            "Blackbody: the temperature (1000 K deep red, 3000 K orange, 6500 K white, 15000 \
             K blue-white); a curve over the particle's age cools it.",
            "K",
        ),
        "wave.depth" => d(
            "Wave depth",
            "Glow waves: how dark the trough between two bright bands is (0 no waves, 1 to \
             black). Bands sweep through the particles by where they are.",
            "fraction",
        ),
        "wave.peak" => d(
            "Wave peak",
            "Glow waves: the brightness factor at a band's crest (1 no waves).",
            "factor",
        ),
        "wave.sharpness" => d(
            "Wave sharpness",
            "Glow waves: 1 wide soft bands, higher thin bright ones.",
            "exponent",
        ),
        "wave.rate" => d(
            "Wave rate",
            "Glow waves: bands passing a point per second; negative runs them inward or \
             backward.",
            "1/s",
        ),
        "wave.radial" => d(
            "Wave rings",
            "Glow waves: bands per unit of distance from the axis, so they sweep outward \
             (0: none outward).",
            "1/units",
        ),
        "wave.turns" => d(
            "Wave arms",
            "Glow waves: bands per turn around the axis (a whole number), so they sweep around \
             it; with rings a spiral.",
            "per turn",
        ),
        "wave.center" => d(
            "Wave centre",
            "Glow waves: the centre the rings and turns are measured from (local space).",
            "units",
        ),
        "wave.axis" => d(
            "Wave axis",
            "Glow waves: the axis the distance and the turn are measured about (local space).",
            "direction",
        ),
        "trigger" => d(
            "Spawned by",
            "Makes this a child emitter: besides its own rate and bursts it spawns particles \
             where another emitter's particles are born, die (sparks bursting into smoke when \
             they burn out), or pass each interval of their life (a puff trail behind every \
             spark). none: an ordinary emitter.",
            "",
        ),
        "trigger.parent" => d(
            "Parent emitter",
            "The emitter whose particles this one spawns at, by its place in the list (0 the \
             first). Not itself.",
            "emitter",
        ),
        "trigger.count" => d(
            "Per event",
            "Particles spawned at each event (times the density and LOD, like a burst). Each \
             starts at the parent particle, spread by this emitter's shape, and takes \
             inherited velocity of the parent particle's speed.",
            "particles",
        ),
        "trigger.every" => d(
            "Every",
            "Spawns at each n-th event only (1: each), counted since the effect started: 3 puts \
             particles at one parent death in three (the 1st, 4th, 7th, …), exactly, at any \
             density. Each interval a parent particle passes counts as one event.",
            "events",
        ),
        "events.birth" => d(
            "Report births",
            "The effect reports each particle this emitter emits as an event (a Bevy message \
             for the game: play a sound, spawn something), with its place and velocity in the \
             world. Off by default: events cost a little for every particle. Not for emitters \
             simulated on the GPU.",
            "",
        ),
        "events.death" => d(
            "Report deaths",
            "The effect reports each particle of this emitter that dies (its lifetime ends or a \
             kill region or plane takes it) as an event, with its last place and velocity in \
             the world: a spark that lands sets something alight. Not for emitters simulated \
             on the GPU.",
            "",
        ),
        "events.burst" => d(
            "Report bursts",
            "The effect reports each firing of this emitter's bursts as an event, with the \
             burst's index, the particles it emitted and the emitter's place: a sound on each \
             flash. Not for alchemy emission.",
            "",
        ),
        "spawn_effects" => d(
            "Spawned effects",
            "Rules that place a whole effect where this emitter's particles die, are born, or \
             where its bursts fire: a spark that lands leaves a scorch and a puff. The game spawns \
             each as its own effect that removes itself when finished: the spawned effect needs a \
             duration, or nothing is spawned (at most 256 spawned effects are alive at once). The effect's name is text: `ctl text E.spawn_effects[I].effect NAME`.",
            "rules",
        ),
        "spawn_effects.on" => d(
            "Spawn on",
            "The event the rule follows: each particle's birth, each particle's death, or each \
             burst firing. Not births or deaths of emitters simulated on the GPU.",
            "",
        ),
        "spawn_effects.every" => d(
            "Every",
            "Spawns at each n-th event (1: each), counted since the effect started: 5 places an \
             effect at one spark death in five.",
            "events",
        ),
        "spawn_effects.limit" => d(
            "Limit",
            "The most effects the rule spawns in one frame (0: none), so a cloud of particles \
             dying at once does not spawn hundreds of effects.",
            "per frame",
        ),
        "trigger.interval" => d(
            "Interval",
            "Every: how often along each parent particle's life one event happens.",
            "s",
        ),
        "response_jitter" => d(
            "Response jitter",
            "Random spread of how hard the force fields (gravity, radial, vortex, noise) push \
             each particle: push × (1 ± jitter), so particles at the same place race or lag \
             instead of moving in step. Drag and air act on all alike.",
            "fraction",
        ),
        "inherit_velocity" => d(
            "Inherited velocity",
            "The share of the emitter's own velocity a new particle takes (1: a ship's exhaust \
             moves with the ship).",
            "share",
        ),
        "size" => d(
            "Size",
            "The particle quad's size in world units, usually over the particle's life.",
            "units",
        ),
        "color" => d(
            "Colour",
            "The particle's linear RGBA colour, usually over its life. Values above 1 are HDR \
             and feed bloom; alpha fades it.",
            "linear RGBA",
        ),
        "rotation.min" | "rotation.max" => d(
            "Start rotation",
            "A particle's start rotation, uniform between min and max.",
            "rad",
        ),
        "spin.min" | "spin.max" => d(
            "Spin",
            "A particle's spin, uniform between min and max.",
            "rad/s",
        ),
        "obstacles" => d(
            "Obstacles",
            "Whether the particles react to moving obstacles the game puts in the effect (a \
             hand or a ship through fire or smoke, a physics body): pushed out of their way and \
             dragged along in their wake, so flames part around them and close behind. Off: \
             they pass through.",
            "",
        ),
        "obstacles.push" => d(
            "Obstacle push",
            "How far a particle inside an obstacle is moved out to its surface each step: 1 all \
             the way (the particles flow around it), 0 not at all.",
            "0..1",
        ),
        "obstacles.drag" => d(
            "Obstacle drag",
            "How fast a particle near an obstacle takes on its velocity: high values sweep \
             flames and smoke along behind something moving through them, 0 none.",
            "1/s",
        ),
        "obstacles.reach" => d(
            "Obstacle reach",
            "How far beyond an obstacle's surface its drag reaches, fading to nothing there.",
            "units",
        ),
        "bodies" => d(
            "Physics bodies",
            "Whether each particle is a physics body of its own (with the adapter's avian \
             feature): it bounces off what moves through the effect, off the floor and, with \
             each other on, off the other particles, one by one. The fields still push it. Costs \
             one physics body per particle: for emitters of a few hundred. Off: the particles \
             move as the effect steps them.",
            "",
        ),
        "bodies.radius" => d("Body radius", "Each particle's collision sphere.", "units"),
        "bodies.restitution" => d(
            "Body bounce",
            "How much of its speed into a surface a particle keeps bouncing off: 0 none, 1 all.",
            "0..1",
        ),
        "bodies.friction" => d(
            "Body friction",
            "How much a particle slows sliding along a surface.",
            "",
        ),
        "bodies.each_other" => d(
            "Bodies collide with each other",
            "Whether the particles bounce off each other (and off other effects' particle \
             bodies), or only off the world's other bodies.",
            "",
        ),
        "fields" => d(
            "Fields",
            "How many forces act on the particles' velocity, in order each frame.",
            "fields",
        ),
        "fields.kind" => d(
            "Field kind",
            "gravity (a constant acceleration), drag (slows particles exponentially), air \
             (velocity approaches a wind), radial (pushes out or pulls in), vortex (swirls \
             around an axis), noise (curl-noise turbulence), jitter (random target velocities), \
             plane (bounces or removes particles), kill (removes particles outside or inside a \
             region), custom (a function set in code), dust (Freelancer's: removes particles \
             outside a sphere and sets the age of those inside by their height through it) or \
             orbit (holds particles circling an axis at a radius).",
            "",
        ),
        "fields.air.wind" => d(
            "Wind",
            "The world-space velocity the particles approach (0: drag toward rest).",
            "units/s",
        ),
        "fields.air.rate" => d(
            "Air rate",
            "How fast the velocity approaches the wind: each frame it moves min(rate·dt, 1) of \
             the way.",
            "1/s",
        ),
        "fields.radial.center" => d(
            "Centre",
            "The centre the field pushes from or pulls to, local.",
            "units",
        ),
        "fields.radial.strength" => d(
            "Radial strength",
            "Positive pushes out, negative pulls in. With approach 0 an acceleration; with an \
             approach, the velocity it approaches per unit of distance from the centre.",
            "units/s² (approach: 1/s)",
        ),
        "fields.radial.radius" => d(
            "Radius",
            "The distance the falloff curve spans (0..1 of it); beyond it the falloff's end \
             value applies.",
            "units",
        ),
        "fields.radial.falloff" => d(
            "Falloff",
            "The strength's factor over the distance from the centre as a share of the radius.",
            "×",
        ),
        "fields.radial.approach" => d(
            "Approach",
            "0: a force. Above 0: the velocity approaches strength·falloff·(p − centre) at this \
             rate (min(rate·dt, 1) of the way each frame).",
            "1/s",
        ),
        "fields.vortex.center" => d("Centre", "A point on the vortex's axis, local.", "units"),
        "fields.vortex.axis" => d(
            "Axis",
            "The vortex's axis, local; particles swirl counter-clockwise seen from its tip.",
            "direction",
        ),
        "fields.vortex.strength" => d(
            "Swirl",
            "The acceleration around the axis (negative: clockwise).",
            "units/s²",
        ),
        "fields.vortex.pull" => d(
            "Pull",
            "The acceleration toward the axis (negative: away from it).",
            "units/s²",
        ),
        "fields.vortex.radius" => d(
            "Radius",
            "The distance from the axis the falloff curve spans.",
            "units",
        ),
        "fields.vortex.falloff" => d(
            "Falloff",
            "Swirl and pull's factor over the distance from the axis as a share of the radius.",
            "×",
        ),
        // SFX-265: the orbit field.
        "fields.orbit.center" => d(
            "Centre",
            "A point on the orbit's axis, local; with a band its heights are measured from it.",
            "units",
        ),
        "fields.orbit.axis" => d(
            "Axis",
            "The axis the particles circle, local; a positive speed turns them \
             counter-clockwise seen from its tip.",
            "direction",
        ),
        "fields.orbit.radius" => d(
            "Orbit radius",
            "The circle's distance from the axis the particles are held at.",
            "units",
        ),
        "fields.orbit.speed" => d(
            "Orbit speed",
            "How fast the particles circle the axis (negative: clockwise seen from its tip); \
             a turn takes 2π/speed seconds.",
            "rad/s",
        ),
        "fields.orbit.pull" => d(
            "Orbit pull",
            "How fast a particle off the circle (or out of the band) comes to it: its \
             distance from it shrinks by exp(−pull·t), the same at any frame rate; 0 keeps \
             its distance from the axis. Acts as strongly at any distance: limit it with \
             bounds.",
            "1/s",
        ),
        "fields.orbit.band" => d(
            "Height band",
            "Off: the particles move along the axis as they would (gravity, their speed: a \
             helix). On: they are drawn into the heights between low and high along the axis \
             from the centre (both the same: a flat ring).",
            "",
        ),
        "fields.orbit.band.low" => d(
            "Band low",
            "The band's lowest height along the axis from the centre.",
            "units",
        ),
        "fields.orbit.band.high" => d(
            "Band high",
            "The band's highest height along the axis from the centre.",
            "units",
        ),
        "fields.noise.strength" => d(
            "Turbulence",
            "The turbulence's acceleration along the curl of a noise: swirling, \
             divergence-free motion like smoke.",
            "units/s²",
        ),
        "fields.noise.frequency" => d(
            "Frequency",
            "How fine the swirls are: about 1/frequency units across.",
            "1/unit",
        ),
        "fields.noise.scroll" => d(
            "Scroll",
            "How the noise pattern moves over time, so still particles keep stirring.",
            "noise units/s",
        ),
        "fields.noise.seed" => d(
            "Noise seed",
            "Picks the pattern, with the effect's seed.",
            "seed",
        ),
        "fields.jitter.strength" => d(
            "Jitter",
            "The largest random velocity a particle approaches each frame.",
            "units/s",
        ),
        "fields.jitter.rate" => d(
            "Jitter rate",
            "How fast the velocity approaches the random one: min(rate·dt, 1) of the way.",
            "1/s",
        ),
        "fields.plane.point" => d("Plane point", "A point on the plane, local.", "units"),
        "fields.plane.normal" => d(
            "Plane normal",
            "The side particles stay on, local.",
            "direction",
        ),
        "fields.plane.restitution" => d(
            "Restitution",
            "The share of the speed into the plane a bounce keeps (1: elastic).",
            "0..1",
        ),
        "fields.plane.friction" => d(
            "Friction",
            "The share of the speed along the plane a bounce loses.",
            "0..1",
        ),
        "fields.plane.kill" => d(
            "Kill",
            "Remove a particle that crosses the plane instead of bouncing it.",
            "on/off",
        ),
        "fields.dust.center" => d(
            "Dust centre",
            "The centre of the dust field's sphere, in the effect's local space.",
            "units",
        ),
        "fields.dust.radius" => d(
            "Dust radius",
            "The dust field's sphere: particles outside it are removed; inside, a particle's age \
             becomes 10 × its height through the sphere along z (0 at the bottom, 1 at the top), \
             faded near the rim below the middle, so its curves over age read its place.",
            "units",
        ),
        "fields.kill.inside" => d(
            "Kill inside",
            "Remove the particles inside the bounds instead of those outside.",
            "on/off",
        ),
        "fields.bounds" => d(
            "Bounds",
            "Where the field acts: everywhere, in a sphere or in a box (local).",
            "",
        ),
        "fields.bounds.center" => d("Bounds centre", "The region's centre, local.", "units"),
        "fields.bounds.radius" => d("Bounds radius", "The sphere's radius.", "units"),
        "fields.bounds.half_extents" => d(
            "Bounds half size",
            "Half the box's size along each local axis.",
            "units",
        ),
        "fields.gravity" => d(
            "Gravity",
            "A constant acceleration added to every particle's velocity.",
            "units/s²",
        ),
        "fields.k" => d(
            "Drag",
            "Linear drag: velocity × exp(−k·dt) each frame; higher stops particles sooner.",
            "1/s",
        ),
        "fields.params" => d(
            "Custom field parameters",
            "The four numbers the custom field's function reads; their meaning is the \
             function's.",
            "field-defined",
        ),
        "custom" => d(
            "Custom channel",
            "A per-particle vec4 the emitter's shader reads by name, usually over the \
             particle's life.",
            "shader-defined",
        ),
        "facing" => d(
            "Facing",
            "How a particle's quad turns: camera (a square facing the camera), velocity \
             (stretched along its motion), ribbon (one band through the particles in the \
             order they were born, as a trail), axis (lying in a fixed plane: rings, decals) \
             or perp (lying across its motion: a sphere of outward particles tiles a shell).",
            "",
        ),
        "lit" => d(
            "Lit",
            "How much the scene's lights and its environment light the particles (0: unlit, \
             they glow by themselves; 1: lit like a matte surface seen from both sides, for \
             smoke and dust).",
            "0..1",
        ),
        "rounded" => d(
            "Rounded",
            "How round a lit particle is lit: 0 flat, a sheet lit the same all over; 1 a \
             ball, so a light from the side brightens that side of each particle (smoke with \
             shape). Only with lit above 0.",
            "0..1",
        ),
        "near_fade.start" => d(
            "Near fade start",
            "Where particles close to the camera have faded out completely, in their own sizes \
             of view depth: a puff 30 units wide with start 1 is gone within 30 units of the \
             camera. Only with a fade length above 0.",
            "sizes",
        ),
        "near_fade.length" => d(
            "Near fade length",
            "Near-camera fade: over how many of its own sizes beyond the start a particle fades \
             in, so big smoke or dust flown through dissolves instead of filling the screen \
             (and costs no fill rate). 0: off, drawn at any depth.",
            "sizes",
        ),
        "resolution" => d(
            "Resolution",
            "The size the emitter is drawn at: full, half or a quarter of the camera's, then \
             blended over the image with its edges kept. Much cheaper for large soft smoke and \
             dust that fill the screen; sharp sparks look blurred. Needs a camera with a depth \
             prepass and no MSAA, else drawn at full size.",
            "",
        ),
        "sort" => d(
            "Sort",
            "The order the particles are drawn in: off (the pool's, oldest first) or back to \
             front (the farthest from the camera first), so alpha-blended smoke and dust layer \
             by depth instead of the newest always on top. Costs a sort of the particles each \
             frame; additive particles do not need it. Ribbons keep their band's order; \
             emitters simulated on the GPU are sorted on the GPU.",
            "",
        ),
        "mesh" => d(
            "Mesh particles",
            "Each particle draws a small 3D mesh instead of a flat quad: debris, rocks, shards, \
             hail. The mesh sits at the particle, is scaled by its size, turned by its rotation \
             and lit by the scene like any surface, in the particle's colour. The facing, the \
             look, lit, rounded, soft, screen size, the near fade and the resolution are not \
             used; not with a ribbon facing.",
            "",
        ),
        "mesh.shape" => d(
            "Mesh shape",
            "The mesh each particle draws: cube (side 1), sphere (diameter 1), tetrahedron, \
             shard (a double pyramid 1 long on its Y axis, 0.3 across, for splinters and \
             glass), asset (the mesh at the emitter's mesh path, e.g. a rock from a glTF \
             file; ctl text E.mesh.path PATH), or a surface made for the shade stack: disc, \
             ring, tube (a cylinder, or a cone with taper 1), dome, globe (a sphere with UVs \
             around and up) or torus. Changing it rebuilds the emitter's draws.",
            "",
        ),
        "mesh.orient" => d(
            "Mesh orientation",
            "How each particle's mesh is turned: tumble (about its own random axis by its \
             rotation, so spin makes debris tumble), velocity (its Y axis along its velocity, \
             its X kept level, for shards and bolts flying point first and for discs, rings and \
             tubes aimed along an emitter's axis), upright (about the world's Y axis, \
             for things that stay upright) or camera (its Y axis toward the camera, so a disc \
             or a ring always faces the viewer).",
            "",
        ),
        "shade" => d(
            "Shade stack",
            "Draws the emitter with a surface shader described as data instead of its look: \
             layers of patterns (noise, cells, ridges, stripes, hexagons, gradients) tiled, \
             turned, twisted, panned and joined, eroded over each particle's life with a glowing \
             edge, masked, posterized and coloured through a gradient ramp. Each particle moves \
             the patterns by its seed. The look's numbers are ignored while it is on; switching \
             it on or off rebuilds the emitter's draws.",
            "",
        ),
        "shade.coords" => d(
            "Shade coordinates",
            "Where the layers start: uv (the quad's 0..1 across and up; a ribbon's across and \
             along its band) or polar (the angle about the centre in turns, and the distance from \
             it, 1 at an edge's middle) for swirls, rings and portals. In polar coordinates a \
             layer's x scale is rounded to a whole number so the pattern meets itself all the way \
             round.",
            "",
        ),
        "shade.seeded" => d(
            "Seeded patterns",
            "Each particle moves its layers by its own seed (up to 64 units), so no two puffs \
             share a pattern. Off: every particle shows the same pattern.",
            "",
        ),
        "shade.steps" => d(
            "Shade steps",
            "Posterizes the stack's value into this many flat bands, for a stylised, cel-shaded \
             look (0: off; else 2..16).",
            "bands",
        ),
        "shade.layers" => d(
            "Shade layers",
            "How many layers the stack has (1..4). Each is a pattern joined to the ones before it \
             by its op; a new layer starts as a copy of the last.",
            "layers",
        ),
        "shade.layers.source" => d(
            "Layer pattern",
            "The layer's pattern, 0..1: noise (three octaves of value noise, equalised so a \
             threshold of 0.3 cuts about 30%), cells (distance to the nearest random point: \
             cracks, caustics), ridged (thin bright ridges: lightning, veins), stripes (bands \
             across x), hexagons (1 at the cells' centres, 0 on their edges), gradient (x), \
             gradient_y (y) or solid (1).",
            "",
        ),
        "shade.layers.op" => d(
            "Layer op",
            "How the layer joins the value of the layers before it: multiply, add, max, min, \
             subtract or screen (1 - (1-a)(1-b)); each result is clamped to 0..1. The first \
             layer's op is not used.",
            "",
        ),
        "shade.layers.scale" => d(
            "Layer scale",
            "How many times the pattern repeats across the coordinates' x and y (a polar layer's \
             x is rounded to a whole number). Two noises at scales a power of two apart give \
             detail at two sizes.",
            "repeats",
        ),
        "shade.layers.rotate" => d(
            "Layer rotation",
            "Turns the layer's coordinates about their origin before they are panned and scaled.",
            "turns",
        ),
        "shade.layers.twist" => d(
            "Layer twist",
            "Turns the quad about its centre by this many turns per unit of distance from it \
             before the coordinates are taken: swirls, whirlpools and portals (negative turns the \
             other way).",
            "turns per unit radius",
        ),
        "shade.layers.pan" => d(
            "Layer pan",
            "Moves the pattern this far a second with the particle's age, in the coordinates' \
             units before scaling (polar: x in turns a second, y in radius units a second). Two \
             layers panned in different directions and multiplied is the classic moving energy.",
            "units/s",
        ),
        "shade.layers.flow" => d(
            "Layer flow",
            "Distorts the layer's coordinates by a noise this strong (in the layer's units): the \
             coordinates wobble with the pan, the flowing look of fire and water.",
            "layer units",
        ),
        "shade.layers.low" => d(
            "Layer low",
            "Levels: the pattern value that becomes 0 (with high, the value that becomes 1; \
             between them it is stretched, outside clamped; high below low inverts it).",
            "value",
        ),
        "shade.layers.high" => d(
            "Layer high",
            "Levels: the pattern value that becomes 1 (high equal to low makes a hard cut at that \
             value).",
            "value",
        ),
        "shade.erosion" => d(
            "Erosion",
            "Eats the stack away where its value is below a threshold that moves over each \
             particle's life (or follows the emitter's custom channel erode): dissolves, puffs \
             that burn away, slashes that vanish from tail to tip, with a glowing band along the \
             cut.",
            "",
        ),
        "shade.erosion.from" => d(
            "Erosion from",
            "The threshold at the particle's birth: 0 keeps everything, 1 nothing. A custom \
             channel named erode (its x) sets the threshold instead of from and to.",
            "fraction",
        ),
        "shade.erosion.to" => d(
            "Erosion to",
            "The threshold at the particle's death (eased from 'from' by the ease): 1 erodes \
             everything by the end of the life.",
            "fraction",
        ),
        "shade.erosion.ease" => d(
            "Erosion ease",
            "How the threshold moves from 'from' to 'to' over the life: linear, ease_in (slow, \
             then fast), ease_out (fast, then slow) or smooth.",
            "",
        ),
        "shade.erosion.softness" => d(
            "Erosion softness",
            "How soft the cut is, in the stack's value: small for a crisp burning edge, larger \
             for a soft fade.",
            "value",
        ),
        "shade.erosion.edge" => d(
            "Erosion edge",
            "The width of the glowing band along the cut, in the stack's value (0: no band).",
            "value",
        ),
        "shade.erosion.edge_color" => d(
            "Edge colour",
            "The colour of the band along the cut (linear, may be brighter than 1), its alpha its \
             strength; not tinted by the particle's colour.",
            "linear RGBA",
        ),
        "shade.erosion.solid" => d(
            "Solid erosion",
            "Draws what the erosion keeps at full strength instead of at the stack's value: a \
             solid surface that dissolves, rather than a pattern that thins.",
            "",
        ),
        "shade.mask.radial" => d(
            "Radial mask",
            "Fades the quad out toward the circle through its edges' middles, over this much of \
             the radius (1: from the centre, 0: off, a square quad).",
            "fraction of radius",
        ),
        "shade.mask.edge" => d(
            "Edge mask",
            "Fades the quad out toward its left and right edges (a ribbon's sides) over this much \
             of the half width (0: off).",
            "fraction of half width",
        ),
        "shade.mask.intersect" => d(
            "Intersection glow",
            "Makes the surface glow where it comes within this distance of the scene behind it: \
             where a shield meets the ground or a wave hits a wall (0: off). Needs the camera's \
             depth prepass.",
            "units",
        ),
        "shade.mask.fresnel" => d(
            "Fresnel rim",
            "Shows a mesh's rim: where the surface turns away from the camera the stack shows, \
             where it faces the camera squarely only the fresnel floor does; the power sharpens \
             the rim (2: soft, 5: thin). For shields and holograms; 0 off. A quad faces the \
             camera squarely, so on one only the floor shows.",
            "power",
        ),
        "shade.mask.fresnel_floor" => d(
            "Fresnel floor",
            "How much of the stack shows where a surface with a fresnel rim faces the camera \
             squarely (0: only the rim, 1: everywhere).",
            "0..1",
        ),
        "shade.ramp" => d(
            "Shade ramp",
            "The colour of each stack value (a gradient map), times the particle's colour: a \
             constant tints, a curve over the value (its keys at 0..1) turns one grey pattern \
             into fire or ice, a curve of curves changes the ramp over the particle's life (its \
             outer keys at 0..1 of the life). Its inputs read particle_age.",
            "linear RGBA",
        ),
        "self_shadow" => d(
            "Self-shadow",
            "The particles shadow each other toward one light: a puff deep in the cloud or on \
             its far side from the light receives less of it, so smoke and clouds get depth \
             instead of being lit evenly. Only for lit particles (lit above 0); not for mesh \
             particles or sizes in pixels. Costs a small compute pass per frame.",
            "",
        ),
        "self_shadow.density" => d(
            "Shadow density",
            "How dark the cloud gets: the light one particle of full alpha lets through along \
             its middle is e^-density (1: about a third; 0: no shadow). Thin, sparse smoke \
             wants more, dense clouds less.",
            "optical depth",
        ),
        "self_shadow.light" => d(
            "Shadow light",
            "Where the shadowing light comes from, in the effect's space: a direction (toward \
             the light, e.g. 0,1,0 the sky above) or a point (a light inside or near the \
             effect, e.g. a fire under its smoke).",
            "",
        ),
        "self_shadow.cells" => d(
            "Shadow cells",
            "The shadow grid's cells per side around the particles: more shows finer shadow \
             detail and costs more (the cube of it).",
            "8..64",
        ),
        "mesh.scale" => d(
            "Mesh scale",
            "The mesh's scale on its own axes, times the particle's size (1,3,1 makes a cube a \
             long bar).",
            "×",
        ),
        "mesh.roughness" => d(
            "Roughness",
            "How rough the meshes' surface is: 0 shiny like polished metal or glass, 1 fully \
             matte like rock or ash.",
            "0..1",
        ),
        "mesh.metallic" => d(
            "Metallic",
            "How metallic the meshes' surface is: 0 stone, plastic or wood, 1 metal (its \
             reflections take the particle's colour).",
            "0..1",
        ),
        "mesh.emissive" => d(
            "Glow",
            "The light the meshes give off by themselves: their colour times this (0: none; \
             hot embers or molten debris glow at 2 to 5).",
            "×",
        ),
        "mesh.opaque" => d(
            "Opaque",
            "On: the meshes are solid, hide what is behind them and ignore the colour's alpha \
             (no sorting needed). Off: they blend as the emitter's blend mode, fading with the \
             colour's alpha.",
            "",
        ),
        "mesh.scale_jitter" => d(
            "Shape variation",
            "How much each particle's mesh is stretched or squashed on each of its own axes, so \
             no two rocks have the same proportions: 0.4 makes a cube anything from a flat slab \
             to a tall block (0: all alike).",
            "0..1",
        ),
        "mesh.shade_jitter" => d(
            "Shade variation",
            "How much each particle's colour (and glow) is darkened or lightened, so the pieces \
             are not all one tone (0: all alike).",
            "0..1",
        ),
        "mesh.rock" => d(
            "Rock surface",
            "A procedural rock surface: noise in each mesh's own frame mottles its colour and \
             bumps its surface, a different pattern on every particle, turning with it. No \
             image files needed.",
            "",
        ),
        "mesh.rock.scale" => d(
            "Grain",
            "The rock pattern's features per unit of the mesh (a unit cube is 1 across): 1 a few \
             large blotches, 3 stone, 10 fine grit.",
            "per unit",
        ),
        "mesh.rock.contrast" => d(
            "Mottling",
            "How much the rock pattern darkens and lightens the colour (0: one flat colour).",
            "0..1",
        ),
        "mesh.rock.bumps" => d(
            "Bumps",
            "How much the rock pattern bumps the surface, so the light catches a rough face \
             instead of a flat one (0: flat faces).",
            "0..1",
        ),
        "mesh.displace" => d(
            "Displacement",
            "Moves the mesh's points in and out along the surface by a noise sampled where each \
             point is (not at its texture coordinates, so a globe has no seam), scrolling over \
             the particle's age: a boiling fireball from a globe, a wobbling orb, a tornado's \
             waist from a tube. Give a surface enough segments and rings for the detail. Shapes \
             with hard edges (the cube) open at their edges.",
            "",
        ),
        "mesh.displace.amount" => d(
            "Amount",
            "How far a point moves at most at birth, in the mesh's own units (a globe is 1 \
             across), times the particle's size: out where the noise is high, in where it is \
             low (negative: the other way round).",
            "mesh units",
        ),
        "mesh.displace.end" => d(
            "Amount at the end",
            "The amount at the end of the life as a share of the amount at birth, linear over \
             the life: 1 steady, 0 settling to a smooth surface, 2 boiling up to twice.",
            "×",
        ),
        "mesh.displace.scale" => d(
            "Lumps",
            "The noise's features per unit of the mesh (a globe is 1 across): 1 a few broad \
             swells, 3 a boil, 10 a fine ripple.",
            "per unit",
        ),
        "mesh.displace.octaves" => d(
            "Detail",
            "How many layers of noise, each twice as fine and half as strong: 1 smooth lumps, \
             3 or 4 a ragged, billowing surface.",
            "1..4",
        ),
        "mesh.displace.pan" => d(
            "Scroll",
            "How fast the pattern moves through the mesh along this axis of the mesh's own \
             frame, in noise units a second (positive y: rising, as a boil or a flame).",
            "per s",
        ),
        "mesh.displace.seeded" => d(
            "Own pattern",
            "Each particle its own pattern (from its seed); off, every particle moves alike.",
            "",
        ),
        "mesh.volume" => d(
            "Volume",
            "Draws the particle as a ball of scrolling noise you see into, instead of its \
             surface: each pixel steps through the ball and adds up the density, coloured by \
             the shade stack's gradient over the density (a fireball, a cloud, a nebula with \
             depth). The ball is the largest a globe of the particle's proportions holds (its \
             narrowest axis); use a globe (or a cube) so it is drawn whole. Needs a shade stack (its layers, erosion and \
             masks are not used, only its gradient). The dearest look: one ball per particle.",
            "",
        ),
        "mesh.volume.steps" => d(
            "Steps",
            "How many samples each pixel takes through the ball: more is smoother and dearer \
             (16 to 32 is usual).",
            "1..64",
        ),
        "mesh.volume.density" => d(
            "Density",
            "How much light the densest part takes per radius of the ball: 1 a thin haze, 6 a \
             cloud, 30 nearly solid.",
            "per radius",
        ),
        "mesh.volume.scale" => d(
            "Lumps",
            "The noise's features per radius of the ball: 1 a few broad billows, 2 a cloud, 6 \
             fine wisps.",
            "per radius",
        ),
        "mesh.volume.octaves" => d(
            "Detail",
            "How many layers of noise, each twice as fine and half as strong: 1 smooth blobs, \
             3 or 4 ragged, billowing ones.",
            "1..4",
        ),
        "mesh.volume.pan" => d(
            "Scroll",
            "How fast the pattern moves through the ball along this axis, in noise units a \
             second (positive y: rising, as smoke or a flame).",
            "per s",
        ),
        "mesh.volume.coverage" => d(
            "Coverage",
            "How much of the ball the noise fills: 1 all of it (thin where the noise is low), \
             0.5 broken clouds with clear gaps, 0 nothing.",
            "0..1",
        ),
        "mesh.volume.end" => d(
            "Coverage at the end",
            "The coverage at the end of the life as a share of the coverage at birth, linear \
             over the life: 1 steady, 0 thinning away to nothing (a fireball burning out).",
            "×",
        ),
        "mesh.volume.edge" => d(
            "Soft edge",
            "How far in from the ball's sphere the density fades in, as a share of its radius: \
             0 a hard round edge, 0.5 a soft, ragged one.",
            "0..1",
        ),
        "mesh.volume.lod" => d(
            "Detail distance",
            "Beyond this distance from the camera the steps fall as this distance over the \
             camera's (to at least 4), so far balls cost less; 0 always all the steps.",
            "units",
        ),
        "mesh.volume.seeded" => d(
            "Own pattern",
            "Each particle its own pattern (from its seed); off, every ball looks alike.",
            "",
        ),
        "mesh.surface.segments" => d(
            "Segments",
            "How many columns a surface shape has around its axis: more is rounder (and more \
             vertices per particle).",
            "3..256",
        ),
        "mesh.surface.rings" => d(
            "Rings",
            "How many rows a surface shape has across: out from the centre of a disc, up a \
             tube or a dome, around a torus's tube. More is smoother.",
            "1..64",
        ),
        "mesh.surface.inner" => d(
            "Inner radius",
            "The hole of a ring or a torus, as a share of its outer radius (0: a ring becomes \
             a disc).",
            "0..0.95",
        ),
        "mesh.surface.sweep" => d(
            "Sweep",
            "How much of a whole turn a surface shape goes around, centred on its X axis: 1 a \
             whole ring or tube, less an arc (a sword slash), a curtain or a slice.",
            "turns",
        ),
        "mesh.surface.taper" => d(
            "Taper",
            "How much a tube narrows toward its top: 0 a cylinder, 1 a cone (a tractor beam, a \
             spotlight), below 0 a funnel widening upward (a tornado).",
            "-1..1",
        ),
        "soft" => d(
            "Soft edge",
            "Soft particles: a particle fades out over this distance in front of whatever is \
             behind it, so it never cuts a hard line into a floor, a hull or a planet (0: \
             off). Needs a camera with a depth prepass (the editor's has one).",
            "units",
        ),
        "facing.normal" => d(
            "Plane normal",
            "Axis facing: the direction the quads face; they lie in the plane across it (0,1,0: \
             flat on the ground, a shockwave ring or a decal; 0,0,1: an upright sheet facing \
             +Z).",
            "direction",
        ),
        "facing.viewing_angle_fade" => d(
            "Edge-on fade",
            "Perp facing: quads fade out as they turn edge-on to the camera, so a shell's rim \
             does not show lines. The alpha falls (squared) once the cosine between the quad's \
             normal and the view is below this; 0: off.",
            "",
        ),
        "space" => d(
            "Particles live in",
            "world: once emitted a particle stays where the world puts it (smoke left behind a \
             moving emitter). local: the particles live in the effect's own frame and move and \
             turn with it (a spinning vortex, a plume that stays rigid while its ship turns); \
             their fields act in that frame and they inherit no velocity.",
            "",
        ),
        "simulation" => d(
            "Simulated on",
            "cpu: the core moves every particle each frame (every feature; about 0.05 to 0.2 \
             microseconds a particle). gpu: a compute pass moves, ages and packs them, so a dense \
             emitter (tens of thousands of smoke or dust particles) costs the CPU only its \
             births. An emitter that needs its particles on the CPU (a ribbon, a light or a \
             child emitter following them, a custom field, a glow wave or a tint) and an app \
             without a GPU backend run it on the CPU all the same.",
            "",
        ),
        "facing.local" => d(
            "Turns with the effect",
            "Axis facing: on, the plane normal is in the effect's own space and turns with it \
             (a ring around a ship's hull); off, it stays fixed in the world (a ground decal).",
            "",
        ),
        "screen_size" => d(
            "Size in pixels",
            "On: the particle's size is in pixels on the screen, the same at any distance \
             (distant beacons, markers, sparks that must stay visible); off: in world units.",
            "",
        ),
        "strip" => d(
            "Ribbon through",
            "What the ribbon's band runs through: particles (its live particles, oldest first), \
             trail (the emitter's own path: its position recorded as it moves, the band \
             attached to it; no particles) or beam (a band from the emitter to a point, in \
             even segments; no particles).",
            "",
        ),
        "strip.length" => d(
            "Trail length",
            "How long the trail remembers the emitter's path; each joint's particle age runs \
             from 0 to this, so curves over particle age fade the trail towards its tail.",
            "s",
        ),
        "strip.spacing" => d(
            "Trail spacing",
            "How far the emitter moves before the trail records its position again (0: every \
             frame); shorter is smoother and uses more of the emitter's capacity.",
            "units",
        ),
        "strip.to" => d(
            "Beam end",
            "Where the beam ends, in the effect's own space. To reach a point the app chooses \
             per instance, let it follow a target (strip.to.follow).",
            "units",
        ),
        "strip.segments" => d(
            "Beam segments",
            "How many pieces the beam is made of (at most the emitter's capacity − 1); more let \
             curves along the ribbon change smoothly.",
            "",
        ),
        "strip.jitter" => d(
            "Beam jitter",
            "Whether the beam crackles: its joints between its two ends are thrown sideways by \
             a seeded noise chosen anew at the flicker rate, with an optional slow wander and \
             branches forking off it (lightning, electric arcs, energy tethers). The ends stay \
             where they are. Off: a straight beam.",
            "",
        ),
        "strip.jitter.amplitude" => d(
            "Jitter amplitude",
            "The most the crackle throws a joint off the beam's line, across it. More segments \
             make it finer, fewer coarser; well above a segment's length the band pinches \
             thin at its sharp bends.",
            "units",
        ),
        "strip.jitter.flicker" => d(
            "Jitter flicker",
            "How often a second the crackle and the branches are chosen anew: high values \
             flicker like lightning, low ones jump now and then, 0 keeps one fixed shape.",
            "1/s",
        ),
        "strip.jitter.taper" => d(
            "Jitter taper",
            "The share of the beam's length, from each end, over which the displacement grows \
             from nothing to its full size: 0 jagged right from the ends, 0.5 widest in the \
             middle.",
            "0..1",
        ),
        "strip.jitter.wander" => d(
            "Wander amplitude",
            "The most a slow, smooth sway moves a joint off the line, on top of the crackle (a \
             tether or an arc that drifts); most joints move about a third of it, as the sway \
             blends seeded points. 0 none.",
            "units",
        ),
        "strip.jitter.wander_scale" => d(
            "Wander scale",
            "The length of one bend of the wander along the beam: short for a wavy line, long \
             for one gentle bow.",
            "units",
        ),
        "strip.jitter.wander_speed" => d(
            "Wander speed",
            "How fast the wander drifts, in bends a second; 0 holds it still.",
            "1/s",
        ),
        "strip.jitter.seed" => d(
            "Jitter seed",
            "Which of the effect's shapes the beam takes: emitters with the same seed (and the \
             same beam and jitter numbers) crackle together, e.g. a bright core and a wide \
             glow around it; another seed is another arc.",
            "",
        ),
        "strip.jitter.branches.count" => d(
            "Branches",
            "How many side strips fork off the beam at seeded joints, chosen anew with the \
             flicker; 0 none. Each takes its segments + 1 of the emitter's capacity; those \
             that do not fit are left out.",
            "",
        ),
        "strip.jitter.branches.length" => d(
            "Branch length",
            "A branch's longest length as a share of the beam's; each branch is between half \
             and all of it.",
            "0..1",
        ),
        "strip.jitter.branches.angle" => d(
            "Branch angle",
            "How far a branch turns off the beam's direction, toward a seeded side: small \
             angles run along the beam, 90 stands straight off it.",
            "deg",
        ),
        "strip.jitter.branches.segments" => d(
            "Branch segments",
            "How many pieces each branch is made of; it is jittered as the beam is.",
            "",
        ),
        "strip.jitter.branches.width" => d(
            "Branch width",
            "A branch's width as a share of the beam's (its size along the ribbon times this).",
            "0..1",
        ),
        "strip.jitter.branches.brightness" => d(
            "Branch brightness",
            "A branch's brightness as a share of the beam's (its colour's alpha times this).",
            "0..1",
        ),
        "ribbon_uv" => d(
            "Ribbon texture",
            "How a texture runs along the ribbon: profile (across only, a round look draws the \
             band's soft edge), stretch (once over the whole band) or tile (repeating every \
             few units).",
            "",
        ),
        "ribbon_lead" => d(
            "Ribbon to the source",
            "Whether a ribbon through particles goes on from its newest particle to where that one \
             was born, in a straight line from the last two: the band then stays attached to a \
             moving emitter between births. For a ribbon through particles only; a trail is \
             attached anyway.",
            "",
        ),
        "ribbon_uv.per_unit" => d(
            "Tile length",
            "A tiled ribbon's texture repeats once every this many units along the band.",
            "units",
        ),
        "facing.max_link" => d(
            "Longest link",
            "A ribbon breaks between two particles further apart than this (0: never), so \
             separate bursts or wrapped trails do not join.",
            "units",
        ),
        "facing.stretch" => d(
            "Stretch",
            "A velocity-facing quad is 1 + stretch·speed times its size long.",
            "s",
        ),
        "velocity_axis.world" => d(
            "Along the world velocity",
            "On: a velocity-facing quad lies along the particle's velocity in the world, so seen \
             end-on it shortens to a sliver and exactly end-on draws nothing (tunnels, beams \
             flown along); off: along the velocity as seen from the camera, always full length. \
             Only with a velocity facing.",
            "",
        ),
        "velocity_axis.anchor" => d(
            "Anchor",
            "Where a velocity-facing quad sits on its particle: centre (centred on it), tail \
             (from the particle forward along its velocity) or head (stretched backward only).",
            "",
        ),
        "velocity_axis.end_on_fade" => d(
            "End-on fade",
            "On: a velocity-facing quad fades out as its velocity turns toward or away from the \
             camera and is not drawn within the cull angle (default 10°, fading from 30°).",
            "",
        ),
        "velocity_axis.end_on_fade.cull" => d(
            "End-on cull",
            "The |cos| of the angle between the velocity and the view above which the quad is \
             not drawn (0.985: within 10° of end-on).",
            "cos",
        ),
        "velocity_axis.end_on_fade.fade" => d(
            "End-on fade start",
            "The |cos| of that angle above which the quad fades: its alpha times ((cull − \
             cos)·scale)² (0.866: from 30°).",
            "cos",
        ),
        "velocity_axis.end_on_fade.scale" => d(
            "End-on fade scale",
            "How fast the end-on fade falls: 1 / (cull − fade) makes it continuous.",
            "",
        ),
        "velocity_axis.length" => d(
            "Own length",
            "On: a velocity-facing quad is ratio times its size long, plus stretch·speed, so \
             its length no longer follows its width and speed alone; off: 1 + stretch·speed \
             times its size.",
            "",
        ),
        "velocity_axis.length.ratio" => d(
            "Length ratio",
            "How many times its size the quad is long.",
            "",
        ),
        "blend" => d(
            "Blend",
            "How particles mix into the image: add (glows, never darkens), premultiplied or \
             alpha (can darken).",
            "",
        ),
        "quick.color" => d(
            "Colour",
            "The simple colour control (non-destructive): every colour key takes this colour's \
             hue and saturation and keeps its own peak (its brightest channel) and alpha, so a \
             picked red reads red and the effect's shape over time stays. Picking a colour turns \
             the strength to 1. On `effect` it recolours every emitter and the light layers (a \
             green flame casts green light), over the emitters' own colours; on an emitter, that \
             emitter and the lights that follow it (a preset's colour control sets these).",
            "linear RGB",
        ),
        "quick.color_strength" => d(
            "Colour strength",
            "How far the colours go to the simple colour: 0 not at all (the colours as they \
             are), 1 fully; between, each key lerps toward its recoloured value. The effect's \
             colour applies over the emitter's.",
            "0..1",
        ),
        "quick.hue" => d(
            "Hue shift",
            "Turns every colour's hue by this angle around the grey axis, keeping its \
             brightness (after the simple colour).",
            "degrees",
        ),
        "quick.saturation" => d(
            "Saturation",
            "Multiplies how colourful every colour is around its own grey, keeping its \
             brightness: 0 grey, 1 as is, 2 twice as vivid.",
            "×",
        ),
        "quick.brightness" => d(
            "Brightness",
            "Multiplies the particles' HDR colour (not their alpha): brighter glows and more \
             bloom. Bins and particle lights follow their particles' brightness.",
            "×",
        ),
        "quick.size" => d("Size", "Multiplies the particles' size.", "×"),
        "quick.length" => d(
            "Length",
            "Multiplies how far the particles reach (speed × lifetime): a longer plume or \
             spray. By default the particles fly faster; the lifetime share moves part of it to \
             a longer life instead.",
            "×",
        ),
        "quick.length_lifetime" => d(
            "Length by lifetime",
            "The share of the length change the particles' lifetime takes instead of their \
             speed: 0 faster particles, 1 the same speed living longer (slower, denser).",
            "0..1",
        ),
        "quick.density" => d(
            "Density",
            "Multiplies how many particles are emitted: the rate and every burst's count \
             (capacity still caps them).",
            "×",
        ),
        "quick.lifetime" => d(
            "Lifetime",
            "Multiplies how long the particles live (so how far they reach and how long a \
             burst lingers).",
            "×",
        ),
        "quick.light" => d(
            "Light strength",
            "Multiplies the light layers' intensity (on an emitter: the layers that follow it).",
            "×",
        ),
        _ => d("Value", "", ""),
    }
}

/// The part of a property a parameter is (`kind`, `input`, a key's time…), with its key and
/// curve indices.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Part {
    Whole,
    Kind,
    Input,
    Outer,
    Inner,
    Keys,
    Curves,
    CurveAt(usize),
    KeyTime(Option<usize>, usize),
    KeyValue(Option<usize>, usize),
    KeyInterp(Option<usize>, usize),
    /// `before` (true) or `after` of a curve (an inner curve's).
    Loop(Option<usize>, bool),
    Bake(Option<usize>),
    Blend,
    /// A curve of curves' outer loop, `outer_before` (true) or `outer_after` (SFX-159).
    OuterLoop(bool),
    KeyTangents(Option<usize>, usize),
    /// A key's slope, `in` (true) or `out`.
    KeySlope(Option<usize>, usize, bool),
    /// A key's Bézier handle weight, `in` (true) or `out`.
    KeyWeight(Option<usize>, usize, bool),
}

const PROPS: &[&str] = &[
    "light.color",
    "light.intensity",
    "light.range",
    "light.radius",
    "light.spread.length",
    "light.spread.softness",
    "light.spread.falloff",
    "rate",
    "per_distance",
    "lod_scale.value",
    "animate.value",
    "max_live.value",
    "lifetime",
    "speed",
    "size",
    "color",
    "fields.rate",
    "fields.strength",
    "fields.pull",
    "fields.falloff",
    "blackbody.temperature",
    "shade.ramp",
];

/// Splits a label into its base key, the custom channel (for `custom.<name>…`), the property
/// part and the trailing component (`x`, `r`, …).
fn split(label: &str, channels: &[&str]) -> (String, Option<String>, Part, Option<String>) {
    // The custom channels: `custom.<name>` is the property.
    let (base, channel, rest) = if let Some(after) = label.strip_prefix("custom.") {
        let name = channels
            .iter()
            .filter(|c| after == **c || after.starts_with(&format!("{c}.")))
            .max_by_key(|c| c.len())
            .copied()
            .unwrap_or(after);
        let rest = after[name.len()..].trim_start_matches('.');
        (
            "custom".to_string(),
            Some(name.to_string()),
            rest.to_string(),
        )
    } else if let Some(p) = PROPS
        .iter()
        .filter(|p| {
            let l = field_label(label);
            l == **p || l.starts_with(&format!("{p}."))
        })
        .max_by_key(|p| p.len())
    {
        let label = field_label(label);
        let rest = label[p.len()..].trim_start_matches('.');
        (p.to_string(), None, rest.to_string())
    } else {
        // A plain value: lists by their entry (`bursts[2].count` → `bursts.count`), and a
        // vector's component.
        let mut key = String::new();
        let mut comp = None;
        for (i, seg) in label.split('.').enumerate() {
            let seg = seg.split('[').next().unwrap_or(seg);
            if i > 0 && matches!(seg, "x" | "y" | "z" | "r" | "g" | "b" | "a") {
                comp = Some(seg.to_string());
                continue;
            }
            if !key.is_empty() {
                key.push('.');
            }
            key.push_str(seg);
        }
        if key == "fields" && comp.is_some() {
            key = "fields.gravity".into();
        }
        return (key, None, Part::Whole, comp);
    };
    let mut part = Part::Whole;
    let mut comp = None;
    let mut curve = None;
    for seg in rest.split('.').filter(|s| !s.is_empty()) {
        let index = |s: &str| {
            s.split_once('[')
                .and_then(|(_, r)| r.trim_end_matches(']').parse::<usize>().ok())
        };
        match seg {
            "kind" => part = Part::Kind,
            "input" => part = Part::Input,
            "outer" => part = Part::Outer,
            "inner" => part = Part::Inner,
            "keys" => part = Part::Keys,
            "before" | "after" => part = Part::Loop(curve, seg == "before"),
            "bake" => part = Part::Bake(curve),
            "blend" => part = Part::Blend,
            "outer_before" | "outer_after" => part = Part::OuterLoop(seg == "outer_before"),
            "curves" => part = Part::Curves,
            "at" => {
                if let Some(j) = curve {
                    part = Part::CurveAt(j);
                }
            }
            "t" | "value" | "interp" | "tangents" | "in_slope" | "out_slope" | "in_weight"
            | "out_weight" => {
                if let Part::KeyTime(c, k) = part {
                    part = match seg {
                        "t" => Part::KeyTime(c, k),
                        "value" => Part::KeyValue(c, k),
                        "interp" => Part::KeyInterp(c, k),
                        "tangents" => Part::KeyTangents(c, k),
                        "in_slope" => Part::KeySlope(c, k, true),
                        "out_slope" => Part::KeySlope(c, k, false),
                        "in_weight" => Part::KeyWeight(c, k, true),
                        _ => Part::KeyWeight(c, k, false),
                    };
                }
            }
            s if s.starts_with("curves[") => curve = index(s),
            s if s.starts_with("keys[") => part = Part::KeyTime(curve, index(s).unwrap_or(0)),
            s => comp = Some(s.to_string()),
        }
    }
    (base, channel, part, comp)
}

/// A field's or an animation's label without its index (`fields[2].strength…` →
/// `fields.strength…`, `animate[0].value…` → `animate.value…`, SFX-165).
fn field_label(label: &str) -> String {
    for list in ["fields", "animate"] {
        if let Some((_, rest)) = label
            .strip_prefix(&format!("{list}["))
            .and_then(|r| r.split_once(']'))
        {
            return format!("{list}{rest}");
        }
    }
    label.to_string()
}

/// A field's explanation key by its kind (`fields.strength` of a vortex →
/// `fields.vortex.strength`), when there is one; the kind-free key otherwise.
fn field_key(key: &str, def: &EffectDef, p: &Param) -> String {
    let Some(rest) = key.strip_prefix("fields.") else {
        return key.to_string();
    };
    let index = p
        .label
        .strip_prefix("fields[")
        .and_then(|r| r.split_once(']'))
        .and_then(|(i, _)| i.parse::<usize>().ok());
    let kind = p
        .emitter
        .and_then(|e| def.emitters.get(e))
        .zip(index)
        .and_then(|(e, i)| e.fields.get(i))
        .map(|f| match f {
            crate::field::Field::Gravity(_) => "gravity",
            crate::field::Field::LinearDrag(_) => "drag",
            crate::field::Field::Air { .. } => "air",
            crate::field::Field::Radial { .. } => "radial",
            crate::field::Field::Vortex { .. } => "vortex",
            crate::field::Field::Noise { .. } => "noise",
            crate::field::Field::Jitter { .. } => "jitter",
            crate::field::Field::Plane { .. } => "plane",
            crate::field::Field::Kill { .. } => "kill",
            crate::field::Field::Dust { .. } => "dust",
            crate::field::Field::Custom(_) => "custom",
            crate::field::Field::Orbit { .. } => "orbit",
        });
    match kind {
        Some(k) if base(&format!("fields.{k}.{rest}")).title != "Value" => {
            format!("fields.{k}.{rest}")
        }
        _ => key.to_string(),
    }
}

fn comp_name(c: &str) -> &'static str {
    match c {
        "x" => "x",
        "y" => "y",
        "z" => "z",
        "r" => "red",
        "g" => "green",
        "b" => "blue",
        "a" => "alpha",
        _ => "",
    }
}

/// Fills each parameter's title, description, unit, typical range and note (SFX-032, SFX-033)
/// from its path and the definition.
pub fn describe(def: &EffectDef, params: &mut [Param]) {
    let values: BTreeMap<String, f32> = params.iter().map(|p| (p.path.clone(), p.value)).collect();
    let input_at = |path: &str| -> Option<Input> {
        let v = values.get(path)?;
        input_named(INPUTS.get(*v as usize)?)
    };
    for p in params.iter_mut() {
        let channels: Vec<&str> = p
            .emitter
            .and_then(|e| def.emitters.get(e))
            .map(|e| e.custom.iter().map(|c| c.name.as_str()).collect())
            .unwrap_or_default();
        // A light layer's `lights[i].x` is explained as `light.x`.
        let label = match p.path.strip_prefix("lights[") {
            Some(rest) => match rest.split_once("].") {
                Some((_, x)) => format!("light.{x}"),
                None => p.label.clone(),
            },
            None => p.label.clone(),
        };
        let (key, channel, part, comp) = split(&label, &channels);
        let key = field_key(&key, def, p);
        let b = base(&key);
        // The property's path, for its input choices.
        let prop_path = p
            .path
            .find(".curves")
            .or_else(|| p.path.find(".keys"))
            .or_else(|| {
                [".kind", ".input", ".outer", ".inner"]
                    .iter()
                    .find_map(|s| p.path.strip_suffix(s).map(|r| r.len()))
            })
            .map_or(p.path.as_str(), |i| &p.path[..i])
            .to_string();
        let axis = |name: &str| input_at(&format!("{prop_path}.{name}"));
        let comp_text = comp
            .as_deref()
            .map(comp_name)
            .filter(|c| !c.is_empty())
            .map(|c| format!(" ({c})"))
            .unwrap_or_default();
        let title_base = match &channel {
            Some(c) => format!("Custom `{c}`"),
            None => b.title.to_string(),
        };
        let (title, extra, unit): (String, String, String) = match part {
            Part::Whole => (
                format!("{title_base}{comp_text}"),
                String::new(),
                b.unit.into(),
            ),
            Part::Kind => (
                format!("{title_base} · kind"),
                "How the value is given: const (one value), curve (a curve over one input) or \
                 curve2 (a curve per value of a second input, blended between them, e.g. a \
                 life curve per throttle)."
                    .into(),
                String::new(),
            ),
            Part::Input => (
                format!("{title_base} · input"),
                "The input the curve reads (its x axis): intensity, lod, node_age (s), \
                 particle_age (0..1 of a life) or param0..7."
                    .into(),
                String::new(),
            ),
            Part::Outer => (
                format!("{title_base} · outer input"),
                "The input that picks between the inner curves (blending the two around it)."
                    .into(),
                String::new(),
            ),
            Part::Inner => (
                format!("{title_base} · inner input"),
                "The input each inner curve reads (its x axis).".into(),
                String::new(),
            ),
            Part::Keys => (
                format!("{title_base} · keys"),
                "How many keys the curve has; more add a key in its last segment, fewer drop \
                 the last ones."
                    .into(),
                "keys".into(),
            ),
            Part::Curves => (
                format!("{title_base} · inner curves"),
                "How many inner curves the curve of curves has, each at its outer key.".into(),
                "curves".into(),
            ),
            Part::CurveAt(j) => {
                let i = axis("outer");
                (
                    format!("{title_base} · curve {j} at"),
                    format!(
                        "The outer input's value where inner curve {j} applies fully ({}).",
                        i.map_or("", |i| input(i).title)
                    ),
                    i.map_or("", |i| input(i).unit).into(),
                )
            }
            Part::KeyTime(c, k) => {
                let i = if c.is_some() {
                    axis("inner")
                } else {
                    axis("input")
                };
                // A field's falloff is a plain curve over the distance, not over an input.
                let (axis_title, axis_unit) = match i {
                    Some(i) => (input(i).title, input(i).unit),
                    None if key.ends_with(".falloff") => {
                        ("the distance over the radius", "fraction of the radius")
                    }
                    None => ("", ""),
                };
                (
                    format!("{title_base} ·{} key {k} at", curve_text(c)),
                    format!(
                        "Where key {k} sits on the curve's input axis ({axis_title}); kept \
                         between its neighbours."
                    ),
                    axis_unit.into(),
                )
            }
            Part::KeyValue(c, k) => (
                format!("{title_base} ·{} key {k}{comp_text}", curve_text(c)),
                format!("The value at key {k}."),
                b.unit.into(),
            ),
            Part::KeyInterp(c, k) => (
                format!("{title_base} ·{} key {k} interpolation", curve_text(c)),
                format!(
                    "How the curve goes from key {k} to the next: step (hold), linear, ease_in, \
                     ease_out, smooth, ease_by_rise / ease_by_fall (ease in where the value \
                     rises / falls, else ease out), hermite (a cubic through the keys' \
                     slopes, may overshoot) or bezier (a cubic whose handles' lengths are the \
                     keys' weights)."
                ),
                String::new(),
            ),
            Part::Loop(c, before) => {
                let side = if before {
                    "before the first key"
                } else {
                    "after the last key"
                };
                (
                    format!(
                        "{title_base} ·{} loop {}",
                        curve_text(c),
                        if before { "before" } else { "after" }
                    ),
                    format!(
                        "What the curve does {side}: clamp (hold the end value), repeat (the \
                         keys' span again and again), repeat_offset (repeat, each time shifted \
                         by the last value minus the first, so it keeps rising), ping_pong \
                         (repeat mirrored every other time) or extrapolate (go on along the \
                         end key's slope)."
                    ),
                    String::new(),
                )
            }
            Part::Bake(c) => (
                format!("{title_base} ·{} table", curve_text(c)),
                "Samples of a lookup table the curve is read from (0 = none, else 2 or more): it is sampled \
                 evenly over its keys and read by linear interpolation, cheaper than a Bézier \
                 or a long key list per particle, at a small error (the curve editor shows \
                 it). Loops still apply exactly."
                    .into(),
                "samples".into(),
            ),
            Part::Blend => (
                format!("{title_base} · blend"),
                "How the curve of curves blends the two inner curves around the outer value: \
                 step, linear, ease_in, ease_out, smooth, ease_by_rise or ease_by_fall."
                    .into(),
                String::new(),
            ),
            Part::OuterLoop(before) => {
                let side = if before {
                    "before the first outer key"
                } else {
                    "after the last outer key"
                };
                (
                    format!(
                        "{title_base} · outer {}",
                        if before { "before" } else { "after" }
                    ),
                    format!(
                        "What the outer value does {side}: clamp (the end curve alone), repeat \
                         (cycle through the inner curves again and again, every outer span) or \
                         ping_pong (cycle forward and back). With the outer input node_age a \
                         repeating loop makes the property vary periodically over the effect's \
                         time while its inner curves still run over the inner input."
                    ),
                    String::new(),
                )
            }
            Part::KeyTangents(c, k) => (
                format!("{title_base} ·{} key {k} tangents", curve_text(c)),
                format!(
                    "Key {k}'s slopes for hermite and bezier segments and the extrapolate \
                     loop: auto (Catmull-Rom: the slope between its neighbours, following \
                     them as they move) or explicit (its own in and out slopes and handle \
                     weights)."
                ),
                String::new(),
            ),
            Part::KeySlope(c, k, into) => {
                let i = if c.is_some() {
                    axis("inner")
                } else {
                    axis("input")
                };
                (
                    format!(
                        "{title_base} ·{} key {k} {} slope{comp_text}",
                        curve_text(c),
                        if into { "in" } else { "out" }
                    ),
                    format!(
                        "The curve's slope {} key {k} (value change per unit of its input), \
                         for hermite and bezier segments{}.",
                        if into { "arriving at" } else { "leaving" },
                        if into {
                            " and an extrapolate loop before the first key"
                        } else {
                            " and an extrapolate loop after the last key"
                        }
                    ),
                    format!(
                        "{} per {}",
                        if b.unit.is_empty() { "value" } else { b.unit },
                        i.map_or("input unit", |i| input(i).unit)
                    ),
                )
            }
            Part::KeyWeight(c, k, into) => (
                format!(
                    "{title_base} ·{} key {k} {} weight",
                    curve_text(c),
                    if into { "in" } else { "out" }
                ),
                format!(
                    "The length of key {k}'s Bézier handle {} it, as a fraction of that \
                     segment (1/3: the same as hermite; longer handles hold the slope \
                     longer). Hermite segments ignore it.",
                    if into { "before" } else { "after" }
                ),
                "fraction of the segment".into(),
            ),
        };
        p.title = title;
        p.description = if extra.is_empty() {
            b.description.to_string()
        } else if b.description.is_empty() {
            extra
        } else {
            format!("{} {extra}", b.description)
        };
        p.unit = unit;
        p.typical = match p.kind {
            ParamKind::Float { min, max } => Some((min, max)),
            ParamKind::Int { min, max, .. } => Some((min as f32, max as f32)),
            ParamKind::Toggle | ParamKind::Choice(_) => None,
        };
        // SFX-062: an emitter's modifiers say whose they are.
        if p.emitter.is_some() && key.starts_with("quick.") {
            p.description = format!(
                "{} This emitter's, times the effect's (effect.quick).",
                p.description
            );
        }
        // SFX-066: a named control explains itself.
        if let Some(rest) = p.path.strip_prefix("control.") {
            let name = rest.split('.').next().unwrap_or(rest);
            if let Some(c) = def.controls.iter().find(|c| c.name == name) {
                // SFX-273: the control's spread.
                match rest.split_once(".vary").map(|(_, which)| which) {
                    Some("") => {
                        p.title = format!("{} · vary ±", c.title);
                        p.description = format!(
                            "How far each instance's {} may lie to either side of the value it is \
                             given, in the slider's units: each instance rolls one of the \
                             effect's variants from its seed (0: every instance the same).",
                            c.title.to_lowercase()
                        );
                        p.unit = c.unit.clone();
                    }
                    Some(".hue") => {
                        p.title = format!("{} · vary hue ±", c.title);
                        p.description = "How far each instance's colour may turn in hue to either \
                                         side, keeping its brightness: each instance rolls one of \
                                         the effect's variants from its seed (0: every instance \
                                         the same hue)."
                            .into();
                        p.unit = "degrees".into();
                    }
                    Some(_) => {
                        p.title = format!("{} · vary saturation ±", c.title);
                        p.description = "How far each instance's colour may be more or less \
                                         saturated: its saturation times 1 ± this, rolled per \
                                         instance as the hue (0: every instance the same)."
                            .into();
                        p.unit = "share".into();
                    }
                    None => {
                        p.title = format!("{}{comp_text}", c.title);
                        p.description = c.description.clone();
                        p.unit = if c.unit.is_empty() && rest.contains('.') {
                            "linear RGB".into()
                        } else {
                            c.unit.clone()
                        };
                    }
                }
            }
        }
        // SFX-075: the look and its numbers explain themselves from the catalogue.
        if let Some(e) = p.emitter.and_then(|e| def.emitters.get(e)) {
            look_doc(p, e);
        }
        p.note = channel.and_then(|c| {
            p.emitter
                .and_then(|e| def.emitters.get(e))
                .and_then(|e| e.custom.iter().find(|x| x.name == c))
                .map(|x| x.description.clone())
                .filter(|t| !t.is_empty())
        });
    }
}

fn curve_text(c: Option<usize>) -> String {
    c.map(|j| format!(" curve {j}")).unwrap_or_default()
}

/// The look choice and the look's numbers (SFX-075): titles, descriptions and units from
/// [`crate::look`]'s catalogue; a look of the app's own gets a generic explanation.
fn look_doc(p: &mut Param, e: &crate::emitter::EmitterDef) {
    let spec = crate::look::find(&e.appearance.look);
    if p.label == "look" {
        p.title = "Look".into();
        let list: Vec<String> = crate::look::LOOKS
            .iter()
            .map(|l| format!("{} ({})", l.name, l.title.to_lowercase()))
            .collect();
        p.description = format!(
            "What each particle's quad looks like, by name: {}. Changing it resets the look's \
             numbers to their defaults.{}",
            list.join(", "),
            spec.map(|s| format!(" Now: {}", s.description))
                .unwrap_or_default()
        );
        p.unit = String::new();
        return;
    }
    let Some(name) = p.label.strip_prefix("look.") else {
        return;
    };
    match spec.and_then(|s| s.params.iter().find(|q| q.name == name).map(|q| (s, q))) {
        Some((s, q)) => {
            p.title = format!("{} · {}", s.title, q.title);
            p.description = format!(
                "{} (The `{}` look's number `{name}`; default {}.)",
                q.description, s.name, q.default
            );
            p.unit = q.unit.into();
        }
        None => {
            p.title = format!("Look · {name}");
            p.description = format!(
                "A number of the app's own look `{}`, which its shader reads by name; its \
                 meaning is the look's.",
                e.appearance.look
            );
            p.unit = "look-defined".into();
        }
    }
}

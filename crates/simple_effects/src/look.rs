//! The named looks (spec `simple_effects.md` SFX-075, SFX-076): what a particle's quad looks
//! like, picked by name in an emitter's [`Appearance`](crate::Appearance), with the look's
//! numbers as data in the definition (`Appearance::params`). A data file cannot hold shader
//! code, so a definition names its look and sets its parameters; the adapter draws each
//! built-in look with its own fragment shader (`bevy_simple_effects`, `looks/*.wesl`).
//!
//! This module is the catalogue: every built-in look's name, explanation, parameters (name,
//! title, description, unit, default, typical range) and the custom channel it reads, so the
//! parameter list ([`crate::param`]), the explanations ([`crate::doc`]) and the checks
//! ([`crate::param::validate`], [`unknown_looks`]) know them without an engine. An app adds a
//! look of its own in its adapter (Rust plus a shader); such a look has no entry here, its
//! parameters are listed as they are in the file.

use crate::effect::EffectDef;
use crate::param::ValidationError;
use std::collections::BTreeMap;

/// One number of a look.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LookParam {
    /// The key in `Appearance::params` and the path's last part (`<emitter>.look.<name>`).
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub unit: &'static str,
    /// The value when the definition leaves it out.
    pub default: f32,
    /// A typical range (values outside are allowed).
    pub range: (f32, f32),
}

/// A built-in look.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LookSpec {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// Its numbers, in the order the shader reads them (at most [`MAX_LOOK_PARAMS`]).
    pub params: &'static [LookParam],
    /// The custom channel it reads by name, if any, and what it reads from it: an emitter
    /// without that channel draws as if it were zero.
    pub channel: Option<(&'static str, &'static str)>,
    /// Older names that mean this look (the materials of SE0..SE1c's preset files).
    pub aliases: &'static [&'static str],
}

/// The most numbers a look has (the adapter's uniform holds two `vec4`s).
pub const MAX_LOOK_PARAMS: usize = 8;

const fn p(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    unit: &'static str,
    default: f32,
    range: (f32, f32),
) -> LookParam {
    LookParam {
        name,
        title,
        description,
        unit,
        default,
        range,
    }
}

/// `soft_glow`: the default round sprite.
pub const SOFT_GLOW: LookSpec = LookSpec {
    name: "soft_glow",
    title: "Soft glow",
    description: "A round, soft sprite in the particle's colour: (1 − smoothstep(0, 1, d))² \
                  from the quad's centre (d = 1 at its edge). Glows, embers, sparks, dust; with \
                  velocity facing an elongated blob. No parameters; the cheapest look (the \
                  particle material alone).",
    params: &[],
    channel: None,
    aliases: &["default"],
};

/// `streak`: a line along the velocity.
pub const STREAK: LookSpec = LookSpec {
    name: "streak",
    title: "Streak",
    description: "A thin line for velocity-stretched quads (facing: velocity): a sharp falloff \
                  across, brighter toward the head (the front along the motion), fading toward \
                  the tail. Tracers, rain, fast sparks.",
    params: &[
        p(
            "width",
            "Width falloff",
            "How sharply the streak fades across its width: exp(−width·x²) with x from −1 to \
             1 across the quad. Higher is a thinner line.",
            "1/quad²",
            8.0,
            (1.0, 24.0),
        ),
        p(
            "head",
            "Head brightness",
            "Extra brightness toward the head: the colour × (1 + head·t), t from 0 at the tail \
             to 1 at the head. 0 is even along the length.",
            "×",
            1.0,
            (0.0, 4.0),
        ),
        p(
            "taper",
            "Tail taper",
            "How the streak fades toward its tail: t^taper along the length. 0 does not fade, \
             1 fades linearly, higher leaves a shorter visible streak.",
            "exponent",
            1.0,
            (0.0, 4.0),
        ),
        p(
            "rate",
            "Pulse rate",
            "Pulses per second of the streak's brightness (with depth or peak), like the \
             twinkle's: each streak at its own rate and phase from its seed.",
            "1/s",
            1.5,
            (0.0, 8.0),
        ),
        p(
            "spread",
            "Pulse rate spread",
            "How much each streak's pulse rate differs from the rate: rate · (1 ± spread).",
            "0..1",
            0.5,
            (0.0, 1.0),
        ),
        p(
            "depth",
            "Pulse depth",
            "How dark the bottom of a pulse is: the brightness there is 1 − depth. 0 (the \
             default) never dims.",
            "0..1",
            0.0,
            (0.0, 1.0),
        ),
        p(
            "sharpness",
            "Pulse sharpness",
            "The pulse's exponent: 1 a soft breath, higher a short flare.",
            "exponent",
            3.0,
            (1.0, 16.0),
        ),
        p(
            "peak",
            "Pulse peak",
            "The brightness factor at the top of a pulse. 1 (the default) with no depth: the \
             streak does not pulse.",
            "×",
            1.0,
            (1.0, 6.0),
        ),
    ],
    channel: None,
    aliases: &[],
};

/// `star`: the signed-distance star of `muzzle_flash`.
pub const STAR: LookSpec = LookSpec {
    name: "star",
    title: "Star",
    description: "A star of `rays` points from a signed distance (after Inigo Quilez's sdStar, \
                  MIT), a white-hot round core and a soft halo, in the particle's colour; \
                  turned by the particle's rotation (camera facing). Muzzle flashes, glints, \
                  lens flares.",
    params: &[
        p(
            "rays",
            "Points",
            "The star's number of points (at least 3).",
            "points",
            6.0,
            (3.0, 12.0),
        ),
        p(
            "sharpness",
            "Sharpness",
            "How deep the notches between the points cut, from 2 (a regular polygon) to the \
             number of points (thin spikes).",
            "",
            4.2,
            (2.0, 12.0),
        ),
        p(
            "core",
            "Core",
            "The white-hot round core's brightness over the colour (its peak channel × core).",
            "×",
            2.5,
            (0.0, 8.0),
        ),
        p(
            "halo",
            "Halo",
            "The soft round halo's brightness around the star.",
            "×",
            0.35,
            (0.0, 2.0),
        ),
    ],
    channel: None,
    aliases: &["muzzle_flash"],
};

/// `beam`: `laser_beam`'s bolt.
pub const BEAM: LookSpec = LookSpec {
    name: "beam",
    title: "Beam",
    description: "A bolt for velocity-stretched quads: a narrow HDR core whitening toward the \
                  head, a soft glow in the colour around it, and a tail fading behind. It reads \
                  the `beam` channel: x the brightness, y the share of the length the tail has \
                  grown to (so a bolt grows out of the muzzle). Lasers, tracers, energy bolts.",
    params: &[
        p(
            "core_width",
            "Core width",
            "The core's width as a share of the quad's (the glow fills the rest).",
            "share",
            0.2,
            (0.02, 1.0),
        ),
        p(
            "white",
            "Whitening",
            "How white the core gets toward the head: 0 the colour, 1 white (the colour's peak \
             channel).",
            "0..1",
            0.8,
            (0.0, 1.0),
        ),
        p(
            "glow",
            "Glow",
            "The soft glow's brightness against the core's.",
            "×",
            0.5,
            (0.0, 2.0),
        ),
        p(
            "tail",
            "Tail fade",
            "How fast the tail fades behind the head (an exponent along the grown length); \
             higher is a shorter tail.",
            "exponent",
            1.8,
            (0.1, 6.0),
        ),
    ],
    channel: Some((
        "beam",
        "x: the bolt's brightness (multiplies its alpha); y: the share of the quad's length \
         (from the head back) the tail has grown to. z, w unused.",
    )),
    aliases: &["laser_beam"],
};

/// `flame`: `thruster_flame`'s particle, with its heat channel.
pub const FLAME: LookSpec = LookSpec {
    name: "flame",
    title: "Flame",
    description: "A soft radial falloff that sharpens and turns white-hot while a particle is \
                  hot, flickering by the particle's seed and age, with a little moving noise. It \
                  reads the `heat` channel's x (0..1): hot particles are sharper and whiter. \
                  Engine flames, fire, plasma.",
    params: &[
        p(
            "flicker",
            "Flicker",
            "How deep the flicker dips: 0 none, 1 to black at the bottom of each wave.",
            "0..1",
            0.25,
            (0.0, 1.0),
        ),
        p(
            "core",
            "Hot core",
            "Extra falloff sharpness of a hot particle: the falloff is exp(−d²·(2.5 + core·heat)).",
            "",
            3.0,
            (0.0, 10.0),
        ),
        p(
            "noise",
            "Noise",
            "How much a moving noise breaks the round shape (0 none, 1 strong).",
            "0..1",
            0.2,
            (0.0, 1.0),
        ),
        p(
            "white",
            "White centre",
            "How white a hot particle's centre gets (toward its colour's peak channel).",
            "0..1",
            0.8,
            (0.0, 1.0),
        ),
    ],
    channel: Some((
        "heat",
        "x in 0..1: how hot the particle is (sharper falloff, whiter centre). y, z, w unused.",
    )),
    aliases: &["thruster_flame"],
};

/// `twinkle`: a soft glow pulsing per particle (SE2g, SFX-112).
pub const TWINKLE: LookSpec = LookSpec {
    name: "twinkle",
    title: "Twinkle",
    description: "A soft round glow whose brightness pulses, each particle at its own rate and \
                  phase from its seed, white-hot at the top of each pulse: neighbours sit at \
                  different glow levels at every moment. Glitter, stars, sparkling dust.",
    params: &[
        p(
            "rate",
            "Rate",
            "Pulses per second of a particle at the middle of the spread.",
            "1/s",
            1.5,
            (0.0, 8.0),
        ),
        p(
            "spread",
            "Rate spread",
            "How much each particle's rate differs from the rate: rate · (1 ± spread), picked \
             from its seed. 0 all pulse at the same rate (still out of step).",
            "0..1",
            0.5,
            (0.0, 1.0),
        ),
        p(
            "depth",
            "Depth",
            "How dark the bottom of a pulse is: the brightness there is 1 − depth. 0 never \
             dims, 1 goes to black.",
            "0..1",
            0.7,
            (0.0, 1.0),
        ),
        p(
            "sharpness",
            "Sharpness",
            "The pulse's exponent: 1 a soft breath, higher a short flash between long dim \
             stretches.",
            "exponent",
            3.0,
            (1.0, 16.0),
        ),
        p(
            "peak",
            "Peak brightness",
            "The brightness factor at the top of a pulse (with bloom, above 1 flares).",
            "×",
            2.0,
            (1.0, 6.0),
        ),
        p(
            "white",
            "White flash",
            "How white the centre turns at the top of a pulse (toward the colour's peak \
             channel).",
            "0..1",
            0.6,
            (0.0, 1.0),
        ),
    ],
    channel: None,
    aliases: &[],
};

/// `glow`: a round glow with a choice of falloff, a white-hot core and a rim (SFX-118).
pub const GLOW: LookSpec = LookSpec {
    name: "glow",
    title: "Glow",
    description: "A round glow with a choice of falloff (gaussian: compact; inverse square: a \
                  long tail that blooms; lorentzian: a hot centre in a wide skirt), whitening \
                  toward its centre, a white-hot core and a rim that makes it a shell or a \
                  sphere's corona. Cores of stars and galaxies, hot plasma, shock shells.",
    params: &[
        p(
            "profile",
            "Falloff",
            "The falloff's shape: 0 gaussian (compact), 1 inverse square (a long tail), 2 \
             lorentzian (a bright centre in a wide skirt, its steepness `tail`).",
            "0, 1, 2",
            1.0,
            (0.0, 2.0),
        ),
        p(
            "width",
            "Width",
            "The falloff's width as a share of the quad's half side.",
            "share",
            0.3,
            (0.02, 1.0),
        ),
        p(
            "tail",
            "Tail steepness",
            "The lorentzian's exponent: 1 a very wide skirt, 3 close to gaussian.",
            "exponent",
            1.5,
            (0.5, 4.0),
        ),
        p(
            "whiten",
            "Whiten",
            "How white the bright middle turns (toward the colour's peak channel).",
            "0..1",
            0.5,
            (0.0, 1.0),
        ),
        p(
            "core",
            "Core",
            "A white-hot pinpoint at the centre, a quarter of the width, its brightness over \
             the colour's peak channel.",
            "×",
            0.0,
            (0.0, 8.0),
        ),
        p(
            "rim",
            "Rim",
            "The brightness of a rim at the edge, as of a glowing sphere seen from outside: a \
             shell, a shock wave, a corona.",
            "×",
            0.0,
            (0.0, 4.0),
        ),
        p(
            "rim_power",
            "Rim thinness",
            "How thin the rim is: 1 a broad edge glow, higher a thin ring.",
            "exponent",
            3.0,
            (1.0, 16.0),
        ),
    ],
    channel: None,
    aliases: &[],
};

/// `spikes`: diffraction spikes with colour fringes (SFX-119).
pub const SPIKES: LookSpec = LookSpec {
    name: "spikes",
    title: "Spikes",
    description: "Diffraction spikes, as a telescope or a camera draws a bright star: thin rays \
                  tapering from a white-hot core, red reaching a little further than blue so \
                  their tips fringe in colour, and an optional long anamorphic bar; turned by \
                  the particle's rotation. Star glints, glitter, lens flares.",
    params: &[
        p(
            "rays",
            "Rays",
            "The number of rays from the centre (4: a cross, 6: a hexagonal mirror's star).",
            "rays",
            4.0,
            (2.0, 12.0),
        ),
        p(
            "length",
            "Length",
            "How far the rays reach, as a share of the quad's half side.",
            "share",
            1.0,
            (0.1, 1.0),
        ),
        p(
            "thinness",
            "Thinness",
            "How thin the rays are: higher is thinner.",
            "",
            40.0,
            (5.0, 200.0),
        ),
        p(
            "fringe",
            "Colour fringe",
            "How much further red reaches than green, and green than blue (a share of the \
             length): the tips' colour fringes.",
            "share",
            0.12,
            (0.0, 0.5),
        ),
        p(
            "core",
            "Core",
            "The white-hot round core's brightness over the colour's peak channel.",
            "×",
            2.0,
            (0.0, 8.0),
        ),
        p(
            "core_width",
            "Core width",
            "The core's width as a share of the quad's half side.",
            "share",
            0.12,
            (0.01, 0.5),
        ),
        p(
            "bar",
            "Anamorphic bar",
            "The brightness of a long thin bar along the quad's x axis (an anamorphic lens' \
             streak).",
            "×",
            0.0,
            (0.0, 4.0),
        ),
    ],
    channel: None,
    aliases: &[],
};

/// The built-in looks, in this order (the adapter's shader ids follow it).
/// `wisp`: noise-torn smoke that can dissolve with a glowing edge (SFX-122).
pub const WISP: LookSpec = LookSpec {
    name: "wisp",
    title: "Wisp",
    description: "A soft puff torn by value noise into wisps and clumps, each particle its own \
                  pattern from its seed, drifting with its age; it can dissolve over its life \
                  from the thin parts inward, with a glowing edge where it burns away. Smoke, \
                  nebula dust, flame break-up, the vortex's haze.",
    params: &[
        p(
            "scale",
            "Noise scale",
            "How fine the noise is across the quad: higher gives smaller wisps.",
            "",
            2.5,
            (0.5, 8.0),
        ),
        p(
            "warp",
            "Warp",
            "How far the noise pushes the puff's shape around (0: round).",
            "share",
            0.35,
            (0.0, 1.0),
        ),
        p(
            "speed",
            "Drift",
            "How fast the pattern drifts with the particle's age.",
            "1/s",
            0.4,
            (0.0, 3.0),
        ),
        p(
            "texture",
            "Clumpiness",
            "How much the noise breaks the puff into clumps and holes (0: smooth).",
            "0..1",
            0.6,
            (0.0, 1.0),
        ),
        p(
            "dissolve",
            "Dissolve",
            "How much of the puff burns away by the end of its life, thin parts first (0: \
             none, 1: all).",
            "0..1",
            0.0,
            (0.0, 1.0),
        ),
        p(
            "edge",
            "Edge width",
            "The width of the dissolving edge (in noise values).",
            "",
            0.08,
            (0.01, 0.3),
        ),
        p(
            "edge_glow",
            "Edge glow",
            "The brightness of the dissolving edge over the colour's peak channel.",
            "×",
            2.0,
            (0.0, 8.0),
        ),
    ],
    channel: None,
    aliases: &[],
};

/// The flipbook's numbers, shared by [`SPRITE`] and [`SIX_WAY`] (SFX-125).
const FLIPBOOK: [LookParam; 7] = [
    p(
        "columns",
        "Columns",
        "The atlas' frames across.",
        "frames",
        1.0,
        (1.0, 16.0),
    ),
    p(
        "rows",
        "Rows",
        "The atlas' frames down.",
        "frames",
        1.0,
        (1.0, 16.0),
    ),
    p(
        "frames",
        "Frames",
        "How many of the atlas' frames play (0: all, columns × rows).",
        "frames",
        0.0,
        (0.0, 256.0),
    ),
    p(
        "fps",
        "Frame rate",
        "Frames per second; 0 plays the frames over the particle's life instead.",
        "1/s",
        0.0,
        (0.0, 60.0),
    ),
    p(
        "cycles",
        "Cycles",
        "Over the particle's life (frame rate 0): how many times the frames play.",
        "times",
        1.0,
        (0.0, 8.0),
    ),
    p(
        "random_start",
        "Random start",
        "1: each particle starts on a frame picked from its seed, so neighbours differ; \
             0: all start on the first.",
        "0 or 1",
        0.0,
        (0.0, 1.0),
    ),
    p(
        "blend",
        "Frame blend",
        "1: blend each frame into the next as it plays (smooth with few frames); 0: \
             step from frame to frame.",
        "0 or 1",
        1.0,
        (0.0, 1.0),
    ),
];

/// `sprite`: a texture, or one frame after another of a flipbook atlas (SFX-125).
pub const SPRITE: LookSpec = LookSpec {
    name: "sprite",
    title: "Sprite",
    description: "The emitter's texture (`texture`, an image path) in the particle's colour, or a \
                  flipbook: an atlas of `columns` × `rows` frames read left to right, top to \
                  bottom, played over each particle's life or at a frame rate, each particle \
                  starting on its own frame if asked, neighbouring frames blended so a few \
                  frames play smoothly. Smoke, explosions, fire, anything baked to images.",
    params: &FLIPBOOK,
    channel: None,
    aliases: &[],
};

/// `six_way`: smoke lit by the scene from six baked directions (SFX-132).
pub const SIX_WAY: LookSpec = LookSpec {
    name: "six_way",
    title: "Six-way lit smoke",
    description: "Smoke (or any volume) from two six-way lightmaps: `texture` holds how it looks \
                  lit from the right, the top and the back in its red, green and blue and its \
                  alpha in alpha; `texture2` from the left, the bottom and the front, and how \
                  much it glows by itself in alpha. The scene's lights and environment light \
                  light it from wherever they are, so it shades like a volume. A flipbook as \
                  `sprite`'s. Make the maps with `simple_effects_editor bake --six-way` or a \
                  volume tool such as EmberGen (docs/six-way.md).",
    params: &[
        FLIPBOOK[0],
        FLIPBOOK[1],
        FLIPBOOK[2],
        FLIPBOOK[3],
        FLIPBOOK[4],
        FLIPBOOK[5],
        FLIPBOOK[6],
        p(
            "emissive",
            "Glow",
            "How strongly the glow mask (`texture2`'s alpha) adds the particle's colour by \
             itself (fire inside smoke); 0 none.",
            "×",
            1.0,
            (0.0, 8.0),
        ),
    ],
    channel: None,
    aliases: &["six_way_smoke"],
};

/// `distortion`: no colour, an offset of the scene behind (SFX-241).
pub const DISTORTION: LookSpec = LookSpec {
    name: "distortion",
    title: "Distortion",
    description: "Draws no colour of its own: it bends what the camera has drawn behind the \
                  particle, as hot air, a shockwave's front or a lens does. Each pixel inside \
                  the particle shows the picture from a little way off: pushed along the line \
                  from the centre in a ring (a shockwave, a lens) and wobbled by a drifting \
                  noise (heat). The particle's alpha fades it, the scene in front of the \
                  particle hides it; its colour and blend are not used. It bends everything \
                  drawn before it, other particles too.",
    params: &[
        p(
            "strength",
            "Strength",
            "How far the picture behind is shifted at most, as a share of the particle's half \
             size (so it is the same at any resolution and shrinks with distance as the \
             particle does). 0 bends nothing.",
            "× half size",
            0.1,
            (0.0, 0.5),
        ),
        p(
            "radial",
            "Radial push",
            "The share of the push along the line from the centre: above 0 each pixel shows \
             what lies further out (the picture is squeezed toward the centre, as behind a \
             shockwave's front), below 0 further in (magnified, as behind a lens). 0: only \
             the wobble.",
            "×",
            1.0,
            (-1.0, 1.0),
        ),
        p(
            "radius",
            "Ring radius",
            "Where the radial push is strongest, as a share of the quad's half side: near 1 a \
             ring at the rim, around 0.5 with a wide ring a soft blob.",
            "share",
            0.6,
            (0.0, 1.0),
        ),
        p(
            "width",
            "Ring width",
            "How wide the ring of the radial push is around its radius, as a share of the \
             quad's half side: small is a thin front, large the whole particle.",
            "share",
            0.25,
            (0.02, 1.0),
        ),
        p(
            "noise",
            "Wobble",
            "The share of a drifting noise in the push (heat haze), strongest at the centre \
             and fading to the rim; each particle has its own pattern. 0: none.",
            "×",
            0.0,
            (0.0, 1.0),
        ),
        p(
            "scale",
            "Wobble scale",
            "How fine the wobble is across the quad: higher gives smaller ripples.",
            "",
            3.0,
            (0.5, 8.0),
        ),
        p(
            "speed",
            "Wobble drift",
            "How fast the wobble's pattern drifts with the particle's age.",
            "1/s",
            1.0,
            (0.0, 4.0),
        ),
    ],
    channel: None,
    aliases: &[],
};

/// The marks of the [`SHAPE`] look by their `kind` number (SFX-267).
pub const SHAPE_KINDS: [&str; 8] = [
    "ring",
    "heart",
    "plus",
    "cross",
    "arrow",
    "chevron",
    "exclamation",
    "warning",
];

/// `shape`: a mark drawn from a signed distance, no texture (SE23, SFX-267).
pub const SHAPE: LookSpec = LookSpec {
    name: "shape",
    title: "Shape",
    description: "A mark drawn from a signed distance on the quad, with no texture, in the \
                  particle's colour: a ring (solid, dashed or dotted), a heart, a plus, a \
                  cross, an arrow, a chevron, an exclamation mark or a warning triangle, its \
                  edge antialiased at any distance, with an optional glow and outline. It \
                  reads the `shape` channel's x: a turn of the mark in turns (a curve over the \
                  effect's age turns a dashed ring steadily). Status icons, UI and ground \
                  rings, telegraphs, cozy effects.",
    params: &[
        p(
            "kind",
            "Mark",
            "Which mark: 0 ring, 1 heart, 2 plus, 3 cross, 4 arrow (pointing up the quad), 5 \
             chevron (pointing up), 6 exclamation mark, 7 warning triangle (an exclamation \
             mark cut out of a triangle). Rounded to a whole number.",
            "0..7",
            0.0,
            (0.0, 7.0),
        ),
        p(
            "size",
            "Size",
            "How far the mark reaches from the quad's centre, as a share of its half side (a \
             ring's radius at the middle of its line). Keep it with half the width below 1 so \
             the quad does not cut the mark.",
            "share",
            0.8,
            (0.05, 1.0),
        ),
        p(
            "width",
            "Line width",
            "The width of the mark's lines as a share of the quad's half side: the ring's, the \
             plus' and the cross' arms, the arrow's shaft, the chevron, the exclamation mark \
             (its dot a little wider). The heart and the warning triangle's outside do not use \
             it.",
            "share",
            0.15,
            (0.01, 0.6),
        ),
        p(
            "dashes",
            "Dashes",
            "A ring's dashes around it (rounded to a whole number); below 1 the ring is solid. \
             Other marks do not use it.",
            "dashes",
            0.0,
            (0.0, 48.0),
        ),
        p(
            "duty",
            "Dash share",
            "How much of each dash's period the dash fills: 0.5 dashes as long as the gaps, 0 \
             round dots as wide as the line, 1 solid.",
            "0..1",
            0.5,
            (0.0, 1.0),
        ),
        p(
            "soft",
            "Softness",
            "How soft the mark's edge is, as a share of the quad's half side: the edge blurs \
             over twice this. It is never sharper than a screen pixel (antialiased).",
            "share",
            0.02,
            (0.0, 0.3),
        ),
        p(
            "glow",
            "Glow",
            "The strength of a halo around the mark (0 none, 1 full), fading over about a \
             tenth of the quad's half side and gone at its inscribed circle.",
            "0..1",
            0.0,
            (0.0, 1.0),
        ),
        p(
            "outline",
            "Outline",
            "0: the mark filled; above 0 only a line of this width (a share of the quad's half \
             side) along its edge: a hollow heart, two thin rings for a ring.",
            "share",
            0.0,
            (0.0, 0.3),
        ),
    ],
    channel: Some((
        "shape",
        "x: a turn of the mark in its quad, in turns (1 a full turn, counter-clockwise), added \
         to the particle's rotation; a curve over the effect's age (NodeAge, Extrapolate after \
         its last key) turns it steadily. y, z, w unused.",
    )),
    aliases: &[],
};

/// The distance from `p` to the segment from `a` to `b`.
fn seg(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (pa, ba) = ([p[0] - a[0], p[1] - a[1]], [b[0] - a[0], b[1] - a[1]]);
    let t = ((pa[0] * ba[0] + pa[1] * ba[1]) / (ba[0] * ba[0] + ba[1] * ba[1]).max(1e-12))
        .clamp(0.0, 1.0);
    (pa[0] - ba[0] * t).hypot(pa[1] - ba[1] * t)
}

/// The signed distance from `p` to the axis-aligned box of half extents `b` round the origin.
fn sd_box(p: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (p[0].abs() - b[0], p[1].abs() - b[1]);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0)
}

/// The signed distance from `p` to the triangle `a`, `b`, `c`: the nearest edge's distance,
/// negative inside (on the same side of all three edges; no inside without an area).
fn sd_tri(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    let d = seg(p, a, b).min(seg(p, b, c)).min(seg(p, c, a));
    let side =
        |u: [f32; 2], v: [f32; 2]| (v[0] - u[0]) * (p[1] - u[1]) - (v[1] - u[1]) * (p[0] - u[0]);
    let (s1, s2, s3) = (side(a, b), side(b, c), side(c, a));
    // A triangle of no area has no inside (a mark of size 0).
    let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let inside = area != 0.0
        && ((s1 >= 0.0 && s2 >= 0.0 && s3 >= 0.0) || (s1 <= 0.0 && s2 <= 0.0 && s3 <= 0.0));
    if inside { -d } else { d }
}

/// `p` turned by −45°: `((x + y)/√2, (y − x)/√2)`.
fn r45(p: [f32; 2]) -> [f32; 2] {
    let k = std::f32::consts::FRAC_1_SQRT_2;
    [(p[0] + p[1]) * k, (p[1] - p[0]) * k]
}

/// The plus of arms `s` long and `h` half wide.
fn sd_plus(p: [f32; 2], s: f32, h: f32) -> f32 {
    sd_box(p, [s, h]).min(sd_box(p, [h, s]))
}

/// [`SHAPE`]'s `kind` as an index into [`SHAPE_KINDS`]: rounded (ties to even), clamped to
/// 0..7, NaN 0 (SFX-267).
pub fn shape_kind(kind: f32) -> usize {
    if kind.is_nan() {
        0
    } else {
        kind.round_ties_even().clamp(0.0, 7.0) as usize
    }
}

/// The signed distance (negative inside) from `p` (the quad's point in its half sides, already
/// turned) to [`SHAPE`]'s mark of the numbers `v` (kind, size, width, dashes, duty, soft, glow,
/// outline), SFX-268. `looks/shape.wesl` repeats it.
pub fn shape_distance(p: [f32; 2], v: [f32; 8]) -> f32 {
    let [kind, size, width, dashes, duty, _, _, outline] = v;
    let s = size.max(0.0);
    let w = width.max(0.0);
    let h = w * 0.5;
    let len = |q: [f32; 2]| q[0].hypot(q[1]);
    let d = match shape_kind(kind) {
        0 => {
            let rho = len(p);
            let ring = (rho - s).abs() - h;
            let n = dashes.round_ties_even();
            if n >= 1.0 && duty < 1.0 {
                let period = std::f32::consts::TAU / n;
                let theta = p[1].atan2(p[0]);
                let phi = theta - period * (theta / period).round_ties_even();
                let alpha = duty.max(0.0) * period * 0.5;
                if phi.abs() <= alpha {
                    ring
                } else {
                    let (sa, ca) = alpha.sin_cos();
                    let (sp, cp) = phi.abs().sin_cos();
                    (rho * cp - s * ca).hypot(rho * sp - s * sa) - h
                }
            } else {
                ring
            }
        }
        1 => {
            let k = std::f32::consts::FRAC_1_SQRT_2;
            let a = s / (0.5 + 0.5 * k);
            let y0 = -a * (0.5 + 0.5 * k - k) * 0.5;
            let square = sd_box(r45([p[0], p[1] - y0]), [a * 0.5, a * 0.5]);
            let (cx, cy) = (a * 0.5 * k, y0 + a * 0.5 * k);
            let left = len([p[0] + cx, p[1] - cy]) - a * 0.5;
            let right = len([p[0] - cx, p[1] - cy]) - a * 0.5;
            square.min(left).min(right)
        }
        2 => sd_plus(p, s, h),
        3 => sd_plus(r45(p), s, h),
        4 => {
            let shaft = sd_box([p[0], p[1] + 0.4 * s], [h, 0.6 * s]);
            let head = sd_tri(p, [0.0, s], [-0.6 * s, 0.1 * s], [0.6 * s, 0.1 * s]);
            shaft.min(head)
        }
        5 => {
            let tip = [0.0, 0.5 * s];
            seg(p, [-s, -0.5 * s], tip).min(seg(p, tip, [s, -0.5 * s])) - h
        }
        6 => {
            let bar = seg(p, [0.0, -0.3 * s], [0.0, s - h]) - h;
            let dot = len([p[0], p[1] + s - 0.6 * w]) - 0.6 * w;
            bar.min(dot)
        }
        _ => {
            let tri = sd_tri(p, [0.0, s], [-s, -0.75 * s], [s, -0.75 * s]);
            let bar = seg(p, [0.0, -0.1 * s], [0.0, 0.4 * s]) - 0.4 * w;
            let dot = len([p[0], p[1] + 0.4 * s]) - 0.5 * w;
            tri.max(-bar.min(dot))
        }
    };
    if outline > 0.0 {
        d.abs() - outline * 0.5
    } else {
        d
    }
}

/// [`SHAPE`]'s coverage in `0..=1` at `q` (the quad's point in `[−1, 1]²`) for the channel's
/// `turn` (in turns), one screen pixel `px` (in the quad's half sides) and its numbers `v`,
/// SFX-269: the mark's fill with an edge never narrower than a pixel, and its halo.
/// `looks/shape.wesl` repeats it.
pub fn shape_coverage(q: [f32; 2], turn: f32, px: f32, v: [f32; 8]) -> f32 {
    let (soft, glow) = (v[5], v[6]);
    let (s, c) = (std::f32::consts::TAU * turn).sin_cos();
    // Turned by −2π·turn, so the mark turns by +turn.
    let p = [c * q[0] + s * q[1], c * q[1] - s * q[0]];
    let d = shape_distance(p, v);
    let nan0 = |x: f32| if x.is_nan() { 0.0 } else { x };
    let e = nan0(soft).max(nan0(px)).max(1e-4);
    let fill = 1.0 - smoothstep(-e, e, d);
    let r = q[0].hypot(q[1]);
    let halo =
        nan0(glow).clamp(0.0, 1.0) * (-d.max(0.0) / 0.1).exp() * ((1.0 - r) / 0.3).clamp(0.0, 1.0);
    fill + (1.0 - fill) * halo
}

/// The built-in looks, in this order (the adapter's shader ids follow it).
pub const LOOKS: [&LookSpec; 13] = [
    &SOFT_GLOW,
    &STREAK,
    &STAR,
    &BEAM,
    &FLAME,
    &TWINKLE,
    &GLOW,
    &SPIKES,
    &WISP,
    &SPRITE,
    &SIX_WAY,
    &DISTORTION,
    &SHAPE,
];

/// The built-in looks' names, in [`LOOKS`]' order (an emitter's `look` choice).
pub const NAMES: &[&str] = &[
    "soft_glow",
    "streak",
    "star",
    "beam",
    "flame",
    "twinkle",
    "glow",
    "spikes",
    "wisp",
    "sprite",
    "six_way",
    "distortion",
    "shape",
];

/// A flipbook's frames at a moment (SFX-125): frame `a` blended toward frame `b` by `t`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlipFrames {
    pub a: u32,
    pub b: u32,
    pub t: f32,
}

/// [`SPRITE`]'s frames for a particle `age` seconds old, `age_norm` through its life, with
/// `seed`, for its numbers `v` (columns, rows, frames, fps, cycles, random_start, blend),
/// SFX-125. `looks/sprite.wesl` repeats it.
pub fn flipbook_frames(age: f32, age_norm: f32, seed: u32, v: [f32; 7]) -> FlipFrames {
    let [columns, rows, frames, fps, cycles, random_start, blend] = v;
    let cells = columns.round_ties_even().max(1.0) * rows.round_ties_even().max(1.0);
    let n = if frames.round_ties_even() >= 1.0 {
        frames.round_ties_even().min(cells)
    } else {
        cells
    };
    let start = if random_start >= 0.5 {
        (hash01(seed ^ 0x2c1b_3c6d) * n).floor()
    } else {
        0.0
    };
    let pos = if fps > 0.0 {
        age * fps
    } else {
        age_norm.clamp(0.0, 1.0) * n * cycles.max(0.0)
    };
    // Over one life without a random start the last frame holds at the end (not the first).
    let pos = if fps <= 0.0 && start == 0.0 && cycles.max(0.0) <= 1.0 {
        pos.min(n - 1.0)
    } else {
        pos
    };
    let f = pos + start;
    let whole = f.floor();
    let a = whole.rem_euclid(n);
    let b = (whole + 1.0).rem_euclid(n);
    let t = if blend >= 0.5 && n > 1.0 {
        f - whole
    } else {
        0.0
    };
    FlipFrames {
        a: a as u32,
        b: b as u32,
        t,
    }
}

/// The texture coordinate of `uv` (in `[0, 1]²` over the quad) inside frame `frame` of an atlas
/// of `columns` × `rows` frames, read left to right, top to bottom (SFX-125).
pub fn flipbook_uv(frame: u32, columns: f32, rows: f32, uv: [f32; 2]) -> [f32; 2] {
    let c = columns.round_ties_even().max(1.0);
    let r = rows.round_ties_even().max(1.0);
    let f = frame as f32;
    let col = f.rem_euclid(c);
    let row = (f / c).floor().rem_euclid(r);
    [(col + uv[0]) / c, (row + uv[1]) / r]
}

/// The six directions of a six-way lightmap (SFX-132), in its channels' order (`texture`'s red,
/// green, blue, then `texture2`'s): right, top, back, left, bottom, front, as normals in the
/// camera's frame (x right, y up, z toward the camera) for a particle turned by `rotation`
/// radians (as its quad is). "Back" faces away from the camera: light from behind the smoke.
pub fn six_way_axes(rotation: f32) -> [[f32; 3]; 6] {
    let (s, c) = rotation.sin_cos();
    let right = [c, s, 0.0];
    let up = [-s, c, 0.0];
    let neg = |v: [f32; 3]| v.map(|x| -x);
    [
        right,
        up,
        [0.0, 0.0, -1.0],
        neg(right),
        neg(up),
        [0.0, 0.0, 1.0],
    ]
}

/// The light a six-way texel receives (SFX-132): `Σ mᵢ · directᵢ + mean(m) · indirect`, `m` the
/// six lightmap values in [`six_way_axes`]' order, `directᵢ` the scene's direct light on a
/// surface facing axis `i` and `indirect` its ambient and environment light.
pub fn six_way_light(m: [f32; 6], direct: [[f32; 3]; 6], indirect: [f32; 3]) -> [f32; 3] {
    let mean = m.iter().sum::<f32>() / 6.0;
    let mut out = indirect.map(|c| c * mean);
    for (mi, d) in m.iter().zip(direct) {
        for k in 0..3 {
            out[k] += mi * d[k];
        }
    }
    out
}

/// A six-way particle's colour (SFX-132) before its blend: rgb `colour · light + colour ·
/// emissive · glow`, alpha `colour.a · alpha`, with `alpha` the first map's alpha and `glow` the
/// second's.
pub fn six_way_color(
    colour: [f32; 4],
    light: [f32; 3],
    alpha: f32,
    glow: f32,
    emissive: f32,
) -> [f32; 4] {
    let e = emissive * glow;
    [
        colour[0] * (light[0] + e),
        colour[1] * (light[1] + e),
        colour[2] * (light[2] + e),
        colour[3] * alpha,
    ]
}

/// Value noise in `0..1` at `(x, y)` (SFX-122): the corners of its unit cell hashed as
/// `hash01(hash_u32(ix ^ hash_u32(iy)))` (the integer parts as `u32`), blended with the
/// quintic `6t⁵ − 15t⁴ + 10t³`. `looks/wisp.wesl` repeats it.
pub fn value_noise(x: f32, y: f32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (ix, iy) = (fx as i32 as u32, fy as i32 as u32);
    let corner = |i: u32, j: u32| {
        hash01(crate::rng::hash_u32(
            ix.wrapping_add(i) ^ crate::rng::hash_u32(iy.wrapping_add(j)),
        ))
    };
    let ease = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (ease(x - fx), ease(y - fy));
    let bottom = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * u;
    let top = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * u;
    bottom + (top - bottom) * v
}

/// Three octaves of [`value_noise`] (each twice as fine and half as strong, the second and
/// third shifted by (17.3, 9.1) and (34.6, 18.2)), over 1.75: in `0..1` (SFX-122).
pub fn fbm(x: f32, y: f32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 1.0;
    let mut f = 1.0;
    for o in 0..3 {
        let s = o as f32;
        sum += amp * value_noise(x * f + 17.3 * s, y * f + 9.1 * s);
        amp *= 0.5;
        f *= 2.0;
    }
    sum / 1.75
}

/// The wisp's terms at a point of its quad (SFX-122): its `density`, the share it `keep`s
/// while dissolving and the glowing `rim`; `looks/wisp.wesl` repeats it and draws `colour ·
/// density · keep + peak · rim · density`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WispTerms {
    pub density: f32,
    pub keep: f32,
    pub rim: f32,
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// [`WISP`]'s terms at `q` (the quad's point in `[-1, 1]²`) for a particle `age` seconds old,
/// `age_norm` through its life, with `seed`, for its numbers `v` (scale, warp, speed, texture,
/// dissolve, edge, edge_glow), SFX-122.
pub fn wisp_terms(q: [f32; 2], age: f32, age_norm: f32, seed: u32, v: [f32; 7]) -> WispTerms {
    let [scale, warp, speed, texture, dissolve, edge, edge_glow] = v;
    let ox = hash01(seed ^ 0x1656_67b1) * 64.0;
    let oy = hash01(seed ^ 0xd3a2_646c) * 64.0 + age * speed;
    let (px, py) = (q[0] * scale + ox, q[1] * scale + oy);
    let n1 = fbm(px, py);
    let n2 = fbm(px + 5.2, py + 1.3);
    let (wx, wy) = (
        q[0] + warp * (n1 - 0.5) * 2.0,
        q[1] + warp * (n2 - 0.5) * 2.0,
    );
    let d2 = wx * wx + wy * wy;
    let edge_q = (1.0 - q[0] * q[0] - q[1] * q[1]).clamp(0.0, 1.0);
    let base = (1.0 - d2).clamp(0.0, 1.0).powi(2) * edge_q;
    let density = base * (1.0 - texture + texture * 2.0 * n2).max(0.0);
    let e = edge.max(1e-3);
    let th = dissolve * age_norm * (1.0 + e) - e;
    let keep = smoothstep(th, th + e, n1);
    let rim = keep
        * (1.0 - smoothstep(th + e, th + 2.0 * e, n1))
        * edge_glow
        * (th / e + 1.0).clamp(0.0, 1.0);
    WispTerms { density, keep, rim }
}

/// The spikes' terms at a point of the quad (SFX-119): `rays` per colour channel (red, green,
/// blue), the white `core` and the anamorphic `bar`; `looks/spikes.wesl` repeats it and draws
/// `colour · rays + peak · core + colour · bar`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpikeTerms {
    pub rays: [f32; 3],
    pub core: f32,
    pub bar: f32,
}

/// [`SPIKES`]' terms at `q` (the quad's point in `[-1, 1]²`, already turned by the particle's
/// rotation) for its numbers `v` (rays, length, thinness, fringe, core, core_width, bar),
/// SFX-119.
pub fn spike_terms(q: [f32; 2], v: [f32; 7]) -> SpikeTerms {
    let [rays, length, thinness, fringe, core, core_width, bar] = v;
    let (x, y) = (q[0], q[1]);
    let d2 = x * x + y * y;
    let edge = (1.0 - d2).clamp(0.0, 1.0);
    let mask = edge * edge;
    let n = rays.round_ties_even().max(1.0);
    // The nearest ray: the point's distances along and across it.
    let step = std::f32::consts::TAU / n;
    let a = y.atan2(x);
    let off = a - (a / step).round_ties_even() * step;
    let r = d2.sqrt();
    let (along, across) = (r * off.cos(), (r * off.sin()).abs());
    let mut out = [0.0; 3];
    for (c, o) in out.iter_mut().enumerate() {
        let len = (length * (1.0 + fringe * (1.0 - c as f32))).max(1e-3);
        let left = (1.0 - along / len).max(0.0);
        *o = if along > 0.0 && left > 0.0 {
            (-thinness * across / left).exp() * left * left * mask
        } else {
            0.0
        };
    }
    let cw = core_width.max(1e-3);
    SpikeTerms {
        rays: out,
        core: core * (-d2 / (cw * cw)).exp() * mask,
        bar: bar * (-2.0 * thinness * y.abs()).exp() * (1.0 - x.abs()).max(0.0).powi(2) * mask,
    }
}

/// The glow's terms at a point of its quad (SFX-118); `looks/glow.wesl` repeats it and draws
/// `mix(colour, peak, white) · falloff + peak · core + colour · rim`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlowTerms {
    pub falloff: f32,
    pub white: f32,
    pub core: f32,
    pub rim: f32,
}

/// [`GLOW`]'s terms at squared distance `d2` from the quad's centre (over its half side) for
/// its numbers `v` (profile, width, tail, whiten, core, rim, rim_power), SFX-118.
pub fn glow_terms(d2: f32, v: [f32; 7]) -> GlowTerms {
    let [profile, width, tail, whiten, core, rim, rim_power] = v;
    let w = width.max(1e-3);
    let x2 = d2 / (w * w);
    let edge = (1.0 - d2).clamp(0.0, 1.0);
    let mask = edge * edge;
    let shape = match profile.round_ties_even().clamp(0.0, 2.0) as u32 {
        0 => (-x2).exp(),
        1 => 1.0 / (1.0 + x2),
        _ => (1.0 + x2).powf(-tail.max(0.1)),
    };
    let falloff = shape * mask;
    let nz = (1.0 - d2).max(0.0).sqrt();
    GlowTerms {
        falloff,
        white: (whiten * falloff).clamp(0.0, 1.0),
        core: core * (-16.0 * x2).exp() * mask,
        rim: rim * (1.0 - nz).powf(rim_power.max(0.1)) * ((1.0 - d2) * 8.0).clamp(0.0, 1.0),
    }
}

/// A particle's twinkle pulse in `0..=1` at `age` seconds (SFX-113): its rate and phase come
/// from its seed, so particles pulse out of step. `looks/twinkle.wesl` repeats it.
pub fn twinkle_pulse(age: f32, seed: u32, rate: f32, spread: f32) -> f32 {
    let h1 = hash01(seed);
    let h2 = hash01(seed ^ 0x9e37_79b9);
    let r = rate * (1.0 + spread * (2.0 * h2 - 1.0));
    let phase = (age * r + h1).fract();
    0.5 - 0.5 * (std::f32::consts::TAU * phase).cos()
}

/// The twinkle's brightness factor for a `pulse` (SFX-113): `1 − depth` at the bottom, `peak`
/// at the top, shaped by `sharpness`.
pub fn twinkle_gain(pulse: f32, depth: f32, sharpness: f32, peak: f32) -> f32 {
    let low = 1.0 - depth;
    low + (peak - low) * pulse.max(0.0).powf(sharpness)
}

/// A hash of `x` in `[0, 1)`, the shader's `particle_hash01`.
pub(crate) fn hash01(x: u32) -> f32 {
    (crate::rng::hash_u32(x) >> 8) as f32 * (1.0 / 16_777_216.0)
}

/// The look a name or alias means.
pub fn find(name: &str) -> Option<&'static LookSpec> {
    LOOKS
        .iter()
        .copied()
        .find(|l| l.name == name || l.aliases.contains(&name))
}

/// The index of the look a name or alias means in [`LOOKS`].
pub fn index(name: &str) -> Option<usize> {
    find(name).and_then(|l| NAMES.iter().position(|n| *n == l.name))
}

/// A look's parameter values in its spec's order: the definition's, else the defaults.
pub fn values(spec: &LookSpec, params: &BTreeMap<String, f32>) -> Vec<f32> {
    spec.params
        .iter()
        .map(|p| params.get(p.name).copied().unwrap_or(p.default))
        .collect()
}

/// Every built-in look's parameters with their default values (what a file holds when it
/// writes them all).
pub fn defaults(spec: &LookSpec) -> BTreeMap<String, f32> {
    spec.params
        .iter()
        .map(|p| (p.name.to_string(), p.default))
        .collect()
}

/// The emitters whose look is none of `known` (an app's registered looks, aliases included),
/// as validation errors naming the known ones (SFX-076). The core cannot know an app's own
/// looks, so [`crate::param::validate`] does not check names; loaders call this with theirs.
pub fn unknown_looks(def: &EffectDef, known: &[&str]) -> Vec<ValidationError> {
    let mut list: Vec<&str> = known.to_vec();
    list.sort_unstable();
    list.dedup();
    def.emitters
        .iter()
        .filter(|e| !known.contains(&e.appearance.look.as_str()))
        .map(|e| ValidationError {
            path: format!("{}.look", e.name),
            message: format!(
                "unknown look `{}` (known looks: {})",
                e.appearance.look,
                list.join(", ")
            ),
        })
        .collect()
}

/// The problems of a built-in look's parameters in `def` (SFX-076): a key the look does not
/// have, or more numbers than [`MAX_LOOK_PARAMS`] for a look of the app's own.
pub(crate) fn check_params(def: &EffectDef) -> Vec<ValidationError> {
    let mut out = Vec::new();
    for e in &def.emitters {
        let params = &e.appearance.params;
        match find(&e.appearance.look) {
            Some(spec) => {
                for key in params.keys() {
                    if !spec.params.iter().any(|p| p.name == key) {
                        let names: Vec<&str> = spec.params.iter().map(|p| p.name).collect();
                        out.push(ValidationError {
                            path: format!("{}.look.{key}", e.name),
                            message: format!(
                                "the look `{}` has no parameter `{key}` ({})",
                                spec.name,
                                if names.is_empty() {
                                    "it has none".to_string()
                                } else {
                                    format!("its parameters: {}", names.join(", "))
                                }
                            ),
                        });
                    }
                }
            }
            None if params.len() > MAX_LOOK_PARAMS => out.push(ValidationError {
                path: format!("{}.look", e.name),
                message: format!(
                    "{} look parameters, at most {MAX_LOOK_PARAMS}",
                    params.len()
                ),
            }),
            None => {}
        }
        for key in params.keys() {
            if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                out.push(ValidationError {
                    path: format!("{}.look", e.name),
                    message: format!("look parameter name `{key}`: letters, digits and `_` only"),
                });
            }
        }
    }
    out
}

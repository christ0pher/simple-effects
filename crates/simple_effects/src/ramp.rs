//! Named colour ramps and curve shapes over a particle's life (spec docs/spec.md SFX-312), so
//! an author (or an agent) names a look instead of typing keys: `fire_cooling`, `ice`, … for a
//! colour, `pop`, `swell`, `fade_out`, … for a size or an alpha. Data, pure.
//!
//! The ramps are our own numbers, made for this library (linear RGBA, HDR: a channel over 1
//! glows under bloom); the ideas are the common ones of game VFX (a fire cooling from white
//! through orange to dark red, an ice blue fading to deep blue).

use crate::curve::{Curve, Key};
use crate::prop::{Input, Prop};
use glam::Vec4;

/// A colour ramp: its name, what it is, its keys (life 0..1, linear RGBA).
pub struct Palette {
    pub name: &'static str,
    pub description: &'static str,
    pub keys: &'static [(f32, [f32; 4])],
}

/// A curve shape: its name, what it is, its keys (life 0..1, value 0..1).
pub struct Profile {
    pub name: &'static str,
    pub description: &'static str,
    pub keys: &'static [(f32, f32)],
}

/// The colour ramps (SFX-312).
pub const PALETTES: &[Palette] = &[
    Palette {
        name: "fire_cooling",
        description: "white-hot, then orange, red and dark as it cools; additive",
        keys: &[
            (0.0, [8.0, 5.0, 2.0, 1.0]),
            (0.3, [4.0, 1.4, 0.3, 0.9]),
            (0.7, [1.2, 0.25, 0.05, 0.5]),
            (1.0, [0.1, 0.05, 0.04, 0.0]),
        ],
    },
    Palette {
        name: "spark",
        description: "a hot yellow-white spark turning orange and red before it goes out",
        keys: &[
            (0.0, [10.0, 7.0, 3.0, 1.0]),
            (0.6, [5.0, 1.6, 0.3, 1.0]),
            (1.0, [1.0, 0.2, 0.05, 0.0]),
        ],
    },
    Palette {
        name: "ice",
        description: "a pale icy white to deep blue",
        keys: &[
            (0.0, [2.5, 3.5, 4.5, 1.0]),
            (0.5, [0.6, 1.2, 2.2, 0.7]),
            (1.0, [0.2, 0.4, 0.9, 0.0]),
        ],
    },
    Palette {
        name: "poison",
        description: "an acid green going murky",
        keys: &[
            (0.0, [1.5, 4.0, 0.6, 1.0]),
            (0.5, [0.4, 1.6, 0.2, 0.6]),
            (1.0, [0.1, 0.3, 0.05, 0.0]),
        ],
    },
    Palette {
        name: "arcane",
        description: "a violet-white spell light deepening to purple",
        keys: &[
            (0.0, [3.0, 1.5, 5.0, 1.0]),
            (0.5, [1.2, 0.3, 2.5, 0.7]),
            (1.0, [0.3, 0.05, 0.8, 0.0]),
        ],
    },
    Palette {
        name: "holy",
        description: "a warm white-gold to amber",
        keys: &[
            (0.0, [6.0, 5.5, 3.5, 1.0]),
            (0.5, [2.5, 2.0, 0.8, 0.6]),
            (1.0, [1.0, 0.7, 0.2, 0.0]),
        ],
    },
    Palette {
        name: "plasma",
        description: "a cyan-white core to electric blue and violet",
        keys: &[
            (0.0, [3.0, 5.0, 6.0, 1.0]),
            (0.4, [0.8, 2.0, 6.0, 0.8]),
            (1.0, [0.4, 0.2, 2.0, 0.0]),
        ],
    },
    Palette {
        name: "smoke",
        description: "grey smoke (alpha blended): fades in, thins out",
        keys: &[
            (0.0, [0.35, 0.33, 0.3, 0.0]),
            (0.15, [0.3, 0.29, 0.27, 0.6]),
            (1.0, [0.2, 0.2, 0.2, 0.0]),
        ],
    },
];

/// The curve shapes (SFX-312).
pub const PROFILES: &[Profile] = &[
    Profile {
        name: "pop",
        description: "up to full at once (a tenth of the life), then held",
        keys: &[(0.0, 0.0), (0.08, 1.0), (1.0, 1.0)],
    },
    Profile {
        name: "swell",
        description: "growing from a third to full over the life",
        keys: &[(0.0, 0.3), (1.0, 1.0)],
    },
    Profile {
        name: "fade_out",
        description: "full at birth, down to nothing at death",
        keys: &[(0.0, 1.0), (1.0, 0.0)],
    },
    Profile {
        name: "fade_in_out",
        description: "in over the first fifth, held, out over the last third",
        keys: &[(0.0, 0.0), (0.2, 1.0), (0.7, 1.0), (1.0, 0.0)],
    },
    Profile {
        name: "flicker",
        description: "an uneven flicker, dying down",
        keys: &[
            (0.0, 1.0),
            (0.1, 0.4),
            (0.2, 1.0),
            (0.3, 0.5),
            (0.45, 1.0),
            (0.6, 0.35),
            (0.75, 0.9),
            (1.0, 0.0),
        ],
    },
    Profile {
        name: "pulse",
        description: "two beats over the life",
        keys: &[(0.0, 0.0), (0.25, 1.0), (0.5, 0.0), (0.75, 1.0), (1.0, 0.0)],
    },
];

pub fn palette(name: &str) -> Option<&'static Palette> {
    PALETTES.iter().find(|p| p.name == name)
}

pub fn profile(name: &str) -> Option<&'static Profile> {
    PROFILES.iter().find(|p| p.name == name)
}

impl Palette {
    /// The keys with the RGB times `brightness` (alpha kept).
    pub fn keys_scaled(&self, brightness: f32) -> Vec<(f32, Vec4)> {
        self.keys
            .iter()
            .map(|(t, [r, g, b, a])| {
                (
                    *t,
                    Vec4::new(r * brightness, g * brightness, b * brightness, *a),
                )
            })
            .collect()
    }

    /// The ramp as a colour property over the particle's life (SFX-312).
    pub fn prop(&self, brightness: f32) -> Prop<Vec4> {
        let keys = self
            .keys_scaled(brightness)
            .into_iter()
            .map(|(t, v)| Key::new(t, v))
            .collect();
        Prop::curve(Input::ParticleAgeNorm, Curve::new(keys))
    }
}

impl Profile {
    /// The keys with the values times `scale`.
    pub fn keys_scaled(&self, scale: f32) -> Vec<(f32, f32)> {
        self.keys.iter().map(|(t, v)| (*t, v * scale)).collect()
    }

    /// The shape as a property over the particle's life, `scale` at its full (SFX-312).
    pub fn prop(&self, scale: f32) -> Prop<f32> {
        let keys = self
            .keys_scaled(scale)
            .into_iter()
            .map(|(t, v)| Key::new(t, v))
            .collect();
        Prop::curve(Input::ParticleAgeNorm, Curve::new(keys))
    }
}

//! The built-in effects (spec `simple_effects.md` SFX-021, SFX-082): data files, one
//! `*.effect.ron` each in the crate's `assets/effects/` ([`DIR`]), embedded in the library and
//! registered by name when [`SimpleEffectsPlugin`](crate::SimpleEffectsPlugin) is added. An app
//! or the editor can load the same directory through the asset server
//! ([`EffectFilesPlugin`](crate::files::EffectFilesPlugin)), so edits to the files show live.
//!
//! `thruster_flame` is the first effect (SE0); `sparks`, `muzzle_flash`, `laser_beam` and
//! `dust_motes` are the test presets of SE1b (SFX-058..SFX-061), `smoke_trail` and `vortex`
//! those of SE2's emitters and fields (SFX-099), each an original effect whose `provenance`
//! names what inspired it. Code-defined effects stay supported:
//! [`SimpleEffectsApp::register_effect`] (the
//! crate's `examples/code_effect.rs`).

use crate::files::{KnownLooks, parse_effect};
use crate::{EffectRegistry, SimpleEffectsApp};
use bevy::prelude::{App, error};
use simple_effects::EffectDef;

/// The shipped effects directory: the crate's `assets/effects` (absolute, from the crate's
/// manifest directory at build time).
pub const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/effects");

/// The shipped recipes directory (SFX-314): the crate's `assets/recipes`, one emitter per
/// `*.recipe.ron` (absolute, from the crate's manifest directory at build time).
pub const RECIPES_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/recipes");

macro_rules! recipe {
    ($file:literal) => {
        ($file, include_str!(concat!("../../assets/recipes/", $file)))
    };
}

/// The shipped recipes built into the binary (SFX-314), `(file, text)` in the files' order: what
/// a tool without [`RECIPES_DIR`] (an installed binary) reads. A test holds it to the directory.
pub const RECIPES: [(&str, &str); 14] = [
    recipe!("beam_strand.recipe.ron"),
    recipe!("core_glow.recipe.ron"),
    recipe!("debris.recipe.ron"),
    recipe!("distortion_haze.recipe.ron"),
    recipe!("embers.recipe.ron"),
    recipe!("flash.recipe.ron"),
    recipe!("glint.recipe.ron"),
    recipe!("ground_dust.recipe.ron"),
    recipe!("ground_ring.recipe.ron"),
    recipe!("ribbon_trail.recipe.ron"),
    recipe!("shockwave_ring.recipe.ron"),
    recipe!("smoke_column.recipe.ron"),
    recipe!("smoke_puff.recipe.ron"),
    recipe!("spark_burst.recipe.ron"),
];

/// One built-in effect: its name, file and text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Builtin {
    pub name: &'static str,
    /// The file's name in [`DIR`].
    pub file: &'static str,
    /// The file's text as it was built in.
    pub text: &'static str,
}

impl Builtin {
    /// The definition the file holds, checked against the built-in looks; an error names the
    /// file and line (a test keeps every built-in file valid).
    pub fn def(&self) -> Result<EffectDef, String> {
        parse_effect(self.file, self.text, &builtin_looks())
    }
}

/// The built-in looks' names and their older names.
pub fn builtin_looks() -> Vec<String> {
    simple_effects::look::LOOKS
        .iter()
        .flat_map(|l| std::iter::once(l.name).chain(l.aliases.iter().copied()))
        .map(String::from)
        .collect()
}

macro_rules! builtin {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        pub mod $name {
            /// The effect's name in the registry.
            pub const NAME: &str = stringify!($name);
            /// The built-in file.
            pub const BUILTIN: super::Builtin = super::Builtin {
                name: NAME,
                file: concat!(stringify!($name), ".effect.ron"),
                text: include_str!(concat!(
                    "../../assets/effects/",
                    stringify!($name),
                    ".effect.ron"
                )),
            };

            /// The effect's definition, read from its built-in file (an unreadable file, which
            /// a test rules out, logs its error and gives an empty effect of this name).
            pub fn def() -> simple_effects::EffectDef {
                BUILTIN.def().unwrap_or_else(|e| {
                    bevy::prelude::error!("bevy_simple_effects: {e}");
                    simple_effects::EffectDef::new(NAME)
                })
            }
        }
    };
}

builtin!(
    thruster_flame,
    "`thruster_flame` (SFX-022): a ship's engine flame, intensity the throttle; look `flame`."
);
builtin!(
    sparks,
    "`sparks` (SFX-058): hot metal sparks, a burst plus a spray; look `soft_glow`."
);
builtin!(
    muzzle_flash,
    "`muzzle_flash` (SFX-059): a star flare, embers and a light pulse; looks `star`, `soft_glow`."
);
builtin!(
    laser_beam,
    "`laser_beam` (SFX-060): laser bolts, intensity the trigger; looks `beam`, `soft_glow`."
);
builtin!(
    dust_motes,
    "`dust_motes` (SFX-061): faint motes drifting in a ball, alpha-blended; look `soft_glow`."
);
builtin!(
    smoke_trail,
    "`smoke_trail` (SFX-099): exhaust glow and smoke left along a moving emitter's path, \
     emission by distance, turbulence and air; look `soft_glow`."
);
builtin!(
    vortex,
    "`vortex` (SFX-099): sparks spiralling into a core around the -Z axis, a vortex field, noise \
     and a kill region; looks `streak`, `soft_glow`."
);

/// The built-in effects, in this order.
pub const BUILTINS: [Builtin; 7] = [
    thruster_flame::BUILTIN,
    sparks::BUILTIN,
    muzzle_flash::BUILTIN,
    laser_beam::BUILTIN,
    dust_motes::BUILTIN,
    smoke_trail::BUILTIN,
    vortex::BUILTIN,
];

/// The built-in effects' names.
pub const NAMES: [&str; 7] = [
    thruster_flame::NAME,
    sparks::NAME,
    muzzle_flash::NAME,
    laser_beam::NAME,
    dust_motes::NAME,
    smoke_trail::NAME,
    vortex::NAME,
];

/// Registers every built-in effect from its file, checked against the app's looks.
pub fn register_builtin(app: &mut App) {
    let looks: KnownLooks = app.world().resource::<EffectRegistry>().known_looks();
    for b in BUILTINS {
        match parse_effect(b.file, b.text, &looks.list()) {
            Ok(def) => {
                app.register_effect(def);
            }
            Err(e) => error!("bevy_simple_effects: built-in effect {e}"),
        }
    }
}

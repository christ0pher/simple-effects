//! The presets' SE1c definitions, frozen (spec SFX-082), and the one migration that made their
//! files: materials to looks, the old shaders' uniform defaults as the looks' numbers, a
//! provenance, and the descriptions naming the looks instead of the shader files.

pub mod dust_motes;
pub mod laser_beam;
pub mod muzzle_flash;
pub mod sparks;
pub mod thruster_flame;

use bevy_simple_effects::simple_effects::{EffectDef, look};

/// The old definitions, in `effects::BUILTINS`' order.
pub fn all() -> Vec<EffectDef> {
    vec![
        thruster_flame::def(),
        sparks::def(),
        muzzle_flash::def(),
        laser_beam::def(),
        dust_motes::def(),
    ]
}

/// The uniform defaults of SE1c's shaders (`FlameParams`, `FlashParams`, `LaserParams`), as
/// they were in the effects' `.rs` files.
pub const OLD_UNIFORMS: [(&str, &[(&str, f32)]); 3] = [
    (
        "thruster_flame",
        &[
            ("flicker", 0.25),
            ("core", 3.0),
            ("noise", 0.2),
            ("white", 0.8),
        ],
    ),
    (
        "muzzle_flash",
        &[
            ("rays", 6.0),
            ("sharpness", 4.2),
            ("core", 2.5),
            ("halo", 0.35),
        ],
    ),
    (
        "laser_beam",
        &[
            ("core_width", 0.2),
            ("white", 0.8),
            ("glow", 0.5),
            ("tail", 1.8),
        ],
    ),
];

/// Each preset's provenance, from its old file's header.
fn provenance(name: &str) -> &'static str {
    match name {
        "thruster_flame" => {
            "original (SE0): a ship's engine flame tuned by eye; no external data or numbers."
        }
        "sparks" => {
            "original (SE1b), inspired by grinder and weld sparks, the usual particle-system \
             showcase; no data or numbers copied from anywhere."
        }
        "muzzle_flash" => {
            "original (SE1b), inspired by muzzle flashes in space shooters (a star-shaped flare \
             with a hot core and a few embers); no data or numbers copied from anywhere. The \
             star look's signed distance is after Inigo Quilez's sdStar (MIT; the crate's \
             THIRD_PARTY.md)."
        }
        "laser_beam" => {
            "original (SE1b), inspired by Freelancer's laser munition effects (a long, thin \
             additive streak with a white-hot head, a coloured glow and a tail fading behind \
             it, growing out of the muzzle, with a flash at the gun); no retail data copied: \
             every number is tuned by eye."
        }
        "dust_motes" => {
            "original (SE1b), inspired by dust caught in a light beam; no data or numbers \
             copied from anywhere."
        }
        _ => "",
    }
}

/// The descriptions' references to the old shader files, and what they say now.
const TEXTS: [(&str, &str); 6] = [
    (
        "In thruster_flame.wesl it sharpens the particle's radial falloff (FlameParams::core) \
         and whitens its centre (FlameParams::white)",
        "The flame look sharpens the particle's radial falloff with it (core.look.core) and \
         whitens its centre (core.look.white)",
    ),
    (
        "(thruster_flame.wesl's falloff and whitening)",
        "(the flame look's falloff and whitening)",
    ),
    (
        "Its look (points, sharpness, core, halo) is the material's FlashParams.",
        "Its look is the star: points, sharpness, core and halo are flare.look.rays, \
         .sharpness, .core and .halo.",
    ),
    ("(muzzle_flash.wesl)", "(the star look)"),
    ("laser_beam.wesl reads both.", "The beam look reads both."),
    ("(LaserParams)", "(the beam look's numbers, bolt.look.*)"),
];

/// Each preset's preview height (SFX-281): the old effects' origins are a nozzle, a gun's
/// muzzle and a ball of dust in the air.
fn preview_height(name: &str) -> f32 {
    match name {
        "thruster_flame" | "sparks" | "muzzle_flash" | "laser_beam" => 1.2,
        "dust_motes" => 2.6,
        _ => 0.0,
    }
}

/// SFX-082: an old definition as its file holds it (with its preview height, SFX-281).
pub fn migrate(mut def: EffectDef) -> EffectDef {
    let fix = |t: &mut String| {
        for (old, new) in TEXTS {
            *t = t.replace(old, new);
        }
    };
    fix(&mut def.description);
    def.provenance = provenance(&def.name).into();
    def.preview_height = preview_height(&def.name);
    for e in &mut def.emitters {
        fix(&mut e.description);
        for c in &mut e.custom {
            fix(&mut c.description);
        }
        let old = e.appearance.look.clone();
        let spec = look::find(&old).expect("an old material is a look's alias");
        e.appearance.look = spec.name.into();
        // A look that was no old material keeps the numbers its definition set (SE18's haze).
        let own = std::mem::take(&mut e.appearance.params);
        e.appearance.params = OLD_UNIFORMS
            .iter()
            .find(|(m, _)| *m == old)
            .map(|(_, values)| values.iter().map(|(k, v)| (k.to_string(), *v)).collect())
            .unwrap_or(own);
    }
    def
}

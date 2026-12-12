//! The presets' preview heights (spec docs/spec.md SFX-281): how high above the floor the
//! editor and the gallery show each preset's origin, by where its description puts it.

use bevy_simple_effects::effects;
use bevy_simple_effects::simple_effects::{EffectDef, io, param};
use std::collections::BTreeMap;

/// The presets whose origin is meant to be in the air, with their heights (SFX-281's table).
const RAISED: &[(&str, f32)] = &[
    // A hit at a body's middle, an item, a disc or a bolt in flight, an arc's ends, a nozzle.
    ("crit_hit", 1.0),
    ("dash_blink", 1.0),
    ("pickup_sparkle", 1.0),
    ("disc_projectile", 1.0),
    ("disc_split", 1.0),
    ("magic_projectile", 1.0),
    ("magic_impact", 1.0),
    ("lightning_arc", 1.0),
    ("energy_tether", 1.0),
    ("water_spray", 1.0),
    ("fl_particle_burst", 1.0),
    // A caster's hand, a ship's nozzle, a gun's muzzle, a weapon's beam.
    ("spell_charge", 1.2),
    ("thruster_flame", 1.2),
    ("missile_trail", 1.2),
    ("smoke_trail", 1.2),
    ("meteor", 1.2),
    ("muzzle_flash", 1.2),
    ("laser_beam", 1.2),
    ("sparks", 1.2),
    ("fl_beam", 1.2),
    // A shield's centre, a coil's electrode, a torch's head, a projector, a hit on a shield.
    ("shield_bubble", 1.3),
    ("tesla_coil", 1.3),
    ("torch_candle", 1.4),
    ("tractor_beam", 1.5),
    ("shield_hit", 1.6),
    // A body's middle.
    ("cloak_shimmer", 0.9),
    // Clear of the floor: a ball of dust, upright rings and discs, a singularity.
    ("dust_motes", 2.6),
    ("vortex", 3.0),
    ("void_singularity", 3.4),
    ("portal", 3.5),
    // In space.
    ("vacuum_explosion", 6.0),
    ("ship_explosion", 6.0),
    ("missile_explosion", 6.0),
    ("mine_explosion", 6.0),
    ("galaxy_vortex", 9.0),
    ("warp_tunnel", 10.0),
    // The shader versions (EP22) stand where their particles versions do.
    ("shield_bubble_shader", 1.3),
    ("tractor_beam_shader", 1.5),
    ("cloak_shimmer_shader", 0.9),
    ("vortex_shader", 3.0),
    ("void_singularity_shader", 3.4),
    ("portal_shader", 3.5),
    ("warp_tunnel_shader", 10.0),
    // The shader-first effects (EP23): a black hole in the air; an orb at a body's middle, a
    // swing at a weapon's height, both versions.
    ("black_hole", 3.4),
    ("energy_orb", 1.0),
    ("energy_orb_shader", 1.0),
    ("sword_slash", 1.2),
    ("sword_slash_shader", 1.2),
    ("claw_swipe", 1.2),
    ("claw_swipe_shader", 1.2),
    // The volumes (SH5): a fireball in the air, a nebula's clouds clear of the floor.
    ("fireball", 2.2),
    ("nebula", 3.5),
];

/// Every shipped preset file's text and definition, by name.
fn shipped() -> BTreeMap<String, (String, EffectDef)> {
    std::fs::read_dir(effects::DIR)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".effect.ron"))
        .map(|p| {
            let text = std::fs::read_to_string(&p).unwrap();
            let def = io::from_ron(&text).unwrap_or_else(|e| panic!("{p:?}: {e}"));
            (def.name.clone(), (text, def))
        })
        .collect()
}

// spec: SFX-281
#[test]
fn the_presets_in_the_air_have_their_heights_and_the_others_none() {
    let all = shipped();
    assert_eq!(all.len(), 121);
    let raised: BTreeMap<&str, f32> = RAISED.iter().copied().collect();
    assert_eq!(raised.len(), RAISED.len(), "a preset twice");
    for name in raised.keys() {
        assert!(all.contains_key(*name), "no preset {name}");
    }
    for (name, (text, def)) in &all {
        let want = raised.get(name.as_str()).copied().unwrap_or(0.0);
        assert_eq!(def.preview_height, want, "{name}");
        param::validate(def).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        // Written as `io::to_ron` writes it: after the duration and a prewarm, and only
        // when it is not 0.
        let line = format!("    preview_height: {want:?},\n");
        let written = io::to_ron(def).unwrap();
        assert_eq!(text.contains(&line), want != 0.0, "{name}");
        assert_eq!(written.contains(&line), want != 0.0, "{name}");
        if want != 0.0 {
            let after = |t: &str| {
                t.split(&line)
                    .next()
                    .unwrap()
                    .lines()
                    .last()
                    .map(String::from)
            };
            assert_eq!(
                after(text),
                after(&written),
                "{name}: where the line stands"
            );
        }
    }
    // The heights are within the parameter's typical range, 0..10.
    for (name, h) in RAISED {
        assert!(*h > 0.0, "{name}");
        assert!(*h <= 10.0, "{name}");
    }
}

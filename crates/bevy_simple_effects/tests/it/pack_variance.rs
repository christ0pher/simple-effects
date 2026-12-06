//! The arena packs' variance (spec docs/spec.md SFX-278): which presets' controls carry a spread
//! and how much, what stays exact, and what the variants play.

use bevy_simple_effects::effects;
use bevy_simple_effects::simple_effects::glam::Affine3A;
use bevy_simple_effects::simple_effects::{
    ControlKind, ControlValue, ControlValues, EffectDef, EffectInstance, Inputs, Vary, io, param,
    quick,
};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Every preset of EP12, EP18, EP19 and EP20.
const PACKS: &[&str] = &[
    // EP12
    "crit_hit",
    "dash_blink",
    "death_poof",
    "ground_slam",
    "spawn_in",
    // EP18
    "disc_projectile",
    "disc_ricochet",
    "disc_split",
    "grinding_sparks",
    "proximity_mine",
    "orbit_discs",
    // EP19
    "emp_dome",
    "fire_impact",
    "fire_line",
    "frost_impact",
    "ice_shatter",
    "shock_impact",
    "steam_screen",
    "toxic_cloud",
    "void_singularity",
    // EP20
    "area_telegraph",
    "item_pedestal",
    "jump_pad",
    "kill_zone_wall",
    "launch_burst",
    "teleporter_pad",
];

fn preset(stem: &str) -> EffectDef {
    let path = std::path::Path::new(effects::DIR).join(format!("{stem}.effect.ron"));
    io::from_ron(&std::fs::read_to_string(path).unwrap()).unwrap_or_else(|e| panic!("{stem}: {e}"))
}

fn slider(amount: f32) -> Vary {
    Vary::amount(amount)
}

fn color(hue: f32, saturation: f32) -> Vary {
    Vary::color(hue, saturation)
}

/// SFX-278's table: preset → control → spread.
fn spreads() -> BTreeMap<&'static str, Vec<(&'static str, Vary)>> {
    BTreeMap::from([
        (
            "crit_hit",
            vec![
                ("color", color(8.0, 0.15)),
                ("size", slider(0.12)),
                ("streaks", slider(0.3)),
                ("light", slider(0.2)),
            ],
        ),
        (
            "dash_blink",
            vec![
                ("color", color(8.0, 0.1)),
                ("amount", slider(0.3)),
                ("light", slider(0.2)),
            ],
        ),
        (
            "death_poof",
            vec![
                ("color", color(10.0, 0.15)),
                ("amount", slider(0.3)),
                ("light", slider(0.2)),
            ],
        ),
        (
            "ground_slam",
            vec![
                ("color", color(6.0, 0.15)),
                ("dust", slider(0.3)),
                ("chips", slider(0.4)),
                ("light", slider(0.2)),
                ("distortion", slider(0.2)),
            ],
        ),
        (
            "disc_ricochet",
            vec![
                ("color", color(6.0, 0.1)),
                ("sparks", slider(0.4)),
                ("light", slider(0.2)),
            ],
        ),
        (
            "disc_split",
            vec![("color", color(6.0, 0.1)), ("light", slider(0.2))],
        ),
        (
            "fire_impact",
            vec![
                ("color", color(8.0, 0.15)),
                ("amount", slider(0.3)),
                ("light", slider(0.25)),
            ],
        ),
        (
            "frost_impact",
            vec![
                ("color", color(6.0, 0.15)),
                ("amount", slider(0.3)),
                ("light", slider(0.2)),
            ],
        ),
        (
            "ice_shatter",
            vec![
                ("color", color(6.0, 0.15)),
                ("amount", slider(0.3)),
                ("light", slider(0.2)),
            ],
        ),
        (
            "shock_impact",
            vec![
                ("color", color(8.0, 0.1)),
                ("amount", slider(0.3)),
                ("light", slider(0.25)),
            ],
        ),
        (
            "emp_dome",
            vec![("color", color(6.0, 0.1)), ("light", slider(0.2))],
        ),
        (
            "launch_burst",
            vec![("color", color(8.0, 0.1)), ("light", slider(0.2))],
        ),
    ])
}

// spec: SFX-278
#[test]
fn the_one_shots_spreads_are_these_and_the_rest_are_exact() {
    let table = spreads();
    for stem in PACKS {
        let def = preset(stem);
        assert_eq!(def.variants, quick::DEFAULT_VARIANTS, "{stem}");
        let want = table.get(stem).cloned().unwrap_or_default();
        let have: Vec<(&str, Vary)> = def
            .controls
            .iter()
            .filter(|c| !c.vary.is_none())
            .map(|c| (c.name.as_str(), c.vary))
            .collect();
        assert_eq!(have, want, "{stem}");
        assert_eq!(quick::varies(&def), !want.is_empty(), "{stem}");
    }
    // Every varied preset is in the packs; the cues are not varied.
    for stem in table.keys() {
        assert!(PACKS.contains(stem), "{stem}");
    }
    for cue in ["area_telegraph", "proximity_mine", "kill_zone_wall"] {
        assert!(!quick::varies(&preset(cue)), "{cue}");
    }
    // The gameplay's sizes and counts stay exact.
    for (stem, control) in [
        ("dash_blink", "distance"),
        ("ground_slam", "radius"),
        ("emp_dome", "radius"),
        ("launch_burst", "radius"),
        ("death_poof", "height"),
        ("death_poof", "radius"),
        ("ice_shatter", "height"),
        ("ice_shatter", "radius"),
        ("disc_split", "count"),
    ] {
        let def = preset(stem);
        let c = def.controls.iter().find(|c| c.name == control).unwrap();
        assert!(c.vary.is_none(), "{stem}: {control}");
    }
    // A hue spread of at most 10 degrees.
    for spreads in table.values() {
        for (_, v) in spreads {
            assert!(v.hue <= 10.0);
        }
    }
}

/// A seed per variant of `def`.
fn seeds(def: &EffectDef) -> Vec<u64> {
    let mut out: Vec<Option<u64>> = vec![None; def.variants as usize];
    for s in 0..1000u64 {
        let v = quick::variant(def, s, &ControlValues::new()).unwrap() as usize;
        out[v].get_or_insert(s);
    }
    out.into_iter().map(Option::unwrap).collect()
}

// spec: SFX-278
#[test]
fn each_variant_stays_near_its_centre_and_the_variants_differ() {
    for stem in spreads().keys() {
        let def = Arc::new(preset(stem));
        let seeds = seeds(&def);
        let mut runs: Vec<Arc<EffectDef>> = Vec::new();
        for &s in &seeds {
            let rolled = quick::varied(&def, s, &ControlValues::new());
            for c in def.controls.iter().filter(|c| c.varies()) {
                match (c.kind, rolled.get(&c.name)) {
                    (
                        ControlKind::Slider {
                            min, max, default, ..
                        },
                        Some(ControlValue::Slider(x)),
                    ) => {
                        assert!((min..=max).contains(&x), "{stem}: {} {x}", c.name);
                        assert!(
                            (x - default).abs() <= c.vary.amount + 1e-6,
                            "{stem}: {} {x}",
                            c.name
                        );
                        assert_ne!(x, default, "{stem}: {} every variant moves", c.name);
                    }
                    (ControlKind::Color { .. }, None) => {
                        // Its value as authored; a turn of at most its spread.
                        let turn = rolled.turn(&c.name).unwrap();
                        assert!(!turn.is_none(), "{stem}: every variant turns");
                        assert!(turn.hue.abs() <= c.vary.hue, "{stem}: {turn:?}");
                        assert!(
                            (turn.saturation - 1.0).abs() <= c.vary.saturation + 1e-6,
                            "{stem}: {turn:?}"
                        );
                        // The modifiers it targets turn by it: the authored colours turn.
                        let d = quick::with_values(&def, &rolled).unwrap();
                        for t in &c.targets {
                            let at = t.path.strip_suffix(".color").unwrap();
                            let hue = |e: &EffectDef| param::get(e, &format!("{at}.hue")).unwrap();
                            assert_eq!(hue(&d), hue(&def) + turn.hue, "{stem}: {at}");
                        }
                    }
                    other => panic!("{stem}: {}: {other:?}", c.name),
                }
            }
            let fx = EffectInstance::new(def.clone(), s);
            assert!(fx.variant().is_some());
            if !runs.iter().any(|r| r == fx.running()) {
                runs.push(fx.running().clone());
            }
        }
        assert_eq!(runs.len(), 4, "{stem}: four variants, four definitions");
        // Exact: the centre, the definition itself.
        let exact =
            EffectInstance::with_controls(def.clone(), seeds[0], ControlValues::new().exact());
        assert!(Arc::ptr_eq(exact.running(), &def), "{stem}");
        assert_eq!(*quick::bake(&def).def.emitters, *def.emitters, "{stem}");
    }
}

// spec: SFX-278
#[test]
fn no_pool_fills_in_any_variant() {
    let inputs = Inputs::default();
    for stem in spreads().keys() {
        let def = Arc::new(preset(stem));
        for s in seeds(&def) {
            let mut fx = EffectInstance::new(def.clone(), s);
            for _ in 0..180 {
                fx.update(1.0 / 60.0, &inputs, Affine3A::IDENTITY);
                for (e, d) in def.emitters.iter().enumerate() {
                    assert!(
                        fx.live_of(e) < d.capacity as usize,
                        "{stem}: seed {s}: {} full",
                        d.name
                    );
                }
            }
        }
    }
}

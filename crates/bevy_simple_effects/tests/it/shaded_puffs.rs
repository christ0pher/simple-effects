//! EP24's shaded puffs (spec docs/spec.md SFX-340): presets whose puffs were plain glows draw
//! them with a shade stack, tinted by the particle's colour and breaking into wisps as they
//! fade.

use bevy_simple_effects::effects;
use bevy_simple_effects::simple_effects::glam::{Vec2, Vec4};
use bevy_simple_effects::simple_effects::shade::{self, ShadeInput};
use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef, Prop, Shade, io};

/// The presets and the emitter of each whose puffs are shaded.
const PUFFS: [(&str, &str); 5] = [
    ("smoke_trail", "smoke"),
    ("dust_puff", "puff"),
    ("toxic_cloud", "cloud"),
    ("steam_vent", "puffs"),
    ("death_poof", "puff"),
];

fn preset(stem: &str) -> EffectDef {
    let path = std::path::Path::new(effects::DIR).join(format!("{stem}.effect.ron"));
    io::from_ron(&std::fs::read_to_string(path).unwrap()).unwrap_or_else(|e| panic!("{stem}: {e}"))
}

fn emitter<'a>(def: &'a EffectDef, name: &str) -> &'a EmitterDef {
    def.emitters.iter().find(|e| e.name == name).unwrap()
}

fn stack(e: &EmitterDef) -> &Shade {
    e.appearance
        .shade
        .as_ref()
        .unwrap_or_else(|| panic!("{}: no stack", e.name))
}

fn lifetime(e: &EmitterDef) -> f32 {
    match e.lifetime {
        Prop::Const(v) => v,
        ref p => panic!("{}: lifetime {p:?}", e.name),
    }
}

/// A puff's alpha at `uv` a share `life` into its life (white colour).
fn alpha(e: &EmitterDef, packed: &shade::Packed, uv: Vec2, life: f32, seed: u32) -> f32 {
    shade::evaluate_packed(
        packed,
        &ShadeInput {
            uv,
            age: life * lifetime(e),
            age_norm: life,
            seed,
            color: Vec4::ONE,
            ..ShadeInput::default()
        },
    )[3]
}

fn grid() -> impl Iterator<Item = Vec2> {
    (0..48).flat_map(|y| (0..48).map(move |x| Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / 48.0))
}

// spec: SFX-340
#[test]
fn the_puffs_take_their_particles_hue_and_are_born_whole() {
    for (stem, name) in PUFFS {
        let def = preset(stem);
        let e = emitter(&def, name);
        let s = stack(e);
        let keys: Vec<Vec4> = match &s.ramp {
            Prop::Const(v) => vec![*v],
            Prop::Curve { curve, .. } => curve.keys().iter().map(|k| k.value).collect(),
            p => panic!("{stem}: ramp {p:?}"),
        };
        assert!(!keys.is_empty());
        for k in keys {
            assert!(k.x == k.y && k.y == k.z, "{stem}: ramp key {k} is not grey");
        }
        let er = s
            .erosion
            .as_ref()
            .unwrap_or_else(|| panic!("{stem}: no erosion"));
        assert_eq!(er.edge, 0.0, "{stem}: a glowing band");
        assert_eq!(er.from, 0.0, "{stem}: not born whole");
        assert!(
            !e.custom.iter().any(|c| c.name == shade::ERODE_CHANNEL),
            "{stem}: a custom erode channel sets the threshold"
        );
        assert!(def.provenance.contains("EP24"), "{stem}");
        assert!(e.description.contains("EP24"), "{stem}");
    }
}

// spec: SFX-340
#[test]
fn the_puffs_are_textured_and_break_into_wisps_as_they_fade() {
    for (stem, name) in PUFFS {
        let def = preset(stem);
        let e = emitter(&def, name);
        let packed = shade::pack(stack(e), None);
        let (mut spans, mut covered, mut cleared) = (Vec::new(), 0usize, 0usize);
        let mut empty = Vec::new();
        for seed in 0..8 {
            let (lo, hi) = grid()
                .filter(|uv| (*uv * 2.0 - Vec2::ONE).length() <= 0.5)
                .map(|uv| alpha(e, &packed, uv, 0.1, seed))
                .fold((f32::MAX, f32::MIN), |(l, h), a| (l.min(a), h.max(a)));
            spans.push(hi - lo);
            let before = covered;
            for uv in grid() {
                if alpha(e, &packed, uv, 0.2, seed) > 0.05 {
                    covered += 1;
                    cleared += usize::from(alpha(e, &packed, uv, 0.9, seed) < 0.01);
                }
            }
            if covered == before {
                empty.push(seed);
            }
        }
        let mean = spans.iter().sum::<f32>() / spans.len() as f32;
        let least = spans.iter().copied().fold(f32::MAX, f32::min);
        eprintln!("{stem}: span {mean:.3} (least {least:.3}), cleared {cleared} of {covered}");
        assert!(mean >= 0.3, "{stem}: flat, {spans:?}");
        assert!(least >= 0.1, "{stem}: an empty or flat puff, {spans:?}");
        assert!(
            empty.is_empty(),
            "{stem}: nothing drawn for the seeds {empty:?}"
        );
        assert!(
            cleared * 3 >= covered,
            "{stem}: {cleared} of {covered} cleared"
        );
        assert!(
            cleared * 10 <= covered * 9,
            "{stem}: {cleared} of {covered} cleared, no wisps left"
        );
    }
}

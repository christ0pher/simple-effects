//! The presets are files (spec simple_effects.md SFX-082): each built-in `*.effect.ron` reads
//! into the definition its old `.rs` file built, migrated once (`old_presets::migrate`); the
//! looks' defaults are the old shaders' uniforms. Regenerate the files with
//! `SIMPLE_EFFECTS_BLESS=1`.

use crate::old_presets;
use bevy_simple_effects::effects::{self, BUILTINS};
use bevy_simple_effects::simple_effects::{io, look};

// spec: SFX-077, SFX-082, SFX-281
#[test]
fn every_preset_file_reads_into_its_old_definition() {
    let bless = std::env::var_os("SIMPLE_EFFECTS_BLESS").is_some();
    for (b, old) in BUILTINS.iter().zip(old_presets::all()) {
        assert_eq!(b.name, old.name);
        let want = old_presets::migrate(old);
        let text = io::to_ron(&want).unwrap();
        let path = std::path::Path::new(effects::DIR).join(b.file);
        if bless {
            std::fs::write(&path, &text).unwrap();
            continue;
        }
        let file = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            file, b.text,
            "{}: the embedded file is the shipped one",
            b.name
        );
        assert_eq!(
            file, text,
            "{}: the file is stale: run with SIMPLE_EFFECTS_BLESS=1",
            b.name
        );
        assert_eq!(b.def().unwrap(), want, "{}", b.name);
        assert!(!want.provenance.is_empty(), "{}", b.name);
    }
}

// spec: SFX-082
#[test]
fn the_looks_defaults_are_the_old_shaders_uniforms() {
    for (material, values) in old_presets::OLD_UNIFORMS {
        let spec = look::find(material).unwrap();
        let defaults: Vec<(&str, f32)> = spec.params.iter().map(|p| (p.name, p.default)).collect();
        assert_eq!(defaults, values, "{material}");
    }
}

/// Every shipped file (also those that are not built-ins), by name.
fn shipped() -> Vec<(String, bevy_simple_effects::simple_effects::EffectDef)> {
    let mut files: Vec<_> = std::fs::read_dir(effects::DIR)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".effect.ron"))
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(&p).unwrap();
            let def = io::from_ron(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
            (name, def)
        })
        .collect()
}

// spec: SFX-082, SFX-066
#[test]
fn every_shipped_file_validates_and_its_controls_reach_real_parameters() {
    use bevy_simple_effects::simple_effects::param;
    for (name, def) in shipped() {
        param::validate(&def).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert!(
            !def.description.is_empty() && !def.provenance.is_empty(),
            "{name}"
        );
        for c in &def.controls {
            assert!(!c.description.is_empty(), "{name}: control {}", c.name);
            for t in &c.targets {
                // A colour target is three numbers: `<path>.r`, `.g`, `.b`.
                let found = param::get(&def, &t.path).is_some()
                    || param::get(&def, &format!("{}.r", t.path)).is_some();
                assert!(
                    found,
                    "{name}: control {} targets {}, which is no parameter",
                    c.name, t.path
                );
            }
        }
    }
}

/// With a control that sets how many particles an emitter makes at its largest, the emitter's
/// one-shot bursts still fit its capacity: none of what the control asks for is cut off.
// spec: SFX-066
#[test]
fn a_density_control_at_its_largest_fits_its_emitters_capacity() {
    use bevy_simple_effects::simple_effects::glam::Affine3A;
    use bevy_simple_effects::simple_effects::{ControlKind, EffectInstance, Inputs, param};
    use std::sync::Arc;
    for (name, def) in shipped() {
        for c in &def.controls {
            let ControlKind::Slider { max, .. } = c.kind else {
                continue;
            };
            // The emitters whose density the control drives, with only one-shot bursts (a
            // continuous rate may fill a pool on purpose).
            let driven: Vec<usize> = def
                .emitters
                .iter()
                .enumerate()
                .filter(|(_, e)| {
                    c.targets
                        .iter()
                        .any(|t| t.path == format!("{}.quick.density", e.name))
                        && !e.bursts.is_empty()
                        && e.bursts.iter().all(|b| b.repeat.is_none())
                        && param::get(&def, &format!("{}.rate", e.name)) == Some(0.0)
                })
                .map(|(i, _)| i)
                .collect();
            if driven.is_empty() {
                continue;
            }
            let mut at_max = def.clone();
            param::set(&mut at_max, &format!("control.{}", c.name), max).unwrap();
            let at_max = Arc::new(at_max);
            for seed in 0..6 {
                let mut i = EffectInstance::new(at_max.clone(), seed);
                for _ in 0..360 {
                    i.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
                    for &e in &driven {
                        let cap = def.emitters[e].capacity as usize;
                        assert!(
                            i.live_of(e) < cap,
                            "{name}: control {} at {max} fills {}'s capacity {cap} (seed {seed})",
                            c.name,
                            def.emitters[e].name
                        );
                    }
                }
            }
        }
    }
}

/// The presets that start full (SFX-231), with their prewarm in seconds.
const PREWARMED: [(&str, f32); 43] = [
    ("area_telegraph.effect.ron", 1.0),
    ("area_telegraph_shader.effect.ron", 1.0),
    ("aurora.effect.ron", 10.0),
    ("aurora_shader.effect.ron", 10.0),
    ("buff_aura.effect.ron", 3.5),
    ("cloak_shimmer.effect.ron", 3.5),
    ("cloak_shimmer_shader.effect.ron", 3.5),
    ("debuff_aura.effect.ron", 3.5),
    ("dust_motes.effect.ron", 10.0),
    ("energy_orb.effect.ron", 1.0),
    ("energy_orb_shader.effect.ron", 1.0),
    ("falling_leaves.effect.ron", 10.0),
    ("fire_line.effect.ron", 2.0),
    ("fireflies.effect.ron", 7.5),
    ("fountain.effect.ron", 3.0),
    ("grinding_sparks.effect.ron", 2.0),
    ("hail.effect.ron", 4.0),
    ("item_pedestal.effect.ron", 3.0),
    ("jump_pad.effect.ron", 2.0),
    ("kill_zone_wall.effect.ron", 3.0),
    ("lava_embers.effect.ron", 6.5),
    ("magic_circle.effect.ron", 2.0),
    ("magic_circle_shader.effect.ron", 2.0),
    ("marker_column.effect.ron", 2.75),
    ("nebula.effect.ron", 6.0),
    ("orbit_discs.effect.ron", 1.8),
    ("proximity_mine.effect.ron", 2.0),
    ("rain.effect.ron", 2.0),
    ("sandstorm_dust_devil.effect.ron", 5.0),
    ("sandstorm_dust_devil_shader.effect.ron", 5.0),
    ("snow.effect.ron", 9.0),
    ("steam_vent.effect.ron", 6.2),
    ("stunned.effect.ron", 1.5),
    ("teleporter_pad.effect.ron", 3.0),
    ("torch_candle.effect.ron", 1.6),
    ("tornado.effect.ron", 4.0),
    ("tornado_shader.effect.ron", 2.5),
    ("toxic_cloud.effect.ron", 4.5),
    ("underwater_bubbles.effect.ron", 4.0),
    ("warp_tunnel.effect.ron", 5.0),
    ("warp_tunnel_shader.effect.ron", 5.0),
    ("water_spray.effect.ron", 3.5),
    ("wind_gust_debris.effect.ron", 7.0),
];

// spec: SFX-231
#[test]
fn the_looping_presets_that_started_empty_start_full() {
    use bevy_simple_effects::simple_effects::glam::Affine3A;
    use bevy_simple_effects::simple_effects::{EffectInstance, Inputs};
    use std::sync::Arc;
    let mut found = Vec::new();
    for (name, def) in shipped() {
        if def.prewarm == 0.0 {
            continue;
        }
        assert!(def.duration.is_none(), "{name}: a one-shot has no prewarm");
        found.push((name.clone(), def.prewarm));
        // On the CPU (a slot of a GPU emitter outlives a particle its ground removes), at
        // full intensity: the first frame holds what the effect holds 10 s later, nearly.
        let mut fx = EffectInstance::new(Arc::new(def.clone()), 1);
        fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
        let first = fx.live();
        // A start without it holds next to nothing.
        let mut dry = def.clone();
        dry.prewarm = 0.0;
        let mut dry = EffectInstance::new(Arc::new(dry), 1);
        dry.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
        for _ in 0..600 {
            fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
        }
        let later = fx.live();
        assert!(
            first as f32 >= 0.85 * later as f32,
            "{name}: {first} particles on the first frame, {later} 10 s later"
        );
        assert!(
            first as f32 <= 1.25 * later as f32,
            "{name}: {first} on the first frame, {later} later"
        );
        // dust_motes fills its ball with a first burst; the others start with a frame's worth.
        assert!(
            dry.live() * 2 < first || name.starts_with("dust_motes"),
            "{name}: {} without the prewarm",
            dry.live()
        );
    }
    let want: Vec<(String, f32)> = PREWARMED.iter().map(|(n, s)| (n.to_string(), *s)).collect();
    assert_eq!(found, want);
}

// spec: SFX-239
#[test]
fn the_presets_that_follow_a_target_say_so() {
    use bevy_simple_effects::simple_effects::FollowPoint;
    let mut following = Vec::new();
    for (name, def) in shipped() {
        let follows: Vec<(String, FollowPoint, u32)> = def
            .emitters
            .iter()
            .flat_map(|e| e.follow.iter().map(|f| (e.name.clone(), f.point, f.target)))
            .collect();
        if follows.is_empty() {
            continue;
        }
        // A preset that follows a target tells its user to give one.
        assert!(def.description.contains("EffectTargets"), "{name}");
        following.push((name, follows));
    }
    // Each follows target 0 alone.
    let arc = |e: &str, point| (e.to_string(), point, 0);
    assert_eq!(
        following,
        vec![
            (
                "dash_blink.effect.ron".to_string(),
                vec![
                    arc("trail_glow", FollowPoint::BeamEnd),
                    arc("trail_core", FollowPoint::BeamEnd),
                    arc("arrive_motes", FollowPoint::Offset),
                    arc("arrive_motes", FollowPoint::FieldCenter(0)),
                    arc("arrive_flash", FollowPoint::Offset),
                    arc("arrive_ring", FollowPoint::Offset),
                    arc("arrive_sparks", FollowPoint::Offset),
                ]
            ),
            (
                "lightning_arc.effect.ron".to_string(),
                vec![
                    arc("glow", FollowPoint::BeamEnd),
                    arc("core", FollowPoint::BeamEnd),
                    arc("flare_b", FollowPoint::Offset),
                    arc("sparks_b", FollowPoint::Offset),
                ]
            ),
            (
                "tractor_beam.effect.ron".to_string(),
                vec![
                    arc("haze", FollowPoint::BeamEnd),
                    arc("core", FollowPoint::BeamEnd),
                    arc("rings", FollowPoint::Offset),
                    arc("stream", FollowPoint::Offset),
                    arc("motes", FollowPoint::Offset),
                    arc("motes", FollowPoint::FieldCenter(0)),
                    arc("motes", FollowPoint::FieldCenter(1)),
                    arc("grip", FollowPoint::Offset),
                ]
            ),
            (
                "tractor_beam_shader.effect.ron".to_string(),
                vec![
                    arc("haze", FollowPoint::BeamEnd),
                    arc("core", FollowPoint::BeamEnd),
                    arc("rings", FollowPoint::Offset),
                    arc("stream", FollowPoint::Offset),
                    arc("motes", FollowPoint::Offset),
                    arc("motes", FollowPoint::FieldCenter(0)),
                    arc("motes", FollowPoint::FieldCenter(1)),
                    arc("grip", FollowPoint::Offset),
                ]
            ),
        ]
    );
    // The file is in the form `io::to_ron` writes (an editor's save changes nothing else).
    let path = std::path::Path::new(effects::DIR).join("lightning_arc.effect.ron");
    let text = std::fs::read_to_string(path).unwrap();
    assert_eq!(io::to_ron(&io::from_ron(&text).unwrap()).unwrap(), text);
}

// spec: SFX-245
#[test]
fn the_presets_that_bend_the_air_do_it_lightly_and_a_control_turns_it_off() {
    use bevy_simple_effects::simple_effects::glam::Affine3A;
    use bevy_simple_effects::simple_effects::{
        ControlKind, EffectInstance, Inputs, MapMode, param, quick,
    };
    use std::sync::Arc;
    let mut found = Vec::new();
    for (name, def) in shipped() {
        let bending: Vec<usize> = (0..def.emitters.len())
            .filter(|&i| def.emitters[i].appearance.look == "distortion")
            .collect();
        if bending.is_empty() {
            continue;
        }
        // One such emitter, the effect's last (the others' particles do not depend on it).
        assert_eq!(bending, [def.emitters.len() - 1], "{name}");
        let e = def.emitters.last().unwrap();
        // The one control that aims at its strength: a slider 0..2 at 1, times the strength.
        let aimed = format!("{}.look.strength", e.name);
        let controls: Vec<_> = def
            .controls
            .iter()
            .filter(|c| c.targets.iter().any(|t| t.path == aimed))
            .collect();
        assert_eq!(controls.len(), 1, "{name}");
        let c = controls[0];
        assert_eq!(
            c.kind,
            ControlKind::Slider {
                min: 0.0,
                max: 2.0,
                default: 1.0,
                value: 1.0
            },
            "{name}"
        );
        assert_eq!(c.targets.len(), 1, "{name}");
        let t = &c.targets[0];
        assert_eq!((t.mode, t.scale, t.offset), (MapMode::Multiply, 1.0, 0.0));
        found.push((name.clone(), e.name.clone(), c.name.clone()));
        // Subtle: at most half the look's default strength.
        let strength = e.appearance.param("strength").unwrap();
        assert!(strength > 0.0 && strength <= 0.05, "{name}: {strength}");
        // The descriptions name the emitter and the control.
        for text in [&def.description, &e.description] {
            assert!(text.contains(&format!("`{}`", c.name)), "{name}: {text}");
            assert!(text.contains("distortion look"), "{name}: {text}");
        }
        assert!(def.description.contains(&format!("`{}`", e.name)), "{name}");
        assert!(c.description.contains(&aimed), "{name}");
        // At its default the strength is the file's; at 0 it is none; at 2 twice.
        let at = |v: f32| {
            let mut d = def.clone();
            param::set(&mut d, &format!("control.{}", c.name), v).unwrap();
            d
        };
        let baked = |v: f32| {
            quick::bake(&at(v))
                .def
                .emitters
                .last()
                .unwrap()
                .appearance
                .param("strength")
        };
        assert_eq!(baked(1.0), Some(strength), "{name}");
        assert_eq!(baked(0.0), Some(0.0), "{name}");
        assert_eq!(baked(2.0), Some(strength * 2.0), "{name}");
        // The other emitters and the lights run bit for bit as in the effect without the
        // emitter (and without its control), whatever the control says.
        let mut without = def.clone();
        without.emitters.pop();
        without.controls.retain(|k| k.name != c.name);
        for k in &mut without.controls {
            k.targets
                .retain(|t| !t.path.starts_with(&format!("{}.", e.name)));
        }
        param::validate(&without).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let mut a = EffectInstance::new(Arc::new(at(0.0)), 7);
        let mut b = EffectInstance::new(Arc::new(without), 7);
        let inputs = Inputs::default();
        for step in 0..150 {
            a.update(1.0 / 60.0, &inputs, Affine3A::IDENTITY);
            b.update(1.0 / 60.0, &inputs, Affine3A::IDENTITY);
            let n = b.batches().len();
            assert_eq!(a.batches().len(), n + 1, "{name}");
            for i in 0..n {
                let (x, y) = (&a.batches()[i], &b.batches()[i]);
                assert_eq!(x.count, y.count, "{name}: emitter {i}, step {step}");
                assert!(
                    x.data
                        .iter()
                        .zip(&y.data)
                        .all(|(p, q)| p.to_bits() == q.to_bits()),
                    "{name}: emitter {i}, step {step}"
                );
            }
            assert_eq!(a.lights(), b.lights(), "{name}: step {step}");
        }
    }
    let want = [
        ("black_hole.effect.ron", "lens", "distortion"),
        ("burning.effect.ron", "haze", "haze"),
        ("campfire.effect.ron", "haze", "haze"),
        ("cloak_shimmer.effect.ron", "bend", "bend"),
        ("cloak_shimmer_shader.effect.ron", "bend", "bend"),
        ("explosion.effect.ron", "shock_lens", "distortion"),
        ("explosion_shader.effect.ron", "shock_lens", "distortion"),
        ("fire_line.effect.ron", "haze", "haze"),
        ("ground_slam.effect.ron", "shock_lens", "distortion"),
        ("kill_zone_wall.effect.ron", "shimmer", "shimmer"),
        ("lava_embers.effect.ron", "haze", "haze"),
        ("mine_explosion.effect.ron", "shock", "shimmer"),
        ("missile_explosion.effect.ron", "shock", "shimmer"),
        ("ship_explosion.effect.ron", "shock", "shimmer"),
        ("teleporter_pad.effect.ron", "shimmer", "shimmer"),
        ("thruster_flame.effect.ron", "haze", "haze"),
        ("void_singularity.effect.ron", "lens", "distortion"),
        ("void_singularity_shader.effect.ron", "lens", "distortion"),
    ]
    .map(|(f, e, c)| (f.to_string(), e.to_string(), c.to_string()));
    assert_eq!(found, want);
}

// spec: SFX-245
#[test]
fn the_bending_emitters_follow_their_effects() {
    use bevy_simple_effects::simple_effects::{
        Ctx, EffectDef, EmitterDef, Facing, MAX_PARAMS, Prop, param, quick,
    };
    let file = |name: &str| -> EffectDef {
        let want = format!("{name}.effect.ron");
        shipped().into_iter().find(|(n, _)| *n == want).unwrap().1
    };
    fn emitter<'a>(def: &'a EffectDef, name: &str) -> &'a EmitterDef {
        def.emitters.iter().find(|e| e.name == name).unwrap()
    }
    // The effect with a control at `value`, as the instance runs it.
    let baked = |name: &str, control: Option<(&str, f32)>| -> EffectDef {
        let mut def = file(name);
        if let Some((control, value)) = control {
            param::set(&mut def, &format!("control.{control}"), value).unwrap();
        }
        quick::bake(&def).def
    };
    let at = |intensity: f32, age: f32| Ctx {
        intensity,
        lod: 1.0,
        node_age: 0.0,
        particle_age_norm: age,
        particle_speed: 0.0,
        params: [0.0; MAX_PARAMS],
        strip: 0.0,
    };
    let ages = [0.0, 0.25, 0.5, 0.75, 1.0];

    // The explosion's lens: one camera-facing particle, born, growing and gone as the
    // `shockwave` ring is, within half a second, its alpha (how much it bends) falling to none.
    let def = baked("explosion", None);
    let (lens, ring) = (emitter(&def, "shock_lens"), emitter(&def, "shockwave"));
    assert_eq!(lens.appearance.facing, Facing::Camera);
    assert_eq!(lens.rate, Prop::Const(0.0));
    assert_eq!(lens.bursts.len(), 1);
    assert_eq!((lens.bursts[0].time, lens.bursts[0].count), (0.0, 1));
    assert_eq!(lens.bursts, ring.bursts);
    assert_eq!(lens.size, ring.size);
    assert_eq!(
        (&lens.lifetime, lens.lifetime_jitter),
        (&ring.lifetime, ring.lifetime_jitter)
    );
    for intensity in [0.0, 0.5, 1.0] {
        assert!(lens.lifetime.eval(&at(intensity, 0.0)) <= 0.5);
        let sizes = ages.map(|age| lens.size.eval(&at(intensity, age)));
        assert!(sizes.windows(2).all(|w| w[1] > w[0]), "{sizes:?}");
        let alphas = ages.map(|age| lens.color.eval(&at(intensity, age)).w);
        assert!(alphas.windows(2).all(|w| w[1] < w[0]), "{alphas:?}");
        assert_eq!(alphas[4], 0.0);
    }

    // The thruster's haze: more particles, a longer reach and more alpha with the throttle, as
    // the flame's `core`; the `length` control stretches it with the plume.
    let def = baked("thruster_flame", None);
    let long = baked("thruster_flame", Some(("length", 2.0)));
    for name in ["haze", "core"] {
        let e = emitter(&def, name);
        let reach = |i: f32| e.speed.eval(&at(i, 0.0)) * e.lifetime.eval(&at(i, 0.0));
        let throttle = [0.0, 0.25, 0.5, 0.75, 1.0];
        let rates = throttle.map(|i| e.rate.eval(&at(i, 0.0)));
        assert!(rates.windows(2).all(|w| w[1] > w[0]), "{name}: {rates:?}");
        let reaches = throttle.map(reach);
        assert!(
            reaches.windows(2).all(|w| w[1] > w[0]),
            "{name}: {reaches:?}"
        );
        // Twice the length: twice as fast, at every throttle.
        let stretched = emitter(&long, name);
        for i in throttle {
            assert_eq!(
                stretched.speed.eval(&at(i, 0.0)),
                2.0 * e.speed.eval(&at(i, 0.0)),
                "{name}"
            );
        }
    }
    let haze = emitter(&def, "haze");
    let alphas = [0.0, 0.5, 1.0].map(|i| haze.color.eval(&at(i, 0.3)).w);
    assert!(alphas.windows(2).all(|w| w[1] > w[0]), "{alphas:?}");
    // Each particle fades in and out.
    for i in [0.0, 1.0] {
        assert_eq!(haze.color.eval(&at(i, 0.0)).w, 0.0);
        assert_eq!(haze.color.eval(&at(i, 1.0)).w, 0.0);
    }

    // The campfire's haze: twice the fire's `size`, twice as large (as its flames).
    let def = baked("campfire", None);
    let big = baked("campfire", Some(("size", 2.0)));
    for name in ["haze", "flames"] {
        for age in ages {
            let size = |d: &EffectDef| emitter(d, name).size.eval(&at(1.0, age));
            assert!(size(&def) > 0.0);
            assert_eq!(size(&big), 2.0 * size(&def), "{name} at {age}");
        }
    }
    let haze = emitter(&def, "haze");
    assert_eq!(haze.color.eval(&at(1.0, 0.0)).w, 0.0);
    assert_eq!(haze.color.eval(&at(1.0, 1.0)).w, 0.0);
}

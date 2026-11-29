//! Named looks and checked files (spec simple_effects.md SFX-075..SFX-078).

use simple_effects::io::{IoError, from_ron, from_ron_with_looks, line_of, report, to_ron};
use simple_effects::param::{self, ParamKind, validate};
use simple_effects::*;

fn effect() -> EffectDef {
    EffectDef::new("looks")
        .emitter(EmitterDef::new("jet").appearance("flame", Facing::Velocity { stretch: 0.03 }))
        .emitter(EmitterDef::new("puff"))
        .emitter(EmitterDef::new("own").appearance("my_look", Facing::Camera))
}

// spec: SFX-075
#[test]
fn a_built_in_looks_numbers_are_parameters_with_their_defaults() {
    let def = effect();
    let list = param::params(&def);
    let look = list.iter().find(|p| p.path == "jet.look").unwrap();
    assert_eq!(look.kind, ParamKind::Choice(look::NAMES));
    assert_eq!(look::NAMES[look.value as usize], "flame");
    assert!(look.structural);
    assert!(look.description.contains("streak"), "{}", look.description);
    let flame: Vec<_> = list
        .iter()
        .filter(|p| p.path.starts_with("jet.look."))
        .collect();
    let names: Vec<&str> = flame.iter().map(|p| p.label.as_str()).collect();
    assert_eq!(
        names,
        ["look.flicker", "look.core", "look.noise", "look.white"]
    );
    for (p, spec) in flame.iter().zip(look::FLAME.params) {
        assert_eq!(p.value, spec.default);
        assert_eq!(p.typical, Some(spec.range));
        assert!(p.title.starts_with("Flame · "), "{}", p.title);
        assert!(
            p.description.contains(spec.description),
            "{}",
            p.description
        );
        assert_eq!(p.unit, spec.unit);
    }
    // The soft glow has no numbers; the default emitter's look is it.
    assert_eq!(def.emitters[1].appearance.look, "soft_glow");
    assert!(!list.iter().any(|p| p.path.starts_with("puff.look.")));
    // A look of the app's own is not a choice; its numbers are the file's.
    assert!(!list.iter().any(|p| p.path == "own.look"));
}

// spec: SFX-075
#[test]
fn setting_a_looks_number_writes_it_and_changing_the_look_resets_them() {
    let mut def = effect();
    assert!(def.emitters[0].appearance.params.is_empty());
    assert!(!param::set(&mut def, "jet.look.core", 6.0).unwrap());
    assert_eq!(def.emitters[0].appearance.params["core"], 6.0);
    assert_eq!(def.emitters[0].appearance.param("core"), Some(6.0));
    assert_eq!(def.emitters[0].appearance.param("flicker"), Some(0.25));
    assert!(param::set(&mut def, "jet.look.core", f32::NAN).is_err());
    // Another look: the numbers start from its defaults.
    let star = look::index("star").unwrap() as f32;
    assert!(param::set(&mut def, "jet.look", star).unwrap());
    assert_eq!(def.emitters[0].appearance.look, "star");
    assert!(def.emitters[0].appearance.params.is_empty());
    assert_eq!(param::get(&def, "jet.look.rays"), Some(6.0));
    // An app's own look: the numbers it holds.
    def.emitters[2].appearance.params.insert("glow".into(), 0.7);
    assert_eq!(param::get(&def, "own.look.glow"), Some(0.7));
    param::set(&mut def, "own.look.glow", 0.9).unwrap();
    assert_eq!(def.emitters[2].appearance.params["glow"], 0.9);
    let p = param::params(&def);
    let own = p.iter().find(|p| p.path == "own.look.glow").unwrap();
    assert!(own.description.contains("my_look"), "{}", own.description);
}

// spec: SFX-075, SFX-077
#[test]
fn a_looks_numbers_round_trip_through_ron_and_rust_and_old_names_read() {
    let mut def = effect().provenance("original: a test");
    param::set(&mut def, "jet.look.white", 0.5).unwrap();
    let text = to_ron(&def).unwrap();
    assert!(text.contains("look: \"flame\""), "{text}");
    assert!(text.contains("\"white\": 0.5"), "{text}");
    assert!(text.contains("provenance: \"original: a test\""), "{text}");
    // An emitter without numbers writes none.
    assert_eq!(text.matches("params:").count(), 1, "{text}");
    assert_eq!(from_ron(&text).unwrap(), def);
    let rust = codegen::to_rust(&def);
    assert!(rust.contains("(\"white\", 0.5),"), "{rust}");
    assert!(
        rust.contains("provenance: \"original: a test\".into(),"),
        "{rust}"
    );
    // SE0..SE1c files call it `material`; their names are the looks' aliases.
    let old = text.replace("look: \"flame\"", "material: \"thruster_flame\"");
    let read = from_ron(&old).unwrap();
    assert_eq!(read.emitters[0].appearance.look, "thruster_flame");
    assert_eq!(look::find("thruster_flame"), Some(&look::FLAME));
    assert_eq!(look::find("default"), Some(&look::SOFT_GLOW));
    assert_eq!(look::find("muzzle_flash"), Some(&look::STAR));
    assert_eq!(look::find("laser_beam"), Some(&look::BEAM));
    assert_eq!(look::find("nope"), None);
    // An alias is listed as its look.
    assert_eq!(param::get(&read, "jet.look.white"), Some(0.5));
}

// spec: SFX-076
#[test]
fn unknown_looks_and_a_looks_unknown_numbers_are_refused() {
    let def = effect();
    let known = ["soft_glow", "default", "flame", "streak", "star", "beam"];
    let errors = look::unknown_looks(&def, &known);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].path, "own.look");
    assert!(
        errors[0].message.contains(
            "unknown look `my_look` (known looks: beam, default, flame, soft_glow, star, streak)"
        ),
        "{}",
        errors[0].message
    );
    let text = to_ron(&def).unwrap();
    assert!(matches!(
        from_ron_with_looks(&text, &known),
        Err(IoError::Invalid(e)) if e.len() == 1
    ));
    let mut known = known.to_vec();
    known.push("my_look");
    assert!(from_ron_with_looks(&text, &known).is_ok());
    // A built-in look's numbers by its own names only.
    let mut bad = effect();
    bad.emitters[0]
        .appearance
        .params
        .insert("glare".into(), 1.0);
    let errors = validate(&bad).unwrap_err();
    assert_eq!(errors[0].path, "jet.look.glare");
    assert!(
        errors[0]
            .message
            .contains("its parameters: flicker, core, noise, white"),
        "{}",
        errors[0].message
    );
    let mut bad = effect();
    bad.emitters[1].appearance.params.insert("x".into(), 1.0);
    assert!(
        validate(&bad).unwrap_err()[0]
            .message
            .contains("it has none")
    );
}

// spec: SFX-078
#[test]
fn errors_name_the_file_and_line() {
    let def = effect();
    let text = to_ron(&def).unwrap();
    // An unknown field: RON's message with its line and column.
    let typo = text.replacen("facing:", "facnig:", 1);
    let e = from_ron(&typo).unwrap_err();
    let line = report("fx/looks.effect.ron", &typo, &e);
    let want = typo.lines().position(|l| l.contains("facnig")).unwrap() + 1;
    assert!(
        line.starts_with(&format!("fx/looks.effect.ron:{want}:")),
        "{line}"
    );
    assert!(line.contains("facnig"), "{line}");
    // A validation error: the line of the value its path names.
    let known = ["soft_glow", "flame"];
    let e = from_ron_with_looks(&text, &known).unwrap_err();
    let line = report("fx/looks.effect.ron", &text, &e);
    let want = text
        .lines()
        .position(|l| l.contains("look: \"my_look\""))
        .unwrap()
        + 1;
    assert_eq!(
        line,
        format!(
            "fx/looks.effect.ron:{want}: own.look: unknown look `my_look` (known looks: flame, \
             soft_glow)"
        )
    );
    // A curve without keys (SFX-024) is a parse error at its place.
    let empty = text.replacen("Const(10.0)", "Curve(input: Intensity, curve: [])", 1);
    let e = from_ron(&empty).unwrap_err();
    assert!(report("f", &empty, &e).starts_with("f:"), "{e}");
    assert!(e.to_string().contains("at least one key"), "{e}");
    // A path whose emitter is unknown: the file alone.
    assert_eq!(line_of(&text, "ghost.capacity"), None);
    assert!(line_of(&text, "jet.capacity").is_some());
}

// spec: SFX-078
#[test]
fn every_struct_of_a_file_refuses_a_field_it_does_not_know() {
    // Each struct-like form the shipped presets write, the first of its kind in each file, given
    // one field more: every one is refused, naming the field (a typo never silently defaults).
    let files = [
        include_str!("../../../bevy_simple_effects/assets/effects/thruster_flame.effect.ron"),
        include_str!("../../../bevy_simple_effects/assets/effects/sparks.effect.ron"),
        include_str!("../../../bevy_simple_effects/assets/effects/laser_beam.effect.ron"),
        include_str!("../../../bevy_simple_effects/assets/effects/muzzle_flash.effect.ron"),
        include_str!("../../../bevy_simple_effects/assets/effects/dust_motes.effect.ron"),
    ];
    let forms = [
        "EffectDef(",
        "EmitterDef(",
        "Key(",
        "Burst(",
        "CustomChannel(",
        "Appearance(",
        "LightDef(",
        "Control(",
        "ControlTarget(",
        "shape: Cone(",
        "shape: Sphere(",
        "facing: Velocity(",
        ": Curve(",
        "kind: Slider(",
        "kind: Color(",
        "spread: PerParticle(",
        "spread: Emitter(",
        "spread: Bins(",
        "tangents: Some(Tangents(",
    ];
    let mut seen = 0;
    for form in forms {
        let Some(text) = files.iter().find(|t| t.contains(form)) else {
            continue;
        };
        seen += 1;
        io::from_ron(text).unwrap_or_else(|e| panic!("{form}: the file reads: {e}"));
        let bad = text.replacen(form, &format!("{form}bogus_field: 1.0, "), 1);
        let err = match io::from_ron(&bad) {
            Ok(_) => panic!("{form}: a field it does not know was read"),
            Err(e) => e.to_string(),
        };
        assert!(err.contains("bogus_field"), "{form}: {err}");
    }
    assert!(seen >= 18, "forms found in the presets: {seen}");
}

// spec: SFX-112
#[test]
fn twinkle_is_the_sixth_look_with_its_numbers() {
    assert_eq!(look::NAMES[5], "twinkle");
    assert_eq!(look::index("twinkle"), Some(5));
    assert_eq!(look::find("twinkle"), Some(&look::TWINKLE));
    assert!(look::TWINKLE.channel.is_none() && look::TWINKLE.aliases.is_empty());
    let numbers: Vec<(&str, f32)> = look::TWINKLE
        .params
        .iter()
        .map(|p| (p.name, p.default))
        .collect();
    assert_eq!(
        numbers,
        [
            ("rate", 1.5),
            ("spread", 0.5),
            ("depth", 0.7),
            ("sharpness", 3.0),
            ("peak", 2.0),
            ("white", 0.6)
        ]
    );
    // Parameters like every look's, and a file naming it reads with the built-in looks.
    let mut def = EffectDef::new("t")
        .emitter(EmitterDef::new("glitter").appearance("twinkle", Facing::Camera));
    let list = param::params(&def);
    let labels: Vec<&str> = list
        .iter()
        .filter(|p| p.path.starts_with("glitter.look."))
        .map(|p| p.label.as_str())
        .collect();
    assert_eq!(
        labels,
        [
            "look.rate",
            "look.spread",
            "look.depth",
            "look.sharpness",
            "look.peak",
            "look.white"
        ]
    );
    param::set(&mut def, "glitter.look.peak", 4.0).unwrap();
    assert_eq!(def.emitters[0].appearance.param("peak"), Some(4.0));
    let text = to_ron(&def).unwrap();
    assert_eq!(from_ron_with_looks(&text, look::NAMES).unwrap(), def);
}

// spec: SFX-113
#[test]
fn twinkle_pulse_follows_its_formula_from_the_seed() {
    let hash01 = |x: u32| (rng::hash_u32(x) >> 8) as f32 / 16_777_216.0;
    for seed in [0u32, 1, 7, 0xdead_beef, u32::MAX] {
        for age in [0.0f32, 0.13, 0.5, 1.7, 9.25] {
            let (rate, spread) = (1.5, 0.5);
            let r = rate * (1.0 + spread * (2.0 * hash01(seed ^ 0x9e37_79b9) - 1.0));
            let phase = (age * r + hash01(seed)).fract();
            let expected = 0.5 - 0.5 * (std::f32::consts::TAU * phase).cos();
            let got = look::twinkle_pulse(age, seed, rate, spread);
            assert_eq!(got.to_bits(), expected.to_bits(), "seed {seed} age {age}");
            assert!((0.0..=1.0).contains(&got));
            // The same seed and age give the same pulse.
            assert_eq!(got, look::twinkle_pulse(age, seed, rate, spread));
        }
    }
}

// spec: SFX-113
#[test]
fn twinkling_particles_pulse_out_of_step() {
    // At one moment, particles with different seeds sit at different glow levels.
    let levels: Vec<f32> = (0..64u32)
        .map(|s| look::twinkle_pulse(2.0, s, 1.5, 0.5))
        .collect();
    let lo = levels.iter().cloned().fold(f32::MAX, f32::min);
    let hi = levels.iter().cloned().fold(f32::MIN, f32::max);
    assert!(lo < 0.2 && hi > 0.8, "{lo}..{hi}");
    // A particle's own pulse rises and falls over a second and a half.
    let own: Vec<f32> = (0..90)
        .map(|i| look::twinkle_pulse(i as f32 / 60.0, 42, 1.5, 0.0))
        .collect();
    assert!(own.iter().any(|p| *p < 0.05) && own.iter().any(|p| *p > 0.95));
}

// spec: SFX-113
#[test]
fn twinkle_gain_runs_from_one_minus_depth_to_the_peak() {
    assert_eq!(look::twinkle_gain(0.0, 0.7, 3.0, 2.0), 1.0 - 0.7);
    assert_eq!(look::twinkle_gain(1.0, 0.7, 3.0, 2.0), 2.0);
    let low = 1.0 - 0.7f32;
    let mid = look::twinkle_gain(0.5, 0.7, 3.0, 2.0);
    assert_eq!(mid, low + (2.0 - low) * 0.5f32.powf(3.0));
    // No depth and a peak of 1: never changes.
    for p in [0.0, 0.3, 1.0] {
        assert_eq!(look::twinkle_gain(p, 0.0, 3.0, 1.0), 1.0);
    }
}

// spec: SFX-114
#[test]
fn the_streak_pulses_only_when_asked() {
    let names: Vec<(&str, f32)> = look::STREAK
        .params
        .iter()
        .map(|p| (p.name, p.default))
        .collect();
    assert_eq!(
        names,
        [
            ("width", 8.0),
            ("head", 1.0),
            ("taper", 1.0),
            ("rate", 1.5),
            ("spread", 0.5),
            ("depth", 0.0),
            ("sharpness", 3.0),
            ("peak", 1.0)
        ]
    );
    assert_eq!(look::STREAK.params.len(), look::MAX_LOOK_PARAMS);
    // With the defaults the gain is exactly 1 at every moment.
    let streak = EmitterDef::new("arm").appearance("streak", Facing::Velocity { stretch: 1.0 });
    let v = look::values(&look::STREAK, &streak.appearance.params);
    for seed in 0..32u32 {
        for age in [0.0f32, 0.4, 1.3, 7.7] {
            let pulse = look::twinkle_pulse(age, seed, v[3], v[4]);
            assert_eq!(
                look::twinkle_gain(pulse, v[5], v[6], v[7]).to_bits(),
                1.0f32.to_bits()
            );
        }
    }
    // A streak with depth and a peak pulses between them.
    let mut def = EffectDef::new("s").emitter(streak);
    param::set(&mut def, "arm.look.depth", 0.6).unwrap();
    param::set(&mut def, "arm.look.peak", 3.0).unwrap();
    let v = look::values(&look::STREAK, &def.emitters[0].appearance.params);
    let gains: Vec<f32> = (0..64u32)
        .map(|s| look::twinkle_gain(look::twinkle_pulse(2.0, s, v[3], v[4]), v[5], v[6], v[7]))
        .collect();
    assert!(gains.iter().all(|g| (0.4 - 1e-6..=3.0 + 1e-6).contains(g)));
    assert!(gains.iter().any(|g| *g < 0.6) && gains.iter().any(|g| *g > 2.0));
}

// spec: SFX-118
#[test]
fn glow_is_the_seventh_look_with_its_numbers() {
    assert_eq!(look::NAMES[6], "glow");
    assert_eq!(look::LOOKS[6], &look::GLOW);
    assert_eq!(look::index("glow"), Some(6));
    let names: Vec<&str> = look::GLOW.params.iter().map(|p| p.name).collect();
    assert_eq!(
        names,
        [
            "profile",
            "width",
            "tail",
            "whiten",
            "core",
            "rim",
            "rim_power"
        ]
    );
    let v = look::values(&look::GLOW, &Default::default());
    assert_eq!(v, [1.0, 0.3, 1.5, 0.5, 0.0, 0.0, 3.0]);
    assert_eq!(look::GLOW.channel, None);
}

// spec: SFX-118
#[test]
fn glow_terms_follow_each_profile() {
    let base = [1.0, 0.3, 1.5, 0.5, 2.0, 1.0, 3.0];
    let with = |profile: f32| {
        let mut v = base;
        v[0] = profile;
        v
    };
    // At the centre: full falloff and core, no rim; white = whiten.
    for profile in [0.0, 1.0, 2.0] {
        let t = look::glow_terms(0.0, with(profile));
        assert_eq!((t.falloff, t.core, t.rim), (1.0, 2.0, 0.0));
        assert_eq!(t.white, 0.5);
    }
    // At d = width: e^-1, 1/2 and 2^-1.5, times the mask (1 - 0.09)².
    let d2 = 0.09f32;
    let mask = (1.0 - d2) * (1.0 - d2);
    let close = |a: f32, b: f32| (a - b).abs() < 1e-6;
    assert!(close(
        look::glow_terms(d2, with(0.0)).falloff,
        (-1.0f32).exp() * mask
    ));
    assert!(close(look::glow_terms(d2, with(1.0)).falloff, 0.5 * mask));
    assert!(close(
        look::glow_terms(d2, with(2.0)).falloff,
        2f32.powf(-1.5) * mask
    ));
    // The inverse square's tail is longer than the gaussian's.
    assert!(
        look::glow_terms(0.5, with(1.0)).falloff > 10.0 * look::glow_terms(0.5, with(0.0)).falloff
    );
    // Profiles out of range clamp.
    assert_eq!(
        look::glow_terms(d2, with(-3.0)),
        look::glow_terms(d2, with(0.0))
    );
    assert_eq!(
        look::glow_terms(d2, with(7.0)),
        look::glow_terms(d2, with(2.0))
    );
    // The rim rises toward the edge and is gone at and beyond it, as is everything.
    let rim = |d2: f32| look::glow_terms(d2, base).rim;
    assert!(rim(0.5) < rim(0.8) && rim(0.8) < rim(0.95));
    for d2 in [1.0, 1.3] {
        let t = look::glow_terms(d2, base);
        assert_eq!((t.falloff, t.core, t.rim, t.white), (0.0, 0.0, 0.0, 0.0));
    }
}

// spec: SFX-119
#[test]
fn spikes_is_the_eighth_look_with_its_numbers() {
    assert_eq!(look::NAMES[7], "spikes");
    assert_eq!(look::LOOKS[7], &look::SPIKES);
    let v = look::values(&look::SPIKES, &Default::default());
    assert_eq!(v, [4.0, 1.0, 40.0, 0.12, 2.0, 0.12, 0.0]);
}

// spec: SFX-119
#[test]
fn spike_rays_taper_fringe_and_sit_on_their_angles() {
    let v = [4.0, 0.8, 40.0, 0.2, 2.0, 0.12, 1.5];
    let t = |x: f32, y: f32| look::spike_terms([x, y], v);
    // On a ray (the +x axis and the +y axis for four rays), between rays nothing.
    assert!(t(0.3, 0.0).rays[1] > 0.3);
    assert!((t(0.0, 0.3).rays[1] - t(0.3, 0.0).rays[1]).abs() < 1e-5);
    assert!(t(0.25, 0.25).rays[1] < 1e-3);
    // Thinner across, weaker further out.
    assert!(t(0.3, 0.02).rays[1] < t(0.3, 0.0).rays[1]);
    assert!(t(0.6, 0.0).rays[1] < t(0.3, 0.0).rays[1]);
    // Green ends at the length; red reaches further (0.96), blue less far (0.64).
    let tip = t(0.7, 0.0).rays;
    assert!(tip[0] > tip[1] && tip[1] > tip[2], "{tip:?}");
    assert_eq!(t(0.65, 0.0).rays[2], 0.0);
    assert!(t(0.85, 0.0).rays[0] > 0.0 && t(0.85, 0.0).rays[1] == 0.0);
    // The core at the centre, the bar along x only.
    assert_eq!(t(0.0, 0.0).core, 2.0);
    assert!(t(0.5, 0.0).bar > 0.1 && t(0.0, 0.5).bar < 1e-6);
    // Six rays: one at 60°.
    let six = [6.0, 0.8, 40.0, 0.0, 0.0, 0.12, 0.0];
    let (s, c) = 60f32.to_radians().sin_cos();
    let on = look::spike_terms([0.3 * c, 0.3 * s], six).rays[1];
    assert!((on - look::spike_terms([0.3, 0.0], six).rays[1]).abs() < 1e-4);
    // Nothing at or beyond the inscribed circle.
    let out = look::spike_terms([0.8, 0.8], v);
    assert_eq!((out.rays, out.core, out.bar), ([0.0; 3], 0.0, 0.0));
}

// spec: SFX-122
#[test]
fn wisp_is_the_ninth_look_with_its_numbers() {
    assert_eq!(look::NAMES[8], "wisp");
    assert_eq!(look::LOOKS[8], &look::WISP);
    let v = look::values(&look::WISP, &Default::default());
    assert_eq!(v, [2.5, 0.35, 0.4, 0.6, 0.0, 0.08, 2.0]);
}

// spec: SFX-122
#[test]
fn value_noise_and_fbm_stay_in_range_and_are_smooth() {
    for i in 0..400 {
        let (x, y) = (i as f32 * 0.137 - 20.0, i as f32 * 0.071 - 9.0);
        let n = look::value_noise(x, y);
        let f = look::fbm(x, y);
        assert!(
            (0.0..=1.0).contains(&n) && (0.0..=1.0).contains(&f),
            "{x},{y}: {n} {f}"
        );
        // Continuous: a small step changes it a little.
        assert!((look::value_noise(x + 1e-3, y) - n).abs() < 0.01);
    }
    // At a lattice point it is that corner's hash.
    let h = |x: u32| (simple_effects::rng::hash_u32(x) >> 8) as f32 / 16_777_216.0;
    let corner = h(simple_effects::rng::hash_u32(
        3 ^ simple_effects::rng::hash_u32(5),
    ));
    assert_eq!(look::value_noise(3.0, 5.0), corner);
    let neg = h(simple_effects::rng::hash_u32(
        (-2i32) as u32 ^ simple_effects::rng::hash_u32(7),
    ));
    assert_eq!(look::value_noise(-2.0, 7.0), neg);
}

// spec: SFX-122
#[test]
fn a_wisp_varies_by_seed_and_dissolves_over_its_life() {
    let v = [2.5, 0.35, 0.4, 0.6, 1.0, 0.08, 2.0];
    let grid: Vec<[f32; 2]> = (0..15)
        .flat_map(|i| (0..15).map(move |j| [i as f32 / 7.0 - 1.0, j as f32 / 7.0 - 1.0]))
        .collect();
    let sum = |seed: u32, age_norm: f32, f: fn(&look::WispTerms) -> f32| -> f32 {
        grid.iter()
            .map(|q| f(&look::wisp_terms(*q, 0.5, age_norm, seed, v)))
            .sum()
    };
    // Kept whole at birth, no rim; gone at the end of its life.
    for q in &grid {
        let t = look::wisp_terms(*q, 0.0, 0.0, 1, v);
        assert_eq!((t.keep, t.rim), (1.0, 0.0), "{q:?}");
        assert_eq!(look::wisp_terms(*q, 0.0, 1.0, 1, v).keep, 0.0, "{q:?}");
    }
    // Halfway: part kept, a glowing rim.
    let kept = sum(1, 0.5, |t| t.keep * t.density);
    let whole = sum(1, 0.0, |t| t.keep * t.density);
    assert!(
        kept > 0.05 * whole && kept < 0.95 * whole,
        "{kept} of {whole}"
    );
    assert!(sum(1, 0.5, |t| t.rim) > 0.0);
    // Without dissolve, nothing burns.
    let still = [2.5, 0.35, 0.4, 0.6, 0.0, 0.08, 2.0];
    for q in &grid {
        let t = look::wisp_terms(*q, 0.3, 0.9, 1, still);
        assert_eq!((t.keep, t.rim), (1.0, 0.0));
    }
    // Two seeds, two patterns; nothing outside the inscribed circle.
    assert_ne!(sum(1, 0.0, |t| t.density), sum(2, 0.0, |t| t.density));
    assert_eq!(look::wisp_terms([0.9, 0.9], 0.0, 0.0, 1, v).density, 0.0);
}

// spec: SFX-118, SFX-119
#[test]
fn halves_round_to_even_as_the_shaders_round_does() {
    // WGSL's round() takes ties to even: 4.5 rays are 4 (a cross), 0.5 is the gaussian.
    let four = [4.0, 0.8, 40.0, 0.0, 0.0, 0.12, 0.0];
    let half = [4.5, 0.8, 40.0, 0.0, 0.0, 0.12, 0.0];
    for q in [[0.3, 0.0], [0.0, 0.3], [0.2, 0.15]] {
        assert_eq!(look::spike_terms(q, half), look::spike_terms(q, four));
    }
    let g = |profile: f32| look::glow_terms(0.2, [profile, 0.3, 1.5, 0.5, 0.0, 0.0, 3.0]);
    assert_eq!(g(0.5), g(0.0));
    assert_eq!(g(1.5), g(2.0));
}

// spec: SFX-125
#[test]
fn sprite_is_the_tenth_look_with_its_numbers() {
    assert_eq!(look::NAMES[9], "sprite");
    assert_eq!(look::LOOKS[9], &look::SPRITE);
    let v = look::values(&look::SPRITE, &Default::default());
    assert_eq!(v, [1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0]);
}

// spec: SFX-125
#[test]
fn flipbook_frames_play_over_life_or_at_a_rate() {
    let f = look::flipbook_frames;
    // 4 × 2 atlas, all 8 frames over the life, blended.
    let life = [4.0, 2.0, 0.0, 0.0, 1.0, 0.0, 1.0];
    assert_eq!(
        f(0.0, 0.0, 1, life),
        look::FlipFrames { a: 0, b: 1, t: 0.0 }
    );
    let mid = f(0.0, 0.3, 1, life); // 2.4
    assert_eq!((mid.a, mid.b), (2, 3));
    assert!((mid.t - 0.4).abs() < 1e-5);
    // The last frame holds at the end of the life.
    assert_eq!(
        f(0.0, 1.0, 1, life),
        look::FlipFrames { a: 7, b: 0, t: 0.0 }
    );
    // Only 5 frames; stepped.
    let five = [4.0, 2.0, 5.0, 0.0, 1.0, 0.0, 0.0];
    assert_eq!(
        f(0.0, 0.5, 1, five),
        look::FlipFrames { a: 2, b: 3, t: 0.0 }
    );
    // At 10 frames per second it loops over the 8 frames.
    let rate = [4.0, 2.0, 0.0, 10.0, 1.0, 0.0, 1.0];
    let r = f(1.25, 0.1, 1, rate); // 12.5 → 4 + 0.5
    assert_eq!((r.a, r.b), (4, 5));
    assert!((r.t - 0.5).abs() < 1e-5);
    assert_eq!(f(0.75, 0.0, 1, rate).b, 0, "7.5 wraps to the first frame");
    // Two cycles over the life.
    let two = [4.0, 2.0, 0.0, 0.0, 2.0, 0.0, 0.0];
    assert_eq!(f(0.0, 0.75, 1, two).a, 4, "12 mod 8");
    // A random start spreads the seeds over the frames.
    let rand = [4.0, 2.0, 0.0, 0.0, 1.0, 1.0, 0.0];
    let starts: std::collections::BTreeSet<u32> = (0..64).map(|s| f(0.0, 0.0, s, rand).a).collect();
    assert!(starts.len() >= 6, "{starts:?}");
    // One frame: always 0, nothing to blend.
    assert_eq!(
        f(3.0, 0.7, 9, [1.0, 1.0, 0.0, 5.0, 1.0, 1.0, 1.0]),
        look::FlipFrames { a: 0, b: 0, t: 0.0 }
    );
}

// spec: SFX-125
#[test]
fn flipbook_uvs_read_left_to_right_top_to_bottom() {
    assert_eq!(look::flipbook_uv(0, 4.0, 2.0, [0.0, 0.0]), [0.0, 0.0]);
    assert_eq!(look::flipbook_uv(0, 4.0, 2.0, [1.0, 1.0]), [0.25, 0.5]);
    assert_eq!(look::flipbook_uv(5, 4.0, 2.0, [0.5, 0.5]), [0.375, 0.75]);
    assert_eq!(look::flipbook_uv(3, 1.0, 1.0, [0.2, 0.7]), [0.2, 0.7]);
}

// spec: SFX-132
#[test]
fn six_way_is_the_eleventh_look_with_the_flipbook_and_a_glow() {
    assert_eq!(look::NAMES[10], "six_way");
    assert_eq!(look::LOOKS[10], &look::SIX_WAY);
    assert_eq!(look::find("six_way_smoke"), Some(&look::SIX_WAY));
    let v = look::values(&look::SIX_WAY, &Default::default());
    assert_eq!(v, [1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0]);
    assert_eq!(&look::SIX_WAY.params[..7], look::SPRITE.params);
    assert_eq!(look::SIX_WAY.params.len(), look::MAX_LOOK_PARAMS);
}

// spec: SFX-132
#[test]
fn six_way_light_weighs_each_direction_by_its_map() {
    // Unturned: right, top, back (away from the camera), left, bottom, front.
    assert_eq!(
        look::six_way_axes(0.0),
        [
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, -1.0],
            [-1.0, 0.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.0, 0.0, 1.0],
        ]
    );
    // A quarter turn: the quad's right is the camera's up.
    let q = look::six_way_axes(std::f32::consts::FRAC_PI_2);
    assert!(
        (q[0][1] - 1.0).abs() < 1e-6 && q[0][0].abs() < 1e-6,
        "{q:?}"
    );
    assert!((q[1][0] + 1.0).abs() < 1e-6, "{q:?}");
    assert_eq!(q[2], [0.0, 0.0, -1.0]);
    // A light from the right only: the right map's value, the others' none.
    let mut direct = [[0.0; 3]; 6];
    direct[0] = [2.0, 1.0, 0.5];
    let only_right = [0.5, 1.0, 1.0, 1.0, 1.0, 1.0];
    assert_eq!(
        look::six_way_light(only_right, direct, [0.0; 3]),
        [1.0, 0.5, 0.25]
    );
    assert_eq!(
        look::six_way_light([0.0, 1.0, 1.0, 1.0, 1.0, 1.0], direct, [0.0; 3]),
        [0.0; 3]
    );
    // The ambient light by the maps' mean.
    assert_eq!(
        look::six_way_light(
            [1.0, 1.0, 0.0, 0.0, 1.0, 0.0],
            [[0.0; 3]; 6],
            [0.6, 0.3, 0.0]
        ),
        [0.3, 0.15, 0.0]
    );
    // The colour: lit plus its glow, alpha the first map's.
    assert_eq!(
        look::six_way_color([1.0, 0.5, 0.25, 0.8], [0.5, 0.5, 0.5], 0.5, 1.0, 2.0),
        [2.5, 1.25, 0.625, 0.4]
    );
    assert_eq!(
        look::six_way_color([1.0, 1.0, 1.0, 1.0], [0.25, 0.5, 1.0], 1.0, 1.0, 0.0),
        [0.25, 0.5, 1.0, 1.0]
    );
}

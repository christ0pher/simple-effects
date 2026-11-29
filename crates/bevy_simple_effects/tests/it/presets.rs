//! The test presets (spec simple_effects.md SFX-058..SFX-061): each validates, runs headless
//! with finite particles and lights, round-trips through RON and its Rust snippet, explains
//! every parameter and is in the registry; the bolt's particle module is the generated one.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::effects::{
    self, dust_motes, laser_beam, muzzle_flash, smoke_trail, sparks, vortex,
};
use bevy_simple_effects::simple_effects::glam::{Affine3A, Quat};
use bevy_simple_effects::simple_effects::{
    EffectDef, EffectInstance, Inputs, codegen, io, look, param,
};
use bevy_simple_effects::{EffectRegistry, EffectState, ParticleEffect, SimpleEffectsPlugin};
use std::sync::Arc;
use std::time::Duration;

fn presets() -> Vec<EffectDef> {
    vec![
        sparks::def(),
        muzzle_flash::def(),
        laser_beam::def(),
        dust_motes::def(),
        smoke_trail::def(),
        vortex::def(),
    ]
}

/// `frames` updates of 1/60 s at `intensity`, the emitter circling as the editor's motion
/// does; the most live particles seen.
fn run(def: &EffectDef, intensity: f32, frames: u32) -> usize {
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 7);
    let inputs = Inputs {
        intensity,
        ..Inputs::default()
    };
    let mut most = 0;
    for f in 0..frames {
        let a = f as f32 / 60.0;
        let t = Affine3A::from_rotation_translation(
            Quat::from_rotation_y(a * 0.5),
            bevy::math::Vec3::new(a.cos(), 0.0, a.sin()),
        );
        fx.update(1.0 / 60.0, &inputs, t);
        most = most.max(fx.live());
        for b in fx.batches() {
            let stride = b.layout().stride_floats();
            for p in b.data.chunks(stride) {
                // Every float but the seed's bits (vec4 3's w).
                let finite = p.iter().enumerate().all(|(i, x)| i == 15 || x.is_finite());
                assert!(finite, "{}: a non-finite value in {p:?}", def.name);
            }
        }
        for l in fx.lights() {
            assert!(
                l.position.is_finite() && l.intensity.is_finite() && l.color.is_finite(),
                "{}: {l:?}",
                def.name
            );
        }
    }
    most
}

// spec: SFX-058, SFX-059, SFX-060, SFX-061, SFX-099
#[test]
fn every_preset_validates_and_runs_with_finite_particles() {
    for def in presets() {
        param::validate(&def).unwrap_or_else(|e| panic!("{}: {e:?}", def.name));
        let live = run(&def, 1.0, 300);
        assert!(live > 0, "{} emits", def.name);
        let cap: u32 = def.emitters.iter().map(|e| e.capacity).sum();
        assert!(live <= cap as usize);
        assert!(def.lights_requested() <= def.light_budget as usize);
        assert!(!def.description.is_empty());
        assert!(def.emitters.iter().all(|e| !e.description.is_empty()));
    }
}

// spec: SFX-058, SFX-059, SFX-060, SFX-061, SFX-099
#[test]
fn every_preset_round_trips_through_ron_and_explains_its_parameters() {
    for def in presets() {
        let text = io::to_ron(&def).unwrap();
        assert_eq!(io::from_ron(&text).unwrap(), def, "{}", def.name);
        for p in param::params(&def) {
            assert!(
                !p.title.is_empty() && !p.description.is_empty(),
                "{}: {} unexplained",
                def.name,
                p.path
            );
        }
    }
}

/// Every shipped file is in the form the library writes (its defaults left out), so a save in
/// the editor changes only what was edited; regenerate with `SIMPLE_EFFECTS_BLESS=1`.
// spec: SFX-096
#[test]
fn every_preset_file_is_as_the_library_writes_it() {
    let bless = std::env::var_os("SIMPLE_EFFECTS_BLESS").is_some();
    for b in effects::BUILTINS {
        let text = io::to_ron(&b.def().unwrap()).unwrap();
        if bless {
            std::fs::write(std::path::Path::new(effects::DIR).join(b.file), &text).unwrap();
        } else {
            assert_eq!(b.text, text, "{}: run with SIMPLE_EFFECTS_BLESS=1", b.name);
        }
    }
}

/// The checked-in snippets, written by `codegen::to_rust`; regenerate with
/// `SIMPLE_EFFECTS_BLESS=1`.
mod snippets {
    pub mod sparks {
        #[allow(unused_imports)]
        use bevy_simple_effects::simple_effects::glam::{Vec3, Vec4};
        use bevy_simple_effects::simple_effects::*;
        include!("snippets/sparks.rs.txt");
    }
    pub mod muzzle_flash {
        #[allow(unused_imports)]
        use bevy_simple_effects::simple_effects::glam::{Vec3, Vec4};
        use bevy_simple_effects::simple_effects::*;
        include!("snippets/muzzle_flash.rs.txt");
    }
    pub mod laser_beam {
        #[allow(unused_imports)]
        use bevy_simple_effects::simple_effects::glam::{Vec3, Vec4};
        use bevy_simple_effects::simple_effects::*;
        include!("snippets/laser_beam.rs.txt");
    }
    pub mod dust_motes {
        #[allow(unused_imports)]
        use bevy_simple_effects::simple_effects::glam::{Vec3, Vec4};
        use bevy_simple_effects::simple_effects::*;
        include!("snippets/dust_motes.rs.txt");
    }
    pub mod smoke_trail {
        #[allow(unused_imports)]
        use bevy_simple_effects::simple_effects::glam::{Vec3, Vec4};
        use bevy_simple_effects::simple_effects::*;
        include!("snippets/smoke_trail.rs.txt");
    }
    pub mod vortex {
        #[allow(unused_imports)]
        use bevy_simple_effects::simple_effects::glam::{Vec3, Vec4};
        use bevy_simple_effects::simple_effects::*;
        include!("snippets/vortex.rs.txt");
    }
}

// spec: SFX-058, SFX-059, SFX-060, SFX-061, SFX-099
#[test]
fn every_presets_rust_snippet_builds_the_same_definition() {
    let built = [
        snippets::sparks::def(),
        snippets::muzzle_flash::def(),
        snippets::laser_beam::def(),
        snippets::dust_motes::def(),
        snippets::smoke_trail::def(),
        snippets::vortex::def(),
    ];
    let bless = std::env::var_os("SIMPLE_EFFECTS_BLESS").is_some();
    for (def, built) in presets().into_iter().zip(built) {
        let text = codegen::to_rust(&def);
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("tests/it/snippets/{}.rs.txt", def.name));
        if bless {
            std::fs::write(&path, &text).unwrap();
            continue;
        }
        let file = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            text, file,
            "{}: the snippet is stale: run with SIMPLE_EFFECTS_BLESS=1",
            def.name
        );
        assert_eq!(built, def, "{}", def.name);
    }
}

// spec: SFX-060, SFX-075
#[test]
fn the_bolt_draws_with_the_beam_look_and_its_beam_channel() {
    let def = laser_beam::def();
    let bolt = &def.emitters[0];
    assert_eq!(bolt.appearance.look, "beam");
    let (channel, _) = look::BEAM.channel.unwrap();
    assert_eq!(bolt.custom[0].name, channel);
    assert_eq!(bolt.appearance.param("tail"), Some(1.8));
    assert_eq!(def.emitters[1].appearance.look, "soft_glow");
}

// spec: SFX-060
#[test]
fn the_laser_fires_at_its_rate_and_holds_fire_at_zero() {
    let def = laser_beam::def();
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 1);
    let full = Inputs {
        intensity: 1.0,
        ..Inputs::default()
    };
    for _ in 0..60 {
        fx.update(1.0 / 60.0, &full, Affine3A::IDENTITY);
    }
    // 6 shots/s for 1 s, each bolt living 0.6 s: about 3.6 in flight.
    let bolts = fx.pool(0).len();
    assert!((3..=4).contains(&bolts), "{bolts} bolts");
    // Every bolt flies along -Z at the bolt speed.
    let b = &fx.batches()[0];
    for p in b.data.chunks(b.layout().stride_floats()) {
        let v = &p[4..7];
        assert!(v[2] < -60.0 && v[0].abs() < 1e-3, "{v:?}");
    }
    assert!(fx.lights().iter().any(|l| l.intensity > 0.0));
    let mut idle = EffectInstance::new(Arc::new(def), 1);
    let off = Inputs {
        intensity: 0.0,
        ..Inputs::default()
    };
    for _ in 0..60 {
        idle.update(1.0 / 60.0, &off, Affine3A::IDENTITY);
    }
    assert_eq!(idle.live(), 0, "intensity 0 holds fire");
}

// spec: SFX-058
#[test]
fn sparks_burst_then_spray_with_the_intensity() {
    let def = sparks::def();
    let mut a = EffectInstance::new(Arc::new(def.clone()), 1);
    let off = Inputs {
        intensity: 0.0,
        ..Inputs::default()
    };
    a.update(1.0 / 60.0, &off, Affine3A::IDENTITY);
    assert_eq!(a.live(), 90, "the first burst");
    let spray = |intensity| {
        let mut fx = EffectInstance::new(Arc::new(def.clone()), 1);
        let inputs = Inputs {
            intensity,
            ..Inputs::default()
        };
        for _ in 0..80 {
            fx.update(1.0 / 60.0, &inputs, Affine3A::IDENTITY);
        }
        fx.live()
    };
    assert!(spray(1.0) > spray(0.0));
}

// spec: SFX-021
#[test]
fn the_registry_has_every_builtin_effect() {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        SimpleEffectsPlugin::headless(),
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )));
    app.update();
    let names: Vec<String> = app
        .world()
        .resource::<EffectRegistry>()
        .names()
        .map(String::from)
        .collect();
    for n in effects::NAMES {
        assert!(names.iter().any(|m| m == n), "{n} registered: {names:?}");
    }
    // Each runs as an entity.
    let fx: Vec<Entity> = effects::NAMES
        .iter()
        .map(|n| app.world_mut().spawn(ParticleEffect::named(*n)).id())
        .collect();
    for _ in 0..30 {
        app.update();
    }
    for (e, n) in fx.iter().zip(effects::NAMES) {
        assert!(app.world().get::<EffectState>(*e).is_some(), "{n} built");
    }
}

/// A context at full intensity, at the start of a particle's life.
fn ctx() -> bevy_simple_effects::simple_effects::Ctx {
    bevy_simple_effects::simple_effects::Ctx {
        intensity: 1.0,
        lod: 1.0,
        node_age: 0.0,
        particle_age_norm: 0.0,
        particle_speed: 0.0,
        params: [0.0; 8],
        strip: 0.0,
    }
}

/// `def` with these named controls set, as an instance runs it.
fn baked_with(def: &EffectDef, values: &[(&str, f32)]) -> EffectDef {
    let mut d = def.clone();
    for (path, v) in values {
        param::set(&mut d, path, *v).unwrap_or_else(|e| panic!("{path}: {e}"));
    }
    bevy_simple_effects::simple_effects::quick::bake(&d).def
}

// spec: SFX-073
#[test]
fn every_effect_declares_explained_controls_that_change_nothing_at_their_defaults() {
    let expected: [(&str, &[&str]); 7] = [
        ("thruster_flame", &["color", "length", "haze"]),
        ("sparks", &["amount", "cooling"]),
        ("muzzle_flash", &["size", "color"]),
        ("laser_beam", &["color", "length", "width", "fire_rate"]),
        ("dust_motes", &["density", "drift"]),
        (
            "smoke_trail",
            &["density", "turbulence", "rise", "lifetime", "tint"],
        ),
        ("vortex", &["swirl", "pull", "density", "color"]),
    ];
    let mut all = presets();
    all.push(effects::thruster_flame::def());
    for (name, controls) in expected {
        let def = all.iter().find(|d| d.name == name).unwrap();
        param::validate(def).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let names: Vec<&str> = def.controls.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, controls, "{name}");
        for c in &def.controls {
            assert!(
                !c.title.is_empty() && c.description.len() > 30,
                "{name}.{}",
                c.name
            );
            assert!(c.at_default());
        }
        assert!(
            bevy_simple_effects::simple_effects::quick::is_plain(def),
            "{name}"
        );
    }
}

// spec: SFX-073
#[test]
fn the_presets_controls_move_what_they_say() {
    use bevy_simple_effects::effects::thruster_flame;
    let c = ctx();
    // The flame: green everywhere, a plume twice as fast.
    let flame = thruster_flame::def();
    let b = baked_with(
        &flame,
        &[
            ("control.color.r", 0.0),
            ("control.color.g", 1.0),
            ("control.color.b", 0.0),
            ("control.length", 2.0),
        ],
    );
    for e in &b.emitters {
        let col = e.color.eval(&c);
        // SFX-245: the haze draws no colour (the distortion look); the control leaves it.
        if e.appearance.look == "distortion" {
            assert_eq!(e.name, "haze");
            let own = flame.emitters[2].color.eval(&c);
            assert_eq!(col, own, "{}", e.name);
            continue;
        }
        assert!(
            col.y > 0.0 && col.x == 0.0 && col.z == 0.0,
            "{}: {col}",
            e.name
        );
    }
    assert_eq!(b.emitters.len(), 3);
    for l in &b.lights {
        let col = l.color.eval(&c);
        assert!(
            col.y > 0.0 && col.x.abs() < 1e-6 && col.z.abs() < 1e-6,
            "{col}"
        );
    }
    let speed = |d: &EffectDef| d.emitters[0].speed.eval(&c);
    assert!((speed(&b) - speed(&flame) * 2.0).abs() < 1e-4);
    // SFX-245: the haze is stretched with the plume.
    let haze = |d: &EffectDef| d.emitters[2].speed.eval(&c);
    assert!(haze(&flame) > 0.0 && (haze(&b) - haze(&flame) * 2.0).abs() < 1e-4);
    // The laser: longer, wider, faster bolts.
    let laser = laser_beam::def();
    let b = baked_with(
        &laser,
        &[
            ("control.length", 2.0),
            ("control.width", 3.0),
            ("control.fire_rate", 12.0),
        ],
    );
    let stretch = |d: &EffectDef| match d.emitters[0].appearance.facing {
        bevy_simple_effects::simple_effects::Facing::Velocity { stretch } => stretch,
        _ => panic!(),
    };
    assert!((stretch(&b) - stretch(&laser) * 2.0).abs() < 1e-6);
    assert!((b.emitters[0].size.eval(&c) - laser.emitters[0].size.eval(&c) * 3.0).abs() < 1e-5);
    for e in 0..2 {
        assert!((b.emitters[e].rate.eval(&c) - 12.0).abs() < 1e-4, "{e}");
    }
    // Sparks: twice as many, cooling twice as fast (the middle colour keys earlier).
    let sp = sparks::def();
    let b = baked_with(&sp, &[("control.amount", 2.0), ("control.cooling", 2.0)]);
    let t = |d: &EffectDef, k: usize| param::get(d, &format!("sparks.color.keys[{k}].t")).unwrap();
    assert!((t(&b, 1) - t(&sp, 1) / 2.0).abs() < 1e-6);
    assert!((t(&b, 2) - t(&sp, 2) / 2.0).abs() < 1e-6);
    assert!((b.emitters[0].rate.eval(&c) - sp.emitters[0].rate.eval(&c) * 2.0).abs() < 1e-3);
    // The flash: bigger; the motes: drifting faster and lifting more.
    let mf = muzzle_flash::def();
    let b = baked_with(&mf, &[("control.size", 2.0)]);
    assert!((b.emitters[0].size.eval(&c) - mf.emitters[0].size.eval(&c) * 2.0).abs() < 1e-5);
    let dm = dust_motes::def();
    let b = baked_with(&dm, &[("control.drift", 3.0), ("control.density", 0.5)]);
    assert!((b.emitters[0].speed.eval(&c) - dm.emitters[0].speed.eval(&c) * 3.0).abs() < 1e-6);
    let lift = |d: &EffectDef| param::get(d, "motes.fields[0].y").unwrap();
    assert!((lift(&b) - lift(&dm) * 3.0).abs() < 1e-7);
    assert!((b.emitters[0].rate.eval(&c) - dm.emitters[0].rate.eval(&c) * 0.5).abs() < 1e-4);
}

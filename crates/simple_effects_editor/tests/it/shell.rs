//! The shell on a headless app: an action in, the registry, the effect entities and the camera
//! changed (spec simple_effects.md SFX-029, SFX-102..SFX-104, SFX-108).

use bevy::camera::Exposure;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy_simple_effects::effects::thruster_flame;
use bevy_simple_effects::{
    EffectLightSettings, EffectRegistry, EffectState, ParticleEffect, SimpleEffectsPlugin,
};
use simple_effects_editor::config::{EditorConfig, TONEMAPS};
use simple_effects_editor::model::node_height;
use simple_effects_editor::scene::{EffectCopy, MainCamera};
use simple_effects_editor::{Actions, EditorAction as A, EditorPlugin, Model};

fn editor_app(config: EditorConfig) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        bevy::input::InputPlugin,
        SimpleEffectsPlugin::headless(),
    ));
    app.add_plugins(EditorPlugin::headless(config));
    app.update();
    app.update();
    app
}

fn send(app: &mut App, action: A) {
    app.world_mut().resource_mut::<Actions>().send(action);
    app.update();
    app.update();
}

fn copies(app: &mut App) -> Vec<(u32, String, u64)> {
    let mut q = app.world_mut().query::<(&EffectCopy, &ParticleEffect)>();
    let mut v: Vec<_> = q
        .iter(app.world())
        .map(|(c, e)| (c.0, e.name.clone(), e.seed))
        .collect();
    v.sort();
    v
}

// spec: SFX-029
#[test]
fn an_edit_reaches_the_registry_and_the_running_effect() {
    let mut app = editor_app(EditorConfig {
        effect: Some(thruster_flame::NAME.into()),
        ..EditorConfig::default()
    });
    send(
        &mut app,
        A::SetParam {
            path: "core.speed_jitter".into(),
            value: 0.4,
        },
    );
    let registry = app.world().resource::<EffectRegistry>();
    assert_eq!(
        registry.get(thruster_flame::NAME).unwrap().emitters[0].speed_jitter,
        0.4
    );
    let mut q = app.world_mut().query::<&EffectState>();
    let state = q.iter(app.world()).next().unwrap();
    assert_eq!(state.0.def().emitters[0].speed_jitter, 0.4);
}

// spec: SFX-029
#[test]
fn render_and_view_actions_change_the_camera_and_the_copies() {
    let mut app = editor_app(EditorConfig::default());
    let cam = app
        .world_mut()
        .query_filtered::<Entity, With<MainCamera>>()
        .single(app.world())
        .unwrap();
    assert!(app.world().get::<Bloom>(cam).is_some(), "bloom on at start");
    send(&mut app, A::ToggleBloom);
    assert!(app.world().get::<Bloom>(cam).is_none());
    let mut r = app.world().resource::<Model>().0.render.clone();
    r.exposure = 12.0;
    r.tonemap = TONEMAPS.iter().position(|t| *t == "agx").unwrap();
    send(&mut app, A::SetRender(r));
    assert_eq!(app.world().get::<Exposure>(cam).unwrap().ev100, 12.0);
    assert_eq!(
        *app.world().get::<Tonemapping>(cam).unwrap(),
        Tonemapping::AgX
    );
    assert_eq!(*app.world().get::<Msaa>(cam).unwrap(), Msaa::Sample4);
    // Stress copies with their seeds; only copy 0 lights.
    send(&mut app, A::SetCopies(4));
    let name = app.world().resource::<Model>().0.working.name.clone();
    assert_eq!(
        copies(&mut app),
        (0..4)
            .map(|i| (i, name.clone(), u64::from(i)))
            .collect::<Vec<_>>()
    );
    send(&mut app, A::SetLight(true));
    let mut q = app
        .world_mut()
        .query::<(&EffectCopy, &EffectLightSettings)>();
    for (c, l) in q.iter(app.world()) {
        assert_eq!(l.enabled, c.0 == 0);
    }
    send(&mut app, A::SetCopies(2));
    assert_eq!(copies(&mut app).len(), 2);
    // Another effect: every copy shows it.
    send(&mut app, A::NextEffect);
    let name = app.world().resource::<Model>().0.working.name.clone();
    assert!(copies(&mut app).iter().all(|c| c.1 == name));
}

// spec: SFX-028, SFX-029
#[test]
fn export_writes_files_that_load_back() {
    let dir = std::env::temp_dir().join(format!("se_editor_{}", std::process::id()));
    let mut app = editor_app(EditorConfig {
        effect: Some(thruster_flame::NAME.into()),
        export_dir: dir.clone(),
        ..EditorConfig::default()
    });
    send(
        &mut app,
        A::SetParam {
            path: "glow.size.curves[1].keys[1].value".into(),
            value: 2.5,
        },
    );
    let tuned = app.world().resource::<Model>().0.working.clone();
    send(&mut app, A::Export);
    let ron = dir.join("thruster_flame.ron");
    assert!(ron.exists() && dir.join("thruster_flame.rs").exists());
    assert!(
        app.world()
            .resource::<Model>()
            .0
            .message
            .contains("thruster_flame.ron")
    );
    // A fresh editor loading the file runs the tuned definition.
    let mut other = editor_app(EditorConfig {
        load: vec![ron],
        ..EditorConfig::default()
    });
    other.update();
    assert_eq!(other.world().resource::<Model>().0.working, tuned);
    assert_eq!(
        **other
            .world()
            .resource::<EffectRegistry>()
            .get(thruster_flame::NAME)
            .unwrap(),
        tuned
    );
    std::fs::remove_dir_all(dir).ok();
}

// spec: SFX-029, SFX-030
#[test]
fn set_flags_edit_the_loaded_effect() {
    let dir = std::env::temp_dir().join(format!("se_editor_set_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut def = thruster_flame::def();
    def.name = "flame_b".into();
    let (ron, _) = simple_effects_editor::model::render_export(&def).unwrap();
    let file = dir.join("flame_b.ron");
    std::fs::write(&file, ron).unwrap();
    let mut app = editor_app(EditorConfig {
        load: vec![file],
        set: vec![("core.speed_jitter".into(), 0.4)],
        ..EditorConfig::default()
    });
    app.update();
    let s = &app.world().resource::<Model>().0;
    assert_eq!(s.working.name, "flame_b", "the loaded effect is shown");
    assert_eq!(s.working.emitters[0].speed_jitter, 0.4, "--set edits it");
    assert_eq!(
        app.world()
            .resource::<EffectRegistry>()
            .get(thruster_flame::NAME)
            .unwrap()
            .emitters[0]
            .speed_jitter,
        thruster_flame::def().emitters[0].speed_jitter,
        "the registered flame is untouched"
    );
    std::fs::remove_dir_all(dir).ok();
}

// spec: SFX-029
#[test]
fn fewer_copies_and_a_restart_in_one_frame() {
    let mut app = editor_app(EditorConfig::default());
    send(&mut app, A::SetCopies(4));
    {
        let mut actions = app.world_mut().resource_mut::<Actions>();
        actions.send(A::SetCopies(1));
        actions.send(A::Restart);
        actions.send(A::SetCopies(3));
    }
    app.update();
    app.update();
    let name = app.world().resource::<Model>().0.working.name.clone();
    assert_eq!(
        copies(&mut app),
        (0..3)
            .map(|i| (i, name.clone(), u64::from(i)))
            .collect::<Vec<_>>()
    );
}

// spec: SFX-029
#[test]
fn copy_seeds_wrap_at_the_largest_seed() {
    let mut app = editor_app(EditorConfig {
        seed: u64::MAX,
        copies: 3,
        ..EditorConfig::default()
    });
    send(&mut app, A::Restart);
    let seeds: Vec<u64> = copies(&mut app).iter().map(|c| c.2).collect();
    assert_eq!(seeds, vec![u64::MAX, 0, 1]);
}

// spec: SFX-036
#[test]
fn the_lit_scene_puts_the_probe_on_copy_0() {
    use bevy_simple_effects::EffectReflectionProbe;
    use simple_effects_editor::config::SceneView;
    let probe = |app: &mut App| -> Vec<(u32, EffectReflectionProbe)> {
        let mut q = app
            .world_mut()
            .query::<(&EffectCopy, &EffectReflectionProbe)>();
        q.iter(app.world()).map(|(c, p)| (c.0, p.clone())).collect()
    };
    let mut app = editor_app(EditorConfig {
        copies: 3,
        ..EditorConfig::default()
    });
    assert!(probe(&mut app).is_empty(), "not in the wire scene");
    send(&mut app, A::SetScene(SceneView::Pbr));
    let p = probe(&mut app);
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].0, 0);
    assert_eq!(p[0].1.resolution, 128);
    assert_eq!(
        p[0].1.anchor,
        bevy_simple_effects::ProbeAnchor::World(simple_effects_editor::scene::SPHERE_AT)
    );
    // The camera's exposure follows into the probe.
    let mut r = app.world().resource::<Model>().0.render.clone();
    r.exposure = 11.0;
    send(&mut app, A::SetRender(r));
    assert_eq!(probe(&mut app)[0].1.exposure_ev100, 11.0);
    send(&mut app, A::ToggleProbe);
    assert!(probe(&mut app).is_empty());
}

// spec: SFX-030
#[test]
fn the_emitter_flag_names_an_emitter_of_the_loaded_effect() {
    let dir = std::env::temp_dir().join(format!("se_editor_em_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut def = thruster_flame::def();
    def.name = "flame_c".into();
    def.emitters.swap(0, 1);
    let (ron, _) = simple_effects_editor::model::render_export(&def).unwrap();
    let file = dir.join("flame_c.ron");
    std::fs::write(&file, ron).unwrap();
    let mut app = editor_app(EditorConfig {
        load: vec![file],
        emitter: Some("core".into()),
        ..EditorConfig::default()
    });
    app.update();
    let s = &app.world().resource::<Model>().0;
    assert_eq!(s.working.name, "flame_c");
    assert_eq!(
        s.emitter,
        Some(1),
        "core is the loaded effect's second emitter"
    );
    std::fs::remove_dir_all(dir).ok();
}

// spec: SFX-048
#[test]
fn the_light_overlay_marks_copy_zeros_lights() {
    use bevy::light::gizmos::ShowLightGizmo;
    use bevy_simple_effects::EffectLights;
    let mut app = editor_app(EditorConfig {
        effect: Some(thruster_flame::NAME.into()),
        copies: 2,
        light_debug: true,
        ..EditorConfig::default()
    });
    app.update();
    let lights = |app: &mut App, copy: u32| -> Vec<Entity> {
        let mut q = app.world_mut().query::<(&EffectCopy, &EffectLights)>();
        q.iter(app.world())
            .find(|(c, _)| c.0 == copy)
            .map(|(_, l)| l.iter().collect())
            .unwrap_or_default()
    };
    let first = lights(&mut app, 0);
    assert_eq!(first.len(), 5);
    assert!(
        first
            .iter()
            .all(|l| app.world().get::<ShowLightGizmo>(*l).is_some())
    );
    let other = lights(&mut app, 1);
    assert!(
        other
            .iter()
            .all(|l| app.world().get::<ShowLightGizmo>(*l).is_none())
    );
    send(&mut app, A::ToggleLightDebug);
    assert!(
        first
            .iter()
            .all(|l| app.world().get::<ShowLightGizmo>(*l).is_none())
    );
    // On again after a rebuild: the new lights carry it.
    send(&mut app, A::SetLightDebug(true));
    send(&mut app, A::Restart);
    let rebuilt = lights(&mut app, 0);
    assert!(rebuilt.iter().all(|l| !first.contains(l)));
    assert!(
        rebuilt
            .iter()
            .all(|l| app.world().get::<ShowLightGizmo>(*l).is_some())
    );
}

/// Copy 0's entity.
fn copy0(app: &mut App) -> Entity {
    let mut q = app.world_mut().query::<(Entity, &EffectCopy)>();
    q.iter(app.world())
        .find(|(_, c)| c.0 == 0)
        .map(|(e, _)| e)
        .unwrap()
}

/// The names of copy 0's draws, in emitter order.
fn draw_names(app: &mut App) -> Vec<String> {
    let first = copy0(app);
    let list: Vec<Entity> = app
        .world()
        .get::<bevy_simple_effects::EmitterDraws>(first)
        .unwrap()
        .iter()
        .collect();
    list.iter()
        .map(|&d| app.world().get::<Name>(d).unwrap().to_string())
        .collect()
}

// spec: SFX-102, SFX-103, SFX-283
#[test]
fn emitters_added_renamed_removed_and_moved_reach_the_running_effect_and_its_meshes() {
    use bevy_simple_effects::EmitterMeshes;
    let mut app = editor_app(EditorConfig {
        effect: Some(thruster_flame::NAME.into()),
        ..EditorConfig::default()
    });
    let first = copy0(&mut app);
    app.world_mut()
        .entity_mut(first)
        .insert(EmitterMeshes::one("glow", Handle::default()));
    let meshes = |app: &App| -> Vec<String> {
        app.world()
            .get::<EmitterMeshes>(first)
            .unwrap()
            .0
            .keys()
            .cloned()
            .collect()
    };
    send(
        &mut app,
        A::AddEmitter {
            name: "glow_2".into(),
            template: Some("glow".into()),
            at: None,
        },
    );
    assert_eq!(meshes(&app), ["glow", "glow_2"]);
    assert_eq!(
        draw_names(&mut app),
        [
            "thruster_flame/core",
            "thruster_flame/glow",
            "thruster_flame/haze",
            "thruster_flame/glow_2"
        ]
    );
    send(
        &mut app,
        A::RenameEmitter {
            from: "glow".into(),
            to: "halo".into(),
        },
    );
    assert_eq!(meshes(&app), ["glow_2", "halo"]);
    assert_eq!(
        draw_names(&mut app),
        [
            "thruster_flame/core",
            "thruster_flame/halo",
            "thruster_flame/haze",
            "thruster_flame/glow_2"
        ]
    );
    send(
        &mut app,
        A::MoveEmitter {
            name: "glow_2".into(),
            to: 0,
        },
    );
    assert_eq!(draw_names(&mut app)[0], "thruster_flame/glow_2");
    send(&mut app, A::RemoveEmitter("glow_2".into()));
    assert_eq!(meshes(&app), ["halo"]);
    assert_eq!(
        draw_names(&mut app),
        [
            "thruster_flame/core",
            "thruster_flame/halo",
            "thruster_flame/haze"
        ]
    );
    // Every copy runs the registry's definition.
    let registry = app.world().resource::<EffectRegistry>();
    let names: Vec<String> = registry
        .get(thruster_flame::NAME)
        .unwrap()
        .emitters
        .iter()
        .map(|e| e.name.clone())
        .collect();
    assert_eq!(names, ["core", "halo", "haze"]);
    // Solo: the other emitters' draws are hidden, their particles gone.
    send(&mut app, A::SoloEmitter("halo".into()));
    app.update();
    let mut q = app
        .world_mut()
        .query::<(&bevy_simple_effects::EmitterDraw, &Visibility)>();
    let shown: Vec<(usize, bool, u32)> = q
        .iter(app.world())
        .map(|(d, v)| (d.emitter, *v != Visibility::Hidden, d.live))
        .collect();
    assert!(
        shown
            .iter()
            .any(|(e, on, live)| *e == 0 && !*on && *live == 0),
        "{shown:?}"
    );
    // SFX-283: the solo's own draw is drawn while it has particles (it sleeps while it has none:
    // the app's real clock may not have emitted one yet).
    assert!(
        shown
            .iter()
            .any(|(e, on, live)| *e == 1 && *on == (*live > 0)),
        "{shown:?}"
    );
    let mut q = app.world_mut().query::<&bevy_simple_effects::EffectState>();
    let state = q.iter(app.world()).next().unwrap();
    let on: Vec<bool> = state
        .0
        .running()
        .emitters
        .iter()
        .map(|e| e.enabled)
        .collect();
    assert_eq!(on, [false, true, false]);
    assert!(
        shown
            .iter()
            .any(|(e, on, live)| *e == 2 && !*on && *live == 0),
        "{shown:?}"
    );
}

// spec: SFX-104
#[test]
fn a_renamed_effect_moves_in_the_registry_and_on_the_copies() {
    let mut app = editor_app(EditorConfig {
        effect: Some(thruster_flame::NAME.into()),
        ..EditorConfig::default()
    });
    send(&mut app, A::SetCopies(2));
    send(
        &mut app,
        A::SetText {
            path: "effect.name".into(),
            text: "flame".into(),
        },
    );
    let registry = app.world().resource::<EffectRegistry>();
    assert!(registry.get("flame").is_some());
    assert!(registry.get(thruster_flame::NAME).is_none());
    assert!(copies(&mut app).iter().all(|(_, n, _)| n == "flame"));
    let mut q = app.world_mut().query::<&EffectState>();
    assert!(q.iter(app.world()).all(|s| s.0.def().name == "flame"));
    send(&mut app, A::Undo);
    assert!(
        copies(&mut app)
            .iter()
            .all(|(_, n, _)| n == thruster_flame::NAME)
    );
    let registry = app.world().resource::<EffectRegistry>();
    assert!(registry.get("flame").is_none() && registry.get(thruster_flame::NAME).is_some());
    // A new effect is registered and shown.
    send(&mut app, A::NewEffect("puff".into()));
    assert!(
        app.world()
            .resource::<EffectRegistry>()
            .get("puff")
            .is_some()
    );
    assert!(copies(&mut app).iter().all(|(_, n, _)| n == "puff"));
}

// spec: SFX-288
#[test]
fn a_draft_is_applied_before_a_files_change_and_an_agents_action() {
    use simple_effects_editor::Source;
    use simple_effects_editor::ui::UiScratch;
    let mut app = editor_app(EditorConfig {
        effect: Some(thruster_flame::NAME.into()),
        ..EditorConfig::default()
    });
    app.init_resource::<UiScratch>();
    let depth = app.world().resource::<Model>().0.undo_depth();
    let typed = |app: &mut App, text: &str| {
        app.world_mut().resource_mut::<UiScratch>().drafts().field(
            "effect.provenance",
            true,
            text.into(),
            "",
            |text| A::SetText {
                path: "effect.provenance".into(),
                text,
            },
        );
    };
    // Before an agent's action: the draft first, its own undo step.
    typed(&mut app, "first");
    app.world_mut().resource_mut::<Actions>().send_from(
        A::SetParam {
            path: "core.speed_jitter".into(),
            value: 0.4,
        },
        Source::Agent,
    );
    app.update();
    let s = &app.world().resource::<Model>().0;
    assert_eq!(s.working.provenance, "first");
    assert_eq!(s.working.emitters[0].speed_jitter, 0.4);
    assert_eq!(s.undo_depth(), depth + 2);
    send(&mut app, A::Undo);
    let s = &app.world().resource::<Model>().0;
    assert_eq!(s.working.provenance, "first", "undo takes the agent's edit");
    // The user's own actions do not send it: only the field does.
    typed(&mut app, "second");
    send(&mut app, A::SetCopies(2));
    assert_eq!(
        app.world().resource::<Model>().0.working.provenance,
        "first"
    );
    // Before a file's change.
    let def = app.world().resource::<Model>().0.working.clone();
    app.world_mut().resource_mut::<Actions>().send_from(
        A::FileFailed {
            path: "elsewhere.effect.ron".into(),
            error: "unreadable".into(),
        },
        Source::File,
    );
    app.update();
    let s = &app.world().resource::<Model>().0;
    assert_eq!(s.working.provenance, "second");
    assert_eq!(s.working.name, def.name);
    assert!(
        app.world_mut()
            .resource_mut::<UiScratch>()
            .drafts()
            .is_empty()
    );
}

// spec: SFX-108
#[test]
fn the_camera_is_placed_and_read() {
    use simple_effects_editor::Orbit;
    use simple_effects_editor::model::CameraPlace;
    let mut app = editor_app(EditorConfig::default());
    send(
        &mut app,
        A::SetCamera(CameraPlace {
            position: Some([6.0, 2.0, -1.0]),
            look_at: Some([0.0, 0.0, -2.0]),
            fov: Some(35.0),
        }),
    );
    let orbit = app.world().resource::<Orbit>();
    assert!((orbit.position() - Vec3::new(6.0, 2.0, -1.0)).length() < 1e-4);
    assert_eq!(orbit.target, Vec3::new(0.0, 0.0, -2.0));
    let mut q = app
        .world_mut()
        .query_filtered::<(&Transform, &Projection), With<MainCamera>>();
    let (t, p) = q.single(app.world()).unwrap();
    assert!((t.translation - Vec3::new(6.0, 2.0, -1.0)).length() < 1e-4);
    assert!((t.forward().as_vec3() - Vec3::new(-6.0, -2.0, -1.0).normalize()).length() < 1e-4);
    let Projection::Perspective(p) = p else {
        panic!("{p:?}")
    };
    assert!((p.fov - 35f32.to_radians()).abs() < 1e-6);
    // Only the target: the camera keeps its place and turns.
    send(
        &mut app,
        A::SetCamera(CameraPlace {
            look_at: Some([0.0, 0.0, 0.0]),
            ..CameraPlace::default()
        }),
    );
    let orbit = app.world().resource::<Orbit>();
    assert!((orbit.position() - Vec3::new(6.0, 2.0, -1.0)).length() < 1e-4);
    assert_eq!(orbit.target, Vec3::ZERO);
}

// spec: SFX-140
#[test]
fn a_seek_shows_the_effect_as_played_from_its_start_and_pauses() {
    use bevy_simple_effects::EffectInputs;
    use bevy_simple_effects::simple_effects::{EffectInstance, glam::Affine3A};
    use simple_effects_editor::scene::{SEEK_STEP, node_pose};
    let mut app = editor_app(EditorConfig {
        effect: Some(thruster_flame::NAME.into()),
        ..EditorConfig::default()
    });
    let replay = |app: &mut App, steps: u32| {
        let first = copy0(app);
        let st = app.world().get::<EffectState>(first).unwrap();
        let inputs = app.world().get::<EffectInputs>(first).unwrap().to_core();
        let mut fx = EffectInstance::new(st.0.def().clone(), st.0.seed());
        let motion = app.world().resource::<Model>().0.motion;
        // SFX-280: played where the node stands.
        let height = node_height(&app.world().resource::<Model>().0);
        for k in 1..=steps {
            let a = node_pose(motion, k as f32 * SEEK_STEP, 0, 1, height).compute_affine();
            fx.update(
                SEEK_STEP,
                &inputs,
                Affine3A::from_cols_array(&a.to_cols_array()),
            );
        }
        (st.0.clone(), fx)
    };
    for (seconds, steps) in [(1.0, 60), (0.25, 15), (2.0, 120)] {
        send(&mut app, A::Seek(seconds));
        assert!(app.world().resource::<Model>().0.paused, "paused there");
        let (shown, want) = replay(&mut app, steps);
        assert_eq!(
            shown.age().to_bits(),
            want.age().to_bits(),
            "at {seconds} s"
        );
        // By bits: a seed's bits can be a NaN pattern, which never equals itself.
        let bits = |fx: &EffectInstance| -> Vec<Vec<u32>> {
            fx.batches()
                .iter()
                .map(|b| b.data.iter().map(|x| x.to_bits()).collect())
                .collect()
        };
        assert_eq!(bits(&shown), bits(&want), "at {seconds} s");
    }
}

// spec: SFX-230
#[test]
fn a_prewarm_shows_at_the_next_start_and_the_editors_time_leaves_it_out() {
    use bevy_simple_effects::EffectInputs;
    use bevy_simple_effects::simple_effects::{EffectInstance, glam::Affine3A};
    use simple_effects_editor::scene::{SEEK_STEP, node_pose};
    let mut app = editor_app(EditorConfig {
        effect: Some(thruster_flame::NAME.into()),
        ..EditorConfig::default()
    });
    let state = |app: &mut App| {
        let first = copy0(app);
        app.world().get::<EffectState>(first).unwrap().0.clone()
    };
    // Setting it: the registry's and the running definition have it; the instance keeps its
    // particles and its time (SFX-026), nothing is prewarmed now.
    let before = state(&mut app);
    send(
        &mut app,
        A::SetParam {
            path: "effect.prewarm".into(),
            value: 1.0,
        },
    );
    let registry = app.world().resource::<EffectRegistry>();
    assert_eq!(registry.get(thruster_flame::NAME).unwrap().prewarm, 1.0);
    let now = state(&mut app);
    assert_eq!(now.def().prewarm, 1.0);
    assert_eq!(now.age().to_bits(), now.elapsed().to_bits());
    assert!(now.age() - before.age() < 0.5, "it went on, not prewarmed");
    // A restart: a fresh instance, a second old at its first frame.
    send(&mut app, A::Restart);
    let fresh = state(&mut app);
    assert!(
        (fresh.age() - fresh.elapsed() - 1.0).abs() < 1e-4,
        "{} {}",
        fresh.age(),
        fresh.elapsed()
    );
    assert!(fresh.elapsed() < 0.5 && fresh.live() > 0);
    // A seek: the prewarmed effect so long after its start, bit for bit a fresh instance
    // played that long (its first step plays the prewarm); the editor's time is the seek's.
    for (seconds, steps) in [(0.5, 30u32), (0.0, 0)] {
        send(&mut app, A::Seek(seconds));
        let shown = state(&mut app);
        let first = copy0(&mut app);
        let inputs = app.world().get::<EffectInputs>(first).unwrap().to_core();
        let motion = app.world().resource::<Model>().0.motion;
        // SFX-280: played where the node stands.
        let height = node_height(&app.world().resource::<Model>().0);
        let mut want = EffectInstance::new(shown.def().clone(), shown.seed());
        for k in 1..=steps {
            let a = node_pose(motion, k as f32 * SEEK_STEP, 0, 1, height).compute_affine();
            want.update(
                SEEK_STEP,
                &inputs,
                Affine3A::from_cols_array(&a.to_cols_array()),
            );
        }
        if steps > 0 {
            let bits = |fx: &EffectInstance| -> Vec<Vec<u32>> {
                fx.batches()
                    .iter()
                    .map(|b| b.data.iter().map(|x| x.to_bits()).collect())
                    .collect()
            };
            assert_eq!(bits(&shown), bits(&want), "at {seconds} s");
            assert_eq!(shown.age().to_bits(), want.age().to_bits());
        }
        assert!(
            (shown.elapsed() - seconds).abs() < 1e-4,
            "{}",
            shown.elapsed()
        );
        assert!(
            (shown.age() - seconds - 1.0).abs() < 1e-4,
            "{} at {seconds} s",
            shown.age()
        );
        assert!(shown.live() > 0, "full at {seconds} s");
    }
    // The panels' two times: the age its curves read, and the editor's time.
    send(&mut app, A::Seek(0.5));
    let shown = state(&mut app);
    let (age, elapsed) = simple_effects_editor::ui::view_times(&shown);
    assert!(
        (age - 1.5).abs() < 1e-4 && (elapsed - 0.5).abs() < 1e-4,
        "{age} {elapsed}"
    );
    // The motion path's clock follows the editor's time: a second on is a second on.
    let path = |app: &App| {
        app.world().resource::<Time<Virtual>>().elapsed_secs()
            + app
                .world()
                .resource::<simple_effects_editor::scene::MotionClock>()
                .0
    };
    let at = path(&app);
    send(&mut app, A::Seek(1.5));
    assert!((path(&app) - at - 1.0).abs() < 1e-3, "{}", path(&app) - at);
    // A seek to the start shows the prewarmed first frame in the frame it is made, not an
    // instance that has not started.
    app.world_mut().resource_mut::<Actions>().send(A::Seek(0.0));
    let mut sought = false;
    for _ in 0..2 {
        app.update();
        let now = state(&mut app);
        if now.elapsed() == 0.0 {
            sought = true;
            assert!(now.live() > 0, "the start is shown at once");
            assert!((now.age() - 1.0).abs() < 1e-4, "{}", now.age());
        }
    }
    assert!(sought);
    // Undo: the definition without it; the next start is empty again.
    send(&mut app, A::Undo);
    send(&mut app, A::Restart);
    let plain = state(&mut app);
    assert_eq!(plain.def().prewarm, 0.0);
    assert_eq!(plain.age().to_bits(), plain.elapsed().to_bits());
}

// spec: SFX-240, SFX-236, SFX-280
#[test]
fn preview_targets_reach_every_copy_and_a_seek_plays_with_them() {
    use bevy_simple_effects::simple_effects::{EffectInstance, FollowPoint, glam::Affine3A};
    use bevy_simple_effects::{EffectInputs, EffectTarget, EffectTargets};
    use simple_effects_editor::scene::{SEEK_STEP, node_pose};
    let mut app = editor_app(EditorConfig {
        effect: Some(thruster_flame::NAME.into()),
        ..EditorConfig::default()
    });
    let first = copy0(&mut app);
    assert_eq!(
        app.world().get::<EffectTargets>(first),
        Some(&EffectTargets::default()),
        "none by default"
    );
    // The follow is a parameter like any other: the flame's core is born at target 1.
    send(
        &mut app,
        A::SetParam {
            path: "core.offset.follow".into(),
            value: 2.0,
        },
    );
    let def = app
        .world()
        .get::<EffectState>(first)
        .unwrap()
        .0
        .def()
        .clone();
    assert_eq!(def.emitters[0].follow.len(), 1);
    assert_eq!(
        (
            def.emitters[0].follow[0].point,
            def.emitters[0].follow[0].target
        ),
        (FollowPoint::Offset, 1)
    );
    // The preview point: on every copy, also the ones made later, and in their instances.
    let point = Vec3::new(1.5, 2.0, -0.5);
    send(
        &mut app,
        A::SetTarget {
            k: 1,
            point: Some(point.to_array()),
        },
    );
    send(&mut app, A::SetCopies(3));
    app.update();
    // SFX-280: the point is given relative to the lifted origin's height.
    let height = node_height(&app.world().resource::<Model>().0);
    let up = Vec3::Y * height;
    assert!(height > 0.0, "the flame's nozzle is in the air");
    let want = EffectTargets::default().with(1, EffectTarget::Point(point + up));
    let mut q = app
        .world_mut()
        .query_filtered::<(&EffectTargets, &EffectState), With<EffectCopy>>();
    let all: Vec<_> = q.iter(app.world()).collect();
    assert_eq!(all.len(), 3);
    for (targets, state) in all {
        assert_eq!(*targets, want);
        assert_eq!(state.0.targets()[1], Some(point + up));
    }
    send(&mut app, A::SetCopies(1));
    // The registered definition holds the follow, never the point.
    let registry = app.world().resource::<EffectRegistry>();
    assert_eq!(
        registry.get(thruster_flame::NAME).unwrap().emitters[0]
            .follow
            .len(),
        1
    );
    // A seek plays a fresh instance with the targets: the fresh one played as long with them,
    // and not the one played without.
    send(&mut app, A::Seek(0.5));
    let first = copy0(&mut app);
    let shown = app.world().get::<EffectState>(first).unwrap().0.clone();
    let inputs = app.world().get::<EffectInputs>(first).unwrap().to_core();
    let motion = app.world().resource::<Model>().0.motion;
    let replay = |targets: bool| {
        let mut fx = EffectInstance::new(shown.def().clone(), shown.seed());
        if targets {
            fx.set_targets([None, Some(point + up), None, None]);
        }
        for k in 1..=30 {
            let a = node_pose(motion, k as f32 * SEEK_STEP, 0, 1, height).compute_affine();
            fx.update(
                SEEK_STEP,
                &inputs,
                Affine3A::from_cols_array(&a.to_cols_array()),
            );
        }
        fx
    };
    let bits = |fx: &EffectInstance| -> Vec<Vec<u32>> {
        fx.batches()
            .iter()
            .map(|b| b.data.iter().map(|x| x.to_bits()).collect())
            .collect()
    };
    assert_eq!(bits(&shown), bits(&replay(true)));
    assert_ne!(bits(&shown), bits(&replay(false)));
    assert!(shown.live() > 0);
    // Another point is another timeline: the seek shows the effect with the new one.
    let moved = Vec3::new(-2.0, 1.0, 0.0);
    send(
        &mut app,
        A::SetTarget {
            k: 1,
            point: Some(moved.to_array()),
        },
    );
    send(&mut app, A::Seek(0.5));
    let first = copy0(&mut app);
    let shown = app.world().get::<EffectState>(first).unwrap().0.clone();
    assert_eq!(shown.targets()[1], Some(moved + up));
    assert_ne!(bits(&shown), bits(&replay(true)));
    // A refused target changes nothing.
    send(
        &mut app,
        A::SetTarget {
            k: 9,
            point: Some([0.0; 3]),
        },
    );
    assert!(app.world().resource::<Model>().0.refused.is_some());
    let first = copy0(&mut app);
    assert_eq!(
        *app.world().get::<EffectTargets>(first).unwrap(),
        EffectTargets::default().with(1, EffectTarget::Point(moved + up))
    );
    // Off again.
    send(&mut app, A::SetTarget { k: 1, point: None });
    let first = copy0(&mut app);
    assert_eq!(
        *app.world().get::<EffectTargets>(first).unwrap(),
        EffectTargets::default()
    );
}

// spec: SFX-277
#[test]
fn copies_run_their_variants_and_variance_off_runs_the_centre() {
    use bevy_simple_effects::EffectControls;
    use bevy_simple_effects::simple_effects::{ControlValues, EffectInstance, quick};
    let mut app = editor_app(EditorConfig {
        effect: Some(thruster_flame::NAME.into()),
        ..EditorConfig::default()
    });
    // A spread on the plume's length and the flame's hue, set as parameters.
    for (path, value) in [
        ("control.length.vary", 0.5),
        ("control.color.vary.hue", 40.0),
    ] {
        send(
            &mut app,
            A::SetParam {
                path: path.into(),
                value,
            },
        );
    }
    send(&mut app, A::SetCopies(6));
    app.update();
    let seed = app.world().resource::<Model>().0.seed;
    let runs = |app: &mut App| {
        let mut q = app
            .world_mut()
            .query::<(&EffectCopy, &ParticleEffect, &EffectState, &EffectControls)>();
        let mut v: Vec<_> = q
            .iter(app.world())
            .map(|(c, p, s, k)| {
                (
                    c.0,
                    p.seed,
                    s.0.variant(),
                    s.0.running().clone(),
                    s.0.def().clone(),
                    k.exact,
                )
            })
            .collect();
        v.sort_by_key(|r| r.0);
        v
    };
    // Each copy its seed's variant, as the core runs it.
    let all = runs(&mut app);
    assert_eq!(all.len(), 6);
    let mut variants = std::collections::BTreeSet::new();
    for (i, s, v, run, def, exact) in &all {
        assert_eq!(*s, seed + u64::from(*i));
        assert!(!exact);
        let alone = EffectInstance::new(def.clone(), *s);
        assert_eq!(*v, alone.variant());
        assert_eq!(**run, **alone.running(), "copy {i}");
        assert_eq!(*v, quick::variant(def, *s, &ControlValues::new()));
        variants.insert(v.unwrap());
    }
    assert!(variants.len() > 1, "six copies, one look: {variants:?}");
    // Variance off: every copy the authored centre, exactly, off the undo stack.
    let undo = app.world().resource::<Model>().0.undo_depth();
    send(&mut app, A::SetVariance(false));
    for (i, _, v, run, def, exact) in runs(&mut app) {
        assert!(exact, "copy {i}");
        assert_eq!(v, None);
        assert_eq!(*run, *quick::running(&def, &ControlValues::new()).0);
    }
    assert_eq!(app.world().resource::<Model>().0.undo_depth(), undo);
    // New copies are made exact too; on again, their variants back.
    send(&mut app, A::SetCopies(8));
    assert!(runs(&mut app).iter().all(|r| r.5 && r.2.is_none()));
    send(&mut app, A::SetVariance(true));
    assert!(runs(&mut app).iter().all(|r| !r.5 && r.2.is_some()));
    // The next seed: every copy one seed on.
    send(&mut app, A::NextSeed);
    for (i, s, v, _, def, _) in runs(&mut app) {
        assert_eq!(s, seed + 1 + u64::from(i));
        assert_eq!(v, quick::variant(&def, s, &ControlValues::new()));
    }
}

// spec: SFX-280
#[test]
fn the_copies_stand_at_the_node_height_and_the_camera_moves_with_them() {
    use simple_effects_editor::Orbit;
    use simple_effects_editor::config::{Motion, SceneView};
    use simple_effects_editor::model::{CameraPlace, PBR_FLOOR};
    let mut app = editor_app(EditorConfig {
        effect: Some(thruster_flame::NAME.into()),
        ..EditorConfig::default()
    });
    let heights = |app: &mut App| -> Vec<f32> {
        let mut q = app.world_mut().query::<(&EffectCopy, &GlobalTransform)>();
        let mut v: Vec<_> = q
            .iter(app.world())
            .map(|(c, t)| (c.0, t.translation().y))
            .collect();
        v.sort_by_key(|r| r.0);
        v.into_iter().map(|r| r.1).collect()
    };
    let target = |app: &App| app.world().resource::<Orbit>().target;
    // The flame's nozzle 1.2 over the wire scene's grid; the camera framing it there from
    // the start.
    assert_eq!(app.world().resource::<Model>().0.scene, SceneView::Wire);
    assert_eq!(heights(&mut app), [1.2]);
    assert_eq!(target(&app), Vec3::new(-3.2, 1.2, 0.0));
    let distance = app.world().resource::<Orbit>().distance;
    // The PBR scene's floor is 1.2 lower: the nozzle stands where it stood before SE31.
    send(&mut app, A::SetScene(SceneView::Pbr));
    assert_eq!(heights(&mut app), [1.2 + PBR_FLOOR]);
    assert!((target(&app).y - (1.2 + PBR_FLOOR)).abs() < 1e-6);
    assert_eq!(
        app.world().resource::<Orbit>().distance,
        distance,
        "only moved"
    );
    // The view's lift: every copy, on the grid and on its path, at the new height.
    send(&mut app, A::SetLift(Some(2.0)));
    send(&mut app, A::SetCopies(4));
    send(&mut app, A::SetMotion(Motion::Circle));
    let want = 2.0 + PBR_FLOOR;
    let all = heights(&mut app);
    assert_eq!(all.len(), 4);
    assert!(all.iter().all(|y| (y - want).abs() < 1e-5), "{all:?}");
    assert!((target(&app).y - want).abs() < 1e-5);
    // A camera placed stays where it was placed; the next change of height moves it with it.
    send(
        &mut app,
        A::SetCamera(CameraPlace {
            position: Some([4.0, 3.0, 5.0]),
            look_at: Some([0.0, 1.0, 0.0]),
            fov: None,
        }),
    );
    assert_eq!(target(&app), Vec3::new(0.0, 1.0, 0.0));
    send(&mut app, A::SetLift(Some(3.0)));
    assert!((target(&app) - Vec3::new(0.0, 2.0, 0.0)).length() < 1e-5);
    let position = app.world().resource::<Orbit>().position();
    assert!(
        (position - Vec3::new(4.0, 4.0, 5.0)).length() < 1e-4,
        "{position}"
    );
    // The effect's own height again: back down with it.
    send(&mut app, A::SetLift(None));
    send(&mut app, A::SetMotion(Motion::Still));
    send(&mut app, A::SetCopies(1));
    assert!((heights(&mut app)[0] - (1.2 + PBR_FLOOR)).abs() < 1e-5);
    // From 3 − 1.2 down to 1.2 − 1.2: the placed camera's target 1.8 lower again.
    assert!((target(&app).y - 0.2).abs() < 1e-5, "{}", target(&app));
}

// spec: SFX-318
#[test]
fn the_camera_starts_where_the_flags_place_it_after_what_the_start_changes() {
    use simple_effects_editor::Orbit;
    use simple_effects_editor::model::CameraPlace;
    let target = |app: &App| app.world().resource::<Orbit>().target;
    let fov = |app: &mut App| {
        let mut q = app
            .world_mut()
            .query_filtered::<&Projection, With<MainCamera>>();
        match q.single(app.world()).unwrap() {
            Projection::Perspective(p) => p.fov.to_degrees(),
            p => panic!("{p:?}"),
        }
    };
    // The start raises the node (the flame's preview height edited from 1.2 to 3): the camera,
    // placed last, is where the flags put it all the same.
    let mut app = editor_app(EditorConfig {
        effect: Some(thruster_flame::NAME.into()),
        set: vec![("effect.preview_height".into(), 3.0)],
        camera: CameraPlace {
            position: Some([5.0, 4.0, 6.0]),
            look_at: Some([0.0, 1.0, 0.0]),
            fov: Some(30.0),
        },
        ..EditorConfig::default()
    });
    assert_eq!(
        app.world().resource::<Model>().0.working.preview_height,
        3.0
    );
    assert_eq!(target(&app), Vec3::new(0.0, 1.0, 0.0));
    let position = app.world().resource::<Orbit>().position();
    assert!(
        (position - Vec3::new(5.0, 4.0, 6.0)).length() < 1e-4,
        "{position}"
    );
    assert!((fov(&mut app) - 30.0).abs() < 1e-4);
    let mut q = app
        .world_mut()
        .query_filtered::<&Transform, With<MainCamera>>();
    let t = q.single(app.world()).unwrap();
    assert!((t.translation - Vec3::new(5.0, 4.0, 6.0)).length() < 1e-4);
    // From there it moves with the node's height, as a placed camera does (SFX-280).
    send(&mut app, A::SetLift(Some(4.0)));
    assert!((target(&app) - Vec3::new(0.0, 2.0, 0.0)).length() < 1e-5);
    // One flag alone: the field of view; the orbit starts as it does without flags.
    let plain = editor_app(EditorConfig {
        effect: Some(thruster_flame::NAME.into()),
        ..EditorConfig::default()
    });
    let mut app = editor_app(EditorConfig {
        effect: Some(thruster_flame::NAME.into()),
        camera: CameraPlace {
            fov: Some(60.0),
            ..CameraPlace::default()
        },
        ..EditorConfig::default()
    });
    assert!((fov(&mut app) - 60.0).abs() < 1e-4);
    let (a, b) = (
        app.world().resource::<Orbit>(),
        plain.world().resource::<Orbit>(),
    );
    assert_eq!(
        (a.target, a.distance, a.yaw, a.pitch),
        (b.target, b.distance, b.yaw, b.pitch)
    );
}

// spec: SFX-318, SFX-108
#[test]
fn one_camera_flag_alone_keeps_the_other_and_one_at_the_others_place_places_nothing() {
    use simple_effects_editor::Orbit;
    use simple_effects_editor::config::SceneView;
    use simple_effects_editor::model::CameraPlace;
    use simple_effects_editor::scene::camera_view;
    let start = |camera: CameraPlace, scene: SceneView, load: Vec<std::path::PathBuf>| {
        editor_app(EditorConfig {
            effect: Some(thruster_flame::NAME.into()),
            scene,
            load,
            camera,
            ..EditorConfig::default()
        })
    };
    let orbit = |app: &App| {
        let o = app.world().resource::<Orbit>();
        (o.target, o.distance, o.yaw, o.pitch)
    };
    let plain = start(CameraPlace::default(), SceneView::Pbr, vec![]);
    let (target, ..) = orbit(&plain);
    let from = plain.world().resource::<Orbit>().position();
    // `--camera` alone in the PBR scene: there, still looking at the start's target.
    let mut app = start(
        CameraPlace {
            position: Some([2.0, 0.5, 3.0]),
            ..CameraPlace::default()
        },
        SceneView::Pbr,
        vec![],
    );
    assert_eq!(orbit(&app).0, target);
    let mut q = app
        .world_mut()
        .query_filtered::<&Projection, With<MainCamera>>();
    let view = camera_view(app.world().resource::<Orbit>(), q.single(app.world()).ok());
    assert!((view.position - Vec3::new(2.0, 0.5, 3.0)).length() < 1e-4);
    assert_eq!(view.look_at, target, "what `ctl camera` reads");
    // `--look-at` alone: from where the camera starts, turned to the point.
    let app = start(
        CameraPlace {
            look_at: Some([1.0, 0.0, -1.0]),
            ..CameraPlace::default()
        },
        SceneView::Pbr,
        vec![],
    );
    assert_eq!(orbit(&app).0, Vec3::new(1.0, 0.0, -1.0));
    let at = app.world().resource::<Orbit>().position();
    assert!((at - from).length() < 1e-4, "{at} {from}");
    // One at the other's place: nothing placed, the camera as it starts.
    for camera in [
        CameraPlace {
            position: Some(target.to_array()),
            ..CameraPlace::default()
        },
        CameraPlace {
            look_at: Some(from.to_array()),
            ..CameraPlace::default()
        },
    ] {
        let app = start(camera, SceneView::Pbr, vec![]);
        assert_eq!(orbit(&app), orbit(&plain), "{camera:?}");
    }
    // After a load that raises the node (a preview height of 3): where the flags put it.
    let dir = std::env::temp_dir().join(format!("se_editor_camera_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut def = thruster_flame::def();
    def.name = "flame_high".into();
    def.preview_height = 3.0;
    let (ron, _) = simple_effects_editor::model::render_export(&def).unwrap();
    let file = dir.join("flame_high.ron");
    std::fs::write(&file, ron).unwrap();
    let app = start(
        CameraPlace {
            position: Some([4.0, 2.0, 4.0]),
            look_at: Some([0.0, 0.5, 0.0]),
            fov: None,
        },
        SceneView::Wire,
        vec![file],
    );
    assert_eq!(app.world().resource::<Model>().0.working.name, "flame_high");
    assert_eq!(orbit(&app).0, Vec3::new(0.0, 0.5, 0.0));
    let at = app.world().resource::<Orbit>().position();
    assert!((at - Vec3::new(4.0, 2.0, 4.0)).length() < 1e-4, "{at}");
    let _ = std::fs::remove_dir_all(&dir);
}

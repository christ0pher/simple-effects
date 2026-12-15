//! The shell's scene: the camera with its render settings, the effect and its copies, the
//! wire and lit views, the keys (as actions) and the orbit, and [`EffectsShell`], which
//! performs the core's scene effects.

use crate::config::{Aa, ProbeConfig, RenderConfig, SceneView, TONEMAPS};
use crate::control::protocol::CameraView;
use crate::fps::FrameLimiter;
use crate::model::{EditorAction as A, EditorState, Effect, MeshKey};
use crate::{Actions, EguiFocus, Model, OffscreenTarget, Orbit};
use bevy::anti_alias::fxaa::Fxaa;
use bevy::anti_alias::smaa::Smaa;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{Exposure, Hdr, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::ecs::system::SystemParam;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::light::{EnvironmentMapLight, Skybox};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter};
use bevy::prelude::*;
use bevy_simple_effects::simple_effects::{Inputs, MAX_TARGETS, Timeline};
use bevy_simple_effects::{
    EffectControls, EffectInputs, EffectLightSettings, EffectLights, EffectProbeCamera,
    EffectReflectionProbe, EffectState, EffectTarget, EffectTargets, EmitterMeshes, ParticleEffect,
    ProbeAnchor,
};
use std::f32::consts::FRAC_PI_2;

#[derive(Component)]
pub struct MainCamera;

/// SFX-161: the windows draw on a camera of their own (a windowed editor's), so the main camera's
/// viewport can be what the panels leave free.
#[derive(Resource, Default)]
pub struct EguiCamera;

/// An effect instance the editor shows: `0` the one it edits, others the stress copies.
#[derive(Component, Debug, Clone, Copy)]
pub struct EffectCopy(pub u32);

/// The copies' entities by copy number, kept as the shell spawns and despawns them, so several
/// copy and rebuild effects in one frame (whose commands are not applied yet) agree.
#[derive(Resource, Debug, Default)]
pub struct Copies(pub Vec<Entity>);

/// Seconds added to virtual time on the emitter's path; a seek moves it so the path is where
/// it was at the moment shown (SFX-140).
#[derive(Resource, Debug, Default)]
pub struct MotionClock(pub f32);

/// The fixed step a seek plays at (SFX-140).
pub const SEEK_STEP: f32 = 1.0 / 60.0;
/// Steps between a seek timeline's snapshots, and the most snapshots it keeps.
pub const SEEK_SNAPSHOT_EVERY: u32 = 30;
pub const SEEK_SNAPSHOTS: usize = 240;

/// A seek the core asked for this frame (SFX-140), performed by [`perform_seek`] after the
/// effects' update, so the frame's own time step does not move the moment shown.
#[derive(Resource, Debug, Default)]
pub struct PendingSeek(pub Option<f32>);

/// A copy's seek timeline (SFX-140), made again when what it plays changes.
#[derive(Component)]
pub struct Scrub {
    key: ScrubKey,
    timeline: Timeline,
}

/// What a copy's timeline plays: its definition (by identity), seed, inputs, the path and the
/// moment it started on the path, and the copy's place among how many.
#[derive(Debug, Clone, PartialEq)]
struct ScrubKey {
    def: usize,
    seed: u64,
    inputs: Inputs,
    /// The instance's target points, as bits (SFX-240).
    targets: [Option<[u32; 3]>; MAX_TARGETS],
    /// Its values, `exact` with them (SFX-277).
    controls: bevy_simple_effects::simple_effects::ControlValues,
    motion: crate::Motion,
    start: u32,
    copy: u32,
    copies: u32,
    /// The node's height, as bits (SFX-280).
    height: u32,
}

/// Part of the lit scene (shown in [`SceneView::Pbr`]).
#[derive(Component)]
pub struct PbrScene;

/// Part of the scene lit from one point (shown in [`SceneView::Point`], SFX-196).
#[derive(Component)]
pub struct PointScene;

/// Where the point-lit scene's one light is (SFX-196).
pub const POINT_LIGHT_AT: Vec3 = Vec3::new(3.0, 3.5, 2.0);

/// The point-lit scene's light, in lumens (SFX-196).
pub const POINT_LIGHT_LUMENS: f32 = 1.2e6;

/// The global ambient light's brightness while the point-lit scene is shown (SFX-196).
pub const POINT_AMBIENT: f32 = 2.0;

/// The app's own ambient light, as it was before the editor first scaled or dimmed it
/// (SFX-196, SFX-208).
#[derive(Resource, Debug, Clone, Default)]
pub struct AmbientBefore(pub Option<GlobalAmbientLight>);

/// The PBR scene's sun, in lux (SFX-208: `lamp` scales it).
pub const SUN_LUX: f32 = 1500.0;

/// The point-lit scene's lamp bulb (hidden while the lamp is off, SFX-208).
#[derive(Component)]
pub struct Bulb;

/// The point-lit scene's entities but its bulb (shown with the scene; the bulb with the lamp).
type PointSceneOnly = (With<PointScene>, Without<PbrScene>, Without<Bulb>);

/// The hull behind the nozzle, following copy 0.
#[derive(Component)]
pub struct Hull;

/// The lit scene's environment light.
#[derive(Resource)]
pub struct EnvLight(pub EnvironmentMapLight);

const COPY_SPACING: f32 = 3.0;

/// The PBR scene's hull's radius (its capsule's).
const HULL_RADIUS: f32 = 0.42;

/// The chrome sphere's place in the lit scene (the probe sits on it by default).
pub const SPHERE_AT: Vec3 = Vec3::new(-2.4, 0.0, -1.7);

/// The layer of what the reflection probe must not see: the hull around the nozzle (the probe's
/// cameras would sit inside it). The main camera sees it and layer 0.
pub const HIDDEN_FROM_PROBE: usize = 1;

/// The assets the lit scene needs (a rendering app).
type SceneAssets<'w> = (
    ResMut<'w, Assets<Mesh>>,
    ResMut<'w, Assets<StandardMaterial>>,
    ResMut<'w, Assets<Image>>,
);

pub fn setup(
    mut commands: Commands,
    model: Res<Model>,
    target: Option<Res<OffscreenTarget>>,
    egui_camera: Option<Res<EguiCamera>>,
    assets: Option<SceneAssets<'_>>,
) {
    let mut camera = commands.spawn((
        MainCamera,
        Camera3d::default(),
        Hdr,
        // Soft particles read it (SFX-124).
        bevy::core_pipeline::prepass::DepthPrepass,
        Transform::default(),
        RenderLayers::from_layers(&[0, HIDDEN_FROM_PROBE]),
    ));
    if let Some(target) = target {
        camera.insert(RenderTarget::Image(target.0.clone().into()));
    }
    if egui_camera.is_some() {
        // SFX-161: the panels' own camera: no world, drawn over the 3D view.
        commands.spawn((
            bevy_egui::PrimaryEguiContext,
            Camera2d,
            RenderLayers::none(),
            Camera {
                order: 10,
                output_mode: bevy::camera::CameraOutputMode::Write {
                    blend_state: Some(bevy::render::render_resource::BlendState::ALPHA_BLENDING),
                    clear_color: ClearColorConfig::None,
                },
                clear_color: ClearColorConfig::Custom(Color::NONE),
                ..default()
            },
        ));
    }
    let s = &model.0;
    let first = commands
        .spawn((
            EffectCopy(0),
            ParticleEffect::named(s.working.name.clone()).with_seed(s.seed),
            EffectInputs::intensity(s.intensity),
            EffectControls {
                exact: !s.variance,
                ..default()
            },
            EffectLightSettings::default(),
            // SFX-280: at the node's height from its first frame.
            Transform::from_xyz(0.0, crate::model::node_height(s), 0.0),
        ))
        .id();
    commands.insert_resource(Copies(vec![first]));
    // The lit scene (a rendering app only): metal that reflects the sky and the effect's
    // light.
    let Some((mut meshes, mut materials, mut images)) = assets else {
        return;
    };
    let env = EnvironmentMapLight {
        intensity: 900.0,
        ..EnvironmentMapLight::hemispherical_gradient(
            &mut images,
            Color::srgb(0.35, 0.45, 0.7),
            Color::srgb(0.25, 0.22, 0.2),
            Color::srgb(0.04, 0.04, 0.05),
        )
    };
    commands.insert_resource(EnvLight(env));
    let hidden = Visibility::Hidden;
    // SFX-207: each lit scene's floor is flat, or textured and uneven when a set is chosen
    // (`floor::show_floors` shows the one that applies).
    for scene in [SceneView::Pbr, SceneView::Point] {
        let y = crate::model::floor_height(scene);
        commands.spawn((
            crate::floor::Floor {
                scene,
                textured: true,
            },
            Mesh3d(Handle::default()),
            MeshMaterial3d::<StandardMaterial>(Handle::default()),
            Transform::from_xyz(0.0, y, 0.0),
            hidden,
        ));
    }
    commands.spawn((
        crate::floor::Floor {
            scene: SceneView::Pbr,
            textured: false,
        },
        Mesh3d(meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(200.0)))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.18, 0.19, 0.21),
            metallic: 0.9,
            perceptual_roughness: 0.18,
            ..default()
        })),
        Transform::from_xyz(0.0, crate::model::PBR_FLOOR, 0.0),
        hidden,
    ));
    commands.spawn((
        PbrScene,
        Mesh3d(meshes.add(Sphere::new(1.0).mesh().uv(64, 32))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.95, 0.95, 0.97),
            metallic: 1.0,
            perceptual_roughness: 0.06,
            ..default()
        })),
        Transform::from_translation(SPHERE_AT),
        hidden,
    ));
    commands.spawn((
        PbrScene,
        Hull,
        Mesh3d(
            meshes.add(
                Capsule3d::new(HULL_RADIUS, 2.4)
                    .mesh()
                    .longitudes(48)
                    .latitudes(24),
            ),
        ),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.62, 0.64, 0.68),
            metallic: 0.85,
            perceptual_roughness: 0.28,
            ..default()
        })),
        Transform::default(),
        hidden,
        RenderLayers::layer(HIDDEN_FROM_PROBE),
    ));
    commands.spawn((
        PbrScene,
        DirectionalLight {
            illuminance: SUN_LUX,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(4.0, 8.0, 3.0).looking_at(Vec3::ZERO, Vec3::Y),
        hidden,
    ));
    // SFX-196: the scene lit from one point: a matte floor and wall, one light and its bulb.
    let matte = materials.add(StandardMaterial {
        base_color: Color::srgb(0.42, 0.42, 0.44),
        metallic: 0.0,
        perceptual_roughness: 0.92,
        reflectance: 0.3,
        ..default()
    });
    commands.spawn((
        crate::floor::Floor {
            scene: SceneView::Point,
            textured: false,
        },
        Mesh3d(meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(30.0)))),
        MeshMaterial3d(matte.clone()),
        // At the effect's origin: a ground effect sits on it.
        Transform::from_xyz(0.0, 0.0, 0.0),
        hidden,
    ));
    commands.spawn((
        PointScene,
        Mesh3d(meshes.add(Plane3d::new(Vec3::Z, Vec2::new(30.0, 12.0)))),
        MeshMaterial3d(matte),
        Transform::from_xyz(0.0, 12.0, -6.0),
        hidden,
    ));
    commands.spawn((
        PointScene,
        PointLight {
            intensity: POINT_LIGHT_LUMENS,
            range: 40.0,
            radius: 0.06,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_translation(POINT_LIGHT_AT),
        hidden,
    ));
    commands.spawn((
        PointScene,
        Bulb,
        Mesh3d(meshes.add(Sphere::new(0.06).mesh().uv(16, 8))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            emissive: LinearRgba::rgb(40.0, 36.0, 30.0),
            unlit: true,
            ..default()
        })),
        bevy::light::NotShadowCaster,
        Transform::from_translation(POINT_LIGHT_AT),
        hidden,
    ));
}

/// The lit scene's sky in the probe's views (SFX-036): its cameras get the environment map as
/// a skybox and as their light, so the probe's cube holds the sky the metal reflects without it.
pub fn dress_probe_camera(
    add: On<Add<EffectProbeCamera>>,
    env: Option<Res<EnvLight>>,
    mut commands: Commands,
) {
    let Some(env) = env else {
        return;
    };
    commands.entity(add.entity).insert((
        Skybox {
            image: Some(env.0.specular_map.clone()),
            brightness: env.0.intensity,
            ..default()
        },
        env.0.clone(),
    ));
}

/// The keys as actions.
pub fn keys(
    input: Res<ButtonInput<KeyCode>>,
    focus: Res<EguiFocus>,
    model: Res<Model>,
    mut actions: ResMut<Actions>,
) {
    if focus.keyboard {
        return;
    }
    let s = &model.0;
    let ctrl = input.pressed(KeyCode::ControlLeft)
        || input.pressed(KeyCode::ControlRight)
        || input.pressed(KeyCode::SuperLeft)
        || input.pressed(KeyCode::SuperRight);
    let shift = input.pressed(KeyCode::ShiftLeft) || input.pressed(KeyCode::ShiftRight);
    let step = 0.1;
    let fps = crate::config::FpsCap::ALL;
    let next_fps = fps[(fps.iter().position(|f| *f == s.fps).unwrap_or(0) + 1) % fps.len()];
    let table: [(KeyCode, A); 29] = [
        (KeyCode::ArrowUp, A::SetIntensity(s.intensity + step)),
        (KeyCode::ArrowDown, A::SetIntensity(s.intensity - step)),
        (KeyCode::ArrowRight, A::SetLod(s.lod + step)),
        (KeyCode::ArrowLeft, A::SetLod(s.lod - step)),
        (KeyCode::BracketRight, A::SetTimeScale(s.time_scale * 2.0)),
        (KeyCode::BracketLeft, A::SetTimeScale(s.time_scale * 0.5)),
        (KeyCode::Space, A::TogglePause),
        (KeyCode::Period, A::Step),
        (KeyCode::KeyR, A::Restart),
        (KeyCode::KeyS, A::NextSeed),
        (KeyCode::KeyM, A::NextMotion),
        (KeyCode::Tab, A::NextEffect),
        (KeyCode::KeyH, A::ToggleUi),
        (KeyCode::KeyV, A::ToggleScene),
        (KeyCode::KeyL, A::ToggleLight),
        (KeyCode::KeyB, A::ToggleBloom),
        (KeyCode::KeyT, A::NextTonemap),
        (KeyCode::KeyA, A::NextAa),
        (KeyCode::Equal, A::SetCopies(s.copies.saturating_mul(2))),
        (KeyCode::Minus, A::SetCopies(s.copies / 2)),
        (KeyCode::KeyC, A::ToggleCurveEditor),
        (KeyCode::KeyE, A::Export),
        (KeyCode::KeyO, A::Load(None)),
        (KeyCode::KeyP, A::ToggleProbe),
        (KeyCode::KeyF, A::SetFps(next_fps)),
        (KeyCode::KeyD, A::ToggleDocs),
        (KeyCode::KeyG, A::ToggleLightDebug),
        (KeyCode::KeyJ, A::ToggleShapeDebug),
        (KeyCode::KeyN, A::ToggleParticles),
    ];
    if ctrl && input.just_pressed(KeyCode::KeyZ) {
        actions.send(if shift { A::Redo } else { A::Undo });
        return;
    }
    if ctrl && input.just_pressed(KeyCode::KeyY) {
        actions.send(A::Redo);
        return;
    }
    // SFX-083: the shown effect back to its file.
    if ctrl && input.just_pressed(KeyCode::KeyS) {
        actions.send(A::Save);
        return;
    }
    if ctrl {
        return;
    }
    if input.just_pressed(KeyCode::KeyZ) {
        actions.send(A::Revert);
    }
    for (key, action) in table {
        if input.just_pressed(key) {
            actions.send(action);
        }
    }
}

pub fn orbit_input(
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    focus: Res<EguiFocus>,
    mut orbit: ResMut<Orbit>,
) {
    if focus.pointer {
        return;
    }
    if buttons.pressed(MouseButton::Left) || buttons.pressed(MouseButton::Right) {
        orbit.yaw -= motion.delta.x * 0.006;
        orbit.pitch = (orbit.pitch + motion.delta.y * 0.006).clamp(-1.5, 1.5);
    }
    let lines = match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / 40.0,
    };
    orbit.distance = (orbit.distance * (1.0 - lines * 0.1)).clamp(1.0, 400.0);
}

/// Each frame: the core's time settings onto virtual time and its inputs, preview targets
/// (SFX-240) and variance (SFX-277) onto every copy.
pub fn apply_frame(
    mut model: ResMut<Model>,
    mut time: ResMut<Time<Virtual>>,
    mut copies: Query<
        (&mut EffectInputs, &mut EffectTargets, &mut EffectControls),
        With<EffectCopy>,
    >,
) {
    let s = &mut model.0;
    time.set_relative_speed(s.time_scale);
    if s.step > 0 {
        // `step = n + 1`: unpaused for the next n frames' deltas, then paused again.
        s.step -= 1;
        if s.step >= 1 {
            time.unpause();
        } else {
            time.pause();
        }
    } else if s.paused {
        time.pause();
    } else {
        time.unpause();
    }
    // SFX-280: the preview points relative to the lifted origin's height.
    let targets = EffectTargets(
        crate::model::preview_targets(s)
            .map(|t| t.map(|p| EffectTarget::Point(Vec3::from_array(p)))),
    );
    for (mut inputs, mut have, mut controls) in &mut copies {
        let want = EffectInputs {
            intensity: s.intensity,
            lod: s.lod,
            params: s.params,
        };
        if *inputs != want {
            *inputs = want;
        }
        if *have != targets {
            *have = targets;
        }
        // SFX-277: only a change reaches the instance (a bake).
        if controls.exact == s.variance {
            controls.exact = !s.variance;
        }
    }
}

/// What a seek reads and replaces of each copy (SFX-140).
type SeekParts = (
    Entity,
    &'static EffectCopy,
    &'static mut EffectState,
    Option<&'static EffectInputs>,
    Option<&'static mut Scrub>,
);

/// What the shell needs to perform the core's scene effects.
#[derive(SystemParam)]
pub struct EffectsShell<'w, 's> {
    commands: Commands<'w, 's>,
    copies: ResMut<'w, Copies>,
    settings: Query<'w, 's, (&'static EffectCopy, &'static mut EffectLightSettings)>,
    probes: Query<'w, 's, Option<&'static EffectReflectionProbe>, With<EffectCopy>>,
    limiter: Option<ResMut<'w, FrameLimiter>>,
    pbr: Query<'w, 's, &'static mut Visibility, (With<PbrScene>, Without<PointScene>)>,
    point: Query<'w, 's, &'static mut Visibility, PointSceneOnly>,
    bulb: Query<'w, 's, &'static mut Visibility, (With<Bulb>, Without<PbrScene>)>,
    lamp: Query<'w, 's, &'static mut PointLight, With<PointScene>>,
    sun: Query<'w, 's, &'static mut DirectionalLight, With<PbrScene>>,
    ambient: Option<ResMut<'w, GlobalAmbientLight>>,
    ambient_before: ResMut<'w, AmbientBefore>,
    camera: Query<'w, 's, Entity, With<MainCamera>>,
    env: Option<Res<'w, EnvLight>>,
    clear: ResMut<'w, ClearColor>,
    meshes: Query<'w, 's, &'static mut EmitterMeshes, With<EffectCopy>>,
    orbit: ResMut<'w, Orbit>,
    projection: Query<'w, 's, &'static mut Projection, With<MainCamera>>,
    seek: ResMut<'w, PendingSeek>,
    floor: ResMut<'w, crate::floor::FloorRequest>,
}

impl EffectsShell<'_, '_> {
    /// Performs a scene effect (the registry and files are [`crate::apply_actions`]' own).
    pub fn perform(&mut self, effect: Effect, state: &EditorState) {
        match effect {
            Effect::Rebuild { name, seed } => {
                for (i, entity) in self.copies.0.iter().enumerate() {
                    self.commands.entity(*entity).insert(
                        ParticleEffect::named(name.clone()).with_seed(seed.wrapping_add(i as u64)),
                    );
                }
            }
            Effect::SetCopies(n) => {
                self.set_copies(n, state);
                self.sync_probe(state);
            }
            Effect::ApplyScene {
                view,
                light,
                light_scale,
                probe: _,
            } => {
                self.apply_scene(view, light, light_scale, state.ambient, state.lamp);
                self.sync_probe(state);
            }
            Effect::ApplyRender(r) => {
                self.apply_render(&r);
                self.sync_probe(state);
            }
            Effect::ApplyFps(f) => {
                if let Some(limiter) = &mut self.limiter {
                    limiter.set_period(f.period());
                }
            }
            Effect::MeshKey(key) => {
                for mut m in &mut self.meshes {
                    match &key {
                        MeshKey::Rename { from, to } => {
                            if let Some(h) = m.0.remove(from) {
                                m.0.insert(to.clone(), h);
                            }
                        }
                        MeshKey::Copy { from, to } => {
                            if let Some(h) = m.0.get(from).cloned() {
                                m.0.insert(to.clone(), h);
                            }
                        }
                        MeshKey::Remove(name) => {
                            m.0.remove(name);
                        }
                    }
                }
            }
            Effect::PlaceCamera(place) => {
                let position = place.position.map(Vec3::from_array);
                let look_at = place.look_at.map(Vec3::from_array);
                // SFX-318: one point given where the other already is (a start's `--camera`
                // at the target it starts with): nothing placed, and said.
                if !self.orbit.place(position, look_at) {
                    eprintln!(
                        "simple_effects_editor: the camera cannot look at its own position;                          it stays where it was"
                    );
                }
                if let Some(fov) = place.fov
                    && let Ok(mut p) = self.projection.single_mut()
                    && let Projection::Perspective(p) = &mut *p
                {
                    p.fov = fov.to_radians();
                }
            }
            Effect::Seek(t) => self.seek.0 = Some(t),
            Effect::ApplyFloor { set, tile, relief } => {
                let request = crate::floor::FloorRequest { set, tile, relief };
                if *self.floor != request {
                    *self.floor = request;
                }
            }
            Effect::Register(_)
            | Effect::Unregister(_)
            | Effect::ReadFiles(_)
            | Effect::WriteFiles(_)
            | Effect::SaveFile { .. }
            | Effect::ReadEffectFile(_)
            | Effect::ScanTextures(_)
            | Effect::Print(_) => {}
        }
    }

    /// The reflection probe on copy 0 in the lit scene when it is on (SFX-036): its settings,
    /// the camera's exposure and the background; re-inserted only when they changed (that
    /// rebuilds it).
    fn sync_probe(&mut self, s: &EditorState) {
        let Some(&first) = self.copies.0.first() else {
            return;
        };
        let want = (s.scene == SceneView::Pbr && s.probe.on).then(|| probe_component(s));
        let have = self.probes.get(first).ok().flatten();
        match (want, have) {
            (Some(w), Some(h)) if &w == h => {}
            (Some(w), _) => {
                self.commands.entity(first).insert(w);
            }
            (None, Some(_)) => {
                self.commands
                    .entity(first)
                    .remove::<EffectReflectionProbe>();
            }
            (None, None) => {}
        }
    }

    /// As many copies as asked; only copy 0 lights the scene.
    fn set_copies(&mut self, n: u32, s: &EditorState) {
        let n = n.max(1) as usize;
        let keep = n.min(self.copies.0.len());
        for entity in self.copies.0.split_off(keep) {
            self.commands.entity(entity).despawn();
        }
        for i in keep as u32..n as u32 {
            let entity = self
                .commands
                .spawn((
                    EffectCopy(i),
                    ParticleEffect::named(s.working.name.clone())
                        .with_seed(s.seed.wrapping_add(u64::from(i))),
                    // SFX-277: built with the view's variance from its first frame.
                    EffectControls {
                        exact: !s.variance,
                        ..default()
                    },
                    EffectInputs {
                        intensity: s.intensity,
                        lod: s.lod,
                        params: s.params,
                    },
                    EffectLightSettings {
                        enabled: false,
                        scale: 1.0,
                    },
                    Transform::from_xyz(0.0, crate::model::node_height(s), 0.0),
                ))
                .id();
            self.copies.0.push(entity);
        }
    }

    fn apply_scene(
        &mut self,
        view: SceneView,
        light: bool,
        light_scale: f32,
        ambient_scale: f32,
        lamp: f32,
    ) {
        let lit = view == SceneView::Pbr;
        let shown = |on: bool| {
            if on {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            }
        };
        for mut v in &mut self.pbr {
            *v = shown(lit);
        }
        // SFX-196: the point-lit scene, and the ambient light it dims (the app's back after).
        let point = view == SceneView::Point;
        for mut v in &mut self.point {
            *v = shown(point);
        }
        // SFX-208: the lamp (the bulb hidden while it is off) and the sun.
        for mut v in &mut self.bulb {
            *v = shown(point && lamp > 0.0);
        }
        for mut l in &mut self.lamp {
            l.intensity = POINT_LIGHT_LUMENS * lamp;
        }
        for mut sun in &mut self.sun {
            sun.illuminance = SUN_LUX * lamp;
        }
        if let Some(ambient) = self.ambient.as_mut() {
            let app = self
                .ambient_before
                .0
                .get_or_insert_with(|| (**ambient).clone());
            **ambient = app.clone();
            ambient.brightness = if point { POINT_AMBIENT } else { app.brightness } * ambient_scale;
        }
        if let Ok(cam) = self.camera.single() {
            match (&self.env, lit) {
                (Some(env), true) => {
                    let mut env = env.0.clone();
                    env.intensity *= ambient_scale;
                    self.commands.entity(cam).insert(env);
                }
                _ => {
                    self.commands.entity(cam).remove::<EnvironmentMapLight>();
                }
            }
        }
        for (copy, mut settings) in &mut self.settings {
            *settings = EffectLightSettings {
                enabled: copy.0 == 0 && light,
                scale: light_scale,
            };
        }
    }

    fn apply_render(&mut self, s: &RenderConfig) {
        self.clear.0 = Color::srgb(s.background[0], s.background[1], s.background[2]);
        let Ok(cam) = self.camera.single() else {
            return;
        };
        let mut e = self.commands.entity(cam);
        if s.bloom {
            e.insert(Bloom {
                intensity: s.bloom_intensity,
                prefilter: BloomPrefilter {
                    threshold: s.bloom_threshold,
                    threshold_softness: s.bloom_threshold_softness,
                },
                composite_mode: if s.bloom_additive {
                    BloomCompositeMode::Additive
                } else {
                    BloomCompositeMode::EnergyConserving
                },
                ..Bloom::NATURAL
            });
        } else {
            e.remove::<Bloom>();
        }
        e.insert((tonemapping(s.tonemap), Exposure { ev100: s.exposure }));
        match s.aa {
            Aa::Off => {
                e.insert(Msaa::Off).remove::<(Fxaa, Smaa)>();
            }
            Aa::Msaa4 => {
                e.insert(Msaa::Sample4).remove::<(Fxaa, Smaa)>();
            }
            Aa::Msaa8 => {
                e.insert(Msaa::Sample8).remove::<(Fxaa, Smaa)>();
            }
            Aa::Fxaa => {
                e.insert((Msaa::Off, Fxaa::default())).remove::<Smaa>();
            }
            Aa::Smaa => {
                e.insert((Msaa::Off, Smaa::default())).remove::<Fxaa>();
            }
        }
    }
}

/// The editor's probe of `s` (SFX-036): its settings, centred on the chrome sphere (or `along`
/// down the plume when it follows the flame), the camera's exposure and background, layer 0
/// (not the hull).
pub fn probe_component(s: &EditorState) -> EffectReflectionProbe {
    let p: &ProbeConfig = &s.probe;
    let b = s.render.background;
    EffectReflectionProbe {
        resolution: p.resolution,
        every_n_frames: p.every_n_frames,
        refresh_on_burst: p.refresh_on_burst,
        near: p.near,
        far: p.far,
        extent: Vec3::splat(p.extent),
        anchor: if p.follow {
            ProbeAnchor::Effect(Vec3::new(0.0, 0.0, -p.along))
        } else {
            ProbeAnchor::World(SPHERE_AT)
        },
        exposure_ev100: s.render.exposure,
        layers: RenderLayers::layer(0),
        clear_color: Color::srgb(b[0], b[1], b[2]),
        ..default()
    }
}

/// The grid cell of copy `i` of `n`, centred on the origin.
fn copy_offset(i: u32, n: u32) -> Vec3 {
    let side = (n as f32).sqrt().ceil().max(1.0) as u32;
    let (col, row) = (i % side, i / side);
    let half = (side as f32 - 1.0) * 0.5;
    Vec3::new(
        (col as f32 - half) * COPY_SPACING,
        0.0,
        (row as f32 - half) * COPY_SPACING,
    )
}

/// The emitter's path; its `-Z` (the flame) points away from its motion. Copies keep their
/// grid offsets; the hull sits in front of copy 0's nozzle.
pub fn move_emitter(
    model: Res<Model>,
    time: Res<Time<Virtual>>,
    clock: Res<MotionClock>,
    mut q: Query<(&EffectCopy, &mut Transform), Without<Hull>>,
    mut hull: Query<&mut Transform, With<Hull>>,
) {
    let r = &model.0;
    let t = time.elapsed_secs() + clock.0;
    let n = r.copies;
    let height = crate::model::node_height(r);
    // SFX-280: the hull lies on the floor rather than in it under a node lower than its radius.
    let lowest = crate::model::floor_height(r.scene) + HULL_RADIUS;
    for (copy, mut transform) in &mut q {
        *transform = node_pose(r.motion, t, copy.0, n, height);
        if copy.0 == 0
            && let Ok(mut h) = hull.single_mut()
        {
            // The capsule's axis along the emitter's Z, its tail at the nozzle.
            let mut at = transform.translation + transform.back() * 1.55;
            at.y = at.y.max(lowest);
            *h = Transform::from_translation(at)
                .with_rotation(transform.rotation * Quat::from_rotation_x(FRAC_PI_2));
        }
    }
}

/// Copy `copy` of `copies` on `motion`'s path at time `t` (pure): its `-Z` (the flame) points
/// away from its motion; copies keep their grid offsets.
pub fn copy_pose(motion: crate::Motion, t: f32, copy: u32, copies: u32) -> Transform {
    let (position, heading) = match motion {
        crate::Motion::Still => (Vec3::ZERO, Vec3::X),
        crate::Motion::Line => {
            let x = 6.0 * (t * 0.8).sin();
            let v = (t * 0.8).cos();
            (
                Vec3::new(x, 0.0, 0.0),
                if v >= 0.0 { Vec3::X } else { Vec3::NEG_X },
            )
        }
        crate::Motion::Circle => {
            let a = t * 0.9;
            (
                Vec3::new(5.0 * a.cos(), 0.0, 5.0 * a.sin()),
                Vec3::new(-a.sin(), 0.0, a.cos()),
            )
        }
    };
    let base = Transform::from_translation(position).looking_to(-heading, Vec3::Y);
    let offset = if copies > 1 {
        copy_offset(copy, copies)
    } else {
        Vec3::ZERO
    };
    base.with_translation(position + offset)
}

/// Copy `copy` of `copies` on `motion`'s path at time `t` with the preview node `height` up
/// (SFX-280, pure): [`copy_pose`] raised by `height`, so the path, the copies' grid and all
/// that rides on a copy stand that high.
pub fn node_pose(motion: crate::Motion, t: f32, copy: u32, copies: u32, height: f32) -> Transform {
    let mut pose = copy_pose(motion, t, copy, copies);
    pose.translation.y += height;
    pose
}

/// The camera as `ctl camera` reads it (SFX-108): the orbit's position and target, the
/// projection's vertical field of view in degrees.
pub fn camera_view(orbit: &Orbit, projection: Option<&Projection>) -> CameraView {
    let fov = match projection {
        Some(Projection::Perspective(p)) => p.fov,
        _ => PerspectiveProjection::default().fov,
    };
    CameraView {
        position: orbit.position(),
        look_at: orbit.target,
        fov: fov.to_degrees(),
    }
}

impl EffectsShell<'_, '_> {
    /// The camera now (SFX-108).
    pub fn camera(&self) -> CameraView {
        camera_view(&self.orbit, self.projection.single().ok())
    }

    /// The camera and what it looks at `dy` up (SFX-280: with the preview node); nothing for
    /// no change.
    pub fn raise_camera(&mut self, dy: f32) {
        if dy != 0.0 && dy.is_finite() {
            self.orbit.target.y += dy;
        }
    }
}

pub fn place_camera(orbit: Res<Orbit>, mut q: Query<&mut Transform, With<MainCamera>>) {
    let Ok(mut transform) = q.single_mut() else {
        return;
    };
    *transform = Transform::from_translation(orbit.position()).looking_at(orbit.target, Vec3::Y);
}

pub fn draw_reference(
    model: Res<Model>,
    mut gizmos: Gizmos,
    copies: Query<(&EffectCopy, &GlobalTransform)>,
) {
    if model.0.scene != SceneView::Wire {
        return;
    }
    gizmos.grid(
        Isometry3d::from_rotation(Quat::from_rotation_x(FRAC_PI_2)),
        UVec2::splat(24),
        Vec2::splat(1.0),
        Color::srgba(0.25, 0.3, 0.4, 0.25),
    );
    gizmos.axes(Transform::IDENTITY, 1.0);
    for (copy, e) in &copies {
        if copy.0 != 0 {
            continue;
        }
        let t = e.compute_transform();
        gizmos.cube(
            t.with_scale(Vec3::new(0.5, 0.5, 0.8))
                .with_translation(t.translation + t.back() * 0.45),
            Color::srgb(0.5, 0.55, 0.65),
        );
    }
}

fn tonemapping(i: usize) -> Tonemapping {
    match TONEMAPS.get(i).copied().unwrap_or("tony_mc_mapface") {
        "none" => Tonemapping::None,
        "reinhard" => Tonemapping::Reinhard,
        "reinhard_luminance" => Tonemapping::ReinhardLuminance,
        "aces" => Tonemapping::AcesFitted,
        "agx" => Tonemapping::AgX,
        "boring" => Tonemapping::SomewhatBoringDisplayTransform,
        "blender_filmic" => Tonemapping::BlenderFilmic,
        "linear" => Tonemapping::Linear,
        _ => Tonemapping::TonyMcMapface,
    }
}

/// SFX-048: while the light overlay is on, copy 0's lights carry Bevy's light gizmo (a point
/// light's radius and range spheres, a spot's radius, cones and range); off, none do. Runs in
/// every editor (headless too: the components are the plan an agent can check).
pub fn sync_light_gizmos(
    model: Res<Model>,
    copies: Query<(&EffectCopy, &EffectLights)>,
    shown: Query<Has<ShowLightGizmo>>,
    mut commands: Commands,
) {
    let on = model.0.light_debug;
    for (copy, lights) in &copies {
        for light in lights.iter() {
            let want = on && copy.0 == 0;
            match shown.get(light) {
                Ok(false) if want => {
                    commands.entity(light).insert(ShowLightGizmo {
                        color: Some(LightGizmoColor::MatchLightColor),
                    });
                }
                Ok(true) if !want => {
                    commands.entity(light).remove::<ShowLightGizmo>();
                }
                _ => {}
            }
        }
    }
}

/// SFX-048: a cross at each of copy 0's lights (its colour, grey while dark) and a spot's
/// direction as an arrow, so a light of zero radius still shows where it is.
pub fn draw_light_markers(
    model: Res<Model>,
    mut gizmos: Gizmos,
    copies: Query<(&EffectCopy, &EffectLights)>,
    lights: Query<(&GlobalTransform, Option<&PointLight>, Option<&SpotLight>)>,
) {
    if !model.0.light_debug {
        return;
    }
    for (copy, list) in &copies {
        if copy.0 != 0 {
            continue;
        }
        for light in list.iter() {
            let Ok((t, point, spot)) = lights.get(light) else {
                continue;
            };
            let (color, intensity) = match (point, spot) {
                (Some(p), _) => (p.color, p.intensity),
                (_, Some(s)) => (s.color, s.intensity),
                _ => continue,
            };
            let color = if intensity > 0.0 {
                color
            } else {
                Color::srgb(0.35, 0.35, 0.35)
            };
            let at = t.translation();
            gizmos.cross(Isometry3d::from_translation(at), 0.12, color);
            if spot.is_some() {
                gizmos.arrow(at, at + t.forward().as_vec3() * 0.8, color);
            }
        }
    }
}

/// The colour a hovered emitter's highlight draws in (SFX-162).
pub const HIGHLIGHT_COLOR: Color = Color::srgb(1.0, 0.25, 0.9);

/// SFX-162: while an emitter's row is hovered, copy 0's emitter there: its shape, a cross at its
/// origin and its live particles' box, from the definition it runs and its last batch.
pub fn draw_hover_highlight(
    model: Res<Model>,
    mut gizmos: Gizmos,
    copies: Query<(
        &EffectCopy,
        &bevy_simple_effects::EffectState,
        &GlobalTransform,
    )>,
    hide: Option<Res<crate::control::server::HideWindows>>,
) {
    // Only while its rows are shown, and never in a viewport screenshot (SFX-109).
    if hide.is_some_and(|h| h.0 > 0) {
        return;
    }
    let Some(i) = crate::model::shown_hover(&model.0) else {
        return;
    };
    for (copy, state, t) in &copies {
        if copy.0 != 0 {
            continue;
        }
        let bounds = state.0.batches().get(i).and_then(|b| b.bounds);
        let Some((lines, _)) = crate::gizmos::highlight(state.0.running(), t.affine(), i, bounds)
        else {
            continue;
        };
        for line in lines {
            if line.arrow {
                gizmos.arrow(line.from, line.to, HIGHLIGHT_COLOR);
            } else {
                gizmos.line(line.from, line.to, HIGHLIGHT_COLOR);
            }
        }
    }
}

/// SFX-097: while the shape overlay is on, copy 0's emitters' shapes (yellow) and its fields'
/// influence (cyan) as gizmos, from the definition it runs.
pub fn draw_shape_gizmos(
    model: Res<Model>,
    mut gizmos: Gizmos,
    copies: Query<(
        &EffectCopy,
        &bevy_simple_effects::EffectState,
        &GlobalTransform,
    )>,
) {
    if !model.0.shape_debug {
        return;
    }
    for (copy, state, t) in &copies {
        if copy.0 != 0 {
            continue;
        }
        for line in crate::gizmos::plan(state.0.running(), t.affine()) {
            let color = match line.kind {
                crate::gizmos::GizmoKind::Shape => Color::srgb(1.0, 0.85, 0.3),
                crate::gizmos::GizmoKind::Field => Color::srgb(0.3, 0.9, 1.0),
                crate::gizmos::GizmoKind::Highlight => HIGHLIGHT_COLOR,
            };
            if line.arrow {
                gizmos.arrow(line.from, line.to, color);
            } else {
                gizmos.line(line.from, line.to, color);
            }
        }
    }
}

/// SFX-140: every copy as it is `t` seconds after its start: its timeline (made again when what
/// it plays changed) played at [`SEEK_STEP`] along the path from the moment it started (SFX-230:
/// a seek of no step is the start itself, after a step of no time); then the path's clock moved
/// to that moment. Runs after the effects' update and before their upload.
pub fn perform_seek(
    mut pending: ResMut<PendingSeek>,
    model: Res<Model>,
    time: Res<Time<Virtual>>,
    mut clock: ResMut<MotionClock>,
    gpu: Res<bevy_simple_effects::EffectsGpu>,
    mut states: Query<SeekParts>,
    mut commands: Commands,
) {
    let Some(t) = pending.0.take() else {
        return;
    };
    let state = &model.0;
    let now = time.elapsed_secs() + clock.0;
    // SFX-280: played where the copies stand, with the preview points they have.
    let height = crate::model::node_height(state);
    let targets = crate::model::preview_targets(state);
    let mut first_age = None;
    for (entity, copy, mut st, inputs, scrub) in &mut states {
        // SFX-230: the time since it started, without its prewarm.
        let age = st.0.elapsed();
        if copy.0 == 0 {
            first_age = Some(age);
        }
        let start = now - age;
        let inputs = inputs.map(|i| i.to_core()).unwrap_or_default();
        let key = ScrubKey {
            def: std::sync::Arc::as_ptr(st.0.def()) as usize,
            seed: st.0.seed(),
            inputs,
            targets: targets.map(|t| t.map(|p| p.map(f32::to_bits))),
            controls: st.0.controls().clone(),
            motion: state.motion,
            start: start.to_bits(),
            copy: copy.0,
            copies: state.copies,
            height: height.to_bits(),
        };
        let (motion, n, c) = (state.motion, state.copies, copy.0);
        let pose = move |tau: f32| {
            let a = node_pose(motion, start + tau, c, n, height).compute_affine();
            bevy_simple_effects::simple_effects::glam::Affine3A::from_cols_array(&a.to_cols_array())
        };
        st.0 = match scrub {
            Some(mut s) if s.key == key => s.timeline.seek(t, &inputs, pose),
            _ => {
                // SFX-240: played with the instance's own values and targets.
                let mut fresh = bevy_simple_effects::simple_effects::EffectInstance::with_controls(
                    st.0.def().clone(),
                    st.0.seed(),
                    st.0.controls().clone(),
                );
                fresh.set_targets(targets.map(|t| t.map(Vec3::from_array)));
                let mut timeline =
                    Timeline::new(fresh, SEEK_STEP, SEEK_SNAPSHOT_EVERY, SEEK_SNAPSHOTS);
                let shown = timeline.seek(t, &inputs, pose);
                commands.entity(entity).insert(Scrub { key, timeline });
                shown
            }
        };
        // SFX-230: a seek that plays no step shows the effect's first frame at once (its
        // prewarm, its bursts at 0), not an instance that has not started: a step of no time
        // where it starts, with the app's backend (so the GPU plays a GPU emitter's prewarm).
        if (t / SEEK_STEP).round() <= 0.0 {
            st.0.set_gpu(gpu.0);
            st.0.update(0.0, &inputs, pose(0.0));
        }
    }
    if let Some(age) = first_age {
        let steps = (t / SEEK_STEP).round().max(0.0);
        clock.0 += steps * SEEK_STEP - age;
    }
}

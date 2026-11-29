//! A live reflection probe around an effect (spec `simple_effects.md` SFX-034). Particles are
//! transparent and not in the depth prepass, so Bevy's reflections never see them; a probe
//! renders the scene around the effect, particles included, into a cube that Bevy filters
//! (`GeneratedEnvironmentMapLight`) and applies as a reflection probe (`LightProbe`) to the
//! surfaces inside its box, so nearby metal reflects the flame.
//!
//! Opt in with [`EffectReflectionProbe`] on an effect entity (immutable: insert it again to
//! change it). The adapter spawns, related to the effect by [`ReflectionProbeOf`] (despawned
//! with it): one [`EffectProbe`] entity (the light probe and its images) and six
//! [`EffectProbeCamera`]s, one per cube face, which render [`EffectReflectionProbe::layers`]
//! into the face images; the render world then copies the faces rendered that frame into the
//! cube's layers. The resolution and the update rate are the cost controls: with
//! `every_n_frames` = n the faces take turns ([`face_schedule`], SFX-101), about 6/n of them a
//! frame, so the whole cube refreshes once in n frames at an even cost per frame; on a frame an
//! effect in reach flashes (starts, bursts) all six render (`refresh_on_burst`).

use crate::compat::probe::{self as rp, DebandDither, FaceCopy, Msaa, ProbeCopies, Tonemapping};
use crate::compat::{
    Exposure, GeneratedEnvironmentMapLight, Hdr, LightProbe, ParallaxCorrection, RenderLayers,
    RenderTarget,
};
use crate::{EffectState, EffectsRender, SimpleEffectsSystems};
use bevy::camera::CameraUpdateSystems;
use bevy::camera::visibility::VisibilitySystems;
use bevy::light::SimulationLightSystems;
use bevy::prelude::*;
use bevy::transform::TransformSystems;
use std::f32::consts::FRAC_PI_2;

/// A reflection probe that follows an effect (SFX-034). Immutable: insert it again to change
/// it (the probe is rebuilt); remove it to drop the probe. Insert it once the app runs
/// (`Startup` or later): Bevy's environment-map filtering registers its components when the
/// plugins finish, and refuses a generated environment map that exists before.
#[derive(Component, Debug, Clone, PartialEq, Reflect)]
#[component(immutable)]
#[reflect(Component, Debug, Default, PartialEq)]
pub struct EffectReflectionProbe {
    /// The side of each cube face in texels, rounded up to a power of two in `32..=2048`.
    pub resolution: u32,
    /// The whole cube renders once in this many frames, its faces taking turns
    /// ([`face_schedule`]; `1`: all six every frame). Default 3 (SFX-101).
    pub every_n_frames: u32,
    /// On a frame an effect within the probe's reach flashes ([`EffectReflectionProbe::reaches`],
    /// `simple_effects::EffectInstance::flashed`: it started, or a burst fired) all six faces
    /// render, so a flash of a frame or two is reflected; the turns then go on. Default on
    /// (SFX-101).
    pub refresh_on_burst: bool,
    /// The cameras' near and far planes, in world units.
    pub near: f32,
    pub far: f32,
    /// The size of the box the probe lights (the `LightProbe`'s scale), centred on the probe.
    pub extent: Vec3,
    /// Where the probe's centre is: following the effect, or fixed in the world. A probe is
    /// most accurate centred on the metal it lights (its cameras see what that metal would);
    /// centred inside a plume its cameras see little but particles.
    pub anchor: ProbeAnchor,
    /// A factor on the reflections' brightness (`1`: as the probe's cameras saw it).
    pub intensity: f32,
    /// The cameras' exposure (EV100); keep it the main camera's so a reflection is as bright as
    /// what it reflects.
    pub exposure_ev100: f32,
    /// What the probe's cameras see. Put things the probe must not see (the effect's own host,
    /// which would block the view) on other layers.
    pub layers: RenderLayers,
    /// The cameras' clear colour (what the reflections show where nothing is).
    pub clear_color: Color,
    /// Bevy's parallax correction to the probe's box (reflections of nearby things land where
    /// they are), else reflections as if from infinitely far.
    pub parallax_correction: bool,
}

impl Default for EffectReflectionProbe {
    fn default() -> Self {
        EffectReflectionProbe {
            resolution: 128,
            every_n_frames: 3,
            refresh_on_burst: true,
            near: 0.05,
            far: 200.0,
            extent: Vec3::splat(12.0),
            anchor: ProbeAnchor::Effect(Vec3::ZERO),
            intensity: 1.0,
            exposure_ev100: Exposure::default().ev100,
            layers: RenderLayers::layer(0),
            clear_color: Color::BLACK,
            parallax_correction: true,
        }
    }
}

/// Where an [`EffectReflectionProbe`]'s centre is.
#[derive(Debug, Clone, Copy, PartialEq, Reflect)]
#[reflect(Debug, PartialEq)]
pub enum ProbeAnchor {
    /// At this point of the effect's local space, following it (only its position: the cube
    /// stays aligned with the world).
    Effect(Vec3),
    /// At this point of the world (e.g. the metal next to the effect).
    World(Vec3),
}

impl ProbeAnchor {
    /// The centre for an effect at `effect`.
    pub fn centre(&self, effect: &GlobalTransform) -> Vec3 {
        match *self {
            ProbeAnchor::Effect(offset) => effect.transform_point(offset),
            ProbeAnchor::World(at) => at,
        }
    }
}

impl EffectReflectionProbe {
    /// The faces' side: [`Self::resolution`] as a power of two in `32..=2048` (SFX-034).
    pub fn face_size(&self) -> u32 {
        self.resolution.clamp(32, 2048).next_power_of_two()
    }

    /// The frames in which the whole cube renders once: `max(every_n_frames, 1)` (SFX-101).
    pub fn period(&self) -> u32 {
        self.every_n_frames.max(1)
    }

    /// The faces (bit `f`: face `f`) the cameras render on the probe's frame `k` (counted by
    /// the adapter from the probe's start) when an effect in reach did (`flash`) or did not
    /// flash: all six on its first frame (the cube starts black) and, with
    /// [`Self::refresh_on_burst`], on a flash; else [`face_schedule`] (SFX-101).
    pub fn faces_on(&self, k: u64, flash: bool) -> u8 {
        if k == 0 || (flash && self.refresh_on_burst) {
            ALL_FACES
        } else {
            face_schedule(k, self.period())
        }
    }

    /// The cameras' near plane.
    pub fn near_plane(&self) -> f32 {
        self.near.max(1e-4)
    }

    /// The cameras' far plane: beyond the near one.
    pub fn far_plane(&self) -> f32 {
        self.far.max(self.near_plane() * 2.0)
    }

    /// Whether an effect at `at` is within the reach of a probe centred on `centre`: no farther
    /// than its cameras' far plane, so they could see it (SFX-101).
    pub fn reaches(&self, centre: Vec3, at: Vec3) -> bool {
        centre.distance(at) <= self.far_plane()
    }

    /// The environment light's intensity: the factor over the cameras' exposure, so a texel
    /// the cameras drew `L·E` reads back as `L` before the main camera's own exposure.
    pub fn light_intensity(&self) -> f32 {
        let e = Exposure {
            ev100: self.exposure_ev100,
        }
        .exposure();
        if e > 0.0 && self.intensity.is_finite() {
            self.intensity.max(0.0) / e
        } else {
            0.0
        }
    }
}

/// Every cube face (bit `f`: face `f` of [`EffectProbeCamera::face`]).
pub const ALL_FACES: u8 = 0b11_1111;

/// SFX-101: the faces a probe whose cube renders once in `n` frames renders on its frame `k`
/// (bit `f`: face `f`): face `f` on the frames with `k % n == f·n / 6` (rounded down), so each
/// face renders once in every `n` frames, in wgpu's layer order, and the six are spread as
/// evenly as they go (`n` = 4: 2, 1, 2, 1; `n` = 5: 2, 1, 1, 1, 1; above 6 some frames render
/// none). `n` = 0 is 1: all six every frame.
pub fn face_schedule(k: u64, n: u32) -> u8 {
    let n = u64::from(n.max(1));
    let slot = k % n;
    (0..6u64)
        .filter(|f| f * n / 6 == slot)
        .fold(0, |mask, f| mask | 1 << f)
}

/// An effect's probe part: the probe entity and its cameras (SFX-034).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, PartialEq)]
#[relationship(relationship_target = ReflectionProbeParts)]
pub struct ReflectionProbeOf(pub Entity);

/// An effect entity's probe parts; despawned with it.
#[derive(Component, Debug, Default, Reflect)]
#[reflect(Component, Debug, Default)]
#[relationship_target(relationship = ReflectionProbeOf, linked_spawn)]
pub struct ReflectionProbeParts(Vec<Entity>);

/// The probe entity: its face images, its cube and the frames it has run.
#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component, Debug)]
pub struct EffectProbe {
    pub faces: [Handle<Image>; 6],
    pub cube: Handle<Image>,
    pub size: u32,
    /// Frames since the probe was built.
    pub frame: u64,
    /// Frames that rendered at least one face.
    pub renders: u64,
    /// Faces rendered, over all frames (SFX-101).
    pub face_renders: u64,
    /// Frames on which all six faces rendered for a flash (SFX-101).
    pub flash_renders: u64,
    /// The faces rendered on the last frame (bit `f`: face `f`).
    pub last_faces: u8,
}

/// One of a probe's six cameras: cube face `face` in wgpu's layer order.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Reflect)]
#[reflect(Component, Debug, PartialEq)]
pub struct EffectProbeCamera {
    pub face: usize,
}

/// The cameras' order: before the app's cameras (order 0 and up).
pub const PROBE_CAMERA_ORDER: isize = -40;

/// The probe's systems in `PostUpdate`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProbeSystems {
    /// The probes and their cameras move to their anchors: before transform propagation and
    /// Bevy's camera update, so the places hold for this frame's render.
    Place,
    /// Which faces render this frame: after the effects' update (so a flash of this frame is
    /// known), before Bevy's visibility check (an inactive camera sees nothing) and its
    /// directional lights' cascades (built for the active cameras only; the render world
    /// unwraps one for every active camera a shadowed sun lights).
    Faces,
}

pub(crate) fn build(app: &mut App) {
    app.register_type::<EffectReflectionProbe>()
        .register_type::<ReflectionProbeOf>()
        .register_type::<ReflectionProbeParts>()
        .register_type::<EffectProbe>()
        .register_type::<EffectProbeCamera>()
        .add_observer(build_probe)
        .add_observer(drop_probe)
        .configure_sets(
            PostUpdate,
            (
                ProbeSystems::Place
                    .before(TransformSystems::Propagate)
                    .before(CameraUpdateSystems),
                ProbeSystems::Faces
                    .after(SimpleEffectsSystems::Update)
                    .before(VisibilitySystems::CheckVisibility)
                    .before(SimulationLightSystems::UpdateDirectionalLightCascades),
            ),
        )
        .add_systems(
            PostUpdate,
            (
                place_probes.in_set(ProbeSystems::Place),
                plan_faces.in_set(ProbeSystems::Faces),
            ),
        );
    rp::build(app);
}

fn despawn_parts(parts: Option<&ReflectionProbeParts>, commands: &mut Commands) {
    if let Some(parts) = parts {
        for part in parts.iter() {
            commands.entity(part).try_despawn();
        }
    }
}

/// SFX-034: a (re)inserted probe gets fresh images, a light probe and six cameras.
fn build_probe(
    insert: On<Insert<EffectReflectionProbe>>,
    effects: Query<(
        &EffectReflectionProbe,
        Option<&ReflectionProbeParts>,
        Option<&GlobalTransform>,
    )>,
    render: Res<EffectsRender>,
    images: Option<ResMut<Assets<Image>>>,
    mut commands: Commands,
) {
    let entity = insert.entity;
    let Ok((probe, parts, transform)) = effects.get(entity) else {
        return;
    };
    despawn_parts(parts, &mut commands);
    let (true, Some(mut images)) = (render.0, images) else {
        // Headless: nothing renders, so nothing reflects.
        return;
    };
    let size = probe.face_size();
    let faces: [Handle<Image>; 6] = std::array::from_fn(|_| images.add(rp::face_image(size)));
    let cube = images.add(rp::cube_image(size));
    let at = probe.anchor.centre(&transform.copied().unwrap_or_default());
    commands.spawn((
        Name::new("effect reflection probe"),
        ReflectionProbeOf(entity),
        EffectProbe {
            faces: faces.clone(),
            cube: cube.clone(),
            size,
            frame: 0,
            renders: 0,
            face_renders: 0,
            flash_renders: 0,
            last_faces: 0,
        },
        LightProbe::default(),
        GeneratedEnvironmentMapLight {
            environment_map: cube,
            intensity: probe.light_intensity(),
            ..default()
        },
        if probe.parallax_correction {
            ParallaxCorrection::Auto
        } else {
            ParallaxCorrection::None
        },
        Transform::from_translation(at).with_scale(probe.extent.max(Vec3::splat(1e-3))),
    ));
    for (face, &(forward, up)) in rp::FACE_VIEWS.iter().enumerate() {
        commands.spawn((
            Name::new(format!("effect reflection probe camera {face}")),
            ReflectionProbeOf(entity),
            EffectProbeCamera { face },
            Camera3d::default(),
            Camera {
                order: PROBE_CAMERA_ORDER,
                is_active: false,
                clear_color: ClearColorConfig::Custom(probe.clear_color),
                ..default()
            },
            RenderTarget::Image(faces[face].clone().into()),
            probe.layers.clone(),
            Projection::Perspective(PerspectiveProjection {
                fov: FRAC_PI_2,
                aspect_ratio: 1.0,
                near: probe.near_plane(),
                far: probe.far_plane(),
                ..default()
            }),
            Transform::from_translation(at).looking_to(forward, up),
            (
                Hdr,
                Tonemapping::None,
                DebandDither::Disabled,
                Msaa::Off,
                Exposure {
                    ev100: probe.exposure_ev100,
                },
            ),
        ));
    }
}

/// SFX-034: a removed probe takes its parts with it.
fn drop_probe(
    remove: On<Remove<EffectReflectionProbe>>,
    parts: Query<&ReflectionProbeParts>,
    mut commands: Commands,
) {
    despawn_parts(parts.get(remove.entity).ok(), &mut commands);
}

/// SFX-034: each probe and its cameras follow its anchor (an effect's last frame's place: one
/// frame behind).
fn place_probes(
    effects: Query<(
        &EffectReflectionProbe,
        &GlobalTransform,
        &ReflectionProbeParts,
    )>,
    mut parts: Query<(&mut Transform, Option<&EffectProbeCamera>), With<ReflectionProbeOf>>,
) {
    for (probe, global, list) in &effects {
        let at = probe.anchor.centre(global);
        for part in list.iter() {
            let Ok((mut transform, camera)) = parts.get_mut(part) else {
                continue;
            };
            if transform.translation == at {
                continue;
            }
            match camera {
                Some(c) => {
                    let (forward, up) = rp::FACE_VIEWS[c.face];
                    *transform = Transform::from_translation(at).looking_to(forward, up);
                }
                None => transform.translation = at,
            }
        }
    }
}

/// SFX-101: each probe's cameras render this frame's faces ([`EffectReflectionProbe::faces_on`],
/// all six when an effect within its reach flashed this frame), and those faces' copies go to
/// the render world.
#[allow(clippy::type_complexity)]
fn plan_faces(
    effects: Query<(
        &EffectReflectionProbe,
        &GlobalTransform,
        &ReflectionProbeParts,
    )>,
    flashes: Query<(&EffectState, &GlobalTransform)>,
    mut probes: Query<&mut EffectProbe>,
    mut cameras: Query<(&EffectProbeCamera, &mut Camera)>,
    mut copies: ResMut<ProbeCopies>,
) {
    copies.0.clear();
    let flashed: Vec<Vec3> = flashes
        .iter()
        .filter(|(state, _)| state.0.flashed())
        .map(|(_, at)| at.translation())
        .collect();
    for (probe, global, parts) in &effects {
        let centre = probe.anchor.centre(global);
        let flash = flashed.iter().any(|&at| probe.reaches(centre, at));
        let mut faces = 0u8;
        for part in parts.iter() {
            if let Ok(mut state) = probes.get_mut(part) {
                faces = probe.faces_on(state.frame, flash);
                state.frame += 1;
                state.last_faces = faces;
                if faces != 0 {
                    state.renders += 1;
                    state.face_renders += u64::from(faces.count_ones());
                    copies.0.push(FaceCopy {
                        faces: state.faces.clone(),
                        cube: state.cube.clone(),
                        size: state.size,
                        mask: faces,
                    });
                }
                if flash && probe.refresh_on_burst {
                    state.flash_renders += 1;
                }
            }
        }
        for part in parts.iter() {
            if let Ok((camera_face, mut camera)) = cameras.get_mut(part) {
                let active = faces & (1 << camera_face.face) != 0;
                if camera.is_active != active {
                    camera.is_active = active;
                }
            }
        }
    }
}

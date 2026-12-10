//! The built-in looks drawn (spec `simple_effects.md` SFX-075, SFX-079): `soft_glow` is the
//! particle material alone ([`ParticleBase`](crate::ParticleBase)); `streak`, `star`, `beam`, `flame`, `twinkle`, `glow`, `spikes`, `wisp`, `sprite`, `six_way` and `shape` are one
//! material extension, [`LookMaterial`], whose uniform carries the look's id, the custom
//! channel it reads and its numbers from the emitter's definition (`Appearance::params`, the
//! catalogue in `simple_effects::look`). The shaders are `looks/*.wesl`. `distortion` (SFX-243)
//! is a material extension of its own, [`DistortionMaterial`]: it writes offsets for the
//! distortion pass, not colour.
//!
//! Each look (and each of its older names) is a material name in the [`EffectRegistry`], so an
//! emitter's look is found as any registered material is; an app's own look is still a
//! `MaterialExtension` registered with
//! [`SimpleEffectsApp::register_particle_material`](crate::SimpleEffectsApp::register_particle_material).

use crate::compat::ExtendedMaterial;
use crate::compat::{
    AsBindGroup, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
    MaterialPlugin, MeshVertexBufferLayoutRef, RenderPipelineDescriptor, ShaderRef, ShaderType,
    SpecializedMeshPipelineError,
};
use crate::material::{MaterialMaker, ParticleMaterial, default_maker};
use crate::{EffectRegistry, EffectsRender};
use bevy::prelude::*;
use simple_effects::look::{self, LOOKS, LookSpec};
use simple_effects::shade;
use simple_effects::{EmitterDef, glam::Vec4};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The looks' fragment shader.
pub const SHADER: &str = "embedded://bevy_simple_effects/looks/look.wesl";

/// The channel index of an emitter without the look's channel.
pub const NO_CHANNEL: u32 = u32::MAX;

/// [`LookMaterial`]'s uniform (binding 0). Mirrors `LookParams` in `look.wesl`.
#[derive(Debug, Clone, Copy, Default, PartialEq, ShaderType, Reflect)]
#[reflect(Debug, Default, PartialEq)]
pub struct LookUniform {
    /// The look's index in `simple_effects::look::LOOKS` (1 streak, 2 star, 3 beam, 4 flame, 5 twinkle, 6 glow, 7 spikes, 8 wisp, 9 sprite, 10 six_way, 12 shape; 11 distortion has its own material, [`DistortionMaterial`]).
    pub look: u32,
    /// The custom channel the look reads, by its index in the emitter's channels;
    /// [`NO_CHANNEL`] when the emitter has none of that name.
    pub channel: u32,
    /// The look's numbers 0..4 in its catalogue's order.
    pub a: Vec4,
    /// Numbers 4..8.
    pub b: Vec4,
}

impl LookUniform {
    /// The uniform of `spec` (at `index` in `LOOKS`) for `emitter`: its numbers (the
    /// definition's, else the defaults) and its channel.
    pub fn new(index: usize, spec: &LookSpec, emitter: &EmitterDef) -> Self {
        let mut v = look::values(spec, &emitter.appearance.params);
        v.resize(8, 0.0);
        let channel = spec
            .channel
            .and_then(|(name, _)| emitter.custom.iter().position(|c| c.name == name))
            .map_or(NO_CHANNEL, |i| i as u32);
        LookUniform {
            look: index as u32,
            channel,
            a: Vec4::new(v[0], v[1], v[2], v[3]),
            b: Vec4::new(v[4], v[5], v[6], v[7]),
        }
    }
}

/// The built-in looks' material extension (every look but the soft glow).
#[derive(Asset, AsBindGroup, Debug, Clone, Default, Reflect)]
#[reflect(Debug, Default)]
pub struct LookMaterial {
    #[uniform(0)]
    pub look: LookUniform,
    /// The emitter's texture (`Appearance::texture`, SFX-126); none: Bevy's fallback image.
    #[texture(1)]
    #[sampler(2)]
    pub texture: Option<Handle<Image>>,
    /// The emitter's second texture (`Appearance::texture2`, SFX-132); none: Bevy's fallback.
    #[texture(3)]
    #[sampler(4)]
    pub texture2: Option<Handle<Image>>,
}

/// Images an app gives effects by the paths their emitters' `texture` names (SFX-126); a path
/// not in here is loaded through the asset server.
#[derive(Resource, Debug, Clone, Default)]
pub struct EffectTextures(pub BTreeMap<String, Handle<Image>>);

/// The image an emitter's `texture` path names: the app's (`EffectTextures`), else the asset
/// server's load of it; none for an empty path or an app without an asset server.
pub fn texture_for(world: &World, path: &str) -> Option<Handle<Image>> {
    if path.is_empty() {
        return None;
    }
    if let Some(h) = world
        .get_resource::<EffectTextures>()
        .and_then(|t| t.0.get(path))
    {
        return Some(h.clone());
    }
    world
        .get_resource::<AssetServer>()
        .map(|s| s.load(path.to_string()))
}

impl MaterialExtension for LookMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// The shade stack's fragment shader (SFX-323).
pub const SHADE_SHADER: &str = "embedded://bevy_simple_effects/looks/shade.wesl";

/// [`ShadeMaterial`]'s uniform: the stack as `simple_effects::shade::pack` lays it out.
/// Mirrors `ShadeParams` in `shade.wesl`.
#[derive(Debug, Clone, Copy, PartialEq, ShaderType, Reflect)]
#[reflect(Debug, Default, PartialEq)]
pub struct ShadeUniform {
    pub v: [Vec4; shade::PACKED_VEC4S],
}

impl Default for ShadeUniform {
    fn default() -> Self {
        ShadeUniform {
            v: [Vec4::ZERO; shade::PACKED_VEC4S],
        }
    }
}

impl ShadeUniform {
    /// The uniform of `emitter`'s stack (SFX-323): its erosion reads the emitter's custom
    /// channel `erode` when it has one, and on a surface whose `u` goes once around its uv
    /// layers repeat along x (SFX-319).
    pub fn new(stack: &shade::Shade, emitter: &EmitterDef) -> Self {
        let channel = emitter
            .custom
            .iter()
            .position(|c| c.name == shade::ERODE_CHANNEL);
        let wraps = emitter
            .appearance
            .mesh
            .as_ref()
            .is_some_and(|m| simple_effects::surface::wraps(m.shape, &m.surface));
        let packed = shade::pack_on(stack, channel, wraps);
        ShadeUniform {
            v: packed.map(Vec4::from_array),
        }
    }
}

/// The shade stack's material extension (SFX-323): an emitter with `Appearance::shade` draws
/// with it instead of its look.
#[derive(Asset, AsBindGroup, Debug, Clone, Default, Reflect)]
#[reflect(Debug, Default)]
pub struct ShadeMaterial {
    #[uniform(0)]
    pub shade: ShadeUniform,
}

impl MaterialExtension for ShadeMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADE_SHADER.into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// Puts `emitter`'s shade stack (SFX-323) on the draw `entity` over `base`.
pub fn make_shade(
    base: crate::ParticleBase,
    stack: &shade::Shade,
    emitter: &EmitterDef,
    entity: &mut EntityWorldMut,
) {
    let material = ExtendedMaterial {
        base,
        extension: ShadeMaterial {
            shade: ShadeUniform::new(stack, emitter),
        },
    };
    let handle = entity.world_scope(|world| {
        world
            .resource_mut::<Assets<ParticleMaterial<ShadeMaterial>>>()
            .add(material)
    });
    entity.insert(MeshMaterial3d(handle));
}

/// The `distortion` look's fragment shader (SFX-243).
pub const DISTORTION_SHADER: &str = "embedded://bevy_simple_effects/looks/distortion.wesl";

/// The `distortion` look's material extension (SFX-243): its numbers in a [`LookUniform`]
/// (`a` = strength, radial, radius, width; `b` = noise, scale, speed). Its pipeline writes the
/// distortion pass's offset target instead of the camera's colour, so its draws are taken out
/// of the camera's transparent phase and drawn by that pass (`compat::distortion`).
#[derive(Asset, AsBindGroup, Debug, Clone, Default, Reflect)]
#[reflect(Debug, Default)]
pub struct DistortionMaterial {
    #[uniform(0)]
    pub look: LookUniform,
}

impl MaterialExtension for DistortionMaterial {
    fn fragment_shader() -> ShaderRef {
        DISTORTION_SHADER.into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        crate::compat::distortion::offset_pipeline(descriptor);
        Ok(())
    }
}

/// The maker of the `distortion` look (at `index` in `LOOKS`): its material from each emitter's
/// numbers.
fn distortion_maker(index: usize) -> MaterialMaker {
    let spec = LOOKS[index];
    Arc::new(move |base, emitter, entity| {
        let material = ExtendedMaterial {
            base,
            extension: DistortionMaterial {
                look: LookUniform::new(index, spec, emitter),
            },
        };
        let handle = entity.world_scope(|world| {
            world
                .resource_mut::<Assets<ParticleMaterial<DistortionMaterial>>>()
                .add(material)
        });
        entity.insert(MeshMaterial3d(handle));
    })
}

/// The maker of the built-in look at `index` in `LOOKS`: its material from each emitter's
/// numbers.
fn look_maker(index: usize) -> MaterialMaker {
    let spec = LOOKS[index];
    Arc::new(move |base, emitter, entity| {
        let (texture, texture2) = entity.world_scope(|world| {
            (
                texture_for(world, &emitter.appearance.texture),
                texture_for(world, &emitter.appearance.texture2),
            )
        });
        let material = ExtendedMaterial {
            base,
            extension: LookMaterial {
                look: LookUniform::new(index, spec, emitter),
                texture,
                texture2,
            },
        };
        let handle = entity.world_scope(|world| {
            world
                .resource_mut::<Assets<ParticleMaterial<LookMaterial>>>()
                .add(material)
        });
        entity.insert(MeshMaterial3d(handle));
    })
}

/// Registers every built-in look under its name and its older names, and (when the app
/// renders) their shaders and material.
pub(crate) fn register(app: &mut App) {
    app.init_resource::<EffectTextures>();
    if app.world().resource::<EffectsRender>().0 {
        bevy::shader::load_shader_library!(app, "twinkle.wesl");
        bevy::shader::load_shader_library!(app, "streak.wesl");
        bevy::shader::load_shader_library!(app, "star.wesl");
        bevy::shader::load_shader_library!(app, "beam.wesl");
        bevy::shader::load_shader_library!(app, "flame.wesl");
        bevy::shader::load_shader_library!(app, "glow.wesl");
        bevy::shader::load_shader_library!(app, "spikes.wesl");
        bevy::shader::load_shader_library!(app, "wisp.wesl");
        bevy::shader::load_shader_library!(app, "sprite.wesl");
        bevy::shader::load_shader_library!(app, "six_way.wesl");
        bevy::shader::load_shader_library!(app, "shape.wesl");
        bevy::shader::load_shader_library!(app, "look.wesl");
        bevy::shader::load_shader_library!(app, "distortion.wesl");
        bevy::shader::load_shader_library!(app, "shade.wesl");
        // One material (pipeline) for every look.
        if !app.is_plugin_added::<MaterialPlugin<ParticleMaterial<LookMaterial>>>() {
            app.add_plugins(MaterialPlugin::<ParticleMaterial<LookMaterial>>::default());
        }
        // SFX-323: and one for the shade stack.
        if !app.is_plugin_added::<MaterialPlugin<ParticleMaterial<ShadeMaterial>>>() {
            app.add_plugins(MaterialPlugin::<ParticleMaterial<ShadeMaterial>>::default());
        }
        // SFX-243: and one for the distortion look, whose pipeline writes offsets.
        if !app.is_plugin_added::<MaterialPlugin<ParticleMaterial<DistortionMaterial>>>() {
            app.add_plugins(MaterialPlugin::<ParticleMaterial<DistortionMaterial>>::default());
        }
    }
    let mut registry = app.world_mut().resource_mut::<EffectRegistry>();
    for (i, spec) in LOOKS.iter().enumerate() {
        let maker = if i == 0 {
            default_maker()
        } else if spec.name == look::DISTORTION.name {
            distortion_maker(i)
        } else {
            look_maker(i)
        };
        for name in std::iter::once(&spec.name).chain(spec.aliases) {
            registry.insert_material(*name, maker.clone());
        }
    }
}

//! The particle materials (spec `simple_effects.md` SFX-019, SFX-020): [`ParticleBase`], the
//! material every emitter draws with or extends, and the makers the registry keeps per material
//! name.
//!
//! A custom particle shader is a `MaterialExtension` `E` over the base:
//! `ExtendedMaterial<ParticleBase, E>` ([`ParticleMaterial`]). The base keeps bindings 90, 91 and 93
//! and its vertex shader (`particle.wesl`); `E` owns bindings 0..=89 and its fragment shader,
//! which imports `bevy_simple_effects::particle`.

use crate::compat::{
    AlphaMode, AsBindGroup, ExtendedMaterial, Material, MaterialExtension, MaterialPipeline,
    MaterialPipelineKey, MeshMaterial3d, MeshVertexBufferLayoutRef, RenderPipelineDescriptor,
    ShaderBuffer, ShaderRef, ShaderType, SpecializedMeshPipelineError,
};
use bevy::asset::uuid_handle;
use bevy::prelude::*;
use simple_effects::{EmitterDef, Facing};
use std::sync::Arc;

/// The base's shader: the vertex stage and the default fragment.
pub const PARTICLE_SHADER: &str = "embedded://bevy_simple_effects/particle.wesl";

/// The base's uniform (binding 91). Mirrors `ParticleParams` in `particle.wesl`.
#[derive(Debug, Clone, Copy, Default, PartialEq, ShaderType, Reflect)]
#[reflect(Debug, Default, PartialEq)]
pub struct ParticleParams {
    /// vec4s per particle (`4 + custom`).
    pub stride: u32,
    /// `0` camera-facing, `1` stretched along the velocity, `2` a ribbon (SFX-123), `3` lying in a
    /// plane (SFX-142), `4` across the velocity (SFX-145; its edge-on fade in `stretch`).
    pub facing: u32,
    /// `0` additive, `1` premultiplied, `2` alpha blend.
    pub blend: u32,
    pub stretch: f32,
    /// Soft particles' fade distance (SFX-124); 0 off.
    pub soft: f32,
    /// How much the scene's lights light the particles (SFX-130); 0 unlit.
    pub lit: f32,
    /// How round lit particles are lit (SFX-131); 0 flat.
    pub rounded: f32,
    /// `1`: sizes are in pixels on the screen (SFX-143).
    pub screen_size: u32,
    /// The near-camera fade's start in particle sizes (SFX-152).
    pub near_start: f32,
    /// The near-camera fade's length in particle sizes (SFX-152); 0 off.
    pub near_length: f32,
    /// The velocity facing's axis (SFX-156..SFX-158): bit 0 along the world velocity, bit 1
    /// anchored at the tail, bit 2 the end-on fade.
    pub velocity_mode: u32,
    /// The end-on fade's cull, fade and scale (SFX-158).
    pub end_cull: f32,
    pub end_fade: f32,
    pub end_scale: f32,
    /// A ribbon's texture along its band (SFX-185): 0 profile, 1 stretch, 2 tile.
    pub ribbon_uv: u32,
    /// A tiled ribbon's units per repeat.
    pub ribbon_tile: f32,
    /// `1`: the particles shadow each other (SFX-211), their transmittances at binding 93.
    pub self_shadow: u32,
    /// The draw's slot in the shared particle buffer (SFX-351); 0: binding 90 is the draw's own.
    pub slot: u32,
    /// `1`: the draw holds the particles of many emitters that look the same (SFX-352).
    pub merged: u32,
    /// A velocity quad's own length per unit of size (SFX-356).
    pub length_ratio: f32,
    /// The `vec4` of a particle whose `x` scales it; 0: none.
    pub length_vec4: u32,
}

impl ParticleParams {
    /// The parameters of an emitter with `custom` channels drawn with `facing`.
    pub fn new(custom: usize, facing: Facing) -> Self {
        // SFX-145, SFX-183: a perp facing's axis or a ribbon's place along its band.
        let axis = facing.has_extra();
        let (facing, stretch) = match facing {
            Facing::Camera => (0, 0.0),
            Facing::Velocity { stretch } => (1, stretch),
            // The ribbon's longest link rides in `stretch`.
            Facing::Ribbon { max_link } => (2, max_link),
            // The plane's normal rides in the buffer's header (SFX-142).
            Facing::Axis { .. } => (3, 0.0),
            // SFX-145: the edge-on fade rides in `stretch`, the axis after the custom channels.
            Facing::Perp { viewing_angle_fade } => (4, viewing_angle_fade),
        };
        ParticleParams {
            stride: simple_effects::BatchLayout { custom, axis }.stride_vec4s() as u32,
            facing,
            blend: 0,
            stretch,
            soft: 0.0,
            lit: 0.0,
            rounded: 0.0,
            screen_size: 0,
            near_start: 0.0,
            near_length: 0.0,
            velocity_mode: 0,
            end_cull: 0.0,
            end_fade: 0.0,
            end_scale: 0.0,
            ribbon_uv: 0,
            ribbon_tile: 0.0,
            self_shadow: 0,
            slot: 0,
            merged: 0,
            length_ratio: 0.0,
            length_vec4: 0,
        }
    }

    /// Sets a ribbon's texture along its band (SFX-185).
    pub fn with_ribbon_uv(mut self, uv: simple_effects::RibbonUv) -> Self {
        (self.ribbon_uv, self.ribbon_tile) = match uv {
            simple_effects::RibbonUv::Profile => (0, 0.0),
            simple_effects::RibbonUv::Stretch => (1, 0.0),
            simple_effects::RibbonUv::Tile { per_unit } => (2, per_unit),
        };
        self
    }

    /// Sets the velocity facing's axis (SFX-156..SFX-158).
    pub fn with_velocity_axis(mut self, axis: simple_effects::VelocityAxis) -> Self {
        self.velocity_mode = u32::from(axis.world)
            | (u32::from(axis.anchor == simple_effects::VelocityAnchor::Tail) << 1)
            | (u32::from(axis.end_on_fade.is_some()) << 2)
            | (u32::from(axis.length.is_some()) << 3)
            | (u32::from(axis.anchor == simple_effects::VelocityAnchor::Head) << 4);
        if let Some(l) = axis.length {
            self.length_ratio = l.ratio;
            // The channels follow the four standard `vec4`s.
            self.length_vec4 = l
                .channel
                .map(|c| 4 + c)
                .filter(|c| *c < self.stride)
                .unwrap_or(0);
        }
        let f = axis.end_on_fade.unwrap_or(simple_effects::EndOnFade {
            cull: 0.0,
            fade: 0.0,
            scale: 0.0,
        });
        self.end_cull = f.cull;
        self.end_fade = f.fade;
        self.end_scale = f.scale;
        self
    }
}

/// The particle material: the emitter's particles (binding 90) and parameters (binding 91),
/// drawn as camera-facing quads; unlit, additive by default, no depth write (SFX-019).
#[derive(Asset, AsBindGroup, Debug, Clone, Reflect)]
#[reflect(Debug)]
pub struct ParticleBase {
    #[storage(90, read_only)]
    pub particles: Handle<ShaderBuffer>,
    #[uniform(91)]
    pub params: ParticleParams,
    /// Each slot's transmittance toward the self-shadow's light (SFX-211): the draw's shadow
    /// buffer, or [`NO_SHADOW`] (ones) when its particles do not shadow each other.
    #[storage(93, read_only)]
    pub shadow: Handle<ShaderBuffer>,
    /// Blending; `Add`, `Premultiplied` or `Blend` (the shader's `particle_output` follows it).
    pub alpha_mode: AlphaMode,
    /// Added to the draw's view distance when transparent draws are sorted (Bevy's
    /// `Material::depth_bias`): an effect's emitters get `−index · EMITTER_ORDER_STEP`, so at the
    /// same place they draw in their definition's order whatever the materials' ids (SFX-127),
    /// and `+slot · EFFECT_ORDER_STEP` more, so effects at one place draw in the order they were
    /// made, the later over the earlier (SFX-155).
    pub order: f32,
}

/// The distance one emitter's draws sit in front of the previous one's when sorted (SFX-127):
/// far below any real gap between effects.
pub const EMITTER_ORDER_STEP: f32 = 1e-4;

/// The distance one effect's draws sit nearer than those of the effect made before it when they
/// are at one place (SFX-155): above `f32`'s resolution of a view distance up to some 50 km,
/// far above an effect's emitters' (`EMITTER_ORDER_STEP` times up to 100 emitters).
pub const EFFECT_ORDER_STEP: f32 = 1e-2;

/// How many effects in a row get distinct sort slots (SFX-155): the made effects' count modulo
/// this, so the largest slot moves a draw `0.15` forward.
pub const EFFECT_SLOTS: u32 = 16;

/// The shadow buffer of draws whose particles do not shadow each other (SFX-211): ones, made
/// when the plugin is built.
pub const NO_SHADOW: Handle<ShaderBuffer> = uuid_handle!("6c1f3f0e-5b7a-4a6e-9d43-2f1c8e9b7a51");

/// The floats [`NO_SHADOW`] holds.
pub const NO_SHADOW_LEN: usize = 4;

impl ParticleBase {
    pub fn new(particles: Handle<ShaderBuffer>, params: ParticleParams) -> Self {
        ParticleBase {
            particles,
            params,
            shadow: NO_SHADOW,
            alpha_mode: AlphaMode::Add,
            order: 0.0,
        }
        .with_alpha_mode(AlphaMode::Add)
    }

    /// SFX-211: the particles shadow each other, their transmittances in `shadow`.
    pub fn with_shadow(mut self, shadow: Handle<ShaderBuffer>) -> Self {
        self.shadow = shadow;
        self.params.self_shadow = 1;
        self
    }

    /// Sets the blending and the shader's matching output (other modes draw as `Blend`).
    pub fn with_alpha_mode(mut self, mode: AlphaMode) -> Self {
        self.params.blend = match mode {
            AlphaMode::Add => 0,
            AlphaMode::Premultiplied => 1,
            _ => 2,
        };
        self.alpha_mode = match mode {
            AlphaMode::Add | AlphaMode::Premultiplied => mode,
            _ => AlphaMode::Blend,
        };
        self
    }
}

impl Material for ParticleBase {
    fn vertex_shader() -> ShaderRef {
        PARTICLE_SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        PARTICLE_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        self.alpha_mode
    }

    fn depth_bias(&self) -> f32 {
        self.order
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    /// The quad mesh's one attribute (corner and index) at location 0; both faces drawn.
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![
            layout
                .0
                .get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0)])?,
        ];
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// A particle material with a custom fragment shader (SFX-020).
pub type ParticleMaterial<E> = ExtendedMaterial<ParticleBase, E>;

/// Makes an emitter's material from its base and the emitter's definition (the look's numbers,
/// SFX-075) and puts it on the draw entity.
pub type MaterialMaker = Arc<dyn Fn(ParticleBase, &EmitterDef, &mut EntityWorldMut) + Send + Sync>;

/// The default material's maker: the base alone (the `soft_glow` look).
pub fn default_maker() -> MaterialMaker {
    Arc::new(|base, _, entity| {
        let handle =
            entity.world_scope(|world| world.resource_mut::<Assets<ParticleBase>>().add(base));
        entity.insert(MeshMaterial3d(handle));
    })
}

/// The maker of `ParticleMaterial<E>` with `extension` on every emitter that names it.
pub fn extension_maker<E: MaterialExtension>(extension: E) -> MaterialMaker {
    extension_maker_with(move |_| extension.clone())
}

/// The maker of `ParticleMaterial<E>` with the extension `make` builds from each emitter (its
/// look's numbers are `emitter.appearance.params`, SFX-075).
pub fn extension_maker_with<E: MaterialExtension>(
    make: impl Fn(&EmitterDef) -> E + Send + Sync + 'static,
) -> MaterialMaker {
    Arc::new(move |base, emitter, entity| {
        let material = ExtendedMaterial {
            base,
            extension: make(emitter),
        };
        let handle = entity.world_scope(|world| {
            world
                .resource_mut::<Assets<ParticleMaterial<E>>>()
                .add(material)
        });
        entity.insert(MeshMaterial3d(handle));
    })
}

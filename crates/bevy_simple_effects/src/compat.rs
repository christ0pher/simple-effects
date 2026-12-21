//! Every Bevy render type the adapter names, in one place (ADR 0011): a Bevy upgrade that moves
//! or renames them changes this file, the rest of the crate uses these names.
//!
//! Also the pieces that touch render data directly: the quad mesh of an emitter
//! ([`quad_mesh`]), writing a batch into its storage buffer ([`write_particles`]) and a mesh's
//! triangles as an emitter's surface ([`mesh_surface`]).

pub use bevy::asset::RenderAssetUsages;
pub use bevy::camera::primitives::Aabb;
pub use bevy::camera::visibility::{NoAutoAabb, NoFrustumCulling, RenderLayers};
pub use bevy::camera::{Exposure, Hdr, RenderTarget};
pub use bevy::light::{
    GeneratedEnvironmentMapLight, LightProbe, NotShadowCaster, NotShadowReceiver,
    ParallaxCorrection, PointLight, SpotLight,
};
pub use bevy::material::AlphaMode;
pub use bevy::mesh::VertexBufferLayout;
pub use bevy::mesh::{
    Indices, Mesh, Mesh3d, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology,
    VertexAttributeValues, VertexFormat,
};
pub use bevy::pbr::{
    ExtendedMaterial, Material, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
    MaterialPipeline, MaterialPipelineKey, MaterialPlugin, MeshMaterial3d,
};
pub use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
pub use bevy::render::renderer::RenderDevice;
pub use bevy::render::storage::ShaderBuffer;
pub use bevy::shader::ShaderRef;

use simple_effects::{Blend, MeshSurface, RenderBatch};

/// A mesh's triangles as an emitter's surface (SFX-089), through Bevy's `Mesh::triangles`: a
/// triangle list or strip with `Float32x3` positions and indices; the reason otherwise.
pub fn mesh_surface(mesh: &Mesh) -> Result<MeshSurface, String> {
    let triangles = mesh.triangles().map_err(|e| e.to_string())?;
    Ok(MeshSurface::new(triangles.map(|t| t.vertices).collect()))
}

/// The Bevy alpha mode of a blend (SFX-020).
pub fn alpha_mode(blend: Blend) -> AlphaMode {
    match blend {
        Blend::Add => AlphaMode::Add,
        Blend::Premultiplied => AlphaMode::Premultiplied,
        Blend::Alpha => AlphaMode::Blend,
    }
}

/// The mesh of `quads` particle quads: four vertices each with `ATTRIBUTE_POSITION =
/// (corner.x, corner.y, index)`, corners `±0.5`, and six `u32` indices (SFX-019). The vertex
/// shader places them; the mesh is never moved or bounded (the draw has `NoFrustumCulling`).
/// One more vertex, never indexed, at `(0, 0, −(quads − 1))` centres the mesh's bounds on its
/// origin whatever its quad count, so a draw sorts at its own place (SFX-155).
pub fn quad_mesh(quads: u32) -> Mesh {
    let mut positions = Vec::with_capacity(quads as usize * 4 + 1);
    let mut indices = Vec::with_capacity(quads as usize * 6);
    for q in 0..quads {
        let i = q as f32;
        positions.extend_from_slice(&[
            [-0.5, -0.5, i],
            [0.5, -0.5, i],
            [0.5, 0.5, i],
            [-0.5, 0.5, i],
        ]);
        let b = q * 4;
        indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    positions.push([0.0, 0.0, -(quads.saturating_sub(1) as f32)]);
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices))
}

/// Bytes of the storage buffer of `capacity` particles of `stride` vec4s: one header vec4 plus
/// the particles (SFX-019).
pub fn particle_buffer_size(capacity: u32, stride: usize) -> u64 {
    ((1 + capacity as usize * stride) * 16) as u64
}

/// An emitter's storage buffer of `capacity` particles (SFX-154): uninitialized, so nothing is
/// allocated or uploaded on the CPU side; the device zeroes it when made (a live count of 0).
pub fn particle_buffer(capacity: u32, stride: usize) -> ShaderBuffer {
    ShaderBuffer::with_size(
        particle_buffer_size(capacity, stride),
        RenderAssetUsages::default(),
    )
}

/// The buffer the draws simulated on the CPU share (SFX-351), of `size` `vec4`s: only the
/// device's, its data goes there on its own way ([`shared::SharedUpload`]).
pub fn shared_buffer(size: u64) -> ShaderBuffer {
    ShaderBuffer {
        label: "simple_effects shared particles".into(),
        ..ShaderBuffer::with_size(size * 16, RenderAssetUsages::default())
    }
}

/// The most `vec4`s a storage buffer the device binds holds (SFX-351); WebGPU's default limit
/// without a device.
pub fn most_bound_vec4s(device: Option<&RenderDevice>) -> u64 {
    let bytes = device.map_or(128 << 20, |d| {
        let limits = d.limits();
        limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size)
    });
    bytes / 16
}

/// Writes `batch` into `buffer`: the header (live count, then an axis facing's plane normal in
/// the world, SFX-142) and the live particles, nothing more (SFX-154: Bevy uploads only the data
/// written, `16 + count · stride · 16` bytes). The buffer keeps its size, so Bevy writes the data
/// into the same GPU buffer (no new bind group); the slots past the count keep stale data the
/// vertex shader never reads.
pub fn write_particles(buffer: &mut ShaderBuffer, batch: &RenderBatch, size: u64, plane: [f32; 3]) {
    buffer.clear();
    buffer.extend_from_slice(&[f32::from_bits(batch.count), plane[0], plane[1], plane[2]]);
    let fits = (size as usize / 4).saturating_sub(4);
    let n = batch.data.len().min(fits);
    buffer.extend_from_slice(&batch.data[..n]);
    buffer.resize_buffer(size);
}

pub mod distortion;
pub mod low_res;
pub mod records;
pub mod self_shadow;
pub mod shared;
pub mod simulate;
pub mod warm;

/// A GPU emitter's storage buffer (SFX-151): the same size as [`particle_buffer`], never
/// written by the CPU (zeroed by the device when made: a live count of 0); the compute pass
/// packs into it.
pub fn gpu_particle_buffer(capacity: u32, stride: usize) -> ShaderBuffer {
    ShaderBuffer::with_size(
        particle_buffer_size(capacity, stride),
        RenderAssetUsages::default(),
    )
}

/// The reflection probe's render side (spec SFX-034): its face and cube images, its cameras'
/// render settings, and the copy of the faces into the cube in the render world (Bevy 0.20 has
/// no cube render target).
pub mod probe {
    use bevy::prelude::*;
    use bevy::render::RenderApp;
    use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
    use bevy::render::render_asset::RenderAssets;
    use bevy::render::render_resource::{
        Extent3d, Origin3d, TexelCopyTextureInfo, TextureAspect, TextureDimension, TextureFormat,
        TextureUsages, TextureViewDescriptor, TextureViewDimension,
    };
    use bevy::render::renderer::{RenderContext, RenderGraph, RenderGraphSystems};
    use bevy::render::texture::GpuImage;
    pub use bevy::render::view::{DebandDither, Msaa, Tonemapping};

    /// The faces' and the cube's format: HDR, so a bright flame stays bright in reflections.
    pub const FORMAT: TextureFormat = TextureFormat::Rgba16Float;

    /// Each cube face's camera in wgpu's layer order (`+X, -X, +Y, -Y, +Z, -Z`): its forward and
    /// up in world space (Bevy samples a cube at `(d.x, d.y, -d.z)`, hence `+Z`'s camera looks
    /// along `-Z`).
    pub const FACE_VIEWS: [(Vec3, Vec3); 6] = [
        (Vec3::X, Vec3::Y),
        (Vec3::NEG_X, Vec3::Y),
        (Vec3::Y, Vec3::Z),
        (Vec3::NEG_Y, Vec3::NEG_Z),
        (Vec3::NEG_Z, Vec3::Y),
        (Vec3::Z, Vec3::Y),
    ];

    /// A face: a square 2D render target that can be copied from.
    pub fn face_image(size: u32) -> Image {
        let mut image = Image::new_target_texture(size, size, FORMAT, None);
        image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        image.asset_usage = super::RenderAssetUsages::default();
        image
    }

    /// The cube: six layers with a `Cube` view, filled by the copies.
    pub fn cube_image(size: u32) -> Image {
        let mut image = Image::new_fill(
            Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 6,
            },
            TextureDimension::D2,
            &[0; 8],
            FORMAT,
            super::RenderAssetUsages::default(),
        );
        image.texture_descriptor.usage =
            TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::COPY_SRC;
        image.texture_view_descriptor = Some(TextureViewDescriptor {
            dimension: Some(TextureViewDimension::Cube),
            ..default()
        });
        image
    }

    /// One probe's copy this frame: its faces rendered this frame (`mask`, bit `f`: face `f`)
    /// into its cube's layers; the other layers keep their last picture.
    #[derive(Debug, Clone)]
    pub struct FaceCopy {
        pub faces: [Handle<Image>; 6],
        pub cube: Handle<Image>,
        pub size: u32,
        pub mask: u8,
    }

    /// The probes whose cameras render this frame (extracted every frame).
    #[derive(Resource, Debug, Clone, Default)]
    pub struct ProbeCopies(pub Vec<FaceCopy>);

    impl ExtractResource<RenderApp> for ProbeCopies {
        type Source = ProbeCopies;

        fn extract_resource(source: &ProbeCopies) -> Self {
            source.clone()
        }
    }

    /// Adds the extraction and the copy after the frame's cameras drew (a rendering app).
    pub fn build(app: &mut App) {
        app.init_resource::<ProbeCopies>();
        if app.get_sub_app(RenderApp).is_some() {
            app.add_plugins(ExtractResourcePlugin::<ProbeCopies>::default());
            app.sub_app_mut(RenderApp).add_systems(
                RenderGraph,
                copy_faces
                    .after(RenderGraphSystems::Render)
                    .before(RenderGraphSystems::Submit),
            );
        }
    }

    fn copy_faces(
        copies: Option<Res<ProbeCopies>>,
        images: Res<RenderAssets<GpuImage>>,
        mut ctx: RenderContext,
    ) {
        let Some(copies) = copies else {
            return;
        };
        for copy in &copies.0 {
            let Some(cube) = images.get(&copy.cube) else {
                continue;
            };
            let faces: Vec<&GpuImage> = copy.faces.iter().filter_map(|f| images.get(f)).collect();
            if faces.len() != 6 {
                continue;
            }
            let encoder = ctx.command_encoder();
            for (f, face) in faces.into_iter().enumerate() {
                if copy.mask & (1 << f) == 0 {
                    continue;
                }
                encoder.copy_texture_to_texture(
                    face.texture.as_image_copy(),
                    TexelCopyTextureInfo {
                        texture: &cube.texture,
                        mip_level: 0,
                        origin: Origin3d {
                            x: 0,
                            y: 0,
                            z: f as u32,
                        },
                        aspect: TextureAspect::All,
                    },
                    Extent3d {
                        width: copy.size,
                        height: copy.size,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
    }
}

/// Rendering without a window (the runner's `--offscreen`, GPU tests): Bevy's default plugins
/// without winit and gilrs, silent, pipelines compiled synchronously, and a camera target image.
pub mod offscreen {
    use bevy::app::PluginGroupBuilder;
    pub use bevy::camera::RenderTarget;
    use bevy::prelude::*;
    use bevy::render::RenderPlugin;
    use bevy::render::render_resource::{
        Extent3d, PollType, TextureDimension, TextureFormat, TextureUsages,
    };
    use bevy::render::renderer::RenderDevice;
    pub use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
    use bevy::window::ExitCondition;
    use std::time::Duration;

    /// Bevy's default plugins for an app without a window.
    pub fn plugins() -> PluginGroupBuilder {
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .set(RenderPlugin {
                synchronous_pipeline_compilation: true,
                ..default()
            })
            .disable::<bevy::winit::WinitPlugin>()
            .disable::<bevy::gilrs::GilrsPlugin>()
            // Silent, not disabled: Bevy's audio systems need its resources.
            .set(bevy::audio::AudioPlugin {
                global_volume: bevy::audio::GlobalVolume::new(bevy::audio::Volume::SILENT),
                ..default()
            })
    }

    /// An sRGB image a camera can render into.
    pub fn target_image(images: &mut Assets<Image>, width: u32, height: u32) -> Handle<Image> {
        let mut image = Image::new_uninit(
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            TextureFormat::Rgba8UnormSrgb,
            super::RenderAssetUsages::RENDER_WORLD,
        );
        image.texture_descriptor.usage |= TextureUsages::RENDER_ATTACHMENT;
        images.add(image)
    }

    /// Finishes the plugins' setup (the renderer's device arrives asynchronously) before the
    /// first [`pump`]; `App::run` does this itself.
    pub fn finish(app: &mut App) {
        use bevy::app::PluginsState;
        while app.plugins_state() == PluginsState::Adding {
            bevy::tasks::tick_global_task_pools_on_main_thread();
        }
        if app.plugins_state() == PluginsState::Ready {
            app.finish();
            app.cleanup();
        }
    }

    /// One frame, then a wait for the GPU (at most 30 s) so screenshots come back promptly.
    pub fn pump(app: &mut App) -> Result<(), String> {
        app.update();
        let Some(device) = app.world().get_resource::<RenderDevice>() else {
            return Ok(());
        };
        device
            .wgpu_device()
            .poll(PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(30)),
            })
            .map(|_| ())
            .map_err(|e| format!("GPU wait: {e}"))
    }
}

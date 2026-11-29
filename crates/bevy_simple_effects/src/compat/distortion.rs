//! The distortion pass (spec docs/spec.md SFX-243), the render world's side: after Bevy batches a
//! camera's transparent phase, the items drawn with the `distortion` look's material are copied
//! into a phase of their own (the original's batch range emptied, so the camera's transparent
//! pass skips it; the next frame's batching sets it again: their pipeline writes offsets, not
//! the camera's colour format, so they must never be drawn there). After the transparent pass
//! and the low-resolution layers, those items are drawn into the camera's offset target with
//! the camera's depth, the camera's main texture is copied (as Bevy's screen-space transmission
//! copies it), and one full-screen draw replaces every pixel whose summed offset changes it
//! (`simple_effects::distortion::distorts`) by the copy read at
//! `simple_effects::distortion::distortion_read`.
//!
//! Without a distortion material in the app the systems return at once.

use crate::looks::DistortionMaterial;
use crate::material::ParticleMaterial;
use bevy::core_pipeline::FullscreenShader;
use bevy::core_pipeline::core_3d::{Transparent3d, main_transparent_pass_3d};
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::pbr::RenderMaterialInstances;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::render_phase::{SortedRenderPhase, ViewSortedRenderPhases};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, uniform_buffer};
use bevy::render::render_resource::{
    BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, BlendComponent,
    BlendFactor, BlendOperation, BlendState, BufferInitDescriptor, BufferUsages,
    CachedRenderPipelineId, ColorTargetState, ColorWrites, Extent3d, FilterMode, FragmentState,
    LoadOp, MultisampleState, Operations, Origin3d, PipelineCache, RenderPassColorAttachment,
    RenderPassDescriptor, RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor,
    ShaderStages, SpecializedRenderPipeline, SpecializedRenderPipelines, StoreOp,
    TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureDimension, TextureFormat,
    TextureFormatFeatureFlags, TextureFormatFeatures, TextureSampleType, TextureUsages,
};
use bevy::render::renderer::{RenderAdapter, RenderContext, RenderDevice, ViewQuery};
use bevy::render::settings::WgpuFeatures;
use bevy::render::texture::{CachedTexture, TextureCache};
use bevy::render::view::{
    ExtractedView, Msaa, RetainedViewEntity, ViewDepthStencilTexture, ViewTarget,
};
use bevy::render::{
    Extract, ExtractSchedule, GpuResourceAppExt, Render, RenderApp, RenderStartup, RenderSystems,
};
use std::any::TypeId;

/// The offset target's format (SFX-243): signed, added to; red and green hold the offset as a
/// fraction of the viewport.
pub const OFFSET_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

/// SFX-243: a distortion material's pipeline writes the offset target and adds, whatever the
/// material's blend (its other state, the camera's depth test and sample count, stays).
pub fn offset_pipeline(descriptor: &mut RenderPipelineDescriptor) {
    let add = BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    };
    let Some(fragment) = descriptor.fragment.as_mut() else {
        return;
    };
    for target in fragment.targets.iter_mut().flatten() {
        target.format = OFFSET_FORMAT;
        target.blend = Some(BlendState {
            color: add,
            alpha: add,
        });
        target.write_mask = ColorWrites::ALL;
    }
}

/// SFX-243: whether a camera can run the pass, from what the device lets its main texture's
/// format do (`frame`), that texture's usages (`main`), what the device lets [`OFFSET_FORMAT`]
/// do (`offsets`) and the camera's sample count: the frame's copy is read with a linear filter,
/// the main texture is copied from, and with MSAA the offsets are drawn at the camera's sample
/// count and resolved.
pub fn supported(
    frame: TextureFormatFeatures,
    main: TextureUsages,
    offsets: TextureFormatFeatures,
    samples: u32,
) -> bool {
    frame.flags.contains(TextureFormatFeatureFlags::FILTERABLE)
        && main.contains(TextureUsages::COPY_SRC)
        && (samples <= 1
            || (offsets.flags.sample_count_supported(samples)
                && offsets
                    .flags
                    .contains(TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE)))
}

/// What the device lets `format` do, decided as wgpu decides it: the adapter's word with
/// `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES`, else what WebGPU guarantees.
fn format_features(
    device: &RenderDevice,
    adapter: &RenderAdapter,
    format: TextureFormat,
) -> TextureFormatFeatures {
    let features = device.features();
    if features.contains(WgpuFeatures::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES) {
        adapter.get_texture_format_features(format)
    } else {
        format.guaranteed_format_features(features)
    }
}

/// Adds the pipeline, the split and the pass (a rendering app); `shader` is `distortion.wesl`.
pub fn build(app: &mut App, shader: Handle<Shader>) {
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .insert_resource(DistortionShader(shader))
        .init_resource::<DistortionInUse>()
        .init_resource::<DistortionFrames>()
        .init_gpu_resource::<SpecializedRenderPipelines<DistortionPipeline>>()
        .add_systems(RenderStartup, init_pipeline)
        .add_systems(ExtractSchedule, extract_in_use)
        .add_systems(
            Render,
            split
                .before(super::low_res::split)
                .in_set(RenderSystems::PrepareBindGroups),
        )
        .add_systems(
            Core3d,
            distortion_pass
                .after(main_transparent_pass_3d)
                .after(super::low_res::low_res_pass)
                .in_set(Core3dSystems::MainPass),
        );
}

#[derive(Resource)]
struct DistortionShader(Handle<Shader>);

/// Whether the app holds a distortion material at all this frame (SFX-243: without one the
/// pass's systems do nothing).
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct DistortionInUse(pub bool);

fn extract_in_use(
    mut in_use: ResMut<DistortionInUse>,
    materials: Extract<Option<Res<Assets<ParticleMaterial<DistortionMaterial>>>>>,
) {
    let now = materials.as_ref().is_some_and(|m| !m.is_empty());
    if in_use.0 != now {
        in_use.0 = now;
    }
}

/// The resolve's layout, sampler and shader.
#[derive(Resource)]
pub struct DistortionPipeline {
    layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    fullscreen: FullscreenShader,
    shader: Handle<Shader>,
}

/// The resolve onto a main texture of `format` with `samples` samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DistortionKey {
    pub format: TextureFormat,
    pub samples: u32,
}

fn init_pipeline(
    mut commands: Commands,
    shader: Res<DistortionShader>,
    fullscreen: Res<FullscreenShader>,
    device: Res<RenderDevice>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "simple_effects_distortion_resolve",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: false }),
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                uniform_buffer::<UVec4>(false),
            ),
        ),
    );
    // Linear, clamped at the texture's edge (the read is clamped inside the viewport before).
    let sampler = device.create_sampler(&SamplerDescriptor {
        label: Some("simple_effects_distortion_frame"),
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        ..default()
    });
    commands.insert_resource(DistortionPipeline {
        layout,
        sampler,
        fullscreen: fullscreen.clone(),
        shader: shader.0.clone(),
    });
}

impl SpecializedRenderPipeline for DistortionPipeline {
    type Key = DistortionKey;

    fn specialize(&self, key: Self::Key) -> RenderPipelineDescriptor {
        RenderPipelineDescriptor {
            label: Some("simple_effects_distortion_resolve".into()),
            layout: vec![self.layout.clone()],
            vertex: self.fullscreen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                entry_point: Some("resolve".into()),
                // The read colour replaces the pixel.
                targets: vec![Some(ColorTargetState {
                    format: key.format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            multisample: MultisampleState {
                count: key.samples,
                ..default()
            },
            ..default()
        }
    }
}

/// One camera's distortion this frame.
pub struct DistortionFrame {
    /// The camera's distortion items, in its transparent phase's order.
    pub phase: SortedRenderPhase<Transparent3d>,
    /// The summed offsets (one sample a pixel, the target's size).
    pub offsets: CachedTexture,
    /// With MSAA: the multisampled target the items are drawn into, resolved into `offsets`.
    pub sampled: Option<CachedTexture>,
    /// The copy of the camera's main texture the resolve reads.
    pub frame: CachedTexture,
    pub resolve: CachedRenderPipelineId,
}

/// Every camera's distortion this frame, by its view.
#[derive(Resource, Default)]
pub struct DistortionFrames(pub HashMap<RetainedViewEntity, DistortionFrame>);

/// SFX-243: each camera's items drawn with the distortion material, copied into its frame (in
/// the phase's order) and emptied in the camera's phase.
#[allow(clippy::too_many_arguments)]
fn split(
    in_use: Res<DistortionInUse>,
    views: Query<(&ExtractedView, &ViewTarget, &Msaa)>,
    instances: Res<RenderMaterialInstances>,
    mut phases: ResMut<ViewSortedRenderPhases<Transparent3d>>,
    mut frames: ResMut<DistortionFrames>,
    mut textures: ResMut<TextureCache>,
    device: Res<RenderDevice>,
    adapter: Res<RenderAdapter>,
    pipeline: Option<Res<DistortionPipeline>>,
    mut pipelines: ResMut<SpecializedRenderPipelines<DistortionPipeline>>,
    cache: Res<PipelineCache>,
) {
    if !frames.0.is_empty() {
        frames.0.clear();
    }
    if !in_use.0 {
        return;
    }
    let material = TypeId::of::<ParticleMaterial<DistortionMaterial>>();
    // The items name their draw by its main-world entity; its material instance says what it
    // is drawn with this frame.
    let distorts = |item: &Transparent3d| {
        instances
            .instances
            .get(&item.entity.1)
            .is_some_and(|i| i.asset_id.type_id() == material)
    };
    // Every phase, also one whose view cannot run the pass: the items leave it either way.
    let mut taken: HashMap<RetainedViewEntity, SortedRenderPhase<Transparent3d>> =
        HashMap::default();
    for (view, phase) in phases.iter_mut() {
        for item in phase.items.values_mut() {
            // (Each draw has its own material, so no item stands for a batch of several.)
            if item.batch_range.is_empty() || !distorts(item) {
                continue;
            }
            taken
                .entry(*view)
                .or_default()
                .add_transient(Transparent3d {
                    sorting_info: item.sorting_info,
                    distance: item.distance,
                    pipeline: item.pipeline,
                    entity: item.entity,
                    draw_function: item.draw_function,
                    batch_range: item.batch_range.clone(),
                    extra_index: item.extra_index.clone(),
                    indexed: item.indexed,
                });
            let start = item.batch_range.start;
            item.batch_range = start..start;
        }
    }
    if taken.is_empty() {
        return;
    }
    let Some(pipeline) = pipeline else {
        return;
    };
    for (view, target, msaa) in &views {
        let Some(phase) = taken.remove(&view.retained_view_entity) else {
            continue;
        };
        let format = target.main_texture_format();
        let samples = msaa.samples();
        // A camera that cannot run the pass draws without the look (its items have left).
        if !supported(
            format_features(&device, &adapter, format),
            target.main_texture().usage(),
            format_features(&device, &adapter, OFFSET_FORMAT),
            samples,
        ) {
            bevy::log::warn_once!(
                "simple_effects: a camera cannot draw the distortion look (its main texture \
                 must be copyable and read with a linear filter, and {OFFSET_FORMAT:?} drawn \
                 at its sample count): format {format:?}, usages {:?}, {samples} samples",
                target.main_texture().usage()
            );
            continue;
        }
        let resolve = pipelines.specialize(&cache, &pipeline, DistortionKey { format, samples });
        // Until the resolve is ready nothing is distorted (the items are not drawn at all).
        if cache.get_render_pipeline(resolve).is_none() {
            continue;
        }
        let main = target.main_texture();
        let size = Extent3d {
            width: main.width().max(1),
            height: main.height().max(1),
            depth_or_array_layers: 1,
        };
        let texture =
            |label: &'static str, format, sample_count, usage: TextureUsages| TextureDescriptor {
                label: Some(label),
                size,
                mip_level_count: 1,
                sample_count,
                dimension: TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            };
        let offsets = textures.get(
            &device,
            texture(
                "simple_effects_distortion_offsets",
                OFFSET_FORMAT,
                1,
                TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            ),
        );
        let sampled = (samples > 1).then(|| {
            textures.get(
                &device,
                texture(
                    "simple_effects_distortion_offsets_sampled",
                    OFFSET_FORMAT,
                    samples,
                    TextureUsages::RENDER_ATTACHMENT,
                ),
            )
        });
        let frame = textures.get(
            &device,
            texture(
                "simple_effects_distortion_frame",
                format,
                1,
                TextureUsages::COPY_DST | TextureUsages::TEXTURE_BINDING,
            ),
        );
        frames.0.insert(
            view.retained_view_entity,
            DistortionFrame {
                phase,
                offsets,
                sampled,
                frame,
                resolve,
            },
        );
    }
}

/// SFX-243: the offsets drawn against the camera's depth, the frame copied, the resolve.
fn distortion_pass(
    world: &World,
    view: ViewQuery<(
        &ExtractedCamera,
        &ExtractedView,
        &ViewTarget,
        &ViewDepthStencilTexture,
    )>,
    frames: Res<DistortionFrames>,
    pipeline: Option<Res<DistortionPipeline>>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    if frames.0.is_empty() {
        return;
    }
    let view_entity = view.entity();
    let (camera, extracted, target, depth) = view.into_inner();
    let Some(frame) = frames.0.get(&extracted.retained_view_entity) else {
        return;
    };
    let (Some(pipeline), Some(resolve)) = (pipeline, cache.get_render_pipeline(frame.resolve))
    else {
        return;
    };
    // The camera's viewport in its target: the offsets are drawn, the frame copied and the
    // resolve written there.
    let vp = extracted.viewport;
    let size = frame.frame.texture.size();
    let (w, h) = (
        vp.z.min(size.width.saturating_sub(vp.x)),
        vp.w.min(size.height.saturating_sub(vp.y)),
    );
    if w == 0 || h == 0 {
        return;
    }
    // The offsets, with the camera's own pipelines, bind groups and depth.
    {
        let clear = Operations {
            load: LoadOp::Clear(default()),
            store: StoreOp::Store,
        };
        let color = match &frame.sampled {
            Some(sampled) => RenderPassColorAttachment {
                view: &sampled.default_view,
                depth_slice: None,
                resolve_target: Some(&frame.offsets.default_view),
                ops: Operations {
                    store: StoreOp::Discard,
                    ..clear
                },
            },
            None => RenderPassColorAttachment {
                view: &frame.offsets.default_view,
                depth_slice: None,
                resolve_target: None,
                ops: clear,
            },
        };
        let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("simple_effects_distortion_offsets"),
            color_attachments: &[Some(color)],
            depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        // The camera's own depth range, as its passes draw with (the depths compared are theirs).
        let range = camera
            .viewport
            .as_ref()
            .map_or(0.0..1.0, |v| v.depth.clone());
        pass.set_viewport(
            vp.x as f32,
            vp.y as f32,
            w as f32,
            h as f32,
            range.start,
            range.end,
        );
        if let Err(err) = frame.phase.render(&mut pass, world, view_entity) {
            error!("simple_effects: the distortion pass: {err:?}");
        }
    }
    // The frame drawn so far (resolved, with MSAA), as Bevy's transmission copies it.
    let origin = Origin3d {
        x: vp.x,
        y: vp.y,
        z: 0,
    };
    ctx.command_encoder().copy_texture_to_texture(
        TexelCopyTextureInfo {
            texture: target.main_texture(),
            mip_level: 0,
            origin,
            aspect: TextureAspect::All,
        },
        TexelCopyTextureInfo {
            texture: &frame.frame.texture,
            mip_level: 0,
            origin,
            aspect: TextureAspect::All,
        },
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    // The resolve over the camera's colour.
    let device = ctx.render_device().clone();
    let place = device.create_buffer_with_data(&BufferInitDescriptor {
        label: Some("simple_effects_distortion_viewport"),
        contents: &[vp.x, vp.y, w, h]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<u8>>(),
        usage: BufferUsages::UNIFORM,
    });
    let group = device.create_bind_group(
        "simple_effects_distortion_resolve",
        &cache.get_bind_group_layout(&pipeline.layout),
        &BindGroupEntries::sequential((
            &frame.offsets.default_view,
            &frame.frame.default_view,
            &pipeline.sampler,
            place.as_entire_binding(),
        )),
    );
    let mut pass = ctx
        .command_encoder()
        .begin_render_pass(&RenderPassDescriptor {
            label: Some("simple_effects_distortion_resolve"),
            color_attachments: &[Some(target.get_color_attachment())],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    pass.set_viewport(vp.x as f32, vp.y as f32, w as f32, h as f32, 0.0, 1.0);
    pass.set_pipeline(resolve);
    pass.set_bind_group(0, &group, &[]);
    pass.draw(0..3, 0..1);
}

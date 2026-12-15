//! The low-resolution particle pass (spec docs/spec.md SFX-179), the render world's side: after
//! Bevy batches a camera's transparent phase, the items of draws rendered at a lower resolution
//! are copied into a phase of their own (the original's batch range emptied, so the camera's
//! transparent pass skips it; the next frame's batching sets it again); after the transparent
//! pass, per divisor, the scene's depth is taken down into the pass's depth target
//! (`simple_effects::low_res::low_res_depth`), those items are drawn into the pass's colour
//! target with the camera's own pipelines, the pixels where the upsample cannot be trusted
//! (`simple_effects::low_res::is_edge`) get the items drawn again at full resolution against
//! the scene's depth (SFX-213), and the target is composited over the camera's main texture with
//! an edge-aware upsample (`simple_effects::low_res::upsample_weights`), the full-resolution
//! colour at the edge pixels.
//!
//! Only cameras with a depth prepass and `Msaa::Off` render at a lower resolution; any other
//! camera draws the items at full size as before.

use bevy::core_pipeline::FullscreenShader;
use bevy::core_pipeline::core_3d::{CORE_3D_DEPTH_FORMAT, Transparent3d, main_transparent_pass_3d};
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::schedule::{Core3d, Core3dSystems};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::extract_component::{ExtractComponent, ExtractComponentPlugin};
use bevy::render::render_phase::{SortedRenderPhase, ViewSortedRenderPhases};
use bevy::render::render_resource::binding_types::texture_2d;
use bevy::render::render_resource::binding_types::{texture_depth_2d, uniform_buffer};
use bevy::render::render_resource::{
    BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, BlendComponent,
    BlendFactor, BlendOperation, BlendState, BufferInitDescriptor, BufferUsages,
    CachedRenderPipelineId, ColorTargetState, ColorWrites, CompareFunction, DepthStencilState,
    Extent3d, FragmentState, LoadOp, Operations, PipelineCache, RenderPassColorAttachment,
    RenderPassDepthStencilAttachment, RenderPassDescriptor, RenderPipelineDescriptor, ShaderStages,
    SpecializedRenderPipeline, SpecializedRenderPipelines, StoreOp, TextureDescriptor,
    TextureDimension, TextureFormat, TextureSampleType, TextureUsages,
};
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::sync_world::MainEntity;
use bevy::render::texture::{CachedTexture, TextureCache};
use bevy::render::view::{ExtractedView, Msaa, RetainedViewEntity, ViewTarget};
use bevy::render::{GpuResourceAppExt, Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::ShaderDefVal;

/// A draw's resolution divisor (SFX-177): 1 full size, 2 half, 4 a quarter.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, ExtractComponent, Reflect)]
#[extract_app(RenderApp)]
#[reflect(Component, Debug, PartialEq)]
pub struct DrawResolution(pub u32);

/// Adds the extraction, the pipelines, the split and the pass (a rendering app); `shader` is
/// `low_res.wesl`.
pub fn build(app: &mut App, shader: Handle<Shader>) {
    app.register_type::<DrawResolution>()
        // SFX-284: only the draws a view sees.
        .add_plugins(ExtractComponentPlugin::<DrawResolution>::extract_visible());
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .insert_resource(LowResShader(shader))
        .init_resource::<LowResFrames>()
        .init_gpu_resource::<SpecializedRenderPipelines<LowResPipeline>>()
        .add_systems(RenderStartup, init_pipeline)
        .add_systems(Render, split.in_set(RenderSystems::PrepareBindGroups))
        .add_systems(
            Core3d,
            low_res_pass
                .after(main_transparent_pass_3d)
                .in_set(Core3dSystems::MainPass),
        );
}

#[derive(Resource)]
struct LowResShader(Handle<Shader>);

/// The two pipelines' layouts and shaders.
#[derive(Resource)]
pub struct LowResPipeline {
    downsample: BindGroupLayoutDescriptor,
    edge: BindGroupLayoutDescriptor,
    composite: BindGroupLayoutDescriptor,
    fullscreen: FullscreenShader,
    shader: Handle<Shader>,
}

/// Which pipeline: the depth's downsample, the edge pixels' depth (SFX-213), or the composite
/// onto a main texture's format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LowResKey {
    Downsample { divisor: u32 },
    EdgeDepth { divisor: u32 },
    Composite { divisor: u32, format: TextureFormat },
}

fn init_pipeline(
    mut commands: Commands,
    shader: Res<LowResShader>,
    fullscreen: Res<FullscreenShader>,
) {
    let downsample = BindGroupLayoutDescriptor::new(
        "simple_effects_low_res_downsample",
        &BindGroupLayoutEntries::with_indices(
            ShaderStages::FRAGMENT,
            ((0, texture_depth_2d()), (3, uniform_buffer::<UVec4>(false))),
        ),
    );
    let edge = BindGroupLayoutDescriptor::new(
        "simple_effects_low_res_edge",
        &BindGroupLayoutEntries::with_indices(
            ShaderStages::FRAGMENT,
            (
                (0, texture_depth_2d()),
                (2, texture_depth_2d()),
                (3, uniform_buffer::<UVec4>(false)),
            ),
        ),
    );
    let composite = BindGroupLayoutDescriptor::new(
        "simple_effects_low_res_composite",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_depth_2d(),
                texture_2d(TextureSampleType::Float { filterable: false }),
                texture_depth_2d(),
                uniform_buffer::<UVec4>(false),
                texture_2d(TextureSampleType::Float { filterable: false }),
            ),
        ),
    );
    commands.insert_resource(LowResPipeline {
        downsample,
        edge,
        composite,
        fullscreen: fullscreen.clone(),
        shader: shader.0.clone(),
    });
}

impl SpecializedRenderPipeline for LowResPipeline {
    type Key = LowResKey;

    fn specialize(&self, key: Self::Key) -> RenderPipelineDescriptor {
        match key {
            LowResKey::Downsample { divisor } => RenderPipelineDescriptor {
                label: Some("simple_effects_low_res_downsample".into()),
                layout: vec![self.downsample.clone()],
                vertex: self.fullscreen.to_vertex_state(),
                fragment: Some(FragmentState {
                    shader: self.shader.clone(),
                    shader_defs: vec![ShaderDefVal::UInt("DIVISOR".into(), divisor)],
                    entry_point: Some("downsample".into()),
                    targets: vec![],
                    ..default()
                }),
                depth_stencil: Some(DepthStencilState {
                    format: CORE_3D_DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(CompareFunction::Always),
                    stencil: default(),
                    bias: default(),
                }),
                ..default()
            },
            LowResKey::EdgeDepth { divisor } => RenderPipelineDescriptor {
                label: Some("simple_effects_low_res_edge_depth".into()),
                layout: vec![self.edge.clone()],
                vertex: self.fullscreen.to_vertex_state(),
                fragment: Some(FragmentState {
                    shader: self.shader.clone(),
                    shader_defs: vec![ShaderDefVal::UInt("DIVISOR".into(), divisor)],
                    entry_point: Some("edge_depth".into()),
                    targets: vec![],
                    ..default()
                }),
                depth_stencil: Some(DepthStencilState {
                    format: CORE_3D_DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(CompareFunction::Always),
                    stencil: default(),
                    bias: default(),
                }),
                ..default()
            },
            LowResKey::Composite { divisor, format } => {
                // The pass holds premultiplied colour and its coverage: (one, one − alpha).
                let over = BlendComponent {
                    src_factor: BlendFactor::One,
                    dst_factor: BlendFactor::OneMinusSrcAlpha,
                    operation: BlendOperation::Add,
                };
                RenderPipelineDescriptor {
                    label: Some("simple_effects_low_res_composite".into()),
                    layout: vec![self.composite.clone()],
                    vertex: self.fullscreen.to_vertex_state(),
                    fragment: Some(FragmentState {
                        shader: self.shader.clone(),
                        shader_defs: vec![ShaderDefVal::UInt("DIVISOR".into(), divisor)],
                        entry_point: Some("composite".into()),
                        targets: vec![Some(ColorTargetState {
                            format,
                            blend: Some(BlendState {
                                color: over,
                                alpha: over,
                            }),
                            write_mask: ColorWrites::ALL,
                        })],
                        ..default()
                    }),
                    ..default()
                }
            }
        }
    }
}

/// One divisor's pass for one camera this frame.
pub struct LowResLayer {
    pub divisor: u32,
    pub phase: SortedRenderPhase<Transparent3d>,
    pub color: CachedTexture,
    pub depth: CachedTexture,
    /// SFX-213: the edge pixels' full-resolution colour and depth (the viewport's size).
    pub edge_color: CachedTexture,
    pub edge_depth: CachedTexture,
    pub downsample: CachedRenderPipelineId,
    pub edge: CachedRenderPipelineId,
    pub composite: CachedRenderPipelineId,
}

/// Every camera's low-resolution passes this frame, by its view.
#[derive(Resource, Default)]
pub struct LowResFrames(pub HashMap<RetainedViewEntity, Vec<LowResLayer>>);

/// The size of a camera's pass of `divisor`: its size divided, rounded up (SFX-179).
pub fn pass_size(width: u32, height: u32, divisor: u32) -> (u32, u32) {
    (
        width.div_ceil(divisor.max(1)).max(1),
        height.div_ceil(divisor.max(1)).max(1),
    )
}

/// SFX-179: each qualifying camera's items of lower-resolution draws, copied into their
/// divisor's layer (in the phase's order) and emptied in the camera's phase.
#[allow(clippy::too_many_arguments)]
pub(super) fn split(
    views: Query<(&ExtractedView, &ViewTarget, &ViewPrepassTextures, &Msaa)>,
    draws: Query<(&MainEntity, &DrawResolution)>,
    mut phases: ResMut<ViewSortedRenderPhases<Transparent3d>>,
    mut frames: ResMut<LowResFrames>,
    mut textures: ResMut<TextureCache>,
    device: Res<RenderDevice>,
    pipeline: Res<LowResPipeline>,
    mut pipelines: ResMut<SpecializedRenderPipelines<LowResPipeline>>,
    cache: Res<PipelineCache>,
) {
    frames.0.clear();
    // The items name their draw by its main-world entity.
    let divisors: HashMap<MainEntity, u32> = draws.iter().map(|(e, r)| (*e, r.0)).collect();
    if divisors.values().all(|d| *d <= 1) {
        return;
    }
    for (view, target, prepass, msaa) in &views {
        if msaa.samples() != 1 || prepass.depth.is_none() {
            continue;
        }
        let Some(phase) = phases.get_mut(&view.retained_view_entity) else {
            continue;
        };
        let mut layers: Vec<LowResLayer> = Vec::new();
        for item in phase.items.values_mut() {
            let divisor = divisors.get(&item.entity.1).copied().unwrap_or(1);
            // Only an item drawn alone (each draw has its own material, so none is batched today).
            // SFX-243: a distortion draw's range is empty by now (its pass's split runs before
            // this one and takes it, whatever its divisor), so it is left alone here.
            if divisor <= 1 || item.batch_range.len() != 1 {
                continue;
            }
            let layer = match layers.iter().position(|l| l.divisor == divisor) {
                Some(k) => &mut layers[k],
                None => {
                    let (w, h) = pass_size(view.viewport.z, view.viewport.w, divisor);
                    let size = Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    };
                    let full = Extent3d {
                        width: view.viewport.z.max(1),
                        height: view.viewport.w.max(1),
                        depth_or_array_layers: 1,
                    };
                    let sized = |label: &'static str, format: TextureFormat, size: Extent3d| {
                        TextureDescriptor {
                            label: Some(label),
                            size,
                            mip_level_count: 1,
                            sample_count: 1,
                            dimension: TextureDimension::D2,
                            format,
                            usage: TextureUsages::RENDER_ATTACHMENT
                                | TextureUsages::TEXTURE_BINDING,
                            view_formats: &[],
                        }
                    };
                    let texture = |label: &'static str, format: TextureFormat| TextureDescriptor {
                        label: Some(label),
                        size,
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: TextureDimension::D2,
                        format,
                        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    };
                    let format = target.main_texture_format();
                    layers.push(LowResLayer {
                        divisor,
                        phase: SortedRenderPhase::default(),
                        color: textures
                            .get(&device, texture("simple_effects_low_res_color", format)),
                        depth: textures.get(
                            &device,
                            texture("simple_effects_low_res_depth", CORE_3D_DEPTH_FORMAT),
                        ),
                        edge_color: textures.get(
                            &device,
                            sized("simple_effects_low_res_edge_color", format, full),
                        ),
                        edge_depth: textures.get(
                            &device,
                            sized(
                                "simple_effects_low_res_edge_depth",
                                CORE_3D_DEPTH_FORMAT,
                                full,
                            ),
                        ),
                        downsample: pipelines.specialize(
                            &cache,
                            &pipeline,
                            LowResKey::Downsample { divisor },
                        ),
                        edge: pipelines.specialize(
                            &cache,
                            &pipeline,
                            LowResKey::EdgeDepth { divisor },
                        ),
                        composite: pipelines.specialize(
                            &cache,
                            &pipeline,
                            LowResKey::Composite { divisor, format },
                        ),
                    });
                    layers.last_mut().unwrap()
                }
            };
            // Until the pass's pipelines are ready the item stays in the camera's pass.
            if cache.get_render_pipeline(layer.downsample).is_none()
                || cache.get_render_pipeline(layer.edge).is_none()
                || cache.get_render_pipeline(layer.composite).is_none()
            {
                continue;
            }
            layer.phase.add_transient(Transparent3d {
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
        layers.retain(|l| !l.phase.items.is_empty());
        if !layers.is_empty() {
            layers.sort_by_key(|l| l.divisor);
            frames.0.insert(view.retained_view_entity, layers);
        }
    }
}

/// SFX-179: per layer, the depth taken down, the draws, the composite over the main texture.
pub(super) fn low_res_pass(
    world: &World,
    view: ViewQuery<(&ExtractedView, &ViewTarget, &ViewPrepassTextures)>,
    frames: Res<LowResFrames>,
    pipeline: Res<LowResPipeline>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let view_entity = view.entity();
    let (extracted, target, prepass) = view.into_inner();
    let Some(layers) = frames.0.get(&extracted.retained_view_entity) else {
        return;
    };
    let Some(full_depth) = prepass.depth_only_view() else {
        return;
    };
    // The camera's viewport in its target: the pass covers it, the depth and the composite are
    // read and written there.
    let vp = extracted.viewport;
    for layer in layers {
        let (Some(downsample), Some(edge), Some(composite)) = (
            cache.get_render_pipeline(layer.downsample),
            cache.get_render_pipeline(layer.edge),
            cache.get_render_pipeline(layer.composite),
        ) else {
            continue;
        };
        let device = ctx.render_device().clone();
        let place = device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("simple_effects_low_res_viewport"),
            contents: &[vp.x, vp.y, vp.z, vp.w]
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect::<Vec<u8>>(),
            usage: BufferUsages::UNIFORM,
        });
        // The scene's depth taken down.
        let group = device.create_bind_group(
            "simple_effects_low_res_downsample",
            &cache.get_bind_group_layout(&pipeline.downsample),
            &BindGroupEntries::with_indices(((0, full_depth), (3, place.as_entire_binding()))),
        );
        {
            let mut pass = ctx
                .command_encoder()
                .begin_render_pass(&RenderPassDescriptor {
                    label: Some("simple_effects_low_res_downsample"),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                        view: &layer.depth.default_view,
                        depth_ops: Some(Operations {
                            load: LoadOp::Clear(0.0),
                            store: StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            pass.set_pipeline(downsample);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        // The draws, with the camera's own pipelines and bind groups.
        {
            let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
                label: Some("simple_effects_low_res_particles"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &layer.color.default_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(default()),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &layer.depth.default_view,
                    depth_ops: Some(Operations {
                        load: LoadOp::Load,
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            // The camera's image scaled down exactly (a size that does not divide keeps texel k
            // on pixels [d·k, d·k + d)).
            let d = layer.divisor as f32;
            pass.set_viewport(0.0, 0.0, vp.z as f32 / d, vp.w as f32 / d, 0.0, 1.0);
            if let Err(err) = layer.phase.render(&mut pass, world, view_entity) {
                error!("simple_effects: the low-resolution particle pass: {err:?}");
            }
        }
        // SFX-213: the edge pixels' depth (the others the nearest, so nothing is drawn there),
        // then the items again at full resolution.
        let group = device.create_bind_group(
            "simple_effects_low_res_edge",
            &cache.get_bind_group_layout(&pipeline.edge),
            &BindGroupEntries::with_indices((
                (0, full_depth),
                (2, &layer.depth.default_view),
                (3, place.as_entire_binding()),
            )),
        );
        {
            let mut pass = ctx
                .command_encoder()
                .begin_render_pass(&RenderPassDescriptor {
                    label: Some("simple_effects_low_res_edge_depth"),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                        view: &layer.edge_depth.default_view,
                        depth_ops: Some(Operations {
                            load: LoadOp::Clear(1.0),
                            store: StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            pass.set_pipeline(edge);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        {
            let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
                label: Some("simple_effects_low_res_edge_particles"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &layer.edge_color.default_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(default()),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &layer.edge_depth.default_view,
                    depth_ops: Some(Operations {
                        load: LoadOp::Load,
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_viewport(0.0, 0.0, vp.z as f32, vp.w as f32, 0.0, 1.0);
            if let Err(err) = layer.phase.render(&mut pass, world, view_entity) {
                error!("simple_effects: the low-resolution pass's edges: {err:?}");
            }
        }
        // The composite over the frame.
        let group = device.create_bind_group(
            "simple_effects_low_res_composite",
            &cache.get_bind_group_layout(&pipeline.composite),
            &BindGroupEntries::sequential((
                full_depth,
                &layer.color.default_view,
                &layer.depth.default_view,
                place.as_entire_binding(),
                &layer.edge_color.default_view,
            )),
        );
        let mut pass = ctx
            .command_encoder()
            .begin_render_pass(&RenderPassDescriptor {
                label: Some("simple_effects_low_res_composite"),
                color_attachments: &[Some(target.get_color_attachment())],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        pass.set_viewport(vp.x as f32, vp.y as f32, vp.z as f32, vp.w as f32, 0.0, 1.0);
        pass.set_pipeline(composite);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}

//! Self-shadowing particles, the render world's side (spec `docs/spec.md` SFX-211): per
//! self-shadowing draw a grid and its transmittances, and the compute pass (`self_shadow.wesl`)
//! that fills the draw's shadow buffer after the GPU emitters' step and before the cameras draw.
//! The main world's side gathers the frames (`crate::shadow`).

use crate::compat::simulate::{MAX_WORKGROUPS, SimulatePass, WORKGROUP};
use bevy::core_pipeline::schedule::camera_driver;
use bevy::math::Vec4;
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{
    storage_buffer_read_only_sized, storage_buffer_sized, uniform_buffer,
};
use bevy::render::render_resource::{
    BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, Buffer,
    BufferDescriptor, BufferId, BufferUsages, CachedComputePipelineId, ComputePassDescriptor,
    ComputePipelineDescriptor, PipelineCache, ShaderStages, ShaderType, UniformBuffer,
};
use bevy::render::renderer::{RenderContext, RenderDevice, RenderGraph, RenderQueue};
use bevy::render::storage::{GpuShaderBuffer, ShaderBuffer};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use simple_effects::self_shadow::{self, WorldLight};

/// The box's six ordered floats and the largest size's ahead of the cells' masses in the work
/// buffer.
const BOX: u64 = 7;

/// The pass's numbers. Mirrors `ShadowParams` in `self_shadow.wesl`.
#[derive(Debug, Clone, Copy, Default, PartialEq, ShaderType)]
pub struct ShadowUniform {
    /// The light in the world: xyz, w 1 a point, 0 a direction toward it (unit).
    pub light: Vec4,
    pub density: f32,
    pub cells: u32,
    pub stride: u32,
    pub capacity: u32,
    pub steps: u32,
}

impl ShadowUniform {
    pub fn new(
        light: WorldLight,
        shadow: &simple_effects::SelfShadow,
        stride: u32,
        capacity: u32,
    ) -> Self {
        let light = match light {
            WorldLight::Direction(d) => Vec4::new(d.x, d.y, d.z, 0.0),
            WorldLight::Point(p) => Vec4::new(p.x, p.y, p.z, 1.0),
        };
        let cells = shadow
            .cells
            .clamp(self_shadow::MIN_CELLS, self_shadow::MAX_CELLS);
        ShadowUniform {
            light,
            density: shadow.density.max(0.0),
            cells,
            stride,
            capacity,
            steps: self_shadow::max_steps(cells),
        }
    }
}

/// One self-shadowing draw's frame on its way to the render world (SFX-211).
#[derive(Debug, Clone)]
pub struct ShadowFrame {
    /// The draw's particle buffer (read).
    pub particles: AssetId<ShaderBuffer>,
    /// The draw's shadow buffer (written).
    pub shadow: AssetId<ShaderBuffer>,
    pub params: ShadowUniform,
}

/// This frame's self-shadowing draws (rebuilt every frame, extracted).
#[derive(Resource, Debug, Clone, Default)]
pub struct ShadowFrames(pub Vec<ShadowFrame>);

impl ExtractResource<RenderApp> for ShadowFrames {
    type Source = ShadowFrames;

    fn extract_resource(source: &ShadowFrames) -> Self {
        source.clone()
    }
}

/// Adds the extraction, the pipelines and the pass (a rendering app whose device runs compute
/// shaders); `shader` is `self_shadow.wesl`.
pub fn build(app: &mut App, shader: Handle<Shader>) {
    app.init_resource::<ShadowFrames>();
    if app.get_sub_app(RenderApp).is_none() {
        return;
    }
    app.add_plugins(ExtractResourcePlugin::<ShadowFrames>::default());
    app.sub_app_mut(RenderApp)
        .insert_resource(ShadowShader(shader))
        .init_resource::<ShadowRecords>()
        .add_systems(RenderStartup, init_pipeline)
        .add_systems(Render, prepare.in_set(RenderSystems::PrepareBindGroups))
        .add_systems(
            RenderGraph,
            shadow_pass.after(SimulatePass).before(camera_driver),
        );
}

#[derive(Resource)]
struct ShadowShader(Handle<Shader>);

#[derive(Resource)]
pub(crate) struct ShadowPipeline {
    layout: BindGroupLayoutDescriptor,
    /// `clear`, `bounds`, `splat`, `march`, `apply`.
    entries: [CachedComputePipelineId; 5],
}

impl ShadowPipeline {
    /// Whether the pass's pipelines are compiled (SFX-291: a warming self-shadowing draw waits
    /// for them).
    pub(crate) fn compiled(&self, cache: &PipelineCache) -> bool {
        self.entries
            .iter()
            .all(|id| cache.get_compute_pipeline(*id).is_some())
    }
}

const ENTRIES: [&str; 5] = ["clear", "bounds", "splat", "march", "apply"];

fn init_pipeline(mut commands: Commands, shader: Res<ShadowShader>, cache: Res<PipelineCache>) {
    let layout = BindGroupLayoutDescriptor::new(
        "simple_effects_self_shadow",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                uniform_buffer::<ShadowUniform>(false),
                storage_buffer_read_only_sized(false, None),
                storage_buffer_sized(false, None),
                storage_buffer_sized(false, None),
                storage_buffer_sized(false, None),
            ),
        ),
    );
    let entries = ENTRIES.map(|entry| {
        cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some(format!("simple_effects_self_shadow_{entry}").into()),
            layout: vec![layout.clone()],
            shader: shader.0.clone(),
            entry_point: Some(entry.into()),
            ..default()
        })
    });
    commands.insert_resource(ShadowPipeline { layout, entries });
}

/// One self-shadowing draw's buffers in the render world.
struct ShadowRecord {
    /// The box and the cells' masses.
    work: Buffer,
    /// The cells' transmittances.
    cells_t: Buffer,
    /// Cells per side the two hold.
    cells: u32,
    uniform: UniformBuffer<ShadowUniform>,
    /// The bind group with the particle and shadow buffers it was made with.
    group: Option<(BufferId, BufferId, BindGroup)>,
    /// This frame's pass: cells per side and the slots.
    run: Option<(u32, u32)>,
}

fn storage(device: &RenderDevice, label: &'static str, bytes: u64) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some(label),
        size: bytes.max(16),
        usage: BufferUsages::STORAGE,
        mapped_at_creation: false,
    })
}

impl ShadowRecord {
    fn new(device: &RenderDevice, cells: u32) -> Self {
        let n = u64::from(cells).pow(3);
        ShadowRecord {
            work: storage(device, "simple_effects_shadow_work", (BOX + n) * 4),
            cells_t: storage(device, "simple_effects_shadow_cells", n * 4),
            cells,
            uniform: UniformBuffer::default(),
            group: None,
            run: None,
        }
    }
}

/// The self-shadowing draws' buffers by their shadow buffer.
#[derive(Resource, Default)]
struct ShadowRecords(HashMap<AssetId<ShaderBuffer>, ShadowRecord>);

/// Each frame's uniform and bind group per self-shadowing draw (SFX-211); a draw whose buffers
/// or the pipelines are not there yet is skipped (its shadow buffer keeps what it holds).
fn prepare(
    frames: Res<ShadowFrames>,
    pipeline: Res<ShadowPipeline>,
    cache: Res<PipelineCache>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut records: ResMut<ShadowRecords>,
) {
    let seen: HashSet<AssetId<ShaderBuffer>> = frames.0.iter().map(|f| f.shadow).collect();
    records.0.retain(|id, _| seen.contains(id));
    let ready = pipeline
        .entries
        .iter()
        .all(|id| cache.get_compute_pipeline(*id).is_some());
    for frame in &frames.0 {
        let cells = frame.params.cells;
        let rec = records
            .0
            .entry(frame.shadow)
            .or_insert_with(|| ShadowRecord::new(&device, cells));
        rec.run = None;
        if !ready {
            continue;
        }
        let (Some(particles), Some(shadow)) =
            (buffers.get(frame.particles), buffers.get(frame.shadow))
        else {
            continue;
        };
        if rec.cells != cells {
            *rec = ShadowRecord::new(&device, cells);
        }
        // The shadow buffer's length bounds the slots written.
        let mut params = frame.params;
        params.capacity = params.capacity.min((shadow.buffer.size() / 4) as u32);
        let had = rec.uniform.buffer().map(Buffer::id);
        rec.uniform.set(params);
        rec.uniform.write_buffer(&device, &queue);
        let Some(uniform) = rec.uniform.binding() else {
            continue;
        };
        let fresh = rec.uniform.buffer().map(Buffer::id) != had;
        let (p, s) = (particles.buffer.id(), shadow.buffer.id());
        if fresh
            || !rec
                .group
                .as_ref()
                .is_some_and(|(gp, gs, _)| *gp == p && *gs == s)
        {
            let group = device.create_bind_group(
                "simple_effects_self_shadow",
                &cache.get_bind_group_layout(&pipeline.layout),
                &BindGroupEntries::sequential((
                    uniform,
                    particles.buffer.as_entire_binding(),
                    rec.work.as_entire_binding(),
                    rec.cells_t.as_entire_binding(),
                    shadow.buffer.as_entire_binding(),
                )),
            );
            rec.group = Some((p, s, group));
        }
        rec.run = Some((cells, params.capacity));
    }
}

/// The pass (SFX-211): per draw the box, the splat, the march and the read.
fn shadow_pass(
    mut context: RenderContext,
    records: Res<ShadowRecords>,
    pipeline: Option<Res<ShadowPipeline>>,
    cache: Res<PipelineCache>,
) {
    let Some(pipeline) = pipeline else {
        return;
    };
    let Some(entries) = pipeline
        .entries
        .iter()
        .map(|id| cache.get_compute_pipeline(*id))
        .collect::<Option<Vec<_>>>()
    else {
        return;
    };
    if !records.0.values().any(|r| r.run.is_some()) {
        return;
    }
    let groups =
        |threads: u64| (threads.div_ceil(u64::from(WORKGROUP)) as u32).clamp(1, MAX_WORKGROUPS);
    let mut pass = context
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("simple_effects_self_shadow"),
            ..default()
        });
    for rec in records.0.values() {
        let (Some((cells, slots)), Some((_, _, group))) = (rec.run, rec.group.as_ref()) else {
            continue;
        };
        let n = u64::from(cells).pow(3);
        let slots = u64::from(slots);
        pass.set_bind_group(0, group, &[]);
        for (entry, threads) in entries.iter().zip([BOX + n, slots, slots, n, slots]) {
            pass.set_pipeline(entry);
            pass.dispatch_workgroups(groups(threads), 1, 1);
        }
    }
}

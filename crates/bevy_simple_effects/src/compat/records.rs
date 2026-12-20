//! The pass over birth records (spec docs/spec.md SFX-355), the render world's side: one compute
//! dispatch a frame for all recorded emitters, before the cameras draw. The main world's side
//! is [`crate::records`].

use super::ShaderBuffer;
use super::simulate::SimulatePass;
use bevy::core_pipeline::schedule::camera_driver;
use bevy::platform::collections::AlignedVec;
use bevy::prelude::*;
use bevy::render::render_asset::{RenderAssets, prepare_assets};
use bevy::render::render_resource::binding_types::{
    storage_buffer_read_only_sized, storage_buffer_sized, uniform_buffer,
};
use bevy::render::render_resource::{
    BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, Buffer,
    BufferDescriptor, BufferId, BufferUsages, CachedComputePipelineId, ComputePassDescriptor,
    ComputePipelineDescriptor, PipelineCache, ShaderStages, ShaderType, UniformBuffer,
};
use bevy::render::renderer::{RenderContext, RenderDevice, RenderGraph, RenderQueue};
use bevy::render::storage::GpuShaderBuffer;
use bevy::render::{ExtractSchedule, MainWorld, Render, RenderApp, RenderStartup, RenderSystems};

/// Workgroups in a row of the dispatch (WebGPU allows 65 535 each way).
const COLUMNS: u32 = 1 << 15;

/// A frame's records on their way to the GPU (SFX-355); the memory is used again.
#[derive(Debug, Default)]
pub struct RecordFrame {
    /// The jobs, the births and the chunks, as `records.wesl` reads them.
    pub words: Vec<f32>,
    /// How many `f32`s of it are the frame's.
    pub floats: usize,
    pub run: Run,
    /// The table at the start of the output: each slot's base (SFX-350).
    pub bases: Vec<f32>,
    /// The buffer the pass writes, until it has the frame.
    pub out: Option<AssetId<ShaderBuffer>>,
}

/// What the main world made for the pass this frame (SFX-355).
#[derive(Resource, Debug, Default)]
pub struct RecordUpload {
    pub frame: RecordFrame,
    /// New definitions' tables and the `vec4` each goes to; kept until they are written.
    pub tables: Vec<(u32, Vec<f32>)>,
    /// The `vec4`s all tables take.
    pub tables_vec4s: u32,
}

/// The shader's `Run`.
#[derive(Debug, Clone, Copy, Default, PartialEq, ShaderType)]
pub struct Run {
    pub chunks_at: u32,
    pub births_at: u32,
    pub chunks: u32,
    pub columns: u32,
}

#[derive(Resource)]
struct RecordShader(Handle<Shader>);

#[derive(Resource)]
struct RecordPipeline {
    layout: BindGroupLayoutDescriptor,
    id: CachedComputePipelineId,
}

/// The render world's half of the swap and its buffers.
#[derive(Resource, Default)]
struct RecordPass {
    upload: RecordUpload,
    /// Every table written so far, to write into a larger buffer.
    all: Vec<f32>,
    words: Option<Buffer>,
    tables: Option<Buffer>,
    uniform: UniformBuffer<Run>,
    group: Option<([BufferId; 4], BindGroup)>,
    /// The workgroups of this frame; none: nothing to do.
    run: Option<[u32; 2]>,
}

fn swap(mut main: ResMut<MainWorld>, mut pass: ResMut<RecordPass>) {
    let Some(mut main) = main.get_resource_mut::<RecordUpload>() else {
        return;
    };
    let (main, mine) = (&mut *main, &mut pass.upload);
    mine.tables.append(&mut main.tables);
    mine.tables_vec4s = main.tables_vec4s;
    if main.frame.out.is_some() {
        std::mem::swap(&mut main.frame, &mut mine.frame);
        main.frame.out = None;
    }
}

fn init_pipeline(mut commands: Commands, shader: Res<RecordShader>, cache: Res<PipelineCache>) {
    let layout = BindGroupLayoutDescriptor::new(
        "simple_effects_records",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                uniform_buffer::<Run>(false),
                storage_buffer_read_only_sized(false, None),
                storage_buffer_read_only_sized(false, None),
                storage_buffer_sized(false, None),
            ),
        ),
    );
    let id = cache.queue_compute_pipeline(ComputePipelineDescriptor {
        label: Some("simple_effects_records".into()),
        layout: vec![layout.clone()],
        shader: shader.0.clone(),
        entry_point: Some("records".into()),
        ..default()
    });
    commands.insert_resource(RecordPipeline { layout, id });
}

/// `buffer` with room for `bytes`: itself, or a new one; whether it is new.
fn room<'a>(
    buffer: &'a mut Option<Buffer>,
    label: &'static str,
    bytes: u64,
    device: &RenderDevice,
) -> (&'a Buffer, bool) {
    let fits = buffer.as_ref().is_some_and(|b| b.size() >= bytes);
    if !fits {
        *buffer = None;
    }
    let buffer = buffer.get_or_insert_with(|| {
        device.create_buffer(&BufferDescriptor {
            label: Some(label),
            size: bytes.max(1 << 16).next_power_of_two(),
            usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    });
    (buffer, !fits)
}

/// Writes the first `count` of `floats` into `buffer` at byte `at`, without a copy of them.
fn write(queue: &RenderQueue, buffer: &Buffer, at: u64, floats: &mut Vec<f32>, count: usize) {
    if count == 0 {
        return;
    }
    let memory = AlignedVec::from(std::mem::take(floats));
    queue.write_buffer(buffer, at, &memory[..count * size_of::<f32>()]);
    *floats = memory.into_vec();
}

/// The frame into the GPU's buffers. Until the pass is compiled nothing is written, so the
/// output stays empty; the tables wait.
fn prepare(
    mut pass: ResMut<RecordPass>,
    pipeline: Res<RecordPipeline>,
    cache: Res<PipelineCache>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    let pass = &mut *pass;
    pass.run = None;
    let Some(out) = pass.upload.frame.out.take() else {
        return;
    };
    if cache.get_compute_pipeline(pipeline.id).is_none() {
        return;
    }
    let Some(gpu) = buffers.get(out) else {
        return;
    };
    let frame = &mut pass.upload.frame;
    let bases = frame.bases.len();
    if gpu.buffer.size() < (bases * size_of::<f32>()) as u64 {
        return;
    }
    write(&queue, &gpu.buffer, 0, &mut frame.bases, bases);
    if frame.run.chunks == 0 {
        return;
    }
    let bytes = u64::from(pass.upload.tables_vec4s) * 16;
    let (tables, new) = room(
        &mut pass.tables,
        "simple_effects_record_tables",
        bytes,
        &device,
    );
    for (at, mut table) in pass.upload.tables.drain(..) {
        let (from, n) = (at as usize * 4, table.len());
        if pass.all.len() < from + n {
            pass.all.resize(from + n, 0.0);
        }
        pass.all[from..from + n].copy_from_slice(&table);
        if !new {
            write(&queue, tables, u64::from(at) * 16, &mut table, n);
        }
    }
    if new {
        // What lies past the tables' end is of tables that are gone.
        let n = (pass.upload.tables_vec4s as usize * 4).min(pass.all.len());
        write(&queue, tables, 0, &mut pass.all, n);
    }
    let bytes = (frame.floats * size_of::<f32>()) as u64;
    let (words, _) = room(&mut pass.words, "simple_effects_records", bytes, &device);
    let floats = frame.floats;
    write(&queue, words, 0, &mut frame.words, floats);
    let chunks = frame.run.chunks;
    pass.uniform.set(Run {
        columns: COLUMNS,
        ..frame.run
    });
    pass.uniform.write_buffer(&device, &queue);
    let (Some(uniform), Some(binding)) = (pass.uniform.buffer(), pass.uniform.binding()) else {
        return;
    };
    let ids = [uniform.id(), words.id(), tables.id(), gpu.buffer.id()];
    if pass.group.as_ref().is_none_or(|(of, _)| *of != ids) {
        let group = device.create_bind_group(
            "simple_effects_records",
            &cache.get_bind_group_layout(&pipeline.layout),
            &BindGroupEntries::sequential((
                binding,
                words.as_entire_binding(),
                tables.as_entire_binding(),
                gpu.buffer.as_entire_binding(),
            )),
        );
        pass.group = Some((ids, group));
    }
    pass.run = Some([chunks.min(COLUMNS), chunks.div_ceil(COLUMNS)]);
}

fn work(
    mut context: RenderContext,
    pass: Res<RecordPass>,
    pipeline: Res<RecordPipeline>,
    cache: Res<PipelineCache>,
) {
    let (Some([x, y]), Some((_, group)), Some(records)) = (
        pass.run,
        pass.group.as_ref(),
        cache.get_compute_pipeline(pipeline.id),
    ) else {
        return;
    };
    let mut pass = context
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("simple_effects_records"),
            ..default()
        });
    pass.set_bind_group(0, group, &[]);
    pass.set_pipeline(records);
    pass.dispatch_workgroups(x, y, 1);
}

/// Adds the pass to a rendering app; `shader` is `records.wesl`.
pub(crate) fn build(app: &mut App, shader: Handle<Shader>) {
    app.init_resource::<RecordUpload>();
    let Some(render) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render
        .insert_resource(RecordShader(shader))
        .init_resource::<RecordPass>()
        .add_systems(RenderStartup, init_pipeline)
        .add_systems(ExtractSchedule, swap)
        .add_systems(
            Render,
            prepare
                .in_set(RenderSystems::PrepareResources)
                .after(prepare_assets::<GpuShaderBuffer>),
        )
        .add_systems(RenderGraph, work.in_set(SimulatePass).before(camera_driver));
}

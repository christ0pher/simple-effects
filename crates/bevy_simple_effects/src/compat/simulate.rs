//! The compute pass that simulates GPU emitters (spec `docs/spec.md` SFX-151), the render
//! world's side: the pipeline of `simulate.wesl`, each draw's buffers and the pass before the
//! cameras draw. The main world's side is `crate::gpu`.

use bevy::core_pipeline::schedule::camera_driver;
use bevy::math::{Mat4, Vec2, Vec4};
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
    ComputePipelineDescriptor, DownlevelFlags, DynamicUniformBuffer, PipelineCache, ShaderStages,
    ShaderType, UniformBuffer,
};
use bevy::render::renderer::{
    RenderAdapter, RenderContext, RenderDevice, RenderGraph, RenderQueue,
};
use bevy::render::storage::{GpuShaderBuffer, ShaderBuffer};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use simple_effects::gpu::{self, Step};
use simple_effects::{SortView, sort};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Slots (and spawn records) per workgroup: `simulate.wesl`'s `@workgroup_size`.
pub const WORKGROUP: u32 = 64;

/// The most workgroups one dispatch has (WebGPU's default limit): 4 194 240 slots, above the
/// core's largest capacity.
pub const MAX_WORKGROUPS: u32 = 65_535;

/// One field of [`StepUniform`]. Mirrors `Field` in `simulate.wesl`.
#[derive(Debug, Clone, Copy, Default, PartialEq, ShaderType)]
pub struct FieldUniform {
    pub kind: u32,
    pub bounds: u32,
    pub row: u32,
    pub seed: u32,
    pub flag: u32,
    pub a: Vec4,
    pub b: Vec4,
    pub c: Vec4,
    pub bounds_a: Vec4,
    pub bounds_b: Vec4,
}

/// One moving obstacle of [`StepUniform`] (SFX-215): its segment's ends (a sphere's both its
/// centre) and radius, its velocity. Mirrors `Obstacle` in `simulate.wesl`.
#[derive(Debug, Clone, Copy, Default, PartialEq, ShaderType)]
pub struct ObstacleUniform {
    /// `a` and the radius.
    pub a: Vec4,
    pub b: Vec4,
    pub velocity: Vec4,
}

/// A step's numbers as the compute shader reads them. Mirrors `Step` in `simulate.wesl`.
#[derive(Debug, Clone, Copy, Default, PartialEq, ShaderType)]
pub struct StepUniform {
    pub transform: Mat4,
    pub inverse: Mat4,
    pub pack: Mat4,
    pub plane: Vec4,
    /// SFX-182: a closed emitter's gravity (xyz) and `K` (w); its `Σ rate·wind` (xyz).
    pub closed: Vec4,
    pub closed_wind: Vec4,
    pub speed_range: Vec2,
    pub dt: f32,
    pub time: f32,
    pub seed: u32,
    pub slots: u32,
    pub count: u32,
    pub spawns: u32,
    /// `1`: every slot is emptied; `2`: a perp facing.
    pub flags: u32,
    pub stride: u32,
    pub custom: u32,
    pub field_count: u32,
    pub response_jitter: f32,
    pub fields: [FieldUniform; gpu::MAX_FIELDS],
    /// SFX-215: the obstacles acting (0 without a response) and the response: push, drag,
    /// reach.
    pub obstacle_count: u32,
    pub obstacle_response: Vec4,
    pub obstacles: [ObstacleUniform; simple_effects::obstacle::MAX_OBSTACLES],
    /// SFX-229: for the spawn records with a replay count: a prewarm's step, the effect's age
    /// after its last step, and the step and age of the update after it; zero without.
    pub replay: Vec4,
}

/// [`StepUniform::flags`]: every slot is emptied before the spawns.
pub const FLAG_RESET: u32 = 1;
/// [`StepUniform::flags`]: the axis is kept and packed.
pub const FLAG_PERP: u32 = 2;
/// [`StepUniform::flags`]: the particles move by the exact flow (SFX-182).
pub const FLAG_CLOSED: u32 = 4;

impl StepUniform {
    /// The core's step (SFX-150) as the shader's uniform.
    pub fn new(step: &Step) -> Self {
        let mut fields = [FieldUniform::default(); gpu::MAX_FIELDS];
        for (to, f) in fields.iter_mut().zip(&step.fields) {
            *to = FieldUniform {
                kind: f.kind,
                bounds: f.bounds,
                row: f.row,
                seed: f.seed,
                flag: f.flag,
                a: f.a,
                b: f.b,
                c: f.c,
                bounds_a: f.bounds_a,
                bounds_b: f.bounds_b,
            };
        }
        // SFX-215: the obstacles, only with a response.
        let mut obstacles = [ObstacleUniform::default(); simple_effects::obstacle::MAX_OBSTACLES];
        let mut obstacle_count = 0;
        if step.obstacle_response.is_some() {
            for (to, o) in obstacles.iter_mut().zip(&step.obstacles) {
                let (a, b, r) = o.segment();
                *to = ObstacleUniform {
                    a: a.extend(r),
                    b: b.extend(0.0),
                    velocity: o.velocity.extend(0.0),
                };
                obstacle_count += 1;
            }
        }
        StepUniform {
            transform: Mat4::from(step.transform),
            inverse: Mat4::from(step.inverse),
            pack: Mat4::from(step.pack),
            plane: step.plane.extend(0.0),
            closed: step.closed.map_or(Vec4::ZERO, |c| c.gravity.extend(c.k)),
            closed_wind: step.closed.map_or(Vec4::ZERO, |c| c.wind.extend(0.0)),
            speed_range: Vec2::new(step.speed_range.0, step.speed_range.1),
            dt: step.dt,
            time: step.time,
            seed: step.seed,
            slots: step.slots,
            count: step.count,
            spawns: step.spawns,
            flags: u32::from(step.reset) * FLAG_RESET
                + u32::from(step.perp) * FLAG_PERP
                + u32::from(step.closed.is_some()) * FLAG_CLOSED,
            stride: step.stride,
            custom: step.custom,
            field_count: step.fields.len().min(gpu::MAX_FIELDS) as u32,
            response_jitter: step.response_jitter,
            fields,
            obstacle_count,
            obstacle_response: step
                .obstacle_response
                .map_or(Vec4::ZERO, |r| Vec4::new(r.push, r.drag, r.reach, 0.0)),
            obstacles,
            replay: if step.replay_dt > 0.0 {
                Vec4::new(step.replay_dt, step.replay_time, step.dt, step.time)
            } else {
                Vec4::ZERO
            },
        }
    }
}

/// The sort pass's numbers (SFX-188). Mirrors `SortParams` in `sort.wesl`.
#[derive(Debug, Clone, Copy, Default, PartialEq, ShaderType)]
pub struct SortParamsUniform {
    /// A perspective view's eye or an orthographic one's forward.
    pub view: Vec4,
    /// `1`: orthographic.
    pub ortho: u32,
    pub drawn: u32,
    pub n: u32,
    pub stride: u32,
}

impl SortParamsUniform {
    pub fn new(view: SortView, drawn: u32, stride: u32) -> Self {
        let (v, ortho) = match view {
            SortView::Perspective { eye } => (eye, 0),
            SortView::Orthographic { forward } => (forward, 1),
        };
        SortParamsUniform {
            view: Vec4::new(v.x, v.y, v.z, 0.0),
            ortho,
            drawn,
            n: sort::bitonic_size(drawn),
            stride,
        }
    }
}

/// One stage of the bitonic network (SFX-188). Mirrors `Stage` in `sort.wesl`.
#[derive(Debug, Clone, Copy, Default, PartialEq, ShaderType)]
pub struct SortStageUniform {
    pub j: u32,
    pub k: u32,
    pub pad0: u32,
    pub pad1: u32,
}

/// One GPU emitter's frame on its way to the render world (SFX-148).
#[derive(Debug, Clone)]
pub struct SimFrame {
    /// The draw's particle buffer (what the material reads and the pass packs into).
    pub buffer: AssetId<ShaderBuffer>,
    /// The emitter's slots.
    pub capacity: u32,
    pub step: StepUniform,
    /// The spawn records, [`gpu::SPAWN_VEC4S`] `vec4`s each.
    pub spawns: Vec<f32>,
    pub tables: Arc<Vec<f32>>,
    /// SFX-188: the view its particles are sorted for, when its emitter sorts.
    pub sort: Option<SortView>,
    /// SFX-286: nothing to run (no slot visited, no spawn, no reset): the draw's buffers and
    /// what waits for its next pass are kept, no uniform is written, no step or sort runs.
    pub idle: bool,
}

impl SimFrame {
    /// The idle frame of the draw of `buffer` (SFX-286), its `tables` shared.
    pub fn idle(buffer: AssetId<ShaderBuffer>, capacity: u32, tables: Arc<Vec<f32>>) -> Self {
        SimFrame {
            buffer,
            capacity,
            step: StepUniform::default(),
            spawns: Vec::new(),
            tables,
            sort: None,
            idle: true,
        }
    }
}

/// The frames of this frame's GPU emitters (rebuilt every frame, extracted).
#[derive(Resource, Debug, Clone, Default)]
pub struct SimFrames(pub Vec<SimFrame>);

impl ExtractResource<RenderApp> for SimFrames {
    type Source = SimFrames;

    fn extract_resource(source: &SimFrames) -> Self {
        source.clone()
    }
}

/// Whether the compute pipeline is compiled, so the pass runs (SFX-151): shared by the main and
/// the render world. Until then the draws' frames wait.
#[derive(Resource, Debug, Clone, Default)]
pub struct SimReady(Arc<AtomicBool>);

impl SimReady {
    pub fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Whether the device runs compute shaders (the adapter's capability and limits, as Bevy's own
/// GPU preprocessing asks).
pub fn supported(app: &App) -> bool {
    let world = app.world();
    let (Some(adapter), Some(device)) = (
        world.get_resource::<RenderAdapter>(),
        world.get_resource::<RenderDevice>(),
    ) else {
        return false;
    };
    adapter
        .get_downlevel_capabilities()
        .flags
        .contains(DownlevelFlags::COMPUTE_SHADERS)
        && device.limits().max_compute_workgroup_storage_size != 0
}

/// Adds the extraction, the pipeline and the pass (a rendering app); `shader` is
/// `simulate.wesl`, `sort_shader` `sort.wesl`.
pub fn build(app: &mut App, shader: Handle<Shader>, sort_shader: Handle<Shader>) {
    app.init_resource::<SimFrames>().init_resource::<SimReady>();
    if app.get_sub_app(RenderApp).is_none() {
        return;
    }
    let ready = app.world().resource::<SimReady>().clone();
    app.add_plugins(ExtractResourcePlugin::<SimFrames>::default());
    app.sub_app_mut(RenderApp)
        .insert_resource(ready)
        .insert_resource(SimShader(shader, sort_shader))
        .init_resource::<SimRecords>()
        .init_resource::<SortStages>()
        .add_systems(RenderStartup, init_pipeline)
        .add_systems(Render, prepare.in_set(RenderSystems::PrepareBindGroups))
        .add_systems(
            RenderGraph,
            simulate.in_set(SimulatePass).before(camera_driver),
        );
}

/// The GPU emitters' pass in the render graph (SFX-151): what reads their particles (the
/// self-shadow's pass, SFX-211) runs after it.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SimulatePass;

#[derive(Resource)]
struct SimShader(Handle<Shader>, Handle<Shader>);

#[derive(Resource)]
pub(crate) struct SimPipeline {
    layout: BindGroupLayoutDescriptor,
    step: CachedComputePipelineId,
    spawn: CachedComputePipelineId,
    sort_layout: BindGroupLayoutDescriptor,
    keys: CachedComputePipelineId,
    bitonic: CachedComputePipelineId,
    gather: CachedComputePipelineId,
}

impl SimPipeline {
    /// The step's and spawn's pipelines: the pass runs once they are compiled.
    fn simulation(&self) -> [CachedComputePipelineId; 2] {
        [self.step, self.spawn]
    }

    /// Whether the step's and spawn's pipelines are compiled (SFX-291: a warming GPU draw waits
    /// for them).
    pub(crate) fn compiled(&self, cache: &PipelineCache) -> bool {
        self.simulation()
            .iter()
            .all(|id| cache.get_compute_pipeline(*id).is_some())
    }

    /// The sort's (SFX-188): until they are compiled, frames pack unsorted.
    fn sorting(&self) -> [CachedComputePipelineId; 3] {
        [self.keys, self.bitonic, self.gather]
    }
}

/// The bitonic network's stages (SFX-188) as dynamic uniforms, one each, for the largest `n` a
/// draw has needed; a smaller network uses the first of them.
#[derive(Resource, Default)]
struct SortStages {
    buffer: DynamicUniformBuffer<SortStageUniform>,
    offsets: Vec<u32>,
    n: u32,
}

impl SortStages {
    /// Holds the stages of `n` entries (grown, never shrunk); whether the buffer is new.
    fn hold(&mut self, n: u32, device: &RenderDevice, queue: &RenderQueue) -> bool {
        if n <= self.n {
            return false;
        }
        self.buffer.clear();
        self.offsets = sort::bitonic_stages(n)
            .into_iter()
            .map(|(j, k)| self.buffer.push(&SortStageUniform { j, k, ..default() }))
            .collect();
        self.buffer.write_buffer(device, queue);
        self.n = n;
        true
    }
}

fn init_pipeline(mut commands: Commands, shader: Res<SimShader>, cache: Res<PipelineCache>) {
    let layout = BindGroupLayoutDescriptor::new(
        "simple_effects_simulate",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                uniform_buffer::<StepUniform>(false),
                storage_buffer_sized(false, None),
                storage_buffer_sized(false, None),
                storage_buffer_read_only_sized(false, None),
                storage_buffer_read_only_sized(false, None),
            ),
        ),
    );
    let pipeline = |entry: &'static str| {
        cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some(format!("simple_effects_{entry}").into()),
            layout: vec![layout.clone()],
            shader: shader.0.clone(),
            entry_point: Some(entry.into()),
            ..default()
        })
    };
    let (step, spawn) = (pipeline("step"), pipeline("spawn"));
    // SFX-188: the sort's passes.
    let sort_layout = BindGroupLayoutDescriptor::new(
        "simple_effects_sort",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                uniform_buffer::<SortParamsUniform>(false),
                uniform_buffer::<SortStageUniform>(true),
                storage_buffer_read_only_sized(false, None),
                storage_buffer_sized(false, None),
                storage_buffer_sized(false, None),
            ),
        ),
    );
    let sort_pipeline = |entry: &'static str| {
        cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some(format!("simple_effects_sort_{entry}").into()),
            layout: vec![sort_layout.clone()],
            shader: shader.1.clone(),
            entry_point: Some(entry.into()),
            ..default()
        })
    };
    let (keys, bitonic, gather) = (
        sort_pipeline("keys"),
        sort_pipeline("bitonic"),
        sort_pipeline("gather"),
    );
    commands.insert_resource(SimPipeline {
        layout,
        step,
        spawn,
        sort_layout,
        keys,
        bitonic,
        gather,
    });
}

/// What waits for a draw's next pass: its frames since the last one, as one.
#[derive(Default)]
struct Pending {
    reset: bool,
    spawns: Vec<f32>,
    slots: u32,
    /// SFX-229: the replay of the frame whose records wait ([`StepUniform::replay`]).
    replay: Vec4,
}

/// One draw's buffers in the render world.
struct SimRecord {
    /// Per slot [`gpu::STATE_VEC4S`] `vec4`s; zeroed when made, so no slot holds a particle.
    state: Buffer,
    spawn: Buffer,
    /// Records `spawn` holds.
    spawn_room: u32,
    tables: Option<(Arc<Vec<f32>>, Buffer)>,
    uniform: UniformBuffer<StepUniform>,
    /// The bind group and the buffer it packs into (the draw's, or the scratch when sorting).
    bind_group: Option<(BufferId, BindGroup)>,
    pending: Pending,
    /// This frame's pass: the slots the step visits and the spawn records.
    run: Option<(u32, u32)>,
    /// SFX-188: what the step packs into when sorting (the draw's size) and the entries.
    scratch: Option<Buffer>,
    entries: Option<Buffer>,
    sort_uniform: UniformBuffer<SortParamsUniform>,
    /// The sort's bind group, with the draw's buffer and the stages' buffer it was made with.
    sort_group: Option<(BufferId, BufferId, BindGroup)>,
    /// This frame's sort: the slots drawn and the entries.
    sort_run: Option<(u32, u32)>,
}

fn storage(device: &RenderDevice, label: &'static str, bytes: u64) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some(label),
        size: bytes.max(16),
        usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// A frame's spawn records joined to those that still wait for a pass (SFX-151): each waiting
/// record first ages by the frame's `dt` along its own velocity (the step it missed, without
/// the fields) and is dropped when its particle's lifetime has ended (the core has freed its
/// slot); then a waiting record whose slot a new record takes is dropped, so no slot is
/// written twice in one pass; then the new records follow. A record with a replay count
/// (SFX-229) waits the same way and is replayed when its pass runs.
pub fn merge_spawns(waiting: &mut Vec<f32>, dt: f32, new: &[f32]) {
    const N: usize = gpu::SPAWN_VEC4S * 4;
    if waiting.is_empty() {
        waiting.extend_from_slice(new);
        return;
    }
    let taken: HashSet<u32> = new
        .as_chunks::<N>()
        .0
        .iter()
        .map(|r| r[11] as u32)
        .collect();
    let mut kept = Vec::with_capacity(waiting.len() + new.len());
    for r in waiting.as_chunks::<N>().0 {
        let age = r[3] + dt;
        if age >= r[7] || taken.contains(&(r[11] as u32)) {
            continue;
        }
        let at = kept.len();
        kept.extend_from_slice(r);
        for k in 0..3 {
            kept[at + k] += r[4 + k] * dt;
        }
        kept[at + 3] = age;
    }
    kept.extend_from_slice(new);
    *waiting = kept;
}

/// `floats` as the device reads them (little-endian).
fn le_bytes(floats: &[f32]) -> Vec<u8> {
    floats.iter().flat_map(|x| x.to_le_bytes()).collect()
}

const SPAWN_BYTES: u64 = (gpu::SPAWN_VEC4S * 16) as u64;

impl SimRecord {
    fn new(device: &RenderDevice, capacity: u32) -> Self {
        let room = capacity.clamp(1, 256);
        SimRecord {
            state: storage(
                device,
                "simple_effects_state",
                u64::from(capacity.max(1)) * (gpu::STATE_VEC4S * 16) as u64,
            ),
            spawn: storage(
                device,
                "simple_effects_spawns",
                u64::from(room) * SPAWN_BYTES,
            ),
            spawn_room: room,
            tables: None,
            uniform: UniformBuffer::default(),
            bind_group: None,
            pending: Pending::default(),
            run: None,
            scratch: None,
            entries: None,
            sort_uniform: UniformBuffer::default(),
            sort_group: None,
            sort_run: None,
        }
    }
}

/// The draws' buffers by their particle buffer.
#[derive(Resource, Default)]
struct SimRecords(HashMap<AssetId<ShaderBuffer>, SimRecord>);

/// Each frame's uploads (SFX-151): the spawn records, the tables when they are new, the step's
/// uniform and the bind group. A draw whose particle buffer or the pipeline is not there yet
/// keeps its frames and runs them as one later.
#[allow(clippy::too_many_arguments)]
fn prepare(
    frames: Res<SimFrames>,
    pipeline: Res<SimPipeline>,
    cache: Res<PipelineCache>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    is_ready: Res<SimReady>,
    mut records: ResMut<SimRecords>,
    mut stages: ResMut<SortStages>,
) {
    let seen: HashSet<AssetId<ShaderBuffer>> = frames.0.iter().map(|f| f.buffer).collect();
    records.0.retain(|id, _| seen.contains(id));
    let ready = pipeline
        .simulation()
        .iter()
        .all(|id| cache.get_compute_pipeline(*id).is_some());
    let sort_ready = pipeline
        .sorting()
        .iter()
        .all(|id| cache.get_compute_pipeline(*id).is_some());
    is_ready.0.store(ready, Ordering::Relaxed);
    for frame in &frames.0 {
        let rec = records
            .0
            .entry(frame.buffer)
            .or_insert_with(|| SimRecord::new(&device, frame.capacity));
        rec.run = None;
        rec.sort_run = None;
        // SFX-286: an idle frame changes nothing the GPU holds.
        if frame.idle {
            continue;
        }
        if frame.step.flags & FLAG_RESET != 0 {
            // A reset empties what waited before it.
            rec.pending.spawns.clear();
            rec.pending.reset = true;
            rec.pending.replay = Vec4::ZERO;
        }
        // SFX-229: replayed records keep their own frame's replay while they wait.
        if frame.step.replay.x > 0.0 {
            rec.pending.replay = frame.step.replay;
        }
        merge_spawns(&mut rec.pending.spawns, frame.step.dt, &frame.spawns);
        rec.pending.slots = rec.pending.slots.max(frame.step.slots);
        let Some(draw) = buffers.get(frame.buffer) else {
            continue;
        };
        if !ready {
            continue;
        }
        let pending = std::mem::take(&mut rec.pending);
        let spawns = (pending.spawns.len() / (gpu::SPAWN_VEC4S * 4)) as u32;
        let mut fresh = false;
        if spawns > rec.spawn_room {
            rec.spawn_room = spawns.next_power_of_two();
            rec.spawn = storage(
                &device,
                "simple_effects_spawns",
                u64::from(rec.spawn_room) * SPAWN_BYTES,
            );
            fresh = true;
        }
        if spawns > 0 {
            queue.write_buffer(&rec.spawn, 0, &le_bytes(&pending.spawns));
        }
        if !rec
            .tables
            .as_ref()
            .is_some_and(|(held, _)| Arc::ptr_eq(held, &frame.tables))
        {
            let bytes = (frame.tables.len() * 4) as u64;
            let buffer = match rec.tables.take() {
                Some((_, buffer)) if buffer.size() == bytes.max(16) => buffer,
                _ => {
                    fresh = true;
                    storage(&device, "simple_effects_tables", bytes)
                }
            };
            queue.write_buffer(&buffer, 0, &le_bytes(&frame.tables));
            rec.tables = Some((frame.tables.clone(), buffer));
        }
        let mut step = frame.step;
        step.slots = pending.slots;
        step.spawns = spawns;
        step.replay = pending.replay;
        if pending.reset {
            step.flags |= FLAG_RESET;
            step.slots = frame.capacity;
        }
        let had_uniform = rec.uniform.buffer().map(Buffer::id);
        rec.uniform.set(step);
        rec.uniform.write_buffer(&device, &queue);
        fresh |= rec.uniform.buffer().map(Buffer::id) != had_uniform;
        // SFX-188: sorting, the step packs into the scratch buffer and the sort fills the draw's.
        let sort_view = frame.sort.filter(|_| sort_ready);
        if sort_view.is_some() {
            let size = draw.buffer.size();
            if rec.scratch.as_ref().is_none_or(|b| b.size() != size) {
                rec.scratch = Some(device.create_buffer(&BufferDescriptor {
                    label: Some("simple_effects_sort_scratch"),
                    size,
                    usage: BufferUsages::STORAGE,
                    mapped_at_creation: false,
                }));
                rec.sort_group = None;
            }
            let room = u64::from(sort::bitonic_size(frame.capacity)) * 8;
            if rec.entries.as_ref().is_none_or(|b| b.size() != room) {
                rec.entries = Some(storage(&device, "simple_effects_sort_entries", room));
                rec.sort_group = None;
            }
        }
        let (Some(uniform), Some((_, tables))) = (rec.uniform.binding(), rec.tables.as_ref())
        else {
            continue;
        };
        let draw_id = draw.buffer.id();
        let target = match (&sort_view, &rec.scratch) {
            (Some(_), Some(scratch)) => scratch,
            _ => &draw.buffer,
        };
        let target_id = target.id();
        if fresh
            || !rec
                .bind_group
                .as_ref()
                .is_some_and(|(id, _)| *id == target_id)
        {
            let group = device.create_bind_group(
                "simple_effects_simulate",
                &cache.get_bind_group_layout(&pipeline.layout),
                &BindGroupEntries::sequential((
                    uniform,
                    rec.state.as_entire_binding(),
                    target.as_entire_binding(),
                    rec.spawn.as_entire_binding(),
                    tables.as_entire_binding(),
                )),
            );
            rec.bind_group = Some((target_id, group));
        }
        rec.run = Some((step.slots, spawns));
        if let (Some(view), Some(scratch), Some(entries)) =
            (sort_view, rec.scratch.as_ref(), rec.entries.as_ref())
        {
            let params = SortParamsUniform::new(view, step.count, step.stride);
            let new_stages = stages.hold(params.n, &device, &queue);
            let had = rec.sort_uniform.buffer().map(Buffer::id);
            rec.sort_uniform.set(params);
            rec.sort_uniform.write_buffer(&device, &queue);
            let (Some(sort_uniform), Some(stage_binding), Some(stage_buffer)) = (
                rec.sort_uniform.binding(),
                stages.buffer.binding(),
                stages.buffer.buffer(),
            ) else {
                continue;
            };
            let stage_id = stage_buffer.id();
            if new_stages
                || rec.sort_uniform.buffer().map(Buffer::id) != had
                || !rec
                    .sort_group
                    .as_ref()
                    .is_some_and(|(d, s, _)| *d == draw_id && *s == stage_id)
            {
                let group = device.create_bind_group(
                    "simple_effects_sort",
                    &cache.get_bind_group_layout(&pipeline.sort_layout),
                    &BindGroupEntries::sequential((
                        sort_uniform,
                        stage_binding,
                        scratch.as_entire_binding(),
                        entries.as_entire_binding(),
                        draw.buffer.as_entire_binding(),
                    )),
                );
                rec.sort_group = Some((draw_id, stage_id, group));
            }
            rec.sort_run = Some((params.drawn, params.n));
        }
    }
}

/// The pass (SFX-151): per draw the step over its slots, then its spawns.
fn simulate(
    mut context: RenderContext,
    records: Res<SimRecords>,
    stages: Res<SortStages>,
    pipeline: Option<Res<SimPipeline>>,
    cache: Res<PipelineCache>,
) {
    let Some(pipeline) = pipeline else {
        return;
    };
    let (Some(step), Some(spawn)) = (
        cache.get_compute_pipeline(pipeline.step),
        cache.get_compute_pipeline(pipeline.spawn),
    ) else {
        return;
    };
    let sorting = (
        cache.get_compute_pipeline(pipeline.keys),
        cache.get_compute_pipeline(pipeline.bitonic),
        cache.get_compute_pipeline(pipeline.gather),
    );
    if !records.0.values().any(|r| r.run.is_some()) {
        return;
    }
    let mut pass = context
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("simple_effects_simulate"),
            ..default()
        });
    for rec in records.0.values() {
        let (Some((slots, spawns)), Some((_, group))) = (rec.run, rec.bind_group.as_ref()) else {
            continue;
        };
        pass.set_bind_group(0, group, &[]);
        pass.set_pipeline(step);
        // At least one workgroup: its first invocation writes the buffer's header.
        pass.dispatch_workgroups(slots.div_ceil(WORKGROUP).clamp(1, MAX_WORKGROUPS), 1, 1);
        if spawns > 0 {
            pass.set_pipeline(spawn);
            pass.dispatch_workgroups(spawns.div_ceil(WORKGROUP).min(MAX_WORKGROUPS), 1, 1);
        }
        // SFX-188: keys, the network's stages, the gather into the draw's buffer.
        let (Some((drawn, n)), Some((_, _, group)), (Some(keys), Some(bitonic), Some(gather))) =
            (rec.sort_run, rec.sort_group.as_ref(), sorting)
        else {
            continue;
        };
        let groups = |threads: u32| threads.div_ceil(WORKGROUP).clamp(1, MAX_WORKGROUPS);
        pass.set_bind_group(0, group, &[stages.offsets[0]]);
        pass.set_pipeline(keys);
        pass.dispatch_workgroups(groups(n), 1, 1);
        pass.set_pipeline(bitonic);
        for offset in &stages.offsets[..sort::bitonic_stage_count(n)] {
            pass.set_bind_group(0, group, &[*offset]);
            pass.dispatch_workgroups(groups(n / 2), 1, 1);
        }
        pass.set_bind_group(0, group, &[stages.offsets[0]]);
        pass.set_pipeline(gather);
        pass.dispatch_workgroups(groups(drawn), 1, 1);
    }
}

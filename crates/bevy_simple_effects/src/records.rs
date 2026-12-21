//! Emitters drawn from their birth records (spec docs/spec.md SFX-354, SFX-355), the main
//! world's side: with [`RecordBirths`] on, what a frame's recorded emitters hand to the one
//! compute pass that works out their particles ([`crate::compat::records`], `records.wesl`).

use crate::compat::ShaderBuffer;
use crate::compat::records::{RecordUpload, Run};
use crate::merged::{Member, MemberKey};
use crate::{EffectState, ParticleEffect, compat};
use bevy::ecs::system::SystemParam;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::tasks::ComputeTaskPool;
use simple_effects::record::{BIRTH_FLOATS, CHUNK, Records, Table};
use simple_effects::{EffectDef, SharedSlots, table_vec4s};
use std::sync::{Arc, Weak};

/// Whether the emitters that can be ([`simple_effects::record::recordable`]) are drawn from
/// their birth records (SFX-354); off by default. It needs [`crate::MergeDraws`], a rendering
/// app and a device with compute shaders, and is set off without them. An effect made before it
/// changes is built anew.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq, Reflect)]
#[reflect(Resource, Debug, Default, PartialEq)]
pub struct RecordBirths(pub bool);

/// The buffer the pass writes every recorded particle into, and its draws' slots (as SFX-350).
#[derive(Resource, Default)]
pub(crate) struct RecordParticles {
    buffer: Option<Handle<ShaderBuffer>>,
    slots: SharedSlots,
    /// The buffer's size in `vec4`s.
    size: u64,
    /// Said once: a draw did not fit what the device binds.
    warned: bool,
}

impl RecordParticles {
    /// The buffer and a new draw's slot in it.
    pub(crate) fn take(
        &mut self,
        buffers: &mut Assets<ShaderBuffer>,
    ) -> (Handle<ShaderBuffer>, u32) {
        let buffer = self.buffer.get_or_insert_with(|| {
            self.size = simple_effects::MIN_SHARED_VEC4S;
            buffers.add(compat::shared_buffer(self.size))
        });
        (buffer.clone(), self.slots.take())
    }

    pub(crate) fn give_back(&mut self, slot: u32) {
        self.slots.give_back(slot);
    }
}

/// One emitter's table and where it lies among them all.
struct Placed {
    of: Weak<EffectDef>,
    table: Table,
    at: u32,
}

/// Every running definition's tables (SFX-355), by the definition's address and the emitter (its
/// `Weak` keeps the address from being given to another).
#[derive(Resource, Default)]
pub(crate) struct RecordTables {
    placed: HashMap<(usize, usize), Placed>,
    used: u32,
    /// Try again to drop some only past this many `vec4`s.
    tidy_at: u32,
}

/// The tables may take this many `vec4`s (16 MiB) before the ones no effect runs are dropped.
const TABLES_KEPT: u32 = 1 << 20;

impl RecordTables {
    fn key(def: &Arc<EffectDef>, e: usize) -> (usize, usize) {
        (Arc::as_ptr(def) as usize, e)
    }

    fn get(&self, def: &Arc<EffectDef>, e: usize) -> Option<&Placed> {
        self.placed.get(&Self::key(def, e))
    }

    fn make(&mut self, def: &Arc<EffectDef>, e: usize, upload: &mut RecordUpload) {
        let table = Table::of(&def.emitters[e]);
        let at = self.used;
        self.used += (table.data.len() / 4) as u32;
        upload.tables.push((at, table.data.clone()));
        upload.tables_vec4s = self.used;
        let of = Arc::downgrade(def);
        self.placed
            .insert(Self::key(def, e), Placed { of, table, at });
    }

    /// The tables no effect runs any more out, the others moved together.
    fn tidy(&mut self, upload: &mut RecordUpload) {
        if self.used <= self.tidy_at.max(TABLES_KEPT) {
            return;
        }
        self.placed.retain(|_, p| p.of.strong_count() > 0);
        self.used = 0;
        upload.tables.clear();
        for p in self.placed.values_mut() {
            p.at = self.used;
            self.used += (p.table.data.len() / 4) as u32;
            upload.tables.push((p.at, p.table.data.clone()));
        }
        upload.tables_vec4s = self.used;
        self.tidy_at = self.used * 2;
    }
}

/// One group entity's recorded emitters this frame: `keys[from..to]` of the merged plan.
pub(crate) struct RecordBlock {
    pub slot: u32,
    pub from: usize,
    pub to: usize,
}

/// What the recorded blocks are written with.
#[derive(SystemParam)]
pub(crate) struct Recording<'w> {
    particles: ResMut<'w, RecordParticles>,
    tables: ResMut<'w, RecordTables>,
    upload: ResMut<'w, RecordUpload>,
}

impl RecordParticles {
    /// Makes the output large enough for `vec4s` of particles and their headers, before the
    /// frame's extraction (the one change of an asset).
    pub(crate) fn fit(&mut self, vec4s: usize, buffers: &mut Assets<ShaderBuffer>, most: u64) {
        let Some(buffer) = &self.buffer else {
            return;
        };
        let want = (table_vec4s(self.slots.highest()) + vec4s) as u64;
        let size = simple_effects::shared_vec4s(self.size, want, most);
        if size != self.size
            && let Some(mut target) = buffers.get_mut(buffer)
        {
            *target = compat::shared_buffer(size);
            self.size = size;
        }
    }
}

impl Recording<'_> {
    /// SFX-355: the frame's jobs, births and chunks written for the pass.
    pub(crate) fn write(
        &mut self,
        members: &[Member],
        keys: &[MemberKey],
        blocks: &[RecordBlock],
        effects: &Query<&EffectState>,
    ) {
        let Some(out) = self.particles.buffer.as_ref().map(Handle::id) else {
            return;
        };
        let (tables, upload) = (&mut *self.tables, &mut *self.upload);
        tables.tidy(upload);
        let find = |m: &Member| {
            let state = &effects.get(m.effect).ok()?.0;
            Some((state.running(), state.records(m.emitter)?))
        };
        for block in blocks {
            for key in &keys[block.from..block.to] {
                let m = &members[key.2 as usize];
                if let Some((def, _)) = find(m)
                    && tables.get(def, m.emitter).is_none()
                {
                    tables.make(def, m.emitter, upload);
                }
            }
        }
        let frame = &mut upload.frame;
        let table = table_vec4s(self.particles.slots.highest());
        frame.bases.clear();
        frame.bases.resize(table * 4, 0.0);
        // Where everything goes; a block that does not fit the output is left out.
        let mut base = table;
        let (mut births, mut jobs) = (0, 0);
        let mut chunks: Vec<[u32; 3]> = Vec::with_capacity(keys.len() + blocks.len());
        let mut parts: Vec<Part> = Vec::with_capacity(keys.len());
        let mut all = true;
        for block in blocks {
            let of = keys[block.from..block.to]
                .iter()
                .map(|k| &members[k.2 as usize]);
            let (first, header) = (parts.len(), base);
            let (chunk, at, held) = (chunks.len(), jobs, births);
            chunks.push([u32::MAX, header as u32, 0]);
            base += 1;
            for m in of {
                let Some((def, records)) = find(m) else {
                    continue;
                };
                let Some(placed) = tables.get(def, m.emitter) else {
                    continue;
                };
                let live = records.live() as u32;
                for first in (0..live).step_by(CHUNK as usize) {
                    chunks.push([jobs as u32, first, (live - first).min(CHUNK)]);
                }
                parts.push(Part {
                    records,
                    member: m,
                    placed,
                    births: births as u32,
                    out: base as u32,
                });
                births += records.live();
                jobs += records.job().vec4s();
                base += records.live() * m.stride as usize;
            }
            if base as u64 > self.particles.size {
                all = false;
                parts.truncate(first);
                chunks.truncate(chunk);
                (base, jobs, births) = (header, at, held);
                continue;
            }
            chunks[chunk][2] = (births - held) as u32;
            frame.bases[block.slot as usize] = f32::from_bits(header as u32);
        }
        if !all && !self.particles.warned {
            self.particles.warned = true;
            warn!(
                "bevy_simple_effects: more particles than one storage buffer of this device \
                 holds ({} vec4s): some effects are not drawn",
                self.particles.size
            );
        }
        let chunks_at = jobs + births * BIRTH_FLOATS / 4;
        frame.run = Run {
            chunks_at: chunks_at as u32,
            births_at: jobs as u32,
            chunks: chunks.len() as u32,
            columns: 0,
        };
        frame.floats = (chunks_at + chunks.len()) * 4;
        if frame.words.len() < frame.floats {
            frame.words.resize(frame.floats.next_power_of_two(), 0.0);
        }
        let (to_jobs, rest) = frame.words.split_at_mut(jobs * 4);
        let (to_births, rest) = rest.split_at_mut(births * BIRTH_FLOATS);
        for ([a, b, n], to) in chunks.into_iter().zip(rest.as_chunks_mut::<4>().0) {
            *to = [f32::from_bits(a), f32::from_bits(b), f32::from_bits(n), 0.0];
        }
        write_parts(&parts, to_jobs, to_births);
        frame.out = Some(out);
    }
}

/// One emitter's job and births to write.
struct Part<'a> {
    records: &'a Records,
    member: &'a Member,
    placed: &'a Placed,
    births: u32,
    out: u32,
}

impl Part<'_> {
    /// The `f32`s of its job and of its births.
    fn floats(&self) -> (usize, usize) {
        (
            self.records.job().vec4s() * 4,
            self.records.live() * BIRTH_FLOATS,
        )
    }

    fn write(&self, job: &mut [f32], births: &mut [f32]) {
        let plane = self
            .member
            .plane
            .map(simple_effects::glam::Vec3::from_array);
        self.records.job().write(
            job,
            &self.placed.table,
            self.placed.at,
            self.births,
            self.out,
            plane,
        );
        let held = self.records.births();
        let to = births.as_chunks_mut::<BIRTH_FLOATS>().0;
        match &self.member.order {
            // SFX-186: back to front.
            Some(order) => {
                for (i, to) in order.iter().zip(to) {
                    held[*i as usize].write(to);
                }
            }
            None => {
                for (b, to) in held.iter().zip(to) {
                    b.write(to);
                }
            }
        }
    }
}

/// Emitters a task writes at least.
const TASK_PARTS: usize = 512;

/// The parts written, each into its own place, on the compute threads when there are many.
fn write_parts(parts: &[Part], mut jobs: &mut [f32], mut births: &mut [f32]) {
    let one = |parts: &[Part], mut jobs: &mut [f32], mut births: &mut [f32]| {
        for p in parts {
            let (j, b) = p.floats();
            let (job, rest) = jobs.split_at_mut(j);
            jobs = rest;
            let (to, rest) = births.split_at_mut(b);
            births = rest;
            p.write(job, to);
        }
    };
    let pool = ComputeTaskPool::get();
    let tasks = (parts.len() / TASK_PARTS + 1).min(pool.thread_num());
    if tasks == 1 {
        one(parts, jobs, births);
        return;
    }
    let mut shares = Vec::with_capacity(tasks);
    for mine in parts.chunks(parts.len().div_ceil(tasks)) {
        let (j, b) = mine
            .iter()
            .map(Part::floats)
            .fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        let (my_jobs, rest) = jobs.split_at_mut(j);
        jobs = rest;
        let (my_births, rest) = births.split_at_mut(b);
        births = rest;
        shares.push((mine, my_jobs, my_births));
    }
    pool.scope(|scope| {
        for (mine, jobs, births) in shares {
            scope.spawn(async move { one(mine, jobs, births) });
        }
    });
}

/// An effect built with another [`RecordBirths`] than the app has now is built anew.
pub(crate) fn sync_records(
    on: Res<RecordBirths>,
    mut last: Local<Option<bool>>,
    effects: Query<(Entity, &ParticleEffect, &EffectState)>,
    mut commands: Commands,
) {
    if *last == Some(on.0) {
        return;
    }
    *last = Some(on.0);
    for (entity, effect, state) in &effects {
        if state.0.recording() != on.0 {
            commands.entity(entity).insert(effect.clone());
        }
    }
}

pub(crate) fn build(app: &mut App) {
    bevy::asset::embedded_asset!(app, "records.wesl");
    let shader: Handle<Shader> = bevy::asset::load_embedded_asset!(app, "records.wesl");
    crate::compat::records::build(app, shader);
    app.init_resource::<RecordParticles>()
        .init_resource::<RecordTables>();
}

/// Once the renderer is there: no records without merged draws, or on a device without compute
/// shaders.
pub(crate) fn finish(app: &mut App) {
    let world = app.world();
    let can = world.contains_resource::<RecordParticles>()
        && world
            .get_resource::<crate::MergeDraws>()
            .is_some_and(|m| m.0)
        && crate::compat::simulate::supported(app);
    if app.world().resource::<RecordBirths>().0 && !can {
        app.insert_resource(RecordBirths(false));
    }
}

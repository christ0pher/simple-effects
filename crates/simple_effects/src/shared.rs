//! One buffer for many emitters' batches (spec SFX-350): where each draw's particles lie in a
//! buffer the renderer uploads whole, once a frame, instead of one buffer (and one upload) per
//! draw.
//!
//! # Layout
//!
//! The buffer is an array of `vec4<f32>`s:
//!
//! - **The table** first: one `u32` (its bits in an `f32`) per slot, four to a `vec4`, entry 0
//!   always 0. Entry `s` is slot `s`'s *base*: the `vec4` its header is at, 0 when the slot has
//!   nothing this frame.
//! - Then **the blocks** of the draws written this frame, one after another in the order they
//!   were pushed: a header (the live count's bits, the plane's normal) and the particles in
//!   [the batch layout](crate::batch), as a draw's own buffer holds them from its `vec4` 0 on.
//!
//! The table's `vec4` 0 starts with entry 0, so base 0 reads a live count of 0: an empty draw.
//! Slot 0 is never given out; a draw that keeps a buffer of its own has it, and reads from
//! base 0 without a table ([`SharedBatches::read`] mirrors the shader's `particle_base`).

use crate::batch::RenderBatch;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// The slots of a shared buffer's draws (SFX-350): from 1 up, the lowest free one first, so the
/// table stays as short as the most draws there were at once.
#[derive(Debug, Clone, Default)]
pub struct SharedSlots {
    free: BinaryHeap<Reverse<u32>>,
    highest: u32,
}

impl SharedSlots {
    /// A slot nobody has.
    pub fn take(&mut self) -> u32 {
        match self.free.pop() {
            Some(Reverse(slot)) => slot,
            None => {
                self.highest += 1;
                self.highest
            }
        }
    }

    /// Gives `slot` back (0, no slot, is ignored).
    pub fn give_back(&mut self, slot: u32) {
        if slot != 0 {
            self.free.push(Reverse(slot));
        }
    }

    /// The highest slot ever taken: the table's last entry.
    pub fn highest(&self) -> u32 {
        self.highest
    }
}

/// The `vec4`s of a table of `slots` slots (SFX-350): entry 0 and one per slot, four to a
/// `vec4`.
pub fn table_vec4s(slots: u32) -> usize {
    slots as usize / 4 + 1
}

/// The smallest shared buffer, in `vec4`s (1 MiB): some 16 000 particles.
pub const MIN_SHARED_VEC4S: u64 = 1 << 16;

/// The shared buffer's size in `vec4`s for `want` of them (SFX-350): `prev` while it is enough,
/// else `want` rounded up to a power of two, at least [`MIN_SHARED_VEC4S`]; never above `most`
/// (what the device binds). It never shrinks: a new size makes every draw's bind group anew.
pub fn shared_vec4s(prev: u64, want: u64, most: u64) -> u64 {
    if want <= prev {
        return prev;
    }
    want.max(MIN_SHARED_VEC4S).next_power_of_two().min(most)
}

/// One draw's batch in a merged block (SFX-352).
#[derive(Debug, Clone, Copy)]
pub struct MergedPart<'a> {
    pub batch: &'a RenderBatch,
    /// An axis facing's plane normal in the world (SFX-142), written after each particle.
    pub plane: Option<[f32; 3]>,
    /// The batch is a ribbon's (SFX-123): its last joint gets a cut (SFX-225).
    pub ribbon: bool,
}

/// The distance step a merged draw covers (SFX-352): four to each doubling of the distance.
pub const MERGED_STEPS: f32 = 4.0;

/// The distance step of a draw `depth` away from the camera (SFX-352); all nearer than 1 are one.
pub fn merged_step(depth: f32) -> i32 {
    if depth > 1.0 && depth.is_finite() {
        (depth.log2() * MERGED_STEPS).floor() as i32
    } else {
        0
    }
}

/// The middle of distance step `step` ([`merged_step`]): where its merged draws sort.
pub fn merged_step_depth(step: i32) -> f32 {
    ((step as f32 + 0.5) / MERGED_STEPS).exp2()
}

/// A frame's shared buffer being filled (SFX-350).
#[derive(Debug, Clone, Default)]
pub struct SharedBatches {
    /// What is past `used` says nothing: every block is written whole.
    data: Vec<f32>,
    used: usize,
    most: usize,
}

impl PartialEq for SharedBatches {
    fn eq(&self, other: &Self) -> bool {
        self.data() == other.data() && self.most == other.most
    }
}

/// A merged draw's block to write (SFX-352): its slot and the batches in it.
#[derive(Debug, Clone)]
pub struct MergedBlock<'a> {
    pub slot: u32,
    pub parts: Vec<MergedPart<'a>>,
}

/// One part of a merged block and its place in the shared buffer ([`SharedBatches::lay_out`]).
/// The places do not overlap, so the parts may be written on any threads in any order.
#[derive(Debug)]
pub struct PartWrite<'a> {
    part: MergedPart<'a>,
    to: &'a mut [f32],
}

impl PartWrite<'_> {
    /// How many `f32`s it writes.
    pub fn floats(&self) -> usize {
        self.to.len()
    }

    /// Writes the part's particles.
    pub fn write(self) {
        let PartWrite { part: p, to } = self;
        match p.plane {
            // SFX-142: the plane's normal is the draw's own, so each particle carries it.
            Some(n) => {
                let floats = p.batch.layout().stride_floats();
                for (particle, to) in p
                    .batch
                    .data
                    .chunks_exact(floats)
                    .zip(to.chunks_exact_mut(floats + 4))
                {
                    to[..floats].copy_from_slice(particle);
                    to[floats..].copy_from_slice(&[n[0], n[1], n[2], 0.0]);
                }
            }
            None => to.copy_from_slice(&p.batch.data),
        }
        // SFX-225: the band ends with its last joint, not at the next draw's first.
        if p.ribbon && p.batch.count > 0 {
            to[to.len() - 2] = 1.0;
        }
    }
}

impl MergedPart<'_> {
    fn floats(&self) -> usize {
        self.batch.data.len() + self.plane.map_or(0, |_| self.batch.count as usize * 4)
    }
}

impl SharedBatches {
    /// An empty frame of `slots` slots: the table, every slot without particles. `most` is the
    /// most `vec4`s the buffer may have, `expect` how many to make room for (last frame's).
    pub fn new(slots: u32, most: u64, expect: usize) -> Self {
        let table = table_vec4s(slots);
        SharedBatches {
            data: vec![0.0; expect.max(table) * 4],
            used: table * 4,
            most: usize::try_from(most).unwrap_or(usize::MAX),
        }
    }

    /// An empty frame as [`SharedBatches::new`]'s in `memory`, an earlier frame's
    /// ([`SharedBatches::into_memory`]): only its table is cleared.
    pub fn reuse(slots: u32, most: u64, mut memory: Vec<f32>) -> Self {
        let table = table_vec4s(slots) * 4;
        if memory.len() < table {
            memory.resize(table, 0.0);
        }
        memory[..table].fill(0.0);
        SharedBatches {
            data: memory,
            used: table,
            most: usize::try_from(most).unwrap_or(usize::MAX),
        }
    }

    /// The memory, to be used again ([`SharedBatches::reuse`]), and how many `f32`s of it are
    /// the buffer's data.
    pub fn into_memory(self) -> (Vec<f32>, usize) {
        (self.data, self.used)
    }

    /// Room for `floats` more, and where it starts.
    fn room(&mut self, floats: usize) -> usize {
        let at = self.used;
        self.used += floats;
        if self.used > self.data.len() {
            self.data
                .resize(self.used.max(self.data.len() + self.data.len() / 4), 0.0);
        }
        at
    }

    /// Whether a block of `vec4s` still fits; then its slot's base and its header are written.
    fn begin(&mut self, slot: u32, vec4s: usize, header: [f32; 4]) -> Option<usize> {
        let base = self.vec4s();
        if base + vec4s > self.most || base > u32::MAX as usize {
            return None;
        }
        self.data[slot as usize] = f32::from_bits(base as u32);
        let at = self.room(vec4s * 4);
        self.data[at..at + 4].copy_from_slice(&header);
        Some(at + 4)
    }

    /// Appends `batch` as `slot`'s block, with an axis facing's `plane` normal in its header
    /// (SFX-142). False, and the slot stays empty, when the block does not fit `most`.
    pub fn push(&mut self, slot: u32, batch: &RenderBatch, plane: [f32; 3]) -> bool {
        let header = [f32::from_bits(batch.count), plane[0], plane[1], plane[2]];
        let Some(at) = self.begin(slot, 1 + batch.data.len() / 4, header) else {
            return false;
        };
        self.data[at..at + batch.data.len()].copy_from_slice(&batch.data);
        true
    }

    /// Appends each block's parts, the batches of draws that look the same, as its slot's one
    /// block (SFX-352): their particles one after another in the order given, under one header
    /// with the sum of their live counts. The headers are written; the parts are returned for
    /// the caller to write ([`PartWrite::write`]), each into its own place. A block that does
    /// not fit is left out whole, its slot empty; the second value says whether all did.
    pub fn lay_out<'a>(&'a mut self, blocks: &'a [MergedBlock<'a>]) -> (Vec<PartWrite<'a>>, bool) {
        let floats: usize = blocks
            .iter()
            .map(|b| 4 + b.parts.iter().map(MergedPart::floats).sum::<usize>())
            .sum();
        // One size for all of them: the places are cut from it below.
        let start = self.room(floats);
        self.used = start;
        let mut fit = Vec::with_capacity(blocks.len());
        for b in blocks {
            let count = b.parts.iter().map(|p| p.batch.count).sum();
            let floats: usize = b.parts.iter().map(MergedPart::floats).sum();
            let header = [f32::from_bits(count), 0.0, 0.0, 0.0];
            fit.push(self.begin(b.slot, 1 + floats / 4, header).is_some());
        }
        let mut rest = &mut self.data[start..self.used];
        let mut writes = Vec::with_capacity(blocks.iter().map(|b| b.parts.len()).sum());
        for (b, _) in blocks.iter().zip(&fit).filter(|(_, fits)| **fits) {
            rest = &mut rest[4..];
            for part in &b.parts {
                let (to, after) = rest.split_at_mut(part.floats());
                rest = after;
                writes.push(PartWrite { part: *part, to });
            }
        }
        (writes, fit.iter().all(|f| *f))
    }

    /// The `vec4`s written so far, the table included.
    pub fn vec4s(&self) -> usize {
        self.used / 4
    }

    /// The buffer's data.
    pub fn data(&self) -> &[f32] {
        &self.data[..self.used]
    }

    /// The buffer's data, to hand to the renderer without a copy.
    pub fn into_data(mut self) -> Vec<f32> {
        self.data.truncate(self.used);
        self.data
    }

    /// What the shader reads for a draw of `slot` with `stride` `vec4`s a particle: its live
    /// count, its plane and its particles (`particle_count`, `particle_plane`,
    /// `particle_vec4`).
    pub fn read(data: &[f32], slot: u32, stride: usize) -> (u32, [f32; 3], &[f32]) {
        let base = data[slot as usize].to_bits() as usize * 4;
        let count = data[base].to_bits();
        let plane = [data[base + 1], data[base + 2], data[base + 3]];
        let first = base + 4;
        let particles = if count == 0 {
            &[]
        } else {
            &data[first..first + count as usize * stride * 4]
        };
        (count, plane, particles)
    }
}

//! Drawing an emitter's particles back to front (spec docs/spec.md SFX-186): the order of a
//! packed batch for a view, and the batch in that order. Pure; the effect's own batches stay in
//! the pool's order, only what a renderer draws is reordered.

use crate::{Appearance, Facing, RenderBatch};
use glam::Vec3;

/// Whether an emitter's particles are drawn sorted (SFX-186).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ParticleSort {
    /// In the pool's order, oldest first.
    #[default]
    Off,
    /// The farthest from the camera first, so alpha-blended particles layer by depth.
    BackToFront,
}

/// The view a batch is sorted for (SFX-186).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SortView {
    /// A perspective camera at `eye`: keyed by the squared distance from it.
    Perspective { eye: Vec3 },
    /// An orthographic camera looking along `forward`: keyed by the depth along it.
    Orthographic { forward: Vec3 },
}

impl SortView {
    /// A particle's key at `p`: larger is farther, drawn earlier. A NaN key (from a NaN or
    /// infinite position) is always the positive NaN, above every number, whatever sign the
    /// platform's arithmetic gave it.
    pub fn key(&self, p: Vec3) -> f32 {
        let k = match *self {
            SortView::Perspective { eye } => (p - eye).length_squared(),
            SortView::Orthographic { forward } => p.dot(forward),
        };
        if k.is_nan() { f32::NAN } else { k }
    }
}

/// Whether an emitter of this appearance is drawn sorted: its sort is on and its facing is not
/// a ribbon (a ribbon's order is its band's, SFX-123).
pub fn wants(appearance: &Appearance) -> bool {
    appearance.sort == ParticleSort::BackToFront
        && !matches!(appearance.facing, Facing::Ribbon { .. })
        // SFX-194: opaque mesh particles write depth; their order does not matter.
        && !appearance.mesh.as_ref().is_some_and(|m| m.opaque)
}

/// The batch's particle indices, the farthest first (equal keys by index): a permutation of
/// `0..count`.
pub fn order(batch: &RenderBatch, view: SortView) -> Vec<u32> {
    let stride = batch.layout().stride_floats();
    let n = (batch.count as usize).min(batch.data.len() / stride.max(1));
    let mut keyed: Vec<(f32, u32)> = (0..n)
        .map(|i| {
            let p = &batch.data[i * stride..i * stride + 3];
            (view.key(Vec3::new(p[0], p[1], p[2])), i as u32)
        })
        .collect();
    // Descending by key, equal keys by index: a total order, so no stable sort is needed.
    keyed.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    keyed.into_iter().map(|(_, i)| i).collect()
}

/// The order of particles at `places`, the farthest first (equal keys by index), as [`order`]'s.
pub fn order_of(places: &[Vec3], view: SortView) -> Vec<u32> {
    let mut keyed: Vec<(f32, u32)> = places
        .iter()
        .enumerate()
        .map(|(i, p)| (view.key(*p), i as u32))
        .collect();
    keyed.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    keyed.into_iter().map(|(_, i)| i).collect()
}

/// `batch` with its particles in [`order`] (each particle's `vec4`s moved whole).
pub fn sorted(batch: &RenderBatch, view: SortView) -> RenderBatch {
    let stride = batch.layout().stride_floats();
    let mut data = Vec::with_capacity(batch.data.len());
    for i in order(batch, view) {
        let i = i as usize;
        data.extend_from_slice(&batch.data[i * stride..(i + 1) * stride]);
    }
    RenderBatch {
        emitter: batch.emitter,
        custom: batch.custom,
        axis: batch.axis,
        capacity: batch.capacity,
        count: batch.count,
        data,
        bounds: batch.bounds,
        unbounded: batch.unbounded,
    }
}

/// A key as a `u32` that orders as [`f32::total_cmp`] does, every NaN as the positive NaN
/// (SFX-188): what the GPU sorts by.
pub fn key_bits(key: f32) -> u32 {
    let b = if key.is_nan() {
        f32::NAN.to_bits()
    } else {
        key.to_bits()
    };
    if b & 0x8000_0000 != 0 {
        !b
    } else {
        b | 0x8000_0000
    }
}

/// A dead slot's key bits in the GPU sort: below every key (−∞ is `0x007f_ffff`), above
/// padding (SFX-188).
pub const DEAD_KEY_BITS: u32 = 1;
/// A padding entry's key bits: below everything (SFX-188).
pub const PAD_KEY_BITS: u32 = 0;

/// The entries a GPU sort runs over for `drawn` slots: a power of two, at least 2 (SFX-188).
pub fn bitonic_size(drawn: u32) -> u32 {
    drawn.max(2).next_power_of_two()
}

/// How many stages the network of `n` entries (a power of two) has: `m(m + 1)/2`, `n = 2^m`.
pub fn bitonic_stage_count(n: u32) -> usize {
    let m = n.max(1).trailing_zeros() as usize;
    m * (m + 1) / 2
}

/// The bitonic network's stages for `n` entries (a power of two), in order: `(j, k)` for
/// `k = 2, 4, …, n` and `j = k/2, …, 1` (SFX-188). A smaller `n`'s are the first of a larger's.
pub fn bitonic_stages(n: u32) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut k = 2;
    while k <= n {
        let mut j = k / 2;
        while j >= 1 {
            out.push((j, k));
            j /= 2;
        }
        k *= 2;
    }
    out
}

/// Whether entry `a` goes before `b`: bits descending, then slot ascending.
fn before(a: (u32, u32), b: (u32, u32)) -> bool {
    a.0 > b.0 || (a.0 == b.0 && a.1 < b.1)
}

/// One stage `(j, k)` of the network over `entries` (`(bits, slot)`, a power of two of them),
/// as the shader runs it: thread `t < n/2` compares `lo = 2j·⌊t/j⌋ + t mod j` with `lo + j`,
/// in order when `lo & k == 0`, reversed otherwise.
pub fn bitonic_pass(entries: &mut [(u32, u32)], j: u32, k: u32) {
    let n = entries.len() as u32;
    for t in 0..n / 2 {
        let lo = 2 * j * (t / j) + t % j;
        let hi = lo + j;
        let (a, b) = (entries[lo as usize], entries[hi as usize]);
        let forward = lo & k == 0;
        if before(b, a) == forward && a != b {
            entries.swap(lo as usize, hi as usize);
        }
    }
}

/// Every stage of the network over `entries` (a power of two of them): bits descending, equal
/// bits by slot ascending.
pub fn bitonic_sort(entries: &mut [(u32, u32)]) {
    for (j, k) in bitonic_stages(entries.len() as u32) {
        bitonic_pass(entries, j, k);
    }
}

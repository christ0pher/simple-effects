//! Keyed curves (spec `simple_effects.md` SFX-001..SFX-003, SFX-049..SFX-056): keys sorted by
//! time, each key's interpolation shaping the segment that starts at it (seven blending modes,
//! Hermite and cubic Bézier keys with tangents), a loop mode before the first key and one after
//! the last, and an optional baked sampling table for hot paths.

use glam::{Vec2, Vec3, Vec4};
use std::ops::{Add, Mul, Sub};
use std::sync::Arc;

/// How a segment goes from its first key's value to the next key's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Interp {
    /// Holds the first key's value until the next key.
    Step,
    /// Straight line.
    #[default]
    Linear,
    /// Starts slow: `s = t²`.
    EaseIn,
    /// Ends slow: `s = 1 - (1 - t)²`.
    EaseOut,
    /// Slow at both ends: smoothstep, `s = t²(3 - 2t)`.
    Smooth,
    /// `EaseIn` where the value rises to the next key ([`Lerp::rises`]), else `EaseOut`
    /// (SFX-049).
    EaseByRise,
    /// `EaseIn` where the value falls to the next key, else `EaseOut` (SFX-049).
    EaseByFall,
    /// A cubic Hermite segment from this key's out-slope to the next key's in-slope
    /// ([`Key::tangents`]; automatic: Catmull-Rom). It may overshoot its keys (SFX-050).
    Hermite,
    /// A cubic Bézier segment whose handles leave this key along its out-slope and reach the
    /// next key along its in-slope, each `weight × segment length` long in time; with both
    /// weights `1/3` it is the Hermite segment (SFX-051).
    Bezier,
}

impl Interp {
    /// Every interpolation, in the parameter list's order.
    pub const ALL: [Interp; 9] = [
        Interp::Step,
        Interp::Linear,
        Interp::EaseIn,
        Interp::EaseOut,
        Interp::Smooth,
        Interp::EaseByRise,
        Interp::EaseByFall,
        Interp::Hermite,
        Interp::Bezier,
    ];

    /// The blending modes (every mode but `Hermite` and `Bezier`): what a curve of curves may
    /// blend its inner curves with ([`crate::Curve2::with_blend`]).
    pub const BLENDING: [Interp; 7] = [
        Interp::Step,
        Interp::Linear,
        Interp::EaseIn,
        Interp::EaseOut,
        Interp::Smooth,
        Interp::EaseByRise,
        Interp::EaseByFall,
    ];

    /// The blend factor `s` in `[0, 1]` at the segment fraction `t` in `[0, 1)`.
    /// `EaseByRise`/`EaseByFall` need the values ([`Interp::weight`]): here they are `EaseOut`;
    /// `Hermite` and `Bezier` are not a blend of the two keys: here `Smooth`.
    pub fn shape(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Interp::Step => 0.0,
            Interp::Linear => t,
            Interp::EaseIn => t * t,
            Interp::EaseOut | Interp::EaseByRise | Interp::EaseByFall => {
                let u = 1.0 - t;
                1.0 - u * u
            }
            Interp::Smooth | Interp::Hermite | Interp::Bezier => t * t * (3.0 - 2.0 * t),
        }
        .clamp(0.0, 1.0)
    }

    /// The blend factor at `t` given whether the value `rises` or `falls` from the first key to
    /// the next: [`Interp::shape`], with `EaseByRise` ease-in when it rises and `EaseByFall`
    /// ease-in when it falls, ease-out otherwise (SFX-049).
    pub fn weight(self, t: f32, rises: bool, falls: bool) -> f32 {
        match self {
            Interp::EaseByRise if rises => Interp::EaseIn.shape(t),
            Interp::EaseByFall if falls => Interp::EaseIn.shape(t),
            other => other.shape(t),
        }
    }

    /// Whether the segment blends its two key values, and so stays within them (SFX-002).
    pub fn is_blending(self) -> bool {
        !matches!(self, Interp::Hermite | Interp::Bezier)
    }
}

/// What a curve does before its first key or after its last (SFX-052).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Loop {
    /// Holds the end key's value.
    #[default]
    Clamp,
    /// Repeats the keys' span: `f(x ± span) = f(x)`.
    Repeat,
    /// Repeats the span, each repeat shifted by the last key's value minus the first's, so a
    /// rising curve keeps rising.
    RepeatOffset,
    /// Repeats the span mirrored every other time (forward, backward, forward, …).
    PingPong,
    /// Goes on in a straight line along the end key's slope (the first key's in-slope, the
    /// last key's out-slope).
    Extrapolate,
}

impl Loop {
    /// Every loop mode, in the parameter list's order.
    pub const ALL: [Loop; 5] = [
        Loop::Clamp,
        Loop::Repeat,
        Loop::RepeatOffset,
        Loop::PingPong,
        Loop::Extrapolate,
    ];
}

/// A point `x` outside `[t0, tl]` (on the side `before` says, `tl > t0`) mapped into it by a
/// repeating loop mode (SFX-052; a curve of curves' outer value, SFX-159): the point and the
/// period `n`. `Repeat` and `RepeatOffset` map the point the same way (the offset is the
/// caller's); `PingPong` mirrors it in odd periods. The remainder `fm` of `x − t0` by the span
/// (with its sign) and `n`, the floor of `(x − t0) / span` (one less for a whole negative
/// quotient, whose remainder `0` maps the point onto the last key), are computed in double
/// precision as alchemy's track loop computes them.
pub(crate) fn loop_into(mode: Loop, before: bool, x: f32, t0: f32, tl: f32) -> (f32, i64) {
    let span = tl - t0;
    let rel = x as f64 - t0 as f64;
    let fm = (rel % span as f64) as f32;
    let mut q = (rel as f32) as f64 / span as f64;
    if q < 0.0 {
        q -= 1.0;
    }
    let n = q.trunc() as i64;
    let odd = n & 1 == 1;
    let add = |a: f32, b: f32| (a as f64 + b as f64) as f32;
    let sub = |a: f32, b: f32| (a as f64 - b as f64) as f32;
    let x = match (mode, before) {
        (Loop::PingPong, true) if odd => sub(t0, fm),
        (_, true) => add(fm, tl),
        (Loop::PingPong, false) if odd => sub(tl, fm),
        (_, false) => add(fm, t0),
    };
    (x, n)
}

/// Which end of a curve a loop mode applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum LoopSide {
    Before,
    After,
}

/// Which of a key's two tangents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum TangentSide {
    /// The tangent the segment ending at the key arrives along.
    In,
    /// The tangent the segment starting at the key leaves along.
    Out,
}

/// The tangents a key gets from a rule ([`Curve::set_tangent_preset`], SFX-053).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum TangentPreset {
    /// Automatic: no stored tangents, Catmull-Rom slopes that follow the neighbours as they move.
    Auto,
    /// Both slopes `0`.
    Flat,
    /// The in-slope the secant of the segment before, the out-slope the one after.
    Linear,
    /// The Catmull-Rom slopes stored (they stay when the neighbours move).
    CatmullRom,
}

/// The default Bézier handle weight: a third of the segment (the Hermite segment).
pub const THIRD: f32 = 1.0 / 3.0;

#[cfg(feature = "serde")]
fn third() -> f32 {
    THIRD
}

/// A key's explicit tangents (SFX-050, SFX-051): slopes in value per unit of the curve's input,
/// and the Bézier handles' lengths as a fraction of their segment's length (`0..=1`; Hermite
/// ignores them).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Tangents<T> {
    pub in_slope: T,
    pub out_slope: T,
    /// `1/3` when a data file leaves it out.
    #[cfg_attr(feature = "serde", serde(default = "third"))]
    pub in_weight: f32,
    /// `1/3` when a data file leaves it out.
    #[cfg_attr(feature = "serde", serde(default = "third"))]
    pub out_weight: f32,
}

impl<T> Tangents<T> {
    /// Slopes `in_slope` and `out_slope`, handles a third of their segments.
    pub fn new(in_slope: T, out_slope: T) -> Self {
        Tangents {
            in_slope,
            out_slope,
            in_weight: THIRD,
            out_weight: THIRD,
        }
    }

    /// The same with the Bézier handles' weights.
    pub fn weights(mut self, in_weight: f32, out_weight: f32) -> Self {
        self.in_weight = in_weight;
        self.out_weight = out_weight;
        self
    }
}

/// A value a curve can blend. `lerp` must return a value between `a` and `b` (per component)
/// for `s` in `[0, 1]`; the provided impls clamp so rounding never leaves that range (SFX-002).
/// The arithmetic is what Hermite and Bézier segments, the loop offsets and the slopes need.
pub trait Lerp:
    Copy + Default + Add<Output = Self> + Sub<Output = Self> + Mul<f32, Output = Self>
{
    fn lerp(a: Self, b: Self, s: f32) -> Self;

    /// Whether the value rises from `a` to `b`, for `EaseByRise`/`EaseByFall` (SFX-049): a
    /// scalar `a < b`, a vector by the sum of its components (a colour's brightness).
    fn rises(a: Self, b: Self) -> bool;

    /// The same for a curve of curves' blend between two inner curves' values
    /// ([`crate::Curve2::with_blend`]): `rises` unless a type compares them otherwise.
    fn rises_outer(a: Self, b: Self) -> bool {
        Self::rises(a, b)
    }

    /// Whether every component is finite.
    fn all_finite(self) -> bool;

    /// The largest component's magnitude.
    fn max_abs(self) -> f32;
}

fn lerp_f32(a: f32, b: f32, s: f32) -> f32 {
    // `f32::clamp` with comparisons: it panics on a NaN bound (both keys NaN), this passes the
    // NaN through and is the same as `clamp` otherwise.
    let v = a + (b - a) * s;
    let (lo, hi) = (a.min(b), a.max(b));
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

impl Lerp for f32 {
    fn lerp(a: Self, b: Self, s: f32) -> Self {
        lerp_f32(a, b, s)
    }
    fn rises(a: Self, b: Self) -> bool {
        a < b
    }
    fn all_finite(self) -> bool {
        self.is_finite()
    }
    fn max_abs(self) -> f32 {
        self.abs()
    }
}

impl Lerp for Vec2 {
    fn lerp(a: Self, b: Self, s: f32) -> Self {
        Vec2::new(lerp_f32(a.x, b.x, s), lerp_f32(a.y, b.y, s))
    }
    fn rises(a: Self, b: Self) -> bool {
        a.x + a.y < b.x + b.y
    }
    fn all_finite(self) -> bool {
        self.is_finite()
    }
    fn max_abs(self) -> f32 {
        self.abs().max_element()
    }
}

impl Lerp for Vec3 {
    fn lerp(a: Self, b: Self, s: f32) -> Self {
        Vec3::new(
            lerp_f32(a.x, b.x, s),
            lerp_f32(a.y, b.y, s),
            lerp_f32(a.z, b.z, s),
        )
    }
    fn rises(a: Self, b: Self) -> bool {
        (a.x + a.y) + a.z < (b.x + b.y) + b.z
    }
    fn all_finite(self) -> bool {
        self.is_finite()
    }
    fn max_abs(self) -> f32 {
        self.abs().max_element()
    }
}

impl Lerp for Vec4 {
    fn lerp(a: Self, b: Self, s: f32) -> Self {
        // `lerp_f32` on every component at once (SFX-353).
        let v = a + (b - a) * s;
        let (lo, hi) = (a.min(b), a.max(b));
        let v = Vec4::select(v.cmplt(lo), lo, v);
        Vec4::select(v.cmpgt(hi), hi, v)
    }
    fn rises(a: Self, b: Self) -> bool {
        ((a.x + a.y) + a.z) + a.w < ((b.x + b.y) + b.z) + b.w
    }
    fn all_finite(self) -> bool {
        self.is_finite()
    }
    fn max_abs(self) -> f32 {
        self.abs().max_element()
    }
}

/// One key: a time, a value, the interpolation of the segment that starts here, and its
/// tangents for Hermite and Bézier segments and the `Extrapolate` loop.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Key<T> {
    pub t: f32,
    pub value: T,
    /// `Linear` when a data file leaves it out.
    #[cfg_attr(feature = "serde", serde(default))]
    pub interp: Interp,
    /// Explicit tangents; `None` (and a data file without them) for automatic ones: the
    /// Catmull-Rom slope of the neighbours, the handles a third of their segments (SFX-050).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub tangents: Option<Tangents<T>>,
}

impl<T> Key<T> {
    pub fn new(t: f32, value: T) -> Self {
        Key {
            t,
            value,
            interp: Interp::Linear,
            tangents: None,
        }
    }

    pub fn with(t: f32, value: T, interp: Interp) -> Self {
        Key {
            t,
            value,
            interp,
            tangents: None,
        }
    }

    /// A Hermite key with these slopes.
    pub fn hermite(t: f32, value: T, in_slope: T, out_slope: T) -> Self {
        Key {
            t,
            value,
            interp: Interp::Hermite,
            tangents: Some(Tangents::new(in_slope, out_slope)),
        }
    }

    /// The key with explicit tangents.
    pub fn with_tangents(mut self, tangents: Tangents<T>) -> Self {
        self.tangents = Some(tangents);
        self
    }
}

/// Why a list of keys is not a curve (SFX-003, SFX-024).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveError {
    /// No keys (a curve of curves: no inner curves).
    Empty,
    /// Key `index` (in the given order) has a non-finite time (or outer value).
    NonFiniteTime { index: usize },
}

impl std::fmt::Display for CurveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CurveError::Empty => write!(f, "a curve needs at least one key"),
            CurveError::NonFiniteTime { index } => {
                write!(f, "key {index} has a non-finite time")
            }
        }
    }
}

impl std::error::Error for CurveError {}

/// The most samples a curve's table holds (SFX-055).
pub const MAX_BAKE: u32 = 4096;

/// A curve: one or more keys, sorted by time (stable, so equal times keep their given order),
/// a loop mode on each side and an optional sampling table. A data file writes a curve with
/// both loops `Clamp` and no table as its list of keys, else as a map `{keys, before, after,
/// bake}`; reading one checks it as [`Curve::try_new`] does (SFX-024, SFX-056).
#[derive(Clone)]
pub struct Curve<T> {
    keys: Vec<Key<T>>,
    before: Loop,
    after: Loop,
    /// The table's sample count; `0` none.
    bake: u32,
    /// `bake` samples of the keys over their span, rebuilt by every edit (SFX-055).
    table: Option<Arc<[T]>>,
}

impl<T: PartialEq> PartialEq for Curve<T> {
    /// The keys, the loop modes and the table's size (the table follows from them).
    fn eq(&self, other: &Self) -> bool {
        self.keys == other.keys
            && self.before == other.before
            && self.after == other.after
            && self.bake == other.bake
    }
}

impl<T: std::fmt::Debug> std::fmt::Debug for Curve<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("Curve");
        d.field("keys", &self.keys);
        if self.before != Loop::Clamp || self.after != Loop::Clamp {
            d.field("before", &self.before).field("after", &self.after);
        }
        if self.bake > 0 {
            d.field("bake", &self.bake);
        }
        d.finish()
    }
}

impl<T: Lerp> TryFrom<Vec<Key<T>>> for Curve<T> {
    type Error = CurveError;

    fn try_from(keys: Vec<Key<T>>) -> Result<Self, CurveError> {
        Curve::try_new(keys)
    }
}

impl<T> From<Curve<T>> for Vec<Key<T>> {
    fn from(curve: Curve<T>) -> Self {
        curve.keys
    }
}

/// Where a point outside the keys reads the keys ([`Curve::eval`]'s loop step).
enum Wrapped<T> {
    /// The keys at this point, plus this offset.
    At(f32, Option<T>),
    /// This value.
    Value(T),
}

impl<T: Lerp> Curve<T> {
    /// A curve of `keys`, sorted by time. Panics on no keys or a non-finite key time
    /// ([`Curve::try_new`] returns the error instead).
    pub fn new(keys: Vec<Key<T>>) -> Self {
        match Curve::try_new(keys) {
            Ok(curve) => curve,
            Err(e) => panic!("{e}"),
        }
    }

    /// A curve of `keys`, sorted by time (stable), each explicit tangent's weights held within
    /// `0..=1` (SFX-051); an error on no keys or a non-finite key time (SFX-003, SFX-024). Both
    /// loops `Clamp`, no table.
    pub fn try_new(mut keys: Vec<Key<T>>) -> Result<Self, CurveError> {
        if keys.is_empty() {
            return Err(CurveError::Empty);
        }
        if let Some(index) = keys.iter().position(|k| !k.t.is_finite()) {
            return Err(CurveError::NonFiniteTime { index });
        }
        keys.sort_by(|a, b| a.t.total_cmp(&b.t));
        for t in keys.iter_mut().filter_map(|k| k.tangents.as_mut()) {
            t.in_weight = t.in_weight.clamp(0.0, 1.0);
            t.out_weight = t.out_weight.clamp(0.0, 1.0);
        }
        Ok(Curve {
            keys,
            before: Loop::Clamp,
            after: Loop::Clamp,
            bake: 0,
            table: None,
        })
    }

    /// One key: the same value everywhere.
    pub fn constant(value: T) -> Self {
        Curve::new(vec![Key::new(0.0, value)])
    }

    /// Keys `(t, value)` with one interpolation for every segment.
    pub fn from_points(interp: Interp, points: &[(f32, T)]) -> Self {
        Curve::new(
            points
                .iter()
                .map(|&(t, value)| Key::with(t, value, interp))
                .collect(),
        )
    }

    /// Linear keys `(t, value)`.
    pub fn linear(points: &[(f32, T)]) -> Self {
        Curve::from_points(Interp::Linear, points)
    }

    /// Hermite keys `(t, value)` with automatic (Catmull-Rom) tangents.
    pub fn hermite(points: &[(f32, T)]) -> Self {
        Curve::from_points(Interp::Hermite, points)
    }

    /// The curve with these loop modes before its first key and after its last (SFX-052).
    pub fn with_loops(mut self, before: Loop, after: Loop) -> Self {
        self.before = before;
        self.after = after;
        self
    }

    /// The curve with a table of `samples` (SFX-055; fewer than 2: none; at most [`MAX_BAKE`]).
    pub fn with_bake(mut self, samples: u32) -> Self {
        self.set_bake(samples);
        self
    }

    pub fn keys(&self) -> &[Key<T>] {
        &self.keys
    }

    pub fn before(&self) -> Loop {
        self.before
    }

    pub fn after(&self) -> Loop {
        self.after
    }

    /// The loop mode on `side`.
    pub fn loop_mode(&self, side: LoopSide) -> Loop {
        match side {
            LoopSide::Before => self.before,
            LoopSide::After => self.after,
        }
    }

    /// Sets the loop mode on `side` (SFX-052).
    pub fn set_loop(&mut self, side: LoopSide, mode: Loop) {
        match side {
            LoopSide::Before => self.before = mode,
            LoopSide::After => self.after = mode,
        }
    }

    /// The table's sample count (fewer than 2: none).
    pub fn bake(&self) -> u32 {
        self.bake
    }

    /// Whether the table is in use (a sample count and keys spanning some time).
    pub fn is_baked(&self) -> bool {
        self.table.is_some()
    }

    /// Sets the table's sample count (SFX-055): fewer than 2 make no table; at most
    /// [`MAX_BAKE`].
    pub fn set_bake(&mut self, samples: u32) {
        self.bake = samples.min(MAX_BAKE);
        self.rebake();
    }

    /// Rebuilds the table after an edit of the keys.
    pub(crate) fn rebake(&mut self) {
        let (t0, tl) = (self.keys[0].t, self.keys[self.keys.len() - 1].t);
        let span = tl - t0;
        self.table = if self.bake >= 2 && span > 0.0 && span.is_finite() {
            let n = self.bake;
            Some(
                (0..n)
                    .map(|i| self.eval_keys(sample_at(t0, tl, i, n)))
                    .collect(),
            )
        } else {
            None
        };
    }

    /// Adds a key at time `t` (finite) holding `value` with `interp`, after the keys with an
    /// equal or smaller time, and returns its index (SFX-025). A non-finite `t` adds nothing
    /// and returns `None`; at most [`crate::param::MAX_KEYS`] keys (`None` past it).
    pub fn insert_key(&mut self, t: f32, value: T, interp: Interp) -> Option<usize> {
        if !t.is_finite() || self.keys.len() >= crate::param::MAX_KEYS as usize {
            return None;
        }
        let i = self.keys.partition_point(|k| k.t <= t);
        self.keys.insert(i, Key::with(t, value, interp));
        self.rebake();
        Some(i)
    }

    /// Adds a key at `t` with the keys' value there (clamped to the end keys, not a loop's)
    /// and the interpolation of the segment it splits (the first key's before the first key),
    /// returning its index (SFX-025).
    pub fn insert_key_on_curve(&mut self, t: f32) -> Option<usize> {
        let value = self.eval_keys(t);
        let i = self.keys.partition_point(|k| k.t <= t);
        let interp = self.keys[i.saturating_sub(1)].interp;
        self.insert_key(t, value, interp)
    }

    /// Removes key `i` and returns it; never the last one left (`None`), nor a missing index
    /// (SFX-025).
    pub fn remove_key(&mut self, i: usize) -> Option<Key<T>> {
        if self.keys.len() <= 1 || i >= self.keys.len() {
            return None;
        }
        let key = self.keys.remove(i);
        self.rebake();
        Some(key)
    }

    /// Moves key `i` to time `t` (finite; otherwise its time stays) with `value`, keeping the
    /// keys sorted: it goes after the keys whose time is at most `t` among the others, and its
    /// new index is returned, so a key dragged past a neighbour swaps with it (SFX-025). `None`
    /// for a missing index. Its tangents move with it.
    pub fn move_key(&mut self, i: usize, t: f32, value: T) -> Option<usize> {
        if i >= self.keys.len() {
            return None;
        }
        let mut key = self.keys.remove(i);
        if t.is_finite() {
            key.t = t;
        }
        key.value = value;
        let j = self.keys.partition_point(|k| k.t <= key.t);
        self.keys.insert(j, key);
        self.rebake();
        Some(j)
    }

    /// Sets the interpolation of the segment that starts at key `i` (SFX-025); `false` for a
    /// missing index.
    pub fn set_interp(&mut self, i: usize, interp: Interp) -> bool {
        match self.keys.get_mut(i) {
            Some(k) => {
                k.interp = interp;
                self.rebake();
                true
            }
            None => false,
        }
    }

    /// Sets key `i`'s tangents (`None`: automatic); `false` for a missing index (SFX-053).
    pub fn set_tangents(&mut self, i: usize, tangents: Option<Tangents<T>>) -> bool {
        match self.keys.get_mut(i) {
            Some(k) => {
                k.tangents = tangents;
                self.rebake();
                true
            }
            None => false,
        }
    }

    /// The keys to edit in place (the parameter list, SFX-023). The caller keeps them sorted
    /// ([`crate::param`] clamps an edited time between its neighbours') and calls
    /// [`Curve::rebake`] after.
    pub(crate) fn keys_mut(&mut self) -> &mut Vec<Key<T>> {
        &mut self.keys
    }

    /// The length of the segment before (`In`) or after (`Out`) key `i`; `None` at the ends.
    pub fn segment_span(&self, i: usize, side: TangentSide) -> Option<f32> {
        let j = match side {
            TangentSide::In => i.checked_sub(1)?,
            TangentSide::Out => i + 1,
        };
        let (a, b) = (self.keys.get(i.min(j))?, self.keys.get(i.max(j))?);
        Some(b.t - a.t)
    }

    /// The Catmull-Rom slope at key `i` (SFX-050): `(v[i+1] − v[i−1]) / (t[i+1] − t[i−1])`,
    /// one-sided at the first and the last key, `0` for a single key or a zero time span.
    pub fn auto_slope(&self, i: usize) -> T {
        let n = self.keys.len();
        if n < 2 || i >= n {
            return T::default();
        }
        let (a, b) = if i == 0 {
            (0, 1)
        } else if i == n - 1 {
            (n - 2, n - 1)
        } else {
            (i - 1, i + 1)
        };
        self.secant(a, b)
    }

    /// `(v[b] − v[a]) / (t[b] − t[a])`, `0` for a zero time span.
    fn secant(&self, a: usize, b: usize) -> T {
        let (ka, kb) = (&self.keys[a], &self.keys[b]);
        let dt = kb.t - ka.t;
        if dt > 0.0 {
            (kb.value - ka.value) * (1.0 / dt)
        } else {
            T::default()
        }
    }

    /// Key `i`'s tangents as they act: the stored ones or the automatic ones (SFX-050); zero
    /// slopes for a missing key.
    pub fn tangents(&self, i: usize) -> Tangents<T> {
        match self.keys.get(i).and_then(|k| k.tangents) {
            Some(t) => t,
            None => {
                let s = self.auto_slope(i);
                Tangents::new(s, s)
            }
        }
    }

    /// Key `i`'s handle on `side` as an offset `(dt, dv)` from the key: `dt` the handle's
    /// weight times its segment's length (negative for `In`), `dv` the slope times `dt`. `None`
    /// at the ends (no segment there) or for a missing key (SFX-053).
    pub fn handle(&self, i: usize, side: TangentSide) -> Option<(f32, T)> {
        let span = self.segment_span(i, side)?;
        let t = self.tangents(i);
        let (slope, weight, sign) = match side {
            TangentSide::In => (t.in_slope, t.in_weight, -1.0),
            TangentSide::Out => (t.out_slope, t.out_weight, 1.0),
        };
        let dt = sign * weight.clamp(0.0, 1.0) * span;
        Some((dt, slope * dt))
    }

    /// Sets key `i`'s tangent on `side` from a handle at the offset `(dt, dv)` from the key
    /// (SFX-053): slope `dv / dt`, weight `|dt| / segment length` (clamped to `0..=1`; kept at
    /// an end, where there is no segment). The other side keeps its tangent as it acts (an
    /// automatic one is stored). `false` (nothing changed) for a missing key, a zero or
    /// non-finite `dt` or a non-finite slope.
    pub fn set_handle(&mut self, i: usize, side: TangentSide, dt: f32, dv: T) -> bool {
        if i >= self.keys.len() || !dt.is_finite() || dt == 0.0 {
            return false;
        }
        let slope = dv * (1.0 / dt);
        if !slope.all_finite() {
            return false;
        }
        let mut t = self.tangents(i);
        let weight = self
            .segment_span(i, side)
            .filter(|s| *s > 0.0)
            .map(|s| (dt.abs() / s).clamp(0.0, 1.0));
        match side {
            TangentSide::In => {
                t.in_slope = slope;
                if let Some(w) = weight {
                    t.in_weight = w;
                }
            }
            TangentSide::Out => {
                t.out_slope = slope;
                if let Some(w) = weight {
                    t.out_weight = w;
                }
            }
        }
        self.set_tangents(i, Some(t))
    }

    /// Gives key `i` (every key for `None`) the tangents of `preset` (SFX-053); stored weights
    /// stay (a third for keys that had none). `false` for a missing key.
    pub fn set_tangent_preset(&mut self, i: Option<usize>, preset: TangentPreset) -> bool {
        let n = self.keys.len();
        let range = match i {
            Some(i) if i < n => i..i + 1,
            Some(_) => return false,
            None => 0..n,
        };
        let new: Vec<(usize, Option<Tangents<T>>)> = range
            .map(|k| {
                let (wi, wo) = self.keys[k]
                    .tangents
                    .map_or((THIRD, THIRD), |t| (t.in_weight, t.out_weight));
                let t = match preset {
                    TangentPreset::Auto => None,
                    TangentPreset::Flat => {
                        Some(Tangents::new(T::default(), T::default()).weights(wi, wo))
                    }
                    TangentPreset::Linear if n < 2 => {
                        Some(Tangents::new(T::default(), T::default()).weights(wi, wo))
                    }
                    TangentPreset::Linear => {
                        let into = if k > 0 {
                            self.secant(k - 1, k)
                        } else {
                            self.secant(0, 1)
                        };
                        let out = if k + 1 < n {
                            self.secant(k, k + 1)
                        } else {
                            self.secant(n - 2, n - 1)
                        };
                        Some(Tangents::new(into, out).weights(wi, wo))
                    }
                    TangentPreset::CatmullRom => {
                        let s = self.auto_slope(k);
                        Some(Tangents::new(s, s).weights(wi, wo))
                    }
                };
                (k, t)
            })
            .collect();
        for (k, t) in new {
            self.keys[k].tangents = t;
        }
        self.rebake();
        true
    }

    /// The value at `x` (SFX-001, SFX-052): before the first key and after the last the loop
    /// mode of that side (`Clamp`: the end key's value; a NaN `x`: the first key's), else the
    /// segment `[k_i, k_i+1)` that holds `x` by `k_i`'s interpolation (from the table when the
    /// curve has one, SFX-055).
    pub fn eval(&self, x: f32) -> T {
        match self.wrap(x) {
            Wrapped::Value(v) => v,
            Wrapped::At(x, None) => self.eval_in(x),
            Wrapped::At(x, Some(offset)) => self.eval_in(x) + offset,
        }
    }

    /// [`Curve::eval`] without the table.
    pub fn eval_direct(&self, x: f32) -> T {
        match self.wrap(x) {
            Wrapped::Value(v) => v,
            Wrapped::At(x, None) => self.eval_keys(x),
            Wrapped::At(x, Some(offset)) => self.eval_keys(x) + offset,
        }
    }

    /// The loop step: a point outside the keys mapped into them (with an offset), or the value.
    fn wrap(&self, x: f32) -> Wrapped<T> {
        let first = &self.keys[0];
        let last = &self.keys[self.keys.len() - 1];
        if x.is_nan() {
            return Wrapped::Value(first.value);
        }
        let (t0, tl) = (first.t, last.t);
        let before = x < t0;
        if !before && x <= tl {
            return Wrapped::At(x, None);
        }
        let mode = if before { self.before } else { self.after };
        let span = tl - t0;
        let end = if before { first.value } else { last.value };
        match mode {
            Loop::Clamp => return Wrapped::Value(end),
            Loop::Extrapolate => {
                return Wrapped::Value(if before {
                    first.value - self.tangents(0).in_slope * (t0 - x)
                } else {
                    last.value - self.tangents(self.keys.len() - 1).out_slope * (tl - x)
                });
            }
            _ if span <= 0.0 => return Wrapped::Value(end),
            _ => {}
        }
        let (x, n) = loop_into(mode, before, x, t0, tl);
        let offset = (mode == Loop::RepeatOffset).then(|| (last.value - first.value) * n as f32);
        Wrapped::At(x, offset)
    }

    /// The keys at `x` (clamped to the end keys), from the table when there is one.
    fn eval_in(&self, x: f32) -> T {
        let t0 = self.keys[0].t;
        let tl = self.keys[self.keys.len() - 1].t;
        match &self.table {
            Some(table) if x > t0 && x < tl => {
                let cells = table.len() - 1;
                let f = ((x - t0) / (tl - t0) * cells as f32).clamp(0.0, cells as f32);
                let i = (f as usize).min(cells - 1);
                T::lerp(table[i], table[i + 1], f - i as f32)
            }
            _ => self.eval_keys(x),
        }
    }

    /// The keys at `x`: clamped to the end keys, else the segment holding `x`.
    fn eval_keys(&self, x: f32) -> T {
        let keys = &self.keys;
        let first = &keys[0];
        let last = &keys[keys.len() - 1];
        if x.is_nan() || x <= first.t {
            return first.value;
        }
        if x >= last.t {
            return last.value;
        }
        // The last key with t <= x; x < last.t, so a next key exists.
        let i = keys.partition_point(|k| k.t <= x) - 1;
        self.segment(i, x)
    }

    /// Segment `i` (from key `i` to `i + 1`) at `x` in `[t_i, t_i+1)`.
    fn segment(&self, i: usize, x: f32) -> T {
        let (a, b) = (&self.keys[i], &self.keys[i + 1]);
        let span = b.t - a.t;
        let u = if span > 0.0 { (x - a.t) / span } else { 1.0 };
        match a.interp {
            Interp::Hermite => {
                let (m0, m1) = (self.tangents(i).out_slope, self.tangents(i + 1).in_slope);
                hermite(a.value, b.value, m0 * span, m1 * span, u)
            }
            Interp::Bezier => {
                let (ta, tb) = (self.tangents(i), self.tangents(i + 1));
                let handles = Handles {
                    s0: ta.out_slope,
                    s1: tb.in_slope,
                    w0: ta.out_weight,
                    w1: tb.in_weight,
                };
                bezier(a.value, b.value, handles, span, u)
            }
            interp => {
                // Only these two read whether the value rises or falls.
                let by_value = matches!(interp, Interp::EaseByRise | Interp::EaseByFall);
                let s = interp.weight(
                    u,
                    by_value && T::rises(a.value, b.value),
                    by_value && T::rises(b.value, a.value),
                );
                T::lerp(a.value, b.value, s)
            }
        }
    }

    /// The largest difference between the table and the keys over `probes + 1` evenly spaced
    /// points of the keys' span and the midpoints of the table's cells (SFX-055); `0` without a
    /// table.
    pub fn table_max_error(&self, probes: u32) -> f32 {
        let Some(table) = &self.table else {
            return 0.0;
        };
        let t0 = self.keys[0].t;
        let span = self.keys[self.keys.len() - 1].t - t0;
        let cells = (table.len() - 1) as f32;
        let mut worst = 0.0f32;
        let mut probe = |x: f32| {
            worst = worst.max((self.eval_in(x) - self.eval_keys(x)).max_abs());
        };
        for p in 0..=probes {
            probe(t0 + span * p as f32 / probes.max(1) as f32);
        }
        for c in 0..table.len() - 1 {
            probe(t0 + span * (c as f32 + 0.5) / cells);
        }
        worst
    }
}

/// The most segments a [`Ready`] curve holds.
const READY_SEGMENTS: usize = 6;

/// A curve laid out for reading it once per particle (SFX-353): its segments side by side,
/// without loops, table or tangents. Only a curve of few keys that blends between them and
/// clamps outside them has one; [`Ready::eval`] is then [`Curve::eval`] bit for bit.
#[derive(Debug, Clone, Copy)]
pub struct Ready<T> {
    segments: [Segment<T>; READY_SEGMENTS],
    count: usize,
    start: f32,
    first: T,
    last: T,
}

#[derive(Debug, Clone, Copy, Default)]
struct Segment<T> {
    t: f32,
    next: f32,
    a: T,
    b: T,
    interp: Interp,
}

impl<T: Lerp> Ready<T> {
    /// `curve` laid out, if it can be.
    pub fn of(curve: &Curve<T>) -> Option<Self> {
        Ready::between(curve, curve, 0.0)
    }

    /// The curve `w` of the way from `a` to `b` at every point, if both can be laid out and
    /// have the same key times and interpolations: the blend of the two values is then the
    /// curve through the blended keys, but for rounding.
    pub fn between(a: &Curve<T>, b: &Curve<T>, w: f32) -> Option<Self> {
        let plain =
            |c: &Curve<T>| c.table.is_none() && c.before == Loop::Clamp && c.after == Loop::Clamp;
        let (ka, kb) = (&a.keys, &b.keys);
        // A segment eased by its rise changes its shape with its values.
        let shaped = |k: &Key<T>| {
            k.interp.is_blending() && !matches!(k.interp, Interp::EaseByRise | Interp::EaseByFall)
        };
        if ka.len() > READY_SEGMENTS + 1
            || ka.len() != kb.len()
            || !plain(a)
            || !plain(b)
            || !ka
                .iter()
                .zip(kb)
                .all(|(x, y)| x.t == y.t && x.interp == y.interp && shaped(x))
        {
            return None;
        }
        let same = std::ptr::eq(a, b);
        let value = |i: usize| {
            if same {
                ka[i].value
            } else {
                T::lerp(ka[i].value, kb[i].value, w)
            }
        };
        let last = ka.len() - 1;
        let mut segments = [Segment::default(); READY_SEGMENTS];
        for (i, s) in segments.iter_mut().enumerate().take(last) {
            *s = Segment {
                t: ka[i].t,
                next: ka[i + 1].t,
                a: value(i),
                b: value(i + 1),
                interp: ka[i].interp,
            };
        }
        Some(Ready {
            segments,
            count: last,
            start: ka[0].t,
            first: value(0),
            last: value(last),
        })
    }

    /// The value at `x`.
    #[inline]
    pub fn eval(&self, x: f32) -> T {
        if x.is_nan() || x <= self.start {
            return self.first;
        }
        for s in &self.segments[..self.count] {
            if x < s.next {
                let u = (x - s.t) / (s.next - s.t);
                return T::lerp(s.a, s.b, s.interp.shape(u));
            }
        }
        self.last
    }
}

/// Sample `i` of `n` over `[t0, tl]`, the last exactly at `tl`.
fn sample_at(t0: f32, tl: f32, i: u32, n: u32) -> f32 {
    if i + 1 >= n {
        tl
    } else {
        (t0 as f64 + (tl as f64 - t0 as f64) * (i as f64 / (n - 1) as f64)) as f32
    }
}

/// A cubic Hermite segment from `a` to `b` with the end tangents `m0`, `m1` (slopes times the
/// segment's length) at `u` in `[0, 1]`: the basis in double precision, summed in the order
/// alchemy's Hermite track sums it (the tangent terms, then `a`'s and `b`'s).
fn hermite<T: Lerp>(a: T, b: T, m0: T, m1: T, u: f32) -> T {
    let u = u as f64;
    let u2 = u * u;
    let u3 = u * u2;
    let h10 = ((u3 - (u2 + u2)) + u) as f32;
    let h11 = (u3 - u2) as f32;
    let h00 = (((u3 + u3) - u2 * 3.0) + 1.0) as f32;
    let h01 = (u2 * 3.0 - (u3 + u3)) as f32;
    m0 * h10 + m1 * h11 + a * h00 + b * h01
}

/// A Bézier segment's handles: the slopes they lie along and their lengths over the segment's.
struct Handles<T> {
    s0: T,
    s1: T,
    w0: f32,
    w1: f32,
}

/// A cubic Bézier segment of `span` from `a` (its handle along `s0`, `w0 × span` long in time)
/// to `b` (along `s1`, `w1 × span`) at the time fraction `u`: the curve's parameter where its
/// time is `u` (bisection: the time is monotone for weights in `0..=1`), then its value there.
/// Weights of a third are the Hermite segment.
fn bezier<T: Lerp>(a: T, b: T, h: Handles<T>, span: f32, u: f32) -> T {
    let (w0, w1) = (h.w0.clamp(0.0, 1.0), h.w1.clamp(0.0, 1.0));
    if (w0 - THIRD).abs() < 1e-6 && (w1 - THIRD).abs() < 1e-6 {
        return hermite(a, b, h.s0 * span, h.s1 * span, u);
    }
    let (x1, x2) = (w0, 1.0 - w1);
    let x_at = |s: f32| {
        let r = 1.0 - s;
        3.0 * r * r * s * x1 + 3.0 * r * s * s * x2 + s * s * s
    };
    if u <= 0.0 {
        return a;
    }
    if u >= 1.0 {
        return b;
    }
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..30 {
        let mid = 0.5 * (lo + hi);
        if x_at(mid) < u {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let s = 0.5 * (lo + hi);
    let r = 1.0 - s;
    let p1 = a + h.s0 * (w0 * span);
    let p2 = b - h.s1 * (w1 * span);
    a * (r * r * r) + p1 * (3.0 * r * r * s) + p2 * (3.0 * r * s * s) + b * (s * s * s)
}

#[cfg(feature = "serde")]
mod serde_impl {
    use super::{Curve, Key, Lerp, Loop};
    use serde::de::{self, MapAccess, SeqAccess, Visitor};
    use serde::ser::SerializeMap;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::marker::PhantomData;

    impl<T: Clone + Serialize> Serialize for Curve<T> {
        /// The list of keys for a plain curve (as SE0 files), else a map `{keys, before,
        /// after, bake}` (SFX-056).
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            if self.before == Loop::Clamp && self.after == Loop::Clamp && self.bake == 0 {
                return self.keys.serialize(s);
            }
            let mut m = s.serialize_map(Some(4))?;
            m.serialize_entry("keys", &self.keys)?;
            m.serialize_entry("before", &self.before)?;
            m.serialize_entry("after", &self.after)?;
            m.serialize_entry("bake", &self.bake)?;
            m.end()
        }
    }

    struct CurveVisitor<T>(PhantomData<T>);

    impl<'de, T: Lerp + Deserialize<'de>> Visitor<'de> for CurveVisitor<T> {
        type Value = Curve<T>;

        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a list of keys, or a map of keys, before, after and bake")
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Curve<T>, A::Error> {
            let mut keys = Vec::new();
            while let Some(k) = seq.next_element::<Key<T>>()? {
                keys.push(k);
            }
            Curve::try_new(keys).map_err(de::Error::custom)
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Curve<T>, A::Error> {
            let mut keys: Option<Vec<Key<T>>> = None;
            let (mut before, mut after, mut bake) = (Loop::Clamp, Loop::Clamp, 0u32);
            while let Some(name) = map.next_key::<String>()? {
                match name.as_str() {
                    "keys" => keys = Some(map.next_value()?),
                    "before" => before = map.next_value()?,
                    "after" => after = map.next_value()?,
                    "bake" => bake = map.next_value()?,
                    other => {
                        return Err(de::Error::unknown_field(
                            other,
                            &["keys", "before", "after", "bake"],
                        ));
                    }
                }
            }
            let keys = keys.ok_or_else(|| de::Error::missing_field("keys"))?;
            Ok(Curve::try_new(keys)
                .map_err(de::Error::custom)?
                .with_loops(before, after)
                .with_bake(bake))
        }
    }

    impl<'de, T: Lerp + Deserialize<'de>> Deserialize<'de> for Curve<T> {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            d.deserialize_any(CurveVisitor(PhantomData))
        }
    }
}

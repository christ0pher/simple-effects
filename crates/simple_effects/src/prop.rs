//! Animated properties (spec `simple_effects.md` SFX-004, SFX-005): a constant, a curve over one
//! named input, or a curve of curves over two inputs.

use crate::curve::{Curve, CurveError, Interp, Lerp, Loop, LoopSide};

/// How many free parameters an instance's [`Inputs`](crate::Inputs) carry.
pub const MAX_PARAMS: usize = 8;

/// The value a property's curve reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Input {
    /// The instance's intensity (`Inputs::intensity`, e.g. a throttle in `0..=1`).
    Intensity,
    /// The instance's level of detail (`Inputs::lod`, `1` full, `0` none).
    Lod,
    /// Seconds since the instance started.
    NodeAge,
    /// The particle's age over its lifetime, `0..=1` (`0` while it is being emitted).
    ParticleAgeNorm,
    /// One of the instance's free parameters, `Inputs::params[k]` (`k < MAX_PARAMS`; a larger
    /// `k` reads `0`).
    Param(u8),
    /// The particle's speed over its emitter's `speed_range`, `0..=1` (SFX-095): `0` at or
    /// below the range's start (and while a particle is being emitted), `1` at or above its end.
    Speed,
    /// A ribbon joint's place along its band, `0` at the source to `1` at the tail (SFX-183);
    /// `0` for any other emitter.
    Strip,
}

/// The inputs at one evaluation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ctx {
    pub intensity: f32,
    pub lod: f32,
    pub node_age: f32,
    pub particle_age_norm: f32,
    /// The particle's speed over its emitter's `speed_range` (SFX-095).
    pub particle_speed: f32,
    pub params: [f32; MAX_PARAMS],
    /// A ribbon joint's place along its band (SFX-183).
    pub strip: f32,
}

impl Ctx {
    /// The speed input of `speed` units/s over `range` (SFX-095): `(speed - min) / (max -
    /// min)` clamped to `0..=1`; a range that does not rise reads `1` at or above its start.
    pub fn speed_fraction(speed: f32, (min, max): (f32, f32)) -> f32 {
        let f = if max > min {
            (speed - min) / (max - min)
        } else if speed >= min {
            1.0
        } else {
            0.0
        };
        if f.is_nan() { 0.0 } else { f.clamp(0.0, 1.0) }
    }

    pub fn get(&self, input: Input) -> f32 {
        match input {
            Input::Intensity => self.intensity,
            Input::Lod => self.lod,
            Input::NodeAge => self.node_age,
            Input::ParticleAgeNorm => self.particle_age_norm,
            Input::Param(k) => self.params.get(k as usize).copied().unwrap_or(0.0),
            Input::Speed => self.particle_speed,
            Input::Strip => self.strip,
        }
    }
}

/// A curve of curves (SFX-005): inner curves keyed by an outer value. At `(outer, inner)` the
/// two inner curves around `outer` are evaluated at `inner` and blended by where `outer` lies
/// between their keys, shaped by the blend mode (`Linear` by default; any blending
/// [`Interp`], SFX-054); outside the keys the nearest inner curve alone, unless an outer loop
/// mode maps the outer value back into them (SFX-159). A data file writes it as its list of
/// `(outer, curve)` (a `Linear` blend, no outer loops), else as a map `{curves, blend,
/// outer_before, outer_after}`; reading one checks it as [`Curve2::try_new`] does (SFX-024,
/// SFX-056).
#[derive(Debug, Clone, PartialEq)]
pub struct Curve2<T> {
    curves: Vec<(f32, Curve<T>)>,
    blend: Interp,
    /// What the outer value does before the first outer key (SFX-159).
    outer_before: Loop,
    /// What the outer value does after the last outer key (SFX-159).
    outer_after: Loop,
}

impl<T: Lerp> TryFrom<Vec<(f32, Curve<T>)>> for Curve2<T> {
    type Error = CurveError;

    fn try_from(curves: Vec<(f32, Curve<T>)>) -> Result<Self, CurveError> {
        Curve2::try_new(curves)
    }
}

impl<T> From<Curve2<T>> for Vec<(f32, Curve<T>)> {
    fn from(curves: Curve2<T>) -> Self {
        curves.curves
    }
}

#[cfg(feature = "serde")]
mod serde_impl {
    use super::Curve2;
    use crate::curve::{Curve, Interp, Lerp, Loop};
    use serde::de::{self, MapAccess, SeqAccess, Visitor};
    use serde::ser::SerializeMap;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::marker::PhantomData;

    impl<T: Clone + Serialize> Serialize for Curve2<T> {
        /// The list of `(outer, curve)` for a `Linear` blend and no outer loops (as SE0
        /// files), else a map `{curves, blend}` plus the outer loops that are not `Clamp`
        /// (SFX-056, SFX-159).
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            let (before, after) = (self.outer_before, self.outer_after);
            if self.blend == Interp::Linear && before == Loop::Clamp && after == Loop::Clamp {
                return self.curves.serialize(s);
            }
            let loops = (before != Loop::Clamp) as usize + (after != Loop::Clamp) as usize;
            let mut m = s.serialize_map(Some(2 + loops))?;
            m.serialize_entry("curves", &self.curves)?;
            m.serialize_entry("blend", &self.blend)?;
            if before != Loop::Clamp {
                m.serialize_entry("outer_before", &before)?;
            }
            if after != Loop::Clamp {
                m.serialize_entry("outer_after", &after)?;
            }
            m.end()
        }
    }

    struct V<T>(PhantomData<T>);

    impl<'de, T: Lerp + Deserialize<'de>> Visitor<'de> for V<T> {
        type Value = Curve2<T>;

        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a list of (outer, curve), or a map of curves, blend and outer loops")
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Curve2<T>, A::Error> {
            let mut curves = Vec::new();
            while let Some(c) = seq.next_element::<(f32, Curve<T>)>()? {
                curves.push(c);
            }
            Curve2::try_new(curves).map_err(de::Error::custom)
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Curve2<T>, A::Error> {
            let mut curves: Option<Vec<(f32, Curve<T>)>> = None;
            let mut blend = Interp::Linear;
            let (mut before, mut after) = (Loop::Clamp, Loop::Clamp);
            while let Some(name) = map.next_key::<String>()? {
                match name.as_str() {
                    "curves" => curves = Some(map.next_value()?),
                    "blend" => blend = map.next_value()?,
                    "outer_before" => before = map.next_value()?,
                    "outer_after" => after = map.next_value()?,
                    other => {
                        return Err(de::Error::unknown_field(
                            other,
                            &["curves", "blend", "outer_before", "outer_after"],
                        ));
                    }
                }
            }
            let curves = curves.ok_or_else(|| de::Error::missing_field("curves"))?;
            Ok(Curve2::try_new(curves)
                .map_err(de::Error::custom)?
                .with_blend(blend)
                .with_outer_loops(before, after))
        }
    }

    impl<'de, T: Lerp + Deserialize<'de>> Deserialize<'de> for Curve2<T> {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            d.deserialize_any(V(PhantomData))
        }
    }
}

impl<T: Lerp> Curve2<T> {
    /// Inner curves keyed by their outer value, sorted (stable). Panics on none or a
    /// non-finite key ([`Curve2::try_new`] returns the error instead).
    pub fn new(curves: Vec<(f32, Curve<T>)>) -> Self {
        match Curve2::try_new(curves) {
            Ok(c) => c,
            Err(e) => panic!("{e}"),
        }
    }

    /// Inner curves keyed by their outer value, sorted (stable); an error on none or a
    /// non-finite outer key (SFX-005, SFX-024).
    pub fn try_new(mut curves: Vec<(f32, Curve<T>)>) -> Result<Self, CurveError> {
        if curves.is_empty() {
            return Err(CurveError::Empty);
        }
        if let Some(index) = curves.iter().position(|(k, _)| !k.is_finite()) {
            return Err(CurveError::NonFiniteTime { index });
        }
        curves.sort_by(|a, b| a.0.total_cmp(&b.0));
        Ok(Curve2 {
            curves,
            blend: Interp::Linear,
            outer_before: Loop::Clamp,
            outer_after: Loop::Clamp,
        })
    }

    /// The curve of curves blending its inner curves by `blend` (SFX-054): a blending mode
    /// ([`Interp::BLENDING`]); `Hermite` and `Bezier` blend as `Smooth` (and
    /// [`crate::param::validate`] refuses them).
    pub fn with_blend(mut self, blend: Interp) -> Self {
        self.blend = blend;
        self
    }

    /// How the inner curves blend.
    pub fn blend(&self) -> Interp {
        self.blend
    }

    /// Sets how the inner curves blend (SFX-054).
    pub fn set_blend(&mut self, blend: Interp) {
        self.blend = blend;
    }

    /// The curve of curves with outer loop modes before its first outer key and after its last
    /// (SFX-159): `Repeat` and `PingPong` map the outer value back into the keys as a curve's
    /// loops map its input (SFX-052); any other mode reads the end curve (`Clamp`, the default;
    /// [`crate::param::validate`] refuses `RepeatOffset` and `Extrapolate`).
    pub fn with_outer_loops(mut self, before: Loop, after: Loop) -> Self {
        self.outer_before = before;
        self.outer_after = after;
        self
    }

    /// The outer loop modes, `(before, after)` (SFX-159).
    pub fn outer_loops(&self) -> (Loop, Loop) {
        (self.outer_before, self.outer_after)
    }

    /// Sets the outer loop mode of one side (SFX-159).
    pub fn set_outer_loop(&mut self, side: LoopSide, mode: Loop) {
        match side {
            LoopSide::Before => self.outer_before = mode,
            LoopSide::After => self.outer_after = mode,
        }
    }

    /// `outer` mapped into the outer keys by the outer loop of its side (SFX-159): `Repeat` and
    /// `PingPong` as SFX-052 maps a curve's input (with a span between the end keys), anything
    /// else (and a NaN, and a value within the keys) unchanged.
    pub fn map_outer(&self, outer: f32) -> f32 {
        let (k0, kl) = (self.curves[0].0, self.curves[self.curves.len() - 1].0);
        if outer.is_nan() || (outer >= k0 && outer <= kl) || kl <= k0 {
            return outer;
        }
        let before = outer < k0;
        let mode = if before {
            self.outer_before
        } else {
            self.outer_after
        };
        match mode {
            Loop::Repeat | Loop::PingPong => crate::curve::loop_into(mode, before, outer, k0, kl).0,
            Loop::Clamp | Loop::RepeatOffset | Loop::Extrapolate => outer,
        }
    }

    /// The `(outer, curve)` pairs in outer order.
    pub fn curves(&self) -> &[(f32, Curve<T>)] {
        &self.curves
    }

    /// Inner curve `j` to edit (its keys stay sorted by [`Curve`]'s own edits).
    pub fn curve_mut(&mut self, j: usize) -> Option<&mut Curve<T>> {
        self.curves.get_mut(j).map(|(_, c)| c)
    }

    /// Adds `curve` at the outer key `at` (finite), after the equal or smaller keys, and
    /// returns its index (SFX-025).
    pub fn insert_curve(&mut self, at: f32, curve: Curve<T>) -> Option<usize> {
        if !at.is_finite() || self.curves.len() >= crate::param::MAX_KEYS as usize {
            return None;
        }
        let j = self.curves.partition_point(|(k, _)| *k <= at);
        self.curves.insert(j, (at, curve));
        Some(j)
    }

    /// Removes inner curve `j`; never the last one left (SFX-025).
    pub fn remove_curve(&mut self, j: usize) -> Option<(f32, Curve<T>)> {
        if self.curves.len() <= 1 || j >= self.curves.len() {
            return None;
        }
        Some(self.curves.remove(j))
    }

    /// Moves inner curve `j` to the outer key `at`, kept sorted as [`Curve::move_key`] does;
    /// returns its new index (SFX-025).
    pub fn move_curve(&mut self, j: usize, at: f32) -> Option<usize> {
        if j >= self.curves.len() {
            return None;
        }
        let mut c = self.curves.remove(j);
        if at.is_finite() {
            c.0 = at;
        }
        let i = self.curves.partition_point(|(k, _)| *k <= c.0);
        self.curves.insert(i, c);
        Some(i)
    }

    /// The pairs to edit in place (SFX-023); the caller keeps them sorted.
    pub(crate) fn curves_mut(&mut self) -> &mut Vec<(f32, Curve<T>)> {
        &mut self.curves
    }

    /// Each inner curve's share of the value at `outer` (SFX-069), in outer order, summing to 1:
    /// the nearest curve alone outside the keys, else the two around `outer` by the blend mode's
    /// weight (`EaseByRise`/`EaseByFall` shown with their rising shape, as their share depends
    /// on the values).
    pub fn weights(&self, outer: f32) -> Vec<f32> {
        let outer = self.map_outer(outer);
        let c = &self.curves;
        let mut w = vec![0.0; c.len()];
        let last = c.len() - 1;
        if outer.is_nan() || outer <= c[0].0 {
            w[0] = 1.0;
        } else if outer >= c[last].0 {
            w[last] = 1.0;
        } else {
            let i = c.partition_point(|(k, _)| *k <= outer) - 1;
            let span = c[i + 1].0 - c[i].0;
            let s = if span > 0.0 {
                (outer - c[i].0) / span
            } else {
                1.0
            };
            let b = self.blend.weight(s, true, true);
            w[i] = 1.0 - b;
            w[i + 1] = b;
        }
        w
    }

    /// The inner curve nearest `outer` (the first of equally near ones; `0` for a NaN), after
    /// the outer loops (SFX-159).
    pub fn nearest(&self, outer: f32) -> usize {
        let outer = self.map_outer(outer);
        if outer.is_nan() {
            return 0;
        }
        let mut best = 0;
        for (j, (k, _)) in self.curves.iter().enumerate() {
            if (k - outer).abs() < (self.curves[best].0 - outer).abs() {
                best = j;
            }
        }
        best
    }

    /// The value at `(outer, inner)` (SFX-005, SFX-054), the outer value first mapped by the
    /// outer loops (SFX-159).
    pub fn eval(&self, outer: f32, inner: f32) -> T {
        let outer = self.map_outer(outer);
        let c = &self.curves;
        if outer.is_nan() || outer <= c[0].0 {
            return c[0].1.eval(inner);
        }
        let last = c.len() - 1;
        if outer >= c[last].0 {
            return c[last].1.eval(inner);
        }
        let i = c.partition_point(|(k, _)| *k <= outer) - 1;
        let (ka, a) = (&c[i].0, &c[i].1);
        let (kb, b) = (&c[i + 1].0, &c[i + 1].1);
        let span = kb - ka;
        let s = if span > 0.0 { (outer - ka) / span } else { 1.0 };
        let (va, vb) = (a.eval(inner), b.eval(inner));
        let w = self
            .blend
            .weight(s, T::rises_outer(va, vb), T::rises_outer(vb, va));
        T::lerp(va, vb, w)
    }
}

/// An animated property.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
#[cfg_attr(
    feature = "serde",
    serde(bound(
        serialize = "T: Clone + serde::Serialize",
        deserialize = "T: Lerp + serde::Deserialize<'de>"
    ))
)]
pub enum Prop<T> {
    Const(T),
    Curve {
        input: Input,
        curve: Curve<T>,
    },
    Curve2 {
        outer: Input,
        inner: Input,
        curves: Curve2<T>,
    },
}

impl<T: Lerp> Prop<T> {
    /// A curve over `input`.
    pub fn curve(input: Input, curve: Curve<T>) -> Self {
        Prop::Curve { input, curve }
    }

    /// A curve of curves: `outer` picks between the inner curves over `inner`.
    pub fn curve2(outer: Input, inner: Input, curves: Vec<(f32, Curve<T>)>) -> Self {
        Prop::Curve2 {
            outer,
            inner,
            curves: Curve2::new(curves),
        }
    }

    pub fn eval(&self, ctx: &Ctx) -> T {
        match self {
            Prop::Const(v) => *v,
            Prop::Curve { input, curve } => curve.eval(ctx.get(*input)),
            Prop::Curve2 {
                outer,
                inner,
                curves,
            } => curves.eval(ctx.get(*outer), ctx.get(*inner)),
        }
    }

    /// Whether the value depends on the particle's age (evaluated per particle per frame).
    pub fn reads(&self, input: Input) -> bool {
        match self {
            Prop::Const(_) => false,
            Prop::Curve { input: i, .. } => *i == input,
            Prop::Curve2 { outer, inner, .. } => *outer == input || *inner == input,
        }
    }
}

impl<T> From<T> for Prop<T> {
    fn from(v: T) -> Self {
        Prop::Const(v)
    }
}

/// A property left out of a file when it is the constant zero reads back as one (serde).
#[cfg(feature = "serde")]
pub(crate) fn zero_prop() -> Prop<f32> {
    Prop::Const(0.0)
}

/// Whether a property is the constant zero, so a file leaves it out (serde).
#[cfg(feature = "serde")]
pub(crate) fn is_zero_prop(p: &Prop<f32>) -> bool {
    *p == Prop::Const(0.0)
}

/// Whether a number is `+0.0` (bit for bit, so a `-0.0` is written), so a file leaves it out
/// (serde).
#[cfg(feature = "serde")]
pub(crate) fn is_zero(x: &f32) -> bool {
    x.to_bits() == 0f32.to_bits()
}

/// Whether a value is its type's default, so a file leaves it out (serde).
#[cfg(feature = "serde")]
pub(crate) fn is_default<T: Default + PartialEq>(x: &T) -> bool {
    *x == T::default()
}

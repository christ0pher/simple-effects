//! Emitters kept as birth records (spec docs/spec.md SFX-354, SFX-355): of each particle only
//! what it was born with is held and handed to the renderer, where one compute pass works out
//! every such particle's place, size and colour from its age. Nothing is stepped or packed on the
//! CPU, however many emitters there are.
//!
//! The births are the simulation's own (the same draws of the emitter's generator at the same
//! times), so an emitter holds as many particles as when it is simulated on the CPU. Their motion
//! is the exact one ([`crate::closed`]) whatever the emitter's `motion` says; their rotation and
//! spin come from their seeds ([`turn`]).
//!
//! [`particle`] is the definition of what the pass writes; `records.wesl` repeats it.

use crate::closed::{Pull, flow};
use crate::curve::{Curve, Interp, Lerp};
use crate::effect::EffectDef;
use crate::emitter::{EmitterDef, Facing, FieldSpace, LodMode, Space, quad_reach_long};
use crate::field::response;
use crate::gpu::Unsupported;
use crate::prop::{Ctx, Input, Prop};
use crate::rng::hash_u32;
use glam::{Affine3A, Vec3, Vec4};

/// Samples in a row of a table (SFX-355).
pub const ROW_SAMPLES: usize = 128;
/// `vec4`s of a row: its samples' places, four in one, then their values.
pub const ROW_VEC4S: usize = ROW_SAMPLES / 4 + ROW_SAMPLES;
/// The error a row's straight pieces may have, as a part of the curve's highest value.
const ROW_ERROR: f32 = 1.0 / 1024.0;
/// `f32`s of a [`Birth`]: two `vec4`s.
pub const BIRTH_FLOATS: usize = 8;
/// `vec4`s of an emitter's numbers before its rows ([`Table`]).
pub const TABLE_HEAD_VEC4S: usize = 4;
/// `vec4`s of a [`Job`] before its properties.
pub const JOB_HEAD_VEC4S: usize = 6;
/// `vec4`s of one property in a job.
pub const PROP_VEC4S: usize = 2;
/// Particles a workgroup of the pass works on.
pub const CHUNK: u32 = 64;

/// Whether emitter `e` of `effect` can be kept as birth records (SFX-354): quads that move by
/// gravity, drag and air alone, with nothing the CPU must read from or do to its particles.
pub fn recordable(effect: &EffectDef, e: usize) -> bool {
    let Some(def) = effect.emitters.get(e) else {
        return false;
    };
    def.fields.iter().all(|f| {
        !matches!(
            f,
            crate::Field::Plane { .. } | crate::Field::Kill { .. } | crate::Field::Dust { .. }
        )
    }) && crate::closed::unsupported(def).is_empty()
        && matches!(
            def.appearance.facing,
            Facing::Camera | Facing::Velocity { .. } | Facing::Axis { .. }
        )
        && def.appearance.mesh.is_none()
        && def.appearance.self_shadow.is_none()
        && def.lod_mode != LodMode::Pause
        && def.obstacles.is_none()
        && def.trigger.is_none()
        && def.spawn_effects.is_empty()
        && !(def.events.birth || def.events.death || def.events.burst)
        && def.follow.is_empty()
        && def.animate.is_empty()
        // A world emitter's forces turned with the effect differ from one update to the next.
        && (def.field_space == FieldSpace::World || def.space == Space::Local || def.fields.is_empty())
        && crate::gpu::unsupported(effect, e)
            .iter()
            .all(|u| *u == Unsupported::TooManyFields)
        && tabled(&def.size)
        && tabled(&def.color)
        && def.custom.iter().all(|c| tabled(&c.value))
}

/// Whether a property is a table's rows blended by what its emitter's particles share.
fn tabled<T: Lerp>(p: &Prop<T>) -> bool {
    let read = |i: Input| matches!(i, Input::ParticleAgeNorm | Input::Speed);
    // Every key is a sample of the row, a step's end two.
    let fits = |c: &Curve<T>| {
        let steps = c.keys().iter().filter(|k| k.interp == Interp::Step);
        c.keys().len() + steps.count() + 2 <= ROW_SAMPLES
    };
    match p {
        Prop::Const(_) => true,
        Prop::Curve { input, curve } => (read(*input) && fits(curve)) || !input.is_particles(),
        Prop::Curve2 {
            outer,
            inner,
            curves,
        } => {
            !outer.is_particles()
                && ((read(*inner) && curves.curves().iter().all(|(_, c)| fits(c)))
                    || !inner.is_particles())
                && !matches!(curves.blend(), Interp::EaseByRise | Interp::EaseByFall)
        }
    }
}

/// What a particle is born with (SFX-354): where it was at its birth (a `Local` emitter's in the
/// effect's space), when (by the effect's age), which way it flies and how fast, how long it
/// lives, and its seed. Its place on the GPU is these eight numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Birth {
    pub start: Vec3,
    pub born: f32,
    /// [`pack_direction`].
    pub direction: u32,
    pub speed: f32,
    pub lifetime: f32,
    pub seed: u32,
}

impl Birth {
    /// Its velocity at birth.
    pub fn velocity(&self) -> Vec3 {
        unpack_direction(self.direction) * self.speed
    }

    /// Writes it as the pass reads it.
    pub fn write(&self, to: &mut [f32]) {
        to[..BIRTH_FLOATS].copy_from_slice(&[
            self.start.x,
            self.start.y,
            self.start.z,
            self.born,
            f32::from_bits(self.direction),
            self.speed,
            self.lifetime,
            f32::from_bits(self.seed),
        ]);
    }
}

/// A unit vector in 32 bits: its place on an octahedron unfolded to a square, 16 bits a side.
pub fn pack_direction(d: Vec3) -> u32 {
    let sum = d.x.abs() + d.y.abs() + d.z.abs();
    if sum.is_nan() || sum <= 0.0 {
        return pack_direction(Vec3::Z);
    }
    let (mut x, mut y) = (d.x / sum, d.y / sum);
    if d.z < 0.0 {
        (x, y) = (
            (1.0 - y.abs()) * 1f32.copysign(x),
            (1.0 - x.abs()) * 1f32.copysign(y),
        );
    }
    let bits = |v: f32| ((v * 0.5 + 0.5).clamp(0.0, 1.0) * 65535.0).round() as u32;
    bits(x) | bits(y) << 16
}

/// The unit vector [`pack_direction`] packed.
pub fn unpack_direction(v: u32) -> Vec3 {
    let x = (v & 0xffff) as f32 / 65535.0 * 2.0 - 1.0;
    let y = (v >> 16) as f32 / 65535.0 * 2.0 - 1.0;
    let z = 1.0 - x.abs() - y.abs();
    let t = (-z).max(0.0);
    Vec3::new(
        x - t * if x >= 0.0 { 1.0 } else { -1.0 },
        y - t * if y >= 0.0 { 1.0 } else { -1.0 },
        z,
    )
    .normalize()
}

/// A random number in `[0, 1)` of a particle's seed, the `k`th.
fn unit(seed: u32, k: u32) -> f32 {
    (hash_u32(seed ^ k) >> 8) as f32 * (1.0 / 16_777_216.0)
}

const ROTATION_KEY: u32 = 0x9e37_79b9;
const SPIN_KEY: u32 = 0x7f4a_7c15;

/// A recorded particle's rotation at birth and its spin (SFX-354), from its seed.
pub fn turn(def: &EmitterDef, seed: u32) -> (f32, f32) {
    let pick = |(lo, hi): (f32, f32), k| {
        if hi <= lo {
            lo
        } else {
            lo + (hi - lo) * unit(seed, k)
        }
    };
    (pick(def.rotation, ROTATION_KEY), pick(def.spin, SPIN_KEY))
}

/// An emitter's numbers that stay the same while it plays (SFX-355), once for all the emitters
/// running one definition: [`TABLE_HEAD_VEC4S`] of them, then the rows of its properties, each
/// [`ROW_VEC4S`] long, over a particle's age or speed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Table {
    pub data: Vec<f32>,
    /// Per property (size, colour, the custom channels), its first row.
    rows: Vec<u32>,
}

impl Table {
    pub fn of(def: &EmitterDef) -> Table {
        let pull = Pull::of(def);
        let (g, w) = (pull.gravity, pull.wind);
        let mut t = Table {
            data: vec![
                pull.k,
                def.response_jitter,
                def.speed_range.0,
                def.speed_range.1,
                g.x,
                g.y,
                g.z,
                0.0,
                w.x,
                w.y,
                w.z,
                0.0,
                def.rotation.0,
                def.rotation.1,
                def.spin.0,
                def.spin.1,
            ],
            rows: Vec::new(),
        };
        t.push(&def.size, |v| Vec4::new(v, 0.0, 0.0, 0.0));
        t.push(&def.color, |v| v);
        for c in &def.custom {
            t.push(&c.value, |v| v);
        }
        t
    }

    /// Appends a property's rows.
    fn push<T: Lerp>(&mut self, p: &Prop<T>, as4: impl Fn(T) -> Vec4) {
        let first = (self.data.len() / 4 - TABLE_HEAD_VEC4S) / ROW_VEC4S;
        self.rows.push(first as u32);
        let mut row = |curve: &Curve<T>| {
            let mut samples = samples(curve, &as4);
            let last = samples[samples.len() - 1].1;
            // Never reached: a place is at most 1.
            samples.resize(ROW_SAMPLES, (2.0, last));
            self.data.extend(samples.iter().map(|s| s.0));
            self.data
                .extend(samples.iter().flat_map(|s| s.1.to_array()));
        };
        match p {
            Prop::Const(_) => {}
            Prop::Curve { curve, .. } => row(curve),
            Prop::Curve2 { curves, .. } => curves.curves().iter().for_each(|(_, c)| row(c)),
        }
    }

    /// Row `row` of the table at `x`: between the two samples around it.
    fn row(&self, row: u32, x: f32) -> Vec4 {
        let at = (TABLE_HEAD_VEC4S + row as usize * ROW_VEC4S) * 4;
        let (places, values) = self.data[at..at + ROW_VEC4S * 4].split_at(ROW_SAMPLES);
        let x = if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) };
        let i = places
            .partition_point(|p| *p <= x)
            .clamp(1, ROW_SAMPLES - 1)
            - 1;
        let v = |i: usize| Vec4::from_slice(&values[i * 4..]);
        v(i) + (v(i + 1) - v(i)) * ((x - places[i]) / (places[i + 1] - places[i]))
    }

    /// Property `k`'s (size, colour, the custom channels) curve `row` at `x` as the pass reads
    /// it, for the tests that hold it against the definition.
    #[doc(hidden)]
    pub fn sample(&self, k: usize, row: u32, x: f32) -> Vec4 {
        self.row(self.rows[k] + row, x)
    }
}

/// The samples of a curve's row (SFX-355), by their place: every key of it, the value just
/// before a jump, and then one more wherever the straight line is farthest off, until none is
/// farther than [`ROW_ERROR`] or the row is full. A flash shorter than an even step is kept.
fn samples<T: Lerp>(curve: &Curve<T>, as4: &impl Fn(T) -> Vec4) -> Vec<(f32, Vec4)> {
    let at = |x: f32| (x, as4(curve.eval(x)));
    let mut all = vec![at(0.0), at(1.0)];
    all.extend(
        curve
            .keys()
            .iter()
            .filter(|k| k.t > 0.0 && k.t < 1.0)
            .map(|k| at(k.t)),
    );
    let mut peak = all.iter().fold(Vec4::ZERO, |m, s| m.max(s.1.abs()));
    peak = peak.max(Vec4::splat(1e-6));
    let off = |a: Vec4, b: Vec4| ((a - b).abs() / peak).max_element();
    for k in curve.keys().iter().filter(|k| k.t > 0.0 && k.t <= 1.0) {
        let before = at(k.t.next_down());
        if all.len() < ROW_SAMPLES && off(before.1, at(k.t).1) > ROW_ERROR {
            all.push(before);
        }
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.dedup_by(|a, b| a.0 == b.0);
    // The farthest a piece's line is off inside it.
    let error = |a: (f32, Vec4), b: (f32, Vec4)| {
        if b.0 - a.0 < 1e-5 {
            return 0.0;
        }
        [0.25, 0.5, 0.75]
            .map(|u| off(at(a.0 + (b.0 - a.0) * u).1, a.1 + (b.1 - a.1) * u))
            .into_iter()
            .fold(0.0, f32::max)
    };
    let mut errors: Vec<f32> = all.windows(2).map(|w| error(w[0], w[1])).collect();
    while all.len() < ROW_SAMPLES {
        let worst = (0..errors.len()).max_by(|&a, &b| errors[a].total_cmp(&errors[b]));
        let Some(i) = worst.filter(|&i| errors[i] > ROW_ERROR) else {
            break;
        };
        let middle = at((all[i].0 + all[i + 1].0) * 0.5);
        all.insert(i + 1, middle);
        errors[i] = error(all[i], middle);
        errors.insert(i + 1, error(middle, all[i + 2]));
    }
    all
}

/// A property read this update from what its emitter's particles share (SFX-355).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Read {
    /// The same for every particle.
    One(Vec4),
    /// Row `a` of the property's, blended `s` toward row `b`, over the particle's speed or age.
    Rows { speed: bool, a: u32, b: u32, s: f32 },
}

impl Read {
    fn of<T: Lerp>(p: &Prop<T>, ctx: &Ctx, as4: impl Fn(T) -> Vec4) -> Read {
        match p {
            Prop::Curve { input, .. } if input.is_particles() => Read::Rows {
                speed: *input == Input::Speed,
                a: 0,
                b: 0,
                s: 0.0,
            },
            Prop::Curve2 {
                outer,
                inner,
                curves,
            } if inner.is_particles() => {
                let (a, b, s) = curves.place(ctx.get(*outer));
                Read::Rows {
                    speed: *inner == Input::Speed,
                    a: a as u32,
                    b: b as u32,
                    s: curves.blend().weight(s, false, false),
                }
            }
            _ => Read::One(as4(p.eval(ctx))),
        }
    }

    /// Writes it as the pass reads it: the kind, the rows and the blend, then the one value.
    fn write(&self, first: u32, to: &mut [f32]) {
        let head = match *self {
            Read::One(v) => {
                to[4..8].copy_from_slice(&v.to_array());
                [0, 0, 0, 0]
            }
            Read::Rows { speed, a, b, s } => {
                to[4..8].fill(0.0);
                [1 + u32::from(speed), first + a, first + b, s.to_bits()]
            }
        };
        for (x, b) in to.iter_mut().zip(head) {
            *x = f32::from_bits(b);
        }
    }

    /// The value for a particle of normalized age `age` at `speed` of its range.
    fn value(&self, table: &Table, first: u32, age: f32, speed: f32) -> Vec4 {
        match *self {
            Read::One(v) => v,
            Read::Rows { speed: by, a, b, s } => {
                let x = if by { speed } else { age };
                let at = |row: u32| table.row(first + row, x);
                let va = at(a);
                va + (at(b) - va) * s
            }
        }
    }
}

/// One emitter's records and what its particles share after the last update (SFX-354).
#[derive(Debug, Clone, PartialEq)]
pub struct Records {
    /// Oldest first.
    births: Vec<Birth>,
    capacity: usize,
    /// The effect's age now.
    now: f32,
    /// What a particle's place is drawn through: a `Local` emitter's effect.
    pack: Affine3A,
    reads: Vec<Read>,
    /// The box of the starts since the last time it held nothing (a `Local` emitter's), and the
    /// most any particle of them travels.
    starts: Option<(Vec3, Vec3)>,
    travel: f32,
    fastest: f32,
    /// [`largest_size`] of its definition, once asked.
    largest: Option<f32>,
}

impl Records {
    pub fn new(capacity: usize) -> Self {
        Records {
            births: Vec::new(),
            capacity,
            now: 0.0,
            pack: Affine3A::IDENTITY,
            reads: Vec::new(),
            starts: None,
            travel: 0.0,
            fastest: 0.0,
            largest: None,
        }
    }

    /// It runs another definition from now on.
    pub(crate) fn redefined(&mut self) {
        self.largest = None;
    }

    /// The births of its live particles, oldest first.
    pub fn births(&self) -> &[Birth] {
        &self.births
    }

    /// Live particles.
    pub fn live(&self) -> usize {
        self.births.len()
    }

    pub fn room(&self) -> usize {
        self.capacity - self.births.len().min(self.capacity)
    }

    /// Nothing held any more; its memory kept.
    pub fn clear(&mut self) {
        self.births.clear();
        self.starts = None;
        (self.travel, self.fastest) = (0.0, 0.0);
    }

    /// The effect is `now` old: the particles past their lifetimes go.
    pub(crate) fn advance(&mut self, now: f32) {
        self.now = now;
        self.births.retain(|b| now - b.born < b.lifetime);
        if self.births.is_empty() {
            self.clear();
        }
    }

    /// A particle that was at `start` moving at `velocity` when it was born, `age` ago.
    pub(crate) fn push(
        &mut self,
        def: &EmitterDef,
        start: Vec3,
        velocity: Vec3,
        age: f32,
        lifetime: f32,
        seed: u32,
    ) {
        if self.room() == 0 {
            return;
        }
        let speed = velocity.length();
        self.births.push(Birth {
            start,
            born: self.now - age,
            direction: pack_direction(velocity),
            speed,
            lifetime,
            seed,
        });
        let pull = Pull::of(def);
        // Drag only slows it: no farther than without.
        let a = pull.gravity.length() * (1.0 + def.response_jitter.clamp(0.0, 1.0))
            + pull.wind.length();
        self.travel = self
            .travel
            .max(speed * lifetime + 0.5 * a * lifetime * lifetime);
        self.fastest = self.fastest.max(speed + a * lifetime);
        self.starts = Some(match self.starts {
            None => (start, start),
            Some((lo, hi)) => (lo.min(start), hi.max(start)),
        });
    }

    /// What its particles share this update, and the box of everything they can reach (SFX-174);
    /// `None` when there is none.
    pub(crate) fn settle(
        &mut self,
        def: &EmitterDef,
        ctx: &Ctx,
        transform: Affine3A,
    ) -> Option<(Vec3, Vec3)> {
        let local = def.space == Space::Local;
        self.pack = if local { transform } else { Affine3A::IDENTITY };
        self.reads.clear();
        if self.births.is_empty() {
            return None;
        }
        self.reads
            .push(Read::of(&def.size, ctx, |v| Vec4::new(v, 0.0, 0.0, 0.0)));
        self.reads.push(Read::of(&def.color, ctx, |v| v));
        for c in &def.custom {
            self.reads.push(Read::of(&c.value, ctx, |v| v));
        }
        // A world emitter that moves leaves its old places behind.
        if !local {
            self.starts = self
                .births
                .iter()
                .map(|b| (b.start, b.start))
                .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
        }
        let (lo, hi) = self.starts?;
        let m = self.pack.matrix3;
        let scale = m
            .x_axis
            .length()
            .max(m.y_axis.length())
            .max(m.z_axis.length());
        let largest = match self.reads[0] {
            Read::One(v) => v.x.abs(),
            Read::Rows { .. } => *self.largest.get_or_insert_with(|| largest_size(&def.size)),
        };
        let reach = self.travel * scale
            + quad_reach_long(
                def.appearance.facing,
                def.appearance.velocity_axis.length.map(|l| l.ratio),
                largest,
                self.fastest * scale,
            );
        let (c, h) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
        let c = self.pack.transform_point3(c);
        let h = Vec3::from(m.x_axis.abs() * h.x + m.y_axis.abs() * h.y + m.z_axis.abs() * h.z)
            + Vec3::splat(reach);
        Some((c - h, c + h))
    }

    /// The emitter's job for the pass (SFX-355).
    pub fn job(&self) -> Job<'_> {
        Job { records: self }
    }
}

/// The largest size a property over a particle's age or speed gives, by its keys and what lies
/// between them.
fn largest_size(p: &Prop<f32>) -> f32 {
    let of = |c: &Curve<f32>| {
        (0..=16)
            .map(|k| c.eval(k as f32 / 16.0).abs())
            .chain(c.keys().iter().map(|k| k.value.abs()))
            .fold(0.0, f32::max)
    };
    match p {
        Prop::Const(v) => v.abs(),
        Prop::Curve { curve, .. } => of(curve),
        Prop::Curve2 { curves, .. } => curves
            .curves()
            .iter()
            .map(|(_, c)| of(c))
            .fold(0.0, f32::max),
    }
}

/// An emitter as the pass gets it: [`JOB_HEAD_VEC4S`] `vec4`s, then [`PROP_VEC4S`] for each of its
/// properties.
///
/// | vec4 | x | y | z | w |
/// |---|---|---|---|---|
/// | 0 | first birth | the first particle's `vec4` in the output | `vec4`s a particle | custom channels |
/// | 1 | the effect's age | the table's `vec4` | 1: each particle ends with the plane | 0 |
/// | 2..4 | the pack transform's rows | | | |
/// | 5 | the axis facing's plane normal | | | 0 |
#[derive(Debug, Clone, Copy)]
pub struct Job<'a> {
    records: &'a Records,
}

impl Job<'_> {
    /// Its `vec4`s.
    pub fn vec4s(&self) -> usize {
        JOB_HEAD_VEC4S + self.records.reads.len() * PROP_VEC4S
    }

    /// Writes it: its births from `births` on, its particles from the output's `vec4` `out`, its
    /// table at `at` of the tables, an axis facing's `plane`.
    pub fn write(
        &self,
        to: &mut [f32],
        table: &Table,
        at: u32,
        births: u32,
        out: u32,
        plane: Option<Vec3>,
    ) {
        let r = self.records;
        let custom = r.reads.len() as u32 - 2;
        let bits = f32::from_bits;
        let stride = 4 + custom + u32::from(plane.is_some());
        to[..4].copy_from_slice(&[bits(births), bits(out), bits(stride), bits(custom)]);
        to[4..8].copy_from_slice(&[r.now, bits(at), bits(u32::from(plane.is_some())), 0.0]);
        let (m, t) = (r.pack.matrix3, r.pack.translation);
        for row in 0..3 {
            to[8 + row * 4..12 + row * 4].copy_from_slice(&[
                m.x_axis[row],
                m.y_axis[row],
                m.z_axis[row],
                t[row],
            ]);
        }
        let n = plane.unwrap_or(Vec3::ZERO);
        to[20..24].copy_from_slice(&[n.x, n.y, n.z, 0.0]);
        for ((read, first), to) in r.reads.iter().zip(&table.rows).zip(
            to[JOB_HEAD_VEC4S * 4..]
                .as_chunks_mut::<{ PROP_VEC4S * 4 }>()
                .0,
        ) {
            read.write(*first, to);
        }
    }
}

/// Particle `i` as the pass writes it (SFX-354, SFX-355), in the batch layout (without an axis
/// facing's plane): the definition the shader repeats.
pub fn particle(def: &EmitterDef, table: &Table, records: &Records, i: usize) -> Vec<f32> {
    let b = &records.births[i];
    let age = (records.now - b.born).max(0.0);
    let norm = (age / b.lifetime).clamp(0.0, 1.0);
    let pull = Pull::of(def);
    let a = pull.a(response(b.seed, def.response_jitter));
    let (p, v) = flow(b.start, b.velocity(), age, pull.k, a);
    let speed = Ctx::speed_fraction(v.length(), def.speed_range);
    let value = |k: usize| records.reads[k].value(table, table.rows[k], norm, speed);
    let (p, v) = (
        records.pack.transform_point3(p),
        records.pack.transform_vector3(v),
    );
    let (rotation, spin) = turn(def, b.seed);
    let color = value(1);
    let mut out = vec![p.x, p.y, p.z, norm, v.x, v.y, v.z, value(0).x];
    out.extend_from_slice(&color.to_array());
    out.extend_from_slice(&[
        rotation + spin * age,
        age,
        b.lifetime,
        f32::from_bits(b.seed),
    ]);
    for k in 2..records.reads.len() {
        out.extend_from_slice(&value(k).to_array());
    }
    out
}

/// Where the records of `records` stand at their emitter's age, for a sort (SFX-186): each
/// live particle's place in the world.
pub fn places(def: &EmitterDef, records: &Records) -> Vec<Vec3> {
    let pull = Pull::of(def);
    records
        .births
        .iter()
        .map(|b| {
            let age = (records.now - b.born).max(0.0);
            let a = pull.a(response(b.seed, def.response_jitter));
            let (p, _) = flow(b.start, b.velocity(), age, pull.k, a);
            records.pack.transform_point3(p)
        })
        .collect()
}

//! Simulation on the GPU (spec `docs/spec.md` SFX-146..SFX-150): what the core keeps of an
//! emitter whose particles a compute pass moves, and what it hands that pass each update.
//!
//! The core still decides what is born (the same draws from the emitter's generator as on the
//! CPU) and counts the particles in [`Slots`]; it holds no positions. Each update it gives the
//! adapter a [`GpuFrame`]: the particles born ([`Spawn`]), the step's numbers ([`Step`]) and
//! the properties the GPU evaluates per particle as tables ([`lookup`]). The compute shader
//! repeats `field::act`, `step_particles` and the packing; nothing here touches a GPU.

use crate::batch::BatchLayout;
use crate::curve::Curve;
use crate::effect::EffectDef;
use crate::emitter::{EmitterDef, Facing, Simulation, Space};
use crate::field::{Bounds, Field, Frame};
use crate::light::LightSpread;
use crate::pool::{Particle, ParticlePool};
use crate::prop::{Ctx, Input, MAX_PARAMS, Prop};
use crate::rng::hash_u32;
use glam::{Affine3A, Quat, Vec3, Vec4};
use std::sync::Arc;

/// The most fields a GPU emitter has (SFX-146).
pub const MAX_FIELDS: usize = 8;
/// Samples in a table row (SFX-149).
pub const TABLE_SAMPLES: usize = 128;
/// `f32`s in a table row: its kind, then its samples (SFX-149).
pub const ROW_FLOATS: usize = TABLE_SAMPLES + 1;
/// `vec4`s in a spawn record (SFX-148).
pub const SPAWN_VEC4S: usize = 4;
/// `vec4`s the GPU keeps per slot: position and age; velocity and lifetime; rotation, spin, the
/// seed's bits and 0; axis and 0.
pub const STATE_VEC4S: usize = 4;

/// A row that reads no per-particle input (SFX-149).
pub const ROW_CONST: u32 = 0;
/// A row over `ParticleAgeNorm`.
pub const ROW_AGE: u32 = 1;
/// A row over `Speed`.
pub const ROW_SPEED: u32 = 2;
/// A row over a number the field gives (a falloff over the distance fraction).
pub const ROW_GIVEN: u32 = 3;

/// The fields' kinds in a [`Step`] (SFX-150).
pub const FIELD_GRAVITY: u32 = 1;
pub const FIELD_DRAG: u32 = 2;
pub const FIELD_AIR: u32 = 3;
pub const FIELD_RADIAL: u32 = 4;
pub const FIELD_VORTEX: u32 = 5;
pub const FIELD_NOISE: u32 = 6;
pub const FIELD_JITTER: u32 = 7;
pub const FIELD_PLANE: u32 = 8;
pub const FIELD_KILL: u32 = 9;
/// SFX-266.
pub const FIELD_ORBIT: u32 = 10;

/// What keeps an emitter on the CPU (SFX-146).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unsupported {
    /// A custom field: a function only the CPU can call.
    CustomField,
    /// A dust field sets particles' ages (SFX-171).
    DustField,
    /// More than [`MAX_FIELDS`] fields.
    TooManyFields,
    /// A ribbon joins the particles in birth order.
    Ribbon,
    /// A glow wave is computed as the CPU packs.
    Wave,
    /// A palette tint is computed as the CPU packs.
    Palette,
    /// A blackbody tint is computed as the CPU packs.
    Blackbody,
    /// A light layer follows the emitter's particles.
    Light,
    /// Another emitter spawns at this one's particles.
    Parent,
    /// A property reads both the particle's age and its speed.
    TwoInputs,
    /// Its particles are physics bodies (SFX-218).
    Bodies,
}

impl Unsupported {
    /// The reason in a few words, for an editor or a log line.
    pub fn text(&self) -> &'static str {
        match self {
            Unsupported::CustomField => "a custom field",
            Unsupported::DustField => "a dust field",
            Unsupported::TooManyFields => "more than 8 fields",
            Unsupported::Ribbon => "a ribbon facing",
            Unsupported::Wave => "a glow wave",
            Unsupported::Palette => "a palette tint",
            Unsupported::Blackbody => "a blackbody tint",
            Unsupported::Light => "a light following its particles",
            Unsupported::Parent => "a child emitter spawning at its particles",
            Unsupported::TwoInputs => "a property over both the particle's age and its speed",
            Unsupported::Bodies => "particles as physics bodies",
        }
    }
}

fn two_inputs<T: crate::curve::Lerp>(p: &Prop<T>) -> bool {
    p.reads(Input::ParticleAgeNorm) && p.reads(Input::Speed)
}

/// The properties of a field the GPU evaluates per particle.
fn field_props(field: &Field) -> Vec<&Prop<f32>> {
    match field {
        Field::Air { rate, .. } => vec![rate],
        Field::Radial { strength, .. } => vec![strength],
        Field::Vortex { strength, pull, .. } => vec![strength, pull],
        Field::Noise { strength, .. } => vec![strength],
        Field::Jitter { strength, rate } => vec![strength, rate],
        // SFX-266.
        Field::Orbit { radius, speed, .. } => vec![radius, speed],
        _ => Vec::new(),
    }
}

/// What keeps emitter `e` of `effect` on the CPU, in a fixed order; empty when nothing does
/// (or there is no such emitter) (SFX-146).
pub fn unsupported(effect: &EffectDef, e: usize) -> Vec<Unsupported> {
    let mut out = Vec::new();
    let Some(def) = effect.emitters.get(e) else {
        return out;
    };
    if def.fields.iter().any(|f| matches!(f, Field::Custom(_))) {
        out.push(Unsupported::CustomField);
    }
    if def.fields.iter().any(|f| matches!(f, Field::Dust { .. })) {
        out.push(Unsupported::DustField);
    }
    if def.fields.len() > MAX_FIELDS {
        out.push(Unsupported::TooManyFields);
    }
    if matches!(def.appearance.facing, Facing::Ribbon { .. }) {
        out.push(Unsupported::Ribbon);
    }
    if !def.wave.is_off() {
        out.push(Unsupported::Wave);
    }
    if def.palette.amount != 0.0 {
        out.push(Unsupported::Palette);
    }
    if def.blackbody.amount != 0.0 {
        out.push(Unsupported::Blackbody);
    }
    if effect.lights.iter().any(|l| {
        matches!(
            l.spread,
            LightSpread::Particles { emitter }
            | LightSpread::Bins { emitter, .. }
            | LightSpread::PerParticle { emitter, .. } if emitter == e
        )
    }) {
        out.push(Unsupported::Light);
    }
    if crate::effect::child_parents(&effect.emitters).contains(&Some(e)) {
        out.push(Unsupported::Parent);
    }
    if two_inputs(&def.size)
        || two_inputs(&def.color)
        || def.custom.iter().any(|c| two_inputs(&c.value))
        || def
            .fields
            .iter()
            .any(|f| field_props(f).into_iter().any(two_inputs))
    {
        out.push(Unsupported::TwoInputs);
    }
    if def.bodies.is_some() {
        out.push(Unsupported::Bodies);
    }
    out
}

/// Whether emitter `e` of `effect` runs on the GPU when the instance has a backend (SFX-146):
/// it asks for it and nothing keeps it on the CPU.
pub fn effective(effect: &EffectDef, e: usize) -> bool {
    effect
        .emitters
        .get(e)
        .is_some_and(|d| d.simulation == Simulation::Gpu)
        && unsupported(effect, e).is_empty()
}

/// Whether a prewarm's steps of `def` can be played by the GPU (SFX-229): nothing the step
/// reads but its time changes from one of them to the next while the effect stands still with
/// the same inputs: no animation drives the emitter (SFX-165) and no table row reads the
/// effect's age (SFX-149).
pub fn steady(def: &EmitterDef) -> bool {
    def.animate.is_empty() && !rows_read(def, Input::NodeAge)
}

/// The effect's age after replayed step `j` (from 0) of a spawn record with `replay` (SFX-229):
/// `replay_time − (replay − 2 − j)·replay_dt`, so the last of its `replay − 1` steps ends at
/// `replay_time`, the age after the prewarm. The compute shader's replay loop reads the fields
/// at this time (the core's steps read them at the age after each step).
pub fn replay_step_time(replay_time: f32, replay_dt: f32, replay: u32, j: u32) -> f32 {
    replay_time - replay.saturating_sub(2).saturating_sub(j) as f32 * replay_dt
}

/// A table's value at `x` (SFX-149): between the two samples around `clamp(x, 0, 1)·(n − 1)`,
/// linearly; a NaN `x` reads the first sample. The compute shader's `table` is this.
pub fn lookup(samples: &[f32], x: f32) -> f32 {
    let n = samples.len();
    if n == 0 {
        return 0.0;
    }
    if n == 1 || x.is_nan() {
        return samples[0];
    }
    let t = x.clamp(0.0, 1.0) * (n - 1) as f32;
    let i = (t.floor() as usize).min(n - 2);
    let f = t - i as f32;
    samples[i] + (samples[i + 1] - samples[i]) * f
}

/// The per-particle input a property's row runs over (SFX-149).
fn row_kind<T: crate::curve::Lerp>(p: &Prop<T>) -> u32 {
    if p.reads(Input::Speed) {
        ROW_SPEED
    } else if p.reads(Input::ParticleAgeNorm) {
        ROW_AGE
    } else {
        ROW_CONST
    }
}

/// `ctx` with the row's input at `x`.
fn at(ctx: &Ctx, kind: u32, x: f32) -> Ctx {
    let mut c = *ctx;
    match kind {
        ROW_AGE => c.particle_age_norm = x,
        ROW_SPEED => c.particle_speed = x,
        _ => {}
    }
    c
}

fn sample_x(k: usize) -> f32 {
    k as f32 / (TABLE_SAMPLES - 1) as f32
}

/// Appends the row of a number (SFX-149).
pub fn push_row(out: &mut Vec<f32>, p: &Prop<f32>, ctx: &Ctx) {
    let kind = row_kind(p);
    out.push(kind as f32);
    out.extend((0..TABLE_SAMPLES).map(|k| p.eval(&at(ctx, kind, sample_x(k)))));
}

/// Appends the four rows of a `vec4` (SFX-149): x, y, z, w.
pub fn push_rows4(out: &mut Vec<f32>, p: &Prop<Vec4>, ctx: &Ctx) {
    let kind = row_kind(p);
    let start = out.len();
    out.resize(start + 4 * ROW_FLOATS, 0.0);
    for c in 0..4 {
        out[start + c * ROW_FLOATS] = kind as f32;
    }
    for k in 0..TABLE_SAMPLES {
        let v = p.eval(&at(ctx, kind, sample_x(k))).to_array();
        for (c, x) in v.into_iter().enumerate() {
            out[start + c * ROW_FLOATS + 1 + k] = x;
        }
    }
}

/// Appends the row of a curve over a number the field gives (SFX-149).
pub fn push_curve(out: &mut Vec<f32>, curve: &Curve<f32>) {
    out.push(ROW_GIVEN as f32);
    out.extend((0..TABLE_SAMPLES).map(|k| curve.eval(sample_x(k))));
}

/// The first row of the custom channels (after size and colour).
pub const ROW_CUSTOM: u32 = 5;

/// An emitter's tables at `ctx` (SFX-149): size; colour; the custom channels; the fields' rows.
pub fn tables(def: &EmitterDef, ctx: &Ctx) -> Vec<f32> {
    let mut out = Vec::new();
    push_row(&mut out, &def.size, ctx);
    push_rows4(&mut out, &def.color, ctx);
    for channel in &def.custom {
        push_rows4(&mut out, &channel.value, ctx);
    }
    for field in &def.fields {
        for p in field_props(field) {
            push_row(&mut out, p, ctx);
        }
        match field {
            Field::Radial { falloff, .. } | Field::Vortex { falloff, .. } => {
                push_curve(&mut out, falloff);
            }
            _ => {}
        }
    }
    out
}

/// Row `r`'s kind and samples in `tables`.
pub fn row(tables: &[f32], r: usize) -> (u32, &[f32]) {
    let at = r * ROW_FLOATS;
    (tables[at] as u32, &tables[at + 1..at + ROW_FLOATS])
}

/// Whether any property the tables hold reads `input` (so they change when it does).
fn rows_read(def: &EmitterDef, input: Input) -> bool {
    def.size.reads(input)
        || def.color.reads(input)
        || def.custom.iter().any(|c| c.value.reads(input))
        || def
            .fields
            .iter()
            .any(|f| field_props(f).into_iter().any(|p| p.reads(input)))
}

/// The inputs a set of tables was built with, bit for bit: those a row reads (SFX-149), 0 for
/// the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TableKey {
    intensity: u32,
    lod: u32,
    node_age: u32,
    params: [u32; MAX_PARAMS],
}

impl TableKey {
    fn new(def: &EmitterDef, ctx: &Ctx) -> Self {
        let read = |input: Input, value: f32| {
            if rows_read(def, input) {
                value.to_bits()
            } else {
                0
            }
        };
        let mut params = [0; MAX_PARAMS];
        for (k, p) in params.iter_mut().enumerate() {
            *p = read(Input::Param(k as u8), ctx.params[k]);
        }
        TableKey {
            intensity: read(Input::Intensity, ctx.intensity),
            lod: read(Input::Lod, ctx.lod),
            node_age: read(Input::NodeAge, ctx.node_age),
            params,
        }
    }
}

/// A GPU emitter's slots (SFX-147): each free, or holding one particle's age and lifetime.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Slots {
    age: Vec<f32>,
    /// `0` for a free slot.
    lifetime: Vec<f32>,
    /// SFX-175: each slot's spawn place, spawn speed and age at spawn.
    origin: Vec<Vec3>,
    velocity: Vec<Vec3>,
    seed: Vec<u32>,
    born: Vec<f32>,
    stale: Vec<bool>,
    live: u32,
    high: u32,
    /// No slot below it is free.
    cursor: u32,
}

impl Slots {
    pub fn new(capacity: usize) -> Self {
        Slots {
            age: vec![0.0; capacity],
            lifetime: vec![0.0; capacity],
            origin: vec![Vec3::ZERO; capacity],
            velocity: vec![Vec3::ZERO; capacity],
            seed: vec![0; capacity],
            born: vec![0.0; capacity],
            stale: vec![false; capacity],
            live: 0,
            high: 0,
            cursor: 0,
        }
    }

    pub fn capacity(&self) -> usize {
        self.age.len()
    }

    /// Held slots.
    pub fn live(&self) -> u32 {
        self.live
    }

    /// The highest held slot plus one; 0 with none.
    pub fn high(&self) -> u32 {
        self.high
    }

    /// Free slots.
    pub fn room(&self) -> usize {
        self.capacity() - self.live as usize
    }

    /// Slot `i`'s particle's age and lifetime; none for a free slot.
    pub fn held(&self, i: usize) -> Option<(f32, f32)> {
        (self.lifetime.get(i).copied()? > 0.0).then(|| (self.age[i], self.lifetime[i]))
    }

    /// Every held slot `dt` older; one whose age reaches its lifetime becomes free.
    pub fn advance(&mut self, dt: f32) {
        for i in 0..self.high as usize {
            if self.lifetime[i] > 0.0 {
                self.age[i] += dt;
                if self.age[i] >= self.lifetime[i] {
                    self.lifetime[i] = 0.0;
                    self.live -= 1;
                    self.cursor = self.cursor.min(i as u32);
                }
            }
        }
        while self.high > 0 && self.lifetime[self.high as usize - 1] == 0.0 {
            self.high -= 1;
        }
    }

    /// The lowest free slot now holds a particle of `age` and `lifetime` (positive); none when
    /// every slot is held.
    pub fn take(&mut self, age: f32, lifetime: f32) -> Option<u32> {
        let n = self.capacity() as u32;
        while self.cursor < n && self.lifetime[self.cursor as usize] > 0.0 {
            self.cursor += 1;
        }
        if self.cursor >= n {
            return None;
        }
        let slot = self.cursor;
        self.age[slot as usize] = age;
        self.lifetime[slot as usize] = lifetime;
        self.origin[slot as usize] = Vec3::ZERO;
        self.velocity[slot as usize] = Vec3::ZERO;
        self.seed[slot as usize] = 0;
        self.born[slot as usize] = age;
        self.stale[slot as usize] = false;
        self.cursor += 1;
        self.live += 1;
        self.high = self.high.max(slot + 1);
        Some(slot)
    }

    /// Slot `slot`'s particle started at `origin` moving at `velocity`, of `seed` (SFX-175,
    /// SFX-182).
    pub fn place(&mut self, slot: u32, origin: Vec3, velocity: Vec3, seed: u32) {
        let i = slot as usize;
        if i < self.capacity() {
            (self.origin[i], self.velocity[i], self.seed[i]) = (origin, velocity, seed);
        }
    }

    /// The box every held slot's particle lies in (SFX-175) for `reach`, in the world: each
    /// slot's travel box (through `pack` for a local emitter) grown by its quad's reach in world
    /// units; `None` with no held slot or with a stale one ([`Slots::stale`]).
    pub fn bounds(&self, reach: &Reach, pack: Option<Affine3A>) -> Option<(Vec3, Vec3)> {
        // A local emitter's speeds are scaled by the transform into the world; its sizes are not.
        let scale = pack.map_or(1.0, |t| {
            t.matrix3
                .x_axis
                .length()
                .max(t.matrix3.y_axis.length())
                .max(t.matrix3.z_axis.length())
        });
        let mut out: Option<(Vec3, Vec3)> = None;
        for i in 0..self.high as usize {
            if self.lifetime[i] > 0.0 {
                if self.stale[i] {
                    return None;
                }
                let t = (self.age[i] - self.born[i]).max(0.0);
                // SFX-182: a closed emitter's particle exactly where its flow puts it.
                if let Some(pull) = &reach.closed {
                    let r = crate::field::response(self.seed[i], reach.jitter);
                    let (p, v) =
                        crate::closed::flow(self.origin[i], self.velocity[i], t, pull.k, pull.a(r));
                    let (p, v) = match pack {
                        Some(m) => (m.transform_point3(p), m.transform_vector3(v)),
                        None => (p, v),
                    };
                    let r = reach.particle(v.length()) + 1e-3 * (1.0 + p.length());
                    let (lo, hi) = (p - Vec3::splat(r), p + Vec3::splat(r));
                    out = Some(match out {
                        None => (lo, hi),
                        Some((a, b)) => (a.min(lo), b.max(hi)),
                    });
                    continue;
                }
                let s = self.velocity[i].length().max(reach.wind);
                let travel = s * t + reach.gravity * t * t;
                let local = (
                    self.origin[i] - Vec3::splat(travel),
                    self.origin[i] + Vec3::splat(travel),
                );
                let (lo, hi) = match pack {
                    Some(t) => transform_box(t, local),
                    None => local,
                };
                let r = reach.particle(scale * (s + reach.gravity * t));
                let (lo, hi) = (lo - Vec3::splat(r), hi + Vec3::splat(r));
                out = Some(match out {
                    None => (lo, hi),
                    Some((a, b)) => (a.min(lo), b.max(hi)),
                });
            }
        }
        out
    }

    /// Every held slot's particle moved under fields the bound no longer knows (a new
    /// definition changed them, SFX-175): the box is not given until they are gone.
    pub fn stale(&mut self) {
        for i in 0..self.high as usize {
            if self.lifetime[i] > 0.0 {
                self.stale[i] = true;
            }
        }
    }

    /// Every slot free.
    pub fn clear(&mut self) {
        self.lifetime.fill(0.0);
        self.live = 0;
        self.high = 0;
        self.cursor = 0;
    }
}

/// What bounds a GPU emitter's particles (SFX-175): the most its gravity fields add to the speed
/// a second, the fastest wind of its air fields, its largest size and its facing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    /// SFX-182: a closed emitter's pull (its particles' places are exact) and response jitter.
    pub closed: Option<crate::closed::Pull>,
    pub jitter: f32,
    /// The gravity fields' lengths summed, times the largest response (SFX-116).
    pub gravity: f32,
    pub wind: f32,
    pub size: f32,
    pub facing: Facing,
    /// SFX-356: a velocity quad's own length per unit of size ([`crate::QuadLength::ratio`]).
    pub length: Option<f32>,
    /// SFX-194, SFX-332: a mesh particle's reach per unit of size
    /// ([`ParticleMesh::reach`](crate::ParticleMesh::reach): its extent times its largest
    /// scale, plus how far its displacement moves a vertex); `None` for quads.
    pub mesh: Option<f32>,
}

impl Reach {
    /// How far a particle moving at `speed` reaches from its centre (SFX-173, SFX-194).
    pub fn particle(&self, speed: f32) -> f32 {
        match self.mesh {
            Some(k) => k * self.size,
            None => crate::emitter::quad_reach_long(self.facing, self.length, self.size, speed),
        }
    }

    /// The reach of `def` with its size table row `size` (SFX-175); `None` when the emitter is
    /// unbounded.
    pub fn of(def: &EmitterDef, size: &[f32]) -> Option<Reach> {
        if def.appearance.screen_size || def.animate.iter().any(|a| a.path.starts_with("fields[")) {
            return None;
        }
        // SFX-194: an asset mesh's extent is not known to the core.
        let mesh = match &def.appearance.mesh {
            None => None,
            Some(m) => Some(m.reach()?),
        };
        let (mut gravity, mut wind) = (0.0f32, 0.0f32);
        for field in &def.fields {
            match field {
                Field::Gravity(g) => gravity += g.length(),
                Field::Air { wind: w, .. } => wind = wind.max(w.length()),
                Field::LinearDrag(k) if *k >= 0.0 => {}
                Field::Kill { .. } | Field::Dust { .. } => {}
                _ => return None,
            }
        }
        let size = size.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        // SFX-116: a particle's response scales every push by up to 1 + jitter (in [0, 1]);
        // drag stays a factor in [−1, 1] and air is not scaled.
        let gravity = gravity * (1.0 + def.response_jitter.clamp(0.0, 1.0));
        let reach = Reach {
            // SFX-182: exact only while the forces keep their directions (a field frame that
            // turns gravity or wind with the instance changes them under the particles).
            closed: (crate::closed::is_closed(def)
                && (def.field_space == crate::emitter::FieldSpace::World
                    || def.space == crate::emitter::Space::Local
                    || def
                        .fields
                        .iter()
                        .all(|f| !matches!(f, Field::Gravity(_) | Field::Air { .. }))))
            .then(|| crate::closed::Pull::of(def)),
            jitter: def.response_jitter,
            gravity,
            wind,
            size,
            facing: def.appearance.facing,
            length: def.appearance.velocity_axis.length.map(|l| l.ratio),
            mesh,
        };
        (gravity.is_finite() && wind.is_finite() && size.is_finite()).then_some(reach)
    }
}

/// A box taken through `t`: the box of its eight corners.
pub fn transform_box(t: Affine3A, (lo, hi): (Vec3, Vec3)) -> (Vec3, Vec3) {
    let mut out = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for k in 0..8 {
        let c = Vec3::new(
            if k & 1 == 0 { lo.x } else { hi.x },
            if k & 2 == 0 { lo.y } else { hi.y },
            if k & 4 == 0 { lo.z } else { hi.z },
        );
        let p = t.transform_point3(c);
        out = (out.0.min(p), out.1.max(p));
    }
    out
}

/// A particle born in an update and the slot it takes (SFX-148).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spawn {
    pub slot: u32,
    pub particle: Particle,
    /// SFX-229: `0` for a particle written as it is. `r > 0` for one born in a prewarm, as
    /// it was at the end of the step it was born in: the GPU first plays it `r − 1` steps of
    /// [`Step::replay_dt`] (the prewarm's steps after that one) and then the update's own step.
    pub replay: u32,
}

impl Spawn {
    /// The record the GPU reads (SFX-148): position and age; velocity and lifetime; rotation,
    /// spin, the seed's bits, the slot as a number; axis and the replay count (SFX-229).
    pub fn floats(&self) -> [f32; SPAWN_VEC4S * 4] {
        let p = &self.particle;
        [
            p.position.x,
            p.position.y,
            p.position.z,
            p.age,
            p.velocity.x,
            p.velocity.y,
            p.velocity.z,
            p.lifetime,
            p.rotation,
            p.spin,
            f32::from_bits(p.seed),
            self.slot as f32,
            p.axis.x,
            p.axis.y,
            p.axis.z,
            self.replay as f32,
        ]
    }
}

/// One field of a [`Step`] (SFX-150).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FieldStep {
    /// `FIELD_*`.
    pub kind: u32,
    /// `0` everywhere, `1` a sphere, `2` a box.
    pub bounds: u32,
    /// The first of its table rows.
    pub row: u32,
    /// The noise's seed, already hashed with the instance's.
    pub seed: u32,
    /// A plane's `kill`, a kill region's `inside`.
    pub flag: u32,
    pub a: Vec4,
    pub b: Vec4,
    pub c: Vec4,
    /// The bounds' centre and a sphere's radius.
    pub bounds_a: Vec4,
    /// A box's half extents.
    pub bounds_b: Vec4,
}

/// What one update's step needs besides the tables (SFX-150).
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// SFX-182: a closed emitter's pull (its particles move by `closed::flow`); none: stepped.
    pub closed: Option<crate::closed::Pull>,
    pub dt: f32,
    /// The instance's age after the update.
    pub time: f32,
    pub seed: u32,
    /// The slots the step visits.
    pub slots: u32,
    /// The slots drawn (`high` after the update).
    pub count: u32,
    /// Spawn records.
    pub spawns: u32,
    /// SFX-229: the length of a prewarm's steps and the instance's age after the last of them,
    /// for the spawn records with a replay count; both `0` in an update without such records.
    pub replay_dt: f32,
    pub replay_time: f32,
    pub reset: bool,
    pub perp: bool,
    /// `vec4`s per packed particle.
    pub stride: u32,
    pub custom: u32,
    pub response_jitter: f32,
    pub speed_range: (f32, f32),
    /// An axis facing's plane normal in the world; zero for another facing.
    pub plane: Vec3,
    /// The field frame.
    pub transform: Affine3A,
    pub inverse: Affine3A,
    /// What packing writes positions and velocities through.
    pub pack: Affine3A,
    pub fields: Vec<FieldStep>,
    /// SFX-215: the moving obstacles in the pool's space (at most
    /// [`crate::obstacle::MAX_OBSTACLES`]) and how the particles react; none: they pass through.
    pub obstacles: Vec<crate::obstacle::Obstacle>,
    pub obstacle_response: Option<crate::obstacle::ObstacleResponse>,
}

impl Default for Step {
    fn default() -> Self {
        Step {
            closed: None,
            dt: 0.0,
            time: 0.0,
            seed: 0,
            slots: 0,
            count: 0,
            spawns: 0,
            replay_dt: 0.0,
            replay_time: 0.0,
            reset: false,
            perp: false,
            stride: 4,
            custom: 0,
            response_jitter: 0.0,
            speed_range: crate::emitter::DEFAULT_SPEED_RANGE,
            plane: Vec3::ZERO,
            transform: Affine3A::IDENTITY,
            inverse: Affine3A::IDENTITY,
            pack: Affine3A::IDENTITY,
            fields: Vec::new(),
            obstacles: Vec::new(),
            obstacle_response: None,
        }
    }
}

fn bounds_step(f: &mut FieldStep, bounds: &Bounds) {
    match *bounds {
        Bounds::Everywhere => {}
        Bounds::Sphere { center, radius } => {
            f.bounds = 1;
            f.bounds_a = center.extend(radius);
        }
        Bounds::Box {
            center,
            half_extents,
        } => {
            f.bounds = 2;
            f.bounds_a = center.extend(0.0);
            f.bounds_b = half_extents.abs().extend(0.0);
        }
    }
}

/// The fields of `def` for a step in `frame` (SFX-150), their rows after the `first_row`.
pub(crate) fn field_steps(def: &EmitterDef, frame: &Frame, first_row: u32) -> Vec<FieldStep> {
    let mut row = first_row;
    def.fields
        .iter()
        .map(|field| {
            let mut f = FieldStep {
                row,
                ..FieldStep::default()
            };
            match field {
                Field::Gravity(g) => {
                    f.kind = FIELD_GRAVITY;
                    f.a = g.extend(0.0);
                }
                Field::LinearDrag(k) => {
                    f.kind = FIELD_DRAG;
                    f.a.x = *k;
                }
                Field::Air { wind, .. } => {
                    f.kind = FIELD_AIR;
                    f.a = wind.extend(0.0);
                    row += 1;
                }
                Field::Radial {
                    center,
                    radius,
                    approach,
                    bounds,
                    ..
                } => {
                    f.kind = FIELD_RADIAL;
                    f.a = frame.transform.transform_point3(*center).extend(*radius);
                    f.b.x = *approach;
                    bounds_step(&mut f, bounds);
                    row += 2;
                }
                Field::Vortex {
                    center,
                    axis,
                    radius,
                    bounds,
                    ..
                } => {
                    f.kind = FIELD_VORTEX;
                    f.a = frame.transform.transform_point3(*center).extend(*radius);
                    f.b = frame.transform.transform_vector3(*axis).extend(0.0);
                    bounds_step(&mut f, bounds);
                    row += 3;
                }
                Field::Noise {
                    frequency,
                    scroll,
                    seed,
                    bounds,
                    ..
                } => {
                    f.kind = FIELD_NOISE;
                    f.a.x = *frequency;
                    f.b = scroll.extend(0.0);
                    f.seed = hash_u32(frame.seed ^ *seed);
                    bounds_step(&mut f, bounds);
                    row += 1;
                }
                Field::Jitter { .. } => {
                    f.kind = FIELD_JITTER;
                    row += 2;
                }
                Field::Plane {
                    point,
                    normal,
                    restitution,
                    friction,
                    kill,
                } => {
                    let (q, n) = crate::field::plane_world(frame.transform, *point, *normal);
                    f.kind = FIELD_PLANE;
                    f.a = q.extend(0.0);
                    f.b = n.extend(0.0);
                    f.c = Vec4::new(*restitution, *friction, 0.0, 0.0);
                    f.flag = u32::from(*kill);
                }
                Field::Kill { bounds, inside } => {
                    f.kind = FIELD_KILL;
                    f.flag = u32::from(*inside);
                    // A kill region tests its bounds itself: `everywhere` holds every point.
                    bounds_step(&mut f, bounds);
                }
                // SFX-266.
                Field::Orbit {
                    center,
                    axis,
                    pull,
                    band,
                    bounds,
                    ..
                } => {
                    f.kind = FIELD_ORBIT;
                    f.a = frame.transform.transform_point3(*center).extend(*pull);
                    f.b = frame.transform.transform_vector3(*axis).extend(0.0);
                    if let Some((low, high)) = band {
                        f.c = Vec4::new(*low, *high, 0.0, 0.0);
                        f.flag = 1;
                    }
                    bounds_step(&mut f, bounds);
                    row += 2;
                }
                // Not on the GPU (`unsupported`): no kind, so the step leaves it out.
                Field::Custom(_) | Field::Dust { .. } => {}
            }
            f
        })
        .collect()
}

/// What the core keeps of a GPU emitter (SFX-147, SFX-148).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GpuState {
    pub slots: Slots,
    pub spawns: Vec<Spawn>,
    pub reset: bool,
    /// `high` before the update.
    pub prev_high: u32,
    pub step: Step,
    /// SFX-175: the box after the update (in the world) and whether none can be given.
    pub bounds: Option<(Vec3, Vec3)>,
    pub unbounded: bool,
    tables: Arc<Vec<f32>>,
    version: u32,
    key: Option<TableKey>,
    /// SFX-229: the particles born in a prewarm so far, each with the step it was born in
    /// (from 1), as it was at the end of that step.
    carried: Vec<(u32, Spawn)>,
    /// SFX-229: this update's replay: the prewarm's step and the age after its last.
    replay: Option<(f32, f32)>,
}

impl GpuState {
    /// The slots of an emitter taking over `pool`'s particles (SFX-148), as many as the pool
    /// holds at most: particle `i` in slot `i`, each a spawn, with a reset.
    pub fn adopt(pool: &mut ParticlePool) -> Self {
        let mut slots = Slots::new(pool.capacity());
        let spawns = (0..pool.len())
            .filter_map(|i| {
                let particle = pool.get(i);
                slots.take(particle.age, particle.lifetime).map(|slot| {
                    slots.place(slot, particle.position, particle.velocity, particle.seed);
                    Spawn {
                        slot,
                        particle,
                        replay: 0,
                    }
                })
            })
            .collect();
        pool.clear();
        GpuState {
            slots,
            spawns,
            reset: true,
            prev_high: 0,
            step: Step::default(),
            bounds: None,
            unbounded: false,
            tables: Arc::new(Vec::new()),
            version: 0,
            key: None,
            carried: Vec::new(),
            replay: None,
        }
    }

    /// The start of an update: the last one's spawns and reset are gone.
    pub fn begin(&mut self) {
        self.spawns.clear();
        self.reset = false;
        self.replay = None;
        self.prev_high = self.slots.high();
    }

    /// The end of step `step` (from 1) of a prewarm (SFX-229): its births are kept for the
    /// update after the prewarm instead of handed out now.
    pub fn keep(&mut self, step: u32) {
        self.carried
            .extend(self.spawns.drain(..).map(|s| (step, s)));
    }

    /// The update after a prewarm of `steps` steps of `dt`, the instance `time` old after the
    /// last (SFX-229): a reset, then the prewarm's particles that still hold their slots, each
    /// with the steps it has to be played (its birth's later steps, and this update's), then
    /// this update's own births.
    pub fn release(&mut self, steps: u32, dt: f32, time: f32) {
        self.reset = true;
        let carried = std::mem::take(&mut self.carried);
        if carried.is_empty() {
            return;
        }
        // Per slot, the last of the prewarm's births in it; none where this update's births
        // took the slot.
        let mut last = vec![usize::MAX; self.slots.capacity()];
        for (i, (_, s)) in carried.iter().enumerate() {
            last[s.slot as usize] = i;
        }
        for s in &self.spawns {
            last[s.slot as usize] = usize::MAX;
        }
        let mut spawns: Vec<Spawn> = carried
            .iter()
            .enumerate()
            .filter(|(i, (_, s))| {
                last[s.slot as usize] == *i && self.slots.held(s.slot as usize).is_some()
            })
            .map(|(_, (born, s))| Spawn {
                replay: steps.saturating_sub(*born) + 1,
                ..*s
            })
            .collect();
        if spawns.is_empty() {
            return;
        }
        spawns.append(&mut self.spawns);
        self.spawns = spawns;
        self.replay = Some((dt, time));
    }

    /// Every slot free and a reset (an emitter switched off, SFX-147); nothing when none is held.
    pub fn empty(&mut self) {
        if self.slots.high() > 0 || self.prev_high > 0 {
            self.slots.clear();
            self.reset = true;
        }
    }

    /// The tables are built anew at the next [`Self::finish`] (a new definition).
    pub fn invalidate(&mut self) {
        self.key = None;
    }

    /// The end of an update: the step's numbers (SFX-150) and the tables (SFX-149).
    pub fn finish(
        &mut self,
        def: &EmitterDef,
        ctx: &Ctx,
        frame: &Frame,
        dt: f32,
        rotation: Quat,
        obstacles: Option<&(
            Vec<crate::obstacle::Obstacle>,
            crate::obstacle::ObstacleResponse,
        )>,
    ) {
        let key = TableKey::new(def, ctx);
        // SFX-165: an animation driving a field's number changes its rows every update.
        let animated = def.animate.iter().any(|a| a.path.starts_with("fields["));
        if self.key != Some(key) || animated {
            self.tables = Arc::new(tables(def, ctx));
            self.version = self.version.wrapping_add(1);
            self.key = Some(key);
        }
        let local = def.space == Space::Local;
        let custom = def.custom.len();
        let perp = def.appearance.facing.is_perp();
        let field_frame = if local {
            Frame {
                transform: Affine3A::IDENTITY,
                inverse: Affine3A::IDENTITY,
                ..*frame
            }
        } else {
            *frame
        };
        let capacity = self.slots.capacity() as u32;
        self.step = Step {
            closed: crate::closed::is_closed(def).then(|| crate::closed::Pull::of(def)),
            dt,
            time: frame.time,
            seed: frame.seed,
            slots: if self.reset {
                capacity
            } else {
                self.prev_high.max(self.slots.high())
            },
            count: self.slots.high(),
            spawns: self.spawns.len() as u32,
            replay_dt: self.replay.map_or(0.0, |r| r.0),
            replay_time: self.replay.map_or(0.0, |r| r.1),
            reset: self.reset,
            perp,
            stride: BatchLayout { custom, axis: perp }.stride_vec4s() as u32,
            custom: custom as u32,
            response_jitter: def.response_jitter,
            speed_range: def.speed_range,
            plane: crate::emitter::facing_normal(def.appearance.facing, rotation)
                .unwrap_or(Vec3::ZERO),
            transform: field_frame.transform,
            inverse: field_frame.inverse,
            pack: if local {
                frame.transform
            } else {
                Affine3A::IDENTITY
            },
            fields: field_steps(def, &field_frame, ROW_CUSTOM + 4 * custom as u32),
            obstacles: obstacles.map_or_else(Vec::new, |(list, _)| list.clone()),
            obstacle_response: obstacles.map(|(_, r)| *r),
        };
        // SFX-215: particles obstacles move go where no reach foresees: no box until they are
        // gone, also after the obstacles stop acting (SFX-175).
        if obstacles.is_some() {
            self.slots.stale();
        }
        // SFX-175: the box the GPU's particles lie in.
        let reach = Reach::of(def, row(&self.tables, 0).1);
        let pack = self.step.pack;
        let bounds = reach.and_then(|r| self.slots.bounds(&r, local.then_some(pack)));
        let stale = self.slots.live() > 0 && reach.is_some() && bounds.is_none();
        // SFX-215: obstacles move particles where no reach foresees.
        self.unbounded = reach.is_none()
            || obstacles.is_some()
            || stale
            || bounds.is_some_and(|(lo, hi)| !(lo.is_finite() && hi.is_finite()));
        self.bounds = if self.unbounded { None } else { bounds };
    }

    pub fn frame(&self) -> GpuFrame<'_> {
        GpuFrame {
            reset: self.reset,
            spawns: &self.spawns,
            live: self.slots.live(),
            step: &self.step,
            tables: &self.tables,
            tables_version: self.version,
        }
    }
}

/// What the core hands the GPU for one emitter after an update (SFX-148).
#[derive(Debug, Clone, Copy)]
pub struct GpuFrame<'a> {
    /// Every slot is emptied before the spawns.
    pub reset: bool,
    /// The particles born in this update, in birth order.
    pub spawns: &'a [Spawn],
    /// Held slots.
    pub live: u32,
    pub step: &'a Step,
    /// The tables (SFX-149), shared until they are built anew.
    pub tables: &'a Arc<Vec<f32>>,
    /// Grows by one each time the tables are built.
    pub tables_version: u32,
}

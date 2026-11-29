//! The packed particle data an emitter hands to a renderer each update (spec
//! `simple_effects.md` SFX-014, SFX-015), and the WGSL/WESL text that reads it.
//!
//! # Layout
//!
//! One particle is `4 + custom` `vec4<f32>`s (64 + 16·custom bytes), one more for a perp-facing
//! emitter (SFX-145), little-endian `f32`s:
//!
//! | vec4 | x | y | z | w |
//! |---|---|---|---|---|
//! | 0 | position.x | position.y | position.z | age_norm |
//! | 1 | velocity.x | velocity.y | velocity.z | size |
//! | 2 | color.r | color.g | color.b | color.a |
//! | 3 | rotation | age | lifetime | seed (the `u32`'s bits) |
//! | 4 + c | custom channel `c` (`c < 4`) | | | |
//! | 4 + custom | a perp facing's axis x | y | z | 0 |
//! | 4 + custom | a ribbon's `s` (its length along the band) | `d` (the joint's distance) | `cut` (1: no band from the previous joint, SFX-225) | 0 |
//!
//! Positions, velocities and axes are in world space (a `Local` emitter's written through the
//! instance's transform, SFX-144); `age_norm = clamp(age / lifetime, 0, 1)`;
//! `color` is linear RGBA; `rotation` in radians. Particles are in the pool's stable order,
//! oldest first. Read the `u32` seed with `bitcast<u32>(v.w)`. The last row is a perp facing's
//! axis or, for a ribbon (SFX-184), its `(s, d, cut, 0)`; never both.

use glam::Vec3;
use std::fmt::Write as _;

/// The most custom `vec4` channels an emitter declares.
pub const MAX_CUSTOM: usize = 4;
/// The standard `vec4`s of a particle.
pub const STANDARD_VEC4S: usize = 4;

/// The fewest quads a draw's mesh has (SFX-154).
pub const MIN_QUADS: u32 = 64;

/// The quads a draw's mesh has this frame (SFX-154): `prev` (when a power of two within the cap)
/// while `want` (the particles drawn) is at most `prev` and more than a quarter of it, else `max(want, MIN_QUADS)` rounded up to a power
/// of two; never more than `capacity.max(1).next_power_of_two()`. A new draw: `prev` 0, `want` 0.
pub fn drawn_quads(prev: u32, want: u32, capacity: u32) -> u32 {
    let cap = capacity.max(1).next_power_of_two();
    if prev.is_power_of_two() && prev <= cap && want <= prev && want > prev / 4 {
        return prev;
    }
    want.max(MIN_QUADS).next_power_of_two().min(cap)
}

/// The layout of one emitter's particles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BatchLayout {
    /// Custom `vec4` channels, `0..=MAX_CUSTOM`.
    pub custom: usize,
    /// Whether each particle ends with its perp axis's `vec4` (SFX-145).
    pub axis: bool,
}

impl BatchLayout {
    /// `vec4`s per particle.
    pub fn stride_vec4s(&self) -> usize {
        STANDARD_VEC4S + self.custom + usize::from(self.axis)
    }

    /// `f32`s per particle.
    pub fn stride_floats(&self) -> usize {
        self.stride_vec4s() * 4
    }

    /// Bytes per particle.
    pub fn stride_bytes(&self) -> usize {
        self.stride_floats() * 4
    }
}

/// One emitter's particles this update, packed as [the layout](self).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RenderBatch {
    /// The emitter's index in its effect.
    pub emitter: usize,
    pub custom: usize,
    /// Whether each particle ends with its perp axis's `vec4` (SFX-145).
    pub axis: bool,
    /// The emitter's capacity (the most particles `data` will ever hold).
    pub capacity: u32,
    /// Live particles: `data.len() == count · stride_floats`.
    pub count: u32,
    pub data: Vec<f32>,
    /// The box the particles' quads lie in (SFX-174, SFX-175; `None` when empty).
    pub bounds: Option<(Vec3, Vec3)>,
    /// No box can be given (sizes in pixels, a field without a speed limit on the GPU): draw it
    /// whatever the view (SFX-174, SFX-175).
    pub unbounded: bool,
}

impl RenderBatch {
    pub fn layout(&self) -> BatchLayout {
        BatchLayout {
            custom: self.custom,
            axis: self.axis,
        }
    }

    /// The `f32`s of particle `i`.
    pub fn particle(&self, i: usize) -> &[f32] {
        let s = self.layout().stride_floats();
        &self.data[i * s..(i + 1) * s]
    }
}

/// One particle of a batch, unpacked for reading (SFX-136): the values the renderer gets.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParticleRow {
    /// Its place in the batch (the pool's stable order, oldest first).
    pub index: usize,
    pub position: Vec3,
    pub velocity: Vec3,
    pub size: f32,
    /// Linear RGBA after the emitter's tints and waves.
    pub color: [f32; 4],
    pub rotation: f32,
    pub age: f32,
    pub lifetime: f32,
    pub age_norm: f32,
    pub seed: u32,
    /// The custom channels, in the emitter's order.
    pub custom: Vec<[f32; 4]>,
}

/// The columns a [`ParticleRow`] is read or sorted by, in a spreadsheet's order (SFX-136).
pub const PARTICLE_COLUMNS: &[&str] = &[
    "index", "age", "life", "lifetime", "x", "y", "z", "speed", "size", "r", "g", "b", "a",
    "rotation", "seed",
];

impl ParticleRow {
    /// The value in `column` ([`PARTICLE_COLUMNS`]): `life` is `age_norm`, `speed` the
    /// velocity's length, `seed` as a float; none for another name.
    pub fn column(&self, column: &str) -> Option<f32> {
        Some(match column {
            "index" => self.index as f32,
            "age" => self.age,
            "life" => self.age_norm,
            "lifetime" => self.lifetime,
            "x" => self.position.x,
            "y" => self.position.y,
            "z" => self.position.z,
            "speed" => self.velocity.length(),
            "size" => self.size,
            "r" => self.color[0],
            "g" => self.color[1],
            "b" => self.color[2],
            "a" => self.color[3],
            "rotation" => self.rotation,
            "seed" => self.seed as f32,
            _ => return None,
        })
    }
}

impl RenderBatch {
    /// Every particle unpacked, in the batch's order (SFX-136).
    pub fn rows(&self) -> Vec<ParticleRow> {
        (0..self.count as usize)
            .map(|i| {
                let p = self.particle(i);
                ParticleRow {
                    index: i,
                    position: Vec3::new(p[0], p[1], p[2]),
                    age_norm: p[3],
                    velocity: Vec3::new(p[4], p[5], p[6]),
                    size: p[7],
                    color: [p[8], p[9], p[10], p[11]],
                    rotation: p[12],
                    age: p[13],
                    lifetime: p[14],
                    seed: p[15].to_bits(),
                    custom: (0..self.custom)
                        .map(|c| {
                            let k = 16 + c * 4;
                            [p[k], p[k + 1], p[k + 2], p[k + 3]]
                        })
                        .collect(),
                }
            })
            .collect()
    }
}

/// A WGSL identifier made from `name`: ASCII letters, digits and `_`, never starting with a
/// digit.
fn ident(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    if out.is_empty() || out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    ident(&out)
}

/// A WESL module that reads one emitter's particles (SFX-015): a `struct <name>` with the
/// standard fields and the custom channels by name, and `fn load_<snake name>(i: u32)`, which
/// reads particle `i` through `accessor` (a module path to a `fn(i: u32, k: u32) -> vec4<f32>`
/// returning `vec4` `k` of particle `i`; the Bevy adapter's is
/// `bevy_simple_effects::particle::particle_vec4`).
pub fn wesl_module(struct_name: &str, custom: &[&str], accessor: &str) -> String {
    assert!(custom.len() <= MAX_CUSTOM);
    let name = ident(struct_name);
    let func = snake(struct_name);
    let (path, leaf) = accessor.rsplit_once("::").unwrap_or(("", accessor));
    let mut s = String::new();
    let _ = writeln!(
        s,
        "// Generated by simple_effects::batch::wesl_module (layout: simple_effects batch.rs)."
    );
    if !path.is_empty() {
        let _ = writeln!(s, "import {path}::{leaf};");
    }
    let _ = writeln!(s);
    let _ = writeln!(s, "struct {name} {{");
    for line in [
        "position: vec3<f32>,",
        "age_norm: f32,",
        "velocity: vec3<f32>,",
        "size: f32,",
        "color: vec4<f32>,",
        "rotation: f32,",
        "age: f32,",
        "lifetime: f32,",
        "seed: u32,",
    ] {
        let _ = writeln!(s, "    {line}");
    }
    for c in custom {
        let _ = writeln!(s, "    {}: vec4<f32>,", ident(c));
    }
    let _ = writeln!(s, "}}");
    let _ = writeln!(s);
    let _ = writeln!(
        s,
        "const {}_STRIDE: u32 = {}u;",
        func.to_ascii_uppercase(),
        STANDARD_VEC4S + custom.len()
    );
    let _ = writeln!(s);
    let _ = writeln!(s, "fn load_{func}(i: u32) -> {name} {{");
    for k in 0..STANDARD_VEC4S + custom.len() {
        let _ = writeln!(s, "    let v{k} = {leaf}(i, {k}u);");
    }
    let mut args = vec![
        "v0.xyz".to_string(),
        "v0.w".into(),
        "v1.xyz".into(),
        "v1.w".into(),
        "v2".into(),
        "v3.x".into(),
        "v3.y".into(),
        "v3.z".into(),
        "bitcast<u32>(v3.w)".into(),
    ];
    for k in 0..custom.len() {
        args.push(format!("v{}", STANDARD_VEC4S + k));
    }
    let _ = writeln!(s, "    return {name}({});", args.join(", "));
    let _ = writeln!(s, "}}");
    s
}

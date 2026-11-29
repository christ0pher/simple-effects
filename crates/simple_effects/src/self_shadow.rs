//! Self-shadowing particles (spec `docs/spec.md` SFX-209, SFX-210): an emitter's particles
//! shadow each other. Their opacity is gathered in a coarse cube of cells around them, each
//! cell's transmittance toward the light is marched through it, and each particle reads its
//! transmittance at its centre. The adapter's compute pass (`self_shadow.wesl`) computes the
//! same; this is its reference.
//!
//! After NVIDIA's *Opacity Mapping* (2011) and Simon Green's *Volumetric Particle Shadows* (the
//! idea only; the arithmetic and numbers are our own).

use glam::{Affine3A, Vec3};

/// The fewest cells per side of the grid.
pub const MIN_CELLS: u32 = 8;
/// The most cells per side of the grid.
pub const MAX_CELLS: u32 = 64;
/// The cells per side by default.
pub const DEFAULT_CELLS: u32 = 32;
/// The fixed-point scale of the grid's masses: a mass `m` is stored as `round(m·FIXED)`.
pub const FIXED: f32 = 256.0;
/// The largest mass one particle adds (a particle 64 cells wide at alpha 1), so the integer grid
/// does not overflow for thousands of particles in one cell.
pub const MAX_MASS: f32 = 4096.0;
/// The smallest cell size.
pub const MIN_CELL: f32 = 1e-3;

/// Where a self-shadowing emitter's light comes from, in the effect's space (SFX-209).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ShadowLight {
    /// Toward the light (normalised when used; a zero vector is straight up).
    Direction(Vec3),
    /// A point light at this place.
    Point(Vec3),
}

impl Default for ShadowLight {
    /// Straight up: a light from above.
    fn default() -> Self {
        ShadowLight::Direction(Vec3::Y)
    }
}

impl ShadowLight {
    /// The light in the world, through the effect's transform: a direction turned (and
    /// normalised), a point moved.
    pub fn world(self, transform: &Affine3A) -> WorldLight {
        match self {
            ShadowLight::Direction(d) => WorldLight::Direction(
                transform
                    .transform_vector3(d)
                    .try_normalize()
                    .unwrap_or(Vec3::Y),
            ),
            ShadowLight::Point(p) => WorldLight::Point(transform.transform_point3(p)),
        }
    }

    /// The place or direction it holds.
    pub fn vector(self) -> Vec3 {
        match self {
            ShadowLight::Direction(v) | ShadowLight::Point(v) => v,
        }
    }

    /// The same kind with another vector.
    pub fn with_vector(self, v: Vec3) -> Self {
        match self {
            ShadowLight::Direction(_) => ShadowLight::Direction(v),
            ShadowLight::Point(_) => ShadowLight::Point(v),
        }
    }
}

/// A self-shadowing emitter's light in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WorldLight {
    /// Toward the light, unit length.
    Direction(Vec3),
    Point(Vec3),
}

/// How an emitter's particles shadow each other (SFX-209).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct SelfShadow {
    /// The optical depth through one particle of alpha 1 along its middle: one such particle
    /// lets `e^−density` of the light through; 0 no shadow.
    pub density: f32,
    /// Where the light comes from.
    pub light: ShadowLight,
    /// The grid's cells per side, `MIN_CELLS..=MAX_CELLS`.
    pub cells: u32,
}

impl Default for SelfShadow {
    fn default() -> Self {
        SelfShadow {
            density: 1.0,
            light: ShadowLight::default(),
            cells: DEFAULT_CELLS,
        }
    }
}

/// The cube of cells around an emitter's particles (SFX-210).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    /// The corner of cell (0, 0, 0).
    pub origin: Vec3,
    /// A cell's side.
    pub cell: f32,
    /// Cells per side.
    pub cells: u32,
}

impl Grid {
    /// Cells in all.
    pub fn len(&self) -> usize {
        (self.cells as usize).pow(3)
    }

    /// Whether it has no cells.
    pub fn is_empty(&self) -> bool {
        self.cells == 0
    }

    /// The index of cell `(x, y, z)`.
    pub fn index(&self, x: u32, y: u32, z: u32) -> usize {
        let n = self.cells as usize;
        (z as usize * n + y as usize) * n + x as usize
    }

    /// `p` in cell units, cell centres at integers.
    pub fn coords(&self, p: Vec3) -> Vec3 {
        (p - self.origin) / self.cell - Vec3::splat(0.5)
    }

    /// The centre of cell `(x, y, z)`.
    pub fn centre(&self, x: u32, y: u32, z: u32) -> Vec3 {
        self.origin + (Vec3::new(x as f32, y as f32, z as f32) + Vec3::splat(0.5)) * self.cell
    }

    /// Whether `p` lies inside the cube.
    pub fn contains(&self, p: Vec3) -> bool {
        let q = (p - self.origin) / self.cell;
        let n = self.cells as f32;
        q.cmpge(Vec3::ZERO).all() && q.cmple(Vec3::splat(n)).all()
    }
}

/// How many cells the largest particle spans at most: the cells are at least its size over this.
pub const MAX_SPAN: f32 = 4.0;

/// The grid of `cells` per side around the box `min..max` of the particles' centres grown by
/// half the largest particle's size `largest` (SFX-210): cell size the largest of
/// `max(extent) / (cells − 2)`, `largest / MAX_SPAN` and [`MIN_CELL`], centred on the box.
pub fn grid_of(min: Vec3, max: Vec3, largest: f32, cells: u32) -> Grid {
    let cells = cells.clamp(MIN_CELLS, MAX_CELLS);
    let largest = if largest.is_nan() {
        0.0
    } else {
        largest.max(0.0)
    };
    let extent = (max - min).max_element() + largest;
    let cell = (extent / (cells - 2) as f32)
        .max(largest / MAX_SPAN)
        .max(MIN_CELL);
    let centre = (min + max) * 0.5;
    Grid {
        origin: centre - Vec3::splat(cell * cells as f32 * 0.5),
        cell,
        cells,
    }
}

/// The part of `[a, a + w]` cell `i` (spanning `[i, i + 1]`) covers, over `w`.
fn overlap(a: f32, w: f32, i: i32) -> f32 {
    let lo = a.max(i as f32);
    let hi = (a + w).min(i as f32 + 1.0);
    ((hi - lo) / w).max(0.0)
}

/// A particle's footprint in cell units: its size in cells, at least one.
pub fn footprint(grid: &Grid, size: f32) -> f32 {
    let w = size / grid.cell;
    if w.is_nan() {
        1.0
    } else {
        w.clamp(1.0, MAX_SPAN + 1.0)
    }
}

/// A particle's mass, `alpha·(size/cell)²` clamped to `0..=MAX_MASS` (SFX-210).
pub fn mass(grid: &Grid, alpha: f32, size: f32) -> f32 {
    let r = size / grid.cell;
    let m = alpha * r * r;
    if m.is_nan() {
        0.0
    } else {
        m.clamp(0.0, MAX_MASS)
    }
}

/// Adds a particle at `p` to the integer grid `masses` (SFX-210): its mass shared among the
/// cells its footprint (a cube [`footprint`] cells wide around it) overlaps, by the part of it
/// each covers, each share `floor(w·m·FIXED + ½)` (cells outside the grid left out), wrapping
/// as the GPU's atomic adds do.
pub fn splat(masses: &mut [u32], grid: &Grid, p: Vec3, alpha: f32, size: f32) {
    let m = mass(grid, alpha, size);
    if m <= 0.0 {
        return;
    }
    let w = footprint(grid, size);
    let a = (p - grid.origin) / grid.cell - Vec3::splat(w * 0.5);
    // Far outside the grid (or not a number): no cell to add to (and no index arithmetic to
    // overflow).
    let reach = grid.cells as f32 + 1.0;
    if !(a.cmpgt(Vec3::splat(-w - 1.0)).all() && a.cmplt(Vec3::splat(reach)).all()) {
        return;
    }
    let n = grid.cells as i32;
    let lo = a.floor();
    let span = w.ceil() as i32 + 1;
    for dz in 0..span {
        let z = lo.z as i32 + dz;
        let wz = overlap(a.z, w, z);
        if z < 0 || z >= n || wz <= 0.0 {
            continue;
        }
        for dy in 0..span {
            let y = lo.y as i32 + dy;
            let wy = overlap(a.y, w, y);
            if y < 0 || y >= n || wy <= 0.0 {
                continue;
            }
            for dx in 0..span {
                let x = lo.x as i32 + dx;
                let wx = overlap(a.x, w, x);
                if x < 0 || x >= n || wx <= 0.0 {
                    continue;
                }
                let i = grid.index(x as u32, y as u32, z as u32);
                masses[i] = masses[i].wrapping_add((wx * wy * wz * m * FIXED + 0.5).floor() as u32);
            }
        }
    }
}

/// `a + (b − a)·f`: exactly `a` when `b == a`.
fn lerp(a: f32, b: f32, f: f32) -> f32 {
    a + (b - a) * f
}

/// The trilinear read of `values` at `c` (cell units), cells outside the grid `outside`: along
/// x, then y, then z, so equal values read exactly.
fn trilinear(values: impl Fn(usize) -> f32, grid: &Grid, c: Vec3, outside: f32) -> f32 {
    let base = c.floor();
    let f = c - base;
    let n = grid.cells as i32;
    let (bx, by, bz) = (base.x as i32, base.y as i32, base.z as i32);
    let at = |x: i32, y: i32, z: i32| {
        if x < 0 || y < 0 || z < 0 || x >= n || y >= n || z >= n {
            outside
        } else {
            values(grid.index(x as u32, y as u32, z as u32))
        }
    };
    let row = |y: i32, z: i32| lerp(at(bx, y, z), at(bx + 1, y, z), f.x);
    let plane = |z: i32| lerp(row(by, z), row(by + 1, z), f.y);
    lerp(plane(bz), plane(bz + 1), f.z)
}

/// The most steps one cell's march takes: across the cube's diagonal in half cells.
pub fn max_steps(cells: u32) -> u32 {
    (cells as f32 * 3f32.sqrt() * 2.0).ceil() as u32 + 1
}

/// The transmittance of the cell centred at `from` toward the light (SFX-210): steps of half a
/// cell, samples at `(k + ½)·½` cell, until the grid's edge or the point light.
pub fn march_from(masses: &[u32], grid: &Grid, from: Vec3, light: WorldLight, density: f32) -> f32 {
    let step = 0.5 * grid.cell;
    let (dir, reach) = match light {
        WorldLight::Direction(d) => (d, f32::INFINITY),
        WorldLight::Point(p) => {
            let to = p - from;
            let l = to.length();
            if l.is_nan() || l <= 1e-6 {
                return 1.0;
            }
            (to / l, l)
        }
    };
    let mut tau = 0.0;
    for k in 0..max_steps(grid.cells) {
        let t = (k as f32 + 0.5) * step;
        if t >= reach {
            break;
        }
        let p = from + dir * t;
        if !grid.contains(p) {
            break;
        }
        let m = trilinear(|i| masses[i] as f32, grid, grid.coords(p), 0.0) / FIXED;
        tau += 0.5 * density * m;
    }
    (-tau).exp()
}

/// Every cell's transmittance toward the light (SFX-210).
pub fn march(masses: &[u32], grid: &Grid, light: WorldLight, density: f32) -> Vec<f32> {
    let n = grid.cells;
    let mut out = vec![1.0; grid.len()];
    for z in 0..n {
        for y in 0..n {
            for x in 0..n {
                out[grid.index(x, y, z)] =
                    march_from(masses, grid, grid.centre(x, y, z), light, density);
            }
        }
    }
    out
}

/// The cells' transmittances `t` read trilinearly at `p`, clamped into the grid, the result
/// clamped to `0..=1` (SFX-210).
pub fn transmittance(t: &[f32], grid: &Grid, p: Vec3) -> f32 {
    let hi = (grid.cells - 1) as f32;
    let c = grid.coords(p).clamp(Vec3::ZERO, Vec3::splat(hi));
    trilinear(|i| t[i], grid, c, 1.0).clamp(0.0, 1.0)
}

/// One particle as the shadow reads it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowParticle {
    pub position: Vec3,
    pub alpha: f32,
    pub size: f32,
    /// Its lifetime: an empty slot of a GPU emitter's buffer holds 0 (SFX-151).
    pub lifetime: f32,
}

impl ShadowParticle {
    /// Whether it is a particle (SFX-210): a positive lifetime and a finite place. Empty slots
    /// below a GPU draw's count are not, and neither shadow nor are shadowed.
    pub fn live(&self) -> bool {
        self.lifetime > 0.0 && self.position.is_finite()
    }
}

/// Each particle's transmittance toward `light` (SFX-210): the box of the live particles'
/// centres, the grid, the splat, the march and the read; 1 for a slot that is not live. Empty
/// for no particles.
pub fn self_shadow(
    particles: &[ShadowParticle],
    light: WorldLight,
    shadow: &SelfShadow,
) -> Vec<f32> {
    let mut live = particles.iter().filter(|p| p.live());
    let Some(first) = live.next() else {
        return vec![1.0; particles.len()];
    };
    let (min, max) = live.fold((first.position, first.position), |(lo, hi), p| {
        (lo.min(p.position), hi.max(p.position))
    });
    let largest = particles
        .iter()
        .filter(|p| p.live())
        .map(|p| p.size)
        .fold(0.0, f32::max);
    let grid = grid_of(min, max, largest, shadow.cells);
    let mut masses = vec![0u32; grid.len()];
    for p in particles.iter().filter(|p| p.live()) {
        splat(&mut masses, &grid, p.position, p.alpha, p.size);
    }
    let t = march(&masses, &grid, light, shadow.density.max(0.0));
    particles
        .iter()
        .map(|p| {
            if p.live() {
                transmittance(&t, &grid, p.position)
            } else {
                1.0
            }
        })
        .collect()
}

/// A batch's particles as the shadow reads them: position, alpha, size and lifetime.
pub fn particles_of(batch: &crate::RenderBatch) -> Vec<ShadowParticle> {
    (0..batch.count as usize)
        .map(|i| {
            let v = batch.particle(i);
            ShadowParticle {
                position: Vec3::new(v[0], v[1], v[2]),
                alpha: v[11],
                size: v[7],
                lifetime: v[14],
            }
        })
        .collect()
}

/// Whether an emitter's particles are drawn self-shadowed (SFX-209): `self_shadow` set, lit
/// (`lit` above 0), quads (no mesh) sized in the world (not in pixels).
pub fn shades(a: &crate::Appearance) -> bool {
    a.self_shadow.is_some() && a.lit > 0.0 && a.mesh.is_none() && !a.screen_size
}

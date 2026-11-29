//! Jittered, branching beams (spec `docs/spec.md` SFX-222..SFX-224): a beam's joints between
//! its two ends thrown sideways by a seeded noise that is chosen anew at a flicker rate (a
//! crackle) plus a slow, smooth one (a wander), and shorter side strips forking off it at
//! seeded joints (lightning, arcs, tethers). Pure arithmetic from a seed, a time and the
//! joints' indices, drawn from no generator: the same numbers give the same joints.

use crate::rng::hash_u32;
use glam::{Vec2, Vec3};

/// The crackle's, the wander's and the branches' own hash streams.
const CRACKLE: u32 = 0x6a09_e667;
const WANDER: u32 = 0xbb67_ae85;
const BRANCH: u32 = 0xa54f_f53a;

/// How a beam's joints are thrown off its line (SFX-223). `None` on the emitter (the default):
/// a straight beam.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct BeamJitter {
    /// The most the crackle throws a joint off the line (units).
    pub amplitude: f32,
    /// How often a second the crackle and the branches are chosen anew; 0: fixed.
    pub flicker: f32,
    /// The share of the length, from each end, over which the displacement grows from nothing
    /// to its full size (`0..=1`; 0: full at every joint but the ends).
    pub taper: f32,
    /// The most the slow wander moves a joint off the line (units); 0: none.
    pub wander: f32,
    /// The length of one bend of the wander along the beam (units).
    pub wander_scale: f32,
    /// How fast the wander drifts, in bends a second; 0: still.
    pub wander_speed: f32,
    /// Which of the instance's shapes the beam takes: emitters of one effect with the same
    /// seed (and the same beam and numbers) crackle together, a core and its glow; another
    /// seed is another arc.
    pub seed: u32,
    /// Side strips forking off the beam (SFX-224).
    pub branches: BeamBranches,
}

impl Default for BeamJitter {
    fn default() -> Self {
        BeamJitter {
            amplitude: 0.3,
            flicker: 20.0,
            taper: 0.25,
            wander: 0.0,
            wander_scale: 2.0,
            wander_speed: 0.5,
            seed: 0,
            branches: BeamBranches::default(),
        }
    }
}

impl BeamJitter {
    /// The numbers the arithmetic acts with (SFX-222): a non-finite one 0, the amplitudes,
    /// the flicker and the wander's scale not below 0, the taper in `0..=1`.
    pub fn sane(self) -> Self {
        BeamJitter {
            amplitude: finite(self.amplitude).max(0.0),
            flicker: finite(self.flicker).max(0.0),
            taper: finite(self.taper).clamp(0.0, 1.0),
            wander: finite(self.wander).max(0.0),
            wander_scale: finite(self.wander_scale).max(0.0),
            wander_speed: finite(self.wander_speed),
            seed: self.seed,
            branches: self.branches.sane(),
        }
    }
}

/// The side strips of a jittered beam (SFX-224).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct BeamBranches {
    /// How many branches; 0: none.
    pub count: u32,
    /// A branch's longest length as a share of the beam's (`0..=1`); each is between half and
    /// all of it.
    pub length: f32,
    /// How far a branch turns off the beam's direction (degrees).
    pub angle: f32,
    /// The pieces a branch is made of.
    pub segments: u32,
    /// A branch's width as a share of the beam's.
    pub width: f32,
    /// A branch's brightness (its colour's alpha) as a share of the beam's.
    pub brightness: f32,
}

impl Default for BeamBranches {
    fn default() -> Self {
        BeamBranches {
            count: 0,
            length: 0.3,
            angle: 30.0,
            segments: 6,
            width: 0.5,
            brightness: 0.5,
        }
    }
}

impl BeamBranches {
    /// The numbers the arithmetic acts with (SFX-224): a non-finite one 0, the length in
    /// `0..=1`, the width and brightness not below 0.
    pub fn sane(self) -> Self {
        BeamBranches {
            count: self.count,
            length: finite(self.length).clamp(0.0, 1.0),
            angle: finite(self.angle),
            segments: self.segments,
            width: finite(self.width).max(0.0),
            brightness: finite(self.brightness).max(0.0),
        }
    }
}

fn finite(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

/// A hash of a seed and three numbers (SFX-222).
pub fn hash(seed: u32, a: u32, b: u32, c: u32) -> u32 {
    hash_u32(seed ^ hash_u32(a ^ hash_u32(b ^ hash_u32(c))))
}

/// A hash as a number in `[0, 1)`: its top 24 bits (SFX-222).
pub fn unit(h: u32) -> f32 {
    (h >> 8) as f32 * (1.0 / 16_777_216.0)
}

/// A point of the unit disc from a hash (SFX-222): the square `[-1, 1)²` drawn in radially, so
/// its length is the larger of its two numbers' sizes.
pub fn disc(h: u32) -> Vec2 {
    let v = Vec2::new(
        2.0 * unit(h) - 1.0,
        2.0 * unit(hash_u32(h ^ 0x9e37_79b9)) - 1.0,
    );
    let m = v.x.abs().max(v.y.abs());
    let l = v.length();
    if l > 0.0 { v * (m / l) } else { Vec2::ZERO }
}

/// The flicker's index at `time` (SFX-222): `⌊time·flicker⌋`; 0 without a flicker.
pub fn tick(time: f32, flicker: f32) -> u32 {
    let x = time * flicker;
    if flicker > 0.0 && x.is_finite() && x > 0.0 {
        x.floor() as u32
    } else {
        0
    }
}

/// How much of the displacement joint `i` of `n` segments takes (SFX-222): 0 at both ends,
/// growing to 1 over `taper` of the length from each.
pub fn envelope(i: u32, n: u32, taper: f32) -> f32 {
    if i == 0 || i >= n {
        return 0.0;
    }
    if taper <= 0.0 || taper.is_nan() {
        return 1.0;
    }
    let u = i as f32 / n as f32;
    (u.min(1.0 - u) / taper).min(1.0)
}

/// The crackle of one joint (SFX-222): a point of the unit disc per strip, tick and joint.
pub fn crackle(seed: u32, strip: u32, tick: u32, joint: u32) -> Vec2 {
    disc(hash(seed ^ CRACKLE, strip, tick, joint))
}

/// The wander at `x` bends along a strip and `t` bends in time (SFX-222): smooth value noise
/// between the disc points of a lattice, so in the unit disc and continuous.
pub fn wander(seed: u32, strip: u32, x: f32, t: f32) -> Vec2 {
    let (x, t) = (finite(x), finite(t));
    let (fx, ft) = (x.floor(), t.floor());
    let (ix, it) = (fx as i32, ft as i32);
    let smooth = |f: f32| f * f * (3.0 - 2.0 * f);
    let (wx, wt) = (smooth(x - fx), smooth(t - ft));
    let corner = |i: i32, j: i32| {
        disc(hash(
            seed ^ WANDER,
            strip,
            ix.wrapping_add(i) as u32,
            it.wrapping_add(j) as u32,
        ))
    };
    let near = corner(0, 0).lerp(corner(1, 0), wx);
    let far = corner(0, 1).lerp(corner(1, 1), wx);
    near.lerp(far, wt)
}

/// Joint `i`'s displacement in the plane across its line of `n` segments and `length` units
/// (SFX-222): the envelope times the crackle of this tick and the wander; never longer than
/// `amplitude + wander`.
pub fn offset(
    jitter: &BeamJitter,
    seed: u32,
    strip: u32,
    time: f32,
    i: u32,
    n: u32,
    length: f32,
) -> Vec2 {
    let j = jitter.sane();
    let env = envelope(i, n, j.taper);
    if env == 0.0 {
        return Vec2::ZERO;
    }
    let mut o = crackle(seed, strip, tick(time, j.flicker), i) * j.amplitude;
    if j.wander > 0.0 && j.wander_scale > 0.0 {
        let along = finite(length) * (i as f32 / n as f32);
        o += wander(
            seed,
            strip,
            along / j.wander_scale,
            finite(time) * j.wander_speed,
        ) * j.wander;
    }
    o * env
}

/// The direction [`basis`] turns about: a unit vector off every axis and plain diagonal, so
/// beams along them are far from the two directions (`±POLE`) the frame is not smooth through.
pub const POLE: Vec3 = Vec3::new(0.36, 0.48, 0.8);

/// Two unit vectors across `direction` and each other (SFX-223): `u` across the direction and
/// [`POLE`], `v` across the direction and `u`, so the frame turns smoothly with the direction
/// (a swaying beam aimed at a moving target does not snap), except through `±POLE`, where it
/// is any frame. Both zero for no direction.
pub fn basis(direction: Vec3) -> (Vec3, Vec3) {
    let d = direction.normalize_or_zero();
    if d == Vec3::ZERO {
        return (Vec3::ZERO, Vec3::ZERO);
    }
    let across = d.cross(POLE);
    if across.length_squared() < 1e-12 {
        return d.any_orthonormal_pair();
    }
    let u = across.normalize();
    (u, d.cross(u))
}

/// The `n + 1` joints of a jittered line from `a` to `b` (SFX-223): each on the line at `i/n`
/// plus its [`offset`] across it. Both ends stay (`a` and `b` themselves).
pub fn line(
    jitter: &BeamJitter,
    seed: u32,
    strip: u32,
    time: f32,
    a: Vec3,
    b: Vec3,
    n: u32,
) -> Vec<Vec3> {
    if n == 0 {
        return vec![a];
    }
    let (u, v) = basis(b - a);
    let length = (b - a).length();
    (0..=n)
        .map(|i| {
            if i == 0 {
                return a;
            }
            if i == n {
                return b;
            }
            let o = offset(jitter, seed, strip, time, i, n, length);
            a + (b - a) * (i as f32 / n as f32) + u * o.x + v * o.y
        })
        .collect()
}

/// The seed of a beam whose jitter has seed `own` in an instance of (folded) seed `instance`
/// (SFX-223).
pub fn seed(instance: u32, own: u32) -> u32 {
    hash_u32(instance ^ hash_u32(own ^ 0x3c6e_f372))
}

/// One joint of a jittered beam's batch (SFX-224).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamJoint {
    pub position: Vec3,
    /// The strip it belongs to: 0 the beam, `b + 1` branch `b`.
    pub strip: u32,
    /// Whether the band ends after it (SFX-225): the last joint of a strip another follows.
    pub cut: bool,
    /// The factor on its size (1 on the beam, the branches' `width` on a branch).
    pub width: f32,
    /// The factor on its colour's alpha (1 on the beam, the branches' `brightness`).
    pub brightness: f32,
}

/// A branch's place (SFX-224): the main line's joint it forks off (counted from the origin),
/// its unit direction and its length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Branch {
    pub joint: u32,
    pub direction: Vec3,
    pub length: f32,
}

/// Branch `b` of a beam from `origin` to `to` of `n` segments at flicker index `tick`
/// (SFX-224); `None` when the beam has no inner joint or no length.
pub fn branch(
    branches: &BeamBranches,
    seed: u32,
    tick: u32,
    b: u32,
    origin: Vec3,
    to: Vec3,
    n: u32,
) -> Option<Branch> {
    let k = branches.sane();
    let d = (to - origin).normalize_or_zero();
    if n < 2 || d == Vec3::ZERO {
        return None;
    }
    let h = |c: u32| hash(seed ^ BRANCH, b.wrapping_add(1), tick, c);
    let (u, v) = basis(d);
    let q = disc(h(2));
    let side = (u * q.x + v * q.y).normalize_or_zero();
    let side = if side == Vec3::ZERO { u } else { side };
    let (sin, cos) = k.angle.to_radians().sin_cos();
    Some(Branch {
        joint: 1 + h(0) % (n - 1),
        direction: d * cos + side * sin,
        length: (to - origin).length() * k.length * (0.5 + 0.5 * unit(h(1))),
    })
}

/// A jittered beam's joints as its batch holds them (SFX-223, SFX-224): the main line laid
/// from `to` to `origin` (`segments` capped at `capacity − 1`; nothing below a capacity of 2 or
/// without a segment), then each branch that fits the capacity whole, laid from its tip to its
/// root on the main line; a cut after every strip another follows.
pub fn joints(
    jitter: &BeamJitter,
    seed: u32,
    time: f32,
    origin: Vec3,
    to: Vec3,
    segments: u32,
    capacity: u32,
) -> Vec<BeamJoint> {
    let j = jitter.sane();
    let n = segments.min(capacity.saturating_sub(1));
    if capacity < 2 || n == 0 {
        return Vec::new();
    }
    let main = line(&j, seed, 0, time, origin, to, n);
    let mut out: Vec<BeamJoint> = main
        .iter()
        .rev()
        .map(|p| BeamJoint {
            position: *p,
            strip: 0,
            cut: false,
            width: 1.0,
            brightness: 1.0,
        })
        .collect();
    let k = j.branches;
    let m = k.segments;
    if k.count == 0 || m == 0 || k.length <= 0.0 {
        return out;
    }
    let now = tick(time, j.flicker);
    for b in 0..k.count {
        let Some(br) = branch(&k, seed, now, b, origin, to, n) else {
            break;
        };
        if out.len() as u64 + u64::from(m) + 1 > u64::from(capacity) {
            break;
        }
        let root = main[br.joint as usize];
        let tip = root + br.direction * br.length;
        if let Some(last) = out.last_mut() {
            last.cut = true;
        }
        let strip = b + 1;
        out.extend(
            line(&j, seed, strip, time, root, tip, m)
                .iter()
                .rev()
                .map(|p| BeamJoint {
                    position: *p,
                    strip,
                    cut: false,
                    width: k.width,
                    brightness: k.brightness,
                }),
        );
    }
    out
}

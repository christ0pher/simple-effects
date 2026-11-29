//! Moving obstacles (spec `docs/spec.md` SFX-214, SFX-215): shapes the game moves through an
//! effect (a hand through fire, a ship through smoke) push the particles of emitters that opt in
//! out of their way and drag them along in their wake. The game hands an instance its obstacles
//! before each update ([`crate::EffectInstance::set_obstacles`]); an emitter reacts only with an
//! [`ObstacleResponse`]. Pure arithmetic: the GPU step (`simulate.wesl`) repeats it.

use glam::{Affine3A, Vec3};

/// The most obstacles an instance takes (the GPU step's room); more are left out.
pub const MAX_OBSTACLES: usize = 8;

/// An obstacle's shape in the world (SFX-214).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ObstacleShape {
    Sphere {
        center: Vec3,
        radius: f32,
    },
    /// The points within `radius` of the segment `a`–`b`.
    Capsule {
        a: Vec3,
        b: Vec3,
        radius: f32,
    },
}

/// A shape moving through effects (SFX-214), in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obstacle {
    pub shape: ObstacleShape,
    /// Its velocity (units/s): particles in its wake are dragged toward it.
    pub velocity: Vec3,
}

impl Obstacle {
    pub fn sphere(center: Vec3, radius: f32, velocity: Vec3) -> Self {
        Obstacle {
            shape: ObstacleShape::Sphere { center, radius },
            velocity,
        }
    }

    pub fn capsule(a: Vec3, b: Vec3, radius: f32, velocity: Vec3) -> Self {
        Obstacle {
            shape: ObstacleShape::Capsule { a, b, radius },
            velocity,
        }
    }

    /// Its shape's segment (a sphere's is one point) and radius.
    pub fn segment(&self) -> (Vec3, Vec3, f32) {
        match self.shape {
            ObstacleShape::Sphere { center, radius } => (center, center, radius),
            ObstacleShape::Capsule { a, b, radius } => (a, b, radius),
        }
    }

    /// Whether every number of it is finite (and its radius not negative): only such obstacles
    /// are held (SFX-214).
    pub fn is_finite(&self) -> bool {
        let (a, b, r) = self.segment();
        a.is_finite() && b.is_finite() && r.is_finite() && r >= 0.0 && self.velocity.is_finite()
    }

    /// The obstacle in another space (SFX-214): its points through `to`, its velocity turned and
    /// scaled, its radius times the largest scale of `to`.
    pub fn through(&self, to: &Affine3A) -> Self {
        let scale = to
            .matrix3
            .x_axis
            .length()
            .max(to.matrix3.y_axis.length())
            .max(to.matrix3.z_axis.length());
        let (a, b, r) = self.segment();
        let (a, b) = (to.transform_point3(a), to.transform_point3(b));
        let shape = match self.shape {
            ObstacleShape::Sphere { .. } => ObstacleShape::Sphere {
                center: a,
                radius: r * scale,
            },
            ObstacleShape::Capsule { .. } => ObstacleShape::Capsule {
                a,
                b,
                radius: r * scale,
            },
        };
        Obstacle {
            shape,
            velocity: to.transform_vector3(self.velocity),
        }
    }
}

/// How an emitter's particles react to obstacles (SFX-215). Off (`None` on the emitter, the
/// default) they pass through.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct ObstacleResponse {
    /// How far a particle inside an obstacle is moved out to its surface each step, `0..=1`
    /// (1: all the way, the particles flow around it), its velocity into the obstacle taken away
    /// as much.
    pub push: f32,
    /// How fast (1/s) a particle near an obstacle takes on its velocity: dragged along in its
    /// wake; 0 none.
    pub drag: f32,
    /// How far beyond the obstacle's surface the drag reaches (units), fading to nothing there.
    pub reach: f32,
}

impl Default for ObstacleResponse {
    fn default() -> Self {
        ObstacleResponse {
            push: 1.0,
            drag: 4.0,
            reach: 0.3,
        }
    }
}

impl ObstacleResponse {
    /// The response with every non-finite number 0 (SFX-215): what the CPU and the GPU step
    /// act with.
    pub fn finite(self) -> Self {
        let f = |x: f32| if x.is_finite() { x } else { 0.0 };
        ObstacleResponse {
            push: f(self.push),
            drag: f(self.drag),
            reach: f(self.reach),
        }
    }
}

/// The signed distance from `p` to the obstacle's surface (negative inside) and the direction
/// out of it there (up when `p` lies on its segment).
pub fn distance(o: &Obstacle, p: Vec3) -> (f32, Vec3) {
    let (a, b, r) = o.segment();
    let ab = b - a;
    let len2 = ab.length_squared();
    let t = if len2 > 0.0 {
        ((p - a).dot(ab) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let q = a + ab * t;
    let d = p - q;
    let l = d.length();
    let n = if l > 1e-6 { d / l } else { Vec3::Y };
    (l - r, n)
}

/// One particle at `p` moving at `v` after an obstacle acts on it for `dt` (SFX-215): inside, it
/// moves `push` of the way out to the surface and loses `push` of its velocity into the
/// obstacle (relative to the obstacle's); within `reach` of the surface (or inside), its
/// velocity approaches the obstacle's, `v += (u − v)·(1 − e^(−drag·w·dt))`, `w` falling from 1
/// at the surface to 0 at `reach` (1 everywhere inside).
pub fn obstacle_move(
    o: &Obstacle,
    r: &ObstacleResponse,
    p: Vec3,
    v: Vec3,
    dt: f32,
) -> (Vec3, Vec3) {
    let (d, n) = distance(o, p);
    if !d.is_finite() {
        return (p, v);
    }
    let push = r.push.clamp(0.0, 1.0);
    let (mut p, mut v) = (p, v);
    if d < 0.0 && push > 0.0 {
        p += n * (-d * push);
        let into = (v - o.velocity).dot(n);
        if into < 0.0 {
            v -= n * (into * push);
        }
    }
    let reach = r.reach.max(0.0);
    if r.drag > 0.0 && (d < reach || d <= 0.0) {
        let w = if d <= 0.0 || reach <= 0.0 {
            1.0
        } else {
            1.0 - d / reach
        };
        v += (o.velocity - v) * (1.0 - (-r.drag * w * dt).exp());
    }
    (p, v)
}

/// A particle after every obstacle acts on it, in their order (SFX-215).
pub fn obstacles_move(
    list: &[Obstacle],
    r: &ObstacleResponse,
    p: Vec3,
    v: Vec3,
    dt: f32,
) -> (Vec3, Vec3) {
    list.iter()
        .fold((p, v), |(p, v), o| obstacle_move(o, r, p, v, dt))
}

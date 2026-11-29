//! The test body's path (spec docs/spec.md SFX-217): where the editor's obstacle sphere is at a
//! time, relative to the effect's origin. Pure; the shell (`crate::body`) places it there, or
//! drops an Avian ball.

use bevy::math::Vec3;

use crate::config::BodyMode;

/// How far the sweep goes each side of the effect's origin along X.
pub const SWEEP_HALF: f32 = 2.5;
/// The orbit's radius around the effect's vertical axis.
pub const ORBIT_RADIUS: f32 = 1.0;
/// How high above the effect's origin the sweep and the orbit pass.
pub const HEIGHT: f32 = 0.5;
/// How high above the effect's origin the drop starts.
pub const DROP_HEIGHT: f32 = 3.0;
/// How often (seconds) the ball is dropped again.
pub const DROP_EVERY: f32 = 4.0;

/// Where a sweeping or orbiting body is `t` seconds after it started at `speed` units/s,
/// relative to the effect's origin (SFX-217): the sweep from `−SWEEP_HALF` to `+SWEEP_HALF` and
/// back at constant speed, the orbit counter-clockwise seen from above starting on +X; both
/// `HEIGHT` up. `None` for `off` and `drop` (no path).
pub fn place(mode: BodyMode, speed: f32, t: f32) -> Option<Vec3> {
    let s = (speed * t).max(0.0);
    match mode {
        BodyMode::Sweep => {
            let u = s % (4.0 * SWEEP_HALF);
            let x = if u < 2.0 * SWEEP_HALF {
                -SWEEP_HALF + u
            } else {
                3.0 * SWEEP_HALF - u
            };
            Some(Vec3::new(x, HEIGHT, 0.0))
        }
        BodyMode::Orbit => {
            let a = s / ORBIT_RADIUS;
            Some(Vec3::new(
                a.cos() * ORBIT_RADIUS,
                HEIGHT,
                -a.sin() * ORBIT_RADIUS,
            ))
        }
        BodyMode::Off | BodyMode::Drop => None,
    }
}

/// The velocity along [`place`]'s path at `t` (SFX-221): the sweep `±speed` along X (its sign
/// the direction it goes then), the orbit `speed` along its circle's tangent. `None` without a
/// path.
pub fn velocity(mode: BodyMode, speed: f32, t: f32) -> Option<Vec3> {
    let s = (speed * t).max(0.0);
    match mode {
        BodyMode::Sweep => {
            let u = s % (4.0 * SWEEP_HALF);
            let sign = if u < 2.0 * SWEEP_HALF { 1.0 } else { -1.0 };
            Some(Vec3::new(sign * speed, 0.0, 0.0))
        }
        BodyMode::Orbit => {
            let a = s / ORBIT_RADIUS;
            Some(Vec3::new(-a.sin(), 0.0, -a.cos()) * speed)
        }
        BodyMode::Off | BodyMode::Drop => None,
    }
}

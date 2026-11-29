//! What an emitter's particles cost to draw, estimated from its batch (spec `simple_effects.md`
//! SFX-110): pure, from the packed particles and a camera.

use bevy_simple_effects::simple_effects::glam::Vec3;
use bevy_simple_effects::simple_effects::{EmitterDef, Facing, RenderBatch};

/// A camera as the estimate sees it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub position: Vec3,
    /// The unit direction it looks along.
    pub forward: Vec3,
    /// The vertical field of view in radians.
    pub fov_y: f32,
    /// The viewport in pixels.
    pub size: (u32, u32),
}

/// Particles nearer the camera than this (or behind it) are not counted.
pub const NEAR: f32 = 0.05;

/// The overdraw of `batch` (emitter `def`'s particles) seen from `view`, in screens: each
/// particle's quad as the camera projects it (`size × f / depth` square, `f` the focal length in
/// pixels, or `size` itself for a size in pixels; an axis or perp quad as a camera-facing one; a velocity-facing quad `1 + stretch·|v|` times as long, a ribbon's segment as long
/// as the way to the next particle, none when the band breaks there or a cut ends it, SFX-225), at most one screen each,
/// summed and divided by the viewport's area. 1 is as many pixels shaded as the screen has; a
/// dense additive plume that fills a quarter of the screen ten layers deep is 2.5.
pub fn overdraw(batch: &RenderBatch, def: &EmitterDef, view: &View) -> f32 {
    let (w, h) = (view.size.0.max(1) as f32, view.size.1.max(1) as f32);
    let focal = h / (2.0 * (view.fov_y * 0.5).tan());
    let stride = batch.layout().stride_floats();
    let particles: Vec<&[f32]> = batch
        .data
        .chunks_exact(stride)
        .take(batch.count as usize)
        .collect();
    let at = |p: &[f32]| Vec3::new(p[0], p[1], p[2]);
    let screen = w * h;
    let mut covered = 0.0f32;
    for (i, p) in particles.iter().enumerate() {
        let position = at(p);
        let depth = (position - view.position).dot(view.forward);
        if depth.is_nan() || depth <= NEAR {
            continue;
        }
        // SFX-143: a size in pixels is its side on the screen.
        let side = if def.appearance.screen_size {
            p[7].abs()
        } else {
            p[7].abs() * focal / depth
        };
        let long = match def.appearance.facing {
            // An axis quad as a camera-facing one (at most what it covers).
            Facing::Camera | Facing::Axis { .. } | Facing::Perp { .. } => 1.0,
            Facing::Velocity { stretch } => 1.0 + stretch * Vec3::new(p[4], p[5], p[6]).length(),
            Facing::Ribbon { max_link } => match particles.get(i + 1) {
                Some(next) => {
                    let way = at(next).distance(position);
                    // SFX-225: a cut after this joint (its place's third number) ends the band.
                    let cut = batch.axis && p.len() >= 2 && p[p.len() - 2] > 0.5;
                    if cut || (max_link > 0.0 && way > max_link) {
                        0.0
                    } else {
                        way / p[7].abs().max(1e-6)
                    }
                }
                None => 0.0,
            },
        };
        let area = side * side * long;
        if area.is_finite() {
            covered += area.min(screen);
        }
    }
    covered / screen
}

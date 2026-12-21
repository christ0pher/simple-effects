//! Ribbons (SFX-123): an emitter's particles joined in their pool order (oldest first, so in
//! the order they were born) into one band facing the camera. Each particle's quad becomes the
//! segment from it to the next one; both ends of a segment sit on the joint the two segments
//! share, so the band has no gaps. Pure geometry: the adapter's vertex shader
//! (`particle.wesl`, facing 2) repeats [`corner`].

use glam::{Vec2, Vec3};

/// Whether particle `j` is joined to `j + 1`: there is one, and `max_link` (when positive) is
/// at least their distance.
pub fn linked(p: &[Vec3], j: usize, max_link: f32) -> bool {
    linked_cut(p, &[], j, max_link)
}

/// [`linked`], and no cut after `j` (SFX-225): `cut[j]` ends the band there (`false` beyond
/// the slice).
pub fn linked_cut(p: &[Vec3], cut: &[bool], j: usize, max_link: f32) -> bool {
    j + 1 < p.len()
        && !cut.get(j).copied().unwrap_or(false)
        && (max_link <= 0.0 || p[j].distance(p[j + 1]) <= max_link)
}

/// The world position of corner `c` (`x` across in `[-0.5, 0.5]`, `y` −0.5 at particle `i`,
/// +0.5 at particle `i + 1`) of particle `i`'s segment, seen from `eye`; `None` when `i` is not
/// joined to the next one (the quad collapses). At its end particle `e` the band runs along
/// `next − prev` (the neighbours it is joined to, else itself) and is `size[e]` wide, across
/// that direction and the direction to the eye.
pub fn corner(
    p: &[Vec3],
    size: &[f32],
    i: usize,
    c: Vec2,
    eye: Vec3,
    max_link: f32,
) -> Option<Vec3> {
    corner_cut(p, &[], size, i, c, eye, max_link)
}

/// [`corner`] of a band with cuts (SFX-225): joined as [`linked_cut`] says.
pub fn corner_cut(
    p: &[Vec3],
    cut: &[bool],
    size: &[f32],
    i: usize,
    c: Vec2,
    eye: Vec3,
    max_link: f32,
) -> Option<Vec3> {
    if !linked_cut(p, cut, i, max_link) {
        return None;
    }
    let e = if c.y > 0.0 { i + 1 } else { i };
    let prev = if e > 0 && linked_cut(p, cut, e - 1, max_link) {
        p[e - 1]
    } else {
        p[e]
    };
    let next = if linked_cut(p, cut, e, max_link) {
        p[e + 1]
    } else {
        p[e]
    };
    let along = (next - prev).normalize_or_zero();
    let to_eye = (eye - p[e]).normalize_or_zero();
    let side = along.cross(to_eye).normalize_or_zero();
    Some(p[e] + side * size[e] * c.x)
}

/// Every joint's place along its band (SFX-183, pure): `(s, d)`, `d` its distance along the band
/// from its run's source (the newest joint of the run, the last in `p`), `s = d / length` of the
/// run (`0` for a lone joint). Runs break where `max_link` breaks the band.
pub fn strip(p: &[Vec3], max_link: f32) -> Vec<(f32, f32)> {
    strip_cut(p, &[], max_link)
}

/// [`strip`] of a band with cuts (SFX-225): a cut ends a run as `max_link` does.
pub fn strip_cut(p: &[Vec3], cut: &[bool], max_link: f32) -> Vec<(f32, f32)> {
    let mut out = vec![(0.0, 0.0); p.len()];
    let mut end = p.len();
    while end > 0 {
        // The run ending at `end - 1` (its source) going back to its oldest joint.
        let mut start = end - 1;
        while start > 0 && linked_cut(p, cut, start - 1, max_link) {
            start -= 1;
        }
        let mut d = 0.0;
        out[end - 1] = (0.0, 0.0);
        for j in (start..end - 1).rev() {
            d += (p[j + 1] - p[j]).length();
            out[j].1 = d;
        }
        for x in &mut out[start..end] {
            x.0 = if d > 0.0 { x.1 / d } else { 0.0 };
        }
        end = start;
    }
    out
}

/// Where a band of particles goes on to before its newest one (SFX-358, pure): `newest` and
/// `before` are the last two particles' positions and ages; the point is as far beyond the newest
/// as the two lie apart in the time since its birth, so a source moving evenly is there now.
/// `None` when the two are of one age.
pub fn lead(newest: (Vec3, f32), before: (Vec3, f32)) -> Option<Vec3> {
    let apart = before.1 - newest.1;
    (apart > 0.0).then(|| newest.0 + (newest.0 - before.0) * (newest.1 / apart))
}

/// What a ribbon's texture coordinate along the band is (SFX-185).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum RibbonUv {
    /// `0.5`: a round look draws the band's profile (SFX-123).
    #[default]
    Profile,
    /// The joint's place along its run, `0..1`.
    Stretch,
    /// Once every `per_unit` units along the band.
    Tile { per_unit: f32 },
}

/// The texture coordinate along a ribbon at a joint of `(s, d)` (SFX-185, pure).
pub fn uv_v(mode: RibbonUv, s: f32, d: f32) -> f32 {
    match mode {
        RibbonUv::Profile => 0.5,
        RibbonUv::Tile { per_unit } if per_unit > 0.0 => d / per_unit,
        RibbonUv::Stretch | RibbonUv::Tile { .. } => s,
    }
}

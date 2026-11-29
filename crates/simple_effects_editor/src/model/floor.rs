//! The textured floor's arithmetic (spec docs/spec.md SFX-204..SFX-206): texture sets found by
//! their files' names, maps made ready for the material (downscaled, mip chains, roughness and
//! metal packed, 8 bits), and the uneven floor's mesh from a height map. Pure functions over
//! plain data; the shell loads the images and builds Bevy's mesh, images and material from what
//! these return.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The largest side a map keeps on the GPU (SFX-205).
pub const MAX_SIDE: u32 = 2048;

/// The image files a texture folder may hold.
const EXTENSIONS: [&str; 4] = ["png", "jpg", "jpeg", "exr"];

/// A normal map and its convention.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalMap {
    pub path: PathBuf,
    /// DirectX convention: its green is flipped for Bevy (`flip_normal_map_y`).
    pub dx: bool,
}

/// One texture set: its maps' files, relative to the textures folder (SFX-204).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureSet {
    pub name: String,
    pub base_color: PathBuf,
    pub normal: Option<NormalMap>,
    pub roughness: Option<PathBuf>,
    pub metallic: Option<PathBuf>,
    pub height: Option<PathBuf>,
    /// Ambient occlusion, roughness and metal in red, green and blue.
    pub arm: Option<PathBuf>,
    pub ao: Option<PathBuf>,
}

impl TextureSet {
    /// Every map file the set uses, base colour first.
    pub fn files(&self) -> Vec<&Path> {
        let mut files = vec![self.base_color.as_path()];
        if let Some(n) = &self.normal {
            files.push(&n.path);
        }
        for p in [
            &self.roughness,
            &self.metallic,
            &self.height,
            &self.arm,
            &self.ao,
        ]
        .into_iter()
        .flatten()
        {
            files.push(p);
        }
        files
    }
}

/// Which map a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Map {
    BaseColor,
    NormalGl,
    NormalDx,
    Roughness,
    Metallic,
    Height,
    Arm,
    Ao,
}

fn map_of(token: &str) -> Option<Map> {
    Some(match token {
        "diff" | "diffuse" | "col" | "color" | "albedo" | "basecolor" | "base_color" => {
            Map::BaseColor
        }
        "nor_gl" | "normal_gl" | "normalgl" | "nor" | "normal" => Map::NormalGl,
        "nor_dx" | "normal_dx" | "normaldx" => Map::NormalDx,
        "rough" | "roughness" => Map::Roughness,
        "metal" | "metallic" | "metalness" => Map::Metallic,
        "disp" | "displacement" | "height" => Map::Height,
        "arm" => Map::Arm,
        "ao" | "ambientocclusion" | "ambient_occlusion" => Map::Ao,
        _ => return None,
    })
}

fn is_resolution(token: &str) -> bool {
    token
        .strip_suffix('k')
        .is_some_and(|n| matches!(n, "1" | "2" | "4" | "8" | "16"))
}

/// A classified file: its set's name, its map, its folder and its resolution in k (from a
/// trailing `4k`), if named.
struct Classified {
    name: String,
    map: Map,
    folder: PathBuf,
    k: Option<u32>,
}

/// A file's set name and map, from its name (SFX-204); `None` for a file that is no map (or
/// whose path holds a `#`, which Bevy's asset paths read as a label).
fn classify(path: &Path) -> Option<Classified> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if !EXTENSIONS.contains(&ext.as_str()) || path.to_string_lossy().contains('#') {
        return None;
    }
    let stem = path.file_stem()?.to_str()?.to_lowercase();
    let mut tokens: Vec<&str> = stem.split(['_', '-']).filter(|t| !t.is_empty()).collect();
    let mut k = None;
    while let Some(t) = tokens.last().filter(|t| is_resolution(t)) {
        k = k.or_else(|| t.trim_end_matches('k').parse().ok());
        tokens.pop();
    }
    let n = tokens.len();
    let (map, used) = if n >= 2
        && let Some(m) = map_of(&format!("{}_{}", tokens[n - 2], tokens[n - 1]))
    {
        (m, 2)
    } else {
        (map_of(tokens.last()?)?, 1)
    };
    let name = tokens[..n - used].join("_");
    let name = if name.is_empty() {
        // Only a map's name: the folder names the set.
        path.parent()?.file_name()?.to_str()?.to_lowercase()
    } else {
        name
    };
    Some(Classified {
        name,
        map,
        folder: path.parent().map(Path::to_path_buf).unwrap_or_default(),
        k,
    })
}

/// Which of a map's resolutions to use: the smallest of at least `MAX_SIDE` (2k), else the
/// largest; an unnamed resolution counts as small.
fn resolution_rank(k: Option<u32>) -> (u8, i64) {
    let k = k.unwrap_or(0);
    if k * 1024 >= MAX_SIDE {
        (0, k as i64)
    } else {
        (1, -(k as i64))
    }
}

/// The texture sets among `files` (paths relative to the textures folder), sorted by name; a
/// set needs a base colour (SFX-204).
pub fn texture_sets(files: &[PathBuf]) -> Vec<TextureSet> {
    // Set -> folder -> map -> its files with their resolutions.
    type Files = Vec<(Option<u32>, PathBuf)>;
    let mut found: BTreeMap<String, BTreeMap<PathBuf, BTreeMap<Map, Files>>> = BTreeMap::new();
    for path in files {
        if let Some(c) = classify(path) {
            found
                .entry(c.name)
                .or_default()
                .entry(c.folder)
                .or_default()
                .entry(c.map)
                .or_default()
                .push((c.k, path.clone()));
        }
    }
    found
        .into_iter()
        .filter_map(|(name, folders)| {
            // One folder per set: the first (by path) with a base colour; only its maps.
            let (_, maps) = folders
                .into_iter()
                .find(|(_, maps)| maps.contains_key(&Map::BaseColor))?;
            let mut maps: BTreeMap<Map, PathBuf> = maps
                .into_iter()
                .map(|(map, mut files)| {
                    files.sort_by_key(|(k, path)| (resolution_rank(*k), path.clone()));
                    (map, files.swap_remove(0).1)
                })
                .collect();
            let base_color = maps.remove(&Map::BaseColor)?;
            let normal = match (maps.remove(&Map::NormalGl), maps.remove(&Map::NormalDx)) {
                (Some(path), _) => Some(NormalMap { path, dx: false }),
                (None, Some(path)) => Some(NormalMap { path, dx: true }),
                (None, None) => None,
            };
            Some(TextureSet {
                name,
                base_color,
                normal,
                roughness: maps.remove(&Map::Roughness),
                metallic: maps.remove(&Map::Metallic),
                height: maps.remove(&Map::Height),
                arm: maps.remove(&Map::Arm),
                ao: maps.remove(&Map::Ao),
            })
        })
        .collect()
}

/// A map's texels: linear RGBA, row by row from the top (SFX-205).
#[derive(Debug, Clone, PartialEq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub data: Vec<[f32; 4]>,
}

impl Pixels {
    pub fn new(width: u32, height: u32, data: Vec<[f32; 4]>) -> Self {
        assert_eq!(data.len(), (width * height) as usize, "{width} x {height}");
        Pixels {
            width,
            height,
            data,
        }
    }

    /// One colour everywhere.
    pub fn filled(width: u32, height: u32, texel: [f32; 4]) -> Self {
        Pixels::new(width, height, vec![texel; (width * height) as usize])
    }

    pub fn at(&self, x: u32, y: u32) -> [f32; 4] {
        self.data[(y * self.width + x) as usize]
    }

    /// Half the size as a GPU mip level is, `max(1, side / 2)` rounded down: each texel
    /// averages its block (2 wide; an odd side's last block 3), a normal map's averages
    /// renormalised.
    pub fn halved(&self, normal: bool) -> Pixels {
        self.resized((self.width / 2).max(1), (self.height / 2).max(1), normal)
    }

    /// `w` x `h` (each at most the map's own), each texel the average of its block of the map
    /// (blocks split the map evenly in whole texels).
    pub fn resized(&self, w: u32, h: u32, normal: bool) -> Pixels {
        let span = |i: u32, out: u32, len: u32| {
            let a = (i as u64 * len as u64 / out as u64) as u32;
            let b = ((i as u64 + 1) * len as u64 / out as u64) as u32;
            a..b.max(a + 1)
        };
        let mut data = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                let mut sum = [0.0f32; 4];
                let mut n = 0.0;
                for sy in span(y, h, self.height) {
                    for sx in span(x, w, self.width) {
                        let t = self.at(sx, sy);
                        for c in 0..4 {
                            sum[c] += t[c];
                        }
                        n += 1.0;
                    }
                }
                let mut t = sum.map(|s| s / n);
                if normal {
                    t = renormalised(t);
                }
                data.push(t);
            }
        }
        Pixels::new(w, h, data)
    }

    /// A normal map's texels made unit length (decoded, normalised, encoded again).
    pub fn normalised(mut self) -> Pixels {
        for t in &mut self.data {
            *t = renormalised(*t);
        }
        self
    }

    /// Halved until each side is at most `max_side`.
    pub fn downscaled(&self, max_side: u32, normal: bool) -> Pixels {
        let mut p = self.clone();
        while p.width > max_side || p.height > max_side {
            p = p.halved(normal);
        }
        p
    }

    /// The average of the red channel.
    pub fn mean_red(&self) -> f32 {
        let sum: f64 = self.data.iter().map(|t| t[0] as f64).sum();
        (sum / self.data.len().max(1) as f64) as f32
    }

    /// The red channel at `uv`, bilinear with wrap-around, as the GPU samples a repeating
    /// texture (texel `i`'s centre at `u = (i + ½) / width`).
    pub fn sample_red(&self, u: f32, v: f32) -> f32 {
        let x = u * self.width as f32 - 0.5;
        let y = v * self.height as f32 - 0.5;
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let wrap = |i: f32, n: u32| (i as i64).rem_euclid(n as i64) as u32;
        let (xa, xb) = (wrap(x0, self.width), wrap(x0 + 1.0, self.width));
        let (ya, yb) = (wrap(y0, self.height), wrap(y0 + 1.0, self.height));
        let top = self.at(xa, ya)[0] * (1.0 - fx) + self.at(xb, ya)[0] * fx;
        let bottom = self.at(xa, yb)[0] * (1.0 - fx) + self.at(xb, yb)[0] * fx;
        top * (1.0 - fy) + bottom * fy
    }
}

/// A normal map's texel decoded, made unit length and encoded again.
fn renormalised(t: [f32; 4]) -> [f32; 4] {
    let n = [t[0] * 2.0 - 1.0, t[1] * 2.0 - 1.0, t[2] * 2.0 - 1.0];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len < 1e-6 {
        return [0.5, 0.5, 1.0, t[3]];
    }
    [
        n[0] / len * 0.5 + 0.5,
        n[1] / len * 0.5 + 0.5,
        n[2] / len * 0.5 + 0.5,
        t[3],
    ]
}

/// `level0` and its halved levels down to 1 x 1, level `k` of side `max(1, side >> k)` as the
/// GPU expects (SFX-205).
pub fn mip_chain(level0: Pixels, normal: bool) -> Vec<Pixels> {
    let mut levels = vec![level0];
    loop {
        let last = levels.last().unwrap();
        if last.width == 1 && last.height == 1 {
            return levels;
        }
        let next = last.halved(normal);
        levels.push(next);
    }
}

/// Roughness (the roughness map's red, ½ without one) in green and metal (the metal map's red,
/// 0 without one) in blue, at the size of the first map there is (the other sampled at the
/// same place) (SFX-205). `None` without either.
pub fn pack_metallic_roughness(rough: Option<&Pixels>, metal: Option<&Pixels>) -> Option<Pixels> {
    let size = rough.or(metal)?;
    let (w, h) = (size.width, size.height);
    let red = |m: &Pixels, x: u32, y: u32| {
        let mx = (x as u64 * m.width as u64 / w as u64) as u32;
        let my = (y as u64 * m.height as u64 / h as u64) as u32;
        m.at(mx, my)[0]
    };
    let mut data = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let r = rough.map_or(0.5, |m| red(m, x, y));
            let m = metal.map_or(0.0, |m| red(m, x, y));
            data.push([0.0, r, m, 1.0]);
        }
    }
    Some(Pixels::new(w, h, data))
}

/// Where the material's metal, roughness and occlusion come from (SFX-205).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetallicRoughness {
    /// The `arm` map as it is.
    Arm,
    /// The roughness and metal maps packed ([`pack_metallic_roughness`]).
    Packed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occlusion {
    Ao,
    Arm,
}

/// The material a set makes: which maps feed it and its factors (SFX-205).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialPlan {
    pub metallic_roughness: Option<MetallicRoughness>,
    pub occlusion: Option<Occlusion>,
    /// Bevy's `metallic`: multiplies the texture's blue.
    pub metallic: f32,
    /// Bevy's `perceptual_roughness`: multiplies the texture's green.
    pub roughness: f32,
}

/// An `arm` map wins over separate roughness and metal maps; occlusion from an `ao` map, else
/// the `arm` map; metal 1 with a metal source (the texture says where), else 0; roughness 1
/// with a texture, else ½ (SFX-205).
pub fn material_plan(set: &TextureSet) -> MaterialPlan {
    let metallic_roughness = if set.arm.is_some() {
        Some(MetallicRoughness::Arm)
    } else if set.roughness.is_some() || set.metallic.is_some() {
        Some(MetallicRoughness::Packed)
    } else {
        None
    };
    let has_metal = set.arm.is_some() || set.metallic.is_some();
    MaterialPlan {
        metallic_roughness,
        occlusion: match (&set.ao, &set.arm) {
            (Some(_), _) => Some(Occlusion::Ao),
            (None, Some(_)) => Some(Occlusion::Arm),
            (None, None) => None,
        },
        metallic: if has_metal { 1.0 } else { 0.0 },
        roughness: if metallic_roughness.is_some() {
            1.0
        } else {
            0.5
        },
    }
}

/// An sRGB-encoded component to linear.
pub fn srgb_decode(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn srgb_encode(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// 8-bit RGBA, colour encoded as sRGB when `srgb` (alpha stays linear) (SFX-205).
pub fn to_rgba8(p: &Pixels, srgb: bool) -> Vec<u8> {
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut out = Vec::with_capacity(p.data.len() * 4);
    for t in &p.data {
        for (c, v) in t.iter().enumerate() {
            out.push(if srgb && c < 3 {
                byte(srgb_encode(*v))
            } else {
                byte(*v)
            });
        }
    }
    out
}

/// The floor's size and relief (SFX-206).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FloorShape {
    /// Half the side of the square floor, metres.
    pub half_extent: f32,
    /// Squares along a side.
    pub cells: u32,
    /// Metres per texture repeat.
    pub tile: f32,
    /// Metres from the height map's 0 to its 1.
    pub relief: f32,
}

impl Default for FloorShape {
    fn default() -> Self {
        FloorShape {
            half_extent: 20.0,
            cells: 640,
            tile: 2.0,
            relief: 0.15,
        }
    }
}

/// The floor's mesh: per vertex a place, a unit normal and texture coordinates; triangles
/// counter-clockwise seen from above.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FloorMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

/// The uneven floor of `shape` from `height` (flat without one) (SFX-206).
pub fn heightfield(height: Option<&Pixels>, shape: FloorShape) -> FloorMesh {
    let n = shape.cells.max(1);
    let side = n + 1;
    let step = 2.0 * shape.half_extent / n as f32;
    // No finer than the vertices sample it: the map averaged down to the power of two at or
    // above the vertices per tile, so its detail cannot alias into spikes.
    let per_tile = (shape.tile / step).ceil().max(1.0) as u32;
    let fitted = height.map(|h| h.downscaled(per_tile.next_power_of_two(), false));
    let height = fitted.as_ref();
    let mean = height.map_or(0.0, Pixels::mean_red);
    let coord = |i: u32| -shape.half_extent + i as f32 * step;
    let mut ys = Vec::with_capacity((side * side) as usize);
    let mut positions = Vec::with_capacity((side * side) as usize);
    let mut uvs = Vec::with_capacity((side * side) as usize);
    for j in 0..side {
        for i in 0..side {
            let (x, z) = (coord(i), coord(j));
            let uv = [x / shape.tile, z / shape.tile];
            let y = height.map_or(0.0, |h| shape.relief * (h.sample_red(uv[0], uv[1]) - mean));
            ys.push(y);
            positions.push([x, y, z]);
            uvs.push(uv);
        }
    }
    let y_at = |i: u32, j: u32| ys[(j * side + i) as usize];
    let mut normals = Vec::with_capacity(positions.len());
    for j in 0..side {
        for i in 0..side {
            let (l, r) = (i.saturating_sub(1), (i + 1).min(side - 1));
            let (u, d) = (j.saturating_sub(1), (j + 1).min(side - 1));
            let dydx = (y_at(r, j) - y_at(l, j)) / ((r - l) as f32 * step);
            let dydz = (y_at(i, d) - y_at(i, u)) / ((d - u) as f32 * step);
            let v = [-dydx, 1.0, -dydz];
            let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            normals.push([v[0] / len, v[1] / len, v[2] / len]);
        }
    }
    let mut indices = Vec::with_capacity((n * n * 6) as usize);
    for j in 0..n {
        for i in 0..n {
            let a = j * side + i;
            let b = a + 1;
            let c = a + side;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    FloorMesh {
        positions,
        normals,
        uvs,
        indices,
    }
}

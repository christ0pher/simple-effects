//! Contact sheets (SFX-309, SFX-310): effects (or variations of one) rendered offscreen at
//! moments of their life and from several sides into one PNG, each tile with its pixel
//! numbers, for an agent to see an effect's motion in one picture. `kit render`, and `kit
//! sweep` / `kit explore` with `--sheet`, make them.
//!
//! The functional core is [`SheetOptions::take`], [`Angle`], [`frame`], [`moments`],
//! [`compose`] and [`pixel_stats`] (pure); the shell, [`render`], plays the rows offscreen and
//! captures the tiles.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::compat::RenderLayers;
use bevy_simple_effects::compat::offscreen;
use bevy_simple_effects::simple_effects::EffectDef;
use bevy_simple_effects::simple_effects::stats::{self, RunConfig};
use bevy_simple_effects::{
    EffectControls, EffectInputs, ParticleEffect, SimpleEffectsApp, SimpleEffectsPlugin,
};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;

/// A side the camera looks from (SFX-309).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Angle {
    /// From +Z toward −Z (the editor's start view).
    Front,
    /// From +X.
    Side,
    /// From above (+Y), the screen's up −Z.
    Top,
    /// From the front, right and above (1, 0.6, 1).
    Three,
}

impl Angle {
    pub const NAMES: [&'static str; 4] = ["front", "side", "top", "three"];

    pub fn from_name(name: &str) -> Option<Angle> {
        Some(match name {
            "front" => Angle::Front,
            "side" => Angle::Side,
            "top" => Angle::Top,
            "three" => Angle::Three,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Angle::Front => "front",
            Angle::Side => "side",
            Angle::Top => "top",
            Angle::Three => "three",
        }
    }

    /// The unit direction from the look-at point to the camera.
    pub fn toward_camera(self) -> Vec3 {
        match self {
            Angle::Front => Vec3::Z,
            Angle::Side => Vec3::X,
            Angle::Top => Vec3::Y,
            Angle::Three => Vec3::new(1.0, 0.6, 1.0).normalize(),
        }
    }

    /// The camera's up.
    pub fn up(self) -> Vec3 {
        match self {
            Angle::Top => Vec3::NEG_Z,
            _ => Vec3::Y,
        }
    }
}

/// What a sheet is (SFX-309).
#[derive(Debug, Clone, PartialEq)]
pub struct SheetOptions {
    pub out: PathBuf,
    /// `--frames N`: N moments evenly over the run (default 4); ignored with `times`.
    pub frames: u32,
    /// `--times A,B,…`: the moments in seconds.
    pub times: Option<Vec<f32>>,
    pub angles: Vec<Angle>,
    /// A tile's side in pixels (default 256).
    pub tile: u32,
}

/// The most tiles a sheet holds (rows × moments × angles).
pub const MAX_TILES: usize = 128;

/// The camera's vertical field of view in degrees.
pub const FOV: f32 = 40.0;

/// The gap between tiles in pixels.
pub const GAP: u32 = 2;

impl SheetOptions {
    /// Takes the sheet's options out of a command line (SFX-309): `--sheet OUT.png`,
    /// `--frames N` (1..=16), `--times A,B,…` (seconds, not negative, increasing, at most 16), `--angles
    /// front,side,top,three` (default front), `--tile PX` (32..=1024). `Ok(None)` without
    /// `--sheet`; any other of them without it is refused. Pure.
    pub fn take(args: &mut Vec<String>) -> Result<Option<SheetOptions>, String> {
        let mut take = |name: &str| -> Result<Option<String>, String> {
            match args.iter().position(|a| a == name) {
                None => Ok(None),
                Some(i) if i + 1 < args.len() => {
                    let v = args.remove(i + 1);
                    args.remove(i);
                    Ok(Some(v))
                }
                Some(_) => Err(format!("{name} needs a value")),
            }
        };
        let out = take("--sheet")?;
        let frames = take("--frames")?;
        let times = take("--times")?;
        let angles = take("--angles")?;
        let tile = take("--tile")?;
        let Some(out) = out else {
            if frames.is_some() || times.is_some() || angles.is_some() || tile.is_some() {
                return Err("--frames, --times, --angles and --tile need --sheet OUT.png".into());
            }
            return Ok(None);
        };
        let frames = match frames {
            None => 4,
            Some(v) => v
                .parse::<u32>()
                .ok()
                .filter(|n| (1..=16).contains(n))
                .ok_or(format!("--frames takes 1..=16, not {v}"))?,
        };
        let times = match times {
            None => None,
            Some(v) => {
                let t: Vec<f32> = v
                    .split(',')
                    .map(|x| x.trim().parse::<f32>())
                    .collect::<Result<_, _>>()
                    .map_err(|_| format!("--times takes seconds A,B,…, not {v}"))?;
                if t.is_empty() || t.len() > 16 || t.iter().any(|x| !(x.is_finite() && *x >= 0.0)) {
                    return Err(format!(
                        "--times takes 1..=16 seconds, none negative, not {v}"
                    ));
                }
                // The run goes forward once: the moments in increasing order.
                if t.windows(2).any(|w| w[1] <= w[0]) {
                    return Err(format!(
                        "--times takes seconds in increasing order, not {v}"
                    ));
                }
                Some(t)
            }
        };
        let angles = match angles {
            None => vec![Angle::Front],
            Some(v) => v
                .split(',')
                .map(|a| {
                    Angle::from_name(a.trim()).ok_or(format!(
                        "no angle `{a}` (one of {})",
                        Angle::NAMES.join(", ")
                    ))
                })
                .collect::<Result<_, _>>()?,
        };
        let tile = match tile {
            None => 256,
            Some(v) => v
                .parse::<u32>()
                .ok()
                .filter(|n| (32..=1024).contains(n))
                .ok_or(format!("--tile takes 32..=1024 pixels, not {v}"))?,
        };
        Ok(Some(SheetOptions {
            out: PathBuf::from(out),
            frames,
            times,
            angles,
            tile,
        }))
    }

    /// The columns: each moment, from each angle (moment by moment).
    pub fn columns(&self, seconds: f32) -> Vec<(f32, Angle)> {
        moments(self, seconds)
            .into_iter()
            .flat_map(|t| self.angles.iter().map(move |a| (t, *a)))
            .collect()
    }
}

/// The moments a sheet shows (SFX-309): its `--times`, else `frames` evenly inside the run's
/// `seconds`, each in the middle of its slice, `seconds · (k + ½) / frames`; rounded to the
/// step, at least one step. Pure.
pub fn moments(opts: &SheetOptions, seconds: f32) -> Vec<f32> {
    let round = |t: f32| (t / stats::DT).round() * stats::DT;
    match &opts.times {
        Some(t) => t.iter().map(|t| round(*t).max(stats::DT)).collect(),
        None => (0..opts.frames)
            .map(|k| round(seconds * (k as f32 + 0.5) / opts.frames as f32).max(stats::DT))
            .collect(),
    }
}

/// The camera that frames a box from a side (SFX-309): it looks at the box's centre from
/// `angle`'s direction, far enough that a sphere around the box (half its diagonal, at least
/// 0.5) fills the field of view `fov_deg` with a tenth to spare. Pure.
pub fn frame(lo: Vec3, hi: Vec3, angle: Angle, fov_deg: f32) -> (Vec3, Vec3) {
    let centre = (lo + hi) * 0.5;
    let radius = ((hi - lo).length() * 0.5).max(0.5);
    let distance = radius / (fov_deg.to_radians() * 0.5).sin() * 1.1;
    (centre + angle.toward_camera() * distance, centre)
}

/// Tiles (RGBA8 squares of `tile` pixels, row by row) laid out `columns` across, `GAP` pixels of
/// `gap` colour between them and around (SFX-309). Pure.
pub fn compose(tiles: &[Vec<u8>], columns: u32, tile: u32, gap: [u8; 4]) -> (u32, u32, Vec<u8>) {
    let columns = columns.max(1);
    let rows = (tiles.len() as u32).div_ceil(columns).max(1);
    let w = columns * (tile + GAP) + GAP;
    let h = rows * (tile + GAP) + GAP;
    let mut out: Vec<u8> = gap
        .iter()
        .copied()
        .cycle()
        .take((w * h * 4) as usize)
        .collect();
    for (k, t) in tiles.iter().enumerate() {
        let x0 = GAP + (k as u32 % columns) * (tile + GAP);
        let y0 = GAP + (k as u32 / columns) * (tile + GAP);
        for y in 0..tile {
            let src = (y * tile * 4) as usize;
            let dst = (((y0 + y) * w + x0) * 4) as usize;
            let n = (tile * 4) as usize;
            if let Some(row) = t.get(src..src + n) {
                out[dst..dst + n].copy_from_slice(row);
            }
        }
    }
    (w, h, out)
}

/// A tile's numbers (SFX-310).
#[derive(Debug, Clone, PartialEq)]
pub struct PixelStats {
    /// The share of pixels that differ from the background (any channel by more than 8).
    pub coverage: f32,
    /// The mean brightness (Rec. 709 weights over the sRGB bytes, 0..1) of those pixels, 0
    /// without any.
    pub mean: f32,
    /// The brightest pixel's brightness.
    pub peak: f32,
    /// The share of those pixels with a channel at 255 (blown out).
    pub clipped: f32,
    /// Their centre in the tile, 0..1 from the left and the top; `None` without any.
    pub centroid: Option<[f32; 2]>,
    /// Their extent, `[left, top, right, bottom]` in 0..1; `None` without any.
    pub extent: Option<[f32; 4]>,
}

/// The numbers of an RGBA8 `tile` pixels square against the background colour `bg` (SFX-310).
/// Pure.
pub fn pixel_stats(data: &[u8], tile: u32, bg: [u8; 3]) -> PixelStats {
    let (mut n, mut sum, mut peak, mut clipped) = (0u32, 0.0f64, 0.0f32, 0u32);
    let (mut cx, mut cy) = (0.0f64, 0.0f64);
    let (mut l, mut t, mut r, mut b) = (u32::MAX, u32::MAX, 0u32, 0u32);
    for y in 0..tile {
        for x in 0..tile {
            let i = ((y * tile + x) * 4) as usize;
            let Some(p) = data.get(i..i + 3) else {
                continue;
            };
            if !(0..3).any(|c| p[c].abs_diff(bg[c]) > 8) {
                continue;
            }
            n += 1;
            let lum = (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32) / 255.0;
            sum += lum as f64;
            peak = peak.max(lum);
            clipped += u32::from(p.contains(&255));
            cx += x as f64 + 0.5;
            cy += y as f64 + 0.5;
            (l, t, r, b) = (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1));
        }
    }
    let size = tile.max(1) as f32;
    let round = |x: f32| (x * 1000.0).round() / 1000.0;
    if n == 0 {
        return PixelStats {
            coverage: 0.0,
            mean: 0.0,
            peak: 0.0,
            clipped: 0.0,
            centroid: None,
            extent: None,
        };
    }
    PixelStats {
        coverage: round(n as f32 / (size * size)),
        mean: round((sum / n as f64) as f32),
        peak: round(peak),
        clipped: round(clipped as f32 / n as f32),
        centroid: Some([
            round((cx / n as f64) as f32 / size),
            round((cy / n as f64) as f32 / size),
        ]),
        extent: Some([
            round(l as f32 / size),
            round(t as f32 / size),
            round(r as f32 / size),
            round(b as f32 / size),
        ]),
    }
}

impl PixelStats {
    pub fn to_json(&self) -> Value {
        json!({
            "coverage": self.coverage,
            "mean": self.mean,
            "peak": self.peak,
            "clipped": self.clipped,
            "centroid": self.centroid,
            "extent": self.extent,
        })
    }
}

/// The share of the particles a sheet frames (SFX-309).
pub const FRAMED: f32 = 0.9;

/// The box a sheet frames (SFX-309): where most of every row's particles are at the moments
/// shown (`stats::spread` with [`FRAMED`]), joined, and the effect's place at the start and the
/// end (its origin moved by `cfg.motion`), so the source stays in view; a unit box around the
/// origin when no particle is alive then. Pure.
pub fn bounds(rows: &[(String, EffectDef)], cfg: &RunConfig, moments: &[f32]) -> (Vec3, Vec3) {
    let end = cfg.motion * moments.iter().copied().fold(0.0f32, f32::max);
    let mut lo = Vec3::ZERO.min(end);
    let mut hi = Vec3::ZERO.max(end);
    let mut any = false;
    // Framed as drawn: the controls exact (the picture plays them at the authored centre).
    let mut cfg = cfg.clone();
    cfg.controls = cfg.controls.clone().exact();
    for (_, def) in rows {
        if let Some((a, b)) = stats::spread(def, &cfg, moments, FRAMED) {
            lo = lo.min(a);
            hi = hi.max(b);
            any = true;
        }
    }
    if any {
        (lo, hi)
    } else {
        (Vec3::splat(-0.5), Vec3::splat(0.5))
    }
}

/// The background (sRGB 0..1): a dark grey, so dark smoke shows as well as glows.
pub const BACKGROUND: [f32; 3] = [0.08, 0.08, 0.09];

/// The shell (SFX-309): plays every row offscreen side by side (each on its own render layer,
/// the same seed, inputs and motion as `cfg`), captures each moment from each angle with the
/// same camera for every row, writes the sheet and replies with its layout and every tile's
/// pixel numbers.
pub fn render(
    rows: &[(String, EffectDef)],
    cfg: &RunConfig,
    opts: &SheetOptions,
) -> Result<Value, String> {
    if rows.is_empty() {
        return Err("nothing to draw".into());
    }
    let columns = opts.columns(cfg.seconds);
    if rows.len() * columns.len() > MAX_TILES {
        return Err(format!(
            "{} tiles: at most {MAX_TILES} (fewer rows, moments or angles)",
            rows.len() * columns.len()
        ));
    }
    let (lo, hi) = bounds(rows, cfg, &moments(opts, cfg.seconds));
    let cameras: Vec<(Angle, Vec3, Vec3)> = opts
        .angles
        .iter()
        .map(|a| {
            let (pos, look) = frame(lo, hi, *a, FOV);
            (*a, pos, look)
        })
        .collect();

    let mut app = App::new();
    app.add_plugins((offscreen::plugins(), SimpleEffectsPlugin::default()));
    let names: Vec<String> = (0..rows.len())
        .map(|r| format!("kit sheet row {r}"))
        .collect();
    for ((_, def), name) in rows.iter().zip(&names) {
        let mut d = def.clone();
        d.name = name.clone();
        app.register_effect(d);
    }
    let step = Duration::from_secs_f64(stats::DT as f64);
    let [r, g, b] = BACKGROUND;
    app.insert_resource(TimeUpdateStrategy::ManualDuration(step))
        .insert_resource(ClearColor(Color::srgb(r, g, b)));
    // A camera per row and angle, the row's layer only.
    let mut targets = Vec::new();
    for row in 0..rows.len() {
        for (angle, pos, look) in &cameras {
            let target = {
                let mut images = app.world_mut().resource_mut::<Assets<Image>>();
                offscreen::target_image(&mut images, opts.tile, opts.tile)
            };
            app.world_mut().spawn((
                Camera3d::default(),
                Projection::Perspective(PerspectiveProjection {
                    fov: FOV.to_radians(),
                    ..default()
                }),
                offscreen::RenderTarget::Image(target.clone().into()),
                Transform::from_translation(*pos).looking_at(*look, angle.up()),
                RenderLayers::layer(row),
            ));
            targets.push(target);
        }
    }
    // One light for every row's lit particles.
    app.world_mut().spawn((
        DirectionalLight {
            illuminance: 4000.0,
            ..default()
        },
        Transform::default().looking_to(Vec3::new(-0.4, -1.0, -0.6), Vec3::Y),
        RenderLayers::from_layers(&(0..rows.len()).collect::<Vec<_>>()),
    ));
    offscreen::finish(&mut app);
    offscreen::pump(&mut app)?;
    // The background as the renderer draws it (tonemapped), before any effect.
    let blank = crate::bake::capture(&mut app, &targets[0])?;
    let bg = [blank[0], blank[1], blank[2]];
    let effects: Vec<Entity> = names
        .iter()
        .enumerate()
        .map(|(row, name)| {
            app.world_mut()
                .spawn((
                    ParticleEffect::named(name.clone()).with_seed(cfg.seed),
                    EffectInputs {
                        intensity: cfg.inputs.intensity,
                        lod: cfg.inputs.lod,
                        params: cfg.inputs.params,
                    },
                    EffectControls::new().exact(),
                    Transform::IDENTITY,
                    RenderLayers::layer(row),
                ))
                .id()
        })
        .collect();
    let times = moments(opts, cfg.seconds);
    // tiles[row][column]
    let mut tiles: Vec<Vec<Vec<u8>>> = vec![Vec::new(); rows.len()];
    let mut done = 0u32;
    for t in &times {
        let at = (t / stats::DT).round() as u32;
        while done < at {
            done += 1;
            let place = cfg.motion * (done as f32 * stats::DT);
            for e in &effects {
                if let Some(mut tr) = app.world_mut().get_mut::<Transform>(*e) {
                    tr.translation = place;
                }
            }
            offscreen::pump(&mut app)?;
        }
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        for (row, row_tiles) in tiles.iter_mut().enumerate() {
            for a in 0..cameras.len() {
                row_tiles.push(crate::bake::capture(
                    &mut app,
                    &targets[row * cameras.len() + a],
                )?);
            }
        }
        app.insert_resource(TimeUpdateStrategy::ManualDuration(step));
    }
    let flat: Vec<Vec<u8>> = tiles.iter().flatten().cloned().collect();
    let (w, h, data) = compose(&flat, columns.len() as u32, opts.tile, [0, 0, 0, 255]);
    crate::bake::save_png(&opts.out, w, h, data)?;
    Ok(json!({
        "path": opts.out.display().to_string(),
        "size": [w, h],
        "tile": opts.tile,
        "rows": rows.iter().map(|(label, _)| label).collect::<Vec<_>>(),
        "columns": columns.iter().map(|(t, a)| json!({"t": t, "angle": a.name()})).collect::<Vec<_>>(),
        "cameras": cameras.iter().map(|(a, pos, look)| json!({
            "angle": a.name(),
            "position": [pos.x, pos.y, pos.z],
            "look_at": [look.x, look.y, look.z],
            "fov": FOV,
        })).collect::<Vec<_>>(),
        "background": bg,
        "tiles": tiles.iter().map(|row| row.iter().map(|t| pixel_stats(t, opts.tile, bg).to_json()).collect::<Vec<_>>()).collect::<Vec<_>>(),
    }))
}

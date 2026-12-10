//! The flipbook baker (SFX-128, SFX-129): an effect file played at a fixed time step in an
//! offscreen app, `frames` moments of it captured into tiles, the tiles laid out as an atlas
//! the `sprite` look plays (SFX-125). `simple_effects_editor bake …` runs it.
//!
//! The functional core is [`BakeSpec::parse`], [`capture_steps`] and [`compose`] (pure); the
//! shell, [`run`], gathers the frames from the renderer and writes the PNG.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::compat::RenderLayers;
use bevy_simple_effects::compat::offscreen::{self, RenderTarget, Screenshot, ScreenshotCaptured};
use bevy_simple_effects::simple_effects::{EffectDef, look};
use bevy_simple_effects::{
    EffectControls, EffectInputs, ParticleEffect, SimpleEffectsApp, SimpleEffectsPlugin,
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The command line's help.
pub const HELP: &str = "\
simple_effects_editor bake EFFECT.effect.ron OUT.png [options]
  Plays the effect at a fixed time step offscreen and writes a flipbook atlas of it: FRAMES
  moments COLUMNS across, each a TILE-pixel square, read left to right, top to bottom (the
  sprite look's order). Colours are stored un-premultiplied with the alpha their brightest
  channel, so the sprite look draws the atlas as the effect looked (added or blended).
  --frames N          moments captured (default 16)
  --columns N         tiles across (default: the square root of the frames, rounded up)
  --tile PX           a tile's side in pixels (default 128)
  --duration S        the seconds the frames span (default 1)
  --warmup S          seconds played before the first frame (default 0)
  --fps N             simulation steps per second (default 60)
  --camera X,Y,Z      the camera's place (default 0,0,5)
  --look-at X,Y,Z     what it looks at (default 0,0,0)
  --fov DEG           its vertical field of view (default 45)
  --intensity X       the effect's intensity input (default 1)
  --seed N            the effect's seed (default 1)
  --six-way NEG.png   bake six-way lightmaps instead (the six_way look's two textures, see
                      docs/six-way.md): OUT.png lit from the right, top and back in red, green
                      and blue with the alpha in alpha, NEG.png from the left, bottom and front.
                      Every emitter is lit as balls (lit 1, rounded 1) by one white light from
                      each side in turn, as the camera sees it";

/// What a bake makes (SFX-128).
#[derive(Debug, Clone, PartialEq)]
pub struct BakeSpec {
    pub effect: PathBuf,
    pub out: PathBuf,
    pub frames: u32,
    pub columns: u32,
    pub tile: u32,
    pub duration: f32,
    pub warmup: f32,
    pub fps: u32,
    pub camera: Vec3,
    pub look_at: Vec3,
    pub fov: f32,
    pub intensity: f32,
    pub seed: u64,
    /// `--six-way NEG.png`: bake six-way lightmaps, the second one there (SFX-135).
    pub six_way: Option<PathBuf>,
}

impl BakeSpec {
    /// The spec of a command line (without `bake`); `Ok(None)` for `--help`. Pure.
    pub fn parse(args: &[String]) -> Result<Option<BakeSpec>, String> {
        let mut paths = Vec::new();
        let mut spec = BakeSpec {
            effect: PathBuf::new(),
            out: PathBuf::new(),
            frames: 16,
            columns: 0,
            tile: 128,
            duration: 1.0,
            warmup: 0.0,
            fps: 60,
            camera: Vec3::new(0.0, 0.0, 5.0),
            look_at: Vec3::ZERO,
            fov: 45.0,
            intensity: 1.0,
            seed: 1,
            six_way: None,
        };
        let mut it = args.iter();
        while let Some(a) = it.next() {
            let mut value = |name: &str| it.next().ok_or(format!("{name} needs a value")).cloned();
            match a.as_str() {
                "--help" | "-h" => return Ok(None),
                "--frames" => spec.frames = number(&value(a)?, a)?,
                "--columns" => spec.columns = number(&value(a)?, a)?,
                "--tile" => spec.tile = number(&value(a)?, a)?,
                "--duration" => spec.duration = number(&value(a)?, a)?,
                "--warmup" => spec.warmup = number(&value(a)?, a)?,
                "--fps" => spec.fps = number(&value(a)?, a)?,
                "--camera" => spec.camera = vec3(&value(a)?, a)?,
                "--look-at" => spec.look_at = vec3(&value(a)?, a)?,
                "--fov" => spec.fov = number(&value(a)?, a)?,
                "--intensity" => spec.intensity = number(&value(a)?, a)?,
                "--seed" => spec.seed = number(&value(a)?, a)?,
                "--six-way" => spec.six_way = Some(PathBuf::from(value(a)?)),
                s if s.starts_with("--") => return Err(format!("unknown option {s}")),
                s => paths.push(PathBuf::from(s)),
            }
        }
        let [effect, out] = <[PathBuf; 2]>::try_from(paths)
            .map_err(|_| "bake EFFECT.effect.ron OUT.png [options] (--help)".to_string())?;
        spec.effect = effect;
        spec.out = out;
        if spec.frames == 0 || spec.tile == 0 || spec.fps == 0 {
            return Err("--frames, --tile and --fps must be at least 1".into());
        }
        if !(spec.duration >= 0.0 && spec.warmup >= 0.0) {
            return Err("--duration and --warmup must not be negative".into());
        }
        if spec.columns == 0 {
            spec.columns = (spec.frames as f32).sqrt().ceil() as u32;
        }
        Ok(Some(spec))
    }

    /// The atlas' rows: enough for every frame.
    pub fn rows(&self) -> u32 {
        self.frames.div_ceil(self.columns.max(1))
    }
}

fn number<T: std::str::FromStr>(s: &str, name: &str) -> Result<T, String> {
    s.parse().map_err(|_| format!("{name}: not a number: {s}"))
}

fn vec3(s: &str, name: &str) -> Result<Vec3, String> {
    let v: Vec<f32> = s
        .split(',')
        .map(|x| number(x.trim(), name))
        .collect::<Result<_, _>>()?;
    match v[..] {
        [x, y, z] => Ok(Vec3::new(x, y, z)),
        _ => Err(format!("{name}: X,Y,Z, not {s}")),
    }
}

/// The simulation step after which each frame is captured (SFX-128): frame `k` of `n` at
/// `round((warmup + duration · k / n) · fps)` steps of `1/fps` seconds. Pure.
pub fn capture_steps(spec: &BakeSpec) -> Vec<u32> {
    let n = spec.frames.max(1) as f32;
    (0..spec.frames)
        .map(|k| ((spec.warmup + spec.duration * k as f32 / n) * spec.fps as f32).round() as u32)
        .collect()
}

/// The atlas of `tiles` (RGBA8 squares of `tile` pixels, in frame order) laid out `columns`
/// across, left to right, top to bottom (SFX-128): `columns · tile` wide, enough rows of tiles
/// high, every pixel un-premultiplied over black with the alpha its brightest channel (`a =
/// max(r, g, b)`, each channel `round(c · 255 / a)`, black stays transparent black); cells
/// without a frame transparent. Pure.
pub fn compose(tiles: &[Vec<u8>], columns: u32, tile: u32) -> (u32, u32, Vec<u8>) {
    let columns = columns.max(1);
    let rows = (tiles.len() as u32).div_ceil(columns).max(1);
    let (w, h) = (columns * tile, rows * tile);
    let mut out = vec![0u8; (w * h * 4) as usize];
    for (k, t) in tiles.iter().enumerate() {
        let (cx, cy) = ((k as u32 % columns) * tile, (k as u32 / columns) * tile);
        for y in 0..tile {
            for x in 0..tile {
                let i = ((y * tile + x) * 4) as usize;
                let Some(p) = t.get(i..i + 3) else { continue };
                let a = p[0].max(p[1]).max(p[2]);
                let o = (((cy + y) * w + cx + x) * 4) as usize;
                if a > 0 {
                    for c in 0..3 {
                        out[o + c] = ((p[c] as u32 * 255 + a as u32 / 2) / a as u32) as u8;
                    }
                    out[o + 3] = a;
                }
            }
        }
    }
    (w, h, out)
}

/// The definition a six-way bake lights (SFX-135): `def` with every emitter `lit` 1 and
/// `rounded` 1, named `"<name> (six-way lit)"`. Pure.
pub fn six_way_def(def: &EffectDef) -> EffectDef {
    let mut lit = def.clone();
    lit.name = format!("{} (six-way lit)", def.name);
    for e in &mut lit.emitters {
        e.appearance.lit = 1.0;
        e.appearance.rounded = 1.0;
    }
    lit
}

/// The ways a six-way bake's light shines (SFX-135), in the lightmaps' channel order (right,
/// top, back, left, bottom, front, as `look::six_way_axes`): light from the camera's right
/// shines toward its left, from the back (behind the effect) toward the camera. Pure.
pub fn six_way_lights(camera: Vec3, look_at: Vec3) -> [Vec3; 6] {
    let t = Transform::from_translation(camera).looking_at(look_at, Vec3::Y);
    let (right, up, toward) = (*t.right(), *t.up(), *t.back());
    [-right, -up, toward, right, up, -toward]
}

/// The bake's light in lux (SFX-135): with the lit camera's exposure at EV100 0, a white ball's
/// side facing it is lit to 1 (`2π · 1.2`: Lambert's `1/π`, the exposure's `1/1.2`, and the
/// average of a lit particle's front and back).
pub const SIX_WAY_LUX: f32 = 2.0 * std::f32::consts::PI * 1.2;

fn srgb_to_linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(l: f32) -> u8 {
    let l = l.clamp(0.0, 1.0);
    let c = if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    };
    (c * 255.0).round() as u8
}

/// The two six-way atlases (SFX-135) from each frame's unlit tile and its six lit tiles (in
/// [`six_way_lights`]' order), laid out as [`compose`] lays them out: a pixel's alpha is its
/// unlit brightest channel (as `compose`'s); direction `i`'s value is the lit tile's brightest
/// channel over the unlit one's, both made linear, at most 1, stored sRGB-encoded (an image
/// loaded as colour gives the shader the linear value). The first atlas holds right, top, back
/// and the alpha, the second left, bottom, front and 0 (no glow). Where the alpha is 0 both are
/// 0. Pure.
pub fn compose_six_way(
    unlit: &[Vec<u8>],
    lit: &[[Vec<u8>; 6]],
    columns: u32,
    tile: u32,
) -> (u32, u32, Vec<u8>, Vec<u8>) {
    let columns = columns.max(1);
    let rows = (unlit.len() as u32).div_ceil(columns).max(1);
    let (w, h) = (columns * tile, rows * tile);
    let mut pos = vec![0u8; (w * h * 4) as usize];
    let mut neg = pos.clone();
    let peak = |t: &[u8], i: usize| t.get(i..i + 3).map_or(0, |p| p[0].max(p[1]).max(p[2]));
    for (k, (u, l)) in unlit.iter().zip(lit).enumerate() {
        let (cx, cy) = ((k as u32 % columns) * tile, (k as u32 / columns) * tile);
        for y in 0..tile {
            for x in 0..tile {
                let i = ((y * tile + x) * 4) as usize;
                let a = peak(u, i);
                if a == 0 {
                    continue;
                }
                let base = srgb_to_linear(a);
                let v = |d: usize| linear_to_srgb(srgb_to_linear(peak(&l[d], i)) / base);
                let o = (((cy + y) * w + cx + x) * 4) as usize;
                pos[o..o + 4].copy_from_slice(&[v(0), v(1), v(2), a]);
                neg[o..o + 4].copy_from_slice(&[v(3), v(4), v(5), 0]);
            }
        }
    }
    (w, h, pos, neg)
}

/// The shell (SFX-129, SFX-135): plays `spec`'s effect offscreen, captures its frames, writes
/// the atlas (or, with `six_way`, the two lightmap atlases).
pub fn run(spec: &BakeSpec) -> Result<(u32, u32), String> {
    let text = std::fs::read_to_string(&spec.effect)
        .map_err(|e| format!("{}: {e}", spec.effect.display()))?;
    let looks: Vec<String> = look::NAMES.iter().map(|s| s.to_string()).collect();
    let def = crate::model::parse_file(&spec.effect, &text, &looks)?;
    let lit_def = spec.six_way.as_ref().map(|_| six_way_def(&def));
    let mut app = App::new();
    app.add_plugins((offscreen::plugins(), SimpleEffectsPlugin::default()));
    let names: Vec<String> = std::iter::once(&def)
        .chain(lit_def.as_ref())
        .map(|d| d.name.clone())
        .collect();
    app.register_effect(def);
    if let Some(lit) = lit_def {
        app.register_effect(lit);
    }
    let step = Duration::from_secs_f64(1.0 / spec.fps as f64);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(step))
        .insert_resource(ClearColor(Color::BLACK));
    // One camera per effect: the effect as it is on layer 0, the lit copy on layer 1.
    let mut targets = Vec::new();
    for (layer, _) in names.iter().enumerate() {
        let target = {
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            offscreen::target_image(&mut images, spec.tile, spec.tile)
        };
        let mut camera = app.world_mut().spawn((
            Camera3d::default(),
            Projection::Perspective(PerspectiveProjection {
                fov: spec.fov.to_radians(),
                ..default()
            }),
            RenderTarget::Image(target.clone().into()),
            Transform::from_translation(spec.camera).looking_at(spec.look_at, Vec3::Y),
            RenderLayers::layer(layer),
        ));
        if layer == 1 {
            camera.insert(bevy::camera::Exposure { ev100: 0.0 });
        }
        targets.push(target);
    }
    let light = spec.six_way.as_ref().map(|_| {
        app.insert_resource(GlobalAmbientLight::NONE);
        app.world_mut()
            .spawn((
                DirectionalLight {
                    illuminance: SIX_WAY_LUX,
                    ..default()
                },
                // Bevy's lights light what shares their layers: the lit copy's.
                RenderLayers::layer(1),
            ))
            .id()
    });
    offscreen::finish(&mut app);
    // The same start as the presets' tests: the effect's first update a whole step.
    offscreen::pump(&mut app)?;
    for (layer, name) in names.iter().enumerate() {
        app.world_mut().spawn((
            ParticleEffect::named(name.clone()).with_seed(spec.seed),
            EffectInputs::intensity(spec.intensity),
            // SFX-277: the authored look, not a variant of its spreads.
            EffectControls::new().exact(),
            Transform::IDENTITY,
            RenderLayers::layer(layer),
        ));
    }
    let lights = six_way_lights(spec.camera, spec.look_at);
    let mut tiles = Vec::new();
    let mut lit_tiles = Vec::new();
    let mut done = 0u32;
    for at in capture_steps(spec) {
        while done < at {
            offscreen::pump(&mut app)?;
            done += 1;
        }
        // Time stands still while the captures come back.
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        tiles.push(capture(&mut app, &targets[0])?);
        if let Some(light) = light {
            let mut six: [Vec<u8>; 6] = Default::default();
            for (d, tile) in six.iter_mut().enumerate() {
                let up = if lights[d].y.abs() > 0.9 {
                    Vec3::Z
                } else {
                    Vec3::Y
                };
                *app.world_mut().get_mut::<Transform>(light).unwrap() =
                    Transform::default().looking_to(lights[d], up);
                // A frame for the light to move before the capture.
                offscreen::pump(&mut app)?;
                *tile = capture(&mut app, &targets[1])?;
            }
            lit_tiles.push(six);
        }
        app.insert_resource(TimeUpdateStrategy::ManualDuration(step));
    }
    let (w, h) = match &spec.six_way {
        None => {
            let (w, h, data) = compose(&tiles, spec.columns, spec.tile);
            save_png(&spec.out, w, h, data)?;
            (w, h)
        }
        Some(neg_path) => {
            let (w, h, pos, neg) = compose_six_way(&tiles, &lit_tiles, spec.columns, spec.tile);
            save_png(&spec.out, w, h, pos)?;
            save_png(neg_path, w, h, neg)?;
            (w, h)
        }
    };
    Ok((w, h))
}

/// The next frame of `target`, pumped until it is back.
pub(crate) fn capture(app: &mut App, target: &Handle<Image>) -> Result<Vec<u8>, String> {
    let got: Arc<Mutex<Option<Vec<u8>>>> = Arc::default();
    let out = got.clone();
    app.world_mut()
        .spawn(Screenshot::image(target.clone()))
        .observe(move |captured: On<ScreenshotCaptured>| {
            *out.lock().unwrap() = Some(captured.image.data.clone().unwrap_or_default());
        });
    for _ in 0..20 {
        offscreen::pump(app)?;
        if got.lock().unwrap().is_some() {
            break;
        }
    }
    let tile = got.lock().unwrap().take().ok_or("no frame captured")?;
    Ok(tile)
}

/// Writes RGBA8 `data` (`w` × `h`) as a PNG at `path`, making its directory.
pub(crate) fn save_png(
    path: &std::path::Path,
    w: u32,
    h: u32,
    data: Vec<u8>,
) -> Result<(), String> {
    if let Some(dir) = path.parent()
        && !dir.as_os_str().is_empty()
    {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let image = Image::new(
        bevy::render::render_resource::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        data,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        bevy_simple_effects::compat::RenderAssetUsages::default(),
    );
    image
        .try_into_dynamic()
        .map_err(|e| format!("{}: {e:?}", path.display()))?
        .to_rgba8()
        .save(path)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// `simple_effects_editor bake …`: the exit code.
pub fn main(args: Vec<String>) -> i32 {
    match BakeSpec::parse(&args) {
        Ok(None) => {
            println!("{HELP}");
            0
        }
        Ok(Some(spec)) => match run(&spec) {
            Ok((w, h)) => {
                let negative = spec.six_way.as_ref().map_or(String::new(), |p| {
                    format!(",\"negative\":{:?}", p.display().to_string())
                });
                println!(
                    "{{\"ok\":true,\"path\":{:?}{negative},\"size\":[{w},{h}],\"frames\":{},\"columns\":{},\"rows\":{}}}",
                    spec.out.display().to_string(),
                    spec.frames,
                    spec.columns,
                    spec.rows()
                );
                0
            }
            Err(e) => {
                eprintln!("simple_effects_editor bake: {e}");
                1
            }
        },
        Err(e) => {
            eprintln!("simple_effects_editor bake: {e}");
            2
        }
    }
}

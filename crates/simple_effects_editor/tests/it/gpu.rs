//! The editor drawn offscreen: the scene, its windows and a lit PBR view (spec
//! simple_effects.md SFX-030). Needs a GPU: runs with `FL_GPU_TESTS=1`, skips otherwise.

use simple_effects_editor::config::{EditorConfig, SceneView};
use simple_effects_editor::run;

fn gpu() -> bool {
    std::env::var_os("FL_GPU_TESTS").is_some()
}

/// The editor's last frame after `frames`, as RGBA8 rows of a 640 × 360 image.
fn shot(name: &str, config: EditorConfig) -> image_rows::Rows {
    let path = std::env::temp_dir().join(format!("se_editor_{}_{name}.png", std::process::id()));
    let exit = run(
        EditorConfig {
            offscreen: true,
            frames: Some(40),
            size: (640, 360),
            screenshot: Some(path.clone()),
            ..config
        },
        |_| {},
    );
    assert!(exit.is_success(), "{exit:?}");
    let rows = image_rows::read(&path);
    std::fs::remove_file(path).ok();
    rows
}

pub(crate) mod image_rows {
    use bevy::image::{CompressedImageFormats, Image, ImageSampler, ImageType};

    pub struct Rows {
        pub data: Vec<u8>,
        pub width: u32,
    }

    impl Rows {
        /// Pixels whose channels differ from `other`'s by more than 8 in some channel.
        pub fn differ(&self, other: &Rows) -> usize {
            self.data
                .chunks(4)
                .zip(other.data.chunks(4))
                .filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 8))
                .count()
        }

        /// Mean brightness of the box `x0..x1, y0..y1`.
        pub fn mean(&self, (x0, y0): (u32, u32), (x1, y1): (u32, u32)) -> f32 {
            let mut sum = 0u64;
            let mut n = 0u64;
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = ((y * self.width + x) * 4) as usize;
                    sum += u64::from(self.data[i])
                        + u64::from(self.data[i + 1])
                        + u64::from(self.data[i + 2]);
                    n += 3;
                }
            }
            sum as f32 / n as f32
        }
    }

    pub fn read(path: &std::path::Path) -> Rows {
        let bytes = std::fs::read(path).unwrap();
        let image = Image::from_buffer(
            &bytes,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::Default,
            bevy::asset::RenderAssetUsages::default(),
        )
        .unwrap();
        let image = image
            .convert(bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb)
            .unwrap_or(image);
        Rows {
            width: image.width(),
            data: image.data.unwrap(),
        }
    }
}

// spec: SFX-030
#[test]
fn the_editor_draws_its_windows_and_both_views() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let wire = shot("wire", EditorConfig::default());
    // The Effect window (egui's dark grey) over the top-left, not the clear colour.
    assert!(
        wire.mean((10, 40), (150, 120)) > 15.0,
        "the Effect window is drawn"
    );
    let bare = shot(
        "bare",
        EditorConfig {
            ui: false,
            ..EditorConfig::default()
        },
    );
    assert!(bare.mean((10, 40), (150, 120)) < wire.mean((10, 40), (150, 120)));
    // The lit floor is brighter than the wire view's dark background below the flame.
    let pbr = shot(
        "pbr",
        EditorConfig {
            ui: false,
            scene: SceneView::Pbr,
            ..EditorConfig::default()
        },
    );
    let below = ((0, 300), (640, 360));
    assert!(
        pbr.mean(below.0, below.1) > bare.mean(below.0, below.1) + 5.0,
        "the PBR floor is lit: {} vs {}",
        pbr.mean(below.0, below.1),
        bare.mean(below.0, below.1)
    );
}

/// The View window's overlays draw while on (SFX-100): the shape and field gizmos and the light
/// gizmos change the frame, which is otherwise the same (the manual clock and the seed).
// spec: SFX-100
#[test]
fn the_shape_and_light_gizmos_draw_while_on() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let config = |shape_debug, light_debug| EditorConfig {
        ui: false,
        effect: Some("vortex".into()),
        shape_debug,
        light_debug,
        ..EditorConfig::default()
    };
    let off = shot("gizmos_off", config(false, false));
    let again = shot("gizmos_off_again", config(false, false));
    assert_eq!(off.differ(&again), 0, "the frame is deterministic");
    let shapes = shot("gizmos_shapes", config(true, false));
    assert!(
        off.differ(&shapes) > 200,
        "the shape gizmos: {}",
        off.differ(&shapes)
    );
    let lights = shot("gizmos_lights", config(false, true));
    assert!(
        off.differ(&lights) > 50,
        "the light gizmos: {}",
        off.differ(&lights)
    );
}

/// The point-lit scene (SFX-196): its floor is lit, brightest on the light's side (`+X`, the
/// view's right), and it lights more than the empty wire view.
// spec: SFX-196
#[test]
fn the_point_lit_scene_is_lit_from_its_one_light() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let config = |scene| EditorConfig {
        ui: false,
        effect: Some("sparks".into()),
        scene,
        ..EditorConfig::default()
    };
    let bare = shot("point_bare", config(SceneView::Wire));
    let point = shot("point", config(SceneView::Point));
    let below = ((0, 300), (640, 360));
    assert!(
        point.mean(below.0, below.1) > bare.mean(below.0, below.1) + 5.0,
        "the floor is lit: {} vs {}",
        point.mean(below.0, below.1),
        bare.mean(below.0, below.1)
    );
    let (left, right) = (
        point.mean((0, 300), (200, 360)),
        point.mean((440, 300), (640, 360)),
    );
    assert!(right > left + 3.0, "lit from the right: {right} vs {left}");
}

/// A small texture set in a temporary folder: a red and green checker as base colour, a
/// bumpy height map and a one-channel EXR roughness (as texture sites ship them).
fn checker_set() -> std::path::PathBuf {
    use bevy::image::Image;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let dir = std::env::temp_dir().join(format!("se_editor_textures_{}", std::process::id()));
    let set = dir.join("checker");
    std::fs::create_dir_all(&set).unwrap();
    let n = 64u32;
    let png = |name: &str, f: &dyn Fn(u32, u32) -> [u8; 4]| {
        let data = (0..n)
            .flat_map(|y| (0..n).flat_map(move |x| f(x, y)))
            .collect::<Vec<u8>>();
        let image = Image::new(
            Extent3d {
                width: n,
                height: n,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::default(),
        );
        image
            .try_into_dynamic()
            .unwrap()
            .to_rgba8()
            .save(set.join(name))
            .unwrap();
    };
    png("checker_diff_1k.png", &|x, y| {
        if (x / 16 + y / 16) % 2 == 0 {
            [220, 30, 20, 255]
        } else {
            [20, 200, 40, 255]
        }
    });
    png("checker_disp_1k.png", &|x, y| {
        let v = (((x * 7 + y * 13) % 64) * 4) as u8;
        [v, v, v, 255]
    });
    {
        use exr::prelude::*;
        let values: Vec<f32> = (0..(n * n) as usize)
            .map(|i| 0.3 + 0.4 * ((i % 7) as f32 / 6.0))
            .collect();
        let channel = AnyChannel::new("Y", FlatSamples::F32(values));
        Image::from_channels(
            (n as usize, n as usize),
            AnyChannels::sort(SmallVec::from_vec(vec![channel])),
        )
        .write()
        .to_file(set.join("checker_rough_1k.exr"))
        .unwrap();
    }
    dir
}

/// The textured floor (SFX-207): chosen at the start, it replaces the point scene's flat
/// floor with the set's colours (the capture waits for it to load).
// spec: SFX-207
#[test]
fn the_point_scene_stands_on_the_chosen_texture_set() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let textures = checker_set();
    let config = |floor: Option<&str>| EditorConfig {
        ui: false,
        effect: Some("sparks".into()),
        scene: SceneView::Point,
        textures_dir: textures.clone(),
        floor: simple_effects_editor::config::FloorConfig {
            texture: floor.map(String::from),
            ..Default::default()
        },
        ..EditorConfig::default()
    };
    let flat = shot("floor_flat", config(None));
    let checker = shot("floor_checker", config(Some("checker")));
    std::fs::remove_dir_all(&textures).ok();
    // Coloured pixels in the floor's part of the view: red or green clearly ahead of the rest.
    let coloured = |r: &image_rows::Rows| {
        r.data
            .chunks(4)
            .skip((260 * r.width) as usize)
            .filter(|p| {
                let (r, g, b) = (p[0] as i32, p[1] as i32, p[2] as i32);
                r > g + 25 && r > b + 25 || g > r + 25 && g > b + 25
            })
            .count()
    };
    let (a, b) = (coloured(&flat), coloured(&checker));
    let floor_pixels = (100 * 640) as usize;
    assert!(a < floor_pixels / 50, "the flat floor is grey: {a}");
    assert!(
        b > floor_pixels / 4,
        "the checker floor is red and green: {b}"
    );
}

/// Per frame of an offscreen `smoke_trail` run (its smoke reacting to obstacles) with `body`:
/// the body's place, and how many obstacles the effect's instance was given.
fn body_run(
    body: simple_effects_editor::config::BodyConfig,
    frames: u32,
) -> Vec<(bevy::math::Vec3, usize)> {
    use bevy::prelude::*;
    use bevy_simple_effects::EffectState;
    use simple_effects_editor::body::TestBody;
    use std::sync::{Arc, Mutex};
    let seen: Arc<Mutex<Vec<(Vec3, usize)>>> = Arc::default();
    let out = seen.clone();
    let path = std::env::temp_dir().join(format!("se_editor_{}_body.png", std::process::id()));
    let exit = run(
        EditorConfig {
            offscreen: true,
            frames: Some(frames),
            size: (320, 180),
            screenshot: Some(path.clone()),
            ui: false,
            effect: Some("smoke_trail".into()),
            set: vec![("smoke.obstacles".into(), 1.0)],
            scene: SceneView::Point,
            body,
            ..EditorConfig::default()
        },
        move |app| {
            app.add_systems(
                Last,
                move |bodies: Query<&GlobalTransform, With<TestBody>>,
                      effects: Query<&EffectState>| {
                    if let Ok(at) = bodies.single() {
                        let given = effects
                            .iter()
                            .map(|s| s.0.obstacles().len())
                            .max()
                            .unwrap_or(0);
                        out.lock().unwrap().push((at.translation(), given));
                    }
                },
            );
        },
    );
    assert!(exit.is_success(), "{exit:?}");
    std::fs::remove_file(path).ok();
    seen.lock().unwrap().clone()
}

// spec: SFX-216, SFX-217, SFX-280
#[test]
fn the_test_body_moves_through_the_effect_as_its_obstacle() {
    use simple_effects_editor::config::{BodyConfig, BodyMode, PHYSICS};
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // Sweeping at 3 units/s for a second: across the effect, given to it while near.
    let seen = body_run(
        BodyConfig {
            mode: BodyMode::Sweep,
            speed: 3.0,
            size: 0.4,
        },
        60,
    );
    assert!(seen.len() > 40, "{} frames with a body", seen.len());
    let xs: Vec<f32> = seen.iter().map(|(p, _)| p.x).collect();
    let (lo, hi) = xs
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
    assert!(lo < -2.0 && hi > 0.4, "it travels: {lo}..{hi}");
    // SFX-280: half a unit over the effect's origin, which stands its preview height above
    // the point scene's floor.
    let origin = bevy_simple_effects::effects::smoke_trail::def().preview_height;
    assert_eq!(origin, 1.2);
    let over = origin + simple_effects_editor::model::body::HEIGHT;
    assert!(
        seen.iter().all(|(p, _)| (p.y - over).abs() < 1e-4),
        "{seen:?}"
    );
    assert!(
        seen.iter().any(|(_, n)| *n == 1),
        "the effect is given the body"
    );
    // Dropped (with Avian): it falls.
    if PHYSICS {
        let seen = body_run(
            BodyConfig {
                mode: BodyMode::Drop,
                speed: 1.5,
                size: 0.3,
            },
            40,
        );
        let first = seen.first().unwrap().0.y;
        let low = seen.iter().map(|(p, _)| p.y).fold(f32::MAX, f32::min);
        assert!(
            first > 2.5 && low < first - 1.0,
            "it falls: from {first} to {low}"
        );
    }
}

// spec: SFX-220, SFX-221
// With the `avian` feature (the editor's default): particle bodies are the adapter's
// `bodies` module, which only that feature builds. CI also checks the editor without it.
#[cfg(feature = "avian")]
#[test]
fn the_sweeping_body_knocks_dust_motes_one_by_one() {
    use bevy::prelude::*;
    use bevy_simple_effects::EffectState;
    use bevy_simple_effects::bodies::ParticleBody;
    use simple_effects_editor::body::BodyFloor;
    use simple_effects_editor::config::{BodyConfig, BodyMode, PHYSICS};
    use std::sync::{Arc, Mutex};
    if !gpu() || !PHYSICS {
        eprintln!("skipped: set FL_GPU_TESTS=1 (and build with the avian feature)");
        return;
    }
    // Per frame: the motes' live count, their bodies, the floors and the fastest mote.
    type Seen = (usize, usize, usize, f32);
    // Bodies on in both runs, the ball sweeping or not (the floor is in both).
    let run_with = |mode: BodyMode| -> Vec<Seen> {
        let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
        let out = seen.clone();
        let path = std::env::temp_dir().join(format!(
            "se_editor_{}_motes_{}.png",
            std::process::id(),
            mode.name()
        ));
        let exit = run(
            EditorConfig {
                offscreen: true,
                frames: Some(120),
                size: (320, 180),
                screenshot: Some(path.clone()),
                ui: false,
                effect: Some("dust_motes".into()),
                set: vec![("motes.bodies".into(), 1.0)],
                scene: SceneView::Point,
                body: BodyConfig {
                    mode,
                    speed: 3.0,
                    size: 0.5,
                },
                ..EditorConfig::default()
            },
            move |app| {
                app.add_systems(
                    Last,
                    move |effects: Query<&EffectState>,
                          made: Query<&ParticleBody>,
                          floors: Query<&BodyFloor>| {
                        let Some(s) = effects.iter().next() else {
                            return;
                        };
                        let fastest =
                            s.0.pool(0)
                                .velocity
                                .iter()
                                .map(|v| v.length())
                                .fold(0.0, f32::max);
                        out.lock().unwrap().push((
                            s.0.live_of(0),
                            made.iter().count(),
                            floors.iter().count(),
                            fastest,
                        ));
                    },
                );
            },
        );
        assert!(exit.is_success(), "{exit:?}");
        std::fs::remove_file(path).ok();
        seen.lock().unwrap().clone()
    };
    let free = run_with(BodyMode::Off);
    let knocked = run_with(BodyMode::Sweep);
    // Without the ball the motes drift slowly (what the floor does to them included).
    let drift = free.iter().map(|s| s.3).fold(0.0, f32::max);
    // One body per live mote once the frame's bodies are made, one floor.
    for run in [&free, &knocked] {
        assert!(run.iter().skip(2).all(|(n, b, _, _)| n == b), "{run:?}");
        assert!(run.iter().skip(2).all(|(_, _, f, _)| *f == 1));
    }
    assert!(knocked.iter().any(|(n, _, _, _)| *n > 20), "motes live");
    // The ball at 3 units/s knocks some faster than any drifts.
    let hit = knocked.iter().map(|s| s.3).fold(0.0, f32::max);
    assert!(hit > (2.0 * drift).max(1.0), "knocked {hit}, drift {drift}");
}

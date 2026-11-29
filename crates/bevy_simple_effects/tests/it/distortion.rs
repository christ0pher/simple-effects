//! Distortion drawn (spec docs/spec.md SFX-243..SFX-245): the look's material and pipeline, and
//! offscreen images of a pattern read through one distortion particle. The images need a GPU:
//! they run with `FL_GPU_TESTS=1` (`just test-gpu`) and skip otherwise;
//! `SIMPLE_EFFECTS_SHOTS=DIR` saves them.

use bevy::asset::RenderAssetUsages;
use bevy::camera::Hdr;
use bevy::core_pipeline::prepass::DepthPrepass;
use bevy::prelude::*;
use bevy::render::render_resource::{
    BlendFactor, BlendState, ColorTargetState, ColorWrites, CompareFunction, DepthStencilState,
    Extent3d, FragmentState, MultisampleState, RenderPipelineDescriptor, TextureDimension,
    TextureFormat, TextureUsages,
};
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::compat::distortion::{OFFSET_FORMAT, offset_pipeline};
use bevy_simple_effects::compat::offscreen::{self, RenderTarget, Screenshot, ScreenshotCaptured};
use bevy_simple_effects::simple_effects::distortion::{
    distortion_offset, distortion_read, distortion_step, distortion_uv,
};
use bevy_simple_effects::simple_effects::glam::{self, Vec4};
use bevy_simple_effects::simple_effects::{
    Blend, Burst, Control, ControlKind, ControlTarget, EffectDef, EmitterDef, Facing, ParticleMesh,
    Resolution, Shape, look,
};
use bevy_simple_effects::{
    DistortionMaterial, EffectControls, EffectRegistry, EffectState, EmitterDraw, LookUniform,
    ParticleEffect, ParticleMaterial, SimpleEffectsApp, SimpleEffectsPlugin, looks,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Shot = (Vec<u8>, u32, u32);

fn gpu() -> bool {
    std::env::var_os("FL_GPU_TESTS").is_some()
}

/// The lens of the image tests: strength 0.3, all of it a radial push in a wide ring half way
/// out, no wobble.
const LENS: [f32; 7] = [0.3, 1.0, 0.5, 0.3, 0.0, 3.0, 1.0];

/// One still particle of the look `distortion` at the origin, 2 units wide (half size 1), with
/// the numbers `v` and the alpha `alpha`.
fn lens(v: [f32; 7], alpha: f32) -> EmitterDef {
    let mut e = EmitterDef::new("lens")
        .shape(Shape::Point)
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count: 1,
            ..Default::default()
        })
        .capacity(4)
        .lifetime(100.0, 0.0)
        .speed(0.0, 0.0)
        .size(2.0)
        .color(Vec4::new(1.0, 1.0, 1.0, alpha))
        .appearance("distortion", Facing::Camera);
    for (p, value) in look::DISTORTION.params.iter().zip(v) {
        e.appearance.params.insert(p.name.into(), value);
    }
    e
}

// spec: SFX-243
#[test]
fn the_looks_pipeline_writes_offsets_and_adds_whatever_the_blend() {
    let mut descriptor = RenderPipelineDescriptor {
        fragment: Some(FragmentState {
            targets: vec![Some(ColorTargetState {
                format: TextureFormat::Rgba8UnormSrgb,
                blend: Some(BlendState::ALPHA_BLENDING),
                write_mask: ColorWrites::COLOR,
            })],
            ..default()
        }),
        depth_stencil: Some(DepthStencilState {
            format: TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(CompareFunction::GreaterEqual),
            stencil: default(),
            bias: default(),
        }),
        multisample: MultisampleState {
            count: 4,
            ..default()
        },
        ..default()
    };
    let depth = descriptor.depth_stencil.clone();
    offset_pipeline(&mut descriptor);
    assert_eq!(OFFSET_FORMAT, TextureFormat::Rgba16Float);
    let target = descriptor.fragment.as_ref().unwrap().targets[0]
        .clone()
        .unwrap();
    assert_eq!(target.format, OFFSET_FORMAT);
    assert_eq!(target.write_mask, ColorWrites::ALL);
    let blend = target.blend.unwrap();
    for c in [blend.color, blend.alpha] {
        assert_eq!(
            (c.src_factor, c.dst_factor),
            (BlendFactor::One, BlendFactor::One)
        );
    }
    // The camera's depth test and sample count stay.
    assert_eq!(descriptor.depth_stencil, depth);
    assert_eq!(descriptor.multisample.count, 4);
    // A pipeline without a fragment stage is left alone.
    let mut none = RenderPipelineDescriptor::default();
    offset_pipeline(&mut none);
    assert!(none.fragment.is_none());
}

// spec: SFX-243
#[test]
fn a_camera_runs_the_pass_only_if_its_frame_is_copied_filtered_and_its_samples_drawn() {
    use bevy::render::render_resource::{
        TextureFormatFeatureFlags as Flags, TextureFormatFeatures,
    };
    use bevy::render::settings::WgpuFeatures;
    use bevy_simple_effects::compat::distortion::supported;
    // What WebGPU guarantees of each format (a device without further features).
    let of = |format: TextureFormat, features| format.guaranteed_format_features(features);
    let none = WgpuFeatures::empty();
    let (srgb, hdr) = (
        of(TextureFormat::Rgba8UnormSrgb, none),
        of(TextureFormat::Rgba16Float, none),
    );
    let offsets = of(OFFSET_FORMAT, none);
    // A camera's usual main texture (Bevy's default `CameraMainTextureUsages`).
    let usual = bevy::camera::CameraMainTextureUsages::default().0;
    assert!(usual.contains(TextureUsages::COPY_SRC));
    for frame in [srgb, hdr] {
        for samples in [1, 4] {
            assert!(supported(frame, usual, offsets, samples));
            // A main texture that cannot be copied.
            let no_copy = usual - TextureUsages::COPY_SRC;
            assert!(!supported(frame, no_copy, offsets, samples));
        }
        // More samples than the offsets' format is sure to have; with them, it runs.
        for (samples, flag) in [(2, Flags::MULTISAMPLE_X2), (8, Flags::MULTISAMPLE_X8)] {
            assert!(!supported(frame, usual, offsets, samples));
            let more = TextureFormatFeatures {
                flags: offsets.flags | flag,
                ..offsets
            };
            assert!(supported(frame, usual, more, samples));
        }
        // Offsets that cannot be resolved: only without MSAA.
        let unresolved = TextureFormatFeatures {
            flags: offsets.flags - Flags::MULTISAMPLE_RESOLVE,
            ..offsets
        };
        assert!(supported(frame, usual, unresolved, 1));
        assert!(!supported(frame, usual, unresolved, 4));
    }
    // A frame of 32-bit floats is read with a linear filter only with the device's feature.
    let floats = |features| of(TextureFormat::Rgba32Float, features);
    assert!(!supported(floats(none), usual, offsets, 1));
    assert!(supported(
        floats(WgpuFeatures::FLOAT32_FILTERABLE),
        usual,
        offsets,
        1
    ));
}

// spec: SFX-243, SFX-244
#[test]
fn the_look_is_registered_and_its_numbers_fill_the_uniform() {
    let mut app = App::new();
    app.add_plugins(SimpleEffectsPlugin::headless());
    assert!(
        app.world()
            .resource::<EffectRegistry>()
            .has_material("distortion")
    );
    // The definition's numbers, the defaults for the rest, in the catalogue's order.
    let mut e = EmitterDef::new("haze").appearance("distortion", Facing::Camera);
    e.appearance.params.insert("strength".into(), 0.04);
    e.appearance.params.insert("noise".into(), 1.0);
    let u = LookUniform::new(11, &look::DISTORTION, &e);
    assert_eq!((u.look, u.channel), (11, looks::NO_CHANNEL));
    assert_eq!(u.a, Vec4::new(0.04, 1.0, 0.6, 0.25));
    assert_eq!(u.b, Vec4::new(1.0, 3.0, 1.0, 0.0));
}

/// What [`scene`] varies.
#[derive(Clone, Copy)]
struct Scene {
    /// The distortion emitter's numbers and alpha; none: no effect at all.
    lens: Option<([f32; 7], f32)>,
    msaa: Msaa,
    hdr: bool,
    /// The camera draws only into the target's right half.
    right_half: bool,
    /// A red box stands in front of the lens' left part.
    front_box: bool,
    /// A half-resolution smoke (drawn by the low-resolution pass: a depth prepass, no MSAA)
    /// hangs between the pattern and the lens.
    smoke: bool,
    /// The lens itself asks for half resolution.
    lens_half: bool,
    /// The camera has a depth prepass (the smoke's camera has one anyway).
    prepass: bool,
    /// The lens' `soft` distance (SFX-124; it fades with a depth prepass).
    lens_soft: f32,
    /// The lens lies in a plane tilted back from the camera (`Facing::Axis`, normal [`TILT`]).
    lens_tilt: bool,
    /// Bloom on the camera (with `hdr`).
    bloom: bool,
    /// The lens' quad is turned by this angle about the view (the particle's rotation).
    lens_rotation: f32,
    /// The camera's main texture cannot be copied (`CameraMainTextureUsages` without
    /// `COPY_SRC`).
    no_copy: bool,
}

impl Default for Scene {
    fn default() -> Self {
        Scene {
            lens: None,
            msaa: Msaa::Off,
            hdr: false,
            right_half: false,
            front_box: false,
            smoke: false,
            lens_half: false,
            prepass: false,
            lens_soft: 0.0,
            lens_tilt: false,
            bloom: false,
            lens_rotation: 0.0,
            no_copy: false,
        }
    }
}

/// A wall (24 × 18, unlit) with a smooth pattern, red waves across and green waves down,
/// eight of each, at `at` (its face along `at`'s +Z).
fn spawn_wall(app: &mut App, at: Transform) {
    let mut data = Vec::with_capacity(256 * 256 * 4);
    for j in 0..256 {
        for i in 0..256 {
            let wave = |k: i32| {
                let phase = std::f32::consts::TAU * 8.0 * k as f32 / 256.0;
                (128.0 + 100.0 * phase.sin()) as u8
            };
            data.extend_from_slice(&[wave(i), wave(j), 64, 255]);
        }
    }
    let pattern = app
        .world_mut()
        .resource_mut::<Assets<Image>>()
        .add(Image::new(
            Extent3d {
                width: 256,
                height: 256,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        ));
    let wall = app
        .world_mut()
        .resource_mut::<Assets<Mesh>>()
        .add(Rectangle::new(24.0, 18.0));
    let material = app
        .world_mut()
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial {
            base_color_texture: Some(pattern),
            unlit: true,
            ..default()
        });
    app.world_mut()
        .spawn((Mesh3d(wall), MeshMaterial3d(material), at));
}

/// The camera of [`scene`]: 6 units in front of the origin, looking at it.
const CAMERA_Z: f32 = 6.0;

/// A wall with a smooth pattern (red waves across, green waves down) two units behind the
/// origin, seen from the front in 320 × 240, and what `scene` adds; the image after 12 frames.
fn scene(scene: Scene, name: &str) -> Shot {
    scene_seed(scene, name).0
}

/// [`scene`], and the lens particle's seed and age in the image (0 without a lens).
fn scene_seed(scene: Scene, name: &str) -> (Shot, u32, f32) {
    let mut app = App::new();
    app.add_plugins((offscreen::plugins(), SimpleEffectsPlugin::default()))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(ClearColor(Color::BLACK));
    let target = {
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        offscreen::target_image(&mut images, 320, 240)
    };
    let mut camera = app.world_mut().spawn((
        Camera3d::default(),
        RenderTarget::Image(target.clone().into()),
        Transform::from_xyz(0.0, 0.0, CAMERA_Z).looking_at(Vec3::ZERO, Vec3::Y),
        scene.msaa,
    ));
    if scene.hdr {
        camera.insert(Hdr);
    }
    if scene.smoke || scene.prepass {
        camera.insert(DepthPrepass);
    }
    if scene.bloom {
        camera.insert(bevy::post_process::bloom::Bloom::default());
    }
    if scene.no_copy {
        camera.insert(bevy::camera::CameraMainTextureUsages(
            TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
        ));
    }
    if scene.right_half {
        camera.insert(Camera {
            viewport: Some(bevy::camera::Viewport {
                physical_position: UVec2::new(160, 0),
                physical_size: UVec2::new(160, 240),
                // Not the whole depth range: the pass draws with the camera's own.
                depth: 0.5..1.0,
            }),
            ..default()
        });
    }
    spawn_wall(&mut app, Transform::from_xyz(0.0, 0.0, -2.0));
    if scene.front_box {
        let mesh = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Cuboid::new(0.8, 6.0, 0.1));
        let material = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.0, 0.0),
                unlit: true,
                ..default()
            });
        app.world_mut().spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::from_xyz(-0.5, 0.0, 2.0),
        ));
    }
    if scene.smoke {
        let mut smoke = EmitterDef::new("smoke")
            .shape(Shape::sphere(1.5, false))
            .rate(0.0)
            .burst(Burst {
                time: 0.0,
                count: 120,
                ..Default::default()
            })
            .capacity(128)
            .lifetime(100.0, 0.0)
            .speed(0.0, 0.0)
            .size(0.9)
            .color(Vec4::new(0.9, 0.9, 1.0, 0.35));
        smoke.appearance.blend = Blend::Alpha;
        smoke.appearance.resolution = Resolution::Half;
        app.register_effect(EffectDef::new("smoke_test").emitter(smoke));
        app.world_mut().spawn((
            ParticleEffect::named("smoke_test").with_seed(4),
            Transform::from_xyz(0.0, 0.0, -1.0),
        ));
    }
    let mut fx = None;
    if let Some((v, alpha)) = scene.lens {
        let mut lens = lens(v, alpha);
        if scene.lens_half {
            lens.appearance.resolution = Resolution::Half;
        }
        if scene.lens_tilt {
            lens.appearance.facing = Facing::Axis {
                normal: TILT,
                local: false,
            };
        }
        lens.appearance.soft = scene.lens_soft;
        lens.rotation = (scene.lens_rotation, scene.lens_rotation);
        app.register_effect(EffectDef::new("lens_test").emitter(lens));
        fx = Some(
            app.world_mut()
                .spawn((
                    ParticleEffect::named("lens_test").with_seed(1),
                    Transform::IDENTITY,
                ))
                .id(),
        );
    }
    offscreen::finish(&mut app);
    for _ in 0..12 {
        offscreen::pump(&mut app).unwrap();
    }
    // Time stands still from here on: whichever of the next frames is captured, the particle
    // is as old as it is now.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    offscreen::pump(&mut app).unwrap();
    // The one particle's age and seed: the second and the last number of its fourth vec4.
    let read = |app: &App| {
        fx.map_or((0, 0.0), |fx| {
            let batch = &app.world().get::<EffectState>(fx).unwrap().0.batches()[0];
            assert_eq!(batch.count, 1);
            (batch.data[15].to_bits(), batch.data[13])
        })
    };
    let (seed, age) = read(&app);
    let shot = capture(&mut app, target, name);
    assert_eq!(read(&app), (seed, age), "the particle aged while captured");
    (shot, seed, age)
}

/// The normal of the tilted lens' plane: leaning back from the camera.
const TILT: glam::Vec3 = glam::Vec3::new(0.0, 0.6, 0.8);

/// What [`predicted`] knows of a lens: its numbers, its particle's seed, its `soft` distance
/// and whether it lies in the plane of normal [`TILT`] (else it faces the camera).
#[derive(Clone, Copy)]
struct Probe {
    v: [f32; 7],
    seed: u32,
    soft: f32,
    tilt: bool,
    /// The particle's age (its wobble drifts with it), alpha and rotation.
    age: f32,
    alpha: f32,
    rotation: f32,
}

/// A camera-facing lens of the numbers `v` without a wobble (any seed) and without `soft`.
fn probe(v: [f32; 7]) -> Probe {
    Probe {
        v,
        seed: 1,
        soft: 0.0,
        tilt: false,
        age: 0.0,
        alpha: 1.0,
        rotation: 0.0,
    }
}

/// The next frame of `target`; with `SIMPLE_EFFECTS_SHOTS=DIR` also saved as DIR/NAME.png.
fn capture(app: &mut App, target: Handle<Image>, name: &str) -> Shot {
    let shot: Arc<Mutex<Option<Shot>>> = Arc::default();
    let out = shot.clone();
    let mut capture = app.world_mut().spawn(Screenshot::image(target));
    capture.observe(move |captured: On<ScreenshotCaptured>| {
        let image = &captured.image;
        let data = image.data.clone().unwrap_or_default();
        *out.lock().unwrap() = Some((data, image.width(), image.height()));
    });
    if let Some(dir) = std::env::var_os("SIMPLE_EFFECTS_SHOTS") {
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        capture.observe(offscreen::save_to_disk(path));
    }
    for _ in 0..10 {
        offscreen::pump(app).unwrap();
        if shot.lock().unwrap().is_some() {
            break;
        }
    }
    let got = shot.lock().unwrap().take();
    got.expect("no screenshot captured")
}

/// The camera's viewport in the 320 × 240 image: its left edge and width.
fn viewport(right_half: bool) -> (u32, u32) {
    if right_half { (160, 160) } else { (0, 320) }
}

/// What the core says about the image's pixel `(x, y)` behind the lens `p`: its place on the
/// lens' quad (`q`, in half sizes) and where it reads the frame, in pixels of the image.
fn predicted(x: u32, y: u32, p: Probe, right_half: bool) -> ([f32; 2], [f32; 2]) {
    use bevy_simple_effects::simple_effects::{axis_basis, soft_fade};
    let (x0, vw) = viewport(right_half);
    let (vw, vh) = (vw as f32, 240.0);
    // Bevy's default perspective: 45° upright, the viewport's aspect.
    let fov = std::f32::consts::FRAC_PI_4;
    let eye = glam::Vec3::new(0.0, 0.0, CAMERA_Z);
    let clip_from_world =
        glam::camera::rh::proj::directx::perspective_infinite_reverse(fov, vw / vh, 0.1)
            * glam::Mat4::from_translation(-eye);
    let uv = [(x - x0) as f32 + 0.5, y as f32 + 0.5];
    let uv = [uv[0] / vw, uv[1] / vh];
    // The pixel's ray and where it meets the lens' plane (through the origin); the quad is 2
    // wide, so the point along its right and up is `q`.
    let t = (fov * 0.5).tan();
    let ray = glam::Vec3::new(
        (2.0 * uv[0] - 1.0) * t * vw / vh,
        (1.0 - 2.0 * uv[1]) * t,
        -1.0,
    );
    let (normal, (right, up)) = if p.tilt {
        (TILT.normalize(), axis_basis(TILT))
    } else {
        (glam::Vec3::Z, (glam::Vec3::X, glam::Vec3::Y))
    };
    // The quad's axes turned by the particle's rotation, as the vertex stage turns them.
    let (sin, cos) = p.rotation.sin_cos();
    let (right, up) = (right * cos + up * sin, up * cos - right * sin);
    let point = eye - ray * (eye.dot(normal) / ray.dot(normal));
    let q = [point.dot(right), point.dot(up)];
    let o = distortion_offset(q, p.age, p.seed, p.alpha, p.v);
    let there = point + glam::Vec3::from(distortion_step(right.to_array(), up.to_array(), 1.0, o));
    let clip = |w: glam::Vec3| (clip_from_world * w.extend(1.0)).to_array();
    let offset = distortion_uv(clip(point), clip(there));
    // SFX-124: the wall stands 2 behind the origin along the camera's view.
    let fade = soft_fade(2.0 + point.z, p.soft);
    let read = distortion_read(
        uv,
        [offset[0] * fade, offset[1] * fade],
        [1.0 / vw, 1.0 / vh],
    );
    (q, [x0 as f32 + read[0] * vw, read[1] * vh])
}

/// `image` read at `at` (in pixels, a pixel's centre at its index + ½) with a linear filter.
fn sample(image: &[u8], w: u32, h: u32, at: [f32; 2]) -> [f32; 3] {
    let (fx, fy) = (at[0] - 0.5, at[1] - 0.5);
    let (x0, y0) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - x0, fy - y0);
    let texel = |dx: i32, dy: i32| {
        let x = (x0 as i32 + dx).clamp(0, w as i32 - 1) as usize;
        let y = (y0 as i32 + dy).clamp(0, h as i32 - 1) as usize;
        let i = (y * w as usize + x) * 4;
        [image[i] as f32, image[i + 1] as f32, image[i + 2] as f32]
    };
    let (a, b, c, d) = (texel(0, 0), texel(1, 0), texel(0, 1), texel(1, 1));
    std::array::from_fn(|k| {
        let top = a[k] + (b[k] - a[k]) * tx;
        let bottom = c[k] + (d[k] - c[k]) * tx;
        top + (bottom - top) * ty
    })
}

/// How `with` (the lens `v` in the scene) compares with `without` (the same scene without it):
/// the largest difference (0..255) between a pixel well inside the lens and the image without
/// it read where the core says, the mean difference there between the two images themselves,
/// and the number of pixels outside the lens' circle that differ at all.
fn compare(without: &Shot, with: &Shot, p: Probe, right_half: bool) -> (f32, f32, usize) {
    let (a, w, h) = (&without.0, without.1, without.2);
    let b = &with.0;
    assert_eq!((w, h, with.1, with.2), (320, 240, 320, 240));
    let (x0, vw) = viewport(right_half);
    let (mut worst, mut moved, mut inside, mut outside) = (0.0f32, 0.0f32, 0u32, 0usize);
    // One pixel on the lens' plane, in half sizes.
    let pixel = 2.0 * (std::f32::consts::FRAC_PI_8).tan() * CAMERA_Z / 240.0;
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let same = a[i..i + 3] == b[i..i + 3];
            if x < x0 || x >= x0 + vw {
                outside += usize::from(!same);
                continue;
            }
            let (q, read) = predicted(x, y, p, right_half);
            let r = (q[0] * q[0] + q[1] * q[1]).sqrt();
            // A tilted quad's pixels are longer on its plane.
            if r >= 1.0 + if p.tilt { 4.0 } else { 2.0 } * pixel {
                outside += usize::from(!same);
            } else if r <= 0.93 {
                let want = sample(a, w, h, read);
                for k in 0..3 {
                    worst = worst.max((b[i + k] as f32 - want[k]).abs());
                    moved += (b[i + k] as f32 - a[i + k] as f32).abs();
                }
                inside += 1;
            }
        }
    }
    assert!(inside > 2000, "{inside}");
    (worst, moved / (inside as f32 * 3.0), outside)
}

// spec: SFX-243
#[test]
fn a_pattern_behind_a_lens_is_read_where_the_core_says_and_untouched_outside() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    for (msaa, tag) in [(Msaa::Off, "off"), (Msaa::Sample4, "msaa")] {
        let base = Scene {
            msaa,
            ..Scene::default()
        };
        let without = scene(base, &format!("distortion_{tag}_without"));
        let with = scene(
            Scene {
                lens: Some((LENS, 1.0)),
                ..base
            },
            &format!("distortion_{tag}_with"),
        );
        let (worst, moved, outside) = compare(&without, &with, probe(LENS), false);
        eprintln!("{tag}: worst {worst:.2}, moved {moved:.2}, outside {outside}");
        // Inside: the picture has moved (far from the undistorted one) to where the core says.
        // (Half a pixel off, or the nearest pixel read, would be about 3 off on this pattern.)
        assert!(worst <= 1.5, "{tag}: worst {worst:.2}");
        assert!(moved > 6.0, "{tag}: moved {moved:.2}");
        // Outside the lens' circle: bit for bit the image without it.
        assert_eq!(outside, 0, "{tag}");
        // No strength, or no alpha: the whole image bit for bit.
        let mut flat = LENS;
        flat[0] = 0.0;
        for (lens, what) in [((flat, 1.0), "strength"), ((LENS, 0.0), "alpha")] {
            let none = scene(
                Scene {
                    lens: Some(lens),
                    ..base
                },
                &format!("distortion_{tag}_no_{what}"),
            );
            assert!(none == without, "{tag}: no {what}");
        }
    }
}

// spec: SFX-241, SFX-242, SFX-243
#[test]
fn a_wobbling_a_soft_a_tilted_and_a_far_reaching_lens_are_read_where_the_core_says() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // Half a radial push and a wobble that does not drift.
    const WOBBLE: [f32; 7] = [0.3, 0.5, 0.5, 0.3, 0.6, 2.0, 0.0];
    // The same, drifting 15 of the noise's units a second: after the scene's fifth of a second
    // the wobble is another one altogether (and another again by the particle's lifetime).
    const DRIFT: [f32; 7] = [0.3, 0.5, 0.5, 0.3, 0.6, 2.0, 15.0];
    // Far beyond a quarter of the view: the read is cut, and stopped at the viewport's edge.
    const FAR: [f32; 7] = [2.0, 1.0, 0.5, 0.3, 0.0, 3.0, 1.0];
    let cases = [
        ("wobble", Scene::default(), WOBBLE, 1.0, 3.0),
        ("drift", Scene::default(), DRIFT, 1.0, 3.0),
        // Half the alpha: half of every offset.
        ("half_alpha", Scene::default(), LENS, 0.5, 3.0),
        // The quad turned: the wobble turns with it.
        (
            "turned",
            Scene {
                lens_rotation: 0.7,
                ..Scene::default()
            },
            DRIFT,
            1.0,
            3.0,
        ),
        // `soft` 4 with the wall 2 behind: half of every offset (SFX-124).
        (
            "soft",
            Scene {
                prepass: true,
                lens_soft: 4.0,
                ..Scene::default()
            },
            LENS,
            1.0,
            3.0,
        ),
        // Lying in a plane leaning back: the offsets foreshortened as the plane is.
        (
            "tilt",
            Scene {
                lens_tilt: true,
                ..Scene::default()
            },
            LENS,
            1.0,
            4.0,
        ),
        (
            "far",
            Scene {
                right_half: true,
                ..Scene::default()
            },
            FAR,
            1.0,
            6.0,
        ),
    ];
    for (tag, base, v, alpha, moved_at_least) in cases {
        let without = scene(base, &format!("distortion_{tag}_without"));
        let (with, seed, age) = scene_seed(
            Scene {
                lens: Some((v, alpha)),
                ..base
            },
            &format!("distortion_{tag}_with"),
        );
        let p = Probe {
            v,
            seed,
            soft: base.lens_soft,
            tilt: base.lens_tilt,
            age,
            alpha,
            rotation: base.lens_rotation,
        };
        let (worst, moved, outside) = compare(&without, &with, p, base.right_half);
        eprintln!("{tag}: worst {worst:.2}, moved {moved:.2}, outside {outside}");
        assert!(worst <= 1.5, "{tag}: worst {worst:.2}");
        assert!(moved > moved_at_least, "{tag}: moved {moved:.2}");
        assert_eq!(outside, 0, "{tag}");
        // What the case is about decides the picture: the core's reading without that one
        // thing (a lens not aged, of full alpha, not turned) is far from the image.
        let naive = match tag {
            "drift" => Some(Probe { age: 0.0, ..p }),
            "half_alpha" => Some(Probe { alpha: 1.0, ..p }),
            "turned" => Some(Probe { rotation: 0.0, ..p }),
            _ => None,
        };
        if let Some(naive) = naive {
            let (off, ..) = compare(&without, &with, naive, base.right_half);
            eprintln!("{tag}: without it, worst {off:.2}");
            assert!(off > 8.0, "{tag}: {off:.2}");
        }
    }
}

// spec: SFX-243
#[test]
fn a_camera_whose_frame_cannot_be_copied_draws_without_the_look() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // The main texture without `COPY_SRC`: the pass cannot run there. The frame is drawn all
    // the same, the lens leaving nothing (its items never reach the camera's colour target).
    for (msaa, tag) in [(Msaa::Off, "off"), (Msaa::Sample4, "msaa")] {
        let base = Scene {
            msaa,
            no_copy: true,
            ..Scene::default()
        };
        let without = scene(base, &format!("distortion_no_copy_{tag}_without"));
        let with = scene(
            Scene {
                lens: Some((LENS, 1.0)),
                ..base
            },
            &format!("distortion_no_copy_{tag}_with"),
        );
        assert!(with == without, "{tag}");
        // (The camera draws: the wall's pattern is there.)
        let copying = scene(
            Scene {
                msaa,
                ..Scene::default()
            },
            &format!("distortion_no_copy_{tag}_plain"),
        );
        assert!(without == copying, "{tag}");
    }
}

// spec: SFX-243
#[test]
fn a_box_in_front_of_a_lens_keeps_its_pixels() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // The camera's own depth hides the lens, with and without a depth prepass.
    for (msaa, prepass, tag) in [
        (Msaa::Off, false, "off"),
        (Msaa::Sample4, false, "msaa"),
        (Msaa::Off, true, "prepass"),
        (Msaa::Sample4, true, "msaa_prepass"),
    ] {
        let base = Scene {
            msaa,
            prepass,
            front_box: true,
            ..Scene::default()
        };
        let (a, w, h) = scene(base, &format!("distortion_box_{tag}_without"));
        let (b, ..) = scene(
            Scene {
                lens: Some((LENS, 1.0)),
                ..base
            },
            &format!("distortion_box_{tag}_with"),
        );
        // The box: the middle row's run of its colour around column 124 (where its middle is
        // drawn), two pixels in from its edges.
        let at = |x: u32| &a[((h / 2 * w + x) * 4) as usize..][..3];
        let boxy = |x: u32| (0..3).all(|k| at(x)[k].abs_diff(at(124)[k]) <= 3);
        assert!(at(124)[0] > 150 && at(124)[1] < 100 && at(124)[2] < 100);
        let left = (0..124).rev().find(|&x| !boxy(x)).unwrap() + 3;
        let right = (124..w).find(|&x| !boxy(x)).unwrap() - 3;
        // It stands in front of the lens' left part (the lens spans columns 112..208).
        assert!(left < 112 && right > 140 && right < 160, "{left}..{right}");
        let differing = |x0: u32, x1: u32| {
            let mut n = 0;
            for y in 0..h {
                for x in x0..=x1 {
                    let i = ((y * w + x) * 4) as usize;
                    n += usize::from(a[i..i + 3] != b[i..i + 3]);
                }
            }
            n
        };
        assert_eq!(differing(left, right), 0, "{tag}");
        // Beside it the lens still bends the pattern.
        assert!(differing(165, 205) > 1500, "{tag}: {}", differing(165, 205));
    }
}

// spec: SFX-243
#[test]
fn a_lens_bends_an_hdr_frame_a_viewport_and_a_low_resolution_layer() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let cases = [
        (
            "hdr",
            Scene {
                hdr: true,
                ..Scene::default()
            },
        ),
        (
            "hdr_msaa",
            Scene {
                hdr: true,
                msaa: Msaa::Sample4,
                ..Scene::default()
            },
        ),
        (
            "viewport",
            Scene {
                right_half: true,
                ..Scene::default()
            },
        ),
        (
            "low_res",
            Scene {
                smoke: true,
                ..Scene::default()
            },
        ),
    ];
    for (tag, base) in cases {
        let without = scene(base, &format!("distortion_{tag}_without"));
        let with = scene(
            Scene {
                lens: Some((LENS, 1.0)),
                ..base
            },
            &format!("distortion_{tag}_with"),
        );
        let (worst, moved, outside) = compare(&without, &with, probe(LENS), base.right_half);
        eprintln!("{tag}: worst {worst:.2}, moved {moved:.2}, outside {outside}");
        // An HDR frame is tone mapped after the read (the prediction reads the mapped image).
        let most = if base.hdr { 2.5 } else { 1.5 };
        assert!(worst <= most, "{tag}: worst {worst:.2}");
        assert!(moved > 6.0, "{tag}: moved {moved:.2}");
        assert_eq!(outside, 0, "{tag}");
    }
    // Bloom comes after the pass: it spreads the bent picture's light, so with it the image
    // changes outside the lens' circle too (after bloom, the pass would leave it as it was).
    let base = Scene {
        hdr: true,
        bloom: true,
        ..Scene::default()
    };
    let without = scene(base, "distortion_bloom_without");
    let with = scene(
        Scene {
            lens: Some((LENS, 1.0)),
            ..base
        },
        "distortion_bloom_with",
    );
    let (_, moved, outside) = compare(&without, &with, probe(LENS), false);
    eprintln!("bloom: moved {moved:.2}, outside {outside}");
    assert!(moved > 6.0, "bloom: moved {moved:.2}");
    assert!(outside > 200, "bloom: {outside} pixels outside changed");
    // The smoke of the low-resolution case is drawn by that pass (its image is not the plain
    // scene's), and the lens read it with the pattern: `compare` held against the smoky image.
    let plain = scene(Scene::default(), "distortion_plain");
    let smoky = scene(
        Scene {
            smoke: true,
            ..Scene::default()
        },
        "distortion_low_res_without",
    );
    assert!(plain != smoky);
    // A lens that asks for half resolution is drawn by the distortion pass all the same, at
    // full size: bit for bit the image of the lens that does not, on a camera whose
    // low-resolution pass runs (the smoke's).
    let lens_scene = |lens_half: bool, name: &str| {
        scene(
            Scene {
                smoke: true,
                lens: Some((LENS, 1.0)),
                lens_half,
                ..Scene::default()
            },
            name,
        )
    };
    let full = lens_scene(false, "distortion_low_res_with");
    let half = lens_scene(true, "distortion_low_res_half_lens");
    assert!(full == half);
    assert!(full != smoky);
}

// spec: SFX-243, SFX-244
#[test]
fn a_distortion_draw_has_the_looks_material_from_the_baked_definition() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // A control on the strength, off its default.
    let mut control = Control::slider("heat", "Heat", (0.0, 2.0), 1.0)
        .target(ControlTarget::multiply("lens.look.strength"));
    if let ControlKind::Slider { value, .. } = &mut control.kind {
        *value = 0.5;
    }
    let e = lens(LENS, 1.0);
    let mut app = App::new();
    app.add_plugins((offscreen::plugins(), SimpleEffectsPlugin::default()));
    app.register_effect(EffectDef::new("baked_lens").emitter(e).control(control));
    offscreen::finish(&mut app);
    app.world_mut()
        .spawn((ParticleEffect::named("baked_lens"), Transform::IDENTITY));
    for _ in 0..3 {
        offscreen::pump(&mut app).unwrap();
    }
    let world = app.world_mut();
    let handle = world
        .query_filtered::<&MeshMaterial3d<ParticleMaterial<DistortionMaterial>>, With<EmitterDraw>>(
        )
        .single(world)
        .expect("the lens' draw has the distortion material")
        .0
        .clone();
    let material = world
        .resource::<Assets<ParticleMaterial<DistortionMaterial>>>()
        .get(&handle)
        .unwrap();
    assert_eq!(material.extension.look.a, Vec4::new(0.15, 1.0, 0.5, 0.3));
    assert_eq!(material.extension.look.b, Vec4::new(0.0, 3.0, 1.0, 0.0));
    // A mesh emitter of the look draws its meshes (SFX-195), not this material.
    let mut meshes = lens(LENS, 1.0);
    meshes.appearance.mesh = Some(ParticleMesh::default());
    app.register_effect(EffectDef::new("mesh_lens").emitter(meshes));
    app.world_mut()
        .spawn((ParticleEffect::named("mesh_lens"), Transform::IDENTITY));
    for _ in 0..3 {
        offscreen::pump(&mut app).unwrap();
    }
    let world = app.world_mut();
    let (mut distorting, mut mesh_draws) = (0, 0);
    for (distortion, mesh) in world
        .query_filtered::<(
            Has<MeshMaterial3d<ParticleMaterial<DistortionMaterial>>>,
            Has<MeshMaterial3d<bevy_simple_effects::mesh_particles::MeshParticleMaterial>>,
        ), With<EmitterDraw>>()
        .iter(world)
    {
        distorting += usize::from(distortion);
        mesh_draws += usize::from(mesh);
    }
    assert_eq!((distorting, mesh_draws), (1, 1));
}

/// A shipped preset's definition, from its file.
fn shipped(name: &str) -> EffectDef {
    let path =
        std::path::Path::new(bevy_simple_effects::effects::DIR).join(format!("{name}.effect.ron"));
    bevy_simple_effects::simple_effects::io::from_ron(&std::fs::read_to_string(path).unwrap())
        .unwrap()
}

/// `def` at the origin with its slider `control` at a value (if any), seen from `eye` looking
/// at `target` with the patterned wall three units behind the target; the image after
/// `frames` frames.
fn preset_shot(
    def: EffectDef,
    control: Option<(&str, f32)>,
    (eye, target): (Vec3, Vec3),
    frames: u32,
    name: &str,
) -> Shot {
    let mut app = App::new();
    app.add_plugins((offscreen::plugins(), SimpleEffectsPlugin::default()))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(ClearColor(Color::BLACK));
    let image = {
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        offscreen::target_image(&mut images, 320, 240)
    };
    app.world_mut().spawn((
        Camera3d::default(),
        RenderTarget::Image(image.clone().into()),
        Transform::from_translation(eye).looking_at(target, Vec3::Y),
        Msaa::Off,
    ));
    let away = (target - eye).normalize();
    spawn_wall(
        &mut app,
        Transform::from_translation(target + away * 3.0).looking_to(away, Vec3::Y),
    );
    let effect = def.name.clone();
    app.register_effect(def);
    let mut entity = app.world_mut().spawn((
        ParticleEffect::named(effect).with_seed(5),
        Transform::IDENTITY,
    ));
    if let Some((control, value)) = control {
        entity.insert(EffectControls::new().slider(control, value));
    }
    offscreen::finish(&mut app);
    for _ in 0..frames {
        offscreen::pump(&mut app).unwrap();
    }
    capture(&mut app, image, name)
}

// spec: SFX-245
#[test]
fn a_presets_distortion_bends_the_wall_behind_it_and_its_control_at_zero_draws_as_without_it() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // Each preset, the control of its distortion emitter, a camera and a moment at which the
    // emitter has particles.
    let cases = [
        (
            "explosion",
            "distortion",
            (Vec3::new(0.0, 2.0, 12.0), Vec3::new(0.0, 1.5, 0.0)),
            10,
        ),
        (
            "thruster_flame",
            "haze",
            (Vec3::new(7.0, 0.5, -2.5), Vec3::new(0.0, 0.0, -2.5)),
            40,
        ),
        (
            "campfire",
            "haze",
            (Vec3::new(0.0, 1.5, 6.0), Vec3::new(0.0, 1.2, 0.0)),
            60,
        ),
    ];
    for (preset, control, camera, frames) in cases {
        let def = shipped(preset);
        // The effect without its last emitter (the distortion) and that emitter's control.
        let mut without = def.clone();
        let emitter = without.emitters.pop().unwrap();
        assert_eq!(emitter.appearance.look, "distortion", "{preset}");
        without.controls.retain(|c| c.name != control);
        for c in &mut without.controls {
            c.targets
                .retain(|t| !t.path.starts_with(&format!("{}.", emitter.name)));
        }
        let shot = |def: EffectDef, value: Option<f32>, tag: &str| {
            preset_shot(
                def,
                value.map(|v| (control, v)),
                camera,
                frames,
                &format!("distortion_{preset}_{tag}"),
            )
        };
        let plain = shot(without, None, "without");
        let off = shot(def.clone(), Some(0.0), "off");
        let on = shot(def.clone(), None, "on");
        let strong = shot(def, Some(2.0), "strong");
        // Turned off: bit for bit the effect without the emitter.
        assert!(off == plain, "{preset}: the control at 0");
        // On, the wall behind is bent, and more with the control up; subtly (a small share of
        // the image, by a little).
        let changed = |a: &Shot, b: &Shot| {
            let (mut n, mut sum) = (0usize, 0u64);
            for (p, q) in a.0.as_chunks::<4>().0.iter().zip(b.0.as_chunks::<4>().0) {
                let d: u64 = (0..3).map(|k| p[k].abs_diff(q[k]) as u64).sum();
                n += usize::from(d > 0);
                sum += d;
            }
            (n, sum as f64 / (a.0.len() / 4 * 3) as f64)
        };
        let (n_on, mean_on) = changed(&plain, &on);
        let (n_strong, mean_strong) = changed(&plain, &strong);
        eprintln!(
            "{preset}: on {n_on} px, mean {mean_on:.3}; strong {n_strong} px, mean {mean_strong:.3}"
        );
        assert!(n_on > 300, "{preset}: {n_on} pixels bent");
        assert!(
            mean_strong > mean_on,
            "{preset}: {mean_on} then {mean_strong}"
        );
        assert!(mean_on < 4.0, "{preset}: {mean_on} is not subtle");
    }
}

// spec: SFX-243
#[test]
fn only_a_camera_that_sees_a_distortion_particle_gets_the_pass() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy::camera::visibility::RenderLayers;
    use bevy::render::RenderApp;
    use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
    use bevy_simple_effects::compat::distortion::{DistortionFrames, DistortionInUse};
    // Rendering on the main thread, so the render world can be read between frames.
    let mut app = App::new();
    app.add_plugins((
        offscreen::plugins().disable::<PipelinedRenderingPlugin>(),
        SimpleEffectsPlugin::default(),
    ))
    .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )));
    // Two cameras; only the first sees layer 1.
    for layers in [RenderLayers::from_layers(&[0, 1]), RenderLayers::layer(0)] {
        let target = {
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            offscreen::target_image(&mut images, 64, 64)
        };
        app.world_mut().spawn((
            Camera3d::default(),
            RenderTarget::Image(target.into()),
            Transform::from_xyz(0.0, 0.0, CAMERA_Z).looking_at(Vec3::ZERO, Vec3::Y),
            layers,
        ));
    }
    spawn_wall(&mut app, Transform::from_xyz(0.0, 0.0, -2.0));
    // A glowing effect of another look, on both cameras.
    app.register_effect(EffectDef::new("plain").emitter(EmitterDef::new("glow").rate(20.0)));
    app.register_effect(EffectDef::new("lens_test").emitter(lens(LENS, 1.0)));
    app.world_mut()
        .spawn((ParticleEffect::named("plain"), Transform::IDENTITY));
    offscreen::finish(&mut app);
    let state = |app: &App| {
        let world = app.sub_app(RenderApp).world();
        (
            world.resource::<DistortionInUse>().0,
            world.resource::<DistortionFrames>().0.len(),
        )
    };
    for _ in 0..6 {
        offscreen::pump(&mut app).unwrap();
    }
    // No distortion material: not in use, nothing made for either camera.
    assert_eq!(state(&app), (false, 0));
    // A lens on layer 1: the pass for the camera that sees it, none for the other.
    let fx = app
        .world_mut()
        .spawn((
            ParticleEffect::named("lens_test"),
            Transform::IDENTITY,
            RenderLayers::layer(1),
        ))
        .id();
    for _ in 0..6 {
        offscreen::pump(&mut app).unwrap();
    }
    assert_eq!(state(&app), (true, 1));
    // The effect gone: its material goes with it, and the pass.
    app.world_mut().entity_mut(fx).despawn();
    for _ in 0..6 {
        offscreen::pump(&mut app).unwrap();
    }
    assert_eq!(state(&app), (false, 0));
}

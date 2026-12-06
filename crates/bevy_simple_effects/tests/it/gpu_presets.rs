//! The test presets drawn offscreen (spec simple_effects.md SFX-058..SFX-061, SFX-082): each
//! draws something bright over black, each drawn from its file through the asset server is the
//! image drawn by name, and the laser's travelling light lights a floor. Needs a GPU: runs with
//! `FL_GPU_TESTS=1`, skips otherwise; `SIMPLE_EFFECTS_SHOTS=DIR` saves the images.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::compat::offscreen::{self, RenderTarget, Screenshot, ScreenshotCaptured};
use bevy_simple_effects::effects;
use bevy_simple_effects::simple_effects::glam::Vec4;
use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef, Facing, Shape, look};
use bevy_simple_effects::{
    EffectAsset, EffectFilesPlugin, EffectInputs, EmitterDraw, ParticleEffect, SimpleEffectsApp,
    SimpleEffectsPlugin,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Shot = (Vec<u8>, u32, u32);

fn gpu() -> bool {
    std::env::var_os("FL_GPU_TESTS").is_some()
}

/// `name` after `frames` frames from `camera`, at `effect`'s transform, as RGBA8 of 320 × 240;
/// with `floor` a grey floor under it and the particles hidden (only their light shows).
fn render(
    name: &str,
    effect: Transform,
    camera: Transform,
    frames: u32,
    floor: bool,
    shot: &str,
) -> Shot {
    render_from(name, false, effect, camera, frames, floor, shot)
}

/// As [`render`]; with `file` the effect is its file in the shipped directory, loaded through
/// the asset server (`effects://NAME.effect.ron`) before the first counted frame.
fn render_from(
    name: &str,
    file: bool,
    effect: Transform,
    camera: Transform,
    frames: u32,
    floor: bool,
    shot: &str,
) -> Shot {
    render_with(
        name,
        file,
        None,
        effect,
        Vec3::ZERO,
        camera,
        frames,
        floor,
        shot,
    )
}

/// As [`render_from`], with `extra` registered first (an effect of the test's own), the effect
/// moving at `velocity` (units/s).
#[allow(clippy::too_many_arguments)]
fn render_with(
    name: &str,
    file: bool,
    extra: Option<EffectDef>,
    effect: Transform,
    velocity: Vec3,
    camera: Transform,
    frames: u32,
    floor: bool,
    shot: &str,
) -> Shot {
    let mut app = App::new();
    if file {
        app.add_plugins(EffectFilesPlugin::new(effects::DIR));
    }
    app.add_plugins((offscreen::plugins(), SimpleEffectsPlugin::default()));
    if let Some(def) = extra {
        app.register_effect(def);
    }
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )))
    .insert_resource(ClearColor(Color::BLACK));
    let target = {
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        offscreen::target_image(&mut images, 320, 240)
    };
    app.world_mut().spawn((
        Camera3d::default(),
        RenderTarget::Image(target.clone().into()),
        camera,
    ));
    if floor {
        let mesh = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Plane3d::new(Vec3::Y, Vec2::splat(40.0)));
        let material = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color: Color::srgb(0.6, 0.6, 0.6),
                perceptual_roughness: 0.6,
                ..default()
            });
        app.world_mut().spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::from_xyz(0.0, -0.8, 0.0),
        ));
        app.add_systems(
            PostUpdate,
            |mut draws: Query<&mut Visibility, With<EmitterDraw>>| {
                for mut v in &mut draws {
                    *v = Visibility::Hidden;
                }
            },
        );
    }
    offscreen::finish(&mut app);
    let placed = if file {
        let handle: Handle<EffectAsset> = app
            .world()
            .resource::<AssetServer>()
            .load(format!("effects://{name}.effect.ron"));
        for _ in 0..600 {
            if app
                .world()
                .resource::<Assets<EffectAsset>>()
                .contains(&handle)
            {
                break;
            }
            offscreen::pump(&mut app).unwrap();
        }
        assert!(
            app.world()
                .resource::<Assets<EffectAsset>>()
                .contains(&handle),
            "{name}'s file loaded"
        );
        ParticleEffect::from_asset(handle)
    } else {
        // The same start as a file's: the effect's first update a full frame (the app's first
        // frame has no delta).
        offscreen::pump(&mut app).unwrap();
        ParticleEffect::named(name)
    };
    app.world_mut()
        .spawn((placed.with_seed(3), EffectInputs::intensity(1.0), effect));
    if velocity != Vec3::ZERO {
        app.add_systems(
            Update,
            move |time: Res<Time>, mut q: Query<&mut Transform, With<ParticleEffect>>| {
                for mut t in &mut q {
                    t.translation += velocity * time.delta_secs();
                }
            },
        );
    }
    for _ in 0..frames {
        offscreen::pump(&mut app).unwrap();
    }
    let got: Arc<Mutex<Option<Shot>>> = Arc::default();
    let out = got.clone();
    let mut capture = app.world_mut().spawn(Screenshot::image(target));
    capture.observe(move |captured: On<ScreenshotCaptured>| {
        let image = &captured.image;
        let data = image.data.clone().unwrap_or_default();
        *out.lock().unwrap() = Some((data, image.width(), image.height()));
    });
    if let Some(dir) = std::env::var_os("SIMPLE_EFFECTS_SHOTS") {
        let path = std::path::Path::new(&dir).join(format!("{shot}.png"));
        capture.observe(offscreen::save_to_disk(path));
    }
    for _ in 0..10 {
        offscreen::pump(&mut app).unwrap();
        if got.lock().unwrap().is_some() {
            break;
        }
    }
    let shot = got.lock().unwrap().take();
    shot.expect("no screenshot captured")
}

/// Pixels whose brightest channel is above `level`.
fn bright(pixels: &[u8], level: u8) -> usize {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0].max(p[1]).max(p[2]) > level)
        .count()
}

/// The side view the presets are drawn from: 8 units off, looking at the emitter's `-Z` side.
fn side() -> Transform {
    Transform::from_xyz(7.0, 1.0, -3.0).looking_at(Vec3::new(0.0, -0.3, -3.0), Vec3::Y)
}

/// The vortex seen along its axis (the effect's -Z, toward the camera at +Z).
fn front() -> Transform {
    Transform::from_xyz(0.0, 0.0, 7.0).looking_at(Vec3::ZERO, Vec3::Y)
}

/// The columns of the image with a pixel whose brightest channel is above `level`.
fn columns(pixels: &[u8], width: usize, level: u8) -> usize {
    (0..width)
        .filter(|x| {
            pixels
                .chunks(4)
                .skip(*x)
                .step_by(width)
                .any(|p| p[..3].iter().any(|c| *c > level))
        })
        .count()
}

// spec: SFX-099
#[test]
fn the_smoke_trail_is_left_along_a_moving_emitter_and_the_vortex_swirls() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let camera = Transform::from_xyz(0.0, 1.0, 12.0).looking_at(Vec3::ZERO, Vec3::Y);
    let start = Transform::from_xyz(-6.0, 0.0, 0.0).looking_to(Vec3::NEG_X, Vec3::Y);
    let (still, ..) = render_with(
        "smoke_trail",
        false,
        None,
        start,
        Vec3::ZERO,
        camera,
        90,
        false,
        "smoke_trail_still",
    );
    let (moving, w, _) = render_with(
        "smoke_trail",
        false,
        None,
        start,
        Vec3::new(8.0, 0.0, 0.0),
        camera,
        90,
        false,
        "smoke_trail_moving",
    );
    let (a, b) = (
        columns(&still, w as usize, 12),
        columns(&moving, w as usize, 12),
    );
    eprintln!("smoke_trail: {a} columns still, {b} moving");
    assert!(
        b > a * 2 && b > 120,
        "the trail stretches along the path: {a} vs {b}"
    );
    let (vortex, ..) = render(
        "vortex",
        Transform::IDENTITY,
        front(),
        180,
        false,
        "vortex_front",
    );
    assert!(bright(&vortex, 30) > 200, "the swirl draws");
}

// spec: SFX-058, SFX-059, SFX-060, SFX-061, SFX-099
#[test]
fn every_preset_draws_something_bright() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // (name, frames, the camera): the flash and the laser at a frame where a shot is up.
    let cases = [
        ("sparks", 50, side()),
        (
            "muzzle_flash",
            32,
            Transform::from_xyz(2.0, 0.5, 1.5).looking_at(Vec3::new(0.0, 0.0, -0.4), Vec3::Y),
        ),
        (
            "laser_beam",
            40,
            Transform::from_xyz(10.0, 2.0, -10.0).looking_at(Vec3::new(0.0, 0.0, -12.0), Vec3::Y),
        ),
        (
            "dust_motes",
            60,
            Transform::from_xyz(0.0, 0.5, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
        ),
        ("smoke_trail", 60, side()),
        ("vortex", 120, front()),
    ];
    for (name, frames, camera) in cases {
        let (pixels, w, h) = render(name, Transform::IDENTITY, camera, frames, false, name);
        assert_eq!((w, h), (320, 240));
        let n = bright(&pixels, 30);
        eprintln!("{name}: {n} pixels above 30");
        assert!(n > 20, "{name} draws something: {n}");
    }
}

// spec: SFX-082, SFX-127
#[test]
fn every_preset_drawn_from_its_file_is_the_preset() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let near = Transform::from_xyz(2.0, 0.5, 1.5).looking_at(Vec3::new(0.0, 0.0, -0.4), Vec3::Y);
    let cases = [
        ("thruster_flame", 40, side()),
        ("sparks", 50, side()),
        ("muzzle_flash", 32, near),
        (
            "laser_beam",
            40,
            Transform::from_xyz(10.0, 2.0, -10.0).looking_at(Vec3::new(0.0, 0.0, -12.0), Vec3::Y),
        ),
        (
            "dust_motes",
            60,
            Transform::from_xyz(0.0, 0.5, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
        ),
        ("smoke_trail", 60, side()),
        ("vortex", 120, front()),
    ];
    for (name, frames, camera) in cases {
        let id = Transform::IDENTITY;
        let shot = format!("{name}_from_file");
        let (from_file, ..) = render_from(name, true, id, camera, frames, false, &shot);
        let (by_name, ..) = render_from(name, false, id, camera, frames, false, name);
        let n = bright(&from_file, 30);
        eprintln!("{name} from its file: {n} pixels above 30");
        assert!(n > 20, "{name} draws something: {n}");
        assert!(from_file == by_name, "{name}: the file draws the preset");
    }
}

// spec: SFX-075, SFX-081, SFX-112, SFX-118, SFX-119, SFX-122, SFX-125
#[test]
fn every_built_in_look_draws() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    for l in look::LOOKS {
        // A stream across the view: velocity-stretched for the line looks.
        let facing = match l.name {
            "streak" | "beam" => Facing::Velocity { stretch: 0.12 },
            _ => Facing::Camera,
        };
        let mut e = EmitterDef::new("e")
            .shape(Shape::cone(0.15, 0.05))
            .rate(40.0)
            .capacity(128)
            .lifetime(1.0, 0.0)
            .speed(4.0, 0.1)
            .size(0.35)
            .color(Vec4::new(2.0, 1.2, 0.6, 1.0))
            .appearance(l.name, facing);
        if let Some((channel, _)) = l.channel {
            e = e.custom(channel, Vec4::new(1.0, 1.0, 0.0, 0.0));
        }
        let name = format!("look_{}", l.name);
        let def = EffectDef::new(name.clone()).emitter(e);
        let (pixels, ..) = render_with(
            &name,
            false,
            Some(def),
            Transform::IDENTITY,
            Vec3::ZERO,
            side(),
            60,
            false,
            &name,
        );
        let n = bright(&pixels, 30);
        eprintln!("{}: {n} pixels above 30", l.name);
        // SFX-243: the distortion look draws no colour of its own, so over black nothing shows
        // (`distortion.rs` bends a pattern with it).
        if l.name == look::DISTORTION.name {
            assert_eq!(n, 0, "the distortion look draws no colour");
            continue;
        }
        assert!(n > 20, "the {} look draws: {n}", l.name);
    }
}

// spec: SFX-060
#[test]
fn the_lasers_light_travels_over_the_floor() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // The bolts' lights alone on a floor seen from above: lit while it fires.
    let above =
        Transform::from_xyz(0.0, 14.0, -12.0).looking_at(Vec3::new(0.0, 0.0, -12.0), Vec3::NEG_Z);
    let (pixels, _, _) = render(
        "laser_beam",
        Transform::IDENTITY,
        above,
        40,
        true,
        "laser_light_on_floor",
    );
    // The floor is grey under the ambient light; the bolts' blue light tints it.
    let tinted = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[2] > p[0].saturating_add(20))
        .count();
    eprintln!("laser light: {tinted} blue-tinted floor pixels");
    assert!(tinted > 200, "the bolts light the floor: {tinted}");
}

// spec: SFX-079
#[test]
fn a_looks_material_is_made_from_the_baked_definition() {
    // A control on a look's number: the draw's material carries the controlled value (the
    // definition the instance runs), not the registered definition's.
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy_simple_effects::simple_effects::{Control, ControlKind, ControlTarget};
    use bevy_simple_effects::{LookMaterial, ParticleMaterial};
    let mut control = Control::slider("core", "Core", (0.0, 4.0), 1.0)
        .target(ControlTarget::multiply("e.look.core"));
    if let ControlKind::Slider { value, .. } = &mut control.kind {
        *value = 2.0;
    }
    let def = EffectDef::new("baked_star")
        .emitter(
            EmitterDef::new("e")
                .rate(10.0)
                .appearance("star", Facing::Camera),
        )
        .control(control);
    let core = look::STAR
        .params
        .iter()
        .position(|p| p.name == "core")
        .unwrap();
    let mut app = App::new();
    app.add_plugins((offscreen::plugins(), SimpleEffectsPlugin::default()));
    app.register_effect(def);
    offscreen::finish(&mut app);
    app.world_mut()
        .spawn((ParticleEffect::named("baked_star"), Transform::IDENTITY));
    for _ in 0..3 {
        offscreen::pump(&mut app).unwrap();
    }
    let world = app.world_mut();
    let handle = world
        .query_filtered::<&MeshMaterial3d<ParticleMaterial<LookMaterial>>, With<EmitterDraw>>()
        .single(world)
        .expect("the star's draw has a look material")
        .0
        .clone();
    let material = world
        .resource::<Assets<ParticleMaterial<LookMaterial>>>()
        .get(&handle)
        .unwrap();
    let default = look::STAR.params[core].default;
    assert_eq!(material.extension.look.a[core], default * 2.0);
}

/// A straight stream of small, sparse particles: as squares and as a ribbon.
fn stream(facing: Facing) -> EffectDef {
    EffectDef::new("stream").emitter(
        EmitterDef::new("e")
            .shape(Shape::cone(0.0, 0.0))
            .rate(6.0)
            .capacity(64)
            .lifetime(1.2, 0.0)
            .speed(4.0, 0.0)
            .size(0.12)
            .color(Vec4::new(2.0, 1.2, 0.6, 1.0))
            .appearance("soft_glow", facing),
    )
}

// spec: SFX-123
#[test]
fn a_ribbon_draws_one_band_through_its_particles() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let lit = |facing: Facing, shot: &str| {
        let (pixels, ..) = render_with(
            "stream",
            false,
            Some(stream(facing)),
            Transform::IDENTITY,
            Vec3::ZERO,
            side(),
            60,
            false,
            shot,
        );
        bright(&pixels, 30)
    };
    let dots = lit(Facing::Camera, "ribbon_dots");
    let band = lit(Facing::Ribbon { max_link: 0.0 }, "ribbon_band");
    // Particles 4/6 apart: squares leave gaps, the band fills them.
    let broken = lit(Facing::Ribbon { max_link: 0.1 }, "ribbon_broken");
    eprintln!("dots {dots}, band {band}, broken {broken}");
    assert!(band > 2 * dots, "the band fills the gaps: {band} vs {dots}");
    assert!(
        broken * 10 < band,
        "every link longer than 0.1 breaks it: {broken}"
    );
}

/// The sum of the red, green and blue of every pixel.
fn energy(pixels: &[u8]) -> u64 {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| p[0] as u64 + p[1] as u64 + p[2] as u64)
        .sum()
}

/// `def` (registered under its name) drawn from `camera` after 20 frames, as RGBA8 of 320 ×
/// 240, after `prepare` set up the app (given the camera entity).
fn render_custom(
    def: EffectDef,
    camera: Transform,
    prepare: impl FnOnce(&mut App, Entity),
    shot: &str,
) -> Vec<u8> {
    render_custom_at(def, camera, Transform::IDENTITY, prepare, shot)
}

/// [`render_custom`] with the effect placed at `effect`.
fn render_custom_at(
    def: EffectDef,
    camera: Transform,
    effect: Transform,
    prepare: impl FnOnce(&mut App, Entity),
    shot: &str,
) -> Vec<u8> {
    let name = def.name.clone();
    let mut app = App::new();
    app.add_plugins((offscreen::plugins(), SimpleEffectsPlugin::default()));
    app.register_effect(def);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1.0 / 60.0,
    )))
    .insert_resource(ClearColor(Color::BLACK));
    let target = {
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        offscreen::target_image(&mut images, 320, 240)
    };
    let cam = app
        .world_mut()
        .spawn((
            Camera3d::default(),
            RenderTarget::Image(target.clone().into()),
            camera,
        ))
        .id();
    prepare(&mut app, cam);
    offscreen::finish(&mut app);
    offscreen::pump(&mut app).unwrap();
    app.world_mut().spawn((
        ParticleEffect::named(name).with_seed(3),
        EffectInputs::intensity(1.0),
        effect,
    ));
    for _ in 0..20 {
        offscreen::pump(&mut app).unwrap();
    }
    let got: Arc<Mutex<Option<Vec<u8>>>> = Arc::default();
    let out = got.clone();
    let mut capture = app.world_mut().spawn(Screenshot::image(target));
    capture.observe(move |captured: On<ScreenshotCaptured>| {
        *out.lock().unwrap() = Some(captured.image.data.clone().unwrap_or_default());
    });
    if let Some(dir) = std::env::var_os("SIMPLE_EFFECTS_SHOTS") {
        capture.observe(offscreen::save_to_disk(
            std::path::Path::new(&dir).join(format!("{shot}.png")),
        ));
    }
    for _ in 0..10 {
        offscreen::pump(&mut app).unwrap();
        if got.lock().unwrap().is_some() {
            break;
        }
    }
    let pixels = got.lock().unwrap().take();
    pixels.expect("no screenshot captured")
}

/// One still particle of `size` and `color` with `appearance`'s look, living 100 s.
fn one_still(name: &str, size: f32, color: Vec4) -> EmitterDef {
    use bevy_simple_effects::simple_effects::Burst;
    let _ = name;
    EmitterDef::new("e")
        .shape(Shape::cone(0.0, 0.0))
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count: 1,
            ..Default::default()
        })
        .capacity(4)
        .lifetime(100.0, 0.0)
        .speed(0.0, 0.0)
        .size(size)
        .color(color)
}

/// One big still glow sunk halfway into a black floor, seen from 45° above (so the rays behind
/// its bright middle reach the floor soon): its `soft` and whether the camera has a depth
/// prepass.
fn sunk_glow(soft: f32, prepass: bool, shot: &str) -> Vec<u8> {
    let mut e = one_still("sunk", 2.0, Vec4::new(1.5, 1.0, 0.6, 1.0));
    e.appearance.soft = soft;
    render_custom(
        EffectDef::new("sunk").emitter(e),
        Transform::from_xyz(0.0, 2.5, 2.5).looking_at(Vec3::ZERO, Vec3::Y),
        |app, cam| {
            if prepass {
                app.world_mut()
                    .entity_mut(cam)
                    .insert(bevy::core_pipeline::prepass::DepthPrepass);
            }
            let mesh = app
                .world_mut()
                .resource_mut::<Assets<Mesh>>()
                .add(Plane3d::new(Vec3::Y, Vec2::splat(40.0)));
            let material = app
                .world_mut()
                .resource_mut::<Assets<StandardMaterial>>()
                .add(StandardMaterial {
                    base_color: Color::BLACK,
                    unlit: true,
                    ..default()
                });
            app.world_mut()
                .spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::IDENTITY));
        },
        shot,
    )
}

// spec: SFX-124
#[test]
fn a_soft_particle_fades_where_it_meets_the_floor() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let hard = energy(&sunk_glow(0.0, true, "soft_off"));
    let soft = energy(&sunk_glow(0.6, true, "soft_on"));
    let blind = energy(&sunk_glow(0.6, false, "soft_without_prepass"));
    eprintln!("hard {hard}, soft {soft}, without a prepass {blind}");
    assert!(hard > 0);
    // The part of the glow just above the floor fades.
    assert!(soft * 10 < hard * 9, "{soft} vs {hard}");
    // Without a depth prepass nothing fades.
    assert!(blind.abs_diff(hard) * 100 < hard, "{blind} vs {hard}");
}

/// A two-frame atlas, 64 × 32: the left frame red, the right green, both opaque.
fn red_green_atlas() -> Image {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let mut data = Vec::with_capacity(64 * 32 * 4);
    for _y in 0..32 {
        for x in 0..64 {
            data.extend_from_slice(if x < 32 {
                &[255, 0, 0, 255]
            } else {
                &[0, 255, 0, 255]
            });
        }
    }
    Image::new(
        Extent3d {
            width: 64,
            height: 32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        bevy_simple_effects::compat::RenderAssetUsages::default(),
    )
}

/// The sums of red and of green over every pixel.
fn red_green(pixels: &[u8]) -> (u64, u64) {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .fold((0, 0), |(r, g), p| (r + p[0] as u64, g + p[1] as u64))
}

// spec: SFX-125, SFX-126
#[test]
fn a_sprite_draws_its_flipbook_frame_from_the_texture() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // About 20 frames of a 100 s life: age_norm ≈ 1/300. Over one life: frame 0 (red); with
    // 225 cycles of the 2 frames: position ≈ 1.5, frame 1 (green).
    let draw = |cycles: f32, shot: &str| {
        let e = one_still("sprite", 1.5, Vec4::ONE)
            .appearance("sprite", Facing::Camera)
            .look_param("columns", 2.0)
            .look_param("cycles", cycles)
            .look_param("blend", 0.0)
            .texture("test://atlas");
        render_custom(
            EffectDef::new("sprite").emitter(e),
            Transform::from_xyz(0.0, 0.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
            |app, _| {
                let atlas = app
                    .world_mut()
                    .resource_mut::<Assets<Image>>()
                    .add(red_green_atlas());
                app.world_mut()
                    .resource_mut::<bevy_simple_effects::EffectTextures>()
                    .0
                    .insert("test://atlas".into(), atlas);
            },
            shot,
        )
    };
    let (r0, g0) = red_green(&draw(1.0, "sprite_frame0"));
    let (r1, g1) = red_green(&draw(225.0, "sprite_frame1"));
    eprintln!("frame 0: red {r0} green {g0}; frame 1: red {r1} green {g1}");
    assert!(r0 > 20 * g0.max(1), "the first frame is red");
    assert!(g1 > 20 * r1.max(1), "the second frame is green");
}

/// The sums of red, green and blue over every pixel.
fn rgb_sums(pixels: &[u8]) -> [u64; 3] {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .fold([0; 3], |[r, g, b], p| {
            [r + p[0] as u64, g + p[1] as u64, b + p[2] as u64]
        })
}

// spec: SFX-130
#[test]
fn a_lit_particle_takes_the_colour_of_the_light_beside_it() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let draw = |lit: f32, shot: &str| {
        let mut e = one_still("lit", 1.5, Vec4::new(1.0, 1.0, 1.0, 1.0));
        e.appearance.lit = lit;
        e.appearance.blend = bevy_simple_effects::simple_effects::Blend::Alpha;
        rgb_sums(&render_custom(
            EffectDef::new("lit").emitter(e),
            Transform::from_xyz(0.0, 0.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
            |app, _| {
                app.world_mut().spawn((
                    PointLight {
                        color: Color::srgb(1.0, 0.1, 0.1),
                        intensity: 2_000_000.0,
                        range: 20.0,
                        ..default()
                    },
                    Transform::from_xyz(1.5, 0.5, 1.0),
                ));
            },
            shot,
        ))
    };
    let unlit = draw(0.0, "lit_off");
    let lit = draw(1.0, "lit_on");
    eprintln!("unlit {unlit:?}, lit {lit:?}");
    // Unlit: white; lit by a red light: red well above green and blue.
    assert!(unlit[0].abs_diff(unlit[1]) * 20 < unlit[0], "{unlit:?}");
    assert!(lit[0] > 3 * lit[1] && lit[0] > 3 * lit[2], "{lit:?}");
}

/// The energy of the left and the right half of a 320-pixel-wide RGBA8 image.
fn halves(pixels: &[u8]) -> (u64, u64) {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .fold((0, 0), |(l, r), (i, p)| {
            let e = p[0] as u64 + p[1] as u64 + p[2] as u64;
            if i % 320 < 160 {
                (l + e, r)
            } else {
                (l, r + e)
            }
        })
}

// spec: SFX-131
#[test]
fn a_rounded_lit_particle_is_bright_on_the_side_of_its_light() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // A white particle with a light at its right, level with it.
    let draw = |rounded: f32, shot: &str| {
        let mut e = one_still("rounded", 1.5, Vec4::ONE);
        e.appearance.lit = 1.0;
        e.appearance.rounded = rounded;
        e.appearance.blend = bevy_simple_effects::simple_effects::Blend::Alpha;
        halves(&render_custom(
            EffectDef::new("rounded").emitter(e),
            Transform::from_xyz(0.0, 0.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
            |app, _| {
                app.world_mut().spawn((
                    PointLight {
                        intensity: 2_000_000.0,
                        range: 20.0,
                        ..default()
                    },
                    Transform::from_xyz(3.0, 0.0, 0.0),
                ));
            },
            shot,
        ))
    };
    let (fl, fr) = draw(0.0, "rounded_flat");
    let (rl, rr) = draw(1.0, "rounded_ball");
    eprintln!("flat: left {fl} right {fr}; rounded: left {rl} right {rr}");
    // As a ball its right side faces the light, its left side away; a flat sheet is lit about
    // the same across (the ambient light and the light's distance alone differ).
    assert!(rr > 2 * rl.max(1), "the lit side is the light's");
    assert!(
        rr * fl > 2 * fr * rl,
        "a ball's sides differ far more than a sheet's"
    );
}

/// An 8 × 8 image of one RGBA8 colour, its values as stored (`srgb` false: linear data).
fn solid(rgba: [u8; 4], srgb: bool) -> Image {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    Image::new(
        Extent3d {
            width: 8,
            height: 8,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rgba.repeat(64),
        if srgb {
            TextureFormat::Rgba8UnormSrgb
        } else {
            TextureFormat::Rgba8Unorm
        },
        bevy_simple_effects::compat::RenderAssetUsages::default(),
    )
}

/// A white `six_way` particle over lightmaps `pos` and `neg`, a white directional light shining
/// along `toward` (none: no light), its energy.
fn six_way_energy(pos: [u8; 4], neg: [u8; 4], toward: Option<Vec3>, shot: &str) -> u64 {
    let e = one_still("six", 1.5, Vec4::ONE)
        .appearance("six_way", Facing::Camera)
        .blend(bevy_simple_effects::simple_effects::Blend::Alpha)
        .texture("test://pos")
        .texture2("test://neg");
    energy(&render_custom(
        EffectDef::new("six").emitter(e),
        Transform::from_xyz(0.0, 0.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
        move |app, _| {
            app.insert_resource(GlobalAmbientLight::NONE);
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            let (p, n) = (images.add(solid(pos, false)), images.add(solid(neg, false)));
            let mut t = app
                .world_mut()
                .resource_mut::<bevy_simple_effects::EffectTextures>();
            t.0.insert("test://pos".into(), p);
            t.0.insert("test://neg".into(), n);
            if let Some(d) = toward {
                app.world_mut().spawn((
                    DirectionalLight {
                        illuminance: 10_000.0,
                        ..default()
                    },
                    Transform::default().looking_to(d, Vec3::Y),
                ));
            }
        },
        shot,
    ))
}

// spec: SFX-133
#[test]
fn a_six_way_particle_is_lit_from_the_side_its_map_says() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // The first map: lit from the right only (red), opaque; the second dark, no glow.
    let right_only = [255, 0, 0, 255];
    let dark = [0, 0, 0, 0];
    // Light from the right shines toward −X; from the left toward +X.
    let from_right = six_way_energy(right_only, dark, Some(-Vec3::X), "six_way_from_right");
    let from_left = six_way_energy(right_only, dark, Some(Vec3::X), "six_way_from_left");
    // Lit from the left only (the second map's red): the other way round.
    let left_only = [255, 0, 0, 0];
    let opaque = [0, 0, 0, 255];
    let l_right = six_way_energy(opaque, left_only, Some(-Vec3::X), "six_way_left_map_right");
    let l_left = six_way_energy(opaque, left_only, Some(Vec3::X), "six_way_left_map_left");
    // Back light (shining toward the camera) reads the first map's blue.
    let back = six_way_energy([0, 0, 255, 255], dark, Some(Vec3::Z), "six_way_back");
    let front = six_way_energy([0, 0, 255, 255], dark, Some(-Vec3::Z), "six_way_back_front");
    // The glow shines without any light.
    let glow = six_way_energy(opaque, [0, 0, 0, 255], None, "six_way_glow");
    let none = six_way_energy(opaque, dark, None, "six_way_none");
    eprintln!(
        "right map: {from_right} / {from_left}; left map: {l_right} / {l_left}; back map: \
         {back} / {front}; glow {glow}, none {none}"
    );
    assert!(
        from_right > 20 * from_left.max(1),
        "the right map lights from the right"
    );
    assert!(
        l_left > 20 * l_right.max(1),
        "the left map lights from the left"
    );
    assert!(back > 20 * front.max(1), "the back map lights from behind");
    assert!(glow > 1000 && none == 0, "the glow shines by itself");
}

/// How many pixels are lit at all.
fn lit_pixels(pixels: &[u8]) -> usize {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] as u32 + p[1] as u32 + p[2] as u32 > 30)
        .count()
}

// spec: SFX-142
#[test]
fn an_axis_quad_lies_in_its_plane() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy_simple_effects::simple_effects::glam::Vec3 as V;
    let draw = |facing: Facing, camera: Transform, turn: Quat, shot: &str| {
        let e = one_still("axis", 2.0, Vec4::ONE).appearance("soft_glow", facing);
        lit_pixels(&render_custom_at(
            EffectDef::new("axis").emitter(e),
            camera,
            Transform::from_rotation(turn),
            |_, _| {},
            shot,
        ))
    };
    let side = Transform::from_xyz(0.0, 0.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y);
    let above = Transform::from_xyz(0.0, 4.0, 0.0).looking_at(Vec3::ZERO, Vec3::NEG_Z);
    let floor = Facing::Axis {
        normal: V::Y,
        local: false,
    };
    let facing = draw(Facing::Camera, side, Quat::IDENTITY, "axis_camera");
    let edge_on = draw(floor, side, Quat::IDENTITY, "axis_edge_on");
    let from_above = draw(floor, above, Quat::IDENTITY, "axis_from_above");
    // Local: the effect turned a quarter about X stands the floor up, facing the camera.
    let quarter = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let local = Facing::Axis {
        normal: V::Y,
        local: true,
    };
    let stood_up = draw(local, side, quarter, "axis_local_turned");
    let world_turned = draw(floor, side, quarter, "axis_world_turned");
    eprintln!(
        "camera {facing}, edge on {edge_on}, from above {from_above}, local turned {stood_up}, \
         world turned {world_turned}"
    );
    assert!(edge_on * 20 < facing, "edge on, a line at most");
    assert!(
        from_above * 10 > facing * 8,
        "seen from above, as big as a camera-facing quad"
    );
    assert!(
        stood_up * 10 > facing * 8,
        "a local plane turns with the effect"
    );
    assert!(world_turned * 20 < facing, "a world plane does not");
}

// spec: SFX-143
#[test]
fn a_screen_sized_particle_keeps_its_pixels_at_any_distance() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let draw = |screen: bool, size: f32, distance: f32, shot: &str| {
        let mut e = one_still("px", size, Vec4::ONE);
        e.appearance.screen_size = screen;
        lit_pixels(&render_custom(
            EffectDef::new("px").emitter(e),
            Transform::from_xyz(0.0, 0.0, distance).looking_at(Vec3::ZERO, Vec3::Y),
            |_, _| {},
            shot,
        ))
    };
    let (near, far) = (
        draw(true, 60.0, 4.0, "px_near"),
        draw(true, 60.0, 16.0, "px_far"),
    );
    let (wnear, wfar) = (
        draw(false, 1.0, 4.0, "world_near"),
        draw(false, 1.0, 16.0, "world_far"),
    );
    eprintln!("pixels: screen {near} / {far}, world {wnear} / {wfar}");
    assert!(
        near > 300 && near.abs_diff(far) * 20 < near,
        "the same pixels"
    );
    assert!(wfar * 8 < wnear, "a world size shrinks with distance");
}

/// The sum of the pixels' RGB.
fn brightness(pixels: &[u8]) -> u64 {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| p[0] as u64 + p[1] as u64 + p[2] as u64)
        .sum()
}

// spec: SFX-145
#[test]
fn a_perp_quad_lies_across_its_velocity_and_fades_edge_on() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // One slow particle flying along the effect's -Z, seen from +Z: face on unturned.
    let draw = |fade: f32, turn: f32, shot: &str| {
        // Dim, so the brightness does not saturate.
        let e = one_still("perp", 2.0, Vec4::new(0.2, 0.2, 0.2, 1.0))
            .speed(0.01, 0.0)
            .appearance(
                "soft_glow",
                Facing::Perp {
                    viewing_angle_fade: fade,
                },
            );
        render_custom_at(
            EffectDef::new("perp").emitter(e),
            Transform::from_xyz(0.0, 0.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
            Transform::from_rotation(Quat::from_rotation_y(turn)),
            |_, _| {},
            shot,
        )
    };
    let face_on = draw(0.0, 0.0, "perp_face_on");
    let edge_on = draw(0.0, std::f32::consts::FRAC_PI_2, "perp_edge_on");
    let slanted = draw(0.0, 1.3, "perp_slanted");
    let faded = draw(0.5, 1.3, "perp_slanted_faded");
    let camera = lit_pixels(&render_custom(
        EffectDef::new("perp").emitter(one_still("perp", 2.0, Vec4::new(0.2, 0.2, 0.2, 1.0))),
        Transform::from_xyz(0.0, 0.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
        |_, _| {},
        "perp_camera",
    ));
    let (face, edge) = (lit_pixels(&face_on), lit_pixels(&edge_on));
    let (slant, fade) = (brightness(&slanted), brightness(&faded));
    eprintln!("camera {camera}, face on {face}, edge on {edge}, slanted {slant}, faded {fade}");
    assert!(
        face * 10 > camera * 8,
        "face on, as big as a camera-facing quad"
    );
    assert!(edge * 20 < face, "edge on, a line at most");
    // Its alpha times 0.29 (the tonemapper keeps less of the difference).
    assert!(fade * 10 < slant * 6, "the fade dims a slanted quad");
}

/// One still particle 2 wide at the origin of `alpha` seen from `distance` along +Z with
/// `near_fade`, `blend` and `look_name`: the pixels' summed brightness.
fn near_faded(
    near_fade: bevy_simple_effects::simple_effects::NearFade,
    alpha: f32,
    distance: f32,
    blend: bevy_simple_effects::simple_effects::Blend,
    look_name: &str,
    shot: &str,
) -> u64 {
    let mut e = one_still("near", 2.0, Vec4::new(0.3, 0.3, 0.3, alpha));
    e.appearance.near_fade = near_fade;
    e.appearance.blend = blend;
    e.appearance.look = look_name.into();
    brightness(&render_custom(
        EffectDef::new("near").emitter(e),
        Transform::from_xyz(0.0, 0.0, distance).looking_at(Vec3::ZERO, Vec3::Y),
        |_, _| {},
        shot,
    ))
}

// spec: SFX-152, SFX-153
#[test]
fn a_particle_fades_out_near_the_camera_in_its_own_sizes() {
    use bevy_simple_effects::simple_effects::{Blend, NearFade};
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // A particle 2 wide at depth 4: gone within 2 sizes (4), half at 1 + 1 sizes with a length
    // of 2, fully drawn from 1 + 1 sizes (4) on with a length of 1.
    for (blend, look_name) in [
        (Blend::Add, "soft_glow"),
        (Blend::Alpha, "soft_glow"),
        (Blend::Premultiplied, "star"),
    ] {
        let tag = format!("{blend:?}_{look_name}");
        let draw = |fade, alpha, name: &str| {
            near_faded(
                fade,
                alpha,
                4.0,
                blend,
                look_name,
                &format!("near_{name}_{tag}"),
            )
        };
        let off = draw(NearFade::default(), 1.0, "off");
        let gone = draw(NearFade::new(2.0, 1.0), 1.0, "gone");
        let half = draw(NearFade::new(1.0, 2.0), 1.0, "half");
        let half_alpha = draw(NearFade::default(), 0.5, "half_alpha");
        let far = draw(NearFade::new(1.0, 1.0), 1.0, "far");
        eprintln!("{tag}: off {off}, gone {gone}, half {half} ({half_alpha}), far {far}");
        assert!(off > 1000, "{tag}: drawn without a fade");
        assert_eq!(gone, 0, "{tag}: nothing within the start");
        assert!(
            half.abs_diff(half_alpha) * 200 < half_alpha,
            "{tag}: halfway, drawn as with half its alpha"
        );
        assert_eq!(far, off, "{tag}: fully drawn beyond the fade");
    }
}

/// One still `shape` particle 2 units across (its half side 1) facing a camera 3 units off,
/// with the look's numbers `v` and the channel's turn: the pixels it lights, and how many pixels
/// the core's coverage says are surely in (1 at every point within a pixel of the centre) or
/// surely out (0 alike) but are drawn otherwise.
/// Without a `turn` the emitter has no `shape` channel (turned by nothing); `flat` lays the quad
/// on the ground (`Axis`, `+Y`) and looks down on it from 3 units with the screen's up `-Z`, so
/// the quad's right and up (`+X`, `-Z`) are the screen's as for a camera-facing quad.
fn shape_drawn(
    v: [f32; 8],
    turn: Option<f32>,
    flat: bool,
    shot: &str,
) -> (usize, usize, usize, usize) {
    let facing = if flat {
        Facing::Axis {
            normal: Vec3::Y,
            local: true,
        }
    } else {
        Facing::Camera
    };
    let mut e = one_still("mark", 2.0, Vec4::new(1.0, 1.0, 1.0, 1.0)).appearance("shape", facing);
    if let Some(t) = turn {
        e = e.custom("shape", Vec4::new(t, 0.0, 0.0, 0.0));
    }
    let turn = turn.unwrap_or(0.0);
    for (p, x) in look::SHAPE.params.iter().zip(v) {
        e = e.look_param(p.name, x);
    }
    let camera = if flat {
        Transform::from_xyz(0.0, 3.0, 0.0).looking_at(Vec3::ZERO, Vec3::NEG_Z)
    } else {
        Transform::from_xyz(0.0, 0.0, 3.0).looking_at(Vec3::ZERO, Vec3::Y)
    };
    let pixels = render_custom(
        EffectDef::new(shot.to_string()).emitter(e),
        camera,
        |_, _| {},
        shot,
    );
    // The quad's point at a pixel: Bevy's default perspective (45° vertically) over 320 × 240.
    let half_h = 3.0 * (std::f32::consts::PI / 8.0).tan();
    let half_w = half_h * 320.0 / 240.0;
    let q = |x: f32, y: f32| {
        [
            (x / 320.0 * 2.0 - 1.0) * half_w,
            (1.0 - y / 240.0 * 2.0) * half_h,
        ]
    };
    let px = 2.0 * half_h / 240.0;
    let (mut lit, mut sure_in, mut wrong_in, mut wrong_out) = (0, 0, 0, 0);
    for y in 0..240 {
        for x in 0..320 {
            let p = &pixels[(y * 320 + x) * 4..][..3];
            let level = p[0].max(p[1]).max(p[2]);
            if level > 40 {
                lit += 1;
            }
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let covers: Vec<f32> = [-1.0, 0.0, 1.0]
                .iter()
                .flat_map(|dy| [-1.0, 0.0, 1.0].map(|dx| (dx, *dy)))
                .map(|(dx, dy)| look::shape_coverage(q(cx + dx, cy + dy), turn, px, v))
                .collect();
            if covers.iter().all(|c| *c >= 0.999) {
                sure_in += 1;
                if level < 100 {
                    wrong_in += 1;
                }
            } else if covers.iter().all(|c| *c <= 0.001) && level > 8 {
                wrong_out += 1;
            }
        }
    }
    (lit, sure_in, wrong_in, wrong_out)
}

// spec: SFX-267, SFX-269
#[test]
fn a_shape_draws_its_mark_where_the_core_says() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let defaults: [f32; 8] = look::values(&look::SHAPE, &Default::default())
        .try_into()
        .unwrap();
    let mut cases: Vec<(String, [f32; 8], Option<f32>, bool)> = look::SHAPE_KINDS
        .iter()
        .enumerate()
        .map(|(k, name)| {
            let mut v = defaults;
            v[0] = k as f32;
            (format!("shape_{name}"), v, Some(0.0), false)
        })
        .collect();
    let mut arrow = defaults;
    arrow[0] = 4.0;
    // A dashed ring turned by its channel, a hollow heart with a glow, an arrow without the
    // channel, and an arrow flat on the ground turned an eighth: seen from above it points up
    // and to the left (counter-clockwise; a mirrored frame would point it down and left).
    cases.extend([
        (
            "shape_dashed_turned".to_string(),
            [0.0, 0.75, 0.12, 10.0, 0.5, 0.02, 0.0, 0.0],
            Some(0.03),
            false,
        ),
        (
            "shape_heart_outline".to_string(),
            [1.0, 0.7, 0.15, 0.0, 0.5, 0.02, 0.5, 0.1],
            Some(0.0),
            false,
        ),
        ("shape_arrow_no_channel".to_string(), arrow, None, false),
        (
            "shape_arrow_flat_turned".to_string(),
            arrow,
            Some(0.125),
            true,
        ),
    ]);
    for (name, v, turn, flat) in cases {
        let (lit, sure_in, wrong_in, wrong_out) = shape_drawn(v, turn, flat, &name);
        eprintln!("{name}: {lit} lit, {sure_in} surely in, wrong {wrong_in} in, {wrong_out} out");
        assert!(sure_in > 300, "{name}: {sure_in}");
        assert_eq!((wrong_in, wrong_out), (0, 0), "{name}");
    }
}

//! The flame drawn offscreen (spec simple_effects.md SFX-019, SFX-020, SFX-022), its light
//! (SFX-027), its reflection probe (SFX-034), the uploads a sleeping draw skips (SFX-284) and a
//! warm-up's pipelines (SFX-290, SFX-291).
//! Needs a GPU:
//! runs with `FL_GPU_TESTS=1` (`just test-gpu`), skips otherwise.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::SimpleEffectsApp;
use bevy_simple_effects::compat::offscreen::{self, RenderTarget, Screenshot, ScreenshotCaptured};
use bevy_simple_effects::simple_effects;
use bevy_simple_effects::{
    EffectInputs, EffectLightSettings, EffectProbe, EffectReflectionProbe, ParticleEffect,
    SimpleEffectsPlugin, face_schedule,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A captured image: RGBA8 pixels, width, height.
type Shot = (Vec<u8>, u32, u32);

pub(crate) fn gpu() -> bool {
    std::env::var_os("FL_GPU_TESTS").is_some()
}

/// The flame at `intensity` after 60 frames, as RGBA8 pixels of a 320 × 240 image.
fn render(intensity: f32) -> (Vec<u8>, u32, u32) {
    render_with(intensity, |_| {})
}

/// The camera of [`render`]: from the side of the plume.
fn side_camera() -> Transform {
    Transform::from_xyz(7.0, 1.5, -2.5).looking_at(Vec3::new(0.0, 0.0, -2.5), Vec3::Y)
}

/// [`render`] with more of the scene from `setup`.
fn render_with(intensity: f32, setup: impl FnOnce(&mut App)) -> (Vec<u8>, u32, u32) {
    render_from(intensity, side_camera(), setup)
}

/// [`render_with`] from `camera`.
fn render_from(
    intensity: f32,
    camera: Transform,
    setup: impl FnOnce(&mut App),
) -> (Vec<u8>, u32, u32) {
    let (mut app, target) = offscreen_app(camera);
    app.world_mut().spawn((
        ParticleEffect::named("thruster_flame").with_seed(1),
        EffectInputs::intensity(intensity),
        Transform::IDENTITY,
    ));
    setup(&mut app);
    offscreen::finish(&mut app);
    for _ in 0..60 {
        offscreen::pump(&mut app).unwrap();
    }
    capture(&mut app, target, None)
}

/// An offscreen app with the effects at 60 frames a second over black, and a camera at
/// `camera` rendering into a 320 × 240 image (returned).
pub(crate) fn offscreen_app(camera: Transform) -> (App, Handle<Image>) {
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
    app.world_mut().spawn((
        Camera3d::default(),
        RenderTarget::Image(target.clone().into()),
        camera,
    ));
    (app, target)
}

/// The next frame of `target` (pumped until it is back); with `SIMPLE_EFFECTS_SHOTS=DIR` and a
/// `name` also saved as DIR/NAME.png.
pub(crate) fn capture(app: &mut App, target: Handle<Image>, name: Option<&str>) -> Shot {
    let shot: Arc<Mutex<Option<Shot>>> = Arc::default();
    let out = shot.clone();
    let mut capture = app.world_mut().spawn(Screenshot::image(target));
    capture.observe(move |captured: On<ScreenshotCaptured>| {
        let image = &captured.image;
        let data = image.data.clone().unwrap_or_default();
        *out.lock().unwrap() = Some((data, image.width(), image.height()));
    });
    if let (Some(dir), Some(name)) = (std::env::var_os("SIMPLE_EFFECTS_SHOTS"), name) {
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

/// Pixels whose brightest channel is above `level`.
pub(crate) fn bright(pixels: &[u8], level: u8) -> usize {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0].max(p[1]).max(p[2]) > level)
        .count()
}

// spec: SFX-019, SFX-020, SFX-022
#[test]
fn the_flame_draws_brighter_and_longer_at_full_throttle() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let (low, w, h) = render(0.3);
    let (full, _, _) = render(1.0);
    assert_eq!((w, h), (320, 240));
    let (low_n, full_n) = (bright(&low, 40), bright(&full, 40));
    assert!(low_n > 50, "the flame is drawn: {low_n}");
    assert!(
        full_n > low_n,
        "full throttle draws more: {full_n} vs {low_n}"
    );
    // The plume is hot: some pixels near white-blue.
    assert!(bright(&full, 200) > 10);
}

/// The flame over a grey floor lit by nothing else, its light on or off; the floor's pixels
/// away from the plume.
fn floor_lit(light: bool) -> u64 {
    let (pixels, w, h) = render_with(1.0, move |app| {
        app.insert_resource(GlobalAmbientLight::NONE);
        let mesh = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Plane3d::new(Vec3::Y, Vec2::splat(6.0)));
        let material = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color: Color::srgb(0.6, 0.6, 0.6),
                perceptual_roughness: 0.4,
                metallic: 0.0,
                ..default()
            });
        app.world_mut().spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::from_xyz(0.0, -0.6, -2.5),
        ));
        // The flame entity is spawned before `setup`; its settings set here.
        let fx = app
            .world_mut()
            .query_filtered::<Entity, With<ParticleEffect>>()
            .single(app.world())
            .unwrap();
        app.world_mut().entity_mut(fx).insert(EffectLightSettings {
            enabled: light,
            scale: 1.0,
        });
    });
    // The bottom quarter of the image: floor in front of the flame, not the plume.
    let rows = (h * 3 / 4)..h;
    let mut sum = 0u64;
    for y in rows {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            sum += u64::from(pixels[i]) + u64::from(pixels[i + 1]) + u64::from(pixels[i + 2]);
        }
    }
    sum
}

// spec: SFX-027
#[test]
fn the_flames_light_lights_the_floor() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let dark = floor_lit(false);
    let lit = floor_lit(true);
    assert!(
        lit > dark * 2 + 1000,
        "the light brightens the floor: {lit} vs {dark}"
    );
}

/// A mirror sphere at [`SPHERE`] (radius 0.7, chrome) in an app lit by nothing: no ambient.
fn spawn_mirror(app: &mut App) {
    app.insert_resource(GlobalAmbientLight::NONE);
    let mesh = app
        .world_mut()
        .resource_mut::<Assets<Mesh>>()
        .add(Sphere::new(0.7).mesh().uv(64, 32));
    let material = app
        .world_mut()
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial {
            base_color: Color::WHITE,
            metallic: 1.0,
            perceptual_roughness: 0.08,
            ..default()
        });
    app.world_mut().spawn((
        Mesh3d(mesh),
        MeshMaterial3d(material),
        Transform::from_translation(SPHERE),
    ));
}

/// The mirror sphere's centre: right of the flame, seen by [`mirror_camera`].
const SPHERE: Vec3 = Vec3::new(1.8, 0.0, -1.5);

/// The camera of the mirror scenes: behind the effect, looking along -Z.
fn mirror_camera() -> Transform {
    Transform::from_xyz(0.8, 0.0, 4.0).looking_to(Vec3::NEG_Z, Vec3::Y)
}

/// The probe's state after the run (the first one), copied out by a `Last` system.
fn record_probe(app: &mut App) -> Arc<Mutex<Option<EffectProbe>>> {
    let probe: Arc<Mutex<Option<EffectProbe>>> = Arc::default();
    let out = probe.clone();
    app.add_systems(Last, move |q: Query<&EffectProbe>| {
        if let Some(p) = q.iter().next() {
            *out.lock().unwrap() = Some(p.clone());
        }
    });
    probe
}

/// The flame streaming away from the camera (along -Z, left of the image) beside a mirror
/// sphere (right of it), lit by nothing: the flame's light off, no ambient, no environment.
/// With `probe` the flame has that reflection probe. Returns the image and the probe's state.
fn mirror(probe: Option<EffectReflectionProbe>) -> (Vec<u8>, u32, Option<EffectProbe>) {
    mirror_with(probe, |_| {})
}

/// [`mirror`] with more of the scene from `setup`.
fn mirror_with(
    probe: Option<EffectReflectionProbe>,
    setup: impl FnOnce(&mut App),
) -> (Vec<u8>, u32, Option<EffectProbe>) {
    let mut state = None;
    let (pixels, w, _) = render_from(1.0, mirror_camera(), |app| {
        spawn_mirror(app);
        setup(app);
        let fx = app
            .world_mut()
            .query_filtered::<Entity, With<ParticleEffect>>()
            .single(app.world())
            .unwrap();
        app.world_mut().entity_mut(fx).insert(EffectLightSettings {
            enabled: false,
            scale: 1.0,
        });
        if let Some(probe) = probe {
            // From the first frame: Bevy's environment-map plugin finishes after `setup`, and
            // a generated environment map may not exist before it does.
            app.add_systems(Startup, move |mut commands: Commands| {
                commands.entity(fx).insert(probe.clone());
            });
        }
        state = Some(record_probe(app));
    });
    let state = state.and_then(|s| s.lock().unwrap().clone());
    (pixels, w, state)
}

/// The mirror probe of the tests: 128 texels, a box of 10, every `n` frames.
fn mirror_probe(n: u32, refresh_on_burst: bool) -> EffectReflectionProbe {
    EffectReflectionProbe {
        resolution: 128,
        every_n_frames: n,
        refresh_on_burst,
        extent: Vec3::splat(10.0),
        ..default()
    }
}

/// The summed red and the summed brightness of columns `x0..x1` over every row.
fn red_and_sum(pixels: &[u8], w: u32, x0: u32, x1: u32) -> (u64, u64) {
    let rows = pixels.len() as u32 / 4 / w;
    let (mut red, mut sum) = (0u64, 0u64);
    for y in 0..rows {
        for x in x0..x1 {
            let i = ((y * w + x) * 4) as usize;
            red += u64::from(pixels[i]);
            sum += u64::from(pixels[i]) + u64::from(pixels[i + 1]) + u64::from(pixels[i + 2]);
        }
    }
    (red, sum)
}

/// The sums of the sphere's half facing the flame and of its far half: it spans about
/// x = 176..250 of the 320 columns.
fn sphere_halves(pixels: &[u8], w: u32) -> ((u64, u64), u64) {
    (
        red_and_sum(pixels, w, 176, 213),
        red_and_sum(pixels, w, 213, 250).1,
    )
}

// spec: SFX-034, SFX-101
#[test]
fn a_reflection_probe_makes_the_sphere_reflect_the_flame() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let (off, w, none) = mirror(None);
    assert!(none.is_none());
    let ((r_off_l, s_off_l), s_off_r) = sphere_halves(&off, w);
    // Every face every frame, and the faces in turns over 2 and 3 frames (the default), with
    // the flame's own start the only flash: each still reflects the flame.
    let mut facing = Vec::new();
    for n in [1u32, 2, 3] {
        let (on, _, state) = mirror(Some(mirror_probe(n, true)));
        let state = state.expect("the probe");
        let frames = state.frame;
        // Frame 0 and the flashes render all six; the turns render the rest, each face once in
        // every n frames.
        let turns: u64 = (1..frames)
            .map(|k| u64::from(face_schedule(k, n).count_ones()))
            .sum();
        // The flame's start: its first update (a zero step, no particle yet) and the next,
        // which gives its emitters their first particles.
        assert!(
            state.flash_renders <= 2,
            "{} flashes: only the flame's start",
            state.flash_renders
        );
        assert!(
            (6 + turns..=6 + turns + 6 * state.flash_renders).contains(&state.face_renders),
            "n {n}: {} face renders over {frames} frames",
            state.face_renders
        );
        assert_eq!(state.renders, frames, "n {n}: some face every frame");
        let ((r_on_l, s_on_l), s_on_r) = sphere_halves(&on, w);
        eprintln!(
            "n {n}: facing side sum {s_off_l}/{s_on_l} red {r_off_l}/{r_on_l}; far side \
             {s_off_r}/{s_on_r}; {} faces over {frames} frames",
            state.face_renders
        );
        assert!(
            s_on_l > s_off_l + 2000 && r_on_l > r_off_l + 1000,
            "n {n}: the sphere's side facing the flame reflects it: {s_on_l} vs {s_off_l} \
             (red {r_on_l} vs {r_off_l})"
        );
        // The halves trade places from frame to frame as the flame flickers (both reflect
        // it); at the probe's earlier rate of 2 the captured frame has the facing half ahead.
        assert!(
            n != 2 || s_on_l - s_off_l > s_on_r.saturating_sub(s_off_r),
            "n {n}: more on the side facing the flame: {} vs {}",
            s_on_l - s_off_l,
            s_on_r.saturating_sub(s_off_r)
        );
        facing.push(s_on_l - s_off_l);
    }
    // The steady flame reflects about as brightly whichever the turns.
    let (lo, hi) = (*facing.iter().min().unwrap(), *facing.iter().max().unwrap());
    assert!(hi < lo * 2, "the reflections of n = 1, 2, 3: {facing:?}");
}

/// A muzzle flash fired (spawned: its burst at age 0) left of the mirror sphere on a probe
/// frame whose turn renders only face 2 (+Y, up, away from the flash) of n = 6, the probe
/// centred on the sphere (a probe on a still anchor entity); the frame captured. Returns the
/// image and the probe's state.
fn flash_in_mirror(refresh_on_burst: bool, name: &str) -> (Shot, EffectProbe) {
    let (mut app, target) = offscreen_app(mirror_camera());
    spawn_mirror(&mut app);
    let probe = EffectReflectionProbe {
        anchor: bevy_simple_effects::ProbeAnchor::World(SPHERE),
        ..mirror_probe(6, refresh_on_burst)
    };
    app.add_systems(Startup, move |mut commands: Commands| {
        commands.spawn((Transform::IDENTITY, probe.clone()));
    });
    let state = record_probe(&mut app);
    offscreen::finish(&mut app);
    // Past the probe's start, to a frame whose turn is face 2 alone.
    let frame = |app: &mut App| {
        let mut q = app.world_mut().query::<&EffectProbe>();
        q.iter(app.world()).next().map_or(0, |p| p.frame)
    };
    for _ in 0..30 {
        offscreen::pump(&mut app).unwrap();
    }
    while frame(&mut app) % 6 != 2 {
        offscreen::pump(&mut app).unwrap();
    }
    assert_eq!(face_schedule(frame(&mut app), 6), 0b100);
    app.world_mut().spawn((
        ParticleEffect::named("muzzle_flash").with_seed(1),
        EffectLightSettings {
            enabled: false,
            scale: 1.0,
        },
        Transform::from_xyz(-0.2, 0.0, -1.5),
    ));
    // The flash's frame renders the cube; Bevy filters a generated environment map before the
    // frame's cameras draw (`filtering_system` before `RenderSystems::Render`), so the frame
    // after it shows the reflection.
    offscreen::pump(&mut app).unwrap();
    let shot = capture(&mut app, target, Some(name));
    let state = state.lock().unwrap().clone().expect("the probe");
    (shot, state)
}

// spec: SFX-101
#[test]
fn a_bursts_flash_is_in_the_cube_of_its_own_frame() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let ((on, w, _), on_state) = flash_in_mirror(true, "probe_flash_refresh_on");
    let ((off, _, _), off_state) = flash_in_mirror(false, "probe_flash_refresh_off");
    assert_eq!(on_state.flash_renders, 1, "the spawn's burst, once");
    assert_eq!(off_state.flash_renders, 0);
    let ((r_on, s_on), _) = sphere_halves(&on, w);
    let ((r_off, s_off), _) = sphere_halves(&off, w);
    eprintln!(
        "the flash's frame, sphere facing it: on sum {s_on} red {r_on}; off sum {s_off} red {r_off}"
    );
    assert!(
        s_on > s_off + 2000 && r_on > r_off + 1000,
        "refreshed on the burst the sphere shows the flash in its frame: {s_on} vs {s_off} \
         (red {r_on} vs {r_off})"
    );
}

/// The probe's cameras switch on and off every frame under a sun with shadows: Bevy builds a
/// directional light's cascades for the active cameras only, and renders a shadowed sun for
/// each, so the cameras' activity must be set before the cascades (SFX-101).
// spec: SFX-101
#[test]
fn the_faces_turns_hold_under_a_shadowed_sun() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let (_, _, state) = mirror_with(Some(mirror_probe(3, true)), |app| {
        app.world_mut().spawn((
            DirectionalLight {
                shadow_maps_enabled: true,
                ..default()
            },
            Transform::from_xyz(2.0, 4.0, 1.0).looking_at(Vec3::ZERO, Vec3::Y),
        ));
    });
    let state = state.expect("the probe");
    assert!(state.frame > 60 && state.face_renders > 6 * 2, "{state:?}");
}

/// `def` (registered as `lit_floor`) at `effect`, over a grey floor lit by nothing else, seen
/// from 8 units above (the image's right is +X, its top -Z), its particles hidden so only its
/// light shows. Returns the image.
fn floor_from_above(def: simple_effects::EffectDef, effect: Transform, name: &str) -> Shot {
    let (mut app, target) =
        offscreen_app(Transform::from_xyz(0.0, 8.0, 0.0).looking_at(Vec3::ZERO, Vec3::NEG_Z));
    app.insert_resource(GlobalAmbientLight::NONE);
    app.register_effect(def);
    let mesh = app
        .world_mut()
        .resource_mut::<Assets<Mesh>>()
        .add(Plane3d::new(Vec3::Y, Vec2::splat(12.0)));
    let material = app
        .world_mut()
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial {
            base_color: Color::srgb(0.6, 0.6, 0.6),
            perceptual_roughness: 0.6,
            metallic: 0.0,
            ..default()
        });
    app.world_mut().spawn((
        Mesh3d(mesh),
        MeshMaterial3d(material),
        Transform::from_xyz(0.0, -0.6, 0.0),
    ));
    app.world_mut().spawn((
        ParticleEffect::named("lit_floor").with_seed(1),
        EffectInputs::intensity(1.0),
        effect,
    ));
    app.add_systems(
        PostUpdate,
        |mut draws: Query<&mut Visibility, With<bevy_simple_effects::EmitterDraw>>| {
            for mut v in &mut draws {
                *v = Visibility::Hidden;
            }
        },
    );
    offscreen::finish(&mut app);
    for _ in 0..60 {
        offscreen::pump(&mut app).unwrap();
    }
    capture(&mut app, target, Some(name))
}

/// The summed brightness of columns `x0..x1`.
fn columns(pixels: &[u8], w: u32, x0: u32, x1: u32) -> u64 {
    red_and_sum(pixels, w, x0, x1).1
}

/// The brightness-weighted mean column.
fn bright_column(pixels: &[u8], w: u32) -> f64 {
    let (mut sum, mut at) = (0f64, 0f64);
    for x in 0..w {
        let c = columns(pixels, w, x, x + 1) as f64;
        sum += c;
        at += c * f64::from(x);
    }
    at / sum.max(1.0)
}

/// The flame's definition with only its light layer `layer`.
fn flame_with_light(layer: usize) -> simple_effects::EffectDef {
    let mut def = bevy_simple_effects::effects::thruster_flame::def();
    def.name = "lit_floor".into();
    def.lights = vec![def.lights[layer].clone()];
    def
}

// spec: SFX-041
#[test]
fn the_nozzles_spot_lights_the_floor_ahead_more_than_behind() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // The plume along +X from the image's centre; its spot alone.
    let effect = Transform::from_xyz(0.0, 0.0, 0.0).looking_to(Vec3::X, Vec3::Y);
    let (pixels, w, _) = floor_from_above(flame_with_light(0), effect, "spot_alone_from_above");
    let behind = columns(&pixels, w, 0, w / 2);
    let ahead = columns(&pixels, w, w / 2, w);
    eprintln!("spot: behind {behind}, ahead {ahead}");
    assert!(ahead > 1000, "the spot lights the floor: {ahead}");
    assert!(
        ahead > behind * 3,
        "ahead of the nozzle more than behind it: {ahead} vs {behind}"
    );
}

// spec: SFX-042
#[test]
fn the_following_lights_move_with_the_particles() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // The followers alone, the plume along +X, then along -X: the lit floor follows it.
    let right = floor_from_above(
        flame_with_light(1),
        Transform::IDENTITY.looking_to(Vec3::X, Vec3::Y),
        "followers_alone_plume_right",
    );
    let left = floor_from_above(
        flame_with_light(1),
        Transform::IDENTITY.looking_to(Vec3::NEG_X, Vec3::Y),
        "followers_alone_plume_left",
    );
    let w = right.1;
    let (r, l) = (bright_column(&right.0, w), bright_column(&left.0, w));
    eprintln!("followers: lit centre at column {r:.1} (plume +X), {l:.1} (plume -X)");
    let mid = f64::from(w) / 2.0;
    assert!(r > mid + 8.0, "{r} right of the centre");
    assert!(l < mid - 8.0, "{l} left of the centre");
}

/// The summed red, green and blue of the pixels whose brightest channel is above `level`.
fn rgb_sums(pixels: &[u8], level: u8) -> [u64; 3] {
    let mut s = [0u64; 3];
    for p in pixels.as_chunks::<4>().0 {
        if p[0].max(p[1]).max(p[2]) > level {
            for c in 0..3 {
                s[c] += u64::from(p[c]);
            }
        }
    }
    s
}

/// The flame with its effect-wide colour modifier at `rgb` (strength 1).
fn recoloured_flame(name: &str, rgb: Vec3) -> simple_effects::EffectDef {
    let mut def = bevy_simple_effects::effects::thruster_flame::def();
    def.name = name.into();
    def.quick.color = rgb;
    def.quick.color_strength = 1.0;
    def
}

// spec: SFX-074
#[test]
fn a_green_quick_colour_draws_a_green_flame_that_casts_green_light() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // The particles: the same flame (same name, registered over the stock one) recoloured.
    let (pixels, _, _) = render_with(1.0, |app| {
        bevy_simple_effects::SimpleEffectsApp::register_effect(
            app,
            recoloured_flame("thruster_flame", Vec3::new(0.0, 1.0, 0.0)),
        );
    });
    let [r, g, b] = rgb_sums(&pixels, 30);
    eprintln!("green flame: r {r} g {g} b {b}");
    assert!(g > 1000, "the flame is drawn: {g}");
    assert!(g > r * 2 && g > b * 2, "green-dominant: r {r} g {g} b {b}");
    // The stock flame is not.
    let (stock, _, _) = render(1.0);
    let [sr, sg, sb] = rgb_sums(&stock, 30);
    assert!(
        sg < sb.max(sr) * 2,
        "the stock flame is not green: {sr} {sg} {sb}"
    );
    // Its light on the floor (particles hidden): green too, both layers.
    let effect = Transform::from_xyz(0.0, 0.0, 0.0).looking_to(Vec3::X, Vec3::Y);
    let (floor, _, _) = floor_from_above(
        recoloured_flame("lit_floor", Vec3::new(0.0, 1.0, 0.0)),
        effect,
        "green_flame_light_from_above",
    );
    let [fr, fg, fb] = rgb_sums(&floor, 4);
    eprintln!("green light on the floor: r {fr} g {fg} b {fb}");
    assert!(fg > 1000, "the floor is lit: {fg}");
    assert!(
        fg > fr * 3 && fg > fb * 3,
        "green light: r {fr} g {fg} b {fb}"
    );
}

/// The flame with its named colour control (`control.color`, SFX-066) at `rgb` and, if given,
/// the effect-wide colour over it at strength 1.
fn controlled_flame(name: &str, rgb: Vec3, effect: Option<Vec3>) -> simple_effects::EffectDef {
    let mut def = bevy_simple_effects::effects::thruster_flame::def();
    def.name = name.into();
    for (comp, v) in ["r", "g", "b"].iter().zip(rgb.to_array()) {
        simple_effects::param::set(&mut def, &format!("control.color.{comp}"), v).unwrap();
    }
    if let Some(c) = effect {
        def.quick.color = c;
        def.quick.color_strength = 1.0;
    }
    def
}

// spec: SFX-063, SFX-065, SFX-074
#[test]
fn a_red_flame_colour_draws_red_and_a_magenta_effect_colour_over_it_draws_magenta() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // The flame's own colour control at pure red: the bright pixels are clearly red (the peak
    // kept, not the luminance, so the keys are not pushed to white).
    let (pixels, _, _) = render_with(1.0, |app| {
        bevy_simple_effects::SimpleEffectsApp::register_effect(
            app,
            controlled_flame("thruster_flame", Vec3::X, None),
        );
    });
    let [r, g, b] = rgb_sums(&pixels, 30);
    eprintln!("red flame: r {r} g {g} b {b}");
    assert!(r > 1000, "the flame is drawn: {r}");
    assert!(r > g * 2 && r > b * 2, "red-dominant: r {r} g {g} b {b}");
    // The user's case: the control red, the whole effect magenta over it: magenta, so the
    // colours compose (red and blue both well above green).
    let (pixels, _, _) = render_with(1.0, |app| {
        bevy_simple_effects::SimpleEffectsApp::register_effect(
            app,
            controlled_flame("thruster_flame", Vec3::X, Some(Vec3::new(1.0, 0.0, 1.0))),
        );
    });
    let [r, g, b] = rgb_sums(&pixels, 30);
    eprintln!("red flame under a magenta effect: r {r} g {g} b {b}");
    assert!(r > g * 2 && b > g * 2, "magenta: r {r} g {g} b {b}");
    assert!(b * 2 > r, "blue as well as red: r {r} b {b}");
}

/// The flame with the emitters `off` switched off.
fn switched_flame(off: &[usize]) -> simple_effects::EffectDef {
    let mut def = bevy_simple_effects::effects::thruster_flame::def();
    for &i in off {
        def.emitters[i].enabled = false;
    }
    def
}

// spec: SFX-102
#[test]
fn an_emitter_switched_off_draws_nothing() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let shot = |off: &'static [usize]| {
        render_with(1.0, move |app| {
            bevy_simple_effects::SimpleEffectsApp::register_effect(app, switched_flame(off));
        })
        .0
    };
    let all = bright(&shot(&[]), 10);
    let core_only = bright(&shot(&[1]), 10);
    let glow_only = bright(&shot(&[0]), 10);
    let none = bright(&shot(&[0, 1]), 0);
    eprintln!("lit pixels: both {all}, core {core_only}, glow {glow_only}, none {none}");
    assert_eq!(none, 0, "both off: the image is the background");
    assert!(core_only > 50 && glow_only > 50, "{core_only} {glow_only}");
    assert!(all > core_only && all > glow_only, "{all}");
}

/// `burst` still particles of an emitter of `capacity` in a ring before the camera, after 5
/// frames: the image and the draw's quads.
fn sparse_draw(capacity: u32, burst: u32, name: &str) -> (Shot, u32) {
    use bevy_simple_effects::simple_effects::{Burst, EffectDef, EmitterDef, Shape};
    let (mut app, target) =
        offscreen_app(Transform::from_xyz(0.0, 0.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y));
    let e = EmitterDef::new("e")
        .shape(Shape::Sphere {
            radius: 1.5,
            surface: true,
            inner_radius: 0.0,
            sampling: Default::default(),
        })
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count: burst,
            ..Default::default()
        })
        .capacity(capacity)
        .lifetime(100.0, 0.0)
        .speed(0.0, 0.0)
        .size(0.2);
    bevy_simple_effects::SimpleEffectsApp::register_effect(
        &mut app,
        EffectDef::new("sparse").emitter(e),
    );
    app.world_mut().spawn((
        ParticleEffect::named("sparse").with_seed(5),
        Transform::IDENTITY,
    ));
    offscreen::finish(&mut app);
    for _ in 0..5 {
        offscreen::pump(&mut app).unwrap();
    }
    let shot = capture(&mut app, target, Some(name));
    let world = app.world_mut();
    let quads = world
        .query::<&bevy_simple_effects::DrawnQuads>()
        .single(world)
        .unwrap()
        .0;
    (shot, quads)
}

// spec: SFX-154
#[test]
fn a_draws_mesh_holds_its_live_particles_not_its_capacity_and_draws_the_same() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // 30 live of 10000: 64 quads, as an emitter of capacity 64 draws them.
    let (big, quads) = sparse_draw(10000, 30, "sparse_10000");
    assert_eq!(quads, 64);
    let (small, quads) = sparse_draw(64, 30, "sparse_64");
    assert_eq!(quads, 64);
    assert!(bright(&big.0, 40) > 100, "the particles are drawn");
    assert!(big.0 == small.0, "the same image");
    // 1000 live: the mesh grows to hold them, every one drawn as by a draw of its capacity.
    let (big, quads) = sparse_draw(10000, 1000, "sparse_1000");
    assert_eq!(quads, 1024);
    let (fit, _) = sparse_draw(1024, 1000, "sparse_1000_fit");
    assert!(big.0 == fit.0, "the same image");
}

/// An effect `name` in colour `rgb`, alpha blended, whose live count grows from 0 past 64, 128,
/// 256 and 512 and falls back below a quarter of its mesh every half second (bursts of short
/// lives over a steady stream), so its draws' meshes grow and shrink (SFX-154).
fn pulsing_def(name: &str, rgb: [f32; 3]) -> bevy_simple_effects::simple_effects::EffectDef {
    use bevy_simple_effects::simple_effects::glam::Vec4;
    use bevy_simple_effects::simple_effects::{Blend, Burst, EffectDef, EmitterDef, Shape};
    let color = Vec4::new(rgb[0], rgb[1], rgb[2], 0.9);
    let shape = Shape::Sphere {
        radius: 1.5,
        surface: true,
        inner_radius: 0.0,
        sampling: Default::default(),
    };
    let steady = EmitterDef::new("steady")
        .shape(shape.clone())
        .rate(240.0)
        .capacity(4096)
        .lifetime(0.4, 0.0)
        .speed(0.3, 0.0)
        .size(0.08)
        .color(color)
        .blend(Blend::Alpha);
    let bursts = EmitterDef::new("bursts")
        .shape(shape)
        .rate(0.0)
        .burst(Burst {
            time: 0.05,
            count: 700,
            repeat: Some(0.5),
            ..Default::default()
        })
        .capacity(1024)
        .lifetime(0.2, 0.1)
        .speed(1.0, 0.5)
        .size(0.06)
        .color(color)
        .blend(Blend::Alpha);
    EffectDef::new(name).emitter(steady).emitter(bursts)
}

/// Red and green [`pulsing_def`]s.
const RED: (&str, [f32; 3]) = ("pulsing_red", [1.0, 0.1, 0.1]);
const GREEN: (&str, [f32; 3]) = ("pulsing_green", [0.1, 1.0, 0.1]);

/// Every one of `frames` frames (each captured from its own frame) of the [`pulsing_def`]
/// effects `effects` (name, colour, place along the view axis), made in that order with one
/// seed (their particles coincide at one place), after `padding` other entities (the draws get
/// other entity ids), in a renderer that has drawn an effect already.
fn pulsing_frames(
    name: &str,
    effects: &[((&str, [f32; 3]), f32)],
    padding: usize,
    frames: usize,
) -> Vec<Shot> {
    let (mut app, target) =
        offscreen_app(Transform::from_xyz(0.0, 0.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y));
    offscreen::finish(&mut app);
    // The shaders load in the background: an effect drawn first, then gone, so the frames below
    // count from a renderer that is ready.
    bevy_simple_effects::SimpleEffectsApp::register_effect(&mut app, pulsing_def("warm", [1.0; 3]));
    let warm = app
        .world_mut()
        .spawn((ParticleEffect::named("warm"), Transform::IDENTITY))
        .id();
    let mut ready = false;
    for _ in 0..60 {
        let shot = capture(&mut app, target.clone(), None);
        if bright(&shot.0, 40) > 0 {
            ready = true;
            break;
        }
    }
    assert!(ready, "the warm-up effect is never drawn");
    app.world_mut().despawn(warm);
    for _ in 0..3 {
        offscreen::pump(&mut app).unwrap();
    }
    for _ in 0..padding {
        app.world_mut().spawn_empty();
    }
    for ((effect, rgb), z) in effects {
        bevy_simple_effects::SimpleEffectsApp::register_effect(&mut app, pulsing_def(effect, *rgb));
        app.world_mut().spawn((
            ParticleEffect::named(*effect).with_seed(9),
            Transform::from_xyz(0.0, 0.0, *z),
        ));
    }
    let shots: Arc<Mutex<Vec<Option<Shot>>>> = Arc::new(Mutex::new(vec![None; frames]));
    for i in 0..frames {
        let out = shots.clone();
        let mut capture = app.world_mut().spawn(Screenshot::image(target.clone()));
        capture.observe(move |captured: On<ScreenshotCaptured>| {
            let image = &captured.image;
            let data = image.data.clone().unwrap_or_default();
            out.lock().unwrap()[i] = Some((data, image.width(), image.height()));
        });
        if let Some(dir) = std::env::var_os("SIMPLE_EFFECTS_SHOTS") {
            let path = std::path::Path::new(&dir).join(format!("{name}_{i:02}.png"));
            capture.observe(offscreen::save_to_disk(path));
        }
        offscreen::pump(&mut app).unwrap();
    }
    for _ in 0..20 {
        if shots.lock().unwrap().iter().all(Option::is_some) {
            break;
        }
        offscreen::pump(&mut app).unwrap();
    }
    let got = shots.lock().unwrap().clone();
    got.into_iter()
        .enumerate()
        .map(|(i, s)| s.unwrap_or_else(|| panic!("frame {i} not captured")))
        .collect()
}

/// The frames at which `a` and `b` differ.
fn differing_frames(a: &[Shot], b: &[Shot]) -> Vec<usize> {
    (0..a.len()).filter(|&i| a[i].0 != b[i].0).collect()
}

// spec: SFX-154, SFX-155
#[test]
fn draws_whose_meshes_grow_and_shrink_draw_the_same_frames_whatever_their_entity_ids() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // Two effects at one place, alpha blended: which draws last shows in every pixel they share.
    let effects = [(RED, 0.0), (GREEN, 0.0)];
    let first = pulsing_frames("pulsing_a", &effects, 0, 90);
    let second = pulsing_frames("pulsing_b", &effects, 37, 90);
    assert!(
        first[5..].iter().all(|s| bright(&s.0, 40) > 20),
        "the particles are drawn from frame 5 on"
    );
    let differing = differing_frames(&first, &second);
    let detail: Vec<_> = differing
        .iter()
        .map(|&i| (i, rgb_sums(&first[i].0, 0), rgb_sums(&second[i].0, 0)))
        .collect();
    assert!(
        differing.is_empty(),
        "frames differ between runs: {detail:?}"
    );
    // The effect made later draws over the one made before (SFX-155).
    let [r, g, _] = rgb_sums(&first[40].0, 40);
    assert!(g > r + r / 10, "green over red: {r} {g}");
}

// spec: SFX-155
#[test]
fn effects_at_two_places_sort_by_distance_and_at_one_place_by_the_order_they_were_made() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // Red nearer the camera than green: the same image whichever is made first.
    let red_first = pulsing_frames("apart_rg", &[(RED, 0.3), (GREEN, -0.3)], 0, 30);
    let green_first = pulsing_frames("apart_gr", &[(GREEN, -0.3), (RED, 0.3)], 0, 30);
    let differing = differing_frames(&red_first, &green_first);
    assert!(differing.is_empty(), "frames {differing:?} differ");
    // At one place the order they were made decides.
    let red_last = pulsing_frames("together_gr", &[(GREEN, 0.0), (RED, 0.0)], 0, 30);
    let [r, g, _] = rgb_sums(&red_last[29].0, 40);
    assert!(r > g + g / 10, "red over green: {r} {g}");
}

/// Streaks of particles on a line along X heading along `-Z` (1 unit a second, the quads 0.3
/// wide and 0.9 long), drawn with `axis` from `camera` after 20 frames.
fn streaks(
    axis: bevy_simple_effects::simple_effects::VelocityAxis,
    camera: Transform,
    name: &str,
) -> Shot {
    streaks_with(axis, 2.0, None, camera, name)
}

/// [`streaks`] with the facing's `stretch` and a custom channel of value `x`.
fn streaks_with(
    axis: bevy_simple_effects::simple_effects::VelocityAxis,
    stretch: f32,
    x: Option<f32>,
    camera: Transform,
    name: &str,
) -> Shot {
    use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef, Facing, Shape};
    let (mut app, target) = offscreen_app(camera);
    let mut e = EmitterDef::new("e")
        .shape(Shape::Line {
            start: bevy_simple_effects::simple_effects::glam::Vec3::new(-1.0, 0.0, 0.0),
            end: bevy_simple_effects::simple_effects::glam::Vec3::new(1.0, 0.0, 0.0),
            aim: Default::default(),
        })
        .rate(120.0)
        .capacity(256)
        .lifetime(100.0, 0.0)
        .speed(1.0, 0.0)
        .size(0.3)
        .appearance("soft_glow", Facing::Velocity { stretch });
    if let Some(x) = x {
        e = e.custom("length", bevy::math::Vec4::new(x, 0.0, 0.0, 0.0));
    }
    e.appearance.velocity_axis = axis;
    bevy_simple_effects::SimpleEffectsApp::register_effect(
        &mut app,
        EffectDef::new("streaks").emitter(e),
    );
    app.world_mut().spawn((
        ParticleEffect::named("streaks").with_seed(3),
        Transform::IDENTITY,
    ));
    offscreen::finish(&mut app);
    for _ in 0..20 {
        offscreen::pump(&mut app).unwrap();
    }
    capture(&mut app, target, Some(name))
}

// spec: SFX-156, SFX-157, SFX-158
#[test]
fn a_streak_along_its_world_velocity_draws_a_sliver_end_on_and_its_full_length_side_on() {
    use bevy_simple_effects::simple_effects::{EndOnFade, VelocityAnchor, VelocityAxis};
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let world = VelocityAxis {
        world: true,
        ..Default::default()
    };
    let end_on = Transform::from_xyz(0.0, 0.0, 8.0).looking_at(Vec3::new(0.0, 0.0, -0.2), Vec3::Y);
    let side_on =
        Transform::from_xyz(6.0, 0.0, -0.2).looking_at(Vec3::new(0.0, 0.0, -0.2), Vec3::Y);
    let lit = |s: &Shot| bright(&s.0, 20);
    // End-on: the projected axis draws camera squares, the world axis slivers.
    let projected_end = lit(&streaks(
        VelocityAxis::default(),
        end_on,
        "streaks_end_projected",
    ));
    let world_end = lit(&streaks(world, end_on, "streaks_end_world"));
    eprintln!("end-on: projected {projected_end}, world {world_end}");
    assert!(projected_end > 500, "{projected_end}");
    assert!(
        world_end * 3 < projected_end,
        "{world_end} vs {projected_end}"
    );
    // With the end-on fade every particle (within 10° of end-on) is culled.
    let faded = VelocityAxis {
        end_on_fade: Some(EndOnFade::default()),
        ..world
    };
    assert_eq!(lit(&streaks(faded, end_on, "streaks_end_faded")), 0);
    // Side-on both draw the full streaks.
    let projected_side = streaks(VelocityAxis::default(), side_on, "streaks_side_projected");
    let world_side = streaks(world, side_on, "streaks_side_world");
    let (p, w) = (lit(&projected_side), lit(&world_side));
    eprintln!("side-on: projected {p}, world {w}");
    assert!(p > 500 && w * 10 > p * 9 && p * 10 > w * 9, "{p} {w}");
    // Anchored at the tail the streaks reach further along -Z (screen right from +X).
    let tail = VelocityAxis {
        anchor: VelocityAnchor::Tail,
        ..world
    };
    let tailed = streaks(tail, side_on, "streaks_side_tail");
    let (c, t) = (
        bright_column(&world_side.0, world_side.1),
        bright_column(&tailed.0, tailed.1),
    );
    assert!(t > c + 3.0, "centred at column {c}, tail-anchored at {t}");
}

// spec: SFX-357
#[test]
fn a_head_anchored_streak_reaches_back_from_where_the_round_sprite_ends() {
    use bevy_simple_effects::simple_effects::{QuadLength, VelocityAnchor, VelocityAxis};
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let side_on =
        Transform::from_xyz(6.0, 0.0, -0.2).looking_at(Vec3::new(0.0, 0.0, -0.2), Vec3::Y);
    let axis = |anchor, ratio| VelocityAxis {
        anchor,
        length: Some(QuadLength::of(ratio)),
        ..Default::default()
    };
    let ends = |shot: &Shot| {
        let lit = |x: &u32| columns(&shot.0, shot.1, *x, *x + 1) > 0;
        (
            (0..shot.1).find(lit).unwrap(),
            (0..shot.1).rev().find(lit).unwrap(),
        )
    };
    let draw = |axis, stretch, name| ends(&streaks_with(axis, stretch, None, side_on, name));
    let round = draw(axis(VelocityAnchor::Centre, 1.0), 0.0, "streaks_head_round");
    let centred = draw(
        axis(VelocityAnchor::Centre, 1.0),
        0.5,
        "streaks_head_centred",
    );
    let head = draw(axis(VelocityAnchor::Head, 1.0), 0.5, "streaks_head");
    assert!(
        centred.0 + 3 < round.0 && centred.1 > round.1 + 3,
        "{centred:?} {round:?}"
    );
    // One end stays the round sprite's, the other reaches twice as far as the centred one's.
    let near = |a: u32, b: u32| a.abs_diff(b) <= 3;
    assert!(
        near(head.0, round.0) ^ near(head.1, round.1),
        "{head:?} {round:?}"
    );
    assert!(
        near(head.1 - head.0, centred.1 - centred.0),
        "{head:?} {centred:?}"
    );
}

// spec: SFX-356
#[test]
fn a_streaks_own_length_draws_as_the_stretch_of_the_same_length_and_a_channel_scales_it() {
    use bevy_simple_effects::simple_effects::{QuadLength, VelocityAxis};
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let side_on =
        Transform::from_xyz(6.0, 0.0, -0.2).looking_at(Vec3::new(0.0, 0.0, -0.2), Vec3::Y);
    let world = VelocityAxis {
        world: true,
        ..Default::default()
    };
    let own = |ratio: f32, channel: Option<u32>| VelocityAxis {
        length: Some(QuadLength { ratio, channel }),
        ..world
    };
    let draw = |axis, stretch, x, name| streaks_with(axis, stretch, x, side_on, name).0;
    // 1 + 2 · |v| at the speed 1 is three sizes.
    let stretched = draw(world, 2.0, None, "streaks_long_stretch");
    assert_eq!(
        draw(own(3.0, None), 0.0, None, "streaks_long_own"),
        stretched
    );
    // The channel's x scales the ratio; a channel the emitter lacks does not.
    let half = draw(own(6.0, Some(0)), 0.0, Some(0.5), "streaks_long_channel");
    assert_eq!(half, stretched);
    assert_eq!(
        draw(own(3.0, Some(2)), 0.0, None, "streaks_long_lacks"),
        stretched
    );
    let short = draw(own(1.0, None), 0.0, None, "streaks_long_square");
    assert!(bright(&short, 20) * 3 < bright(&stretched, 20) * 2);
}

/// Whether any of `effect`'s draws is visible in a view this frame.
fn drawn(app: &App, effect: Entity) -> bool {
    app.world()
        .get::<bevy_simple_effects::EmitterDraws>(effect)
        .unwrap()
        .iter()
        .any(|d| app.world().get::<ViewVisibility>(d).unwrap().get())
}

// spec: SFX-176
#[test]
fn draws_out_of_view_are_culled_and_those_in_view_drawn() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy_simple_effects::EffectRegistry;
    use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef, Prop, Simulation};
    let (mut app, target) = offscreen_app(side_camera());
    // A GPU-simulated spray too: its box comes from its slots (SFX-175).
    let spray = EmitterDef::new("s")
        .rate(Prop::Const(200.0))
        .speed(Prop::Const(1.0), 0.0)
        .lifetime(Prop::Const(1.0), 0.0)
        .capacity(512)
        .simulation(Simulation::Gpu);
    app.world_mut()
        .resource_mut::<EffectRegistry>()
        .insert(EffectDef::new("gpu_spray").emitter(spray));
    let spawn = |app: &mut App, name: &str, at: Vec3| {
        app.world_mut()
            .spawn((
                ParticleEffect::named(name).with_seed(1),
                Transform::from_translation(at),
            ))
            .id()
    };
    let front = spawn(&mut app, "thruster_flame", Vec3::ZERO);
    // Behind the camera (it looks from x = 7 towards −x).
    let behind = spawn(&mut app, "thruster_flame", Vec3::new(30.0, 1.5, -2.5));
    let gpu_front = spawn(&mut app, "gpu_spray", Vec3::new(0.0, 0.5, -2.5));
    let gpu_behind = spawn(&mut app, "gpu_spray", Vec3::new(30.0, 0.5, -2.5));
    offscreen::finish(&mut app);
    for _ in 0..60 {
        offscreen::pump(&mut app).unwrap();
    }
    assert!(drawn(&app, front) && drawn(&app, gpu_front));
    assert!(!drawn(&app, behind) && !drawn(&app, gpu_behind));
    // The flame in view still draws.
    let (pixels, _, _) = capture(&mut app, target, Some("culling"));
    assert!(bright(&pixels, 60) > 200, "{}", bright(&pixels, 60));
}

/// A grey alpha-blended smoke at `resolution` behind a red wall covering the left of the view,
/// seen by a camera with a depth prepass (when `prepass`) and no MSAA; 40 frames; the image.
fn smoke_behind_wall(
    resolution: bevy_simple_effects::simple_effects::Resolution,
    prepass: bool,
    name: &str,
) -> Shot {
    smoke_scene(resolution, prepass, name, SmokeScene::default())
}

/// What [`smoke_scene`] varies besides the resolution.
#[derive(Clone, Copy)]
struct SmokeScene {
    blend: bevy_simple_effects::simple_effects::Blend,
    msaa: Msaa,
    /// The camera draws only into the target's right half.
    right_half: bool,
    /// A thin green bar (about a pixel and a half wide) stands upright in front of the smoke.
    bar: bool,
}

impl Default for SmokeScene {
    fn default() -> Self {
        SmokeScene {
            blend: bevy_simple_effects::simple_effects::Blend::Alpha,
            msaa: Msaa::Off,
            right_half: false,
            bar: false,
        }
    }
}

/// [`smoke_behind_wall`] varied by `scene`.
fn smoke_scene(
    resolution: bevy_simple_effects::simple_effects::Resolution,
    prepass: bool,
    name: &str,
    scene: SmokeScene,
) -> Shot {
    use bevy::core_pipeline::prepass::DepthPrepass;
    use bevy_simple_effects::EffectRegistry;
    use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef, Prop, Shape};
    let camera = Transform::from_xyz(0.0, 0.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y);
    let (mut app, target) = offscreen_app(camera);
    let cam = app
        .world_mut()
        .query_filtered::<Entity, With<Camera3d>>()
        .single(app.world())
        .unwrap();
    app.world_mut().entity_mut(cam).insert(scene.msaa);
    if scene.right_half {
        let mut c = app.world_mut().get_mut::<Camera>(cam).unwrap();
        c.viewport = Some(bevy::camera::Viewport {
            physical_position: UVec2::new(160, 0),
            physical_size: UVec2::new(160, 240),
            ..default()
        });
    }
    if prepass {
        app.world_mut().entity_mut(cam).insert(DepthPrepass);
    }
    let mut smoke = EmitterDef::new("smoke")
        .shape(Shape::Sphere {
            radius: 1.2,
            surface: false,
            inner_radius: 0.0,
            sampling: bevy_simple_effects::simple_effects::Sampling::Uniform,
        })
        .rate(Prop::Const(300.0))
        .speed(Prop::Const(0.2), 0.0)
        .lifetime(Prop::Const(100.0), 0.0)
        .size(Prop::Const(0.9))
        .color(Prop::Const(
            bevy_simple_effects::simple_effects::glam::Vec4::new(0.8, 0.8, 0.8, 0.25),
        ))
        .capacity(512);
    smoke.appearance.blend = scene.blend;
    smoke.appearance.resolution = resolution;
    app.world_mut()
        .resource_mut::<EffectRegistry>()
        .insert(EffectDef::new("smoke_test").emitter(smoke));
    app.world_mut().spawn((
        ParticleEffect::named("smoke_test").with_seed(4),
        Transform::IDENTITY,
    ));
    // The wall: unlit red, in front of the smoke's left half.
    let mesh = app
        .world_mut()
        .resource_mut::<Assets<Mesh>>()
        .add(Cuboid::new(2.0, 6.0, 0.1));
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
        Transform::from_xyz(-1.6, 0.0, 2.0),
    ));
    if scene.bar {
        let mesh = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Cuboid::new(0.02, 6.0, 0.02));
        let material = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color: Color::srgb(0.0, 1.0, 0.0),
                unlit: true,
                ..default()
            });
        app.world_mut().spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::from_xyz(0.4, 0.0, 2.0),
        ));
    }
    offscreen::finish(&mut app);
    for _ in 0..40 {
        offscreen::pump(&mut app).unwrap();
    }
    capture(&mut app, target, Some(name))
}

/// The mean absolute difference of two images' colour channels, in 0..255.
fn mean_diff(a: &[u8], b: &[u8]) -> f64 {
    let (sum, n) = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0).fold(
        (0u64, 0u64),
        |(s, n), (p, q)| {
            (
                s + (0..3).map(|k| p[k].abs_diff(q[k]) as u64).sum::<u64>(),
                n + 3,
            )
        },
    );
    sum as f64 / n.max(1) as f64
}

// spec: SFX-179
#[test]
fn smoke_at_half_size_is_close_to_full_size_and_behind_the_wall() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy_simple_effects::simple_effects::Resolution;
    let (full, w, h) = smoke_behind_wall(Resolution::Full, true, "low_res_full");
    let (half, ..) = smoke_behind_wall(Resolution::Half, true, "low_res_half");
    let (quarter, ..) = smoke_behind_wall(Resolution::Quarter, true, "low_res_quarter");
    // There is smoke, drawn by the pass (not bit for bit the full-size image).
    let grey = |px: &[u8]| {
        px.as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[1] > 30 && p[0].abs_diff(p[1]) < 10)
            .count()
    };
    assert!(grey(&full) > 2000, "{}", grey(&full));
    assert!(grey(&half) > 2000 && half != full);
    // Close to the full-size image.
    let (dh, dq) = (mean_diff(&full, &half), mean_diff(&full, &quarter));
    assert!(dh < 3.0 && dq < 5.0, "half {dh:.2}, quarter {dq:.2}");
    // The wall (its whole width up to two pixels from its edge) is as at full size: no smoke drawn
    // over it, none leaking at its edge.
    // The wall's edge: where the middle row stops being red.
    let edge = (0..w)
        .find(|&x| {
            let p = &full[((h / 2 * w + x) * 4) as usize..][..3];
            p[0] < 150 || p[1] > 100
        })
        .unwrap();
    assert!(edge > w / 4, "{edge}");
    let wall = |px: &[u8]| {
        let mut bad = 0;
        for y in 0..h {
            for x in 0..edge - 2 {
                let i = ((y * w + x) * 4) as usize;
                if px[i..i + 3] != full[i..i + 3] {
                    bad += 1;
                }
            }
        }
        bad
    };
    assert_eq!((wall(&half), wall(&quarter)), (0, 0));
    // A camera without a depth prepass draws it at full size.
    let (plain_full, ..) = smoke_behind_wall(Resolution::Full, false, "low_res_plain_full");
    let (plain_half, ..) = smoke_behind_wall(Resolution::Half, false, "low_res_plain_half");
    assert_eq!(plain_full, plain_half);
}

// spec: SFX-179
#[test]
fn every_blend_a_viewport_and_msaa_at_half_size() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy_simple_effects::simple_effects::{Blend, Resolution};
    // Each blend close to its full-size image: an additive one drawn twice (in the camera's pass
    // and in the low-resolution pass) would be twice as bright.
    for blend in [Blend::Add, Blend::Premultiplied, Blend::Alpha] {
        let scene = SmokeScene {
            blend,
            ..SmokeScene::default()
        };
        let (full, ..) = smoke_scene(Resolution::Full, true, "low_res_blend_full", scene);
        let (half, ..) = smoke_scene(Resolution::Half, true, "low_res_blend_half", scene);
        let d = mean_diff(&full, &half);
        assert!(half != full && d < 3.0, "{blend:?}: {d:.2}");
        assert!(bright(&full, 60) > 1000, "{blend:?}");
    }
    // A camera drawing into the right half of its target: the same there, nothing on the left.
    let scene = SmokeScene {
        right_half: true,
        ..SmokeScene::default()
    };
    let (full, w, h) = smoke_scene(Resolution::Full, true, "low_res_viewport_full", scene);
    let (half, ..) = smoke_scene(Resolution::Half, true, "low_res_viewport_half", scene);
    assert!(half != full && mean_diff(&full, &half) < 3.0);
    for y in 0..h {
        for x in 0..w / 2 {
            let i = ((y * w + x) * 4) as usize;
            assert_eq!(half[i..i + 3], full[i..i + 3], "({x}, {y})");
        }
    }
    // With MSAA the camera draws it at full size.
    let scene = SmokeScene {
        msaa: Msaa::Sample4,
        ..SmokeScene::default()
    };
    let (full, ..) = smoke_scene(Resolution::Full, true, "low_res_msaa_full", scene);
    let (half, ..) = smoke_scene(Resolution::Half, true, "low_res_msaa_half", scene);
    assert_eq!(full, half);
}

/// A white lit cloud (a ball of 400 still puffs lit as balls) under a sun shining straight
/// down, with `shadow` (none: lit evenly); the image.
fn lit_cloud(shadow: Option<bevy_simple_effects::simple_effects::SelfShadow>, name: &str) -> Shot {
    use bevy_simple_effects::EffectRegistry;
    use bevy_simple_effects::simple_effects::{Blend, Burst, EffectDef, EmitterDef, Shape};
    let camera = Transform::from_xyz(0.0, 0.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y);
    let (mut app, target) = offscreen_app(camera);
    app.world_mut().spawn((
        DirectionalLight {
            illuminance: 4000.0,
            ..default()
        },
        Transform::from_xyz(0.0, 5.0, 0.0).looking_at(Vec3::ZERO, Vec3::Z),
    ));
    let mut e = EmitterDef::new("cloud")
        .shape(Shape::sphere(1.0, false))
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count: 400,
            ..Default::default()
        })
        .capacity(512)
        .lifetime(100.0, 0.0)
        .speed(0.0, 0.0)
        .size(0.6)
        .color(bevy_simple_effects::simple_effects::glam::Vec4::new(
            1.0, 1.0, 1.0, 0.5,
        ));
    e.appearance.blend = Blend::Alpha;
    e.appearance.lit = 1.0;
    e.appearance.rounded = 1.0;
    e.appearance.self_shadow = shadow;
    app.world_mut()
        .resource_mut::<EffectRegistry>()
        .insert(EffectDef::new("lit_cloud").emitter(e));
    app.world_mut().spawn((
        ParticleEffect::named("lit_cloud").with_seed(3),
        Transform::IDENTITY,
    ));
    offscreen::finish(&mut app);
    for _ in 0..30 {
        offscreen::pump(&mut app).unwrap();
    }
    capture(&mut app, target, Some(name))
}

/// The mean brightness (channels' mean, 0..255) of the rows `y0..y1` over the middle columns.
fn band_brightness(pixels: &[u8], w: u32, y0: u32, y1: u32) -> f64 {
    let (mut sum, mut n) = (0u64, 0u64);
    for y in y0..y1 {
        for x in w * 2 / 5..w * 3 / 5 {
            let i = ((y * w + x) * 4) as usize;
            sum += pixels[i..i + 3].iter().map(|c| *c as u64).sum::<u64>();
            n += 3;
        }
    }
    sum as f64 / n.max(1) as f64
}

// spec: SFX-211
#[test]
fn a_self_shadowed_cloud_is_darker_away_from_its_light() {
    use bevy_simple_effects::simple_effects::{SelfShadow, ShadowLight};
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // Thin enough that about a third of the sun's light gets through the cloud's middle.
    let shadow = SelfShadow {
        density: 0.05,
        light: ShadowLight::Direction(Vec3::Y),
        cells: 32,
    };
    let (flat, w, h) = lit_cloud(None, "self_shadow_off");
    let (shaded, ..) = lit_cloud(Some(shadow), "self_shadow_on");
    // The cloud spans about the middle half of the image's height.
    let top = |img: &[u8]| band_brightness(img, w, h * 3 / 10, h * 4 / 10);
    let bottom = |img: &[u8]| band_brightness(img, w, h * 6 / 10, h * 7 / 10);
    let (ft, fb, st, sb) = (top(&flat), bottom(&flat), top(&shaded), bottom(&shaded));
    assert!(
        ft > 20.0 && fb > 20.0,
        "the cloud is lit: top {ft:.1}, bottom {fb:.1}"
    );
    // Darker with the shadow, and its lower part (beneath the rest of the cloud from the sun)
    // darkened much more than its top.
    let (rt, rb) = (st / ft, sb / fb);
    assert!(rb < 0.8, "bottom: {sb:.1} shadowed, {fb:.1} not");
    assert!(rb < rt - 0.1, "bottom ×{rb:.2}, top ×{rt:.2}");
}

// spec: SFX-213
#[test]
fn edges_are_redrawn_at_full_size_so_a_thin_bar_hides_the_smoke() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy_simple_effects::simple_effects::Resolution;
    let scene = SmokeScene {
        bar: true,
        ..SmokeScene::default()
    };
    let (full, w, h) = smoke_scene(Resolution::Full, true, "edge_bar_full", scene);
    let (half, ..) = smoke_scene(Resolution::Half, true, "edge_bar_half", scene);
    let (quarter, ..) = smoke_scene(Resolution::Quarter, true, "edge_bar_quarter", scene);
    // The bar's pixels at full size: green (as the tonemapper draws it).
    let bar: Vec<usize> = (0..(w * h) as usize)
        .filter(|i| {
            let p = &full[i * 4..i * 4 + 3];
            p[1] > 120 && p[1] > p[0].saturating_add(60) && p[1] > p[2].saturating_add(60)
        })
        .collect();
    assert!(
        bar.len() as u32 >= h,
        "the bar is drawn: {} pixels",
        bar.len()
    );
    // At half and a quarter size no smoke over it: every one of its pixels as at full size.
    for (name, img) in [("half", &half), ("quarter", &quarter)] {
        let over = bar
            .iter()
            .filter(|&&i| img[i * 4..i * 4 + 3] != full[i * 4..i * 4 + 3])
            .count();
        assert_eq!(
            over,
            0,
            "{name}: smoke over {over} of the bar's {} pixels",
            bar.len()
        );
    }
    // Along the wall's edge (the band of columns around it) close to the full-size image.
    let edge = (0..w)
        .find(|&x| {
            let p = &full[((h / 2 * w + x) * 4) as usize..][..3];
            p[0] < 150 || p[1] > 100
        })
        .unwrap();
    let band = |img: &[u8]| -> Vec<u8> {
        let mut out = Vec::new();
        for y in 0..h {
            for x in edge.saturating_sub(4)..(edge + 6).min(w) {
                let i = ((y * w + x) * 4) as usize;
                out.extend_from_slice(&img[i..i + 4]);
            }
        }
        out
    };
    let (dh, dq) = (
        mean_diff(&band(&full), &band(&half)),
        mean_diff(&band(&full), &band(&quarter)),
    );
    assert!(
        dh < 3.0 && dq < 5.0,
        "the wall's edge: half {dh:.2}, quarter {dq:.2}"
    );
}

/// A horizontal beam across the view (x from −3 to 3 at the origin, 0.6 wide, the soft glow
/// look) with `uv`; the brightest channel's mean over the band's middle rows, by column.
fn beam_columns(uv: bevy_simple_effects::simple_effects::RibbonUv, name: &str) -> Vec<f32> {
    use bevy_simple_effects::EffectRegistry;
    use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef, Facing, Prop, Strip};
    let camera = Transform::from_xyz(0.0, 0.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y);
    let (mut app, target) = offscreen_app(camera);
    let mut e = EmitterDef::new("beam")
        .size(Prop::Const(0.6))
        .color(Prop::Const(
            bevy_simple_effects::simple_effects::glam::Vec4::new(1.0, 0.6, 0.2, 1.0),
        ))
        .capacity(32)
        .strip(Strip::Beam {
            to: bevy_simple_effects::simple_effects::glam::Vec3::new(-3.0, 0.0, 0.0),
            segments: 24,
        });
    e.offset = bevy_simple_effects::simple_effects::glam::Vec3::new(3.0, 0.0, 0.0);
    e.appearance.facing = Facing::Ribbon { max_link: 0.0 };
    e.appearance.ribbon_uv = uv;
    app.world_mut()
        .resource_mut::<EffectRegistry>()
        .insert(EffectDef::new("beam_test").emitter(e));
    app.world_mut()
        .spawn((ParticleEffect::named("beam_test"), Transform::IDENTITY));
    offscreen::finish(&mut app);
    for _ in 0..10 {
        offscreen::pump(&mut app).unwrap();
    }
    let (px, w, h) = capture(&mut app, target, Some(name));
    (0..w)
        .map(|x| {
            let rows = h / 2 - 3..h / 2 + 3;
            let n = rows.len() as f32;
            rows.map(|y| {
                let i = ((y * w + x) * 4) as usize;
                px[i].max(px[i + 1]).max(px[i + 2]) as f32
            })
            .sum::<f32>()
                / n
        })
        .collect()
}

// spec: SFX-185
#[test]
fn a_ribbon_s_texture_runs_along_it_when_stretched() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy_simple_effects::simple_effects::RibbonUv;
    let profile = beam_columns(RibbonUv::Profile, "ribbon_profile");
    let stretch = beam_columns(RibbonUv::Stretch, "ribbon_stretch");
    let w = profile.len();
    // The band's middle and x = 2 (a sixth of the band from its source end at x = 3): the view
    // is 6·tan(22.5°)·4/3 ≈ 3.31 units to either side.
    let half_view = 6.0 * (22.5f32).to_radians().tan() * 4.0 / 3.0;
    let (mid, near_end) = (w / 2, w / 2 + ((2.0 / half_view) * (w / 2) as f32) as usize);
    // The profile: as bright near the end as in the middle (the soft edge runs across only).
    assert!(profile[mid] > 100.0, "{}", profile[mid]);
    assert!((profile[near_end] - profile[mid]).abs() < 0.1 * profile[mid]);
    // Stretched once along it: the round glow peaks in the middle and falls towards the ends.
    assert!(stretch[mid] > 100.0);
    assert!(
        stretch[near_end] < 0.6 * stretch[mid],
        "{} {}",
        stretch[near_end],
        stretch[mid]
    );
}

/// The camera of the jittered beams' images: 6 units in front of the origin.
fn arc_camera() -> Transform {
    Transform::from_xyz(0.0, 0.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y)
}

/// Where [`arc_camera`] sees `p` in its 320 × 240 image (a vertical field of view of 45°), in
/// pixels.
fn arc_pixel(p: bevy_simple_effects::simple_effects::glam::Vec3) -> (f32, f32) {
    let depth = 6.0 - p.z;
    let t = (22.5f32).to_radians().tan();
    let (x, y) = (p.x / (depth * t * 4.0 / 3.0), p.y / (depth * t));
    ((x + 1.0) * 160.0, (1.0 - y) * 120.0)
}

/// The brightest channel within a pixel of `(x, y)`; 0 outside the image.
fn arc_lit(px: &[u8], w: u32, h: u32, (x, y): (f32, f32)) -> u8 {
    let mut most = 0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (cx, cy) = (x.round() as i32 + dx, y.round() as i32 + dy);
            if cx < 0 || cy < 0 || cx >= w as i32 || cy >= h as i32 {
                continue;
            }
            let i = ((cy as u32 * w + cx as u32) * 4) as usize;
            most = most.max(px[i]).max(px[i + 1]).max(px[i + 2]);
        }
    }
    most
}

/// A beam across the view (x from 3 to −3 at the origin, 0.25 wide, 24 segments, the soft glow
/// look) with `jitter`, seed `seed`, drawn after ten frames.
fn arc_image(
    jitter: Option<bevy_simple_effects::simple_effects::BeamJitter>,
    seed: u64,
    name: &str,
) -> Shot {
    use bevy_simple_effects::EffectRegistry;
    use bevy_simple_effects::simple_effects::glam::{Vec3 as V, Vec4};
    use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef, Facing, Prop, Strip};
    let (mut app, target) = offscreen_app(arc_camera());
    let mut e = EmitterDef::new("arc")
        .size(Prop::Const(0.25))
        .color(Prop::Const(Vec4::new(2.0, 2.0, 2.0, 1.0)))
        .capacity(64)
        .strip(Strip::Beam {
            to: V::new(-3.0, 0.0, 0.0),
            segments: 24,
        });
    e.offset = V::new(3.0, 0.0, 0.0);
    e.appearance.facing = Facing::Ribbon { max_link: 0.0 };
    e.beam_jitter = jitter;
    app.world_mut()
        .resource_mut::<EffectRegistry>()
        .insert(EffectDef::new("arc_test").emitter(e));
    app.world_mut().spawn((
        ParticleEffect::named("arc_test").with_seed(seed),
        Transform::IDENTITY,
    ));
    offscreen::finish(&mut app);
    for _ in 0..10 {
        offscreen::pump(&mut app).unwrap();
    }
    capture(&mut app, target, Some(name))
}

/// The joints the core gives [`arc_image`]'s beam (a fixed shape: no flicker, no wander).
fn arc_joints(
    jitter: &bevy_simple_effects::simple_effects::BeamJitter,
    seed: u64,
) -> Vec<bevy_simple_effects::simple_effects::beam::BeamJoint> {
    use bevy_simple_effects::simple_effects::beam;
    use bevy_simple_effects::simple_effects::glam::Vec3 as V;
    beam::joints(
        jitter,
        beam::seed(seed as u32, 0),
        0.0,
        V::new(3.0, 0.0, 0.0),
        V::new(-3.0, 0.0, 0.0),
        24,
        64,
    )
}

// spec: SFX-225, SFX-223
#[test]
fn a_jittered_beam_is_drawn_off_its_line_between_its_fixed_ends() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy_simple_effects::simple_effects::BeamJitter;
    let jitter = BeamJitter {
        amplitude: 0.6,
        flicker: 0.0,
        taper: 0.1,
        ..BeamJitter::default()
    };
    let (straight, w, h) = arc_image(None, 7, "arc_straight");
    let (jittered, _, _) = arc_image(Some(jitter), 7, "arc_jittered");
    let joints = arc_joints(&jitter, 7);
    assert_eq!(joints.len(), 25);
    // The band runs through every joint the core gives.
    for (k, j) in joints.iter().enumerate() {
        let at = arc_pixel(j.position);
        assert!(
            arc_lit(&jittered, w, h, at) > 60,
            "joint {k} at {at:?}: {}",
            arc_lit(&jittered, w, h, at)
        );
    }
    // Both ends where the straight beam has them: on the middle row.
    for end in [joints[0].position, joints[24].position] {
        let at = arc_pixel(end);
        assert!((at.1 - 120.0).abs() < 0.01);
        assert!(arc_lit(&straight, w, h, at) > 60 && arc_lit(&jittered, w, h, at) > 60);
    }
    // The joint thrown farthest off the middle row (well beyond the band's 12 px) is dark in
    // the straight beam's image.
    let far = joints
        .iter()
        .map(|j| arc_pixel(j.position))
        .max_by(|a, b| (a.1 - 120.0).abs().total_cmp(&(b.1 - 120.0).abs()))
        .unwrap();
    assert!((far.1 - 120.0).abs() > 14.0, "{far:?}");
    assert!(arc_lit(&straight, w, h, far) < 20);
    // The line between the ends (the middle row): the straight beam lights all of it, the
    // jittered one only where it crosses it (about half of it with this seed).
    let (from, to) = (
        arc_pixel(joints[0].position).0.ceil() as u32 + 2,
        arc_pixel(joints[24].position).0.floor() as u32 - 2,
    );
    let on_line = |img: &[u8]| {
        (from..to)
            .filter(|x| {
                let i = ((120 * w + x) * 4) as usize;
                img[i].max(img[i + 1]).max(img[i + 2]) > 60
            })
            .count() as f32
            / (to - from) as f32
    };
    let (lit_straight, lit_jittered) = (on_line(&straight), on_line(&jittered));
    assert!(lit_straight > 0.98, "{lit_straight}");
    assert!(lit_jittered < 0.7, "{lit_jittered}");
}

// spec: SFX-225, SFX-224
#[test]
fn a_beam_s_branches_are_drawn_as_bands_of_their_own() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy_simple_effects::simple_effects::{BeamBranches, BeamJitter};
    let jitter = BeamJitter {
        amplitude: 0.05,
        flicker: 0.0,
        branches: BeamBranches {
            count: 2,
            length: 0.4,
            angle: 70.0,
            segments: 4,
            width: 1.0,
            brightness: 1.0,
        },
        ..BeamJitter::default()
    };
    /// The distance from `p` to the segment `a`–`b`, in pixels.
    fn away(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
        let (px, py) = (p.0 - a.0, p.1 - a.1);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 {
            ((px * dx + py * dy) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        ((px - dx * t).powi(2) + (py - dy * t).powi(2)).sqrt()
    }
    // A seed whose first branch stands well off the beam on the screen: the middle of the way
    // from the beam's origin to that branch's tip is then far from every band.
    let pick = (1u64..200).find_map(|seed| {
        let joints = arc_joints(&jitter, seed);
        let px: Vec<(f32, f32)> = joints.iter().map(|j| arc_pixel(j.position)).collect();
        let inside = px
            .iter()
            .all(|p| (8.0..312.0).contains(&p.0) && (8.0..232.0).contains(&p.1));
        // The origin is the main line's last joint (24), the first branch's tip the next (25).
        let middle = ((px[24].0 + px[25].0) * 0.5, (px[24].1 + px[25].1) * 0.5);
        let nearest = (0..joints.len() - 1)
            .filter(|i| !joints[*i].cut)
            .map(|i| away(middle, px[i], px[i + 1]))
            .fold(f32::MAX, f32::min);
        (inside && nearest > 20.0).then_some((seed, joints, px, middle))
    });
    let (seed, joints, px, middle) = pick.expect("a seed with a branch standing off the beam");
    assert_eq!(joints.len(), 25 + 2 * 5);
    assert!(joints[24].cut && joints[29].cut);
    let (image, w, h) = arc_image(Some(jitter), seed, "arc_branches");
    // The beam and both branches are drawn: lit at their inner joints.
    for k in (1..24).chain(26..29).chain(31..34) {
        assert!(
            arc_lit(&image, w, h, px[k]) > 60,
            "joint {k} at {:?}: {}",
            px[k],
            arc_lit(&image, w, h, px[k])
        );
    }
    // Nothing joins the beam's origin to the first branch's tip (the cut), where one band
    // through all the joints would run.
    assert!(
        arc_lit(&image, w, h, middle) < 20,
        "{middle:?}: {}",
        arc_lit(&image, w, h, middle)
    );
}

/// Two alpha-blended particles of one emitter on the camera's axis: the older one red and
/// nearer the camera (both fly towards it), the younger blue and farther; the centre pixel.
fn two_on_axis(sort: bool, ortho: bool, name: &str) -> [u8; 3] {
    use bevy_simple_effects::EffectRegistry;
    use bevy_simple_effects::simple_effects::glam::Vec4;
    use bevy_simple_effects::simple_effects::{
        Blend, Burst, Curve, EffectDef, EmitterDef, Input, Interp, ParticleSort, Prop, Shape,
    };
    // The camera on −Z looking at the origin; the particles fly along −Z, towards it.
    let camera = Transform::from_xyz(0.0, 0.0, -6.0).looking_at(Vec3::ZERO, Vec3::Y);
    let (mut app, target) = offscreen_app(camera);
    if ortho {
        let mut q = app.world_mut().query::<&mut Projection>();
        for mut p in q.iter_mut(app.world_mut()) {
            *p = Projection::Orthographic(OrthographicProjection {
                scaling_mode: bevy::camera::ScalingMode::FixedVertical {
                    viewport_height: 4.0,
                },
                ..OrthographicProjection::default_3d()
            });
        }
    }
    // Ages 1 s and 0.5 s of 10: life 0.1 red, 0.05 blue.
    let colour = Curve::from_points(
        Interp::Step,
        &[
            (0.0, Vec4::new(0.0, 0.0, 1.0, 1.0)),
            (0.075, Vec4::new(1.0, 0.0, 0.0, 1.0)),
        ],
    );
    let mut e = EmitterDef::new("pair")
        .rate(Prop::Const(0.0))
        // Straight along −Z.
        .shape(Shape::Cone {
            half_angle: 0.0,
            radius: 0.0,
            inner_angle: 0.0,
            min_distance: 0.0,
            max_distance: 0.0,
            sampling: Default::default(),
        })
        .lifetime(Prop::Const(10.0), 0.0)
        .speed(Prop::Const(1.0), 0.0)
        .size(Prop::Const(1.5))
        .color(Prop::curve(Input::ParticleAgeNorm, colour))
        .capacity(8)
        .burst(Burst {
            time: 0.0,
            count: 1,
            ..Burst::default()
        })
        .burst(Burst {
            time: 0.5,
            count: 1,
            ..Burst::default()
        });
    e.appearance.blend = Blend::Alpha;
    if sort {
        e.appearance.sort = ParticleSort::BackToFront;
    }
    app.world_mut()
        .resource_mut::<EffectRegistry>()
        .insert(EffectDef::new("pair_test").emitter(e));
    app.world_mut()
        .spawn((ParticleEffect::named("pair_test"), Transform::IDENTITY));
    offscreen::finish(&mut app);
    // One second at 60 frames a second.
    for _ in 0..60 {
        offscreen::pump(&mut app).unwrap();
    }
    let (px, w, h) = capture(&mut app, target, Some(name));
    let i = (((h / 2) * w + w / 2) * 4) as usize;
    [px[i], px[i + 1], px[i + 2]]
}

// spec: SFX-186, SFX-187
#[test]
fn a_sorted_emitter_draws_its_nearer_particle_over_the_farther() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    for ortho in [false, true] {
        // In the pool's order the older (nearer) one is drawn first, the farther over it.
        let [r, _, b] = two_on_axis(false, ortho, &format!("pair_unsorted_{ortho}"));
        assert!(b > 100 && r < b / 4, "unsorted {ortho}: {r} {b}");
        // Back to front: the nearer red one over the blue.
        let [r, _, b] = two_on_axis(true, ortho, &format!("pair_sorted_{ortho}"));
        assert!(r > 100 && b < r / 4, "sorted {ortho}: {r} {b}");
    }
}

/// Each draw's `DrawSorted` by emitter.
fn draws_sorted(app: &mut App) -> Vec<(usize, bool)> {
    use bevy_simple_effects::{DrawSorted, EmitterDraw};
    let mut q = app.world_mut().query::<(&EmitterDraw, &DrawSorted)>();
    let mut v: Vec<(usize, bool)> = q.iter(app.world()).map(|(d, s)| (d.emitter, s.0)).collect();
    v.sort();
    v
}

// spec: SFX-187
#[test]
fn only_a_sorting_emitter_that_is_not_a_ribbon_is_uploaded_sorted_and_only_with_a_camera() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy_simple_effects::EffectRegistry;
    use bevy_simple_effects::simple_effects::{EffectDef, EmitterDef, Facing, ParticleSort, Prop};
    let camera = Transform::from_xyz(0.0, 0.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y);
    let (mut app, _) = offscreen_app(camera);
    let emitter = |name: &str, sort: bool, ribbon: bool| {
        let mut e = EmitterDef::new(name).rate(Prop::Const(30.0));
        if sort {
            e.appearance.sort = ParticleSort::BackToFront;
        }
        if ribbon {
            e.appearance.facing = Facing::Ribbon { max_link: 0.0 };
        }
        e
    };
    app.world_mut().resource_mut::<EffectRegistry>().insert(
        EffectDef::new("sorted_draws")
            .emitter(emitter("plain", false, false))
            .emitter(emitter("sorted", true, false))
            .emitter(emitter("ribbon", true, true)),
    );
    app.world_mut()
        .spawn((ParticleEffect::named("sorted_draws"), Transform::IDENTITY));
    offscreen::finish(&mut app);
    for _ in 0..10 {
        offscreen::pump(&mut app).unwrap();
    }
    assert_eq!(draws_sorted(&mut app), [(0, false), (1, true), (2, false)]);
    // Without a camera nothing is sorted: the pool's order.
    let mut q = app.world_mut().query_filtered::<Entity, With<Camera>>();
    let cams: Vec<Entity> = q.iter(app.world()).collect();
    for c in cams {
        app.world_mut().despawn(c);
    }
    for _ in 0..3 {
        offscreen::pump(&mut app).unwrap();
    }
    assert_eq!(draws_sorted(&mut app), [(0, false), (1, false), (2, false)]);
}

/// The mean of each channel over the 11 × 11 pixels around the world point `(x, y, 0)` as the
/// camera of [`front_camera`] sees it in a 320 × 240 image.
fn mean_at(px: &[u8], w: u32, x: f32, y: f32) -> [f32; 3] {
    // 45° of vertical view from 6 units away: 2.485 units up to the top edge, 120 pixels.
    let scale = 120.0 / (6.0 * (std::f32::consts::FRAC_PI_8).tan());
    let (cx, cy) = (160.0 + x * scale, 120.0 - y * scale);
    let mut sum = [0.0f32; 3];
    for dy in -5..=5 {
        for dx in -5..=5 {
            let i = (((cy as i32 + dy) as u32 * w + (cx as i32 + dx) as u32) * 4) as usize;
            for c in 0..3 {
                sum[c] += f32::from(px[i + c]);
            }
        }
    }
    sum.map(|s| s / 121.0)
}

fn front_camera() -> Transform {
    Transform::from_xyz(0.0, 0.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y)
}

// spec: SFX-238
#[test]
fn two_entities_of_one_definition_are_drawn_each_in_its_own_colour() {
    use bevy_simple_effects::simple_effects::glam::Vec4;
    use bevy_simple_effects::simple_effects::{Control, ControlTarget, EffectDef, EmitterDef};
    use bevy_simple_effects::{EffectControls, SimpleEffectsApp};
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // One definition: a still, pale orb (one particle that stays) with a colour control.
    let orb = EffectDef::new("orb")
        .emitter(
            EmitterDef::new("orb")
                .rate(0.0)
                .burst(bevy_simple_effects::simple_effects::Burst {
                    time: 0.0,
                    count: 1,
                    ..Default::default()
                })
                .capacity(4)
                .lifetime(1000.0, 0.0)
                .speed(0.0, 0.0)
                .size(1.4)
                .color(Vec4::new(0.6, 0.6, 0.6, 1.0)),
        )
        .control(
            Control::color("color", "Colour", Vec3::ONE)
                .target(ControlTarget::set("effect.quick.color")),
        );
    let (mut app, target) = offscreen_app(front_camera());
    app.register_effect(orb);
    let red = app
        .world_mut()
        .spawn((
            ParticleEffect::named("orb"),
            EffectControls::new().color("color", Vec3::X),
            Transform::from_xyz(-2.0, 0.0, 0.0),
        ))
        .id();
    app.world_mut().spawn((
        ParticleEffect::named("orb"),
        EffectControls::new().color("color", Vec3::Y),
        Transform::from_xyz(2.0, 0.0, 0.0),
    ));
    // And one as the definition has it.
    app.world_mut().spawn((
        ParticleEffect::named("orb"),
        Transform::from_xyz(0.0, 0.0, 0.0),
    ));
    offscreen::finish(&mut app);
    for _ in 0..40 {
        offscreen::pump(&mut app).unwrap();
    }
    let (px, w, _) = capture(&mut app, target.clone(), Some("se22_two_colours"));
    let (left, middle, right) = (
        mean_at(&px, w, -2.0, 0.0),
        mean_at(&px, w, 0.0, 0.0),
        mean_at(&px, w, 2.0, 0.0),
    );
    let only = |m: [f32; 3], c: usize| m[c] > 80.0 && (0..3).all(|o| o == c || m[c] > 2.5 * m[o]);
    assert!(only(left, 0), "red on the left: {left:?}");
    assert!(only(right, 1), "green on the right: {right:?}");
    assert!(
        middle[0] > 80.0
            && (middle[0] - middle[1]).abs() < 20.0
            && (middle[0] - middle[2]).abs() < 20.0,
        "as the definition has it in the middle: {middle:?}"
    );
    // The red one turns blue while it runs: the next frames draw it blue.
    app.world_mut().get_mut::<EffectControls>(red).unwrap().set(
        "color",
        bevy_simple_effects::EffectControlValue::Color(Vec3::Z),
    );
    for _ in 0..3 {
        offscreen::pump(&mut app).unwrap();
    }
    let (px, w, _) = capture(&mut app, target, Some("se22_two_colours_changed"));
    let left = mean_at(&px, w, -2.0, 0.0);
    assert!(only(left, 2), "blue now: {left:?}");
    assert!(only(mean_at(&px, w, 2.0, 0.0), 1), "still green");
}

// spec: SFX-238
#[test]
fn a_beam_whose_end_follows_a_target_entity_is_drawn_to_it() {
    use bevy_simple_effects::simple_effects::glam::Vec4;
    use bevy_simple_effects::simple_effects::{
        EffectDef, EmitterDef, Facing, FollowPoint, Prop, Strip,
    };
    use bevy_simple_effects::{EffectTargets, SimpleEffectsApp};
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // A beam from the entity's origin, authored straight up; its end follows target 0.
    let mut e = EmitterDef::new("beam")
        .size(Prop::Const(0.4))
        .color(Prop::Const(Vec4::new(1.0, 0.6, 0.2, 1.0)))
        .capacity(32)
        .strip(Strip::Beam {
            to: bevy_simple_effects::simple_effects::glam::Vec3::new(0.0, 2.0, 0.0),
            segments: 16,
        })
        .follow(FollowPoint::BeamEnd, 0);
    e.appearance.facing = Facing::Ribbon { max_link: 0.0 };
    let (mut app, target) = offscreen_app(front_camera());
    app.register_effect(EffectDef::new("reach").emitter(e));
    let goal = app
        .world_mut()
        .spawn(Transform::from_xyz(2.0, 0.0, 0.0))
        .id();
    // The effect entity is turned: its authored end would be elsewhere, the target is not.
    let beam = app
        .world_mut()
        .spawn((
            ParticleEffect::named("reach"),
            EffectTargets::entity(goal),
            Transform::from_rotation(Quat::from_rotation_z(0.4)),
        ))
        .id();
    offscreen::finish(&mut app);
    for _ in 0..10 {
        offscreen::pump(&mut app).unwrap();
    }
    let lit = |px: &[u8], w: u32, x: f32, y: f32| {
        let m = mean_at(px, w, x, y);
        m[0].max(m[1]).max(m[2])
    };
    // Where the authored end runs to, turned by the entity: (−sin 0.4, cos 0.4) · 1.
    let (ax, ay) = (-(0.4f32).sin(), (0.4f32).cos());
    // To the target on the right: bright along +X, dark to the left and where the authored
    // beam would be.
    let (px, w, _) = capture(&mut app, target.clone(), Some("se22_beam_to_target"));
    assert!(lit(&px, w, 1.0, 0.0) > 60.0, "{}", lit(&px, w, 1.0, 0.0));
    assert!(lit(&px, w, -1.0, 0.0) < 10.0);
    assert!(lit(&px, w, ax, ay) < 10.0);
    // The target moves down and left: the beam is drawn to where it is now.
    app.world_mut()
        .get_mut::<Transform>(goal)
        .unwrap()
        .translation = Vec3::new(-2.0, -1.0, 0.0);
    for _ in 0..3 {
        offscreen::pump(&mut app).unwrap();
    }
    let (px, w, _) = capture(&mut app, target.clone(), Some("se22_beam_target_moved"));
    assert!(
        lit(&px, w, -1.0, -0.5) > 60.0,
        "{}",
        lit(&px, w, -1.0, -0.5)
    );
    assert!(lit(&px, w, 1.0, 0.0) < 10.0);
    assert!(lit(&px, w, ax, ay) < 10.0);
    // No target: the authored end, through the entity's transform.
    app.world_mut()
        .entity_mut(beam)
        .insert(EffectTargets::default());
    for _ in 0..3 {
        offscreen::pump(&mut app).unwrap();
    }
    let (px, w, _) = capture(&mut app, target, Some("se22_beam_authored"));
    assert!(lit(&px, w, ax, ay) > 60.0, "{}", lit(&px, w, ax, ay));
    assert!(lit(&px, w, -1.0, -0.5) < 10.0);
    assert!(lit(&px, w, 1.0, 0.0) < 10.0);
}

// spec: SFX-276
#[test]
fn entities_of_a_varied_definition_are_drawn_in_their_variants_and_exact_ones_alike() {
    use bevy_simple_effects::simple_effects::glam::Vec4;
    use bevy_simple_effects::simple_effects::{
        Control, ControlTarget, ControlValues, EffectDef, EmitterDef, Vary, quick,
    };
    use bevy_simple_effects::{EffectControls, SimpleEffectsApp};
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // A still orange orb whose colour control turns its hue by up to 90 degrees per instance.
    let orb = EffectDef::new("orb")
        .emitter(
            EmitterDef::new("orb")
                .rate(0.0)
                .burst(bevy_simple_effects::simple_effects::Burst {
                    time: 0.0,
                    count: 1,
                    ..Default::default()
                })
                .capacity(4)
                .lifetime(1000.0, 0.0)
                .speed(0.0, 0.0)
                .size(1.0)
                // Its own colour the control's default (as the presets have it): at the
                // default the control changes nothing.
                .color(Vec4::new(0.9, 0.36, 0.09, 1.0)),
        )
        .control(
            Control::color("color", "Colour", Vec3::new(1.0, 0.4, 0.1))
                .target(ControlTarget::set("effect.quick.color"))
                .vary(Vary::color(90.0, 0.0)),
        );
    // Two seeds whose variants turn the hue fully one way and the other.
    let share = |seed: u64| {
        let v = quick::variant(&orb, seed, &ControlValues::new()).unwrap();
        quick::level("color", quick::part::HUE, v, orb.variants)
    };
    let one_way = (0..100u64).find(|s| share(*s) == -1.0).unwrap();
    let other = (0..100u64).find(|s| share(*s) == 1.0).unwrap();
    let (mut app, target) = offscreen_app(front_camera());
    app.register_effect(orb);
    for (seed, exact, x, y) in [
        (one_way, false, -1.6, 1.2),
        (other, false, 1.6, 1.2),
        (one_way, true, -1.6, -1.2),
        (other, true, 1.6, -1.2),
    ] {
        let controls = if exact {
            EffectControls::new().exact()
        } else {
            EffectControls::new()
        };
        app.world_mut().spawn((
            ParticleEffect::named("orb").with_seed(seed),
            controls,
            Transform::from_xyz(x, y, 0.0),
        ));
    }
    offscreen::finish(&mut app);
    for _ in 0..40 {
        offscreen::pump(&mut app).unwrap();
    }
    let (px, w, _) = capture(&mut app, target, Some("se30_variants"));
    let (a, b) = (mean_at(&px, w, -1.6, 1.2), mean_at(&px, w, 1.6, 1.2));
    let (ea, eb) = (mean_at(&px, w, -1.6, -1.2), mean_at(&px, w, 1.6, -1.2));
    let lit = |m: [f32; 3]| m.iter().cloned().fold(0.0, f32::max) > 60.0;
    assert!(
        lit(a) && lit(b) && lit(ea) && lit(eb),
        "{a:?} {b:?} {ea:?} {eb:?}"
    );
    let apart = |p: [f32; 3], q: [f32; 3]| (0..3).map(|c| (p[c] - q[c]).abs()).fold(0.0, f32::max);
    // The two variants: hues 180 degrees apart.
    assert!(apart(a, b) > 60.0, "the variants differ: {a:?} {b:?}");
    // Exact: both the definition's orange, whatever their seeds.
    assert!(apart(ea, eb) < 6.0, "exact ones alike: {ea:?} {eb:?}");
    assert!(ea[0] > ea[1] && ea[1] > ea[2], "orange: {ea:?}");
}

/// The particle buffers Bevy was told were modified, each frame (SFX-284).
#[derive(Resource, Default)]
pub(crate) struct Modified(pub Vec<AssetId<bevy_simple_effects::compat::ShaderBuffer>>);

pub(crate) fn note_modified(
    mut events: MessageReader<AssetEvent<bevy_simple_effects::compat::ShaderBuffer>>,
    mut modified: ResMut<Modified>,
) {
    for event in events.read() {
        if let AssetEvent::Modified { id } = event {
            modified.0.push(*id);
        }
    }
}

/// An offscreen app with `def` placed (seed 1) and the modified buffers noted; the effect.
fn pulse_app(def: simple_effects::EffectDef) -> (App, Entity) {
    let (mut app, _) = offscreen_app(side_camera());
    app.init_resource::<Modified>()
        .add_systems(Last, note_modified)
        .register_effect(def.clone());
    let fx = app
        .world_mut()
        .spawn((
            ParticleEffect::named(def.name).with_seed(1),
            Transform::IDENTITY,
        ))
        .id();
    offscreen::finish(&mut app);
    (app, fx)
}

/// A CPU emitter that bursts every half second, its particles living 0.1 s.
fn pulse() -> simple_effects::EmitterDef {
    simple_effects::EmitterDef::new("pulse")
        .rate(0.0)
        .burst(simple_effects::Burst {
            time: 0.0,
            count: 20,
            repeat: Some(0.5),
            ..Default::default()
        })
        .lifetime(0.1, 0.0)
        .speed(1.0, 0.0)
        .capacity(64)
}

// spec: SFX-284
#[test]
fn a_sleeping_draw_uploads_nothing_and_a_waking_one_once() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let (mut app, fx) = pulse_app(simple_effects::EffectDef::new("pulse").emitter(pulse()));
    offscreen::pump(&mut app).unwrap();
    let draw = app
        .world()
        .get::<bevy_simple_effects::EmitterDraws>(fx)
        .unwrap()
        .iter()
        .next()
        .unwrap();
    let id = app
        .world()
        .get::<bevy_simple_effects::ParticleBuffer>(draw)
        .unwrap()
        .buffer
        .id();
    let writes = |app: &App| {
        app.world()
            .resource::<bevy_simple_effects::compat::shared::SharedUpload>()
            .frames()
    };
    let (mut idle, mut busy) = (0, 0);
    for _ in 0..80 {
        app.world_mut().resource_mut::<Modified>().0.clear();
        let before = writes(&app);
        offscreen::pump(&mut app).unwrap();
        let count = app
            .world()
            .get::<bevy_simple_effects::EffectState>(fx)
            .unwrap()
            .0
            .batches()[0]
            .count;
        let sent = writes(&app) - before;
        assert_eq!(
            sent,
            u64::from(count > 0),
            "{count} particles, {sent} uploads"
        );
        assert!(!app.world().resource::<Modified>().0.contains(&id));
        idle += usize::from(count == 0);
        busy += usize::from(count > 0);
    }
    assert!(idle > 40 && busy > 10, "{idle} idle frames, {busy} busy");
}

// spec: SFX-284, SFX-179
#[test]
fn only_a_draw_drawn_smaller_carries_its_resolution() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy_simple_effects::compat::low_res::DrawResolution;
    let mut half = pulse().rate(30.0).lifetime(1.0, 0.0);
    half.name = "half".into();
    half.appearance.resolution = simple_effects::Resolution::Half;
    let mut def = simple_effects::EffectDef::new("halves")
        .emitter(pulse().rate(30.0).lifetime(1.0, 0.0))
        .emitter(half);
    let (mut app, fx) = pulse_app(def.clone());
    for _ in 0..5 {
        offscreen::pump(&mut app).unwrap();
    }
    let draws: Vec<Entity> = app
        .world()
        .get::<bevy_simple_effects::EmitterDraws>(fx)
        .unwrap()
        .iter()
        .collect();
    let resolution = |app: &App, d: Entity| app.world().get::<DrawResolution>(d).copied();
    assert_eq!(
        resolution(&app, draws[0]),
        None,
        "full size: none (read as 1)"
    );
    assert_eq!(resolution(&app, draws[1]), Some(DrawResolution(2)));
    // Back to full size: taken away.
    def.emitters[1].appearance.resolution = simple_effects::Resolution::Full;
    app.register_effect(def);
    for _ in 0..3 {
        offscreen::pump(&mut app).unwrap();
    }
    assert_eq!(resolution(&app, draws[1]), None);
}

/// A burst of glowing particles at 0 that live 2 s, on the CPU and (a second emitter) on the
/// GPU: what a warm-up compiles and a fire shows at once.
fn flash() -> simple_effects::EffectDef {
    let glow = |name: &str| {
        simple_effects::EmitterDef::new(name)
            .rate(0.0)
            .burst(simple_effects::Burst {
                time: 0.0,
                count: 200,
                ..Default::default()
            })
            .lifetime(2.0, 0.0)
            .speed(0.6, 0.0)
            .size(0.25)
            .capacity(256)
    };
    let mut def = simple_effects::EffectDef::new("flash")
        .emitter(glow("cpu"))
        .emitter(glow("gpu").simulation(simple_effects::Simulation::Gpu));
    def.duration = Some(2.5);
    def
}

/// The draws of effect `fx`.
fn draws_of(app: &App, fx: Entity) -> Vec<Entity> {
    app.world()
        .get::<bevy_simple_effects::EmitterDraws>(fx)
        .map(|d| d.iter().collect())
        .unwrap_or_default()
}

// spec: SFX-290, SFX-291
#[test]
fn a_warm_up_compiles_the_draws_pipelines_so_the_first_fire_is_drawn() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy_simple_effects::{
        EffectIdle, EffectPool, EffectWarmUp, FireEffect, PoolMembers, effects_warm,
    };
    let (mut app, target) = offscreen_app(side_camera());
    app.register_effect(flash());
    let pool = app.world_mut().spawn(EffectPool::named("flash", 2)).id();
    offscreen::finish(&mut app);
    let ready = app.world_mut().register_system(effects_warm);
    offscreen::pump(&mut app).unwrap();
    let members: Vec<Entity> = app
        .world()
        .get::<PoolMembers>(pool)
        .unwrap()
        .iter()
        .collect();
    // Warming: idle, yet their draws are drawn (empty).
    assert!(!app.world_mut().run_system(ready).unwrap());
    for &m in &members {
        assert!(app.world().get::<EffectIdle>(m).is_some());
        for d in draws_of(&app, m) {
            assert_eq!(
                app.world().get::<Visibility>(d),
                Some(&Visibility::Inherited)
            );
        }
    }
    let mut frames = 1;
    while !app.world_mut().run_system(ready).unwrap() {
        offscreen::pump(&mut app).unwrap();
        frames += 1;
        assert!(frames < 300, "warm within 300 frames");
    }
    eprintln!("warm after {frames} frames");
    // Warm (the render world runs on its own thread: what it compiled shows in the fire
    // below): the warm-up gone, and the draws sleep.
    for &m in &members {
        assert!(app.world().get::<EffectWarmUp>(m).is_none());
    }
    offscreen::pump(&mut app).unwrap();
    for &m in &members {
        for d in draws_of(&app, m) {
            assert_eq!(app.world().get::<Visibility>(d), Some(&Visibility::Hidden));
        }
    }
    // Fired, the very next frame draws it.
    let dark = capture(&mut app, target.clone(), None);
    assert_eq!(bright(&dark.0, 20), 0, "nothing drawn while idle");
    app.world_mut()
        .trigger(FireEffect::new(pool, Transform::from_xyz(0.0, 0.0, -2.5)));
    let lit = capture(&mut app, target, Some("warm_fire"));
    assert!(bright(&lit.0, 20) > 50, "the first fired frame is drawn");
}

// spec: SFX-290
#[test]
fn an_effect_no_camera_sees_stays_warming_and_drawn() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy::camera::visibility::RenderLayers;
    use bevy_simple_effects::{EffectIdle, EffectWarmUp};
    let (mut app, _) = offscreen_app(side_camera());
    app.register_effect(flash());
    // On a layer the camera does not see, idle and hidden.
    let fx = app
        .world_mut()
        .spawn((
            ParticleEffect::named("flash"),
            EffectWarmUp,
            EffectIdle,
            Visibility::Hidden,
            RenderLayers::layer(5),
        ))
        .id();
    offscreen::finish(&mut app);
    for _ in 0..30 {
        offscreen::pump(&mut app).unwrap();
    }
    assert!(
        app.world().get::<EffectWarmUp>(fx).is_some(),
        "still warming"
    );
    let list = draws_of(&app, fx);
    assert_eq!(list.len(), 2);
    for d in list {
        assert_eq!(
            app.world().get::<Visibility>(d),
            Some(&Visibility::Inherited)
        );
        let warm = app.world().get::<bevy_simple_effects::DrawWarmUp>(d);
        assert_eq!(warm, Some(&bevy_simple_effects::DrawWarmUp::default()));
    }
}

// spec: SFX-291
#[test]
fn a_warming_draw_whose_material_is_remade_waits_for_it_again() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy_simple_effects::{DrawWarmUp, EffectWarmUp, RemakeMaterial};
    let (mut app, _) = offscreen_app(side_camera());
    app.register_effect(flash());
    let fx = app
        .world_mut()
        .spawn((ParticleEffect::named("flash"), EffectWarmUp))
        .id();
    offscreen::finish(&mut app);
    let ready = |app: &App, d: Entity| app.world().get::<DrawWarmUp>(d).is_some_and(|w| w.ready);
    // To the frame whose extraction marked every draw ready (the next update takes the warm-up).
    let mut frames = 0;
    loop {
        offscreen::pump(&mut app).unwrap();
        frames += 1;
        assert!(
            app.world().get::<EffectWarmUp>(fx).is_some(),
            "not warm yet"
        );
        let list = draws_of(&app, fx);
        if list.len() == 2 && list.iter().all(|&d| ready(&app, d)) {
            break;
        }
        assert!(frames < 300, "ready within 300 frames");
    }
    // One draw's material made again: what made it ready was its old material's.
    let first = draws_of(&app, fx)[0];
    app.world_mut().entity_mut(first).insert(RemakeMaterial);
    offscreen::pump(&mut app).unwrap();
    assert!(
        app.world().get::<EffectWarmUp>(fx).is_some(),
        "still warming"
    );
    assert_eq!(
        app.world().get::<DrawWarmUp>(first),
        Some(&DrawWarmUp::default()),
        "not ready, and the extraction that read the old caches skipped"
    );
    // Warm again once the new material's pipelines are.
    let mut frames = 0;
    while app.world().get::<EffectWarmUp>(fx).is_some() {
        offscreen::pump(&mut app).unwrap();
        frames += 1;
        assert!(frames < 300, "warm within 300 frames");
    }
}

// spec: SFX-290
#[test]
fn a_warm_up_does_not_need_the_effect_in_view() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy_simple_effects::{EffectPool, effects_warm};
    // The camera looks away from the origin, where the pool's members stand.
    let away = Transform::from_xyz(0.0, 0.0, 10.0).looking_at(Vec3::new(0.0, 0.0, 30.0), Vec3::Y);
    let (mut app, _) = offscreen_app(away);
    app.register_effect(flash());
    app.world_mut().spawn(EffectPool::named("flash", 2));
    offscreen::finish(&mut app);
    let ready = app.world_mut().register_system(effects_warm);
    let mut frames = 0;
    loop {
        offscreen::pump(&mut app).unwrap();
        frames += 1;
        if app.world_mut().run_system(ready).unwrap() {
            break;
        }
        assert!(frames < 300, "warm within 300 frames though out of view");
    }
}

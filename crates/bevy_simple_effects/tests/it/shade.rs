//! The shade stack drawn (spec docs/spec.md SFX-323): the shader repeats the core, and a still
//! particle's pixels are what `simple_effects::shade` predicts. The drawing tests need a GPU:
//! they run with `FL_GPU_TESTS=1` (`just test-gpu`), skip otherwise.

use bevy::prelude::*;
use bevy::render::view::{DebandDither, Tonemapping};
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::compat::offscreen::{self, RenderTarget, Screenshot, ScreenshotCaptured};
use bevy_simple_effects::mesh_particles::ShadeMeshMaterial;
use bevy_simple_effects::simple_effects::curve::Curve;
use bevy_simple_effects::simple_effects::glam::{Vec2 as V2, Vec4 as V4};
use bevy_simple_effects::simple_effects::shade::{
    self, Coords, Erosion, FBM_QUANTILES, Layer, Mask, Op, Shade, ShadeInput, Source,
};
use bevy_simple_effects::simple_effects::{Burst, EffectDef, EmitterDef, Input, Prop};
use bevy_simple_effects::{
    EffectState, ParticleEffect, ParticleMaterial, ShadeMaterial, ShadeUniform, SimpleEffectsApp,
    SimpleEffectsPlugin,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const SHADER: &str = include_str!("../../src/looks/shade.wesl");

pub(crate) fn gpu() -> bool {
    std::env::var_os("FL_GPU_TESTS").is_some()
}

// spec: SFX-323
#[test]
fn the_shader_holds_the_cores_numbers() {
    // The noise's quantiles, in the shader's table.
    let table = SHADER
        .split("array<f32, 33>(")
        .nth(1)
        .and_then(|r| r.split(')').next())
        .expect("the quantiles' table");
    let numbers: Vec<f32> = table
        .split(',')
        .filter_map(|n| n.trim().parse().ok())
        .collect();
    assert_eq!(numbers, FBM_QUANTILES);
    for (name, v) in [
        ("MAX_LAYERS: u32 = ", shade::MAX_LAYERS),
        ("HEAD: u32 = ", shade::HEAD_VEC4S),
        ("LAYER: u32 = ", shade::LAYER_VEC4S),
        ("RAMP_AT: u32 = ", shade::RAMP_AT),
        ("RAMP_SAMPLES: u32 = ", shade::RAMP_SAMPLES),
    ] {
        assert!(SHADER.contains(&format!("{name}{v}u;")), "{name}{v}");
    }
    assert!(SHADER.contains(&format!("array<vec4<f32>, {}>", shade::PACKED_VEC4S)));
    assert!(SHADER.contains(&format!("SEED_RANGE: f32 = {:.1};", shade::SEED_RANGE)));
    // Every core function the shader repeats is named in it.
    for f in [
        "value_noise",
        "fbm",
        "gradient_noise",
        "ridged",
        "equalize",
        "cells",
        "hexagons",
        "source",
        "combine",
        "ease",
        "layer_coords",
        "stack_value",
        "erosion_terms",
        "mask",
        "ramp",
        "evaluate_packed",
    ] {
        assert!(
            SHADER.contains(&format!("simple_effects::shade::{f}")),
            "{f}"
        );
    }
}

// spec: SFX-323
#[test]
fn the_uniform_is_the_packed_stack_with_its_erode_channel() {
    let stack = Shade::default().erosion(Erosion::default());
    let plain = EmitterDef::new("e");
    let u = ShadeUniform::new(&stack, &plain);
    let p = shade::pack(&stack, None);
    assert_eq!(u.v.map(|v| v.to_array()), p);
    assert_eq!(u.v[2].z, -1.0);
    let channels = EmitterDef::new("e")
        .custom("heat", V4::ZERO)
        .custom(shade::ERODE_CHANNEL, V4::splat(0.3));
    let u = ShadeUniform::new(&stack, &channels);
    assert_eq!(u.v[2].z, 1.0);
    assert_eq!(u.v.map(|v| v.to_array()), shade::pack(&stack, Some(1)));
}

/// The camera's distance and the image: 320 × 240, 45° of vertical view.
pub(crate) const DISTANCE: f32 = 6.0;
/// Pixels per world unit at the particle's plane.
pub(crate) fn scale() -> f32 {
    120.0 / (DISTANCE * std::f32::consts::FRAC_PI_8.tan())
}

/// The particle's size: its quad 4 units across, about 190 pixels.
pub(crate) const SIZE: f32 = 4.0;

/// A still particle of `stack` at the origin, in `color`, with `channels`.
pub(crate) fn still(stack: Shade, color: V4, channels: &[(&str, V4)]) -> EffectDef {
    let mut e = EmitterDef::new("s")
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count: 1,
            ..Default::default()
        })
        .capacity(4)
        .lifetime(1000.0, 0.0)
        .speed(0.0, 0.0)
        .size(SIZE)
        .color(color)
        .shade(stack);
    for (name, v) in channels {
        e = e.custom(*name, *v);
    }
    EffectDef::new("shaded").emitter(e)
}

pub(crate) type Shot = (Vec<u8>, u32, u32);

/// `def` drawn 20 frames (then held still) into a 320 × 240 image over black, with no tonemapping or dither
/// (pixels are the sRGB of the linear colour); `wall` adds an unlit black wall behind the
/// right half at `z` = `-wall` and the camera's depth prepass. Returns the image and the
/// particle's (seed, age).
pub(crate) fn draw(def: EffectDef, wall: Option<f32>, name: &str) -> (Shot, u32, f32) {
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
        Tonemapping::None,
        DebandDither::Disabled,
        Transform::from_xyz(0.0, 0.0, DISTANCE).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    if let Some(z) = wall {
        camera.insert(bevy::core_pipeline::prepass::DepthPrepass);
        let mesh = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Rectangle::new(10.0, 10.0));
        let material = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color: Color::BLACK,
                unlit: true,
                ..default()
            });
        app.world_mut().spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::from_xyz(5.0, 0.0, -z),
        ));
    }
    app.register_effect(def);
    let effect = app
        .world_mut()
        .spawn((
            ParticleEffect::named("shaded").with_seed(3),
            Transform::IDENTITY,
        ))
        .id();
    offscreen::finish(&mut app);
    for _ in 0..20 {
        offscreen::pump(&mut app).unwrap();
    }
    // Time stands still from here: the frame captured draws the ages read below.
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    for _ in 0..3 {
        offscreen::pump(&mut app).unwrap();
    }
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
        offscreen::pump(&mut app).unwrap();
        if shot.lock().unwrap().is_some() {
            break;
        }
    }
    let state = app.world().get::<EffectState>(effect).unwrap();
    let pool = state.0.pool(0);
    assert_eq!(pool.seed.len(), 1, "one particle");
    assert!(pool.position[0].length() < 1e-6, "at the origin");
    let (seed, age) = (pool.seed[0], pool.age[0]);
    // The draw's material holds the stack as the core packs it.
    let stack = state.0.running().emitters[0]
        .appearance
        .shade
        .clone()
        .unwrap();
    let emitter = state.0.running().emitters[0].clone();
    let want = ShadeUniform::new(&stack, &emitter);
    let packed = if emitter.appearance.mesh.is_some() {
        // SFX-326: a mesh emitter's shaded material.
        app.world()
            .resource::<Assets<ShadeMeshMaterial>>()
            .iter()
            .any(|(_, m)| m.shade == want)
    } else {
        app.world()
            .resource::<Assets<ParticleMaterial<ShadeMaterial>>>()
            .iter()
            .any(|(_, m)| m.extension.shade == want)
    };
    assert!(packed, "the draw's material is the packed stack");
    let got = shot.lock().unwrap().take();
    (got.expect("no screenshot captured"), seed, age)
}

pub(crate) fn srgb(linear: f32) -> f32 {
    let c = linear.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Compares the image with the core's prediction at every 4th pixel of the particle's quad:
/// the share within 3/255 in every channel, and the largest difference.
fn compare(
    shot: &Shot,
    stack: &Shade,
    inp: ShadeInput,
    erode: bool,
    gap: impl Fn(f32) -> f32,
) -> (f32, f32) {
    let (px, w, _) = shot;
    let packed = shade::pack(stack, erode.then_some(0));
    let k = scale();
    let (mut ok, mut n, mut worst) = (0usize, 0usize, 0.0f32);
    for py in (0..240).step_by(4) {
        for pxi in (0..320).step_by(4) {
            let x = (pxi as f32 + 0.5 - 160.0) / k;
            let y = (120.0 - (py as f32 + 0.5)) / k;
            let uv = V2::new(x / SIZE + 0.5, y / SIZE + 0.5);
            // Leave out the quad's border pixels (partly covered).
            if !(0.01..0.99).contains(&uv.x) || !(0.01..0.99).contains(&uv.y) {
                continue;
            }
            let want = shade::evaluate_packed(
                &packed,
                &ShadeInput {
                    uv,
                    gap: gap(x),
                    ..inp
                },
            );
            let i = ((py * w + pxi) * 4) as usize;
            let mut fine = true;
            for c in 0..3 {
                let got = f32::from(px[i + c]) / 255.0;
                let d = (got - srgb(want[c])).abs();
                worst = worst.max(d);
                fine &= d <= 3.0 / 255.0;
            }
            ok += usize::from(fine);
            n += 1;
        }
    }
    (ok as f32 / n as f32, worst)
}

/// A pinned case: its name, stack, colour and channels.
type Case = (&'static str, Shade, V4, Vec<(&'static str, V4)>);

/// The stacks the drawing is pinned on, each with its colour and channels.
fn cases() -> Vec<Case> {
    let fire_ramp = Prop::Curve {
        input: Input::ParticleAgeNorm,
        curve: Curve::linear(&[
            (0.0, V4::new(0.1, 0.0, 0.0, 1.0)),
            (0.5, V4::new(1.0, 0.4, 0.05, 1.0)),
            (1.0, V4::new(1.0, 1.0, 0.8, 1.0)),
        ]),
    };
    vec![
        // The default: equalised noise in a soft circle, seeded.
        (
            "shade_default",
            Shade::default(),
            V4::new(1.0, 0.6, 0.3, 1.0),
            vec![],
        ),
        // A polar swirl: twisted stripes screened with cells, levels, a fire ramp.
        (
            "shade_polar",
            Shade::layers([
                Layer {
                    twist: 0.6,
                    ..Layer::new(Source::Stripes).scale(6.0, 1.0)
                },
                Layer::new(Source::Cells)
                    .scale(5.0, 3.0)
                    .op(Op::Screen)
                    .levels(0.1, 0.9),
            ])
            .coords(Coords::Polar)
            .ramp(fire_ramp.clone()),
            V4::ONE,
            vec![],
        ),
        // Flowing noise dissolving at 0.45 with a blue edge, solid, unseeded.
        (
            "shade_eroded",
            Shade::layers([Layer {
                flow: 0.4,
                ..Layer::new(Source::Noise).scale(4.0, 4.0)
            }])
            .seeded(false)
            .erosion(Erosion {
                from: 0.45,
                to: 0.45,
                softness: 0.05,
                edge: 0.08,
                edge_color: V4::new(0.2, 0.6, 1.0, 1.0),
                solid: true,
                ..Default::default()
            }),
            V4::new(1.0, 0.8, 0.5, 1.0),
            vec![],
        ),
        // Ridged energy veins over a dim noise, through an icy ramp.
        (
            "shade_ridged",
            Shade::layers([
                Layer::new(Source::Ridged).scale(3.0, 3.0).pan(0.0, 0.2),
                Layer::new(Source::Noise)
                    .scale(2.0, 2.0)
                    .op(Op::Max)
                    .levels(0.0, 4.0),
            ])
            .ramp(Prop::Curve {
                input: Input::ParticleAgeNorm,
                curve: Curve::linear(&[
                    (0.0, V4::new(0.0, 0.1, 0.4, 1.0)),
                    (0.6, V4::new(0.3, 0.6, 1.0, 1.0)),
                    (1.0, V4::new(1.0, 1.0, 1.0, 1.0)),
                ]),
            }),
            V4::new(1.5, 1.5, 1.5, 1.0),
            vec![],
        ),
        // Hexagons with a gradient added, posterized into four bands; the erode channel at
        // 0.3 eats into it.
        (
            "shade_stepped",
            Shade::layers([
                Layer::new(Source::Hexagons).scale(5.0, 5.0),
                Layer::new(Source::GradientY).scale(1.0, 1.0).op(Op::Add),
            ])
            .steps(4)
            .erosion(Erosion {
                edge: 0.0,
                ..Default::default()
            })
            .mask(Mask {
                radial: 0.3,
                edge: 0.2,
                intersect: 0.0,
                ..Default::default()
            })
            .ramp(fire_ramp),
            V4::new(0.5, 0.9, 1.0, 1.0),
            vec![(shade::ERODE_CHANNEL, V4::splat(0.3))],
        ),
    ]
}

// spec: SFX-323
#[test]
fn a_still_particles_pixels_are_the_cores_prediction() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    for (name, stack, color, channels) in cases() {
        let erode = channels.iter().find(|(n, _)| *n == shade::ERODE_CHANNEL);
        let (shot, seed, age) = draw(still(stack.clone(), color, &channels), None, name);
        let inp = ShadeInput {
            age,
            age_norm: age / 1000.0,
            seed,
            erode: erode.map_or(0.0, |(_, v)| v.x),
            color,
            ..Default::default()
        };
        let (share, worst) = compare(&shot, &stack, inp, erode.is_some(), |_| f32::INFINITY);
        eprintln!("{name}: {share:.4} within 3/255, worst {worst:.3}");
        assert!(share > 0.98, "{name}: {share}");
        assert!(worst < 0.25, "{name}: {worst}");
        // Something is drawn and something is left out.
        let lit = shot
            .0
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[0].max(p[1]).max(p[2]) > 40)
            .count();
        assert!(lit > 500 && lit < 320 * 240, "{name}: {lit} lit pixels");
    }
}

// spec: SFX-323
#[test]
fn the_surface_glows_where_it_meets_the_scene() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // A dim solid surface (0.2) glowing within 0.5 of the wall 0.25 behind its right half.
    let stack = Shade::layers([Layer::new(Source::Solid).levels(0.0, 5.0)])
        .seeded(false)
        .mask(Mask {
            radial: 0.0,
            edge: 0.0,
            intersect: 0.5,
            ..Default::default()
        });
    let color = V4::new(1.0, 1.0, 1.0, 1.0);
    let (shot, seed, age) = draw(
        still(stack.clone(), color, &[]),
        Some(0.25),
        "shade_intersect",
    );
    let inp = ShadeInput {
        age,
        age_norm: age / 1000.0,
        seed,
        color,
        ..Default::default()
    };
    // The wall's left edge is at x = 0; a pixel's gap is 0.25 on it, none off it.
    let (share, worst) = compare(&shot, &stack, inp, false, |x| {
        if x > 0.05 {
            0.25
        } else if x < -0.05 {
            f32::INFINITY
        } else {
            f32::NAN
        }
    });
    eprintln!("intersect: {share:.4} within 3/255, worst {worst:.3}");
    assert!(share > 0.95, "{share}");
    // The right half is brighter: 1 − 0.25/0.5 = 0.5 against 0.2.
    let (px, w, _) = &shot;
    let at = |x: u32| px[((120 * w + x) * 4) as usize];
    assert!(at(220) > at(100) + 40, "{} vs {}", at(220), at(100));
}

//! Dense smoke simulated on the GPU or on the CPU (spec `docs/spec.md` SFX-151): the shipped
//! `smoke_plume` effect, scaled to a number of live particles, drawn offscreen for a number of
//! frames and timed, or in a window.
//!
//! ```text
//! cargo run --release -p bevy_simple_effects --example gpu_smoke -- --particles 100000
//! cargo run --release -p bevy_simple_effects --example gpu_smoke -- --particles 100000 --cpu
//! cargo run --release -p bevy_simple_effects --example gpu_smoke -- --window
//! ```
//!
//! Flags: `--particles N` (live particles, default 18000 as the file), `--cpu` (the same effect
//! with `simulation: Cpu`), `--frames N` (timed frames after the plume has filled, default 120),
//! `--size S` (the particles' size times `S`: small ones show the simulation's cost, large ones
//! the fill rate's), `--screenshot FILE` (the last frame as a PNG), `--window` (a window
//! instead, with Bevy's frame-time log), `--width W --height H` (the offscreen target, default
//! 1280 x 720), `--inside` (the camera in the plume, looking up through it: the fill rate of
//! puffs covering the screen), `--sparse N` (N more effects of one CPU emitter each, capacity
//! `--sparse-capacity C` (default 10000) and about `--sparse-live L` (default 30) particles alive:
//! the fixed cost of an emitter's capacity), `--no-plume` (only the sparse effects),
//! `--near-fade START,LENGTH` (the smoke's near-camera fade in particle sizes, SFX-152),
//! `--resolution full|half|quarter` (the smoke drawn at a lower resolution, SFX-177; the camera
//! then gets a depth prepass and no MSAA, also with `full` when given, for a fair comparison).

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::compat::offscreen::{self, RenderTarget, Screenshot};
use bevy_simple_effects::simple_effects::{
    EffectDef, EmitterDef, NearFade, Prop, Resolution, Simulation, io,
};
use bevy_simple_effects::{
    EffectState, EffectsGpu, GpuSimulationReady, ParticleEffect, SimpleEffectsApp,
    SimpleEffectsPlugin,
};
use std::time::{Duration, Instant};

const FILE: &str = include_str!("../assets/effects/smoke_plume.effect.ron");

struct Args {
    particles: Option<u32>,
    cpu: bool,
    frames: u32,
    size: f32,
    screenshot: Option<String>,
    window: bool,
    width: u32,
    height: u32,
    inside: bool,
    sparse: u32,
    sparse_capacity: u32,
    sparse_live: u32,
    plume: bool,
    near_fade: Option<(f32, f32)>,
    resolution: Option<Resolution>,
}

fn args() -> Args {
    let mut out = Args {
        particles: None,
        cpu: false,
        frames: 120,
        size: 1.0,
        screenshot: None,
        window: false,
        width: 1280,
        height: 720,
        inside: false,
        sparse: 0,
        sparse_capacity: 10000,
        sparse_live: 30,
        plume: true,
        near_fade: None,
        resolution: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--particles" => out.particles = it.next().and_then(|v| v.parse().ok()),
            "--frames" => out.frames = it.next().and_then(|v| v.parse().ok()).unwrap_or(120),
            "--size" => out.size = it.next().and_then(|v| v.parse().ok()).unwrap_or(1.0),
            "--screenshot" => out.screenshot = it.next(),
            "--cpu" => out.cpu = true,
            "--window" => out.window = true,
            "--width" => out.width = it.next().and_then(|v| v.parse().ok()).unwrap_or(1280),
            "--height" => out.height = it.next().and_then(|v| v.parse().ok()).unwrap_or(720),
            "--inside" => out.inside = true,
            "--sparse" => out.sparse = it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--sparse-capacity" => {
                out.sparse_capacity = it.next().and_then(|v| v.parse().ok()).unwrap_or(10000)
            }
            "--sparse-live" => {
                out.sparse_live = it.next().and_then(|v| v.parse().ok()).unwrap_or(30)
            }
            "--no-plume" => out.plume = false,
            "--near-fade" => {
                out.near_fade = it.next().and_then(|v| {
                    let (a, b) = v.split_once(',')?;
                    Some((a.parse().ok()?, b.parse().ok()?))
                })
            }
            "--resolution" => {
                out.resolution = match it.next().as_deref() {
                    Some("half") => Some(Resolution::Half),
                    Some("quarter") => Some(Resolution::Quarter),
                    _ => Some(Resolution::Full),
                }
            }
            other => eprintln!("gpu_smoke: unknown flag {other}"),
        }
    }
    out
}

/// `smoke_plume` holding about `particles` at once (the file's own number when none), on the
/// CPU when `cpu`; its lifetime in seconds.
fn plume(particles: Option<u32>, cpu: bool, size: f32) -> (EffectDef, f32) {
    let mut def = io::from_ron(FILE).expect("smoke_plume.effect.ron reads");
    def.quick.size = size;
    let smoke = &mut def.emitters[0];
    let lifetime = match smoke.lifetime {
        Prop::Const(l) => l,
        _ => 6.0,
    };
    if let Some(n) = particles {
        smoke.rate = Prop::Const(n as f32 / lifetime);
        smoke.capacity = n + n / 3;
    }
    if cpu {
        smoke.simulation = Simulation::Cpu;
    }
    (def, lifetime)
}

fn camera(inside: bool) -> Transform {
    if inside {
        // In the column, looking up along it: dozens of puffs each cover most of the screen.
        Transform::from_xyz(0.3, 2.5, 0.6).looking_at(Vec3::new(0.6, 9.0, -0.6), Vec3::Z)
    } else {
        Transform::from_xyz(0.0, 6.0, 19.0).looking_at(Vec3::new(0.5, 5.0, 0.0), Vec3::Y)
    }
}

/// One small CPU emitter of `capacity` keeping about `live` particles alive (1 s lifetimes).
fn sparse(capacity: u32, live: u32) -> EffectDef {
    let mut e = EmitterDef::new("sparse");
    e.simulation = Simulation::Cpu;
    e.capacity = capacity;
    e.rate = Prop::Const(live as f32);
    e.lifetime = Prop::Const(1.0);
    e.size = Prop::Const(0.05);
    EffectDef::new("sparse").emitter(e)
}

fn main() {
    let args = args();
    let (mut def, lifetime) = plume(args.particles, args.cpu, args.size);
    if let Some((start, length)) = args.near_fade {
        def.emitters[0].appearance.near_fade = NearFade::new(start, length);
    }
    if let Some(r) = args.resolution {
        def.emitters[0].appearance.resolution = r;
    }
    let name = def.name.clone();
    if args.window {
        App::new()
            .add_plugins((
                DefaultPlugins,
                SimpleEffectsPlugin::default(),
                bevy::diagnostic::FrameTimeDiagnosticsPlugin::default(),
                bevy::diagnostic::LogDiagnosticsPlugin::default(),
            ))
            .insert_resource(ClearColor(Color::srgb(0.02, 0.03, 0.05)))
            .register_effect(def)
            .add_systems(Startup, move |mut commands: Commands| {
                commands.spawn((Camera3d::default(), camera(args.inside)));
                commands.spawn(ParticleEffect::named(name.clone()));
            })
            .run();
        return;
    }
    let mut app = App::new();
    app.add_plugins((offscreen::plugins(), SimpleEffectsPlugin::default()))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(ClearColor(Color::srgb(0.02, 0.03, 0.05)))
        .register_effect(def)
        .register_effect(sparse(args.sparse_capacity, args.sparse_live));
    let target = {
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        offscreen::target_image(&mut images, args.width, args.height)
    };
    let cam = app
        .world_mut()
        .spawn((
            Camera3d::default(),
            RenderTarget::Image(target.clone().into()),
            camera(args.inside),
        ))
        .id();
    // SFX-179: a lower resolution needs a depth prepass and no MSAA.
    if args.resolution.is_some() {
        app.world_mut()
            .entity_mut(cam)
            .insert((bevy::core_pipeline::prepass::DepthPrepass, Msaa::Off));
    }
    offscreen::finish(&mut app);
    let on_gpu = !args.cpu && app.world().resource::<EffectsGpu>().0;
    // The compute pipeline compiles before the effect starts, so no frame waits.
    for _ in 0..600 {
        if !on_gpu || app.world().resource::<GpuSimulationReady>().get() {
            break;
        }
        offscreen::pump(&mut app).unwrap();
        std::thread::sleep(Duration::from_millis(5));
    }
    let effect = if args.plume {
        app.world_mut().spawn(ParticleEffect::named(name)).id()
    } else {
        app.world_mut().spawn_empty().id()
    };
    for i in 0..args.sparse {
        // Side by side below the plume, each its own effect and draw.
        let x = (i % 10) as f32 - 4.5;
        let z = (i / 10) as f32;
        app.world_mut().spawn((
            ParticleEffect::named("sparse"),
            Transform::from_xyz(x, 0.5, z),
        ));
    }
    // Until the plume has filled: a lifetime and a bit.
    let warm = (lifetime * 60.0 * 1.2) as u32;
    for _ in 0..warm {
        offscreen::pump(&mut app).unwrap();
    }
    let start = Instant::now();
    let mut update = Duration::ZERO;
    for _ in 0..args.frames {
        let t = Instant::now();
        app.update();
        update += t.elapsed();
        offscreen::pump(&mut app).unwrap();
    }
    // Each timed frame is two updates (the timed one, and the pump's with its wait for the GPU).
    let frames = (args.frames * 2).max(1) as f64;
    let total = start.elapsed().as_secs_f64() * 1e3 / frames;
    let live = app
        .world()
        .get::<EffectState>(effect)
        .map_or(0, |s| s.0.live());
    println!(
        "{} particles on the {}{}{}: {:.2} ms a frame (CPU update {:.2} ms) at {} x {}{}",
        live,
        if on_gpu { "GPU" } else { "CPU" },
        match (args.inside, args.near_fade) {
            (false, None) => String::new(),
            (true, None) => ", camera inside".into(),
            (inside, Some((s, l))) => format!(
                "{}, near fade {s},{l}",
                if inside { ", camera inside" } else { "" }
            ),
        },
        if args.sparse > 0 {
            format!(
                ", {} sparse CPU emitters of capacity {} (~{} live)",
                args.sparse, args.sparse_capacity, args.sparse_live
            )
        } else {
            String::new()
        },
        total,
        update.as_secs_f64() * 1e3 / args.frames.max(1) as f64,
        args.width,
        args.height,
        args.resolution
            .map_or(String::new(), |r| format!(", resolution {r:?}")),
    );
    if let Some(path) = args.screenshot {
        app.world_mut()
            .spawn(Screenshot::image(target))
            .observe(offscreen::save_to_disk(path));
        for _ in 0..10 {
            offscreen::pump(&mut app).unwrap();
        }
    }
}

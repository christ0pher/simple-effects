//! Emitters simulated on the GPU (spec docs/spec.md SFX-151): what the compute pass holds after
//! some frames is what a CPU instance of the same effect holds, particle by particle. Needs a
//! GPU: runs with `FL_GPU_TESTS=1` (`just test-gpu`), skips otherwise.

use bevy::prelude::*;
use bevy::render::gpu_readback::{Readback, ReadbackComplete};
use bevy::time::TimeUpdateStrategy;
use bevy::transform::TransformSystems;
use bevy_simple_effects::compat::offscreen::{self, RenderTarget, Screenshot, ScreenshotCaptured};
use bevy_simple_effects::compat::simulate::merge_spawns;
use bevy_simple_effects::simple_effects::glam::{Affine3A, Quat, Vec3, Vec4};
use bevy_simple_effects::simple_effects::gpu::Spawn;
use bevy_simple_effects::simple_effects::{
    Bounds, Burst, Curve, EffectDef, EffectInstance, EmitterDef, Facing, Field, Input, Inputs,
    Interp, ParticleRow, Prop, RenderBatch, Shape, Simulation, Space,
};
use bevy_simple_effects::{
    EffectControls, EffectInputs, EffectState, EffectTargets, EffectsGpu, EmitterDraw,
    EmitterDraws, GpuDraw, GpuSimulationReady, ParticleBuffer, ParticleEffect, SimpleEffectsApp,
    SimpleEffectsPlugin, SimpleEffectsSystems,
};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn gpu() -> bool {
    std::env::var_os("FL_GPU_TESTS").is_some()
}

const SEED: u64 = 7;

/// Each frame's step as the effect took it: the delta and its transform.
#[derive(Resource, Default)]
struct Steps(Vec<(f32, Affine3A)>);

/// The camera's image.
#[derive(Resource)]
struct Target(Handle<Image>);

/// The camera's next frame: how many of its pixels are brighter than `level`.
fn bright(app: &mut App, level: u8) -> usize {
    let target = app.world().resource::<Target>().0.clone();
    let shot: Arc<Mutex<Option<Vec<u8>>>> = Arc::default();
    let out = shot.clone();
    app.world_mut().spawn(Screenshot::image(target)).observe(
        move |captured: On<ScreenshotCaptured>| {
            *out.lock().unwrap() = Some(captured.image.data.clone().unwrap_or_default());
        },
    );
    for _ in 0..10 {
        offscreen::pump(app).unwrap();
        if shot.lock().unwrap().is_some() {
            break;
        }
    }
    let pixels = shot.lock().unwrap().take().expect("no screenshot");
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0].max(p[1]).max(p[2]) > level)
        .count()
}

/// Whether the effect travels (a little along X and around Y each frame).
#[derive(Resource)]
struct Travel(bool);

fn travel(on: Res<Travel>, mut effects: Query<&mut Transform, With<ParticleEffect>>) {
    if on.0 {
        for mut t in &mut effects {
            t.translation.x += 0.02;
            t.rotate_y(0.01);
        }
    }
}

fn record(
    time: Res<Time>,
    effects: Query<&GlobalTransform, With<ParticleEffect>>,
    mut steps: ResMut<Steps>,
) {
    if let Ok(t) = effects.single() {
        steps.0.push((time.delta_secs(), t.affine()));
    }
}

/// An offscreen app with the effects (the given plugin) at 60 frames a second and a camera,
/// pumped until the compute pipeline is compiled.
fn sim_app(plugin: SimpleEffectsPlugin) -> App {
    let mut app = App::new();
    app.add_plugins((offscreen::plugins(), plugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(ClearColor(Color::BLACK))
        .init_resource::<Steps>()
        .insert_resource(Travel(false))
        .add_systems(Update, travel)
        .add_systems(
            PostUpdate,
            record
                .after(TransformSystems::Propagate)
                .before(SimpleEffectsSystems::Update),
        );
    let target = {
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        offscreen::target_image(&mut images, 160, 120)
    };
    app.world_mut().spawn((
        Camera3d::default(),
        RenderTarget::Image(target.clone().into()),
        Transform::from_xyz(0.0, 0.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    app.insert_resource(Target(target));
    offscreen::finish(&mut app);
    if app.world().resource::<EffectsGpu>().0 {
        for _ in 0..600 {
            offscreen::pump(&mut app).unwrap();
            if app.world().resource::<GpuSimulationReady>().get() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(
            app.world().resource::<GpuSimulationReady>().get(),
            "the compute pipeline compiles"
        );
    }
    app
}

/// Places `def` (seed 7) in `app`.
fn place(app: &mut App, def: &EffectDef) -> Entity {
    app.register_effect(def.clone());
    app.world_mut()
        .spawn((
            ParticleEffect::named(def.name.clone()).with_seed(SEED),
            Transform::IDENTITY,
        ))
        .id()
}

/// Stops the clock and the travel, so further frames change nothing the GPU holds.
fn freeze(app: &mut App) {
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    app.insert_resource(Travel(false));
}

/// The draw entity of emitter `e` of `effect`.
fn draw_of(app: &App, effect: Entity, e: usize) -> Entity {
    let list = app.world().get::<EmitterDraws>(effect).unwrap();
    list.iter()
        .find(|&d| app.world().get::<EmitterDraw>(d).unwrap().emitter == e)
        .unwrap()
}

/// What the GPU holds in emitter `e`'s particle buffer: the header's count, and the `vec4`s
/// after the header as floats.
fn read(app: &mut App, effect: Entity, e: usize) -> (u32, Vec<f32>) {
    let floats = read_all(app, effect, e);
    (floats[0].to_bits(), floats[4..].to_vec())
}

/// Emitter `e`'s whole particle buffer as floats, the header first; of a draw in the shared
/// buffer (SFX-351) the buffer from its base on.
fn read_all(app: &mut App, effect: Entity, e: usize) -> Vec<f32> {
    let draw = draw_of(app, effect, e);
    let buffer = app.world().get::<ParticleBuffer>(draw).unwrap().clone();
    let data = read_buffer(app, buffer.buffer);
    match buffer.slot {
        0 => data,
        slot => data[data[slot as usize].to_bits() as usize * 4..].to_vec(),
    }
}

/// A shader buffer's floats as the GPU holds them.
fn read_buffer(
    app: &mut App,
    handle: Handle<bevy_simple_effects::compat::ShaderBuffer>,
) -> Vec<f32> {
    // A standing readback (Bevy drops a `ReadbackOnce` spawned between frames before it is
    // extracted); the clock is stopped, so every result is the same.
    let got: Arc<Mutex<Option<Vec<u8>>>> = Arc::default();
    let out = got.clone();
    let reader = app
        .world_mut()
        .spawn(Readback::buffer(handle))
        .observe(move |done: On<ReadbackComplete>| {
            *out.lock().unwrap() = Some(done.data.clone());
        })
        .id();
    for _ in 0..30 {
        offscreen::pump(app).unwrap();
        if got.lock().unwrap().is_some() {
            break;
        }
    }
    app.world_mut().despawn(reader);
    let bytes = got.lock().unwrap().take().expect("no readback");
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect()
}

/// The core's two instances played through `steps`: one on the CPU (the oracle) and one with a
/// backend (which slot each particle took).
struct Twin {
    cpu: EffectInstance,
    /// Each particle's latest slot, by its seed (every emitter's).
    slots: BTreeMap<u32, u32>,
    high: u32,
    live: u32,
}

fn twin(def: &EffectDef, steps: &[(f32, Affine3A)], inputs: &Inputs) -> Twin {
    twin_with(def, steps, inputs, &[])
}

/// [`twin`] with `obstacles` (SFX-214) given to both instances.
fn twin_with(
    def: &EffectDef,
    steps: &[(f32, Affine3A)],
    inputs: &Inputs,
    obstacles: &[bevy_simple_effects::simple_effects::Obstacle],
) -> Twin {
    twin_of(def, steps, inputs, obstacles, &Own::default())
}

/// What an entity has of its own (SFX-237): its control values and its targets.
#[derive(Clone, Default)]
struct Own {
    controls: EffectControls,
    targets: EffectTargets,
}

/// [`twin_with`], both instances with the entity's own control values and target points
/// (SFX-232, SFX-235).
fn twin_of(
    def: &EffectDef,
    steps: &[(f32, Affine3A)],
    inputs: &Inputs,
    obstacles: &[bevy_simple_effects::simple_effects::Obstacle],
    own: &Own,
) -> Twin {
    let mut cpu_def = def.clone();
    for e in &mut cpu_def.emitters {
        e.simulation = Simulation::Cpu;
    }
    let values = own.controls.to_core();
    let targets = own.targets.to_core(|_| None);
    let mut cpu = EffectInstance::with_controls(Arc::new(cpu_def), SEED, values.clone());
    let mut mirror = EffectInstance::with_controls(Arc::new(def.clone()), SEED, values);
    mirror.set_gpu(true);
    cpu.set_targets(targets);
    mirror.set_targets(targets);
    cpu.set_obstacles(obstacles);
    mirror.set_obstacles(obstacles);
    let mut slots = BTreeMap::new();
    for &(dt, at) in steps {
        cpu.update(dt, inputs, at);
        mirror.update(dt, inputs, at);
        for e in 0..def.emitters.len() {
            for spawn in mirror.gpu_frame(e).map_or(&[][..], |f| f.spawns) {
                slots.insert(spawn.particle.seed, spawn.slot);
            }
        }
    }
    let frame = mirror.gpu_frame(0).unwrap();
    Twin {
        slots,
        high: frame.step.count,
        live: frame.live,
        cpu,
    }
}

/// Particle `slot` of the GPU's buffer of `stride` `vec4`s as a row.
fn gpu_row(data: &[f32], slot: u32, stride: usize, custom: usize) -> ParticleRow {
    let floats = stride * 4;
    let at = slot as usize * floats;
    RenderBatch {
        emitter: 0,
        custom,
        axis: stride > 4 + custom,
        capacity: 1,
        count: 1,
        data: data[at..at + floats].to_vec(),
        bounds: None,
        unbounded: false,
    }
    .rows()
    .remove(0)
}

fn near(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance * (1.0 + a.abs().max(b.abs()))
}

/// Runs `def` (one emitter, on the GPU) for `frames` frames and compares what the GPU holds
/// with the CPU's instance: the count, every live particle within `tolerance` (relative), and
/// nothing in the other slots. Returns the live particles compared.
fn compare(def: &EffectDef, frames: u32, travels: bool, intensity: f32, tolerance: f32) -> usize {
    compare_with(def, frames, travels, intensity, tolerance, &[])
}

/// [`compare`] with still `EffectObstacle`s at places near the effect (SFX-215, SFX-216),
/// given to the CPU twin too; they must move some particle.
fn compare_with(
    def: &EffectDef,
    frames: u32,
    travels: bool,
    intensity: f32,
    tolerance: f32,
    still: &[(bevy_simple_effects::EffectObstacle, Vec3)],
) -> usize {
    compare_as(
        def,
        frames,
        travels,
        intensity,
        tolerance,
        still,
        &Own::default(),
    )
}

/// [`compare_with`], the entity with control values and targets of its own (SFX-238), given to
/// the CPU twin too.
fn compare_as(
    def: &EffectDef,
    frames: u32,
    travels: bool,
    intensity: f32,
    tolerance: f32,
    still: &[(bevy_simple_effects::EffectObstacle, Vec3)],
    own: &Own,
) -> usize {
    let mut app = sim_app(SimpleEffectsPlugin::default());
    for &(o, at) in still {
        app.world_mut().spawn((o, Transform::from_translation(at)));
    }
    let effect = place(&mut app, def);
    app.world_mut().entity_mut(effect).insert((
        EffectInputs::intensity(intensity),
        own.controls.clone(),
        own.targets,
    ));
    app.insert_resource(Travel(travels));
    app.world_mut().resource_mut::<Steps>().0.clear();
    for _ in 0..frames {
        offscreen::pump(&mut app).unwrap();
    }
    freeze(&mut app);
    let steps = std::mem::take(&mut app.world_mut().resource_mut::<Steps>().0);
    assert_eq!(steps.len(), frames as usize);
    assert!(
        app.world()
            .get::<GpuDraw>(draw_of(&app, effect, 0))
            .is_some()
    );
    let (count, data) = read(&mut app, effect, 0);
    let inputs = Inputs {
        intensity,
        ..Default::default()
    };
    let obstacles: Vec<_> = still
        .iter()
        .map(|(o, at)| o.in_world(&GlobalTransform::from_translation(*at), Vec3::ZERO))
        .collect();
    let twin = twin_of(def, &steps, &inputs, &obstacles, own);
    if !obstacles.is_empty() {
        let free = twin_with(def, &steps, &inputs, &[]);
        assert_ne!(
            twin.cpu.pool(0).position,
            free.cpu.pool(0).position,
            "the obstacles move some particle"
        );
    }
    assert_eq!(count, twin.high, "the header's count is the high mark");
    assert_eq!(
        app.world()
            .get::<EmitterDraw>(draw_of(&app, effect, 0))
            .unwrap()
            .live,
        twin.live
    );
    let emitter = &def.emitters[0];
    let custom = emitter.custom.len();
    let stride = 4 + custom + usize::from(emitter.appearance.facing.is_perp());
    let batch = &twin.cpu.batches()[0];
    let rows = batch.rows();
    let mut held = vec![false; count as usize];
    for row in &rows {
        let slot = twin.slots[&row.seed];
        assert!(slot < count, "slot {slot} of {count}");
        held[slot as usize] = true;
        let got = gpu_row(&data, slot, stride, custom);
        let what = format!("slot {slot}: {got:?} vs {row:?}");
        assert_eq!(got.seed, row.seed, "{what}");
        assert!(near(got.age, row.age, 1e-5), "{what}");
        assert!(near(got.lifetime, row.lifetime, 1e-6), "{what}");
        for k in 0..3 {
            assert!(near(got.position[k], row.position[k], tolerance), "{what}");
            assert!(near(got.velocity[k], row.velocity[k], tolerance), "{what}");
        }
        assert!(near(got.size, row.size, tolerance), "{what}");
        assert!(near(got.rotation, row.rotation, 1e-4), "{what}");
        for k in 0..4 {
            assert!(near(got.color[k], row.color[k], tolerance), "{what}");
        }
        for (a, b) in got.custom.iter().zip(&row.custom) {
            for k in 0..4 {
                assert!(near(a[k], b[k], tolerance), "{what}");
            }
        }
        if emitter.appearance.facing.is_perp() {
            let at = slot as usize * stride * 4 + (4 + custom) * 4;
            let cpu_at = row.index * stride * 4 + (4 + custom) * 4;
            for k in 0..3 {
                assert!(
                    near(data[at + k], batch.data[cpu_at + k], tolerance.max(1e-3)),
                    "axis, {what}"
                );
            }
        }
    }
    // A slot nothing holds is a quad of no area.
    for (slot, held) in held.iter().enumerate() {
        if !held {
            let at = slot * stride * 4;
            assert!(
                data[at..at + stride * 4].iter().all(|&x| x == 0.0),
                "slot {slot} is empty"
            );
        }
    }
    rows.len()
}

fn age_curve(points: &[(f32, f32)]) -> Prop<f32> {
    Prop::curve(Input::ParticleAgeNorm, Curve::linear(points))
}

/// A smoke-like emitter on the GPU: a ball, 180 particles a second living about 1 s, size and
/// colour over the age.
fn smoke() -> EmitterDef {
    EmitterDef::new("smoke")
        .simulation(Simulation::Gpu)
        .shape(Shape::sphere(0.3, false))
        .rate(180.0)
        .capacity(512)
        .lifetime(1.0, 0.3)
        .speed(0.6, 0.5)
        .size(age_curve(&[(0.0, 0.2), (1.0, 1.6)]))
        .color(Prop::curve(
            Input::ParticleAgeNorm,
            Curve::from_points(
                Interp::Smooth,
                &[
                    (0.0, Vec4::new(0.6, 0.6, 0.6, 0.0)),
                    (0.1, Vec4::new(0.6, 0.58, 0.56, 0.4)),
                    (1.0, Vec4::new(0.45, 0.46, 0.5, 0.0)),
                ],
            ),
        ))
}

fn effect(e: EmitterDef) -> EffectDef {
    EffectDef::new("sim").emitter(e)
}

// spec: SFX-151
#[test]
fn smoke_in_air_and_curl_noise_is_the_cpu_s_smoke() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // Air and turbulence growing with the age, from a moving, turning emitter that also emits
    // by the distance it travels and hands its velocity on; over two lifetimes, so slots are
    // freed and taken again.
    let mut e = smoke()
        .per_distance(30.0)
        .field(Field::Noise {
            strength: age_curve(&[(0.0, 0.3), (1.0, 1.6)]),
            frequency: 0.55,
            scroll: Vec3::new(0.0, 0.2, 0.0),
            seed: 3,
            bounds: Bounds::Everywhere,
        })
        .field(Field::Air {
            wind: Vec3::new(0.0, 0.35, 0.0),
            rate: Prop::Const(0.9),
        });
    e.inherit_velocity = 0.5;
    e.response_jitter = 0.4;
    let n = compare(&effect(e), 150, true, 1.0, 2e-3);
    assert!(n > 150, "{n}");
}

// spec: SFX-151, SFX-266
#[test]
fn every_velocity_field_moves_the_particles_as_on_the_cpu() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let falloff = || Curve::linear(&[(0.0, 1.0), (1.0, 0.2)]);
    let fields: Vec<(&str, Vec<Field>)> = vec![
        (
            "gravity and drag",
            vec![
                Field::Gravity(Vec3::new(0.0, -3.0, 0.5)),
                Field::LinearDrag(0.8),
            ],
        ),
        (
            "a radial push within a sphere",
            vec![Field::Radial {
                center: Vec3::new(0.2, 0.0, 0.0),
                strength: age_curve(&[(0.0, 4.0), (1.0, 1.0)]),
                radius: 1.5,
                falloff: falloff(),
                approach: 0.0,
                bounds: Bounds::Sphere {
                    center: Vec3::ZERO,
                    radius: 1.0,
                },
            }],
        ),
        (
            "a radial approach within a box",
            vec![Field::Radial {
                center: Vec3::ZERO,
                strength: Prop::Const(-1.5),
                radius: 2.0,
                falloff: falloff(),
                approach: 3.0,
                bounds: Bounds::Box {
                    center: Vec3::ZERO,
                    half_extents: Vec3::new(1.0, 0.6, 1.0),
                },
            }],
        ),
        (
            "a vortex with a pull",
            vec![Field::Vortex {
                center: Vec3::ZERO,
                axis: Vec3::new(0.0, 1.0, 0.2),
                strength: Prop::Const(5.0),
                pull: Prop::curve(Input::Speed, Curve::linear(&[(0.0, 0.5), (1.0, 2.0)])),
                radius: 2.0,
                falloff: falloff(),
                bounds: Bounds::Everywhere,
            }],
        ),
        // SFX-266.
        (
            "an orbit with a band within a sphere",
            vec![Field::Orbit {
                center: Vec3::new(0.0, 0.2, 0.0),
                axis: Vec3::new(0.0, 1.0, 0.3),
                radius: Prop::Const(0.9),
                speed: age_curve(&[(0.0, 4.0), (1.0, -1.0)]),
                pull: 5.0,
                band: Some((0.4, -0.1)),
                bounds: Bounds::Sphere {
                    center: Vec3::ZERO,
                    radius: 1.6,
                },
            }],
        ),
        (
            "an orbit from its axis",
            vec![Field::orbit(Vec3::ZERO, Vec3::Y, 0.8, 2.0, 3.0)],
        ),
        (
            "a helix: gravity, then an orbit without a band",
            vec![
                Field::Gravity(Vec3::new(0.0, 1.5, 0.0)),
                Field::orbit(Vec3::ZERO, Vec3::Y, 0.6, -3.0, 2.5),
            ],
        ),
        (
            "jitter",
            vec![Field::Jitter {
                strength: Prop::Const(2.0),
                rate: Prop::Const(4.0),
            }],
        ),
    ];
    for (name, fields) in fields {
        let mut e = smoke();
        // SFX-266: an orbit's particles born still on its axis take their own directions.
        if name.starts_with("an orbit from its axis") {
            e.shape = Shape::Point;
            e.speed = Prop::Const(0.0);
            e.speed_jitter = 0.0;
        }
        e.fields = fields;
        e.speed_range = (0.0, 2.0);
        // The jitter's draws come from the age's bits: one rounding apart is another draw, so
        // it is compared before any age can differ (the ages are sums of the same steps).
        let n = compare(&effect(e), 75, true, 1.0, 5e-3);
        assert!(n > 100, "{name}: {n}");
    }
}

// spec: SFX-151
#[test]
fn planes_bounce_and_kill_regions_empty_their_slots() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // A floor the particles bounce on, under gravity.
    let floor = smoke()
        .field(Field::Gravity(Vec3::new(0.0, -6.0, 0.0)))
        .field(Field::Plane {
            point: Vec3::new(0.0, -0.4, 0.0),
            normal: Vec3::Y,
            restitution: 0.6,
            friction: 0.2,
            kill: false,
        });
    assert!(compare(&effect(floor), 90, false, 1.0, 5e-3) > 100);
    // A killing plane and a kill region: the GPU's particles end where the CPU's do (the
    // comparison checks every slot the CPU does not hold is empty).
    let killed = smoke()
        .field(Field::Gravity(Vec3::new(0.0, -6.0, 0.0)))
        .field(Field::Plane {
            point: Vec3::new(0.0, -0.5, 0.0),
            normal: Vec3::Y,
            restitution: 0.0,
            friction: 0.0,
            kill: true,
        })
        .field(Field::Kill {
            bounds: Bounds::Sphere {
                center: Vec3::ZERO,
                radius: 0.7,
            },
            inside: false,
        });
    let n = compare(&effect(killed), 90, false, 1.0, 5e-3);
    assert!(n > 20, "{n}");
}

// spec: SFX-151
#[test]
fn a_local_perp_emitter_with_a_channel_packs_as_on_the_cpu() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let mut e = smoke()
        .custom(
            "heat",
            Prop::curve(
                Input::ParticleAgeNorm,
                Curve::linear(&[(0.0, Vec4::ONE), (1.0, Vec4::new(0.0, 0.25, 0.5, 1.0))]),
            ),
        )
        .field(Field::vortex(Vec3::ZERO, Vec3::Z, 3.0, 2.0))
        .appearance(
            "soft_glow",
            Facing::Perp {
                viewing_angle_fade: 0.3,
            },
        );
    e.space = Space::Local;
    // The size over the intensity and the age: the tables follow the effect's inputs.
    e.size = Prop::curve2(
        Input::Intensity,
        Input::ParticleAgeNorm,
        vec![
            (0.0, Curve::linear(&[(0.0, 0.1), (1.0, 0.2)])),
            (1.0, Curve::linear(&[(0.0, 1.0), (1.0, 3.0)])),
        ],
    );
    let n = compare(&effect(e), 80, true, 0.5, 2e-3);
    assert!(n > 100, "{n}");
}

// spec: SFX-151
#[test]
fn bursts_die_and_their_slots_empty() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // 200 at once every half second living 0.3 s: after 100 frames the fourth burst is live, the
    // earlier ones dead and their slots taken again.
    let e = smoke()
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count: 200,
            repeat: Some(0.5),
            ..Default::default()
        })
        .lifetime(0.3, 0.2)
        .field(Field::LinearDrag(1.0));
    let def = effect(e);
    assert_eq!(compare(&def, 100, false, 1.0, 2e-3), 200);
    // Between bursts nothing is held and nothing drawn.
    assert_eq!(compare(&def, 55, false, 1.0, 2e-3), 0);
}

/// The GPU's live rows of emitter 0: every slot below the count whose lifetime is positive.
fn gpu_live(app: &mut App, effect: Entity) -> Vec<ParticleRow> {
    let (count, data) = read(app, effect, 0);
    (0..count)
        .map(|slot| gpu_row(&data, slot, 4, 0))
        .filter(|r| r.lifetime > 0.0)
        .collect()
}

// spec: SFX-151
#[test]
fn an_instance_put_in_place_hands_its_particles_to_the_gpu() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let def = effect(smoke().field(Field::LinearDrag(0.5)));
    let mut app = sim_app(SimpleEffectsPlugin::default());
    let fx = place(&mut app, &def);
    for _ in 0..20 {
        offscreen::pump(&mut app).unwrap();
    }
    // An editor's seek: the instance replaced by one played on the CPU for 45 steps.
    let shared = app.world().get::<EffectState>(fx).unwrap().0.def().clone();
    let mut sought = EffectInstance::new(shared, SEED);
    for _ in 0..45 {
        sought.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
    }
    let expected = sought.batches()[0].rows();
    assert!(expected.len() > 100);
    freeze(&mut app);
    app.world_mut().get_mut::<EffectState>(fx).unwrap().0 = sought;
    offscreen::pump(&mut app).unwrap();
    let mut got = gpu_live(&mut app, fx);
    assert_eq!(got.len(), expected.len());
    got.sort_by_key(|r| r.seed);
    let mut expected = expected;
    expected.sort_by_key(|r| r.seed);
    for (a, b) in got.iter().zip(&expected) {
        assert_eq!(a.seed, b.seed);
        assert!((a.position - b.position).length() < 1e-4, "{a:?} vs {b:?}");
        assert!(near(a.size, b.size, 2e-3) && near(a.age, b.age, 1e-6));
    }
    // The instance now keeps slots, not particles.
    let state = &app.world().get::<EffectState>(fx).unwrap().0;
    assert!(state.gpu() && state.gpu_frame(0).is_some());
    assert_eq!(state.batches()[0].count, 0);
}

// spec: SFX-151
#[test]
fn an_emitter_switched_off_and_a_restart_empty_the_gpu() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let def = effect(smoke());
    let mut app = sim_app(SimpleEffectsPlugin::default());
    let fx = place(&mut app, &def);
    for _ in 0..40 {
        offscreen::pump(&mut app).unwrap();
    }
    // Switched off (SFX-102): the definition changes, the draws stay.
    let draw = draw_of(&app, fx, 0);
    let mut off = def.clone();
    off.emitters[0].enabled = false;
    app.register_effect(off);
    for _ in 0..3 {
        offscreen::pump(&mut app).unwrap();
    }
    assert_eq!(draw_of(&app, fx, 0), draw, "the same draw");
    let (count, data) = read(&mut app, fx, 0);
    assert_eq!(count, 0);
    assert!(data.iter().all(|&x| x == 0.0), "every slot emptied");
    assert_eq!(app.world().get::<EmitterDraw>(draw).unwrap().live, 0);
    // On again, then the effect placed anew: a fresh buffer that fills from slot 0.
    app.register_effect(def.clone());
    for _ in 0..30 {
        offscreen::pump(&mut app).unwrap();
    }
    app.world_mut()
        .entity_mut(fx)
        .insert(ParticleEffect::named("sim").with_seed(SEED));
    for _ in 0..5 {
        offscreen::pump(&mut app).unwrap();
    }
    assert_ne!(draw_of(&app, fx, 0), draw, "built anew");
    freeze(&mut app);
    let live = gpu_live(&mut app, fx);
    assert_eq!(live.len(), 15, "five frames of three particles");
    assert!(live.iter().all(|r| r.age < 0.1));
}

// spec: SFX-151, SFX-351
#[test]
fn only_what_can_run_on_the_gpu_does() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // A GPU emitter, one that asks but is a ribbon, and one that does not ask.
    let ribbon = smoke().appearance("soft_glow", Facing::Ribbon { max_link: 0.0 });
    let mut cpu = smoke();
    cpu.simulation = Simulation::Cpu;
    let mut def = effect(smoke());
    for (name, mut e) in [("ribbon", ribbon), ("cpu", cpu)] {
        e.name = name.into();
        def.emitters.push(e);
    }
    let mut app = sim_app(SimpleEffectsPlugin::default());
    assert!(app.world().resource::<EffectsGpu>().0);
    let fx = place(&mut app, &def);
    for _ in 0..30 {
        offscreen::pump(&mut app).unwrap();
    }
    let on_gpu = |app: &App, e: usize| app.world().get::<GpuDraw>(draw_of(app, fx, e)).is_some();
    assert!(on_gpu(&app, 0) && !on_gpu(&app, 1) && !on_gpu(&app, 2));
    let state = &app.world().get::<EffectState>(fx).unwrap().0;
    assert_eq!(state.batches()[0].count, 0, "no particles on the CPU");
    assert!(state.batches()[1].count > 50 && state.batches()[2].count > 50);
    let live: Vec<u32> = (0..3)
        .map(|e| {
            app.world()
                .get::<EmitterDraw>(draw_of(&app, fx, e))
                .unwrap()
                .live
        })
        .collect();
    assert_eq!(live[0], live[2], "the same particles are born");
    // The CPU draws' batches lie in the buffer they share (SFX-351).
    freeze(&mut app);
    let (count, _) = read(&mut app, fx, 2);
    assert_eq!(count, live[2]);

    // With the option off nothing runs on the GPU.
    let mut app = sim_app(SimpleEffectsPlugin::without_gpu_simulation());
    assert!(!app.world().resource::<EffectsGpu>().0);
    let fx = place(&mut app, &def);
    for _ in 0..30 {
        offscreen::pump(&mut app).unwrap();
    }
    assert!(app.world().get::<GpuDraw>(draw_of(&app, fx, 0)).is_none());
    let state = &app.world().get::<EffectState>(fx).unwrap().0;
    assert!(!state.gpu() && state.batches()[0].count > 50);
}

// spec: SFX-151
#[test]
fn frames_before_the_pipeline_is_compiled_are_run_as_one() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // The effect placed before the renderer has compiled anything: its first frames wait.
    let def = effect(smoke().lifetime(100.0, 0.0).speed(0.0, 0.0));
    let mut app = App::new();
    app.add_plugins((offscreen::plugins(), SimpleEffectsPlugin::default()))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(Travel(false))
        .init_resource::<Steps>();
    let fx = place(&mut app, &def);
    offscreen::finish(&mut app);
    let mut frames = 0;
    for _ in 0..600 {
        offscreen::pump(&mut app).unwrap();
        frames += 1;
        if app.world().resource::<GpuSimulationReady>().get() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(frames >= 2, "the pipeline is not there in the first frame");
    for _ in 0..3 {
        offscreen::pump(&mut app).unwrap();
    }
    freeze(&mut app);
    // Every particle born so far is held by the GPU, none lost.
    let live = app
        .world()
        .get::<EmitterDraw>(draw_of(&app, fx, 0))
        .unwrap()
        .live;
    assert!(live >= 6, "{live}");
    assert_eq!(gpu_live(&mut app, fx).len() as u32, live);
}

// spec: SFX-151
#[test]
fn a_gpu_emitter_draws_what_the_cpu_draws() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // The same bright, additive emitter drawn after 60 frames, simulated on the GPU and on the
    // CPU: the material reads what the pass packed before the camera drew.
    let mut e = smoke().color(Prop::Const(Vec4::new(4.0, 4.0, 4.0, 1.0)));
    e.size = Prop::Const(0.25);
    let def = effect(e);
    let shot = |plugin: SimpleEffectsPlugin| {
        let mut app = sim_app(plugin);
        let fx = place(&mut app, &def);
        for _ in 0..60 {
            offscreen::pump(&mut app).unwrap();
        }
        freeze(&mut app);
        let on_gpu = app.world().get::<GpuDraw>(draw_of(&app, fx, 0)).is_some();
        (on_gpu, bright(&mut app, 60))
    };
    let (on_gpu, gpu_pixels) = shot(SimpleEffectsPlugin::default());
    let (on_cpu, cpu_pixels) = shot(SimpleEffectsPlugin::without_gpu_simulation());
    assert!(on_gpu && !on_cpu);
    assert!(cpu_pixels > 300, "the CPU's draw: {cpu_pixels}");
    let (a, b) = (gpu_pixels as f32, cpu_pixels as f32);
    assert!(
        (a - b).abs() < 0.02 * b + 4.0,
        "{gpu_pixels} vs {cpu_pixels}"
    );
}

// spec: SFX-151
#[test]
fn the_header_holds_the_count_and_an_axis_facing_s_plane() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // Quads lying in the effect's own +X plane, the effect turned a quarter about Z: +Y.
    let e = smoke().appearance(
        "soft_glow",
        Facing::Axis {
            normal: Vec3::X,
            local: true,
        },
    );
    let mut app = sim_app(SimpleEffectsPlugin::default());
    let fx = place(&mut app, &effect(e));
    app.world_mut()
        .entity_mut(fx)
        .insert(Transform::from_rotation(Quat::from_rotation_z(
            std::f32::consts::FRAC_PI_2,
        )));
    for _ in 0..10 {
        offscreen::pump(&mut app).unwrap();
    }
    freeze(&mut app);
    let floats = read_all(&mut app, fx, 0);
    assert_eq!(floats[0].to_bits(), 30, "ten frames of three particles");
    let plane = Vec3::new(floats[1], floats[2], floats[3]);
    assert!((plane - Vec3::Y).length() < 1e-5, "{plane}");
}

fn record_of(slot: u32, age: f32, lifetime: f32, velocity: Vec3) -> [f32; 16] {
    Spawn {
        slot,
        particle: bevy_simple_effects::simple_effects::Particle {
            position: Vec3::ZERO,
            velocity,
            age,
            lifetime,
            rotation: 0.0,
            spin: 0.0,
            seed: slot + 100,
            axis: Vec3::Y,
        },
        replay: 0,
    }
    .floats()
}

// spec: SFX-151
#[test]
fn waiting_spawns_age_die_and_give_way_to_a_slot_s_next_particle() {
    let slots = |w: &[f32]| -> Vec<(u32, f32)> {
        w.as_chunks::<16>()
            .0
            .iter()
            .map(|r| (r[11] as u32, r[3]))
            .collect()
    };
    let mut waiting = Vec::new();
    // The first frame's records wait as they are.
    let first: Vec<f32> = [
        record_of(0, 0.0, 1.0, Vec3::X),
        record_of(1, 0.0, 0.15, Vec3::X),
        record_of(2, 0.0, 1.0, Vec3::X),
    ]
    .concat();
    merge_spawns(&mut waiting, 0.1, &first);
    assert_eq!(slots(&waiting), [(0, 0.0), (1, 0.0), (2, 0.0)]);
    // The next frame, 0.1 s on: each waiting record that much older and further along its
    // velocity; slot 2 is taken by a new particle, so its old record goes.
    merge_spawns(&mut waiting, 0.1, &record_of(2, 0.05, 1.0, Vec3::Y));
    assert_eq!(slots(&waiting), [(0, 0.1), (1, 0.1), (2, 0.05)]);
    assert_eq!(waiting[0], 0.1, "moved along +X");
    // Another 0.1 s: slot 1's particle (lifetime 0.15) has ended, its record goes.
    merge_spawns(&mut waiting, 0.1, &[]);
    assert_eq!(slots(&waiting), [(0, 0.2), (2, 0.15)]);
    assert_eq!((waiting[0], waiting[16 + 1]), (0.2, 0.1));
}

// spec: SFX-152, SFX-154
#[test]
fn a_gpu_draw_fades_near_the_camera_and_fits_its_mesh() {
    use bevy_simple_effects::simple_effects::{Burst, NearFade};
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // One still particle 4 wide at depth 8 (the camera's): faded out within 2.5 sizes (10),
    // fully drawn from 1 + 0.5 sizes (6).
    let lit = |fade: NearFade| {
        let mut app = sim_app(SimpleEffectsPlugin::default());
        let mut e = EmitterDef::new("e")
            .rate(0.0)
            .burst(Burst {
                time: 0.0,
                count: 1,
                ..Default::default()
            })
            .capacity(10000)
            .lifetime(100.0, 0.0)
            .speed(0.0, 0.0)
            .size(4.0);
        e.simulation = Simulation::Gpu;
        e.appearance.near_fade = fade;
        let fx = place(&mut app, &EffectDef::new("near_gpu").emitter(e));
        for _ in 0..5 {
            offscreen::pump(&mut app).unwrap();
        }
        let draw = draw_of(&app, fx, 0);
        assert!(app.world().get::<GpuDraw>(draw).is_some(), "on the GPU");
        let quads = app
            .world()
            .get::<bevy_simple_effects::DrawnQuads>(draw)
            .unwrap()
            .0;
        (bright(&mut app, 20), quads)
    };
    let (off, quads) = lit(NearFade::default());
    let (gone, _) = lit(NearFade::new(2.5, 1.0));
    let (full, _) = lit(NearFade::new(1.0, 0.5));
    eprintln!("bright pixels: off {off}, gone {gone}, full {full}");
    assert_eq!(quads, 64, "a mesh of 64 quads for 1 particle of 10000");
    assert!(off > 200);
    assert_eq!(gone, 0);
    assert_eq!(full, off);
}

// spec: SFX-182
#[test]
fn a_closed_emitter_moves_on_the_gpu_as_on_the_cpu() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // Gravity, drag and air by their exact flow, a plane and a kill region after it, from a
    // moving emitter with a jittered response; over two lifetimes.
    let mut e = smoke()
        .field(Field::Gravity(Vec3::new(0.0, -2.0, 0.3)))
        .field(Field::LinearDrag(0.3))
        .field(Field::Air {
            wind: Vec3::new(0.0, 0.35, 0.0),
            rate: Prop::Const(0.9),
        })
        .field(Field::plane(Vec3::new(0.0, -1.0, 0.0), Vec3::Y, 0.5))
        .motion(bevy_simple_effects::simple_effects::Motion::Closed);
    e.inherit_velocity = 0.5;
    e.response_jitter = 0.4;
    assert!(bevy_simple_effects::simple_effects::closed::is_closed(&e));
    let n = compare(&effect(e), 150, true, 1.0, 2e-3);
    assert!(n > 150, "{n}");
}

/// What the GPU holds after `frames` frames of `def` (one emitter on the GPU) with the camera
/// orthographic when `ortho`: the header's count, the particles' floats, the frames' steps and
/// the draw's `DrawSorted`.
fn run_gpu(
    def: &EffectDef,
    frames: u32,
    ortho: bool,
) -> (u32, Vec<f32>, Vec<(f32, Affine3A)>, bool) {
    use bevy_simple_effects::DrawSorted;
    let mut app = sim_app(SimpleEffectsPlugin::default());
    if ortho {
        let mut q = app.world_mut().query::<&mut Projection>();
        for mut p in q.iter_mut(app.world_mut()) {
            *p = Projection::Orthographic(OrthographicProjection::default_3d());
        }
    }
    let effect = place(&mut app, def);
    app.insert_resource(Travel(true));
    app.world_mut().resource_mut::<Steps>().0.clear();
    for _ in 0..frames {
        offscreen::pump(&mut app).unwrap();
    }
    freeze(&mut app);
    let steps = std::mem::take(&mut app.world_mut().resource_mut::<Steps>().0);
    let sorted = app
        .world()
        .get::<DrawSorted>(draw_of(&app, effect, 0))
        .is_some_and(|s| s.0);
    let (count, data) = read(&mut app, effect, 0);
    (count, data, steps, sorted)
}

/// Runs `def` (one emitter on the GPU, sorting) for `frames` frames, the camera orthographic
/// when `ortho`, and checks the draw's buffer against the same run unsorted and the CPU twin:
/// the same count; the CPU's live particles first, each bit for bit the unsorted run's particle
/// of its seed, in back-to-front order for the camera; then the empty slots. Returns the live
/// particles.
fn compare_sorted(def: &EffectDef, frames: u32, ortho: bool) -> usize {
    use bevy_simple_effects::simple_effects::{ParticleSort, SortView, sort};
    let mut plain = def.clone();
    plain.emitters[0].appearance.sort = ParticleSort::Off;
    let (count, data, steps, sorted) = run_gpu(def, frames, ortho);
    let (plain_count, plain_data, _, plain_sorted) = run_gpu(&plain, frames, ortho);
    assert!(sorted && !plain_sorted, "DrawSorted");
    assert_eq!(count, plain_count);
    let twin = twin(def, &steps, &Inputs::default());
    assert_eq!(count, twin.high, "the header's count is the high mark");
    // The camera at (0, 0, 8) looking down −Z.
    let view = if ortho {
        SortView::Orthographic {
            forward: Vec3::NEG_Z,
        }
    } else {
        SortView::Perspective {
            eye: Vec3::new(0.0, 0.0, 8.0),
        }
    };
    let emitter = &def.emitters[0];
    let custom = emitter.custom.len();
    let stride = 4 + custom + usize::from(emitter.appearance.facing.is_perp());
    let floats = stride * 4;
    let rows = twin.cpu.batches()[0].rows();
    let ages: BTreeMap<u32, f32> = rows.iter().map(|r| (r.seed, r.age)).collect();
    let live = rows.len();
    // The unsorted run's particle of each seed, by its slot (SFX-151).
    let plain_of = |seed: u32| -> &[f32] {
        let slot = twin.slots[&seed] as usize;
        &plain_data[slot * floats..(slot + 1) * floats]
    };
    let mut last: Option<(u32, u32)> = None;
    for i in 0..count as usize {
        let mine = &data[i * floats..(i + 1) * floats];
        if i < live {
            let got = gpu_row(&data, i as u32, stride, custom);
            let age = ages
                .get(&got.seed)
                .unwrap_or_else(|| panic!("entry {i}: seed {} is no live particle", got.seed));
            assert!(
                near(got.age, *age, 1e-5),
                "entry {i}: age {} vs {age}",
                got.age
            );
            let want = plain_of(got.seed);
            assert!(
                mine.iter()
                    .zip(want)
                    .all(|(a, b)| a.to_bits() == b.to_bits()),
                "entry {i}: {mine:?} is not the unsorted run's {want:?}"
            );
            // Back to front, exactly as the core orders (key bits descending, then slot).
            let at = (
                sort::key_bits(view.key(got.position)),
                twin.slots[&got.seed],
            );
            if let Some(prev) = last {
                assert!(
                    prev.0 > at.0 || (prev.0 == at.0 && prev.1 < at.1),
                    "entry {i}: {at:?} after {prev:?}"
                );
            }
            last = Some(at);
        } else {
            assert!(
                mine.iter().all(|&x| x == 0.0),
                "entry {i} past the live ones is empty"
            );
        }
    }
    // Each live particle once.
    let mut seen: Vec<u32> = (0..live as u32)
        .map(|i| gpu_row(&data, i, stride, custom).seed)
        .collect();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), live);
    live
}

// spec: SFX-188
#[test]
fn a_sorting_gpu_emitter_draws_back_to_front_what_the_cpu_holds() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let mut e = smoke();
    e.appearance.sort = bevy_simple_effects::simple_effects::ParticleSort::BackToFront;
    e.appearance.blend = bevy_simple_effects::simple_effects::Blend::Alpha;
    // Perspective and orthographic; a perp facing with a channel (a longer stride) too.
    assert!(compare_sorted(&effect(e.clone()), 90, false) > 100);
    assert!(compare_sorted(&effect(e.clone()), 90, true) > 100);
    let mut perp = e.custom(
        "heat",
        Prop::curve(
            Input::ParticleAgeNorm,
            Curve::linear(&[(0.0, Vec4::ONE), (1.0, Vec4::ZERO)]),
        ),
    );
    perp.appearance.facing = Facing::Perp {
        viewing_angle_fade: 0.0,
    };
    assert!(compare_sorted(&effect(perp), 60, false) > 50);
}

// spec: SFX-188
#[test]
fn a_gpu_emitter_that_does_not_sort_keeps_its_slots_order() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // Not sorting: each particle in its own slot, as the CPU twin placed it.
    let (count, data, steps, sorted) = run_gpu(&effect(smoke()), 60, false);
    assert!(!sorted);
    let twin = twin(&effect(smoke()), &steps, &Inputs::default());
    assert_eq!(count, twin.high);
    let rows = twin.cpu.batches()[0].rows();
    assert!(rows.len() > 50);
    for row in &rows {
        let slot = twin.slots[&row.seed];
        assert_eq!(gpu_row(&data, slot, 4, 0).seed, row.seed, "slot {slot}");
    }
}

/// The live particles of emitter `e` of a sorting draw's buffer (`stride` 4), in the buffer's
/// order: their key bits for `view` and slot by the twin's `slots`; checks the order is the
/// core's (bits descending, then slot) and the rest of the drawn slots empty.
fn sorted_entries(
    data: &[f32],
    count: u32,
    slots: &BTreeMap<u32, u32>,
    view: bevy_simple_effects::simple_effects::SortView,
) -> Vec<(u32, u32)> {
    use bevy_simple_effects::simple_effects::sort;
    let mut out: Vec<(u32, u32)> = Vec::new();
    for i in 0..count {
        let got = gpu_row(data, i, 4, 0);
        if got.lifetime > 0.0 {
            assert_eq!(
                out.len(),
                i as usize,
                "entry {i}: a live particle after an empty one"
            );
            out.push((sort::key_bits(view.key(got.position)), slots[&got.seed]));
        } else {
            assert!(
                data[i as usize * 16..(i as usize + 1) * 16]
                    .iter()
                    .all(|&x| x == 0.0)
            );
        }
    }
    for w in out.windows(2) {
        assert!(
            w[0].0 > w[1].0 || (w[0].0 == w[1].0 && w[0].1 < w[1].1),
            "{w:?}"
        );
    }
    out
}

// spec: SFX-187, SFX-188
#[test]
fn gpu_sorts_share_their_stages_keep_ties_by_slot_and_follow_toggles_and_the_camera() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy_simple_effects::simple_effects::{ParticleSort, SortView};
    use bevy_simple_effects::{DrawSorted, EffectRegistry};
    // Emitter 0: smoke of 512; emitter 1: 64 still particles at one point (equal keys: by slot).
    let mut big = smoke();
    big.appearance.sort = ParticleSort::BackToFront;
    let mut ties = smoke()
        .capacity(64)
        .rate(40.0)
        .shape(Shape::Point)
        .speed(0.0, 0.0);
    ties.name = "ties".into();
    ties.appearance.sort = ParticleSort::BackToFront;
    let def = EffectDef::new("sim").emitter(big).emitter(ties);
    let mut app = sim_app(SimpleEffectsPlugin::default());
    let fx = place(&mut app, &def);
    // Still, so every one of emitter 1's particles is at the effect's place.
    app.insert_resource(Travel(false));
    app.world_mut().resource_mut::<Steps>().0.clear();
    for _ in 0..60 {
        offscreen::pump(&mut app).unwrap();
    }
    freeze(&mut app);
    let steps = std::mem::take(&mut app.world_mut().resource_mut::<Steps>().0);
    let twin = twin(&def, &steps, &Inputs::default());
    let view = SortView::Perspective {
        eye: Vec3::new(0.0, 0.0, 8.0),
    };
    let sorted = |app: &App, e: usize| {
        app.world()
            .get::<DrawSorted>(draw_of(app, fx, e))
            .map(|s| s.0)
    };
    let check_sorted = |app: &mut App| {
        assert_eq!(sorted(app, 0), Some(true));
        assert_eq!(sorted(app, 1), Some(true));
        let (count, data) = read(app, fx, 0);
        assert!(sorted_entries(&data, count, &twin.slots, view).len() > 50);
        let (count, data) = read(app, fx, 1);
        let ties = sorted_entries(&data, count, &twin.slots, view);
        assert!(ties.len() > 20, "{}", ties.len());
        assert!(ties.windows(2).all(|w| w[0].0 == w[1].0), "{ties:?}");
    };
    // Each live particle of emitter `e` in its own slot.
    let check_slots = |app: &mut App, e: usize| {
        let (_, data) = read(app, fx, e);
        let rows = twin.cpu.batches()[e].rows();
        assert!(rows.len() > 20);
        for row in &rows {
            let slot = twin.slots[&row.seed];
            assert_eq!(
                gpu_row(&data, slot, 4, 0).seed,
                row.seed,
                "emitter {e} slot {slot}"
            );
        }
    };
    check_sorted(&mut app);
    // Sorting switched off by the parameter: the slots' order again; back on: sorted.
    let mut off = def.clone();
    off.emitters[0].appearance.sort = ParticleSort::Off;
    app.world_mut().resource_mut::<EffectRegistry>().insert(off);
    for _ in 0..3 {
        offscreen::pump(&mut app).unwrap();
    }
    assert_eq!(sorted(&app, 0), Some(false));
    check_slots(&mut app, 0);
    app.world_mut()
        .resource_mut::<EffectRegistry>()
        .insert(def.clone());
    for _ in 0..3 {
        offscreen::pump(&mut app).unwrap();
    }
    check_sorted(&mut app);
    // Without a sort camera (the only one switched off): the slots' order.
    let mut q = app.world_mut().query::<&mut Camera>();
    for mut c in q.iter_mut(app.world_mut()) {
        c.is_active = false;
    }
    for _ in 0..3 {
        offscreen::pump(&mut app).unwrap();
    }
    assert_eq!(sorted(&app, 0), Some(false));
    assert_eq!(sorted(&app, 1), Some(false));
    check_slots(&mut app, 0);
    check_slots(&mut app, 1);
}

// spec: SFX-211
#[test]
fn the_shadow_pass_writes_what_the_core_computes_for_cpu_and_gpu_emitters() {
    use bevy_simple_effects::shadow::ShadowBuffer;
    use bevy_simple_effects::simple_effects::self_shadow::{self as core, ShadowParticle};
    use bevy_simple_effects::simple_effects::{SelfShadow, ShadowLight};
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // The CPU case: a burst at the origin lit from a direction. The GPU case: a burst whose
    // particles die at different times (empty slots among the drawn ones) in an effect moved and
    // turned away from the origin, lit from a point in its own space.
    let at = Transform::from_xyz(6.0, 0.5, -2.0).with_rotation(Quat::from_rotation_z(0.4));
    let cases = [
        (
            Simulation::Cpu,
            ShadowLight::Direction(Vec3::new(0.3, 1.0, 0.2)),
            Transform::IDENTITY,
        ),
        (
            Simulation::Gpu,
            ShadowLight::Point(Vec3::new(0.0, -1.0, 0.0)),
            at,
        ),
    ];
    for (sim, light, place_at) in cases {
        let mut app = sim_app(SimpleEffectsPlugin::default());
        // A thin cloud: some hundred puffs within about a unit.
        let shadow = SelfShadow {
            density: 0.05,
            light,
            cells: 24,
        };
        let mut e = smoke()
            .speed(0.5, 0.5)
            .size(0.4)
            .color(Vec4::new(0.6, 0.6, 0.6, 0.8))
            .field(Field::LinearDrag(2.0));
        e = match sim {
            Simulation::Cpu => e
                .rate(0.0)
                .burst(Burst {
                    time: 0.0,
                    count: 300,
                    ..Default::default()
                })
                .lifetime(100.0, 0.0),
            // One burst whose particles die at different times: empty slots below the highest
            // live one.
            _ => e
                .rate(0.0)
                .burst(Burst {
                    time: 0.0,
                    count: 300,
                    ..Default::default()
                })
                .lifetime(0.7, 0.6),
        };
        e.simulation = sim;
        e.appearance.lit = 1.0;
        e.appearance.self_shadow = Some(shadow);
        let def = effect(e);
        let fx = place(&mut app, &def);
        app.world_mut().entity_mut(fx).insert(place_at);
        for _ in 0..40 {
            offscreen::pump(&mut app).unwrap();
        }
        freeze(&mut app);
        for _ in 0..3 {
            offscreen::pump(&mut app).unwrap();
        }
        let draw = draw_of(&app, fx, 0);
        assert_eq!(
            app.world().get::<GpuDraw>(draw).is_some(),
            sim == Simulation::Gpu,
            "{sim:?}"
        );
        let data = read_all(&mut app, fx, 0);
        let count = data[0].to_bits() as usize;
        assert!(count >= 100, "{sim:?}: {count} drawn");
        let handle = app
            .world()
            .get::<ShadowBuffer>(draw)
            .unwrap()
            .buffer
            .clone();
        let got = read_buffer(&mut app, handle.clone());
        // The pass reads every drawn slot as packed.
        let particles: Vec<ShadowParticle> = (0..count)
            .map(|k| {
                let v = &data[4 + k * 16..4 + k * 16 + 16];
                ShadowParticle {
                    position: Vec3::new(v[0], v[1], v[2]),
                    alpha: v[11],
                    size: v[7],
                    lifetime: v[14],
                }
            })
            .collect();
        let empty = particles.iter().filter(|p| !p.live()).count();
        if sim == Simulation::Gpu {
            assert!(
                empty > 0,
                "the GPU draw has empty slots among its drawn ones"
            );
        }
        let affine = place_at.compute_affine();
        let want = core::self_shadow(&particles, light.world(&affine), &shadow);
        let mut worst = 0f32;
        for k in 0..count {
            worst = worst.max((got[k] - want[k]).abs());
        }
        assert!(worst < 1e-3, "{sim:?}: worst difference {worst}");
        assert!(
            got[count..].iter().all(|t| *t == 1.0),
            "{sim:?}: slots past the count"
        );
        // Not trivially lit: some particles well in shadow, some well lit; the cloud's own box,
        // not one stretched to the origin by the empty slots.
        let live: Vec<f32> = (0..count)
            .filter(|&k| particles[k].live())
            .map(|k| want[k])
            .collect();
        let lo = live.iter().copied().fold(1f32, f32::min);
        let hi = live.iter().copied().fold(0f32, f32::max);
        assert!(lo < 0.6 && hi > 0.8, "{sim:?}: {lo}..{hi} ({empty} empty)");
        // Made unlit, the draw is no longer shaded: its buffer back to ones.
        let mut unlit = def.clone();
        unlit.emitters[0].appearance.lit = 0.0;
        app.register_effect(unlit);
        for _ in 0..4 {
            offscreen::pump(&mut app).unwrap();
        }
        let got = read_buffer(&mut app, handle);
        assert!(got.iter().all(|t| *t == 1.0), "{sim:?}: ones once unlit");
    }
}

// spec: SFX-215, SFX-216
#[test]
fn a_gpu_emitter_flows_around_an_obstacle_as_the_cpu_does() {
    use bevy_simple_effects::simple_effects::ObstacleResponse;
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // Rising smoke into a ball above it: pushed out and dragged (a still ball: no drag change).
    let e = smoke()
        .field(Field::Gravity(Vec3::new(0.0, 2.0, 0.0)))
        .obstacles(ObstacleResponse {
            push: 1.0,
            drag: 3.0,
            reach: 0.3,
        });
    let ball = (
        bevy_simple_effects::EffectObstacle::sphere(0.4),
        Vec3::new(0.0, 0.8, 0.0),
    );
    let n = compare_with(&effect(e.clone()), 50, false, 1.0, 2e-3, &[ball]);
    assert!(n > 50, "{n} compared");
    // A `Local` emitter on a travelling effect meets a capsule and the ball through its
    // transform's inverse (SFX-214), on the GPU as on the CPU.
    let mut local = e;
    local.space = bevy_simple_effects::simple_effects::Space::Local;
    let bar = (
        bevy_simple_effects::EffectObstacle::capsule(0.5, 0.15),
        Vec3::new(0.3, 0.5, 0.0),
    );
    let n = compare_with(&effect(local), 50, true, 1.0, 2e-3, &[ball, bar]);
    assert!(n > 50, "{n} compared");
}

// spec: SFX-229
#[test]
fn a_prewarmed_gpu_emitter_is_the_cpu_s_from_its_first_frame() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // Steady (the GPU plays the prewarm's 90 steps): smoke in air, drag and turbulence that
    // grows with the age, each particle with its own response.
    let mut e = smoke()
        .field(Field::LinearDrag(0.3))
        .field(Field::Noise {
            strength: age_curve(&[(0.0, 0.3), (1.0, 1.2)]),
            frequency: 0.55,
            scroll: Vec3::new(0.0, 0.2, 0.0),
            seed: 3,
            bounds: Bounds::Everywhere,
        })
        .field(Field::Air {
            wind: Vec3::new(0.0, 0.35, 0.0),
            rate: Prop::Const(0.9),
        });
    e.response_jitter = 0.4;
    assert!(bevy_simple_effects::simple_effects::gpu::steady(&e));
    let def = effect(e).prewarm(1.5);
    // The first frame alone: the steady smoke, as the CPU holds it.
    let n = compare(&def, 1, false, 1.0, 2e-3);
    assert!(n > 150, "{n}");
    // And later, travelling, at another intensity.
    let n = compare(&def, 40, true, 0.6, 2e-3);
    assert!(n > 150, "{n}");

    // Planes and a kill region within the prewarm: particles bounce and die in the replay.
    let bouncing = smoke()
        .lifetime(2.0, 0.2)
        .speed(1.5, 0.3)
        .field(Field::Gravity(Vec3::new(0.0, -3.0, 0.0)))
        .field(Field::Plane {
            point: Vec3::new(0.0, -0.6, 0.0),
            normal: Vec3::Y,
            restitution: 0.5,
            friction: 0.2,
            kill: false,
        })
        .field(Field::Kill {
            bounds: Bounds::Sphere {
                center: Vec3::ZERO,
                radius: 1.6,
            },
            inside: false,
        });
    let def = effect(bouncing).prewarm(2.0);
    let n = compare(&def, 1, false, 1.0, 2e-3);
    assert!(n > 100, "{n}");
    let n = compare(&def, 20, false, 1.0, 2e-3);
    assert!(n > 100, "{n}");

    // A closed emitter (SFX-182) replays by its exact flow.
    let closed = smoke()
        .field(Field::Gravity(Vec3::new(0.0, -1.0, 0.0)))
        .field(Field::LinearDrag(0.8));
    let n = compare(&effect(closed).prewarm(1.0), 1, false, 1.0, 2e-3);
    assert!(n > 150, "{n}");

    // An obstacle (SFX-228): left out of the replayed steps, acting in the frames' own.
    let rising = smoke()
        .field(Field::Gravity(Vec3::new(0.0, 2.0, 0.0)))
        .obstacles(bevy_simple_effects::simple_effects::ObstacleResponse {
            push: 1.0,
            drag: 3.0,
            reach: 0.3,
        });
    let ball = (
        bevy_simple_effects::EffectObstacle::sphere(0.4),
        Vec3::new(0.0, 0.8, 0.0),
    );
    let def = effect(rising).prewarm(1.0);
    let n = compare_with(&def, 1, false, 1.0, 2e-3, &[ball]);
    assert!(n > 100, "{n}");
    let n = compare_with(&def, 12, false, 1.0, 2e-3, &[ball]);
    assert!(n > 100, "{n}");

    // Not steady (its size follows the effect's age): prewarmed on the CPU and handed over.
    let grows = smoke().field(Field::LinearDrag(0.3)).size(Prop::curve(
        Input::NodeAge,
        Curve::linear(&[(0.0, 0.2), (4.0, 1.0)]),
    ));
    assert!(!bevy_simple_effects::simple_effects::gpu::steady(&grows));
    let def = effect(grows).prewarm(1.5);
    let n = compare(&def, 1, false, 1.0, 2e-3);
    assert!(n > 150, "{n}");
    let n = compare(&def, 30, true, 1.0, 2e-3);
    assert!(n > 150, "{n}");
}

// spec: SFX-229
#[test]
fn a_prewarm_that_waits_for_the_pipeline_is_replayed_when_it_runs() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // The effect placed before the renderer has compiled anything: its first frame's records
    // (the prewarm's) wait. Particles that live long and rise at 1 unit a second.
    let e = smoke()
        .lifetime(100.0, 0.0)
        .speed(0.0, 0.0)
        .shape(Shape::sphere(0.0, false))
        .field(Field::Air {
            wind: Vec3::new(0.0, 1.0, 0.0),
            rate: Prop::Const(1000.0),
        });
    let def = effect(e).prewarm(1.0);
    let mut app = App::new();
    app.add_plugins((offscreen::plugins(), SimpleEffectsPlugin::default()))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(Travel(false))
        .init_resource::<Steps>();
    let fx = place(&mut app, &def);
    offscreen::finish(&mut app);
    let mut frames = 0;
    for _ in 0..600 {
        offscreen::pump(&mut app).unwrap();
        frames += 1;
        if app.world().resource::<GpuSimulationReady>().get() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(frames >= 2, "the pipeline is not there in the first frame");
    for _ in 0..3 {
        offscreen::pump(&mut app).unwrap();
    }
    freeze(&mut app);
    let state = &app.world().get::<EffectState>(fx).unwrap().0;
    let (age, elapsed) = (state.age(), state.elapsed());
    assert!((age - elapsed - 1.0).abs() < 1e-4, "{age} {elapsed}");
    let live = app
        .world()
        .get::<EmitterDraw>(draw_of(&app, fx, 0))
        .unwrap()
        .live;
    assert!(live >= 180, "{live}");
    // Every particle of the prewarm is held, none lost, and its steps were played, not
    // skipped: the oldest has risen through the prewarm's second (the frames it waited, it
    // aged without the air: SFX-151), and none is higher than it is old.
    let rows = gpu_live(&mut app, fx);
    assert_eq!(rows.len() as u32, live);
    let oldest = rows.iter().map(|r| r.age).fold(0.0f32, f32::max);
    assert!((oldest - age).abs() < 0.05, "{oldest} of {age}");
    let top = rows.iter().map(|r| r.position.y).fold(0.0f32, f32::max);
    assert!(top > 0.9 && top <= age + 0.05, "{top} of {age}");
    for r in &rows {
        assert!(
            r.position.y <= r.age + 0.05,
            "risen {} at age {}",
            r.position.y,
            r.age
        );
    }
}

// spec: SFX-238
#[test]
fn a_gpu_emitter_with_its_entity_s_values_and_target_is_its_cpu_twin() {
    use bevy_simple_effects::simple_effects::{Control, ControlTarget, FollowPoint};
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // Smoke drawn toward target 0 (a radial approach, field 1), with a control on its speed
    // and size and a colour control; the emitter moves and turns while the target stands.
    let e = smoke()
        .field(Field::LinearDrag(0.5))
        .field(Field::Radial {
            center: Vec3::new(0.0, 3.0, 0.0),
            strength: Prop::Const(-1.2),
            radius: 6.0,
            falloff: Curve::linear(&[(0.0, 1.0), (1.0, 0.4)]),
            approach: 2.0,
            bounds: Bounds::Everywhere,
        })
        .follow(FollowPoint::FieldCenter(1), 0);
    let def = effect(e)
        .control(
            Control::slider("drift", "Drift", (0.25, 4.0), 1.0)
                .target(ControlTarget::multiply("smoke.speed"))
                .target(ControlTarget::multiply("effect.quick.size")),
        )
        .control(
            Control::color("tint", "Tint", Vec3::ONE)
                .target(ControlTarget::set("effect.quick.color")),
        );
    let point = Vec3::new(1.5, -1.0, 0.5);
    let own = Own {
        controls: EffectControls::new()
            .slider("drift", 2.5)
            .color("tint", Vec3::new(1.0, 0.3, 0.1)),
        targets: EffectTargets::point(point),
    };
    let n = compare_as(&def, 100, true, 1.0, 3e-3, &[], &own);
    assert!(n > 100, "{n}");
    // The values and the target matter: the twin without them is another smoke, and the one
    // with them is drawn to the target.
    let steps: Vec<(f32, Affine3A)> = (0..100).map(|_| (1.0 / 60.0, Affine3A::IDENTITY)).collect();
    let with = twin_of(&def, &steps, &Inputs::default(), &[], &own);
    let without = twin(&def, &steps, &Inputs::default());
    let mean = |t: &Twin| -> (Vec3, f32) {
        let rows = t.cpu.batches()[0].rows();
        let n = rows.len() as f32;
        (
            rows.iter().map(|r| r.position).sum::<Vec3>() / n,
            rows.iter()
                .map(|r| r.color[1] / r.color[0].max(1e-6))
                .sum::<f32>()
                / n,
        )
    };
    let ((at, green), (at_plain, green_plain)) = (mean(&with), mean(&without));
    assert!(
        at.distance(point) < at_plain.distance(point) - 0.3,
        "{at:?} {at_plain:?}"
    );
    assert!(
        at_plain.y > 0.1,
        "up toward the authored centre: {at_plain:?}"
    );
    assert!(green < 0.5 && green_plain > 0.9, "{green} {green_plain}");
}

// spec: SFX-286, SFX-283
#[test]
fn an_idle_gpu_draw_runs_nothing_and_wakes_as_the_cpu_does() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // 200 at once every second living at most 0.5 s.
    let e = smoke()
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count: 200,
            repeat: Some(1.0),
            ..Default::default()
        })
        .lifetime(0.3, 0.2)
        .field(Field::LinearDrag(1.0));
    let def = effect(e);
    let mut app = sim_app(SimpleEffectsPlugin::default());
    let fx = place(&mut app, &def);
    let draw = {
        offscreen::pump(&mut app).unwrap();
        draw_of(&app, fx, 0)
    };
    let id = app.world().get::<ParticleBuffer>(draw).unwrap().buffer.id();
    let frame = |app: &App| {
        let frames = &app
            .world()
            .resource::<bevy_simple_effects::compat::simulate::SimFrames>()
            .0;
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].buffer, id);
        frames[0].idle
    };
    let hidden = |app: &App| app.world().get::<Visibility>(draw) == Some(&Visibility::Hidden);
    let (mut idle, mut ran) = (0, 0);
    for _ in 0..110 {
        offscreen::pump(&mut app).unwrap();
        let live = app.world().get::<EffectState>(fx).unwrap().0.live_of(0);
        let step = app
            .world()
            .get::<EffectState>(fx)
            .unwrap()
            .0
            .gpu_frame(0)
            .map(|f| (f.step.slots, f.spawns.len(), f.reset))
            .unwrap();
        // Idle exactly when the step visits no slot and spawns nothing; asleep while none held.
        assert_eq!(frame(&app), step == (0, 0, false), "{step:?}");
        assert_eq!(hidden(&app), live == 0);
        idle += usize::from(frame(&app));
        ran += usize::from(!frame(&app));
    }
    assert!(idle > 40 && ran > 20, "{idle} idle, {ran} run");
    // The GPU held nothing while idle, and woke with what the CPU holds after the next bursts.
    assert_eq!(compare(&def, 130, false, 1.0, 2e-3), 200);
}

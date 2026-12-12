//! Drawing mesh particles (spec docs/spec.md SFX-195). The rendering tests need a GPU: they run
//! with `FL_GPU_TESTS=1` (`just test-gpu`) and skip otherwise.

use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy_simple_effects::compat::offscreen::{self, RenderTarget, Screenshot, ScreenshotCaptured};
use bevy_simple_effects::compat::{Mesh3d, VertexAttributeValues};
use bevy_simple_effects::mesh_particles::{
    ATTRIBUTE_PARTICLE_INDEX, MeshParticleMaterial, MeshSource, builtin_mesh, replicate,
};
use bevy_simple_effects::simple_effects::mesh_particle::mesh_vertex;
use bevy_simple_effects::simple_effects::{
    Burst, EffectDef, EmitterDef, MeshOrient, MeshShape, ParticleMesh, Prop, Shape, Simulation,
    glam,
};
use bevy_simple_effects::{
    EffectState, EmitterDraw, ParticleEffect, SimpleEffectsApp, SimpleEffectsPlugin, draws_fit,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn gpu() -> bool {
    std::env::var_os("FL_GPU_TESTS").is_some()
}

fn positions(mesh: &Mesh) -> Vec<Vec3> {
    match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(p)) => p.iter().map(|v| Vec3::from(*v)).collect(),
        _ => panic!("no positions"),
    }
}

fn normals(mesh: &Mesh) -> Vec<Vec3> {
    match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(VertexAttributeValues::Float32x3(p)) => p.iter().map(|v| Vec3::from(*v)).collect(),
        _ => panic!("no normals"),
    }
}

const SHAPES: [MeshShape; 4] = [
    MeshShape::Cube,
    MeshShape::Sphere,
    MeshShape::Tetrahedron,
    MeshShape::Shard,
];

// spec: SFX-194, SFX-195
#[test]
fn the_built_in_shapes_lie_within_their_extents_and_face_outward() {
    for shape in SHAPES {
        let mesh = builtin_mesh(shape).unwrap();
        let extent = shape.extent().unwrap();
        let p = positions(&mesh);
        let n = normals(&mesh);
        let far = p.iter().map(|v| v.length()).fold(0.0f32, f32::max);
        assert!(far <= extent + 1e-5, "{shape:?}: {far} > {extent}");
        assert!(
            far >= extent - 1e-3,
            "{shape:?}: the extent is tight ({far})"
        );
        let indices: Vec<usize> = mesh.indices().unwrap().iter().collect();
        assert_eq!(indices.len() % 3, 0);
        for t in indices.chunks(3) {
            let [a, b, c] = [p[t[0]], p[t[1]], p[t[2]]];
            let face = (b - a).cross(c - a);
            let centre = (a + b + c) / 3.0;
            // Convex and centred: every face's winding and normals point away from the origin.
            assert!(face.dot(centre) > 0.0, "{shape:?}: a face winds inward");
            for k in t {
                assert!((n[*k].length() - 1.0).abs() < 1e-4);
                assert!(n[*k].dot(centre) > 0.0, "{shape:?}: a normal points inward");
            }
        }
    }
    assert!(builtin_mesh(MeshShape::Asset).is_none());
}

// spec: SFX-195
#[test]
fn copies_repeat_the_mesh_with_their_index() {
    let source = builtin_mesh(MeshShape::Tetrahedron).unwrap();
    let n = source.count_vertices();
    let ni = source.indices().unwrap().len();
    let copies = replicate(&source, 4).unwrap();
    assert_eq!(copies.count_vertices(), 4 * n);
    let Some(VertexAttributeValues::Uint32(index)) = copies.attribute(ATTRIBUTE_PARTICLE_INDEX)
    else {
        panic!("no particle index");
    };
    for (v, k) in index.iter().enumerate() {
        assert_eq!(*k as usize, v / n);
    }
    assert_eq!(positions(&copies)[3 * n..], positions(&source)[..]);
    assert_eq!(normals(&copies)[2 * n..3 * n], normals(&source)[..]);
    let indices: Vec<usize> = copies.indices().unwrap().iter().collect();
    let first: Vec<usize> = source.indices().unwrap().iter().collect();
    assert_eq!(indices.len(), 4 * ni);
    for c in 0..4 {
        for (i, k) in first.iter().enumerate() {
            assert_eq!(indices[c * ni + i], c * n + k);
        }
    }
    // Without indices: the vertices in order.
    let mut plain = source.clone();
    plain.remove_indices();
    let copies = replicate(&plain, 2).unwrap();
    let indices: Vec<usize> = copies.indices().unwrap().iter().collect();
    assert_eq!(indices, (0..2 * n).collect::<Vec<_>>());
    // A mesh without normals cannot be copied.
    let mut bare = source.clone();
    bare.remove_attribute(Mesh::ATTRIBUTE_NORMAL);
    assert!(replicate(&bare, 2).is_err());
}

fn rocks(mesh: Option<ParticleMesh>) -> EffectDef {
    let mut e = EmitterDef::new("rocks");
    e.appearance.mesh = mesh;
    EffectDef::new("rocks").emitter(e)
}

// spec: SFX-195
#[test]
fn a_mesh_on_or_off_or_another_source_builds_the_draws_anew() {
    let cube = Some(ParticleMesh::default());
    assert!(!draws_fit(&rocks(None), &rocks(cube.clone())));
    assert!(!draws_fit(&rocks(cube.clone()), &rocks(None)));
    let shard = Some(ParticleMesh {
        shape: MeshShape::Shard,
        ..ParticleMesh::default()
    });
    assert!(!draws_fit(&rocks(cube.clone()), &rocks(shard)));
    let asset = |path: &str| {
        Some(ParticleMesh {
            shape: MeshShape::Asset,
            path: path.into(),
            ..ParticleMesh::default()
        })
    };
    assert!(!draws_fit(&rocks(asset("a.glb")), &rocks(asset("b.glb"))));
    // Its other numbers keep the draws (the material is made again).
    let turned = Some(ParticleMesh {
        orient: MeshOrient::Upright,
        roughness: 0.1,
        emissive: 3.0,
        opaque: false,
        ..ParticleMesh::default()
    });
    assert!(draws_fit(&rocks(cube), &rocks(turned)));
}

/// One still particle of `mesh`: emissive red, size 1.6, turned by 0.9 radians, moving slowly
/// along −Z (the velocity orientation's axis), on the CPU or the GPU.
fn one(mesh: ParticleMesh, simulation: Simulation) -> EffectDef {
    let mut e = EmitterDef::new("rock")
        .shape(Shape::cone(0.0, 0.0))
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count: 1,
            repeat: None,
            repeat_jitter: 0.0,
            count_jitter: 0.0,
        })
        .capacity(4)
        .lifetime(100.0, 0.0)
        .speed(0.02, 0.0)
        .size(1.6)
        .color(glam::Vec4::new(1.0, 0.1, 0.05, 1.0))
        .rotation(0.9, 0.9)
        .spin(0.0, 0.0)
        .simulation(simulation);
    e.appearance.mesh = Some(ParticleMesh {
        emissive: 1.0,
        ..mesh
    });
    EffectDef::new("one").emitter(e)
}

/// A captured image: RGBA8 pixels, width, height.
type Shot = (Vec<u8>, u32, u32);

const W: u32 = 320;
const H: u32 = 240;

fn offscreen_app(camera: Transform) -> (App, Handle<Image>, Entity) {
    let mut app = App::new();
    app.add_plugins((offscreen::plugins(), SimpleEffectsPlugin::default()))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(ClearColor(Color::BLACK))
        .insert_resource(GlobalAmbientLight::NONE);
    let target = {
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        offscreen::target_image(&mut images, W, H)
    };
    let cam = app
        .world_mut()
        .spawn((
            Camera3d::default(),
            RenderTarget::Image(target.clone().into()),
            camera,
        ))
        .id();
    (app, target, cam)
}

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

/// The box of the pixels whose red is above 30: (x0, y0, x1, y1).
fn red_box(pixels: &[u8], w: u32) -> Option<(u32, u32, u32, u32)> {
    let mut b: Option<(u32, u32, u32, u32)> = None;
    for (i, p) in pixels.as_chunks::<4>().0.iter().enumerate() {
        if p[0] > 30 {
            let (x, y) = (i as u32 % w, i as u32 / w);
            b = Some(match b {
                None => (x, y, x, y),
                Some((a, c, d, e)) => (a.min(x), c.min(y), d.max(x), e.max(y)),
            });
        }
    }
    b
}

/// The side camera: from +X, looking at the origin.
fn side() -> Transform {
    Transform::from_xyz(8.0, 0.0, 0.0).looking_at(Vec3::ZERO, Vec3::Y)
}

/// `def`'s one particle rendered from the side after `frames` frames, and the box its mesh's
/// `local` vertices project to (`mesh_vertex` of the particle the core holds), in pixels.
fn render_one(
    def: EffectDef,
    local: &[Vec3],
    frames: usize,
    name: &str,
) -> (Shot, Option<(f32, f32, f32, f32)>) {
    let points: Vec<(Vec3, Vec3)> = local.iter().map(|v| (*v, Vec3::Y)).collect();
    render_one_at(def, &points, frames, name)
}

/// [`render_one`] with each vertex's own normal (a displaced mesh moves along it, SFX-332).
fn render_one_at(
    def: EffectDef,
    local: &[(Vec3, Vec3)],
    frames: usize,
    name: &str,
) -> (Shot, Option<(f32, f32, f32, f32)>) {
    let (mut app, target, cam) = offscreen_app(side());
    app.register_effect(def.clone());
    let fx = app
        .world_mut()
        .spawn((
            ParticleEffect::named("one").with_seed(3),
            Transform::IDENTITY,
        ))
        .id();
    offscreen::finish(&mut app);
    for _ in 0..frames {
        offscreen::pump(&mut app).unwrap();
    }
    // Time stands still while the picture is taken, so the particle drawn is the one read
    // below (its age, and what depends on it, the same).
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    let shot = capture(&mut app, target, name);
    let row = app.world().get::<EffectState>(fx).unwrap().0.batches()[0]
        .rows()
        .first()
        .cloned();
    let mesh = def.emitters[0].appearance.mesh.clone().unwrap();
    let world = app.world();
    let camera = world.get::<Camera>(cam).unwrap();
    let at = world.get::<GlobalTransform>(cam).unwrap();
    let projected = row.map(|row| {
        let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (v, n) in local {
            let (p, _) = mesh_vertex(
                &mesh,
                &row,
                glam::Vec3::from_array(v.to_array()),
                glam::Vec3::from_array(n.to_array()),
            );
            let s = camera
                .world_to_viewport(at, Vec3::from_array(p.to_array()))
                .unwrap();
            b = (b.0.min(s.x), b.1.min(s.y), b.2.max(s.x), b.3.max(s.y));
        }
        b
    });
    (shot, projected)
}

fn corners() -> Vec<Vec3> {
    (0..8)
        .map(|k| {
            Vec3::new(
                if k & 1 == 0 { -0.5 } else { 0.5 },
                if k & 2 == 0 { -0.5 } else { 0.5 },
                if k & 4 == 0 { -0.5 } else { 0.5 },
            )
        })
        .collect()
}

fn assert_box_matches(got: (u32, u32, u32, u32), want: (f32, f32, f32, f32), what: &str) {
    // Rasterised pixel centres lie within a pixel of the projected corners' box.
    let tol = 2.0;
    let got = (
        got.0 as f32,
        got.1 as f32,
        got.2 as f32 + 1.0,
        got.3 as f32 + 1.0,
    );
    for (g, w) in [
        (got.0, want.0),
        (got.1, want.1),
        (got.2, want.2),
        (got.3, want.3),
    ] {
        assert!(
            (g - w).abs() <= tol,
            "{what}: drawn {got:?}, the core places {want:?}"
        );
    }
}

// spec: SFX-194, SFX-195
#[test]
fn a_mesh_particle_is_drawn_where_the_core_places_it() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let shard_points: Vec<Vec3> = {
        let w = bevy_simple_effects::simple_effects::mesh_particle::SHARD_HALF_WIDTH;
        vec![
            Vec3::new(0.0, 0.5, 0.0),
            Vec3::new(0.0, -0.5, 0.0),
            Vec3::new(w, 0.0, 0.0),
            Vec3::new(-w, 0.0, 0.0),
            Vec3::new(0.0, 0.0, w),
            Vec3::new(0.0, 0.0, -w),
        ]
    };
    let cases = [
        (
            "tumble cube",
            MeshShape::Cube,
            MeshOrient::Tumble,
            glam::Vec3::ONE,
            corners(),
        ),
        (
            "upright bar",
            MeshShape::Cube,
            MeshOrient::Upright,
            glam::Vec3::new(2.0, 0.5, 0.5),
            corners(),
        ),
        (
            "velocity shard",
            MeshShape::Shard,
            MeshOrient::Velocity,
            glam::Vec3::ONE,
            shard_points,
        ),
        // SFX-197: the particle's own proportions (its seed's) on top of the scale.
        (
            "varied cube",
            MeshShape::Cube,
            MeshOrient::Upright,
            glam::Vec3::new(1.0, 1.5, 1.0),
            corners(),
        ),
    ];
    for (name, shape, orient, scale, local) in cases {
        // A GPU emitter's particles are not on the CPU: the CPU run's place is the oracle (the
        // GPU twin holds the same particle, SFX-151).
        let mut cpu_box = None;
        for sim in [Simulation::Cpu, Simulation::Gpu] {
            let mesh = ParticleMesh {
                shape,
                orient,
                scale,
                scale_jitter: if name.starts_with("varied") { 0.6 } else { 0.0 },
                ..ParticleMesh::default()
            };
            let what = format!("{name} {sim:?}");
            let ((pixels, w, _), want) = render_one(
                one(mesh, sim),
                &local,
                20,
                &format!("mesh_{}_{sim:?}", name.replace(' ', "_")),
            );
            let got = red_box(&pixels, w).unwrap_or_else(|| panic!("{what}: nothing drawn"));
            if sim == Simulation::Cpu {
                cpu_box = want;
            }
            let want = want
                .or(cpu_box)
                .unwrap_or_else(|| panic!("{what}: no particle"));
            assert_box_matches(got, want, &what);
        }
    }
}

// spec: SFX-195
#[test]
fn an_opaque_mesh_hides_the_wall_behind_it_and_a_blended_one_lets_it_through() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let centre = |opaque: bool, wall: bool| {
        let mut def = one(ParticleMesh::default(), Simulation::Cpu);
        let m = def.emitters[0].appearance.mesh.as_mut().unwrap();
        m.opaque = opaque;
        m.orient = MeshOrient::Upright;
        def.emitters[0].color = Prop::Const(glam::Vec4::new(1.0, 0.1, 0.05, 0.5));
        def.emitters[0].appearance.blend = bevy_simple_effects::simple_effects::Blend::Alpha;
        let (mut app, target, _) = offscreen_app(side());
        app.register_effect(def);
        // A blue wall behind the particle, lit by nothing (its own glow).
        let mesh = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Cuboid::new(0.1, 6.0, 6.0));
        let material = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color: Color::BLACK,
                emissive: LinearRgba::rgb(0.0, 0.0, 1.0),
                ..default()
            });
        if wall {
            app.world_mut().spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                Transform::from_xyz(-2.0, 0.0, 0.0),
            ));
        }
        app.world_mut().spawn((
            ParticleEffect::named("one").with_seed(3),
            Transform::IDENTITY,
        ));
        offscreen::finish(&mut app);
        for _ in 0..20 {
            offscreen::pump(&mut app).unwrap();
        }
        let (pixels, w, h) = capture(&mut app, target, &format!("mesh_wall_{opaque}_{wall}"));
        let i = ((h / 2) * w + w / 2) as usize * 4;
        [pixels[i], pixels[i + 1], pixels[i + 2]]
    };
    // Opaque: the wall behind is hidden, the pixel the particle's alone.
    let (solid, alone) = (centre(true, true), centre(true, false));
    assert!(alone[0] > 100, "the particle is drawn {alone:?}");
    assert_eq!(solid, alone, "opaque: the wall does not show through");
    // Blended at alpha 0.5: the wall's blue shows through.
    let (blended, alone) = (centre(false, true), centre(false, false));
    assert!(alone[0] > 30, "the blended particle is drawn {alone:?}");
    assert!(
        blended[2] > alone[2] + 30,
        "blended: the wall's blue through it {blended:?} vs {alone:?}"
    );
}

// spec: SFX-195
#[test]
fn an_asset_mesh_draws_once_loaded() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let mesh = ParticleMesh {
        shape: MeshShape::Asset,
        path: "meshes/pyramid.gltf#Mesh0/Primitive0".into(),
        orient: MeshOrient::Upright,
        ..ParticleMesh::default()
    };
    // The pyramid's apex and base corners.
    let local = vec![
        Vec3::new(0.0, 0.5, 0.0),
        Vec3::new(-0.5, -0.5, -0.5),
        Vec3::new(0.5, -0.5, -0.5),
        Vec3::new(0.5, -0.5, 0.5),
        Vec3::new(-0.5, -0.5, 0.5),
    ];
    let def = one(mesh, Simulation::Cpu);
    let ((pixels, w, _), want) = render_one(def, &local, 60, "mesh_asset_pyramid");
    let got = red_box(&pixels, w).expect("the pyramid is drawn");
    assert_box_matches(got, want.unwrap(), "pyramid");
}

// spec: SFX-195
#[test]
fn a_mesh_draw_has_its_material_and_copies() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let (mut app, _, _) = offscreen_app(side());
    app.register_effect(one(ParticleMesh::default(), Simulation::Cpu));
    app.world_mut().spawn((
        ParticleEffect::named("one").with_seed(3),
        Transform::IDENTITY,
    ));
    offscreen::finish(&mut app);
    for _ in 0..5 {
        offscreen::pump(&mut app).unwrap();
    }
    let mut q = app.world_mut().query::<(
        &EmitterDraw,
        &MeshSource,
        &Mesh3d,
        &MeshMaterial3d<MeshParticleMaterial>,
    )>();
    let (draw, _, mesh, material) = q.single(app.world()).unwrap();
    assert_eq!(draw.capacity, 4);
    let material = app
        .world()
        .resource::<Assets<MeshParticleMaterial>>()
        .get(&material.0)
        .unwrap();
    assert_eq!(material.alpha_mode, AlphaMode::Opaque);
    // The draw's mesh is the copies (render-world data), not its source.
    let (_, source, _, _) = q.single(app.world()).unwrap();
    assert_ne!(mesh.0, source.0);
    assert!(
        app.world()
            .resource::<Assets<Mesh>>()
            .get(&mesh.0)
            .is_some()
    );
    let (entity, mesh_before) = {
        let mut q = app.world_mut().query::<(Entity, &Mesh3d, &MeshSource)>();
        let (e, m, _) = q.single(app.world()).unwrap();
        (e, m.0.clone())
    };
    // SFX-079, SFX-195: the mesh's other numbers remake the material on the same draw.
    let mut def = one(ParticleMesh::default(), Simulation::Cpu);
    let m = def.emitters[0].appearance.mesh.as_mut().unwrap();
    m.orient = MeshOrient::Velocity;
    m.scale = glam::Vec3::new(1.0, 3.0, 1.0);
    m.roughness = 0.2;
    m.metallic = 0.7;
    m.emissive = 4.0;
    m.opaque = false;
    def.emitters[0].appearance.blend = bevy_simple_effects::simple_effects::Blend::Alpha;
    app.register_effect(def);
    for _ in 0..3 {
        offscreen::pump(&mut app).unwrap();
    }
    let mut q = app
        .world_mut()
        .query::<(Entity, &Mesh3d, &MeshMaterial3d<MeshParticleMaterial>)>();
    let (now, mesh_now, material) = q.single(app.world()).unwrap();
    assert_eq!(now, entity, "the same draw");
    assert_eq!(mesh_now.0, mesh_before, "the same copies");
    let material = app
        .world()
        .resource::<Assets<MeshParticleMaterial>>()
        .get(&material.0)
        .unwrap();
    assert_eq!(material.alpha_mode, AlphaMode::Blend);
    assert_eq!(
        material.mesh,
        bevy_simple_effects::mesh_particles::MeshParams {
            scale: Vec3::new(1.0, 3.0, 1.0),
            orient: 1,
            roughness: 0.2,
            metallic: 0.7,
            emissive: 4.0,
            opaque: 0,
            scale_jitter: 0.0,
            shade_jitter: 0.0,
            rock: 0,
            rock_scale: 0.0,
            rock_contrast: 0.0,
            rock_bumps: 0.0,
            displace: 0,
            displace_amount: 0.0,
            displace_end: 1.0,
            displace_scale: 0.0,
            displace_pan: Vec3::ZERO,
            displace_octaves: 1,
            displace_seeded: 0,
            volume: 0,
            volume_steps: 1,
            volume_density: 0.0,
            volume_scale: 0.0,
            volume_pan: Vec3::ZERO,
            volume_octaves: 1,
            volume_coverage: 0.0,
            volume_end: 1.0,
            volume_edge: 0.0,
            volume_lod: 0.0,
            volume_seeded: 0,
            volume_hold: 0.0,
        }
    );
    // Another shape builds the draw anew.
    app.register_effect(one(
        ParticleMesh {
            shape: MeshShape::Sphere,
            ..ParticleMesh::default()
        },
        Simulation::Cpu,
    ));
    for _ in 0..3 {
        offscreen::pump(&mut app).unwrap();
    }
    let mut q = app.world_mut().query_filtered::<Entity, With<MeshSource>>();
    let after = q.single(app.world()).unwrap();
    assert_ne!(after, entity, "a new draw");
}

// spec: SFX-195
#[test]
fn too_many_copies_are_capped() {
    use bevy_simple_effects::mesh_particles::{MAX_COPIED_VERTICES, copies_within};
    assert_eq!(copies_within(24, 1024), 1024);
    assert_eq!(
        copies_within(1 << 12, 1 << 20),
        (MAX_COPIED_VERTICES >> 12) as u32
    );
    // A mesh bigger than the cap: one copy still.
    assert_eq!(copies_within(1 << 23, 8), 1);
    assert_eq!(copies_within(0, 8), 8);
    let cube = builtin_mesh(MeshShape::Cube).unwrap();
    let n = cube.count_vertices() as u32;
    assert!(replicate(&cube, (MAX_COPIED_VERTICES as u32 / n) + 1).is_err());
    assert!(replicate(&cube, MAX_COPIED_VERTICES as u32 / n).is_ok());
}

/// The centre pixel of `def`'s one particle from the side, over black.
fn centre_pixel(def: EffectDef, setup: impl FnOnce(&mut App), name: &str) -> [u8; 3] {
    let (mut app, target, _) = offscreen_app(side());
    app.register_effect(def);
    setup(&mut app);
    app.world_mut().spawn((
        ParticleEffect::named("one").with_seed(3),
        Transform::IDENTITY,
    ));
    offscreen::finish(&mut app);
    for _ in 0..20 {
        offscreen::pump(&mut app).unwrap();
    }
    let (pixels, w, h) = capture(&mut app, target, name);
    let i = ((h / 2) * w + w / 2) as usize * 4;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

// spec: SFX-195
#[test]
fn a_blended_meshs_glow_fades_with_its_alpha_once() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // Added over black: colour · glow · alpha is the same light at alpha 1 and glow 1 as at alpha
    // 0.5 and glow 2.
    let glow = |alpha: f32, emissive: f32| {
        let mut def = one(ParticleMesh::default(), Simulation::Cpu);
        let m = def.emitters[0].appearance.mesh.as_mut().unwrap();
        m.opaque = false;
        m.emissive = emissive;
        m.orient = MeshOrient::Upright;
        def.emitters[0].color = Prop::Const(glam::Vec4::new(0.4, 0.2, 0.1, alpha));
        def.emitters[0].appearance.blend = bevy_simple_effects::simple_effects::Blend::Add;
        // An HDR camera: blended in linear light, tone mapped after (without one, Bevy tone
        // maps each draw before it is blended, as its own materials do).
        centre_pixel(
            def,
            |app| {
                let mut q = app.world_mut().query_filtered::<Entity, With<Camera3d>>();
                let cams: Vec<Entity> = q.iter(app.world()).collect();
                for c in cams {
                    app.world_mut()
                        .entity_mut(c)
                        .insert(bevy_simple_effects::compat::Hdr);
                }
            },
            &format!("mesh_glow_{alpha}"),
        )
    };
    let (full, half) = (glow(1.0, 1.0), glow(0.5, 2.0));
    assert!(full[0] > 40, "drawn {full:?}");
    for k in 0..3 {
        assert!(
            (i32::from(full[k]) - i32::from(half[k])).abs() <= 2,
            "{full:?} vs {half:?}"
        );
    }
}

// spec: SFX-194, SFX-195
#[test]
fn a_mesh_is_lit_on_the_side_facing_the_light() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // A cube not turned, its +X face toward the camera; a sun shining toward −X lights that
    // face, one shining toward +X lights only the far side.
    let lit = |toward: Vec3| {
        let mut def = one(ParticleMesh::default(), Simulation::Cpu);
        let m = def.emitters[0].appearance.mesh.as_mut().unwrap();
        m.emissive = 0.0;
        m.orient = MeshOrient::Upright;
        def.emitters[0].rotation = (0.0, 0.0);
        centre_pixel(
            def,
            move |app| {
                app.world_mut().spawn((
                    DirectionalLight {
                        illuminance: 10_000.0,
                        ..default()
                    },
                    Transform::default().looking_to(toward, Vec3::Y),
                ));
            },
            &format!("mesh_lit_{}", toward.x),
        )
    };
    let (front, back) = (lit(Vec3::NEG_X), lit(Vec3::X));
    assert!(front[0] > 60, "the face toward the light is lit {front:?}");
    assert!(back[0] < 10, "the face away from it is dark {back:?}");
}

// spec: SFX-198
#[test]
fn the_rock_pattern_drawn_is_the_cores() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy_simple_effects::simple_effects::RockSurface;
    use bevy_simple_effects::simple_effects::mesh_particle::rock_surface;
    // A big cube not turned, its +X face toward the camera, glowing (no lights) and mottled by
    // the rock surface only (no bumps): each pixel of the face is the core's shade there.
    let rock = RockSurface {
        scale: 2.0,
        contrast: 1.0,
        bumps: 0.0,
    };
    let mut def = one(
        ParticleMesh {
            orient: MeshOrient::Upright,
            rock: Some(rock),
            ..ParticleMesh::default()
        },
        Simulation::Cpu,
    );
    def.emitters[0].rotation = (0.0, 0.0);
    def.emitters[0].size = Prop::Const(3.0);
    def.emitters[0].color = Prop::Const(glam::Vec4::new(0.3, 0.3, 0.3, 1.0));
    let (mut app, target, cam) = offscreen_app(side());
    app.register_effect(def);
    let fx = app
        .world_mut()
        .spawn((
            ParticleEffect::named("one").with_seed(3),
            Transform::IDENTITY,
        ))
        .id();
    offscreen::finish(&mut app);
    for _ in 0..20 {
        offscreen::pump(&mut app).unwrap();
    }
    let (pixels, w, _) = capture(&mut app, target, "mesh_rock_pattern");
    let row = app.world().get::<EffectState>(fx).unwrap().0.batches()[0]
        .rows()
        .first()
        .cloned()
        .unwrap();
    let world = app.world();
    let camera = world.get::<Camera>(cam).unwrap();
    let at = world.get::<GlobalTransform>(cam).unwrap();
    // Points on the face (local x = 0.5), away from its edges.
    let mut pairs = Vec::new();
    for j in 0..7 {
        for k in 0..7 {
            let local = glam::Vec3::new(0.5, -0.35 + 0.1 * j as f32, -0.35 + 0.1 * k as f32);
            let (shade, _) = rock_surface(&rock, local, glam::Vec3::X, row.seed);
            let p = row.position + local * row.size;
            let s = camera
                .world_to_viewport(at, Vec3::from_array(p.to_array()))
                .unwrap();
            let i = (s.y as u32 * w + s.x as u32) as usize * 4;
            pairs.push((shade, pixels[i]));
        }
    }
    // The drawn brightness rises with the core's shade (rank correlation).
    let rank = |v: Vec<f32>| {
        let mut idx: Vec<usize> = (0..v.len()).collect();
        idx.sort_by(|a, b| v[*a].total_cmp(&v[*b]));
        let mut r = vec![0.0; v.len()];
        for (k, i) in idx.into_iter().enumerate() {
            r[i] = k as f32;
        }
        r
    };
    let a = rank(pairs.iter().map(|p| p.0).collect());
    let b = rank(pairs.iter().map(|p| f32::from(p.1)).collect());
    let n = a.len() as f32;
    let d2: f32 = a.iter().zip(&b).map(|(x, y)| (x - y) * (x - y)).sum();
    let rho = 1.0 - 6.0 * d2 / (n * (n * n - 1.0));
    assert!(
        rho > 0.9,
        "drawn and core shade agree: rho {rho}, {pairs:?}"
    );
    let (lo, hi) = pairs
        .iter()
        .fold((u8::MAX, 0u8), |(a, b), p| (a.min(p.1), b.max(p.1)));
    assert!(hi - lo > 40, "the face is mottled {lo}..{hi}");
}

// spec: SFX-333
#[test]
fn a_displaced_globe_is_drawn_where_the_core_moves_its_vertices() {
    use bevy_simple_effects::mesh_particles::MeshParams;
    use bevy_simple_effects::simple_effects::{Displace, Surface, surface};
    // The uniform holds the displacement's numbers (the octaves held to 1..=4).
    let numbers = MeshParams::of(&ParticleMesh {
        displace: Some(Displace {
            amount: -0.25,
            end: 2.0,
            scale: 4.0,
            octaves: 7,
            pan: glam::Vec3::new(0.5, 1.0, -2.0),
            seeded: false,
        }),
        ..ParticleMesh::default()
    });
    assert_eq!(
        (
            numbers.displace,
            numbers.displace_amount,
            numbers.displace_end,
            numbers.displace_scale,
            numbers.displace_pan,
            numbers.displace_octaves,
            numbers.displace_seeded
        ),
        (1, -0.25, 2.0, 4.0, Vec3::new(0.5, 1.0, -2.0), 4, 0)
    );
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let s = Surface {
        segments: 48,
        rings: 24,
        ..Surface::default()
    };
    let built = surface::build(MeshShape::Globe, &s).unwrap();
    let points: Vec<(Vec3, Vec3)> = built
        .positions
        .iter()
        .zip(&built.normals)
        .map(|(p, n)| {
            (
                Vec3::from_array(p.to_array()),
                Vec3::from_array(n.to_array()),
            )
        })
        .collect();
    // Lumps up to most of the globe's radius high, its own pattern per seed, scrolling and
    // growing over the life: at the age drawn (a third of a second of a two-second life) the
    // amount and the pattern both differ from birth's, and the age differs from its share, so
    // the vertex stage's age inputs, `end` and `pan` all show in the outline.
    let displace = Displace {
        amount: 0.3,
        end: 2.5,
        scale: 1.5,
        octaves: 2,
        pan: glam::Vec3::new(0.4, 1.5, -0.3),
        ..Displace::default()
    };
    let mut boxes = Vec::new();
    for moved in [None, Some(displace)] {
        let mut cpu_box = None;
        for sim in [Simulation::Cpu, Simulation::Gpu] {
            let mesh = ParticleMesh {
                shape: MeshShape::Globe,
                orient: MeshOrient::Upright,
                surface: s,
                displace: moved,
                ..ParticleMesh::default()
            };
            let what = format!(
                "globe {} {sim:?}",
                if moved.is_some() {
                    "displaced"
                } else {
                    "plain"
                }
            );
            let mut def = one(mesh, sim);
            def.emitters[0].lifetime = Prop::Const(2.0);
            let ((pixels, w, _), want) = render_one_at(def, &points, 20, &what.replace(' ', "_"));
            let got = red_box(&pixels, w).unwrap_or_else(|| panic!("{what}: nothing drawn"));
            if sim == Simulation::Cpu {
                cpu_box = want;
            }
            let want = want
                .or(cpu_box)
                .unwrap_or_else(|| panic!("{what}: no particle"));
            assert_box_matches(got, want, &what);
            if sim == Simulation::Cpu {
                boxes.push(want);
            }
        }
    }
    // The lumps show: the displaced globe's outline is not the plain one's.
    let (a, b) = (boxes[0], boxes[1]);
    let apart = (a.0 - b.0).abs() + (a.1 - b.1).abs() + (a.2 - b.2).abs() + (a.3 - b.3).abs();
    assert!(apart > 8.0, "{a:?} {b:?}");
}

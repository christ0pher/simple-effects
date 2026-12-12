//! Surface shapes and shaded mesh particles drawn (spec docs/spec.md SFX-324..SFX-326): the
//! adapter's meshes are the core's, and a camera-facing shaded disc's pixels are what
//! `simple_effects::shade` predicts. The drawing tests need a GPU (`FL_GPU_TESTS=1`).

use crate::shade::{DISTANCE, SIZE, draw, gpu, scale, srgb, still};
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;
use bevy_simple_effects::mesh_particles::{builtin_mesh, replicate, surface_mesh};
use bevy_simple_effects::simple_effects::glam::{Vec2 as V2, Vec3 as V3, Vec4 as V4};
use bevy_simple_effects::simple_effects::shade::{
    self, Coords, Layer, Mask, Shade, ShadeInput, Source,
};
use bevy_simple_effects::simple_effects::surface::{self, Surface};
use bevy_simple_effects::simple_effects::{MeshOrient, MeshShape, ParticleMesh};

const SURFACES: [MeshShape; 6] = [
    MeshShape::Disc,
    MeshShape::Ring,
    MeshShape::Tube,
    MeshShape::Dome,
    MeshShape::Globe,
    MeshShape::Torus,
];

fn floats3(m: &Mesh, a: bevy::mesh::MeshVertexAttribute) -> Vec<[f32; 3]> {
    match m.try_attribute_option(a) {
        Ok(Some(VertexAttributeValues::Float32x3(v))) => v.clone(),
        other => panic!("{other:?}"),
    }
}

fn uvs(m: &Mesh) -> Vec<[f32; 2]> {
    match m.try_attribute_option(Mesh::ATTRIBUTE_UV_0) {
        Ok(Some(VertexAttributeValues::Float32x2(v))) => v.clone(),
        other => panic!("{other:?}"),
    }
}

fn indices(m: &Mesh) -> Vec<u32> {
    m.try_indices_option()
        .unwrap()
        .unwrap()
        .iter()
        .map(|i| i as u32)
        .collect()
}

// spec: SFX-324, SFX-326
#[test]
fn the_adapters_surfaces_are_the_cores() {
    let s = Surface {
        segments: 12,
        rings: 5,
        sweep: 0.6,
        taper: 0.4,
        ..Default::default()
    };
    for shape in SURFACES {
        let core = surface::build(shape, &s).unwrap();
        let mesh = surface_mesh(shape, &s).unwrap();
        let p: Vec<[f32; 3]> = core.positions.iter().map(|v| v.to_array()).collect();
        let n: Vec<[f32; 3]> = core.normals.iter().map(|v| v.to_array()).collect();
        let uv: Vec<[f32; 2]> = core.uvs.iter().map(|v| v.to_array()).collect();
        assert_eq!(floats3(&mesh, Mesh::ATTRIBUTE_POSITION), p, "{shape:?}");
        assert_eq!(floats3(&mesh, Mesh::ATTRIBUTE_NORMAL), n, "{shape:?}");
        assert_eq!(uvs(&mesh), uv, "{shape:?}");
        assert_eq!(indices(&mesh), core.indices, "{shape:?}");
        // The built-in mesh of a surface is its default one.
        let d = surface::build(shape, &Surface::default()).unwrap();
        assert_eq!(indices(&builtin_mesh(shape).unwrap()), d.indices);
        // Copies carry the UVs, once per copy.
        let copies = replicate(&mesh, 3).unwrap();
        let want: Vec<[f32; 2]> = uv.iter().cycle().take(uv.len() * 3).copied().collect();
        assert_eq!(uvs(&copies), want, "{shape:?}");
    }
    // A mesh without UVs (the flat-shaded tetrahedron): its copies carry zeros.
    let tetra = builtin_mesh(MeshShape::Tetrahedron).unwrap();
    assert!(
        tetra
            .try_attribute_option(Mesh::ATTRIBUTE_UV_0)
            .unwrap()
            .is_none()
    );
    let copies = replicate(&tetra, 2).unwrap();
    assert!(uvs(&copies).iter().all(|u| *u == [0.0, 0.0]));
    assert_eq!(uvs(&copies).len(), 2 * 12);
}

// spec: SFX-325, SFX-326
#[test]
fn the_shaders_turn_toward_the_camera_and_shade_the_mesh() {
    let mesh = include_str!("../../src/mesh_particle.wesl");
    assert!(mesh.contains("// simple_effects::mesh_particle::mesh_rotation_seen."));
    assert!(mesh.contains("if mesh_params.orient == 3u {"));
    assert!(mesh.contains("view.world_position - v0.xyz"));
    assert!(mesh.contains("@location(3) uv: vec2<f32>,"));
    let frag = include_str!("../../src/shade_mesh.wesl");
    assert!(frag.contains(
        "import bevy_simple_effects::looks::shade::{shade, shade_evaluate, shade_ramp};"
    ));
    assert!(frag.contains("let facing = abs(dot(normalize(in.world_normal), v));"));
}

/// A still `shape` of `stack` at the origin, `SIZE` across, turned by `orient`.
fn shaded(
    shape: MeshShape,
    orient: MeshOrient,
    surface: Surface,
    stack: Shade,
    color: V4,
) -> bevy_simple_effects::simple_effects::EffectDef {
    let mut def = still(stack, color, &[]);
    def.emitters[0].appearance.mesh = Some(ParticleMesh {
        shape,
        orient,
        opaque: false,
        surface,
        ..Default::default()
    });
    def
}

// spec: SFX-326
#[test]
fn a_shaded_disc_draws_what_the_core_predicts() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let stack = Shade::layers([
        Layer {
            twist: 0.4,
            ..Layer::new(Source::Noise).scale(6.0, 3.0).pan(0.0, 0.1)
        },
        Layer::new(Source::Solid)
            .op(shade::Op::Max)
            .levels(0.0, 3.0),
    ])
    .coords(Coords::Polar)
    .mask(Mask {
        radial: 0.0,
        fresnel: 1.0,
        fresnel_floor: 0.4,
        ..Default::default()
    });
    let color = V4::new(1.0, 0.7, 0.3, 1.0);
    let ((px, w, _), seed, age) = draw(
        shaded(
            MeshShape::Disc,
            MeshOrient::Camera,
            Surface::default(),
            stack.clone(),
            color,
        ),
        None,
        "surface_disc",
    );
    let packed = shade::pack(&stack, None);
    let k = scale();
    let (mut ok, mut n, mut worst) = (0usize, 0usize, 0.0f32);
    for py in (0..240).step_by(4) {
        for pxi in (0..320).step_by(4) {
            let x = (pxi as f32 + 0.5 - 160.0) / k;
            let y = (120.0 - (py as f32 + 0.5)) / k;
            // Turned toward the camera on +Z, the disc's local (x, z) is the world's (x, −y).
            let uv = V2::new(0.5 + x / SIZE, 0.5 - y / SIZE);
            // Leave out its rim (a polygon of 48 sides, partly covered pixels).
            if (uv * 2.0 - V2::ONE).length() > 0.97 {
                continue;
            }
            let facing = V3::Z.dot((V3::new(0.0, 0.0, DISTANCE) - V3::new(x, y, 0.0)).normalize());
            let want = shade::evaluate_packed(
                &packed,
                &ShadeInput {
                    uv,
                    age,
                    age_norm: age / 1000.0,
                    seed,
                    facing,
                    color,
                    ..Default::default()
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
    let share = ok as f32 / n as f32;
    eprintln!("disc: {share:.4} within 3/255, worst {worst:.3}");
    assert!(share >= 0.98, "{share}");
    assert!(worst < 0.25, "{worst}");
}

// spec: SFX-324, SFX-326
#[test]
fn the_surfaces_draw_where_they_lie() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // A hexagon shield on a globe with a fresnel rim, an arc slash, an upright cone: each lights the
    // pixel at its centre's projection and leaves the image's corners black.
    let hexes = Shade::layers([Layer::new(Source::Hexagons)
        .scale(12.0, 6.0)
        .levels(0.0, 0.3)])
    .mask(Mask {
        radial: 0.0,
        fresnel: 2.0,
        fresnel_floor: 0.15,
        ..Default::default()
    });
    let slash = Shade::layers([
        Layer::new(Source::Gradient).scale(1.0, 1.0),
        Layer::new(Source::Noise)
            .op(shade::Op::Multiply)
            .scale(4.0, 1.0)
            .levels(0.0, 0.6),
    ])
    .mask(Mask {
        radial: 0.0,
        edge: 0.4,
        ..Default::default()
    });
    let beam =
        Shade::layers([Layer::new(Source::Stripes).scale(8.0, 3.0).pan(0.0, -1.0)]).mask(Mask {
            radial: 0.0,
            fresnel: 1.5,
            fresnel_floor: 0.3,
            ..Default::default()
        });
    let cases = [
        (
            "surface_globe",
            MeshShape::Globe,
            MeshOrient::Camera,
            Surface::default(),
            hexes,
            (160, 120),
        ),
        (
            "surface_arc",
            MeshShape::Ring,
            MeshOrient::Camera,
            Surface {
                inner: 0.75,
                sweep: 0.35,
                ..Default::default()
            },
            slash,
            // The arc is centred on +X, its middle at radius ≈ 0.44 of the size.
            (160 + (0.44 * SIZE * scale()) as u32, 120),
        ),
        (
            "surface_cone",
            MeshShape::Tube,
            MeshOrient::Upright,
            Surface {
                taper: 0.8,
                ..Default::default()
            },
            beam,
            (160, 120),
        ),
    ];
    for (name, shape, orient, surface, stack, (cx, cy)) in cases {
        let ((px, w, _), _, _) = draw(
            shaded(shape, orient, surface, stack, V4::new(0.4, 0.8, 1.0, 1.0)),
            None,
            name,
        );
        let at = |x: u32, y: u32| {
            let i = ((y * w + x) * 4) as usize;
            px[i] as u32 + px[i + 1] as u32 + px[i + 2] as u32
        };
        let lit = (cy - 6..cy + 6)
            .flat_map(|y| (cx - 6..cx + 6).map(move |x| (x, y)))
            .any(|(x, y)| at(x, y) > 30);
        assert!(lit, "{name}: nothing drawn near ({cx}, {cy})");
        for (x, y) in [(2, 2), (317, 2), (2, 237), (317, 237)] {
            assert_eq!(at(x, y), 0, "{name}: a corner is drawn");
        }
    }
}

// spec: SFX-324, SFX-326
#[test]
fn a_surfaces_numbers_or_its_stack_build_the_draws_anew() {
    use bevy_simple_effects::draws_fit;
    let ring = |sweep: f32, stack: bool| {
        let mut def = shaded(
            MeshShape::Ring,
            MeshOrient::Upright,
            Surface {
                sweep,
                ..Default::default()
            },
            Shade::layers([Layer::default()]),
            V4::ONE,
        );
        if !stack {
            def.emitters[0].appearance.shade = None;
        }
        def
    };
    assert!(draws_fit(&ring(0.5, true), &ring(0.5, true)));
    // Another number: another mesh.
    assert!(!draws_fit(&ring(0.5, true), &ring(0.4, true)));
    // The stack on or off: another material.
    assert!(!draws_fit(&ring(0.5, true), &ring(0.5, false)));
    assert!(!draws_fit(&ring(0.5, false), &ring(0.5, true)));
    // A solid shape's (unread) surface numbers keep its draws.
    let mut cube = ring(0.5, false);
    let mut other = cube.clone();
    cube.emitters[0].appearance.mesh.as_mut().unwrap().shape = MeshShape::Cube;
    other.emitters[0].appearance.mesh.as_mut().unwrap().shape = MeshShape::Cube;
    other.emitters[0]
        .appearance
        .mesh
        .as_mut()
        .unwrap()
        .surface
        .sweep = 0.2;
    assert!(draws_fit(&cube, &other));
}

// spec: SFX-324
#[test]
fn a_surface_no_draw_uses_is_dropped() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy::time::TimeUpdateStrategy;
    use bevy_simple_effects::compat::offscreen;
    use bevy_simple_effects::{ParticleEffect, SimpleEffectsApp, SimpleEffectsPlugin};
    let ring = |sweep: f32| {
        shaded(
            MeshShape::Ring,
            MeshOrient::Upright,
            Surface {
                sweep,
                ..Default::default()
            },
            Shade::layers([Layer::default()]),
            V4::ONE,
        )
    };
    let mut app = App::new();
    app.add_plugins((offscreen::plugins(), SimpleEffectsPlugin::default()))
        .insert_resource(TimeUpdateStrategy::ManualDuration(
            std::time::Duration::from_secs_f64(1.0 / 60.0),
        ));
    app.register_effect(ring(1.0));
    app.world_mut().spawn((
        ParticleEffect::named("shaded").with_seed(3),
        Transform::IDENTITY,
    ));
    offscreen::finish(&mut app);
    let meshes = |app: &App| app.world().resource::<Assets<Mesh>>().len();
    let mut counts = Vec::new();
    // A slider dragged through twelve sweeps: each makes a mesh and its copies, and the last
    // one's are dropped once its draws are rebuilt.
    for k in 0..12 {
        app.register_effect(ring(0.2 + 0.05 * k as f32));
        for _ in 0..6 {
            offscreen::pump(&mut app).unwrap();
        }
        counts.push(meshes(&app));
    }
    assert!(
        counts[11] <= counts[2],
        "meshes pile up as the numbers change: {counts:?}"
    );
}

// spec: SFX-319
#[test]
fn a_wrapped_surfaces_uniform_repeats_its_uv_layers() {
    use bevy_simple_effects::ShadeUniform;
    let stack = Shade::layers([Layer::new(Source::Noise).scale(4.6, 2.0)]);
    let on = |shape: MeshShape, surface: Surface| {
        let def = shaded(shape, MeshOrient::Upright, surface, stack.clone(), V4::ONE);
        ShadeUniform::new(&stack, &def.emitters[0]).v[shade::HEAD_VEC4S + 2].w
    };
    assert_eq!(on(MeshShape::Globe, Surface::default()), 5.0);
    assert_eq!(on(MeshShape::Tube, Surface::default()), 5.0);
    assert_eq!(on(MeshShape::Disc, Surface::default()), 0.0);
    let arc = Surface {
        sweep: 0.4,
        ..Surface::default()
    };
    assert_eq!(on(MeshShape::Ring, arc), 0.0);
    // A quad (no mesh) does not wrap.
    let plain = crate::shade::still(stack.clone(), V4::ONE, &[]);
    assert_eq!(
        ShadeUniform::new(&stack, &plain.emitters[0]).v[shade::HEAD_VEC4S + 2].w,
        0.0
    );
}

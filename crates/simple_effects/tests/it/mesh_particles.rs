//! Mesh particles (spec docs/spec.md SFX-193, SFX-194).

use proptest::prelude::*;
use simple_effects::batch::ParticleRow;
use simple_effects::glam::{Affine3A, Quat, Vec3};
use simple_effects::gpu::Reach;
use simple_effects::mesh_particle::{
    MESH_ORIENTS, MESH_SHAPES, mesh_rotation, mesh_vertex, particle_reach, tumble_axis,
};
use simple_effects::rng::hash_u32;
use simple_effects::{
    EffectDef, EffectInstance, EmitterDef, Facing, Inputs, MeshOrient, MeshShape, ParticleMesh,
    ParticleSort, Prop, Shape, codegen, io, param, sort,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

fn emitter_with(mesh: Option<ParticleMesh>) -> EmitterDef {
    let mut e = EmitterDef::new("rocks")
        .shape(Shape::sphere(0.5, false))
        .rate(40.0)
        .lifetime(2.0, 0.0)
        .speed(3.0, 0.5);
    e.appearance.mesh = mesh;
    e.size = Prop::Const(0.4);
    e.spin = (-3.0, 3.0);
    e
}

fn close(a: Vec3, b: Vec3) -> bool {
    (a - b).length() < 1e-5
}

// spec: SFX-193
#[test]
fn a_mesh_is_off_by_default_and_left_out_of_files() {
    let def = EffectDef::new("t").emitter(emitter_with(None));
    assert_eq!(EmitterDef::new("e").appearance.mesh, None);
    let text = io::to_ron(&def).unwrap();
    assert!(!text.contains("mesh"), "{text}");
    assert!(!codegen::to_rust(&def).contains("mesh"));
    assert!(
        param::params(&def)
            .iter()
            .all(|p| !p.path.contains(".mesh."))
    );
}

// spec: SFX-193
#[test]
fn the_default_mesh() {
    assert_eq!(
        ParticleMesh::default(),
        ParticleMesh {
            shape: MeshShape::Cube,
            path: String::new(),
            scale: Vec3::ONE,
            orient: MeshOrient::Tumble,
            roughness: 0.6,
            metallic: 0.0,
            emissive: 0.0,
            opaque: true,
            scale_jitter: 0.0,
            shade_jitter: 0.0,
            rock: None,
            surface: simple_effects::Surface::default(),
        }
    );
    // Every field may be left out of a file.
    let full = EffectDef::new("t").emitter(emitter_with(Some(ParticleMesh {
        shape: MeshShape::Sphere,
        ..ParticleMesh::default()
    })));
    let text = io::to_ron(&full).unwrap();
    let start = text.find("ParticleMesh(").unwrap();
    // The `)` closing the mesh (its scale's `Vec3(…)` nests).
    let mut depth = 0;
    let end = start
        + text[start..]
            .char_indices()
            .find(|&(_, c)| {
                depth += match c {
                    '(' => 1,
                    ')' => -1,
                    _ => 0,
                };
                c == ')' && depth == 0
            })
            .unwrap()
            .0;
    let short = format!(
        "{}ParticleMesh(orient: Velocity){}",
        &text[..start],
        &text[end + 1..]
    );
    let def = io::from_ron(&short).unwrap();
    assert_eq!(
        def.emitters[0].appearance.mesh,
        Some(ParticleMesh {
            orient: MeshOrient::Velocity,
            ..ParticleMesh::default()
        })
    );
}

// spec: SFX-193
#[test]
fn mesh_parameters_files_and_code() {
    let mut def = EffectDef::new("t").emitter(emitter_with(None));
    // The toggle is structural; on, the default mesh.
    assert!(param::set(&mut def, "rocks.mesh", 1.0).unwrap());
    assert_eq!(
        def.emitters[0].appearance.mesh,
        Some(ParticleMesh::default())
    );
    // SFX-324: the surfaces after the asset, so the older shapes keep their indices.
    assert_eq!(
        MESH_SHAPES,
        [
            "cube",
            "sphere",
            "tetrahedron",
            "shard",
            "asset",
            "disc",
            "ring",
            "tube",
            "dome",
            "globe",
            "torus"
        ]
    );
    // SFX-325: the camera after the others.
    assert_eq!(MESH_ORIENTS, ["tumble", "velocity", "upright", "camera"]);
    // The shape is structural (its draws are built anew); the rest is not.
    assert!(param::set(&mut def, "rocks.mesh.shape", 3.0).unwrap());
    assert!(!param::set(&mut def, "rocks.mesh.orient", 1.0).unwrap());
    assert!(!param::set(&mut def, "rocks.mesh.scale.y", 3.0).unwrap());
    assert!(!param::set(&mut def, "rocks.mesh.roughness", 0.25).unwrap());
    assert!(!param::set(&mut def, "rocks.mesh.metallic", 0.5).unwrap());
    assert!(!param::set(&mut def, "rocks.mesh.emissive", 2.0).unwrap());
    assert!(!param::set(&mut def, "rocks.mesh.opaque", 0.0).unwrap());
    let want = ParticleMesh {
        shape: MeshShape::Shard,
        path: String::new(),
        scale: Vec3::new(1.0, 3.0, 1.0),
        orient: MeshOrient::Velocity,
        roughness: 0.25,
        metallic: 0.5,
        emissive: 2.0,
        opaque: false,
        scale_jitter: 0.0,
        shade_jitter: 0.0,
        rock: None,
        surface: simple_effects::Surface::default(),
    };
    assert_eq!(def.emitters[0].appearance.mesh, Some(want.clone()));
    let list = param::params(&def);
    for k in [
        "mesh",
        "mesh.shape",
        "mesh.orient",
        "mesh.scale.x",
        "mesh.scale.y",
        "mesh.scale.z",
        "mesh.roughness",
        "mesh.metallic",
        "mesh.emissive",
        "mesh.opaque",
    ] {
        let p = list
            .iter()
            .find(|p| p.path == format!("rocks.{k}"))
            .unwrap_or_else(|| panic!("no parameter rocks.{k}"));
        assert!(!p.title.is_empty() && !p.description.is_empty(), "{k}");
    }
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("ParticleMesh("), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    // An asset path round-trips.
    def.emitters[0].appearance.mesh.as_mut().unwrap().path = "models/rock.glb#Mesh0".into();
    assert_eq!(io::from_ron(&io::to_ron(&def).unwrap()).unwrap(), def);
    assert!(codegen::to_rust(&def).contains(
        "mesh: Some(ParticleMesh { shape: MeshShape::Shard, path: \"models/rock.glb#Mesh0\".into(), \
         scale: Vec3::new(1.0, 3.0, 1.0), orient: MeshOrient::Velocity, roughness: 0.25, \
         metallic: 0.5, emissive: 2.0, opaque: false, scale_jitter: 0.0, shade_jitter: 0.0, \
         rock: None, surface: Surface { segments: 48, rings: 16, inner: 0.6, sweep: 1.0, \
         taper: 0.0 } })"
    ));
    // Off again: gone from the file.
    assert!(param::set(&mut def, "rocks.mesh", 0.0).unwrap());
    assert!(!io::to_ron(&def).unwrap().contains("mesh"));
}

// spec: SFX-193
#[test]
fn a_mesh_is_not_a_ribbon_and_its_scale_is_positive() {
    let mut def = EffectDef::new("t").emitter(emitter_with(Some(ParticleMesh::default())));
    assert!(param::validate(&def).is_ok());
    def.emitters[0].appearance.facing = Facing::Ribbon { max_link: 0.0 };
    let errors = param::validate(&def).unwrap_err();
    assert!(errors.iter().any(|e| e.path == "rocks.mesh"), "{errors:?}");
    def.emitters[0].appearance.facing = Facing::Camera;
    for bad in [0.0, -1.0, f32::NAN] {
        def.emitters[0].appearance.mesh.as_mut().unwrap().scale = Vec3::new(1.0, bad, 1.0);
        let errors = param::validate(&def).unwrap_err();
        assert!(
            errors.iter().any(|e| e.path == "rocks.mesh.scale"),
            "{bad}: {errors:?}"
        );
    }
}

// spec: SFX-194
#[test]
fn the_tumble_axis_is_the_seeds_hash_on_the_sphere() {
    for seed in [0u32, 1, 7, 0xdead_beef, u32::MAX] {
        let h1 = hash_u32(seed);
        let h2 = hash_u32(h1);
        let z = 1.0 - 2.0 * ((h1 >> 8) as f32 / 16_777_216.0);
        let phi = TAU * ((h2 >> 8) as f32 / 16_777_216.0);
        let r = (1.0 - z * z).sqrt();
        let want = Vec3::new(r * phi.cos(), r * phi.sin(), z);
        assert_eq!(tumble_axis(seed), want, "{seed}");
        assert!((tumble_axis(seed).length() - 1.0).abs() < 1e-5);
    }
    // Uniform on the sphere: the mean of many axes is near the centre.
    let n = 20_000u32;
    let mean = (0..n).map(tumble_axis).sum::<Vec3>() / n as f32;
    assert!(mean.length() < 0.03, "{mean}");
}

// spec: SFX-194
#[test]
fn the_orientations_by_hand() {
    let v = Vec3::new(0.0, 0.0, -4.0);
    // Upright: a quarter turn about +Y takes +X to −Z.
    let q = mesh_rotation(MeshOrient::Upright, FRAC_PI_2, v, 9);
    assert!(close(q * Vec3::X, Vec3::NEG_Z));
    assert!(close(q * Vec3::Y, Vec3::Y));
    // Velocity: +Y onto the velocity's direction, the rotation about it first.
    let q = mesh_rotation(MeshOrient::Velocity, 0.0, v, 9);
    assert!(close(q * Vec3::Y, Vec3::NEG_Z));
    let q2 = mesh_rotation(MeshOrient::Velocity, FRAC_PI_2, v, 9);
    assert!(close(q2 * Vec3::Y, Vec3::NEG_Z));
    assert!(close(q2 * Vec3::X, q * Vec3::NEG_Z));
    // A tiny velocity: +Y stays.
    let q = mesh_rotation(MeshOrient::Velocity, 0.0, Vec3::splat(1e-9), 9);
    assert!(close(q * Vec3::Y, Vec3::Y));
    // Straight down: turned half round.
    let q = mesh_rotation(MeshOrient::Velocity, 0.0, Vec3::NEG_Y, 9);
    assert!(close(q * Vec3::Y, Vec3::NEG_Y));
    // Tumble: about the seed's axis.
    let q = mesh_rotation(MeshOrient::Tumble, 1.3, v, 42);
    assert!(close(q * tumble_axis(42), tumble_axis(42)));
    let want = Quat::from_axis_angle(tumble_axis(42), 1.3);
    assert!(q.abs_diff_eq(want, 1e-6));
    // No rotation: the mesh as it is.
    let q = mesh_rotation(MeshOrient::Tumble, 0.0, v, 42);
    assert!(q.abs_diff_eq(Quat::IDENTITY, 1e-6));
}

// spec: SFX-194
#[test]
fn a_vertex_by_hand() {
    let mesh = ParticleMesh {
        scale: Vec3::new(1.0, 2.0, 1.0),
        orient: MeshOrient::Upright,
        ..ParticleMesh::default()
    };
    let row = ParticleRow {
        position: Vec3::new(10.0, 0.0, 0.0),
        size: 2.0,
        rotation: FRAC_PI_2,
        ..ParticleRow::default()
    };
    // (0.5, 0.5, 0) scaled (0.5, 1, 0), turned to (0, 1, −0.5), sized (0, 2, −1).
    let (p, n) = mesh_vertex(&mesh, &row, Vec3::new(0.5, 0.5, 0.0), Vec3::X);
    assert!(close(p, Vec3::new(10.0, 2.0, -1.0)), "{p}");
    assert!(close(n, Vec3::NEG_Z), "{n}");
    // A normal is divided by the scale: a slanted face of a stretched mesh leans the other way.
    let (_, n) = mesh_vertex(
        &mesh,
        &row,
        Vec3::ZERO,
        Vec3::new(0.0, 1.0, 1.0).normalize(),
    );
    let want = (Quat::from_axis_angle(Vec3::Y, FRAC_PI_2) * Vec3::new(0.0, 0.5, 1.0)).normalize();
    assert!(close(n, want), "{n} {want}");
}

/// The corners of the unit cube: the farthest points of every built-in shape (SFX-194).
fn corners() -> impl Iterator<Item = Vec3> {
    (0..8).map(|k| {
        Vec3::new(
            if k & 1 == 0 { -0.5 } else { 0.5 },
            if k & 2 == 0 { -0.5 } else { 0.5 },
            if k & 4 == 0 { -0.5 } else { 0.5 },
        )
    })
}

// spec: SFX-194
#[test]
fn the_extents() {
    assert_eq!(MeshShape::Cube.extent(), Some(0.75f32.sqrt()));
    assert_eq!(MeshShape::Tetrahedron.extent(), Some(0.75f32.sqrt()));
    assert_eq!(MeshShape::Sphere.extent(), Some(0.5));
    assert_eq!(MeshShape::Shard.extent(), Some(0.5));
    assert_eq!(MeshShape::Asset.extent(), None);
    let m = ParticleMesh {
        scale: Vec3::new(1.0, -3.0, 2.0),
        ..ParticleMesh::default()
    };
    assert_eq!(
        particle_reach(Facing::Camera, Some(&m), 2.0, 5.0),
        Some(0.75f32.sqrt() * 3.0 * 2.0)
    );
    assert_eq!(
        particle_reach(Facing::Camera, None, 2.0, 5.0),
        Some(simple_effects::quad_reach(Facing::Camera, 2.0, 5.0))
    );
}

proptest! {
    // spec: SFX-194
    #[test]
    fn every_vertex_lies_in_the_emitters_box(
        seed in 0u64..1000,
        orient in 0usize..3,
        sx in 0.1f32..3.0,
        sy in 0.1f32..3.0,
        sz in 0.1f32..3.0,
        steps in 1usize..30,
        shape in 0usize..4,
        local in proptest::bool::ANY,
        k in 0.5f32..2.0,
        turn in -3.0f32..3.0,
        at in -5.0f32..5.0,
        jitter in 0.0f32..1.0,
    ) {
        let mesh = ParticleMesh {
            shape: [MeshShape::Cube, MeshShape::Sphere, MeshShape::Tetrahedron, MeshShape::Shard][shape],
            scale: Vec3::new(sx, sy, sz),
            orient: [MeshOrient::Tumble, MeshOrient::Velocity, MeshOrient::Upright][orient],
            scale_jitter: jitter,
            ..ParticleMesh::default()
        };
        let mut e = emitter_with(Some(mesh.clone()));
        if local {
            e.space = simple_effects::Space::Local;
        }
        let def = EffectDef::new("t").emitter(e);
        let mut fx = EffectInstance::new(Arc::new(def), seed);
        // The instance moved, turned and scaled (the particles are packed in the world).
        let transform = Affine3A::from_scale_rotation_translation(
            Vec3::splat(k),
            Quat::from_rotation_y(turn),
            Vec3::new(at, 1.0, -at),
        );
        for _ in 0..steps {
            fx.update(1.0 / 30.0, &Inputs::default(), transform);
        }
        let b = &fx.batches()[0];
        prop_assume!(b.count > 0);
        prop_assert!(!b.unbounded);
        let (lo, hi) = b.bounds.unwrap();
        for row in b.rows() {
            // The corners of the unit cube: every built-in shape lies within them.
            for c in corners() {
                let c = c.normalize() * mesh.shape.extent().unwrap().min(c.length());
                let (p, _) = mesh_vertex(&mesh, &row, c, Vec3::Y);
                prop_assert!(
                    p.cmpge(lo - 1e-4).all() && p.cmple(hi + 1e-4).all(),
                    "{p} not in {lo}..{hi}"
                );
            }
        }
    }
}

// spec: SFX-194
#[test]
fn an_asset_mesh_is_unbounded() {
    let mesh = ParticleMesh {
        shape: MeshShape::Asset,
        path: "rock.glb#Mesh0".into(),
        ..ParticleMesh::default()
    };
    let def = EffectDef::new("t").emitter(emitter_with(Some(mesh.clone())));
    let mut fx = EffectInstance::new(Arc::new(def), 3);
    for _ in 0..5 {
        fx.update(0.05, &Inputs::default(), Affine3A::IDENTITY);
    }
    assert!(fx.batches()[0].count > 0);
    assert!(fx.batches()[0].unbounded);
    assert_eq!(fx.batches()[0].bounds, None);
    // A GPU emitter's reach: none for an asset, the extent for a built-in shape.
    let e = emitter_with(Some(mesh));
    assert_eq!(Reach::of(&e, &[0.4]), None);
    let e = emitter_with(Some(ParticleMesh {
        scale: Vec3::new(1.0, 2.0, 1.0),
        ..ParticleMesh::default()
    }));
    let r = Reach::of(&e, &[0.4]).unwrap();
    assert!((r.particle(100.0) - 0.75f32.sqrt() * 2.0 * 0.4).abs() < 1e-6);
}

// spec: SFX-194
#[test]
fn opaque_meshes_are_not_sorted() {
    let mut e = emitter_with(Some(ParticleMesh::default()));
    e.appearance.sort = ParticleSort::BackToFront;
    assert!(!sort::wants(&e.appearance));
    e.appearance.mesh.as_mut().unwrap().opaque = false;
    assert!(sort::wants(&e.appearance));
}

// spec: SFX-194
#[test]
fn the_rotation_is_a_rotation() {
    for seed in 0..200u32 {
        let r = seed as f32 * 0.37 - PI;
        let v = Vec3::new(r.sin(), (seed % 7) as f32 - 3.0, r.cos() * 2.0);
        for o in [
            MeshOrient::Tumble,
            MeshOrient::Velocity,
            MeshOrient::Upright,
        ] {
            let q = mesh_rotation(o, r, v, seed);
            assert!((q.length() - 1.0).abs() < 1e-5, "{o:?} {seed}");
        }
    }
}

// spec: SFX-197
#[test]
fn each_particle_has_its_own_proportions_and_shade() {
    use simple_effects::mesh_particle::mesh_variation;
    let mut mesh = ParticleMesh::default();
    // None by default.
    for seed in [0, 1, 99] {
        assert_eq!(mesh_variation(&mesh, seed), (Vec3::ONE, 1.0));
    }
    mesh.scale_jitter = 0.4;
    mesh.shade_jitter = 0.25;
    for seed in [0u32, 7, 0xdead_beef] {
        let h0 = hash_u32(seed ^ 0x6d2b_79f5);
        let h1 = hash_u32(h0);
        let h2 = hash_u32(h1);
        let h3 = hash_u32(h2);
        let u = |h: u32| (h >> 8) as f32 / 16_777_216.0;
        let want = (
            Vec3::new(
                1.0 + 0.4 * (2.0 * u(h0) - 1.0),
                1.0 + 0.4 * (2.0 * u(h1) - 1.0),
                1.0 + 0.4 * (2.0 * u(h2) - 1.0),
            ),
            1.0 + 0.25 * (2.0 * u(h3) - 1.0),
        );
        assert_eq!(mesh_variation(&mesh, seed), want, "{seed}");
    }
    // Within the jitter, and different particles differ.
    let all: Vec<(Vec3, f32)> = (0..500).map(|s| mesh_variation(&mesh, s)).collect();
    for (f, k) in &all {
        assert!(f.cmpge(Vec3::splat(0.6)).all() && f.cmple(Vec3::splat(1.4)).all());
        assert!((0.75..=1.25).contains(k));
    }
    assert!(all.windows(2).all(|w| w[0] != w[1]));
    // The vertex takes the factors on top of the scale.
    let row = ParticleRow {
        size: 1.0,
        seed: 7,
        ..ParticleRow::default()
    };
    let m = ParticleMesh {
        orient: MeshOrient::Upright,
        scale: Vec3::new(2.0, 1.0, 1.0),
        ..mesh.clone()
    };
    let (f, _) = mesh_variation(&m, 7);
    let (p, _) = mesh_vertex(&m, &row, Vec3::ONE, Vec3::Y);
    assert!(close(p, Vec3::new(2.0, 1.0, 1.0) * f), "{p}");
    // The reach grows with it.
    assert_eq!(m.reach(), Some(0.75f32.sqrt() * 2.0 * 1.4));
}

// spec: SFX-197, SFX-198
#[test]
fn variation_and_rock_are_parameters_files_and_code() {
    use simple_effects::RockSurface;
    let mut def = EffectDef::new("t").emitter(emitter_with(Some(ParticleMesh::default())));
    let text = io::to_ron(&def).unwrap();
    assert!(
        !text.contains("scale_jitter") && !text.contains("shade_jitter") && !text.contains("rock:"),
        "{text}"
    );
    assert!(!param::set(&mut def, "rocks.mesh.scale_jitter", 0.3).unwrap());
    assert!(!param::set(&mut def, "rocks.mesh.shade_jitter", 0.2).unwrap());
    assert!(param::set(&mut def, "rocks.mesh.rock", 1.0).unwrap());
    let m = def.emitters[0].appearance.mesh.as_ref().unwrap();
    assert_eq!(m.rock, Some(RockSurface::default()));
    assert_eq!(
        RockSurface::default(),
        RockSurface {
            scale: 3.0,
            contrast: 0.6,
            bumps: 0.5
        }
    );
    assert!(!param::set(&mut def, "rocks.mesh.rock.scale", 5.0).unwrap());
    assert!(!param::set(&mut def, "rocks.mesh.rock.contrast", 0.8).unwrap());
    assert!(!param::set(&mut def, "rocks.mesh.rock.bumps", 0.25).unwrap());
    let m = def.emitters[0].appearance.mesh.as_ref().unwrap();
    assert_eq!((m.scale_jitter, m.shade_jitter), (0.3, 0.2));
    assert_eq!(
        m.rock,
        Some(RockSurface {
            scale: 5.0,
            contrast: 0.8,
            bumps: 0.25
        })
    );
    let list = param::params(&def);
    for k in [
        "mesh.scale_jitter",
        "mesh.shade_jitter",
        "mesh.rock",
        "mesh.rock.scale",
        "mesh.rock.contrast",
        "mesh.rock.bumps",
    ] {
        let p = list
            .iter()
            .find(|p| p.path == format!("rocks.{k}"))
            .unwrap_or_else(|| panic!("no parameter rocks.{k}"));
        assert!(!p.title.is_empty() && !p.description.is_empty(), "{k}");
    }
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("rock: Some(RockSurface("), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    assert!(codegen::to_rust(&def).contains(
        "scale_jitter: 0.3, shade_jitter: 0.2, rock: Some(RockSurface { scale: 5.0, contrast: 0.8, bumps: 0.25 })"
    ));
    assert!(param::set(&mut def, "rocks.mesh.rock", 0.0).unwrap());
    assert_eq!(def.emitters[0].appearance.mesh.as_ref().unwrap().rock, None);
}

// spec: SFX-198
#[test]
fn the_rock_surface_by_its_formula() {
    use simple_effects::RockSurface;
    use simple_effects::mesh_particle::{ROCK_SEED, rock_offset, rock_surface};
    use simple_effects::noise::gradient_noise;
    let rock = RockSurface {
        scale: 3.0,
        contrast: 0.6,
        bumps: 0.5,
    };
    let local = Vec3::new(0.5, 0.12, -0.3);
    let normal = Vec3::X;
    for seed in [1u32, 42, 0xfeed] {
        let q = local * 3.0 + rock_offset(seed);
        let (n1, g1) = gradient_noise(q, ROCK_SEED);
        let (n2, g2) = gradient_noise(q * 2.0, ROCK_SEED);
        let g = g1 + g2;
        let shade = (1.0 + 0.6 * (n1 + 0.5 * n2)).clamp(0.1, 2.0);
        let bumped = (normal - 0.25 * (g - normal * g.dot(normal))).normalize();
        let (s, n) = rock_surface(&rock, local, normal, seed);
        assert_eq!(s, shade);
        assert!(close(n, bumped));
        let o = rock_offset(seed);
        assert!(o.cmpge(Vec3::ZERO).all() && o.cmplt(Vec3::splat(64.0)).all());
    }
    // Flat with no contrast and no bumps.
    let flat = RockSurface {
        contrast: 0.0,
        bumps: 0.0,
        ..rock
    };
    assert_eq!(rock_surface(&flat, local, normal, 5), (1.0, normal));
    // Every particle its own pattern; the shade varies over a face.
    let at = |seed| rock_surface(&rock, local, normal, seed).0;
    assert_ne!(at(1), at(2));
    let shades: Vec<f32> = (0..64)
        .map(|k| {
            let p = Vec3::new(0.5, (k % 8) as f32 / 8.0 - 0.5, (k / 8) as f32 / 8.0 - 0.5);
            rock_surface(&rock, p, normal, 9).0
        })
        .collect();
    let (lo, hi) = shades
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
    assert!(hi - lo > 0.3, "{lo}..{hi}");
}

proptest! {
    // spec: SFX-198
    #[test]
    fn the_rock_normal_is_a_unit_vector_and_the_shade_in_range(
        x in -0.5f32..0.5, y in -0.5f32..0.5, z in -0.5f32..0.5,
        seed in 0u32..10_000, contrast in 0.0f32..1.0, bumps in 0.0f32..1.0, scale in 0.1f32..20.0,
    ) {
        let rock = simple_effects::RockSurface { scale, contrast, bumps };
        let normal = Vec3::new(x, y, z).normalize_or(Vec3::Y);
        let (s, n) = simple_effects::mesh_particle::rock_surface(&rock, Vec3::new(x, y, z), normal, seed);
        prop_assert!((0.1..=2.0).contains(&s));
        prop_assert!((n.length() - 1.0).abs() < 1e-4);
        // Bumps tilt the normal, never past its side.
        prop_assert!(n.dot(normal) > 0.0);
    }
}

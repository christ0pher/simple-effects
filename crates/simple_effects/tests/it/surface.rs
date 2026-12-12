//! Surface shapes (SH2): their meshes, numbers and parameters, and meshes facing the camera.

use proptest::prelude::*;
use simple_effects::batch::ParticleRow;
use simple_effects::glam::{Quat, Vec2, Vec3};
use simple_effects::mesh_particle::{
    MESH_SHAPE_LIST, mesh_rotation, mesh_rotation_seen, mesh_vertex, mesh_vertex_seen,
};
use simple_effects::surface::{self, Surface, SurfaceMesh};
use simple_effects::{
    EffectDef, EmitterDef, MeshOrient, MeshShape, ParticleMesh, codegen, io, param,
};
use std::f32::consts::{PI, TAU};

const SURFACES: [MeshShape; 6] = [
    MeshShape::Disc,
    MeshShape::Ring,
    MeshShape::Tube,
    MeshShape::Dome,
    MeshShape::Globe,
    MeshShape::Torus,
];

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn build(shape: MeshShape, s: Surface) -> SurfaceMesh {
    surface::build(shape, &s).unwrap()
}

/// Every triangle wound counter-clockwise seen from where its normals point, none flat; every
/// normal of unit length; every vertex within the extent.
fn well_formed(shape: MeshShape, s: &Surface, m: &SurfaceMesh) {
    let n = m.positions.len();
    assert_eq!(m.normals.len(), n);
    assert_eq!(m.uvs.len(), n);
    assert_eq!(m.indices.len() % 3, 0);
    let c = s.clamped();
    assert_eq!(n as u32, (c.segments + 1) * (c.rings + 1), "{shape:?}");
    for nm in &m.normals {
        assert!(close(nm.length(), 1.0), "{shape:?} normal {nm}");
    }
    let reach = surface::extent(shape, s).unwrap();
    for p in &m.positions {
        assert!(p.length() <= reach + 1e-5, "{shape:?} {p} beyond {reach}");
    }
    // Every cell's two triangles, but for those with two corners at the same point (where a row
    // closes to a point: the disc's centre, a pole, the dome's top, a full taper's tip, a ring's
    // or a torus's centre at inner 0): none with area is left out, however small.
    let cols = c.segments + 1;
    let p = |i: u32, j: u32| m.positions[(j * cols + i) as usize];
    let mut whole = 0;
    for j in 0..c.rings {
        for i in 0..c.segments {
            let (a, b, cc, d) = (p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1));
            for [x, y, z] in [[a, b, cc], [a, cc, d]] {
                if x != y && y != z && x != z {
                    whole += 1;
                }
            }
        }
    }
    // Something stands (but a globe of one ring, pole to pole, which has no area).
    let flat = shape == MeshShape::Globe && c.rings == 1;
    assert_eq!(whole == 0, flat, "{shape:?} {c:?}");
    assert_eq!(m.indices.len() / 3, whole as usize, "{shape:?} {c:?}");
    for t in m.indices.chunks(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|k| k as usize);
        let [pa, pb, pc] = [m.positions[a], m.positions[b], m.positions[c]];
        assert!(
            pa != pb && pb != pc && pa != pc,
            "{shape:?} a triangle of no area"
        );
        let face = (pb - pa).cross(pc - pa);
        let normals = m.normals[a] + m.normals[b] + m.normals[c];
        assert!(
            face.dot(normals) > 0.0,
            "{shape:?} wound against its normals"
        );
    }
}

// spec: SFX-324
#[test]
fn the_surfaces_and_their_numbers() {
    assert_eq!(
        Surface::default(),
        Surface {
            segments: 48,
            rings: 16,
            inner: 0.6,
            sweep: 1.0,
            taper: 0.0
        }
    );
    // The older shapes keep their indices; the surfaces follow the asset.
    assert_eq!(MESH_SHAPE_LIST[4], MeshShape::Asset);
    assert_eq!(&MESH_SHAPE_LIST[5..], &SURFACES);
    for shape in MESH_SHAPE_LIST {
        assert_eq!(surface::is_surface(shape), SURFACES.contains(&shape));
        assert_eq!(
            surface::build(shape, &Surface::default()).is_some(),
            SURFACES.contains(&shape)
        );
    }
    // Out of range, clamped when built; problems reported.
    let wild = Surface {
        segments: 1,
        rings: 500,
        inner: 2.0,
        sweep: 0.0,
        taper: -5.0,
    };
    assert_eq!(
        wild.clamped(),
        Surface {
            segments: 3,
            rings: 64,
            inner: 0.95,
            sweep: 0.01,
            taper: -1.0
        }
    );
    let paths: Vec<String> = wild
        .problems("e.mesh.surface")
        .into_iter()
        .map(|p| p.0)
        .collect();
    assert_eq!(
        paths,
        [
            "e.mesh.surface.segments",
            "e.mesh.surface.rings",
            "e.mesh.surface.inner",
            "e.mesh.surface.sweep",
            "e.mesh.surface.taper"
        ]
    );
    assert!(Surface::default().problems("x").is_empty());
}

// spec: SFX-324
#[test]
fn each_surface_lies_where_its_rule_puts_it() {
    let s = Surface {
        segments: 8,
        rings: 4,
        ..Default::default()
    };
    let at = |m: &SurfaceMesh, i: u32, j: u32| {
        let k = (j * (8 + 1) + i) as usize;
        assert!(k < m.positions.len(), "vertex ({i}, {j}) of a 9 x 5 grid");
        k
    };
    let dir = |u: f32| {
        let t = TAU * (u - 0.5);
        Vec3::new(t.cos(), 0.0, t.sin())
    };
    // Disc: radius ½v, facing +Y, its UV the point seen from above.
    let m = build(MeshShape::Disc, s);
    let k = at(&m, 2, 4);
    assert!(m.positions[k].abs_diff_eq(dir(0.25) * 0.5, 1e-5));
    assert_eq!(m.normals[k], Vec3::Y);
    let p = m.positions[k];
    assert!(m.uvs[k].abs_diff_eq(Vec2::new(0.5 + p.x, 0.5 + p.z), 1e-6));
    // Its polar angle (atan2 of the uv about the centre) is θ, its radius 2|p|.
    let d = m.uvs[k] * 2.0 - Vec2::ONE;
    assert!(close(d.y.atan2(d.x), TAU * (0.25 - 0.5)));
    // Ring: from ½·inner to ½, UV around and across.
    let m = build(MeshShape::Ring, s);
    assert!(close(m.positions[at(&m, 3, 0)].length(), 0.3));
    assert!(close(m.positions[at(&m, 3, 4)].length(), 0.5));
    assert_eq!(m.uvs[at(&m, 3, 2)], Vec2::new(3.0 / 8.0, 0.5));
    // Tube: y from −½ to ½; a cone narrows to its apex, its normals tilted up.
    let cone = Surface { taper: 1.0, ..s };
    let m = build(MeshShape::Tube, cone);
    let bottom = m.positions[at(&m, 0, 0)];
    assert!(close(bottom.y, -0.5) && close(Vec2::new(bottom.x, bottom.z).length(), 0.5));
    let top = m.positions[at(&m, 5, 4)];
    assert!(top.abs_diff_eq(Vec3::new(0.0, 0.5, 0.0), 1e-6));
    let n = m.normals[at(&m, 0, 1)];
    assert!(close(n.y, 0.5 / 1.25f32.sqrt()));
    // A funnel widens; its extent grows.
    let funnel = Surface { taper: -1.0, ..s };
    assert!(close(
        surface::extent(MeshShape::Tube, &funnel).unwrap(),
        1.25f32.sqrt()
    ));
    assert!(close(
        surface::extent(MeshShape::Tube, &s).unwrap(),
        0.5f32.sqrt()
    ));
    // Dome: the rim at the origin's height, the top at ½.
    let m = build(MeshShape::Dome, s);
    assert!(close(m.positions[at(&m, 1, 0)].y, 0.0));
    assert!(m.positions[at(&m, 1, 4)].abs_diff_eq(Vec3::new(0.0, 0.5, 0.0), 1e-6));
    // Globe: from the bottom to the top, normals outward.
    let m = build(MeshShape::Globe, s);
    assert!(close(m.positions[at(&m, 6, 0)].y, -0.5));
    assert!(close(m.positions[at(&m, 6, 2)].length(), 0.5));
    assert!(m.normals[at(&m, 6, 2)].abs_diff_eq(m.positions[at(&m, 6, 2)] * 2.0, 1e-5));
    // Torus: outer edge ½, hole ½·inner.
    let m = build(MeshShape::Torus, s);
    assert!(close(m.positions[at(&m, 4, 0)].length(), 0.5));
    assert!(close(m.positions[at(&m, 4, 2)].length(), 0.3));
    // A part sweep is centred on +X.
    let arc = Surface { sweep: 0.25, ..s };
    let m = build(MeshShape::Ring, arc);
    let first = m.positions[at(&m, 0, 4)];
    let last = m.positions[at(&m, 8, 4)];
    assert!(close(first.z.atan2(first.x), -PI / 4.0));
    assert!(close(last.z.atan2(last.x), PI / 4.0));
    for shape in SURFACES {
        for sf in [s, cone, funnel, arc, Surface::default()] {
            well_formed(shape, &sf, &build(shape, sf));
        }
    }
}

proptest! {
    // spec: SFX-324
    #[test]
    fn every_surface_is_well_formed(
        k in 0usize..6,
        segments in 0u32..80,
        rings in 0u32..40,
        inner in -0.5f32..1.5,
        sweep in -0.2f32..1.2,
        taper in -2.0f32..2.0,
    ) {
        let s = Surface { segments, rings, inner, sweep, taper };
        let shape = SURFACES[k];
        well_formed(shape, &s, &build(shape, s));
        // Pure: the same numbers, the same mesh.
        prop_assert_eq!(build(shape, s), build(shape, s));
    }
}

// spec: SFX-324
#[test]
fn the_thinnest_slice_keeps_every_triangle_with_area() {
    // A disc's sliver of a hundredth of a turn, finely cut: its triangles near the centre are
    // tiny but not flat, and are all kept (only the centre's cells lose one each).
    let s = Surface {
        segments: 256,
        rings: 64,
        sweep: 0.01,
        ..Default::default()
    };
    for shape in SURFACES {
        well_formed(shape, &s, &build(shape, s));
    }
    assert_eq!(
        build(MeshShape::Disc, s).indices.len() / 3,
        2 * 256 * 64 - 256
    );
}

// spec: SFX-324
#[test]
fn a_surface_is_data_and_parameters() {
    let mut def = EffectDef::new("t").emitter(EmitterDef::new("e").rate(1.0));
    param::set(&mut def, "e.mesh", 1.0).unwrap();
    let names = |d: &EffectDef| {
        param::params(d)
            .into_iter()
            .map(|p| p.path)
            .filter(|p| p.starts_with("e.mesh.surface"))
            .collect::<Vec<_>>()
    };
    // A cube has no surface numbers; a ring has them, each described.
    assert!(names(&def).is_empty());
    let ring = simple_effects::mesh_particle::MESH_SHAPES
        .iter()
        .position(|n| *n == "ring")
        .unwrap();
    assert!(param::set(&mut def, "e.mesh.shape", ring as f32).unwrap());
    assert_eq!(
        names(&def),
        [
            "e.mesh.surface.segments",
            "e.mesh.surface.rings",
            "e.mesh.surface.inner",
            "e.mesh.surface.sweep",
            "e.mesh.surface.taper"
        ]
    );
    for p in param::params(&def) {
        if p.path.starts_with("e.mesh.surface") {
            assert!(
                !p.title.is_empty() && !p.description.is_empty(),
                "{}",
                p.path
            );
        }
    }
    param::set(&mut def, "e.mesh.surface.sweep", 0.3).unwrap();
    param::set(&mut def, "e.mesh.surface.segments", 24.0).unwrap();
    // Outside the range: a fraction is refused, nothing changed; a whole number is held in
    // its range, as every whole-number parameter.
    let before = def.clone();
    assert!(param::set(&mut def, "e.mesh.surface.sweep", 2.0).is_err());
    assert!(param::set(&mut def, "e.mesh.surface.taper", -3.0).is_err());
    assert!(param::set(&mut def, "e.mesh.surface.inner", 0.99).is_err());
    assert_eq!(def, before);
    let mut held = def.clone();
    param::set(&mut held, "e.mesh.surface.segments", 1000.0).unwrap();
    param::set(&mut held, "e.mesh.surface.rings", 0.0).unwrap();
    let hs = held.emitters[0].appearance.mesh.as_ref().unwrap().surface;
    assert_eq!((hs.segments, hs.rings), (256, 1));
    param::validate(&held).unwrap();
    let m = def.emitters[0].appearance.mesh.clone().unwrap();
    assert_eq!(m.surface.sweep, 0.3);
    assert_eq!(m.surface.segments, 24);
    // In files: written when not the defaults, read back the same.
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("surface:"), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    let mut plain = EffectDef::new("t").emitter(EmitterDef::new("e").rate(1.0));
    plain.emitters[0].appearance.mesh = Some(ParticleMesh {
        shape: MeshShape::Disc,
        ..Default::default()
    });
    assert!(!io::to_ron(&plain).unwrap().contains("surface"));
    // The Rust export writes it.
    assert!(codegen::to_rust(&def).contains(
        "surface: Surface { segments: 24, rings: 16, inner: 0.6, sweep: 0.3, taper: 0.0 }"
    ));
    // Validated: a number out of range in a file is reported.
    let mut bad = def.clone();
    bad.emitters[0]
        .appearance
        .mesh
        .as_mut()
        .unwrap()
        .surface
        .rings = 0;
    let errs = param::validate(&bad).unwrap_err();
    assert!(errs.iter().any(|e| e.path == "e.mesh.surface.rings"));
    // Only a surface's numbers: a cube's are not read, so not checked.
    bad.emitters[0].appearance.mesh.as_mut().unwrap().shape = MeshShape::Cube;
    param::validate(&bad).unwrap();
    // The emitter's reach is the surface's extent.
    let mut cone = m.clone();
    cone.shape = MeshShape::Tube;
    cone.surface.taper = -1.0;
    assert!(close(cone.reach().unwrap(), 1.25f32.sqrt()));
}

fn row(position: Vec3, rotation: f32) -> ParticleRow {
    ParticleRow {
        position,
        rotation,
        size: 2.0,
        seed: 7,
        ..Default::default()
    }
}

// spec: SFX-325
#[test]
fn a_camera_mesh_faces_the_camera() {
    let eye = Vec3::new(3.0, 1.0, 4.0);
    let at = Vec3::new(1.0, 1.0, 0.0);
    let to_eye = eye - at;
    let q = mesh_rotation_seen(MeshOrient::Camera, 0.7, Vec3::X, 3, to_eye);
    assert!((q * Vec3::Y).abs_diff_eq(to_eye.normalize(), 1e-5));
    assert!(q.abs_diff_eq(
        Quat::from_rotation_arc(Vec3::Y, to_eye.normalize()) * Quat::from_axis_angle(Vec3::Y, 0.7),
        1e-6
    ));
    // A tiny direction: +Y.
    let q = mesh_rotation_seen(MeshOrient::Camera, 0.0, Vec3::ZERO, 3, Vec3::ZERO);
    assert!((q * Vec3::Y).abs_diff_eq(Vec3::Y, 1e-6));
    // The others ignore the eye; mesh_rotation is the eye straight above.
    for o in [
        MeshOrient::Tumble,
        MeshOrient::Velocity,
        MeshOrient::Upright,
    ] {
        assert_eq!(
            mesh_rotation_seen(o, 0.4, Vec3::X, 9, to_eye),
            mesh_rotation(o, 0.4, Vec3::X, 9)
        );
    }
    // A disc's normal at the particle points at the eye; its vertex at size 2.
    let mesh = ParticleMesh {
        shape: MeshShape::Disc,
        orient: MeshOrient::Camera,
        ..Default::default()
    };
    let r = row(at, 0.0);
    let (p, n) = mesh_vertex_seen(&mesh, &r, Vec3::new(0.5, 0.0, 0.0), Vec3::Y, eye);
    assert!(n.abs_diff_eq(to_eye.normalize(), 1e-5));
    assert!(close((p - at).length(), 1.0));
    assert!(close((p - at).dot(to_eye), 0.0));
    // Without an eye, as if it were straight above.
    assert_eq!(
        mesh_vertex(&mesh, &r, Vec3::X, Vec3::Y),
        mesh_vertex_seen(&mesh, &r, Vec3::X, Vec3::Y, at + Vec3::Y)
    );
}

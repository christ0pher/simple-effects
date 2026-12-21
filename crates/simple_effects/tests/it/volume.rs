//! A raymarched volume (spec docs/spec.md SFX-336, SFX-337): its numbers in files, the
//! parameter tree and the Rust export, its density, and the march along a ray.

use proptest::prelude::*;
use simple_effects::curve::Curve;
use simple_effects::glam::{Vec3, Vec4};
use simple_effects::noise::gradient_noise;
use simple_effects::shade::{self, Layer, Packed, Shade, Source};
use simple_effects::volume::{
    self, OPAQUE_T, VOLUME_SEED, Volume, VolumeInput, chord, coverage_at, density, draws, march,
    volume_offset,
};
use simple_effects::{
    EffectDef, EmitterDef, Input, MeshShape, ParticleMesh, Prop, codegen, io, lint, param, surface,
};

fn globe(volume: Option<Volume>, shaded: bool) -> EffectDef {
    let mut e = EmitterDef::new("ball").rate(1.0).lifetime(2.0, 0.0);
    e.appearance.mesh = Some(ParticleMesh {
        shape: MeshShape::Globe,
        volume,
        opaque: false,
        ..Default::default()
    });
    if shaded {
        e.appearance.shade = Some(Shade::layers([Layer::new(Source::Solid)]));
    }
    EffectDef::new("t").emitter(e)
}

fn the_volume(def: &EffectDef) -> Option<Volume> {
    def.emitters[0].appearance.mesh.as_ref().unwrap().volume
}

/// A packed stack whose ramp is `ramp` (a constant colour).
fn packed(ramp: Vec4) -> Packed {
    shade::pack(
        &Shade::layers([Layer::new(Source::Solid)]).ramp(Prop::Const(ramp)),
        None,
    )
}

fn input(origin: Vec3, dir: Vec3) -> VolumeInput {
    VolumeInput {
        origin,
        dir: dir.normalize(),
        centre: Vec3::ZERO,
        radius: 1.0,
        age: 0.7,
        age_norm: 0.35,
        seed: 12345,
        color: Vec4::new(1.0, 0.8, 0.6, 0.9),
        distance: origin.length(),
    }
}

// spec: SFX-336
#[test]
fn a_volume_is_parameters_files_and_code() {
    let mut def = globe(None, true);
    assert!(!io::to_ron(&def).unwrap().contains("volume"));
    assert!(!codegen::to_rust(&def).contains("Some(Volume"));
    assert_eq!(
        Volume::default(),
        Volume {
            steps: 24,
            density: 6.0,
            scale: 2.0,
            octaves: 3,
            pan: Vec3::new(0.0, 0.4, 0.0),
            coverage: 0.6,
            end: 1.0,
            edge: 0.4,
            lod: 0.0,
            seeded: true,
        }
    );
    assert!(param::set(&mut def, "ball.mesh.volume", 1.0).unwrap());
    assert_eq!(the_volume(&def), Some(Volume::default()));
    for (k, v) in [
        ("steps", 12.0),
        ("density", 3.5),
        ("scale", 4.0),
        ("octaves", 2.0),
        ("pan.x", 0.25),
        ("pan.y", 1.5),
        ("pan.z", -0.5),
        ("coverage", 0.8),
        ("end", 0.0),
        ("edge", 0.2),
        ("lod", 30.0),
        ("seeded", 0.0),
    ] {
        assert!(
            !param::set(&mut def, &format!("ball.mesh.volume.{k}"), v).unwrap(),
            "{k}"
        );
    }
    let want = Volume {
        steps: 12,
        density: 3.5,
        scale: 4.0,
        octaves: 2,
        pan: Vec3::new(0.25, 1.5, -0.5),
        coverage: 0.8,
        end: 0.0,
        edge: 0.2,
        lod: 30.0,
        seeded: false,
    };
    assert_eq!(the_volume(&def), Some(want));
    // Whole numbers held to their ranges.
    for (k, v, held) in [
        ("steps", 99.0, 64),
        ("steps", 0.0, 1),
        ("octaves", 9.0, 4),
        ("octaves", 0.0, 1),
    ] {
        param::set(&mut def, &format!("ball.mesh.volume.{k}"), v).unwrap();
        let got = the_volume(&def).unwrap();
        let got = if k == "steps" { got.steps } else { got.octaves };
        assert_eq!(got, held, "{k} {v}");
    }
    param::set(&mut def, "ball.mesh.volume.steps", 12.0).unwrap();
    param::set(&mut def, "ball.mesh.volume.octaves", 2.0).unwrap();
    let list = param::params(&def);
    for (k, min, max) in [
        ("density", 0.0, 50.0),
        ("scale", 0.1, 20.0),
        ("pan.x", -10.0, 10.0),
        ("pan.y", -10.0, 10.0),
        ("pan.z", -10.0, 10.0),
        ("coverage", 0.0, 1.0),
        ("end", 0.0, 4.0),
        ("edge", 0.0, 1.0),
        ("lod", 0.0, 1000.0),
    ] {
        let p = list
            .iter()
            .find(|p| p.path == format!("ball.mesh.volume.{k}"))
            .unwrap_or_else(|| panic!("no parameter {k}"));
        assert!(!p.title.is_empty() && !p.description.is_empty(), "{k}");
        assert_eq!(p.kind, param::ParamKind::Float { min, max }, "{k}");
    }
    for (k, max) in [("steps", 64), ("octaves", 4)] {
        let p = list
            .iter()
            .find(|p| p.path == format!("ball.mesh.volume.{k}"))
            .unwrap();
        assert_eq!(
            p.kind,
            param::ParamKind::Int {
                min: 1,
                max,
                hard: true
            },
            "{k}"
        );
        assert!(!p.title.is_empty() && !p.description.is_empty(), "{k}");
    }
    for k in ["ball.mesh.volume", "ball.mesh.volume.seeded"] {
        let p = list.iter().find(|p| p.path == k).unwrap();
        assert!(!p.title.is_empty() && !p.description.is_empty(), "{k}");
    }
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("volume: Some(Volume("), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    // Every field may be left out of a file.
    let short = text.replace("seeded: false,", "").replace("lod: 30.0,", "");
    let read = the_volume(&io::from_ron(&short).unwrap()).unwrap();
    assert!(read.seeded);
    assert_eq!(read.lod, 0.0);
    assert_eq!(read.steps, 12);
    assert!(codegen::to_rust(&def).contains(
        "volume: Some(Volume { steps: 12, density: 3.5, scale: 4.0, octaves: 2, pan: \
         Vec3::new(0.25, 1.5, -0.5), coverage: 0.8, end: 0.0, edge: 0.2, lod: 30.0, seeded: \
         false })"
    ));
    // Off again: gone from the file.
    assert!(param::set(&mut def, "ball.mesh.volume", 0.0).unwrap());
    assert!(!io::to_ron(&def).unwrap().contains("volume"));
}

// spec: SFX-336, SFX-306
#[test]
fn a_volume_without_a_shade_stack_is_a_warning() {
    let names = |def: &EffectDef| -> Vec<&'static str> {
        lint::static_lints(def).iter().map(|f| f.lint).collect()
    };
    assert!(names(&globe(Some(Volume::default()), false)).contains(&"volume_unshaded"));
    assert!(!names(&globe(Some(Volume::default()), true)).contains(&"volume_unshaded"));
    assert!(!names(&globe(None, false)).contains(&"volume_unshaded"));
    let f = lint::static_lints(&globe(Some(Volume::default()), false))
        .into_iter()
        .find(|f| f.lint == "volume_unshaded")
        .unwrap();
    assert_eq!(f.path, "ball.mesh.volume");
    assert_eq!(f.severity, lint::Severity::Warning);
    // On a shape that holds no ball.
    let mut flat = globe(Some(Volume::default()), true);
    flat.emitters[0].appearance.mesh.as_mut().unwrap().shape = MeshShape::Disc;
    let f = lint::static_lints(&flat)
        .into_iter()
        .find(|f| f.lint == "volume_mesh")
        .unwrap();
    assert_eq!(f.path, "ball.mesh.shape");
    assert_eq!(f.severity, lint::Severity::Warning);
    assert!(!names(&globe(Some(Volume::default()), true)).contains(&"volume_mesh"));
    let mut cube = globe(Some(Volume::default()), true);
    cube.emitters[0].appearance.mesh.as_mut().unwrap().shape = MeshShape::Cube;
    assert!(!names(&cube).contains(&"volume_mesh"));
}

// spec: SFX-336
#[test]
fn the_density_is_the_noise_remapped_by_the_coverage_and_the_edge() {
    let v = Volume {
        seeded: false,
        ..Default::default()
    };
    // The noise by hand: three octaves at 2ᵏ·p, weighted ½ᵏ, over 1.75.
    let fbm = |p: Vec3| {
        let f = gradient_noise(p, VOLUME_SEED).0
            + 0.5 * gradient_noise(p * 2.0, VOLUME_SEED).0
            + 0.25 * gradient_noise(p * 4.0, VOLUME_SEED).0;
        (f / 1.75).clamp(-1.0, 1.0)
    };
    let (age, age_norm) = (0.8, 0.25);
    for q in [
        Vec3::new(0.1, 0.2, -0.3),
        Vec3::new(-0.4, 0.05, 0.1),
        Vec3::new(0.0, -0.3, 0.33),
        Vec3::ZERO,
    ] {
        let n = 0.5 + 0.5 * fbm(q * 2.0 - Vec3::new(0.0, 0.4, 0.0) * age);
        let c = 0.6;
        let r = q.length();
        let t = ((1.0 - r) / 0.4).clamp(0.0, 1.0);
        let w = t * t * (3.0 - 2.0 * t);
        let want = ((n - (1.0 - c)) / c).clamp(0.0, 1.0) * w;
        let got = density(&v, q, age, age_norm, 7);
        assert!((got - want).abs() < 1e-6, "{q}: {got} {want}");
    }
    // Coverage 1 and no edge: the noise itself inside the ball.
    let full = Volume {
        coverage: 1.0,
        edge: 0.0,
        octaves: 1,
        seeded: false,
        ..Default::default()
    };
    let q = Vec3::new(0.3, -0.2, 0.1);
    let n = 0.5 + 0.5 * gradient_noise(q * 2.0, VOLUME_SEED).0.clamp(-1.0, 1.0);
    assert!((density(&full, q, 0.0, 0.0, 1) - n).abs() < 1e-6);
    // Seeded: the pattern starts at the particle's own place.
    let seeded = Volume {
        seeded: true,
        ..full
    };
    let o = volume_offset(99);
    let n = 0.5 + 0.5 * gradient_noise(q * 2.0 + o, VOLUME_SEED).0.clamp(-1.0, 1.0);
    assert!((density(&seeded, q, 0.0, 0.0, 99) - n).abs() < 1e-6);
    for s in [0u32, 1, 99, u32::MAX] {
        let o = volume_offset(s);
        assert!(o.min_element() >= 0.0 && o.max_element() < 64.0);
        assert_ne!(o, simple_effects::mesh_particle::displace_offset(s));
    }
    // The coverage over the life.
    let thin = Volume {
        coverage: 0.8,
        end: 0.0,
        ..Default::default()
    };
    assert!((coverage_at(&thin, 0.0) - 0.8).abs() < 1e-6);
    assert!((coverage_at(&thin, 0.5) - 0.4).abs() < 1e-6);
    assert_eq!(coverage_at(&thin, 1.0), 0.0);
    let grow = Volume {
        coverage: 0.6,
        end: 3.0,
        ..Default::default()
    };
    assert_eq!(coverage_at(&grow, 1.0), 1.0);
}

proptest! {
    // spec: SFX-336
    #[test]
    fn the_density_is_bounded_and_held_to_the_ball(
        q in prop::array::uniform3(-1.6f32..1.6),
        age in 0.0f32..20.0,
        age_norm in 0.0f32..1.0,
        seed in any::<u32>(),
        coverage in 0.0f32..1.0,
        edge in 0.0f32..1.0,
        end in 0.0f32..4.0,
    ) {
        let q = Vec3::from_array(q);
        let v = Volume { coverage, edge, end, ..Default::default() };
        let d = density(&v, q, age, age_norm, seed);
        prop_assert!((0.0..=1.0).contains(&d));
        if q.length() >= 1.0 {
            prop_assert_eq!(d, 0.0);
        }
        let none = Volume { coverage: 0.0, ..v };
        prop_assert_eq!(density(&none, q, age, age_norm, seed), 0.0);
        let gone = Volume { end: 0.0, ..v };
        prop_assert_eq!(density(&gone, q, age, 1.0, seed), 0.0);
        // The same inputs, the same density.
        prop_assert_eq!(d.to_bits(), density(&v, q, age, age_norm, seed).to_bits());
    }
}

// spec: SFX-337
#[test]
fn a_ray_meets_the_sphere_on_its_chord() {
    let near = |a: Option<(f32, f32)>, b: (f32, f32)| {
        let a = a.unwrap();
        (a.0 - b.0).abs() < 1e-5 && (a.1 - b.1).abs() < 1e-5
    };
    assert!(near(
        chord(Vec3::new(0.0, 0.0, 5.0), Vec3::NEG_Z, Vec3::ZERO, 1.0),
        (4.0, 6.0)
    ));
    assert!(near(
        chord(Vec3::ZERO, Vec3::X, Vec3::ZERO, 2.0),
        (-2.0, 2.0)
    ));
    // Off the centre by 0.6 of a radius 1: half a chord of 0.8.
    assert!(near(
        chord(Vec3::new(0.6, 0.0, 5.0), Vec3::NEG_Z, Vec3::ZERO, 1.0),
        (4.2, 5.8)
    ));
    // About another centre.
    assert!(near(
        chord(
            Vec3::new(3.0, 1.0, 0.0),
            Vec3::Y,
            Vec3::new(3.0, 4.0, 0.0),
            0.5
        ),
        (2.5, 3.5)
    ));
    assert_eq!(
        chord(Vec3::new(0.0, 2.0, 5.0), Vec3::NEG_Z, Vec3::ZERO, 1.0),
        None
    );
    // Behind the ray.
    assert_eq!(
        chord(Vec3::new(0.0, 0.0, -5.0), Vec3::NEG_Z, Vec3::ZERO, 1.0),
        None
    );
    assert_eq!(chord(Vec3::ZERO, Vec3::X, Vec3::ZERO, 0.0), None);
}

// spec: SFX-337
#[test]
fn far_volumes_take_fewer_steps() {
    assert_eq!(volume::steps(24, 0.0, 100.0), 24);
    assert_eq!(volume::steps(24, 10.0, 5.0), 24);
    assert_eq!(volume::steps(24, 10.0, 10.0), 24);
    assert_eq!(volume::steps(24, 10.0, 20.0), 12);
    assert_eq!(volume::steps(24, 10.0, 30.0), 8);
    assert_eq!(volume::steps(24, 10.0, 1000.0), 4);
    assert_eq!(volume::steps(2, 10.0, 1000.0), 2);
    assert_eq!(volume::steps(0, 0.0, 1.0), 1);
    assert_eq!(volume::steps(100, 0.0, 1.0), 64);
    // Halves round up: 32 · 25 / 64 = 12.5 and 24 · 30 / 160 = 4.5.
    assert_eq!(volume::steps(32, 25.0, 64.0), 13);
    assert_eq!(volume::steps(24, 30.0, 160.0), 5);
}

// spec: SFX-337
#[test]
fn a_mesh_draws_the_volume_on_its_face_turned_away() {
    // Seen along -Z: the near face's normal is +Z (toward the camera), the far face's -Z.
    assert!(!draws(Vec3::Z, Vec3::NEG_Z));
    assert!(draws(Vec3::NEG_Z, Vec3::NEG_Z));
    assert!(!draws(Vec3::X, Vec3::NEG_Z));
    // On every ray through a globe exactly one face is turned away, the camera outside or in.
    let m = surface::build(MeshShape::Globe, &Default::default()).unwrap();
    let hit = |origin: Vec3, dir: Vec3| -> usize {
        let mut n = 0;
        for t in m.indices.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|k| m.positions[t[k] as usize]);
            let normal = (b - a).cross(c - a);
            // Möller–Trumbore: does the ray cross this triangle ahead of it?
            let (e1, e2) = (b - a, c - a);
            let p = dir.cross(e2);
            let det = e1.dot(p);
            if det.abs() < 1e-9 {
                continue;
            }
            let s = origin - a;
            let u = s.dot(p) / det;
            let q = s.cross(e1);
            let v = dir.dot(q) / det;
            let t = e2.dot(q) / det;
            if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0 && draws(normal, dir) {
                n += 1;
            }
        }
        n
    };
    for (o, d) in [
        (Vec3::new(0.0, 0.0, 3.0), Vec3::new(0.013, 0.021, -1.0)),
        (Vec3::new(0.11, 0.07, 3.0), Vec3::new(-0.05, 0.03, -1.0)),
        (Vec3::new(2.0, 1.0, 0.5), Vec3::new(-1.0, -0.47, -0.21)),
        // From inside.
        (Vec3::new(0.05, 0.1, 0.02), Vec3::new(0.3, 1.0, 0.17)),
        (Vec3::new(-0.1, -0.2, 0.15), Vec3::new(0.61, -0.2, -0.4)),
    ] {
        assert_eq!(hit(o, d.normalize()), 1, "{o} {d}");
    }
}

// spec: SFX-336
#[test]
fn the_ball_lies_inside_the_mesh_that_holds_it() {
    let globe = ParticleMesh {
        shape: MeshShape::Globe,
        ..Default::default()
    };
    let h = volume::hold(&globe);
    assert!(h > 0.97 && h < 1.0, "{h}");
    // The ball (h/2) touches the nearest face's plane and crosses none.
    let m = surface::build(MeshShape::Globe, &globe.surface).unwrap();
    let mut nearest = f32::INFINITY;
    for t in m.indices.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|k| m.positions[t[k] as usize]);
        let n = (b - a).cross(c - a).normalize();
        let d = n.dot(a).abs();
        assert!(d >= h * 0.5 - 1e-6, "{d} < {}", h * 0.5);
        nearest = nearest.min(d);
    }
    assert!((nearest - h * 0.5).abs() < 1e-6);
    // Finer, it holds more.
    let fine = ParticleMesh {
        surface: simple_effects::Surface {
            segments: 96,
            rings: 48,
            ..Default::default()
        },
        ..globe.clone()
    };
    assert!(volume::hold(&fine) > h);
    // A displacement pulls the faces in by its reach.
    let lumpy = ParticleMesh {
        displace: Some(simple_effects::Displace {
            amount: 0.05,
            end: 1.0,
            ..Default::default()
        }),
        ..globe.clone()
    };
    assert!((volume::hold(&lumpy) - (h - 0.1)).abs() < 1e-5);
    let cube = ParticleMesh {
        shape: MeshShape::Cube,
        ..Default::default()
    };
    assert_eq!(volume::hold(&cube), 1.0);
    for shape in [
        MeshShape::Sphere,
        MeshShape::Disc,
        MeshShape::Ring,
        MeshShape::Tube,
        MeshShape::Dome,
        MeshShape::Torus,
        MeshShape::Shard,
        MeshShape::Tetrahedron,
    ] {
        let m = ParticleMesh {
            shape,
            ..Default::default()
        };
        assert_eq!(volume::hold(&m), 0.0, "{shape:?}");
    }
}

/// The march by hand: the samples the rule names, composited front to back.
fn by_hand(v: &Volume, p: &Packed, inp: &VolumeInput) -> [f32; 4] {
    let Some((t0, t1)) = chord(inp.origin, inp.dir, inp.centre, inp.radius) else {
        return [0.0; 4];
    };
    let a = t0.max(0.0);
    let n = volume::steps(v.steps, v.lod, inp.distance);
    let dt = (t1 - a) / n as f32;
    let (mut t, mut rgb) = (1.0f32, Vec3::ZERO);
    for k in 0..n {
        let s = a + (k as f32 + 0.5) * dt;
        let q = (inp.origin + inp.dir * s - inp.centre) / inp.radius;
        let d = density(v, q, inp.age, inp.age_norm, inp.seed);
        if d <= 0.0 {
            continue;
        }
        let ramp = shade::ramp(p, d, inp.age_norm);
        let alpha = (1.0 - (-v.density * d * dt / inp.radius).exp()) * ramp.w;
        rgb += ramp.truncate() * (t * alpha);
        t *= 1.0 - alpha;
        if t < OPAQUE_T {
            break;
        }
    }
    let c = inp.color;
    let p = c.truncate() * rgb * c.w;
    [p.x, p.y, p.z, (1.0 - t) * c.w]
}

fn close4(a: [f32; 4], b: [f32; 4], tol: f32) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tol)
}

// spec: SFX-337
#[test]
fn the_march_composites_its_samples_front_to_back() {
    // A ramp over the density and the life: a wrong value or a wrong row shows.
    let p = shade::pack(
        &Shade::layers([Layer::new(Source::Solid)]).ramp(Prop::curve2(
            Input::ParticleAgeNorm,
            Input::ParticleAgeNorm,
            vec![
                (
                    0.0,
                    Curve::linear(&[
                        (0.0, Vec4::new(0.2, 0.1, 0.0, 0.3)),
                        (1.0, Vec4::new(2.0, 1.4, 0.4, 1.0)),
                    ]),
                ),
                (
                    1.0,
                    Curve::linear(&[
                        (0.0, Vec4::new(0.0, 0.3, 0.6, 0.6)),
                        (1.0, Vec4::new(0.2, 0.9, 1.6, 0.8)),
                    ]),
                ),
            ],
        )),
        None,
    );
    let v = Volume::default();
    for (o, d) in [
        (Vec3::new(0.0, 0.0, 5.0), Vec3::NEG_Z),
        (Vec3::new(0.3, -0.2, 4.0), Vec3::new(-0.05, 0.04, -1.0)),
        (Vec3::new(4.0, 1.0, 0.5), Vec3::new(-1.0, -0.25, -0.1)),
        // From inside.
        (Vec3::new(0.1, 0.0, 0.2), Vec3::new(0.3, 1.0, 0.0)),
    ] {
        let inp = input(o, d);
        let got = march(&v, &p, &inp);
        let want = by_hand(&v, &p, &inp);
        assert!(close4(got, want, 1e-5), "{o}: {got:?} {want:?}");
        assert!(got[3] > 0.0 && got[3] <= inp.color.w, "{got:?}");
    }
    // A miss draws nothing.
    let miss = input(Vec3::new(0.0, 3.0, 5.0), Vec3::NEG_Z);
    assert_eq!(march(&v, &p, &miss), [0.0; 4]);
    // Nothing to take the light: nothing drawn.
    let ray = input(Vec3::new(0.0, 0.0, 5.0), Vec3::NEG_Z);
    let thin = Volume { density: 0.0, ..v };
    assert_eq!(march(&thin, &p, &ray), [0.0; 4]);
    let clear = march(&v, &packed(Vec4::new(1.0, 1.0, 1.0, 0.0)), &ray);
    assert_eq!(clear[3], 0.0);
}

// spec: SFX-337
#[test]
fn a_denser_volume_covers_more_and_the_start_does_not_matter() {
    let p = packed(Vec4::new(1.0, 1.0, 1.0, 1.0));
    let ray = input(Vec3::new(0.1, 0.1, 5.0), Vec3::NEG_Z);
    let mut last = 0.0;
    for density in [0.5, 1.0, 2.0, 4.0, 8.0, 16.0] {
        let v = Volume {
            density,
            coverage: 1.0,
            ..Default::default()
        };
        let a = march(&v, &p, &ray)[3];
        assert!(a >= last - 1e-6, "{density}: {a} < {last}");
        last = a;
    }
    assert!(last > 0.5, "{last}");
    // The same ray started farther back: the same samples.
    let v = Volume::default();
    let back = VolumeInput {
        origin: ray.origin + Vec3::Z * 3.0,
        ..ray
    };
    assert!(close4(march(&v, &p, &ray), march(&v, &p, &back), 1e-4));
    // Fewer steps far away, so a far march is not the near one.
    let far = Volume { lod: 2.0, ..v };
    let far_ray = VolumeInput {
        distance: 12.0,
        ..ray
    };
    assert!(close4(
        march(&far, &p, &far_ray),
        by_hand(&far, &p, &far_ray),
        1e-5
    ));
}

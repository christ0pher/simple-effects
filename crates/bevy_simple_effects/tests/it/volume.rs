//! A raymarched volume drawn (spec docs/spec.md SFX-338): a still volume globe's pixels are
//! what `simple_effects::volume::march` predicts. Needs a GPU (`FL_GPU_TESTS=1`).

use crate::shade::{DISTANCE, SIZE, draw, gpu, scale, srgb, still};
use bevy_simple_effects::mesh_particles::MeshParams;
use bevy_simple_effects::simple_effects::curve::Curve;
use bevy_simple_effects::simple_effects::glam::{Vec3 as V3, Vec4 as V4};
use bevy_simple_effects::simple_effects::shade::{self, Layer, Shade, Source};
use bevy_simple_effects::simple_effects::volume::{self, Volume, VolumeInput};
use bevy_simple_effects::simple_effects::{
    Blend, Ctx, EffectDef, EmitterDef, Input, MAX_PARAMS, MeshShape, ParticleMesh, Prop, Style, io,
    param, quick,
};

fn ramp() -> Prop<V4> {
    Prop::Curve {
        input: Input::ParticleAgeNorm,
        curve: Curve::linear(&[
            (0.0, V4::new(0.1, 0.05, 0.3, 0.6)),
            (0.5, V4::new(0.6, 0.3, 0.2, 1.0)),
            (1.0, V4::new(0.9, 0.8, 0.5, 1.0)),
        ]),
    }
}

fn the_volume() -> Volume {
    Volume {
        steps: 32,
        density: 5.0,
        scale: 2.5,
        octaves: 3,
        pan: V3::new(0.2, 0.5, 0.0),
        coverage: 0.7,
        end: 1.0,
        edge: 0.3,
        lod: 0.0,
        seeded: true,
    }
}

// spec: SFX-338
#[test]
fn the_volumes_numbers_reach_the_mesh_uniform() {
    let v = Volume {
        steps: 99,
        octaves: 7,
        ..the_volume()
    };
    let p = MeshParams::of(&ParticleMesh {
        shape: MeshShape::Globe,
        volume: Some(v),
        ..Default::default()
    });
    assert_eq!(p.volume, 1);
    assert_eq!(p.volume_steps, 64);
    assert_eq!(p.volume_octaves, 4);
    assert_eq!(p.volume_density, 5.0);
    assert_eq!(p.volume_scale, 2.5);
    assert_eq!(p.volume_pan.to_array(), [0.2, 0.5, 0.0]);
    assert_eq!(p.volume_coverage, 0.7);
    assert_eq!(p.volume_end, 1.0);
    assert_eq!(p.volume_edge, 0.3);
    assert_eq!(p.volume_lod, 0.0);
    assert_eq!(p.volume_seeded, 1);
    let globe = ParticleMesh {
        shape: MeshShape::Globe,
        volume: Some(v),
        ..Default::default()
    };
    assert_eq!(MeshParams::of(&globe).volume_hold, volume::hold(&globe));
    assert_eq!(MeshParams::of(&ParticleMesh::default()).volume, 0);
}

// spec: SFX-338
#[test]
fn the_shaders_uniform_holds_the_volumes_numbers_in_the_cores_order() {
    let fields = [
        "volume",
        "volume_steps",
        "volume_density",
        "volume_scale",
        "volume_pan",
        "volume_octaves",
        "volume_coverage",
        "volume_end",
        "volume_edge",
        "volume_lod",
        "volume_seeded",
        "volume_hold",
    ];
    let wgsl = include_str!("../../src/mesh_particle.wesl");
    let rust = include_str!("../../src/mesh_particles.rs");
    let (mut w, mut r) = (0, 0);
    for f in fields {
        let at = wgsl[w..]
            .find(&format!("    {f}: "))
            .unwrap_or_else(|| panic!("{f} out of order in the shader"));
        w += at + 1;
        let at = rust[r..]
            .find(&format!("    pub {f}: "))
            .unwrap_or_else(|| panic!("{f} out of order in MeshParams"));
        r += at + 1;
    }
    // The fragment asks the rasterizer which face it is (SFX-337's `draws`).
    let frag = include_str!("../../src/shade_mesh.wesl");
    assert!(frag.contains("@builtin(front_facing) front: bool"));
    assert!(frag.contains("floor(f32(n) * lod / distance + 0.5)"));
}

/// A still volume globe `size` across drawn by the GPU against the core's `march`: the share
/// of the pixels within 3/255, the worst channel, the pixels compared and those covered.
fn drawn_against_core(size: f32, name: &str) -> (f32, f32, usize, usize) {
    let stack = Shade::layers([Layer::new(Source::Solid)]).ramp(ramp());
    let color = V4::new(1.0, 0.9, 0.8, 1.0);
    let mut def = still(stack.clone(), color, &[]);
    def.emitters[0].size = Prop::Const(size);
    let mesh = ParticleMesh {
        shape: MeshShape::Globe,
        volume: Some(the_volume()),
        opaque: false,
        ..Default::default()
    };
    let radius = size / 2.0 * volume::hold(&mesh);
    def.emitters[0].appearance.mesh = Some(mesh);
    let ((px, w, _), seed, age) = draw(def, None, name);
    let packed = shade::pack(&stack, None);
    let k = scale();
    let eye = V3::new(0.0, 0.0, DISTANCE);
    let (mut ok, mut n, mut worst, mut lit) = (0usize, 0usize, 0.0f32, 0usize);
    for py in (0..240).step_by(3) {
        for pxi in (0..320).step_by(3) {
            // The pixel's centre on the plane z = 0, and the ray from the eye through it.
            let x = (pxi as f32 + 0.5 - 160.0) / k;
            let y = (120.0 - (py as f32 + 0.5)) / k;
            let dir = (V3::new(x, y, 0.0) - eye).normalize();
            // Leave out rays near the ball's silhouette (partly covered pixels).
            let closest = (eye - dir * eye.dot(dir)).length();
            if closest > 0.95 * radius {
                continue;
            }
            let want = volume::march(
                &the_volume(),
                &packed,
                &VolumeInput {
                    origin: eye,
                    dir,
                    centre: V3::ZERO,
                    radius,
                    age,
                    age_norm: age / 1000.0,
                    seed,
                    color,
                    distance: DISTANCE,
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
            lit += usize::from(want[3] > 0.05);
            ok += usize::from(fine);
            n += 1;
        }
    }
    let share = ok as f32 / n as f32;
    eprintln!("{name}: {share:.4} within 3/255 of {n}, worst {worst:.3}, {lit} covered");
    (share, worst, n, lit)
}

// spec: SFX-338, SFX-337
#[test]
fn a_volume_globe_draws_what_the_core_predicts() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let (share, worst, n, lit) = drawn_against_core(SIZE, "volume_globe");
    // The volume is there: most of the ball takes some light, not all of it.
    assert!(lit > n / 3 && lit < n, "{lit} of {n}");
    assert!(share >= 0.98, "{share}");
    assert!(worst < 0.25, "{worst}");
}

// spec: SFX-338, SFX-337
#[test]
fn a_volume_globe_draws_what_the_core_predicts_from_inside_it() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    // A ball 7 in radius about the origin, the camera 6 from its centre: inside it, every
    // pixel's ray starts in the gas.
    let (share, worst, n, lit) = drawn_against_core(14.0, "volume_inside");
    assert!(n > 8000, "{n}");
    assert!(lit > n / 3, "{lit} of {n}");
    assert!(share >= 0.98, "{share}");
    assert!(worst < 0.25, "{worst}");
}

fn preset(stem: &str) -> bevy_simple_effects::simple_effects::EffectDef {
    let path =
        std::path::Path::new(bevy_simple_effects::effects::DIR).join(format!("{stem}.effect.ron"));
    io::from_ron(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn with(def: &EffectDef, control: &str, value: f32) -> EffectDef {
    let mut d = def.clone();
    param::set(&mut d, &format!("control.{control}"), value).unwrap();
    quick::bake(&d).def
}

fn emitter<'a>(def: &'a EffectDef, name: &str) -> &'a EmitterDef {
    def.emitters.iter().find(|e| e.name == name).unwrap()
}

fn volume_of(e: &EmitterDef) -> Volume {
    e.appearance.mesh.as_ref().unwrap().volume.unwrap()
}

/// The march through the centre of `e`'s ball of `radius` at `age_norm`.
fn centre_cover(e: &EmitterDef, radius: f32, age: f32, age_norm: f32) -> f32 {
    let packed = shade::pack(e.appearance.shade.as_ref().unwrap(), None);
    volume::march(
        &volume_of(e),
        &packed,
        &VolumeInput {
            origin: V3::new(0.0, 0.0, 10.0),
            dir: V3::NEG_Z,
            centre: V3::ZERO,
            radius,
            age,
            age_norm,
            seed: 7,
            color: V4::ONE,
            distance: 10.0,
        },
    )[3]
}

fn ctx(age_norm: f32) -> Ctx {
    Ctx {
        intensity: 1.0,
        lod: 1.0,
        node_age: 0.0,
        particle_age_norm: age_norm,
        particle_speed: 0.0,
        params: [0.0; MAX_PARAMS],
        strip: 0.0,
    }
}

fn size_at(e: &EmitterDef, age_norm: f32) -> f32 {
    e.size.eval(&ctx(age_norm))
}

// spec: SFX-339
#[test]
fn the_fireball_burns_from_fire_to_thin_smoke() {
    let def = preset("fireball");
    assert_eq!(def.style, Style::Shader);
    assert_eq!(def.duration, Some(2.0));
    let fire = emitter(&def, "fire");
    let mesh = fire.appearance.mesh.as_ref().unwrap();
    assert_eq!(mesh.shape, MeshShape::Globe);
    assert_eq!(fire.appearance.blend, Blend::Alpha);
    assert!(fire.appearance.shade.is_some());
    let life = fire.lifetime.eval(&ctx(0.0));
    assert!(life <= 2.0, "{life}");
    let v = volume_of(fire);
    assert!(v.end <= 0.25, "{}", v.end);
    let packed = shade::pack(fire.appearance.shade.as_ref().unwrap(), None);
    let bright = |c: V4| c.x.max(c.y).max(c.z);
    let (start, end) = (
        bright(shade::ramp(&packed, 0.6, 0.0)),
        bright(shade::ramp(&packed, 0.6, 1.0)),
    );
    assert!(end < start / 6.0, "{start} {end}");
    let born = centre_cover(fire, size_at(fire, 0.0) / 2.0, 0.0, 0.0);
    let gone = centre_cover(fire, size_at(fire, 1.0) / 2.0, life, 1.0);
    assert!(born > 0.5, "{born}");
    assert!(gone < 0.2, "{gone}");
    // The controls.
    let twice = with(&def, "size", 2.0);
    let (a, b) = (size_at(fire, 0.5), size_at(emitter(&twice, "fire"), 0.5));
    assert!((b - 2.0 * a).abs() < 1e-4, "{a} {b}");
    let still = with(&def, "billow", 0.0);
    assert_eq!(volume_of(emitter(&still, "fire")).pan, V3::ZERO);
    // Bursts' counts are whole: the density scales them as they fire.
    let mut none = def.clone();
    param::set(&mut none, "control.sparks", 0.0).unwrap();
    let i = def
        .emitters
        .iter()
        .position(|e| e.name == "sparks")
        .unwrap();
    assert_eq!(quick::bake(&none).burst_scale[i], 0.0);
}

// spec: SFX-339
#[test]
fn the_nebula_drifts_and_its_controls_hold_thin_and_recolour_it() {
    let def = preset("nebula");
    assert_eq!(def.style, Style::Shader);
    assert_eq!(def.duration, None);
    assert!(def.prewarm > 0.0);
    let clouds = emitter(&def, "clouds");
    assert_eq!(clouds.appearance.blend, Blend::Add);
    assert_eq!(clouds.bursts.iter().map(|b| b.count).sum::<u32>(), 5);
    let mesh = clouds.appearance.mesh.as_ref().unwrap();
    assert_eq!(mesh.shape, MeshShape::Globe);
    let smallest = size_at(clouds, 0.0)
        * mesh.scale.min_element()
        * (1.0 - mesh.scale_jitter)
        * volume::hold(mesh);
    assert!(smallest / 2.0 >= 3.0, "{smallest}");
    let v = volume_of(clouds);
    assert!(v.lod > 0.0);
    assert!(v.pan != V3::ZERO);
    let still = with(&def, "drift", 0.0);
    assert_eq!(volume_of(emitter(&still, "clouds")).pan, V3::ZERO);
    let thin = with(&def, "density", 0.0);
    let c = emitter(&thin, "clouds");
    assert_eq!(volume_of(c).density, 0.0);
    let mut seen = 0.0f32;
    for (i, o) in [
        V3::new(0.0, 0.0, 10.0),
        V3::new(1.0, -0.6, 10.0),
        V3::new(-2.0, 1.5, 9.0),
        V3::new(8.0, 2.0, 1.0),
        // From inside a ball.
        V3::new(0.3, 0.2, -0.4),
    ]
    .into_iter()
    .enumerate()
    {
        let dir = (V3::new(0.1, -0.05, 0.0) - o).normalize();
        let ray = |e: &EmitterDef| {
            volume::march(
                &volume_of(e),
                &shade::pack(e.appearance.shade.as_ref().unwrap(), None),
                &VolumeInput {
                    origin: o,
                    dir,
                    centre: V3::ZERO,
                    radius: 3.4,
                    age: 2.0 + i as f32,
                    age_norm: 0.0,
                    seed: i as u32,
                    color: V4::ONE,
                    distance: o.length(),
                },
            )
        };
        assert_eq!(ray(c), [0.0; 4], "{o}");
        seen = seen.max(ray(clouds)[3]);
    }
    assert!(seen > 0.0);
    // The colour control: the gas's colour, not its ramp.
    let mut red = def.clone();
    for (k, x) in [("r", 1.0), ("g", 0.2), ("b", 0.2)] {
        param::set(&mut red, &format!("control.color.{k}"), x).unwrap();
    }
    let baked = quick::bake(&red).def;
    let col = emitter(&baked, "clouds").color.eval(&ctx(0.5));
    assert!(col.x > 2.0 * col.y && col.x > 2.0 * col.z, "{col}");
}

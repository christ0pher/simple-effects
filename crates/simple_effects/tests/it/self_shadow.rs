//! Self-shadowing particles: the option and the grid's arithmetic (spec docs/spec.md SFX-209,
//! SFX-210).

use proptest::prelude::*;
use simple_effects::glam::{Affine3A, Quat, Vec3};
use simple_effects::self_shadow::{
    FIXED, Grid, MAX_MASS, ShadowParticle, WorldLight, grid_of, march, mass, self_shadow, splat,
    transmittance,
};
use simple_effects::{EffectDef, EmitterDef, SelfShadow, ShadowLight, codegen, io, param};

fn puff(x: f32, y: f32, z: f32) -> ShadowParticle {
    ShadowParticle {
        position: Vec3::new(x, y, z),
        alpha: 1.0,
        size: 0.5,
        lifetime: 1.0,
    }
}

const UP: WorldLight = WorldLight::Direction(Vec3::Y);

// spec: SFX-209
#[test]
fn self_shadow_is_off_by_default_and_left_out_of_files() {
    let mut def = EffectDef::new("t").emitter(EmitterDef::new("smoke"));
    assert_eq!(def.emitters[0].appearance.self_shadow, None);
    assert!(!io::to_ron(&def).unwrap().contains("self_shadow"));
    let list = param::params(&def);
    let p = list.iter().find(|p| p.path == "smoke.self_shadow").unwrap();
    assert_eq!(p.value, 0.0);
    assert!(!p.title.is_empty() && p.description.contains("lit"));
    // Off: no density and friends.
    assert!(!list.iter().any(|p| p.path == "smoke.self_shadow.density"));
    // On is structural and gives the default.
    assert!(param::set(&mut def, "smoke.self_shadow", 1.0).unwrap());
    let s = def.emitters[0].appearance.self_shadow.unwrap();
    assert_eq!(s, SelfShadow::default());
    assert_eq!(s.density, 1.0);
    assert_eq!(s.light, ShadowLight::Direction(Vec3::Y));
    assert_eq!(s.cells, 32);
    let list = param::params(&def);
    for path in [
        "smoke.self_shadow.density",
        "smoke.self_shadow.light",
        "smoke.self_shadow.light.x",
        "smoke.self_shadow.light.y",
        "smoke.self_shadow.light.z",
        "smoke.self_shadow.cells",
    ] {
        let p = list
            .iter()
            .find(|p| p.path == path)
            .unwrap_or_else(|| panic!("{path}"));
        assert!(!p.title.is_empty() && !p.description.is_empty(), "{path}");
    }
    assert_eq!(param::SHADOW_LIGHTS, ["direction", "point"]);
}

// spec: SFX-209
#[test]
fn self_shadow_settings_round_trip_and_are_checked() {
    let mut def = EffectDef::new("t").emitter(EmitterDef::new("smoke"));
    param::set(&mut def, "smoke.self_shadow", 1.0).unwrap();
    assert!(!param::set(&mut def, "smoke.self_shadow.density", 2.5).unwrap());
    // A point keeps the vector it had.
    param::set(&mut def, "smoke.self_shadow.light.y", 0.35).unwrap();
    param::set(&mut def, "smoke.self_shadow.light.y", 0.35).unwrap();
    assert!(!param::set(&mut def, "smoke.self_shadow.light", 1.0).unwrap());
    param::set(&mut def, "smoke.self_shadow.light.x", 0.5).unwrap();
    // Cells clamped into 8..=64.
    param::set(&mut def, "smoke.self_shadow.cells", 200.0).unwrap();
    assert_eq!(def.emitters[0].appearance.self_shadow.unwrap().cells, 64);
    param::set(&mut def, "smoke.self_shadow.cells", 2.0).unwrap();
    assert_eq!(def.emitters[0].appearance.self_shadow.unwrap().cells, 8);
    param::set(&mut def, "smoke.self_shadow.cells", 24.0).unwrap();
    // A negative density is refused and changes nothing.
    let before = def.clone();
    assert!(param::set(&mut def, "smoke.self_shadow.density", -1.0).is_err());
    assert_eq!(def, before);
    let s = def.emitters[0].appearance.self_shadow.unwrap();
    assert_eq!(
        s,
        SelfShadow {
            density: 2.5,
            light: ShadowLight::Point(Vec3::new(0.5, 0.35, 0.0)),
            cells: 24,
        }
    );
    let text = io::to_ron(&def).unwrap();
    assert!(text.contains("self_shadow"), "{text}");
    assert_eq!(io::from_ron(&text).unwrap(), def);
    let rust = codegen::to_rust(&def);
    assert!(
        rust.contains(
            "self_shadow: Some(SelfShadow { density: 2.5, light: ShadowLight::Point(Vec3::new(0.5, 0.35, 0.0)), cells: 24 })"
        ),
        "{rust}"
    );
    // A file may leave the settings out: the defaults.
    let start = text.find("self_shadow: Some(").unwrap();
    let open = start + "self_shadow: Some".len();
    let mut depth = 0;
    let mut end = open;
    for (k, c) in text[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    end = open + k + 1;
                    break;
                }
            }
            _ => {}
        }
    }
    let text = format!("{}self_shadow: Some(()){}", &text[..start], &text[end..]);
    let read = io::from_ron(&text).unwrap();
    assert_eq!(
        read.emitters[0].appearance.self_shadow,
        Some(SelfShadow::default())
    );
    // Off again: out of the file.
    assert!(param::set(&mut def, "smoke.self_shadow", 0.0).unwrap());
    assert!(!io::to_ron(&def).unwrap().contains("self_shadow"));
}

// spec: SFX-209
#[test]
fn only_lit_quads_in_world_sizes_are_shaded() {
    use simple_effects::self_shadow::shades;
    let mut e = EmitterDef::new("smoke");
    assert!(!shades(&e.appearance));
    e.appearance.self_shadow = Some(SelfShadow::default());
    assert!(!shades(&e.appearance), "unlit");
    e.appearance.lit = 0.5;
    assert!(shades(&e.appearance));
    e.appearance.screen_size = true;
    assert!(!shades(&e.appearance), "sizes in pixels");
    e.appearance.screen_size = false;
    e.appearance.mesh = Some(simple_effects::ParticleMesh::default());
    assert!(!shades(&e.appearance), "mesh particles");
}

// spec: SFX-209
#[test]
fn the_light_goes_into_the_world_through_the_effects_transform() {
    let t = Affine3A::from_rotation_translation(
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        Vec3::new(10.0, 0.0, 0.0),
    );
    let WorldLight::Direction(d) = ShadowLight::Direction(Vec3::new(0.0, 2.0, 0.0)).world(&t)
    else {
        panic!()
    };
    assert!(d.abs_diff_eq(Vec3::new(-1.0, 0.0, 0.0), 1e-6), "{d}");
    let WorldLight::Point(p) = ShadowLight::Point(Vec3::new(0.0, 1.0, 0.0)).world(&t) else {
        panic!()
    };
    assert!(p.abs_diff_eq(Vec3::new(9.0, 0.0, 0.0), 1e-6), "{p}");
    // A zero direction is straight up.
    assert_eq!(
        ShadowLight::Direction(Vec3::ZERO).world(&Affine3A::IDENTITY),
        WorldLight::Direction(Vec3::Y)
    );
}

// spec: SFX-210
#[test]
fn the_grid_surrounds_the_particles_with_an_empty_cell() {
    let g = grid_of(Vec3::new(-1.0, 0.0, 0.0), Vec3::new(1.0, 3.0, 0.5), 0.0, 32);
    // The largest extent, 3, over 30 cells.
    assert!((g.cell - 0.1).abs() < 1e-6, "{}", g.cell);
    assert_eq!(g.cells, 32);
    // Centred on the box.
    let centre = g.origin + Vec3::splat(g.cell * 16.0);
    assert!(
        centre.abs_diff_eq(Vec3::new(0.0, 1.5, 0.25), 1e-5),
        "{centre}"
    );
    // The box's ends lie a cell inside.
    assert!((g.coords(Vec3::new(0.0, 0.0, 0.0)).y - 0.5).abs() < 1e-4);
    assert!((g.coords(Vec3::new(0.0, 3.0, 0.0)).y - 30.5).abs() < 1e-4);
    // One point: the smallest cell.
    let g = grid_of(Vec3::ONE, Vec3::ONE, 0.0, 8);
    assert_eq!(g.cell, 1e-3);
    // Grown by half the largest particle on each side: extent 3 + 0.3 over 30 cells.
    let g = grid_of(Vec3::ZERO, Vec3::new(0.0, 3.0, 0.0), 0.3, 32);
    assert!((g.cell - 0.11).abs() < 1e-6, "{}", g.cell);
    // A large particle: no more than MAX_SPAN cells across it.
    let g = grid_of(Vec3::ONE, Vec3::ONE, 2.0, 32);
    assert_eq!(g.cell, 0.5);
    // Cells clamped.
    assert_eq!(grid_of(Vec3::ZERO, Vec3::ONE, 0.0, 2).cells, 8);
    assert_eq!(grid_of(Vec3::ZERO, Vec3::ONE, 0.0, 500).cells, 64);
}

// spec: SFX-210
#[test]
fn a_splat_shares_the_mass_among_the_cells_its_footprint_covers() {
    let g = Grid {
        origin: Vec3::ZERO,
        cell: 1.0,
        cells: 8,
    };
    // Mass alpha·(size/cell)².
    assert_eq!(mass(&g, 0.5, 2.0), 2.0);
    assert_eq!(mass(&g, 1.0, 1000.0), MAX_MASS);
    assert_eq!(mass(&g, f32::NAN, 1.0), 0.0);
    assert_eq!(mass(&g, -1.0, 1.0), 0.0);
    let mut m = vec![0u32; g.len()];
    // At a cell's centre: all of it there.
    splat(&mut m, &g, Vec3::new(2.5, 3.5, 4.5), 1.0, 1.0);
    assert_eq!(m[g.index(2, 3, 4)], FIXED as u32);
    assert_eq!(m.iter().sum::<u32>(), FIXED as u32);
    // Halfway between two along x: half each.
    let mut m = vec![0u32; g.len()];
    splat(&mut m, &g, Vec3::new(3.0, 3.5, 4.5), 1.0, 1.0);
    assert_eq!(m[g.index(2, 3, 4)], 128);
    assert_eq!(m[g.index(3, 3, 4)], 128);
    // In the middle of 8: an eighth each.
    let mut m = vec![0u32; g.len()];
    splat(&mut m, &g, Vec3::new(3.0, 4.0, 5.0), 1.0, 1.0);
    assert_eq!(m.iter().filter(|v| **v == 32).count(), 8);
    // At the grid's corner: only the cell inside keeps its share.
    let mut m = vec![0u32; g.len()];
    splat(&mut m, &g, Vec3::ZERO, 1.0, 1.0);
    assert_eq!(m.iter().sum::<u32>(), 32);
    // Two cells wide on a corner of 8: all 8 covered, an eighth of its mass 4 each.
    let mut m = vec![0u32; g.len()];
    splat(&mut m, &g, Vec3::splat(4.0), 1.0, 2.0);
    assert_eq!(m.iter().filter(|v| **v == 128).count(), 8);
    assert_eq!(m.iter().sum::<u32>(), 1024);
    // Smaller than a cell: one cell's footprint (its mass by its own size).
    let mut m = vec![0u32; g.len()];
    splat(&mut m, &g, Vec3::new(2.5, 3.5, 4.5), 1.0, 0.5);
    assert_eq!(m[g.index(2, 3, 4)], 64);
}

// spec: SFX-210
#[test]
fn with_density_zero_every_particle_receives_all_the_light() {
    let cloud: Vec<_> = (0..20)
        .map(|i| puff((i % 3) as f32 * 0.2, (i / 3) as f32 * 0.2, 0.0))
        .collect();
    let s = SelfShadow {
        density: 0.0,
        ..SelfShadow::default()
    };
    for t in self_shadow(&cloud, UP, &s) {
        assert_eq!(t, 1.0);
    }
    assert!(self_shadow(&[], UP, &s).is_empty());
}

// spec: SFX-210
#[test]
fn a_lone_particle_shadows_itself_about_half_its_thickness() {
    for density in [0.5, 1.0, 2.0] {
        let s = SelfShadow {
            density,
            ..SelfShadow::default()
        };
        for light in [
            UP,
            WorldLight::Direction(Vec3::new(1.0, 1.0, 0.0).normalize()),
            WorldLight::Point(Vec3::new(0.0, 0.0, 3.0)),
        ] {
            let t = self_shadow(&[puff(1.0, 2.0, 3.0)], light, &s)[0];
            // The blur of the trilinear splat and reads keeps it near e^(−density/2).
            let want = (-density / 2.0).exp();
            assert!(
                (t - want).abs() < 0.12 * (1.0 - want) + 0.02,
                "{density} {light:?}: {t} vs {want}"
            );
        }
    }
}

// spec: SFX-210
#[test]
fn the_far_side_of_a_cloud_from_the_light_is_darker() {
    // A column of puffs: lit from above, the bottom receives least.
    let column: Vec<_> = (0..10).map(|i| puff(0.0, i as f32 * 0.25, 0.0)).collect();
    let t = self_shadow(&column, UP, &SelfShadow::default());
    for k in 1..t.len() {
        assert!(t[k - 1] < t[k], "{t:?}");
    }
    // Lit from below: the other way round.
    let t = self_shadow(
        &column,
        WorldLight::Direction(-Vec3::Y),
        &SelfShadow::default(),
    );
    for k in 1..t.len() {
        assert!(t[k - 1] > t[k], "{t:?}");
    }
    // Lit from the side: the inner ones alike (the two ends overlap a neighbour on one side
    // only, so less lies beside them).
    let t = self_shadow(
        &column,
        WorldLight::Direction(Vec3::X),
        &SelfShadow::default(),
    );
    let inner = &t[1..t.len() - 1];
    let (lo, hi) = inner
        .iter()
        .fold((1f32, 0f32), |(a, b), x| (a.min(*x), b.max(*x)));
    assert!(hi - lo < 0.05, "{t:?}");
    assert!(t[0] > hi && t[t.len() - 1] > hi, "{t:?}");
}

// spec: SFX-210
#[test]
fn a_point_light_inside_a_shell_lights_its_inside() {
    // A ring of puffs around the light: each receives the same, as if alone toward the light.
    let ring: Vec<_> = (0..16)
        .map(|k| {
            let a = k as f32 / 16.0 * std::f32::consts::TAU;
            puff(a.cos() * 2.0, 0.0, a.sin() * 2.0)
        })
        .collect();
    let s = SelfShadow::default();
    let inside = self_shadow(&ring, WorldLight::Point(Vec3::ZERO), &s);
    // From far outside, along x: the puffs on the far side are behind the near ones.
    let outside = self_shadow(&ring, WorldLight::Point(Vec3::new(50.0, 0.0, 0.0)), &s);
    let far = ring.iter().position(|p| p.position.x < -1.9).unwrap();
    assert!(
        inside[far] > outside[far] + 0.05,
        "{} vs {}",
        inside[far],
        outside[far]
    );
    let (lo, hi) = inside
        .iter()
        .fold((1f32, 0f32), |(a, b), x| (a.min(*x), b.max(*x)));
    assert!(hi - lo < 0.1, "{inside:?}");
}

// spec: SFX-210
#[test]
fn the_point_lights_march_stops_at_the_light() {
    // Puffs above a point light do not shadow those below it.
    let mut cloud: Vec<_> = (0..8)
        .map(|i| puff(0.0, 2.0 + i as f32 * 0.2, 0.0))
        .collect();
    cloud.push(puff(0.0, 0.0, 0.0));
    let s = SelfShadow::default();
    let light = WorldLight::Point(Vec3::new(0.0, 1.0, 0.0));
    let with = self_shadow(&cloud, light, &s);
    let alone = self_shadow(&cloud[8..], light, &s);
    // The grids differ, so compare against the lone particle's self-shadow loosely.
    assert!(
        (with[8] - alone[0]).abs() < 0.08,
        "{} vs {}",
        with[8],
        alone[0]
    );
}

// spec: SFX-210
#[test]
fn empty_slots_neither_shadow_nor_are_shadowed() {
    // A cloud away from the origin, and empty slots (lifetime 0, at the origin, as a GPU
    // emitter packs them) among its particles: the same as without them, 1 for the empty ones.
    let cloud: Vec<_> = (0..12)
        .map(|i| puff(50.0 + (i % 3) as f32 * 0.2, (i / 3) as f32 * 0.2, 0.0))
        .collect();
    let s = SelfShadow::default();
    let alone = self_shadow(&cloud, UP, &s);
    let empty = ShadowParticle {
        position: Vec3::ZERO,
        alpha: 0.0,
        size: 0.0,
        lifetime: 0.0,
    };
    let mut holes = Vec::new();
    for (k, p) in cloud.iter().enumerate() {
        holes.push(*p);
        if k % 4 == 0 {
            holes.push(empty);
        }
    }
    let nan = ShadowParticle {
        position: Vec3::NAN,
        ..cloud[0]
    };
    holes.push(nan);
    let with = self_shadow(&holes, UP, &s);
    let mut k = 0;
    for (p, t) in holes.iter().zip(&with) {
        if p.live() {
            assert_eq!(t.to_bits(), alone[k].to_bits());
            k += 1;
        } else {
            assert_eq!(*t, 1.0);
        }
    }
    assert_eq!(k, cloud.len());
    assert!(!nan.live() && !empty.live());
    // Only empty slots: all 1.
    assert_eq!(self_shadow(&[empty; 3], UP, &s), vec![1.0; 3]);
}

// spec: SFX-210
#[test]
fn a_splat_far_outside_the_grid_adds_nothing() {
    let g = Grid {
        origin: Vec3::ZERO,
        cell: 1.0,
        cells: 8,
    };
    let mut m = vec![0u32; g.len()];
    for p in [
        Vec3::splat(1e30),
        Vec3::splat(-1e30),
        Vec3::new(f32::MAX, 0.0, 0.0),
        Vec3::NAN,
    ] {
        splat(&mut m, &g, p, 1.0, 1.0);
    }
    assert!(m.iter().all(|v| *v == 0));
}

// spec: SFX-210
#[test]
fn transmittance_reads_are_clamped_into_the_grid() {
    let g = Grid {
        origin: Vec3::ZERO,
        cell: 1.0,
        cells: 8,
    };
    let t: Vec<f32> = (0..g.len()).map(|i| (i % 8) as f32 / 8.0).collect();
    assert_eq!(transmittance(&t, &g, Vec3::new(3.5, 0.5, 0.5)), 3.0 / 8.0);
    assert_eq!(transmittance(&t, &g, Vec3::new(4.0, 0.5, 0.5)), 3.5 / 8.0);
    assert_eq!(transmittance(&t, &g, Vec3::new(-10.0, 0.5, 0.5)), 0.0);
    assert_eq!(transmittance(&t, &g, Vec3::new(100.0, 0.5, 0.5)), 7.0 / 8.0);
    // An empty grid marches to 1 everywhere.
    let m = vec![0u32; g.len()];
    assert!(march(&m, &g, UP, 3.0).iter().all(|t| *t == 1.0));
}

fn cloud_strategy() -> impl Strategy<Value = Vec<ShadowParticle>> {
    prop::collection::vec(
        (
            -2.0f32..2.0,
            -2.0f32..2.0,
            -2.0f32..2.0,
            0.0f32..1.0,
            0.05f32..1.5,
        )
            .prop_map(|(x, y, z, alpha, size)| ShadowParticle {
                position: Vec3::new(x, y, z),
                alpha,
                size,
                lifetime: 1.0,
            }),
        1..40,
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    // spec: SFX-210
    #[test]
    fn the_order_of_the_particles_does_not_matter(cloud in cloud_strategy(), seed in 0u64..1000) {
        let s = SelfShadow { cells: 16, ..SelfShadow::default() };
        let a = self_shadow(&cloud, UP, &s);
        let mut order: Vec<usize> = (0..cloud.len()).collect();
        // A seeded shuffle.
        let mut x = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        for i in (1..order.len()).rev() {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            order.swap(i, (x >> 33) as usize % (i + 1));
        }
        let shuffled: Vec<_> = order.iter().map(|&i| cloud[i]).collect();
        let b = self_shadow(&shuffled, UP, &s);
        for (k, &i) in order.iter().enumerate() {
            prop_assert_eq!(a[i].to_bits(), b[k].to_bits());
        }
    }

    // spec: SFX-210
    #[test]
    fn more_density_never_gives_more_light(cloud in cloud_strategy(), d in 0.0f32..4.0) {
        let s = SelfShadow { cells: 16, density: d, ..SelfShadow::default() };
        let more = SelfShadow { density: d + 0.5, ..s };
        let a = self_shadow(&cloud, UP, &s);
        let b = self_shadow(&cloud, UP, &more);
        for (x, y) in a.iter().zip(&b) {
            prop_assert!(*y <= *x + 1e-6, "{} > {}", y, x);
            prop_assert!((0.0..=1.0).contains(x));
        }
    }

    // spec: SFX-210
    #[test]
    fn adding_particles_never_gives_more_light(
        cloud in cloud_strategy(),
        extra in prop::collection::vec((0.0f32..1.0, 0.05f32..1.5), 1..10),
    ) {
        // The added puffs lie inside the cloud's box and are no larger than its largest, so the
        // grid stays the same.
        let s = SelfShadow { cells: 16, ..SelfShadow::default() };
        let largest = cloud.iter().map(|p| p.size).fold(0.0, f32::max);
        let (lo, hi) = cloud.iter().fold((cloud[0].position, cloud[0].position), |(a, b), p| {
            (a.min(p.position), b.max(p.position))
        });
        let mut more = cloud.clone();
        for (k, (alpha, size)) in extra.iter().enumerate() {
            let f = (k as f32 + 0.5) / extra.len() as f32;
            more.push(ShadowParticle {
                position: lo + (hi - lo) * f,
                alpha: *alpha,
                size: largest * size / 1.5,
                lifetime: 1.0,
            });
        }
        let a = self_shadow(&cloud, UP, &s);
        let b = self_shadow(&more, UP, &s);
        for (x, y) in a.iter().zip(&b) {
            prop_assert!(*y <= *x + 1e-6, "{} > {}", y, x);
        }
    }
}

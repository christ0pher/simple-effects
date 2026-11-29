//! The textured floor (spec docs/spec.md SFX-204..SFX-207): texture sets by their files' names,
//! maps made ready for the material, the uneven floor's mesh, EXR maps of one channel, and the
//! floor as a view setting of the core.

use bevy_simple_effects::effects::thruster_flame;
use proptest::prelude::*;
use simple_effects_editor::config::{EditorConfig, FloorConfig};
use simple_effects_editor::floor::decode_exr;
use simple_effects_editor::model::floor::{
    FloorShape, MAX_SIDE, NormalMap, Pixels, TextureSet, heightfield, material_plan, mip_chain,
    pack_metallic_roughness, srgb_decode, texture_sets, to_rgba8,
};
use simple_effects_editor::model::{EditorAction as A, EditorState, Effect, update};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn paths(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

fn p(s: &str) -> PathBuf {
    PathBuf::from(s)
}

// spec: SFX-204
#[test]
fn poly_haven_and_ambientcg_names_make_sets() {
    let sets = texture_sets(&paths(&[
        // Poly Haven, as the user's downloads hold them (the .blend left out).
        "marble_rock_03/marble_rock_03_4k.blend",
        "marble_rock_03/marble_rock_03_diff_4k.jpg",
        "marble_rock_03/marble_rock_03_disp_4k.png",
        "marble_rock_03/marble_rock_03_nor_gl_4k.exr",
        "marble_rock_03/marble_rock_03_rough_4k.exr",
        "metal_plate_02/metal_plate_02_diff_4k.jpg",
        "metal_plate_02/metal_plate_02_metal_4k.exr",
        "metal_plate_02/metal_plate_02_nor_dx_4k.exr",
        "metal_plate_02/metal_plate_02_nor_gl_4k.exr",
        // ambientCG: dashes, capitals, the folder names a set whose files are maps only.
        "Tiles101_2K-PNG/Tiles101_2K-PNG_Color.png",
        "Tiles101_2K-PNG/Tiles101_2K-PNG_NormalDX.png",
        "Tiles101_2K-PNG/Tiles101_2K-PNG_AmbientOcclusion.png",
        "Tiles101_2K-PNG/Tiles101_2K-PNG_Roughness.png",
        "bricks/arm.png",
        "bricks/basecolor.jpg",
        "bricks/notes.txt",
        // No base colour: no set.
        "lonely/lonely_rough_1k.png",
    ]));
    let names: Vec<_> = sets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "bricks",
            "marble_rock_03",
            "metal_plate_02",
            "tiles101_2k_png"
        ]
    );
    let marble = &sets[1];
    assert_eq!(
        marble,
        &TextureSet {
            name: "marble_rock_03".into(),
            base_color: p("marble_rock_03/marble_rock_03_diff_4k.jpg"),
            normal: Some(NormalMap {
                path: p("marble_rock_03/marble_rock_03_nor_gl_4k.exr"),
                dx: false
            }),
            roughness: Some(p("marble_rock_03/marble_rock_03_rough_4k.exr")),
            metallic: None,
            height: Some(p("marble_rock_03/marble_rock_03_disp_4k.png")),
            arm: None,
            ao: None,
        }
    );
    // The GL normal map wins over the DX one.
    assert_eq!(
        sets[2].normal,
        Some(NormalMap {
            path: p("metal_plate_02/metal_plate_02_nor_gl_4k.exr"),
            dx: false
        })
    );
    assert_eq!(
        sets[2].metallic,
        Some(p("metal_plate_02/metal_plate_02_metal_4k.exr"))
    );
    assert_eq!(sets[0].arm, Some(p("bricks/arm.png")));
    assert_eq!(
        sets[0].files(),
        [p("bricks/basecolor.jpg"), p("bricks/arm.png")]
    );
    // "Color" with "2k" and "png" before it: the resolution only drops at the end, so the
    // set is named by the rest.
    assert_eq!(
        sets[3].base_color,
        p("Tiles101_2K-PNG/Tiles101_2K-PNG_Color.png")
    );
    assert_eq!(
        sets[3].normal,
        Some(NormalMap {
            path: p("Tiles101_2K-PNG/Tiles101_2K-PNG_NormalDX.png"),
            dx: true
        })
    );
    assert_eq!(
        sets[3].ao,
        Some(p("Tiles101_2K-PNG/Tiles101_2K-PNG_AmbientOcclusion.png"))
    );
}

// spec: SFX-204
#[test]
fn a_dx_normal_map_alone_is_flipped_and_a_name_in_two_folders_keeps_the_first() {
    let sets = texture_sets(&paths(&[
        "b/stone_diff.png",
        "a/stone_diff.png",
        "a/stone_nor_dx.png",
        "a/stone_rough.PNG",
        "a/stone_ao.jpg",
        "a/stone_height.png",
    ]));
    assert_eq!(sets.len(), 1);
    let s = &sets[0];
    assert_eq!(s.base_color, p("a/stone_diff.png"));
    assert_eq!(
        s.normal,
        Some(NormalMap {
            path: p("a/stone_nor_dx.png"),
            dx: true
        })
    );
    assert_eq!(s.roughness, Some(p("a/stone_rough.PNG")));
    assert_eq!(s.ao, Some(p("a/stone_ao.jpg")));
    assert_eq!(s.height, Some(p("a/stone_height.png")));
    assert!(texture_sets(&[]).is_empty());
}

// spec: SFX-204
#[test]
fn a_sets_maps_come_from_one_folder_at_one_resolution() {
    let sets = texture_sets(&paths(&[
        "b/stone_diff.png",
        "b/stone_nor_gl.png",
        "a/stone_diff.png",
        "a/stone_rough.png",
        "c/rock_diff_1k.jpg",
        "c/rock_diff_16k.jpg",
        "c/rock_diff_4k.jpg",
        "c/rock_diff_2k.jpg",
        "c/rock_nor_gl_1k.exr",
        "c/rock_nor_gl_1k_x#y.exr",
        "d/tiny_diff_1k.jpg",
        "d/tiny_diff_512.jpg",
        "e/odd#name_diff.png",
    ]));
    let names: Vec<_> = sets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        ["rock", "stone", "tiny"],
        "a path with # is left out"
    );
    // Folder a (the first with a base colour): its roughness, not b's normal map.
    let stone = &sets[1];
    assert_eq!(stone.base_color, p("a/stone_diff.png"));
    assert_eq!(stone.roughness, Some(p("a/stone_rough.png")));
    assert_eq!(stone.normal, None);
    // The smallest of at least 2k; else the largest.
    assert_eq!(sets[0].base_color, p("c/rock_diff_2k.jpg"));
    assert_eq!(
        sets[0].normal.as_ref().unwrap().path,
        p("c/rock_nor_gl_1k.exr")
    );
    assert_eq!(sets[2].base_color, p("d/tiny_diff_1k.jpg"));
}

fn ramp(w: u32, h: u32) -> Pixels {
    let data = (0..h)
        .flat_map(|y| (0..w).map(move |x| [x as f32 / w as f32, y as f32 / h as f32, 0.5, 1.0]))
        .collect();
    Pixels::new(w, h, data)
}

// spec: SFX-205
#[test]
fn maps_are_halved_until_they_fit_and_get_a_mip_chain() {
    let big = ramp(5000, 3000);
    let fit = big.downscaled(MAX_SIDE, false);
    // 5000 -> 2500 -> 1250; 3000 -> 1500 -> 750.
    assert_eq!((fit.width, fit.height), (1250, 750));
    let small = ramp(4, 4).downscaled(MAX_SIDE, false);
    assert_eq!((small.width, small.height), (4, 4));
    // A 2 x 2 block's average.
    let h = Pixels::new(
        2,
        2,
        vec![
            [0.0; 4],
            [1.0, 0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0, 1.0],
            [1.0; 4],
        ],
    )
    .halved(false);
    assert_eq!(h.data, [[0.5, 0.5, 0.25, 0.75]]);
    // An odd side rounds down, as a GPU mip level does; its last block is 3 wide.
    let odd = Pixels::new(3, 1, vec![[0.0; 4], [0.3; 4], [0.9; 4]]).halved(false);
    assert_eq!((odd.width, odd.height), (1, 1));
    assert!((odd.data[0][0] - 0.4).abs() < 1e-6, "{:?}", odd.data);
    let five = Pixels::new(5, 1, (0..5).map(|i| [i as f32; 4]).collect()).halved(false);
    assert_eq!(five.data, [[0.5; 4], [3.0; 4]]);
    let chain = mip_chain(ramp(8, 2), false);
    let sizes: Vec<_> = chain.iter().map(|l| (l.width, l.height)).collect();
    assert_eq!(sizes, [(8, 2), (4, 1), (2, 1), (1, 1)]);
}

// spec: SFX-205
#[test]
fn mip_levels_have_the_sizes_and_count_the_gpu_expects() {
    // wgpu: level k is max(1, side >> k), floor(log2(largest)) + 1 levels.
    for (w, h) in [
        (5, 3),
        (1250, 750),
        (2048, 1000),
        (1000, 1000),
        (1, 7),
        (64, 64),
    ] {
        let chain = mip_chain(Pixels::filled(w, h, [0.5; 4]), false);
        let count = 32 - w.max(h).leading_zeros();
        assert_eq!(chain.len() as u32, count, "{w} x {h}");
        for (k, level) in chain.iter().enumerate() {
            assert_eq!(
                (level.width, level.height),
                ((w >> k).max(1), (h >> k).max(1)),
                "{w} x {h} level {k}"
            );
            assert_eq!(level.data.len() as u32, level.width * level.height);
        }
    }
}

fn decoded(t: [f32; 4]) -> [f32; 3] {
    [t[0] * 2.0 - 1.0, t[1] * 2.0 - 1.0, t[2] * 2.0 - 1.0]
}

// spec: SFX-205
#[test]
fn a_normal_maps_mips_stay_unit_length() {
    // Two normals leaning opposite ways average to straight up, not shorter.
    let enc = |n: [f32; 3]| [n[0] * 0.5 + 0.5, n[1] * 0.5 + 0.5, n[2] * 0.5 + 0.5, 1.0];
    let s = 0.6f32;
    let c = (1.0 - s * s).sqrt();
    let level0 = Pixels::new(2, 1, vec![enc([s, 0.0, c]), enc([-s, 0.0, c])]);
    let chain = mip_chain(level0, true);
    let n = decoded(chain[1].data[0]);
    assert!((n[0]).abs() < 1e-6 && (n[2] - 1.0).abs() < 1e-6, "{n:?}");
    // A plain average would be shorter.
    let plain = decoded(Pixels::new(2, 1, chain[0].data.clone()).halved(false).data[0]);
    assert!((plain[2] - c).abs() < 1e-6);
}

// spec: SFX-205
#[test]
fn roughness_and_metal_pack_into_green_and_blue() {
    let rough = Pixels::new(2, 1, vec![[0.25, 0.9, 0.9, 1.0], [0.75, 0.0, 0.0, 1.0]]);
    let metal = Pixels::new(1, 1, vec![[0.5, 0.0, 0.0, 1.0]]);
    let packed = pack_metallic_roughness(Some(&rough), Some(&metal)).unwrap();
    assert_eq!(packed.data, [[0.0, 0.25, 0.5, 1.0], [0.0, 0.75, 0.5, 1.0]]);
    let no_metal = pack_metallic_roughness(Some(&rough), None).unwrap();
    assert_eq!(no_metal.data[1], [0.0, 0.75, 0.0, 1.0]);
    // Metal without roughness: roughness ½, at the metal map's size.
    let metal_only = pack_metallic_roughness(None, Some(&metal)).unwrap();
    assert_eq!(metal_only.data, [[0.0, 0.5, 0.5, 1.0]]);
    assert_eq!(pack_metallic_roughness(None, None), None);
}

fn set(maps: &[&str]) -> TextureSet {
    let has = |m: &str| maps.contains(&m).then(|| p(&format!("s/s_{m}.png")));
    TextureSet {
        name: "s".into(),
        base_color: p("s/s_diff.png"),
        normal: None,
        roughness: has("rough"),
        metallic: has("metal"),
        height: None,
        arm: has("arm"),
        ao: has("ao"),
    }
}

// spec: SFX-205
#[test]
fn the_material_plan_follows_the_maps_a_set_has() {
    use simple_effects_editor::model::floor::{MetallicRoughness as M, Occlusion as O};
    let plan = |maps: &[&str]| {
        let p = material_plan(&set(maps));
        (p.metallic_roughness, p.occlusion, p.metallic, p.roughness)
    };
    assert_eq!(plan(&[]), (None, None, 0.0, 0.5));
    assert_eq!(plan(&["rough"]), (Some(M::Packed), None, 0.0, 1.0));
    assert_eq!(plan(&["metal"]), (Some(M::Packed), None, 1.0, 1.0));
    assert_eq!(
        plan(&["rough", "metal", "ao"]),
        (Some(M::Packed), Some(O::Ao), 1.0, 1.0)
    );
    // An arm map wins over separate maps and is the occlusion without an ao map.
    assert_eq!(
        plan(&["arm", "rough"]),
        (Some(M::Arm), Some(O::Arm), 1.0, 1.0)
    );
    assert_eq!(plan(&["arm", "ao"]), (Some(M::Arm), Some(O::Ao), 1.0, 1.0));
}

// spec: SFX-205
#[test]
fn srgb_decoding_undoes_the_encoding() {
    for c in [0.0f32, 0.002, 0.04, 0.2, 0.5, 0.9, 1.0] {
        let px = Pixels::new(1, 1, vec![[c, 0.0, 0.0, 1.0]]);
        let encoded = to_rgba8(&px, true)[0] as f32 / 255.0;
        assert!((srgb_decode(encoded) - c).abs() < 0.01, "{c}");
    }
    assert!((srgb_decode(0.5) - 0.214).abs() < 1e-3);
}

// spec: SFX-205
#[test]
fn eight_bits_with_srgb_for_the_base_colour_only() {
    let px = Pixels::new(1, 1, vec![[0.214_041_14, 1.0, 0.0, 0.5]]);
    // Linear 0.214 is sRGB 0.5 (128); alpha stays linear.
    assert_eq!(to_rgba8(&px, true), [128, 255, 0, 128]);
    assert_eq!(to_rgba8(&px, false), [55, 255, 0, 128]);
    let out = to_rgba8(&Pixels::new(1, 1, vec![[-1.0, 2.0, 0.5, 1.0]]), false);
    assert_eq!(out, [0, 255, 128, 255]);
}

fn small_shape() -> FloorShape {
    FloorShape {
        half_extent: 2.0,
        cells: 16,
        tile: 1.0,
        relief: 0.4,
    }
}

// spec: SFX-206
#[test]
fn without_a_height_map_or_with_a_flat_one_the_floor_is_flat() {
    for height in [None, Some(Pixels::filled(4, 4, [0.7, 0.7, 0.7, 1.0]))] {
        let m = heightfield(height.as_ref(), small_shape());
        assert_eq!(m.positions.len(), 17 * 17);
        assert_eq!(m.indices.len(), 16 * 16 * 6);
        assert!(m.positions.iter().all(|p| p[1].abs() < 1e-6));
        assert!(m.normals.iter().all(|n| (n[1] - 1.0).abs() < 1e-6));
        assert_eq!(m.positions[0], [-2.0, 0.0, -2.0]);
        assert_eq!(m.positions[17 * 17 - 1], [2.0, 0.0, 2.0]);
    }
}

// spec: SFX-206
#[test]
fn triangles_face_up_and_uvs_tile_every_tile_metres() {
    let m = heightfield(None, small_shape());
    for t in m.indices.chunks(3) {
        let [a, b, c] = [0, 1, 2].map(|i| m.positions[t[i] as usize]);
        let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        // (b - a) x (c - a): counter-clockwise seen from above points up.
        let ny = e1[2] * e2[0] - e1[0] * e2[2];
        assert!(ny > 0.0, "{t:?}");
    }
    for (p, uv) in m.positions.iter().zip(&m.uvs) {
        assert_eq!(*uv, [p[0] / 1.0, p[2] / 1.0]);
    }
}

fn bumpy() -> Pixels {
    // An uneven 8 x 8 map with values in 0..1.
    let data = (0..64)
        .map(|i| {
            let v = ((i * 37 % 64) as f32) / 63.0;
            [v, v, v, 1.0]
        })
        .collect();
    Pixels::new(8, 8, data)
}

// spec: SFX-206
#[test]
fn the_floor_averages_the_scenes_height_repeats_and_has_unit_normals() {
    let h = bumpy();
    // A whole number of texels per cell and tiles across: the vertices sample the map evenly.
    let shape = FloorShape {
        half_extent: 2.0,
        cells: 32,
        tile: 1.0,
        relief: 0.5,
    };
    let m = heightfield(Some(&h), shape);
    let side = 33;
    // Each tile's vertices (one row and column per tile, not both edges) average to zero.
    let mut sum = 0.0;
    let mut n = 0;
    for j in 0..32 {
        for i in 0..32 {
            sum += m.positions[j * side + i][1];
            n += 1;
        }
    }
    assert!((sum / n as f32).abs() < 1e-5, "{}", sum / n as f32);
    // Periodic: one tile (8 cells) apart, the same height.
    for j in 0..side {
        for i in 0..side - 8 {
            let a = m.positions[j * side + i][1];
            let b = m.positions[j * side + i + 8][1];
            assert!((a - b).abs() < 1e-5, "{i},{j}");
        }
    }
    let spread = m
        .positions
        .iter()
        .map(|p| p[1])
        .fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y)));
    assert!(
        spread.1 - spread.0 > 0.2 && spread.1 - spread.0 <= 0.5 + 1e-6,
        "{spread:?}"
    );
    for nrm in &m.normals {
        let len = (nrm[0] * nrm[0] + nrm[1] * nrm[1] + nrm[2] * nrm[2]).sqrt();
        assert!((len - 1.0).abs() < 1e-5 && nrm[1] > 0.0);
    }
    // No relief: flat.
    let flat = heightfield(
        Some(&h),
        FloorShape {
            relief: 0.0,
            ..shape
        },
    );
    assert!(flat.positions.iter().all(|p| p[1] == 0.0));
}

// spec: SFX-206
#[test]
fn detail_finer_than_the_vertices_is_averaged_not_aliased() {
    // A map of 1-texel stripes, 64 texels a tile, sampled by 8 vertices a tile: the stripes
    // average out instead of turning into spikes of full relief.
    let stripes = Pixels::new(
        64,
        64,
        (0..64 * 64)
            .map(|i| if i % 2 == 0 { [0.0; 4] } else { [1.0; 4] })
            .collect(),
    );
    let shape = FloorShape {
        half_extent: 2.0,
        cells: 32,
        tile: 1.0,
        relief: 1.0,
    };
    let m = heightfield(Some(&stripes), shape);
    let worst = m.positions.iter().map(|p| p[1].abs()).fold(0.0, f32::max);
    assert!(worst < 0.05, "{worst}");
}

// spec: SFX-206
#[test]
fn a_ramp_tilts_the_normals_by_its_slope() {
    // Heights rising along x inside one tile: the slope relief / tile, the normal leaning -x.
    let h = Pixels::new(
        64,
        1,
        (0..64)
            .map(|x| {
                let v = x as f32 / 64.0;
                [v, v, v, 1.0]
            })
            .collect(),
    );
    let shape = FloorShape {
        half_extent: 4.0,
        cells: 64,
        tile: 8.0,
        relief: 0.8,
    };
    let m = heightfield(Some(&h), shape);
    // In the middle of the ramp (away from its wrap-around at the tile's edge).
    let side = 65;
    let i = 32 + 10;
    let n = m.normals[10 * side + i];
    let slope = 0.8 / 8.0;
    let want = [-slope, 1.0, 0.0];
    let len = (want[0] * want[0] + 1.0f32).sqrt();
    assert!((n[0] - want[0] / len).abs() < 1e-4, "{n:?}");
    assert!(
        (n[1] - 1.0 / len).abs() < 1e-4 && n[2].abs() < 1e-4,
        "{n:?}"
    );
}

// spec: SFX-206
#[test]
fn sampling_wraps_like_a_repeating_texture() {
    let h = Pixels::new(2, 1, vec![[0.0, 0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 1.0]]);
    // Texel centres at u = 0.25 and 0.75; halfway between them, and across the wrap at 0.
    assert!((h.sample_red(0.25, 0.5) - 0.0).abs() < 1e-6);
    assert!((h.sample_red(0.75, 0.5) - 1.0).abs() < 1e-6);
    assert!((h.sample_red(0.5, 0.5) - 0.5).abs() < 1e-6);
    assert!((h.sample_red(0.0, 0.5) - 0.5).abs() < 1e-6);
    assert!((h.sample_red(1.25, 0.5) - h.sample_red(0.25, 0.5)).abs() < 1e-6);
    assert!((h.sample_red(-0.75, 0.5) - h.sample_red(0.25, 0.5)).abs() < 1e-6);
}

proptest! {
    // spec: SFX-206
    #[test]
    fn any_floor_is_periodic_and_unit_normal(
        seed in 0u32..1000,
        relief in 0.0f32..1.0,
    ) {
        let data = (0..16u32)
            .map(|i| {
                let v = ((i.wrapping_mul(2654435761u32 ^ seed) >> 7) % 1000) as f32 / 999.0;
                [v, v, v, 1.0]
            })
            .collect();
        let h = Pixels::new(4, 4, data);
        let shape = FloorShape { half_extent: 2.0, cells: 16, tile: 1.0, relief };
        let m = heightfield(Some(&h), shape);
        for nrm in &m.normals {
            let len = (nrm[0] * nrm[0] + nrm[1] * nrm[1] + nrm[2] * nrm[2]).sqrt();
            prop_assert!((len - 1.0).abs() < 1e-4);
        }
        for j in 0..17 {
            for i in 0..13 {
                let a = m.positions[j * 17 + i][1];
                let b = m.positions[j * 17 + i + 4][1];
                prop_assert!((a - b).abs() < 1e-5);
            }
        }
    }
}

/// An EXR of one channel named `name`, `w` x `h`, values `f(x, y)`.
fn one_channel_exr(name: &str, w: usize, h: usize, f: impl Fn(usize, usize) -> f32) -> Vec<u8> {
    use exr::prelude::*;
    let values: Vec<f32> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| f(x, y))
        .collect();
    let channel = AnyChannel::new(name, FlatSamples::F32(values));
    let image = Image::from_channels((w, h), AnyChannels::sort(SmallVec::from_vec(vec![channel])));
    let mut out = std::io::Cursor::new(Vec::new());
    image.write().to_buffered(&mut out).unwrap();
    out.into_inner()
}

// spec: SFX-204
#[test]
fn one_channel_exrs_read_as_grey() {
    for name in ["Y", "R", "roughness"] {
        let bytes = one_channel_exr(name, 3, 2, |x, y| (x + 10 * y) as f32 / 20.0);
        let px = decode_exr(&bytes).unwrap();
        assert_eq!((px.width, px.height), (3, 2));
        // Row by row from the top.
        assert_eq!(px.at(2, 1), [0.6, 0.6, 0.6, 1.0], "{name}");
        assert_eq!(px.at(1, 0), [0.05, 0.05, 0.05, 1.0], "{name}");
    }
    assert!(decode_exr(b"not an exr").is_err());
}

// spec: SFX-204
#[test]
fn layer_prefixed_and_alpha_first_exrs_read_their_colour() {
    use exr::prelude::*;
    let write = |channels: Vec<AnyChannel<FlatSamples>>| {
        let image = Image::from_channels((2, 1), AnyChannels::sort(SmallVec::from_vec(channels)));
        let mut out = std::io::Cursor::new(Vec::new());
        image.write().to_buffered(&mut out).unwrap();
        decode_exr(&out.into_inner()).unwrap()
    };
    let ch = |name: &str, v: [f32; 2]| AnyChannel::new(name, FlatSamples::F32(v.to_vec()));
    // `layer.R` and friends behind a prefix.
    let px = write(vec![
        ch("diffuse.B", [0.3, 0.3]),
        ch("diffuse.G", [0.2, 0.2]),
        ch("diffuse.R", [0.1, 0.9]),
    ]);
    assert_eq!(px.at(1, 0), [0.9, 0.2, 0.3, 1.0]);
    // Grey with an alpha sorting first: the grey is the other channel, the alpha stays alpha.
    let px = write(vec![ch("A", [0.5, 0.5]), ch("rough", [0.25, 0.75])]);
    assert_eq!(px.at(1, 0), [0.75, 0.75, 0.75, 0.5]);
}

// spec: SFX-204
#[test]
fn colour_exrs_read_their_channels() {
    use exr::prelude::*;
    let pixels = SpecificChannels::rgba(|Vec2(x, y): Vec2<usize>| {
        (x as f32 * 0.25, y as f32 * 0.5, 0.125, 0.75)
    });
    let image = Image::from_channels((2, 2), pixels);
    let mut out = std::io::Cursor::new(Vec::new());
    image.write().to_buffered(&mut out).unwrap();
    let px = decode_exr(&out.into_inner()).unwrap();
    assert_eq!(px.at(1, 1), [0.25, 0.5, 0.125, 0.75]);
    assert_eq!(px.at(0, 1), [0.0, 0.5, 0.125, 0.75]);
}

fn state() -> EditorState {
    let mut lib = BTreeMap::new();
    lib.insert(thruster_flame::NAME.to_string(), thruster_flame::def());
    let config = EditorConfig {
        floor: FloorConfig {
            texture: Some("marble".into()),
            ..FloorConfig::default()
        },
        textures_dir: PathBuf::from("tex"),
        ..EditorConfig::default()
    };
    EditorState::new(&config, lib)
}

fn floor_of(effects: &[Effect]) -> Option<(Option<String>, f32, f32)> {
    effects.iter().find_map(|e| match e {
        Effect::ApplyFloor { set, tile, relief } => {
            Some((set.as_ref().map(|s| s.name.clone()), *tile, *relief))
        }
        _ => None,
    })
}

fn listing() -> Vec<PathBuf> {
    paths(&[
        "marble/marble_diff.jpg",
        "marble/marble_disp.png",
        "steel/steel_col.png",
    ])
}

// spec: SFX-207
#[test]
fn the_start_lists_the_folder_and_then_shows_the_chosen_set() {
    let mut s = state();
    // The start's refresh asks for the listing.
    let fx = update(&mut s, A::Refresh);
    assert!(fx.contains(&Effect::ScanTextures(PathBuf::from("tex"))));
    assert!(!s.textures_listed);
    let fx = update(&mut s, A::TexturesFound(Ok(listing())));
    assert!(s.textures_listed);
    assert_eq!(
        s.texture_sets
            .iter()
            .map(|t| t.name.as_str())
            .collect::<Vec<_>>(),
        ["marble", "steel"]
    );
    assert_eq!(floor_of(&fx), Some((Some("marble".into()), 2.0, 0.15)));
    let Some(Effect::ApplyFloor { set: Some(set), .. }) =
        fx.iter().find(|e| matches!(e, Effect::ApplyFloor { .. }))
    else {
        panic!("{fx:?}")
    };
    assert_eq!(set.height, Some(p("marble/marble_disp.png")));
}

// spec: SFX-207
#[test]
fn a_start_floor_the_folder_lacks_is_dropped_with_a_message() {
    let mut s = state();
    let fx = update(
        &mut s,
        A::TexturesFound(Ok(paths(&["steel/steel_col.png"]))),
    );
    assert_eq!(s.floor.texture, None);
    assert!(s.message.contains("no texture set marble"), "{}", s.message);
    assert!(s.message.contains("steel"), "{}", s.message);
    assert_eq!(floor_of(&fx), Some((None, 2.0, 0.15)));
    // A listing that fails: no sets, flat, and why.
    let mut s = state();
    update(&mut s, A::TexturesFound(Err("denied".into())));
    assert!(s.texture_sets.is_empty() && s.floor.texture.is_none());
    assert!(s.message.contains("denied"));
}

// spec: SFX-207
#[test]
fn set_floor_refuses_unknown_sets_and_bad_numbers_and_changes_nothing() {
    let mut s = state();
    update(&mut s, A::TexturesFound(Ok(listing())));
    let before = s.floor.clone();
    for bad in [
        FloorConfig {
            texture: Some("granite".into()),
            ..before.clone()
        },
        FloorConfig {
            tile: 0.0,
            ..before.clone()
        },
        FloorConfig {
            tile: f32::NAN,
            ..before.clone()
        },
        FloorConfig {
            relief: -0.1,
            ..before.clone()
        },
    ] {
        let fx = update(&mut s, A::SetFloor(bad.clone()));
        assert!(fx.is_empty(), "{bad:?}");
        assert!(s.refused.is_some(), "{bad:?}");
        assert_eq!(s.floor, before);
    }
    let good = FloorConfig {
        texture: Some("steel".into()),
        tile: 3.0,
        relief: 0.0,
    };
    let fx = update(&mut s, A::SetFloor(good.clone()));
    assert_eq!(s.refused, None);
    assert_eq!(s.floor, good);
    assert_eq!(floor_of(&fx), Some((Some("steel".into()), 3.0, 0.0)));
    // Flat again; no undo step (a view setting).
    let fx = update(
        &mut s,
        A::SetFloor(FloorConfig {
            texture: None,
            ..good
        }),
    );
    assert_eq!(floor_of(&fx), Some((None, 3.0, 0.0)));
    assert!(!s.can_undo());
}

// spec: SFX-207
#[test]
fn rescan_lists_again_and_a_failed_floor_goes_flat() {
    let mut s = state();
    update(&mut s, A::TexturesFound(Ok(listing())));
    assert_eq!(
        update(&mut s, A::RescanTextures),
        [Effect::ScanTextures(PathBuf::from("tex"))]
    );
    let fx = update(
        &mut s,
        A::FloorFailed("floor marble: its Normal map: broken".into()),
    );
    assert_eq!(s.floor.texture, None);
    assert!(s.message.contains("broken"));
    assert_eq!(floor_of(&fx), Some((None, 2.0, 0.15)));
    assert!(
        fx.iter()
            .any(|e| matches!(e, Effect::Print(l) if l.contains("broken")))
    );
}

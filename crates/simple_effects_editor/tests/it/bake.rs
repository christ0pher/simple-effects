//! The flipbook baker (spec docs/spec.md SFX-128, SFX-129, SFX-135).

use simple_effects_editor::bake::{BakeSpec, capture_steps, compose};

fn args(s: &str) -> Vec<String> {
    s.split_whitespace().map(String::from).collect()
}

// spec: SFX-128
#[test]
fn a_bake_command_line_reads_its_defaults_and_refuses_nonsense() {
    let spec = BakeSpec::parse(&args("fx.effect.ron out.png"))
        .unwrap()
        .unwrap();
    assert_eq!(
        (spec.frames, spec.columns, spec.tile, spec.fps),
        (16, 4, 128, 60)
    );
    assert_eq!((spec.duration, spec.warmup, spec.fov), (1.0, 0.0, 45.0));
    assert_eq!(spec.rows(), 4);
    let spec = BakeSpec::parse(&args(
        "fx.effect.ron out.png --frames 10 --tile 64 --camera 1,2,3 --duration 2.5 --seed 9",
    ))
    .unwrap()
    .unwrap();
    assert_eq!(
        (spec.frames, spec.columns, spec.rows(), spec.tile),
        (10, 4, 3, 64)
    );
    assert_eq!(spec.camera.to_array(), [1.0, 2.0, 3.0]);
    assert_eq!((spec.duration, spec.seed), (2.5, 9));
    assert_eq!(BakeSpec::parse(&args("--help")).unwrap(), None);
    for bad in [
        "fx.effect.ron",
        "a b c",
        "fx out.png --frames 0",
        "fx out.png --tile x",
        "fx out.png --duration -1",
        "fx out.png --camera 1,2",
        "fx out.png --what 3",
    ] {
        assert!(BakeSpec::parse(&args(bad)).is_err(), "{bad}");
    }
}

// spec: SFX-128
#[test]
fn frames_are_captured_evenly_after_the_warmup() {
    let spec = BakeSpec::parse(&args(
        "fx out --frames 4 --duration 2 --warmup 0.5 --fps 60",
    ))
    .unwrap()
    .unwrap();
    assert_eq!(capture_steps(&spec), [30, 60, 90, 120]);
}

// spec: SFX-128
#[test]
fn tiles_are_laid_out_and_unpremultiplied() {
    // Three 2×2 tiles, two across: half-bright red, black, white.
    let tile = |p: [u8; 4]| p.repeat(4);
    let tiles = vec![
        tile([128, 0, 0, 255]),
        tile([0, 0, 0, 255]),
        tile([255, 255, 255, 255]),
    ];
    let (w, h, data) = compose(&tiles, 2, 2);
    assert_eq!((w, h), (4, 4));
    let px = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        [data[i], data[i + 1], data[i + 2], data[i + 3]]
    };
    assert_eq!(
        px(0, 0),
        [255, 0, 0, 128],
        "red at full colour, its brightness the alpha"
    );
    assert_eq!(px(1, 1), [255, 0, 0, 128]);
    assert_eq!(px(2, 0), [0, 0, 0, 0], "black is transparent");
    assert_eq!(
        px(0, 2),
        [255, 255, 255, 255],
        "third frame on the second row"
    );
    assert_eq!(px(3, 3), [0, 0, 0, 0], "no fourth frame");
    // An orange at 40 %: hue kept, rounded.
    let (_, _, d) = compose(&[vec![100u8, 50, 0, 255]], 1, 1);
    assert_eq!(d, [255, 128, 0, 100]);
}

fn gpu() -> bool {
    std::env::var_os("FL_GPU_TESTS").is_some()
}

// spec: SFX-129
#[test]
fn a_bake_writes_the_same_atlas_twice_and_its_frames_differ() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    let dir = std::env::temp_dir().join(format!("sfx-bake-{}", std::process::id()));
    let effect = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../bevy_simple_effects/assets/effects/vortex.effect.ron");
    let bake = |out: &str| {
        let path = dir.join(out);
        let spec = BakeSpec::parse(&args(&format!(
            "{} {} --frames 4 --tile 48 --duration 1 --warmup 0.5 --camera 0,0,6",
            effect.display(),
            path.display()
        )))
        .unwrap()
        .unwrap();
        assert_eq!(simple_effects_editor::bake::run(&spec).unwrap(), (96, 96));
        std::fs::read(&path).unwrap()
    };
    let a = bake("a.png");
    let b = bake("b.png");
    assert_eq!(a, b, "the same file and options write the same bytes");
    // Decode and compare the first and last tiles: the vortex moved.
    let img = bevy::image::Image::from_buffer(
        &a,
        bevy::image::ImageType::Extension("png"),
        bevy::image::CompressedImageFormats::NONE,
        true,
        bevy::image::ImageSampler::Default,
        bevy_simple_effects::compat::RenderAssetUsages::default(),
    )
    .unwrap();
    let data = img.data.unwrap();
    let tile = |tx: usize, ty: usize| -> Vec<u8> {
        (0..48)
            .flat_map(|y| {
                let row = (ty * 48 + y) * 96 + tx * 48;
                data[row * 4..(row + 48) * 4].to_vec()
            })
            .collect()
    };
    let (first, last) = (tile(0, 0), tile(1, 1));
    assert!(
        first.iter().any(|&c| c > 0),
        "the first frame shows the effect"
    );
    assert_ne!(first, last, "the frames are moments apart");
    let _ = std::fs::remove_dir_all(&dir);
}

// spec: SFX-135
#[test]
fn a_six_way_bake_lights_balls_from_each_side_of_the_camera() {
    use simple_effects_editor::bake::{SIX_WAY_LUX, six_way_def, six_way_lights};
    let spec = BakeSpec::parse(&args("fx out.png --six-way neg.png"))
        .unwrap()
        .unwrap();
    assert_eq!(
        spec.six_way.as_deref(),
        Some(std::path::Path::new("neg.png"))
    );
    assert_eq!(
        BakeSpec::parse(&args("fx out.png"))
            .unwrap()
            .unwrap()
            .six_way,
        None
    );
    assert!(BakeSpec::parse(&args("fx out.png --six-way")).is_err());
    let def = bevy_simple_effects::simple_effects::EffectDef::new("smoke")
        .emitter(bevy_simple_effects::simple_effects::EmitterDef::new("a"))
        .emitter(bevy_simple_effects::simple_effects::EmitterDef::new("b"));
    let lit = six_way_def(&def);
    assert_eq!(lit.name, "smoke (six-way lit)");
    for e in &lit.emitters {
        assert_eq!((e.appearance.lit, e.appearance.rounded), (1.0, 1.0));
    }
    assert_eq!(lit.emitters.len(), 2);
    // The default camera at +Z looking at the origin: right +X, up +Y, toward the camera +Z.
    let l = six_way_lights(bevy::math::Vec3::new(0.0, 0.0, 5.0), bevy::math::Vec3::ZERO);
    let expect = [
        [-1.0, 0.0, 0.0],
        [0.0, -1.0, 0.0],
        [0.0, 0.0, 1.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, -1.0],
    ];
    for (got, want) in l.iter().zip(expect) {
        assert!(got.distance(want.into()) < 1e-6, "{l:?}");
    }
    assert!((SIX_WAY_LUX - 7.539_822).abs() < 1e-4);
}

// spec: SFX-135
#[test]
fn six_way_tiles_become_lightmaps_over_their_unlit_brightness() {
    use simple_effects_editor::bake::compose_six_way;
    // Two 1×1 frames: a mid-grey lit fully from the right, half (linear) from the top; black.
    let unlit = vec![vec![188, 188, 188, 255], vec![0, 0, 0, 255]];
    let lit = vec![
        [
            vec![188, 188, 188, 255],
            vec![138, 138, 138, 255],
            vec![0, 0, 0, 255],
            vec![255, 255, 255, 255],
            vec![0, 0, 0, 255],
            vec![0, 0, 0, 255],
        ],
        Default::default(),
    ];
    let (w, h, pos, neg) = compose_six_way(&unlit, &lit, 2, 1);
    assert_eq!((w, h), (2, 1));
    // sRGB 188 is linear about 0.5, 138 about 0.25: a half, stored sRGB-encoded as 188.
    assert_eq!(
        &pos[..4],
        &[255, 188, 0, 188],
        "right full, top half, alpha the brightness"
    );
    assert_eq!(
        &neg[..4],
        &[255, 0, 0, 0],
        "brighter than unlit clamps to 1; no glow"
    );
    assert_eq!(&pos[4..], &[0, 0, 0, 0], "black is transparent");
    assert_eq!(&neg[4..], &[0, 0, 0, 0]);
}

// spec: SFX-135
#[test]
fn a_six_way_bake_of_a_ball_is_bright_on_each_maps_side() {
    if !gpu() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    use bevy_simple_effects::simple_effects::{Burst, EffectDef, EmitterDef, Shape, glam::Vec4};
    let dir = std::env::temp_dir().join(format!("sfx-six-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // One big, still, white particle at the origin.
    let def = EffectDef::new("ball").emitter(
        EmitterDef::new("e")
            .shape(Shape::cone(0.0, 0.0))
            .rate(0.0)
            .burst(Burst {
                time: 0.0,
                count: 1,
                ..Default::default()
            })
            .capacity(4)
            .lifetime(100.0, 0.0)
            .speed(0.0, 0.0)
            .size(3.0)
            .color(Vec4::ONE),
    );
    let effect = dir.join("ball.effect.ron");
    std::fs::write(
        &effect,
        bevy_simple_effects::simple_effects::io::to_ron(&def).unwrap(),
    )
    .unwrap();
    let (pos_path, neg_path) = (dir.join("pos.png"), dir.join("neg.png"));
    let spec = BakeSpec::parse(&args(&format!(
        "{} {} --six-way {} --frames 1 --tile 64 --warmup 0.1",
        effect.display(),
        pos_path.display(),
        neg_path.display()
    )))
    .unwrap()
    .unwrap();
    assert_eq!(simple_effects_editor::bake::run(&spec).unwrap(), (64, 64));
    let read = |p: &std::path::Path| {
        bevy::image::Image::from_buffer(
            &std::fs::read(p).unwrap(),
            bevy::image::ImageType::Extension("png"),
            bevy::image::CompressedImageFormats::NONE,
            true,
            bevy::image::ImageSampler::Default,
            bevy_simple_effects::compat::RenderAssetUsages::default(),
        )
        .unwrap()
        .data
        .unwrap()
    };
    let (pos, neg) = (read(&pos_path), read(&neg_path));
    if let Some(shots) = std::env::var_os("SIMPLE_EFFECTS_SHOTS") {
        let shots = std::path::Path::new(&shots);
        std::fs::copy(&pos_path, shots.join("six_way_ball_pos.png")).unwrap();
        std::fs::copy(&neg_path, shots.join("six_way_ball_neg.png")).unwrap();
    }
    // A channel's sum over the left and the right half, the top and the bottom half.
    let sums = |img: &[u8], c: usize| {
        let (mut l, mut r, mut t, mut b) = (0u64, 0u64, 0u64, 0u64);
        for y in 0..64 {
            for x in 0..64 {
                let v = img[(y * 64 + x) * 4 + c] as u64;
                if x < 32 {
                    l += v
                } else {
                    r += v
                }
                if y < 32 { t += v } else { b += v }
            }
        }
        (l, r, t, b)
    };
    let (rl, rr, _, _) = sums(&pos, 0);
    let (_, _, tt, tb) = sums(&pos, 1);
    let (ll, lr, _, _) = sums(&neg, 0);
    let (_, _, bt, bb) = sums(&neg, 1);
    let (a, _, _, _) = sums(&pos, 3);
    eprintln!("right map {rl}/{rr}, top {tt}/{tb}, left {ll}/{lr}, bottom {bt}/{bb}, alpha {a}");
    assert!(rr > 2 * rl, "lit from the right: the right side");
    assert!(ll > 2 * lr, "lit from the left: the left side");
    assert!(tt > 2 * tb, "lit from the top: the upper side");
    assert!(bb > 2 * bt, "lit from below: the lower side");
    assert!(a > 0, "the ball has its alpha");
    assert_eq!(sums(&neg, 3), (0, 0, 0, 0), "no glow");
    std::fs::remove_dir_all(&dir).ok();
}

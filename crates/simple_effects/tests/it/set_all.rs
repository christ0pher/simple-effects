//! Sets in a batch (spec docs/spec.md SFX-348): `param::set_all` against `param::set_by` made
//! one at a time, reads and sets by walks that go only where the path is, and the bake and
//! `with_values` against the targets set one at a time, bit for bit, on every built-in effect.

use simple_effects::glam::{Affine3A, Quat, Vec3, Vec4};
use simple_effects::param::{self, ParamKind};
use simple_effects::quick::{self, bounds};
use simple_effects::{
    Burst, Control, ControlKind, ControlTarget, ControlValues, Curve, EffectDef, EffectInstance,
    EmitterDef, Field, Input, Inputs, LightDef, Prop, Shape, Vary, io,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const STEP: f32 = 1.0 / 60.0;

/// The presets' effect files.
fn presets() -> Vec<EffectDef> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../bevy_simple_effects/assets/effects");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".effect.ron"))
        .collect();
    files.sort();
    files
        .iter()
        .map(|p| {
            let text = std::fs::read_to_string(p).unwrap();
            io::from_ron(&text).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
        })
        .collect()
}

/// A set: its path and what it makes of the current value.
type Set = (String, Box<dyn Fn(f32) -> f32>);

fn all(def: &mut EffectDef, sets: &[Set]) {
    param::set_all(
        def,
        sets.iter()
            .map(|(p, f)| (p.as_str(), f.as_ref() as &dyn Fn(f32) -> f32)),
    );
}

fn one_at_a_time(def: &mut EffectDef, sets: &[Set]) {
    for (p, f) in sets {
        let _ = param::set_by(def, p, f.as_ref());
    }
}

fn to(path: &str, v: f32) -> Set {
    (path.to_string(), Box::new(move |_| v))
}

fn times(path: &str, k: f32) -> Set {
    (path.to_string(), Box::new(move |x| x * k))
}

/// What a run of an instance shows, as bits: each batch and the lights, after `steps` updates.
fn run_bits(def: EffectDef, steps: u32) -> Vec<Vec<u32>> {
    let mut fx = EffectInstance::new(Arc::new(def), 7);
    let inputs = Inputs {
        intensity: 0.8,
        ..Inputs::default()
    };
    for k in 0..steps {
        let t = k as f32 * STEP;
        let at = Affine3A::from_rotation_translation(
            Quat::from_rotation_y(0.5 * t),
            Vec3::new(t, 0.1 * t, -t),
        );
        fx.update(STEP, &inputs, at);
    }
    let mut out: Vec<Vec<u32>> = fx
        .batches()
        .iter()
        .map(|b| {
            let mut row = vec![b.count];
            row.extend(b.data.iter().map(|x| x.to_bits()));
            row
        })
        .collect();
    out.push(
        fx.lights()
            .iter()
            .flat_map(|l| [l.intensity.to_bits(), l.color.x.to_bits()])
            .collect(),
    );
    out
}

/// `sets` on `def` by `set_all` and one at a time: the same definition and the same particles.
fn same(def: &EffectDef, sets: &[Set], what: &str) {
    let (mut a, mut b) = (def.clone(), def.clone());
    all(&mut a, sets);
    one_at_a_time(&mut b, sets);
    assert!(a == b, "{what}: set_all differs from set_by in turn");
    assert_eq!(run_bits(a, 20), run_bits(b, 20), "{what}: particles");
}

/// The path with its emitter's name and its indices made general (`E.fields[i].strength`).
fn shape_of(def: &EffectDef, path: &str) -> String {
    let (head, rest) = path.split_once('.').unwrap_or((path, ""));
    let head = if def.emitters.iter().any(|e| e.name == head) {
        "E"
    } else {
        head
    };
    let mut out = String::new();
    let mut skipping = false;
    for ch in format!("{head}.{rest}").chars() {
        match ch {
            '[' => {
                skipping = true;
                out.push_str("[i]");
            }
            ']' => skipping = false,
            _ if skipping => {}
            _ => out.push(ch),
        }
    }
    out
}

/// Each kind of path the presets hold once (its first preset and its first place there): the
/// preset's index and the parameter.
fn each_kind_of_path(presets: &[EffectDef]) -> Vec<(usize, param::Param)> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for (i, def) in presets.iter().enumerate() {
        let mut here = BTreeSet::new();
        for p in param::params(def) {
            if here.insert(p.path.clone()) && seen.insert(shape_of(def, &p.path)) {
                out.push((i, p));
            }
        }
    }
    out
}

// spec: SFX-348
#[test]
fn a_read_finds_every_kind_of_path_with_the_value_listed_there() {
    let presets = presets();
    let paths = each_kind_of_path(&presets);
    assert!(paths.len() > 900, "{} kinds of path", paths.len());
    for (i, p) in &paths {
        let got = param::get(&presets[*i], &p.path);
        assert_eq!(
            got.map(f32::to_bits),
            Some(p.value.to_bits()),
            "{}: {}",
            presets[*i].name,
            p.path
        );
    }
}

fn each_kind_of_path_alone() {
    let presets = presets();
    for (i, p) in each_kind_of_path(&presets) {
        let def = &presets[i];
        // A float scaled; anything else moved by one (a toggle flipped, the next choice).
        let set = match p.kind {
            ParamKind::Float { .. } => times(&p.path, 1.25),
            _ => to(&p.path, p.value + 1.0),
        };
        let (mut a, mut b) = (def.clone(), def.clone());
        all(&mut a, std::slice::from_ref(&set));
        one_at_a_time(&mut b, std::slice::from_ref(&set));
        assert!(a == b, "{}: {}", def.name, p.path);
    }
}

/// A small effect with what a set can trip on: curve keys, a colour modifier, bursts, a light
/// and an animation.
fn small() -> EffectDef {
    EffectDef::new("small")
        .emitter(
            EmitterDef::new("core")
                .shape(Shape::sphere(0.5, false))
                .rate(30.0)
                .capacity(200)
                .lifetime(1.0, 0.2)
                .speed(2.0, 0.3)
                // A table too: a set rebuilds it only for the curve it sets.
                .size(Prop::curve(
                    Input::ParticleAgeNorm,
                    Curve::linear(&[(0.0, 0.2), (0.5, 0.4), (1.0, 0.05)]).with_bake(16),
                ))
                .color(Vec4::new(1.0, 0.6, 0.2, 1.0))
                .field(Field::Gravity(Vec3::new(0.0, -2.0, 0.0)))
                .burst(Burst {
                    time: 0.0,
                    count: 10,
                    ..Burst::default()
                })
                .animate(
                    "offset.y",
                    Prop::curve(Input::NodeAge, Curve::linear(&[(0.0, 0.0), (1.0, 1.0)])),
                ),
        )
        .emitter(
            EmitterDef::new("core2")
                .rate(10.0)
                .capacity(50)
                .lifetime(0.5, 0.0)
                .speed(1.0, 0.0),
        )
        .light(LightDef::default())
}

fn sets_that_depend_on_their_order() {
    let def = small();
    // A colour picked after its strength was set to 0 turns the strength to 1 (SFX-063); the
    // other way round it stays 0.
    same(
        &def,
        &[
            to("core.quick.color_strength", 0.0),
            to("core.quick.color.r", 0.3),
        ],
        "strength then colour",
    );
    same(
        &def,
        &[
            to("core.quick.color.r", 0.3),
            to("core.quick.color_strength", 0.0),
        ],
        "colour then strength",
    );
    // A key's time is held between its neighbours as they are when it is set.
    same(
        &def,
        &[
            to("core.size.keys[1].t", 0.9),
            to("core.size.keys[2].t", 0.6),
        ],
        "key times forward",
    );
    same(
        &def,
        &[
            to("core.size.keys[2].t", 0.6),
            to("core.size.keys[1].t", 0.9),
        ],
        "key times backward",
    );
    // The same number twice: the second from the first.
    same(
        &def,
        &[times("core.speed", 3.0), times("core.speed", 0.5)],
        "twice",
    );
    // Emitters whose names begin alike are told apart.
    same(
        &def,
        &[times("core2.speed", 3.0), times("core.speed", 0.5)],
        "names alike",
    );
}

fn refused_and_unknown_sets() {
    // Refused and unknown alone change nothing at all.
    let def = small();
    let mut a = def.clone();
    all(
        &mut a,
        &[
            to("core.size.keys[0].value", f32::NAN),
            to("core.size.keys[7].value", 1.0),
            to("core.quick.hue", 1e9),
        ],
    );
    assert!(a == def, "a refused or unknown set changed the definition");
    same(
        &def,
        &[
            to("core.speed", f32::NAN),
            to("core.quick.hue", 1e9),
            to("nowhere.speed", 2.0),
            to("core.bursts[5].count", 3.0),
            times("core.speed", 2.0),
            to("core.quick.hue", 30.0),
        ],
        "refusals",
    );
}

fn structural_sets() {
    let def = small().light_budget(2);
    same(
        &def,
        &[
            // The shape becomes a box; its extents exist only after.
            to("core.shape", 3.0),
            times("core.shape.half_extents.x", 2.0),
            // A second burst, then its count.
            to("core.bursts", 2.0),
            to("core.bursts[1].count", 4.0),
            // The size becomes one number, then that number is scaled.
            to("core.size.kind", 0.0),
            times("core.size", 3.0),
            // A whole number and a toggle between floats.
            to("core.capacity", 300.0),
            times("core.lifetime", 1.5),
            to("core.enabled", 0.0),
            times("core2.size", 2.0),
            // More lights than the budget of 2: refused, as set_by refuses it.
            to("lights[0].count", 3.0),
            times("core.speed", 2.0),
        ],
        "structural",
    );
    // The animation drives the offset's y; a shape without extents drops an animation of one.
    let animated = small();
    let mut on_extent = animated.clone();
    on_extent.emitters[0].shape = Shape::Box {
        half_extents: Vec3::ONE,
        surface: false,
        aim: Default::default(),
    };
    on_extent.emitters[0].animate[0].path = "shape.half_extents.x".into();
    same(
        &on_extent,
        &[
            times("core.speed", 2.0),
            to("core.shape", 1.0),
            times("core.size.keys[0].value", 2.0),
        ],
        "an animation's number taken away",
    );
}

fn definitions_that_need_the_checks() {
    // A dangling animation before one that is not: once a set was made, `animate[0]` names the
    // one left.
    let mut shifted = small();
    shifted.emitters[0].animate[0].path = "shape.half_extents.x".into();
    shifted.emitters[0].animate.push(simple_effects::Animate {
        path: "offset.y".into(),
        value: Prop::curve(Input::NodeAge, Curve::linear(&[(0.0, 0.0), (1.0, 1.0)])),
    });
    same(
        &shifted,
        &[
            times("core.speed", 2.0),
            to("core.animate[0].value.keys[1].value", 5.0),
        ],
        "an animation's index after the checks",
    );
    // An animation of a number the emitter does not have: the first set that is made drops it.
    let mut dangling = small();
    dangling.emitters[0].animate[0].path = "shape.half_extents.x".into();
    same(
        &dangling,
        &[times("core.speed", 2.0)],
        "a dangling animation",
    );
    same(
        &dangling,
        &[to("core.speed", f32::NAN)],
        "a dangling animation, the set refused",
    );
    // Over its light budget: set_by refuses every set.
    let mut over = small();
    over.lights[0].count = 6;
    over.light_budget = 2;
    assert!(over.lights_requested() > over.light_budget as usize);
    same(
        &over,
        &[
            times("core.speed", 2.0),
            to("lights[0].count", 1.0),
            times("core.size.keys[0].value", 2.0),
        ],
        "over the budget",
    );
}

/// A small generator of numbers for the random sets (no randomness reaches a particle).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as u32
    }

    fn below(&mut self, n: usize) -> usize {
        self.next() as usize % n.max(1)
    }
}

fn random_sets_on_every_preset() {
    let mut rng = Lcg(0x5e7_a11);
    for def in presets() {
        let params = param::params(&def);
        let sets: Vec<Set> = (0..10)
            .map(|_| {
                let p = &params[rng.below(params.len())];
                match (p.kind, rng.below(4)) {
                    (ParamKind::Float { .. }, 0) => to(&p.path, -p.value),
                    (ParamKind::Float { .. }, _) => {
                        times(&p.path, 0.5 + rng.below(8) as f32 * 0.25)
                    }
                    _ => to(&p.path, (p.value + 1.0 + rng.below(2) as f32) % 3.0),
                }
            })
            .collect();
        let (mut a, mut b) = (def.clone(), def.clone());
        all(&mut a, &sets);
        one_at_a_time(&mut b, &sets);
        assert!(a == b, "{}", def.name);
    }
}

/// The bake as it was made before SFX-348: each target of each control off its default set by
/// `set_by` in turn, then the modifiers folded (the bake of the definition without controls).
fn bake_one_at_a_time(def: &EffectDef) -> quick::Baked {
    let mut out = def.clone();
    let controls = std::mem::take(&mut out.controls);
    for c in controls.iter().filter(|c| !c.at_default()) {
        for t in &c.targets {
            match c.kind {
                ControlKind::Slider { value, .. } => {
                    let _ = param::set_by(&mut out, &t.path, &|x| t.map(x, value));
                }
                ControlKind::Color { value, .. } => {
                    for (i, comp) in ["r", "g", "b"].iter().enumerate() {
                        let v = t.scale * value[i] + t.offset;
                        let _ = param::set(&mut out, &format!("{}.{comp}", t.path), v);
                    }
                    let _ = param::set(&mut out, &format!("{}_strength", t.path), 1.0);
                }
            }
        }
    }
    quick::bake(&out)
}

/// `with_values` as it was made before SFX-348: each turned modifier's hue and saturation read
/// by `get` and set by `set`, one at a time.
fn with_values_one_at_a_time(def: &EffectDef, values: &ControlValues) -> Option<EffectDef> {
    // The sliders and colours as `with_values` sets them (no turn).
    let mut plain = values.clone();
    let turns: Vec<(String, quick::Turn)> =
        values.turns().map(|(n, t)| (n.to_string(), t)).collect();
    for (name, _) in &turns {
        plain.set_turn(
            name.clone(),
            quick::Turn {
                hue: 0.0,
                saturation: 1.0,
            },
        );
    }
    let mut out = quick::with_values(def, &plain);
    for (name, turn) in turns {
        let Some(c) = def
            .controls
            .iter()
            .find(|c| c.name == name && matches!(c.kind, ControlKind::Color { .. }))
        else {
            continue;
        };
        if turn.is_none() || !(turn.hue.is_finite() && turn.saturation.is_finite()) {
            continue;
        }
        let d = out.get_or_insert_with(|| def.clone());
        let mut done: Vec<&str> = Vec::new();
        for at in c
            .targets
            .iter()
            .filter_map(|t| t.path.strip_suffix(".color"))
        {
            if done.contains(&at) {
                continue;
            }
            done.push(at);
            let (hue, sat) = (format!("{at}.hue"), format!("{at}.saturation"));
            if let (Some(h), Some(s)) = (param::get(d, &hue), param::get(d, &sat)) {
                let clamp = |x: f32, (lo, hi): (f32, f32)| x.clamp(lo, hi);
                let _ = param::set(d, &hue, clamp(h + turn.hue, bounds::HUE));
                let _ = param::set(d, &sat, clamp(s * turn.saturation, bounds::SATURATION));
            }
        }
    }
    out
}

fn every_presets_bake() {
    let mut checked = 0;
    for def in presets().into_iter().filter(|d| !d.controls.is_empty()) {
        // Two variants' values, and every slider at its top with every colour turned.
        let mut values: Vec<ControlValues> = [1u64, 2]
            .iter()
            .map(|&seed| quick::varied(&def, seed, &ControlValues::default()))
            .collect();
        let mut top = ControlValues::default();
        for c in &def.controls {
            match c.kind {
                ControlKind::Slider { max, .. } => {
                    top.set(c.name.clone(), simple_effects::ControlValue::Slider(max))
                }
                ControlKind::Color { .. } => {
                    top.set(
                        c.name.clone(),
                        simple_effects::ControlValue::Color(Vec3::new(0.2, 0.9, 0.4)),
                    );
                    top.set_turn(
                        c.name.clone(),
                        quick::Turn {
                            hue: 25.0,
                            saturation: 0.7,
                        },
                    );
                }
            }
        }
        values.push(top);
        for v in &values {
            let a = quick::with_values(&def, v);
            let b = with_values_one_at_a_time(&def, v);
            assert!(a == b, "{}: with_values", def.name);
            let valued = a.unwrap_or_else(|| def.clone());
            let (fast, slow) = (quick::bake(&valued), bake_one_at_a_time(&valued));
            assert!(fast == slow, "{}: bake", def.name);
            checked += 1;
        }
    }
    assert!(checked > 150, "{checked}");
}

fn an_instance_with_values() {
    // The particles too, for a few presets with many targets and colour spreads.
    let def = EffectDef::new("varied")
        .emitter(
            EmitterDef::new("sparks")
                .rate(60.0)
                .capacity(300)
                .lifetime(0.8, 0.3)
                .speed(3.0, 0.4)
                .size(Prop::curve(
                    Input::ParticleAgeNorm,
                    Curve::linear(&[(0.0, 0.2), (1.0, 0.05)]),
                ))
                .color(Vec4::new(2.0, 1.0, 0.3, 1.0)),
        )
        .light(LightDef::default())
        .control(
            Control::slider("size", "Size", (0.25, 4.0), 1.0)
                .target(ControlTarget::multiply("sparks.size"))
                .target(ControlTarget::multiply("sparks.speed"))
                .target(ControlTarget::multiply("lights[0].range"))
                .vary(Vary::amount(0.5)),
        )
        .control(
            Control::color("color", "Colour", Vec3::new(1.0, 0.5, 0.1))
                .target(ControlTarget::set("sparks.quick.color"))
                .target(ControlTarget::set("effect.quick.color"))
                // Not a modifier: its hue and saturation are read first (here there are none).
                .target(ControlTarget::set("sparks.color"))
                .vary(Vary::color(20.0, 0.3)),
        );
    for seed in 0..6u64 {
        let values = quick::varied(&def, seed, &ControlValues::default().slider("size", 1.7));
        let valued = with_values_one_at_a_time(&def, &values).unwrap();
        let slow = bake_one_at_a_time(&valued).def;
        let def = Arc::new(def.clone());
        let (fast, _) = quick::running(&def, &values);
        assert!(*fast == slow, "seed {seed}");
        assert_eq!(
            run_bits((*fast).clone(), 30),
            run_bits(slow, 30),
            "seed {seed}"
        );
    }
}

// spec: SFX-348
#[test]
fn set_all_is_set_by_in_turn() {
    // Each kind of path the presets hold, set alone; ten random sets on each preset.
    each_kind_of_path_alone();
    random_sets_on_every_preset();
    // Where they could differ: the order of sets that depend on each other (a colour and its
    // strength, key times, one number twice, names alike); refused and unknown sets;
    // structural sets made by set_by and the paths they make; the checks after a set where a
    // definition needs them.
    sets_that_depend_on_their_order();
    refused_and_unknown_sets();
    structural_sets();
    definitions_that_need_the_checks();
}

// spec: SFX-348
#[test]
fn a_bake_is_its_targets_set_one_at_a_time() {
    // Every preset with two variants' values and with every slider at its top and every
    // colour turned (the definition); an instance's particles for a varied effect.
    every_presets_bake();
    an_instance_with_values();
}

//! Every field's wiring, end to end (spec simple_effects.md SFX-100): each parameter of every
//! shipped preset (the `ctl params` list), and of every kind a structural choice switches to,
//! set through the action the Effect window sends, reaches the running instance at that path and
//! nowhere else, changes the particles, the lights or the draws' materials, and undo restores
//! it; each View setting changes the Bevy component or resource it names; each Simple-tab
//! control moves its targets by its documented mapping.

use crate::harness::per_preset;
use bevy::prelude::*;
use bevy_simple_effects::effects::BUILTINS;
use bevy_simple_effects::simple_effects::glam::{Affine3A, Quat, Vec3};
use bevy_simple_effects::simple_effects::param::{self, Param, ParamKind};
use bevy_simple_effects::simple_effects::{EffectDef, EffectInstance, Inputs, MAX_PARAMS};
use bevy_simple_effects::{
    EffectRegistry, EffectState, EmitterDraw, ParticleParams, RemakeMaterial, SimpleEffectsPlugin,
};
use simple_effects_editor::config::EditorConfig;
use simple_effects_editor::scene::EffectCopy;
use simple_effects_editor::{Actions, EditorAction as A, EditorPlugin, Model, model};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

pub fn editor_app(effect: &str) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        bevy::input::InputPlugin,
        SimpleEffectsPlugin::headless(),
    ));
    app.add_plugins(EditorPlugin::headless(EditorConfig {
        effect: Some(effect.into()),
        ..EditorConfig::default()
    }));
    app.update();
    app.update();
    app
}

pub fn send(app: &mut App, action: A) {
    app.world_mut().resource_mut::<Actions>().send(action);
    app.update();
    app.update();
}

/// Copy 0's instance: the definition as given and as it runs.
pub fn running(app: &mut App) -> (Arc<EffectDef>, Arc<EffectDef>) {
    let mut q = app.world_mut().query::<(&EffectCopy, &EffectState)>();
    let (_, s) = q
        .iter(app.world())
        .find(|(c, _)| c.0 == 0)
        .expect("copy 0 runs");
    (s.0.def().clone(), s.0.running().clone())
}

/// The values a parameter is tried with, in order: the first a pure `param::set` takes and
/// that changes the value is the one the test sends.
fn candidates(p: &Param) -> Vec<f32> {
    let v = p.value;
    match p.kind {
        ParamKind::Float { min, max } => {
            let span = (max - min).abs().max(1e-3);
            // An unset optional time (`0`) first set short, so it acts within the run.
            let first = (v == min).then_some(min + span * 0.1);
            first
                .into_iter()
                .chain([
                    v + (max - v) * 0.5,
                    v - (v - min) * 0.5,
                    v + span * 0.25,
                    v - span * 0.25,
                    v * 0.5,
                    v * 2.0 + 0.1,
                ])
                .collect()
        }
        ParamKind::Int { min, max, .. } => {
            vec![v + 1.0, v - 1.0, min as f32, max as f32]
        }
        ParamKind::Toggle => vec![1.0 - v],
        ParamKind::Choice(names) => (0..names.len())
            .map(|i| i as f32)
            .filter(|i| *i != v)
            .collect(),
    }
}

/// The value the test sets `p` to, and the definition a pure `param::set` makes; none when no
/// value is valid and different.
fn pick(def: &EffectDef, p: &Param) -> Option<(f32, EffectDef)> {
    for c in candidates(p) {
        let mut d = def.clone();
        if param::set(&mut d, &p.path, c).is_ok()
            && param::get(&d, &p.path).is_some_and(|x| x.to_bits() != p.value.to_bits())
        {
            return Some((c, d));
        }
    }
    None
}

/// The paths a structural parameter may change besides itself: its property, list or kind's
/// subtree.
fn subtree(path: &str) -> String {
    if path == "effect.lights" {
        return "lights".into();
    }
    path.strip_suffix(".kind")
        .or_else(|| path.strip_suffix(".tangents"))
        .unwrap_or(path)
        .to_string()
}

fn under(path: &str, stem: &str) -> bool {
    path == stem || path.starts_with(&format!("{stem}.")) || path.starts_with(&format!("{stem}["))
}

/// The parameters as path → value bits.
fn values(def: &EffectDef) -> BTreeMap<String, u32> {
    param::params(def)
        .into_iter()
        .map(|p| (p.path, p.value.to_bits()))
        .collect()
}

/// A run's observable output: per frame a digest of every batch's data, every light sample and
/// every pool's spins, under moving inputs and a moving emitter.
/// `long`: ten seconds with the LOD moving too, else three at full LOD.
pub fn observe(def: &Arc<EffectDef>, seed: u64, long: bool) -> Vec<u64> {
    let mut fx = EffectInstance::new(def.clone(), seed);
    // SFX-235: four target points away from the effect, so a vector made to follow one moves.
    fx.set_targets([
        Some(Vec3::new(1.5, 2.0, -1.0)),
        Some(Vec3::new(-2.0, 0.5, 3.0)),
        Some(Vec3::new(0.5, -1.5, 2.5)),
        Some(Vec3::new(-3.0, 1.0, -2.0)),
    ]);
    let frames = if long { 600 } else { 180 };
    let mut out = Vec::with_capacity(frames as usize);
    for f in 0..frames {
        let t = f as f32 / 60.0;
        let mut params = [0.0; MAX_PARAMS];
        for (k, p) in params.iter_mut().enumerate() {
            *p = 0.5 + 0.5 * (t * (1.3 + k as f32 * 0.7)).sin();
        }
        let inputs = Inputs {
            intensity: 0.5 + 0.5 * (t * 2.1).sin(),
            lod: if long {
                0.8 + 0.2 * (t * 1.7).cos()
            } else {
                1.0
            },
            params,
        };
        let a = t * 0.9;
        let at = Affine3A::from_rotation_translation(
            Quat::from_rotation_y(a),
            Vec3::new(5.0 * a.cos(), 0.3 * t, 5.0 * a.sin()),
        );
        fx.update(1.0 / 60.0, &inputs, at);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for b in fx.batches() {
            b.count.hash(&mut h);
            for x in &b.data {
                x.to_bits().hash(&mut h);
            }
        }
        for l in fx.lights() {
            format!("{l:?}").hash(&mut h);
        }
        for e in 0..def.emitters.len() {
            for s in &fx.pool(e).spin {
                s.to_bits().hash(&mut h);
            }
        }
        out.push(h.finish());
    }
    out
}

/// What a set did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Seen {
    /// The particles, lights or spins differ from the baseline within three seconds.
    Simulation,
    /// They differ within ten seconds with the LOD moving.
    LongRun,
    /// A draw's material is made again (its look's numbers, blending or facing).
    Material,
    /// The draws are made again, with the running definition's capacities and looks.
    Draws,
    /// Neither: the reason it changes nothing (checked on the definition).
    Inert(&'static str),
    /// A parameter a structural choice brings: its path, the editor, the registry, the instance
    /// and undo checked, its run not compared.
    Wired,
}

/// A definition the parameters are tried on, with its baseline runs.
struct Base {
    def: EffectDef,
    short: std::cell::OnceCell<Vec<u64>>,
    long: std::cell::OnceCell<Vec<u64>>,
}

impl Base {
    fn new(def: EffectDef) -> Self {
        Base {
            def,
            short: Default::default(),
            long: Default::default(),
        }
    }

    fn short(&self) -> &[u64] {
        self.short
            .get_or_init(|| observe(&Arc::new(self.def.clone()), 7, false))
    }

    fn long(&self) -> &[u64] {
        self.long
            .get_or_init(|| observe(&Arc::new(self.def.clone()), 7, true))
    }
}

fn get(def: &EffectDef, path: &str) -> Option<f32> {
    param::get(def, path)
}

/// The index of `input` in `param::INPUTS`.
fn input(name: &str) -> f32 {
    param::INPUTS.iter().position(|n| *n == name).unwrap() as f32
}

/// The live range an input takes in the runs.
fn live_range(input: f32) -> (f32, f32) {
    match param::INPUTS[input as usize] {
        "lod" => (0.6, 1.0),
        "node_age" => (0.0, 10.0),
        _ => (0.0, 1.0),
    }
}

/// The curve at `base` (a `….curves[j]` inner curve or a property's curve) and its input.
fn curve_input(def: &EffectDef, base: &str) -> f32 {
    if let Some((prop, _)) = base.rsplit_once(".curves[") {
        return get(def, &format!("{prop}.inner")).unwrap_or(input("particle_age"));
    }
    // A field's falloff is read over the distance ratio, 0..1 as a particle's age is.
    get(def, &format!("{base}.input")).unwrap_or(input("particle_age"))
}

/// The key index of `….keys[i].…`.
fn key_of(path: &str) -> Option<(String, usize)> {
    let (base, rest) = path.rsplit_once(".keys[")?;
    let i = rest.split(']').next()?.parse().ok()?;
    Some((base.to_string(), i))
}

/// The emitter a path belongs to.
fn emitter_of<'a>(def: &'a EffectDef, path: &str) -> Option<(usize, &'a str)> {
    let name = path.split('.').next()?;
    def.emitters
        .iter()
        .position(|e| e.name == name)
        .map(|i| (i, def.emitters[i].name.as_str()))
}

fn reads_speed(def: &EffectDef, emitter: &str) -> bool {
    let speed = input("speed");
    param::params(def).iter().any(|q| {
        q.path.starts_with(&format!("{emitter}."))
            && [".input", ".inner", ".outer"]
                .iter()
                .any(|s| q.path.ends_with(s))
            && q.value == speed
    })
}

/// Why setting `p` of `def` (to make `new`) changes nothing a run shows, when that follows from
/// the definition: each a documented rule, checked on the definition, so the same set in
/// another definition, where it acts, fails the test.
fn inert(def: &EffectDef, new: &EffectDef, p: &Param) -> Option<&'static str> {
    use bevy_simple_effects::simple_effects::{LightSpread, light};
    let path = p.path.as_str();
    let layer = path
        .strip_prefix("lights[")
        .and_then(|r| r.split(']').next())
        .and_then(|i| i.parse::<usize>().ok());
    let is_const_zero =
        |path: &str| get(def, &format!("{path}.kind")) == Some(0.0) && get(def, path) == Some(0.0);
    // SFX-273: the variants pick among the controls' spreads.
    if path == "effect.variants" && !bevy_simple_effects::simple_effects::quick::varies(new) {
        return Some("the variants pick among the controls' spreads; no control has one (SFX-273)");
    }
    // SFX-279: a viewing hint; the editor's node moves (SFX-280), no particle does.
    if path == "effect.preview_height" {
        return Some("a preview's height above the floor; no particle reads it (SFX-279)");
    }
    // SFX-327: which version of its family the effect is; the app picks by it, no particle
    // reads it.
    if path == "effect.style" {
        return Some("which version of its family; no particle reads it (SFX-327)");
    }
    if path.ends_with(".obstacles") || path.contains(".obstacles.") {
        return Some(
            "particles react to obstacles only while one is near; these runs have none (SFX-215)",
        );
    }
    if path.ends_with(".bodies") || path.contains(".bodies.") {
        return Some(
            "particles are bodies only with Avian's physics in the app; these runs have none (SFX-220)",
        );
    }
    if path.ends_with(".tangents") && p.value == 0.0 {
        return Some("explicit tangents start as the automatic ones they replace (SFX-050)");
    }
    if path.ends_with(".kind") && p.value == 0.0 && param::get(new, path) == Some(1.0) {
        return Some("a constant made a curve keeps its value: two equal keys (SFX-023)");
    }
    if let Some(base) = path
        .strip_suffix(".interp")
        .and_then(key_of)
        .filter(|(base, i)| get(def, &format!("{base}.keys")) == Some(*i as f32 + 1.0))
    {
        let _ = base;
        return Some("the last key's interpolation starts no segment");
    }
    if let Some((base, i)) = path.strip_suffix(".interp").and_then(key_of) {
        let at = |k: usize| {
            param::params(def)
                .into_iter()
                .filter(|q| q.path.starts_with(&format!("{base}.keys[{k}].value")))
                .map(|q| q.value.to_bits())
                .collect::<Vec<_>>()
        };
        if at(i) == at(i + 1) {
            return Some("a flat segment reads the same in any interpolation");
        }
    }
    if path.ends_with(".shape.sampling")
        && let Some((i, _)) = emitter_of(def, path)
        && let bevy_simple_effects::simple_effects::Shape::Cone {
            half_angle,
            radius,
            inner_angle,
            min_distance,
            max_distance,
            ..
        } = def.emitters[i].shape
        && half_angle == inner_angle
        && radius == 0.0
        && min_distance == max_distance
    {
        return Some("a cone of no angle, radius or depth has nothing to sample (SFX-087)");
    }
    if let Some(base) = path
        .strip_suffix(".before")
        .or_else(|| path.strip_suffix(".after"))
    {
        let n = get(def, &format!("{base}.keys"))? as usize;
        let t0 = get(def, &format!("{base}.keys[0].t"))?;
        let t1 = get(def, &format!("{base}.keys[{}].t", n - 1))?;
        let (lo, hi) = live_range(curve_input(def, base));
        if t0 <= lo && t1 >= hi {
            return Some("a loop mode acts outside the keys' span, which covers the input");
        }
    }
    if let Some(base) = path
        .strip_suffix(".outer_before")
        .or_else(|| path.strip_suffix(".outer_after"))
    {
        let n = get(def, &format!("{base}.curves"))? as usize;
        let k0 = get(def, &format!("{base}.curves[0].at"))?;
        let kl = get(def, &format!("{base}.curves[{}].at", n - 1))?;
        let (lo, hi) = live_range(get(def, &format!("{base}.outer"))?);
        if k0 <= lo && kl >= hi {
            return Some(
                "an outer loop acts outside the outer keys, which cover the outer input (SFX-159)",
            );
        }
    }
    // SFX-189: events are reported out of the effect; they never change its particles.
    if path.contains(".events.") {
        return Some("an emitter's events are reported, never change its particles (SFX-189)");
    }
    // SFX-191: spawn rules ask the adapter for effects; they never change this one's particles.
    if path.contains(".spawn_effects") {
        return Some(
            "spawn rules ask for other effects, never change this one's particles (SFX-191)",
        );
    }
    // SFX-168: the field frame turns gravity and wind only, and not in a local emitter.
    if let Some(name) = path.strip_suffix(".field_space")
        && let Some(e) = new.emitters.iter().find(|e| e.name == name)
        && (e.space == bevy_simple_effects::simple_effects::Space::Local
            || !e.fields.iter().any(|f| match f {
                bevy_simple_effects::simple_effects::Field::Gravity(g) => *g != Vec3::ZERO,
                bevy_simple_effects::simple_effects::Field::Air { wind, .. } => *wind != Vec3::ZERO,
                _ => false,
            }))
    {
        return Some(
            "the field frame turns gravity and wind; the emitter has none that is not zero \
             (SFX-168)",
        );
    }
    // SFX-180: closed motion moves stepped when a field keeps it so, and is a step's own
    // straight line without gravity, drag or air.
    if let Some(name) = path.strip_suffix(".motion")
        && let Some(e) = new.emitters.iter().find(|e| e.name == name)
    {
        use bevy_simple_effects::simple_effects::closed;
        if !closed::unsupported(e).is_empty() {
            return Some("a field keeps the emitter stepped (SFX-180)");
        }
        let pull = closed::Pull::of(e);
        if pull.k == 0.0 && pull.gravity == Vec3::ZERO && pull.wind == Vec3::ZERO {
            return Some(
                "without gravity, drag or air the exact flow is a step's straight line (SFX-180)",
            );
        }
    }
    // SFX-167: a point's particles without speed have nothing to turn.
    if path.contains(".orientation.")
        && let Some((i, _)) = emitter_of(new, path)
        && matches!(
            new.emitters[i].shape,
            bevy_simple_effects::simple_effects::Shape::Point
        )
        && new.emitters[i].speed == bevy_simple_effects::simple_effects::Prop::Const(0.0)
    {
        return Some("an orientation turns a point of no speed into itself (SFX-167)");
    }
    // SFX-165: a new animation drives its number at the number's own value.
    if let Some(name) = path.strip_suffix(".animate")
        && let Some(e) = new.emitters.iter().find(|e| e.name == name)
        && let Some(a) = e.animate.last()
        && let bevy_simple_effects::simple_effects::Prop::Const(v) = a.value
        && param::get(new, &format!("{name}.{}", a.path)) == Some(v)
    {
        return Some("a new animation drives its number at the number's value (SFX-165)");
    }
    // SFX-163, SFX-164: switched on, the LOD curve and the live cap start as the identity.
    if let Some(name) = path.strip_suffix(".lod_scale")
        && let Some(e) = new.emitters.iter().find(|e| e.name == name)
        && e.lod_scale
            == Some(bevy_simple_effects::simple_effects::Prop::curve(
                bevy_simple_effects::simple_effects::Input::Lod,
                bevy_simple_effects::simple_effects::Curve::from_points(
                    bevy_simple_effects::simple_effects::Interp::Linear,
                    &[(0.0, 0.0), (1.0, 1.0)],
                ),
            ))
    {
        return Some("a LOD curve switched on is the LOD itself over 0..1 (SFX-163)");
    }
    if let Some(name) = path.strip_suffix(".max_live")
        && let Some(e) = new.emitters.iter().find(|e| e.name == name)
        && e.max_live
            == Some(bevy_simple_effects::simple_effects::Prop::Const(
                e.capacity as f32,
            ))
    {
        return Some("a live cap switched on starts at the capacity (SFX-164)");
    }
    // SFX-323: an emitter with a shade stack draws with the stack, not its look; the stack's
    // ramp is sampled from its curve (16 samples a row), never from a baked table.
    if let Some(name) = path.strip_suffix(".look")
        && [def, new].iter().all(|d| {
            d.emitters
                .iter()
                .any(|e| e.name == name && e.appearance.shade.is_some())
        })
    {
        return Some("a shade stack draws the emitter instead of its look (SFX-323)");
    }
    if path.ends_with(".shade.ramp.bake") {
        return Some("a stack's ramp is sampled from its curve, not from a table (SFX-323)");
    }
    if path.ends_with(".rate.bake") || path.ends_with(".per_distance.bake") {
        return Some("a table's error on an emission rate rounds to the same counts (SFX-055)");
    }
    if path.ends_with(".keys") && param::get(new, path) > Some(p.value) {
        return Some("a key added on the curve keeps its values (SFX-023)");
    }
    if path.ends_with(".simulation") {
        let (i, _) = emitter_of(def, path)?;
        use bevy_simple_effects::simple_effects::gpu;
        if !gpu::unsupported(def, i).is_empty() && !gpu::unsupported(new, i).is_empty() {
            return Some("the emitter cannot run on the GPU, so it stays on the CPU (SFX-146)");
        }
    }
    if path.ends_with(".speed_range.min") || path.ends_with(".speed_range.max") {
        let (_, e) = emitter_of(def, path)?;
        if !reads_speed(def, e) {
            return Some("speed_range scales the `speed` input; no property reads it (SFX-095)");
        }
    }
    if path.ends_with(".quick.length_lifetime")
        && get(def, &path.replace("length_lifetime", "length")) == Some(1.0)
        && get(def, "effect.quick.length") == Some(1.0)
    {
        return Some("length_lifetime shares out `length`, which is 1 (SFX-064)");
    }
    if path.ends_with(".repeat_jitter")
        && get(def, &path.replace("repeat_jitter", "repeat")) == Some(0.0)
    {
        return Some("a repeat jitter moves repeats; the burst fires once (SFX-115)");
    }
    if path == "effect.quick.light" && def.lights.is_empty() {
        return Some("the light factor scales light layers; the effect has none (SFX-062)");
    }
    if path.ends_with(".quick.light")
        && let Some((i, _)) = emitter_of(def, path)
        && !def.lights.iter().any(|l| l.spread.emitter() == Some(i))
    {
        return Some("an emitter's light factor scales the layers following it; none does");
    }
    if path == "effect.light_budget"
        && def.light_budget as usize >= def.lights_requested()
        && new.light_budget >= def.light_budget
    {
        return Some("a budget above the lights asked for cuts none (SFX-044)");
    }
    if let Some(l) = layer {
        let (a, b) = (&def.lights[l], &new.lights[l]);
        if path.ends_with(".count") && a.light_count(&def.emitters) == b.light_count(&new.emitters)
        {
            return Some("a cone or sphere emitter light is one light whatever the count");
        }
        if path.contains(".offset.")
            && matches!(
                a.spread,
                LightSpread::Particles { .. }
                    | LightSpread::Bins { .. }
                    | LightSpread::PerParticle { .. }
            )
        {
            return Some("particle-borne lights stand on their particles, not at the offset");
        }
        if path.ends_with(".spread.shape")
            && let (
                LightSpread::Emitter {
                    emitter, shape: s0, ..
                },
                LightSpread::Emitter { shape: s1, .. },
            ) = (&a.spread, &b.spread)
            && light::resolve_shape(*s0, def.emitters.get(*emitter))
                == light::resolve_shape(*s1, def.emitters.get(*emitter))
        {
            return Some("`auto` resolves to the shape it replaced (SFX-041)");
        }
        if path.ends_with(".spread")
            && matches!(a.spread, LightSpread::Point)
            && matches!(b.spread, LightSpread::Axis { .. })
            && a.light_count(&def.emitters) == 1
        {
            return Some("one light along an axis stands at the offset, as a point's");
        }
    }
    if let Some((i, e)) = emitter_of(def, path) {
        let rest = &path[e.len() + 1..];
        if rest == "fields" && new.emitters[i].fields.len() > def.emitters[i].fields.len() {
            return Some("a new field is a zero gravity");
        }
        if rest == "capacity" && new.emitters[i].capacity > def.emitters[i].capacity {
            return Some("room the emitter never fills");
        }
        if rest.starts_with("palette.")
            && rest != "palette.amount"
            && def.emitters[i].palette.amount == 0.0
        {
            return Some("a palette's colours act once it has an amount (SFX-120)");
        }
        if rest.starts_with("trigger") && def.emitters.len() < 2 {
            return Some("a child emitter needs another emitter as its parent (SFX-141)");
        }
        if rest.starts_with("blackbody.")
            && rest != "blackbody.amount"
            && def.emitters[i].blackbody.amount == 0.0
        {
            return Some("a blackbody's temperature acts once it has an amount (SFX-121)");
        }
        if rest.starts_with("wave.")
            && !matches!(rest, "wave.depth" | "wave.peak")
            && def.emitters[i].wave.is_off()
        {
            return Some("a wave's shape acts once it has a depth or a peak (SFX-117)");
        }
        if rest == "response_jitter"
            && !def.emitters[i]
                .fields
                .iter()
                .any(bevy_simple_effects::simple_effects::field::responds)
        {
            return Some("a response scales the pushing fields; the emitter has none (SFX-116)");
        }
        if rest == "speed_jitter" && is_const_zero(&format!("{e}.speed")) {
            return Some("the jitter scales a speed of 0");
        }
        if rest == "quick.length"
            && is_const_zero(&format!("{e}.speed"))
            && get(def, &format!("{e}.quick.length_lifetime")) == Some(0.0)
        {
            return Some("length goes to a speed of 0 (length_lifetime 0)");
        }
    }
    None
}

/// The draw entities and whether one is marked for a new material.
fn draws(app: &mut App) -> (Vec<Entity>, bool) {
    let mut q = app
        .world_mut()
        .query::<(Entity, &EmitterDraw, Has<RemakeMaterial>)>();
    let mut v: Vec<(Entity, bool)> = q.iter(app.world()).map(|(e, _, m)| (e, m)).collect();
    v.sort();
    (
        v.iter().map(|(e, _)| *e).collect(),
        v.iter().any(|(_, m)| *m),
    )
}

/// One parameter through the editor: the action the Effect window sends, the running instance
/// at that path and nowhere else, what it changes, then undo.
/// With `enforce`, a set that changes nothing needs a documented reason; without (the kinds a
/// structural choice brings, at their defaults), it is only counted.
fn check_param(
    app: &mut App,
    base: &Base,
    p: &Param,
    enforce: bool,
    failures: &mut Vec<String>,
) -> Option<Seen> {
    let def = &base.def;
    let (value, want) = pick(def, p)?;
    let (before_draws, _) = draws(app);
    for e in &before_draws {
        app.world_mut().entity_mut(*e).remove::<RemakeMaterial>();
    }
    send(
        app,
        A::SetParam {
            path: p.path.clone(),
            value,
        },
    );
    let name = &def.name;
    let (authored, _) = running(app);
    let fail = |f: &mut Vec<String>, why: String| f.push(format!("{name}: {}: {why}", p.path));
    if *authored != want {
        let (have, wanted) = (values(&authored), values(&want));
        let diff: Vec<&String> = wanted
            .iter()
            .filter(|(k, v)| have.get(*k) != Some(v))
            .map(|(k, _)| k)
            .chain(have.keys().filter(|k| !wanted.contains_key(*k)))
            .collect();
        fail(
            failures,
            format!("the running definition is not the one set (differs at {diff:?})"),
        );
    }
    // At that path and nowhere else (a structural one: within its subtree; a modifier colour
    // turns its zero strength on, SFX-063).
    let (before, after) = (values(def), values(&authored));
    let stem = subtree(&p.path);
    let coupled = p
        .path
        .rsplit_once(".quick.color.")
        .map(|(at, _)| format!("{at}.quick.color_strength"));
    let changed: Vec<&String> = after
        .iter()
        .filter(|(k, v)| before.get(*k) != Some(v))
        .map(|(k, _)| k)
        .chain(before.keys().filter(|k| !after.contains_key(*k)))
        .filter(|k| **k != p.path && !(p.structural && under(k, &stem)))
        .filter(|k| Some(*k) != coupled.as_ref())
        .collect();
    if !changed.is_empty() {
        fail(failures, format!("also changed {changed:?}"));
    }
    if param::get(&authored, &p.path).map(f32::to_bits) == Some(p.value.to_bits()) {
        fail(failures, "the value did not change".into());
    }
    if app.world().resource::<Model>().0.working != *authored {
        fail(failures, "the editor shows another definition".into());
    }
    if app
        .world()
        .resource::<EffectRegistry>()
        .get(name)
        .map(|d| **d != *authored)
        != Some(false)
    {
        fail(failures, "the registry holds another definition".into());
    }
    // What it changes: the run of the instance's definition (as given: the burst density lives
    // beside the baked one), else the draws' materials, else a documented reason.
    let (after_draws, remade) = draws(app);
    if after_draws != before_draws {
        // Made again: one per emitter, as the running definition has them.
        let mut q = app.world_mut().query::<&EmitterDraw>();
        let mut have: Vec<(usize, u32)> = q
            .iter(app.world())
            .map(|d| (d.emitter, d.capacity))
            .collect();
        have.sort();
        let want: Vec<(usize, u32)> = authored
            .emitters
            .iter()
            .enumerate()
            .map(|(i, e)| (i, e.capacity))
            .collect();
        if have != want {
            fail(failures, format!("draws {have:?}, the definition {want:?}"));
        }
    }
    let seen = if !enforce {
        // A kind at its defaults: its wiring is checked; what it changes is the preset
        // parameters' (`enforce`) to show.
        Seen::Wired
    } else if observe(&authored, 7, false) != base.short() {
        Seen::Simulation
    } else if remade {
        Seen::Material
    } else if after_draws != before_draws
        && (p.path.ends_with(".look")
            || p.path.ends_with(".capacity")
            // SFX-146: an emitter that moves between the CPU and the GPU is built anew.
            || p.path.ends_with(".simulation")
            // SFX-195: a mesh switched on or off, or another shape, builds the draws anew.
            || p.path.ends_with(".mesh")
            || p.path.ends_with(".mesh.shape")
            // SFX-324: a surface's numbers make its mesh anew.
            || p.path.contains(".mesh.surface.")
            // SFX-323: a shade stack switched on or off draws with another material.
            || p.path.ends_with(".shade"))
    {
        Seen::Draws
    } else if observe(&authored, 7, true) != base.long() {
        Seen::LongRun
    } else if let Some(why) = inert(def, &authored, p) {
        Seen::Inert(why)
    } else {
        if enforce {
            fail(failures, format!("set to {value}, it changes nothing"));
        }
        Seen::Inert("")
    };
    // A control remakes a material when it moves appearance values only.
    let appearance = |path: &str| {
        param::params(def)
            .iter()
            .any(|q| q.path == path && q.group == "appearance")
    };
    // SFX-273: a control's spread moves what the control moves.
    let control_of_looks = p.path.strip_prefix("control.").is_some_and(|rest| {
        let n = rest.split('.').next().unwrap_or(rest);
        def.controls
            .iter()
            .find(|c| c.name == n)
            .is_some_and(|c| c.targets.iter().all(|t| appearance(&t.path)))
    });
    if seen == Seen::Material && p.group != "appearance" && !control_of_looks {
        fail(
            failures,
            "only remakes a material, but is not an appearance".into(),
        );
    }
    // Undo restores the value, the editor's state and the running instance.
    send(app, A::Undo);
    let (authored, _) = running(app);
    if *authored != *def {
        fail(
            failures,
            "undo did not restore the running definition".into(),
        );
    }
    if app.world().resource::<Model>().0.working != *def {
        fail(
            failures,
            "undo did not restore the editor's definition".into(),
        );
    }
    Some(seen)
}

/// The path with its emitter's name as `E` (one pattern per emitter field).
fn pattern(def: &EffectDef, path: &str) -> String {
    match emitter_of(def, path) {
        Some((_, e)) => format!("E{}", &path[e.len()..]),
        None => path.to_string(),
    }
}

/// The tally of a walk.
#[derive(Default)]
struct Tally {
    tested: usize,
    seen: BTreeMap<String, usize>,
    single: Vec<String>,
    patterns: BTreeSet<String>,
    failures: Vec<String>,
}

/// Every parameter of `base.def` not tried yet (with `fresh`, every one), then every kind each
/// structural choice switches to, with the parameters that kind brings, `depth` levels down.
fn walk(app: &mut App, base: &Base, known: &BTreeSet<String>, depth: u32, t: &mut Tally) {
    let list = param::params(&base.def);
    for p in &list {
        if known.contains(&p.path) {
            continue;
        }
        if !t.patterns.insert(pattern(&base.def, &p.path)) && depth > 0 {
            continue;
        }
        match check_param(app, base, p, depth == 0, &mut t.failures) {
            Some(s) => {
                t.tested += 1;
                let key = match s {
                    Seen::Inert(why) => format!("inert: {why}"),
                    s => format!("{s:?}"),
                };
                *t.seen.entry(key).or_default() += 1;
            }
            None => {
                // Only a value with one choice has no other value to set.
                if !matches!(p.kind, ParamKind::Int { min, max, .. } if min == max) {
                    t.failures.push(format!(
                        "{}: {}: no valid value to set",
                        base.def.name, p.path
                    ));
                }
                t.single.push(format!("{}: {}", base.def.name, p.path));
            }
        }
    }
    if depth == 2 {
        return;
    }
    let here: BTreeSet<String> = list.iter().map(|p| p.path.clone()).collect();
    for p in &list {
        let ParamKind::Choice(names) = p.kind else {
            continue;
        };
        if !p.structural || known.contains(&p.path) {
            continue;
        }
        for k in 0..names.len() {
            if k as f32 == p.value {
                continue;
            }
            let mut d = base.def.clone();
            if param::set(&mut d, &p.path, k as f32).is_err() {
                continue;
            }
            send(
                app,
                A::SetParam {
                    path: p.path.clone(),
                    value: k as f32,
                },
            );
            let variant = Base::new(app.world().resource::<Model>().0.working.clone());
            if variant.def != d {
                t.failures.push(format!(
                    "{}: {} = {k}: the editor holds another definition",
                    base.def.name, p.path
                ));
            }
            // Only the parameters this kind brings.
            if param::params(&variant.def)
                .iter()
                .any(|q| !here.contains(&q.path) && !t.patterns.contains(&pattern(&d, &q.path)))
            {
                walk(app, &variant, &here, depth + 1, t);
            }
            send(app, A::Undo);
            if app.world().resource::<Model>().0.working != base.def {
                t.failures.push(format!(
                    "{}: {} = {k}: undo did not restore the definition",
                    base.def.name, p.path
                ));
            }
        }
    }
}

/// Every parameter of `effect` and every one its structural choices bring (SFX-100).
fn every_parameter(effect: &str) {
    let mut t = Tally::default();
    let mut app = editor_app(effect);
    let base = Base::new(app.world().resource::<Model>().0.working.clone());
    walk(&mut app, &base, &BTreeSet::new(), 0, &mut t);
    eprintln!("{effect}: tested {} parameters, {:#?}", t.tested, t.seen);
    eprintln!("one value only: {:#?}", t.single);
    assert!(t.failures.is_empty(), "{effect}: {:#?}", t.failures);
}

per_preset!(every_parameter: thruster_flame, sparks, muzzle_flash, laser_beam, dust_motes, smoke_trail, vortex);

/// A beam's jitter through the editor (SFX-226): the toggle and each number it brings, sent as
/// the Effect window sends them, reach the running instance at their path and nowhere else,
/// change what it packs, and undo restores them.
// spec: SFX-226
#[test]
fn a_beam_s_jitter_reaches_the_running_instance() {
    use bevy_simple_effects::SimpleEffectsApp;
    use bevy_simple_effects::simple_effects::{EmitterDef, Facing, Strip};
    let mut e = EmitterDef::new("arc").capacity(64).strip(Strip::Beam {
        to: Vec3::new(0.0, 0.0, -6.0),
        segments: 16,
    });
    e.appearance.facing = Facing::Ribbon { max_link: 0.0 };
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        TransformPlugin,
        bevy::input::InputPlugin,
        SimpleEffectsPlugin::headless(),
    ));
    app.register_effect(EffectDef::new("arc_test").emitter(e));
    app.add_plugins(EditorPlugin::headless(EditorConfig {
        effect: Some("arc_test".into()),
        ..EditorConfig::default()
    }));
    app.update();
    app.update();
    let mut failures = Vec::new();
    // The toggle on a straight beam: the joints leave their line.
    let base = Base::new(app.world().resource::<Model>().0.working.clone());
    assert_eq!(base.def.name, "arc_test");
    let list = param::params(&base.def);
    let toggle = list.iter().find(|p| p.path == "arc.strip.jitter").unwrap();
    assert_eq!(
        check_param(&mut app, &base, toggle, true, &mut failures),
        Some(Seen::Simulation)
    );
    // On, with a wander and branches, so that every number acts.
    for (path, value) in [
        ("arc.strip.jitter", 1.0),
        ("arc.strip.jitter.wander", 0.4),
        ("arc.strip.jitter.branches.count", 2.0),
    ] {
        send(
            &mut app,
            A::SetParam {
                path: path.into(),
                value,
            },
        );
    }
    let base = Base::new(app.world().resource::<Model>().0.working.clone());
    let numbers: Vec<Param> = param::params(&base.def)
        .into_iter()
        .filter(|p| p.path.starts_with("arc.strip.jitter."))
        .collect();
    assert_eq!(numbers.len(), 13);
    for p in &numbers {
        assert_eq!(
            check_param(&mut app, &base, p, true, &mut failures),
            Some(Seen::Simulation),
            "{}",
            p.path
        );
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A headless editor whose lit scene exists (its meshes, materials and images as assets).
fn view_app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin::default(),
        TransformPlugin,
        bevy::input::InputPlugin,
        SimpleEffectsPlugin::headless(),
    ))
    .init_asset::<Mesh>()
    .init_asset::<StandardMaterial>()
    .init_asset::<Image>();
    app.add_plugins(EditorPlugin::headless(EditorConfig {
        effect: Some("thruster_flame".into()),
        ..EditorConfig::default()
    }));
    app.update();
    app.update();
    app
}

fn camera(app: &mut App) -> Entity {
    app.world_mut()
        .query_filtered::<Entity, With<simple_effects_editor::scene::MainCamera>>()
        .single(app.world())
        .unwrap()
}

fn copy0(app: &mut App) -> Entity {
    let mut q = app.world_mut().query::<(Entity, &EffectCopy)>();
    q.iter(app.world()).find(|(_, c)| c.0 == 0).unwrap().0
}

/// Each View setting, as the window sends it, changes the Bevy component or resource it names
/// (SFX-100): bloom, tonemapping, exposure, the background, anti-aliasing, the frame cap, the
/// scene, the effect's light, the probe, the light gizmos, the copies, time and the inputs.
// spec: SFX-100, SFX-101, SFX-196, SFX-207, SFX-208
#[test]
fn every_view_setting_reaches_bevy() {
    use bevy::anti_alias::{fxaa::Fxaa, smaa::Smaa};
    use bevy::camera::Exposure;
    use bevy::core_pipeline::tonemapping::Tonemapping;
    use bevy::light::EnvironmentMapLight;
    use bevy::post_process::bloom::{Bloom, BloomCompositeMode};
    use bevy_simple_effects::{
        EffectInputs, EffectLightSettings, EffectLights, EffectReflectionProbe,
    };
    use simple_effects_editor::config::{Aa, FpsCap, SceneView, TONEMAPS};
    use simple_effects_editor::fps::FrameLimiter;
    use simple_effects_editor::scene::{PbrScene, probe_component};
    let mut app = view_app();
    let cam = camera(&mut app);
    let model = |app: &App| app.world().resource::<Model>().0.clone();
    // Bloom and its numbers.
    let mut r = model(&app).render;
    r.bloom = true;
    r.bloom_intensity = 0.4;
    r.bloom_threshold = 1.5;
    r.bloom_threshold_softness = 0.25;
    r.bloom_additive = true;
    send(&mut app, A::SetRender(r.clone()));
    let b = app.world().get::<Bloom>(cam).expect("bloom on");
    assert_eq!(b.intensity, 0.4);
    assert_eq!(b.prefilter.threshold, 1.5);
    assert_eq!(b.prefilter.threshold_softness, 0.25);
    assert_eq!(b.composite_mode, BloomCompositeMode::Additive);
    r.bloom = false;
    send(&mut app, A::SetRender(r.clone()));
    assert!(app.world().get::<Bloom>(cam).is_none(), "bloom off");
    // Every tonemapping by name, the exposure, the background.
    for (i, name) in TONEMAPS.iter().enumerate() {
        r.tonemap = i;
        r.exposure = 5.0 + i as f32;
        r.background = [0.1 * i as f32 / 9.0, 0.2, 0.3];
        send(&mut app, A::SetRender(r.clone()));
        let t = *app.world().get::<Tonemapping>(cam).unwrap();
        let want = match *name {
            "none" => Tonemapping::None,
            "reinhard" => Tonemapping::Reinhard,
            "reinhard_luminance" => Tonemapping::ReinhardLuminance,
            "aces" => Tonemapping::AcesFitted,
            "agx" => Tonemapping::AgX,
            "boring" => Tonemapping::SomewhatBoringDisplayTransform,
            "tony_mc_mapface" => Tonemapping::TonyMcMapface,
            "blender_filmic" => Tonemapping::BlenderFilmic,
            "linear" => Tonemapping::Linear,
            other => panic!("tonemapping {other}"),
        };
        assert_eq!(t, want, "{name}");
        assert_eq!(app.world().get::<Exposure>(cam).unwrap().ev100, r.exposure);
        assert_eq!(
            app.world().resource::<ClearColor>().0,
            Color::srgb(r.background[0], r.background[1], r.background[2])
        );
    }
    // Every anti-aliasing.
    for aa in Aa::ALL {
        r.aa = aa;
        send(&mut app, A::SetRender(r.clone()));
        let e = app.world().entity(cam);
        let (msaa, fxaa, smaa) = (
            *e.get::<Msaa>().unwrap(),
            e.contains::<Fxaa>(),
            e.contains::<Smaa>(),
        );
        let want = match aa {
            Aa::Off => (Msaa::Off, false, false),
            Aa::Msaa4 => (Msaa::Sample4, false, false),
            Aa::Msaa8 => (Msaa::Sample8, false, false),
            Aa::Fxaa => (Msaa::Off, true, false),
            Aa::Smaa => (Msaa::Off, false, true),
        };
        assert_eq!((msaa, fxaa, smaa), want, "{aa:?}");
    }
    // The frame cap.
    for cap in FpsCap::ALL {
        send(&mut app, A::SetFps(cap));
        assert_eq!(
            app.world().resource::<FrameLimiter>().period(),
            cap.period(),
            "{cap:?}"
        );
    }
    // The scene: the lit one shows its metal and the camera takes its environment light.
    let shown = |app: &mut App| {
        let mut q = app
            .world_mut()
            .query_filtered::<&Visibility, With<PbrScene>>();
        let v: Vec<Visibility> = q.iter(app.world()).copied().collect();
        assert!(!v.is_empty(), "the lit scene exists");
        v.iter().all(|v| *v != Visibility::Hidden)
    };
    assert!(!shown(&mut app));
    send(&mut app, A::SetScene(SceneView::Pbr));
    assert!(shown(&mut app));
    assert!(app.world().get::<EnvironmentMapLight>(cam).is_some());
    // The probe: on copy 0 in the lit scene, with every setting.
    let mut p = model(&app).probe;
    p.on = true;
    p.resolution = 256;
    p.every_n_frames = 5;
    p.refresh_on_burst = false;
    p.near = 0.2;
    p.far = 40.0;
    p.extent = 5.0;
    p.follow = true;
    p.along = 2.5;
    send(&mut app, A::SetProbe(p));
    let c0 = copy0(&mut app);
    let s = model(&app);
    let have = app
        .world()
        .get::<EffectReflectionProbe>(c0)
        .expect("the probe")
        .clone();
    assert_eq!(have, probe_component(&s));
    assert_eq!(
        (
            have.resolution,
            have.every_n_frames,
            have.refresh_on_burst,
            have.near,
            have.far,
            have.extent
        ),
        (256, 5, false, 0.2, 40.0, Vec3::splat(5.0))
    );
    // The editor's toggle reaches the component too.
    send(&mut app, A::ToggleProbeRefreshOnBurst);
    let have = app
        .world()
        .get::<EffectReflectionProbe>(c0)
        .expect("the probe");
    assert!(
        have.refresh_on_burst,
        "the toggle turns the refresh back on"
    );
    let mut p = model(&app).probe;
    assert_eq!(
        have.anchor,
        bevy_simple_effects::ProbeAnchor::Effect(Vec3::new(0.0, 0.0, -2.5))
    );
    assert_eq!(have.exposure_ev100, s.render.exposure);
    p.on = false;
    send(&mut app, A::SetProbe(p));
    assert!(
        app.world().get::<EffectReflectionProbe>(c0).is_none(),
        "the probe off"
    );
    // SFX-196: the point-lit scene: its own floor, wall and light, not the metal, no
    // environment light, the ambient light dimmed while shown and the app's back after.
    // SFX-207: its floor is a `Floor` of the point scene (flat while no texture set is shown).
    let point_shown = |app: &mut App| {
        let mut q = app
            .world_mut()
            .query_filtered::<&Visibility, With<simple_effects_editor::scene::PointScene>>();
        let v: Vec<Visibility> = q.iter(app.world()).copied().collect();
        assert_eq!(v.len(), 3, "wall, light and bulb");
        let mut floors = app
            .world_mut()
            .query::<(&simple_effects_editor::floor::Floor, &Visibility)>();
        let floor: Vec<Visibility> = floors
            .iter(app.world())
            .filter(|(f, _)| f.scene == SceneView::Point && !f.textured)
            .map(|(_, v)| *v)
            .collect();
        assert_eq!(floor.len(), 1, "the flat floor");
        v.iter().chain(&floor).all(|v| *v != Visibility::Hidden)
    };
    assert!(!point_shown(&mut app));
    // The headless app has no light plugin: give it the ambient light a rendering app has.
    app.insert_resource(GlobalAmbientLight {
        brightness: 80.0,
        ..default()
    });
    let ambient = app.world().resource::<GlobalAmbientLight>().brightness;
    send(&mut app, A::SetScene(SceneView::Point));
    assert!(point_shown(&mut app));
    assert!(!shown(&mut app));
    assert!(app.world().get::<EnvironmentMapLight>(cam).is_none());
    assert_eq!(
        app.world().resource::<GlobalAmbientLight>().brightness,
        simple_effects_editor::scene::POINT_AMBIENT
    );
    let mut lights = app
        .world_mut()
        .query_filtered::<(&PointLight, &Transform), With<simple_effects_editor::scene::PointScene>>();
    let (light, at) = lights.single(app.world()).unwrap();
    assert_eq!(at.translation, simple_effects_editor::scene::POINT_LIGHT_AT);
    assert_eq!(
        light.intensity,
        simple_effects_editor::scene::POINT_LIGHT_LUMENS
    );
    assert!(light.shadow_maps_enabled);
    send(&mut app, A::SetScene(SceneView::Wire));
    assert!(!shown(&mut app));
    assert!(!point_shown(&mut app));
    assert!(app.world().get::<EnvironmentMapLight>(cam).is_none());
    assert_eq!(
        app.world().resource::<GlobalAmbientLight>().brightness,
        ambient,
        "the app's ambient light back"
    );
    // SFX-208: dark surroundings: ambient and lamp at 0 in the point scene, then the PBR
    // scene's sky and sun; back to 1 restores them.
    send(&mut app, A::SetScene(SceneView::Point));
    send(&mut app, A::SetAmbient(0.0));
    send(&mut app, A::SetLamp(0.0));
    assert_eq!(app.world().resource::<GlobalAmbientLight>().brightness, 0.0);
    let lamp = |app: &mut App| {
        let mut q = app
            .world_mut()
            .query_filtered::<&PointLight, With<simple_effects_editor::scene::PointScene>>();
        q.single(app.world()).unwrap().intensity
    };
    let bulb = |app: &mut App| {
        let mut q = app
            .world_mut()
            .query_filtered::<&Visibility, With<simple_effects_editor::scene::Bulb>>();
        *q.single(app.world()).unwrap()
    };
    assert_eq!(lamp(&mut app), 0.0);
    assert_eq!(bulb(&mut app), Visibility::Hidden);
    send(&mut app, A::SetScene(SceneView::Pbr));
    assert_eq!(app.world().resource::<GlobalAmbientLight>().brightness, 0.0);
    let mut suns = app
        .world_mut()
        .query_filtered::<&DirectionalLight, With<PbrScene>>();
    assert_eq!(suns.single(app.world()).unwrap().illuminance, 0.0);
    if let Some(env) = app.world().get::<EnvironmentMapLight>(cam) {
        assert_eq!(env.intensity, 0.0, "the sky dark");
    }
    send(&mut app, A::SetAmbient(2.0));
    send(&mut app, A::SetLamp(1.0));
    assert_eq!(
        app.world().resource::<GlobalAmbientLight>().brightness,
        ambient * 2.0
    );
    assert_eq!(
        suns.single(app.world()).unwrap().illuminance,
        simple_effects_editor::scene::SUN_LUX
    );
    send(&mut app, A::SetScene(SceneView::Point));
    assert_eq!(
        app.world().resource::<GlobalAmbientLight>().brightness,
        simple_effects_editor::scene::POINT_AMBIENT * 2.0
    );
    assert_eq!(
        lamp(&mut app),
        simple_effects_editor::scene::POINT_LIGHT_LUMENS
    );
    assert_ne!(bulb(&mut app), Visibility::Hidden);
    send(&mut app, A::SetAmbient(1.0));
    send(&mut app, A::SetScene(SceneView::Wire));
    assert_eq!(
        app.world().resource::<GlobalAmbientLight>().brightness,
        ambient
    );
    // The effect's light and its scale: copy 0 only.
    send(&mut app, A::SetCopies(3));
    send(&mut app, A::SetLight(true));
    send(&mut app, A::SetLightScale(2.5));
    let mut q = app
        .world_mut()
        .query::<(&EffectCopy, &EffectLightSettings)>();
    let settings: Vec<(u32, bool, f32)> = q
        .iter(app.world())
        .map(|(c, l)| (c.0, l.enabled, l.scale))
        .collect();
    assert_eq!(settings.len(), 3, "the copies");
    for (c, on, scale) in settings {
        assert_eq!((on, scale), (c == 0, 2.5), "copy {c}");
    }
    send(&mut app, A::SetLight(false));
    let c0 = copy0(&mut app);
    assert!(!app.world().get::<EffectLightSettings>(c0).unwrap().enabled);
    send(&mut app, A::SetCopies(1));
    // The light gizmos: on copy 0's lights while on.
    let lit = |app: &mut App, on: bool| {
        let c0 = copy0(app);
        let lights: Vec<Entity> = app
            .world()
            .get::<EffectLights>(c0)
            .unwrap()
            .iter()
            .collect();
        assert!(!lights.is_empty());
        lights
            .iter()
            .all(|l| app.world().entity(*l).contains::<ShowLightGizmo>() == on)
    };
    send(&mut app, A::SetLightDebug(true));
    assert!(lit(&mut app, true));
    send(&mut app, A::SetLightDebug(false));
    assert!(lit(&mut app, false));
    // Time and the inputs.
    send(&mut app, A::SetTimeScale(2.0));
    assert_eq!(
        app.world().resource::<Time<Virtual>>().relative_speed(),
        2.0
    );
    send(&mut app, A::SetPaused(true));
    assert!(app.world().resource::<Time<Virtual>>().is_paused());
    send(&mut app, A::SetPaused(false));
    send(&mut app, A::SetIntensity(0.3));
    send(&mut app, A::SetLod(0.6));
    send(&mut app, A::SetInput { k: 2, value: 0.7 });
    let c0 = copy0(&mut app);
    let inputs = *app.world().get::<EffectInputs>(c0).unwrap();
    assert_eq!(
        (inputs.intensity, inputs.lod, inputs.params[2]),
        (0.3, 0.6, 0.7)
    );
    // The motion moves the emitter.
    send(
        &mut app,
        A::SetMotion(simple_effects_editor::Motion::Circle),
    );
    std::thread::sleep(std::time::Duration::from_millis(20));
    app.update();
    let at = app.world().get::<Transform>(c0).unwrap().translation;
    assert_ne!(at, Vec3::ZERO, "the circle moves copy 0");
}

/// Each named control of every preset, set off its default as the Simple panel sends it,
/// runs the definition its mapping says (SFX-066, SFX-100): the definition with the control at
/// its default and each target moved (`scale × value + offset` times, over or as the target;
/// a colour's components set with strength 1), baked. Each modifier colour sent as the panel
/// sends it (its three components at once) runs the colour set, baked; each reset puts the
/// control or modifier back; "reset all" puts every one back.
// spec: SFX-100
#[test]
fn every_simple_control_moves_its_targets_by_its_mapping() {
    use bevy_simple_effects::simple_effects::ControlKind;
    use bevy_simple_effects::simple_effects::quick::{self, MapMode};
    for b in BUILTINS {
        let mut app = editor_app(b.name);
        let def = app.world().resource::<Model>().0.working.clone();
        for c in &def.controls {
            let at = format!("control.{}", c.name);
            // The control off its default, as the panel sends it.
            let (action, want) = {
                let mut want = def.clone();
                match c.kind {
                    ControlKind::Slider {
                        min, max, default, ..
                    } => {
                        let v = if default == max { min } else { max };
                        for t in &c.targets {
                            let current = param::get(&want, &t.path).unwrap();
                            let x = t.scale * v + t.offset;
                            let moved = match t.mode {
                                MapMode::Multiply => current * x,
                                MapMode::Divide => current / x,
                                MapMode::Set => x,
                            };
                            param::set(&mut want, &t.path, moved).unwrap();
                        }
                        (
                            A::SetParam {
                                path: at.clone(),
                                value: v,
                            },
                            want,
                        )
                    }
                    ControlKind::Color { .. } => {
                        let v = Vec3::new(0.1, 0.9, 0.2);
                        for t in &c.targets {
                            for (i, comp) in ["r", "g", "b"].iter().enumerate() {
                                let x = t.scale * v[i] + t.offset;
                                param::set(&mut want, &format!("{}.{comp}", t.path), x).unwrap();
                            }
                            param::set(&mut want, &format!("{}_strength", t.path), 1.0).unwrap();
                        }
                        let comps = ["r", "g", "b"]
                            .iter()
                            .zip(v.to_array())
                            .map(|(comp, x)| (format!("{at}.{comp}"), x))
                            .collect();
                        (A::SetParams(comps), want)
                    }
                }
            };
            send(&mut app, action);
            let (authored, run) = running(&mut app);
            assert!(
                !authored
                    .controls
                    .iter()
                    .find(|x| x.name == c.name)
                    .unwrap()
                    .at_default()
            );
            // The expected definition keeps the control at its default: its targets moved by hand.
            let expected = quick::bake(&EffectDef {
                controls: def.controls.clone(),
                ..want
            });
            assert_eq!(*run, expected.def, "{}: {at}", b.name);
            // Its reset puts it back.
            send(&mut app, A::ResetParam(at.clone()));
            assert_eq!(*running(&mut app).0, def, "{}: the reset of {at}", b.name);
        }
        // Each modifier colour as the panel sends it.
        for root in model::quick_roots(&def)
            .into_iter()
            .filter(|p| !p.starts_with("control."))
        {
            let comps: Vec<(String, f32)> = ["r", "g", "b"]
                .iter()
                .zip([0.2, 0.8, 0.4])
                .map(|(c, v)| (format!("{root}.color.{c}"), v))
                .collect();
            send(&mut app, A::SetParams(comps.clone()));
            let mut want = def.clone();
            for (p, v) in &comps {
                param::set(&mut want, p, *v).unwrap();
            }
            let (authored, run) = running(&mut app);
            assert_eq!(*authored, want, "{}: {root}.color", b.name);
            assert_eq!(
                *run,
                quick::bake(&want).def,
                "{}: {root}.color runs",
                b.name
            );
            send(&mut app, A::ResetParam(format!("{root}.color")));
            assert_eq!(
                *running(&mut app).0,
                def,
                "{}: the reset of {root}.color",
                b.name
            );
        }
        // Reset all after every modifier and control moved.
        for root in model::quick_roots(&def)
            .into_iter()
            .filter(|p| !p.starts_with("control."))
        {
            send(
                &mut app,
                A::SetParam {
                    path: format!("{root}.size"),
                    value: 2.0,
                },
            );
            send(&mut app, A::Commit);
        }
        for c in &def.controls {
            if let ControlKind::Slider {
                min, max, default, ..
            } = c.kind
            {
                let v = if default == max { min } else { max };
                send(
                    &mut app,
                    A::SetParam {
                        path: format!("control.{}", c.name),
                        value: v,
                    },
                );
            }
        }
        send(&mut app, A::ResetQuick);
        assert_eq!(*running(&mut app).0, def, "{}: reset all", b.name);
    }
}

/// The appearance (looks, their numbers, facing, blending, and the controls that move only
/// them) reaches the GPU material in a rendering app (SFX-100): each set remakes the emitter's
/// draw material with the new value, and undo makes it as it was. Needs a GPU: runs with
/// `FL_GPU_TESTS=1`, skips otherwise.
// spec: SFX-100, SFX-187, SFX-211, SFX-244
#[test]
fn every_appearance_value_reaches_the_gpu_material() {
    use bevy_simple_effects::compat::offscreen;
    use bevy_simple_effects::looks::{LookMaterial, ShadeMaterial};
    use bevy_simple_effects::mesh_particles::{MeshParticleMaterial, ShadeMeshMaterial};
    use bevy_simple_effects::{DistortionMaterial, EmitterDrawOf, ParticleBase, ParticleMaterial};
    if std::env::var_os("FL_GPU_TESTS").is_none() {
        eprintln!("skipped: set FL_GPU_TESTS=1");
        return;
    }
    /// Each draw's material as its asset holds it, by emitter, with the resolution the draw is
    /// rendered at (SFX-179: the draw's component the render world reads, not the material's),
    /// whether its particles were uploaded sorted (SFX-187) and its self-shadow pass's numbers
    /// (SFX-211: the frame the render world's pass reads).
    // Where its particles lie in the shared buffer (SFX-351) is no part of the look: a draw that
    // once shadowed itself keeps a buffer of its own.
    fn look_of(params: ParticleParams) -> ParticleParams {
        ParticleParams { slot: 0, ..params }
    }
    fn materials(app: &mut App) -> BTreeMap<usize, String> {
        let mut q = app.world_mut().query::<(
            &EmitterDraw,
            &EmitterDrawOf,
            Option<&MeshMaterial3d<ParticleBase>>,
            Option<&MeshMaterial3d<ParticleMaterial<LookMaterial>>>,
            Option<&bevy_simple_effects::compat::low_res::DrawResolution>,
            Option<&bevy_simple_effects::DrawSorted>,
            Option<&MeshMaterial3d<MeshParticleMaterial>>,
            Option<&bevy_simple_effects::shadow::ShadowBuffer>,
            Option<&MeshMaterial3d<ParticleMaterial<DistortionMaterial>>>,
            Option<&MeshMaterial3d<ParticleMaterial<ShadeMaterial>>>,
            Option<&MeshMaterial3d<ShadeMeshMaterial>>,
        )>();
        let c0 = copy0(app);
        let w = app.world();
        let frames = &w
            .resource::<bevy_simple_effects::compat::self_shadow::ShadowFrames>()
            .0;
        q.iter(w)
            .filter(|(_, of, _, _, _, _, _, _, _, _, _)| of.0 == c0)
            .map(
                |(
                    d,
                    _,
                    base,
                    look,
                    resolution,
                    sorted,
                    mesh,
                    shadow,
                    distortion,
                    shade,
                    shade_mesh,
                )| {
                    let shadow = shadow.and_then(|s| {
                        frames
                            .iter()
                            .find(|f| f.shadow == s.buffer.id())
                            .map(|f| f.params)
                    });
                    // Its uniforms and blending (not its particles' buffer, made anew with the draw).
                    let m = match (base, look) {
                        // SFX-195: a mesh emitter's material.
                        _ if mesh.is_some() => mesh.and_then(|m| {
                            w.resource::<Assets<MeshParticleMaterial>>()
                                .get(&m.0)
                                .map(|m| {
                                    format!(
                                        "mesh {:?} {:?} {:?}",
                                        look_of(m.params),
                                        m.mesh,
                                        m.alpha_mode
                                    )
                                })
                        }),
                        // SFX-323: a shade stack's material, on a quad or on a mesh (SFX-326).
                        _ if shade.is_some() => shade.and_then(|m| {
                            w.resource::<Assets<ParticleMaterial<ShadeMaterial>>>()
                                .get(&m.0)
                                .map(|m| {
                                    format!(
                                        "shade {:?} {:?} {:?}",
                                        look_of(m.base.params),
                                        m.base.alpha_mode,
                                        m.extension.shade
                                    )
                                })
                        }),
                        _ if shade_mesh.is_some() => shade_mesh.and_then(|m| {
                            w.resource::<Assets<ShadeMeshMaterial>>()
                                .get(&m.0)
                                .map(|m| {
                                    format!(
                                        "shade mesh {:?} {:?} {:?} {:?}",
                                        m.shade,
                                        look_of(m.params),
                                        m.mesh,
                                        m.alpha_mode
                                    )
                                })
                        }),
                        // SFX-243: the distortion look's material.
                        _ if distortion.is_some() => distortion.and_then(|m| {
                            w.resource::<Assets<ParticleMaterial<DistortionMaterial>>>()
                                .get(&m.0)
                                .map(|m| {
                                    format!(
                                        "distortion {:?} {:?} {:?}",
                                        look_of(m.base.params),
                                        m.base.alpha_mode,
                                        m.extension.look
                                    )
                                })
                        }),
                        (Some(b), _) => w
                            .resource::<Assets<ParticleBase>>()
                            .get(&b.0)
                            .map(|m| format!("base {:?} {:?}", look_of(m.params), m.alpha_mode)),
                        (_, Some(l)) => w
                            .resource::<Assets<ParticleMaterial<LookMaterial>>>()
                            .get(&l.0)
                            .map(|m| {
                                format!(
                                    "look {:?} {:?} {:?}",
                                    look_of(m.base.params),
                                    m.base.alpha_mode,
                                    m.extension.look
                                )
                            }),
                        _ => None,
                    }
                    .unwrap_or_else(|| "none".into());
                    (
                        d.emitter,
                        format!(
                            "{m} resolution {:?} sorted {:?} shadow {shadow:?}",
                            resolution.map(|r| r.0),
                            sorted.map(|s| s.0)
                        ),
                    )
                },
            )
            .collect()
    }
    let mut failures = Vec::new();
    for b in BUILTINS {
        let mut app = App::new();
        app.add_plugins((offscreen::plugins(), SimpleEffectsPlugin::default()));
        app.add_plugins(EditorPlugin::headless(EditorConfig {
            effect: Some(b.name.into()),
            offscreen: true,
            ..EditorConfig::default()
        }));
        offscreen::finish(&mut app);
        let pump = |app: &mut App, n: usize| {
            for _ in 0..n {
                offscreen::pump(app).unwrap();
            }
        };
        pump(&mut app, 4);
        let def = app.world().resource::<Model>().0.working.clone();
        let list = param::params(&def);
        let looks: BTreeSet<String> = list
            .iter()
            .filter(|p| p.group == "appearance")
            .map(|p| p.path.clone())
            .collect();
        let targets_looks = |p: &Param| {
            p.path.strip_prefix("control.").is_some_and(|n| {
                def.controls
                    .iter()
                    .find(|c| c.name == n)
                    .is_some_and(|c| c.targets.iter().all(|t| looks.contains(&t.path)))
            })
        };
        let base = materials(&mut app);
        assert_eq!(
            base.len(),
            def.emitters.len(),
            "{}: one material per emitter",
            b.name
        );
        for p in list
            .iter()
            .filter(|p| looks.contains(&p.path) || targets_looks(p))
        {
            let Some((value, _)) = pick(&def, p) else {
                continue;
            };
            // What changes nothing for a documented reason (a loop mode outside the keys'
            // span, a stack's ramp's table, …) is the every-parameter test's to report.
            let mut new = def.clone();
            if param::set(&mut new, &p.path, value).is_ok() && inert(&def, &new, p).is_some() {
                continue;
            }
            app.world_mut().resource_mut::<Actions>().send(A::SetParam {
                path: p.path.clone(),
                value,
            });
            pump(&mut app, 3);
            let emitters: Vec<usize> = match p.emitter {
                Some(e) => vec![e],
                None => (0..def.emitters.len()).collect(),
            };
            // SFX-283, SFX-284: a draw asleep (a burst's, between its bursts) is uploaded sorted
            // or not, and shadowed, when it wakes: wait for that a while.
            let mut now = materials(&mut app);
            for _ in 0..120 {
                if emitters.iter().any(|e| now.get(e) != base.get(e)) {
                    break;
                }
                pump(&mut app, 1);
                now = materials(&mut app);
            }
            if !emitters.iter().any(|e| now.get(e) != base.get(e)) {
                failures.push(format!(
                    "{}: {} = {value}: the material is the same",
                    b.name, p.path
                ));
            }
            app.world_mut().resource_mut::<Actions>().send(A::Undo);
            pump(&mut app, 3);
            for _ in 0..120 {
                if materials(&mut app) == base {
                    break;
                }
                pump(&mut app, 1);
            }
            if materials(&mut app) != base {
                failures.push(format!(
                    "{}: {}: undo left another material",
                    b.name, p.path
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Each authoring action of SE2d/SE2e, sent as the windows and `ctl` send it, reaches the editor,
/// the registry, the running instance and its draws, and undo puts all of them back (SFX-100,
/// SFX-102..SFX-107).
// spec: SFX-100, SFX-102, SFX-103, SFX-104, SFX-105, SFX-106, SFX-107
#[test]
fn every_authoring_action_reaches_the_running_effect_and_undo_restores_it() {
    use bevy_simple_effects::simple_effects::{Control, ControlTarget};
    use simple_effects_editor::model::{CurveEdit, KeySpec};
    let mut app = editor_app("thruster_flame");
    let glow = bevy_simple_effects::simple_effects::io::emitter_to_ron(
        &app.world().resource::<Model>().0.working.emitters[1],
    )
    .unwrap();
    let actions = [
        A::SetParam {
            path: "glow.enabled".into(),
            value: 0.0,
        },
        A::SoloEmitter("glow".into()),
        A::AddEmitter {
            name: "glow_2".into(),
            template: Some("glow".into()),
            at: Some(2),
        },
        A::RenameEmitter {
            from: "glow".into(),
            to: "halo".into(),
        },
        A::MoveEmitter {
            name: "glow".into(),
            to: 0,
        },
        A::RemoveEmitter("core".into()),
        A::SetText {
            path: "glow.description".into(),
            text: "The halo.".into(),
        },
        A::AddControl(
            Control::slider("glow_size", "Glow size", (0.0, 4.0), 1.0)
                .target(ControlTarget::multiply("glow.quick.size")),
        ),
        A::EditCurve {
            path: "glow.rate".into(),
            inner: 0,
            edit: CurveEdit::Set {
                life: false,
                keys: vec![
                    KeySpec {
                        t: 0.0,
                        value: vec![5.0],
                        interp: None,
                    },
                    KeySpec {
                        t: 1.0,
                        value: vec![90.0],
                        interp: None,
                    },
                ],
            },
        },
        A::CopyCurve {
            from: "core.size".into(),
            to: "glow.size".into(),
        },
        A::ApplyRon {
            emitter: Some("glow".into()),
            text: glow.replace("capacity: 256", "capacity: 300"),
        },
    ];
    let check = |app: &mut App, what: &str| {
        let working = app.world().resource::<Model>().0.working.clone();
        let registry = app.world().resource::<EffectRegistry>();
        assert_eq!(
            **registry.get(&working.name).unwrap(),
            working,
            "{what}: registry"
        );
        let (def, _) = running(app);
        assert_eq!(*def, working, "{what}: the running instance");
        let mut q = app.world_mut().query::<&EmitterDraw>();
        let mut draws: Vec<usize> = q.iter(app.world()).map(|d| d.emitter).collect();
        draws.sort();
        assert_eq!(
            draws,
            (0..working.emitters.len()).collect::<Vec<_>>(),
            "{what}: one draw per emitter"
        );
        working
    };
    for a in actions {
        let before = check(&mut app, "before");
        send(&mut app, a.clone());
        let after = check(&mut app, &format!("{a:?}"));
        assert_ne!(after, before, "{a:?} changed nothing");
        send(&mut app, A::Undo);
        let undone = check(&mut app, &format!("undo of {a:?}"));
        assert_eq!(undone, before, "undo of {a:?}");
    }
}

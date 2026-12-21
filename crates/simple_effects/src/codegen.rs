//! An effect definition as Rust source (spec `simple_effects.md` SFX-028): [`to_rust`] writes a
//! `pub fn def() -> EffectDef` whose body is the definition as struct literals, ready to paste
//! over an effect file's `def()`. Built and called, it returns a definition equal to the one
//! written (every `f32` printed so it reads back to the same bits). The modifiers and controls
//! (SFX-062, SFX-066) are written only when they do something; `..Default::default()` fills them
//! in otherwise (SFX-070).

use crate::curve::{Curve, Interp, Key, Loop};
use crate::effect::EffectDef;
use crate::emitter::{
    Appearance, Blend, Burst, CustomChannel, EmitterDef, Facing, Simulation, Space, TriggerEvent,
    VelocityAnchor,
};
use crate::field::{Bounds, Field};
use crate::light::{BinWeight, Binning, LightDef, LightShape, LightSpread};
use crate::prop::{Curve2, Input, Prop};
use crate::quick::{Control, ControlKind, MapMode, Quick};
use crate::shape::{Aim, Sampling, Shape};
use glam::{Vec3, Vec4};

/// What the snippet needs in scope.
pub const IMPORTS: &str = "use simple_effects::glam::{Vec3, Vec4};\nuse simple_effects::*;\n";

/// `def` as a Rust function returning it (SFX-028). A custom field (a function pointer) is not
/// written: a comment with its name and parameters stands in its place.
pub fn to_rust(def: &EffectDef) -> String {
    let mut w = W::default();
    w.line(&format!(
        "/// `{}`, written by `simple_effects::codegen::to_rust`. Needs:",
        def.name
    ));
    for import in IMPORTS.lines() {
        w.line(&format!("/// `{import}`"));
    }
    w.open("pub fn def() -> EffectDef {");
    w.open("EffectDef {");
    w.field("name", &format!("{:?}.into()", def.name));
    w.field("description", &text(&def.description));
    if !def.provenance.is_empty() {
        w.field("provenance", &text(&def.provenance));
    }
    w.open("emitters: vec![");
    for e in &def.emitters {
        emitter(&mut w, e);
    }
    w.close("],");
    w.field("duration", &opt(def.duration));
    // SFX-230: only a prewarm that does something; the rest from `Default`.
    if def.prewarm != 0.0 {
        w.field("prewarm", &f(def.prewarm));
    }
    // SFX-279: only a preview height that is not 0.
    if def.preview_height != 0.0 {
        w.field("preview_height", &f(def.preview_height));
    }
    if def.lights.is_empty() {
        w.field("lights", "Vec::new()");
    } else {
        w.open("lights: vec![");
        for l in &def.lights {
            light(&mut w, l);
        }
        w.close("],");
    }
    w.field("light_budget", &def.light_budget.to_string());
    // SFX-070: the modifiers and controls only when they do something; the rest from
    // `Default`.
    let neutral = def.quick.is_neutral();
    if !neutral {
        quick(&mut w, &def.quick);
    }
    if !def.controls.is_empty() {
        w.open("controls: vec![");
        for c in &def.controls {
            control(&mut w, c);
        }
        w.close("],");
    }
    // SFX-273: only variants other than the default.
    let default_variants = def.variants == crate::quick::DEFAULT_VARIANTS;
    if !default_variants {
        w.field("variants", &def.variants.to_string());
    }
    // SFX-327: the style and family when not the defaults.
    if def.style != crate::effect::Style::Particles {
        w.field("style", &format!("Style::{:?}", def.style));
    }
    if !def.family.is_empty() {
        w.field("family", &format!("{:?}.into()", def.family));
    }
    if neutral
        || def.controls.is_empty()
        || def.provenance.is_empty()
        || def.prewarm == 0.0
        || def.preview_height == 0.0
        || default_variants
        || def.style == crate::effect::Style::Particles
        || def.family.is_empty()
    {
        w.line("..Default::default()");
    }
    w.close("}");
    w.close("}");
    w.out
}

/// The modifiers as a `Quick` literal, every field (SFX-070).
fn quick(w: &mut W, q: &Quick) {
    w.open("quick: Quick {");
    w.field("color", &v3(q.color));
    w.field("color_strength", &f(q.color_strength));
    w.field("hue", &f(q.hue));
    w.field("saturation", &f(q.saturation));
    w.field("brightness", &f(q.brightness));
    w.field("size", &f(q.size));
    w.field("length", &f(q.length));
    w.field("length_lifetime", &f(q.length_lifetime));
    w.field("density", &f(q.density));
    w.field("lifetime", &f(q.lifetime));
    w.field("light", &f(q.light));
    w.close("},");
}

/// A named control as a `Control` literal (SFX-070).
fn control(w: &mut W, c: &Control) {
    w.open("Control {");
    w.field("name", &format!("{:?}.into()", c.name));
    w.field("title", &text(&c.title));
    w.field("description", &text(&c.description));
    w.field("unit", &text(&c.unit));
    let kind = match c.kind {
        ControlKind::Slider {
            min,
            max,
            default,
            value,
        } => format!(
            "ControlKind::Slider {{ min: {}, max: {}, default: {}, value: {} }}",
            f(min),
            f(max),
            f(default),
            f(value)
        ),
        ControlKind::Color { default, value } => format!(
            "ControlKind::Color {{ default: {}, value: {} }}",
            v3(default),
            v3(value)
        ),
    };
    w.field("kind", &kind);
    if c.targets.is_empty() {
        w.field("targets", "Vec::new()");
    } else {
        w.open("targets: vec![");
        for t in &c.targets {
            let mode = match t.mode {
                MapMode::Multiply => "MapMode::Multiply",
                MapMode::Divide => "MapMode::Divide",
                MapMode::Set => "MapMode::Set",
            };
            w.line(&format!(
                "ControlTarget {{ path: {:?}.into(), mode: {mode}, scale: {}, offset: {} }},",
                t.path,
                f(t.scale),
                f(t.offset)
            ));
        }
        w.close("],");
    }
    // SFX-272: always written (the literal names every field).
    w.field("whole", &c.whole.to_string());
    // SFX-273: always written too.
    let vary = if c.vary.is_none() {
        "Vary::NONE".to_string()
    } else {
        format!(
            "Vary {{ amount: {}, hue: {}, saturation: {} }}",
            f(c.vary.amount),
            f(c.vary.hue),
            f(c.vary.saturation)
        )
    };
    w.field("vary", &vary);
    w.close("},");
}

#[derive(Default)]
struct W {
    out: String,
    depth: usize,
}

impl W {
    fn line(&mut self, s: &str) {
        for _ in 0..self.depth {
            self.out.push_str("    ");
        }
        self.out.push_str(s);
        self.out.push('\n');
    }
    fn open(&mut self, s: &str) {
        self.line(s);
        self.depth += 1;
    }
    fn close(&mut self, s: &str) {
        self.depth -= 1;
        self.line(s);
    }
    fn field(&mut self, name: &str, value: &str) {
        self.line(&format!("{name}: {value},"));
    }
}

/// An `f32` literal that reads back to the same bits.
pub fn f(x: f32) -> String {
    if x.is_nan() {
        "f32::NAN".into()
    } else if x == f32::INFINITY {
        "f32::INFINITY".into()
    } else if x == f32::NEG_INFINITY {
        "f32::NEG_INFINITY".into()
    } else {
        // Debug is the shortest representation that round-trips, with a `.0` or exponent.
        format!("{x:?}")
    }
}

/// A `String` field's literal: `String::new()` when empty.
fn text(s: &str) -> String {
    if s.is_empty() {
        "String::new()".into()
    } else {
        format!("{s:?}.into()")
    }
}

fn opt(x: Option<f32>) -> String {
    match x {
        None => "None".into(),
        Some(v) => format!("Some({})", f(v)),
    }
}

fn v3(v: Vec3) -> String {
    format!("Vec3::new({}, {}, {})", f(v.x), f(v.y), f(v.z))
}

fn v2(v: glam::Vec2) -> String {
    format!("simple_effects::glam::Vec2::new({}, {})", f(v.x), f(v.y))
}

fn v4(v: Vec4) -> String {
    format!("Vec4::new({}, {}, {}, {})", f(v.x), f(v.y), f(v.z), f(v.w))
}

fn input(i: Input) -> String {
    match i {
        Input::Intensity => "Input::Intensity".into(),
        Input::Lod => "Input::Lod".into(),
        Input::NodeAge => "Input::NodeAge".into(),
        Input::ParticleAgeNorm => "Input::ParticleAgeNorm".into(),
        Input::Param(k) => format!("Input::Param({k})"),
        Input::Speed => "Input::Speed".into(),
        Input::Strip => "Input::Strip".into(),
    }
}

fn interp(i: Interp) -> &'static str {
    match i {
        Interp::Step => "Interp::Step",
        Interp::Linear => "Interp::Linear",
        Interp::EaseIn => "Interp::EaseIn",
        Interp::EaseOut => "Interp::EaseOut",
        Interp::Smooth => "Interp::Smooth",
        Interp::EaseByRise => "Interp::EaseByRise",
        Interp::EaseByFall => "Interp::EaseByFall",
        Interp::Hermite => "Interp::Hermite",
        Interp::Bezier => "Interp::Bezier",
    }
}

fn loop_mode(l: Loop) -> &'static str {
    match l {
        Loop::Clamp => "Loop::Clamp",
        Loop::Repeat => "Loop::Repeat",
        Loop::RepeatOffset => "Loop::RepeatOffset",
        Loop::PingPong => "Loop::PingPong",
        Loop::Extrapolate => "Loop::Extrapolate",
    }
}

/// How a value type prints.
trait Lit: Copy {
    fn lit(self) -> String;
}

impl Lit for f32 {
    fn lit(self) -> String {
        f(self)
    }
}

impl Lit for Vec3 {
    fn lit(self) -> String {
        v3(self)
    }
}

impl Lit for Vec4 {
    fn lit(self) -> String {
        v4(self)
    }
}

/// A curve: `Curve::new(vec![…])`, then `.with_loops(…)` and `.with_bake(n)` when set (SFX-056).
fn curve<T: Lit + crate::Lerp>(w: &mut W, prefix: &str, c: &Curve<T>, tail: &str) {
    w.open(&format!("{prefix}Curve::new(vec!["));
    for k in c.keys() {
        key(w, k);
    }
    let mut end = String::from("])");
    if c.before() != Loop::Clamp || c.after() != Loop::Clamp {
        end.push_str(&format!(
            ".with_loops({}, {})",
            loop_mode(c.before()),
            loop_mode(c.after())
        ));
    }
    if c.bake() > 0 {
        end.push_str(&format!(".with_bake({})", c.bake()));
    }
    w.close(&format!("{end}{tail}"));
}

/// A key: `Key::with(t, value, interp)`, then `.with_tangents(Tangents { … })` when it has
/// explicit tangents (SFX-056).
fn key<T: Lit + crate::Lerp>(w: &mut W, k: &Key<T>) {
    let base = format!(
        "Key::with({}, {}, {})",
        f(k.t),
        k.value.lit(),
        interp(k.interp)
    );
    match &k.tangents {
        None => w.line(&format!("{base},")),
        Some(t) => w.line(&format!(
            "{base}.with_tangents(Tangents {{ in_slope: {}, out_slope: {}, in_weight: {}, \
             out_weight: {} }}),",
            t.in_slope.lit(),
            t.out_slope.lit(),
            f(t.in_weight),
            f(t.out_weight)
        )),
    }
}

fn prop<T: Lit + crate::Lerp>(w: &mut W, name: &str, p: &Prop<T>) {
    match p {
        Prop::Const(v) => w.field(name, &format!("Prop::Const({})", v.lit())),
        Prop::Curve { input: i, curve: c } => {
            w.open(&format!("{name}: Prop::Curve {{"));
            w.field("input", &input(*i));
            curve(w, "curve: ", c, ",");
            w.close("},");
        }
        Prop::Curve2 {
            outer,
            inner,
            curves,
        } => {
            w.open(&format!("{name}: Prop::Curve2 {{"));
            w.field("outer", &input(*outer));
            w.field("inner", &input(*inner));
            curve2(w, curves);
            w.close("},");
        }
    }
}

/// `name: Some(<the property>),` (SFX-163, SFX-164).
fn opt_prop<T: Lit + crate::Lerp>(w: &mut W, name: &str, p: &Prop<T>) {
    let mut inner = W {
        out: String::new(),
        depth: w.depth,
    };
    prop(&mut inner, "VALUE", p);
    let text = inner.out.replacen("VALUE: ", &format!("{name}: Some("), 1);
    let text = text.trim_end_matches('\n');
    let text = text.strip_suffix(',').unwrap_or(text);
    w.out.push_str(text);
    w.out.push_str("),\n");
}

fn curve2<T: Lit + crate::Lerp>(w: &mut W, c: &Curve2<T>) {
    w.open("curves: Curve2::new(vec![");
    for (at, inner) in c.curves() {
        w.open("(");
        w.line(&format!("{},", f(*at)));
        curve(w, "", inner, ",");
        w.close("),");
    }
    let mut tail = String::from("])");
    if c.blend() != Interp::Linear {
        tail += &format!(".with_blend({})", interp(c.blend()));
    }
    // SFX-159: the outer loops when either is not `Clamp`.
    let (before, after) = c.outer_loops();
    if before != Loop::Clamp || after != Loop::Clamp {
        tail += &format!(
            ".with_outer_loops({}, {})",
            loop_mode(before),
            loop_mode(after)
        );
    }
    w.close(&format!("{tail},"));
}

fn sampling(s: Sampling) -> &'static str {
    match s {
        Sampling::Uniform => "Sampling::Uniform",
        Sampling::Linear => "Sampling::Linear",
    }
}

fn aim(a: &Aim) -> String {
    match *a {
        Aim::Cone {
            min_angle,
            max_angle,
            sampling: s,
        } => format!(
            "Aim::Cone {{ min_angle: {}, max_angle: {}, sampling: {} }}",
            f(min_angle),
            f(max_angle),
            sampling(s)
        ),
        Aim::Outward => "Aim::Outward".into(),
    }
}

/// A shape (SFX-016, SFX-086..SFX-089): a sphere or cone without its SE2 fields through its
/// constructor, every other one as a literal.
fn shape(w: &mut W, s: &Shape) {
    let line = match s {
        Shape::Point => "Shape::Point".into(),
        Shape::Sphere {
            radius,
            surface,
            inner_radius,
            sampling: m,
        } => {
            if *inner_radius == 0.0 && m.is_uniform() {
                format!("Shape::sphere({}, {surface})", f(*radius))
            } else {
                format!(
                    "Shape::Sphere {{ radius: {}, surface: {surface}, inner_radius: {}, \
                     sampling: {} }}",
                    f(*radius),
                    f(*inner_radius),
                    sampling(*m)
                )
            }
        }
        Shape::Cone {
            half_angle,
            radius,
            inner_angle,
            min_distance,
            max_distance,
            sampling: m,
        } => {
            if *inner_angle == 0.0 && *min_distance == 0.0 && *max_distance == 0.0 && m.is_uniform()
            {
                format!("Shape::cone({}, {})", f(*half_angle), f(*radius))
            } else {
                format!(
                    "Shape::Cone {{ half_angle: {}, radius: {}, inner_angle: {}, min_distance: \
                     {}, max_distance: {}, sampling: {} }}",
                    f(*half_angle),
                    f(*radius),
                    f(*inner_angle),
                    f(*min_distance),
                    f(*max_distance),
                    sampling(*m)
                )
            }
        }
        Shape::Box {
            half_extents,
            surface,
            aim: a,
        } => format!(
            "Shape::Box {{ half_extents: {}, surface: {surface}, aim: {} }}",
            v3(*half_extents),
            aim(a)
        ),
        Shape::Disc {
            radius,
            inner_radius,
            aim: a,
        } => format!(
            "Shape::Disc {{ radius: {}, inner_radius: {}, aim: {} }}",
            f(*radius),
            f(*inner_radius),
            aim(a)
        ),
        Shape::Line { start, end, aim: a } => format!(
            "Shape::Line {{ start: {}, end: {}, aim: {} }}",
            v3(*start),
            v3(*end),
            aim(a)
        ),
        Shape::Mesh {
            mesh,
            surface,
            aim: a,
        } => {
            w.open("shape: Shape::Mesh {");
            w.field("mesh", &text(mesh));
            if surface.triangles().is_empty() {
                w.field("surface", "MeshSurface::default()");
            } else {
                w.open("surface: MeshSurface::new(vec![");
                for t in surface.triangles() {
                    w.line(&format!("[{}, {}, {}],", v3(t[0]), v3(t[1]), v3(t[2])));
                }
                w.close("]),");
            }
            w.field("aim", &aim(a));
            w.close("},");
            return;
        }
    };
    w.field("shape", &line);
}

fn bounds(b: &Bounds) -> String {
    match *b {
        Bounds::Everywhere => "Bounds::Everywhere".into(),
        Bounds::Sphere { center, radius } => format!(
            "Bounds::Sphere {{ center: {}, radius: {} }}",
            v3(center),
            f(radius)
        ),
        Bounds::Box {
            center,
            half_extents,
        } => format!(
            "Bounds::Box {{ center: {}, half_extents: {} }}",
            v3(center),
            v3(half_extents)
        ),
    }
}

/// A field (SFX-010, SFX-091..SFX-094) as a literal; a custom field as a comment.
fn field(w: &mut W, field: &Field) {
    match field {
        Field::Gravity(g) => w.line(&format!("Field::Gravity({}),", v3(*g))),
        Field::LinearDrag(k) => w.line(&format!("Field::LinearDrag({}),", f(*k))),
        Field::Air { wind, rate } => {
            w.open("Field::Air {");
            w.field("wind", &v3(*wind));
            prop(w, "rate", rate);
            w.close("},");
        }
        Field::Radial {
            center,
            strength,
            radius,
            falloff,
            approach,
            bounds: b,
        } => {
            w.open("Field::Radial {");
            w.field("center", &v3(*center));
            prop(w, "strength", strength);
            w.field("radius", &f(*radius));
            curve(w, "falloff: ", falloff, ",");
            w.field("approach", &f(*approach));
            w.field("bounds", &bounds(b));
            w.close("},");
        }
        Field::Vortex {
            center,
            axis,
            strength,
            pull,
            radius,
            falloff,
            bounds: b,
        } => {
            w.open("Field::Vortex {");
            w.field("center", &v3(*center));
            w.field("axis", &v3(*axis));
            prop(w, "strength", strength);
            prop(w, "pull", pull);
            w.field("radius", &f(*radius));
            curve(w, "falloff: ", falloff, ",");
            w.field("bounds", &bounds(b));
            w.close("},");
        }
        Field::Noise {
            strength,
            frequency,
            scroll,
            seed,
            bounds: b,
        } => {
            w.open("Field::Noise {");
            prop(w, "strength", strength);
            w.field("frequency", &f(*frequency));
            w.field("scroll", &v3(*scroll));
            w.field("seed", &seed.to_string());
            w.field("bounds", &bounds(b));
            w.close("},");
        }
        Field::Jitter { strength, rate } => {
            w.open("Field::Jitter {");
            prop(w, "strength", strength);
            prop(w, "rate", rate);
            w.close("},");
        }
        Field::Plane {
            point,
            normal,
            restitution,
            friction,
            kill,
        } => w.line(&format!(
            "Field::Plane {{ point: {}, normal: {}, restitution: {}, friction: {}, kill: {kill} }},",
            v3(*point),
            v3(*normal),
            f(*restitution),
            f(*friction)
        )),
        Field::Kill { bounds: b, inside } => w.line(&format!(
            "Field::Kill {{ bounds: {}, inside: {inside} }},",
            bounds(b)
        )),
        Field::Dust { center, radius } => w.line(&format!(
            "Field::Dust {{ center: {}, radius: {} }},",
            v3(*center),
            f(*radius)
        )),
        Field::Orbit {
            center,
            axis,
            radius,
            speed,
            pull,
            band,
            bounds: b,
        } => {
            // SFX-265.
            w.open("Field::Orbit {");
            w.field("center", &v3(*center));
            w.field("axis", &v3(*axis));
            prop(w, "radius", radius);
            prop(w, "speed", speed);
            w.field("pull", &f(*pull));
            let band = match band {
                Some((low, high)) => format!("Some(({}, {}))", f(*low), f(*high)),
                None => "None".into(),
            };
            w.field("band", &band);
            w.field("bounds", &bounds(b));
            w.close("},");
        }
        Field::Custom(c) => w.line(&format!(
            "// custom field {:?} (params {}) not written: add it in code",
            c.name,
            v4(c.params)
        )),
    }
}

fn burst(b: &Burst) -> String {
    // SFX-115: the jitters only when set.
    if b.repeat_jitter == 0.0 && b.count_jitter == 0.0 {
        return format!(
            "Burst {{ time: {}, count: {}, repeat: {}, ..Default::default() }},",
            f(b.time),
            b.count,
            opt(b.repeat)
        );
    }
    format!(
        "Burst {{ time: {}, count: {}, repeat: {}, repeat_jitter: {}, count_jitter: {} }},",
        f(b.time),
        b.count,
        opt(b.repeat),
        f(b.repeat_jitter),
        f(b.count_jitter)
    )
}

fn emitter(w: &mut W, e: &EmitterDef) {
    w.open("EmitterDef {");
    w.field("name", &format!("{:?}.into()", e.name));
    // SFX-102: written when off; `..Default::default()` fills it in otherwise.
    if !e.enabled {
        w.field("enabled", "false");
    }
    w.field("description", &text(&e.description));
    w.field("offset", &v3(e.offset));
    // SFX-167, SFX-168: written when set.
    if e.orientation != Vec3::ZERO {
        w.field("orientation", &v3(e.orientation));
    }
    if e.field_space == crate::emitter::FieldSpace::Effect {
        w.field("field_space", "FieldSpace::Effect");
    }
    // SFX-180: written when closed.
    if e.motion == crate::emitter::Motion::Closed {
        w.field("motion", "Motion::Closed");
    }
    // SFX-184: written when not particles.
    match e.strip {
        crate::emitter::Strip::Particles => {}
        crate::emitter::Strip::Trail { length, spacing } => w.field(
            "strip",
            &format!(
                "Strip::Trail {{ length: {}, spacing: {} }}",
                f(length),
                f(spacing)
            ),
        ),
        crate::emitter::Strip::Beam { to, segments } => w.field(
            "strip",
            &format!("Strip::Beam {{ to: {}, segments: {segments} }}", v3(to)),
        ),
    }
    // SFX-226: written when on.
    if let Some(j) = &e.beam_jitter {
        let k = &j.branches;
        w.field(
            "beam_jitter",
            &format!(
                "Some(BeamJitter {{ amplitude: {}, flicker: {}, taper: {}, wander: {}, \
                 wander_scale: {}, wander_speed: {}, seed: {}, branches: BeamBranches {{ count: {}, \
                 length: {}, angle: {}, segments: {}, width: {}, brightness: {} }} }})",
                f(j.amplitude),
                f(j.flicker),
                f(j.taper),
                f(j.wander),
                f(j.wander_scale),
                f(j.wander_speed),
                j.seed,
                k.count,
                f(k.length),
                f(k.angle),
                k.segments,
                f(k.width),
                f(k.brightness)
            ),
        );
    }
    if e.emission == crate::emitter::Emission::Alchemy {
        w.field("emission", "Emission::Alchemy");
    }
    // SFX-144: written when local; `..Default::default()` fills it in otherwise.
    if e.space == Space::Local {
        w.field("space", "Space::Local");
    }
    // SFX-146: written when on the GPU; `..Default::default()` fills it in otherwise.
    if e.simulation == Simulation::Gpu {
        w.field("simulation", "Simulation::Gpu");
    }
    shape(w, &e.shape);
    prop(w, "rate", &e.rate);
    // SFX-090, SFX-095: written when set; `..Default::default()` fills them in otherwise.
    let plain_distance = e.per_distance == Prop::Const(0.0);
    if !plain_distance {
        prop(w, "per_distance", &e.per_distance);
    }
    // SFX-163, SFX-164: written when set.
    if let Some(p) = &e.lod_scale {
        opt_prop(w, "lod_scale", p);
    }
    // SFX-347: written when it pauses.
    if e.lod_mode == crate::emitter::LodMode::Pause {
        w.field("lod_mode", "LodMode::Pause");
    }
    if let Some(p) = &e.max_live {
        opt_prop(w, "max_live", p);
    }
    // SFX-165: written when there are any.
    if !e.animate.is_empty() {
        w.open("animate: vec![");
        for a in &e.animate {
            w.open("Animate {");
            w.field("path", &format!("{:?}.into()", a.path));
            prop(w, "value", &a.value);
            w.close("},");
        }
        w.close("],");
    }
    // SFX-236: written when there are any.
    if !e.follow.is_empty() {
        let list: Vec<String> = e
            .follow
            .iter()
            .map(|f| {
                let point = match f.point {
                    crate::target::FollowPoint::Offset => "FollowPoint::Offset".to_string(),
                    crate::target::FollowPoint::BeamEnd => "FollowPoint::BeamEnd".to_string(),
                    crate::target::FollowPoint::FieldCenter(i) => {
                        format!("FollowPoint::FieldCenter({i})")
                    }
                };
                format!("Follow {{ point: {point}, target: {} }}", f.target)
            })
            .collect();
        w.field("follow", &format!("vec![{}]", list.join(", ")));
    }
    if e.bursts.is_empty() {
        w.field("bursts", "Vec::new()");
    } else {
        w.open("bursts: vec![");
        for b in &e.bursts {
            w.line(&burst(b));
        }
        w.close("],");
    }
    w.field("capacity", &e.capacity.to_string());
    prop(w, "lifetime", &e.lifetime);
    w.field("lifetime_jitter", &f(e.lifetime_jitter));
    prop(w, "speed", &e.speed);
    w.field("speed_jitter", &f(e.speed_jitter));
    // SFX-116: written when set; `..Default::default()` fills it in otherwise.
    let plain_response = e.response_jitter == 0.0;
    if !plain_response {
        w.field("response_jitter", &f(e.response_jitter));
    }
    w.field("inherit_velocity", &f(e.inherit_velocity));
    let plain_range = e.speed_range == crate::emitter::DEFAULT_SPEED_RANGE;
    if !plain_range {
        w.field(
            "speed_range",
            &format!("({}, {})", f(e.speed_range.0), f(e.speed_range.1)),
        );
    }
    prop(w, "size", &e.size);
    prop(w, "color", &e.color);
    w.field(
        "rotation",
        &format!("({}, {})", f(e.rotation.0), f(e.rotation.1)),
    );
    w.field("spin", &format!("({}, {})", f(e.spin.0), f(e.spin.1)));
    if e.fields.is_empty() {
        w.field("fields", "Vec::new()");
    } else {
        w.open("fields: vec![");
        for f in &e.fields {
            field(w, f);
        }
        w.close("],");
    }
    if e.custom.is_empty() {
        w.field("custom", "Vec::new()");
    } else {
        w.open("custom: vec![");
        for c in &e.custom {
            channel(w, c);
        }
        w.close("],");
    }
    appearance(w, &e.appearance);
    // SFX-120, SFX-121: written unless the default; `..Default::default()` fills them in.
    let plain_palette = crate::tint::is_default_palette(&e.palette);
    if !plain_palette {
        let p = &e.palette;
        w.line(&format!(
            "palette: Palette {{ amount: {}, seed: {}, age: {}, base: {}, swing: {}, cycles: {}, phase: {} }},",
            f(p.amount),
            f(p.seed),
            f(p.age),
            v3(p.base),
            v3(p.swing),
            v3(p.cycles),
            v3(p.phase)
        ));
    }
    let plain_blackbody = crate::tint::is_default_blackbody(&e.blackbody);
    if !plain_blackbody {
        w.open("blackbody: Blackbody {");
        w.field("amount", &f(e.blackbody.amount));
        prop(w, "temperature", &e.blackbody.temperature);
        w.close("},");
    }
    // SFX-117: written unless the default; `..Default::default()` fills it in otherwise.
    let plain_wave = crate::wave::is_default(&e.wave);
    if !plain_wave {
        let wv = &e.wave;
        w.line(&format!(
            "wave: GlowWave {{ depth: {}, peak: {}, sharpness: {}, rate: {}, radial: {}, \
             turns: {}, center: {}, axis: {} }},",
            f(wv.depth),
            f(wv.peak),
            f(wv.sharpness),
            f(wv.rate),
            f(wv.radial),
            f(wv.turns),
            v3(wv.center),
            v3(wv.axis)
        ));
    }
    if !e.quick.is_neutral() {
        quick(w, &e.quick);
    }
    // SFX-141: written when set.
    if let Some(t) = &e.trigger {
        let event = match t.event {
            TriggerEvent::Birth => "TriggerEvent::Birth".to_string(),
            TriggerEvent::Death => "TriggerEvent::Death".to_string(),
            TriggerEvent::Every { interval } => {
                format!("TriggerEvent::Every {{ interval: {} }}", f(interval))
            }
        };
        w.field(
            "trigger",
            &format!(
                "Some(Trigger {{ parent: {:?}.into(), event: {event}, count: {}, every: {} }})",
                t.parent, t.count, t.every
            ),
        );
    }
    // SFX-189: written when any is on.
    if !e.events.is_off() {
        w.field(
            "events",
            &format!(
                "EmitterEvents {{ birth: {}, death: {}, burst: {} }}",
                e.events.birth, e.events.death, e.events.burst
            ),
        );
    }
    // SFX-191: written when there are any.
    if !e.spawn_effects.is_empty() {
        let rules: Vec<String> = e
            .spawn_effects
            .iter()
            .map(|r| {
                format!(
                    "EffectSpawn {{ on: SpawnOn::{:?}, effect: {:?}.into(), every: {}, limit: {} }}",
                    r.on, r.effect, r.every, r.limit
                )
            })
            .collect();
        w.field("spawn_effects", &format!("vec![{}]", rules.join(", ")));
    }
    // SFX-215: written when on.
    if let Some(r) = &e.obstacles {
        w.field(
            "obstacles",
            &format!(
                "Some(ObstacleResponse {{ push: {}, drag: {}, reach: {} }})",
                f(r.push),
                f(r.drag),
                f(r.reach)
            ),
        );
    }
    // SFX-218: written when on.
    if let Some(b) = &e.bodies {
        w.field(
            "bodies",
            &format!(
                "Some(ParticleBodies {{ radius: {}, restitution: {}, friction: {}, each_other: {} }})",
                f(b.radius),
                f(b.restitution),
                f(b.friction),
                b.each_other
            ),
        );
    }
    if e.enabled
        || e.space == Space::World
        || e.orientation == Vec3::ZERO
        || e.field_space == crate::emitter::FieldSpace::World
        || e.emission == crate::emitter::Emission::Carry
        || e.motion == crate::emitter::Motion::Stepped
        || e.strip == crate::emitter::Strip::Particles
        || e.beam_jitter.is_none()
        || e.simulation == Simulation::Cpu
        || e.trigger.is_none()
        || e.events.is_off()
        || e.spawn_effects.is_empty()
        || e.obstacles.is_none()
        || e.bodies.is_none()
        || e.lod_scale.is_none()
        || e.lod_mode.is_scale()
        || e.animate.is_empty()
        || e.follow.is_empty()
        || e.max_live.is_none()
        || e.quick.is_neutral()
        || plain_distance
        || plain_range
        || plain_response
        || plain_wave
        || plain_palette
        || plain_blackbody
    {
        w.line("..Default::default()");
    }
    w.close("},");
}

fn channel(w: &mut W, c: &CustomChannel) {
    w.open("CustomChannel {");
    w.field("name", &format!("{:?}.into()", c.name));
    prop(w, "value", &c.value);
    w.field("description", &text(&c.description));
    w.close("},");
}

fn appearance(w: &mut W, a: &Appearance) {
    w.open("appearance: Appearance {");
    w.field("look", &format!("{:?}.into()", a.look));
    // SFX-075: the look's numbers when it sets any; the rest from `Default`.
    if !a.params.is_empty() {
        w.open("params: [");
        for (k, v) in &a.params {
            w.line(&format!("({k:?}, {}),", f(*v)));
        }
        w.close("]");
        w.line(".into_iter()");
        w.line(".map(|(k, v)| (k.to_string(), v))");
        w.line(".collect(),");
    }
    let facing = match a.facing {
        Facing::Camera => "Facing::Camera".to_string(),
        Facing::Velocity { stretch } => format!("Facing::Velocity {{ stretch: {} }}", f(stretch)),
        Facing::Ribbon { max_link } => format!("Facing::Ribbon {{ max_link: {} }}", f(max_link)),
        Facing::Axis { normal, local } => {
            format!("Facing::Axis {{ normal: {}, local: {local} }}", v3(normal))
        }
        Facing::Perp { viewing_angle_fade } => format!(
            "Facing::Perp {{ viewing_angle_fade: {} }}",
            f(viewing_angle_fade)
        ),
    };
    w.field("facing", &facing);
    let blend = match a.blend {
        Blend::Add => "Blend::Add",
        Blend::Premultiplied => "Blend::Premultiplied",
        Blend::Alpha => "Blend::Alpha",
    };
    w.field("blend", blend);
    // SFX-124: written when on; `..Default::default()` fills it in otherwise.
    // SFX-177: written when not full.
    // SFX-185: written when not the profile.
    match a.ribbon_uv {
        crate::ribbon::RibbonUv::Profile => {}
        crate::ribbon::RibbonUv::Stretch => w.field("ribbon_uv", "RibbonUv::Stretch"),
        crate::ribbon::RibbonUv::Tile { per_unit } => w.field(
            "ribbon_uv",
            &format!("RibbonUv::Tile {{ per_unit: {} }}", f(per_unit)),
        ),
    }
    // SFX-358: written when on.
    if a.ribbon_lead {
        w.field("ribbon_lead", "true");
    }
    if a.resolution != crate::Resolution::Full {
        w.field("resolution", &format!("Resolution::{:?}", a.resolution));
    }
    // SFX-186: written when on.
    if a.sort != crate::ParticleSort::Off {
        w.field("sort", &format!("ParticleSort::{:?}", a.sort));
    }
    if a.soft != 0.0 {
        w.field("soft", &f(a.soft));
    }
    // SFX-130: written when on.
    if a.lit != 0.0 {
        w.field("lit", &f(a.lit));
    }
    // SFX-143: written when on.
    if a.screen_size {
        w.field("screen_size", "true");
    }
    // SFX-131: written when on.
    if a.rounded != 0.0 {
        w.field("rounded", &f(a.rounded));
    }
    // SFX-152: written when on.
    if !a.near_fade.is_default() {
        w.field(
            "near_fade",
            &format!(
                "NearFade {{ start: {}, length: {} }}",
                f(a.near_fade.start),
                f(a.near_fade.length)
            ),
        );
    }
    // SFX-156..SFX-158: written when not the default.
    if !a.velocity_axis.is_default() {
        let x = &a.velocity_axis;
        let anchor = match x.anchor {
            VelocityAnchor::Centre => "Centre",
            VelocityAnchor::Tail => "Tail",
            VelocityAnchor::Head => "Head",
        };
        let fade = match x.end_on_fade {
            None => "None".to_string(),
            Some(e) => format!(
                "Some(EndOnFade {{ cull: {}, fade: {}, scale: {} }})",
                f(e.cull),
                f(e.fade),
                f(e.scale)
            ),
        };
        let length = match x.length {
            None => "None".to_string(),
            Some(l) => format!(
                "Some(QuadLength {{ ratio: {}, channel: {:?} }})",
                f(l.ratio),
                l.channel
            ),
        };
        w.field(
            "velocity_axis",
            &format!(
                "VelocityAxis {{ world: {}, anchor: VelocityAnchor::{anchor}, end_on_fade: {fade}, length: {length} }}",
                x.world
            ),
        );
    }
    // SFX-209: written when on.
    if let Some(s) = &a.self_shadow {
        let light = match s.light {
            crate::ShadowLight::Direction(v) => format!("ShadowLight::Direction({})", v3(v)),
            crate::ShadowLight::Point(v) => format!("ShadowLight::Point({})", v3(v)),
        };
        w.field(
            "self_shadow",
            &format!(
                "Some(SelfShadow {{ density: {}, light: {light}, cells: {} }})",
                f(s.density),
                s.cells
            ),
        );
    }
    // SFX-342: written when on, each field.
    if let Some(sh) = &a.shade {
        w.open("shade: Some(shade::Shade {");
        w.field("coords", &format!("shade::Coords::{:?}", sh.coords));
        w.open("layers: vec![");
        for l in &sh.layers {
            w.line(&format!(
                "shade::Layer {{ source: shade::Source::{:?}, op: shade::Op::{:?}, scale: {},                  rotate: {}, twist: {}, pan: {}, flow: {}, low: {}, high: {} }},",
                l.source,
                l.op,
                v2(l.scale),
                f(l.rotate),
                f(l.twist),
                v2(l.pan),
                f(l.flow),
                f(l.low),
                f(l.high)
            ));
        }
        w.close("],");
        w.field("seeded", &sh.seeded.to_string());
        let erosion = match &sh.erosion {
            None => "None".to_string(),
            Some(e) => format!(
                "Some(shade::Erosion {{ from: {}, to: {}, ease: shade::Ease::{:?}, softness: {},                  edge: {}, edge_color: {}, solid: {} }})",
                f(e.from),
                f(e.to),
                e.ease,
                f(e.softness),
                f(e.edge),
                v4(e.edge_color),
                e.solid
            ),
        };
        w.field("erosion", &erosion);
        w.field(
            "mask",
            &format!(
                "shade::Mask {{ radial: {}, edge: {}, intersect: {}, fresnel: {}, \
                 fresnel_floor: {} }}",
                f(sh.mask.radial),
                f(sh.mask.edge),
                f(sh.mask.intersect),
                f(sh.mask.fresnel),
                f(sh.mask.fresnel_floor)
            ),
        );
        w.field("steps", &sh.steps.to_string());
        prop(w, "ramp", &sh.ramp);
        w.close("}),");
    }
    // SFX-193: written when set, each field.
    if let Some(m) = &a.mesh {
        w.field(
            "mesh",
            &format!(
                "Some(ParticleMesh {{ shape: MeshShape::{:?}, path: {:?}.into(), scale: {}, \
                 orient: MeshOrient::{:?}, roughness: {}, metallic: {}, emissive: {}, opaque: {}, \
                 scale_jitter: {}, shade_jitter: {}, rock: {}, displace: {}, volume: {}, \
                 surface: Surface {{ segments: {}, \
                 rings: {}, inner: {}, sweep: {}, taper: {} }} }})",
                m.shape,
                m.path,
                v3(m.scale),
                m.orient,
                f(m.roughness),
                f(m.metallic),
                f(m.emissive),
                m.opaque,
                f(m.scale_jitter),
                f(m.shade_jitter),
                // SFX-198.
                match m.rock {
                    None => "None".to_string(),
                    Some(r) => format!(
                        "Some(RockSurface {{ scale: {}, contrast: {}, bumps: {} }})",
                        f(r.scale),
                        f(r.contrast),
                        f(r.bumps)
                    ),
                },
                // SFX-332.
                match m.displace {
                    None => "None".to_string(),
                    Some(d) => format!(
                        "Some(Displace {{ amount: {}, end: {}, scale: {}, octaves: {}, pan: {}, \
                         seeded: {} }})",
                        f(d.amount),
                        f(d.end),
                        f(d.scale),
                        d.octaves,
                        v3(d.pan),
                        d.seeded
                    ),
                },
                // SFX-336.
                match m.volume {
                    None => "None".to_string(),
                    Some(v) => format!(
                        "Some(Volume {{ steps: {}, density: {}, scale: {}, octaves: {}, pan: {}, \
                         coverage: {}, end: {}, edge: {}, lod: {}, seeded: {} }})",
                        v.steps,
                        f(v.density),
                        f(v.scale),
                        v.octaves,
                        v3(v.pan),
                        f(v.coverage),
                        f(v.end),
                        f(v.edge),
                        f(v.lod),
                        v.seeded
                    ),
                },
                // SFX-324.
                m.surface.segments,
                m.surface.rings,
                f(m.surface.inner),
                f(m.surface.sweep),
                f(m.surface.taper),
            ),
        );
    }
    // SFX-125: written when set.
    if !a.texture.is_empty() {
        w.field("texture", &format!("{:?}.into()", a.texture));
    }
    // SFX-132: written when set.
    if !a.texture2.is_empty() {
        w.field("texture2", &format!("{:?}.into()", a.texture2));
    }
    if a.params.is_empty()
        || a.soft == 0.0
        || a.texture.is_empty()
        || a.texture2.is_empty()
        || a.lit == 0.0
        || a.rounded == 0.0
        || !a.screen_size
        || a.near_fade.is_default()
        || a.velocity_axis.is_default()
        || a.resolution == crate::Resolution::Full
        || a.sort == crate::ParticleSort::Off
        || a.ribbon_uv == crate::ribbon::RibbonUv::Profile
        || !a.ribbon_lead
        || a.mesh.is_none()
        || a.self_shadow.is_none()
        || a.shade.is_none()
    {
        w.line("..Default::default()");
    }
    w.close("},");
}

fn light(w: &mut W, l: &LightDef) {
    w.open("LightDef {");
    w.field("offset", &v3(l.offset));
    prop(w, "color", &l.color);
    prop(w, "intensity", &l.intensity);
    prop(w, "range", &l.range);
    w.field("count", &l.count.to_string());
    match &l.spread {
        LightSpread::Point => w.field("spread", "LightSpread::Point"),
        LightSpread::Axis { length } => {
            w.open("spread: LightSpread::Axis {");
            prop(w, "length", length);
            w.close("},");
        }
        LightSpread::Particles { emitter } => w.field(
            "spread",
            &format!("LightSpread::Particles {{ emitter: {emitter} }}"),
        ),
        LightSpread::Emitter {
            emitter,
            shape,
            softness,
            falloff,
            reach,
        } => {
            w.open("spread: LightSpread::Emitter {");
            w.field("emitter", &emitter.to_string());
            let shape = match shape {
                LightShape::Auto => "LightShape::Auto",
                LightShape::Cone => "LightShape::Cone",
                LightShape::Sphere => "LightShape::Sphere",
                LightShape::Disc => "LightShape::Disc",
                LightShape::Tube => "LightShape::Tube",
            };
            w.field("shape", shape);
            prop(w, "softness", softness);
            prop(w, "falloff", falloff);
            w.field("reach", &reach.to_string());
            w.close("},");
        }
        LightSpread::Bins {
            emitter,
            binning,
            weight,
            radius_scale,
        } => {
            w.open("spread: LightSpread::Bins {");
            w.field("emitter", &emitter.to_string());
            w.field(
                "binning",
                match binning {
                    Binning::EqualCount => "Binning::EqualCount",
                    Binning::EqualLength => "Binning::EqualLength",
                },
            );
            w.field(
                "weight",
                match weight {
                    BinWeight::Sum => "BinWeight::Sum",
                    BinWeight::Mean => "BinWeight::Mean",
                },
            );
            w.field("radius_scale", &f(*radius_scale));
            w.close("},");
        }
        LightSpread::PerParticle {
            emitter,
            every,
            radius_scale,
        } => {
            w.open("spread: LightSpread::PerParticle {");
            w.field("emitter", &emitter.to_string());
            w.field("every", &every.to_string());
            w.field("radius_scale", &f(*radius_scale));
            w.close("},");
        }
    }
    prop(w, "radius", &l.radius);
    w.field("smoothing", &f(l.smoothing));
    w.close("},");
}

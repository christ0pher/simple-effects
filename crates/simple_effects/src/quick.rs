//! Simple controls (spec `simple_effects.md` SFX-062..SFX-070): non-destructive modifiers an
//! effect carries for itself and for each emitter ([`Quick`]: colour, brightness, size, length,
//! density, lifetime, light strength), and the named controls a definition declares
//! ([`Control`]: one slider or colour picker mapped onto modifiers or parameter paths).
//!
//! Both are data on the definition, written to its files only when they do something. An
//! instance runs the definition [`bake`] makes of them: the controls applied to a copy, then each
//! modifier folded into that copy's keys (every key of every inner curve, its tangents too), so
//! the definition as authored never changes and neutral values give the very same definition.
//!
//! An instance may hold its own values for the controls ([`ControlValues`], SFX-232): it runs
//! the bake of the definition with those values ([`with_values`]), and instances of one
//! definition with equal values share that bake through a [`BakeCache`] (SFX-234).
//!
//! A control may carry a spread ([`Vary`], SFX-273): each instance rolls one of the effect's
//! variants from its seed ([`variant`]) and runs its controls moved by that variant's share of
//! the spread around the values it is given ([`varied`], SFX-274); `exact` values turn it off.
//!
//! A colour is recoloured at its own peak: it takes the target's hue and saturation and keeps
//! its brightest channel ([`recolor`]), so a picked red reads red at the key's brightness.

use crate::curve::{Curve, Lerp};
use crate::effect::EffectDef;
use crate::param;
use crate::prop::Prop;
use glam::{Vec3, Vec4};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Rec. 709 luminance weights of linear RGB: what the hue turn and the saturation keep.
pub const LUMINANCE: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);

/// The luminance of a linear RGB colour (SFX-063).
pub fn luminance(rgb: Vec3) -> f32 {
    rgb.dot(LUMINANCE)
}

/// The target as a hue at peak 1: `target / max(target)`; `None` for a target without a
/// positive finite channel (SFX-063).
fn unit_hue(target: Vec3) -> Option<Vec3> {
    let m = target.max_element();
    (m > 0.0 && target.is_finite()).then(|| target / m)
}

/// `rgb` recoloured to `target`'s hue and saturation at its own peak (SFX-063): `target /
/// max(target) × max(rgb)` (HSV's value kept: no channel ends above the key's brightest);
/// black for a target without a positive channel.
pub fn recolor(rgb: Vec3, target: Vec3) -> Vec3 {
    match unit_hue(target) {
        Some(h) => h * rgb.max_element(),
        None => Vec3::ZERO,
    }
}

/// [`recolor`]'s derivative at `rgb` along `slope` (what an explicit tangent's slope takes):
/// `target / max(target) × slope[argmax(rgb)]` (the first brightest channel).
pub fn recolor_slope(rgb: Vec3, slope: Vec3, target: Vec3) -> Vec3 {
    match unit_hue(target) {
        Some(h) => h * slope[argmax(rgb)],
        None => Vec3::ZERO,
    }
}

/// The index of the first largest component.
fn argmax(v: Vec3) -> usize {
    let mut i = 0;
    for j in 1..3 {
        if v[j] > v[i] {
            i = j;
        }
    }
    i
}

/// The hard bounds of each modifier, `(min, max)`: [`param::set`] refuses values outside them
/// and [`param::validate`] reports them (SFX-062).
pub mod bounds {
    pub const COLOR: (f32, f32) = (0.0, 100.0);
    pub const STRENGTH: (f32, f32) = (0.0, 1.0);
    pub const HUE: (f32, f32) = (-360.0, 360.0);
    pub const SATURATION: (f32, f32) = (0.0, 10.0);
    pub const FACTOR: (f32, f32) = (0.0, 100.0);
    pub const SHARE: (f32, f32) = (0.0, 1.0);
}

/// Non-destructive modifiers (SFX-062): on the effect (`effect.quick`) they act on every
/// emitter and light layer, on an emitter (`<emitter>.quick`) on that emitter and the light
/// layers that follow it, and the two compose: factors multiply, the emitter's colour applies
/// first and the effect's over it (SFX-065). [`Quick::NEUTRAL`] (the default) changes nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct Quick {
    /// The target colour, linear RGB: every colour key takes its hue and saturation at the
    /// key's own peak (brightest channel), its alpha unchanged (SFX-063), by `color_strength`.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "is_white"))]
    pub color: Vec3,
    /// How far the colours go to `color`: 0 not at all, 1 fully.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "crate::prop::is_zero"))]
    pub color_strength: f32,
    /// A hue rotation in degrees about the grey axis, keeping luminance (after the target colour).
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "crate::prop::is_zero"))]
    pub hue: f32,
    /// A saturation multiplier around each colour's own grey (luminance kept): 0 grey.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "is_one"))]
    pub saturation: f32,
    /// A multiplier on the particles' HDR colour (RGB, not alpha).
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "is_one"))]
    pub brightness: f32,
    /// A multiplier on the particles' size.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "is_one"))]
    pub size: f32,
    /// A multiplier on how far the particles reach (speed × lifetime): the speed takes
    /// `length^(1 − length_lifetime)` and the lifetime `length^length_lifetime`.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "is_one"))]
    pub length: f32,
    /// The share of `length` the lifetime takes instead of the speed, `0..=1` (0: faster
    /// particles; 1: the same speed, living longer).
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "crate::prop::is_zero"))]
    pub length_lifetime: f32,
    /// A multiplier on the emission: the rate and every burst's count.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "is_one"))]
    pub density: f32,
    /// A multiplier on the particles' lifetime.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "is_one"))]
    pub lifetime: f32,
    /// A multiplier on the light layers' intensity.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "is_one"))]
    pub light: f32,
}

#[cfg(feature = "serde")]
fn is_one(x: &f32) -> bool {
    x.to_bits() == 1f32.to_bits()
}

#[cfg(feature = "serde")]
fn is_white(v: &Vec3) -> bool {
    v.to_array().iter().all(is_one)
}

impl Default for Quick {
    fn default() -> Self {
        Quick::NEUTRAL
    }
}

impl Quick {
    /// The modifiers that change nothing.
    pub const NEUTRAL: Quick = Quick {
        color: Vec3::ONE,
        color_strength: 0.0,
        hue: 0.0,
        saturation: 1.0,
        brightness: 1.0,
        size: 1.0,
        length: 1.0,
        length_lifetime: 0.0,
        density: 1.0,
        lifetime: 1.0,
        light: 1.0,
    };

    /// Every field the neutral one's, bit for bit (what a data file and a snippet leave out).
    pub fn is_neutral(&self) -> bool {
        let a = self.fields();
        let b = Quick::NEUTRAL.fields();
        a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
    }

    /// Whether the colours stay as they are: no target strength, no hue turn, saturation 1.
    pub fn keeps_hue(&self) -> bool {
        self.color_strength == 0.0 && self.hue == 0.0 && self.saturation == 1.0
    }

    /// Whether baking changes nothing (the factors 1 and [`Quick::keeps_hue`]).
    pub fn is_identity(&self) -> bool {
        self.keeps_hue()
            && self.brightness == 1.0
            && self.size == 1.0
            && self.length == 1.0
            && self.density == 1.0
            && self.lifetime == 1.0
            && self.light == 1.0
    }

    /// The fields in their declared order (colour as three).
    pub fn fields(&self) -> [f32; 13] {
        [
            self.color.x,
            self.color.y,
            self.color.z,
            self.color_strength,
            self.hue,
            self.saturation,
            self.brightness,
            self.size,
            self.length,
            self.length_lifetime,
            self.density,
            self.lifetime,
            self.light,
        ]
    }

    /// The factor on the start speed: `length^(1 − length_lifetime)` (SFX-064).
    pub fn speed_factor(&self) -> f32 {
        if self.length == 1.0 {
            1.0
        } else {
            self.length.powf(1.0 - self.length_lifetime.clamp(0.0, 1.0))
        }
    }

    /// The factor on the lifetime: `lifetime × length^length_lifetime` (SFX-064).
    pub fn lifetime_factor(&self) -> f32 {
        let share = self.length_lifetime.clamp(0.0, 1.0);
        if self.length == 1.0 || share == 0.0 {
            self.lifetime
        } else {
            self.lifetime * self.length.powf(share)
        }
    }

    /// The colour modifiers on a linear RGB value (SFX-063): the target colour by its strength
    /// (`c + (recolor(c, color) − c) × color_strength`, a lerp toward the recoloured value), the
    /// hue turn, the saturation, then (with `brightness`) the brightness; the result kept
    /// non-negative when one of the first three ran.
    pub fn apply_rgb(&self, rgb: Vec3, brightness: bool) -> Vec3 {
        self.apply_rgb_slope(rgb, Vec3::ZERO, brightness).0
    }

    /// [`Quick::apply_rgb`] on a value and its derivative along `slope` (an explicit tangent's
    /// slope at that value): the recolour by [`recolor_slope`], the hue turn, saturation and
    /// brightness, which are linear, the same on both. The slope is not clamped.
    pub fn apply_rgb_slope(&self, rgb: Vec3, slope: Vec3, brightness: bool) -> (Vec3, Vec3) {
        let (mut c, mut d) = (rgb, slope);
        if self.color_strength != 0.0 {
            let r = recolor(c, self.color);
            let dr = recolor_slope(c, d, self.color);
            (c, d) = if self.color_strength == 1.0 {
                (r, dr)
            } else {
                (
                    c + (r - c) * self.color_strength,
                    d + (dr - d) * self.color_strength,
                )
            };
        }
        if self.hue != 0.0 {
            let (s, co) = self.hue.to_radians().sin_cos();
            let turn = |c: Vec3| {
                let k = Vec3::ONE / 3f32.sqrt();
                let turned = c * co + k.cross(c) * s + k * k.dot(c) * (1.0 - co);
                turned + Vec3::splat(luminance(c) - luminance(turned))
            };
            (c, d) = (turn(c), turn(d));
        }
        if self.saturation != 1.0 {
            let sat = |c: Vec3| {
                let grey = Vec3::splat(luminance(c));
                grey + (c - grey) * self.saturation
            };
            (c, d) = (sat(c), sat(d));
        }
        if !self.keeps_hue() {
            c = c.max(Vec3::ZERO);
        }
        if brightness && self.brightness != 1.0 {
            c *= self.brightness;
            d *= self.brightness;
        }
        (c, d)
    }
}

/// How a control's value moves a target (SFX-066).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum MapMode {
    /// The target times `scale × value + offset`.
    #[default]
    Multiply,
    /// The target over `scale × value + offset` (a faster rate as a shorter time).
    Divide,
    /// The target becomes `scale × value + offset`.
    Set,
}

/// One parameter a control moves (SFX-066): a float parameter's path (a modifier such as
/// `core.quick.length` or any value such as `bolt.facing.stretch`); for a colour control a
/// modifier colour (`effect.quick.color`, `core.quick.color`), which it sets (`scale × value +
/// offset` per component, strength 1) whatever the mode. The presets' colour controls set
/// their emitters' colours, so the effect's colour (`effect.quick.color`) applies over them.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct ControlTarget {
    pub path: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub mode: MapMode,
    #[cfg_attr(feature = "serde", serde(default = "one_f32"))]
    pub scale: f32,
    #[cfg_attr(feature = "serde", serde(default))]
    pub offset: f32,
}

#[cfg(feature = "serde")]
fn one_f32() -> f32 {
    1.0
}

impl ControlTarget {
    /// The target times the control's value.
    pub fn multiply(path: impl Into<String>) -> Self {
        ControlTarget {
            path: path.into(),
            mode: MapMode::Multiply,
            scale: 1.0,
            offset: 0.0,
        }
    }

    /// The target over the control's value.
    pub fn divide(path: impl Into<String>) -> Self {
        ControlTarget {
            mode: MapMode::Divide,
            ..ControlTarget::multiply(path)
        }
    }

    /// The target set to the control's value.
    pub fn set(path: impl Into<String>) -> Self {
        ControlTarget {
            mode: MapMode::Set,
            ..ControlTarget::multiply(path)
        }
    }

    /// `scale × value + offset` instead of the value.
    pub fn scaled(mut self, scale: f32, offset: f32) -> Self {
        self.scale = scale;
        self.offset = offset;
        self
    }

    /// The target's new value from its current one and the control's value.
    pub fn map(&self, current: f32, value: f32) -> f32 {
        let x = self.scale * value + self.offset;
        match self.mode {
            MapMode::Multiply => current * x,
            MapMode::Divide => current / x,
            MapMode::Set => x,
        }
    }
}

/// A control's widget, with its default and current value (SFX-066).
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub enum ControlKind {
    /// A number in `min..=max`.
    Slider {
        min: f32,
        max: f32,
        default: f32,
        value: f32,
    },
    /// A linear RGB colour.
    Color { default: Vec3, value: Vec3 },
}

/// A named control an effect declares (SFX-066): one slider or colour picker, explained, that
/// moves one or several targets. At its default it changes nothing; otherwise [`bake`] applies
/// each target in order (a colour control sets its modifier colours with strength 1).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct Control {
    /// Its name in paths (`control.<name>`): ASCII letters, digits and `_`.
    pub name: String,
    /// A readable name.
    pub title: String,
    /// What it does to the effect.
    #[cfg_attr(feature = "serde", serde(default))]
    pub description: String,
    /// Its unit (`×`, `shots/s`, …); empty for a colour.
    #[cfg_attr(feature = "serde", serde(default))]
    pub unit: String,
    pub kind: ControlKind,
    pub targets: Vec<ControlTarget>,
    /// A slider of whole numbers (SFX-272): its value is rounded half away from zero wherever
    /// it is set. False by default (left out of files).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::prop::is_default")
    )]
    pub whole: bool,
    /// How far each instance's value may lie from the value it is given (SFX-273): none by
    /// default (left out of files).
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vary::is_none")
    )]
    pub vary: Vary,
}

/// A control's spread (SFX-273): how far an instance's value may lie to either side of the
/// value it is given. A slider varies by `amount` (in its own units), a colour control by `hue`
/// (degrees) and `saturation` (a share of the saturation). All 0: no spread.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default, deny_unknown_fields))]
pub struct Vary {
    /// A slider's spread, in its units, to either side.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "crate::prop::is_zero"))]
    pub amount: f32,
    /// A colour's hue spread, degrees to either side (a turn keeping luminance).
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "crate::prop::is_zero"))]
    pub hue: f32,
    /// A colour's saturation spread: the saturation times `1 ± saturation`.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "crate::prop::is_zero"))]
    pub saturation: f32,
}

impl Vary {
    /// No spread.
    pub const NONE: Vary = Vary {
        amount: 0.0,
        hue: 0.0,
        saturation: 0.0,
    };

    /// A slider's spread of `amount` (its units) to either side.
    pub fn amount(amount: f32) -> Self {
        Vary {
            amount,
            ..Vary::NONE
        }
    }

    /// A colour's spread: `hue` degrees and a `saturation` share to either side.
    pub fn color(hue: f32, saturation: f32) -> Self {
        Vary {
            hue,
            saturation,
            ..Vary::NONE
        }
    }

    /// Every field 0 (either zero).
    pub fn is_none(&self) -> bool {
        self.amount == 0.0 && self.hue == 0.0 && self.saturation == 0.0
    }
}

impl Control {
    /// A slider from `min` to `max`, at its `default`.
    pub fn slider(
        name: impl Into<String>,
        title: impl Into<String>,
        (min, max): (f32, f32),
        default: f32,
    ) -> Self {
        Control {
            name: name.into(),
            title: title.into(),
            description: String::new(),
            unit: String::new(),
            kind: ControlKind::Slider {
                min,
                max,
                default,
                value: default,
            },
            targets: Vec::new(),
            whole: false,
            vary: Vary::NONE,
        }
    }

    /// A colour picker at its `default` (linear RGB).
    pub fn color(name: impl Into<String>, title: impl Into<String>, default: Vec3) -> Self {
        Control {
            kind: ControlKind::Color {
                default,
                value: default,
            },
            ..Control::slider(name, title, (0.0, 1.0), 0.0)
        }
    }

    pub fn describe(mut self, text: impl Into<String>) -> Self {
        self.description = text.into();
        self
    }

    pub fn unit(mut self, unit: impl Into<String>) -> Self {
        self.unit = unit.into();
        self
    }

    /// A slider of whole numbers (SFX-272).
    pub fn whole(mut self) -> Self {
        self.whole = true;
        self
    }

    /// The control with `whole` set to `on` (SFX-272); turned on, a slider's min, max, default
    /// and value rounded half away from zero.
    pub fn with_whole(&self, on: bool) -> Self {
        let mut c = self.clone();
        c.whole = on;
        if let (
            true,
            ControlKind::Slider {
                min,
                max,
                default,
                value,
            },
        ) = (on, &mut c.kind)
        {
            for x in [min, max, default, value] {
                *x = x.round();
            }
        }
        c
    }

    /// `x` as this control holds it (SFX-272): rounded half away from zero for a whole slider,
    /// as it is otherwise.
    pub fn held(&self, x: f32) -> f32 {
        if self.whole && matches!(self.kind, ControlKind::Slider { .. }) {
            x.round()
        } else {
            x
        }
    }

    pub fn target(mut self, target: ControlTarget) -> Self {
        self.targets.push(target);
        self
    }

    /// With a spread (SFX-273): [`Vary::amount`] for a slider, [`Vary::color`] for a colour.
    pub fn vary(mut self, vary: Vary) -> Self {
        self.vary = vary;
        self
    }

    /// Whether it has a spread of its kind (SFX-274): a slider an `amount`, a colour a `hue` or
    /// `saturation`.
    pub fn varies(&self) -> bool {
        match self.kind {
            ControlKind::Slider { .. } => self.vary.amount != 0.0,
            ControlKind::Color { .. } => self.vary.hue != 0.0 || self.vary.saturation != 0.0,
        }
    }

    /// Whether it is at its default (and so changes nothing).
    pub fn at_default(&self) -> bool {
        match self.kind {
            ControlKind::Slider { default, value, .. } => value == default,
            ControlKind::Color { default, value } => value == default,
        }
    }

    /// Back to its default.
    pub fn reset(&mut self) {
        match &mut self.kind {
            ControlKind::Slider { default, value, .. } => *value = *default,
            ControlKind::Color { default, value } => *value = *default,
        }
    }
}

/// One instance's value for a named control (SFX-232): a slider's number or a colour
/// control's linear RGB. Compared by its bits, so a value is always equal to itself.
#[derive(Debug, Clone, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ControlValue {
    Slider(f32),
    Color(Vec3),
}

impl ControlValue {
    /// Its kind and bits, for comparing.
    fn bits(&self) -> (u8, [u32; 3]) {
        match *self {
            ControlValue::Slider(x) => (0, [x.to_bits(), 0, 0]),
            ControlValue::Color(c) => (1, [c.x.to_bits(), c.y.to_bits(), c.z.to_bits()]),
        }
    }

    pub fn is_finite(&self) -> bool {
        match *self {
            ControlValue::Slider(x) => x.is_finite(),
            ControlValue::Color(c) => c.is_finite(),
        }
    }
}

impl PartialEq for ControlValue {
    fn eq(&self, other: &Self) -> bool {
        self.bits() == other.bits()
    }
}

impl Eq for ControlValue {}

impl PartialOrd for ControlValue {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ControlValue {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.bits().cmp(&other.bits())
    }
}

/// A colour control's rolled turn (SFX-274): degrees added to the hue of the modifiers it
/// targets and a factor on their saturation, so every colour it governs turns, whether or not
/// the control is at its default. Compared by its bits.
#[derive(Debug, Clone, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Turn {
    pub hue: f32,
    pub saturation: f32,
}

impl Turn {
    /// No turn: hue 0, saturation 1.
    pub const NONE: Turn = Turn {
        hue: 0.0,
        saturation: 1.0,
    };

    fn bits(&self) -> [u32; 2] {
        [self.hue.to_bits(), self.saturation.to_bits()]
    }

    /// Whether it changes nothing.
    pub fn is_none(&self) -> bool {
        self.hue == 0.0 && self.saturation == 1.0
    }
}

impl PartialEq for Turn {
    fn eq(&self, other: &Self) -> bool {
        self.bits() == other.bits()
    }
}

impl Eq for Turn {}

impl PartialOrd for Turn {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Turn {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.bits().cmp(&other.bits())
    }
}

/// One instance's values for its effect's named controls, by name (SFX-232); a control
/// without a value keeps the definition's. With `exact` the instance runs them as they are,
/// without the definition's spreads (SFX-275). [`varied`] adds the colour controls' rolled
/// turns ([`Turn`], SFX-274).
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ControlValues {
    values: BTreeMap<String, ControlValue>,
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "BTreeMap::is_empty")
    )]
    turns: BTreeMap<String, Turn>,
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "crate::prop::is_default")
    )]
    exact: bool,
}

impl ControlValues {
    /// The colour control `name`'s turn (SFX-274).
    pub fn turn(&self, name: &str) -> Option<Turn> {
        self.turns.get(name).copied()
    }

    /// Sets the colour control `name`'s turn (SFX-274).
    pub fn set_turn(&mut self, name: impl Into<String>, turn: Turn) {
        self.turns.insert(name.into(), turn);
    }

    /// The turns in name order.
    pub fn turns(&self) -> impl Iterator<Item = (&str, Turn)> {
        self.turns.iter().map(|(n, t)| (n.as_str(), *t))
    }
    /// No values: the definition's.
    pub fn new() -> Self {
        ControlValues::default()
    }

    /// The same values, run exactly: without the definition's spreads (SFX-275).
    pub fn exact(mut self) -> Self {
        self.exact = true;
        self
    }

    /// Turns the spreads off (`true`) or on again (SFX-275).
    pub fn set_exact(&mut self, exact: bool) {
        self.exact = exact;
    }

    /// Whether the instance runs these values without the definition's spreads (SFX-275).
    pub fn is_exact(&self) -> bool {
        self.exact
    }

    /// With the slider `name` at `value`.
    pub fn slider(mut self, name: impl Into<String>, value: f32) -> Self {
        self.set(name, ControlValue::Slider(value));
        self
    }

    /// With the colour control `name` at `rgb` (linear).
    pub fn color(mut self, name: impl Into<String>, rgb: Vec3) -> Self {
        self.set(name, ControlValue::Color(rgb));
        self
    }

    /// Sets (or replaces) the value of `name`.
    pub fn set(&mut self, name: impl Into<String>, value: ControlValue) {
        self.values.insert(name.into(), value);
    }

    /// Takes the value of `name` away: the definition's again.
    pub fn remove(&mut self, name: &str) -> Option<ControlValue> {
        self.values.remove(name)
    }

    pub fn get(&self, name: &str) -> Option<ControlValue> {
        self.values.get(name).copied()
    }

    /// The values in name order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, ControlValue)> {
        self.values.iter().map(|(n, v)| (n.as_str(), *v))
    }

    /// No values and no turns (exact or not).
    pub fn is_empty(&self) -> bool {
        self.values.is_empty() && self.turns.is_empty()
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }
}

impl<S: Into<String>> FromIterator<(S, ControlValue)> for ControlValues {
    fn from_iter<I: IntoIterator<Item = (S, ControlValue)>>(iter: I) -> Self {
        ControlValues {
            values: iter.into_iter().map(|(n, v)| (n.into(), v)).collect(),
            turns: BTreeMap::new(),
            exact: false,
        }
    }
}

/// Why a value of [`ControlValues`] does nothing (SFX-232).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ControlIssueKind {
    /// The definition has no control of that name.
    Unknown,
    /// A colour for a slider, or a number for a colour control.
    WrongKind,
    /// Not a finite number.
    NotFinite,
}

/// A value that does nothing, and why (SFX-232).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ControlIssue {
    pub name: String,
    pub kind: ControlIssueKind,
}

impl std::fmt::Display for ControlIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.kind {
            ControlIssueKind::Unknown => write!(f, "no control named `{}`", self.name),
            ControlIssueKind::WrongKind => write!(
                f,
                "the value for `{}` is of the other kind (a slider takes a number, a colour \
                 control a colour)",
                self.name
            ),
            ControlIssueKind::NotFinite => {
                write!(f, "the value for `{}` is not finite", self.name)
            }
        }
    }
}

/// `x` brought into `min..=max` by comparisons alone (SFX-232): `x` itself, bit for bit, when
/// it is not outside (so a `-0.0` stays one: `f32::max` may give either zero), and no panic
/// for a range that does not rise (which `validate` reports; `f32::clamp` would).
fn into(x: f32, min: f32, max: f32) -> f32 {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

/// The control's kind with `value` as its value (SFX-232): a slider's clamped into its range,
/// a colour's components into [`bounds::COLOR`]; none for a value of the other kind or one
/// that is not finite.
fn valued(c: &Control, value: ControlValue) -> Option<ControlKind> {
    if !value.is_finite() {
        return None;
    }
    match (c.kind, value) {
        (
            ControlKind::Slider {
                min, max, default, ..
            },
            ControlValue::Slider(x),
        ) => Some(ControlKind::Slider {
            min,
            max,
            default,
            // SFX-272: a whole slider's value clamped, then rounded.
            value: c.held(into(x, min, max)),
        }),
        (ControlKind::Color { default, .. }, ControlValue::Color(c)) => Some(ControlKind::Color {
            default,
            value: Vec3::new(
                into(c.x, bounds::COLOR.0, bounds::COLOR.1),
                into(c.y, bounds::COLOR.0, bounds::COLOR.1),
                into(c.z, bounds::COLOR.0, bounds::COLOR.1),
            ),
        }),
        _ => None,
    }
}

/// A control's current value, for comparing by bits.
fn value_of(kind: &ControlKind) -> ControlValue {
    match *kind {
        ControlKind::Slider { value, .. } => ControlValue::Slider(value),
        ControlKind::Color { value, .. } => ControlValue::Color(value),
    }
}

/// `def` with each control `values` names at that value (SFX-232): a slider's clamped into its
/// range, a colour's components into [`bounds::COLOR`]. None when no control's value changes
/// (no values, only ones [`value_issues`] reports, or each the definition's bit for bit).
pub fn with_values(def: &EffectDef, values: &ControlValues) -> Option<EffectDef> {
    if values.is_empty() {
        return None;
    }
    let mut out: Option<EffectDef> = None;
    for (i, c) in def.controls.iter().enumerate() {
        let Some(kind) = values.get(&c.name).and_then(|v| valued(c, v)) else {
            continue;
        };
        if value_of(&kind) != value_of(&c.kind) {
            out.get_or_insert_with(|| def.clone()).controls[i].kind = kind;
        }
    }
    // SFX-274: a colour control's turn on the hue and saturation of each modifier it targets,
    // in order; SFX-348: as one batch of sets, flushed before a read.
    let mut sets: Vec<ControlSet> = Vec::new();
    for (name, turn) in values.turns() {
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
            let (hue, saturation) = (format!("{at}.hue"), format!("{at}.saturation"));
            // Turned only where both are: a set of modifiers always has both (or, unknown,
            // neither), anything else is read first.
            if !at.ends_with(".quick") {
                set_each(d, &mut sets);
                if param::get_in(d, &hue).is_none() || param::get_in(d, &saturation).is_none() {
                    continue;
                }
            }
            let (dh, k) = (turn.hue, turn.saturation);
            sets.push((
                hue.into(),
                Box::new(move |h| into(h + dh, bounds::HUE.0, bounds::HUE.1)),
            ));
            sets.push((
                saturation.into(),
                Box::new(move |s| into(s * k, bounds::SATURATION.0, bounds::SATURATION.1)),
            ));
        }
    }
    if let Some(d) = out.as_mut() {
        set_each(d, &mut sets);
    }
    out
}

/// The values that do nothing with `def`, in name order (SFX-232): no control of that name, a
/// value of the other kind, or one that is not finite.
pub fn value_issues(def: &EffectDef, values: &ControlValues) -> Vec<ControlIssue> {
    values
        .iter()
        .filter_map(|(name, v)| {
            let kind = match def.controls.iter().find(|c| c.name == name) {
                None => ControlIssueKind::Unknown,
                Some(c) if valued(c, v).is_some() => return None,
                Some(c)
                    if matches!(
                        (&c.kind, v),
                        (ControlKind::Slider { .. }, ControlValue::Slider(_))
                            | (ControlKind::Color { .. }, ControlValue::Color(_))
                    ) =>
                {
                    ControlIssueKind::NotFinite
                }
                Some(_) => ControlIssueKind::WrongKind,
            };
            Some(ControlIssue {
                name: name.to_string(),
                kind,
            })
        })
        .collect()
}

/// How many variants an effect's instances take by default (SFX-273).
pub const DEFAULT_VARIANTS: u32 = 4;

/// The most variants an effect may have (SFX-273).
pub const MAX_VARIANTS: u32 = 64;

/// The salt of the variant's hash ("vary"), so it is no other hash of the seed (SFX-274).
const VARY_SALT: u32 = 0x7661_7279;

/// Whether some control of `def` has a spread of its kind (SFX-274).
pub fn varies(def: &EffectDef) -> bool {
    def.controls.iter().any(Control::varies)
}

/// The variant an instance of `def` with `seed` and `values` runs (SFX-274): none when the
/// values are exact or nothing varies, else a hash of the seed modulo the effect's variants
/// (drawn from no generator).
pub fn variant(def: &EffectDef, seed: u64, values: &ControlValues) -> Option<u32> {
    use crate::rng::hash_u32;
    if values.is_exact() || !varies(def) {
        return None;
    }
    let (lo, hi) = (seed as u32, (seed >> 32) as u32);
    Some(hash_u32(hash_u32(lo ^ VARY_SALT) ^ hi) % variants_of(def))
}

/// The definition's variants, `1..=MAX_VARIANTS` (`validate` refuses others).
fn variants_of(def: &EffectDef) -> u32 {
    def.variants.clamp(1, MAX_VARIANTS)
}

/// FNV-1a over `bytes`, 32 bits: a stable hash of a control's name.
fn fnv1a32(bytes: &[u8]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in bytes {
        h ^= u32::from(*b);
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

/// The part of a control a share of its spread is for (SFX-274).
pub mod part {
    /// A slider's amount.
    pub const AMOUNT: u32 = 0;
    /// A colour's hue.
    pub const HUE: u32 = 1;
    /// A colour's saturation.
    pub const SATURATION: u32 = 2;
}

/// The share of its spread, `-1..=1`, that variant `variant` of `variants` takes for `part` of
/// the control `name` (SFX-274): 0 for one variant; else the `k`th of `variants` evenly spaced
/// shares from −1 to 1, `k` the variant's place in a Fisher–Yates shuffle keyed by the name and
/// part, so each share is taken by exactly one variant.
pub fn level(name: &str, part: u32, variant: u32, variants: u32) -> f32 {
    use crate::rng::hash_u32;
    let n = variants.clamp(1, MAX_VARIANTS);
    if n <= 1 {
        return 0.0;
    }
    let key = fnv1a32(name.as_bytes()) ^ hash_u32(part);
    let mut order: Vec<u32> = (0..n).collect();
    for i in (1..n).rev() {
        let j = hash_u32(key ^ hash_u32(i)) % (i + 1);
        order.swap(i as usize, j as usize);
    }
    let k = order[(variant % n) as usize];
    -1.0 + 2.0 * k as f32 / (n - 1) as f32
}

/// A slider's value rolled for `variant` of `variants` around `centre` (SFX-274).
fn rolled(c: &Control, centre: f32, (min, max): (f32, f32), variant: u32, variants: u32) -> f32 {
    let u = level(&c.name, part::AMOUNT, variant, variants);
    c.held(into(centre + c.vary.amount * u, min, max))
}

/// A colour control's turn rolled for `variant` of `variants` (SFX-274).
fn turned(c: &Control, variant: u32, variants: u32) -> Turn {
    let share = |p| level(&c.name, p, variant, variants);
    Turn {
        hue: c.vary.hue * share(part::HUE),
        saturation: 1.0 + c.vary.saturation * share(part::SATURATION),
    }
}

/// The values an instance of `def` with `seed` and `values` runs (SFX-274): `values` (not
/// exact), and with a [`variant`] each slider with a spread at its value rolled around its
/// centre (the instance's value for it as [`with_values`] takes it, else the definition's),
/// each colour control with a spread with its rolled [`Turn`].
pub fn varied(def: &EffectDef, seed: u64, values: &ControlValues) -> ControlValues {
    let mut out = values.clone();
    out.exact = false;
    let Some(v) = variant(def, seed, values) else {
        return out;
    };
    let n = variants_of(def);
    for c in def.controls.iter().filter(|c| c.varies()) {
        let centre = values
            .get(&c.name)
            .and_then(|x| valued(c, x))
            .unwrap_or(c.kind);
        match centre {
            ControlKind::Slider {
                min, max, value, ..
            } => out.set(
                c.name.clone(),
                ControlValue::Slider(rolled(c, value, (min, max), v, n)),
            ),
            ControlKind::Color { .. } => out.set_turn(c.name.clone(), turned(c, v, n)),
        }
    }
    out
}

/// The definition an instance of `def` with `values` runs and its burst factors (SFX-067,
/// SFX-232): the bake of [`with_values`]; `def` itself when nothing is to bake.
pub fn running(def: &Arc<EffectDef>, values: &ControlValues) -> (Arc<EffectDef>, Vec<f32>) {
    match with_values(def, values) {
        Some(valued) => baked_owned(valued),
        None => baked(def),
    }
}

/// [`baked`] of a definition no one else holds: baked as it is, with no copy.
fn baked_owned(def: EffectDef) -> (Arc<EffectDef>, Vec<f32>) {
    if is_plain(&def) {
        let n = def.emitters.len();
        (Arc::new(def), vec![1.0; n])
    } else {
        let b = bake_into(def);
        (Arc::new(b.def), b.burst_scale)
    }
}

/// The definition an instance runs and its burst factors: `def` itself when nothing is to bake
/// (SFX-067).
fn baked(def: &Arc<EffectDef>) -> (Arc<EffectDef>, Vec<f32>) {
    if is_plain(def) {
        (def.clone(), vec![1.0; def.emitters.len()])
    } else {
        let b = bake(def);
        (Arc::new(b.def), b.burst_scale)
    }
}

/// The most bakes a [`BakeCache`] keeps that no instance runs any more (SFX-234).
pub const MAX_IDLE_BAKES: usize = 64;

/// One shared bake: the definition it was made of (kept, so its address names nothing else),
/// what an instance runs, and when it was last asked for.
#[derive(Debug, Clone)]
struct BakeEntry {
    _def: Arc<EffectDef>,
    run: Arc<EffectDef>,
    burst_scale: Vec<f32>,
    used: u64,
}

/// The bakes instances share (SFX-234): one per definition (by its `Arc`) and control values.
/// It only saves work and memory: an instance made through it is the instance made without.
#[derive(Debug, Clone, Default)]
pub struct BakeCache {
    /// By the definition's address, then the values.
    entries: BTreeMap<usize, BTreeMap<ControlValues, BakeEntry>>,
    tick: u64,
    bakes: u64,
}

impl BakeCache {
    pub fn new() -> Self {
        BakeCache::default()
    }

    /// What an instance of `def` with `values` runs ([`running`]), shared: the same `Arc` for
    /// the same definition and equal values; the definition's own, with no entry, when nothing
    /// bakes.
    pub fn get(
        &mut self,
        def: &Arc<EffectDef>,
        values: &ControlValues,
    ) -> (Arc<EffectDef>, Vec<f32>) {
        let plain = is_plain(def);
        if values.is_empty() && plain {
            return (def.clone(), vec![1.0; def.emitters.len()]);
        }
        self.tick += 1;
        let key = Arc::as_ptr(def) as usize;
        if let Some(e) = self.entries.get_mut(&key).and_then(|m| m.get_mut(values)) {
            e.used = self.tick;
            return (e.run.clone(), e.burst_scale.clone());
        }
        let Some(valued) = with_values(def, values) else {
            // Values that change nothing: the definition's own bake (or itself).
            return if values.is_empty() {
                self.insert(key, def, values, baked(def))
            } else {
                self.get(def, &ControlValues::default())
            };
        };
        let made = baked_owned(valued);
        self.insert(key, def, values, made)
    }

    fn insert(
        &mut self,
        key: usize,
        def: &Arc<EffectDef>,
        values: &ControlValues,
        (run, burst_scale): (Arc<EffectDef>, Vec<f32>),
    ) -> (Arc<EffectDef>, Vec<f32>) {
        self.bakes += 1;
        self.trim();
        self.entries.entry(key).or_default().insert(
            values.clone(),
            BakeEntry {
                _def: def.clone(),
                run: run.clone(),
                burst_scale: burst_scale.clone(),
                used: self.tick,
            },
        );
        (run, burst_scale)
    }

    /// Drops the entries no instance runs beyond the [`MAX_IDLE_BAKES`] used last.
    fn trim(&mut self) {
        let mut idle: Vec<(u64, usize, ControlValues)> = Vec::new();
        for (key, by_values) in &self.entries {
            for (values, e) in by_values {
                if Arc::strong_count(&e.run) == 1 {
                    idle.push((e.used, *key, values.clone()));
                }
            }
        }
        if idle.len() <= MAX_IDLE_BAKES {
            return;
        }
        idle.sort();
        let drop = idle.len() - MAX_IDLE_BAKES;
        for (_, key, values) in idle.into_iter().take(drop) {
            if let Some(by_values) = self.entries.get_mut(&key) {
                by_values.remove(&values);
                if by_values.is_empty() {
                    self.entries.remove(&key);
                }
            }
        }
    }

    /// The bakes it holds.
    pub fn len(&self) -> usize {
        self.entries.values().map(BTreeMap::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// How many bakes it has made so far.
    pub fn bakes(&self) -> u64 {
        self.bakes
    }
}

/// A definition as an instance runs it (SFX-067): [`bake`]'s copy and the factor on each
/// emitter's burst counts.
#[derive(Debug, Clone, PartialEq)]
pub struct Baked {
    pub def: EffectDef,
    /// Per emitter, the composed density (bursts' counts are whole, so it applies at emission).
    pub burst_scale: Vec<f32>,
}

/// Whether [`bake`] would return the definition itself: no control off its default, every
/// modifier an identity.
pub fn is_plain(def: &EffectDef) -> bool {
    def.controls.iter().all(Control::at_default)
        && def.quick.is_identity()
        && def.emitters.iter().all(|e| e.quick.is_identity())
}

/// The definition an instance runs (SFX-067): `def`'s controls applied to a copy in order
/// (each off its default), then the copy's modifiers folded into its keys: per emitter the
/// emitter's then the effect's colour on every colour key (alpha kept), the brightness, size,
/// speed, lifetime and rate factors on their keys; per light layer the colour of the emitter it
/// follows (if any) then the effect's on its colour keys, and the light factors on its
/// intensity. The copy's controls are emptied and its modifiers neutral. A neutral definition
/// comes back equal, bit for bit. A control target that does not apply is skipped
/// ([`param::validate`] reports it).
pub fn bake(def: &EffectDef) -> Baked {
    bake_into(def.clone())
}

/// [`bake`] of `out` itself, with no copy.
fn bake_into(mut out: EffectDef) -> Baked {
    let controls = std::mem::take(&mut out.controls);
    apply_controls(&mut out, &controls);
    let effect = out.quick;
    for l in out.lights.iter_mut() {
        let own = l
            .spread
            .emitter()
            .and_then(|e| out.emitters.get(e))
            .map(|e| e.quick);
        let chain: Vec<Quick> = own.into_iter().chain([effect]).collect();
        if chain.iter().any(|q| !q.keeps_hue()) {
            map_prop(&mut l.color, |v, d| apply_chain(&chain, v, d, false));
        }
        let light: f32 = chain.iter().map(|q| q.light).product();
        scale_prop(&mut l.intensity, light);
    }
    let mut burst_scale = Vec::with_capacity(out.emitters.len());
    for e in out.emitters.iter_mut() {
        let chain = [e.quick, effect];
        if chain.iter().any(|q| !q.keeps_hue() || q.brightness != 1.0) {
            map_prop(&mut e.color, |v: Vec4, d: Option<Vec4>| {
                let (c, s) = apply_chain(&chain, v.truncate(), d.map(Vec4::truncate), true);
                (c.extend(v.w), s.map(|s| s.extend(d.map_or(0.0, |d| d.w))))
            });
        }
        scale_prop(&mut e.size, e.quick.size * effect.size);
        scale_prop(&mut e.speed, e.quick.speed_factor() * effect.speed_factor());
        scale_prop(
            &mut e.lifetime,
            e.quick.lifetime_factor() * effect.lifetime_factor(),
        );
        let density = e.quick.density * effect.density;
        scale_prop(&mut e.rate, density);
        // SFX-064: a trail's particles per unit travelled are a count too.
        scale_prop(&mut e.per_distance, density);
        burst_scale.push(density);
        e.quick = Quick::NEUTRAL;
    }
    out.quick = Quick::NEUTRAL;
    Baked {
        def: out,
        burst_scale,
    }
}

/// The colour chain on one RGB value and its slope (if any), in order.
fn apply_chain(
    chain: &[Quick],
    rgb: Vec3,
    slope: Option<Vec3>,
    brightness: bool,
) -> (Vec3, Option<Vec3>) {
    let mut c = rgb;
    let mut d = slope;
    for q in chain {
        let (nc, nd) = q.apply_rgb_slope(c, d.unwrap_or(Vec3::ZERO), brightness);
        c = nc;
        d = d.map(|_| nd);
    }
    (c, d)
}

/// A set a control makes: its path and the new value from the current one.
type ControlSet<'a> = (std::borrow::Cow<'a, str>, Box<dyn Fn(f32) -> f32 + 'a>);

/// Applies each of `controls` off its default to `def`, in order, each target in order as
/// [`param::set_by`] does (refusals skipped): a slider's target mapped from its current value, a
/// colour's components set and its strength 1. All through one [`param::set_all`] (SFX-348).
fn apply_controls(def: &mut EffectDef, controls: &[Control]) {
    let mut sets: Vec<ControlSet> = Vec::new();
    for c in controls.iter().filter(|c| !c.at_default()) {
        for t in &c.targets {
            match c.kind {
                ControlKind::Slider { value, .. } => sets.push((
                    t.path.as_str().into(),
                    Box::new(move |current| t.map(current, value)),
                )),
                ControlKind::Color { value, .. } => {
                    for (i, comp) in ["r", "g", "b"].iter().enumerate() {
                        let v = t.scale * value[i] + t.offset;
                        sets.push((format!("{}.{comp}", t.path).into(), Box::new(move |_| v)));
                    }
                    sets.push((format!("{}_strength", t.path).into(), Box::new(|_| 1.0)));
                }
            }
        }
    }
    set_each(def, &mut sets);
}

/// `sets` applied to `def` by one [`param::set_all`], and emptied.
fn set_each(def: &mut EffectDef, sets: &mut Vec<ControlSet>) {
    if sets.is_empty() {
        return;
    }
    param::set_all(
        def,
        sets.iter()
            .map(|(path, value)| (path.as_ref(), value.as_ref() as &dyn Fn(f32) -> f32)),
    );
    sets.clear();
}

/// Every key value of `p` (each inner curve's too) through `map(value, None)`, a key with
/// explicit tangents through `map(value, Some(slope))` once per slope (the value from the
/// first); the tables rebuilt.
pub(crate) fn map_prop<T: Lerp>(p: &mut Prop<T>, map: impl Fn(T, Option<T>) -> (T, Option<T>)) {
    let curve = |c: &mut Curve<T>| {
        for k in c.keys_mut().iter_mut() {
            let v = k.value;
            match k.tangents.as_mut() {
                Some(t) => {
                    let (nv, i) = map(v, Some(t.in_slope));
                    let (_, o) = map(v, Some(t.out_slope));
                    k.value = nv;
                    t.in_slope = i.unwrap_or(t.in_slope);
                    t.out_slope = o.unwrap_or(t.out_slope);
                }
                None => k.value = map(v, None).0,
            }
        }
        c.rebake();
    };
    match p {
        Prop::Const(v) => *v = map(*v, None).0,
        Prop::Curve { curve: c, .. } => curve(c),
        Prop::Curve2 { curves, .. } => {
            for (_, c) in curves.curves_mut().iter_mut() {
                curve(c);
            }
        }
    }
}

/// Every key of `p` times `k` (nothing for `k == 1`).
fn scale_prop<T: Lerp>(p: &mut Prop<T>, k: f32) {
    if k != 1.0 {
        map_prop(p, |v, d| (v * k, d.map(|d| d * k)));
    }
}

/// A colour value a curve holds: its RGB, and the value with other RGB (alpha kept).
pub trait Rgb: Lerp {
    fn rgb(self) -> Vec3;
    fn with_rgb(self, rgb: Vec3) -> Self;
}

impl Rgb for Vec3 {
    fn rgb(self) -> Vec3 {
        self
    }
    fn with_rgb(self, rgb: Vec3) -> Self {
        rgb
    }
}

impl Rgb for Vec4 {
    fn rgb(self) -> Vec3 {
        self.truncate()
    }
    fn with_rgb(self, rgb: Vec3) -> Self {
        rgb.extend(self.w)
    }
}

/// Recolours every key of a colour property (every inner curve's) to `target` at the key's own
/// peak, alpha kept (SFX-068): an edit of the definition, not a modifier.
pub fn recolor_prop<T: Rgb>(p: &mut Prop<T>, target: Vec3) {
    map_prop(p, |v, d| {
        (
            v.with_rgb(recolor(v.rgb(), target)),
            d.map(|d| d.with_rgb(recolor_slope(v.rgb(), d.rgb(), target))),
        )
    });
}

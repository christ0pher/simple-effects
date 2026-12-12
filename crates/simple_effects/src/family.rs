//! Two styles of an effect (spec `docs/spec.md` SFX-327, SFX-328): an effect's particles
//! version and its shader version form a family (`EffectDef::family`, `EffectDef::style`) that
//! keeps one contract, so a game plays either under the same controls.

use crate::effect::{EffectDef, Style};
use crate::quick::ControlKind;
use std::collections::BTreeMap;

/// The styles' names in the parameter tree, in [`Style`]'s order.
pub const STYLES: &[&str] = &["particles", "shader"];

/// The styles in [`STYLES`]' order.
pub const STYLE_LIST: [Style; 2] = [Style::Particles, Style::Shader];

/// How far apart two versions' durations may be: this many seconds, or this share of the
/// longer, whichever is more (SFX-328).
pub const DURATION_SLACK: f32 = 0.25;
pub const DURATION_SHARE: f32 = 0.1;

/// The definitions grouped by family name (in name order), each family's versions by style
/// (SFX-327).
pub fn versions<'a>(
    defs: impl IntoIterator<Item = &'a EffectDef>,
) -> BTreeMap<String, BTreeMap<Style, Vec<&'a EffectDef>>> {
    let mut out: BTreeMap<String, BTreeMap<Style, Vec<&EffectDef>>> = BTreeMap::new();
    for d in defs {
        out.entry(d.family_name().to_string())
            .or_default()
            .entry(d.style)
            .or_default()
            .push(d);
    }
    out
}

/// What is wrong with the families of `defs` (SFX-327): two versions of one style in a family
/// (`NAME.style`), and a family named after an effect that is not its particles version
/// (`NAME.family`). `(path, message)` pairs, in name order.
pub fn problems<'a>(defs: impl IntoIterator<Item = &'a EffectDef>) -> Vec<(String, String)> {
    let defs: Vec<&EffectDef> = defs.into_iter().collect();
    let by_name: BTreeMap<&str, &EffectDef> = defs.iter().map(|d| (d.name.as_str(), *d)).collect();
    let mut out = Vec::new();
    for (family, styles) in versions(defs.iter().copied()) {
        for (style, list) in &styles {
            if list.len() > 1 {
                let names: Vec<&str> = list.iter().map(|d| d.name.as_str()).collect();
                for d in list.iter().skip(1) {
                    out.push((
                        format!("{}.style", d.name),
                        format!(
                            "family `{family}` has {} {} versions ({})",
                            list.len(),
                            STYLES[style.index()],
                            names.join(", ")
                        ),
                    ));
                }
            }
        }
        // A family named after an effect: that effect is its particles version (of this
        // family, not of another).
        if let Some(named) = by_name.get(family.as_str())
            && (named.style != Style::Particles || named.family_name() != family)
        {
            for list in styles.values() {
                for d in list {
                    if d.name != family {
                        out.push((
                            format!("{}.family", d.name),
                            format!(
                                "the family `{family}` is the name of a {} version of the \
                                 family `{}`, not of its particles version",
                                STYLES[named.style.index()],
                                named.family_name()
                            ),
                        ));
                    }
                }
            }
        }
    }
    out.sort();
    out
}

/// How the versions `a` and `b` of a family break its contract (SFX-328, pure): their
/// controls (names in order, kinds, a slider's range, default and whole numbers, a colour's
/// default), their looping and their durations. Empty when either can stand in for the other.
pub fn contract(a: &EffectDef, b: &EffectDef) -> Vec<String> {
    let mut out = Vec::new();
    let names = |d: &EffectDef| {
        d.controls
            .iter()
            .map(|c| c.name.clone())
            .collect::<Vec<_>>()
    };
    if names(a) != names(b) {
        out.push(format!(
            "controls differ: `{}` has [{}], `{}` has [{}]",
            a.name,
            names(a).join(", "),
            b.name,
            names(b).join(", ")
        ));
    } else {
        for (x, y) in a.controls.iter().zip(&b.controls) {
            let same = match (&x.kind, &y.kind) {
                (
                    ControlKind::Slider {
                        min: n1,
                        max: m1,
                        default: d1,
                        ..
                    },
                    ControlKind::Slider {
                        min: n2,
                        max: m2,
                        default: d2,
                        ..
                    },
                ) => n1 == n2 && m1 == m2 && d1 == d2 && x.whole == y.whole,
                (
                    ControlKind::Color { default: d1, .. },
                    ControlKind::Color { default: d2, .. },
                ) => d1 == d2,
                _ => false,
            };
            if !same {
                out.push(format!(
                    "control `{}` differs in kind, range, default or whole numbers",
                    x.name
                ));
            }
        }
    }
    match (a.duration, b.duration) {
        (None, None) => {}
        (Some(x), Some(y)) => {
            let slack = DURATION_SLACK.max(DURATION_SHARE * x.max(y));
            if (x - y).abs() > slack {
                out.push(format!(
                    "durations {x} s and {y} s are more than {slack} s apart"
                ));
            }
        }
        _ => out.push(format!(
            "`{}` {} and `{}` {}",
            a.name,
            if a.duration.is_none() {
                "loops"
            } else {
                "ends"
            },
            b.name,
            if b.duration.is_none() {
                "loops"
            } else {
                "ends"
            }
        )),
    }
    out
}

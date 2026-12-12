//! Lints for an effect definition (spec `simple_effects.md` SFX-306): the mistakes that are easy
//! to make and hard to see (an emitter that never draws, a pool that fills, a one-shot that
//! never ends, a control that changes nothing), each a finding with a reason and what to change.
//! The static lints read the definition; the others read headless runs ([`crate::stats`]).
//! Pure and deterministic.

use crate::effect::EffectDef;
use crate::quick::{ControlKind, ControlValue, ControlValues};
use crate::stats::{self, RunConfig, Stats, peak, peak4};
use glam::Vec3;

/// How much a finding matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Probably a mistake: the effect does not do what its data says.
    Warning,
    /// Worth a look; often intended.
    Note,
}

impl Severity {
    pub fn name(self) -> &'static str {
        match self {
            Severity::Warning => "warning",
            Severity::Note => "note",
        }
    }
}

/// One finding (SFX-306).
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    /// The lint's name ([`LINTS`]).
    pub lint: &'static str,
    pub severity: Severity,
    /// The parameter path or the part it is about (`core`, `core.capacity`, `control.size`,
    /// `effect.description`).
    pub path: String,
    /// What is wrong, with the numbers that show it.
    pub message: String,
    /// What to change.
    pub fix: String,
}

/// Every lint: its name, severity and what it finds.
pub const LINTS: &[(&str, Severity, &str)] = &[
    (
        "nothing_drawn",
        Severity::Warning,
        "An enabled emitter draws nothing in a run at full intensity.",
    ),
    (
        "invisible",
        Severity::Warning,
        "An enabled emitter's size or alpha is never above 0.",
    ),
    (
        "pool_full",
        Severity::Warning,
        "An emitter's pool is full: births are refused.",
    ),
    (
        "never_ends",
        Severity::Warning,
        "A one-shot is not over after its duration and its longest life.",
    ),
    (
        "late_burst",
        Severity::Warning,
        "A burst is timed at or after the effect's duration: it never fires.",
    ),
    (
        "unknown_look_param",
        Severity::Warning,
        "A look parameter the look does not have: it is ignored.",
    ),
    (
        "dead_control",
        Severity::Warning,
        "A control that changes nothing drawn at either end of its range.",
    ),
    (
        "loop_empties",
        Severity::Note,
        "A loop (no duration) has no particles left at the end of its run.",
    ),
    (
        "below_floor",
        Severity::Note,
        "Most of an emitter's particles are below the floor.",
    ),
    (
        "hot_colour",
        Severity::Note,
        "A colour far brighter than the exposure's white: it blooms to white.",
    ),
    (
        "look_param_range",
        Severity::Note,
        "A look parameter far outside its typical range.",
    ),
    (
        "missing_text",
        Severity::Note,
        "A description or provenance is empty.",
    ),
    (
        "needs_motion",
        Severity::Note,
        "An emitter that draws only when the effect moves (it emits by distance, or is a trail): it drew nothing standing still.",
    ),
    (
        "volume_unshaded",
        Severity::Warning,
        "A mesh with a volume but no shade stack: the volume is not drawn (SFX-336).",
    ),
    (
        "volume_mesh",
        Severity::Warning,
        "A volume on a mesh that cannot hold its ball (not a globe or a cube): it draws nothing (SFX-336).",
    ),
    (
        "idle_control",
        Severity::Note,
        "A control whose targets' emitters drew nothing in the baseline run: it may act once they draw.",
    ),
];

/// A colour component above this is [`LINTS`]' `hot_colour`.
pub const HOT: f32 = 64.0;
/// The share of particle-steps below the floor that is `below_floor`.
pub const BELOW_SHARE: f32 = 0.5;

/// How the lints run.
#[derive(Debug, Clone, PartialEq)]
pub struct LintConfig {
    /// The main run (the definition's own length by default).
    pub run: RunConfig,
    /// Whether to run each control at the ends of its range (`dead_control`): two runs a
    /// control.
    pub controls: bool,
}

/// The motion `LintConfig::of` gives an effect with an emitter that emits by distance: 4 units a
/// second along +Z (the way an effect faces when it emits backward along -Z).
pub const MOTION: Vec3 = Vec3::new(0.0, 0.0, 4.0);

impl LintConfig {
    /// The definition's own run, moving at [`MOTION`] when an emitter needs motion
    /// ([`needs_motion`]), with the controls tried.
    pub fn of(def: &EffectDef) -> Self {
        let mut run = RunConfig::of(def);
        if (0..def.emitters.len()).any(|e| needs_motion(def, e)) {
            run.motion = MOTION;
        }
        LintConfig {
            run,
            controls: true,
        }
    }
}

fn find(lint: &'static str, path: impl Into<String>, message: String, fix: String) -> Finding {
    let severity = LINTS
        .iter()
        .find(|(n, _, _)| *n == lint)
        .map(|(_, s, _)| *s);
    debug_assert!(severity.is_some(), "{lint} is not in LINTS");
    let severity = severity.unwrap_or(Severity::Note);
    Finding {
        lint,
        severity,
        path: path.into(),
        message,
        fix,
    }
}

/// The lints that read only the definition.
pub fn static_lints(def: &EffectDef) -> Vec<Finding> {
    let mut out = Vec::new();
    if def.description.trim().is_empty() {
        out.push(find(
            "missing_text",
            "effect.description",
            "the effect has no description".into(),
            "ctl text effect.description \"…\": what it is, how long, what its controls do".into(),
        ));
    }
    if def.provenance.trim().is_empty() {
        out.push(find(
            "missing_text",
            "effect.provenance",
            "the effect has no provenance".into(),
            "ctl text effect.provenance \"original, …\": where the idea came from".into(),
        ));
    }
    for e in &def.emitters {
        let n = &e.name;
        if e.description.trim().is_empty() {
            out.push(find(
                "missing_text",
                format!("{n}.description"),
                format!("emitter `{n}` has no description"),
                format!("ctl text {n}.description \"…\""),
            ));
        }
        // An emitter that carries children, effects or events may be drawn clear on purpose.
        let carrier = def
            .emitters
            .iter()
            .any(|x| x.trigger.as_ref().is_some_and(|t| t.parent == *n))
            || !e.spawn_effects.is_empty()
            || e.events != Default::default();
        if e.enabled && !carrier {
            let size = peak(&e.size);
            let alpha = peak4(&e.color).w;
            let colourless = e.appearance.look == "distortion";
            if size <= 0.0 || (!colourless && alpha <= 0.0) {
                let what = if size <= 0.0 {
                    format!("its size is never above 0 (peak {size})")
                } else {
                    format!("its colour's alpha is never above 0 (peak {alpha})")
                };
                out.push(find(
                    "invisible",
                    n.clone(),
                    format!("emitter `{n}`: {what}"),
                    format!("raise {n}.size or {n}.color's alpha, or turn the emitter off"),
                ));
            }
        }
        let rgb = peak4(&e.color);
        let hot = rgb.x.max(rgb.y).max(rgb.z);
        if hot > HOT {
            out.push(find(
                "hot_colour",
                format!("{n}.color"),
                format!("emitter `{n}`: a colour component reaches {hot} (white is about 1)"),
                format!("lower {n}.color, or quick.brightness, unless it is meant to bloom"),
            ));
        }
        if let Some(d) = def.duration {
            for (i, b) in e.bursts.iter().enumerate() {
                if b.time >= d {
                    out.push(find(
                        "late_burst",
                        format!("{n}.bursts[{i}].time"),
                        format!(
                            "emitter `{n}`: burst {i} at {} s, the effect's duration is {d} s",
                            b.time
                        ),
                        format!("move it before {d} s or lengthen effect.duration"),
                    ));
                }
            }
        }
        if let Some(m) = &e.appearance.mesh
            && m.volume.is_some()
            && e.appearance.shade.is_none()
        {
            out.push(find(
                "volume_unshaded",
                format!("{n}.mesh.volume"),
                format!(
                    "emitter `{n}`: its mesh has a volume but no shade stack, so it is drawn as a lit surface"
                ),
                format!("give {n} a shade stack (its gradient colours the volume), or turn {n}.mesh.volume off"),
            ));
        }
        if let Some(m) = &e.appearance.mesh
            && m.volume.is_some()
            && crate::volume::hold(m) <= 0.0
        {
            out.push(find(
                "volume_mesh",
                format!("{n}.mesh.shape"),
                format!(
                    "emitter `{n}`: a volume on a {:?} mesh holds no ball, so it draws nothing",
                    m.shape
                ),
                format!("set {n}.mesh.shape to Globe (or Cube), or turn {n}.mesh.volume off"),
            ));
        }
        if let Some(spec) = crate::look::find(&e.appearance.look) {
            for (k, v) in &e.appearance.params {
                match spec.params.iter().find(|p| p.name == k) {
                    None => out.push(find(
                        "unknown_look_param",
                        format!("{n}.look.{k}"),
                        format!(
                            "emitter `{n}`: the look `{}` has no parameter `{k}`",
                            spec.name
                        ),
                        format!(
                            "remove it; `{}` has: {}",
                            spec.name,
                            spec.params
                                .iter()
                                .map(|p| p.name)
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                    )),
                    Some(p) => {
                        let (lo, hi) = p.range;
                        let span = (hi - lo).abs().max(1e-6);
                        if *v < lo - span || *v > hi + span {
                            out.push(find(
                                "look_param_range",
                                format!("{n}.look.{k}"),
                                format!(
                                    "emitter `{n}`: {k} = {v}, typical {lo}..{hi} ({})",
                                    p.description
                                ),
                                format!("check {n}.look.{k}"),
                            ));
                        }
                    }
                }
            }
        }
    }
    out
}

/// Whether an emitter emits only while the effect moves: by distance (no rate, no bursts) or a
/// trail ribbon, or a child of such an emitter.
pub fn needs_motion(def: &EffectDef, e: usize) -> bool {
    let mut seen = Vec::new();
    let mut i = e;
    loop {
        let em = &def.emitters[i];
        let by_distance =
            peak(&em.per_distance) > 0.0 && peak(&em.rate) <= 0.0 && em.bursts.is_empty();
        if by_distance || matches!(em.strip, crate::emitter::Strip::Trail { .. }) {
            return true;
        }
        let parent = em
            .trigger
            .as_ref()
            .and_then(|t| def.emitters.iter().position(|x| x.name == t.parent));
        match parent {
            Some(p) if !seen.contains(&p) => {
                seen.push(i);
                i = p;
            }
            _ => return false,
        }
    }
}

/// The lints that read the main run (`pool_full`, `below_floor`, `never_ends`, `loop_empties`)
/// and every run made (`nothing_drawn`, `needs_motion`: an enabled emitter that drew nothing in
/// any of `runs`, described by `tried`).
pub fn run_lints(def: &EffectDef, s: &Stats, runs: &[Stats], tried: &str) -> Vec<Finding> {
    let mut out = Vec::new();
    for (i, (e, st)) in def.emitters.iter().zip(&s.emitters).enumerate() {
        let n = &e.name;
        if !e.enabled {
            continue;
        }
        let drawn = runs
            .iter()
            .chain(std::iter::once(s))
            .any(|r| r.emitters.get(i).is_some_and(|x| x.peak_drawn > 0));
        if !drawn {
            if needs_motion(def, i) {
                out.push(find(
                    "needs_motion",
                    n.clone(),
                    format!(
                        "emitter `{n}` emits by distance (or follows one that does): it drew \
                         nothing while the effect moved at {} units/s",
                        s.motion.length()
                    ),
                    "judge it moving: ctl view motion=line, or a game's moving entity".into(),
                ));
            } else {
                out.push(find(
                    "nothing_drawn",
                    n.clone(),
                    format!("emitter `{n}` drew nothing in {:.2} s {tried}", s.seconds),
                    format!(
                        "check {n}.rate, {n}.bursts and curves over the intensity or a control; \
                         a child emitter needs its parent's particles"
                    ),
                ));
            }
        }
        if st.full_steps > 0 && st.capacity > 1 {
            out.push(find(
                "pool_full",
                format!("{n}.capacity"),
                format!(
                    "emitter `{n}`: its pool of {} was full after {} of {} steps",
                    st.capacity, st.full_steps, s.steps
                ),
                format!(
                    "raise {n}.capacity (to {} or so) or lower its rate, bursts or lifetime",
                    st.capacity.saturating_mul(2).max(16)
                ),
            ));
        }
        if st.particle_steps > 0 && st.below_floor as f32 > BELOW_SHARE * st.particle_steps as f32 {
            out.push(find(
                "below_floor",
                n.clone(),
                format!(
                    "emitter `{n}`: {:.0}% of its particles are below the floor (y < {:.2})",
                    100.0 * st.below_floor as f32 / st.particle_steps as f32,
                    -def.preview_height
                ),
                "raise effect.preview_height if the effect is not meant to sit on the ground, \
                 or aim the emitter up"
                    .into(),
            ));
        }
    }
    match def.duration {
        // The run was at least the definition's own length (its steps round it, by at most
        // half a step either way).
        Some(d)
            if s.finished_at.is_none()
                && s.seconds + 0.5 * s.seconds / s.steps.max(1) as f32
                    >= stats::default_seconds(def) - 1e-3 =>
        {
            out.push(find(
                "never_ends",
                "effect.duration",
                format!(
                    "a one-shot of {d} s still has {} particles after {:.2} s",
                    s.live_curve.last().copied().unwrap_or(0),
                    s.seconds
                ),
                "shorten the lifetimes, or a ribbon's or a child emitter's, or check a \
                 particle kept alive by a field"
                    .into(),
            ));
        }
        None if s.peak_live > 0 && s.live_curve.last() == Some(&0) => {
            out.push(find(
                "loop_empties",
                "effect.duration",
                format!(
                    "a loop with no particles left at {:.2} s (peak {})",
                    s.seconds, s.peak_live
                ),
                "if it is a one-shot, set effect.duration; else check its rate over the effect's age"
                    .into(),
            ));
        }
        _ => {}
    }
    out
}

/// The control values that move a control to its ends: a slider's min and max (those that
/// differ from its value), a colour's opposite hue.
pub fn ends(kind: &ControlKind) -> Vec<ControlValue> {
    match *kind {
        ControlKind::Slider {
            min, max, value, ..
        } => [min, max]
            .into_iter()
            .filter(|v| (*v - value).abs() > 1e-6)
            .map(ControlValue::Slider)
            .collect(),
        ControlKind::Color { value, .. } => {
            let other = if value.y > value.x.max(value.z) {
                Vec3::new(1.0, 0.0, 1.0)
            } else {
                Vec3::new(0.0, 1.0, 0.0)
            };
            vec![ControlValue::Color(other)]
        }
    }
}

/// Each control's runs at the ends of its range, all exact (no spread), and the baseline run at
/// the values the definition holds, exact too.
pub fn control_runs(def: &EffectDef, cfg: &RunConfig) -> (Stats, Vec<(String, Vec<Stats>)>) {
    let mut base_cfg = cfg.clone();
    base_cfg.controls = cfg.controls.clone().exact();
    let base = stats::run(def, &base_cfg);
    let runs = def
        .controls
        .iter()
        .map(|c| {
            let runs = ends(&c.kind)
                .into_iter()
                .map(|v| {
                    let mut probe = base_cfg.clone();
                    let mut values: ControlValues = base_cfg.controls.clone();
                    values.set(c.name.clone(), v);
                    probe.controls = values;
                    stats::run(def, &probe)
                })
                .collect();
            (c.name.clone(), runs)
        })
        .collect();
    (base, runs)
}

/// `dead_control`: a control whose every end draws what the baseline draws (the same
/// fingerprint) changes nothing. When every emitter it targets drew nothing in the baseline (it
/// waits for another control, `bullet_impact`'s dust colour for its surface), it is
/// `idle_control`, a note.
pub fn control_lints(def: &EffectDef, base: &Stats, runs: &[(String, Vec<Stats>)]) -> Vec<Finding> {
    runs.iter()
        .filter(|(_, r)| !r.is_empty() && r.iter().all(|s| s.fingerprint == base.fingerprint))
        .map(|(name, _)| {
            let targets: Vec<usize> = def
                .controls
                .iter()
                .find(|c| &c.name == name)
                .map(|c| {
                    c.targets
                        .iter()
                        .filter_map(|t| {
                            let first = t.path.split('.').next()?;
                            def.emitters.iter().position(|e| e.name == first)
                        })
                        .collect()
                })
                .unwrap_or_default();
            let idle = !targets.is_empty()
                && targets
                    .iter()
                    .all(|e| base.emitters.get(*e).is_some_and(|s| s.peak_drawn == 0));
            if idle {
                find(
                    "idle_control",
                    format!("control.{name}"),
                    format!(
                        "control `{name}` acts only on emitters that draw nothing at the other controls' values"
                    ),
                    "fine when another control turns those emitters on; try it with that one".into(),
                )
            } else {
                find(
                    "dead_control",
                    format!("control.{name}"),
                    format!(
                        "control `{name}` draws the same at either end of its range in {:.2} s",
                        base.seconds
                    ),
                    "check its targets (ctl quick): a value it multiplies that is 0, a target on a disabled emitter, a quick setting another one overrides, or a curve the control's path misses"
                        .into(),
                )
            }
        })
        .collect()
}

/// The intensities `nothing_drawn` also tries besides the run's own.
pub const INTENSITIES: [f32; 3] = [0.0, 0.5, 1.0];

/// Every lint of `def` (SFX-306): static, then the runs', then the controls' (when asked);
/// warnings before notes, otherwise in that order. Besides the main run it runs the effect at
/// [`INTENSITIES`] and, with `controls`, each control at its ends, so an emitter that only an
/// intensity or a control turns on is not `nothing_drawn`.
pub fn lint(def: &EffectDef, cfg: &LintConfig) -> (Vec<Finding>, Stats) {
    let s = stats::run(def, &cfg.run);
    let mut runs: Vec<Stats> = INTENSITIES
        .iter()
        .filter(|i| **i != cfg.run.inputs.intensity)
        .map(|i| {
            let mut c = cfg.run.clone();
            c.inputs.intensity = *i;
            stats::run(def, &c)
        })
        .collect();
    let mut out = static_lints(def);
    let mut dead = Vec::new();
    let tried = if cfg.controls {
        let (base, ctl) = control_runs(def, &cfg.run);
        dead = control_lints(def, &base, &ctl);
        runs.extend(ctl.into_iter().flat_map(|(_, r)| r));
        "at intensities 0, 0.5 and 1 and with each control at its ends"
    } else {
        "at intensities 0, 0.5 and 1"
    };
    out.extend(run_lints(def, &s, &runs, tried));
    out.extend(dead);
    out.sort_by_key(|f| f.severity);
    (out, s)
}

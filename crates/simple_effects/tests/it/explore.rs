//! Sweeps and mutations (spec docs/spec.md SFX-311).

use simple_effects::explore::{self, mutable};
use simple_effects::{EffectDef, EmitterDef, param};

fn def() -> EffectDef {
    let mut d = EffectDef::new("t");
    let mut e = EmitterDef::new("e");
    e.appearance.look = "glow".into();
    d.emitters.push(e);
    d
}

// spec: SFX-311
#[test]
fn a_sweep_sets_evenly_spaced_values() {
    let d = def();
    let v = explore::sweep(&d, "e.size", 0.5, 2.0, 4).unwrap();
    let values: Vec<f32> = v.iter().map(|(x, _)| *x).collect();
    assert_eq!(values, [0.5, 1.0, 1.5, 2.0]);
    for (x, d) in &v {
        assert_eq!(param::get(d, "e.size"), Some(*x));
    }
    let one = explore::sweep(&d, "e.size", 0.5, 2.0, 1).unwrap();
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].0, 0.5);
    assert!(explore::sweep(&d, "e.nope", 0.0, 1.0, 3).is_err());
}

// spec: SFX-311
#[test]
fn a_mutation_is_deterministic_and_stays_in_range() {
    let d = def();
    let (a, ca) = explore::mutate(&d, 7, 0.3, 0.5);
    let (b, cb) = explore::mutate(&d, 7, 0.3, 0.5);
    assert_eq!(a, b);
    assert_eq!(ca, cb);
    assert!(!ca.is_empty());
    let (c, _) = explore::mutate(&d, 8, 0.3, 0.5);
    assert_ne!(a, c);
    assert!(param::validate(&a).is_ok());
    let before = param::params(&d);
    for p in param::params(&a) {
        let Some(old) = before.iter().find(|q| q.path == p.path) else {
            continue;
        };
        if p.value == old.value {
            continue;
        }
        assert!(ca.contains(&p.path), "{} changed but is not listed", p.path);
        assert!(mutable(old), "{}", p.path);
        let (lo, hi) = explore::range(old).unwrap();
        let w = (hi - lo) * 0.3 + 1e-4;
        assert!(
            (p.value - old.value).abs() <= w,
            "{}: {} → {}",
            p.path,
            old.value,
            p.value
        );
        assert!(p.value >= lo.min(old.value) - 1e-4 && p.value <= hi.max(old.value) + 1e-4);
    }
}

// spec: SFX-311
#[test]
fn nothing_moves_with_no_amount_or_share() {
    let d = def();
    assert_eq!(explore::mutate(&d, 1, 0.0, 1.0), (d.clone(), vec![]));
    assert_eq!(explore::mutate(&d, 1, 0.5, 0.0), (d.clone(), vec![]));
}

// spec: SFX-311
#[test]
fn what_a_mutation_may_touch() {
    let d = def();
    let ps = param::params(&d);
    let by = |path: &str| ps.iter().find(|p| p.path == path).unwrap();
    assert!(mutable(by("e.speed")));
    assert!(mutable(by("e.look.width")));
    for p in [
        "e.capacity",
        "e.shape",
        "effect.duration",
        "e.enabled",
        "e.quick.size",
    ] {
        if let Some(p) = ps.iter().find(|q| q.path == p) {
            assert!(!mutable(p), "{}", p.path);
        }
    }
    assert!(ps.iter().filter(|p| p.structural).all(|p| !mutable(p)));
}

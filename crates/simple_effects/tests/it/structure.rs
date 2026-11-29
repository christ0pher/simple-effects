//! Emitters switched off (spec simple_effects.md SFX-102) and the emitter list changed with its
//! references kept (SFX-103).

use simple_effects::glam::Affine3A;
use simple_effects::io::{from_ron, to_ron};
use simple_effects::structure::{free_name, index_of, name_problem};
use simple_effects::{
    Burst, Control, ControlTarget, EffectDef, EffectInstance, EmitterDef, Inputs, LightDef,
    LightSpread, Shape, codegen, param,
};
use std::sync::Arc;

fn emitter(name: &str) -> EmitterDef {
    EmitterDef::new(name)
        .shape(Shape::cone(0.3, 0.0))
        .rate(200.0)
        .speed(2.0, 0.0)
        .lifetime(1.0, 0.0)
        .capacity(512)
}

fn light(spread: LightSpread) -> LightDef {
    LightDef {
        spread,
        ..LightDef::default()
    }
}

/// Three emitters, a light layer following each, a point light, and controls on them.
fn three() -> EffectDef {
    EffectDef::new("t")
        .emitter(emitter("a"))
        .emitter(emitter("b").burst(Burst {
            time: 0.0,
            count: 20,
            repeat: Some(0.2),
            ..Default::default()
        }))
        .emitter(emitter("c"))
        .light(light(LightSpread::Particles { emitter: 0 }))
        .light(light(LightSpread::Particles { emitter: 1 }))
        .light(light(LightSpread::Point))
        .light(light(LightSpread::Particles { emitter: 2 }))
        .control(
            Control::slider("speed_b", "B's speed", (0.0, 4.0), 1.0)
                .target(ControlTarget::multiply("b.speed")),
        )
        .control(
            Control::slider("both", "Both", (0.0, 4.0), 1.0)
                .target(ControlTarget::multiply("a.quick.size"))
                .target(ControlTarget::multiply("b.quick.size")),
        )
}

fn run(fx: &mut EffectInstance, frames: u32) {
    for _ in 0..frames {
        fx.update(1.0 / 60.0, &Inputs::default(), Affine3A::IDENTITY);
    }
}

fn followed(def: &EffectDef) -> Vec<Option<usize>> {
    def.lights.iter().map(|l| l.spread.emitter()).collect()
}

// spec: SFX-102
#[test]
fn an_emitter_switched_off_spawns_nothing_and_its_particles_go_at_once() {
    let def = three();
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 7);
    run(&mut fx, 30);
    let live: Vec<usize> = (0..3).map(|e| fx.pool(e).len()).collect();
    assert!(live.iter().all(|n| *n > 0), "{live:?}");
    let mut off = def.clone();
    param::set(&mut off, "b.enabled", 0.0).unwrap();
    // The same layout: the others keep their particles.
    assert!(fx.set_def(Arc::new(off.clone())));
    run(&mut fx, 1);
    assert_eq!(fx.pool(1).len(), 0, "gone at its next update");
    assert_eq!(fx.batches()[1].count, 0, "draws nothing");
    assert!(fx.batches()[1].data.is_empty());
    assert!(fx.pool(0).len() >= live[0] && fx.pool(2).len() >= live[2]);
    // Its bursts and rate stay quiet, frame after frame.
    for _ in 0..40 {
        run(&mut fx, 1);
        assert_eq!(fx.pool(1).len(), 0);
    }
    // On again: it starts from nothing and emits.
    assert!(fx.set_def(Arc::new(def.clone())));
    run(&mut fx, 1);
    let n = fx.pool(1).len();
    assert!(n > 0 && n < live[1], "{n}");
    // An instance whose emitter is off from the start never draws it.
    let mut cold = EffectInstance::new(Arc::new(off), 7);
    run(&mut cold, 30);
    assert_eq!((cold.pool(1).len(), cold.batches()[1].count), (0, 0));
    assert!(!cold.pool(0).is_empty());
}

// spec: SFX-102
#[test]
fn the_light_layers_that_follow_an_emitter_switched_off_are_dark() {
    let mut def = three();
    // The emitter-shaped spot would stay lit without particles: it goes dark too.
    def.lights[1].spread = LightSpread::Emitter {
        emitter: 1,
        shape: simple_effects::LightShape::Auto,
        softness: 0.1.into(),
        falloff: 0.2.into(),
        reach: true,
    };
    let mut fx = EffectInstance::new(Arc::new(def.clone()), 1);
    run(&mut fx, 10);
    let lit: Vec<f32> = fx.lights().iter().map(|l| l.intensity).collect();
    assert!(lit.iter().all(|i| *i > 0.0), "{lit:?}");
    param::set(&mut def, "b.enabled", 0.0).unwrap();
    let kinds = def.light_kinds();
    assert!(fx.set_def(Arc::new(def.clone())));
    run(&mut fx, 1);
    let now: Vec<f32> = fx.lights().iter().map(|l| l.intensity).collect();
    assert_eq!(now.len(), lit.len(), "the lights stay");
    assert_eq!(def.light_kinds(), kinds);
    assert_eq!(now[1], 0.0, "layer 1 follows b");
    assert!(now[0] > 0.0 && now[2] > 0.0 && now[3] > 0.0, "{now:?}");
}

// spec: SFX-102
#[test]
fn enabled_is_left_out_of_files_when_on_and_old_files_read_on() {
    let def = three();
    let text = to_ron(&def).unwrap();
    assert!(!text.contains("enabled"), "{text}");
    assert!(from_ron(&text).unwrap().emitters.iter().all(|e| e.enabled));
    let mut off = def.clone();
    off.emitters[2].enabled = false;
    let text = to_ron(&off).unwrap();
    assert_eq!(text.matches("enabled: false").count(), 1);
    assert_eq!(from_ron(&text).unwrap(), off);
    // The Rust snippet writes it when off, as a struct literal's field.
    let rust = codegen::to_rust(&off);
    assert_eq!(rust.matches("enabled: false,").count(), 1, "{rust}");
    let e = EmitterDef {
        enabled: false,
        ..Default::default()
    };
    assert!(!e.enabled && EmitterDef::default().enabled);
    // The parameter: a toggle, explained.
    let p = param::params(&off)
        .into_iter()
        .find(|p| p.path == "c.enabled")
        .unwrap();
    assert_eq!(
        (p.kind, p.value, p.structural),
        (param::ParamKind::Toggle, 0.0, false)
    );
    assert!(!p.description.is_empty() && p.title == "On");
}

// spec: SFX-103
#[test]
fn names_are_checked() {
    let def = three();
    assert_eq!(name_problem(&def.emitters, "d", None), None);
    assert_eq!(name_problem(&def.emitters, "glow_2-b", None), None);
    for bad in [
        "", "a", "my glow", "x.y", "x[0]", "quick", "control", "effect", "lights",
    ] {
        assert!(name_problem(&def.emitters, bad, None).is_some(), "{bad:?}");
    }
    // Renaming `a` to itself is no clash.
    assert_eq!(name_problem(&def.emitters, "a", Some(0)), None);
    assert_eq!(free_name(&def, "a"), "a_2");
    assert_eq!(index_of(&def, "c"), Ok(2));
    assert!(index_of(&def, "z").unwrap_err().contains("a, b, c"));
    // A file whose emitter name a path cannot reach does not validate.
    let mut odd = def.clone();
    odd.emitters[0].name = "my glow".into();
    assert!(param::validate(&odd).is_err());
}

// spec: SFX-103
#[test]
fn a_rename_moves_the_control_targets() {
    let mut def = three();
    def.rename_emitter(1, "bee").unwrap();
    assert_eq!(def.emitters[1].name, "bee");
    assert_eq!(def.controls[0].targets[0].path, "bee.speed");
    assert_eq!(def.controls[1].targets[1].path, "bee.quick.size");
    assert_eq!(def.controls[1].targets[0].path, "a.quick.size");
    assert_eq!(followed(&def), [Some(0), Some(1), None, Some(2)]);
    param::validate(&def).unwrap();
    // Refused: nothing changes.
    let before = def.clone();
    assert!(def.rename_emitter(1, "a").is_err());
    assert!(def.rename_emitter(9, "z").is_err());
    assert_eq!(def, before);
}

// spec: SFX-103
#[test]
fn a_removal_takes_its_lights_and_targets_and_moves_the_later_indices() {
    let mut def = three();
    let r = def.remove_emitter(1).unwrap();
    assert_eq!(r.emitter.name, "b");
    assert_eq!(r.lights, [1]);
    assert_eq!(r.controls, ["speed_b"]);
    assert_eq!(r.targets.len(), 2);
    assert_eq!(followed(&def), [Some(0), None, Some(1)]);
    assert_eq!(def.controls.len(), 1);
    assert_eq!(def.controls[0].targets.len(), 1);
    param::validate(&def).unwrap();
    assert!(def.remove_emitter(5).is_none());
}

// spec: SFX-103
#[test]
fn an_insert_and_a_move_keep_each_light_on_its_emitter() {
    let mut def = three();
    assert_eq!(def.insert_emitter(1, emitter("n")), Ok(1));
    let names: Vec<&str> = def.emitters.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["a", "n", "b", "c"]);
    assert_eq!(followed(&def), [Some(0), Some(2), None, Some(3)]);
    assert!(def.insert_emitter(0, emitter("a")).is_err());
    assert_eq!(def.insert_emitter(99, emitter("z")), Ok(4));
    // Each layer follows the same emitter by name after every move.
    let by_name = |def: &EffectDef| -> Vec<Option<String>> {
        def.lights
            .iter()
            .map(|l| l.spread.emitter().map(|e| def.emitters[e].name.clone()))
            .collect()
    };
    let want = by_name(&def);
    for (from, to) in [(0, 4), (4, 0), (1, 3), (3, 1), (2, 2), (0, 99)] {
        def.move_emitter(from, to).unwrap();
        assert_eq!(by_name(&def), want, "move {from} → {to}");
    }
    assert!(def.move_emitter(9, 0).is_err());
    param::validate(&def).unwrap();
    // A move or an insert is a new layout; a rename too (SFX-026 keeps particles for neither).
    let a = three();
    let mut b = a.clone();
    b.move_emitter(0, 2).unwrap();
    assert!(!a.same_layout(&b));
    let mut c = a.clone();
    c.rename_emitter(0, "z").unwrap();
    assert!(!a.same_layout(&c));
    let mut d = a.clone();
    d.emitters[0].enabled = false;
    assert!(a.same_layout(&d));
}

// spec: SFX-103
#[test]
fn a_removal_moves_the_control_targets_on_later_light_layers() {
    // A control on a light layer names it by index (`lights[i].…`): the layers after a removed
    // one move down, and a target on a removed layer goes with it.
    let mut def = three()
        .control(
            Control::slider("glow_c", "C's glow", (0.0, 4.0), 1.0)
                .target(ControlTarget::multiply("lights[3].intensity")),
        )
        .control(
            Control::slider("glow_b", "B's glow", (0.0, 4.0), 1.0)
                .target(ControlTarget::multiply("lights[1].intensity"))
                .target(ControlTarget::multiply("lights[2].range")),
        );
    param::validate(&def).unwrap();
    let r = def.remove_emitter(1).unwrap();
    assert_eq!(r.lights, [1]);
    let glow_c = def.controls.iter().find(|c| c.name == "glow_c").unwrap();
    assert_eq!(
        glow_c.targets[0].path, "lights[2].intensity",
        "c's layer is 2 now"
    );
    let glow_b = def.controls.iter().find(|c| c.name == "glow_b").unwrap();
    assert_eq!(glow_b.targets.len(), 1, "the removed layer's target went");
    assert_eq!(
        glow_b.targets[0].path, "lights[1].range",
        "the point light is 1 now"
    );
    assert!(
        r.targets
            .iter()
            .any(|t| t == "control.glow_b: lights[1].intensity")
    );
    param::validate(&def).unwrap();
}

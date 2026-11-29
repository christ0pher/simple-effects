//! Simulation on the GPU, the core's part (spec docs/spec.md SFX-146..SFX-150): the option, the
//! slots, what an update hands the GPU, the tables and the step's numbers.

use simple_effects::glam::{Affine3A, Quat, Vec3, Vec4};
use simple_effects::gpu::{self, Slots, Unsupported};
use simple_effects::{
    Bounds, Burst, Curve, CustomField, EffectDef, EffectInstance, EmitterDef, Facing, Field,
    FieldParticle, Input, Inputs, Interp, LightDef, LightSpread, Particle, Prop, Shape, Simulation,
    Space, TriggerEvent, param,
};
use std::collections::BTreeMap;
use std::sync::Arc;

const DT: f32 = 1.0 / 60.0;

/// A smoke-like emitter: a ball, 120 particles a second living about 1 s, size and colour over
/// the age, air and curl noise.
fn smoke(name: &str) -> EmitterDef {
    EmitterDef::new(name)
        .shape(Shape::sphere(0.3, false))
        .rate(120.0)
        .capacity(256)
        .lifetime(1.0, 0.3)
        .speed(0.5, 0.5)
        .size(Prop::curve(
            Input::ParticleAgeNorm,
            Curve::linear(&[(0.0, 0.2), (1.0, 1.6)]),
        ))
        .color(Prop::curve(
            Input::ParticleAgeNorm,
            Curve::linear(&[(0.0, Vec4::ONE), (1.0, Vec4::new(0.5, 0.5, 0.5, 0.0))]),
        ))
        .field(Field::Air {
            wind: Vec3::new(0.0, 0.4, 0.0),
            rate: Prop::Const(0.9),
        })
        .field(Field::noise(1.0, 0.5))
}

fn on_gpu(e: EmitterDef) -> EmitterDef {
    e.simulation(Simulation::Gpu)
}

fn effect(e: EmitterDef) -> EffectDef {
    EffectDef::new("fx").emitter(e)
}

fn instance(def: EffectDef, backend: bool) -> EffectInstance {
    let mut fx = EffectInstance::new(Arc::new(def), 7);
    fx.set_gpu(backend);
    fx
}

fn moving(k: u32) -> Affine3A {
    Affine3A::from_rotation_translation(
        Quat::from_rotation_y(0.01 * k as f32),
        Vec3::new(0.02 * k as f32, 0.0, 0.0),
    )
}

// spec: SFX-146
#[test]
fn the_simulation_is_a_structural_parameter_left_out_of_files_when_cpu() {
    let mut def = effect(smoke("e"));
    assert_eq!(def.emitters[0].simulation, Simulation::Cpu);
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(!ron.contains("simulation"), "{ron}");
    assert!(!simple_effects::codegen::to_rust(&def).contains("simulation"));
    let before = def.clone();
    param::set(&mut def, "e.simulation", 1.0).unwrap();
    assert_eq!(def.emitters[0].simulation, Simulation::Gpu);
    assert!(!before.same_layout(&def), "a change restarts the instance");
    let ron = simple_effects::io::to_ron(&def).unwrap();
    assert!(ron.contains("simulation: Gpu"), "{ron}");
    assert_eq!(simple_effects::io::from_ron(&ron).unwrap(), def);
    assert!(simple_effects::codegen::to_rust(&def).contains("simulation: Simulation::Gpu"));
    let p = param::params(&def)
        .into_iter()
        .find(|p| p.path == "e.simulation")
        .unwrap();
    assert!(p.structural);
    assert!(p.description.contains("compute"), "{}", p.description);
}

fn push(_: Vec4, _: &mut FieldParticle<'_>, _: f32) {}

// spec: SFX-146
#[test]
fn what_keeps_an_emitter_on_the_cpu() {
    let base = || on_gpu(smoke("e"));
    let only = |def: &EffectDef| gpu::unsupported(def, 0);
    assert!(only(&effect(base())).is_empty());
    assert!(gpu::effective(&effect(base()), 0));
    assert!(!gpu::effective(&effect(smoke("e")), 0), "it must ask");
    // A new instance has no backend.
    assert!(!EffectInstance::new(Arc::new(effect(base())), 1).gpu());
    // What keeps an emitter on the CPU changes the layout as the option itself does.
    let mut waved = base();
    waved.wave.depth = 0.5;
    assert!(!effect(base()).same_layout(&effect(waved)));
    // Both inputs in a colour, a channel or a field's number keep it there too.
    let two = |outer| {
        Prop::curve2(
            outer,
            Input::ParticleAgeNorm,
            vec![(0.0, Curve::constant(1.0)), (1.0, Curve::constant(2.0))],
        )
    };
    let two4 = Prop::curve2(
        Input::Speed,
        Input::ParticleAgeNorm,
        vec![(0.0, Curve::constant(Vec4::ONE))],
    );
    for e in [
        base().color(two4.clone()),
        base().custom("heat", two4),
        base().field(Field::Air {
            wind: Vec3::ZERO,
            rate: two(Input::Speed),
        }),
    ] {
        assert_eq!(only(&effect(e)), [Unsupported::TwoInputs]);
    }
    assert!(
        only(&effect(base().field(Field::Air {
            wind: Vec3::ZERO,
            rate: two(Input::Lod),
        })))
        .is_empty()
    );
    assert!(gpu::unsupported(&effect(base()), 3).is_empty());
    assert!(!gpu::effective(&effect(base()), 3), "no such emitter");

    let custom = base().field(Field::Custom(CustomField {
        name: "push",
        params: Vec4::ZERO,
        apply: push,
    }));
    assert_eq!(only(&effect(custom)), [Unsupported::CustomField]);

    let mut many = base();
    many.fields = vec![Field::LinearDrag(0.1); gpu::MAX_FIELDS + 1];
    assert_eq!(only(&effect(many)), [Unsupported::TooManyFields]);
    let mut most = base();
    most.fields = vec![Field::LinearDrag(0.1); gpu::MAX_FIELDS];
    assert!(only(&effect(most)).is_empty());

    let ribbon = base().appearance("soft_glow", Facing::Ribbon { max_link: 0.0 });
    assert_eq!(only(&effect(ribbon)), [Unsupported::Ribbon]);

    let mut wave = base();
    wave.wave.depth = 0.5;
    assert_eq!(only(&effect(wave)), [Unsupported::Wave]);
    let mut palette = base();
    palette.palette.amount = 0.5;
    assert_eq!(only(&effect(palette)), [Unsupported::Palette]);
    let mut blackbody = base();
    blackbody.blackbody.amount = 1.0;
    assert_eq!(only(&effect(blackbody)), [Unsupported::Blackbody]);

    for spread in [
        LightSpread::Particles { emitter: 0 },
        LightSpread::Bins {
            emitter: 0,
            binning: Default::default(),
            weight: Default::default(),
            radius_scale: 0.0,
        },
        LightSpread::PerParticle {
            emitter: 0,
            every: 4,
            radius_scale: 0.0,
        },
    ] {
        let lit = effect(base()).light(LightDef {
            spread,
            ..Default::default()
        });
        assert_eq!(only(&lit), [Unsupported::Light]);
    }
    // A light that only stands at the effect, or follows another emitter, keeps nothing.
    let other = effect(base())
        .emitter(smoke("other"))
        .light(LightDef::default())
        .light(LightDef {
            spread: LightSpread::Particles { emitter: 1 },
            ..Default::default()
        });
    assert!(only(&other).is_empty());

    // A parent's particles are read on the CPU; a child's are not.
    let family =
        effect(base()).emitter(on_gpu(smoke("child")).trigger("e", TriggerEvent::Death, 2));
    assert_eq!(only(&family), [Unsupported::Parent]);
    assert!(gpu::unsupported(&family, 1).is_empty());

    let both = base().size(Prop::curve2(
        Input::Speed,
        Input::ParticleAgeNorm,
        vec![(0.0, Curve::constant(1.0)), (1.0, Curve::constant(2.0))],
    ));
    assert_eq!(only(&effect(both)), [Unsupported::TwoInputs]);
    let one = base().size(Prop::curve2(
        Input::Intensity,
        Input::ParticleAgeNorm,
        vec![(0.0, Curve::constant(1.0)), (1.0, Curve::constant(2.0))],
    ));
    assert!(only(&effect(one)).is_empty());
    for u in [
        Unsupported::CustomField,
        Unsupported::TooManyFields,
        Unsupported::Ribbon,
        Unsupported::Wave,
        Unsupported::Palette,
        Unsupported::Blackbody,
        Unsupported::Light,
        Unsupported::Parent,
        Unsupported::TwoInputs,
    ] {
        assert!(!u.text().is_empty());
    }
}

/// Emitter `e`'s batch, bit for bit.
fn bits_of(fx: &EffectInstance, e: usize) -> (u32, Vec<u32>) {
    let b = &fx.batches()[e];
    (b.count, b.data.iter().map(|x| x.to_bits()).collect())
}

/// Every batch's count and data, bit for bit (a seed's bits can be a NaN).
fn bits(fx: &EffectInstance) -> Vec<(u32, Vec<u32>)> {
    fx.batches()
        .iter()
        .map(|b| (b.count, b.data.iter().map(|x| x.to_bits()).collect()))
        .collect()
}

// spec: SFX-146
#[test]
fn without_a_backend_a_gpu_emitter_runs_as_a_cpu_emitter_bit_for_bit() {
    let mut cpu = instance(effect(smoke("e")), false);
    let mut asks = instance(effect(on_gpu(smoke("e"))), false);
    // With a backend, an emitter that cannot run on the GPU stays on the CPU all the same.
    let ribbon = |e: EmitterDef| e.appearance("soft_glow", Facing::Ribbon { max_link: 0.0 });
    let mut cpu_ribbon = instance(effect(ribbon(smoke("e"))), false);
    let mut kept = instance(effect(ribbon(on_gpu(smoke("e")))), true);
    for k in 0..150 {
        for fx in [&mut cpu, &mut asks, &mut cpu_ribbon, &mut kept] {
            fx.update(DT, &Inputs::default(), moving(k));
        }
        assert!(bits(&cpu) == bits(&asks), "update {k}");
        assert!(bits(&cpu_ribbon) == bits(&kept), "update {k}");
    }
    assert!(cpu.live() > 50);
    assert!(asks.gpu_frame(0).is_none() && !asks.on_gpu(0));
    assert!(kept.gpu_frame(0).is_none() && !kept.on_gpu(0) && kept.gpu());
}

// spec: SFX-146
#[test]
fn restart_and_a_fresh_definition_keep_the_backend() {
    let mut fx = instance(effect(on_gpu(smoke("e"))), true);
    assert!(fx.on_gpu(0));
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    assert!(fx.gpu_frame(0).is_some());
    fx.restart();
    assert!(fx.gpu() && fx.on_gpu(0) && fx.gpu_frame(0).is_none());
    // SFX-148: the run after a restart starts with a reset.
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    assert!(!fx.gpu_frame(0).unwrap().reset);
    fx.restart();
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    assert!(fx.gpu_frame(0).unwrap().reset);
    // Another layout starts afresh, with the backend.
    let mut other = smoke("e");
    other.capacity = 64;
    assert!(!fx.set_def(Arc::new(effect(on_gpu(other)))));
    assert!(fx.gpu() && fx.on_gpu(0));
    // The emitter moved to the CPU: afresh, and it runs there.
    let mut cpu = smoke("e");
    cpu.capacity = 64;
    assert!(!fx.set_def(Arc::new(effect(cpu))));
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    assert!(fx.gpu() && !fx.on_gpu(0) && fx.gpu_frame(0).is_none());
    assert!(fx.batches()[0].count > 0);
}

// spec: SFX-147
#[test]
fn slots_age_free_and_refill_from_the_lowest() {
    let mut s = Slots::new(4);
    assert_eq!((s.capacity(), s.live(), s.high(), s.room()), (4, 0, 0, 4));
    assert_eq!(s.take(0.0, 1.0), Some(0));
    assert_eq!(s.take(0.25, 0.5), Some(1));
    assert_eq!(s.take(0.0, 2.0), Some(2));
    assert_eq!((s.live(), s.high(), s.room()), (3, 3, 1));
    assert_eq!(s.held(1), Some((0.25, 0.5)));
    assert_eq!(s.held(3), None);
    // 0.25 s on: slot 1's age reaches its lifetime, the others age.
    s.advance(0.25);
    assert_eq!(s.held(1), None);
    assert_eq!(s.held(0), Some((0.25, 1.0)));
    assert_eq!((s.live(), s.high()), (2, 3));
    // The lowest free slot first.
    assert_eq!(s.take(0.0, 1.0), Some(1));
    assert_eq!(s.take(0.0, 1.0), Some(3));
    assert_eq!(s.take(0.0, 1.0), None, "full");
    assert_eq!((s.live(), s.high(), s.room()), (4, 4, 0));
    // The top slots die: the mark falls to the highest held one.
    s.advance(0.75);
    assert_eq!(s.held(0), None, "age 1.0 reached lifetime 1.0");
    assert_eq!(s.held(2), Some((1.0, 2.0)));
    s.advance(0.3);
    assert_eq!((s.live(), s.high()), (1, 3));
    s.advance(1.0);
    assert_eq!((s.live(), s.high()), (0, 0));
    // A zero step frees nothing.
    assert_eq!(s.take(0.0, 1.0), Some(0));
    s.advance(0.0);
    assert_eq!(s.live(), 1);
    s.clear();
    assert_eq!((s.live(), s.high(), s.room()), (0, 0, 4));
    assert_eq!(s.take(0.0, 1.0), Some(0));
}

/// The pool's particles by seed.
fn by_seed(fx: &EffectInstance, e: usize) -> BTreeMap<u32, Particle> {
    let pool = fx.pool(e);
    (0..pool.len())
        .map(|i| (pool.seed[i], pool.get(i)))
        .collect()
}

// spec: SFX-147, SFX-148
#[test]
fn a_gpu_emitter_bears_the_particles_a_cpu_emitter_bears() {
    // Bursts, a rate, emission by distance and jittered lifetimes, on a moving instance.
    let e = smoke("e")
        .burst(Burst {
            time: 0.2,
            count: 30,
            repeat: Some(0.5),
            ..Default::default()
        })
        .per_distance(40.0);
    let mut cpu = instance(effect(e.clone()), false);
    let mut gpu = instance(effect(on_gpu(e)), true);
    let mut seen = BTreeMap::new();
    let mut born = 0;
    for k in 0..240 {
        cpu.update(DT, &Inputs::default(), moving(k));
        gpu.update(DT, &Inputs::default(), moving(k));
        assert_eq!(cpu.live(), gpu.live(), "update {k}");
        assert_eq!(gpu.live_of(0), gpu.live());
        assert_eq!(cpu.flashed(), gpu.flashed(), "update {k}");
        let frame = gpu.gpu_frame(0).unwrap();
        assert_eq!(frame.live as usize, gpu.live());
        // No particles on the CPU, an empty batch.
        assert_eq!(gpu.pool(0).len(), 0);
        assert_eq!(gpu.batches()[0].count, 0);
        // Every spawn is the particle the CPU emitter bore in this update, in a slot of its own.
        let pool = by_seed(&cpu, 0);
        for spawn in frame.spawns {
            let p = spawn.particle;
            assert_eq!(pool.get(&p.seed), Some(&p), "update {k}");
            assert!(seen.insert(p.seed, spawn.slot).is_none(), "born twice");
            assert!(spawn.slot < frame.step.count);
        }
        let new = pool.keys().filter(|s| !seen.contains_key(s)).count();
        assert_eq!(new, 0, "update {k}: every new CPU particle was spawned");
        // In birth order: the pool's newest particles, oldest first.
        let cpu_pool = cpu.pool(0);
        let n = frame.spawns.len();
        let newest = &cpu_pool.seed[cpu_pool.len() - n..];
        let spawned: Vec<u32> = frame.spawns.iter().map(|s| s.particle.seed).collect();
        assert_eq!(spawned, newest, "update {k}");
        born += frame.spawns.len();
        // The held slots are the CPU's live particles; no two live particles share a slot.
        let mut slots: Vec<u32> = pool.keys().map(|s| seen[s]).collect();
        slots.sort_unstable();
        slots.dedup();
        assert_eq!(slots.len(), pool.len(), "update {k}");
    }
    assert!(born > 400, "{born}");
    assert!(cpu.live() > 100);
}

// spec: SFX-147
#[test]
fn a_gpu_child_bears_the_particles_a_cpu_child_bears() {
    // Sparks on the CPU; at each one's death two puffs, on the GPU or not.
    let parent = || smoke("sparks").lifetime(0.2, 0.5);
    let child = || {
        smoke("puffs")
            .rate(0.0)
            .capacity(512)
            .trigger("sparks", TriggerEvent::Death, 2)
    };
    let mut cpu = instance(
        EffectDef::new("fx").emitter(parent()).emitter(child()),
        false,
    );
    let gpu_def = EffectDef::new("fx")
        .emitter(parent())
        .emitter(on_gpu(child()));
    assert!(gpu::effective(&gpu_def, 1) && !gpu::effective(&gpu_def, 0));
    let mut fx = instance(gpu_def, true);
    let mut born = 0;
    for k in 0..90 {
        cpu.update(DT, &Inputs::default(), moving(k));
        fx.update(DT, &Inputs::default(), moving(k));
        assert_eq!(cpu.live_of(1), fx.live_of(1), "update {k}");
        let pool = by_seed(&cpu, 1);
        for spawn in fx.gpu_frame(1).unwrap().spawns {
            assert_eq!(pool.get(&spawn.particle.seed), Some(&spawn.particle));
            born += 1;
        }
        // The parent runs on the CPU in both.
        assert!(bits_of(&cpu, 0) == bits_of(&fx, 0), "update {k}");
    }
    assert!(born > 200, "{born}");
}

// spec: SFX-147
#[test]
fn an_early_removal_keeps_its_slot_until_the_lifetime_ends() {
    // Everything beyond 0.2 units of the origin is removed: on the CPU particles die early.
    let e = smoke("e").field(Field::Kill {
        bounds: Bounds::Sphere {
            center: Vec3::ZERO,
            radius: 0.35,
        },
        inside: false,
    });
    let mut cpu = instance(effect(e.clone()), false);
    let mut gpu = instance(effect(on_gpu(e)), true);
    for k in 0..120 {
        cpu.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        gpu.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        assert!(gpu.live() >= cpu.live(), "update {k}");
    }
    assert!(gpu.live() > cpu.live(), "the CPU removed some early");
}

// spec: SFX-147, SFX-148
#[test]
fn an_emitter_switched_off_frees_its_slots_and_asks_for_a_reset() {
    let on = Arc::new(effect(on_gpu(smoke("e"))));
    let mut off = (*on).clone();
    off.emitters[0].enabled = false;
    let off = Arc::new(off);
    let mut fx = instance((*on).clone(), true);
    for _ in 0..30 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    }
    assert!(fx.live() > 20);
    assert!(fx.set_def(off.clone()), "the layout stays");
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    let frame = fx.gpu_frame(0).unwrap();
    assert!(frame.reset && frame.spawns.is_empty());
    assert_eq!((frame.live, frame.step.count, fx.live()), (0, 0, 0));
    assert_eq!(frame.step.slots, 256, "every slot is emptied");
    // Still off: nothing more to empty.
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    let frame = fx.gpu_frame(0).unwrap();
    assert!(!frame.reset && frame.step.slots == 0);
    // On again: it starts as from nothing, in the lowest slots.
    assert!(fx.set_def(on));
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    let frame = fx.gpu_frame(0).unwrap();
    assert!(!frame.reset);
    assert_eq!(frame.spawns.first().map(|s| s.slot), Some(0));
}

// spec: SFX-148
#[test]
fn the_frame_holds_the_last_update_only() {
    let mut fx = instance(effect(on_gpu(smoke("e"))), true);
    assert!(fx.gpu_frame(0).is_none(), "before the first update");
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    let first = fx.gpu_frame(0).unwrap();
    // The first frame empties every slot, then spawns.
    assert!(first.reset);
    assert_eq!(first.step.slots, 256);
    assert_eq!(first.spawns.len(), 2, "120 a second for 1/60 s");
    assert_eq!(first.step.spawns, 2);
    assert_eq!(first.step.count, 2);
    assert_eq!((first.step.dt, first.step.time), (DT, DT));
    let slots: Vec<u32> = first.spawns.iter().map(|s| s.slot).collect();
    assert_eq!(slots, [0, 1]);
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    let second = fx.gpu_frame(0).unwrap();
    assert!(!second.reset);
    assert_eq!(
        second.spawns.iter().map(|s| s.slot).collect::<Vec<_>>(),
        [2, 3]
    );
    assert_eq!((second.step.slots, second.step.count), (4, 4));
    // A zero step spawns nothing and visits what is held.
    fx.update(0.0, &Inputs::default(), Affine3A::IDENTITY);
    let still = fx.gpu_frame(0).unwrap();
    assert!(still.spawns.is_empty() && !still.reset);
    assert_eq!(
        (still.step.dt, still.step.slots, still.step.count),
        (0.0, 4, 4)
    );
}

// spec: SFX-148
#[test]
fn the_step_visits_the_slots_that_were_held_before_the_update() {
    // 20 particles at once living 0.1 s, then nothing.
    let e = EmitterDef::new("e")
        .rate(0.0)
        .burst(Burst {
            time: 0.0,
            count: 20,
            ..Default::default()
        })
        .capacity(32)
        .lifetime(0.1, 0.0);
    let mut fx = instance(effect(on_gpu(e)), true);
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(fx.gpu_frame(0).unwrap().step.count, 20);
    let mut last = None;
    for _ in 0..10 {
        fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
        let step = fx.gpu_frame(0).unwrap().step.clone();
        if step.count == 0 {
            last = Some(step);
            break;
        }
    }
    // The update in which they die still visits them, so the GPU ages them to their end.
    let last = last.expect("they die");
    assert_eq!((last.slots, last.count), (20, 0));
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    assert_eq!(fx.gpu_frame(0).unwrap().step.slots, 0);
}

// spec: SFX-148
#[test]
fn a_backend_adopts_the_particles_an_instance_holds() {
    let def = effect(on_gpu(smoke("e")));
    let mut twin = instance(def.clone(), false);
    let mut fx = instance(def, false);
    for k in 0..60 {
        twin.update(DT, &Inputs::default(), moving(k));
        fx.update(DT, &Inputs::default(), moving(k));
    }
    assert!(fx.pool(0).len() > 50);
    fx.set_gpu(true);
    assert!(fx.gpu_frame(0).is_none(), "handed over in the next update");
    // The update steps them on the CPU once more, then hands them over as they are.
    twin.update(DT, &Inputs::default(), moving(60));
    fx.update(DT, &Inputs::default(), moving(60));
    let frame = fx.gpu_frame(0).unwrap();
    assert!(frame.reset);
    assert_eq!(frame.step.slots, 256);
    let pool = twin.pool(0);
    assert_eq!(frame.spawns.len(), pool.len());
    for (i, spawn) in frame.spawns.iter().enumerate() {
        assert_eq!(spawn.slot as usize, i);
        assert_eq!(spawn.particle, pool.get(i));
    }
    assert_eq!(fx.pool(0).len(), 0);
    assert_eq!(fx.batches()[0].count, 0);
    assert_eq!(fx.live(), twin.live());
    // From here on both bear the same particles.
    for k in 61..120 {
        twin.update(DT, &Inputs::default(), moving(k));
        fx.update(DT, &Inputs::default(), moving(k));
        assert_eq!(fx.live(), twin.live(), "update {k}");
    }
    // A zero step adopts too (an adapter's way to get a frame at once).
    let mut held = twin.clone();
    held.set_gpu(true);
    held.update(0.0, &Inputs::default(), moving(119));
    let frame = held.gpu_frame(0).unwrap();
    assert_eq!(frame.spawns.len(), twin.pool(0).len());
    assert_eq!(frame.spawns[0].particle, twin.pool(0).get(0));
    // Without the backend the slots are gone.
    held.set_gpu(false);
    assert!(held.gpu_frame(0).is_none());
    assert_eq!(held.live(), 0);
}

// spec: SFX-148
#[test]
fn a_spawn_record_is_four_vec4s() {
    let spawn = gpu::Spawn {
        slot: 9,
        particle: Particle {
            position: Vec3::new(1.0, 2.0, 3.0),
            velocity: Vec3::new(4.0, 5.0, 6.0),
            age: 0.25,
            lifetime: 2.0,
            rotation: 0.5,
            spin: -0.75,
            seed: 0xdead_beef,
            axis: Vec3::new(0.0, 0.0, 1.0),
        },
        replay: 0,
    };
    let f = spawn.floats();
    assert_eq!(f.len(), gpu::SPAWN_VEC4S * 4);
    assert_eq!(f[..4], [1.0, 2.0, 3.0, 0.25]);
    assert_eq!(f[4..8], [4.0, 5.0, 6.0, 2.0]);
    assert_eq!(f[8..10], [0.5, -0.75]);
    assert_eq!((f[10].to_bits(), f[11]), (0xdead_beef, 9.0));
    assert_eq!(f[12..], [0.0, 0.0, 1.0, 0.0]);
}

// spec: SFX-149
#[test]
fn a_table_reads_between_its_samples() {
    let s = [0.0, 10.0, 30.0];
    assert_eq!(gpu::lookup(&s, 0.0), 0.0);
    assert_eq!(gpu::lookup(&s, 0.25), 5.0);
    assert_eq!(gpu::lookup(&s, 0.5), 10.0);
    assert_eq!(gpu::lookup(&s, 0.75), 20.0);
    assert_eq!(gpu::lookup(&s, 1.0), 30.0);
    assert_eq!(gpu::lookup(&s, -3.0), 0.0);
    assert_eq!(gpu::lookup(&s, 7.0), 30.0);
    assert_eq!(gpu::lookup(&s, f32::NAN), 0.0);
    assert_eq!(gpu::lookup(&[4.0], 0.7), 4.0);
    assert_eq!(gpu::lookup(&[], 0.7), 0.0);
}

fn ctx(intensity: f32) -> simple_effects::Ctx {
    simple_effects::Ctx {
        intensity,
        lod: 1.0,
        node_age: 2.0,
        particle_age_norm: 0.33,
        particle_speed: 0.66,
        params: [0.0; simple_effects::MAX_PARAMS],
        strip: 0.0,
    }
}

// spec: SFX-149
#[test]
fn rows_hold_a_property_over_its_particle_input() {
    let n = gpu::TABLE_SAMPLES;
    assert_eq!((n, gpu::ROW_FLOATS), (128, 129));
    // A constant, and a curve over an input no particle changes: kind 0, one value throughout.
    let mut out = Vec::new();
    gpu::push_row(&mut out, &Prop::Const(3.0), &ctx(0.5));
    gpu::push_row(
        &mut out,
        &Prop::curve(Input::Intensity, Curve::linear(&[(0.0, 0.0), (1.0, 8.0)])),
        &ctx(0.5),
    );
    assert_eq!(out.len(), 2 * gpu::ROW_FLOATS);
    let (kind, samples) = gpu::row(&out, 0);
    assert_eq!(kind, gpu::ROW_CONST);
    assert!(samples.iter().all(|&x| x == 3.0));
    let (kind, samples) = gpu::row(&out, 1);
    assert_eq!(kind, gpu::ROW_CONST);
    assert!(samples.iter().all(|&x| x == 4.0));

    // Over the age: sample k is the property at k / 127, the other inputs the update's.
    let size = Prop::curve2(
        Input::Intensity,
        Input::ParticleAgeNorm,
        vec![
            (0.0, Curve::linear(&[(0.0, 0.0), (1.0, 1.0)])),
            (1.0, Curve::linear(&[(0.0, 10.0), (1.0, 30.0)])),
        ],
    );
    let mut out = Vec::new();
    gpu::push_row(&mut out, &size, &ctx(0.5));
    let (kind, samples) = gpu::row(&out, 0);
    assert_eq!(kind, gpu::ROW_AGE);
    assert_eq!(samples.len(), n);
    for (k, &s) in samples.iter().enumerate() {
        let mut c = ctx(0.5);
        c.particle_age_norm = k as f32 / 127.0;
        assert_eq!(s, size.eval(&c), "sample {k}");
    }
    // Halfway between the curves: 5 at the start, 15.5 at the end.
    assert_eq!((samples[0], samples[127]), (5.0, 15.5));

    // Over the speed.
    let by_speed = Prop::curve(Input::Speed, Curve::linear(&[(0.0, 1.0), (1.0, 3.0)]));
    let mut out = Vec::new();
    gpu::push_row(&mut out, &by_speed, &ctx(0.5));
    let (kind, samples) = gpu::row(&out, 0);
    assert_eq!(kind, gpu::ROW_SPEED);
    assert_eq!((samples[0], samples[127]), (1.0, 3.0));

    // A vec4: four rows of one kind.
    let color = Prop::curve(
        Input::ParticleAgeNorm,
        Curve::linear(&[
            (0.0, Vec4::new(1.0, 2.0, 3.0, 4.0)),
            (1.0, Vec4::new(5.0, 6.0, 7.0, 8.0)),
        ]),
    );
    let mut out = Vec::new();
    gpu::push_rows4(&mut out, &color, &ctx(0.5));
    assert_eq!(out.len(), 4 * gpu::ROW_FLOATS);
    for c in 0..4 {
        let (kind, samples) = gpu::row(&out, c);
        assert_eq!(kind, gpu::ROW_AGE);
        assert_eq!((samples[0], samples[127]), (1.0 + c as f32, 5.0 + c as f32));
    }

    // A falloff: over the number the field gives.
    let mut out = Vec::new();
    gpu::push_curve(&mut out, &Curve::linear(&[(0.0, 1.0), (1.0, 0.0)]));
    let (kind, samples) = gpu::row(&out, 0);
    assert_eq!(kind, gpu::ROW_GIVEN);
    assert_eq!((samples[0], samples[127]), (1.0, 0.0));
}

// spec: SFX-149
#[test]
fn a_table_stays_within_a_sample_step_of_its_property() {
    // An eased, stepped and looping curve: between two samples the table lies between them, and
    // the property differs from it by no more than it changes within the step.
    let curves = [
        Curve::linear(&[(0.0, 0.2), (0.3, 1.6), (1.0, 0.1)]),
        Curve::from_points(
            Interp::Smooth,
            &[(0.0, 0.0), (0.08, 0.42), (0.6, 0.24), (1.0, 0.0)],
        ),
        Curve::from_points(Interp::EaseOut, &[(0.0, 0.18), (1.0, 1.6)]),
        Curve::from_points(Interp::Step, &[(0.0, 1.0), (0.5, 3.0), (1.0, 2.0)]),
    ];
    for curve in curves {
        let p = Prop::curve(Input::ParticleAgeNorm, curve);
        let mut out = Vec::new();
        gpu::push_row(&mut out, &p, &ctx(1.0));
        let (_, samples) = gpu::row(&out, 0);
        for j in 0..=1270 {
            let x = j as f32 / 1270.0;
            let mut c = ctx(1.0);
            c.particle_age_norm = x;
            let exact = p.eval(&c);
            let got = gpu::lookup(samples, x);
            let k = ((x * 127.0).floor() as usize).min(126);
            let (lo, hi) = (
                samples[k].min(samples[k + 1]),
                samples[k].max(samples[k + 1]),
            );
            assert!(got >= lo - 1e-6 && got <= hi + 1e-6, "x {x}");
            // The step's change, measured finely.
            let change = (0..=16)
                .map(|i| {
                    let mut c = ctx(1.0);
                    c.particle_age_norm = (k as f32 + i as f32 / 16.0) / 127.0;
                    p.eval(&c)
                })
                .fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
            assert!(
                (got - exact).abs() <= (change.1 - change.0) + 1e-5,
                "x {x}: {got} vs {exact}"
            );
        }
    }
}

// spec: SFX-149
#[test]
fn the_tables_are_built_when_an_input_they_read_changes() {
    let by_intensity = Prop::curve2(
        Input::Intensity,
        Input::ParticleAgeNorm,
        vec![(0.0, Curve::constant(1.0)), (1.0, Curve::constant(2.0))],
    );
    let e = on_gpu(smoke("e"))
        .size(by_intensity)
        .custom("heat", Prop::Const(Vec4::splat(0.5)));
    let mut fx = instance(effect(e.clone()), true);
    let at = |intensity: f32| Inputs {
        intensity,
        ..Default::default()
    };
    fx.update(DT, &at(0.0), Affine3A::IDENTITY);
    let frame = fx.gpu_frame(0).unwrap();
    let v0 = frame.tables_version;
    let t0 = frame.tables.clone();
    // The rows: size, colour (4), the channel (4), the air's rate, the noise's strength.
    assert_eq!(t0.len(), 11 * gpu::ROW_FLOATS);
    assert_eq!(gpu::row(&t0, 0).1[0], 1.0);
    assert_eq!(gpu::row(&t0, gpu::ROW_CUSTOM as usize).1[0], 0.5);
    assert_eq!(gpu::row(&t0, 9).1[0], 0.9, "the air's rate");
    assert_eq!(gpu::row(&t0, 10).1[0], 1.0, "the noise's strength");
    // The same inputs: the same tables, shared.
    fx.update(DT, &at(0.0), Affine3A::IDENTITY);
    let frame = fx.gpu_frame(0).unwrap();
    assert_eq!(frame.tables_version, v0);
    assert!(Arc::ptr_eq(frame.tables, &t0));
    // An input no row reads leaves them alone: the LOD, a parameter.
    let mut other = at(0.0);
    other.lod = 0.5;
    other.params[3] = 9.0;
    fx.update(DT, &other, Affine3A::IDENTITY);
    let frame = fx.gpu_frame(0).unwrap();
    assert_eq!(frame.tables_version, v0);
    assert!(Arc::ptr_eq(frame.tables, &t0));
    // Another intensity: built anew.
    fx.update(DT, &at(1.0), Affine3A::IDENTITY);
    let frame = fx.gpu_frame(0).unwrap();
    assert_eq!(frame.tables_version, v0 + 1);
    assert_eq!(gpu::row(frame.tables, 0).1[0], 2.0);
    // A new definition of the same layout: built anew.
    let mut bigger = e.clone();
    bigger.size = Prop::Const(7.0);
    assert!(fx.set_def(Arc::new(effect(bigger))));
    fx.update(DT, &at(1.0), Affine3A::IDENTITY);
    let frame = fx.gpu_frame(0).unwrap();
    assert_eq!(frame.tables_version, v0 + 2);
    assert_eq!(gpu::row(frame.tables, 0), (gpu::ROW_CONST, &[7.0; 128][..]));

    // The LOD and a parameter, when a row reads them.
    let reads = on_gpu(smoke("e"))
        .size(Prop::curve(
            Input::Lod,
            Curve::linear(&[(0.0, 0.0), (1.0, 4.0)]),
        ))
        .custom(
            "heat",
            Prop::curve(
                Input::Param(3),
                Curve::linear(&[(0.0, Vec4::ZERO), (1.0, Vec4::ONE)]),
            ),
        );
    let mut fx = instance(effect(reads), true);
    fx.update(DT, &Inputs::default(), Affine3A::IDENTITY);
    let v = fx.gpu_frame(0).unwrap().tables_version;
    let mut inputs = Inputs {
        lod: 0.5,
        ..Default::default()
    };
    fx.update(DT, &inputs, Affine3A::IDENTITY);
    let frame = fx.gpu_frame(0).unwrap();
    assert_eq!(
        (frame.tables_version, gpu::row(frame.tables, 0).1[0]),
        (v + 1, 2.0)
    );
    inputs.params[3] = 0.25;
    fx.update(DT, &inputs, Affine3A::IDENTITY);
    let frame = fx.gpu_frame(0).unwrap();
    assert_eq!(frame.tables_version, v + 2);
    assert_eq!(gpu::row(frame.tables, gpu::ROW_CUSTOM as usize).1[0], 0.25);
    inputs.params[2] = 0.75;
    fx.update(DT, &inputs, Affine3A::IDENTITY);
    assert_eq!(fx.gpu_frame(0).unwrap().tables_version, v + 2, "not read");

    // A property over the node's age: every update.
    let aging = on_gpu(smoke("e")).size(Prop::curve(
        Input::NodeAge,
        Curve::linear(&[(0.0, 0.0), (10.0, 10.0)]),
    ));
    let mut fx = instance(effect(aging), true);
    fx.update(DT, &at(0.0), Affine3A::IDENTITY);
    let v = fx.gpu_frame(0).unwrap().tables_version;
    fx.update(DT, &at(0.0), Affine3A::IDENTITY);
    let frame = fx.gpu_frame(0).unwrap();
    assert_eq!(frame.tables_version, v + 1);
    assert!((gpu::row(frame.tables, 0).1[0] - 2.0 * DT).abs() < 1e-6);
}

// spec: SFX-150
#[test]
fn the_step_holds_the_emitter_s_numbers_and_frames() {
    let turn = Affine3A::from_rotation_translation(
        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        Vec3::new(0.0, 0.0, 5.0),
    );
    let mut e = on_gpu(smoke("e"))
        .custom("heat", Prop::Const(Vec4::ONE))
        .appearance(
            "soft_glow",
            Facing::Axis {
                normal: Vec3::X,
                local: true,
            },
        );
    e.response_jitter = 0.25;
    e.speed_range = (1.0, 3.0);
    let mut world = instance(effect(e.clone()), true);
    world.update(DT, &Inputs::default(), turn);
    let step = world.gpu_frame(0).unwrap().step.clone();
    assert_eq!((step.dt, step.time), (DT, DT));
    assert_eq!(step.seed, 7, "the seed's halves folded");
    assert!(!step.perp);
    assert_eq!((step.stride, step.custom), (5, 1));
    assert_eq!((step.response_jitter, step.speed_range), (0.25, (1.0, 3.0)));
    // The plane's normal turned with the effect: +X about Z by a quarter is +Y.
    assert!((step.plane - Vec3::Y).length() < 1e-6, "{}", step.plane);
    // A world emitter: the fields in the update's frame, packed as they are.
    assert_eq!(step.transform, turn);
    assert!(
        step.inverse
            .transform_point3(Vec3::new(0.0, 1.0, 5.0))
            .abs_diff_eq(Vec3::X, 1e-6)
    );
    assert_eq!(step.pack, Affine3A::IDENTITY);

    // A local emitter: the fields at the identity, packed through the update's frame.
    e.space = Space::Local;
    e.appearance.facing = Facing::Perp {
        viewing_angle_fade: 0.0,
    };
    let mut local = instance(effect(e), true);
    local.update(DT, &Inputs::default(), turn);
    let step = local.gpu_frame(0).unwrap().step.clone();
    assert_eq!(step.transform, Affine3A::IDENTITY);
    assert_eq!(step.inverse, Affine3A::IDENTITY);
    assert_eq!(step.pack, turn);
    assert!(step.perp);
    assert_eq!(step.stride, 6, "the axis after the channel");
    assert_eq!(step.plane, Vec3::ZERO);
}

// spec: SFX-150
#[test]
fn the_step_holds_each_field_in_the_field_frame() {
    let at = Affine3A::from_translation(Vec3::new(0.0, 0.0, 5.0));
    let falloff = || Curve::linear(&[(0.0, 1.0), (1.0, 0.0)]);
    let mut e = on_gpu(smoke("e"));
    e.fields = vec![
        Field::Gravity(Vec3::new(0.0, -9.0, 0.0)),
        Field::LinearDrag(0.5),
        Field::Air {
            wind: Vec3::X,
            rate: Prop::Const(2.0),
        },
        Field::Radial {
            center: Vec3::Y,
            strength: Prop::Const(3.0),
            radius: 4.0,
            falloff: falloff(),
            approach: 0.5,
            bounds: Bounds::Sphere {
                center: Vec3::X,
                radius: 2.0,
            },
        },
        Field::Vortex {
            center: Vec3::Y,
            axis: Vec3::Z,
            strength: Prop::Const(5.0),
            pull: Prop::Const(6.0),
            radius: 7.0,
            falloff: falloff(),
            bounds: Bounds::Box {
                center: Vec3::X,
                half_extents: Vec3::new(-1.0, 2.0, 3.0),
            },
        },
        Field::Noise {
            strength: Prop::Const(8.0),
            frequency: 0.5,
            scroll: Vec3::new(0.0, 0.2, 0.0),
            seed: 11,
            bounds: Bounds::Everywhere,
        },
        Field::Jitter {
            strength: Prop::Const(9.0),
            rate: Prop::Const(10.0),
        },
        Field::Plane {
            point: Vec3::ZERO,
            normal: Vec3::new(0.0, 2.0, 0.0),
            restitution: 0.5,
            friction: 0.25,
            kill: true,
        },
    ];
    let mut fx = instance(effect(e.clone()), true);
    fx.update(DT, &Inputs::default(), at);
    let frame = fx.gpu_frame(0).unwrap();
    let f = &frame.step.fields;
    assert_eq!(f.len(), 8);
    let kinds: Vec<u32> = f.iter().map(|f| f.kind).collect();
    assert_eq!(kinds, [1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(f[0].a, Vec4::new(0.0, -9.0, 0.0, 0.0));
    assert_eq!(f[1].a.x, 0.5);
    assert_eq!(f[2].a.truncate(), Vec3::X);
    // The rows after size and colour: the air's rate; the radial's strength and falloff; the
    // vortex's strength, pull and falloff; the noise's strength; the jitter's strength and rate.
    let rows: Vec<u32> = f.iter().map(|f| f.row).collect();
    assert_eq!(rows, [5, 5, 5, 6, 8, 11, 12, 14]);
    let first = |r: u32| gpu::row(frame.tables, r as usize).1[0];
    assert_eq!(first(5), 2.0);
    assert_eq!(
        (first(6), gpu::row(frame.tables, 7).0),
        (3.0, gpu::ROW_GIVEN)
    );
    assert_eq!((first(8), first(9), first(10)), (5.0, 6.0, 1.0));
    assert_eq!(first(11), 8.0);
    assert_eq!((first(12), first(13)), (9.0, 10.0));
    assert_eq!(frame.tables.len(), 14 * gpu::ROW_FLOATS);
    // Centres and axes in the world; bounds as they are (tested through the inverse).
    assert_eq!(f[3].a, Vec4::new(0.0, 1.0, 5.0, 4.0));
    assert_eq!(f[3].b.x, 0.5);
    assert_eq!(
        (f[3].bounds, f[3].bounds_a),
        (1, Vec4::new(1.0, 0.0, 0.0, 2.0))
    );
    assert_eq!(f[4].a, Vec4::new(0.0, 1.0, 5.0, 7.0));
    assert_eq!(f[4].b.truncate(), Vec3::Z);
    assert_eq!(f[4].bounds, 2);
    assert_eq!(f[4].bounds_a.truncate(), Vec3::X);
    assert_eq!(f[4].bounds_b.truncate(), Vec3::new(1.0, 2.0, 3.0));
    assert_eq!(
        (f[5].a.x, f[5].b.truncate()),
        (0.5, Vec3::new(0.0, 0.2, 0.0))
    );
    assert_eq!(f[5].seed, simple_effects::rng::hash_u32(7 ^ 11));
    assert_eq!(f[5].bounds, 0);
    // The plane through the effect's origin, its normal made unit.
    assert_eq!(f[7].a.truncate(), Vec3::new(0.0, 0.0, 5.0));
    assert_eq!(f[7].b.truncate(), Vec3::Y);
    assert_eq!((f[7].c.x, f[7].c.y, f[7].flag), (0.5, 0.25, 1));

    // A kill region, and a local emitter's fields at the identity.
    e.fields = vec![
        Field::Kill {
            bounds: Bounds::Sphere {
                center: Vec3::ZERO,
                radius: 3.0,
            },
            inside: true,
        },
        Field::radial(Vec3::Y, 1.0, 1.0),
    ];
    e.space = Space::Local;
    let mut fx = instance(effect(e), true);
    fx.update(DT, &Inputs::default(), at);
    let f = fx.gpu_frame(0).unwrap().step.fields.clone();
    assert_eq!((f[0].kind, f[0].flag, f[0].bounds), (9, 1, 1));
    assert_eq!(f[0].bounds_a, Vec4::new(0.0, 0.0, 0.0, 3.0));
    assert_eq!(f[1].a.truncate(), Vec3::Y, "not moved by the instance");
}

// spec: SFX-164
#[test]
fn a_gpu_emitter_keeps_to_its_live_cap() {
    let e = on_gpu(
        EmitterDef::new("e")
            .rate(Prop::Const(40.0))
            .lifetime(Prop::Const(100.0), 0.0)
            .capacity(256)
            .max_live(Prop::Const(5.5)),
    );
    let (mut cpu, mut gpu) = (
        instance(effect(e.clone()), false),
        instance(effect(e), true),
    );
    for _ in 0..30 {
        cpu.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
        gpu.update(0.1, &Inputs::default(), Affine3A::IDENTITY);
        assert!(gpu.live() <= 5 && cpu.live() <= 5);
    }
    assert_eq!((cpu.live(), gpu.live()), (5, 5));
}

// spec: SFX-169, SFX-170
#[test]
fn an_alchemy_gpu_emitter_emits_what_its_cpu_twin_does() {
    let e = on_gpu(
        EmitterDef::new("e")
            .rate(Prop::Const(40.0))
            .lifetime(Prop::Const(100.0), 0.0)
            .capacity(256)
            .emission(simple_effects::Emission::Alchemy),
    );
    let (mut cpu, mut gpu) = (
        instance(effect(e.clone()), false),
        instance(effect(e), true),
    );
    for k in 0..30 {
        cpu.update(1.0 / 64.0, &Inputs::default(), moving(k));
        gpu.update(1.0 / 64.0, &Inputs::default(), moving(k));
        assert_eq!(cpu.live(), gpu.live(), "update {k}");
    }
}

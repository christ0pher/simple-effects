//! What one update costs on the CPU: `cargo run --release -p simple_effects --example bench`.
//!
//! Runs dense variants of a smoke emitter (curl noise, air, size and colour over age) to a
//! steady state and times `EffectInstance::update` (the step, the emission and the packing) per
//! live particle. The numbers are what a GPU simulation (`Simulation::Gpu`) takes off the CPU.

use simple_effects::glam::{Affine3A, Vec3, Vec4};
use simple_effects::{
    Appearance, Blend, Curve, EffectDef, EffectInstance, EmitterDef, Field, Input, Inputs, Prop,
    Shape,
};
use std::sync::Arc;
use std::time::Instant;

/// A smoke emitter holding about `live` particles: `fields` picks none, the air alone, or the
/// air and the curl noise.
fn smoke(live: u32, fields: u32) -> EffectDef {
    let lifetime = 3.0;
    let mut e = EmitterDef::new("smoke");
    e.shape = Shape::sphere(0.5, false);
    e.capacity = live + live / 4;
    e.rate = Prop::Const(live as f32 / lifetime);
    e.lifetime = Prop::Const(lifetime);
    e.lifetime_jitter = 0.0;
    e.speed = Prop::Const(0.4);
    e.speed_jitter = 0.5;
    e.size = Prop::curve(
        Input::ParticleAgeNorm,
        Curve::linear(&[(0.0, 0.2), (1.0, 1.6)]),
    );
    e.color = Prop::curve(
        Input::ParticleAgeNorm,
        Curve::linear(&[
            (0.0, Vec4::new(0.6, 0.6, 0.6, 0.0)),
            (0.1, Vec4::new(0.6, 0.6, 0.6, 0.4)),
            (1.0, Vec4::new(0.45, 0.46, 0.5, 0.0)),
        ]),
    );
    if fields >= 1 {
        e.fields.push(Field::Air {
            wind: Vec3::new(0.0, 0.35, 0.0),
            rate: Prop::Const(0.9),
        });
    }
    if fields >= 2 {
        e.fields.push(Field::noise(1.0, 0.55));
    }
    e.appearance = Appearance {
        blend: Blend::Alpha,
        ..Appearance::default()
    };
    EffectDef::new("bench").emitter(e)
}

fn main() {
    println!(
        "{:>8} {:>10} {:>12} {:>12}",
        "live", "fields", "ms/update", "ns/particle"
    );
    for live in [1_000u32, 10_000, 100_000] {
        for (fields, name) in [(0, "none"), (1, "air"), (2, "air+noise")] {
            let mut inst = EffectInstance::new(Arc::new(smoke(live, fields)), 1);
            let inputs = Inputs::default();
            let dt = 1.0 / 60.0;
            // To the steady state: one lifetime and a bit.
            for _ in 0..200 {
                inst.update(dt, &inputs, Affine3A::IDENTITY);
            }
            let frames = if live >= 100_000 { 30 } else { 200 };
            let start = Instant::now();
            let mut particles = 0u64;
            for _ in 0..frames {
                inst.update(dt, &inputs, Affine3A::IDENTITY);
                particles += inst.live() as u64;
            }
            let secs = start.elapsed().as_secs_f64();
            println!(
                "{:>8} {:>10} {:>12.3} {:>12.1}",
                inst.live(),
                name,
                secs * 1e3 / frames as f64,
                secs * 1e9 / particles as f64
            );
        }
    }
}

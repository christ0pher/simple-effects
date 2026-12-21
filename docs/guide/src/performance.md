# Performance

This chapter says where an effect's cost comes from and what the library gives you against
each part of it. The numbers are quoted from the repository's READMEs and its status file,
with the conditions those sources give: the build, and the machine where it is named. Treat
them as a scale, not a promise.

## Where the cost is

An effect costs per emitter, in three places:

- **Simulation.** On the CPU every live particle is stepped, aged and packed each frame. In
  the core's benchmark, a release build, one update costs 40 to 170 ns a particle, the low
  end without fields and the high end with noise (the source names no machine). Effects are
  updated in parallel on Bevy's task pool.
- **Draws.** Each emitter of each entity is one draw with a material of its own. Many small
  effects cost draw calls, not particles. The particles of all draws simulated on the CPU lie
  in one buffer that is uploaded once a frame, so thousands of small draws cost no more
  uploads than one. With the resource `MergeDraws(true)`, set before the first effect, emitters
  that look the same and are about as far from the camera are drawn together in one call, with
  every particle; use it for many copies of small effects. A draw with nothing to draw costs none: it sleeps (hidden,
  not uploaded) until its emitter has particles again.
- **Pixels.** Large soft particles that overlap are bound by the GPU's fill rate: every
  pixel of every quad is blended. A large, dense, additive emitter close to the camera is
  the usual reason for a frame rate that drops.

Lights are a fourth cost where an effect has them.

The editor measures most of this for the shown effect. Its toolbar shows the frame time, the
particles and the draws, and `=` and `-` double and halve the number of copies drawn. Over
the control server, `sfx status` reports per emitter its live particles, its draws, its
overdraw (how many screens its quads cover) and the microseconds one update of it takes. For
an emitter simulated on the GPU the overdraw reads 0, because the editor does not see its
particles; its live count and CPU time are right. To find the emitter that costs, switch
emitters off one at a time.

## GPU simulation

An emitter with `simulation: Gpu` is simulated by a compute pass. The CPU decides what is
born; the GPU moves, ages and packs the particles. Measured on an M1 Pro in a release build,
1280 x 720 offscreen, with the `smoke_plume` preset scaled to a number of live particles, a
frame's whole cost:

| Live particles | Size | On the CPU | On the GPU |
|---|---|---|---|
| 100 000 | x 0.05 (dust) | 19.1 ms | 2.6 ms |
| 400 000 | x 0.05 (dust) | 73.5 ms | 6.6 ms |
| 1 000 000 | x 0.05 (dust) | not run | 15.3 ms |
| 18 000 | x 1 (the file) | 11.2 ms | 11.2 ms |
| 100 000 | x 1 (large puffs) | 80.7 ms | 76.8 ms |

The first three rows are small particles: the simulation was the cost and the GPU takes it
over. The last two are the file's large puffs: the pixels are the cost, and it is the same
on both sides. GPU simulation is for dense emitters of small particles.

It needs no code: with the default plugin every emitter that asks for the GPU gets it when
the device runs compute shaders. Two limits are open in the status file. The frames before
the compute pipeline has compiled are made up in one step when it has, and a device on which
the pipeline never compiles draws nothing for such emitters: there is no fall back to the
CPU after the start.

An emitter stays on the CPU, with the same file, when it uses something that needs its
particles there:

- a ribbon facing;
- a light layer or a child emitter that follows its particles;
- a glow wave, or a palette or blackbody tint;
- a custom field, a dust field, or more than 8 fields;
- a property that reads both the particle's age and its speed;
- particles that are physics bodies.

A GPU emitter reports its bursts as events, but not its particles' births and deaths.

## Fewer pixels

For smoke and dust that fill the screen, three settings of an emitter's appearance help:

- `resolution: Half` or `Quarter` draws the emitter into a smaller target and composites it
  over the frame, keeping the scene's edges sharp. The `smoke_plume` preset (18 000 puffs)
  seen from inside at 1920 x 1080, on an M1 Pro in a release build, took 89 ms a frame at
  full size (121 ms with Bevy's default 4x MSAA), 24 ms at half and 8 ms at a quarter. It
  works for a camera with a `DepthPrepass` and `Msaa::Off`; any other camera draws such
  emitters at full size.
- `near_fade` fades particles out close to the camera, and a particle that has faded out
  draws nothing. Big smoke that is flown through then dissolves instead of filling the
  screen.
- Fewer, larger, textured particles instead of more quads: the `sprite` look plays a
  flipbook, and the `six_way` look lights smoke from baked lightmaps.

## Culling

Draws that are out of view are culled. Each draw's bounding box is its emitter's: the box of
a CPU emitter's quads, or a conservative box for a GPU emitter.

Some emitters cannot be given a box and are always drawn: one whose sizes are in pixels, a
mesh-particle emitter with a mesh asset, and a GPU emitter with a field that has no speed
limit, such as a radial, vortex or noise field.

## LOD

The level of detail in `EffectInputs` scales every emission count, and curves can read it.
The adapter does not set it: your game does, by whatever measure suits it (distance, screen
size, a quality setting). An effect that looks wrong at a low LOD can shape the factor with
an emitter's `lod_scale` curve, for example to keep one particle per event at any level.

A particle that lives as long as its effect (the surface of a shader-first effect) would never
die out. Its emitter takes the level of detail as all or nothing (`lod_mode: Pause`, as the
shipped shader-first effects do): at any level above 0 it is whole, and at 0 it pauses: its
particles stop where they are and are not drawn, so the effect can sleep, and they go on from
there once the level rises.

At a level of detail of 0 an effect emits nothing and its particles die out; then it costs
almost nothing. Its draws sleep (no draw call, no upload), the drawing systems skip it (it
carries `EffectAsleep`), a GPU emitter runs no compute pass, and its update is a short step.
It keeps updating, so it wakes by itself: in the frame the level of detail rises again (or
a burst or a control brings particles back) it is drawn as before. Hiding an effect's entity
(its `Visibility`, a hidden parent, Bevy's `Disabled`) hides its draws and lights the same
way, while it goes on simulating (`Disabled` stops its update too).

## Lights

An effect's lights become Bevy point and spot lights without shadows. An effect casts at
most its `light_budget`, which cannot exceed 64. Where the lights of many effects overlap in
one room, they are what costs.

`EffectLightSettings` on an effect's entity switches its lights off or scales them. A light
that is switched off (or dark: a finished effect, a layer that follows an emitter switched
off) still exists as an entity, but it is hidden, so Bevy neither extracts nor clusters it;
to be rid of a light for good, use a copy of the file without that light layer.

## Start-up costs

- **Prewarm** is paid in the effect's first update: steps of 1/60 s, at most 600 of them
  (10 seconds). For a CPU emitter that is so many steps of simulation at once. For a GPU
  emitter whose step stays the same through the prewarm (nothing in it is animated or reads
  the effect's age) the compute pass replays the steps; another GPU emitter is prewarmed on
  the CPU. The `snow` preset's 9 seconds (17 000 flakes on the GPU, at full intensity) cost
  9 ms of CPU with the replay, against 790 ms on the CPU (the source names neither machine
  nor build).
- **Control values** are baked into a definition: at most 0.6 ms for a shipped preset with
  a variant's values, in an optimized build on the development machine (most take a few
  microseconds), and under 1 ms for an explosion of 19 emitters and 61 control targets. A
  bake is made when an entity's values change, never per frame, and entities with equal
  values share it. An instance that needed a bake is logged at debug level with the time it
  took (`bevy_simple_effects: `…` baked, its instance made in … ms`).

## Effects fired again and again

Spawning an effect allocates its instance, an entity and a material per emitter (a GPU
buffer too for one simulated on the GPU or shadowing itself), and frees them when it finishes; the first of its kind also waits for Bevy to
compile its pipelines, so it can be drawn a few frames late. For effects fired many times a
second (muzzle flashes, hits, sparks), keep an `EffectPool` of them: its members are made
and warmed up while the game loads (`effects_warm` says when every warm-up is done), and
`FireEffect` restarts an idle one in place, with the same particles a new entity would have.
A member that finishes goes back to the pool. `EffectWarmUp` warms up any other effect the
same way.

## Read on

- [Determinism and the spec](determinism.md): what "the same particles" means across CPU
  and GPU.
- The measurements and their follow-ups are in the status file, under
  [SE7: review and numbers](https://github.com/christ0pher/simple-effects/blob/main/docs/STATUS.md#se7-review-and-numbers).
- The example
  [`gpu_smoke.rs`](https://github.com/christ0pher/simple-effects/blob/main/crates/bevy_simple_effects/examples/gpu_smoke.rs)
  is the benchmark behind the table; its header lists its flags.

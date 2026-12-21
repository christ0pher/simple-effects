# Concepts

This chapter names the parts of an effect. Here is a whole effect file to point at: embers
thrown from a point and bent upward, more of them at a higher intensity.

```ron
{{#include embers.effect.ron}}
```

The comments are for you. They are allowed in a file written by hand; the editor writes a
file in one fixed form when it saves, and comments do not survive that.

## Effect

The file holds one `EffectDef`, the **definition**: a name, a description, where the effect
comes from (`provenance`), its emitters, its lights and its named controls.

An effect without a `duration` loops until its entity is despawned. An effect with one is a
**one-shot**: its emitters emit for that many seconds, and it is finished once that time has
passed and every particle is dead. A looping effect can have a `prewarm`: the seconds it has
already played when it starts, at most 10, so that rain is already falling on its first
frame.

An **instance** is one playing copy of a definition, with its own seed, inputs and
particles. In Bevy it belongs to an entity with a `ParticleEffect`.

## Emitter

An emitter (`EmitterDef`) makes particles of one kind. An effect usually has several: a
flame's core, its glow, its smoke.

- **Shape**: where particles are born and which way they head. A point, a sphere, a cone, a
  box, a disc or ring, a line, or the surface of a mesh. A shape with a direction points
  along the emitter's local `-Z`: the cone above throws its embers along `-Z`, and an effect
  is aimed by turning its entity. That is why the examples spawn effects with
  `looking_to(Vec3::Y, Vec3::Z)`, which points the entity's `-Z` up.
- **Rate**: particles a second. A fraction is carried over to the next frame, so 0.5 a second
  is one particle every two seconds.
- **Bursts**: a number of particles at a moment, once or repeating.
- **Per distance** (`per_distance`): particles per unit the emitter travels, for trails that
  are as dense at any speed.
- **Capacity**: the most particles the emitter holds at once.
- **Lifetime** and **speed**, each with a jitter: how much a particle's own value varies
  around the number.
- **Space**: particles live in the world by default; once born they no longer follow the
  entity. With `space: Local` they live in the entity's frame and move and turn with it.

An emitter can also be a **child** of another emitter of the same effect (`trigger`): it then
spawns where the parent's particles are born, where they die, or at an interval along their
life, at each such event or only at every Nth. A splash where each raindrop lands is a child
emitter.

## Properties

A number an emitter uses is a **property**. It has one of three forms:

- **A constant**: `lifetime: Const(2.0)`.
- **A curve over an input**: keys of time and value, read at the input's value. In the file
  above the size shrinks over the particle's age, and the rate grows with the intensity.
- **A curve of curves**: several curves over one input, blended by a second one. The
  built-in `thruster_flame` uses one for its size: a curve over the particle's age for a low
  throttle and another for a high one, with the intensity choosing between them.

The inputs a curve can read:

| Input | What it is |
|---|---|
| `ParticleAgeNorm` | the particle's age over its lifetime, 0 at birth to 1 at death |
| `Intensity` | the instance's intensity, set by the game |
| `Lod` | the instance's level of detail, set by the game |
| `NodeAge` | seconds since the instance started |
| `Speed` | the particle's speed, over the emitter's `speed_range` |
| `Param(k)` | one of the instance's eight free numbers |
| `Strip` | for particles drawn as one connected ribbon (see Looks): the place along it, 0 at the source to 1 at the tail |

Between two keys a curve steps, runs linearly, eases, or follows a cubic segment with tangent
handles (Hermite, Bézier). Outside its keys it holds its end value unless you pick a loop
mode, such as repeating or going back and forth. The editor's curve window shows all of this.

## Fields

A **field** acts on an emitter's own particles each step: gravity, drag, air (the velocity
approaches a wind), a radial pull or push, a vortex, an orbit (particles held circling an
axis at a radius and a speed), noise (turbulence), jitter, a plane to bounce off or die on,
and regions that kill. Fields are listed per emitter, in `fields`.

## Looks

An emitter's **appearance** says how its particles are drawn:

- the **look**, by name, with the look's own numbers in `params`. The built-in looks are
  `soft_glow`, `streak`, `star`, `beam`, `flame`, `twinkle`, `glow`, `spikes`, `wisp`,
  `sprite` (a texture or a flipbook), `six_way` (lit smoke from lightmaps), `shape` (marks
  drawn without a texture: a ring, solid, dashed or dotted, a heart, an arrow, a warning sign
  and others) and `distortion` (no colour: it bends the picture behind the particle);
- the **facing**: a square facing the camera, a quad stretched along its velocity, a ribbon
  through the particles, a quad lying in a fixed plane, or one across its velocity;
- the **blend**: `Add` (glows, never darkens), `Premultiplied` or `Alpha`.

An appearance has more switches, each off by default: particles lit by the scene's lights,
faded where they meet the scene (soft particles, which need a camera with a `DepthPrepass`),
sorted back to front, drawn at half resolution, or drawn as small 3D meshes instead of
quads. The adapter's
[README](https://github.com/christ0pher/simple-effects/blob/main/crates/bevy_simple_effects/README.md)
lists them with each look's numbers.

## Lights

An effect can cast light. Each entry of `lights` is a **light layer**: one or more lights
placed at a point, shaped like an emitter (a spot along a cone), or following an emitter's
particles. The adapter turns them into Bevy point and spot lights. An effect casts at most
its `light_budget` lights.

## Named controls

Tuning an effect by its keys is work for its author. For everyone else an effect declares
**named controls**: a slider or a colour with a title and a description, mapped onto the
numbers it moves. The file above has one, `size`.

A control usually targets a **modifier**. Every emitter, and the effect as a whole, has a
small set of them (`quick`): a colour, brightness, size, length, density, lifetime and light
strength. A modifier changes a property without touching its keys, so the author's curves
stay as they are.

Controls and modifiers are parameters like any other, with a path: `control.size`,
`effect.quick.brightness`, `embers.quick.size`. A game sets a control's value per entity with
`EffectControls`.

A slider can hold whole numbers only (`whole`), so that it sets a count exactly, such as the
number of streaks of a burst. A control can also carry a spread (`vary`): each entity then
plays one of the effect's few variants, picked by its seed, at its own share of the spread
around the value it is given. Two hits of one effect then differ a little in size, amount or
hue, and the same seed still plays the same.

## Intensity and LOD

Both are inputs the game sets per entity, in `EffectInputs`, and both are 1 by default.

The **intensity** means what the effect's author decided: a throttle, a charge, how hard it
rains. It acts only through the curves that read it.

The **LOD** (level of detail) is there to make a far or unimportant effect cheaper. It
scales every emission count, so at 0.5 an emitter makes about half its particles, and curves
can read it too. An emitter can replace the plain factor by a curve of its own (`lod_scale`),
or take it as all or nothing (`lod_mode: Pause`): above 0 it emits as at full detail, and at 0
it pauses, its particles held where they are and not drawn.

## CPU and GPU simulation

By default the core simulates an emitter's particles on the CPU. An emitter with
`simulation: Gpu` leaves them to a compute pass: the CPU only decides what is born, the GPU
moves, ages and packs the particles. That is for dense emitters, thousands of particles and
more.

The same file runs either way. Where the device has no compute shaders, and for the few
features that need the particles on the CPU, the emitter is simulated on the CPU.
[Performance](performance.md) has the list and the numbers.

## Read on

- [Using the presets](presets.md): the shipped effects and what you set per entity.
- [Effect files](effect-files.md): the file above loaded into a game and spawned.
- Every field of the format is in the adapter's
  [README](https://github.com/christ0pher/simple-effects/blob/main/crates/bevy_simple_effects/README.md#the-file-format);
  what the core holds, crate by crate, is in the core's
  [README](https://github.com/christ0pher/simple-effects/blob/main/crates/simple_effects/README.md).

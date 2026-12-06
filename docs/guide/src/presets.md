# Using the presets

A preset is an effect file that ships with the adapter, in
[`crates/bevy_simple_effects/assets/effects/`](https://github.com/christ0pher/simple-effects/tree/main/crates/bevy_simple_effects/assets/effects).
The [gallery](../index.html) shows a picture of each one, taken in the editor (most of them
in its point-lit scene), and leads to a page for each preset with the description from its
file (what it shows and, for most of them, how to place it and what the intensity does), a
table of its controls, the code that spawns it and its cost.

## Built in

Seven presets are embedded in the library. A plain `SimpleEffectsPlugin` registers them, so
`ParticleEffect::named` finds them without any file:

| Preset | What it is |
|---|---|
| [`thruster_flame`](../index.html#thruster_flame) | a ship's engine flame; the intensity is the throttle |
| [`sparks`](../index.html#sparks) | a burst of sparks plus a spray, falling with drag |
| [`muzzle_flash`](../index.html#muzzle_flash) | a repeating flash with embers |
| [`laser_beam`](../index.html#laser_beam) | bolts at a fire rate; the intensity is the trigger |
| [`dust_motes`](../index.html#dust_motes) | faint motes drifting in a ball |
| [`smoke_trail`](../index.html#smoke_trail) | exhaust glow and smoke left along a moving emitter's path |
| [`vortex`](../index.html#vortex) | streaks spiralling into a glowing core |

## The rest are files

Every other preset in the gallery is a file in that directory and nothing more. Load the
directory and each file is registered under its effect's name:

```rust
{{#include ../../../crates/bevy_simple_effects/examples/presets.rs:imports}}
```

```rust
{{#include ../../../crates/bevy_simple_effects/examples/presets.rs:main}}
```

The blocks of this chapter are parts of two examples; the links lead to the whole files:
[`presets.rs`](https://github.com/christ0pher/simple-effects/blob/main/crates/bevy_simple_effects/examples/presets.rs)
and
[`per_entity.rs`](https://github.com/christ0pher/simple-effects/blob/main/crates/bevy_simple_effects/examples/per_entity.rs).

`effects::DIR` is the path of the adapter's own `assets/effects` folder on the machine that
built it. That is right while you develop. For a game you ship, copy the files you use into
your own assets and load that folder instead; [Effect files](effect-files.md) shows how.

Loading takes a moment. An effect spawned under a name whose file has not loaded yet logs
one warning, that there is no effect of that name yet, and is built as soon as the file has
loaded. The example does that at its start.

## Loops and one-shots

A looping preset plays until you despawn its entity, which ends it at once.

```rust
{{#include ../../../crates/bevy_simple_effects/examples/presets.rs:looping}}
```

Two things to know about loops:

- **Prewarm.** Many looping presets start full, as if they had already played for some
  seconds: [`torch_candle`](../index.html#torch_candle) burns on its first frame and
  [`rain`](../index.html#rain) is already falling. The file's `prewarm` says for how long.
- **Seeds.** The seed decides everything random in an instance, and it is 0 unless you set
  it with `with_seed`. Two instances of one effect with the same seed that start in the same
  frame flicker in step. Give neighbours different seeds. The seed also picks the variant
  an entity plays of an effect whose controls carry a spread (below).

A one-shot has a duration and finishes by itself. Give it `DespawnWhenFinished` and its
entity is removed once the last particle is gone:

```rust
{{#include ../../../crates/bevy_simple_effects/examples/presets.rs:one_shot}}
```

## Controls per entity

A definition is shared by every entity that plays it. What differs per entity goes on the
entity: `EffectControls` holds the entity's own values for the effect's named controls, by
name. A slider takes a number, a colour control a linear RGB colour.

```rust
{{#include ../../../crates/bevy_simple_effects/examples/per_entity.rs:imports}}
```

```rust
{{#include ../../../crates/bevy_simple_effects/examples/per_entity.rs:setup}}
```

- A control without a value keeps the definition's value. A slider's value is clamped into
  the control's range.
- Change the component whenever you like. The running effect takes the new values before the
  frame's update. It keeps its particles unless a value changes what the effect is built
  from, as when it moves an emitter between the CPU and the GPU: then the effect starts
  afresh.
- A name the effect does not have is logged once and does nothing.
- An entity runs the definition with its values **baked** in. Entities with equal values
  share one baked definition, so give an effect a handful of variants rather than a new
  value every frame. What changes every frame belongs in `EffectInputs`.
- A control of the file may carry a spread. Then each entity plays one of the effect's
  `variants`, picked by its seed, at that variant's share of the spread around the value
  you give it: the arena presets' one-shots, such as
  [`crit_hit`](../index.html#crit_hit), differ a little from hit to hit that way. Entities
  of one variant share a baked definition. `.exact()` on `EffectControls` plays your values
  as they are.

A preset's page in the gallery lists its controls with their ranges and defaults. The
editor's `Simple` view shows an effect's controls as sliders and colour pickers.

## Targets

Some effects reach for a point: an arc that strikes something, a beam that holds something.
`EffectTargets` gives an entity up to four target points, each a point in the world or
another entity, whose position is then read every frame. The example above gives the arc an
entity to follow.

A definition says which of its vectors follow a target. Of the presets,
[`lightning_arc`](../index.html#lightning_arc) and
[`tractor_beam`](../index.html#tractor_beam) follow target 0 with their far ends, and
[`dash_blink`](../index.html#dash_blink) with its arrival. Without a target they use the
point written in the file, so one file serves both uses.

## What a preset costs

Three numbers describe an effect's cost: its live particles, its draws (one per emitter of
each entity) and its lights. Two counts from the adapter's README give the scale (it names
the build for the one time it gives, and no machine):

- Ten [`burning`](../index.html#burning) at full intensity: about 2,700 particles, 60 draws
  and 20 lights, half a millisecond of CPU a frame in a debug build.
- Twenty [`torch_candle`](../index.html#torch_candle) at full intensity: about 800 particles,
  80 draws and 20 lights.

An effect's lights cast no shadows, but where many of them overlap in one room they are
what costs. In the editor, `=` and `-` double and halve the number of copies of the shown
effect, and the toolbar shows the frame time, the particles and the draws.

## Read on

- [Effect files](effect-files.md): your own copy of a preset, loaded from your assets.
- [Performance](performance.md): what to do when an effect costs too much.
- The adapter's
  [README](https://github.com/christ0pher/simple-effects/blob/main/crates/bevy_simple_effects/README.md#built-in-effects)
  describes the preset packs: each effect's controls and how to place it.

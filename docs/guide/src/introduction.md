# Introduction

simple-effects is a small library for particle effects in [Bevy](https://bevyengine.org) 0.20:
flames, smoke, sparks, rain, beams, lightning. It comes with an editor in which you tune an
effect while it plays, by hand or together with a coding agent.

This guide is the way in for someone who knows Bevy and has never seen the library. It is
short on purpose. The crates' READMEs are the reference and list every option; each chapter
ends with where to read on.

## What an effect is

An **effect** is data: a list of emitters, each with its numbers. It lives in a file,
`NAME.effect.ron`, or in the Rust code the editor exports from it. The type is `EffectDef`,
the **definition**.

An **emitter** makes **particles**: where they are born (its shape), how many (a rate, bursts,
or a number per unit travelled), how long they live, how they move (fields such as gravity
and drag) and what they look like (a named look such as `flame` or `streak`).

A number in a definition is a **property**: a constant, or a curve over an **input**. Inputs
are things like a particle's age, or the **intensity**, one number between 0 and 1 that your
game sets on each effect (a throttle, a charge, how hard it rains).

In Bevy an effect in the world is an entity with a `ParticleEffect` component. It plays one
definition; many entities can play the same one. What plays on one entity is called an
**instance**.

## What the library is

- **Data first.** Everything an author tunes is in the definition, has an explanation, and can
  be changed in the editor without writing code.
- **Deterministic.** The same definition, seed and inputs give the same particles, bit for
  bit. The last chapter says exactly what that covers.
- **Bevy-native.** Effects are entities and components, effect files are assets that can
  reload when they change, and particles are drawn as Bevy materials.
- **Fast enough for dense effects.** An emitter can be simulated on the GPU by a compute
  pass.

## What it is not

- It has no node graph and no scripting language. An effect is emitters with properties; a
  look of your own, or a force of your own, is written in Rust (and a shader for the look).
- It draws with 3D cameras. Drawing with a 2D camera is proposed in the project's status
  file, not built.
- Each release line supports one Bevy version. This one supports Bevy 0.20, from 0.20.1 on.

## The three crates

| Crate | What it is |
|---|---|
| [`simple_effects`](https://github.com/christ0pher/simple-effects/blob/main/crates/simple_effects/README.md) | The core in plain Rust, with no engine: curves, emitters, fields, the particle simulation, effect files. Usable without Bevy. |
| [`bevy_simple_effects`](https://github.com/christ0pher/simple-effects/blob/main/crates/bevy_simple_effects/README.md) | The Bevy adapter: the plugin, the components, loading effect files as assets, drawing, GPU simulation, and the shipped presets. This is the crate a game depends on. |
| [`simple_effects_editor`](https://github.com/christ0pher/simple-effects/blob/main/crates/simple_effects_editor/README.md) | The editor, an application of its own, and its command line for agents. |

## Read on

- [Getting started](getting-started.md) puts a flame on the screen and starts the editor.
- The [gallery](../index.html) shows every shipped preset, each with a page of its own
  (its controls, the code that spawns it, its cost); the [API docs](../api/index.html)
  document the three crates. Both are pages of the published site beside this book, and
  the book links to the gallery's cards of the presets it presents. Those links lead nowhere
  when you read the book from a local build.
- The repository's
  [README](https://github.com/christ0pher/simple-effects/blob/main/README.md) lists the
  features in one page.

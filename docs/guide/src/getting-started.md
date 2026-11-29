# Getting started

This chapter puts a built-in effect on the screen, changes it from a system, and starts the
editor. You need a Bevy 0.20 project (Bevy 0.20.1 or later) or a checkout of the
[repository](https://github.com/christ0pher/simple-effects).

## Add the dependency

The crates are not on crates.io yet: take them from a release's tag.

```toml
[dependencies]
bevy = "0.20.1"
bevy_simple_effects = { git = "https://github.com/christ0pher/simple-effects", tag = "v0.1.0" }
```

The tag is the release. With `rev = "…"` in its place the dependency is any other commit.

## Add the plugin

`SimpleEffectsPlugin` registers the built-in effects by name, updates every effect each frame
and draws them. These are the imports the chapter's code needs, and the app:

```rust
{{#include ../../../crates/bevy_simple_effects/examples/first_effect.rs:imports}}
```

```rust
{{#include ../../../crates/bevy_simple_effects/examples/first_effect.rs:main}}
```

## Spawn a preset

A **preset** is an effect that ships with the library. `thruster_flame` is one of the seven
that are built in: a plain `SimpleEffectsPlugin` knows them by name.

```rust
{{#include ../../../crates/bevy_simple_effects/examples/first_effect.rs:setup}}
```

The entity's `Transform` places the effect. A preset's description says how to place it, for
most of them with the axis it points along; this flame streams along the entity's `-Z`, the
direction a Bevy camera looks along. `looking_to(Vec3::Y, Vec3::Z)` turns the entity so that
its `-Z` points up. You will see that line in most examples, because an emitter's shape
points along its entity's `-Z` unless the definition turns it.

`ParticleEffect` is immutable: to play another effect on the entity, to change its seed or to
restart it, insert the component again. It brings four more components with it (they are
required components, so they are always there): a `Transform`, `EffectInputs`,
`EffectControls` and `EffectTargets`. The next chapters use the last three.

## Drive it with `EffectInputs`

`EffectInputs` is what your game tells an effect every frame: the `intensity`, the level of
detail `lod` (both 0 to 1, both 1 by default) and eight free numbers, `params`. What the
intensity means is the effect's choice. For `thruster_flame` it is the throttle.

```rust
{{#include ../../../crates/bevy_simple_effects/examples/first_effect.rs:throttle}}
```

The effect reads it every frame, so change it as often as you like.

The four blocks above are the whole program,
[`first_effect.rs`](https://github.com/christ0pher/simple-effects/blob/main/crates/bevy_simple_effects/examples/first_effect.rs).
In a checkout of the repository it runs with:

```sh
cargo run -p bevy_simple_effects --example first_effect
```

The flame will look plainer than in the gallery. Particle colours go above 1, and such
values only glow on a camera that has Bevy's `Hdr` and `Bloom` components. The editor, in
which the gallery's pictures are taken, runs with bloom on.

## Run the editor

The editor is where you look at the presets and make your own effects. In a checkout:

```sh
devenv shell            # the project's shell: the pinned Rust toolchain and just
just editor --effect thruster_flame --scene pbr
```

`just editor` is `cargo run -p simple_effects_editor --` followed by the flags you give it.
`--scene pbr` shows the effect in a lit scene with metal that reflects it; without the flag
you get a grid. The shell comes from [devenv](https://devenv.sh); without it you need the
Rust toolchain that `rust-toolchain.toml` pins and `just`, or you call cargo yourself.

A few keys to start with: Up and Down change the intensity, Tab shows the next effect, Space
pauses, R restarts, V changes the scene, and dragging the mouse orbits the camera. The
toolbar's `Simple` view shows the effect's own few sliders and colours; `Advanced` shows
every parameter, each with an explanation when you hover over it.

## Read on

- [Concepts](concepts.md) names the parts of an effect.
- [Using the presets](presets.md) covers the presets that are files rather than built in,
  and what you can set per entity.
- [Making an effect in the editor](editor.md) goes through the editor's windows.

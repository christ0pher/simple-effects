# simple-effects

A small, deterministic particle and VFX library for [Bevy](https://bevyengine.org) 0.20, with an
effect editor you tune effects in live — by hand, or together with an agent over its control
CLI.

<p align="center">
  <a href="https://christ0pher.github.io/simple-effects/effects/campfire.html"><img src="site/clips/campfire.webp" alt="The campfire preset in motion: flames, sparks and smoke over an ember bed" width="32%"></a>
  <a href="https://christ0pher.github.io/simple-effects/effects/vacuum_explosion.html"><img src="site/clips/vacuum_explosion.webp" alt="The vacuum_explosion preset in motion: a flash, a ring of light, glowing gas and tumbling debris" width="32%"></a>
  <a href="https://christ0pher.github.io/simple-effects/effects/wind_gust_debris.html"><img src="site/clips/wind_gust_debris.webp" alt="The wind_gust_debris preset in motion: dust, sand and leaves carried by gusts of wind" width="32%"></a>
</p>

Three of the shipped presets, rendered by the editor offscreen. [The site](https://christ0pher.github.io/simple-effects/) (once the
project's pages are on) shows all of them, each with its controls, the code that spawns it and
what it costs; its source is [site/](site).

- **Effects are data.** An effect is a `NAME.effect.ron` file (or the Rust it exports to):
  emitters with shapes, rates, bursts and per-distance emission; properties as constants, curves
  over an input (age, speed, intensity, LOD, …) or curves of curves; fields (gravity, drag, air,
  radial, vortex, noise, planes); named looks (`soft_glow`, `streak`, `star`, `beam`, `flame`, `twinkle`, `glow`, `spikes`,
  `wisp`, `sprite` flipbooks, `six_way` lit smoke, `distortion` that bends the picture behind
  it: heat haze, shockwaves, lenses), ribbons, soft particles, lit particles,
  palette/blackbody tints and glow waves, child emitters (spawned at another emitter's
  particles' births, deaths or intervals)
  or your own particle shaders; effect lights; named controls for the people who use it.
- **Deterministic.** The same definition, seed and inputs give bit-identical particles.
- **Dense effects on the GPU.** An emitter can be simulated by a compute pass
  (`simulation: Gpu`): a million particles at 15 ms a frame on a laptop GPU, the CPU deciding
  only what is born; the same effect runs on the CPU where there is no GPU.
- **Bevy-native.** Effects are entities with a `ParticleEffect`; files load and hot-reload
  through Bevy's asset server; particles draw as camera-facing quads from one storage buffer per
  emitter.
- **An editor** with every parameter explained, a curve editor, undo/redo, a lit PBR scene with a
  live reflection probe, bloom/tonemapping/AA controls, stress copies and per-emitter cost, and
  a JSON-lines control server so an agent can read, change and screenshot the effect while you
  work in the windows.
- **A baker** that renders any effect offscreen into a flipbook atlas, or into six-way
  lightmaps for the `six_way` look ([docs/six-way.md](docs/six-way.md); for fluid-simulated
  smoke, export six-way maps from EmberGen instead).

**New to it? Read the guide:** getting started, the concepts, the presets, effect files, the
editor, working with an agent, performance, determinism. It is published at
<https://christ0pher.github.io/simple-effects/guide/> once the project's pages are on; its
source is [docs/guide](docs/guide/src/SUMMARY.md) (`just guide-serve` reads it locally). The
crate READMEs below are the reference.

| Crate | What |
|---|---|
| [`simple_effects`](crates/simple_effects) | the core: plain Rust, no engine |
| [`bevy_simple_effects`](crates/bevy_simple_effects) | the Bevy 0.20 adapter and the shipped presets |
| [`simple_effects_editor`](crates/simple_effects_editor) | the editor (egui) and its control CLI ([AGENTS.md](crates/simple_effects_editor/AGENTS.md)) |

```rust
use bevy::prelude::*;
use bevy_simple_effects::{EffectInputs, ParticleEffect, SimpleEffectsPlugin};

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, SimpleEffectsPlugin::default()))
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn((Camera3d::default(), Transform::from_xyz(0.0, 2.0, 8.0)));
            commands.spawn((
                ParticleEffect::named("thruster_flame"),
                EffectInputs::intensity(0.7),
                Transform::default(),
            ));
        })
        .run();
}
```

## Install

The crates are not on crates.io yet: take them from a release's tag. The adapter in your
game's `Cargo.toml`, and the editor as a program on your path:

```toml
[dependencies]
bevy_simple_effects = { git = "https://github.com/christ0pher/simple-effects", tag = "v0.1.0" }
```

```sh
cargo install --locked --git https://github.com/christ0pher/simple-effects --tag v0.1.0 simple_effects_editor
```

## Try it

```sh
devenv shell            # or: any Rust 1.99 toolchain (rust-toolchain.toml)
just editor --effect thruster_flame --scene pbr
just editor --load crates/bevy_simple_effects/assets/effects/missile_trail.effect.ron --motion line
```

Built in: `thruster_flame`, `sparks`, `muzzle_flash`, `laser_beam`, `dust_motes`, `smoke_trail`,
`vortex`; the other presets are files in
[crates/bevy_simple_effects/assets/effects](crates/bevy_simple_effects/assets/effects)
(`--load FILE`, or `simple_effects_editor ctl open NAME` for a running editor: its command
line for agents, [AGENTS.md](crates/simple_effects_editor/AGENTS.md)).

## Develop

```sh
just check      # fmt, clippy -D warnings, test layout and workflow lints, spec coverage, the guide, the site's pages, all tests
just test-gpu   # offscreen rendering tests (needs a GPU)
just guide      # the guide (docs/guide, an mdBook) into target/guide
just gallery    # the site's stills, clips and data (needs a GPU), then its pages
just pages      # the site's pages again from site/presets.json (no GPU)
```

Status and plans: [docs/STATUS.md](docs/STATUS.md). The behaviour spec: [docs/spec.md](docs/spec.md).
The commits from before the release: [docs/HISTORY.md](docs/HISTORY.md).
Releasing: [docs/RELEASING.md](docs/RELEASING.md).
Agents: [CLAUDE.md](CLAUDE.md). Built on Bevy 0.20.1.

## Contributing

Changes are welcome, from people and from the agents they work with. The work happens on the
`develop` branch and pull requests go there; `main` holds releases.
[CONTRIBUTING.md](CONTRIBUTING.md) says how a change is made (its rule in the spec first, tests
that name the rule) and what stays out (copied third-party content, `unsafe`, a new
dependency nobody agreed to). The [code of conduct](CODE_OF_CONDUCT.md) is the Contributor Covenant. A security
problem is reported privately, as [SECURITY.md](SECURITY.md) says.

## Licence

MIT OR Apache-2.0, at your option ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
Third-party notices: [crates/bevy_simple_effects/THIRD_PARTY.md](crates/bevy_simple_effects/THIRD_PARTY.md).

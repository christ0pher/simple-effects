# simple-effects

**Particles and visual effects for [Bevy](https://bevyengine.org) 0.20: deterministic, data-driven,
with a live editor that people and agents drive together.**

<p align="center">
  <a href="https://christ0pher.github.io/simple-effects/effects/campfire.html"><img src="site/clips/campfire.webp" alt="The campfire preset in motion: flames, sparks and smoke over an ember bed" width="32%"></a>
  <a href="https://christ0pher.github.io/simple-effects/effects/vacuum_explosion.html"><img src="site/clips/vacuum_explosion.webp" alt="The vacuum_explosion preset in motion: a flash, a ring of light, glowing gas and tumbling debris" width="32%"></a>
  <a href="https://christ0pher.github.io/simple-effects/effects/wind_gust_debris.html"><img src="site/clips/wind_gust_debris.webp" alt="The wind_gust_debris preset in motion: dust, sand and leaves carried by gusts of wind" width="32%"></a>
</p>

<p align="center">
  <a href="https://christ0pher.github.io/simple-effects/guide/"><b>Guide</b></a>
  &nbsp;·&nbsp;
  <a href="https://christ0pher.github.io/simple-effects/"><b>Gallery</b></a>
  &nbsp;·&nbsp;
  <a href="https://christ0pher.github.io/simple-effects/api/"><b>API docs</b></a>
  &nbsp;·&nbsp;
  <a href="CHANGELOG.md"><b>Changelog</b></a>
</p>

Three of the shipped presets, rendered by the editor offscreen. The site with the guide and
the gallery goes online with the project's pages; until then the guide's source is
[docs/guide](docs/guide/src/SUMMARY.md) and the gallery's is [site/](site).

## What you get

| | |
|---|---|
| **Effects are data** | One `NAME.effect.ron` file per effect, hot-reloaded while the game runs, exportable to Rust. |
| **Presets** | More than 50 ready effects with named controls: fire, smoke, explosions, weather, magic, sci-fi, status auras. |
| **Looks** | Glow, streaks, flames, beams, flipbook sprites, lit six-way smoke, distortion (heat haze, shockwaves), ribbons, mesh particles, or your own shader. |
| **Motion** | Gravity, drag, wind, vortices, noise, attraction, collision planes; child emitters at births and deaths; curves over age, speed and intensity. |
| **Physics** | Moving obstacles that push particles aside, and particles as physics bodies, with Avian (optional). |
| **Light** | Effects carry real lights; particles can be lit by the scene and fade softly into geometry. |
| **CPU or GPU** | The same effect runs on the CPU or in a compute pass: a million particles at 15 ms a frame on a laptop GPU. |
| **Deterministic** | The same definition, seed, inputs and time steps give bit-identical particles. |
| **Editor** | Every parameter explained, a curve editor, undo and redo, a lit scene, the cost of every emitter. |
| **Agents** | A control command line: an agent reads, changes and screenshots the effect while you work in the windows. |
| **Baker** | Renders any effect offscreen into a flipbook atlas or into six-way lightmaps. |

The details are in the guide's [Concepts](docs/guide/src/concepts.md) and
[Performance](docs/guide/src/performance.md) chapters, and in the adapter's README:
[the file format](crates/bevy_simple_effects/README.md#the-file-format),
[the looks](crates/bevy_simple_effects/README.md#named-looks),
[simulation on the GPU](crates/bevy_simple_effects/README.md#simulation-on-the-gpu),
[physics bodies](crates/bevy_simple_effects/README.md#particles-as-physics-bodies),
[custom shaders](crates/bevy_simple_effects/README.md#custom-particle-shaders). Baking:
[docs/six-way.md](docs/six-way.md).

## Quick start

The crates are not on crates.io yet: take them from a release's tag. The adapter in your
game's `Cargo.toml`:

```toml
[dependencies]
bevy_simple_effects = { git = "https://github.com/christ0pher/simple-effects", tag = "v0.1.0" }
```

Add the plugin and spawn an effect by its name:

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

More in [Getting started](docs/guide/src/getting-started.md) and
[Using the presets](docs/guide/src/presets.md).

## The editor

Install it as a program on your path, and open an effect in a lit scene:

```sh
cargo install --locked --git https://github.com/christ0pher/simple-effects --tag v0.1.0 simple_effects_editor
simple_effects_editor --effect thruster_flame --scene pbr
```

In a checkout of this repository (`devenv shell`, or any Rust 1.99 toolchain):

```sh
just editor --effect thruster_flame --scene pbr
just editor --load crates/bevy_simple_effects/assets/effects/missile_trail.effect.ron --motion line
```

Seven effects are built in (`thruster_flame`, `sparks`, `muzzle_flash`, `laser_beam`,
`dust_motes`, `smoke_trail`, `vortex`); the other presets are files in
[crates/bevy_simple_effects/assets/effects](crates/bevy_simple_effects/assets/effects), opened
with `--load FILE`. The guide walks through
[making an effect](docs/guide/src/editor.md) and
[working with an agent](docs/guide/src/agents.md); the agents' command reference is
[AGENTS.md](crates/simple_effects_editor/AGENTS.md).

## The crates

| Crate | What |
|---|---|
| [`simple_effects`](crates/simple_effects) | the core: plain Rust, no engine |
| [`bevy_simple_effects`](crates/bevy_simple_effects) | the Bevy 0.20 adapter and the shipped presets |
| [`simple_effects_editor`](crates/simple_effects_editor) | the editor (egui) and its control command line |

Each crate's README is its reference. Built on Bevy 0.20.1.

## Documentation

| | |
|---|---|
| [The guide](docs/guide/src/SUMMARY.md) | getting started, concepts, presets, effect files, the editor, agents, performance, determinism; published at <https://christ0pher.github.io/simple-effects/guide/> |
| [docs/spec.md](docs/spec.md) | what the library does, as numbered rules that tests name |
| [docs/STATUS.md](docs/STATUS.md) | what is done and what is planned |
| [CHANGELOG.md](CHANGELOG.md) | what changed in each version |
| [docs/HISTORY.md](docs/HISTORY.md) | the commits from before the release |

## Develop

```sh
just check      # everything a pull request must pass: formatting, lints, spec coverage, the guide, the site's pages, all tests, no new duplicate test
just test-gpu   # offscreen rendering tests (needs a GPU)
just guide      # the guide (docs/guide, an mdBook) into target/guide
just gallery    # the site's stills, clips and data (needs a GPU), then its pages
```

Releasing: [docs/RELEASING.md](docs/RELEASING.md). For agents: [CLAUDE.md](CLAUDE.md).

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

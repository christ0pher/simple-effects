# Determinism and the spec

The library promises that an effect plays the same way every time. This chapter says exactly
what that covers, how the project's rules are written down and tested, and how to
contribute.

## The same seed gives the same particles

Two instances of one definition, with the same seed and given the same updates, hold the
same particles bit for bit. An update is a time step, the inputs and the transform, together
with whatever else the caller has set on the instance: its control values, its target
points, the obstacles around it, and whether its GPU emitters are simulated on the GPU. The
core reads nothing beyond what it is handed, no clock and no global state, and every emitter
draws its random numbers from its own generator, seeded from the instance's seed and the
emitter's place in the effect.

```rust
{{#include ../../../crates/bevy_simple_effects/examples/same_seed.rs:imports}}
```

```rust
{{#include ../../../crates/bevy_simple_effects/examples/same_seed.rs:run}}
```

That is the whole of
[`same_seed.rs`](https://github.com/christ0pher/simple-effects/blob/main/crates/bevy_simple_effects/examples/same_seed.rs).
The example needs no window:

```sh
cargo run -p bevy_simple_effects --example same_seed
```

## What that covers

- **One build.** The promise is for one build of your program. It is not made across
  compilers or platforms.
- **The same updates.** In a game the adapter steps each effect by the frame's time, and
  frame times vary from run to run. Two runs are identical when their time steps are. The
  editor's seek and its `--frames` runs use fixed steps of 1/60 s for that reason, which is
  why the same moment of an effect always looks the same there.
- **The seed.** An entity's seed is 0 unless you set it with `with_seed`. The seed moves
  what is random: where a particle is born, how long it lives, and which variant an entity
  plays of an effect whose controls carry a spread. It does not move the clock of a rate: two
  instances started in the same frame emit on the same frames whatever their seeds.
- **Controls and prewarm.** An instance with its own control values runs bit for bit as an
  instance of a definition that holds those values (with a spread, the values of its
  variant). A prewarmed instance is bit for bit an
  instance without the prewarm that was played for that long in steps of 1/60 s, standing
  where it starts and with its first update's inputs. A prewarm is at most 600 such steps,
  10 seconds.
- **GPU emitters.** What is born is decided on the CPU and is the same bit for bit. The
  particles are then moved by the GPU's own arithmetic, which is close to the CPU's and not
  identical to it: in the project's test of a moving emitter in wind and noise, every
  particle's position after 150 frames is within 0.2 % of the CPU's.

## The spec

The library's behaviour is written down as numbered rules in
[`docs/spec.md`](https://github.com/christ0pher/simple-effects/blob/main/docs/spec.md):
`SFX-012` is the rule above. A rule has a title, the rule itself, and the test files that
prove it. A test names the rules it proves in a comment above it, such as
`// spec: SFX-012`, and a script checks that every rule is named by at least one test:

```sh
just spec                # the coverage: untested rules, unknown ids, missing test files
just spec SFX-012        # one rule: its title and the tests that name it
```

Some rules carry a `Source` line that cites a path starting with `src/`. Those point into
the Freelancer decompilation the library was modelled on. They are there for information
only.

Two habits of the code base follow from the rules and are worth knowing when you read it:

- **Functional core, imperative shell.** Decisions and arithmetic are pure functions in the
  core crate, tested without Bevy. The adapter gathers time, transforms and assets, calls
  the core and uploads the result.
- **Shaders mirror the core.** A shader computes only what a core function also defines and
  a test pins, so the CPU can predict what the GPU draws.

## Tests

Each crate's integration tests build into one test binary; they are modules of
`tests/it/main.rs`. (The core also has a few unit tests beside its code.) Tests that render
need a GPU and are skipped unless the environment variable `FL_GPU_TESTS` is set to 1.

```sh
just check               # formatting, lints, the test layout, spec coverage, docs, all tests
just test-gpu            # the rendering tests, offscreen
```

## Contributing

- **Spec first.** A change of behaviour adds or amends its rule before the code, and comes
  with tests that name the rule. A failing test means the code, or the reading of the rule,
  is wrong; tests are not loosened to pass.
- **Effects are data.** A new value an author can tune goes into the definition with a
  default, so older files read the same, and gets its explanation.
- **The core stays free of the engine.** No Bevy and no editor code in `simple_effects`.
- **No copied third-party content.** Nothing is copied from a game's files or from another
  library's assets or sources. Inspiration is welcome: build it anew and say where the idea
  came from, in a preset's `provenance` or a rule's source line.
- Run `just check` before you send a change.

How a change is made, the two branches and what a pull request needs are in
[`CONTRIBUTING.md`](https://github.com/christ0pher/simple-effects/blob/main/CONTRIBUTING.md)
at the repository's root.

Each crate has a short `CONTRIBUTING.md` on the test layout and faster builds, for example
[the adapter's](https://github.com/christ0pher/simple-effects/blob/main/crates/bevy_simple_effects/CONTRIBUTING.md).
The licence is MIT OR Apache-2.0, at your option.

## Read on

- [`docs/spec.md`](https://github.com/christ0pher/simple-effects/blob/main/docs/spec.md):
  the rules.
- [`docs/STATUS.md`](https://github.com/christ0pher/simple-effects/blob/main/docs/STATUS.md):
  what is done, what is proposed, and the open items of each unit.
- [`CLAUDE.md`](https://github.com/christ0pher/simple-effects/blob/main/CLAUDE.md): the
  project's rules in full. It is written for coding agents and reads well for people.

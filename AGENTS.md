# AGENTS.md — simple-effects

A small, deterministic particle and VFX library for Bevy 0.20 with a live effect editor. This
file is for coding agents of any kind; it is short on purpose and points to the two texts that
hold the detail.

## Working on the library

Read [CLAUDE.md](CLAUDE.md) first: the crates, the rules (Bevy-native, an engine-free and
deterministic core, effects as data, functional core and imperative shell, spec first, no
copied third-party content in git), the dev environment and the working conventions. It applies to every
agent, not only to Claude. The rules of behaviour are in [docs/spec.md](docs/spec.md)
(`SFX-NNN`), the state of the work in [docs/STATUS.md](docs/STATUS.md).

Changes go to the `develop` branch, by pull request; `main` holds releases only.
[CONTRIBUTING.md](CONTRIBUTING.md) says what a pull request needs, for agents as for people.

```sh
devenv shell            # or: the toolchain of rust-toolchain.toml, just, cargo-nextest, python3
just check              # fmt, clippy -D warnings, test layout, spec coverage, all tests
just test-gpu           # offscreen rendering tests (needs a GPU)
```

## Making or tuning an effect with the editor

The editor has a control server and a command line to it, `simple_effects_editor ctl …`: read
an effect's parameters with their explanations, change them, take screenshots, watch what the
user does in the windows. Its guide is
[crates/simple_effects_editor/AGENTS.md](crates/simple_effects_editor/AGENTS.md); an installed
editor prints the same text with `simple_effects_editor ctl guide`, and every command with
`simple_effects_editor ctl --help`.
The crates are not on crates.io yet: take them from a release's tag.

```sh
cargo install --locked --git https://github.com/christ0pher/simple-effects --tag v0.1.0 simple_effects_editor
```

The skills under `.claude/skills/` are plain Markdown and usable by any agent:
`effect-live-session` (an effect made live with the user) and `effects-unit` (one unit of
work on the library, from its spec rules to its record).

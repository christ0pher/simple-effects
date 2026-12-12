# Contributing to simple-effects

Changes are welcome: a fix, a preset, a feature, a better sentence in the guide. This file says
how a change is made here and what a pull request needs. It holds for people and for the coding
agents they work with. Everyone taking part keeps to the [code of conduct](CODE_OF_CONDUCT.md).
A security problem is not reported in an issue or a pull request: [SECURITY.md](SECURITY.md)
says how.

For anything larger than a fix, open an issue first and say what you want to build. The plans
and the open items of each finished unit are in [docs/STATUS.md](docs/STATUS.md).

## The environment

The repository's own shell is [devenv](https://devenv.sh) (Nix). `devenv shell`, or direnv
through `.envrc`, gives the pinned Rust and every tool the commands below call.

Without Nix you need:

- Rust at the version [rust-toolchain.toml](rust-toolchain.toml) pins (with rustup, `cargo`
  in the checkout uses it);
- from the tools [devenv.nix](devenv.nix) provides: `just` and `cargo-nextest` for the
  checks, `mdbook` at exactly the version the [justfile](justfile) names (`mdbook_version`,
  0.5.4 today) for the guide, `zizmor` and `actionlint` at the versions it names for the
  workflows' lint, and `jq` and `ffmpeg` only for the site's pictures;
- `python3` and `bash` for the scripts under `scripts/`;
- on Linux, Bevy's system libraries (ALSA, udev, Wayland, xkbcommon; `devenv.nix` lists
  them).

Where that is not at hand, the plain `cargo` commands of
[.github/workflows/ci.yml](.github/workflows/ci.yml) are what CI runs on Linux, macOS and
Windows: formatting, clippy, the tests, the doc tests, the examples.

Each crate has a short `CONTRIBUTING.md` of its own on the layout of its tests and on faster
builds with sccache: [the core's](crates/simple_effects/CONTRIBUTING.md),
[the adapter's](crates/bevy_simple_effects/CONTRIBUTING.md) and
[the editor's](crates/simple_effects_editor/CONTRIBUTING.md).

## The checks

```sh
just check      # what a pull request must pass: fmt, clippy -D warnings, the test layout,
                # the workflows' lint, spec coverage, the API docs, the guide, the site's
                # pages, all tests, and no new duplicate test
just test-gpu   # the offscreen rendering tests (needs a GPU)
just test-overlap  # tests another test already covers (`--explain NAME` for one test)
just spec       # the spec's rule coverage; `just spec SFX-012` shows one rule and its tests
just guide      # the guide (docs/guide, an mdBook) into target/guide
just pages      # the site's pages again from site/presets.json
```

**Duplicate tests** (spec SFX-343..SFX-346). `just test-overlap` (`cargo xtask test-overlap
--check`) builds the workspace's call graph with rust-analyzer and fails on a test that
another test already covers (the same rules, its functions reached at most two calls away)
and on tests that check the same functions under the same rules. Merge such a test into the
one covering it, or make the group one test with its cases; when its own assertions matter,
accept it in `xtask/test-overlap-accepted.toml` with the reason. The tool cannot see what a
test asserts, only what it reaches, so read both tests before you merge;
`target/test-overlap/candidates.md` is the whole report. The file's entries marked
`baseline` were there before the check and are not reviewed yet.

CI runs what `just check` runs, with plain cargo. Its runners have no GPU, so the rendering
tests are skipped there: when your change touches what is drawn (the adapter's rendering, a
shader, a look, a preset), run `just test-gpu` yourself and say in the pull request on which
GPU.

## How a change is made

1. **The rule first.** What the library does is written down in [docs/spec.md](docs/spec.md)
   as rules `SFX-NNN`. A change of behaviour adds its rule (the next free number) or amends
   an existing rule in place and says so, before the code.
2. **Tests that name their rules.** Each test carries a comment `// spec: SFX-NNN` for the
   rules it proves, and `just spec` shows a rule that no test names. Tests are modules of
   `crates/<crate>/tests/it/main.rs`; arithmetic gets property tests, and whatever reaches
   particles is compared bit for bit.
3. **Never loosen a test.** A failing test means the code is wrong, or the reading of the
   rule is. A test is not weakened, deleted or exempted to make a change pass. When a rule
   itself changes on purpose, the rule and its tests change together, and the pull request
   says so.
4. **New fields are opt-in.** Effects are data: what an author tunes is a field of
   `EffectDef`. A new field carries `serde(default)` and a default that keeps existing effect
   files and their particles as they are; it appears in the parameter tree with its
   explanation, in the RON files, in the exported Rust and in the editor.
5. **The core stays engine-free and deterministic.** `simple_effects` has no Bevy and no
   egui. The same definition, seed, inputs and steps give the same particles, bit for bit: no
   wall clock, no unseeded randomness and no hash-map order may reach them.
6. **Visual changes come with pictures.** Attach a picture or a clip from before the change
   and one from after it to the pull request (`just editor` opens the editor; its command line
   takes screenshots). They are not committed: `screenshots/` is ignored.
7. **The texts move with the code.** A change a user of the crates will notice gets a line
   under `Unreleased` in [CHANGELOG.md](CHANGELOG.md). The crates' READMEs, the editor's
   [AGENTS.md](crates/simple_effects_editor/AGENTS.md) and the guide change in the same pull
   request as the commands and parameters they describe; tests hold the guide to the code.

## What does not go in

- **No copied third-party content.** Nothing is copied from a game's files or from another
  library's assets or sources: no textures, meshes, effect definitions or data tables, no
  code or text taken over. Inspiration is welcome and expected: how an effect looks in a
  game, a technique from a book, a paper or a talk, how another engine solves a problem.
  Build it anew and say where the idea came from (a preset's `provenance`, a rule's
  `Source:` line). Keep reference material of your own under `local/`, which is ignored.
- **No new dependency without the maintainer's yes.** Ask in an issue first. The library
  uses Bevy's own concepts; Avian only behind the optional `avian` feature, for particles as
  physics bodies and obstacles; egui in the editor and nowhere else.
- **No `unsafe`** (the workspace denies it) and no platform-specific code in the three
  crates (the repository's scripts are bash and Python, and the tests that run them are
  Unix-only).
- **No personal data.** No e-mail address, no home path, no machine name in a file.

## Branches and pull requests

- **`develop`** is the default branch. The work happens there, and pull requests go there.
- **`main`** holds releases only. It receives `develop` at a release; the tags `v*` point at
  it and the published site is built from it. A pull request into `main` from anything but
  this repository's `develop` or a branch of it named `release/…` or `hotfix/…` fails a
  check.

To send a change: fork the repository, make a branch from `develop`, commit, run `just check`
(and `just test-gpu` when drawing changed), and open the pull request against `develop`. The
template asks for what is said here. The maintainer reviews every pull request.

## Commits

Small commits, each holding code together with its tests. The subject says what changed and
names the unit or the rule where there is one, as the history does.

## Working with agents

Contributions made with coding agents are welcome, under the same rules as any other; the
library and its editor are built to be worked on that way. [AGENTS.md](AGENTS.md) is where an
agent starts: it leads to the rules in [CLAUDE.md](CLAUDE.md), to the skills under
`.claude/skills/` and to the editor's command line. Whoever opens the pull request answers for
it: read what the agent wrote, run the checks, and make sure it copied nothing from others.

## Licence

The crates are licensed under MIT OR Apache-2.0, at your option
([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)). What comes in is licensed as
what goes out:

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion
in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above,
without any additional terms or conditions.

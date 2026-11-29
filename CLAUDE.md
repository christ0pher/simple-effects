# CLAUDE.md — simple-effects

A small, deterministic particle/VFX library for **Bevy 0.20**, with a live effect editor that
people and agents drive together. Licence MIT OR Apache-2.0. It started as a lane of a
Freelancer reimplementation on Bevy (christ0pher/flx, branch `simple-effects`, units SE0..SE2e)
and was moved here; nothing game-specific is in it.

**Status: [docs/STATUS.md](docs/STATUS.md)** (units done, proposed units SE3..SE6, open items).
**User guide: [docs/guide](docs/guide/src/SUMMARY.md)** (an mdBook; its code is included from the
examples and its names are held to the code by tests, SFX-251: change it with what it describes).
**Site: [site/](site/index.html)** (the front page, a page per preset, stills, thumbnails and
clips; made by `just gallery`, its pages by `just pages` from `site/presets.json`; SFX-203,
SFX-252: a preset whose name, description, duration, prewarm, controls or capacity changed fails
the tests until it is made again; the measured numbers and the pictures are not held, they
need the GPU).
**Spec: [docs/spec.md](docs/spec.md)** (rules `SFX-001`…). **Decision record:
[docs/decisions/0011-simple-effects.md](docs/decisions/0011-simple-effects.md)** (why our own
library, its shape, route (b) drawing).

## Crates

| Crate | Role |
|---|---|
| `crates/simple_effects` | the core, plain Rust (`glam`, `serde`/`ron` behind features), no engine: curves (eases, Hermite/Bézier, loops, baked tables), properties (constant, curve over an input, curve of curves), emitters (shapes, rate/per-distance/bursts, capacity), fields, the stable-order SoA pool with PCG32, packed render batches and their WESL layout, what a GPU-simulated emitter keeps and hands the GPU (`gpu`: slots, spawns, tables, the step; SFX-146..SFX-150), the parameter tree (`param`, `doc`), RON io and Rust code generation, light definitions, looks, controls |
| `crates/bevy_simple_effects` | the Bevy adapter: `SimpleEffectsPlugin` (`headless()` without rendering), `ParticleEffect` by name/file, `EffectInputs`, the `EffectRegistry` and built-in presets, effect files as assets with hot reload (`EffectFilesPlugin`), one draw entity per emitter from a storage buffer, `ParticleBase` + `LookMaterial` (`src/looks/*.wesl`) and custom extension shaders, the compute pass that simulates `simulation: Gpu` emitters (`src/gpu.rs`, `src/compat/simulate.rs`, `src/simulate.wesl`; SFX-151), effect lights, the reflection probe; the presets in `assets/effects/*.effect.ron` |
| `crates/simple_effects_editor` | the editor (the only crate with egui, `bevy_egui` 0.43.1): functional core `model` (`EditorState`, `EditorAction` → `update` → `Effect`s) and shell (egui windows, keys, `apply_actions`); the control server for agents (`--control ADDR`, `simple_effects_editor ctl …`, JSON lines over TCP); [AGENTS.md](crates/simple_effects_editor/AGENTS.md) is its command reference |

## Rules

1. **Bevy-native, no extra plugins.** Use Bevy 0.20's own concepts (components, required
   components, observers, messages, ordered `SystemSet`s, assets, `ExtendedMaterial`,
   render-world extraction). No other third-party Bevy plugins or engine crates without the
   user's decision; egui (`bevy_egui`) is approved **for the editor only**; Avian (`avian3d`) is
   approved behind the optional `avian` feature (particles as physics bodies, obstacles; on by
   default in the editor, off in the adapter). Load the
   `bevy-native` skill when planning or reviewing adapter/editor code.
2. **The core stays engine-free and deterministic.** `simple_effects` has no Bevy and no egui.
   Same definition + seed + inputs + steps → bit-identical particles (SFX-012). No wall clock,
   no `HashMap` iteration or unseeded randomness reaching particles.
3. **Effects are data first.** Everything an author tunes lives in `EffectDef` (RON files),
   shows up in the parameter tree with its `doc` entry, exports to Rust, and is editable in the
   editor and over `ctl` without extra UI code. New fields get `serde(default)` so old files
   read the same.
4. **Functional core, imperative shell**, everywhere. Decisions and arithmetic are pure
   functions over plain data (inputs in, values out, no I/O, no clock, no globals); the shell
   only gathers inputs, calls the core and applies what it returns.
   - `simple_effects` is the core: `EffectInstance::update`, fields, emission, curves, looks'
     numbers (`look::twinkle_pulse` and friends mirror the shaders), `param`, `io`, `codegen`
     are all pure; new behaviour goes there first and is tested there without Bevy.
   - `bevy_simple_effects` is a shell: it reads time, transforms and assets, calls the core
     and uploads the batch. A shader computes only what a core function also defines (and a
     test pins), so the CPU can predict what the GPU draws.
   - The editor: `model` is its core (`EditorState`, `EditorAction` → `update` → `Effect`s,
     export/parse); windows, keys and `ctl` are shells that all go through `EditorAction`s:
     one path, undoable, all-or-none (a refused action changes nothing).
5. **Spec first, lots of tests.** A unit adds its rules to `docs/spec.md` before the code; each
   test names its rules (`// spec: SFX-NNN`). A failing test means the code or the reading of
   the rule is wrong: never loosen a test. `just spec` checks coverage.
6. **No copied third-party content in git** (loosened by the user, 2026-11-29). Nothing is
   copied from a game's files or from another library's assets or sources: no textures,
   meshes, effect definitions or data tables, no code or text taken over. Inspiration is fine
   and expected (how a game's effect looks, a technique from a book, a paper or a talk, how
   another engine solves a problem): build it anew and say where the idea came from (a
   preset's `provenance`, a rule's `**Source:**` line). Keep reference material under `local/`
   (ignored); screenshots go to `screenshots/` (ignored). `**Source:**` lines citing `src/…`
   point into the Freelancer decompilation the library was modelled on (code defaults and
   semantics, not data), for information only.
7. **Portable.** Linux, macOS, Windows; no platform-specific code in the crates (the scripts
   are bash and Python, and the tests that run them are Unix-only). `unsafe` is denied.
8. **Bevy version.** Bevy **0.20.1** (it holds the fix bevyengine/bevy#26090 the particle
   storage buffers need; the patched `vendor/bevy_render-0.20.0` is gone since 2026-11-15).

## Dev environment

**devenv.sh** (Nix); there is no global Rust toolchain on the dev machine, so work inside
`devenv shell` (direnv loads it via `.envrc`). Rust is pinned in `rust-toolchain.toml` (1.99.1);
the shell has just, cargo-nextest, cargo-watch, ripgrep, jq, mdbook, ffmpeg, zizmor, actionlint
and sccache
(`RUSTC_WRAPPER=sccache`).

```
devenv shell
just check              # fmt + CI's clippy commands + lint-tests + lint-workflows + spec coverage + the guide + pages-check + all tests (= devenv test)
just lint-workflows     # zizmor and actionlint over .github/workflows (the versions CI uses; SFX-256)
just guide              # the user guide (docs/guide, an mdBook) into target/guide; guide-serve: live at :3000
just gallery [NAMES…]   # the site's stills, clips and site/presets.json, then its pages (needs a GPU; every preset or the named)
just pages              # the site's pages again from site/presets.json (no GPU); pages-check: fails when they differ
just test-gpu           # offscreen rendering tests (FL_GPU_TESTS=1, needs a GPU)
just spec [SFX-NNN…]    # the spec's rule coverage
just editor [FLAGS]     # the editor, windowed (e.g. --effect missile_trail --scene pbr)
just editor-ctl [ADDR]  # the editor with its control server
just examples           # build the examples
```

- **One test binary per crate:** integration tests are modules of `crates/<c>/tests/it/main.rs`
  (`<name>.rs` + `mod <name>;`); crates without unit tests in `src/` set `[lib] test = false`.
  `just lint-tests` checks both.
- GPU tests skip unless `FL_GPU_TESTS=1` is set.
- Dev profile: our crates at `opt-level = 1`, dependencies at 3, no debug info.

## Working with the editor (agents)

Start it in the background (`run_in_background`) with `--control 127.0.0.1:0`, read the
address from the `{"event":"listening","addr":…}` line (Bevy logs to stderr too: grep for it),
and call `target/debug/simple_effects_editor ctl --addr ADDR …` through a shell function defined
in the same command. Prefer the simple controls (`quick.*`, `control.NAME`) to key edits; take
`screenshot --viewport` and read the PNG; never overwrite what the user changed in the windows
(`watch --source user`). Skill **`effect-live-session`** is the whole flow; AGENTS.md has every
command. Gotchas: `get --ron NAME` (positional, not `--emitter`), `apply FILE --emitter NAME`,
`--effect NAME` at startup knows only the built-in effects: open another file with `--load FILE`.

## Skills

In `.claude/skills/` (committed):

- `effects-unit`: one STATUS.md unit end to end (prepare with spec rules, implement, verify
  with an independent review, fix, record).
- `effect-live-session`: making or tuning an effect live with the user in the editor.
- `bevy-native`: Bevy 0.20 API tables, planning and verification checklists, `src.sh` lookups
  in the pinned sources, `suspects.sh` for a diff.
- `spec-coverage`: the spec's rule coverage and what pass means.
- `history-search`: why and when something changed, across `docs/HISTORY.md` (the commits
  from before the release: this repository's private predecessor and christ0pher/flx before
  it, each newest first) and this repository's git log (`scripts/history.py`).

## Next work: ready for the Freelancer port's effects

The port (christ0pher/flx, a checkout at `~/Development/freelancer`) will draw all of the
game's effects with this library: its units FX1 (read the game's effect files), FX2 (each game
effect converted to an `EffectDef` at load, from the user's local data, never committed) and
FX3 (the ships' engine flames and trails from the throttle). The port converts; this library
must be able to express what the game's effect engine (ALE, `src/alchemy` of the decomp) does.
What is still missing, in `docs/STATUS.md`:

- **The 14 gaps of "FX2 retail mapping"** (frequency's time fraction, burst keys, max
  particles as a curve over the live count, inherited velocity and motion compensation, the
  LOD as a curve, emitter and field transforms, field frames, the generator, the collide
  plane's band, the dust field's age rewrite, the beam marker, field lifetimes and order,
  shape and field numbers as curves over age, the spawn-time kill). Each becomes an opt-in
  option of the definition (the defaults keep today's behaviour) with a rule and a test against
  the transcription in `crates/simple_effects/tests/it/alchemy.rs`.
- **SE3** ribbons and trails (the beam appearance's ribbons), **SE4** mesh particles and child
  effects (particles that spawn effects per particle and at death), **SE5** sorting and soft
  particles; flipbooks (texture frames over age) and the other appearances (velocity-stretched,
  across the velocity, in the node's frame, view-space dust streaks) where the looks do not
  cover them yet.
- The port's research on the game's effects is `~/Development/freelancer/docs/port/research/effects.md`
  (and `docs/re/alchemy.md` there). Read it for semantics; copy **no** data from the game's
  files into this repository (rule 6).

Run them as units (`effects-unit`), one at a time, in the order the user picks; propose an
order first (the gaps FX2 needs most: the curve inputs and transforms, then appearances).

## Working conventions

- Units run one at a time; each is verified (`just check`, `just test-gpu`, an independent
  review) before the next. Record each in `docs/STATUS.md` (done date, what landed, test counts,
  open items).
- Small commits, code with its tests. Rust 2024, `clippy -D warnings`.
- Update the crate READMEs and `AGENTS.md` in the same change as the commands or parameters
  they describe.
- Visual changes come with screenshots (before and after) for the user.
- **Branches (SFX-253):** the work and its pull requests go to `develop` (the default branch);
  `main` holds releases only (it receives `develop` at a release; the tags `v*` and the Pages
  site come from it; CI refuses any other pull request into it). What a contributor's pull
  request needs is in [CONTRIBUTING.md](CONTRIBUTING.md).
- **Version 0.1.0, released as a signed tag; not on crates.io** (the user, 2026-11-29; the
  repository variable `PUBLISH_TO_CRATES_IO` is unset, so `release.yml` publishes nothing). The
  install lines in the READMEs, the guide, the site and AGENTS.md name the tag, and a test
  holds them to the workspace version (SFX-199).
- **Release and GitHub settings:** [docs/RELEASING.md](docs/RELEASING.md) is the checklist;
  `scripts/github-settings.sh OWNER/REPO` prints what it would set on GitHub (rulesets, security
  settings, environments; payloads in `.github/rulesets/` and `.github/settings/`) and changes
  something only with `--apply`, which is the user's to run (SFX-254).
- Commit only when the user asks; push only to this repository's `origin`.

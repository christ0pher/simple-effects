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
| `crates/simple_effects` | the core, plain Rust (`glam`, `serde`/`ron` behind features), no engine: curves (eases, Hermite/Bézier, loops, baked tables), properties (constant, curve over an input, curve of curves), emitters (shapes, rate/per-distance/bursts, capacity), fields, the stable-order SoA pool with PCG32, packed render batches and their WESL layout, what a GPU-simulated emitter keeps and hands the GPU (`gpu`: slots, spawns, tables, the step; SFX-146..SFX-150), the parameter tree (`param`, `doc`), RON io and Rust code generation, light definitions, looks (incl. the `shape` marks, SE23), controls with per-instance values and spreads (`quick`: SE22, SE29 whole-number sliders, SE30 variance) |
| `crates/bevy_simple_effects` | the Bevy adapter: `SimpleEffectsPlugin` (`headless()` without rendering), `ParticleEffect` by name/file, `EffectInputs`, the `EffectRegistry` and built-in presets, effect files as assets with hot reload (`EffectFilesPlugin`), one draw entity per emitter from a storage buffer (one shared by the draws simulated on the CPU, SFX-351), `ParticleBase` + `LookMaterial` (`src/looks/*.wesl`) and custom extension shaders, the compute pass that simulates `simulation: Gpu` emitters (`src/gpu.rs`, `src/compat/simulate.rs`, `src/simulate.wesl`; SFX-151), effect lights, the reflection probe; the presets in `assets/effects/*.effect.ron` |
| `crates/simple_effects_editor` | the editor (the only crate with egui, `bevy_egui` 0.43.1): functional core `model` (`EditorState`, `EditorAction` → `update` → `Effect`s) and shell (egui windows, keys, `apply_actions`); the control server for agents (`--control ADDR`, `simple_effects_editor ctl …`, JSON lines over TCP); [AGENTS.md](crates/simple_effects_editor/AGENTS.md) is its command reference |
| `xtask` | the repository's tools, not published: `cargo xtask test-overlap` (tests another test already covers, from rust-analyzer's index and the `// spec:` rules; ported from flx; `--check` against `xtask/test-overlap-accepted.toml`) |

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
just test-overlap       # no new duplicate test (cargo xtask test-overlap --check; SFX-343..SFX-346)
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
- `effect-author`: making or changing an effect alone with `kit` (catalogue, archetypes and
  recipes, lint, contact sheets, sweeps and variations, snapshots), the user shown the sheets.
- `bevy-native`: Bevy 0.20 API tables, planning and verification checklists, `src.sh` lookups
  in the pinned sources, `suspects.sh` for a diff.
- `spec-coverage`: the spec's rule coverage and what pass means.
- `history-search`: why and when something changed, across `docs/HISTORY.md` (the commits
  from before the release: this repository's private predecessor and christ0pher/flx before
  it, each newest first) and this repository's git log (`scripts/history.py`).

## Next work

What is open lives in `docs/STATUS.md`; as of 2026-12-02 (0.1.0 is released as a signed tag,
REL1..REL7 are done):

- **After the release** (REL7's open items): six CodeQL alerts judged false positives, not
  dismissed (the user decides); `fl_beam` on the site (an empty still, a description that
  cites the port's documents); the site's pages not yet looked at in a browser; crates.io
  later (`docs/RELEASING.md`; the manifests' docs.rs links are dead until then); the
  Dependabot pull requests against `develop`; the port's pin on the tag `v0.1.0`; later, a
  viewer in the browser (WebGPU) on the site. The repository is public: commit and push only
  when the user asks; work reaches `develop` by pull request (CONTRIBUTING.md).
- **Effect packs still queued:** EP13 destruction, EP16 strategy and interface, EP17
  celebration, EP6 textured (needs SE17), EP7 combat II (needs SE19), EP9 2D (needs SE2m).
  The arena packs (EP12, EP18, EP19, EP20) are done.
- **Features proposed:** SE17 textures, SE19 decals, SE25 emission from a skinned mesh, SE26
  view-space emitters, SE27 settle and rest, SE28 thin-film look, SE2m 2D. Presets that could
  move to newer features (the orbit field, the shape marks, every-Nth triggers) are named in
  those units' write-ups; they are not rewritten unasked.
- **The Freelancer port's effects** (christ0pher/flx, a checkout at `~/Development/freelancer`;
  FX1 read the game's effect files, FX2 convert each to an `EffectDef` at load from the user's
  local data, FX3 engine flames and trails). Of the 14 gaps of "FX2 retail mapping" FX2a..FX2e
  closed all but 8 (alchemy's generator: same distributions, other numbers), 9 (the collide
  plane's trigger band) and 11 (the beam marker as a ribbon's end anchor). The port's research
  is `~/Development/freelancer/docs/port/research/effects.md` (and `docs/re/alchemy.md`); read
  it for semantics; copy **no** data from the game's files into this repository (rule 6).

Run them as units (`effects-unit`), one at a time, in the order the user picks.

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
- **Version 0.3.0 (0.1.0 was the first, 2026-11-29), each released as a signed tag; not on
  crates.io** (the user, 2026-11-29; the
  repository variable `PUBLISH_TO_CRATES_IO` is unset, so `release.yml` publishes nothing). The
  install lines in the READMEs, the guide, the site and AGENTS.md name the tag, and a test
  holds them to the workspace version (SFX-199).
- **Release and GitHub settings:** [docs/RELEASING.md](docs/RELEASING.md) is the checklist;
  merging a new version into `main` is the release (`tag.yml` tags it, SFX-349);
  `scripts/github-settings.sh OWNER/REPO` prints what it would set on GitHub (rulesets, security
  settings, environments; payloads in `.github/rulesets/` and `.github/settings/`) and changes
  something only with `--apply`, which is the user's to run (SFX-254).
- Commit only when the user asks; push only to this repository's `origin`.

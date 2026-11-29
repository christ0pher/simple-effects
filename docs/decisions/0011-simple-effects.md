# 0011 — Particles and effects come from our own library, `simple_effects`

> Written in the Freelancer port's repository (christ0pher/flx), where the library started. Its
> "hard rules", ADR numbers, `port/layers.toml` and `cargo xtask` refer to that repository; here
> the same checks are this repository's `just check` (see CLAUDE.md).

**Decision** (user, 2026-10-28; unit SE0 of the simple-effects lane,
[docs/STATUS.md](../STATUS.md)). The port draws particle effects
with a small open-source library of its own, in three crates of this workspace:

- **`crates/simple_effects`**: the core, plain Rust, no engine. Only `glam` (the version Bevy 0.20
  uses, so Bevy's `Affine3A`/`Vec3` pass straight through) and `serde` behind a feature. Curves
  (`Step`, `Linear`, `EaseIn`, `EaseOut`, `Smooth`; SE1 adds `EaseByRise`/`EaseByFall`,
  Hermite and Bézier keys with tangents, loop modes on both ends, a curve of curves' blend mode
  and baked tables: every mode of alchemy's ramps), properties as a constant, a curve over a named
  input or a curve of curves (`Prop<T>`), emitters (point, sphere, cone; SE2 adds inner bounds,
  linear sampling, box, disc, line and mesh-surface shapes; rate, emission by distance travelled,
  bursts, capacity, velocity inheritance, sub-frame emission along the emitter's path), fields
  (gravity, linear drag; SE2 adds air, radial, vortex, curl-noise turbulence, jitter, collision
  planes, kill regions and bounds; a `fn`-pointer custom field), a structure-of-arrays pool with a stable order, a PCG32 per
  emitter, and per-emitter `RenderBatch`es in a documented layout plus the WESL text that reads it.
- **`crates/bevy_simple_effects`**: the thin Bevy adapter. `SimpleEffectsPlugin`, a
  `ParticleEffect` component placed by name from an `EffectRegistry` or by its file (SE1d: one
  `*.effect.ron` per effect, loaded through Bevy's asset server; SE0..SE1c: one `.rs` file per
  effect), the update in `PostUpdate`, and the drawing.

- **`crates/simple_effects_editor`** (added by SE0b, 2026-10-28): the effect editor, a binary and
  a library (`EditorPlugin`, `run`) so other projects add it to an app with their own effects. It
  edits any registered effect. **egui in the editor only, approved by the user 2026-10-28**: it
  depends on `bevy_egui` (0.43.1, the release for Bevy 0.20); `simple_effects` and
  `bevy_simple_effects` stay egui-free. It replaces SE0's `runner` example.

The spec is [simple_effects.md](../spec.md) (SFX-001..SFX-099).

## Why our own crate

- Bevy has no particle system. The maintained ecosystem crates are third-party Bevy plugins, which
  hard rule 1 rules out; they also lag Bevy releases, and none takes Freelancer's ALE semantics
  (curves of curves, sub-frame spacing, LOD curves) as extensions.
- **Our own crate is not a third-party plugin** under hard rule 1: it is workspace code, tested
  like the rest, upgraded with the engine (ADR 0006). It is kept general (nothing Freelancer-specific,
  no game data) so it can be published; Freelancer's ALE effects become extensions in the port's
  own `fl-fx` later.
- **Licence:** the three crates carry `MIT OR Apache-2.0` (their own `license` field and LICENSE-MIT /
  LICENSE-APACHE files), the Rust ecosystem's usual pair, instead of the repository's Unlicense.

## Shape

- **Crate split.** The simulation is engine-free so it is deterministic and testable alone (same
  definition, seed and `update` arguments → bit-identical batches) and survives Bevy upgrades
  untouched. The adapter is the only Bevy code, and every Bevy render type it names is in one file,
  `src/compat.rs`, so a Bevy upgrade is mostly that file.
- **Drawing route (b).** Each emitter is one entity with a static mesh of `capacity` (rounded to a
  power of two) quads, whose only attribute is `(corner.x, corner.y, particle index)`, and a
  material whose `#[storage]` binding (a `ShaderBuffer`) holds a live-count header and the packed
  particles. The vertex shader (`particle.wesl`, embedded) builds camera-facing or
  velocity-stretched quads. The buffer keeps its size, so each frame's data is written into the
  same GPU buffer (no new bind group). No instancing extension, no render-graph node, no compute:
  only Bevy's `Material` API, which is what changes least between Bevy versions. Particles are in
  world space; the draw entity has identity transform and `NoFrustumCulling` (bounds per batch
  exist for a later culling pass).
- **Simulation on the GPU (SE7, the user's request of 2026-11-15; amends "no compute" above).**
  An emitter with `simulation: Gpu` is stepped, aged and packed by a compute pass instead of the
  core: one more piece of render-world code beside the probe's face copy, all of it in
  `src/compat/simulate.rs` and `src/simulate.wesl` (a system in Bevy 0.20's `RenderGraph`
  schedule before the cameras; no instancing extension, no change to the `Material` route: the
  pass writes the same particle buffer the materials already read, so every look works as it
  is). The crate split holds: the core still defines every number (the births with the same
  random draws, bit for bit; the shader repeats `field::act`, `step_particles` and the packing,
  and GPU tests compare its particles with a CPU instance), and an instance without a backend
  (a headless app, a device without compute shaders, a timeline's replay) runs the same
  definition on the CPU. It is opt-in per emitter because the CPU then no longer sees the
  particles: what needs them (ribbons, lights and child emitters following them, custom
  fields) stays on the CPU (`gpu::unsupported`).
- **Custom shaders.** A particle material is `ParticleBase` or `ExtendedMaterial<ParticleBase, E>`
  for a user `MaterialExtension` `E`: the base keeps bindings 90+ (90 particles, 91 parameters) and
  its vertex shader; `E` owns bindings 0..=89 and its fragment shader, which imports
  `bevy_simple_effects::particle`. Nesting the user material this way works in Bevy 0.20 (the
  extension's `Default` shaders fall back to the base's). The first effect, `thruster_flame`, uses
  its own fragment shader to prove the path.
- **Default material:** unlit, `AlphaMode::Add` (Bevy disables depth writes for it), colour
  unclamped so HDR values above 1 feed bloom; no prepass, no shadows.
- **Time:** the adapter updates with the frame's `Time` (Bevy's virtual time: pause and speed
  apply). Effects are presentation, not simulation, so they never run in the fixed tick; the core
  stays deterministic for any fixed sequence of `dt`.

- **Authoring (SE0b).** The core derives a definition's editable values from its data
  (`param`: a flat list of named parameters with kinds and ranges, set by path), edits curves
  keeping keys sorted, checks what it reads (`Curve::try_new` behind `serde(try_from)`,
  `param::validate`), writes and reads RON (`io`, feature `ron`, the `ron` crate Bevy already
  pulls in) and writes Rust (`codegen`). The adapter swaps a changed registered definition into
  running effects (kept particles when the draws fit) and draws an effect's `LightDef` as a
  `PointLight` (named in `compat.rs`). The core keeps only `glam`, `serde` and `ron` behind
  features.
- **The editor: functional core, imperative shell.** `simple_effects_editor::model` holds the
  editor's state as plain data, every user operation as an `EditorAction` and
  `update(&mut state, action) -> Vec<Effect>`, plus the export rendering and load parsing as
  pure text functions: no egui, ECS or I/O, tested without an app (unit tests, proptests, undo
  and redo as a stack of definitions). The shell is the egui windows (they read the state and
  send actions), the keys, and one system, `apply_actions`, which runs the actions through the
  core and performs the effects: files, the registry, the camera's bloom, tonemapping, exposure
  and anti-aliasing, the scene, the stress copies.

- **Lights, explanations, reflections (SE0c).** An effect's `LightDef` is `count` point lights
  spread at a point, along the effect's `-Z` or over one emitter's live particles, coloured and
  scaled by the light's curves (a first step toward one physics- or light-aware particle
  standing for many). Every parameter is explained by the core (`doc`: title, description,
  unit, typical range; the inputs too), and definitions carry their own notes (an effect's, an
  emitter's, a custom channel's), exported in RON and Rust. Particles are transparent and not
  in the depth prepass, so Bevy's screen-space reflections never see them: the adapter's opt-in
  `EffectReflectionProbe` renders a cube of the scene around the effect (six cameras, the
  faces copied into a cube in the render world, the technique of the port's own sky light,
  `fl-client`'s `sky_light.rs`) into Bevy 0.20's `LightProbe` with
  `GeneratedEnvironmentMapLight`; resolution and update rate are its cost controls, render
  layers keep it from seeing its host, and its anchor follows the effect or stays on the metal
  it lights (a probe is most accurate centred on what reflects it). The editor caps its
  window's frame rate (vsync off and a sleep-then-spin limiter of its own, `std::time`; no
  third-party frame pacer).
- **A control CLI for agents (SE0d, the user's request).** `simple_effects_editor --control
  ADDR` serves JSON lines over TCP (one request, one reply; `watch` streams) and
  `simple_effects_editor ctl …` is its command line: an agent reads the effect's parameters with
  their explanations, sets values (all or none), edits curves and the view, steps, exports,
  takes screenshots and watches the user's changes, every applied action tagged `user` or
  `agent`. Not an MCP server. The requests run through the editor's own `EditorAction` →
  `update` → effects path, so the windows and the CLI are one code path; the protocol is pure
  (`control::protocol`) and tested without sockets. It uses `serde_json` (a general library,
  not a Bevy plugin). The guide for agents is the editor crate's `AGENTS.md`.
- **Light layers (SE0e, the user's request).** An effect's light is a list of layers
  (`EffectDef::lights`, each a `LightDef`) within a light budget, so one effect combines modes:
  lights shaped like an emitter (a cone emitter's spot along its emission, its outer angle the
  cone's plus a softness, its inner softer by a falloff, its range from the particles' reach; a
  sphere, disc or tube of point lights with a radius), lights that follow the particles along
  the emitter's axis (the live particles grouped into equal counts or lengths, one diffuse light
  per group at its centroid, coloured and lit by the group's colour × alpha × size, as wide as
  the group), and a light on every Nth particle (Unreal Niagara's light renderer, capped). The
  core evaluates them (deterministic, smoothed over time by a per-layer constant); the number and
  kind of lights depend on the definition only, so the adapter keeps a stable set of Bevy
  `PointLight`s and `SpotLight`s (named in `compat.rs`). Bevy's `radius` (a spherical area
  light) softens highlights but not the diffuse light, so diffuse comes from several lights
  about as wide as what they stand for; Bevy's one-sided `RectLight` is not used. SE0b..SE0d
  files' single `light` reads as the first layer. The editor draws the lights with Bevy's own
  light gizmos (`ShowLightGizmo`) and lists them for agents (`ctl lights`).
- **Standalone rules.** So the crates hold once published on their own: one test executable per
  crate (integration tests are modules of `tests/it/main.rs`, `[lib] test = false` without unit
  tests in `src/`; `cargo xtask lint-tests` checks every crate under `crates/`), and sccache as an
  optional build cache (`RUSTC_WRAPPER=sccache` or a local `[build] rustc-wrapper`, never a
  committed `.cargo/config.toml`); each crate's `CONTRIBUTING.md` says both.

- **Curves for the ALE port (SE1).** FX2 converts every retail effect onto this core, so the
  curves express alchemy's ramps by their semantics, not their structure: the seven ramp modes
  are blending interpolations, Hermite tracks are Hermite keys with explicit slopes (a step
  marker a `Step` key), the track loops are loop modes, the nested ramps' modes a curve of
  curves' blend; the tests compare with a transcription of `alchemy_ramp.cpp`. What needs
  retail's exact casts (byte colours, the cached segment walk) is FX2's, through its own
  `Lerp` types. A plain curve keeps its old file form (a key list), so SE0 files and snippets
  are unchanged.
- **Test presets (SE1b).** Original effects in the adapter's registry (`sparks`,
  `muzzle_flash`, `laser_beam`, `dust_motes`), each file's header naming its inspiration, none
  holding external data. A ported shader snippet carries its notice in the file and in the
  crate's `THIRD_PARTY.md` (Inigo Quilez's `sdStar`, MIT).

- **A simple interface (SE1c, the user's verdict).** What a user or agent changes first are not
  keys but modifiers on top of them: `Quick` on the effect and on each emitter (colour at each
  key's peak, hue, saturation, brightness, size, length, density, lifetime, light) and the
  named controls an effect declares (`Control`, one slider or colour mapped onto modifiers or
  parameter paths). Both are data on the definition, parameters like any other, exported when
  they do something; an instance runs `quick::bake`'s copy with them folded into its keys, so
  evaluation pays nothing per particle and a neutral definition runs bit for bit as before. The
  Rust snippet closes its struct literals with `..Default::default()` when they are neutral:
  a struct literal cannot leave a field out, so SE1b's checked-in snippets gained that one line
  each (their RON files are unchanged). The editor opens on a Simple panel; the full tree is
  `Advanced`.

- **Data-first effects (SE1d, approved by the user 2026-10-28).** Effects are data files,
  `*.effect.ron`, read by Bevy's asset server (`AssetLoader` into an `EffectAsset`; errors name
  the file and line, never panic); the code route (`register_effect`) stays. A file cannot hold
  shader code, so an emitter **names its look** and holds the look's numbers as data
  (`Appearance { look, params }`): the core keeps the catalogue of the built-in looks
  (`soft_glow`, `streak`, `star`, `beam`, `flame`: each number's explanation, default and range,
  the custom channel it reads), so parameters, explanations and checks work without an engine;
  the adapter draws them with one material extension whose uniform comes from the definition
  (the SE0..SE1b shaders, their uniforms now data). A new look is still Rust plus WESL
  (`register_particle_material`, or `register_particle_material_with` to read its numbers). An
  effects directory is an asset source of its own (`effects://`, added before `AssetPlugin`), its
  files registered by name and reloaded when they change: the hot reload is a poll of the files'
  contents, a setting, because Bevy's `file_watcher` is a Cargo feature that a workspace build
  would switch on for every app (it is offered as this crate's `file_watcher` feature). The
  presets are files shipped in the adapter's `assets/effects/`, embedded so a plain
  `SimpleEffectsPlugin` registers them as before; they were generated once from their `.rs`
  definitions and are tested equal to them. The editor opens, saves (a backup for shipped
  presets) and saves as these files, and shows an outside edit (a text editor, an agent) live,
  asking when there are unsaved edits; agents may edit the RON directly.

- **Emitters and fields for the ALE port (SE2).** As SE1 did for the ramps, the shapes and
  fields express what alchemy's three emitters and seven fields do by their semantics, not their
  structure: alchemy's cone, cube and sphere are our cone, box and shell with its *linear*
  sampling (radii and angles drawn linearly, a sphere's direction a normalised cube point);
  gravity, air, radial, turbulence and collide are our gravity, air (an approach toward a wind,
  `rate = 4·Approach`), approaching radial field, jitter and plane response; the dust field's
  kill is a kill region; the beam field is a marker of the beam appearance. Alchemy's generator
  is unseeded and its output not bit-exact, so the oracle is the distributions and the fields'
  maths, tested against transcriptions of the C++; the retail mapping table and what does not
  map (the frequency's dropped fraction, the collide trigger band, the dust's age rewrite, node
  transforms, byte-quantised random numbers, ramps on every number) are in the lane STATUS for
  FX2. Beyond retail, the common shapes and fields of other engines: disc and ring, line, mesh
  surfaces (triangles as data in the core, filled from a Bevy `Mesh` by the adapter, so the core
  stays engine-free), emission by distance (trails as dense at any speed), a vortex, seeded curl
  noise (no noise crate: about a hundred lines of gradient noise), bounces with restitution and
  friction, curves over particle speed (an input, so size and colour by speed are curves like
  any other). Old shapes keep their draws bit for bit and old files read unchanged; the
  editor's shape and field gizmos come from a pure plan (`gizmos::plan`), drawn with Bevy's
  gizmos.

## Boundaries

- **Client only, no SQL.** Effects are presentation (hard rule 10): the adapter is a client crate
  (`port/layers.toml`), reads nothing of the session, writes no replicated component. What an
  effect shows (a thruster's throttle) comes in as `EffectInputs` set by the client from replicated
  state. The core is classed `shared` (no engine, no SQL) so a server crate may time effects with
  it one day.
- **Physics.** Particles are not physics bodies. The core knows only the emitter's inherited
  velocity and its fields. Collision, when it comes, is an optional field behind a feature that
  takes a query callback; the core never depends on Avian.

## Consequences

- New effects are data files (`NAME.effect.ron`; the built-in ones in
  `crates/bevy_simple_effects/assets/effects/`, listed in `effects/mod.rs`) or Rust
  (`register_effect`); the editor (`cargo run -p simple_effects_editor`) opens the effects
  directory, shows and tunes them live, saves them back to their files (or as new ones), and
  still exports RON and Rust; flags give fixed-frame screenshots.
- The ALE port (`fl-fx`) builds on this core and adapter; its rules carry retail's numbers and
  float casts in its own spec.

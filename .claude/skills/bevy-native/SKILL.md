---
name: bevy-native
description: Bevy 0.20 reference and checklists for simple-effects. Load when PLANNING, IMPLEMENTING or VERIFYING code in bevy_simple_effects or simple_effects_editor (ECS, schedules, assets, materials and shaders, render-world code, cameras, screenshots, input, egui shell), so the adapter uses Bevy's own features instead of rebuilding them. Also use when unsure whether a Bevy API exists in the pinned version, or when reviewing a diff for Bevy anti-patterns.
---

# Bevy-native work (Bevy 0.20.1)

**Versions** (Cargo.lock): `bevy 0.20.1` (no patch: it holds the fix bevyengine/bevy#26090),
`bevy_egui 0.43.1` in the editor only. The registry may also hold older Bevy crates (0.19.x); never read or cite those.

## The rule this skill applies

- `simple_effects` is plain Rust (glam, serde, ron): no Bevy, no egui. It is the functional,
  deterministic core: curves, properties, emitters, fields, the particle pool, packed batches.
- `bevy_simple_effects` adapts it to Bevy using Bevy's own concepts: components, required
  components, observers, messages, ordered `SystemSet`s, assets and loaders, materials
  (`ExtendedMaterial`), render-world extraction. No egui, no game-specific code.
- `simple_effects_editor` is the only crate with egui. Its `model` is a functional core
  (`EditorState`, `EditorAction` → `update` → `Effect`s); the shell (egui windows, keys, the
  control server) only applies actions. The windows and `ctl` go through the same action path.
- **No other third-party Bevy plugins or engine crates** without the user's decision. General
  data/tooling libraries (serde, ron, serde_json) are fine.
- In verification, **fail only** on (a) breaking Bevy concepts: state or behaviour outside the
  ECS, custom schedulers, event queues or update loops, shadow entity stores, rebuilding a
  built-in engine feature (rendering, assets, input, time, transforms, hierarchy); (b) losing
  determinism in the simulation (same definition + seed + inputs → same particles); or (c) a
  spec rule (`SFX-NNN`) no longer holding. "Could be more idiomatic" is a **non-blocking note**.

## Reference files (read the ones the change touches)

| File | Covers |
|---|---|
| [ecs.md](ecs.md) | entities, components, required components, hooks, observers, `Event` vs `Message`, relationships and hierarchy, change detection, queries, commands, one-shot systems, disabling, reflection |
| [app-schedules.md](app-schedules.md) | `App`/plugins, schedules, fixed timestep, `SystemSet` ordering, run conditions, `States`, time, timers, headless apps, async tasks, deterministic RNG, diagnostics |
| [assets.md](assets.md) | `AssetServer`, `Handle`/`Assets`, custom loaders, asset sources, load states, `AssetEvent`, hot reload, embedded assets, saving |
| [rendering.md](rendering.md) | meshes, materials, images, cameras, render to image, screenshots, transforms/visibility, gizmos |
| [input-ui-audio.md](input-ui-audio.md) | keyboard/mouse/gamepad input, Bevy UI, picking, windows |
| [migrations.md](migrations.md) | names that changed in Bevy 0.17-0.20 and that agents get wrong from memory |

Some reference files mention a Freelancer port (where this skill started) and Avian; ignore
those parts here.

## Planning checklist

1. **Spec first**: the `SFX-NNN` rules in `docs/spec.md` the change adds or amends, each with
   its oracle (a hand-computed value, a transcription, a property, a screenshot check).
2. **Where it lives**: core (`simple_effects`, plain Rust, testable without Bevy) / adapter /
   editor model / editor shell. Put arithmetic in the core whenever it needs no engine.
3. **Data placement**: component on which entity, resource (global), asset (a loaded effect
   file), `Local`. Effects are data first: anything an effect author tunes belongs in the
   definition (`EffectDef` → RON), not in code.
4. **Schedule placement**: the set each system joins and its order (simulation before
   extraction, the editor's `apply_actions` before the effect update).
5. **Communication**: `Message`, `Event` + observer, or an editor `EditorAction`.
6. **Bevy features used**, with the example read; for each "we build it ourselves", why.
7. **Determinism**: iteration order of everything that reaches particles, the seeded PCG32,
   no wall clock in the simulation, fixed steps in tests.
8. **Reflection/registration** for new components and resources.
9. **Tests**: core unit/property tests, adapter tests on a headless app, GPU tests behind
   `FL_GPU_TESTS=1`, editor model tests and `ctl` end-to-end tests (`control_tcp.rs`).
10. **Rendering stays upscaler-ready**: custom materials support the prepass; moving geometry
    goes through `Transform` or the storage buffer the adapter already writes.

## Verification checklist

1. Collect suspects (inside devenv; bash 5):
   `.claude/skills/bevy-native/suspects.sh --diff [REV]` (changed files), or with paths, or
   with no argument for every crate. It prints hits grouped by check id.
2. Judge every hit. **BLOCKING** = breaks a Bevy concept, determinism or a spec rule.
   **NOTE** = idiom only.

| # | Check | Verdict |
|---|---|---|
| V1 | State outside the ECS: `static mut`, `thread_local!`, `OnceLock`/`LazyLock` mutated at run time | BLOCKING unless an immutable constant table (the built-in effects list) |
| V2 | Hand-kept entity collections that duplicate a query or relationship | BLOCKING if duplicating a query/relationship; an index kept by observers is fine |
| V3 | Manual parent/child bookkeeping | BLOCKING if it replaces `ChildOf` or a `#[relationship]` |
| V4 | Custom event queues / channels | BLOCKING inside the app (use `Message` or `Event` + observer); OK across threads (the editor's control socket) |
| V5 | Custom loops, manual schedule runs | BLOCKING in systems; OK in tests, `--frames` runs and the control server's driver |
| V6 | Wall clock in the simulation | BLOCKING; the editor's frame-rate limiter is the one exception |
| V7 | Manual timers | NOTE |
| V8 | Non-determinism reaching particles: `HashMap` iteration, `par_iter`, unseeded RNG | BLOCKING |
| V10 | Polling a previous value instead of `Changed`/observers | NOTE |
| V11 | File IO bypassing `AssetServer` | BLOCKING except the effect files' poll/save (`EffectFilesPlugin`, the editor's save and export) |
| V12 | Component/Resource without `Reflect` | NOTE |
| V13 | Systems outside a `SystemSet` | NOTE |
| V15 | Bevy or egui in the core; egui outside the editor | BLOCKING |
| V16 | New third-party crates | BLOCKING without the user's decision |
| V17 | Rebuilt engine features | BLOCKING unless the spec shows why |
| V19 | Old API names (`EventReader`, `OnAdd`, `despawn_recursive`, bundles, 0.20's `On<Add, T>`, `Interaction`, `Pointer<Click>`, …) | BLOCKING; hits in comments: ignore |

Confirm every Bevy name the diff introduces exists in the pinned sources:
`.claude/skills/bevy-native/src.sh has Name1 Name2 …` (prints only missing names).

## Looking an API up (pinned sources only)

```sh
S=.claude/skills/bevy-native/src.sh
$S path [crate]              # e.g. bevy_render -> registry dir of the pinned version
$S def ExtendedMaterial      # where it is defined
$S grep "fn specialize" bevy_pbr
$S ex "Screenshot"           # Bevy examples using it
$S has Message Discard Foo   # prints MISSING for names that do not exist
```

- 0.20 changes: `$( $S path )/_release-content/migration-guides/*.md` and `release-notes/*.md`.
- Feature flags: `$( $S path )/docs/cargo_features.md`.
- Docs of the pinned version: https://docs.rs/bevy/0.20.1/bevy/. Never answer from memory or
  docs.rs `latest`.

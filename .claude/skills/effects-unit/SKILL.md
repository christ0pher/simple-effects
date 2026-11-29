---
name: effects-unit
description: Implement ONE unit of docs/STATUS.md (SE…/FX… rows) end to end — prepare (scope, spec rules first), implement with tests, independent verification, fix, record. Use when asked to do the next unit, a named unit, or a feature request big enough to need spec rules (new emitter shape, field, look, editor command, adapter feature).
---

# One unit, start to finish

Units run **one at a time**; each is verified before the next starts.

## 1. Prepare

- Read the unit's row in `docs/STATUS.md` and the spec sections it touches (`docs/spec.md`),
  plus the crate READMEs of the crates it changes. Load `bevy-native` for adapter or editor work.
- Check nothing already does it (`rg` the crates, `just spec` for existing rules).
- Write the **spec rules first**: new `### SFX-NNN` sections (next free numbers) with Source,
  Oracle (`derived` = hand-computed values, `property`, `transcription`, `screenshot`), Rule
  and Tests. Amend existing rules in place and say so.
- Split the unit if it holds two kinds of work that can be verified separately; record the
  split in STATUS.md.

## 2. Implement

- Core arithmetic in `simple_effects` (no Bevy); the adapter only adapts; the editor's model is
  pure (`EditorAction` → `update`), its shell only applies actions. A new parameter shows up in
  `param` (with its `doc` entry: title, description, unit, range), in RON, in the Rust export
  (`codegen`), and in the editor without extra UI code.
- Effects are data: an authoring knob belongs in `EffectDef`, with a default that keeps old
  files reading the same (`serde(default)`).
- Tests next to the rules they prove (`// spec: SFX-NNN` above each test), in
  `crates/<c>/tests/it/<name>.rs` plus `mod <name>;` in `main.rs`. Property tests (`proptest`)
  for arithmetic; bit-identical runs for anything that reaches particles; `ctl` end-to-end tests
  (`control_tcp.rs`) for editor commands; GPU tests behind `FL_GPU_TESTS=1` for drawing.
- A failing test means the code (or your reading of the rule) is wrong: never loosen a test.

## 3. Verify

Run, inside devenv:

```sh
just check          # fmt, clippy -D warnings, lint-tests, spec coverage, all tests
just test-gpu       # offscreen rendering tests (needs a GPU)
```

Then an **independent review** (a fresh agent given the diff and the spec, not your
conclusions): each new rule against its tests, the `bevy-native` verification checklist, the
editor's undo/redo and all-or-none behaviour for new actions, old effect files still loading.
Visual units: screenshots before and after (`--offscreen --frames N --screenshot`, or `sfx
screenshot --viewport`), kept under `screenshots/` (ignored) and shown to the user.

## 4. Fix and record

- Fix every defect the review confirms, with a test that fails before the fix.
- Update the unit's row in `docs/STATUS.md` (done date, what landed, test counts, open minor
  items), the crate READMEs and `AGENTS.md` when commands or parameters changed.
- Commit in small commits (code + its tests together); push only when the user asks.

## Report

The rules added and tested, the test counts of `just check` and `just test-gpu`, defects the
review found and fixed, open minor items, screenshots.

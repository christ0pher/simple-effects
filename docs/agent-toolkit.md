# An agent's toolkit for making effects: a proposal (2026-12-09)

The user, 2026-12-09: "what are common techniques that could be added for easier development of
new effects in agentic mode? … an additional 'library' CLI system that exposes capabilities to
use." A proposal only: nothing here is built and no spec rules are written yet. It sits beside
[shader-effects.md](shader-effects.md): those features would show up here with no extra work,
because every command below reads the same catalogue.

## What an agent has today

`simple_effects_editor ctl` (AGENTS.md) drives a **running** editor: the parameters and their
explanations of the shown effect, `set`/`curve`/`text` all-or-none with undo, emitters and
controls, RON in and out (`get --ron`, `apply`), screenshots, the camera, seeking, the particle
table, watching the user. `guide` and `--help` work without an editor; `bake` renders flipbooks.
For a live session with the user this is complete.

What it lacks is everything **around** an edit, where agents lose time:

1. **Knowing what exists.** `params` lists the shown effect's paths; there is no catalogue of
   every building block (looks, shapes, fields, facings, inputs, curve modes, blends) with
   which presets use each one. An agent learns a feature by reading AGENTS.md and preset files.
2. **Time.** A screenshot is one moment; an effect is a second or more of change. The agent
   seeks and screenshots by hand, several calls a look.
3. **Starting points.** `new` gives one default emitter, and `emitter add --template` copies
   only from the shown effect. Each effect is rebuilt from first principles: a shockwave ring,
   embers and a smoke puff are made again every time.
4. **Judging without eyes.** No numbers say "this blows out to white", "half the spawns are
   dropped at capacity", "the one-shot never ends", "this control changes nothing".
5. **A running editor for everything.** Even a check of a file needs a window or `--offscreen`,
   a TCP address and a build of Bevy.

## Common techniques elsewhere

What other tools and agent setups do (techniques only, rule 6):

- **Templates and inheritance**: Niagara's emitter templates and parent emitters, VFX Graph's
  subgraphs, Houdini's digital assets. An effect is put together from parts.
- **Wedging** (Houdini PDG): one parameter swept over N values, rendered as a grid, the best
  one picked. The same with random mutations is "explore".
- **Contact sheets and filmstrips**: the whole life of an effect in one image, the review form
  of every VFX team.
- **Budgets and scalability reports**: Niagara's effect types and baseline performance tests,
  numbers held per effect.
- **Linters with fixes**: a rule, a reason and what to change, as clippy does.
- **For agents in particular**: one machine-readable catalogue of capabilities with examples
  (the "tool manual"), structured errors with a suggestion ("did you mean `core.size`?"),
  intent-level verbs instead of key edits, all-or-none scripts, cheap offline checks before the
  expensive render, and numbers alongside every picture so the agent judges from both.

## The proposal: `kit`, a library CLI that needs no running editor

`simple_effects_editor kit …` (the stateless commands also as a small binary of the core,
`simple_effects`, behind a `cli` feature: no Bevy, it builds in seconds), JSON out like `ctl`
(since AG7, 2026-12-11: compact text that costs fewer tokens, JSON with `--json`; SFX-341).
Everything that is pure lives in the core (rule 4); rendering uses the editor offscreen, one
shot, no TCP. The `ctl` session gets the same verbs where they make sense live.

### AG1 Discover: the capability catalogue

```sh
kit caps                         # every building block: kind, name, what it does, its parameters
                                 # (default, range, unit), which inputs/channels it reads
kit caps look.wisp               # one block in full
kit explain soft                 # any parameter or term, from the doc tree
kit examples field.orbit         # the presets' emitters that use it, as RON snippets, with their
                                 # descriptions: learn from what already works
kit find --look glow --facing axis --field radial   # presets by what they use
kit schema                       # JSON Schema of an effect file (validate before loading)
```

The catalogue is generated from what already exists (`look`, `param`, `doc`, the shapes' and
fields' lists), so a new feature (the shade stack, a new field) appears with no extra work, and a
test holds it complete.

### AG2 Check: lint, diff, validate

```sh
kit check FILE                   # parse + param::validate, FILE:LINE errors (as loading does)
kit lint FILE                    # heuristics, each with a reason and a fix
kit diff A.ron B.ron             # by parameter path, not by text: "core.size.keys[1].value 0.3 → 0.5"
```

Lint rules, each a pure function over the definition and a headless run:
an emitter that never draws (alpha or size zero all its life, disabled, capacity 0);
a one-shot that never ends or a loop that stops; spawns dropped at capacity; particles living
below the floor plane; a control or a quick setting that changes nothing (perturbed and
measured); a curve key outside its look's typical range; HDR colours far over the exposure's
white; missing description or provenance; a description whose numbers disagree with the data
(durations, counts) where they can be read.

### AG3 Measure: numbers without looking

```sh
kit stats FILE [--seconds 3] [--intensity 0.5]   # headless: live particles over time per emitter,
                                                 # spawned/dropped, bounds, time to empty, CPU cost
kit stats FILE --pixels                          # offscreen: screen coverage, overdraw estimate,
                                                 # peak and mean luminance, clipped share, hue histogram
```

The same numbers per preset become **golden stats**: a test (headless, no GPU) fails when a
preset's particle counts or duration drift, the way SFX-252 holds the site's pages.

### AG4 See: time in one picture

```sh
kit render FILE --sheet out.png --frames 8        # the life in 8 labelled moments, one image
kit render FILE --angles front,side,top           # three views in one image
kit render A.ron B.ron --compare out.png          # before | after, same camera, same seed
kit render FILE --clip out.mp4                    # for the user (the gallery's clips)
kit sweep FILE core.size 0.5..2 --steps 5         # a wedge: one row per value
kit explore FILE --n 9 --amount 0.2               # nine mutations within the parameters' ranges,
                                                  # a 3 × 3 grid with each mutation's diff
```

Each picture comes with its stats (AG3) in the reply. A sheet costs one call where today it
costs eight seeks and eight screenshots, and the agent sees motion.

### AG5 Compose: recipes, palettes, archetypes

- **Recipes**: named, parameterised emitter templates as data (`assets/recipes/*.recipe.ron`,
  first ones cut from the presets): `shockwave_ring`, `embers`, `smoke_puff`, `spark_burst`,
  `glint`, `ground_ring`, `ribbon_trail`, `flash`, `debris`, `distortion_haze`. Each declares its
  knobs (radius, colour, count, duration) the way controls do.
  `kit recipe list`, `ctl recipe add shockwave_ring --as ring --radius 3 --color 1,0.6,0.2`,
  and `ctl emitter import explosion.smoke` to take an emitter from any effect.
- **Palettes and curve shapes**: named colour ramps (`fire_cooling`, `ice`, `poison`, `arcane`,
  `holy`, `plasma`) and curve shapes (`pop`, `swell`, `fade_out`, `flicker`, `pulse`), so
  `ctl curve core.color preset fire_cooling --duration 0.8` replaces hand-typed keys.
- **Archetypes**: `ctl new NAME --archetype impact|loop|trail|aura|projectile|beam|area
  --scale 2 --duration 1 --palette fire`: a starting effect of recipes with the usual controls
  (intensity, size, colour) already wired.
- **Intent verbs** over the whole effect: `retime --duration 1.5` (every time stretched),
  `rescale 2` (sizes, speeds, radii, field reaches together), `make_loop` / `make_one_shot`.

Later, if recipes prove themselves: **parent emitters** (an emitter that derives from a recipe
with overrides and follows it when the recipe changes), a data feature with its own unit.

### AG6 Iterate safely: scripts and snapshots

```sh
ctl run edits.sfx                 # a file of ctl commands applied as one undo step, all or none
ctl snapshot save A ; … ; ctl snapshot compare A   # side by side with the current state
```

And a skill, **`effect-author`**: the order that works for an agent alone (no user watching):
catalogue → archetype or recipes → check/lint → sheet with stats → sweep or explore where
unsure → compare against the start → save, with the user shown the sheets. `effect-live-session`
gains the sheet and compare steps.

## Order and size

AG1 and AG2 first: pure, no GPU, fast to build, and they make every later step cheaper (the
catalogue is the "tool manual"). Then AG4 (the biggest change in what an agent can see) with AG3's
pixel stats, then AG5, then AG6 and the skill. AG3's headless stats can come with AG2 (lint
needs the headless run anyway).

| Unit | Size | Needs a GPU |
|---|---|---|
| AG1 catalogue, examples, find, schema | medium | no |
| AG2 check, lint, diff | medium | no |
| AG3 stats, golden stats | small (headless), medium (pixels) | pixels only |
| AG4 sheet, angles, compare, clip, sweep, explore | medium | yes |
| AG5 recipes, palettes, archetypes, intent verbs | large | no |
| AG6 scripts, snapshots, the `effect-author` skill | small | no |

## Decisions for the user

1. A `kit` command group in the editor's binary plus a Bevy-free core binary for the pure part,
   or one place only.
2. Whether this comes before or after the shader effects (SH1…), or interleaved (AG1 and AG2
   are small and help build the shader packs).
3. Recipes as data files shipped with the presets (proposed), and whether parent emitters are
   wanted later.
4. MCP stays out: the user chose a CLI for agents on 2026-10-28 (SE0d), and everything here
   keeps to it.

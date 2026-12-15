---
name: effect-author
description: Make or change a particle effect alone, without the user watching the editor — find the building blocks with `kit`, start from an archetype or recipes, check and lint, look at contact sheets with their pixel numbers, sweep or explore where unsure, compare against the start, and hand the user the sheets and the file. Use when asked to create, port or improve an effect and no live session is wanted ("make a frost nova effect", "make the explosions punchier", "add an ice variant of X").
---

# Authoring an effect alone

The order that works for an agent with no one watching (AG1..AG7). The live variant, with the
user's window open, is `effect-live-session`; the command reference is
`crates/simple_effects_editor/AGENTS.md` §9 (`simple_effects_editor kit --help`).

```sh
cargo build -p simple_effects_editor
kit() { target/debug/simple_effects_editor kit "$@"; }
```

`kit` answers in compact text made to be read cheaply (`key: value` lines, lists of records as
a table with a header and a row each); read it as it is. Add `--json` only to pipe a reply into
`jq` or a script.

## 1. Know what exists before you build

```sh
kit caps                        # the kinds of blocks; kit caps look; kit caps field.orbit
kit find wisp field.radial      # presets that already use what you have in mind
kit examples look.wisp          # their emitters as RON, with descriptions
kit recipes ; kit palettes      # ready emitters; colour ramps and curve shapes
kit explain capacity            # any parameter's meaning, unit and range
```

A preset close to the request is the best start (copy it: never edit a shipped preset in
place). Else an archetype: `kit new NAME --archetype impact|loop|trail|aura|projectile|beam|area
--palette P --out NAME.effect.ron`. Add pieces with `kit recipe NAME --as X [knobs] --ron`.

## 2. Edit as data, small steps

Edit the RON file, or a running headless editor over `ctl` (`--headless --control 127.0.0.1:0
--load FILE`), in `ctl run` scripts (one undo step each). Snapshot before a risky change
(`sfx snapshot save before`). Whole-effect intents: `kit rescale`, `kit retime`, `kit loop`,
`kit one_shot`. Colours and shapes by name: `sfx curve E.color preset fire_cooling`.

## 3. Check and lint every change

```sh
kit check FILE                   # FILE:LINE errors
kit lint FILE                    # warnings first; each with a fix. Fix every warning.
kit stats FILE --seconds 3       # live particles over time, full pools, when it ends
```

A `stats` fingerprint that did not change means the edit draws nothing different.

## 4. Look at it: sheets, not single screenshots

```sh
kit render FILE --sheet /tmp/s.png --frames 6 --angles front,three
kit render START.ron FILE --sheet /tmp/cmp.png --frames 4     # before | after, one camera
```

Read the PNG and the tiles' numbers: `coverage` near 0 is (almost) nothing on screen, `clipped`
high is blown out, `centroid`/`extent` say where it sits and how far it reaches. Judge timing
across the columns (a flash at the first moment, smoke at the last).

## 5. Where unsure, try several at once

```sh
kit sweep FILE E.look.width 0.1..0.6 --steps 5 --sheet /tmp/w.png
kit explore FILE --n 6 --amount 0.2 --sheet /tmp/x.png --out /tmp/variants
```

Pick by the picture and the numbers, keep the change (`kit diff` a variant against the file
to see what moved), and say which and why.

## 6. Finish

- Texts and controls as `effect-live-session` §6 says (descriptions, provenance, named
  controls whose descriptions name their targets; no copied third-party content).
- `kit lint FILE` without warnings; a last `kit render` sheet of the result.
- In this repository: `just check` (a new preset also needs `just golden` and the site's
  `just gallery NAME`).

## Report

The file, the sheets (paths: show them), the lint result, what was tried and why the kept
version won, open questions for the user.

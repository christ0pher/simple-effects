---
name: effect-live-session
description: Make or tune a particle effect live with the user in the running effect editor — start the editor windowed with its control server, read the effect, change it over `ctl` while the user watches and tweaks in the windows, look at screenshots, add emitters and controls, save the file. Use when the user asks to create, enhance or test an effect ("make the missile thrust look like…", "add a bloomy halo", "can we try a different look").
---

# A live effect session with the user

How `missile_trail` was made (SE2e): the user watched the editor's window while the agent
changed the effect over `ctl`, judged each step by eye, and said when to keep it. The full
command reference is `crates/simple_effects_editor/AGENTS.md`; this is the order that works.

## 1. Start the editor for the user

Build once, then start it windowed with the control server (Claude Code: `run_in_background`):

```sh
cargo build -p simple_effects_editor
target/debug/simple_effects_editor --effect smoke_trail --scene pbr --control 127.0.0.1:0
```

Outside this repository, install the editor.
The crates are not on crates.io yet: take them from a release's tag.

```sh
cargo install --locked --git https://github.com/christ0pher/simple-effects --tag v0.1.0 simple_effects_editor
```

Then call `simple_effects_editor` wherever this text says
`target/debug/simple_effects_editor`, and start it in the project: it opens the project's
`assets/effects` (name another folder with `--effects-dir DIR`; without either there is no
folder to save into). The command reference is in the binary: `simple_effects_editor ctl
guide`.

Find the address in the output file (Bevy logs to stderr too):
`grep -o '"addr":"[^"]*"' OUTPUT_FILE | cut -d'"' -f4`. In every later tool call define the
function in the same command (no aliases in non-interactive shells):

```sh
sfx() { target/debug/simple_effects_editor ctl --addr 127.0.0.1:PORT "$@"; }
```

## 2. Start from a copy, never from a shipped preset in place

```sh
sfx save_as missile_trail          # a new NAME.effect.ron in the effects directory, shown
sfx text effect.description "…"    # later: its own texts (see step 6)
```

## 3. Look before and after every change

```sh
sfx status                                    # per-emitter cost: particles, draws
sfx camera --pos 0,2.4,4 --look-at 0,1.2,-1.5 --fov 40   # world points: the origin is `lift` up (status)
sfx screenshot /tmp/x.png --viewport          # without the editor's windows
sfx screenshot /tmp/x.png --viewport --crop 340,160,600,400
sfx emitter flames solo                       # judge one emitter alone; `solo` again: all on
sfx view motion=line                          # trails need a moving emitter
```

Read the PNG yourself, then tell the user what to look at in their window. To see motion in
one picture, or to compare with where you started (AGENTS.md §9):

```sh
sfx snapshot save start                       # before a change you may want to take back
sfx snapshot compare start --sheet /tmp/cmp.png --frames 4   # changes, and both side by side
target/debug/simple_effects_editor kit lint FILE   # mistakes with fixes, without a window
```

## 4. Change it: simple controls first, then emitters, then keys

```sh
sfx set quick.brightness=1.5 flames.quick.density=1.2     # all or none
sfx emitter add flames --template exhaust --at 2           # a copy of an emitter to reshape
sfx emitter add bloom --template sparks/core               # another effect's emitter
sfx set flames.look=flame 'flames.look.core=3' 'flames.look.flicker=0.35'
sfx curve flames.size set 0:0.16 0.3:0.24 1:0.07
sfx set flames.fields=1 'flames.fields[0].kind=radial' 'flames.fields[0].strength=-2'
```

The looks: `soft_glow`, `streak`, `star`, `beam`, `flame` (params `flicker`, `core`, `noise`,
`white`; it reads the custom channel `heat`, x in 0..1, from the emitter's custom curves). A
radial field with negative strength at a point down the jet pulls particles into a cone.

For bigger edits move whole emitters as RON:

```sh
sfx get --ron flames > /tmp/flames.json      # NAME positional; not --emitter
python3 -c "import json;print(json.load(open('/tmp/flames.json'))['ron'])" > /tmp/flames.ron
# edit /tmp/flames.ron
sfx apply /tmp/flames.ron --emitter flames   # all or none, checked like a file
```

Several edits as one undo step: write them to a file and `sfx run FILE` (all or none). Every
agent change is an undo step in the user's stack (`sfx undo`); `sfx watch --source user`
shows what the user changes meanwhile — build on their edits, do not overwrite them.

## 5. Keep it only when the user says so

The user judges the look. Offer one or two directions at a time, not a list. When they approve:
`sfx save` writes the file.

## 6. Make it committable

A new effect file is committed only with **its own texts and controls**:

- `effect.description` (what it shows, what intensity does), each emitter's `description`,
  `provenance` ("original, made live in the editor from X, inspired by …": what it was
  built from and where the idea came from).
- Named controls for what a user of the effect will tune (`sfx control add …`, see AGENTS.md
  §8), whose descriptions name their targets. Controls copied from the source effect must be
  re-read: a "density" that misses the new emitters is wrong.
- **No copied third-party content**: nothing copied from a game's files or from another
  library's assets or sources goes into a committed effect, test or doc. Inspiration is
  welcome: build it anew and name it in `provenance` (keep reference material of your own
  under the ignored `local/`).
- Check it loads: `target/debug/simple_effects_editor --load FILE --set control.NAME=X
  --offscreen --frames 90 --screenshot /tmp/check.png`.
- In this repository: `just check`; then commit the file. In another project: its own checks.

## Report

What changed (emitters, controls), the screenshot path, whether it is saved and committed.

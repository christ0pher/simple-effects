# Making an effect in the editor

The editor plays an effect while you change it. This chapter goes through its parts in the
order you use them when you make an effect.

## Start it

In a checkout of the repository:

```sh
just editor
cargo run -p simple_effects_editor -- --effects-dir my_game/assets/effects
```

The editor works on one directory of effect files: it lists them, saves into it and reloads
from it. `--effects-dir` names that directory, as in the second line. Without the flag the
editor picks it by where it is started:

1. inside the library's repository: the shipped presets, so the first line above edits the
   presets themselves;
2. anywhere else: the folder `assets/effects` of the working directory, when there is one;
3. otherwise none. The built-in effects are still there to look at, and saving an effect as
   a new file is refused until you name a directory.

## The windows

- The **toolbar** at the top: the effect picker, save, undo and redo, restart, pause, step,
  a seek slider, the `Simple` and `Advanced` switch, the scene, and the frame rate with the
  frame time, the particles and the draws.
- The **3D view** under it. Drag to orbit, use the wheel to zoom.
- The **dock** at the bottom, with three tabs. **Emitters** has a row per emitter and the
  selected emitter's settings. **Effect** has the files, the effect's texts, its inputs and
  its controls. **View** has the scene's lights, bloom, tone mapping, the reflection probe
  and the stress copies.
- The **Curves** window (`C`) edits one property's curve.
- The **Particles** window (`N`) lists the selected emitter's particles as a table.

## Start from a copy

Do not tune a shipped preset in place. In the Effect tab, `save as` with a new name writes
the shown effect to a new file in the directory and shows it; it never overwrites a file.
`new effect` makes a new one with a single emitter instead.

## Simple controls first

The editor opens in `Simple`. It shows the things that change an effect as a whole:

- the effect's own **named controls**, in the Effect tab;
- the **whole effect's modifiers** under them: a colour, brightness, size, length, density,
  lifetime and light strength;
- in the Emitters tab, a checkbox to switch each emitter off and a `solo` button to see one
  alone, and the selected emitter's own colour, brightness and size.

A colour modifier keeps each key's brightness and alpha, so a recoloured flame is still
white-hot at the nozzle and fades at its tail. Every row has a reset button, and one drag is
one undo step.

Use these before you edit keys. They act on the whole effect at once, and they leave the
curves as the author wrote them.

## Every parameter

`Advanced` shows the full tree: every value of the definition, per emitter and for the
effect. Hover over a parameter to read what it does, its unit and a typical range; `D`
shows the descriptions under every parameter. The Emitters tab also adds, duplicates,
reorders and removes emitters.

Some choices are **structural**: picking another shape or field kind, or turning a constant
into a curve, changes which parameters exist below it.

## Curves

A `curve:` button beside a property opens it in the Curves window. Drag a key to move it,
double-click the curve to add one, right-click a key to delete it. The selected key's time,
value and interpolation are also there as numbers. Cubic segments show tangent handles; the
`before` and `after` selectors pick what the curve does outside its keys.

A pink marker shows the live value of the curve's input. For a curve of curves the window
shows the inner curves with their weights at the live input, and warns when you select one
whose weight is 0: an edit there would not show until the input changes.

## Look at it properly

- Up and Down change the intensity, Left and Right the LOD. Check an effect at 0, at 1 and
  in between.
- `M` moves the emitter along a line or a circle. Trails and anything emitted per distance
  need that.
- `V` changes the scene: a grid, a lit scene with reflecting metal, or a matte floor and wall
  lit from one point, which suits lit and mesh particles.
- The effect's origin stands its **preview height** above the floor, in every scene: 0 for an
  effect on the ground, about 1 for a hit at a body's middle, more for something in the air,
  so the floor never cuts it. The height is the effect's own (`effect.preview_height` in the
  Effect tab, saved with it; only previews read it, the game places the effect with its
  entity). The View tab's `lift` row sets another height for the session, and the camera
  moves with the effect.
- Space pauses, `.` steps one frame, and the seek slider shows the effect at any moment
  after its start.

```sh
just editor --motion line \
    --load crates/bevy_simple_effects/assets/effects/missile_trail.effect.ron
```

## Save

`Ctrl+S` writes the shown effect back to its file. `Ctrl+Z` undoes an edit, and `Z` reverts
the effect to its definition as it was registered or loaded. A save writes the whole file in
the editor's one form, so the comments and the layout of a file written by hand are gone
after it.

If the file changes on disk while the editor runs (a text editor, an agent, a version
control checkout) the editor shows the change live. If you have unsaved edits of that effect
it asks instead which to keep.

The export (`E`) is separate from saving: it writes the effect as `NAME.ron` and as Rust,
`NAME.rs`, into the export directory. [Effect files](effect-files.md) says what the Rust
form is for.

## Make the file worth committing

A tuned effect is not finished until the next person can use it without opening its curves.

- **Texts.** In the Effect tab, give the effect a description that says what it shows, how to
  place it and what the intensity does. Give each emitter one too. A copy of a preset carries
  the preset's texts until you change them.
- **Preview height.** If the effect's origin is meant to be in the air, set
  `effect.preview_height` to that height, so the editor and the gallery show it there.
- **Provenance.** The `provenance` text says where the effect comes from: your own work, what
  inspired it, and the notice of anything ported into it. Fill it in while you remember.
- **Controls.** Add a named control for each thing a user of the effect will want to tune
  (`edit controls` in `Advanced`): a title, a description, a range, and the parameters it
  moves. Controls copied with a preset need a second look: a density control that misses the
  emitters you added is wrong.

## Read on

- [Working with an agent](agents.md): the same editor, driven from a command line.
- The editor's
  [README](https://github.com/christ0pher/simple-effects/blob/main/crates/simple_effects_editor/README.md)
  has every key and flag, the textured floor, the test body and the flipbook baker.
- The editor can run inside an app of your own, for the effects your own code registers; the
  example
  [`own_effect.rs`](https://github.com/christ0pher/simple-effects/blob/main/crates/simple_effects_editor/examples/own_effect.rs)
  shows how.

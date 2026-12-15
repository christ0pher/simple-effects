# simple_effects_editor

An effect editor for [`bevy_simple_effects`](../bevy_simple_effects): open the effect files of
a directory (the shipped presets by default), tune any effect live, see it over gizmos or lit
metal, adjust bloom and tonemapping, stress it, read the frame rate, save it back to its file
(or as a new one; an outside edit of a file shows live), and export it as Rust. Its windows are egui
([`bevy_egui`](https://crates.io/crates/bevy_egui)); the two library crates stay egui-free.

```text
cargo run -p simple_effects_editor                                  # a window, the shipped presets' files
cargo run -p simple_effects_editor -- --effects-dir my_game/assets/effects   # your effect files
cargo run -p simple_effects_editor -- --scene pbr --curve core.color
cargo run -p simple_effects_editor -- --load target/simple_effects_editor/thruster_flame.ron
cargo run -p simple_effects_editor -- --offscreen --frames 90 --screenshot shot.png   # no window
cargo run -p simple_effects_editor --example own_effect             # an app's own effect
cargo run -p simple_effects_editor -- --control 127.0.0.1:0         # plus the control server (see Control CLI)
```

In your own app (the editor owns the camera and the scene, so give it an app of its own):

```rust,ignore
use simple_effects_editor::{EditorConfig, run};
run(EditorConfig::default(), |app| {
    app.register_effect(my_effect::def()); // bevy_simple_effects::SimpleEffectsApp
});
// or: app.add_plugins(EditorPlugin::new(config)) after SimpleEffectsPlugin and your effects
```

## Install

The crates are not on crates.io yet: take them from a release's tag.
The editor as a program on your path:

```sh
cargo install --locked --git https://github.com/christ0pher/simple-effects --tag v0.3.0 simple_effects_editor
```

And as a library, to run it with your own effects registered:

```toml
[dependencies]
simple_effects_editor = { git = "https://github.com/christ0pher/simple-effects", tag = "v0.3.0" }
```

Each release line supports one Bevy version (a Bevy minor version breaks its API); CI tests the
lowest and the newest Bevy patch release the manifests allow. The editor also follows `bevy_egui`'s release for that Bevy.

| simple_effects_editor | Bevy |
|---|---|
| 0.3.0 | 0.20 (0.20.1 or later) |
| 0.2.0 | 0.20 (0.20.1 or later) |
| 0.1.0 | 0.20 (0.20.1 or later) |

## What it shows

- **Layout** (SE2s, SFX-161): a **toolbar** at the top (the effect, `save`, `reload`, `undo`,
  `redo`, `revert`, `restart`, time scale, `pause`, `step`, motion, `seek`, `Simple`/`Advanced`,
  `wire`/`PBR`, the fps cap, the FPS with the frame time beside it (taken every 0.5 s), the
  particles and draws), the 3D view under it, and a **dock** at the bottom (drag its top edge
  to resize) with three tabs: **Emitters** (a row per emitter: on/off, `solo`, its live
  particles over its capacity, `edit`; then `up`, `down`, `duplicate`, `remove` for the selected
  one and the new emitter row; at the right the selected emitter's name, description and
  settings, its parameter groups side by side in Advanced), **Effect** (the files, save as, new
  effect, seed, export, load, curves, the texts, the inputs and the effect-wide controls or, in
  Advanced, its own parameters and the control editor) and **View** (lights, gizmos, particles,
  probe, bloom, tonemapping, exposure, background, anti-aliasing, copies, keys). Hovering an
  emitter's row shows it in the view (SFX-162): its shape and a cross at its origin in magenta,
  a box around its live particles and its name. The wheel zooms the view only over the view, not
  over the toolbar or the dock.
- **Simple** (the default, SE1c, SFX-071): change an effect without touching its keys. Each
  emitter in the Emitters tab has a checkbox (off: it emits and draws nothing, its particles are
  gone at once and the light layers that follow it are dark) and a `solo` button (only it on;
  again: every emitter on; SE2d, SFX-102). The Effect tab has the effect's own
  **named controls** (e.g. thruster_flame's flame
  colour and plume length, laser_beam's colour, length, width and fire rate), then the
  **whole effect's modifiers** (`effect.quick`: a colour picker with its strength, hue shift,
  saturation, brightness, size, length, length by lifetime, density, lifetime, light strength),
  and the Emitters tab the selected emitter's colour, brightness and size. The colour keeps
  each key's brightness and alpha, so a flame stays white-hot at the nozzle and fades at the
  tail in the new colour, and its lights take the colour too. Each row has a reset button
  (`↺`), `reset all` resets them all; a drag is one undo step. The modifiers and controls are
  saved with the effect (RON and Rust) and are non-destructive. `Advanced` shows the full tree.
- **Advanced**: in the Effect tab the inputs (intensity, LOD, the eight params) and the effect's
  own parameters, in the Emitters tab the selected emitter's: every parameter of the
  definition, derived from its data
  (`simple_effects::param`, spec SFX-023): the effect's duration and prewarm (seconds a
  looping effect has already played when it starts; seen at the next restart or seek), its
  light layers and light
  budget (each layer under `light i`: offset, colour, intensity, range, radius, count,
  smoothing, spread and the spread's own: the emitter it follows, a spot's shape, softness,
  falloff and range from the reach, the binning and weight of lights that follow the particles,
  every Nth particle, radius from the particles; SFX-040..SFX-044), and per emitter its
  on/off (`On`), name and description, offset, shape, rate, bursts, capacity, lifetime, speed,
  size, colour, rotation, fields, custom channels, facing and blend, each property's kind and
  input, and its keys. A `curve:` button opens a property in the curve editor. Above them
  (SE2d, SE2e): `texts` (the effect's name, description and provenance: an edit is sent when
  its field loses the focus, its tab or header closes, or an agent or a file acts first, so
  nothing typed is lost, SFX-288; a new name renames the effect and its copies, its file stays),
  `emitters` (each with `solo`, `up`, `down`, `duplicate`, `remove`; a new emitter by name from
  the defaults or a copy of any effect's emitter; the light layers, control targets and
  selection follow every change, SFX-103) and `edit controls` (each named control's name,
  title, unit, description, a slider's range and default or a colour's default, its targets'
  paths, mappings, scales and offsets, a new target, its removal; a new slider or colour control
  by name; SFX-105). Size sliders are logarithmic (SFX-111). The header also makes a `new
  effect` with one emitter (and its file in the effects directory).
- **Curves** window: the selected property's curve. Drag a key (time and value), double-click to
  add one on the curve, right-click a key to delete it (one stays), or use `+ key` / `delete`;
  the selected key's time, components and interpolation (of the segment it starts) as numbers.
  Hermite and Bézier segments show square **tangent handles** at their keys (per component):
  drag one to set the slope (and, for Bézier, the handle's length); the key row shows the acting
  tangents and the presets `auto` (Catmull-Rom, following the neighbours), `flat`, `linear`,
  `catmull-rom` (stored) and `all auto`. `before:`/`after:` pick the loop modes (clamp,
  repeat, repeat + offset, ping-pong, extrapolate): a looping side draws one more span of the
  curve, fainter, past a line at the end key. `table N` bakes a lookup table (with its measured
  error). A curve of curves has a `blend:` selector and `outer before:`/`outer after:`
  selectors (`clamp`, `repeat`, `ping_pong`: an outer value outside the outer keys loops back
  into them, so an outer `node_age` cycles between the inner curves).
  A curve of curves (e.g. a life curve per intensity) shows its inner curves with their outer
  keys (select, move, `+ curve`, `- curve`), the others faint and the blend at the live outer
  value in white. It opens on the inner curve nearest the live intensity (or LOD), each inner
  curve labelled with its weight now (`#0 @ 0.00, weight 0.00`), with a warning when the
  selected one has weight 0 (its edits do not show at the live inputs; SFX-069). A colour
  property has `recolour all keys` (every key of every inner curve, `all emitters` for every
  emitter's colour, to the picked colour at each key's peak) and a selected key `key K to
  all inner curves` (SFX-068). Colours get a gradient strip and a colour picker on the key (colour times an
  HDR factor, alpha). The pink marker is the live value: the intensity, LOD, param or age, or
  for a particle's age a particle born every lifetime.
- **Explanations**: every parameter's label is its readable title; hovering a parameter (or
  the intensity, LOD and param sliders, an emitter's header) explains it: what it is and does,
  its unit, a typical range, its path, and the effect's own note (e.g. what thruster_flame's
  `heat` channel drives in its shader). `explain parameters` (or `D`, `--docs`) shows the
  descriptions under each parameter.
- **View** window: FPS over the cap's target (30, 60, 120 or uncapped: vsync off and the
  editor's own limiter; `--fps`, `F`), frame time (Bevy's frame time diagnostics), live particles over the
  capacity, draws and effects, the seed; the scene (`wire`: grid and gizmos; `PBR`: a metallic
  floor, a chrome sphere and a hull at the emitter, a sun and an environment light), the
  **lift** (SE31: the effect's origin stands its `preview_height` above the scene's floor:
  the grid and the point scene's floor at `y = 0`, the PBR scene's metal at `y = -1.2`; the
  motion paths, copies, gizmos, test body and target preview points with it, and the camera
  follows; the row's check box off sets a height for the session, `view lift=Y`, not saved),
  the effect's lights and their factor, the **light gizmos** (`G`, `--light-debug`: each light's
  place as a cross, grey while dark, its radius and range as spheres, a spot's direction, cones
  and range, in the light's colour, to match the lights to the particles; SFX-048), the
  **shape gizmos** (`J`, `--shape-debug`: each emitter's shape outlined at the emitter, yellow,
  its `-Z` axis, and every field's influence, cyan: arrows along gravity and the wind, a radial
  field's sphere with arrows out or in, a vortex's axis and swirl, an orbit's axis, circle
  (arrows along the turn) and band, a plane's square and normal, the bounds and kill regions;
  SFX-097, SFX-265), the lights
  over the budget, the stress copies (`1..=1024`, in a grid; only the first one
  lights; copy `i` plays seed `seed + i`, so with a control's spread each copy shows its own
  variant, SE30: `view variance=off` shows them all at the authored centre); the **reflection probe** of the PBR scene (on by default; `P`): a live cube of the
  scene on the chrome sphere, particles included, so it reflects the flame (resolution
  64..512, every n frames (default 3: the whole cube once in n frames, its six faces taking
  turns, about 6/n a frame, so each frame costs about the same; 1 renders all six every
  frame), refresh on bursts (default on: all six faces on a frame the effect starts, restarts,
  takes a new definition or bursts, so a one- or two-frame flash is reflected; seen the frame
  after, as Bevy filters the cube before the frame's cameras draw), box size, near/far; or
  following the flame down its plume; SFX-101); bloom
  (intensity, threshold, softness, energy-conserving or additive), tonemapping,
  exposure (EV100), background, anti-aliasing (off, MSAA 4/8, FXAA, SMAA); the key list.

## Textured floor

The PBR and point scenes can stand on an uneven floor made from a PBR texture set, to judge
lit, mesh and reflecting effects on a real surface: `--floor NAME`, the View tab's Floor row
or `ctl view floor=NAME`. The sets are folders of images in `--textures-dir` (default
`local/textures`, ignored by git: the sets are yours, e.g. CC0 sets from
[Poly Haven](https://polyhaven.com/textures) or [ambientCG](https://ambientcg.com)), recognised
by their names: `NAME_diff_2k.jpg` (also `col`, `color`, `albedo`, `basecolor`), `NAME_nor_gl_2k.exr`
(`normal`, `nor_dx` and `NormalDX` flipped for Bevy), `NAME_rough_2k.exr`, `NAME_metal_2k.exr`,
`NAME_disp_2k.png` (`height`), `NAME_arm_2k.png` (occlusion, roughness, metal) and `NAME_ao`.
PNG, JPG and EXR (one channel too) are read; each map is shrunk to at most 2048 px with mip
maps. The height map raises the floor by up to `--floor-relief` metres (default 0.15) around the
scene's floor height; the texture repeats every `--floor-tile` metres (default 2). Particles
still bounce on the effect's own planes, not on the relief. A Poly Haven `.blend.zip` holds the
maps in `textures/`: unzip that folder into `local/textures/NAME/`.

## Test body

A sphere that moves through the effect as an obstacle (SFX-217), to see how its particles
react (only emitters with `obstacles` on do): `--body sweep|orbit|drop`, the View tab's body row
or `ctl view body=sweep body_speed=2 body_size=0.4`. `sweep` goes back and forth along X through
the effect (±2.5 units, half a unit above its origin), `orbit` circles its vertical axis (radius
1), `drop` drops an Avian ball from 3 units up onto the scene's floor every 4 s (needs the
editor's `avian` feature, on by default). `--body-speed X` (units/s, default 1.5) and
`--body-size X` (its radius, default 0.3). With the `avian` feature the body is also an Avian
collider in every mode (sweep and orbit kinematic, at their path's velocity) and the scene's floor
a static one, so particle bodies (`<emitter>.bodies` on, SFX-221) bounce off both one by one.

## Keys

| Key | | Key | |
|---|---|---|---|
| Up / Down | intensity | Left / Right | LOD |
| `[` / `]` | time scale | Space | pause |
| `.` | step one frame | R | restart |
| S | next seed | M | emitter motion |
| Tab | next effect | H | hide the windows |
| V | wire / PBR scene | L | effect light |
| B | bloom | T | next tonemapping |
| A | next anti-aliasing | `=` / `-` | copies ×2 / ÷2 |
| C | curve editor | E | export |
| O | reload the `--load` files | Z | revert to the registered definition |
| P | reflection probe | F | next fps cap |
| D | descriptions inline | G | light gizmos |
| Ctrl+Z | undo | Ctrl+Shift+Z, Ctrl+Y | redo |
| J | shape and field gizmos | | |
| Ctrl+S | save to its file | | |
| drag / wheel | orbit / zoom (over the 3D view, not the toolbar or the dock) | | |

## Flags

`--help` prints them: `--effect NAME`, `--load FILE.ron` (repeatable), `--set PATH=VALUE`
(repeatable, a parameter path as in the parameter tree: `core.rate.keys[1].value`,
`glow.blend`, `lights[0].intensity`; `quick.X` for `effect.quick.X`, `control.NAME`),
`--emitter NAME`, `--curve PATH`, `--inner J`, `--key N`, `--advanced` (open on the full tree), `--intensity X`,
`--lod X`, `--param K=X`, `--seed N`, `--motion still|line|circle`, `--scene wire|pbr|point` (point: a matte floor and wall lit by one point light, for lit and mesh particles), `--floor NAME|flat`, `--floor-tile M`, `--floor-relief M`, `--textures-dir DIR` (the textured floor below), `--ambient X`, `--lamp X`, `--body off|sweep|orbit|drop`, `--body-speed X`, `--body-size X` (the test body below),
`--light on|off`, `--light-scale X`, `--light-debug`, `--shape-debug`, `--bloom on|off`, `--bloom-intensity X`,
`--bloom-threshold X`, `--bloom-softness X`, `--bloom-composite energy|additive`,
`--tonemap none|reinhard|reinhard_luminance|aces|agx|boring|tony_mc_mapface|blender_filmic|linear`,
`--exposure EV100`, `--camera X,Y,Z`, `--look-at X,Y,Z`, `--fov DEG` (where the camera starts, as `ctl camera` places it), `--background R,G,B`, `--aa off|msaa4|msaa8|fxaa|smaa`, `--copies N`,
`--fps 30|60|120|uncapped`, `--probe on|off`, `--probe-resolution N`, `--probe-every N`
(default 3), `--probe-refresh-on-burst on|off` (default on), `--probe-near X`, `--probe-far X`, `--probe-extent X`, `--probe-follow on|off`,
`--probe-along X`, `--docs`, `--export-dir DIR`, `--effects-dir DIR|none` (the effect files'
directory; default: the library's presets when started inside its repository, else
`./assets/effects` when there is one, else none), `--hot-reload
on|off` (default on), `--export` (export when a `--frames` run
ends), `--frames N` (at least 1), `--screenshot FILE.png`, `--offscreen` (no window, implies
`--frames 120` unless `--control`), `--size WxH`, `--no-ui`, `--headless` (no rendering),
`--control ADDR`. Refused: `--frames 0`, a `--size` side of 0, non-finite inputs. `--emitter`
names an emitter of the shown effect (the loaded one with `--load`).

## Effect files

The editor opens a directory of `*.effect.ron` files (`--effects-dir`; the file format is in
[`bevy_simple_effects`' README](../bevy_simple_effects/README.md#the-file-format)):

- The picker lists each effect with its file (`laser_beam — laser_beam.effect.ron`, `code` for
  an effect registered in Rust, ` *` while edited); the **effect files** list under it shows the
  directory's files (a click opens one; a file that did not load says so).
- **save** (Ctrl+S, `ctl save`) writes the shown effect to its file. In the shipped presets'
  directory the file's previous version is kept first in `EXPORT_DIR/backups/FILE`.
- **save as** (a name, `ctl save_as NAME`) writes a new effect of that name to a new file
  `NAME.effect.ron` of the directory and shows it; it never overwrites a file.
- **Outside edits** show live (`--hot-reload on`, the default): change a file in a text editor
  (or let an agent) and the effect updates, keeping its particles when its layout is the same;
  the change is an undo step. With unsaved edits the editor asks: `take the file` (`reload`) or
  `keep my edits` (`keep`); a save then overwrites the file. A file that does not read shows its
  error, with the file and line; the effect keeps running as it was.
- **reload** reads the shown effect's file again (an undo step).

## Export and load

`E` (or `export`) writes the effect into the export directory (default
`target/simple_effects_editor/`) and prints the paths:

- `NAME.ron`: the definition as RON (`simple_effects::io::to_ron`). `--load` and `O` read it back
  (`io::from_ron`, which checks the curves and the definition: spec SFX-024); a loaded effect
  replaces the registered one of its name, or is added. Left-out fields take their defaults (a
  key's `interp: Linear`, `blend: Add`, no duration, no light). A custom field (a function) is
  not written.
- `NAME.rs`: `pub fn def() -> EffectDef { … }` as struct literals
  (`simple_effects::codegen::to_rust`), ready to paste over the effect file's `def()`; it needs
  `use simple_effects::*;` and `use simple_effects::glam::{Vec3, Vec4};`. Built, it returns the
  same definition, bit for bit.

```ron
EffectDef(
    name: "thruster_flame",
    emitters: [
        EmitterDef(
            name: "core",
            offset: Vec3(0.0, 0.0, 0.0),
            shape: Cone(half_angle: 0.05, radius: 0.16),
            rate: Curve(
                input: Intensity,
                curve: [
                    Key(t: 0.0, value: 70.0, interp: Linear),
                    Key(t: 1.0, value: 900.0),          // interp left out: Linear
                ],
            ),
            …
```

## Control CLI

An agent (or a script) drives a running editor through its control server: JSON lines over
TCP, one request and one reply each, and `watch` streams. The command line for it is
`simple_effects_editor ctl`. A guide for agents, ready to drop into a Claude Code skill, is
[AGENTS.md](AGENTS.md); the binary carries it, so an installed editor prints it without the
repository (`simple_effects_editor ctl guide`; `ctl --help` lists every command). Each
request that changes the effect is one undo step of its own (two `set`s of one path are two
steps). Agents may also edit an effect's RON file directly: the
editor reloads it (see Effect files).

Without a running editor, `simple_effects_editor kit` answers what the library can do: the
building blocks with their parameters (`kit caps`, `kit caps field.orbit`), what a parameter
means (`kit explain capacity`), and which presets use a block, with their emitters as RON
(`kit examples look.wisp`, `kit find wisp field.radial`). It checks, lints and runs an effect
headless (`kit check`, `kit lint`, `kit stats`) and compares two by parameter (`kit diff`).
With a GPU it draws contact sheets (`kit render A.ron B.ron --sheet out.png --frames 8
--angles front,top`), wedges (`kit sweep`) and variations (`kit explore`), each tile with its
pixel numbers. `kit --help` lists the commands; AGENTS.md section 9 shows them.

```text
simple_effects_editor --scene pbr --control 127.0.0.1:0      # first stdout line: {"event":"listening","addr":"127.0.0.1:PORT"}
simple_effects_editor --headless --control 127.0.0.1:0       # no rendering (no screenshots)
simple_effects_editor --offscreen --control 127.0.0.1:0      # no window, runs until `ctl quit`
export SFX_CONTROL=127.0.0.1:PORT                             # or --addr HOST:PORT on each ctl command
```

Requests run between frames through the same `EditorAction` → `update` → effects path as the
windows, so the windows show what an agent changed and an agent's edits are undo steps. Every
applied action is tagged `user` (windows, keys, command line) or `agent` (the control server).
Every reply is JSON; an error is `{"ok":false,"error":"…"}` and `ctl` exits non-zero. A refused
request changes nothing. Lines have limits: the editor reads a request line of at most 1 MiB
(`control::server::MAX_LINE`; a longer one is an error reply and the connection stays), and
`ctl` reads a reply line of at most 64 MiB (`control::cli::MAX_REPLY_LINE`; a longer one is an
error that names the limit and a non-zero exit, nothing of it printed).

| Command | Request | Reply |
|---|---|---|
| `status` | `{"cmd":"status"}` | effect, intensity, lod, scene, `fps.target`/`fps.measured`, particles live/capacity, draws (not hidden), copies, age, frame, paused, `seed`, `variance` and copy 0's `variant` (SE30), `lift` (the node's height above the floor, SE31), dirty, undo/redo depth, emitter, message, `camera`, `viewport`, and per emitter (`emitters`) its `name`, `enabled`, `particles`, `draws`, `overdraw` (screens its quads cover, SFX-110) and `cpu_us` (one update of copy 0 with only it on) |
| `effects` | `{"cmd":"effects"}` | every effect with its description and its emitters' |
| `select NAME` | `{"cmd":"select","name":…}` | `changed` |
| `style particles\|shader` | `{"cmd":"style","style":…}` | the shown effect's family's version in that style (SH4); `changed`, refused with the styles the family has |
| `quick` | `{"cmd":"quick"}` | **start here**: the named `controls` (name, path, title, description, unit, kind, value, default, range, targets), the effect's modifiers (`quick`, its colour as one entry) and each emitter's (`emitters`) |
| `reset PATH\|all` | `{"cmd":"reset","path":…}` | a simple control back to its default (`quick.size`, `core.quick.color`, `control.length`) or all; `changed` |
| `params [--emitter E] [--filter T]` | `{"cmd":"params","emitter":…,"filter":…}` | every parameter: `path`, `title`, `kind`, `value` (`choice`, `allowed`), `range`, `unit`, `description`, `note`, `structural`, `emitter` |
| `get PATH…` | `{"cmd":"get","paths":[…]}` | `values` by path, `choices` (names) |
| `set PATH=VALUE…` | `{"cmd":"set","values":[[path,value],…]}` | all or none; `changed`, `values`. A value is a number, a choice's name or `on`/`off`; a colour or vector path takes `R,G,B` (`quick.color=0,1,0`, `core.quick.color`, `control.color`); `quick.X` is `effect.quick.X` |
| `curve PATH [--inner J] get` | `{"cmd":"curve","path":…,"inner":J,"edit":{"op":"get"}}` | the curve: kind, input(s), keys (`t`, `value` components, `interp`); a curve of curves also `weights` and `live_outer`, and a `warning` when inner curve J has weight 0. Without `--inner` (`inner` left out or `null`) a curve of curves' inner curve nearest the live input, as the curve editor opens it; this holds for every `curve` operation |
| `curve PATH add T [V]`, `move I T V`, `remove I`, `interp I MODE` | `"edit":{"op":"add","t":…,"value":[…]}` … | `changed`, `curve`; `V` is comma-separated components, `MODE` step/linear/ease_in/ease_out/smooth/ease_by_rise/ease_by_fall/hermite/bezier |
| `curve PATH tangent I in\|out X Y` | `"edit":{"op":"tangent","key":I,"side":"out","x":X,"y":[…]}` | key `I`'s tangent from a handle at `(X, Y)` from the key: slope `Y/X`, Bézier weight `\|X\|` over the segment |
| `curve PATH auto I\|all MODE` | `"edit":{"op":"auto","key":I\|null,"mode":…}` | tangent presets: auto, flat, linear, catmull_rom |
| `curve PATH loop before\|after MODE` | `"edit":{"op":"loop","side":…,"mode":…}` | clamp, repeat, repeat_offset, ping_pong, extrapolate |
| `curve PATH recolor R,G,B [--all-emitters]` | `"edit":{"op":"recolor","rgb":[…],"all_emitters":…}` | every key (all inner curves; every emitter's colour) to this hue at its luminance, alpha kept |
| `curve PATH [--inner J] to_inner I` | `"edit":{"op":"to_inner","key":I}` | key `I` onto every other inner curve (same time: its value; else a new key) |
| `view` / `view KEY=VALUE…` | `{"cmd":"view","set":[[key,value],…]}` | the settings with allowed values / all or none, `changed` (`view.<key>`) |
| `intensity X`, `lod X` | `{"cmd":"intensity","value":X}` | `changed` |
| `restart`, `pause`, `resume` | `{"cmd":"pause"}` … | `changed` |
| `step [N]` | `{"cmd":"step","frames":N}` | after the N frames: `stepped`, `frame`, `age` |
| `export [--dir D]` | `{"cmd":"export","dir":…}` | `message` (the paths written) |
| `load FILE` | `{"cmd":"load","file":…}` | `changed`, `message` |
| `list` | `{"cmd":"list"}` | the effects directory (`dir`, `hot_reload`, `shipped`), its `files` (`file`, `path`, `effect`, `shown`, `dirty`, `changed_on_disk`), the effects `without_file` |
| `save` | `{"cmd":"save"}` | `message` (the file written) |
| `save_as NAME` | `{"cmd":"save_as","name":…}` | `changed`, `message`: a new effect and file, shown |
| `open NAME\|FILE` | `{"cmd":"open","target":…}` | `changed`, `message`: an effect by name, a file of the directory, or any file |
| `reload` | `{"cmd":"reload"}` | `changed`, `message`: the waiting outside edit, else the file read again |
| `keep` | `{"cmd":"keep"}` | `message`: a waiting outside edit dropped, the edits kept |
| `undo`, `redo`, `revert` | `{"cmd":"undo"}` … | `changed` |
| `screenshot OUT.png [--viewport] [--crop X,Y,W,H]` | `{"cmd":"screenshot","path":…,"viewport":…,"crop":[x,y,w,h]}` | the next frame saved: `path`, `size`, `frame`, `viewport` (offscreen or windowed); `--viewport` without the editor's windows, `--crop` that rectangle in pixels (SFX-109) |
| `emitter NAME on\|off\|solo` | `{"cmd":"emitter","op":"off","name":…}` | `changed`; `solo`: only it on, again every emitter on (SFX-102) |
| `emitter add NAME [--template T] [--at I]`, `duplicate NAME [NEW]`, `rename NAME NEW`, `remove NAME`, `move NAME INDEX\|up\|down` | `{"cmd":"emitter","op":…,"name":…,"to":…,"template":…,"at":…}` | `changed`, `message`; the light layers, control targets, selection and curve editor follow (SFX-103) |
| `text PATH [TEXT…]` | `{"cmd":"text","path":…,"text":…\|null}` | `effect.name` (renames the effect), `effect.description`, `effect.provenance`, `EMITTER.description`: read (`text`) or set (`changed`, as `text.<path>`) (SFX-104) |
| `new NAME` | `{"cmd":"new","name":…}` | a new effect with one emitter `core`, shown (its file with an effects directory); `message` |
| `control add\|set\|remove NAME …` | `{"cmd":"control","op":…,"name":…,"spec":{…}}` | a named control made, changed or removed; `--title`, `--description`, `--unit`, `--kind slider\|color`, `--range MIN,MAX`, `--default V\|R,G,B`, `--whole true\|false` (a slider of whole numbers, SFX-272), `--vary A` (a slider's spread per instance) or `--vary-hue D --vary-saturation S` (a colour's, SFX-277), `--rename`, `--remove-target PATH`, `--target PATH [--map multiply\|divide\|set] [--scale S] [--offset O]`…; `changed` (as `controls.<name>`) (SFX-105) |
| `curve PATH [--inner J] set T:V[:INTERP]…` | `"edit":{"op":"set","keys":[{"t":…,"value":[…],"interp":…}]}` | every key at once (a constant made a curve first); `changed`, `curve` (SFX-106) |
| `curve copy FROM TO` | `{"cmd":"curve_copy","from":…,"to":…}` | a property onto another of its value type; `changed`, `curve` |
| `get --ron [effect\|EMITTER]` | `{"cmd":"ron","emitter":…\|null}` | `ron`: the effect or one emitter as RON (SFX-107) |
| `apply FILE\|- [--emitter NAME]`, `apply --text RON [--emitter NAME]` | `{"cmd":"apply","text":…,"emitter":…}` | all or none: the effect, or one emitter replaced (or added); `changed` |
| `camera [--pos X,Y,Z] [--look-at X,Y,Z] [--fov DEG]` | `{"cmd":"camera","position":…,"look_at":…,"fov":…}` | `camera` (`position`, `look_at`, `fov` in degrees): read, or placed (what is left out stays) (SFX-108) |
| `act 'ACTION'` | `{"cmd":"act","action":…}` | one `EditorAction` in its JSON form; `changed` |
| `schema` | `{"cmd":"schema"}` | every request form and every action form with what it does |
| `watch [--source user\|agent\|file\|all] [--count N]` | `{"cmd":"watch","source":…,"count":N}` | `{"ok":true,"watching":…}`, then one line per applied action: `event`, `frame`, `source` (`file`: a file loaded or edited outside), `action`, `changed` |
| `lights` | `{"cmd":"lights"}` | the edited effect's lights after the last frame: `index`, `layer`, `kind` (point, spot), `position`, `color`, `intensity`, `range`, `radius`, `spot` (`direction`, `inner`, `outer`) |
| `quit` | `{"cmd":"quit"}` | `{"ok":true,"quit":true}`, then the editor exits |
| `raw 'REQUEST'` | any request line | its reply |

View keys: `scene` (wire, pbr), `light`, `light_scale`, `light_debug`, `shape_debug`, `probe`,
`probe_resolution`,
`probe_every`, `probe_refresh_on_burst`, `probe_near`, `probe_far`, `probe_extent`, `probe_follow`, `probe_along`,
`bloom`, `bloom_intensity`, `bloom_threshold`, `bloom_softness`, `bloom_composite` (energy,
additive), `tonemap`, `exposure`, `background` (`R,G,B`), `aa`, `fps` (30, 60, 120, uncapped),
`copies`, `time_scale`, `motion` (still, line, circle), `target0`..`target3` (`X,Y,Z` or `off`:
a preview point in the world for the vectors of the effect that follow that target, SFX-240;
set over `ctl` only, the windows have no field for it; given relative to the lifted origin's
height, SE31), `variance` (`on`: each copy its
variant of the controls' spreads; `off`: the authored centre, SFX-277), `lift` (`auto`: the
effect's own `preview_height`; or a height `Y` ≥ 0 above the scene's floor for the session,
SFX-280), `ui`, `docs`.
`next_seed` (`{"cmd":"next_seed"}`, the S key) puts every copy at the next seed.

A session (an offscreen editor, its replies as printed):

```text
$ simple_effects_editor ctl get 'core.rate.keys[1].value' glow.blend
{"choices":{"glow.blend":"add"},"ok":true,"values":{"core.rate.keys[1].value":900.0,"glow.blend":0.0}}
$ simple_effects_editor ctl set 'core.rate.keys[1].value=1200' glow.blend=alpha
{"changed":{"core.rate.keys[1].value":1200.0,"dirty":true,"glow.blend":2.0},"ok":true,"values":{"core.rate.keys[1].value":1200.0,"glow.blend":2.0}}
$ simple_effects_editor ctl set core.speed_jitter=0.5 core.nope=1
{"error":"no parameter `core.nope` in thruster_flame (see `params`)","ok":false}
$ simple_effects_editor ctl curve core.rate add 0.5 300
{"changed":{"core.rate.keys":3.0,"core.rate.keys[1].t":0.5,"core.rate.keys[1].value":300.0,…},"curve":{"input":"Intensity","keys":[{"interp":"linear","t":0.0,"value":[70.0]},{"interp":"linear","t":0.5,"value":[300.0]},{"interp":"linear","t":1.0,"value":[1200.0]}],"kind":"curve","path":"core.rate"},"ok":true}
$ simple_effects_editor ctl view probe_resolution=256 fps=30
{"changed":{"view.fps":"30","view.probe_resolution":256},"ok":true}
$ simple_effects_editor ctl watch --source all --count 3      # meanwhile, in another shell
{"ok":true,"watching":"all"}
{"action":{"set_param":{"path":"core.rate.keys[1].value","value":1200.0}},"changed":{"core.rate.keys[1].value":1200.0,"dirty":true},"event":"action","frame":477,"source":"agent"}
…
```

## Particles window

`N` (or `--particles`, or the View tab's checkbox) opens the Particles window: the selected
emitter's particles as a table (index, age, life, place, speed, size, colour, rotation, seed),
sorted by any column, with pause, resume and step to follow them frame by frame; `ctl
particles` gives the same rows as JSON (spec SFX-136..SFX-138). Rows, sorting and the reply are
pure (`particles`); the shell reads the batches only while the window is open.

## Timeline scrubbing

The toolbar's seek slider (and `ctl seek SECONDS`) shows the effect at any moment after
its start and pauses there. Each copy is played again from its definition and seed at 1/60 s
steps by a `simple_effects::Timeline`, which keeps a snapshot every half second, so the same
moment always looks the same and seeking back and forth is quick (spec SFX-139, SFX-140).

## Flipbook baker

`simple_effects_editor bake EFFECT.effect.ron OUT.png [options]` renders an effect offscreen at a
fixed time step into a flipbook atlas for the `sprite` look (`bake --help` for the options; spec
SFX-128, SFX-129). The plan (capture steps) and the atlas (layout, un-premultiplied colours) are
pure functions in `bake`; the shell only renders and captures.

`--six-way NEG.png` writes six-way lightmaps for the `six_way` look instead: the effect played
twice (as it is, and every emitter lit as balls on its own render layer), the lit copy captured
once per light direction; `compose_six_way` turns the captures into the two maps (spec SFX-135,
[docs/six-way.md](../../docs/six-way.md)).

## Structure: functional core, imperative shell

- `model` (the core): `EditorState` (plain data: the library, the selected effect and its
  working definition, emitter, parameter, curve and key, the inputs, view, light, render and
  stress settings, undo and redo), `EditorAction` (every user operation, and the results the
  shell hands back), and `update(&mut state, action) -> Vec<Effect>`; `render_export` and
  `parse_def` as pure text functions; `model::authoring` the emitters', texts', controls',
  curves', RON's and camera's actions (SE2d, SE2e). No egui, no ECS, no I/O. Tested without an
  app. `cost` estimates an emitter's overdraw from its batch, pure.
- The shell: the egui windows (`ui`, `curve_editor`) read the state and send actions; `scene`
  keys send actions; `apply_actions` is the one system that runs the frame's actions through the
  core and performs the effects: files (`export`), the effect registry (the running effect takes
  the definition, spec SFX-026), the camera's bloom, tonemapping, exposure and anti-aliasing,
  its place and field of view, the scene, the copies and their emitter meshes, the probe, the
  frame limiter (`fps`).
- The control server (`control`): `protocol` is pure (requests, plans against the state,
  replies, `set`/`view` value forms, snapshots and their diffs), `server` moves requests and
  replies between the sockets and the app (the planned actions run in `apply_actions`, tagged
  `agent`), `cli` is `ctl`.

## Contributing

Tests are one executable per crate (`tests/it/main.rs` and its modules) and sccache
speeds up builds (optional): see [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

MIT OR Apache-2.0, at your option ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).

### Third-party notices

The editor's own code is MIT OR Apache-2.0; its dependencies keep their licences, all
compatible with that. When you ship an editor **binary**, ship their notices with it:

- `bevy_egui` is MIT only; `egui`, `epaint`, `emath` and `ecolor` are MIT OR Apache-2.0
  (keep their copyright and licence texts).
- The binary embeds egui's default fonts (`epaint_default_fonts`, through `bevy_egui`'s
  `default_fonts` feature): Ubuntu-Light (Ubuntu Font Licence 1.0), Noto Emoji (SIL Open Font
  Licence 1.1), Hack (MIT, with Bitstream Vera's licence for its Vera-derived glyphs) and
  emoji-icon-font (MIT). These licences ask that their texts go with the fonts; they are in
  that crate's `fonts/` directory (`UFL.txt`, `OFL.txt`, `Hack-Regular.txt`,
  `emoji-icon-font-mit-license.txt`). Fonts under the OFL and UFL may be bundled with
  software, but not sold on their own.

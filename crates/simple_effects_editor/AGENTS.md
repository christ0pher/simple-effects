# Driving the effect editor from an agent

The editor (`simple_effects_editor`) has a control server for agents: JSON lines over TCP,
with a command line, `simple_effects_editor ctl`, to talk to it. An agent reads the effect's
parameters with their explanations, proposes and applies values, takes screenshots, and
watches what the user changes in the windows, while the user keeps working in them. It is not
an MCP server: one command, one JSON reply.

**Start with the simple controls** (section 2: `quick`, `set control.NAME=…`, `set
quick.color=0,1,0`): they change the whole effect at once without touching its keys.

**Effects are files** (section 7): every effect the editor shows from its effects directory is a
`NAME.effect.ron` you may also edit directly with your file tools; the editor reloads it and the
user sees the change live. `sfx save` writes the user's (and your) edits back to the file.

Every reply is one JSON line. Success has `"ok": true`; an error is
`{"ok":false,"error":"…"}` and the command exits non-zero. A request that is refused changes
nothing (`set` and `view` are all or none). The command line reads a reply line of at most
64 MiB and fails on a longer one with an error that names the limit; the editor's replies are
far shorter, and only a list of very many particles can come near it (page it: `--limit`,
`--offset`).

## 1. Start the editor in the background

```sh
# A window the user works in, plus the control server (port 0 picks a free port):
cargo run -p simple_effects_editor -- --scene pbr --control 127.0.0.1:0 &
# Or without a window: offscreen (needs a GPU; screenshots work) or headless (no rendering):
cargo run -p simple_effects_editor -- --offscreen --control 127.0.0.1:0 &
cargo run -p simple_effects_editor -- --headless --control 127.0.0.1:0 &
```

The first stdout line is `{"event":"listening","addr":"127.0.0.1:PORT"}`. Export the address
for the commands:

```sh
export SFX_CONTROL=127.0.0.1:PORT      # or pass --addr 127.0.0.1:PORT to every ctl command
```

Every command below is `simple_effects_editor ctl …`, written `sfx …` here. In a checkout
of the repository build once (`cargo build -p simple_effects_editor`) and call the binary,
`target/debug/simple_effects_editor ctl …`; in a non-interactive shell (an agent's tool call)
define a function in the same command rather than an alias:
`sfx() { target/debug/simple_effects_editor ctl "$@"; }`.

Without the repository, install the editor, start it in your project and define
`sfx() { simple_effects_editor ctl "$@"; }`.
The crates are not on crates.io yet: take them from a release's tag.

```sh
cargo install --locked --git https://github.com/christ0pher/simple-effects --tag v0.1.0 simple_effects_editor
simple_effects_editor --scene pbr --control 127.0.0.1:0 &          # opens ./assets/effects
simple_effects_editor --effects-dir fx --export-dir target/effects \
    --scene pbr --control 127.0.0.1:0 &                             # or the folders you name
```

Without `--effects-dir` the editor opens the folder of the place it starts in: inside the
library's repository its presets; else `./assets/effects` when there is one; else none
(`sfx list` shows which, as `dir`; `--effects-dir none` asks for none). Without a folder the
built-in effects are still there, from the binary, and `sfx save_as` is refused. The binary
also carries this guide and the list of its commands, and neither needs a running editor:

```sh
sfx guide                               # this file, as the binary was built with it
sfx --help                              # every command in one screen
```

With Claude Code, start the editor with `run_in_background`: its output file has Bevy's log
lines (stderr) too, so look for the `"event":"listening"` line rather than the first line, e.g.
`grep -o '"addr":"[^"]*"' OUTPUT_FILE | cut -d'"' -f4` (or start it with `2>/dev/null`).

## 2. Change the effect the simple way first

Prefer the simple controls to editing keys. They are non-destructive (the keys stay as
authored), they act on every key of every inner curve at once, and they export with the effect.
A colour edited on one key of one inner curve of a curve of curves may show nothing: at the
live intensity that inner curve can have weight 0 (`sfx curve core.color` lists `weights` and
a `warning`).

```sh
sfx quick                              # the effect's named controls, its modifiers, each emitter's
sfx set control.color=0,1,0            # a named control (here thruster_flame's flame colour)
sfx set control.length=1.8             # its plume length (laser_beam: length, width, fire_rate)
sfx set quick.color=0,1,0              # the whole effect recoloured, lights included (strength 1)
sfx set quick.brightness=2 quick.size=1.5 quick.density=0.5
sfx set core.quick.brightness=2        # one emitter's, times the effect's
sfx get quick.color                    # [0, 1, 0]
sfx reset quick.color                  # one control back to its default; `sfx reset all`
sfx curve core.color recolor 0,1,0 --all-emitters   # edit the keys themselves (undo reverts)
```

`quick.X` is `effect.quick.X`. The modifiers: `color` (a target colour; each key keeps its
peak, its brightest channel, and alpha; the effect's over each emitter's) with `color_strength` (0..1; picking a colour sets 1), `hue` (degrees),
`saturation`, `brightness` (HDR multiplier), `size`, `length` (speed × lifetime; `length_lifetime`
moves a share of it to the lifetime), `density` (rate and bursts), `lifetime`, `light` (the
light layers). Named controls (`control.NAME`) are the effect's own: `quick` lists each with
its range, unit, description and the targets it moves. Reach for `params` and the curve
commands only for what these do not cover.

## 3. Look at the effect

```sh
sfx status                       # effect, intensity, lod, scene, fps target/measured, particles, dirty, undo,
                                 # the camera, and per emitter its cost (see "What costs what" below)
sfx effects                      # every effect with its description and emitters
sfx params --emitter core        # every parameter of an emitter
sfx params --filter color        # parameters whose path or title contains "color"
sfx get 'core.rate.keys[1].value' glow.blend
sfx curve core.color             # a curve's keys (a curve of curves: the inner curve nearest the
                                 # live input, as the curve editor opens it; --inner J for another)
sfx view                         # the view settings and their allowed values
sfx lights                       # the effect's lights now: layer, kind, place, colour, intensity, radius, cone
```

Each parameter in `params` has: `path` (what `set` takes), `title` (a readable name),
`kind` (`float`, `int`, `toggle`, `choice`), `value` (a choice's index, plus `choice`, its
name, and `allowed`), `range` (typical), `unit`, `description` (what it is and does),
`note` (the effect's own note, e.g. what a custom channel drives in its shader),
`structural` (setting it changes which parameters exist) and `emitter`.

An emitter's `<emitter>.simulation` (`cpu`, `gpu`) is structural: on `gpu` a compute pass
simulates its particles (dense smoke, dust, sparks), so `particles` lists none of them and the
cost's overdraw is 0 for it; its live count and CPU time are right. An emitter that cannot run
on the GPU (a ribbon, a light or child following its particles, a glow wave, a tint, a custom
field, a dust field) keeps running on the CPU whatever this says.

Paths: `<emitter>.<property>…` (`core.rate`, `core.rate.keys[1].value`,
`glow.color.curves[1].keys[0].value.a`, `core.shape.half_angle`), `lights[i].…` (light
layer `i`: `lights[0].intensity`, `lights[1].spread.binning`) and `effect.…` (`effect.lights`,
the layers' number; `effect.light_budget`).
Quote paths with brackets in the shell (`'core.rate.keys[1].value'`).
A property's `kind` is `const`, `curve` or `curve2` (`core.size.kind`); changing it reshapes
the parameter list: read `params` again after a structural change.

## 4. Propose and apply values

Show the user what you intend (the current values from `get`/`params`), then apply:

```sh
sfx set core.speed_jitter=0.3 glow.blend=alpha       # all or none; choices by name, toggles on/off
sfx set core.rate.kind=curve2                        # structural: reshapes the property
sfx curve core.color add 0.5 1,0.6,0.2,1             # a key at t = 0.5 with this RGBA
sfx curve core.color move 2 0.8 2,0.4,0.1,0.5        # key 2 to t = 0.8 and this value
sfx curve core.rate interp 0 smooth                  # step|linear|ease_in|ease_out|smooth|ease_by_rise|ease_by_fall|hermite|bezier
sfx curve core.size --inner 1 remove 1               # inner curve 1 of a curve of curves
sfx curve core.rate interp 0 hermite                 # a cubic segment through the keys' slopes
sfx curve core.rate tangent 0 out 0.25 100           # key 0's out-slope 100/0.25 = 400 (Bézier: weight 0.25/segment)
sfx curve core.rate tangent 1 in -0.25 -50           # an in-handle sits before its key: slope -50/-0.25 = 200
sfx curve core.rate auto all auto                    # every key's tangents automatic (Catmull-Rom); also flat|linear|catmull_rom
sfx curve core.size --inner 1 loop after ping_pong   # clamp|repeat|repeat_offset|ping_pong|extrapolate
sfx set core.rate.bake=128                           # a 128-sample lookup table (0: none); `curve … get` shows its error
sfx intensity 0.6 ; sfx lod 1
sfx view scene=pbr probe=on bloom_intensity=0.2 fps=60
sfx view scene=point                  # matte floor and wall lit from one point (lit and mesh particles)
sfx view lift=2                       # the effect's origin 2 above the floor for this session (auto: its own)
sfx view floor=marble_rock_03 floor_tile=2 floor_relief=0.15   # an uneven textured floor (PBR and point scenes)
sfx view floor=rescan                 # list the textures folder again (`sfx view` lists the sets under `floor`)
sfx view floor=flat                   # the scenes' own flat floors
sfx view probe_every=1 probe_refresh_on_burst=off    # the probe's cube every frame (default 3, faces in turns); no burst refresh
sfx view light_debug=on                              # the lights as gizmos (the user sees them too)
sfx view shape_debug=on                              # the emitters' shapes and the fields as gizmos
sfx set 'lights[1].count=6' 'lights[1].spread.radius_scale=0.6'   # refused past effect.light_budget
sfx undo ; sfx redo ; sfx revert                     # the user's undo stack: agent edits are steps too
```

Each change replies with `changed`: every value that changed, by path (`view.<key>` for the
view, `null` for parameters a structural change removed), so you can tell the user exactly
what you did. A refused change replies `ok:false` and changes nothing.

`act` sends any `EditorAction` in its JSON form; `schema` lists them all:

```sh
sfx schema
sfx act '{"set_param":{"path":"effect.quick.size","value":1.5}}'
sfx act '"toggle_probe"'
sfx act '"toggle_probe_refresh_on_burst"'          # all six probe faces on a start or a burst, or not
```

`raw` sends one request line as it goes over the wire (the forms are in `schema`), for a
client that builds its own JSON instead of the command's arguments:

```sh
sfx raw '{"cmd":"status"}'
sfx raw '{"cmd":"set","values":[["effect.quick.size",1.5]]}'
```

### Shapes, fields, trails (SE2)

Every emitter's shape and fields are parameters like the rest (`sfx params --filter shape`,
`--filter fields`); a kind is a structural choice that starts from its defaults:

```sh
sfx set core.shape=box                                # point|sphere|cone|box|disc|line|mesh
sfx set core.shape.half_extents.x=2 core.shape.surface=on core.shape.aim=outward
sfx set core.shape=sphere ; sfx set core.shape.inner_radius=1.5 core.shape.sampling=linear
sfx set core.shape=cone ; sfx set core.shape.inner_angle=0.2 core.shape.max_distance=2
sfx set core.shape=disc ; sfx set core.shape.inner_radius=0.9   # a ring (inner = radius: a circle)
sfx set core.per_distance=6                           # particles per unit the emitter travels (trails)
sfx set core.size.kind=curve ; sfx set core.size.input=speed core.speed_range.max=20   # size by speed
sfx set core.fields=3 'core.fields[2].kind=noise'     # gravity|drag|air|radial|vortex|noise|jitter|plane|kill|dust|orbit
sfx set 'core.fields[2].strength=3' 'core.fields[2].frequency=0.5'
sfx set 'core.fields[2].kind=vortex' 'core.fields[2].pull=2'    # swirl around .axis, pull toward it
sfx set 'core.fields[2].kind=orbit' 'core.fields[2].radius=0.8' 'core.fields[2].speed=4' 'core.fields[2].pull=6'
                                                      # circle .axis at .radius, .speed rad/s (exact at any frame rate)
sfx set 'core.fields[2].band=on' 'core.fields[2].band.high=0.2'   # and stay between .band.low and .band.high
sfx set 'core.fields[2].kind=plane' 'core.fields[2].point.y=-1' 'core.fields[2].restitution=0.5'
sfx set 'core.fields[2].kill=on'                      # remove what crosses the plane instead
sfx set 'core.fields[2].kind=radial' 'core.fields[2].bounds=sphere' 'core.fields[2].bounds.radius=3'
                                                      # bounds: where a radial, vortex, orbit or noise field acts
sfx view shape_debug=on motion=line                   # see them; a moving emitter for trails
```

A field's `strength`, `rate` and `pull` (an orbit's `radius` and `speed`) are properties
(`.kind=curve` makes them curves, e.g. turbulence growing with `particle_age`); a radial or vortex field's `falloff` is a curve over the
distance as a share of its radius (`'core.fields[2].falloff.keys[1].value'`). A mesh shape
emits from its file's triangles or from the mesh asset its `mesh` names (edit the RON for those);
a new one is an octahedron. The presets `smoke_trail` (emission by distance, noise, air) and
`vortex` (vortex, noise, a kill region) show them: `sfx open smoke_trail ; sfx view motion=line`.

### Shape and field numbers over time (FX2b)

```sh
sfx set core.animate=1                             # a new animation: the first number at its value
sfx text 'core.animate[0].path' shape.radius       # the number it drives (shape.*, fields[i].*)
sfx curve 'core.animate[0].value' set 0:0.1 2:1    # its value over node_age (seconds)
```

### Events out and effects spawned at them (SE4a, SE4b)

```sh
sfx set sparks.events.death=on                      # report each death (ParticleEventMessage in Bevy)
sfx set sparks.spawn_effects=1 'sparks.spawn_effects[0].on=death'
sfx text 'sparks.spawn_effects[0].effect' smoke_plume   # an effect the editor knows ("" for none)
sfx set 'sparks.spawn_effects[0].every=3' 'sparks.spawn_effects[0].limit=2'
```

The editor shows the rules but spawns nothing itself; an app with the adapter spawns each
request as an effect that removes itself once finished (give it a `duration`).

### Mesh particles (SE4c)

```sh
sfx set rocks.mesh=on rocks.mesh.shape=shard rocks.mesh.orient=velocity   # a 3D mesh per particle
sfx set rocks.mesh.scale.y=3 rocks.mesh.roughness=0.3 rocks.mesh.emissive=2
sfx set rocks.mesh.opaque=off rocks.blend=alpha       # blended instead of solid
sfx set rocks.mesh.scale_jitter=0.45 rocks.mesh.shade_jitter=0.3   # each rock its own proportions and tone
sfx set rocks.mesh.rock=on rocks.mesh.rock.scale=2.5 rocks.mesh.rock.contrast=0.7 rocks.mesh.rock.bumps=0.7
sfx view scene=point                                  # judge them lit from one point
sfx set rocks.mesh.shape=asset
sfx text rocks.mesh.path 'models/rock.glb#Mesh0/Primitive0'   # refused while the emitter has no mesh
```

Turning the mesh on or off, or changing its shape or path, rebuilds the emitter's draws (its
particles start afresh); the other numbers only remake its material. With a mesh the facing,
the look, `lit`, `rounded`, `soft`, `screen_size`, the near fade and the resolution are not
used.

### Self-shadowing smoke (SE15)

```sh
sfx set smoke.lit=0.8 smoke.self_shadow=1                # on: density 1, light from above, 32 cells
sfx set smoke.self_shadow.density=0.6 smoke.self_shadow.light=1   # 1: a point light
sfx set smoke.self_shadow.light.y=0.35                   # the point (or direction) in the effect's space
sfx view ambient=0.05 lamp=0                             # judge it in the dark, lit by the effect's light
```

Turning it on or off rebuilds the emitter's draws; density, light and cells change live. Only
lit quads are shadowed (`lit` above 0, no mesh, sizes in the world).

### A shaded surface instead of a round glow (SH1)

```sh
sfx set puff.shade=1                                     # on: one noise layer (scale 3) in a soft circle
sfx set puff.shade.layers=2 puff.shade.layers[1].scale.x=6 puff.shade.layers[1].scale.y=6
sfx set puff.shade.layers[0].pan.y=0.4 puff.shade.layers[1].pan.y=-0.7   # two noises panned apart
sfx set puff.shade.erosion=1                             # eaten away over the life, glowing edge
sfx set puff.shade.erosion.edge_color.r=4 puff.shade.erosion.edge=0.08
sfx set puff.shade.ramp.kind=1                           # a gradient map over the value (0..1)
sfx set portal.shade.coords=1 portal.shade.layers[0].twist=0.8   # polar, swirled
sfx set portal.shade.layers[0].source=3 portal.shade.steps=4     # stripes, four flat bands
```

`shade` replaces the look (its numbers are kept and ignored); turning it on or off rebuilds the
emitter's draws, every other number remakes its material live. Sources: 0 noise, 1 cells, 2
ridged, 3 stripes, 4 hexagons, 5 gradient, 6 gradient_y, 7 solid; ops: 0 multiply, 1 add, 2 max,
3 min, 4 subtract, 5 screen. A custom channel named `erode` (its x) drives the erosion's
threshold per particle instead of `from`/`to`; `mask.intersect` needs the camera's depth
prepass (`sfx view` has one).

### Two styles of an effect (SH4)

```sh
sfx effects                                  # each effect's style and family
sfx style shader                             # the shown effect's shader version
sfx style particles                          # and back
sfx set effect.style=1                       # this effect is a shader version (0 particles)
sfx text effect.family shield_bubble         # of the family named after its particles version
```

A family is an effect's particles version and its shader version (`effect.style`,
`effect.family`; empty: the effect's own name). Both keep one contract: the same controls
(names, order, ranges, defaults) and both loop or both end at about the same time
(`simple_effects::family::contract`); a game plays the version in its `EffectStyle`. Name a new
shader version `<name>_shader`.

### Shaded surfaces: shields, portals, slashes, pillars (SH2)

```sh
sfx set shield.mesh=1 shield.mesh.shape=9 shield.mesh.orient=2 shield.mesh.opaque=0   # a globe
sfx set shield.shade=1 shield.shade.layers[0].source=4 shield.shade.mask.radial=0
sfx set shield.shade.mask.fresnel=2 shield.shade.mask.fresnel_floor=0.15             # a bright rim
sfx set slash.mesh=1 slash.mesh.shape=6 slash.mesh.orient=3                          # a ring facing the camera
sfx set slash.mesh.surface.sweep=0.35 slash.mesh.surface.inner=0.8                   # an arc
sfx set beam.mesh=1 beam.mesh.shape=7 beam.mesh.surface.taper=1                      # a cone
```

Shapes: 5 disc, 6 ring, 7 tube, 8 dome, 9 globe, 10 torus (after cube, sphere, tetrahedron,
shard, asset); orientations: 0 tumble, 1 velocity, 2 upright, 3 camera. A mesh emitter with a
stack is drawn by the stack, unlit, both sides, as its blend (`opaque` off); the disc's UV is
the point seen from above (polar coordinates are its angle and radius), the others' UV runs
around (u) and across or up (v). Changing a surface's numbers (`mesh.surface.segments`, `rings`,
`inner`, `sweep`, `taper`) rebuilds the draws.

### Displaced meshes: fireballs, orbs, a tornado's waist (SH3)

```sh
sfx set ball.mesh.displace=1                                   # lumps scrolling up (0.15, 3 per unit)
sfx set ball.mesh.displace.amount=0.2 ball.mesh.displace.scale=2 ball.mesh.displace.octaves=3
sfx set ball.mesh.displace.end=2                               # twice as lumpy at the end of the life
sfx set ball.mesh.displace.pan.y=1.4 ball.mesh.displace.seeded=0   # faster; every particle alike
```

The noise is sampled at each vertex's place in the mesh's own frame (after its scale), so a
globe has no seam; give the surface enough `segments` and `rings` for the lumps (a globe of
64 by 32 for a fireball). A vertex moves along its normal by at most `amount` times
`max(1, end)` (times the particle's size); shapes with hard edges (cube, shard, tetrahedron)
open at their edges. It works on lit meshes and shaded ones alike.

### Volumes: fireballs, clouds, nebulae (SH5)

```sh
sfx set ball.mesh.volume=1                                     # a ball of noise you see into (needs a shade stack)
sfx set ball.mesh.volume.density=10 ball.mesh.volume.coverage=0.8   # thicker, fewer gaps
sfx set ball.mesh.volume.scale=3 ball.mesh.volume.octaves=4 ball.mesh.volume.edge=0.6   # finer, ragged edge
sfx set ball.mesh.volume.end=0 ball.mesh.volume.pan.y=1.2      # thins away over the life; billows rise
sfx set ball.mesh.volume.steps=16 ball.mesh.volume.lod=20      # cheaper; fewer steps beyond 20 units
```

Each pixel of the mesh steps through the ball (the largest a globe of the particle's
proportions holds, inside its flat faces) and adds up the density, coloured by the shade
stack's ramp over the density (its layers, erosion and masks are not used); a ramp over the
life (`Curve2`) turns fire into smoke. The march does not stop at opaque scenery inside the
ball: keep a ball clear of the floor. Use a `Globe` (or a `Cube`). The dearest look there is: `steps` per pixel, so
keep the balls few. `kit lint` warns of a volume without a shade stack (`volume_unshaded`)
or on a shape that cannot hold its ball (`volume_mesh`).

### Something moving through the effect (SE4d-a)

```sh
sfx set flames.obstacles=1                               # the emitter reacts (push 1, drag 4, reach 0.3)
sfx set flames.obstacles.drag=6 flames.obstacles.reach=0.4
sfx view body=sweep body_speed=2 body_size=0.4           # a sphere back and forth through it
sfx view body=orbit                                      # circling its axis; drop: an Avian ball
sfx view body=off
```

The body is an `EffectObstacle`; only emitters with `obstacles` on react. View settings are no
undo steps.

### Lightning: a jittered, branching beam (SE20)

```sh
sfx set arc.facing=ribbon arc.strip=beam                 # a beam from the emitter to arc.strip.to
sfx set arc.strip.jitter=1                               # crackle (amplitude 0.3, flicker 20/s, taper 0.25)
sfx set arc.strip.jitter.amplitude=0.5 arc.strip.jitter.flicker=12 arc.strip.jitter.taper=0.15
sfx set arc.strip.jitter.wander=0.3 arc.strip.jitter.wander_scale=3 arc.strip.jitter.wander_speed=1
sfx set arc.strip.jitter.branches.count=3 arc.strip.jitter.branches.length=0.35 arc.strip.jitter.branches.angle=35
sfx set arc.strip.jitter.branches.segments=6 arc.strip.jitter.branches.width=0.5 arc.strip.jitter.branches.brightness=0.5
```

The beam's two ends stay; `flicker=0` holds one shape, `wander` sways it smoothly on top. Two
emitters with the same beam, jitter numbers and `strip.jitter.seed` take the same shape (a core
and a wider glow); another seed is another arc. The
beam takes `strip.segments + 1` of the emitter's `capacity` and each branch its `segments + 1`:
raise the capacity when branches are missing. `Strip` curves (size, colour) run along each
branch from its root. The numbers can be animated (`arc.animate`) or put on a control. Setting
`arc.strip` to another kind takes the jitter away.

### A vector that follows a target point (SE22)

An app gives each effect entity up to four target points (`EffectTargets`); a definition lets
a vector follow one: an emitter's offset, a beam's far end, a field's centre. Each such vector
has a parameter `….follow` beside it, `off` or `target0`..`target3`; the editor shows them
with preview points, which are view settings (not in the file, no undo steps):

```sh
sfx params --filter follow                               # what can follow: offset, strip.to, fields[i].center
sfx set core.strip.to.follow=target0 glow.strip.to.follow=target0   # the beams' far ends follow target 0
sfx set flare_b.offset.follow=target0 'motes.fields[1].center.follow=target1'
sfx view target0=3,1.5,-2                                # the preview point of target 0 (units from the lifted origin's height)
sfx view target0=off                                     # none again: the vectors as written
sfx view                                                 # lists target0..target3 with their values
```

Without a preview point a followed vector is the definition's own, so the effect looks as it
is written. `lightning_arc` and `tractor_beam` follow target 0 with their far ends. The editor edits a control's
value in the definition (`sfx set control.color.r=1`); the values an app gives one entity
(`EffectControls`) have no preview of their own: set the control, look, and `sfx undo`.

### Distortion: heat haze, a shockwave's front, a lens (SE18)

The look `distortion` draws no colour: its particles bend what is drawn behind them. Give an
emitter the look and set its numbers like any look's; the particle's alpha (its colour curve's
fourth number) fades the bending over its life, so fade it in and out:

```sh
sfx emitter add haze                                     # or from another: --template glow
sfx set haze.look=distortion                             # its numbers start at the look's defaults
sfx set haze.look.radial=0 haze.look.noise=1 haze.look.strength=0.04   # heat: only the wobble
sfx set haze.look.scale=2.5 haze.look.speed=2            # finer ripples, drifting faster
sfx set lens.look.radial=1 lens.look.radius=0.86 lens.look.width=0.08  # a thin ring pushing outward
sfx set lens.look.radial=-1 lens.look.radius=0.5 lens.look.width=0.4   # a magnifying blob
sfx params --filter look.                                # each number with its explanation
```

`strength` is in the particle's half sizes: 0.03 to 0.05 is subtle, the default 0.1 plain to
see, above 0.3 a funhouse mirror. Look at it over something with detail (`--scene pbr`, a
textured floor): over a plain background nothing shows, and a still shows far less than the
motion does. It bends everything drawn before it (other particles too), and pulls in whatever
lies at the offset, also something nearer beside the particle. Give the effect a control that
multiplies `<emitter>.look.strength` so its users can turn it down to 0 (`explosion`'s and
`ground_slam`'s and `void_singularity`'s `distortion`, `thruster_flame`'s, `campfire`'s,
`burning`'s, `lava_embers`' and `fire_line`'s `haze`, `cloak_shimmer`'s `bend`,
`teleporter_pad`'s, `kill_zone_wall`'s and the space explosions' `shimmer`):

```sh
sfx control add haze --title "Heat haze" --kind slider --range 0,2 --default 1 \
    --target haze.look.strength
sfx set control.haze=0                                   # off: the effect as without the emitter
```

### Marks: rings, dashed rings, hearts, arrows, warnings (SE23)

The look `shape` draws a mark from a signed distance, no texture: `kind` 0 ring, 1 heart, 2
plus, 3 cross, 4 arrow (up the quad), 5 chevron, 6 exclamation mark, 7 warning triangle. On the
ground give it `facing: Axis` (`+Y`); as an icon over a head, `Camera`.

```sh
sfx set icon.look=shape icon.look.kind=1                 # a heart
sfx set icon.look.outline=0.06 icon.look.glow=0.4        # hollow, with a halo
sfx set rim.look=shape rim.look.size=0.95 rim.look.width=0.03 rim.look.dashes=16 rim.look.duty=0.6
sfx set rim.look.duty=0                                  # dots instead of dashes
sfx params --filter look.                                # each number with its explanation
```

`size` is the mark's reach (a ring's radius) and `width` its line, both shares of the quad's half
side: keep `size + width/2` below 1. The edge is never sharper than a pixel; `soft` blurs it
more. To turn a dashed ring steadily, give the emitter the custom channel `shape` whose x is a
curve over the effect's age (`NodeAge`) with the `Extrapolate` loop after its last key (x in
turns: keys `0:0` and `1:0.02` turn it once in 50 s); a particle's `spin` would turn each
particle from its own birth instead. `area_telegraph`'s rim is one (its `dashes` and `spin`
controls).

### Each particle a physics body (SE4d-c)

```sh
sfx set motes.bodies=1                                   # each mote an Avian body (radius 0.03)
sfx set motes.bodies.radius=0.05 motes.bodies.restitution=0.8 motes.bodies.each_other=0
sfx view body=sweep body_speed=3 body_size=0.5           # the body knocks them one by one
```

Needs the editor's `avian` feature (on by default); the floor is a collider too. Such emitters
stay on the CPU (with or without Avian); one body per particle, so keep them to a few hundred
(`status` shows each emitter's live particles).

### Show the user where an emitter is; the dock's tab (SE2s)

```sh
sfx act '{"hover_emitter":2}'         # emitter 2 in the view: its shape and a cross in magenta,
                                      # a box around its live particles and its name (null: none)
sfx view dock_tab=emitters            # the dock's tab: emitters | effect | view
```

The user sees the same when hovering an emitter's row in the dock's Emitters tab. A hover set
this way stays until the user's pointer moves over or off the rows; it is view state, not an
edit (no undo step).

### Emitters on and off, solo (SE2d)

```sh
sfx emitter smoke off                 # or: sfx set smoke.enabled=off
sfx emitter smoke on
sfx emitter exhaust solo              # only exhaust on; the same again: every emitter on
```

An emitter switched off spawns nothing and draws nothing: its particles are gone **at once**
(they do not die out), so the other emitters show alone right away; its fields have nothing to
move, and the light layers that follow it (`lights[i].spread.emitter`) go dark (they stay in
place, fading with their smoothing). On again, it starts from nothing. The flag is saved
(`enabled: false` in the file; left out when on), so switch everything back on before a
save the user did not ask to change. Each switch or solo is one undo step.

### The emitter list: add, duplicate, rename, remove, move (SE2d, SE2e)

```sh
sfx emitter add sparks                         # a default emitter at the end (a point, 10/s, white)
sfx emitter add sparks --template exhaust      # a copy of this effect's `exhaust`, named sparks
sfx emitter add motes --template dust_motes/motes --at 0   # another effect's emitter, first
sfx emitter duplicate exhaust                  # exhaust_2, right after exhaust
sfx emitter duplicate exhaust sparks           # named
sfx emitter rename exhaust_2 sparks
sfx emitter move sparks 0                      # or: up, down
sfx emitter remove sparks
```

Names are ASCII letters, digits, `_` and `-`, unique, not `effect`, `light`, `lights`,
`quick` or `control`. Everything that names an emitter follows the change: a rename moves the
control targets (`sparks.quick.size`), the selection and the curve editor; a removal takes the
light layers that follow the emitter and the control targets on it (a control left with no
target goes too; the reply's `message` lists them); a move keeps every light layer on its
emitter. The last emitter cannot be removed. A rename, move, add or removal restarts the
running effect (its particles are built anew).

## 5. Watch the user

```sh
sfx watch --source user                 # one line per action the user applies, until you stop it
sfx watch --source file                 # files loaded or edited outside (by you or a text editor)
sfx watch --source all --count 5        # the next five actions of anyone, then it ends
```

The first line acknowledges (`{"ok":true,"watching":"user"}`). Then each applied action is
one line:

```json
{"action":{"set_param":{"path":"core.rate.keys[1].value","value":640.0}},"changed":{"core.rate.keys[1].value":640.0,"dirty":true},"event":"action","frame":812,"source":"user"}
```

(Keys come sorted.) `source` is `user` (the windows, keys, command line), `agent` (the
control server) or `file` (a file of the effects directory loaded or edited outside). Run a
watch in the background and read its output to follow what the user tunes; a dragged slider
sends one action per frame. A text the user is typing (a name, a description) is sent when its
field loses the focus, and before any request of yours that changes or acts on the state: it
comes as a `user` action, its own undo step, and your request waits a frame and is then made
against what was typed (a name refused stays in the field), so your `control set`, `save` or
`export` keeps it. Your `undo` or `redo` leaves the typing alone.

## 6. Run, step, screenshot, save

```sh
sfx pause ; sfx step 10 ; sfx resume ; sfx restart
sfx screenshot /tmp/shot.png             # the next frame (offscreen or windowed, not headless);
                                         # --viewport without the windows, --crop X,Y,W,H
sfx export --dir target/simple_effects_editor   # NAME.ron (data) and NAME.rs (Rust for the effect file)
sfx load target/simple_effects_editor/thruster_flame.ron
sfx quit
```

Read the PNG to see what you changed. `step N` replies once the N frames ran (with the effect's
age). Paths are taken relative to your working directory.

## 7. Effect files: open, save, edit the RON directly

The editor opens a directory of effect files (`--effects-dir DIR`; by default the library's
presets, `crates/bevy_simple_effects/assets/effects/`, when it starts inside the repository,
else `./assets/effects` when there is one, else none). Each effect there is one
`NAME.effect.ron` (RON of an `EffectDef`; the format is in bevy_simple_effects' README).

```sh
sfx list                                 # the directory, its files, their effects, which is shown,
                                         # its unsaved edits (dirty) and a waiting outside edit
sfx open laser_beam                      # an effect by name, or a file: laser_beam.effect.ron
sfx save                                 # the shown effect back to its file
sfx save_as laser_red                    # a new effect laser_red in laser_red.effect.ron, shown
sfx reload                               # the shown effect's file again (replaces edits: an undo step)
sfx keep                                 # drop a waiting outside edit, keep the edits
sfx watch --source file                  # one line per file loaded or edited outside
```

**Editing the RON file directly** is fine for a structural change the commands do not cover (a
light layer, another look, a custom channel); emitters, texts and controls have commands (section
8). Edit `DIR/NAME.effect.ron` with your file tools, then
check `sfx status` or `sfx get …` (a fraction of a second later). Rules:

- With hot reload on (the default), a file you change shows live. If the user has unsaved edits
  of that effect, the editor does not overwrite them: `status` shows `"changed_on_disk":true`
  and the user (or you, with their consent) chooses `sfx reload` (take the file) or `sfx keep`.
  Check `sfx list` for `dirty` before you edit a file the user is editing.
- A file that does not read keeps the running effect as it was; the editor's message (and
  `status`'s `message`) is the error with the file and line (`FILE:LINE:COL: …`), e.g. an
  unknown field or an unknown look. Fix the file and it reloads.
- An emitter's look is `appearance.look` (`soft_glow`, `streak`, `star`, `beam`, `flame`, …,
  `distortion`) with its numbers in `appearance.params` (`{"core": 3.0}`); `sfx params --filter
  look` lists them with their explanations. A look of the app's own needs Rust.
- Keep the file's `name` the same (it is the effect's name; another name is a new effect).

## 8. Build an effect over ctl (SE2e)

Everything below is an action like the windows' (one undo step each, `changed` in the reply,
`agent` in a watch); a refused request changes nothing.

### A new effect, and its texts

```sh
sfx new spark_burst                         # one default emitter `core`; with an effects
                                            # directory also spark_burst.effect.ron (never over a file)
sfx save_as missile_red                     # or a copy of the shown effect, as before
sfx text effect.description                 # read a text
sfx text effect.description "A burst of hot sparks; intensity is the size of the burst."
sfx text effect.provenance "original, made with the editor"
sfx text core.description "The sparks."
sfx text effect.name spark_shower           # renames the shown effect (its file stays its file)
```

After `save_as` of a preset, give the copy its own texts: they are the preset's until you do.

### Named controls (the Simple panel's sliders and colours)

```sh
sfx control add size --title "Size" --unit × --range 0.25,4 --default 1 \
    --target core.quick.size --target glow.quick.size
sfx control add heat --kind color --default 1,0.5,0.2 --target core.quick.color --title "Heat"
sfx control add rate --title "Fire rate" --range 0.2,3 --target core.quick.density \
    --target core.quick.lifetime --map divide --scale 1 --offset 0
sfx control set size --range 0.1,6 --title "Spark size"     # the rest stays
sfx control set size --target core.speed --scale 0.5        # a new target, or one of that path changed
sfx control set size --remove-target glow.quick.size --rename spark_size
sfx control remove heat
sfx quick                                                   # what the effect's controls now do
```

A slider's target is any float parameter (`params`), moved by `multiply` (target × (scale·v +
offset)), `divide` or `set`; a colour control sets modifier colours (`core.quick.color`,
`quick.color`). A control must keep at least one target and its default within its range.
A slider's target may also be a whole-number parameter (a burst's `count`, `trigger.count`,
`trigger.every`, a beam's `branches.count`; not a `capacity`, a list's length, an index or a
light count): the mapped
value is rounded half away from zero (2.5 → 3), so `--map set` sets an exact number. `--whole
true` makes the slider hold whole numbers (it steps by 1 in the window; turned on, its range
and default are rounded; `set control.count=5.6` keeps 6):

```sh
sfx control add count --title "Streaks" --unit streaks --range 0,32 --default 14 --whole true \
    --target 'streaks.bursts[0].count' --map set
```

### Variance: each instance a little different (SE30)

A control may carry a spread: each instance (a game's entity, an editor copy) rolls one of the
effect's `variants` (4 by default, `effect.variants`) from its seed and plays the control that
far off its value, so two hits of one effect differ. A slider varies by `amount` in its own
units to either side, a colour by `hue` (degrees) and `saturation` (a share), turning every
colour the control governs: at its default the effect's own colours (a white core stays
white), off it the picked colour. Keep cues the player must read exactly (a telegraph's radius, a team
colour that encodes a rule) without a spread.

```sh
sfx control set amount --vary 0.25                       # density 1 ± 0.25 per instance
sfx control set color --vary-hue 8 --vary-saturation 0.15
sfx set control.size.vary=0.15 effect.variants=6         # the same as parameters
sfx view copies=6                                         # six copies side by side, seeds seed..seed+5
sfx next_seed                                             # every copy at the next seed: other variants
sfx view variance=off                                     # all copies at the authored centre; on again
sfx status                                                # `seed`, `variance`, copy 0's `variant`
```

`quick` and the control replies list each control's `vary`. The gallery's pictures and `bake`
show the authored centre. A game passes `EffectControls::new().exact()` to turn it off for an
entity, and gives each entity its own seed (`ParticleEffect::with_seed`) to get variety.

### A whole curve, a copy

```sh
sfx curve core.size set 0:0.05:ease_out 0.2:0.3 1:0      # T:V[:INTERP]; a constant becomes a curve
sfx curve core.color set 0:4,2,0.6,1 0.5:2,0.6,0.1,0.8 1:0.4,0.05,0,0
sfx curve core.size --inner 1 set 0:1 1:0                # one inner curve of a curve of curves
sfx curve copy core.size glow.size                       # the whole property, same value type
```

### RON: read an emitter or the effect, edit it, apply it

```sh
sfx get --ron glow > /tmp/glow.json                      # {"ok":true,"ron":"EmitterDef(…)"}
python3 -c 'import json;print(json.load(open("/tmp/glow.json"))["ron"])' > /tmp/glow.ron
# edit /tmp/glow.ron with your file tools, then:
sfx apply /tmp/glow.ron --emitter glow                   # replaced (renamed if its name changed)
sfx apply /tmp/new.ron --emitter halo                    # an emitter named halo added at the end
sfx get --ron > /tmp/effect.json                         # the whole effect
sfx apply /tmp/effect.ron                                # all or none, checked as a file is
cat /tmp/glow.ron | sfx apply - --emitter glow           # from stdin
```

### The camera and screenshots of the effect alone

```sh
sfx camera                                               # {"camera":{"position":…,"look_at":…,"fov":45}}
sfx camera --pos 0,4,9 --look-at 0,0,0 --fov 60          # what you leave out stays; fov in degrees
# world points: the effect's origin is `status`'s `lift` above the floor (y = lift; PBR: lift - 1.2)
sfx screenshot /tmp/shot.png --viewport                  # the frame without the editor's windows
sfx screenshot /tmp/crop.png --viewport --crop 340,160,600,400   # x,y,w,h in pixels of the frame
```

The editor can start there too: `--camera X,Y,Z --look-at X,Y,Z --fov DEG` (what you leave
out stays), placed after everything else the start does; with `--offscreen --frames N
--screenshot FILE` that is a shot from a given angle without a control server.

Pause and step before a series of shots (`sfx pause ; sfx step 60`) so they show the same
moment. The user can still orbit with the mouse from where you put the camera.

### Flipbooks: bake an effect into an atlas (SE2i)

`simple_effects_editor bake EFFECT.effect.ron OUT.png [--frames 16] [--columns N] [--tile 128]
[--duration 1] [--warmup 0] [--fps 60] [--camera 0,0,5] [--look-at 0,0,0] [--fov 45]
[--intensity 1] [--seed 1]` plays the file offscreen at a fixed step (its own app, not the
running editor: `save` first) and writes a deterministic atlas, tiles left to right, top to
bottom, colours un-premultiplied with the brightest channel as alpha. Draw it with the
`sprite` look: `texture` the PNG's asset path, `look.columns`/`look.rows` the layout,
`look.fps` or `look.cycles` the playback (`bake --help`).

`--six-way NEG.png` bakes six-way lightmaps instead (SE2k): `OUT.png` the smoke lit from the
right, top and back (red, green, blue) with its alpha, `NEG.png` from the left, bottom and front.
Draw them with the `six_way` look (`texture` OUT, `texture2` NEG, the flipbook numbers as
`sprite`'s). For simulated smoke the user can export maps from EmberGen; the layout and the
checklist are in `docs/six-way.md`.

### Particles one by one (SE2n)

`sfx particles [EMITTER] [--sort COL] [--desc] [--offset N] [--limit N]` lists the first copy's
particles after the last frame: per emitter its live count and a page of rows (place, velocity,
speed, size, colour after tints, rotation, age, lifetime, life, seed, custom channels), 20 unless
`--limit`, sorted by `index` (oldest first), `age`, `life`, `speed`, `size`, `x`… To follow
particles, `sfx pause`, then `sfx step` and `sfx particles` in turn. The user sees the same in
the Particles window (`N`, or `sfx view particles=on`).

`sfx seek 1.5` shows the effect as it is 1.5 s after its start and pauses: it is played again
from its definition and seed at 1/60 s steps (from snapshots every half second, so seeking is
quick), so the same moment always looks the same; then `sfx particles`, `sfx screenshot` or `sfx
step` from there. The user has the same as the toolbar's seek slider (SE2o).

### Where the editor shows the effect: its preview height (SE31)

The editor stands the effect's origin (its node, every copy, the motion paths) at the effect's
`preview_height` above the scene's floor: 0 for an effect on the ground or a surface, about 1
for a hit at a body's middle, 1.2 for a nozzle or a muzzle, more for something big in the air.
It is data, saved with the effect, and only previews read it (the game places the effect with
its entity's transform; no particle changes). The view setting `lift` overrides it for the
session (not saved, no undo step); the camera moves up and down with the node.

```sh
sfx get effect.preview_height                # the effect's own (0 when on the ground)
sfx set effect.preview_height=1.2            # an edit of the effect: saved, undoable
sfx view lift=0                              # this session: the origin on the floor (e.g. a shot from below)
sfx view lift=auto                           # back to the effect's own
sfx status                                   # `lift`: the height above the floor in use
```

The floors: the wire scene's grid and the point scene's floor are at `y = 0`, the PBR scene's
metal at `y = -1.2`, so the node is at `y = lift` or `y = lift - 1.2`. Preview points
(`target0=…`) are relative to the lifted origin's height, so `target0=4,0,0` is 4 units along
X at the origin's height in every scene.

### Prewarm (SE21)

```sh
sfx set effect.prewarm=6     # the effect starts as if it had already played 6 s (0: starts empty)
sfx restart                  # a prewarm shows at the effect's next start
sfx seek 0 ; sfx screenshot --viewport /tmp/start.png    # its first frame
```

A looping effect that takes seconds to fill (rain, snow, a fountain) gets `effect.prewarm`:
the seconds it has already played when it starts, in steps of 1/60 s, at most 10 s. Setting it
keeps the running particles; `sfx restart` (or `R`) starts the effect anew, prewarmed. Seeks
count from that start: `sfx seek 0` is the prewarmed first frame, `sfx seek 2` two seconds on.
`status`'s `age` is the time since the start, without the prewarm (curves over `node_age` and
bursts' times do count it: a burst at 0 has fired before the first frame). It does nothing in
an effect with a `duration`, reports no events and spawns no effects for the time it skips.

### Child emitters (SE2p)

An emitter can spawn at another emitter's particles: `sfx set smoke.trigger=death` (or `birth`,
`every`), `smoke.trigger.parent=0` (the parent's index), `smoke.trigger.count=3`,
`smoke.trigger.interval=0.1` (for `every`). The child keeps its own shape (around the parent
particle), speed, life and look; `smoke.inherit_velocity` takes a share of the parent particle's
velocity. Put children after their parents in the list (a child of a child sees its parent's
spawns only then). `trigger=none` makes it ordinary again. `smoke.trigger.every=3` spawns at every third event
only (the 1st, 4th, 7th, … since the effect started; each interval passed is an event), exactly
at any density: one splash in three drops.

### What costs what

`status` lists each emitter's cost: `particles` (live, capacity) and `draws` over every copy
(an emitter switched off draws nothing, nor one with no particle at the moment: its draw sleeps,
SFX-283), `overdraw` (how many screens its quads cover from the
camera: 1 is as many pixels shaded as the screen has; a large, dense, additive emitter close to
the camera is the usual reason for a drop from 60 to 35 fps) and `cpu_us` (one update of the
first copy with only that emitter on, in microseconds). To find a culprit: read `status`, switch
the emitter off (`sfx emitter NAME off`) and read `fps.measured` again.

## 9. The agent toolkit: `kit`, scripts and snapshots (AG1..AG7)

`simple_effects_editor kit …` needs no running editor and no address: it reads the library's
catalogue of building blocks and the effect files of a directory (`--effects-dir DIR`, else the
folder the editor would open, else the built-in effects) and answers in compact text that costs
fewer tokens than JSON (SFX-341): `key: value` lines, `key[N]: a,b` for a list of values,
`key[N]{col,…}:` and a row each for a list of records, `key: |` and an indented block for text
with line breaks; a string is quoted only where it could be misread. `--json` gives one JSON
line instead (for `jq` and scripts); `--ron` gives RON. Use it before building: to learn what
exists, what a parameter means, and how the presets use a block. A reply looks like:

```text
effect: smoke_trail
ok: true
stats:
  emitters[2]{below_floor,bounds.max,bounds.min,capacity,…,name,peak_drawn,peak_live}:
    0,[1.5000077 1.4347087 1.2635648],[-2.8184042 -0.4602789 -2.8569279],2048,…,smoke,12,12
    0,[0.0874854 0.11137639 0],[-0.10789782 -0.10019138 -0.68776363],512,…,exhaust,47,47
  live_every_0.1s[60]: 12,24,36,42,…
```

```sh
kit() { target/debug/simple_effects_editor kit "$@"; }
kit caps                                 # every kind of block (look, shape, field, facing, blend,
                                         # …, feature) with its names
kit caps field                           # one kind: each block, where it is set, what it does
kit caps field.orbit                     # one block in full: its parameters with default,
                                         # typical range, unit, choices (or a bare name: orbit)
kit explain capacity                     # a parameter by its key or path (core.shape.radius)
kit examples look.wisp                   # emitters of the presets that use it, as RON to copy
kit examples feature.mesh --limit 0      # all of them (3 by default)
kit find wisp field.radial               # the presets that use every block named
kit effects                              # the directory's effects, first sentence each
```

A block's `set` says where it goes (`EMITTER.fields[I].kind=orbit`: `EMITTER` is the emitter's
name, `I` a list index, `PROP` a property's path). An unknown or misspelt name is refused with
the nearest known ones (exit code 1):

```text
error: no capability `orbt`
ok: false
suggestions[2]: orbit,sort
```

An `examples` RON is an `EmitterDef`: `sfx apply FILE --emitter NAME` adds it to the shown
effect, or take the parts you need into your own.

### Check, lint, stats, diff (AG2, AG3)

```sh
kit check my_effect ../fx/other.effect.ron   # reads and validates: FILE:LINE errors, exit 1
kit lint my_effect                       # findings, each with a fix, and the run's stats
kit lint my_effect --no-controls         # faster: without each control at its ends
kit stats my_effect                      # headless: live particles every 0.1 s, per emitter peak
                                         # and mean, full-pool steps, bounds, when it ends,
                                         # a fingerprint of everything it draws
kit stats my_effect --seconds 3 --intensity 0.4 --seed 7 --move 0,0,4
kit diff my_effect my_effect_v2          # by parameter path, before and after
```

A TARGET is an effect of the directory by its name, its file's name, or a `.ron` path. The
lints (warnings: `nothing_drawn`, `invisible`, `pool_full`, `never_ends`, `late_burst`,
`unknown_look_param`, `dead_control`, `volume_unshaded`, `volume_mesh`; notes: `needs_motion`, `idle_control`,
`loop_empties`, `below_floor`, `hot_colour`, `look_param_range`, `missing_text`) try the
effect at intensities 0, 0.5 and 1 and each control at the ends of its range, and move it at
0,0,4 units/s when an emitter emits by distance. Lint an effect before you show it; a
`dead_control` is almost always a control multiplying a value of 0. Two `stats` with the same
fingerprint draw the same: compare before and after a change you think does nothing.

### Seeing time in one picture: sheets, sweeps, variations (AG4)

```sh
kit render my_effect --sheet /tmp/s.png                 # 4 moments of its life, from the front
kit render my_effect --sheet /tmp/s.png --frames 8 --angles front,side,top
kit render before.ron after.ron --sheet /tmp/cmp.png    # a row each, the same cameras: compare
kit sweep my_effect core.speed 1..6 --steps 5 --sheet /tmp/w.png   # a row per value (a wedge)
kit explore my_effect --n 6 --amount 0.2 --sheet /tmp/x.png --out /tmp/variants
kit explore my_effect --n 6                             # without a GPU: the variations' changes
                                                        # and numbers only
```

A sheet needs a GPU (it renders offscreen, a few seconds). Read the PNG, and the reply's
`sheet.tiles[row][column]`: each tile's `coverage` (share of the tile drawn), `mean` and `peak`
brightness, `clipped` (blown out), `centroid` and `extent`; `sheet.columns` says each column's
moment and angle. One-shots are shown until they end; give `--times 0.05,0.2,0.6` for the
moments you care about. Every row has the same camera (framed on where most particles of all
rows are), so a comparison shows sizes truthfully. `explore --out DIR` writes the effect as it
is (`NAME.effect.ron`) and the variations (`NAME_SEED.effect.ron`), all or none, never over a
file: `kit diff` one against the effect, or open it in the editor (`--load`).

### Composing: recipes, palettes, archetypes, intent verbs (AG5)

```sh
kit recipes                                   # emitters kept as data, cut from the presets
kit recipe embers --as motes --size 1.5 --color 0.3,1,0.5 --ron | sfx apply - --emitter motes
kit palettes                                  # colour ramps and curve shapes over a life
sfx curve core.color preset fire_cooling      # the whole colour curve from a ramp
sfx curve core.size preset pop --scale 0.4    # a size that pops to 0.4 and holds
kit new my_hit --archetype impact --palette arcane --out my_hit.effect.ron
kit rescale my_effect 2 --out big.effect.ron  # lengths, speeds, sizes ×2 (lumens ×4)
kit retime my_effect 1.5 --out slow.effect.ron  # times ×1.5, rates ÷1.5
kit loop my_effect --ron  ;  kit one_shot my_effect 2 --ron
```

Start a new effect from an archetype (impact, loop, trail, aura, projectile, beam, area: its
emitters are recipes, its `color`, `size` and `amount` controls already wired) rather than
from nothing, then open it (`--load FILE`) and tune. A recipe's knobs set its simple panel
(`quick`), so the editor shows them as such. Recipes live in the adapter's `assets/recipes`
(`--recipes-dir` for others; an installed binary carries the shipped ones). A ramp or shape
(`curve … preset`) replaces the whole curve, over the particle's life, linear, clamped.
`rescale` and `retime` follow each number's unit, controls included (a slider in `units`
reads twice the numbers after `rescale 2`, and every target lands where it would have).

### Iterating safely: scripts and snapshots (AG6)

```sh
sfx snapshot save before                  # the effect as it is now (target/…/snapshots)
cat > edits.sfx <<'SFX'
# one undo step, all or none
set core.capacity=200 core.speed_jitter=0.3
curve core.color preset ice
emitter add motes --template dust_motes/motes   # another effect's emitter: any shown effect
SFX
sfx run edits.sfx                         # or: … | sfx run -
sfx snapshot compare before               # the changes by path
sfx snapshot compare before --sheet /tmp/cmp.png --frames 4   # and both side by side
sfx undo                                  # the whole run back
sfx snapshot restore before               # or straight back to the snapshot (undoable)
sfx snapshot list
```

A run's lines are `ctl` command lines (a leading `sfx` is fine); only edits of the shown
effect are allowed (not `select`, `load`, `save`, `undo`, `seek`, view settings or queries:
`request N: not an edit …`), no `apply -` (standard input is the script's: name a file or use
`--text`), and the first refused line refuses the whole run (`request N: …`), nothing changed.
A run that changes something and changes it back leaves your undo history as it was. Snapshot before a
risky change and compare after: it is cheaper than reading the whole RON twice.

## Rules of thumb

- Simple controls first: `quick`, then `set control.…` / `set quick.…`; keys and curves only
  for what the modifiers and the effect's controls cannot do. When you do edit a curve of
  curves, check `curve PATH get`'s `weights` (an inner curve of weight 0 does not show now) and
  edit the inner curve that has the weight, or recolour every key at once (`curve PATH recolor`).
- Read before you write: `params` and `get` give the current values, units and typical
  ranges; stay inside the typical range unless the user asks otherwise.
- Tell the user what you are about to change and report the reply's `changed`.
- Your edits are undo steps the user can undo (`Ctrl+Z`): each request is one step of its own,
  so two `set`s of the same path are two steps, and a `set` of several `PATH=VALUE` pairs is
  one step per pair (all or none is checked first; a vector path such as `quick.color` is one); `revert` returns the effect to its registered
  or loaded definition (or its file as last read). A `load` starts a new undo history.
- Interpolation names: `curve … interp` takes `step|linear|ease_in|ease_out|smooth|ease_by_rise|
  ease_by_fall|hermite|bezier`; in a raw `act` action they are the enum's names (`"Smooth"`,
  `"Hermite"`, see `schema`). `curve … get` lists each key's `tangents` (`auto`/`explicit`),
  acting slopes, weights and handle offsets, and the curve's `before`, `after`, `bake` and
  `table_error` (a curve of curves its `blend`, `outer_before` and `outer_after`). A curve of
  curves loops its outer value by `p.outer_before`/`p.outer_after` = `clamp|repeat|ping_pong`
  (e.g. `sfx set core.size.outer_after=repeat` with outer `node_age`: the size cycles over the
  effect's time between the inner curves). Tangents show only in the parameter list when
  explicit (`p.keys[i].tangents=explicit`).
- Effects: `effects` lists them; the stock editor has `thruster_flame` and the test presets
  `sparks`, `muzzle_flash`, `laser_beam` (intensity = trigger and fire rate), `dust_motes`,
  `smoke_trail` (move the emitter: `view motion=line`) and `vortex` (`sfx select laser_beam`).
- Save (`sfx save`) or export only when the user wants the result kept: a save overwrites the
  effect's file (a shipped preset's previous version goes to `EXPORT_DIR/backups/`), an export
  overwrites `NAME.ron`/`NAME.rs`. `save_as NAME` never overwrites.
- One request per line also works without the command line: `{"cmd":"get","paths":["core.rate"]}`
  over a TCP connection to the address (see the README's command table).

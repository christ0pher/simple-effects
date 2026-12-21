# bevy_simple_effects

The Bevy 0.20 adapter of [`simple_effects`](../simple_effects): particle effects as data files
(`*.effect.ron`, loaded and hot-reloaded through Bevy's asset server) or Rust, placed by name or
by file, drawn as camera-facing quads from a storage buffer with named looks (or custom particle
shaders as material extensions), effect lights, and definitions changed live.

```rust
use bevy::prelude::*;
use bevy_simple_effects::{EffectInputs, ParticleEffect, SimpleEffectsPlugin};

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, SimpleEffectsPlugin::default()))
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn((Camera3d::default(), Transform::from_xyz(0.0, 2.0, 8.0)));
            commands.spawn((
                ParticleEffect::named("thruster_flame"),
                EffectInputs::intensity(0.7), // the throttle, 0..1
                Transform::default(),         // the flame streams along this entity's -Z
            ));
        })
        .run();
}
```

New to the library? [The guide](https://christ0pher.github.io/simple-effects/guide/) is the
way in (published once the project's pages are on; its source is the repository's
`docs/guide`); this README is the reference. The examples run with `cargo run -p
bevy_simple_effects --example NAME`: `first_effect` (as the code above, with the flame turned to point up and its intensity driven
by a system), `presets`
(the shipped directory loaded, loops with their own seeds and control values, a one-shot that
despawns itself), `code_effect`, `per_entity`, `gpu_smoke` and `same_seed` (the same seed and
updates give the same particles; no window).

## Install

The crates are not on crates.io yet: take them from a release's tag.

```toml
[dependencies]
bevy_simple_effects = { git = "https://github.com/christ0pher/simple-effects", tag = "v0.3.0" }
```

Each release line supports one Bevy version (a Bevy minor version breaks its API); CI tests the
lowest and the newest Bevy patch release the manifests allow.

| bevy_simple_effects | Bevy |
|---|---|
| 0.3.0 | 0.20 (0.20.1 or later) |
| 0.2.0 | 0.20 (0.20.1 or later) |
| 0.1.0 | 0.20 (0.20.1 or later) |

## Effects as files

```rust
use bevy::prelude::*;
use bevy_simple_effects::{EffectFilesPlugin, ParticleEffect, SimpleEffectsPlugin};

fn main() {
    App::new()
        // A directory of `*.effect.ron` (relative to the working directory) as the asset
        // source `effects://`: before DefaultPlugins (after them it panics).
        .add_plugins(EffectFilesPlugin::new("assets/effects").hot_reload(true))
        .add_plugins((DefaultPlugins, SimpleEffectsPlugin::default()))
        .add_systems(Startup, |mut commands: Commands, server: Res<AssetServer>| {
            commands.spawn(Camera3d::default());
            // By its file (built once loaded, updated when the file changes) …
            commands.spawn(ParticleEffect::from_path(&server, "effects://laser_beam.effect.ron"));
            // … or by name: every loaded file is registered under its effect's name.
            commands.spawn(ParticleEffect::named("thruster_flame"));
        })
        .run();
}
```

- `EffectLoader` reads `*.effect.ron` into an `EffectAsset` with a checked definition: curves,
  the whole definition, unknown fields refused, the looks' names against the app's registered
  looks. An error is a value naming the file and line (`FILE:LINE[:COL]: …`), logged and sent as
  `EffectFileEvent::Failed`; nothing panics. Without `EffectFilesPlugin` the loader still reads
  `*.effect.ron` from the default `assets` source.
- `EffectFilesPlugin { dir, hot_reload, poll, register }` loads every `*.effect.ron` of `dir` at
  start; each loaded file is registered under its effect's name (unless `register` is off) and
  announced as `EffectFileEvent::Loaded`; `EffectFiles` lists the files.
- **Hot reload**: with `hot_reload` the directory is polled every `poll` (250 ms) by the files'
  contents; a changed file is reloaded (`AssetServer::reload`) and the running effects of it take
  the new definition, keeping their particles when their layout is the same. A file that no
  longer reads keeps the running definition and is reported. The `file_watcher` feature turns on
  Bevy's own watcher too (off by default: Cargo would switch it on for every Bevy app of a
  workspace build).
- The built-in effects are files in [`assets/effects/`](assets/effects) (`effects::DIR`),
  embedded in the library and registered by a plain `SimpleEffectsPlugin`; load that directory
  with `EffectFilesPlugin` to edit them live.
- Code-defined effects stay: `app.register_effect(def)` ([`examples/code_effect.rs`](examples/code_effect.rs):
  `cargo run -p bevy_simple_effects --example code_effect`).

### The file format

An effect file is RON of `simple_effects::EffectDef` (`simple_effects::io::to_ron` writes it,
`io::from_ron` reads it; see the core's README for every field). Shortest useful form:

```ron
EffectDef(
    name: "embers",
    description: "Slow embers rising from a point.",
    provenance: "original",
    emitters: [
        EmitterDef(
            name: "embers",
            offset: Vec3(0.0, 0.0, 0.0),
            shape: Cone(half_angle: 0.4, radius: 0.1),
            rate: Const(30.0),
            bursts: [],
            capacity: 128,
            lifetime: Const(2.0),
            lifetime_jitter: 0.3,
            speed: Const(1.5),
            speed_jitter: 0.2,
            inherit_velocity: 0.0,
            size: Curve(input: ParticleAgeNorm, curve: [(t: 0.0, value: 0.08), (t: 1.0, value: 0.02)]),
            color: Curve(input: ParticleAgeNorm, curve: [
                (t: 0.0, value: Vec4(4.0, 1.6, 0.4, 1.0)),
                (t: 1.0, value: Vec4(1.0, 0.1, 0.0, 0.0)),
            ]),
            rotation: (0.0, 0.0),
            spin: (0.0, 0.0),
            fields: [Gravity(Vec3(0.0, 0.8, 0.0))],
            custom: [],
            appearance: Appearance(
                look: "streak",
                params: {"width": 10.0, "head": 2.0},
                facing: Velocity(stretch: 0.1),
                blend: Add,
            ),
        ),
    ],
    lights: [],
    light_budget: 32,
)
```

- `appearance.look` names the look (below); `params` its numbers by name (a number left out is
  the look's default; leave `params` out for all defaults). Files of SE0..SE1c call `look`
  `material`; their names (`default`, `thruster_flame`, `muzzle_flash`, `laser_beam`) are the
  looks' aliases and still read.
- Optional fields: `description`, `provenance`, `duration` (`None`), `prewarm` (`0`: seconds a
  looping effect has already played when it starts, so it starts full), `preview_height` (`0`:
  how high above the floor the editor and the gallery show the origin; the adapter ignores
  it, an entity's transform places the effect), a key's `interp`
  (`Linear`), `blend` (`Add`), `quick` (neutral), `controls` (none), `light_budget`, the light
  layers' `radius` and `smoothing`, a curve's loop modes and table.
- Every other field is required; an unknown one is an error at its line.
- Shapes (SE2): `Point`, `Sphere(radius, surface, inner_radius, sampling)`, `Cone(half_angle,
  radius, inner_angle, min_distance, max_distance, sampling)`, `Box(half_extents, surface,
  aim)`, `Disc(radius, inner_radius, aim)`, `Line(start, end, aim)`, `Mesh(mesh, surface, aim)`;
  `sampling` is `Uniform` (default) or `Linear`, `aim` `Cone(min_angle: 0.0, max_angle: 3.1415927)`
  or `Outward` (default: along `-Z`). Fields left at their defaults can be left out. A mesh
  shape's `mesh` names a mesh asset (`"models/hull.glb#Mesh0/Primitive0"`) the adapter loads
  and emits from (or give an effect entity `EmitterMeshes`); `surface` is its triangles as
  `[(Vec3(…), Vec3(…), Vec3(…)), …]` when there is no mesh.
- An emitter's `per_distance` (particles per unit travelled, a property) and `speed_range: (min,
  max)` (what `Speed` curves read as 0 and 1) are optional, and so is `enabled` (SE2d, default
  `true`, written only as `enabled: false`): an emitter switched off emits and draws nothing, its
  particles are gone at its next update and the light layers that follow it are dark. Emitter
  names are ASCII letters, digits, `_` and `-`.
- Fields (SE2): `Gravity(Vec3)`, `LinearDrag(k)`, `Air(wind, rate)`, `Radial(center, strength,
  radius, falloff, approach, bounds)`, `Vortex(center, axis, strength, pull, radius, falloff,
  bounds)`, `Noise(strength, frequency, scroll, seed, bounds)`, `Jitter(strength, rate)`,
  `Plane(point, normal, restitution, friction, kill)`, `Kill(bounds, inside)`,
  `Orbit(center, axis, radius, speed, pull, band, bounds)` (SE24: particles held circling
  `axis` at `radius`, `speed` radians a second, drawn onto the circle by `exp(−pull·t)`;
  `band: Some((low, high))` holds them between two heights along the axis, without it their
  motion along the axis is their own: a helix; simulated on the GPU too); `strength`,
  `rate`, `pull` (a vortex's), `radius` and `speed` (an orbit's) are properties (`Const(2.0)`
  or curves), `falloff` a curve, `bounds` `Everywhere` (default), `Sphere(center, radius)` or
  `Box(center, half_extents)`.

### Named looks

| Look | What | Numbers (default) | Channel |
|---|---|---|---|
| `soft_glow` | the default round soft sprite, `(1 − smoothstep(0, 1, d))²` | none | — |
| `streak` | a thin line for velocity-stretched quads, brighter at the head, fading to the tail | `width` (8) falloff across, `head` (1) extra brightness at the head, `taper` (1) fade toward the tail | — |
| `star` | a star from a signed distance with a white-hot core and a halo (`muzzle_flash`) | `rays` (6), `sharpness` (4.2), `core` (2.5), `halo` (0.35) | — |
| `beam` | a bolt: a narrow core whitening to the head, a glow, a growing tail (`laser_beam`) | `core_width` (0.2), `white` (0.8), `glow` (0.5), `tail` (1.8) | `beam`: x brightness, y the tail's grown share |
| `flame` | a soft falloff, sharper and whiter while hot, flickering (`thruster_flame`) | `flicker` (0.25), `core` (3), `noise` (0.2), `white` (0.8) | `heat`: x in 0..1 |
| `twinkle` | a soft glow whose brightness pulses per particle (rate and phase from its seed), white-hot at the crest | `rate` (1.5), `spread` (0.5), `depth` (0.7), `sharpness` (3), `peak` (2), `white` (0.6) | — |
| `glow` | a round glow with a choice of falloff (gaussian, inverse square, lorentzian), whitening, a white-hot core and a rim (shell, corona) | `profile` (1), `width` (0.3), `tail` (1.5), `whiten` (0.5), `core` (0), `rim` (0), `rim_power` (3) | — |
| `spikes` | diffraction spikes tapering from a white-hot core, colour-fringed tips, an anamorphic bar | `rays` (4), `length` (1), `thinness` (40), `fringe` (0.12), `core` (2), `core_width` (0.12), `bar` (0) | — |
| `wisp` | a puff torn by value noise into wisps, its own pattern per seed, dissolving over its life with a glowing edge | `scale` (2.5), `warp` (0.35), `speed` (0.4), `texture` (0.6), `dissolve` (0), `edge` (0.08), `edge_glow` (2) | — |
| `sprite` | the emitter's `texture` (an image path, or one an app puts in `EffectTextures`) in the particle's colour, or a flipbook atlas played over the life or at a frame rate, frames blended | `columns` (1), `rows` (1), `frames` (0: all), `fps` (0: over the life), `cycles` (1), `random_start` (0), `blend` (1) | — |
| `six_way` | smoke from two six-way lightmaps (`texture`: lit from right, top, back + alpha; `texture2`: left, bottom, front + glow), lit by the scene's lights from wherever they are; a flipbook as `sprite`'s ([docs/six-way.md](../../docs/six-way.md): bake your own or use EmberGen) | `sprite`'s seven, `emissive` (1) | — |
| `distortion` | no colour: bends what the camera drew behind the particle (heat haze, a shockwave's front, a lens); the particle's alpha fades it, the scene in front hides it; drawn by the distortion pass (below) | `strength` (0.1, in half sizes), `radial` (1; below 0 magnifies), `radius` (0.6), `width` (0.25), `noise` (0), `scale` (3), `speed` (1) | — |
| `shape` | a mark from a signed distance, no texture: `kind` 0 ring (solid, dashed or dotted), 1 heart, 2 plus, 3 cross, 4 arrow, 5 chevron, 6 exclamation mark, 7 warning triangle; the edge antialiased by the screen-space derivative; the particle's colour, its alpha times the mark's coverage (any blend) | `kind` (0), `size` (0.8), `width` (0.15), `dashes` (0: solid), `duty` (0.5; 0 dots), `soft` (0.02), `glow` (0), `outline` (0: filled) | `shape`: x a turn in turns (a curve over `NodeAge`, `Extrapolate` after its last key, turns it steadily) |

`streak` also pulses like `twinkle` (`rate`, `spread`, `depth`, `sharpness`, `peak`; off by
default). Every look can be drawn as a ribbon (`facing: Ribbon { max_link }`: one band through
the particles in the order they were born, or with `strip: Trail(length, spacing)` through the
emitter's own path, attached to it, or `strip: Beam(to, segments)` from the emitter to a point,
which `beam_jitter: Some(BeamJitter(amplitude, flicker, taper, wander, …, branches: (count, length,
angle, …)))` makes crackle and fork like lightning, its ends fixed (SFX-222..SFX-226);
size and colour along the band by the input `Strip`, 0 at the source to 1 at the tail; a texture
across it only, stretched once along it or tiled, `ribbon_uv`; SFX-183..SFX-185), lying in a fixed plane (`facing: Axis { normal,
local }`: shockwave rings, ground decals; `local` turns the plane with the effect), lying across
its velocity (`facing: Perp { viewing_angle_fade }`: each quad's normal its motion, its axis kept
per particle so it never flips; a sphere of outward particles tiles its shell, `viewing_angle_fade`
fades quads turning edge-on), stretched along its velocity (`facing: Velocity { stretch }`; with
`velocity_axis: (world: true)` along the velocity in the world, so a streak seen end-on shortens
to a sliver, `anchor: Tail` from the particle forward, `end_on_fade: Some((cull, fade, scale))`
fading it as it turns end-on), sized in
pixels on the screen (`screen_size: true`: the same at any distance) and fade where it meets the scene (`soft`, with a
camera that has a `DepthPrepass`), fade out near the camera (`near_fade: (start, length)`
in particle sizes of view depth: big smoke flown through dissolves instead of filling the screen,
and a particle faded out draws nothing), and be lit by the scene's lights (`lit`, 0..1: as a matte
sheet seen from both sides; `rounded`, 0..1: as balls, bright on the side facing the light),
be shaded by a stack of patterns instead of their look (`shade: Some((layers: [(source: Noise,
scale: (3, 3), pan: (0, 0.4))], erosion: Some(…), ramp: …))`, SFX-342, SFX-319..SFX-323: drawn by
`ShadeMaterial`, whose shader `looks/shade.wesl` repeats `simple_effects::shade`; the
intersection glow wants a `DepthPrepass`; a mesh emitter with a stack draws its meshes with
`ShadeMeshMaterial`, unlit, both sides, with a fresnel rim from `mask.fresnel`, SFX-326), shadow each other (`self_shadow: Some(SelfShadow(density, light: Direction(v) | Point(p),
cells))`, SFX-209..SFX-211: lit particles deep in the cloud or on its far side from the light
receive less of its direct light; a compute pass per frame gathers the particles' opacity in a
grid of `cells`³ around them and marches it toward the light, for CPU and GPU emitters; without
compute shaders they are unshadowed), and
be drawn at a lower resolution (`resolution: Half` or `Quarter`, SFX-177..SFX-179: for large
smoke and dust bound by the fill rate; a camera with a `DepthPrepass` and `Msaa::Off` draws such
emitters into a target of half or a quarter its size, tested against its depth taken down, and
composites them over the frame before post-processing with an upsample that keeps the scene's
edges, the pixels at the scene's edges drawn again at full size (SFX-212, SFX-213: no blocky
edges along geometry, and thin foreground objects hide the smoke); any other camera draws them
at full size; they come after the camera's other transparent draws, quarter after half, and a
custom fragment shader must read the scene at `particle_frag(in)`, not `in.position`. `smoke_plume` from inside at 1920 x 1080 on an M1 Pro: 89 ms full, 24 ms half, 8 ms a
quarter; `gpu_smoke --resolution half`), and be drawn back to front (`sort: BackToFront`,
SFX-186, SFX-187: for alpha-blended smoke and dust; sorted on the CPU each frame for one camera,
the one marked `ParticleSortCamera` or else the active `Camera3d` of the highest order (mark
the main camera when a render-to-texture camera, a minimap or a portal, has a higher order), its
view in the resource `ParticleSortView`, each draw's `DrawSorted` whether it was; other cameras see the same order; GPU-simulated emitters are
sorted on the device: keys, a bitonic network and a gather into the draw's buffer, SFX-188). An effect's `RenderLayers` carry over to its draws. An emitter with `events: (birth: true, death: true, burst: true)` (any of them) has its
particles' births, deaths and bursts sent as the message `ParticleEventMessage` (the effect's
entity, the emitter's index and name, the event's kind, world place, velocity and seed; SFX-189,
SFX-190): read it with a `MessageReader` after `SimpleEffectsSystems::Update`. Emitters on the
GPU send their bursts only. An emitter's `spawn_effects: [EffectSpawn(on: Death, effect: "puff", every: 1,
limit: 4)]` spawns the named effect where each of its particles dies (or is born, or where a
burst fires), every `every`th event and at most `limit` a frame, as its own entity with
`DespawnWhenFinished` (despawned with its draws and lights once past its `duration` with no
particle left) and `EffectDepth` (a chain of effects spawning effects stops at
`MAX_SPAWN_DEPTH`, 4; SFX-191, SFX-192). Put `DespawnWhenFinished` on your own one-shot
effects too. An emitter with `mesh: Some(ParticleMesh(shape: Shard, orient: Velocity))` draws
each particle as a small 3D mesh (SFX-193..SFX-195): a built-in cube, sphere, tetrahedron or
shard, or `shape: Asset, path: "models/rock.glb#Mesh0/Primitive0"` loaded through the asset
server (drawn once loaded, again when it changes; it needs positions and normals). The draw
copies the mesh once per particle (`mesh_particles::replicate`, as many copies as the quads a
quad draw would have) and draws with `MeshParticleMaterial`: Bevy's PBR lighting in the
particle's colour, with the mesh's roughness, metallic and glow (each particle its own
proportions and tone with `scale_jitter` and `shade_jitter`, and with `rock` a procedural rock
surface: mottled and bumpy, a different pattern on every particle, no image files), opaque (writing depth) or
blended as the emitter's `blend`. The surface shapes (`Disc`, `Ring`, `Tube`, `Dome`, `Globe`,
`Torus`, SFX-324) are built from `simple_effects::surface::build` with UVs
(`mesh_particles::surface_mesh`), and every copied mesh carries `UV_0`. CPU and GPU emitters draw alike; mesh particles cast no
shadows and are not in the depth prepass, and an asset mesh's emitter is never culled. Per emitter, independent of the look, the core can tint each
particle from a cosine `palette` or a `blackbody` temperature and sweep `wave`s of brightness
through it (outward, around, spiral).

Every number is a parameter (`<emitter>.look.<name>`, explained by `simple_effects::doc`, set
by path, exported); `<emitter>.look` picks another built-in look. `soft_glow` is
`ParticleBase` alone; the others share one material (`LookMaterial`, `src/looks/*.wesl`) whose
uniform the definition fills, but `distortion`, which has its own (`DistortionMaterial`, below). A look's channel is the emitter's custom channel of that name
(none: read as zero). A change of a look's numbers, its facing or its blend remakes the draw's
material and keeps the particles; another look rebuilds the effect.

### Distortion

The look `distortion` (SE18, SFX-241..SFX-245) draws no colour: each of its particles bends
what the camera has drawn behind it. `strength` is how far the picture is shifted at most, in
the particle's half sizes (the same at any resolution, smaller with distance as the particle
is); `radial` pushes along the line from the centre in a ring at `radius`, `width` wide (above
0 a pixel shows what lies further out, a shockwave's front; below 0 further in, a lens);
`noise` adds a drifting wobble (`scale`, `speed`) for heat. The particle's alpha fades it over
its life (its colour and blend are not used), `soft` fades it where it meets the scene.

```ron
appearance: Appearance(
    look: "distortion",
    params: { "strength": 0.04, "radial": 0.0, "noise": 1.0 },   // heat haze
    facing: Camera,
),
```

How it is drawn (`compat::distortion`, `src/distortion.wesl`; the arithmetic is
`simple_effects::distortion`'s): the look has a material of its own (`DistortionMaterial`)
whose pipeline writes a 16-bit float offset target and adds. After Bevy's transparent pass (and
the low-resolution layers) those draws are rendered into that target against the camera's own
depth (what stands in front of a particle is not bent by it, with or without a depth prepass,
with or without MSAA), the camera's main texture is copied as Bevy's screen-space transmission
copies it, and one full-screen draw replaces each pixel that has an offset by the copy read
at its place plus the offset (at most a quarter of the view away, never outside the camera's
viewport). Pixels without an offset are not touched, and a camera that sees no distortion
particle does no work at all. It runs before bloom and tone mapping, on HDR and 8-bit targets.

What to know: it bends everything drawn before it, transparent draws in front of the particle
included (they have no depth); a pixel reads the frame at its offset whatever lies there, so
something nearer right beside a particle can be pulled into the bent area (keep `strength`
small near edges that matter); overlapping particles add up; an emitter's `resolution` does
not apply (it is drawn at full size); with a velocity-stretched or ribbon facing the push is
along the camera's axes, not the quad's. `explosion` and `ground_slam` (`shock_lens`, control
`distortion`), `void_singularity` (`lens`, control `distortion`: a negative radial push draws
the picture inward),
`thruster_flame`, `campfire`, `burning`, `lava_embers` and `fire_line` (`haze`, control `haze`),
`cloak_shimmer` (`bend`, control `bend`), `teleporter_pad` and `kill_zone_wall` (`shimmer`,
control `shimmer`), `ship_explosion`, `missile_explosion` and `mine_explosion` (`shock`, control
`shimmer`) use it; each control at 0 turns it off.

## How it works

- `ParticleEffect { name, seed, asset }` (immutable: insert again to change or restart) builds
  an `EffectInstance` of the registered effect (`named`) or of its file (`from_asset`,
  `from_path`) and one draw entity per emitter (`EmitterDraw`, related by
  `EmitterDrawOf`/`EmitterDraws`, despawned with the effect). An effect placed under a name
  nobody registered yet, or of a file not yet loaded, is built when it is. An effect whose
  definition has a `prewarm` is full on its first frame, where it stands and with its inputs
  then (and again after a restart); the compute pass plays a GPU emitter's prewarm, so a big
  one costs the CPU only its births. `rain`, `snow`, `falling_leaves`, `fountain`,
  `water_spray`, `dust_motes`, `sandstorm_dust_devil`, `hail`, `aurora`,
  `wind_gust_debris`, `warp_tunnel`, `cloak_shimmer`, `stunned`, `buff_aura`, `debuff_aura`,
  `torch_candle`, `fireflies`, `steam_vent`, `lava_embers`, `underwater_bubbles`,
  `marker_column`, `grinding_sparks`, `proximity_mine`, `fire_line`, `toxic_cloud`,
  `area_telegraph`, `jump_pad`, `teleporter_pad`, `item_pedestal`, `kill_zone_wall` and
  `orbit_discs` start
  that way (`sfx set effect.prewarm=0`, or `prewarm: 0`
  in a copy of the file, starts them empty).
- `SimpleEffectsSystems::Update` (in `PostUpdate`, after transform propagation) advances every
  instance by the frame's `Time` delta at its `GlobalTransform` with its `EffectInputs` and
  its `EffectTargets`; `SimpleEffectsSystems::Upload` writes the batches into the draws'
  storage buffers.
- Per entity (all required by `ParticleEffect`, so always there): `EffectInputs` (intensity,
  LOD, eight free parameters; read every frame), `EffectControls` (the entity's own values for
  its effect's named controls) and `EffectTargets` (points in the world its effect reaches
  for). See [Per entity: controls and targets](#per-entity-controls-and-targets).
- The draws simulated on the CPU share one storage buffer, written once a frame with only their
  headers and live particles, however many draws there are (`ParticleBuffer` names a draw's
  slot in it); a draw simulated on the GPU or shadowing itself has a buffer of its own. Each
  draw has a mesh of the quads its live particles
  need (`DrawnQuads`: a power of two of at least 64, grown at once, shrunk below a quarter;
  `simple_effects::drawn_quads`) and a material whose binding 90 is the particles (read them
  through `particle_count`, `particle_vec4` and `particle_custom`, which find the draw's place
  in the buffer; the layout is `simple_effects::batch`'s) and 91 the `ParticleParams`. The
  default material is unlit and additive; values above 1 bloom. Fragments that add nothing to
  the image are discarded (`particle_adds`, for custom fragment shaders too).
- Draws out of view are culled (SFX-176): each draw's `Aabb` is its emitter's box
  (`RenderBatch::bounds`: a CPU emitter's quads, a GPU emitter's conservative box from its
  slots' spawn places, speeds and ages, its gravity, wind and largest size), never fitted to the
  mesh (`NoAutoAabb`). An emitter whose box cannot be given (`RenderBatch::unbounded`: sizes in
  pixels; on the GPU a radial, vortex, orbit, noise, jitter, plane or custom field, a negative drag or
  an animated field, or for a while after a live edit of its fields) keeps `NoFrustumCulling`.
  A custom extension shader whose vertex stage moves quads further out than the built-in one
  needs `NoFrustumCulling` on its draws.
- Idle effects cost (almost) nothing (SE32, SFX-283..SFX-287): a draw with nothing to draw (no
  live particle, its emitter switched off) or whose effect is hidden (its `Visibility`, a
  hidden parent, Bevy's `Disabled`) is `Visibility::Hidden`: no draw call, no buffer upload, no
  extracted resolution; an effect whose draws all sleep carries `EffectAsleep` and the drawing
  systems skip it; a dark light (intensity 0: its `EffectLightSettings` off, a finished effect)
  is hidden, so Bevy does not cluster it; a GPU emitter with nothing held runs no compute pass;
  and the core's update of an instance with nothing held and nothing to emit is a short step
  with the same result. Nothing to call: set `EffectInputs::lod` to 0 on far effects (they spawn
  nothing and their particles die out) and they sleep; back above 0 they are drawn again in the
  frame their particles come back. The update keeps running, so they wake by themselves (a
  burst, a control, a re-insert). A game that hides an effect's entity hides its draws and
  lights too (from its own `Visibility` the same frame, from a parent's a frame later). The
  adapter owns the draws' and lights' `Visibility`: set the effect's, not theirs.
- `SimpleEffectsPlugin::headless()` simulates without rendering (tests, tools).

## Effects fired in rapid succession: warm-ups and pools

Muzzle flashes, hits and sparks are fired many times a second. Spawning a `ParticleEffect`
for each costs a whole effect (an instance, an entity, a GPU buffer and a material per
emitter, freed again when it finishes), and the first of its kind waits for Bevy to compile
its pipelines, so it is drawn late. Two components help (SE33, SFX-289..SFX-296):

```rust
// While loading: a pool of 16 warmed-up impacts (an entity of your own).
let impacts = commands.spawn(EffectPool::named("crit_hit", 16)).id();
// The loading screen waits until every warm-up is done.
app.add_systems(Update, start_game.run_if(effects_warm));
// In play: fire one.
commands.trigger(FireEffect::new(impacts, Transform::from_translation(hit)).with_seed(n));
```

- `EffectWarmUp` on any effect entity draws its draws, empty, until every camera that sees
  them (by their render layers) has compiled their pipelines; then it is removed and
  `EffectWarmed` is triggered on the entity. `effects_warm` is a run condition, true while
  no entity has `EffectWarmUp`. It needs a camera that sees the effect: without one it
  waits. In an app without rendering an effect is warm once it is built.
- `EffectPool { effect, size, when_full }` makes `size` members (`PooledIn` the pool, listed
  in `PoolMembers`; despawned with it): idle (`EffectIdle`: not updated, not drawn) and
  warming up, with the pool's `RenderLayers`. `FireEffect { entity: pool, transform, seed,
  inputs, controls, targets, .. }` restarts the first idle member in place, keeping its draws,
  buffers and materials; it gives the particles of an entity spawned with the same
  components that frame. A member that finishes goes back to the pool; inserting
  `EffectIdle` sends one back early (a looping effect needs this). With no member idle,
  `PoolFull::Grow` (the default) adds one, `Oldest` restarts the oldest running one, `Skip`
  does nothing. Members are root entities: fire them where they should stand.
- An effect spawned at a particle event (`EffectSpawn`, SFX-192) is fired from the first pool
  of its name when there is one, so a projectile's impacts reuse their effects too.

## Per entity: controls and targets

A definition is shared by every entity that plays it; what differs per entity goes on the
entity (SE22, SFX-232..SFX-239):

```rust
// Two hits of one definition at once, each with its own surface and dust colour.
commands.spawn((
    ParticleEffect::named("bullet_impact"),
    EffectControls::new().slider("surface", 1.0).color("dust_color", Vec3::new(0.5, 0.3, 0.2)),
    DespawnWhenFinished,
    Transform::from_translation(hit).looking_to(Vec3::Z, normal),
));
commands.spawn((
    ParticleEffect::named("bullet_impact"),
    EffectControls::new().slider("surface", 0.0),
    DespawnWhenFinished,
    Transform::from_translation(other_hit),
));
// An arc from the tower to whatever it strikes: the far end follows the entity.
commands.spawn((
    ParticleEffect::named("lightning_arc"),
    EffectTargets::entity(enemy),
    Transform::from_translation(tower_top),
));
```

[`examples/per_entity.rs`](examples/per_entity.rs) runs both (`cargo run -p bevy_simple_effects
--example per_entity`).

- **`EffectControls`** holds values by control name (`slider(name, x)`, `color(name, linear
  RGB)`, `set`, `remove`); a control without one keeps the definition's value. A slider's value
  is clamped into the control's range. Change the component whenever (`Changed` detection): the
  running effect takes the values before the frame's update and keeps its particles; what is
  evaluated every frame (colours, sizes, rates, fields, lights) follows at once, what a
  particle drew at its birth (its lifetime, its start velocity) stays its own. Only values
  that move an emitter between the CPU and the GPU restart the effect. A name the effect does
  not have, a colour for a slider (or the reverse) or a value that is not finite is logged
  once (a warning) and does nothing.
- **What it costs:** an entity runs the definition with its values baked in. A bake copies
  the definition and walks its whole parameter list once per target of each control that is
  off its default (four times for a colour's): 0.4 to 1 ms for a shipped preset, measured in
  the test profile on the development machine (`explosion` 0.4 ms, `bullet_impact` and
  `heal_levelup` 0.6 ms, `lightning_arc` 1.0 ms). So it is made
  when the values or the definition change, never per frame, and it is shared: every entity
  of one definition with equal values runs the same baked definition (`EffectBakes`; finding
  it again costs well under a microsecond), and the 64 that were used last and nobody runs
  any more are kept, so a one-shot spawned again with the same values bakes nothing. Give an
  effect a handful of variants, not a new value every frame (each new value is a bake, and
  the effect's GPU tables are built again): what changes every frame belongs in
  `EffectInputs` (a curve over the intensity or a parameter) or in `EffectTargets`.
- **`EffectTargets`** holds up to four targets, each `EffectTarget::Point(world point)` or
  `Entity(entity)` (its `GlobalTransform`'s translation each frame; not given once the entity
  is gone): `EffectTargets::point(p)`, `::entity(e)` (target 0), `.with(k, target)`. A
  definition opts in per vector with an emitter's `follow` list (`follow: [Follow(point: BeamEnd,
  target: 0)]` in the file, a `follow` choice beside the vector in the editor): its `Offset` (where it emits,
  where its trail or beam starts), its `BeamEnd`, or a field's centre (`FieldCenter(i)`: a
  radial pull toward the target, a vortex around it). The point is taken into the effect's
  space each frame, so it is reached wherever the entity stands and however it is turned or
  scaled, on the CPU and in the GPU's step (under a shear, a turned child of an unevenly
  scaled parent, the beam and the fields still reach it while a `World` emitter's births are
  placed through the frame's scale, rotation and translation as any offset is, and miss it by
  the shear). Without a target the vector is the definition's, so one file serves both.
  Following needs no bake: each update copies the emitters that follow a given target (as an
  animated emitter is copied) and sets the vector.
- A reloaded effect file, a re-registered definition and a restart keep the entity's values
  and targets. An effect spawned by another's `spawn_effects` takes its spawner entity's
  `EffectControls` and `EffectTargets` components (the values by name, for the controls its
  own definition has; nothing is logged for the others; what the spawner's definition itself
  holds is not handed on): an entity given `EffectControls::new().color("color", red)` plays
  a red firework whose spawned sparks are red when both effects declare a `color` control.
- **Variance** (SE30): when the effect's controls carry a spread (`vary` in the file, as the
  arena packs' one-shots do, SFX-278), each entity plays the variant its `ParticleEffect`'s seed rolls:
  its controls a little off the values it is given (or the definition's), one of the effect's
  `variants` (4 by default), so hits spawned one after another do not look the same. Give
  each entity its own seed for that (`ParticleEffect::named("fire_impact").with_seed(n)`,
  e.g. a counter of your own); without one every entity has seed 0 and plays alike, as its
  particles do. Effects spawned by `spawn_effects` have seeds of their own already. The same
  seed plays the same look, so replays stay exact; `EffectControls::new().exact()` turns the
  variance off for an entity (a fairness cue, a test). Each variant is one more bake (1 to 10
  ms for a varied arena preset, once; shared by every entity of that variant).

## Two styles: particles and shaders

An effect can come in two versions, its particles and a shader-first one (`style: Shader`,
`family: "shield_bubble"` in the second file; SFX-327..SFX-329), and a game picks by a
setting, not in code:

```rust
app.insert_resource(EffectStyle(Style::Shader));        // the app prefers shader versions
commands.spawn(ParticleEffect::named("shield_bubble"));  // plays shield_bubble_shader if registered
commands.spawn(ParticleEffect::named("shield_bubble").with_style(Style::Particles)); // this one not
```

`EffectRegistry::resolve(name, style)` finds the version (the named effect when the family has
none in that style). Both versions keep one contract (the same controls, both looping or both
ending at about the same time: `simple_effects::family::contract`), so the same
`EffectControls` drive either. An effect keeps the style it was first built with
(`PlayedStyle`): changing `EffectStyle` affects effects placed afterwards.

## Moving obstacles

Put `EffectObstacle::sphere(r)` or `EffectObstacle::capsule(half_length, r)` (along the
entity's local Y) on anything that moves through effects: a hand, a ship, a physics body.
Emitters that opt in (`obstacles: Some(ObstacleResponse(push, drag, reach))` in their file,
`EmitterDef::obstacles` in code) push their particles out of its way and drag them along in its
wake, so flames part around it and close behind it (SFX-214..SFX-216); others pass through. Its
velocity is how far it moved over the frame, or with the `avian` feature its Avian
`LinearVelocity`. Each effect gets the eight obstacles nearest its origin within
`OBSTACLE_REACH` (4 units) plus its emitters' reach. CPU and GPU emitters alike; the core's
`EffectInstance::set_obstacles` takes them directly without Bevy. `campfire` reacts.

```toml
bevy_simple_effects = { git = "https://github.com/christ0pher/simple-effects", tag = "v0.3.0", features = ["avian"] }
```

The `avian` feature (off by default; the editor turns it on, so in this workspace's own builds
it is always on) builds `avian3d` 0.8 (re-exported as `bevy_simple_effects::avian3d`) with its
`3d` and `parry-f32` features only.

## Particles as physics bodies

With the `avian` feature and Avian's `PhysicsPlugins` in the app, each particle of an emitter
with `bodies: Some(ParticleBodies(radius, restitution, friction, each_other))` is an Avian
dynamic sphere of its own (SFX-218..SFX-220): it bounces off the world's colliders (a ball, a
floor) and, with `each_other`, off the other particles, one by one rather than as the group
obstacles move. The effect still emits, ages and colours its particles, and its fields push them
(their gravity: the bodies have `GravityScale(0)`); planes and obstacles leave them to the
physics. The bodies are `ParticleBody` entities (`ParticleBodyOf(effect)`, despawned with it) in
`bodies::PARTICLE_LAYER`. One body per particle costs physics time: meant for a few hundred.
Such emitters stay on the CPU, also without Avian; without Avian's physics their particles move
as without bodies. The bodies move at Avian's fixed rate (64 Hz by default) and are drawn where
it put them last, not interpolated; each body is woken every frame (its velocity is set), so
they never sleep.

## Simulation on the GPU

An emitter with `simulation: Gpu` (in its file, or `EmitterDef::simulation(Simulation::Gpu)`)
is simulated by a compute pass: the CPU only decides what is born, the GPU moves, ages and
packs the particles into the same buffer the looks read. Use it for dense emitters (thousands
of particles and up): one update costs the CPU 40 to 170 ns a particle, the GPU nothing a
frame budget notices below a million.

```rust
EmitterDef::new("dust")
    .simulation(Simulation::Gpu)
    .rate(20_000.0)
    .capacity(120_000)
    .lifetime(5.0, 0.2)
    .field(Field::noise(1.0, 0.5))
```

- It needs nothing else: `SimpleEffectsPlugin::default()` gives every instance a GPU backend
  when the device has compute shaders (`EffectsGpu`; `SimpleEffectsPlugin::
  without_gpu_simulation()` or `gpu_simulation: false` switches it off). A headless app, and an
  emitter that cannot run on the GPU, simulate on the CPU with the same result.
- What keeps an emitter on the CPU (`simple_effects::gpu::unsupported`): a ribbon facing, a
  glow wave, a palette or blackbody tint, a custom field, a dust field, more than 8 fields, a light layer or
  a child emitter that follows its particles, a property that reads both the particle's age
  and its speed. Everything else works: every shape, rate, burst and distance emission, all
  the other fields, both spaces, the other facings, custom channels and every look.
- The draw of a GPU emitter has a `GpuDraw` component; its `EmitterDraw::live` is the core's
  count. `GpuSimulationReady` says the compute pipeline is compiled (frames made before that
  are run as one when it is).
- Large soft particles are bound by the GPU's fill rate, whichever side simulates them: see
  the numbers in [docs/STATUS.md](../../docs/STATUS.md#se7-review-and-numbers).
- Try it: `cargo run --release -p bevy_simple_effects --example gpu_smoke -- --particles
  400000 --size 0.05` (`--cpu` for the same on the CPU, `--window` for a window), and the
  shipped `smoke_plume.effect.ron`.

## Custom particle shaders

A look of your own needs Rust and WESL. Write a `MaterialExtension` with bindings in `0..=89`
and a fragment shader that imports `bevy_simple_effects::particle` (`ParticleVertexOutput`,
`particle_vec4`, `particle_custom`, `particle_seed`, `particle_hash01`, `particle_output`).
Return `false` from `enable_prepass` and `enable_shadows`. Register it by name and point an
emitter's look at it (in Rust or in a file):

```rust,ignore
app.register_particle_material("my_look", MyExtension::default());
// or, reading the emitter's numbers (`appearance.params`) into the extension:
app.register_particle_material_with("my_look", |e: &EmitterDef| MyExtension {
    glow: e.appearance.params.get("glow").copied().unwrap_or(1.0),
});
// EmitterDef::new("e").appearance("my_look", Facing::Camera)
```

Files are checked against the registered looks, so register yours before loading files that
use it. `simple_effects::batch::wesl_module` writes a typed struct and loader for an emitter's
custom channels; the built-in looks (`src/looks/*.wesl`) are worked examples.
`bevy_simple_effects::sdf` (`src/sdf.wesl`) has 2D signed distances for drawing a shape on a
quad: `sdf_circle`, `sdf_capsule`, `sdf_star` (after Inigo Quilez, MIT: see `THIRD_PARTY.md`),
`sdf_fill` and `sdf_glow`.

## Built-in effects

| Effect | What | Look |
|---|---|---|
| `thruster_flame` | a ship's engine flame (intensity = throttle), its hot exhaust bending the picture behind the plume | `flame`; a `distortion` heat haze; a spot at the nozzle and four lights following the plume |
| `sparks` | a burst every 1.5 s plus a spray (intensity), falling with drag | `soft_glow`, velocity-stretched HDR streaks cooling white → orange → red; five per-particle lights |
| `muzzle_flash` | a flash every 0.5 s with embers along `-Z` | `star` flare; `soft_glow` embers; a light pulse |
| `laser_beam` | bolts at a fire rate (intensity: 0 holds fire, 1 = 6 shots/s) along `-Z` | `beam` bolts with an HDR core, a glow and a growing tail; a `soft_glow` muzzle flare; a light on each bolt |
| `dust_motes` | faint motes drifting in a ball (intensity thickens it) | alpha-blended `soft_glow` sprites |
| `smoke_trail` | exhaust glow and grey smoke left along a moving emitter's path (intensity = throttle): emission by distance, curl-noise turbulence growing with age, air drag toward a slow upward wind; its puffs shaded with panned noise that frays into wisps as they fade (EP24) | alpha-blended smoke drawn by a shade stack (EP24); additive `soft_glow` exhaust |
| `vortex` | streaks born on a ring spiralling into a glowing core around `-Z`: a vortex field, drag, a little noise, a kill region at the core (intensity thickens it) | velocity-stretched `streak`s; a `soft_glow` core; a light |

Each declares named controls (SE1c, `EffectDef::controls`), the simple way to change it:
`thruster_flame` colour, plume length and heat haze (0: none); `sparks` amount and cooling speed; `muzzle_flash`
size and colour; `laser_beam` colour, length, width and fire rate; `dust_motes` density and
drift; `smoke_trail` density, turbulence, rise, trail length and smoke colour; `vortex` swirl,
pull, density and colour. Set them as parameters (`control.length`), or the effect-wide and per-emitter
modifiers (`effect.quick.color`, `core.quick.brightness`); a running effect takes them like any
edit, its lights following the colour.

The test presets are original effects (each file's `provenance` names what inspired it; no
external data). `effects::NAMES` lists them all, `effects::BUILTINS` with their files.

[`assets/effects/`](assets/effects) holds more presets that are not built in: load the directory
with `EffectFilesPlugin` (or copy a file into your own). [The site](https://christ0pher.github.io/simple-effects/) (published once
the project's pages are on) has a page for each preset: a picture, its controls with their
ranges and defaults, the code that spawns it and its cost. Among them the combat pack (EP1):

| Effect | What | Controls |
|---|---|---|
| `explosion` | a ground explosion, one shot of 4 s (intensity = the blast's energy): a flash, a `wisp` fireball, lit smoke, charred mesh debris, `streak` sparks, a flat shockwave ring (`facing: Axis`) with a skirt of dust, a `distortion` lens along the blast's front; two light layers | size, fire colour, smoke, debris, sparks, shockwave, light, distortion (0: none) |
| `bullet_impact` | a bullet hitting a surface, one shot of 1.5 s, the effect's `+Y` the surface's normal: metal (a flash, bouncing sparks, a wisp of smoke) or dirt (a dust puff and mesh chips) | surface (metal to dirt), size, amount, dust colour |

Give one-shot effects `DespawnWhenFinished`. For hits on several surfaces give each entity its
own values: `EffectControls::new().slider("surface", 1.0)` beside the `ParticleEffect` (see
[Per entity: controls and targets](#per-entity-controls-and-targets); equal values share one
baked definition, so a copy of `bullet_impact` per surface need not be registered).

And the weather pack (EP2), looping effects over an area with the effect's `+Y` up, its origin
on the ground and the wind along its `+X` (turn the entity to turn the wind):

| Effect | What | Controls |
|---|---|---|
| `rain` | rain over 8 by 8 units (intensity = drizzle to downpour): velocity-stretched `streak`s that lean with the wind, a wider sheet of them simulated on the GPU, splashes and flat rings (`facing: Axis`) as child emitters where the near drops die on the ground's kill plane | amount, wind, drop length, splashes, ground |
| `snow` | snow over 12 by 12 units (intensity = flurries to heavy snow), simulated on the GPU: small flakes and a few large soft ones sinking with the air, swayed by curl noise, settling on the ground plane and fading there | amount, wind, flake size, ground |
| `falling_leaves` | leaves from a canopy (intensity = a leaf now and then to a gust): flat mesh particles that tumble or glide down, swayed by curl noise and carried by the wind; each leaves a leaf lying on the ground (a child emitter) that shrivels away after a few seconds | amount, wind, leaf colour, leaf size, ground |

The `ground` control is the ground's height below (or above) the effect's origin, for an effect
that rides on the camera or the player.

And the feedback pack (EP3), small effects that tell the player something happened, each with
its `+Y` up:

| Effect | What | Controls |
|---|---|---|
| `pickup_sparkle` | an item or a coin collected, one shot of about a second, its origin at the item: a four-pointed glint (`spikes`), a ring of light facing the camera, star glints bursting out and rising, twinkling sparks; with the `idle` control at 1 an endless shimmer of glints around an item waiting instead | colour, size, amount, idle |
| `heal_levelup` | a heal or a level-up, one shot of about 3.5 s, its origin on the ground under the character and its particles in the effect's own frame (it stays on a character that walks): a pillar of light (a beam ribbon) with streaks rushing up, two ribbons winding up as a double helix and motes spiralling with them (a vortex field), rings and a glow on the ground (`facing: Axis`), a light | colour (green heal, gold level-up), height, amount |
| `marker_ping` | a ground marker that loops, its origin on the ground: rings pulsing outward along the ground from a glowing spot (`facing: Axis`), a thin steady circle at their radius, a soft beacon column (a beam ribbon) with sparks climbing it | colour, radius, pulse rate, beacon |
| `dust_puff` | a puff of dust for footsteps, landings and slides, one shot of under a second, its origin on the ground (intensity = how hard the foot came down): a low ring of soft dust thrown outward and stopped by drag, a billow in the middle, hopping grit; alpha-blended and lit, the puffs shaded into grains whose thin parts erode away (EP24) | size, amount, dust colour |

`pickup_sparkle`, `heal_levelup` and `dust_puff` are one-shots: give them `DespawnWhenFinished`.
For the idle shimmer give the entity `EffectControls::new().slider("idle", 1.0)` (it never
finishes: despawn it with the item), and each `heal_levelup` its colour
(`EffectControls::new().color("color", gold)`): no copies to register.

And the magic pack (EP4), spells in a violet that the `color` control changes (fire, frost,
poison), additive and each with a light:

| Effect | What | Controls |
|---|---|---|
| `magic_projectile` | a bolt in flight that loops, its origin the orb, travelling along its `+Z` (the app moves the entity; intensity = the orb's power, 0 puts it out): a white-hot core, a halo and a star glint that ride on the entity, two ribbons through its path (`strip: Trail`), twinkling motes shed per unit travelled | colour, size, trail length, sparkles |
| `magic_impact` | the bolt bursting at the hit, one shot of about a second, its `+Z` the direction the bolt flew: a flash and a glint, a ring of light facing the camera, streaks splashing back along `-Z`, twinkling motes, torn wisps of haze (`wisp`), a flash of light | colour, size, amount |
| `spell_charge` | magic gathering into a point (a hand) that loops, its origin that point and its particles in the effect's own frame (intensity = the charge, 0 begun to 1 ready): motes and streaks drawn in ever faster on a spiral (a radial field that sets their velocity, a vortex, a kill region at the core), rings closing in, a core, glint and halo that grow and brighten | colour, radius, amount |
| `shield_bubble` | a shield around a character that loops, a sphere of 1.2 units around its origin with its particles in the effect's own frame (intensity = the shield's strength): twinkling points and a film of faint glows held on the sphere by a radial field and carried around `+Y` by a vortex, bands of brightness sweeping through them (a glow wave), a brighter rim from their density along the outline, ripples flashing on the surface (`facing: Perp`) | colour, radius, flow, ripples |

`magic_impact` is a one-shot: give it `DespawnWhenFinished`. When a bolt hits, spawn
`magic_impact` with the bolt's transform, stop the bolt, set its intensity to 0 and despawn it
about a second later, so its trail and motes die away. `spell_charge` and `shield_bubble` take
their progress from `EffectInputs::intensity`; their colours and radii are controls, set per
entity with `EffectControls` (a fire, a frost and a poison bolt of the one `magic_projectile`).

And the water pack (EP5), pale water that is alpha-blended and takes most of its brightness
from the scene's lights (`lit` 0.6: much dimmer in a dark scene), with only its glints and its
rings on the surface additive:

| Effect | What | Controls |
|---|---|---|
| `fountain` | a fountain's jet that loops, its origin on the basin's water under the nozzle, `+Y` up (intensity = how far it is turned up, a low jet of 0.6 units to the full one of about 2.2): a white core, thin streaks and soft drops stretched along their motion that slow at the top and rain back, heavy drops that throw up bouncing splashes and start flat rings where they land (child emitters at their death on a kill plane), a sorted, lit mist around the upper half | height (the jet's speed), spread, amount, mist, the basin's level |
| `water_spray` | a hose or a broken pipe that loops, its origin the nozzle, spraying along `+Z` over a ground 1 unit below (intensity = how far the valve is open): white water at the nozzle, a cone of streaks and soft drops that frays and arcs down, heavy drops that throw up splashes, a haze of spatter and faint rings on the ground, mist drifting along | pressure (speed and reach), spread, tilt (the jet's angle; the ground stays level), amount, mist, the ground's level |
| `splash` | something hitting water or a puddle, one shot of under 1.5 s (at `size` 1), its origin on the surface, `+Y` up (intensity = the impact, a small drop to a big one: speeds and sizes): white water, a crown of drops with finer streaks between, heavier drops straight up from the middle, three rings running out, small rings where the crown's drops fall back, a little mist | size, amount |

`splash` is a one-shot: give it `DespawnWhenFinished`. `fountain` and `water_spray` stand
upright (their gravity is the world's, their water surface and ground the effect's XZ plane):
turn `water_spray` about `Y` to aim it and raise the jet with its `tilt` control rather than by
tilting the entity. An emitter's `spawn_effects` plays `splash` at intensity 1 with the `EffectControls` of the
entity that spawns it (by name): a `size` value on that entity reaches the splashes when its
own effect has a `size` control too (and then scales both); otherwise register a copy of
`splash` with a smaller `size` for raindrops.

And the electric pack (EP8), looping effects made of jittered, branching beams
(`beam_jitter`, SFX-222..SFX-226), additive and unlit, each with lights that flicker or travel
with it:

| Effect | What | Controls |
|---|---|---|
| `lightning_arc` | an electric arc between two points, its origin one end and the other 4 units along its `+Z` (intensity = the arc's power, a faint thread to the full arc with its branches): a white-hot core band and a wider blue glow band (two beam emitters with the same jitter numbers and seed, so they take the same shape) that crackle 16 times a second and sway, branches forking toward the far end, a flickering flare and sparks at both ends, a light on each flare | colour, length, crackle (the zigzag's size), branches (their number), flicker (its rate) |
| `tesla_coil` | a coil's discharge from one point, its origin the top electrode and `+Y` the way the crown points (intensity = the coil's power, five short dim arcs to twelve long ones): three fans of arcs (steep, slanted, nearly level), each arc a branch of an unseen beam through the origin, so its direction and length are chosen anew from the seed at every flicker; a flickering ball, sparks, a light | colour, reach (the arcs' scale), spread (their angles), arcs (their number) |
| `energy_tether` | a calm link between two points, its origin one end and the other 5 units along its `+Z` (intensity = the link's strength): two strands wandering smoothly around the straight line (wander, hardly any crackle), pulses of light travelling that line from the origin to the far end in the effect's own frame, a soft glow, motes, a glow at each end, lights riding on the pulses | colour, length, wander, pulse rate |

`lightning_arc` reaches for its instance's target 0: give the entity
`EffectTargets::entity(struck)` (or `::point(p)`) and its bands, its far flare, sparks and
light run from the entity's origin to the target, wherever the entity is turned and however
the target moves (its `follow` flags; without a target the far end is 4 units along `+Z`,
moved by `length`). `energy_tether` has no such flags yet (its pulses and motes travel a line
of the definition): its far end (`strip.to`) is a point in the effect's space, so the entity's
transform places and turns it: point the entity's `+Z` from one end at the other (for instance
`Transform::looking_to(-direction, up)`, since `looking_to` aims `-Z`) and set the `length`
control to the distance (`EffectControls::new().slider("length", d)` when it changes now and
then), or scale the entity along its `Z` by the distance over the length to stretch a running
tether to a moving target (the wander lies across the line and keeps its size). Size `tesla_coil` with its `reach` control,
not the entity's scale: its unseen beams are left out by the ribbons' `max_link`, a length in
world units. A control cannot target an integer, so the number of branches is set by an
animation over the intensity (`animate: [Animate(path: "strip.jitter.branches.count", …)]`)
whose top key the `branches` and `arcs` controls move.

And the weather and sky pack (EP14, SFX-246): `+Y` up and the origin on the ground in all
five; four loop and start full (a prewarm), `lightning_strike` is one shot; everything but
the strike and the aurora is alpha-blended and lit by the scene's lights:

| Effect | What | Controls |
|---|---|---|
| `sandstorm_dust_devil` | a dust devil about six units tall that wanders within half a unit of its origin (intensity = its strength, a faint whirl to a dense column): lit, self-shadowed dust wound into a funnel by a vortex whose pull eases off with a puff's age, so the funnel widens upward; paler strands drawn along their motion that show the spin; grit whipped round the foot and bouncing; a skirt of dust torn off the ground; a few mesh scraps. Dust, strands, grit and skirt are simulated on the GPU | amount, height, width, grit, dust colour |
| `hail` | hail over 8 by 8 units, a fainter GPU sheet over 22 by 22 (intensity = a light shower to a hailstorm): pale streaks falling at 15 units a second and leaning with the wind; where a near one lands (its death on a kill plane) a ball of ice (a sphere mesh) jumps up, bounces two or three times, rolls out, lies and melts away, with a crown of ice chips and a puff of frost | amount, wind, stone size, bounce (the ground's restitution), ground |
| `lightning_strike` | a strike that is over in under three seconds, its origin the strike point on the ground (intensity = the strike's size: the bands' width, the branches' number, the flash): a dim leader runs down in a tenth of a second, then a white-hot core band in a blue-violet glow band (two beams with the same jitter and seed, so one shape; every instance its own) flashes from 14 units up to the origin with its branches, twice more weaker, and glows on; a flash, a four-pointed glare, a flat ring, sparks that bounce, smoke and a cooling patch on the ground; a flash in the sky; two point lights over the strokes' timeline | colour, height and lean (where the bolt comes from), crackle, branches, sparks, light |
| `aurora` | two curtains in the sky, the near one 8 units over the origin and about 30 long along the effect's `Z`, the far one higher and 4 units behind (intensity = its activity): each a faint ribbon through particles that all take one slowly folding path (air and curl noise), which leave thin vertical rays as they pass (child emitters at an interval; velocity-stretched `streak`s, brightest at their lower end), green below and a taller violet fringe above, teal behind; glow waves send bands of brightness along the curtains, the ribbons' colour runs along the band and shifts back and forth over 34 seconds; a soft light of its colour on the ground. Look at it from the effect's `-X` side | brightness, hue, rays (their number), ray length, folds, height |
| `wind_gust_debris` | gusts over a patch 12 units long and 6 wide, the wind along the effect's `+X` (intensity = how much it carries, a breeze to a gale): low sheets of lit dust, thin streaks of sand racing over the ground, grit kicked up and hopping (all three on the GPU) and mesh leaves tumbling and skipping, their rates swelling and ebbing with a gust every 5 seconds | strength (the wind's speed), amount, leaves, dust colour, leaf colour, ground |

Spawn `lightning_strike` where the lightning hits, upright, with `DespawnWhenFinished`; its
bolt comes from 14 units up and 1.6 to the side (the `height` and `lean` controls), and each
entity has its own shape from its seed. The weather loops are local: put them where the
player is (their `ground` controls, where they have one, are for an entity that rides on the
camera). `aurora` is drawn at the size of a stage set; scale its entity for a real sky.

And the sci-fi pack (EP15, SFX-247), made for space: no ground, no gravity, additive and
unlit (but the explosion's mesh debris); `warp_tunnel` and `cloak_shimmer` loop and start
full (a prewarm), `tractor_beam` loops and starts as a beam switched on, `vacuum_explosion`
and `shield_hit` are one shot. All five run on the CPU (the largest, `warp_tunnel`, holds
about 900 streaks):

| Effect | What | Controls |
|---|---|---|
| `warp_tunnel` | a jump to warp seen from the cockpit, its origin the viewer and its `-Z` the way it flies (intensity = the drive, a cruise at 12 units a second to the warp at 96): streaks born on a disc 44 units ahead that fly past parallel to the axis, drawn along their real path (`velocity_axis.world`), about 10 units long at warp; a fainter, wider set for depth; a soft glow and a four-pointed star with a lens bar at the vanishing point; at warp a hoop of light down the tunnel now and then; every emitter `space: Local`, so it rides on the ship; one light ahead | color, speed (and the prewarm with it), length (the stretch), amount, radius (the tunnel's width), glow, rings, light |
| `vacuum_explosion` | an explosion in space, over within 4.5 s (intensity = the blast's energy, 0.55 to 1 times its sizes and speeds): a flash and a glare, a thin ring racing out in the effect's XZ plane at 21 units a second (one `facing: Axis` quad and 150 streaks that ride on its edge), a ball of `wisp` gas that swells and thins, tumbling tetrahedron mesh debris, `streak` sparks and `twinkle` dust; no emitter has a field, so nothing slows or falls; one light flash | size, fire_color, ring_color, debris, sparks, ring (0: none), light |
| `tractor_beam` | a tractor beam from its origin (the projector) to target 0 of its instance, else 6 units along `+Z` (intensity = its power): a wide faint beam ribbon opening toward what it holds and a bright thread in it, rings born at the far end every 0.45 s that lie across the beam (`facing: Perp`) and are drawn into the source by a radial field whose pull is a share of the way left (so they keep their timing on a beam of any length), streaks of matter drawn along, twinkling motes swirling in around the far end, a glow and a light at each end | color, length (without a target), width, pull (how fast everything is drawn in), rings, motes, light |
| `shield_hit` | a hit on a shield's sphere, over within 1.1 s, its origin the hit point and its `+Y` the shield's outward normal there (intensity = how hard the hit is): a flash, a glare and sparks; around the hit the skin lights up, three rings run outward and sink as the sphere curves away so that they stay on it, over a cap of 700 points that flash as each front of a glow wave passes | color, radius (the shield's, 1.2 units; the ripple scales with it), ripples, sparks, light |
| `cloak_shimmer` | a cloaking field around a body 1.5 units tall, its origin the body's middle (intensity = how much of it shows: 0 fully cloaked, only the bending): a dozen unseen `distortion` particles that bend the picture behind the body with a slow wobble; with the intensity, fine points hanging in a shell with bands of brightness climbing through them, thin rings rising from the feet to the head and small glints; every emitter `space: Local`; no light | bend (0: none), color, size, glints, sheen |

`tractor_beam` reaches for its instance's target 0 as `lightning_arc` does: give the entity
`EffectTargets::entity(held)` (or `::point(p)`) and the beam, its rings, stream, motes, far
glow and light run to it. `shield_hit` follows no target: a target can place a point but not
turn the rings' plane, so spawn it at the hit with its `+Y` along the normal (for a sphere:
from its centre to the hit), as a child of the shielded thing, with `DespawnWhenFinished`
and the shield's `radius` in `EffectControls`. Put `warp_tunnel` on the camera or the ship
and ramp `EffectInputs::intensity` from 0 to 1 over a second or two for the jump; put
`cloak_shimmer` on the cloaked body (`size` for another height) and fade the intensity to 0
as it vanishes. The cloak's bending shows only against a background with detail.

And the status effects pack (EP10, SFX-248): effects that sit on a character. The effect's
origin is the character's feet, `+Y` up; the body they are made for is 1.8 units tall and
0.35 in radius, and each has a `height` and a `radius` control (units) that fit it to another
body, per entity:

```rust
// A burning ogre and a poisoned goblin, each the child of its character.
commands.entity(ogre).with_child((
    ParticleEffect::named("burning"),
    EffectControls::new().slider("height", 3.2).slider("radius", 0.9),
));
commands.entity(goblin).with_child((
    ParticleEffect::named("poisoned"),
    EffectControls::new().slider("height", 1.1).slider("radius", 0.25),
));
```

All six loop until they are despawned, run on the CPU without animations and follow no
target. `stunned`, `buff_aura` and `debuff_aura` start full (a prewarm); `burning`,
`poisoned` and `frozen` start as the status sets in (full within 2.5 to 3.5 s). What belongs
to the character lives in the effect's space (`space: Local`) and rides on it however it
walks, runs, turns and jumps; what it sheds is left to the world. Put them on the
character's upright root, not on a bone that tilts: up, the ground and the fall of what
rides are the entity's own (a prone entity's flames run along its body). At a run the
slow-fading shed parts (both mists, the smoke) show only as a wake some units behind; a
move of many units in one frame (a teleport, a respawn) throws that frame's tips and drips
out as long streaks; and despawning ends a status at once, its shed trail with it (there is
no wind-down):

| Effect | What | Rides on the character | Left to the world | Controls |
|---|---|---|---|---|
| `burning` | a body on fire (intensity = how fiercely): flames running up a body-sized box, tips streaming off it, embers, a little dark smoke over the head, a glow in the chest with a steady and a flickering light, a `distortion` heat haze over the head | the flames, the glow, both lights, the haze | the tips (each takes 0.6 of the body's velocity: at most 0.3 units of lag at a walk of 1.5 units a second, 1.21 at a run of 6), the embers and the smoke (they stay where they were shed) | height, radius (and the flames' size), color, amount, embers, smoke, light, haze (0: none) |
| `poisoned` | a poisoned body (intensity = how bad): bubbles (the `glow` look's rim) rising along it, each bursting into four droplets, drips that fall to the ground and leave a ring there, a low `wisp` mist around the feet, a faint glow on the body; no light | the bubbles, their droplets, the glow | the drips (let go at the body's velocity, held back by the air: 0.12 to 0.29 of its speed in units when they land), their rings, the mist | height, radius, color, amount, drips, mist |
| `frozen` | a frozen body (intensity = how deep): frost mist sinking off it, shard mesh crystals that grow on it, cling and break off, twinkling frost, cold `spikes` glints, a faint blue glow; no light | the shards, the frost, the glints, the glow | the mist | height, radius, color, mist, shards, sparkle |
| `stunned` | five five-pointed stars circling evenly in a ring over the head, tilted 14 degrees, one turn in 1.25 s, each shedding sparkles, on a faint halo (intensity is not used); starts full; no light | everything | nothing | height, radius, color, count (3 to 8 stars), speed (the turn rate), sparkles |
| `buff_aura` | a blessing (intensity = its strength): a bright ring on the ground around the feet with three lights circling on it, a pool of light inside it, motes rising straight along the body, a glow on the legs, one light; gold; starts full | everything | nothing | height, radius, color, amount, ring, light |
| `debuff_aura` | a curse, with its own motion (intensity = its strength): a ring of shifting shadow over a dark stain (alpha blended), thin rings of cold light closing in on the feet every 0.8 s, motes winding down the body on a narrowing spiral, a dark haze on the body; violet; starts full; no light | everything | nothing | height, radius, color (the dark parts stay dark), amount, rings, gloom |

Make the effect a child of the character at its feet. The ground is taken to lie at the
effect's origin: in a jump the auras' rings, `poisoned`'s drips and `frozen`'s shards end at
the feet, not on the floor below. The volumes are boxes and cylinders around the body's axis
(a real body's mesh is not sampled). Ten at once cost little: about 2,700 particles, 60 draws
and 20 lights for ten `burning` at full intensity (half a millisecond of CPU a frame in a
debug build), 400 to 2,100 particles and 30 to 60 draws for ten of another, with one light
each for `buff_aura` and none for the rest.

And the ambience pack (EP11, SFX-249): effects that are placed in a level and left running,
often many times over. Each is put on the thing it belongs to, `+Y` up, loops until it is
despawned and starts full (a prewarm), so a room that comes into view is already alight:

```rust
// A candle on a table, a torch on the wall, fireflies over the meadow behind the house.
// Each with its own seed: with the same one they would flicker and flash in step.
commands.spawn((
    ParticleEffect::named("torch_candle").with_seed(1),
    EffectControls::new().slider("size", 0.2),
    Transform::from_xyz(1.0, 0.9, -2.0),
));
commands
    .entity(wall_torch_head)
    .with_child(ParticleEffect::named("torch_candle").with_seed(2));
commands.spawn((
    ParticleEffect::named("fireflies").with_seed(3),
    EffectControls::new().slider("area", 6.0),
    Transform::from_xyz(0.0, 0.0, 12.0),
));
```

| Effect | What | Rides on the entity | Belongs to the place | Controls |
|---|---|---|---|---|
| `torch_candle` | a small steady flame (intensity = how high it burns), a white-hot heart, a faint halo, a rare ember, one warm light that flickers; the origin is the wick; prewarm 1.6 s | the heart, the halo and the light | the flame (it takes all of the torch's velocity and is held back by a drag of 1.2 a second: it starts on the wick and its tip is up to 0.17 units behind at a walk of 1.5 units a second, 0.68 at a run of 6) and the embers (they stay where they were shed) | size (0.2 a candle, 1 a wall torch, 2.5 a brazier: every length, the light's place, range and brightness), color, embers, light |
| `fireflies` | a few slow wandering points over a patch of ground (intensity = how many are out), each flashing four times in its 4.5 to 7.5 s; two of them carry a small light; the origin is the patch's middle on the ground; prewarm 7.5 s | nothing (the ground plane is the entity's) | the flies: born around where the entity is, they stay where they are | area (the patch's half width; their number follows its square), height, amount, color, size, light |
| `steam_vent` | lit steam in pulses (intensity = the pressure: 0 only the hiss): a burst of puffs and a spray of droplets every `interval`, a thin hiss between; alpha blended, lit, sorted; the origin is the vent's mouth, `+Y` the way it blows; prewarm one interval and 1.2 s (it starts in mid-burst); no light; its puffs shaded with streaky noise that frays (EP24) | nothing | all of it: the steam takes the vent's velocity as it leaves and the air holds it (a puff is up to 3.2 units behind at a walk, 13 at a run) | interval (2 to 8 s), size (every length), power (the speed), amount, color, drift_x, drift_z (the wind, along the world's axes) |
| `lava_embers` | embers that flicker and cool as they rise and fine ash over a patch of hot ground (intensity = how hot), a shifting glow on the ground, one light, a low `distortion` heat haze; the embers and the ash on the GPU; the origin is the patch's middle on the ground; prewarm 6.5 s | the ground's glow and the light | the embers, the ash and the haze | area (the patch's half width; the numbers follow its square, the light its size), amount, ash, height, color, light, haze (0: none) |
| `marker_column` | a slim marker that shows a place, the quiet one beside `marker_ping` (no pulse, no ring; intensity is not used): a see-through tube of soft light 3 units tall and 0.25 wide (a beam ribbon), a little brighter at its foot and fading out toward its top, small motes rising in it at 0.3 units a second; the origin is its foot; prewarm 2.75 s; no light | all of it: it rides on what it is attached to and turns and tilts with it | nothing | height (the tube's top, where the motes are born, their number), width (the tube and the motes' spread), color, amount (the motes), brightness (the tube) |
| `underwater_bubbles` | bubbles of many sizes wobbling up from a point or a small patch (intensity = how hard it bubbles), the large ones faster, a fizz of tiny ones at the source, a ring where each reaches the surface; the origin is the source; prewarm 4 s (it follows the depth); no light | nothing (the surface is a plane of the entity's) | all of it: a source that moves leaves a trail of bubbles rising where it was | depth (how far up the surface is; also the lifetime and the prewarm), spread (the source's radius), amount, size, color, rings |

They are made to be many. Twenty at once, at full intensity: `torch_candle` about 800
particles, 80 draws and 20 lights; `fireflies` 400 particles, 20 draws and 40 lights;
`steam_vent` about 2,200 particles in a burst, 60 draws, no light; `lava_embers` 7,200
particles, 80 draws and 20 lights; `underwater_bubbles` 1,600 particles and 60 draws;
`marker_column` 380 particles and 40 draws. The
lights are point lights without shadows and are what costs where many overlap in one room.
`light` at 0 (or `EffectLightSettings`) makes a light dark, but its entity stays and Bevy
still sorts it into its light clusters: to be rid of a light use a copy of the file without
that light layer. `fireflies`' two lights sit on its two oldest flies and stay dark most of
the time in a large or dense patch: they are for small ones. A value of a control is a bake of its own
(SE22), shared by all entities with the same values: give the torches of one kind the same
`size`, not each its own. Give each instance its own seed (`with_seed`): the default is 0
for all, and two torches with one seed that start in the same frame flicker in step, as
two patches of fireflies flash alike. `steam_vent`'s bursts count from each instance's own
start, so vents spawned in the same frame burst together whatever their seeds (a seed moves
what is random, not when a rate or a burst emits: torches spawned together also shed their
embers on the same frames): give vents different `interval`s (a bake each), or spawn them
at different moments where the level allows.

What to know: the flame, the embers and the steam rise along the world's up whatever the
entity's tilt (a torch's flame bends up from a tilted head; a vent turned on its side throws
its steam along its `+Y`, which then rises), while what rides (the flame's heart, the lava's
glow) and every plane (the fireflies' ground, the lava's ground, the bubbles' surface) is the
entity's own and tilts and rises with it: give a diver's bubbles their `depth` per entity. A
move of many units in one frame throws that frame's flame and steam out as a streak (they
take the frame's velocity), and a despawn ends an effect at once, with what it left in the
air. `steam_vent`'s wind blows along the world's axes, not the entity's; with the effect's
`quick.density` below 1 the bubbles' rings are not born (one a bubble: `lod_scale` keeps
them at any level of detail, the density has no such switch).

And the movement and hits pack (EP12, SFX-260): one-shots for a body that dashes, slams, hits,
appears and goes, one preset for every player (each has a `color` control: give each
player's instance its colour through `EffectControls`). Every emitter lives in the effect's
space; spawn each on its own entity with `DespawnWhenFinished`:

```rust
// A dash from `from` to `to` (body middles), in the dashing player's colour.
commands.spawn((
    ParticleEffect::named("dash_blink").with_seed(seed),
    EffectTargets::point(to),
    EffectControls::new().color("color", player_color),
    Transform::from_translation(from),
    DespawnWhenFinished,
));
// The same player respawning at `feet`, a tall one.
commands.spawn((
    ParticleEffect::named("spawn_in").with_seed(seed),
    EffectControls::new().color("color", player_color).slider("height", 2.4),
    Transform::from_translation(feet),
    DespawnWhenFinished,
));
```

| Effect | What | Origin, how it is placed | Lasts | Cost | Controls |
|---|---|---|---|---|---|
| `dash_blink` | a flash and a poof of light where the body leaves, motes of it drifting apart, a streak along the way that fades from the departure toward the arrival, and at the arrival motes gathering in and a burst (a flash, a ring, sparks) with a light (intensity = the dash's power) | the body's middle at the departure; the arrival is target 0 (`EffectTargets`), else `distance` units along `+Z` | 1 s | about 90 particles and two bands, 9 draws, one light | color, distance, amount, light |
| `ground_slam` | a flash, a hot spot on the ground, two shockwave rings flat on the ground, lit dust running out with them, chips of the ground (mesh particles) thrown up to bounce and rest, a light, the front bending the ground under it (`shock_lens`, the `distortion` look) (intensity = the slam's strength) | the point of impact on the ground, `+Y` up | 2 s | about 50 particles, 7 draws, one light | color (the energy; the dust and the chips keep theirs), radius (the shockwave's reach), dust, chips, light, distortion |
| `crit_hit` | small and very readable: a white-hot flash, a four-pointed star that pops, bold streaks thrown out every way, a thin ring, a few glints, a short light; all of it faces the camera and stays within a unit (intensity = how hard the hit was) | the hit point; its turn does not matter | 0.5 s | about 25 particles, 5 draws, one light | color, size (the whole hit, 0.25 to 4), streaks, light |
| `spawn_in` | a ring of light closing in on the feet, a column narrowing where the body will stand, motes gathering in from a box around it, and at 0.8 s the body resolving in a flash with sparkles and a light: show the model from then (intensity = how grand the arrival is) | the character's feet, `+Y` up | 1.6 s | about 90 particles and a band, 5 draws, one light | height, radius (the body), color, amount, light |
| `death_poof` | the body's outline bursting into light, a flash, a puff, streaks, a ring over the ground and the body coming apart into motes that drift out, rise and fade: hide the model as it starts (intensity = how violent the end is); its puff shaded with swirling smoke that burns away (EP24) | the character's feet, `+Y` up | 2.1 s | about 115 particles and a band, 6 draws, one light | height, radius (the body), color, amount, light |

The lights are short point lights without shadows; where many players dash and hit at once,
`light` at 0 on the small ones (`crit_hit`) keeps their count down. A burst's count cannot
follow a control in whole numbers (`amount` is a density, its counts rounded down). Speed
lines along a dash wait for view-space emitters (SE26).

And the disc weapons pack (EP18, SFX-261): small glowing discs fired from a gun, their
bounces, a disc stuck and still spinning in a surface, a split and a mine, one preset for
every player (each has a `color` control for the owner's colour; the disc also an `accent`,
the element's tint on its edge and sparks). The disc flies with its entity (`+Z` its flight,
the disc in the entity's XZ plane): its halo, core, rim and spinning star ride on it, its
sparks, trail and motes are left in the world, so the trail stays where the disc went, round
curves and through bounces:

```rust
// A disc in its owner's colour with a frost accent; move the entity along the flight.
commands.spawn((
    ParticleEffect::named("disc_projectile").with_seed(seed),
    EffectControls::new()
        .color("color", owner_color)
        .color("accent", Vec3::new(0.6, 0.85, 1.0)),
    EffectInputs::intensity(charge),
    Transform::from_translation(muzzle).looking_to(-direction, Vec3::Y),
));
// Where it glances off a wall: +Y the wall's normal, +Z the way it leaves along the wall.
let along = outgoing.reject_from(normal);
commands.spawn((
    ParticleEffect::named("disc_ricochet").with_seed(seed),
    EffectControls::new().color("color", owner_color),
    Transform::from_translation(hit).looking_to(-along, normal),
    DespawnWhenFinished,
));
```

| Effect | What | Origin, how it is placed | Lasts | Cost | Controls |
|---|---|---|---|---|---|
| `disc_projectile` | a white-hot core in a halo that reads at 40 units, a glowing rim and a three-pointed star spinning in the disc's plane, sparks flung off the rim, a bright trail and a wider glow behind it (`Strip::Trail` ribbons in the world), motes shed by the distance flown, a light (intensity = the disc's charge; at 0 the disc is dark) | the disc's centre, `+Z` the flight, the disc in the XZ plane; move the entity; at the hit set the intensity to 0 and despawn it half a second later | loops | about 70 particles at 30 units a second and two bands, 8 draws, one light | color, accent (rim and sparks), size, trail_length, spin, light |
| `disc_ricochet` | a flash, a fan of sparks along the outgoing direction that fall and bounce, a ring flat on the surface, a hot spot, a short light (intensity = how hard the hit) | the bounce on the surface, `+Y` its normal, `+Z` the outgoing direction | 0.5 s | about 25 particles, 4 draws, one light | color, sparks, light |
| `disc_split` | a flash, short streaks fanning out forward, a ring across the flight, glints, a short light; the game spawns the new discs (intensity = the charge) | the split, `+Z` the flight | 0.55 s | about 25 particles, 4 draws, one light | color, count (the number of streaks, a whole slider; SE29), light |
| `grinding_sparks` | a disc (or a grinder, a saw, a wheel) spinning against a surface: sparks thrown along the disc's plane that fall and bounce, hot bits, a flickering glare, the heat in the surface, a little smoke, a flickering light (intensity = how hard it grinds) | the contact, `+Y` the surface's normal, the disc in the YZ plane, sparks thrown toward `+Z` | loops (prewarm 2 s) | about 85 particles at intensity 1, 5 draws, one light | color, spin (more and faster sparks), smoke, light |
| `proximity_mine` | a blinking core over a dim point, a thin warning ring at the mine's reach and a pulse running out to it, a light blinking with the core; it blinks faster, brighter and larger as the intensity goes from 0 (armed, calm) to 1 (about to blow) | the mine on the ground, `+Y` up | loops (prewarm 2 s) | about 10 particles, 4 draws, one light | color, radius (its reach, per entity), light |
| `orbit_discs` (SE24) | discs circling a body as a shield: a halo, a white-hot core, a flat rim and a spinning star each, a smooth short tail along the ring behind each, a light at the ring's centre; held on the ring by an orbit field, exact at any frame rate (intensity = the shield's strength) | the body's feet, `+Y` up; everything rides on the entity | loops (prewarm 1.8 s) | about 125 particles for three discs, 5 draws, one light | color, radius, height, count (whole discs, evenly spaced), spin (turn rate), light |

What to know: the mine's light stands on its blink and is lit in its colour times the blink's
hue, so it shows the colour's square (a deeper shade). The mine keeps every blink and pulse at
any level of detail (they are its countdown), the disc its halo and core (what reads at a
distance). The ricochet's sparks fall toward the surface it hit (its `-Y`), on a wall too. A particle's first, partial step is a
straight move that no field sees, so the ricochet's and the grinder's sparks start just over
their surface and head away from it. `orbit_discs`' discs are a repeating burst of one at one
point of the ring, each living a turn and an eighth and handed over to the next one born
there (additive fades that sum to one disc), so `count` and `spin` change them live; its tails
are glows held on the ring by their own orbit field at half the discs' rate. Cuts left in
walls wait for decals (SE19).

And the elements pack (EP19, SFX-262): the hits and lingering areas of an element, each in its
own shape (fire rises and flickers, frost is sharp and crystalline, shock is jagged, toxic is
round and blobby, void flows inward), each with a `color` control (the element's tint, its
natural colour by default). The impacts' origin is the hit, `+Y` the surface's normal; an
area's is its middle (or, `fire_line`, its start) on the ground, `+Y` up, and its size is a
control, per entity:

```rust
// A frost hit on a wall: +Y out of the wall.
commands.spawn((
    ParticleEffect::named("frost_impact").with_seed(seed),
    Transform::from_translation(hit).looking_to(normal.any_orthonormal_vector(), normal),
    DespawnWhenFinished,
));
// A firewall dragged from `start` to `end`: the strip runs along the entity's +Z.
let along = end - start;
commands.spawn((
    ParticleEffect::named("fire_line").with_seed(seed),
    EffectControls::new().slider("length", along.length()),
    Transform::from_translation(start).looking_to(-along, Vec3::Y),
));
// A poison cloud: fade it out by bringing its intensity to 0 over a second or two, then despawn it.
commands.spawn((
    ParticleEffect::named("toxic_cloud").with_seed(seed),
    EffectControls::new().slider("radius", 3.5),
    EffectInputs::intensity(thickness),
    Transform::from_translation(centre),
));
```

| Effect | What | Origin, how it is placed | Lasts | Cost | Controls |
|---|---|---|---|---|---|
| `fire_impact` | a white-hot flash, flame tongues that leap out and rise, a moment of fire at the hit, embers flying up and flickering, a scorch cooling on the surface, a flickering light (intensity = the hit's strength) | the hit, `+Y` the surface's normal | 1.5 s | about 110 particles at the most, 5 draws, one light | color, amount, light |
| `fire_line` | flames along a strip with tips licking higher, embers, a glowing bed, three lights flickering along it, a heat haze (`haze`, the `distortion` look) (intensity = the fire's strength; fade it out before despawning) | one end of the strip on the ground, the fire along `+Z` | loops (prewarm 2 s) | about 120 particles at a length of 4, 5 draws, three lights | color, length (units, per entity), light, haze |
| `frost_impact` | a cold flash, sharp shard mesh particles pointing along their flight that skitter on the surface, a frost puff, a thin ring and a six-pointed frost crystal on the surface, glints, a cold light (intensity = the hit's strength) | the hit, `+Y` the surface's normal | 1.5 s | about 45 particles, 6 draws, one light | color, amount, light |
| `ice_shatter` | a frozen body bursting: a cold flash, tumbling ice shards and chunks (mesh particles) that fall and come to rest, a lit frost mist, glints, a ring racing out, a cold light; hide the body (intensity = how violent the break) | the character's feet, `+Y` up | 2.75 s | about 95 particles, 6 draws, one light | color, height, radius (the body), amount, light |
| `shock_impact` | a flash, a star of short jagged arcs (SE20 beams' branches) nearly level and steeper, chosen anew twenty times a second or more, sparks, zigzag crackles, a hot mark, a light that flickers out; a chain to the next target is `lightning_arc` (intensity = the hit's strength) | the hit, `+Y` the surface's normal | 0.65 s | about 40 particles and two bands, 6 draws, one light | color, amount, light |
| `toxic_cloud` | a lingering cloud of lit, sorted, soft puffs shaded with drifting noise and cells (EP24) over an area, a faint glow of the poison inside, bubbles popping into droplets, a low mist, a dim light (intensity = the cloud's thickness: at 0 it shows nothing, so fade it by the intensity) | the area's middle on the ground, `+Y` up; every emitter in the world | loops (prewarm 4.5 s) | about 130 particles at a radius of 2.5, 5 draws, one light | color, radius (per entity), light |
| `void_singularity` | a dark core with a glowing rim, motes and streaks drawn in along spirals, rings collapsing onto it, the picture bent inward (`lens`, the `distortion` look), then at 2.2 s a pop: a flash, a burst, a ring, the light flaring (intensity = its strength) | its centre, in the air or on the ground | 2.95 s | about 120 particles at the most, 9 draws, one light | color, radius, light, distortion |
| `steam_screen` | a dense white billow with a hiss of jets and hot spray, kept thick for three seconds, then thinning: a lit cloud that hides what is behind it, where fire meets frost (no intensity, no light) | its middle on the ground, `+Y` up; every emitter in the world | 6.7 s | about 70 particles, 4 draws, no light | color, radius, amount |
| `emp_dome` | a flash, a dome of flickering light thrown out to its radius and stopping there, points crackling on it, jagged arcs from the centre up into it, a ground ring racing out, sparks, a flickering light (intensity = the pulse's strength) | the centre on the ground, `+Y` up | 1.25 s | about 150 particles and two bands, 7 draws, one light | color, radius, light |

What to know: the lit clouds (`toxic_cloud`, `steam_screen`, `ice_shatter`'s mist) are lit by
the scene's lights and dark in the dark; `toxic_cloud` has an unlit inner glow, `steam_screen`
none. Change `emp_dome`'s size with `radius`, not the entity's scale: its arcs' unseen stems
are left out by a length in world units. The void's black core is alpha-blended under additive
glows, so a glow that happens to draw after it can lighten it.

And the arena pack (EP20, SFX-263): an arena's level pieces and fairness cues, placed many
times in a map, so the loops start full and keep a modest budget; each has a `color` control
(a team's or an owner's colour; on `item_pedestal` the item's rarity). Every emitter is in the
effect's space; the origin is the piece's centre on the ground (the pedestal's top), `+Y` up.
The game drives the intensity (a countdown's progress, a pad's charge, a wall's danger) and the
sizes per entity:

```rust
// A strike's warning: the fill reaches the ring as the countdown runs out.
commands.spawn((
    ParticleEffect::named("area_telegraph").with_seed(seed),
    EffectControls::new().slider("radius", blast_radius),
    EffectInputs::intensity(elapsed / countdown),
    Transform::from_translation(target),
));
// The safe area's wall: set its radius a few times a second as it shrinks (each new value is
// a bake of the definition, shared by equal values: not every frame).
controls.set("radius", EffectControlValue::Slider(safe_radius));
```

| Effect | What | Origin, how it is placed | Lasts | Cost | Controls |
|---|---|---|---|---|---|
| `area_telegraph` | flat on the ground, unlit and additive: a ring at the radius, a fill growing from the centre to it with a bright front, the rim pulsing 0.7 to 6 times a second, brighter near the end; a fairness cue, whole at any level of detail (intensity = the countdown's progress); the rim (the `shape` look's ring) solid or dashed, its dashes turning slowly | the centre on the ground, `+Y` up | loops (prewarm 1 s) | about 12 particles, 4 draws, no light | color, radius, brightness, dashes (0: solid), spin |
| `jump_pad` | a glow and an edge on the pad, rings rising up a column of soft light to its top, motes rushing up it, a light (intensity = the pad's charge) | the pad's centre, `+Y` up | loops (prewarm 2 s) | about 30 particles and a band of 9 joints, 5 draws, one light | color, radius, height, light |
| `launch_burst` | a flash over the pad, the pad flaring, three rings rushing up and widening, a rush of streaks, a puff blown over the pad's edge, a light (intensity = the launch's strength) | the pad's centre, `+Y` up; spawn it at `jump_pad` with `DespawnWhenFinished` | 0.8 s | about 50 particles, 5 draws, one light | color, radius, light |
| `teleporter_pad` | a ring of light on the floor with a faint glow in it, a curtain of motes rising off the ring and a column of motes up the middle in a soft column of light, a gentle shimmer (`shimmer`, the `distortion` look), a light (intensity = active or idle); arrivals and departures are `dash_blink` and `spawn_in` | the pad's centre, `+Y` up | loops (prewarm 3 s) | about 100 particles and a band of 11 joints, 6 draws, one light | color, radius, light, shimmer |
| `item_pedestal` | a soft beam of light, a halo where the item floats, motes spiralling up round it, a slow ring spreading on the pedestal, a light; the colour the item's rarity (intensity = whether the item is there) | the pedestal's top, `+Y` up | loops (prewarm 3 s) | about 30 particles and a band of 11 joints, 4 draws, one light | color, height, light |
| `kill_zone_wall` | the wall of a shrinking safe area: twinkling motes, streaks and tall faint glows rising round a circle, a glow band flowing round its foot, a shimmer (`shimmer`, the `distortion` look) (intensity = how dangerous) | the area's centre on the ground, `+Y` up | loops (prewarm 3 s) | about 360 particles at a radius of 20 (160 at 2, 770 at 60), 5 draws, no light | color, radius, height, shimmer |

What to know: a flat piece reads less from a low, grazing view (a player's far across a
room); raise `area_telegraph`'s `brightness` on a light floor. Its rings' own glow leaves a
small bright point at the centre. `kill_zone_wall`'s rates are times `0.4 + 0.03·radius` and
its motes', streaks', band's and shimmer's sizes times `0.5 + 0.025·radius`: the particles
grow with the wall but fewer to each unit of it, and the slider's top (60) bounds them. A
particle keeps the circle it was born on, so a radius changed at once shows the wall on its new
circle within three seconds; shrink it in small steps. The sliders clamp: a telegraph wider
than 12 or a wall wider than 60 shows at that size, so raise the slider's `max` in a copy of
the file for larger ones (scaling the entity scales the heights too). The wall's `band` keeps
its rate at any level of detail (the wall must stay readable), so at a low level of detail
the wall keeps about a third of its cost. A `color` other than the default recolours the
white-hot keys too (the flashes keep only their looks' whitening). `item_pedestal`'s motes
need a third of a second to spin up, so below a `height` of 1 they reach only about half of
it. The telegraph and the wall have no light (many may show at once; a wall round an arena
has no one place).

And the space explosions pack (EP21, SFX-282): one-shots for a space-combat game's ships,
missiles and mines, all three without air or gravity (no emitter has a field) and with one set
of controls, so a game configures every explosion alike. Each rolls one of 16 variants from
its seed: where the cloud's lobes lie and which is largest, how far it swells and its hue, the
flat ring's tilt (within 25°), the amount of debris and the light. Give each explosion its own
seed; `exact()` plays the authored centre:

```rust
commands.spawn((
    ParticleEffect::named("ship_explosion").with_seed(explosion_counter),
    EffectControls::new()
        .slider("size", ship_radius / 3.0)          // 1 suits a ship of radius 3
        .slider("particles", 0.6)                    // fewer particles on a slow machine
        .color("cloud_color", Vec3::new(0.3, 0.6, 1.0)), // a blue cloud (keeps its spread)
    EffectInputs::intensity(1.0),
    Transform::from_translation(at).with_rotation(ship_rotation),
    DespawnWhenFinished,
));
```

| Effect | What | Origin, how it is placed | Lasts | Cost | Controls |
|---|---|---|---|---|---|
| `ship_explosion` | the second version of `vacuum_explosion` (which stays): a flash and a glare, a flash ring in the effect's XZ plane at 21 units a second with a body that slows behind its edge, a torn edge (streaks running ahead, lagging, lifting off the plane) and a shimmer (`shock`, the `distortion` look); a ball of `wisp` gas with three lobes, tumbling mesh debris, sparks, glinting dust; one light flash (intensity = the blast's energy) | the blast's centre; the ring lies in the effect's XZ plane (turn the entity, or let `tilt` roll) | 4.5 s | about 700 particles, 15 draws, one light | size, fire_color, cloud_color, ring_color, particles, cloud, sparks, debris, ring, shimmer, tilt, cloud_turn, cloud_lobes, cloud_swell, light |
| `missile_explosion` | smaller, faster and hotter: a yellow-white flash, a warm thin ring at 13 units a second with its body, torn edge and shimmer, a dense spray of fast sparks, a few small hot fragments, a small cloud with two lobes; one light | the burst's centre; the ring in the XZ plane (e.g. across the missile's flight) | 2.5 s | about 390 particles, 14 draws, one light | as `ship_explosion` |
| `mine_explosion` | round from every side: a double flash, a six-pointed glare, a red-hot shock shell (a camera-facing rim with its body and shimmer) with 260 streaks of shrapnel riding it, fast casing fragments, sparks, dust, a cloud with three lobes; one light | the mine's centre; it looks the same from any side | 3.5 s | about 640 particles, 14 draws, one light | as `ship_explosion` but `tilt` (a shell has none) |

What to know: `particles` multiplies every burst of many (the cloud, the debris, the sparks,
the dust and the ring's streaks; the single quads stay), `cloud`, `sparks` and `debris` each
group on top of it, and the pools hold both at 2. `cloud_color` recolours the gas alone,
`fire_color` the core, sparks and debris; a colour off its default recolours the white-hot keys
too, and its spread still turns the hue a little per explosion. `size` scales sizes and speeds
(1 suits a ship of radius 3; raise the slider's `max` in a copy for capital ships). The
spreads are the variety: a game that wants two explosions alike gives them one seed, or
`exact()`. The shimmer shows only over something with detail (stars, a planet, ships).

And the shader versions (EP22, SH3, SFX-331): thirteen presets `NAME_shader`, each the shader version
(style `Shader`, family `NAME`; see [Two styles](#two-styles-particles-and-shaders)) of a
particles preset that is a surface in disguise. Each draws its surfaces with the shade stack on
surface meshes, or on the bands its particles version already had, holds no more particles
than that version, and keeps its controls, so the same `EffectControls` drive either:

| Effect | What it draws instead | Controls |
|---|---|---|
| `shield_bubble_shader` | a net of hexagon edges on a globe over a faint film, with a fresnel rim; the twinkles and ripples kept | color, radius, flow, ripples |
| `portal_shader` | a polar swirl on a disc and a striped rim | none |
| `vortex_shader` | a twisted polar swirl of two noises, blue to pink | swirl, pull, density, color |
| `void_singularity_shader` | an accretion disc turned to the camera, shrinking and eroding | color, radius, light, distortion |
| `emp_dome_shader` | a crackling dome growing in a quarter second, burning away from the top | color, radius, light |
| `area_telegraph_shader` | a disc filling in steps toward its rim | color, radius, brightness, dashes, spin |
| `heal_levelup_shader` | a tapered tube of rays and rising bands | color, height, amount |
| `warp_tunnel_shader` | a tube of dashed lines rushing past | color, speed, length, amount, radius, glow, rings, light |
| `tractor_beam_shader` | pulses running down the beam's haze | color, length, width, pull, rings, motes, light |
| `aurora_shader` | curtains of rays on its two bands | brightness, hue, rays, ray_length, folds, height |
| `cloak_shimmer_shader` | a scanline hologram globe; the bending kept | bend, color, size, glints, sheen |
| `explosion_shader` | a fireball globe boiling with displaced lumps and burning away through a fire ramp; the flash, smoke, debris, sparks, shockwave and lens kept | size, fire_color, smoke, debris, sparks, shockwave, light, distortion |
| `sandstorm_dust_devil_shader` | a swaying, displaced funnel of panned dust; the skirt, grit and scraps kept | amount, height, width, grit, dust_color |

Each file's description lists its controls. With `EffectStyle(Style::Shader)` the app plays these
for their families' names.

And shader-first effects with no particles version (EP23, SFX-334): style `Shader`, each its
own family, so either style plays them. Most of what they draw is the shade stack:

| Effect | What it draws | Controls |
|---|---|---|
| `black_hole` | a black shadow, a flickering photon ring, a tipped accretion disc of streaming gas and a lens bending the picture behind; floats (preview height 3.4) | color, size, spin, distortion |
| `water_ripple` | rings of light running out over a disc on the water, over drifting cellular caustics | color, size, speed, rings |
| `ground_crack` | cracks opening out over the ground in under a second, white-hot cooling to a dull red, rock chunks and dust thrown up (3 s) | size, heat_color, debris, dust |
| `dissolve_out` | a solid globe (a stand-in for your mesh) burning away with a glowing edge, ashes drifting off (2 s) | color, embers, size |
| `hologram` | a scanline globe (a stand-in for your mesh), flickering, in a projector's cone of light | color, size, flicker, scanlines |
| `force_field_wall` | a wall of glowing hexagon edges that breathes, glowing where it cuts the ground | color, width, height, pulse |

And shader-first effects that come in both styles (EP23b, SFX-335): a particles preset `NAME`
and its shader version `NAME_shader` (family `NAME`), with the same controls. A shaded
surface's hue is its own colour (its ramp only lightness), so the colour controls recolour it:

| Family | Particles version | Shader version | Controls |
|---|---|---|---|
| `sword_slash` | a ribbon through particles swept clockwise round a circle in the effect's XY plane by an orbit field, sparks from where the blade's head passes (under a second; preview height 1.2) | an arc of a ring in the same plane, brightest at its clockwise end, burning away from its tail; the sparks kept | color, size, sparks |
| `claw_swipe` | three thin ribbons swept round three circles about one centre, side by side, 0.04 s apart (under half a second; preview height 1.2) | three thin eroding arcs of rings | color, size |
| `magic_circle` | two rings of twinkles on the ground turning opposite ways, glints rising (loops) | a disc of thin rings of light and a turning band of hexagon marks; the glints kept | color, size, motes, spin |
| `energy_orb` | `magic_projectile`'s core, halo and glint with `spell_charge`'s motes drawn in (loops; preview height 1) | a heaving globe of bright veins with a fresnel rim; the glint and motes kept | color, size, sparkles |
| `tornado` | a funnel of dust about 10 units tall circling an orbit whose radius grows with the dust's age, debris, a skirt (loops) | three stacked, displaced, swaying tubes of panned dust; the debris and skirt kept | amount, width, height, dust_color |
| `fire_pillar` | a roaring column of flame puffs about 5 units tall for two seconds, embers, a glow at its foot | a tube of fire licking up, burning away from its top down over the second half of its 2.6 s; the embers and glow kept | height, radius, color, embers |

Volumes (SH5, SFX-336..SFX-339): a shaded mesh with `ParticleMesh::volume` is drawn as a ball
of scrolling noise you see into: its fragment (`shade_mesh.wesl`) marches the view ray through
the ball and colours each step by the shade stack's ramp over the density, as
`simple_effects::volume::march` does. The dearest thing to draw, so a few large balls:

| Preset | What it is | Controls |
|---|---|---|
| `fireball` | one ball of rolling flame swelling out of a flash, burning from white-hot through orange to dark smoke and thinning to wisps within 1.8 s, sparks flung out (2 s; preview height 2.2) | size, billow, sparks |
| `nebula` | five glowing balls of violet, blue and teal gas drifting slowly through themselves among twinkling stars (loops; preview height 3.5) | color, drift, density |

## Adding an effect

A file: write `NAME.effect.ron` (by hand, or tune it in the editor and save as), load it with
`EffectFilesPlugin` or `AssetServer::load`. A built-in one: put the file in `assets/effects/`
and add a `builtin!(NAME, "…")` line and its entry in `BUILTINS` in `src/effects/mod.rs`. In
Rust: `app.register_effect(def)`.

## Authoring

- A definition's values are a flat parameter list (`simple_effects::param`): editors and
  command lines set them by path. Changing a registered definition (`EffectRegistry::insert`)
  reaches the running effects: they keep their particles when the draws fit, else they are
  rebuilt (spec SFX-026).
- `EffectDef::light` adds a light layer (a `LightDef`), placed and lit from the effect's inputs
  and particles each frame; `EffectLightSettings` on the effect entity turns its lights off or
  scales them (SFX-027).
- Definitions read and write as RON (`simple_effects::io`, feature `ron`) and as Rust
  (`simple_effects::codegen`).
- The editor is its own crate, [`simple_effects_editor`](../simple_effects_editor) (egui):
  `cargo run -p simple_effects_editor`.

## Lights and reflections

- An effect's light layers become Bevy lights (`EffectLights`, in sample order): a
  `SpotLight` for an emitter-shaped cone (turned along the emission, with its inner and outer
  angles), else `PointLight`s, each with its sample's place, colour, intensity, range and
  `radius` (SFX-040..SFX-047). The set of light entities follows the definition, never the
  particles; a definition with other lights rebuilds the effect. `thruster_flame` has a soft
  spot at the nozzle along the plume plus four diffuse lights that follow its core's particles.
- What Bevy 0.20's lights do and do not: `radius` makes a light a sphere for its specular
  highlight and shadow penumbra, not for its diffuse light, so a diffuse look comes from several
  lights about as wide as what they stand for; a spot's outer angle stays below `π/2`;
  `RectLight` is one-sided (and needs `area_light_luts`), so it is not used for plumes.
- Particles are transparent and not in the depth prepass, so Bevy's reflections never see
  them. Add an `EffectReflectionProbe` to an effect entity (once the app runs, e.g. in
  `Startup` or later) and nearby metal reflects it: six cameras render a cube of the scene
  (particles included) at `resolution`, the render world copies the faces into a cube, and
  Bevy's `LightProbe` + `GeneratedEnvironmentMapLight` light the surfaces in its `extent`.
  The faces take turns: with `every_n_frames` = n (default 3) about 6/n of them render a
  frame (`face_schedule`), so the whole cube refreshes once in n frames at an even cost; on a
  frame an effect within the cameras' far plane starts or bursts
  (`EffectInstance::flashed`), all six render (`refresh_on_burst`, default on), so a short
  flash is reflected (the frame after: Bevy filters the cube before the frame's cameras
  draw). Resolution and rate are the cost; `layers` keeps things (the
  effect's host) out of its view; `anchor` is `ProbeAnchor::Effect(offset)` (follows the effect)
  or `ProbeAnchor::World(point)` (stays on the metal it lights: the most accurate place).

```rust,ignore
commands.entity(flame).insert(EffectReflectionProbe {
    resolution: 128,
    every_n_frames: 3,
    refresh_on_burst: true,
    extent: Vec3::splat(4.0),
    anchor: ProbeAnchor::World(hull_position),
    ..default()
});
```

The probe's cameras are `Camera3d`s marked `EffectProbeCamera`: filter them out of queries
that expect one camera.

## Upgrading Bevy

Every Bevy render type the crate names is in `src/compat.rs`.

## Contributing

Tests are one executable per crate (`tests/it/main.rs` and its modules) and sccache
speeds up builds (optional): see [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

MIT OR Apache-2.0, at your option ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).

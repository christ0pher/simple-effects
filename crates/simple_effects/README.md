# simple_effects

A small, deterministic particle/VFX core in plain Rust. No engine: its only dependency is
[`glam`](https://crates.io/crates/glam) (the version Bevy 0.20 uses), plus `serde` behind the
`serde` feature and `ron` behind `ron`. The Bevy adapter is [`bevy_simple_effects`](../bevy_simple_effects).

## What it has

- **Curves** (`Curve<T>`): keys with a blending interpolation (`Step`, `Linear`, `EaseIn`,
  `EaseOut`, `Smooth`, `EaseByRise`/`EaseByFall`: ease in where the value rises/falls; these
  never leave their segment's keys), or a cubic one with tangents: `Hermite` (in/out slopes,
  automatic = Catmull-Rom, or explicit) and `Bezier` (handles along the slopes, their lengths
  as weights). A loop mode on each end (`Clamp`, `Repeat`, `RepeatOffset`, `PingPong`,
  `Extrapolate`), and an optional baked table (`with_bake(n)`, read by linear interpolation for
  hot paths; `table_max_error` measures it). Together these express every mode of the
  ramps of Freelancer's effect engine (its tests compare with a transcription of them).
- **Properties** (`Prop<T>`): a constant, a curve over one named `Input` (`Intensity`, `Lod`,
  `NodeAge`, `ParticleAgeNorm`, `Param(k)`, `Speed`: a particle's speed over its emitter's
  `speed_range`, for size and colour by speed), or a curve of curves over two inputs (e.g. a
  life curve per throttle) that blends its inner curves by a blending mode (`with_blend`) and
  can loop its outer value (`with_outer_loops`: `Repeat` or `PingPong`, e.g. an outer
  `NodeAge` that cycles between inner curves over the effect's time, SFX-159).
- **Emitters** (`EmitterDef`) and their **shapes** (`Shape`): a point; a sphere or shell
  (`inner_radius`); a cone from a disc with an inner angle and start distances along the
  direction; a box (volume or faces by area); a disc or ring; a line; a mesh surface (a
  triangle list as data, `MeshSurface`, sampled by area). Spheres and cones draw uniformly
  (volume, solid angle) or linearly (`Sampling::Linear`: radii and angles linear, older
  engines' way); box, disc, line and mesh head by an `Aim` (a cone of angles around `-Z`, or
  outward). A continuous rate that carries its fraction, emission by distance travelled
  (`per_distance`: trails as dense at any speed, evenly along the path), bursts (once or
  repeating), a capacity, lifetime and speed with jitter, optionally a LOD curve on the counts
  (`lod_scale`, a property over the LOD input), counts taken all or nothing with the emitter
  paused at a LOD of 0 (`lod_mode: Pause`, SFX-347: a surface that lives as long as its
  effect) and a live cap that can change over time (`max_live`, SFX-163, SFX-164), and
  animations driving any number of its shape and fields
  over time (`animate: [(path: "shape.radius", value: Curve(…))]`, SFX-165), a shape's
  orientation (`orientation`, degrees, SFX-167) and fields pointing in the effect's frame
  (`field_space: Effect`: gravity and wind turn with it, SFX-168), and alchemy's emission
  arithmetic as an option (`emission: Alchemy`: counted from the last emit, bursts as keys in the
  count, spread back along the path, SFX-169, SFX-170; nothing spawned that would die at once,
  SFX-172) and alchemy's dust field (`Field::Dust`: kills outside a sphere, sets the age by the
  height inside, SFX-171), closed motion (`motion: Closed`, module `closed`: gravity, drag and
  air move a particle by their exact solution, so its state depends only on its birth state and
  its age, the same at any frame rate; `closed::state_at` for any age; exact culling bounds on
  the GPU; SFX-180..SFX-182),
  rotation and spin, velocity inheritance from the emitter's motion, and sub-frame emission (a
  frame's particles are spread in age and position along the emitter's path). An emitter's
  particles live in the world (`space: World`, the default) or in the instance's own frame
  (`space: Local`: simulated there and packed through the instance's current transform, so they
  turn and move with it; its fields act in that frame).
- **Fields** (`Field`): gravity, linear drag, air (the velocity approaches a wind), radial
  (attract or repel, a force or an approach, with a falloff curve), vortex (swirl and pull
  around an axis), orbit (holds particles circling an axis at a radius and speed, drawn onto
  the circle with a time constant, optionally into a height band; exact at any step rate;
  SE24), noise (seeded curl-noise turbulence, `noise`), jitter (random target
  velocities), plane (bounce with restitution and friction, or kill), kill regions, `Bounds`
  (sphere or box) for where a field acts, and `Custom` (a `fn` pointer plus four parameters: no
  allocation, no `dyn`).
- **A stable pool** (`ParticlePool`): structure of arrays, oldest first; dead particles are
  removed without reordering the rest.
- **Simulation on the GPU** (`EmitterDef::simulation`, module `gpu`): an emitter can leave its
  particles to a renderer's compute pass. The core then only decides what is born (the same
  draws from its generator, so the births are bit for bit the CPU's) and keeps count in
  `gpu::Slots`; each update `EffectInstance::gpu_frame` holds what the pass needs: the
  particles born (`gpu::Spawn`), the step's numbers (`gpu::Step`: the fields in the field
  frame) and the per-particle properties as tables (`gpu::tables`, read by `gpu::lookup`).
  `gpu::unsupported` lists what keeps an emitter on the CPU. Without a backend
  (`EffectInstance::set_gpu`, off by default) everything runs as before, bit for bit.
- **Preview height** (`EffectDef::preview_height`, units; `0` by default, left out of files):
  how high above the floor the editor and the gallery show the effect's origin (a hit at a
  body's middle about 1, a nozzle 1.2). A viewing hint only: no instance reads it, so the
  particles are the same at any height, and a game places the effect with its transform
  (SFX-279).
- **Prewarm** (`EffectDef::prewarm`, seconds; `0` by default): a looping effect starts as if it
  had already played that long. The first `update` of a fresh instance (new, `restart`, a
  `set_def` that starts afresh) first plays `prewarm_steps(seconds)` steps of `PREWARM_STEP`
  (1/60 s, at most `MAX_PREWARM_STEPS` = 600) with that update's inputs and transform, so the
  instance is bit for bit the one played that long. `age()` counts the prewarm (bursts timed
  in it have fired), `elapsed()` only the caller's updates. The prewarm's steps report no
  events and spawn no effects, the game's obstacles are left out of them and the core moves
  body particles through them; an effect with a `duration` is not prewarmed. With a backend, a
  GPU emitter whose step stays the same through the prewarm (`gpu::steady`) hands its births
  over with the steps the compute pass is to replay (`gpu::Spawn::replay`,
  `gpu::Step::replay_dt`, `replay_time`); another is played on the CPU and handed over.
- **Seeded randomness** (`Rng`, PCG32): one stream per emitter. The same definition, seed and
  update arguments give bit-identical output.
- **Render batches** (`RenderBatch`): each update packs every emitter's live particles as
  `4 + custom` `vec4<f32>`s each (position + normalized age, velocity + size, colour, rotation +
  age + lifetime + seed, then up to four custom channels). `batch::wesl_module` writes the WGSL/
  WESL struct and loader that read it.

- **Authoring**: every value of a definition as a named parameter (`param::params`,
  `param::set`, `param::props_mut`), curve edits that keep keys sorted (`Curve::insert_key`,
  `move_key`, `remove_key`, `set_interp`; tangents: `set_handle`, `set_tangent_preset`; loops:
  `set_loop`), checked construction and loading (`Curve::try_new`,
  `param::validate`), RON files (`io::to_ron`/`io::from_ron`, one emitter
  `io::emitter_to_ron`/`emitter_from_ron`, feature `ron`) and Rust source
  (`codegen::to_rust`), live definition swaps (`EffectInstance::set_def`) and an effect's light
  (`LightDef`, `EffectInstance::light`); emitters switched off (`EmitterDef::enabled`) and the
  emitter list changed with what refers to it kept right (module `structure`:
  `EffectDef::insert_emitter`, `remove_emitter`, `rename_emitter`, `move_emitter`, the light
  layers' indices and the controls' targets follow). The editor is
  [`simple_effects_editor`](../simple_effects_editor).
- **Light layers** (`EffectDef::lights`, module `light`): each `LightDef` is `count` lights
  (up to `MAX_LIGHTS`) placed by its `LightSpread`: at a point, along the effect's `-Z`
  (`Axis`), on one emitter's live particles (`Particles`), **shaped like an emitter**
  (`Emitter`: a spot light along a cone emitter, its outer angle the cone's half angle plus a
  softness, its inner angle softer by a falloff, its range from the particles' reach; a sphere,
  a disc or a tube of point lights), **following the particles** along the emitter's axis
  (`Bins`: the live particles grouped into `count` groups of equal counts or lengths, one light
  per group at its centroid, coloured and lit by the sum or mean of its particles' colour ×
  alpha × size, as wide as the group) or on **every Nth particle** (`PerParticle`, capped at
  `count`). Each layer has a `radius` (area lights: soft highlights) and a `smoothing` time
  constant so lights on moving particles do not flicker; an effect casts at most its
  `light_budget` (`MAX_LIGHT_BUDGET` = 64). The number and kind of lights depend on the
  definition only (`EffectDef::light_kinds`), so an engine keeps a stable set of light
  entities; `EffectInstance::lights` gives their samples (point or spot) after each update.
- **Ribbons** (module `ribbon`): a ribbon's band through its particles, a trail of the emitter's
  path or a beam to a point (`EmitterDef::strip`), `ribbon::strip` (each joint's place along
  the band, the input `Strip`), `ribbon::uv_v` (`Appearance::ribbon_uv`) (SFX-123,
  SFX-183..SFX-185).
- **Jittered, branching beams** (`EmitterDef::beam_jitter`, module `beam`): a beam's joints
  between its fixed ends thrown sideways by a seeded noise chosen anew at a `flicker` rate (a
  crackle of `amplitude` units, growing over `taper` from each end) plus a slow `wander`, and
  `branches` forking off seeded joints, each shorter, thinner and dimmer (lightning, arcs,
  tethers). Pure from the instance's seed, the effect's age and the joints' indices:
  `beam::offset`, `line`, `branch`, `joints`; the strips are separate bands of one batch
  (`ribbon::linked_cut`, `strip_cut`, `corner_cut`: a cut after a joint ends the band)
  (SFX-222..SFX-226).
- **Resolution** (`Appearance::resolution`, module `low_res`): an emitter drawn at half or a
  quarter of the camera's size (SFX-177); `low_res_depth` and `upsample_weights` are the
  arithmetic of the adapter's pass and composite (SFX-178); `is_edge`, the pixels it draws again
  at full size (SFX-212).
- **Distortion** (the look `distortion`, module `distortion`): particles that draw no colour
  and bend the picture behind them. `distortion_offset(q, age, seed, alpha, numbers)` is what a
  fragment writes (in its quad's frame, in half sizes: a radial push in a ring plus a drifting
  wobble, times `strength` and the particle's alpha; nothing without either, and nothing
  outside the quad's circle), `distortion_uv` that offset on the screen as a fraction of the
  viewport, `distortion_sum` the offsets of a pixel added, `distorts` and `distortion_read`
  whether and where the adapter's pass reads the frame for a pixel (at most `DISTORTION_MAX`,
  a quarter of the view, away and never outside it) (SFX-241, SFX-242).
- **Particles as bodies** (`EmitterDef::bodies`, module `bodies`): each particle a physics body
  of its own; `EffectInstance::set_bodies` hands their motion to the caller (`bodies`,
  `move_bodies` by the particles' stable ids, `ParticlePool::id`), the fields still change their
  velocity (SFX-218, SFX-219).
- **Moving obstacles** (`EmitterDef::obstacles`, module `obstacle`): shapes the game moves
  (`EffectInstance::set_obstacles`: spheres and capsules with a velocity) push an opted-in
  emitter's particles out of their way and drag them in their wake (SFX-214, SFX-215).
- **Self-shadowing** (`Appearance::self_shadow`, module `self_shadow`): lit particles shadow
  each other toward one light (a direction or a point in the effect's space); `grid_of`,
  `splat`, `march` and `transmittance` are the arithmetic of the adapter's compute pass
  (SFX-209, SFX-210).
- **The shade stack** (`Appearance::shade`, module `shade`): a surface shader described as
  data that replaces the look: uv or polar coordinates, up to four layers of patterns (noise,
  cells, ridged, stripes, hexagons, gradients) tiled, turned, twisted, panned, flow-distorted,
  levelled and joined, an erosion over the life with a glowing edge, masks (radial, edge, the
  scene's intersection, a mesh's fresnel rim), steps and a gradient ramp. `pack` lays it out
  for the GPU and `evaluate_packed` is the arithmetic its shader repeats (SFX-342, SFX-319..SFX-323,
  SFX-326).
- **Two styles** (`EffectDef::style`, `EffectDef::family`, module `family`): an effect's
  particles version and its shader version form a family named after the first; `versions`
  groups definitions, `problems` checks the families and `contract` lists how two versions
  differ in their controls or timing (SFX-327, SFX-328).
- **Events** (`EmitterDef::events`, `EffectInstance::events`): an emitter can report its
  particles' births and deaths and its bursts' firings each update, in the world, for a game
  to react to; they never change the particles (SFX-189).
- **Spawned effects** (`EmitterDef::spawn_effects`, `EffectInstance::effect_spawns`): rules that
  ask for a whole effect where an emitter's particles die, are born or its bursts fire, every
  `n`th and at most `limit` an update, with a seed each (SFX-191); the adapter spawns them.
- **Mesh particles** (`Appearance::mesh`, module `mesh_particle`): each particle draws a small
  3D mesh instead of a quad (`ParticleMesh`: a built-in `Cube`, `Sphere`, `Tetrahedron` or
  `Shard`, or an `Asset` at `path`; its `scale`, `orient` (`Tumble` about the particle's own
  axis, `Velocity`, `Upright`), `roughness`, `metallic`, `emissive`, `opaque`) (SFX-193);
  `scale_jitter` and `shade_jitter` give each particle its own proportions and tone
  (`mesh_variation`, SFX-197) and `rock: Some(RockSurface(..))` a procedural rock surface
  (`rock_surface`: gradient noise in the mesh's own frame mottles the colour and bumps the
  normals, SFX-198); `mesh_rotation` and `mesh_vertex` place a vertex as the adapter's shader does, and the
  emitter's box grows by the mesh's extent (an asset mesh's emitter is unbounded) (SFX-194).
  Surfaces made for the shade stack (module `surface`, SFX-324): `Disc`, `Ring` (an arc with a
  `sweep` below 1), `Tube` (a cone with `taper` 1), `Dome`, `Globe` and `Torus`, their numbers
  in `ParticleMesh::surface` and their meshes (positions, normals, UVs laid out for panning and
  polar coordinates) from `surface::build`; `MeshOrient::Camera` turns a mesh toward the camera
  (`mesh_rotation_seen`, `mesh_vertex_seen`, SFX-325). `displace: Some(Displace(..))` moves
  a mesh's vertices along their normals by a scrolling fBm of gradient noise at their place
  in the mesh's own frame (`displace`: an amount from birth to the end of the life, a scale,
  1 to 4 octaves, a scroll, a pattern per seed; the moved normal from the noise's gradient),
  applied by `mesh_vertex`; the reach grows by the most it moves (SH3, SFX-332).
  `volume: Some(Volume(..))` draws a shaded mesh as a raymarched ball of scrolling noise
  density instead of its surface (module `volume`: `density`, `chord`, `steps` with a distance
  LOD, `march` front to back coloured by the shade stack's ramp, `draws`; SH5, SFX-336,
  SFX-337).
- **Sorting** (`Appearance::sort`, module `sort`): `BackToFront` draws an emitter's particles
  the farthest from the camera first, so alpha-blended smoke layers by depth; `sort::order` and
  `sort::sorted` reorder a packed batch for a `SortView` (perspective: by distance from the eye;
  orthographic: by depth), ribbons keep their band's order, the effect's own batches stay in the
  pool's order (SFX-186); `key_bits`, `bitonic_stages` and `bitonic_pass`/`bitonic_sort` are
  the GPU sort's arithmetic, which `sort.wesl` mirrors (SFX-188).
- **Named looks** (module `look`): an emitter's `Appearance` names what its quads look like
  (`look`: `soft_glow`, `streak`, `star`, `beam`, `flame`, `twinkle`, `glow`, `spikes`, `wisp`,
  `sprite`, `six_way`, `distortion`, `shape`, or an app's own) and holds the look's
  numbers as data (`params`, by name; left out: the look's default). The catalogue explains each
  number (title, description, unit, default, typical range) and the custom channel a look reads
  (`beam`, `heat`), so the looks are parameters like any other (`<emitter>.look`,
  `<emitter>.look.<name>`), checked (`param::validate`; `look::unknown_looks` against an app's
  looks) and written to files. The drawing is the adapter's; what its shaders compute is a core
  function a test pins (`glow_terms`, `spike_terms`, `wisp_terms`, `flipbook_frames`, …).
- **Shape looks** (the look `shape`, SE23): marks from signed distances, no texture: a ring
  (solid, dashed or dotted), a heart, a plus, a cross, an arrow, a chevron, an exclamation mark,
  a warning triangle (`kind` 0..7, `look::SHAPE_KINDS`), with a size, a line width, dashes and
  their share, a soft edge, a glow and an outline. `look::shape_distance(p, numbers)` is the
  signed distance, `look::shape_coverage(q, turn, px, numbers)` what a pixel shows (its edge
  never sharper than a pixel `px`); the channel `shape`'s x turns the mark (a curve over the
  effect's age turns a dashed ring steadily).
- **Files** (`io`, feature `ron`): `to_ron`/`from_ron` (every struct refuses unknown fields;
  older files' `material` reads as `look`, one `light` as the first layer), `from_ron_with_looks`
  (also the looks' names), and `report`, which puts every error at its file and line
  (`FILE:LINE[:COL]: …`). `EffectDef::provenance` says where an effect comes from. The adapter
  loads `*.effect.ron` as Bevy assets ([`bevy_simple_effects`](../bevy_simple_effects), with
  the file format and a full example).
- **Explanations**: every parameter has a readable `title`, a `description`, a `unit` and a
  `typical` range (`simple_effects::doc`, also `doc::input` for the inputs), and definitions
  carry their own notes (`EffectDef::describe`, `EmitterDef::describe`, `describe_channel`),
  written to RON and Rust and read back.

- **Simple controls** (module `quick`, SE1c): non-destructive modifiers on the whole effect
  (`EffectDef::quick`) and on each emitter (`EmitterDef::quick`), a `Quick`: a target colour
  (each key keeps its peak, its brightest channel, and alpha) with a strength, a hue shift and a saturation,
  brightness, size, length (speed, or a share of it as lifetime), density (rate and bursts),
  lifetime and light strength. They compose (effect × emitter; the effect's colour over the
  emitter's) and the light layers follow the colour. An effect also declares **named
  controls** (`EffectDef::controls`, `Control`): one slider or colour each, mapped onto
  modifiers or any float parameter (`ControlTarget`: multiply, divide or set, with a scale and
  offset), or a whole-number one such as a burst's count (not a capacity, an index or a light
  count; rounded half away from zero; SE29), a slider of whole numbers only with
  `Control::whole`. Both are parameters (`effect.quick.size`, `core.quick.color.r`,
  `control.length`),
  saved in RON and Rust when they do something. An instance runs `quick::bake`'s definition (the
  controls applied, the modifiers folded into the keys); neutral values run bit for bit as
  none. `quick::recolor_prop` recolours a colour property's keys themselves;
  `Curve2::weights` tells each inner curve's share at an outer value.

- **Values and targets of one instance** (SE22): a definition is shared, so what differs per
  instance is the instance's. `EffectInstance::with_controls(def, seed, values)` and
  `set_controls(values)` give it its own values for the definition's named controls
  (`ControlValues`: by name, a slider's number or a colour; unset ones keep the definition's,
  a slider's is clamped into its range, an unknown name does nothing and `quick::value_issues`
  reports it). It then runs the bake of the definition with those values, bit for bit the
  instance of a definition that holds them; other values are taken like a new definition of
  the same layout (the particles stay). `quick::BakeCache` (`with_controls_in`,
  `set_controls_in`, `set_def_in`) shares the bake between instances with equal values.
  `set_targets([Option<Vec3>; 4])` gives it up to `MAX_TARGETS` points in the world, and an
  emitter's `follow` list (`.follow(FollowPoint::BeamEnd, 0)`) names the vectors that follow
  one: its offset, its beam's far end, a field's centre (module `target`). Without a target
  the vector is the definition's; without values and follows everything runs as before.

- **Variance between instances** (SE30): a control may carry a spread, `Control::vary(Vary::
  amount(0.2))` for a slider (in its units, to either side) or `Vary::color(hue_degrees,
  saturation_share)` for a colour (`vary: Vary(amount: 0.2)` in RON; parameters
  `control.<name>.vary`, `.vary.hue`, `.vary.saturation`). Each instance rolls one of the
  effect's `variants` (`EffectDef::variants`, 4 by default) from its seed, a hash that draws
  nothing from the particles' generators (`quick::variant`), and runs every varied control at
  that variant's share of its spread around the value it is given or the definition's
  (`quick::varied`; each variant takes another evenly spaced share from −1 to 1 per control,
  `quick::level`). So the same seed plays the same, two seeds two looks, and the bake of each
  variant is shared through a `BakeCache` (a bake costs at most 0.6 ms for a shipped preset in
  an optimized build: its targets are set by `param::set_all`, walks that go only where they
  set, SFX-348). `ControlValues::new().exact()` plays the values exactly; `quick::bake` of a
  definition is always its centre.

```rust
use simple_effects::*;
let def = EffectDef::new("flame")
    // … emitters …
    .quick(Quick { color: glam::Vec3::new(0.0, 1.0, 0.0), color_strength: 1.0, ..Quick::NEUTRAL })
    .control(
        Control::slider("length", "Plume length", (0.25, 3.0), 1.0)
            .describe("How long the plume is.")
            .target(ControlTarget::multiply("effect.quick.length")),
    );
```

## Install

The crates are not on crates.io yet: take them from a release's tag.

```toml
[dependencies]
simple_effects = { git = "https://github.com/christ0pher/simple-effects", tag = "v0.2.0" }
```

## Use

```rust
use simple_effects::*;
use std::sync::Arc;

let def = EffectDef::new("sparks").emitter(
    EmitterDef::new("sparks")
        .shape(Shape::cone(0.3, 0.0))
        .rate(100.0)
        .lifetime(0.5, 0.1)
        .speed(5.0, 0.2)
        .field(Field::Gravity(glam::Vec3::new(0.0, -9.81, 0.0))),
);
let mut fx = EffectInstance::new(Arc::new(def), 1);
fx.update(1.0 / 60.0, &Inputs::default(), glam::Affine3A::IDENTITY);
for batch in fx.batches() {
    // upload batch.data (batch.count particles) to the GPU
}
```

Two instances of one definition, each with its own colour, and an arc to a moving point:

```rust
use simple_effects::*;
use std::sync::Arc;

let mut arc = EmitterDef::new("arc")
    .strip(Strip::Beam { to: glam::Vec3::new(0.0, 0.0, 4.0), segments: 16 })
    .follow(FollowPoint::BeamEnd, 0);
arc.appearance.facing = Facing::Ribbon { max_link: 0.0 };
let def = Arc::new(
    EffectDef::new("arc")
        .emitter(arc)
        .control(
            Control::color("color", "Colour", glam::Vec3::ONE)
                .target(ControlTarget::set("effect.quick.color")),
        ),
);
let red = ControlValues::new().color("color", glam::Vec3::new(1.0, 0.1, 0.1));
let blue = ControlValues::new().color("color", glam::Vec3::new(0.1, 0.2, 1.0));
let mut a = EffectInstance::with_controls(def.clone(), 1, red);
let mut b = EffectInstance::with_controls(def.clone(), 2, blue);
for frame in 0..60 {
    // The arcs' far ends follow target 0, wherever the instances stand.
    let enemy = glam::Vec3::new(frame as f32 * 0.1, 1.0, 5.0);
    a.set_targets([Some(enemy), None, None, None]);
    b.set_targets([Some(enemy), None, None, None]);
    a.update(1.0 / 60.0, &Inputs::default(), glam::Affine3A::IDENTITY);
    b.update(1.0 / 60.0, &Inputs::default(), glam::Affine3A::from_translation(glam::Vec3::X));
}
```

The rules this crate keeps are numbered in the spec `docs/spec.md`
(SFX-001..SFX-016, SFX-023..SFX-028, SFX-031..SFX-033, SFX-040..SFX-046, SFX-049..SFX-056, SFX-062..SFX-070, SFX-086..SFX-096, SFX-098, SFX-232..SFX-236) of the repository it lives in; the tests
name them.

## Contributing

Tests are one executable per crate (`tests/it/main.rs` and its modules) and sccache
speeds up builds (optional): see [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

MIT OR Apache-2.0, at your option ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).

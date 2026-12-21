# Changelog

All notable changes to `simple_effects`, `bevy_simple_effects` and `simple_effects_editor`.
The three crates share one version. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [Semantic Versioning](https://semver.org/) (before 1.0, a minor version may break
the API). Each feature names its unit in [docs/STATUS.md](docs/STATUS.md) and its rules in
[docs/spec.md](docs/spec.md).

## [Unreleased]

## [0.3.0] - 2026-12-21

### simple_effects (the core, no engine)

- **Emitters kept as their particles' births** (SE37, SFX-354): `EffectInstance::set_recording`
  and the module `record`. An emitter whose particles move by gravity, drag and wind alone is
  neither stepped nor packed on the CPU; a renderer works each particle out from its birth and age.
- **Cheaper particles** (SE36, SFX-353): what an emitter's particles share (its intensity,
  parameters and age) is read once an update and not for each particle (`Prop::resolve`), and the
  curl noises share their lattice cell: 18 to 37 % less time per particle in four measured effects.
  Ordinary particles are packed by a loop of their own: another 12 to 25 % in engine flames and
  explosions.
- **A shared buffer in used memory** (SE36, SFX-351): `SharedBatches::reuse`, `into_memory`.
- **Where a merged draw's parts lie** (SE36, SFX-352): `SharedBatches::lay_out`, `merged_step`.
- **Where a shared particle buffer's draws lie** (SE35, SFX-350): `SharedBatches`,
  `SharedSlots`, `shared_vec4s` and `table_vec4s`, the arithmetic of the adapter's shared
  buffer, for other renderers too.
- **A cheap bake** (SE34, SFX-348): an instance with control values no longer stalls its first
  frame. The bake set each control target by a copy and a walk of the whole definition; it
  now sets them all through `param::set_all`, in place, by walks that go only where the path
  is, with the same result bit for bit. An explosion of 19 emitters and 61 targets: 37 ms →
  under 1 ms; `param::get` is as cheap.
- **`ron` 0.12.3 or newer:** saved effect files write very small and very large numbers with an
  exponent (`1e-5`, before `0.00001`); files written either way read the same.
- **Asleep instances** (SE32, SFX-287): `EffectInstance::sleeps` says when an
  instance has nothing alive and nothing to emit, and its update then takes a short step
  (the clock, the owed fractions, empty batches; no random number drawn) with the same
  particles afterwards, bit for bit, as the full step.
- **A restart with a new seed** (SE33, SFX-289): `EffectInstance::restart_with(seed, values,
  cache)` makes an instance what a new one of its definition with that seed and those
  control values would be, bit for bit, in the memory its particle pools and batches already
  have.
- **Tools for agents** (AG1..AG5, SFX-300..SFX-315): a catalogue of the building blocks
  (`kit`: every look, shape, field, facing, blend, … with what it does and its parameters;
  `kit::suggest`), headless numbers of a run (`stats`: live particles over time, per emitter
  peaks, full pools, bounds, a fingerprint of what is drawn; `stats::spread`), lints with a
  reason and a fix each (`lint`), definitions compared by parameter (`diff`), sweeps and seeded
  variations within the parameters' ranges (`explore`), colour ramps and curve shapes
  (`ramp`), whole-effect edits by each number's unit (`intent::rescale`, `retime`,
  `make_loop`, `make_one_shot`; controls follow), recipes and archetypes (`recipe`).
- **The shade stack** (SH1, SFX-342, SFX-319..SFX-323): `Appearance::shade` draws an emitter with a
  surface shader described as data instead of its look: uv or polar coordinates, up to four
  layers of patterns (equalised noise, cells, ridged noise, stripes, hexagons, gradients),
  each tiled, turned, twisted, panned and flow-distorted, levelled and joined by an op;
  erosion over the life or by a channel with a glowing edge; radial, edge and intersection
  masks; posterize steps; a gradient ramp that may change over the life. `shade::evaluate` is
  what the adapter's shader draws.
- **Surface shapes** (SH2, SFX-324..SFX-326): mesh particles can be discs, rings and arcs,
  tubes and cones, domes, globes and tori (`ParticleMesh::surface`, `surface::build`), turned
  toward the camera (`MeshOrient::Camera`); the shade stack's `mask.fresnel` shows a mesh's
  rim. On a surface whose `u` goes once around (`surface::wraps`: a ring, tube, dome, globe or
  torus of a whole sweep) a uv pattern layer neither turned nor twisted repeats along `u` and
  joins across that seam (`shade::pack_on`; EP22, SFX-319; a torus's `v` seam stays). A struct literal naming every field of `ParticleMesh` or `shade::Mask` needs the new
  ones.
- **Vertex displacement** (SH3, SFX-332): `ParticleMesh::displace` (a `Displace`: amount,
  end, scale, octaves, pan, seeded) moves a mesh particle's vertices along their normals by a
  scrolling fBm of gradient noise sampled at their place in the mesh's own frame, so a globe
  shows no seam, and bends the normal by the noise's gradient (`mesh_particle::displace`,
  applied by `mesh_vertex`); `ParticleMesh::reach` grows by the most it moves. A struct
  literal naming every field of `ParticleMesh` needs `displace`.
- **Two styles of an effect** (SH4, SFX-327, SFX-328): `EffectDef::style` (`Particles` or
  `Shader`) and `EffectDef::family` make a family of an effect's particles version and its
  shader version; `family::contract` checks that either can stand in for the other. A struct
  literal naming every field of `EffectDef` needs the two.
- **A velocity quad's own length** (SE38, SFX-356): `VelocityAxis::length` makes a quad
  `ratio` times its size long, scaled per particle by a custom channel, so its length and its
  width can each follow a curve. A struct literal naming every field of `VelocityAxis` needs
  `length`, one of `gpu::Reach` too.
- **A streak stretched backward only** (SE38, SFX-357): `VelocityAnchor::Head`. An exhaustive
  `match` on `VelocityAnchor` needs it.
- **A ribbon of particles that reaches its source** (SE38, SFX-358): `Appearance::ribbon_lead`
  carries the band on from the newest particle to where that one was born, so it stays attached
  to a moving emitter between births. A struct literal naming every field of `Appearance` needs
  `ribbon_lead`.
- **An emitter that pauses at a level of detail of 0** (SH6, SFX-347): `EmitterDef::lod_mode`
  (`LodMode::Scale`, the default, or `Pause`): all or nothing, any factor above 0 counting as
  1, and at 0 a CPU emitter's particles held where they are, not drawn, not lit, the effect
  free to sleep (SFX-287 amended). The shader-first presets' surfaces pause, so they no longer
  stay drawn at 0 nor vanish below 1. A struct literal naming every field of `EmitterDef`
  needs `lod_mode`.

### bevy_simple_effects (the Bevy 0.20 adapter)

- **A velocity quad's own length drawn** (SE38, SFX-356): `ParticleParams` has the new public
  fields `length_ratio` and `length_vec4`.
- **Particles made on the GPU from their births** (SE37, SFX-355): with `RecordBirths(true)` beside
  `MergeDraws(true)`, one compute pass a frame makes the particles of every emitter that can be
  kept as births, small ones included. Off by default. `ParticleBuffer` has a new public field
  `recorded`.
- **Emitters that look the same drawn as one** (SE36, SFX-352): with the resource
  `MergeDraws(true)` a hundred engines' flames are a few draw calls instead of hundreds, with every
  particle drawn. Off by default. A merged emitter has no entity (`EmitterDraw`): its effect's
  `MergedEmitters` names its look, and the effect's render layers say which cameras see it.
- **The shared buffer is written without new memory** (SE36, SFX-351), beside Bevy's visibility:
  no asset changes but when the buffer grows.
- **One upload a frame for all draws** (SE35, SFX-351): the particles of every draw simulated
  on the CPU lie in one shared buffer written once a frame, instead of a buffer and a write
  per draw; starting an effect makes no GPU buffer any more. What is drawn is unchanged, and a
  custom shader that reads through `particle_vec4`, `particle_count` and `particle_custom`
  needs no change. Changed with it: `ParticleBuffer` and `ParticleParams` have a new public
  field `slot`, so a struct literal naming every field needs it (0: a buffer of the draw's
  own), and a custom shader reading `particles[…]` itself adds `particle_base()`.
- **Bakes logged** (SE34): an instance whose start needed a bake (values no instance shares
  yet) is logged at debug level with the time it took, so a stall it makes shows.
- **Warm-ups and pools** (SE33, SFX-290..SFX-296): `EffectWarmUp` on an effect draws its
  draws (empty) until every camera that sees them has compiled their pipelines, then is
  removed (`EffectWarmed` is triggered; the run condition `effects_warm` is true once none is
  left). `EffectPool` makes idle, warmed-up members of an effect; the entity event
  `FireEffect` restarts one in place at a transform with a seed, inputs, controls and targets
  (its draws, buffers and materials kept), with the particles a new entity would have; a
  finished member goes back to its pool (`EffectIdle`); a full pool grows, restarts its
  oldest or skips (`PoolFull`). Effects spawned at particle events are fired from a pool that
  plays the version they ask for (their family's in the spawner's style, SH6) when there is
  one.
- **Idle effects cost nothing** (SE32, SFX-283..SFX-286): a draw with no particles, a
  switched-off emitter or an effect that is hidden or `Disabled` is not drawn, and its buffer
  is not written; a dark light is hidden; an idle GPU emitter runs no compute pass. No API
  changed.
- **Shaded particles and surfaces** (SH1, SH2, SFX-323, SFX-326): `ShadeMaterial` draws a
  quad emitter's shade stack and `ShadeMeshMaterial` a mesh emitter's, unlit, both sides, with
  a fresnel rim and an intersection glow where the surface meets the scene (with a
  `DepthPrepass`); both shaders repeat `simple_effects::shade`, pinned pixel for pixel by GPU
  tests. Copied meshes carry `UV_0`.
- **The shader versions** (EP22, SFX-331): eleven presets, a shader version of each particles
  preset that is a surface in disguise, with its particles version's controls, drawn with the
  shade stack on surface meshes or on its own bands and holding no more particles:
  `shield_bubble_shader` (a hexagon net on a globe with a fresnel rim), `portal_shader` (a
  polar swirl and a striped rim), `vortex_shader`, `void_singularity_shader` (an accretion
  disc), `emp_dome_shader` (a crackling dome burning away from the top),
  `area_telegraph_shader` (a fill in steps), `heal_levelup_shader` (a tube of rays and rising
  bands), `warp_tunnel_shader` (a tunnel of dashed lines), `tractor_beam_shader` (pulses down
  the beam), `aurora_shader` (curtains of rays) and `cloak_shimmer_shader` (a scanline
  hologram).
- **Shader-first effects** (EP23a, SFX-334): `black_hole`, `water_ripple`, `ground_crack`,
  `dissolve_out`, `hologram` and `force_field_wall`, style `Shader` and each its own family (no
  particles version), drawn mostly by the shade stack.
- **Raymarched volumes** (SH5, SFX-336..SFX-339): `ParticleMesh::volume` (a `Volume`: steps,
  density, scale, octaves, pan, coverage, end, edge, lod, seeded) draws a shaded mesh as a
  ball of scrolling noise density marched front to back and coloured by the shade stack's ramp
  (module `volume`: `density`, `chord`, `steps`, `march`, `draws`; `shade::ramp` is public);
  the shaded mesh particles' fragment repeats it (`MeshParams` has the volume's numbers). Two
  presets: `fireball` (a ball of flame burning to smoke) and `nebula` (glowing gas among
  stars). `kit lint` warns of a volume without a shade stack (`volume_unshaded`) or on a
  shape that holds no ball (`volume_mesh`; `volume::hold` sizes the ball inside the mesh,
  `volume::draws` is the face turned away from the camera). A struct
  literal naming every field of `ParticleMesh` or `MeshParams` needs the new ones.
- **A velocity-oriented mesh keeps its X level** (SFX-194 amended): `MeshOrient::Velocity`
  turns the mesh's `+Y` onto the velocity with `+X` level (`mesh_particle::velocity_frame`),
  where it was the shortest turn of `+Y`; the same along `+Z`, but now the mesh turns with the
  effect about the vertical, so an arc or a pattern aimed along an emitter's axis keeps its
  place whichever way the effect faces. Meshes aimed along other directions may show turned
  about their axis (rotationally even ones look the same).
- **Shader-first effects in both styles** (EP23b, SFX-335): `sword_slash`, `claw_swipe`,
  `magic_circle`, `energy_orb`, `tornado` and `fire_pillar`, each a particles preset, and their
  shader versions `sword_slash_shader`, `claw_swipe_shader`, `magic_circle_shader`,
  `energy_orb_shader`, `tornado_shader` and `fire_pillar_shader`, with the same controls (the
  swings are ribbons through
  particles an orbit field sweeps round a circle; their shader versions arcs of rings that
  burn away).
- **Shaded puffs** (EP24, SFX-340): `smoke_trail`, `dust_puff`, `toxic_cloud`, `steam_vent`
  and `death_poof` draw their puffs with a shade stack (panned noise eroded into wisps over the
  life, a lightness-only ramp that keeps the particle's hue); their particles are as before.
- **Contact sheets frame shaded surfaces by their reach** (SFX-309): `kit render` (and
  `stats::spread`) joins the whole box of every shaded mesh emitter's particles, so one large
  surface is seen whole, not from inside it; a local emitter's particles are framed where they
  are drawn in the world when the effect moves (`--move`).
- **Displaced meshes drawn** (SH3, SFX-333): the mesh particles' vertex stage repeats
  `displace` for lit and shaded meshes (`MeshParams` has the displacement's numbers; a struct
  literal naming every field needs them); `explosion_shader` (a boiling, eroding fireball
  globe) and `sandstorm_dust_devil_shader` (a swaying funnel of dust), the shader versions
  that waited for it.
- **Playing a style** (SH4, SFX-329): the resource `EffectStyle`, `EffectRegistry::resolve`,
  `ParticleEffect::with_style` and `resolve_styled`; an effect keeps the style of the version
  it first played (`PlayedStyle`), and the effects it spawns ask for their versions in it.
  `ParticleEffect` has a new field, `style` (not reflected). `resolve` now finds a family's
  version (in the effect's own style, else particles) instead of the registry's entry of that
  name; it does not read `EffectStyle` or `PlayedStyle` (`resolve_styled` with `style_of`'s
  answer is what an entity plays).

### simple_effects_editor

- **Nothing typed is lost** (ED1, SFX-288; SFX-104 amended): a text field's edit (a name, a
  description, an animation's path, a control's texts and target paths) is sent when its
  field loses the focus as before, and now also when the field goes (its tab or header
  closed, the windows hidden) and before a file's change or an agent's request that changes
  the state, as an undo step of its own; such a request waits a frame and is planned with
  what was typed. An agent's undo or redo leaves the typing as it is; a name refused stays in
  the field. Before, a text typed in a field that then closed was lost, and an agent's `save`
  missed it.
- **The camera from the command line** (ED2, SFX-318; SFX-030 amended): `--camera X,Y,Z`,
  `--look-at X,Y,Z` and `--fov DEG` (the names `bake` uses) start the editor's camera where
  `ctl camera` would put it, after everything else the start does, so an offscreen
  `--screenshot` can show an effect from a given angle without a control server.
  Placing only the field of view (`ctl camera --fov`) no longer nudges the camera by a
  rounding error, and a placement that would put the camera at the point it looks at
  changes nothing (it moved the target before).
- **`kit` answers in compact text** (AG7, SFX-341; SFX-302 amended): the same data as before in
  fewer tokens: `key: value` lines, `key[N]: a,b` arrays, tables `key[N]{col,…}:` with a row
  per record, blocks `key: |` for text with line breaks, strings quoted only where they could
  be misread, numbers by their `f32`'s shortest digits; `kit_text::encode` and `decode`.
  **Changed:** a script that reads `kit`'s replies as JSON passes `--json` (as `just golden`
  does).
- **Styles** (SH4, SFX-330): `ctl style particles|shader` shows the shown effect's family's
  version in that style; `ctl effects` and `kit effects` name each effect's style and family;
  `effect.style` and the text `effect.family` are edited like any parameter and text (a row
  in the texts). `cli::COMMANDS` is one longer (`[&str; 47]`).
- **`kit`, the library for agents** (AG1..AG5, SFX-300..SFX-315): `simple_effects_editor kit`
  answers without a running editor, one JSON line a reply: `caps`, `explain`, `examples`,
  `find`, `effects`, `check` (errors at FILE:LINE), `lint`, `stats`, `diff`, `golden` (the
  presets' reference numbers, held by a test; `just golden`), `sweep`, `explore`, `render
  --sheet` (contact sheets of moments and angles with each tile's pixel numbers, on the GPU),
  `recipes`, `recipe`, `palettes`, `new --archetype`, `rescale`, `retime`, `loop`,
  `one_shot`, `guide`. 14 recipes ship in the adapter's `assets/recipes` (built into the
  binary too). `ctl curve PATH preset NAME` sets a curve from a ramp or shape.
- **Scripts and snapshots** (AG6, SFX-316, SFX-317): `ctl run FILE|-` applies a file of edit
  lines as one undo step, all or none (`EditorAction::Group`, edits only); `ctl snapshot
  save|restore|compare|list` keeps the shown effect and compares against it (`--sheet` draws
  both). Skill `effect-author` for an agent working alone.
- **A stack's ramp shows no input to pick** (SFX-342 amended): its inputs (always
  `particle_age`) are no longer listed as parameters that refuse every other value; `get` and
  `set` still reach them.
- **A finished `watch` ends cleanly** (SFX-039 amended): the server closes its writing side and
  waits for the client, so on Windows the client reads the end of the stream instead of a
  connection reset.

### The repository

- **A merge into `main` is the release** (REL8, SFX-349): `tag.yml` tags a version that
  reaches `main` without a tag, and the tag starts the release as before. Tags it makes are not
  signed ([SECURITY.md](SECURITY.md)); [docs/RELEASING.md](docs/RELEASING.md) has the steps.

## [0.2.0] - 2026-12-05

### simple_effects (the core, no engine)

- **An orbit field** (SE24, SFX-264..SFX-266): it holds particles circling an axis at a
  radius and speed, drawn onto the circle with a time constant and optionally into a height
  band, exact at any step rate, on the CPU and the GPU.
- **Shape looks** (SE23, SFX-267..SFX-269): the look `shape` draws marks from signed
  distances with no texture: a ring (solid, dashed or dotted, turned by its `shape` channel),
  a heart, a plus, a cross, an arrow, a chevron, an exclamation mark and a warning triangle,
  with a size, a line width, a soft edge never sharper than a pixel, a glow and an outline;
  `look::shape_distance` and `look::shape_coverage`, the same in the adapter's shader.
- **Every Nth event** (SE29, SFX-270): a child emitter's trigger can fire at every Nth birth,
  death or interval of its parent (`Trigger::every`).
- **Whole numbers from a control** (SE29, SFX-271, SFX-272): a slider's target may be a
  whole-number parameter (a burst's count, a trigger's count or step, a beam's branch count;
  not a capacity, an index or a light count), its value rounded half away from zero, so a
  `count` slider sets an exact number of particles; a slider can hold whole numbers only
  (`Control::whole`).
- **Per-instance variance** (SE30, SFX-273..SFX-277): a control may carry a spread
  (`Control::vary`, a `Vary`: a slider's `amount` in its units, a colour's `hue` in degrees
  and `saturation` share); each instance rolls one of the effect's `variants` (4 by default,
  `EffectDef::variants`) from its seed, a hash drawn from no generator, and runs its controls
  at that variant's evenly spaced share of the spread around the values it is given
  (`quick::variant`, `quick::level`, `quick::varied`; `EffectInstance::variant`), so two hits
  of one effect differ in size, amount or hue while the same seed still plays the same;
  `ControlValues::exact` turns it off. Instances of one variant share its bake;
  `MAX_IDLE_BAKES` is 64. Changed with it: `ControlValues` serializes as a struct (`values`,
  `exact`) instead of a map, and the new public fields `Control::vary`,
  `EffectDef::variants` and `EffectControls::exact` mean a struct literal naming every field
  (a Rust snippet written before SE30) needs them added.
- **A preview height** (SE31, SFX-279): `EffectDef::preview_height` says how high above the
  floor a preview shows the effect's origin (0 by default, left out of files; parameter
  `effect.preview_height`). Only previews read it: the particles are the same at any height.
  A struct literal naming every field of `EffectDef` needs it added.

### bevy_simple_effects (the Bevy 0.20 adapter)

- **The presets' preview heights** (SE31, SFX-281): the 33 presets whose origin is in the air
  (a hit at a body's middle, a disc or a bolt in flight, a nozzle, a muzzle, a shield, a
  portal, an effect in space) carry their height, so the editor and the gallery no longer
  cut them with the floor; the adapter ignores it (an entity's transform places an effect).
- **The space explosions pack** (EP21, SFX-282), one-shots without air or gravity for a
  space-combat game, sharing one set of controls (`size`, `particles`, `cloud`, `sparks`,
  `debris`, `ring`, `shimmer`, `fire_color`, `cloud_color`, `ring_color`, `light`, and the
  variety `cloud_turn`, `cloud_lobes`, `cloud_swell`, `tilt`): `ship_explosion` (the second
  version of `vacuum_explosion`, which stays: the flash ring gains a body that slows behind its
  edge, a torn edge of streaks off its plane, a shimmer that bends what is behind it and a tilt;
  the cloud gains three lobes), `missile_explosion` (smaller, faster and hotter, a warm ring)
  and `mine_explosion` (a double flash, a red-hot shock shell round from every side with
  shrapnel riding it). Each rolls one of 16 variants per seed (the cloud's lobes, swell and hue,
  the ring's tilt, the debris, the light).

- **Per-instance variance** (SE30): each entity of an effect whose controls have a spread
  plays the variant of its `ParticleEffect`'s seed; `EffectControls::exact` (`.exact()`)
  plays the authored values exactly; spawned effects roll their own and take their spawner's
  `exact`.
- **The movement and hits pack** (EP12, SFX-260): one-shots for a body that moves, hits,
  appears and goes, each with a `color` control for the player's colour and every emitter in
  the effect's space: `dash_blink` (a flash and a poof where the body leaves, a streak along
  the way fading toward the arrival, motes gathering and a burst with a light at the arrival;
  the arrival is target 0, or a `distance` along `+Z`), `ground_slam` (a flash, a hot spot,
  two shockwave rings flat on the ground, lit dust, bouncing chips as mesh particles, a
  light, and the front bending the ground: the seventh preset with the `distortion` look; a
  `radius` control), `crit_hit` (small and readable: a flash, a four-pointed star, bold
  radial streaks, a ring, glints, a short light; a `size` control), `spawn_in` (a ring
  closing on the feet, a column, motes gathering into the body and a flash as it resolves at
  0.8 s) and `death_poof` (the body's outline bursting, motes drifting out and up, a puff,
  streaks, a ring); the last two with `height` and `radius` controls for the body.
- **The disc weapons pack** (EP18, SFX-261), for guns that fire small glowing discs, one
  preset for every player through a `color` control: `disc_projectile` (a loop: a core and a
  halo that read at 40 units, a glowing rim and a spinning star in the disc's plane, sparks
  flung off the rim in an `accent` colour, a world-space ribbon trail that stays round curves
  and bounces, motes shed by distance, a light; `size`, `trail_length` and `spin` controls),
  `disc_ricochet` (one shot: a flash, a spark fan along the outgoing direction that bounces,
  a flat ring and a hot spot on the surface, a light), `grinding_sparks` (a loop for a disc,
  a grinder or a saw spinning against a surface: sparks thrown along its plane that bounce,
  hot bits, a flickering glare and light, a little smoke; `spin`), `disc_split` (one shot:
  a flash and streaks fanning forward; `count`, the exact number of streaks since SE29) and
  `proximity_mine` (a loop: a blinking core and a warning ring at a `radius` with a pulse,
  blinking faster and brighter as the intensity rises); with SE24's orbit field, `orbit_discs` (a loop: discs with short tails
  circling a body as a shield; `radius`, `height`, `count`, `spin`).
- **The elements pack** (EP19, SFX-262), the hits and lingering areas of an element, each
  element in its own shape (fire rises, frost is sharp, shock is jagged, toxic is round, void
  flows inward) and each with a `color` control for its tint: `fire_impact` (one shot: a
  flash, flame tongues that leap and rise, embers, a scorch cooling on the surface, a
  flickering light), `fire_line` (a loop: flames along a strip of `length` units along `+Z`
  with tips, embers, a glowing bed, three lights along it and a heat haze: the eighth preset
  with the `distortion` look), `frost_impact` (one shot: shard mesh particles pointing along
  their flight that skitter on the surface, a frost puff, a ring and a six-pointed frost
  crystal on the surface, glints, a cold light), `ice_shatter` (one shot: a frozen body of
  `height` and `radius` bursting into tumbling shards and chunks that come to rest, a lit
  mist, glints, a ring), `shock_impact` (one shot: a star of short jagged arcs, SE20 beams'
  branches, sparks, zigzag crackles, a light that flickers out; chains use `lightning_arc`),
  `toxic_cloud` (a loop: a lit, sorted, soft cloud of round puffs over a `radius`, an inner
  glow, bubbles popping into droplets, a low mist; the intensity its thickness),
  `void_singularity` (one shot: a dark core with a glowing rim, motes and streaks drawn in
  along spirals, rings collapsing, a lens bending the picture inward, then a pop at 2.2 s: the
  ninth preset with the `distortion` look), `steam_screen` (one shot that lingers six seconds:
  a dense lit cloud that hides what is behind it) and `emp_dome` (one shot: a dome of
  flickering light thrown out to its `radius`, crackling points on it, arcs into it, a ground
  ring, sparks).
- **The arena pack** (EP20, SFX-263), an arena's level pieces and fairness cues, each with a
  `color` control: `area_telegraph` (a loop flat on the ground: a ring at a `radius`, a fill
  growing from the centre to it as the intensity, a countdown's progress, goes 0 to 1, and a
  pulse of the rim faster and brighter near the end; every emitter stays at any level of
  detail; with SE23 its rim can be dashed, `dashes`, its dashes turning slowly, `spin`),
  `jump_pad` (a loop: a glow and an edge on the pad, rings rising up a column of
  light, motes rushing up it, a light; `radius`, `height`), `launch_burst` (one shot at a
  pad: a flash, three rings rushing up, a rush of streaks, a puff over the pad's edge, a
  light), `teleporter_pad` (a loop: a ring of light, a curtain of motes rising off it and a
  column up the middle, a gentle shimmer: the tenth preset with the `distortion` look),
  `item_pedestal` (a loop: a soft beam, motes spiralling up, a slow ring; the colour the
  item's rarity) and `kill_zone_wall` (a loop: a cylinder of rising motes, streaks and tall
  glows at a `radius` and `height`, a glow band flowing round its foot, a shimmer: the
  eleventh; the radius can change while it runs, and the particles grow with it but fewer to
  each unit of wall).

### simple_effects_editor

- **`ctl` reads the editor's reply with a limit** (SFX-038 amended): a reply line is at most
  64 MiB (`control::cli::MAX_REPLY_LINE`); a longer one ends `ctl` with an error that names
  the limit and a failure status, and nothing of it is printed. Before, an endless line from
  whatever `ctl` had connected to grew its memory without end. The editor's longest replies
  are far below the limit (`params` of the largest preset is 1.25 MB), and a test keeps them
  there.
- **Whole-number sliders** (SE29) step by 1; `ctl control add|set --whole true|false` and a
  `whole numbers` toggle in the controls' editor.
- **Variance** (SE30): the copies (`view copies=N`) each play their seed's variant; `view
  variance=off` shows the authored centre; `ctl next_seed`; `status` lists copy 0's
  `variant`; a control's spread is a parameter (`control.NAME.vary`, `.vary.hue`,
  `.vary.saturation`), set by `ctl control add|set --vary A | --vary-hue D --vary-saturation
  S` and in the controls' editor; the gallery and `bake` show the authored centre.
- **The effect at its preview height** (SE31, SFX-280): the editor stands the effect's
  origin, its copies, motion paths, gizmos, test body and target preview points at the
  effect's `preview_height` above the scene's floor (the grid and the point scene's floor at
  `y = 0`, the PBR scene's metal at `y = -1.2`, so a ground effect now stands on the metal
  too), and the camera moves with it; `view lift=auto|Y` (the View tab's `lift` row) sets
  another height for the session (not saved, no undo step); `status` lists `lift`. Changed
  with it: a target's preview point (`view target0=X,Y,Z`) is given relative to the lifted
  origin's height. The gallery takes each preset's height from its file instead of raising
  emitters by hand; the stills the floor cut are made again.

## [0.1.0] - 2026-11-29

The first release: everything below is new. It is a signed tag in the repository; the crates
are not on crates.io yet, and the READMEs and the guide give the lines that depend on the
tag.

### Documentation

- **Security and releasing** (REL6, SFX-254..SFX-259; SFX-200 and SFX-201 amended): what
  GitHub is to enforce is in the repository as files, `.github/rulesets/` (`main`, `develop`
  and the tags `v*`) and `.github/settings/`, sent by `scripts/github-settings.sh`, which
  changes nothing without `--apply`. The workflows run on runner images named by their
  version, read the lock file (`--locked`), install tools at exact versions and have time
  limits; zizmor and actionlint lint them in CI and in `just check` (`just lint-workflows`),
  and CodeQL scans the workflows and the Rust sources once the repository is public.
  `release.yml` checks a tagged version, builds every crate from its package and makes the
  GitHub release from the changelog; it publishes to crates.io only once the repository's
  variable `PUBLISH_TO_CRATES_IO` is `true`, and then through trusted publishing, with no
  token stored (the job that holds the identity compiles nothing). Dependabot waits a week before it proposes a new version.
  `just check` runs every clippy command of CI's lint job, and CI's test runs show every
  failure. `docs/RELEASING.md` is the release checklist; `SECURITY.md` says what protects
  the repository and what does not.
- **Contributing** (REL5, SFX-253; SFX-200 amended): the repository has two branches, `develop`
  for the work and its pull requests and `main` for releases (the tags and the published site
  come from `main`). CI runs on both; a job of it fails a pull request into `main` that does
  not come from the repository's `develop` or from a `release/…` or `hotfix/…` branch of it;
  Dependabot's pull requests go to `develop`. New: `CONTRIBUTING.md` (the environment, the
  checks, how a change is made, what does not go in, branches and pull requests, working with
  agents, the licence of contributions), `CODE_OF_CONDUCT.md` (the Contributor Covenant 2.1,
  adopted by reference), issue forms for bug reports and feature requests, a pull-request
  checklist and `CODEOWNERS`. Tests hold the workflows' triggers, the commands and links
  these files name and the forms' shape, and that no file of the repository holds an e-mail
  address.
- **The site** (REL4, SFX-252; SFX-203 amended): the gallery page became a front page (what
  the library is, the install lines, three presets in motion, a card for every preset) and a
  page per preset under `site/effects/`: its picture, its description, a table of its
  controls with ranges and defaults, the Rust that spawns it and its cost (live particles,
  draws, lights, with the moment and settings they were measured at). Looping clips of
  `campfire`, `vacuum_explosion` and `wind_gust_debris` (`site/clips/`: H.264 for the pages,
  animated WebP for the README), rendered frame by frame in the offscreen editor at its
  fixed step. The stills are lossless WebP instead of PNG (under 15 MB instead of 28 MB); the
  front page's cards show thumbnails of them (`site/thumbs/`, half the size, lossy, half
  a megabyte together) and load as they are reached.
  `scripts/gallery.sh` writes what the pages say into `site/presets.json` from the editor's
  own replies, `scripts/gallery-page.py` builds the pages from it (`just pages`, no GPU),
  and tests hold the data and each page to what its effect file says (name, description,
  duration, prewarm, the controls with their order, kinds, ranges, defaults, units and
  descriptions, the capacity, the snippet): a preset changed in one of these fails them until
  `just gallery` has run. The measured numbers (live particles, draws, lights) and what a
  picture shows are not held: only a rendering gives them. `just check` and CI's lint job fail when a committed page is not what
  the generator writes. Static HTML and CSS, nothing fetched from another site; the clips
  can be paused, and wait for a click where the reader asked for less motion.
- **The guide** (REL3, SFX-251): an mdBook in `docs/guide/` for a Bevy developer who is new
  to the library: getting started, the concepts, using the presets, effect files, making an
  effect in the editor, working with an agent, performance, determinism and the spec. The
  Pages workflow publishes it under `guide/` beside the gallery and the API docs. The Rust it
  shows is included from the crates' examples, which CI builds, with their imports; its own
  effect file is read and played by a test; the presets, `ctl` commands, flags and parameter
  paths it names are checked against the files, the command list, the help texts and the
  effects' parameters, and the identifiers in its prose against the code as a tripwire for
  typos. `just guide` builds it (also in `just check` and in CI's lint job), `just
  guide-serve` serves it.
- Examples for it in `bevy_simple_effects`: `first_effect` (a built-in preset by name, its
  intensity driven by a system), `presets` (the shipped directory loaded, loops with their
  own seeds and control values, a one-shot that despawns itself) and `same_seed` (the same
  seed and updates give the same particles bit for bit; no window).
- The example `code_effect` names its own effect `streak_fountain`. Under the name of the
  shipped `fountain` it was replaced by that preset as soon as the presets' directory, which
  the example loads, had loaded. The editor's example `own_effect` names its effect
  `own_sparks`: as `sparks` it replaced the built-in effect of that name.

### simple_effects (the core, no engine)

- **Effects as data:** `EffectDef` with emitters, light layers, named controls and a duration;
  RON files (`io`, feature `ron`) and Rust export (`codegen`); new fields read as their defaults,
  so older files keep reading the same. A saved file is the same bytes on every platform
  (its lines end with `\n`; SFX-028). A parameter tree (`param`) with a `doc` entry per
  parameter (SE0, SE0b, SE1c, SE1d).
- **Curves and properties:** keyed curves with eases, Hermite and Bézier keys, loop modes and a
  sampling table; properties as constants, curves over an input (particle age, speed, intensity,
  LOD, the node's age, a ribbon's place, parameters) or curves of curves, whose outer value can
  loop (SE0, SE1, SE2r).
- **Emitters:** point, sphere, cone, box, disc, ring, line and mesh-surface shapes; rate,
  emission per distance travelled and bursts with random pulses; capacity; velocity inheritance;
  an orientation; per-emitter modifiers; child emitters at another emitter's births, deaths or
  intervals; shape and field numbers animated over time; alchemy's emission arithmetic for
  converted effects (SE0, SE2, SE2g, SE2p, FX2a..FX2e).
- **Fields:** gravity, drag, air, radial, vortex, noise turbulence, jitter, collision planes with
  restitution and friction, kill regions, a dust field, custom fields (SE0, SE2, FX2e).
- **Determinism:** the same definition, seed and steps give bit-identical particles; seeking a
  timeline replays them bit for bit (SE0, SE2o).
- **Stateless emitters:** `motion: Closed` places each particle from its birth in closed form
  (SE12).
- **Looks and appearance:** named looks with their numbers as data (`soft_glow`, `streak`,
  `star`, `beam`, `flame`, `twinkle`, `glow`, `spikes`, `wisp`, `sprite` flipbooks, `six_way`
  lighting); facings (camera, velocity-stretched along the screen or the world, axis, across the
  velocity); palette and blackbody tints, glow waves; soft, lit and rounded particles, a
  near-camera fade, screen-space sizes, a low-resolution pass (SE1d, SE2g..SE2l, SE2q, SE8, SE9,
  SE11).
- **Ribbons and trails** along an emitter's particles or as beams (SE3).
- **Jittered, branching beams:** `EmitterDef::beam_jitter` throws a beam's joints off its line
  between its fixed ends (a seeded crackle chosen anew at a flicker rate, a slow wander) and forks
  seeded branches off it, each shorter, thinner and dimmer, all in the emitter's one draw:
  lightning, arcs, tethers (SE20).
- **Prewarm:** `EffectDef::prewarm` seconds start a looping effect as if it had already played
  that long (rain already falling, snow already lying): a fresh instance's first update plays
  the time first in steps of 1/60 s (at most 600), bit for bit the run it stands for; nothing
  those steps would report happens (events, spawned effects), the game's obstacles wait, and a
  one-shot (an effect with a `duration`) is not prewarmed. `EffectInstance::age` counts the
  prewarm, `elapsed` only the caller's updates. A GPU-simulated emitter's prewarm is played by
  the compute pass (spawn records with the steps to replay, `gpu::Spawn::replay`), so it costs
  the CPU only the births. The parameter `effect.prewarm`, in files, the Rust export and the
  editor (SE21).
- **Values and targets of one instance:** an instance has its own values for its
  definition's named controls (`ControlValues`, `EffectInstance::with_controls`,
  `set_controls`): it runs the definition with them baked in, bit for bit the instance of a
  definition holding them; other values keep its particles; `quick::BakeCache` shares the bake
  between instances with equal values. And up to four target points in the world
  (`set_targets`) that an emitter's offset, a beam's far end or a field's centre follow where
  the definition says so (`EmitterDef::follow`, a parameter `….follow` beside each such vector); without
  a target the vector is the definition's (SE22).
- **Distortion:** the look `distortion` (strength, a radial push in a ring, a drifting wobble)
  draws no colour and bends what the camera drew behind the particle; its arithmetic is the
  module `distortion` (`distortion_offset`, `distortion_uv`, `distortion_read`, `distorts`), the
  same in the adapter's shaders (SE18).
- **Sorting:** back-to-front drawing of an emitter's blended particles (SE5a).
- **Self-shadowing:** lit particles shadow each other toward a light (a density grid marched on
  the GPU, for CPU and GPU emitters); `campfire` and `storm_cloud` use it (SE15).
- **Moving obstacles:** spheres and capsules the game moves (`EffectObstacle`, Avian bodies with
  the `avian` feature) push opted-in particles out of their way and drag them in their wake;
  `campfire` reacts; the editor's test body sweeps, orbits or drops through an effect (SE4d-a).
- **Particles as physics bodies:** with the `avian` feature each particle of an emitter that opts
  in is an Avian body of its own, bouncing off the world and each other; the editor's test body
  and floor collide with them; `dust_motes` uses it (SE4d-c).
- **Mixed-resolution edges:** the low-resolution pass draws the pixels at the scene's edges
  again at full size (SE16).
- **Mesh particles:** each particle a small 3D mesh (built-in shapes or a mesh asset), turned by
  its rotation (tumbling, along its velocity, upright), each with its own proportions and shade,
  optionally with a procedural rock surface (SE4c, SE4c+).
- **Events and spawned effects:** an emitter reports its particles' births and deaths and its
  bursts' firings, and can ask for whole effects to be spawned at them (SE4a, SE4b).
- **Culling bounds** for every CPU and GPU emitter (SE10).
- **Simulation on the GPU:** what a GPU-simulated emitter keeps on the CPU (births, slots, the
  step) and hands the compute pass (SE7).
- **Light layers:** point and spot lights shaped like an emitter, following its particles or
  on every Nth one, within a light budget (SE0e).

### bevy_simple_effects (the Bevy 0.20 adapter)

- `SimpleEffectsPlugin` (and `headless()`), `ParticleEffect` by name or file, `EffectInputs`,
  the `EffectRegistry` with the built-in presets, effect files as assets with hot reload (SE0,
  SE1b).
- One draw per emitter from a storage buffer, sized to its live particles, sorted at its
  effect's place in a fixed order; `ParticleBase` and custom particle shaders as material
  extensions (SE0, SE8, SE8b).
- The compute pass that simulates `simulation: Gpu` emitters, and sorts them on the device
  (SE7, SE5b).
- The distortion pass: the `distortion` look's particles (`DistortionMaterial`) are drawn
  after a camera's transparent pass into an offset target against the camera's depth, and one
  full-screen draw reads a copy of the frame through the offsets; with and without MSAA and
  HDR, in a viewport, over the low-resolution layers, no work without such a particle.
  `explosion` (a lens along the blast's front, control `distortion`), `thruster_flame` and
  `campfire` (heat haze, control `haze`) use it, each off at 0 (SE18).
- Back-to-front sorting for one camera (`ParticleSortCamera`) (SE5a).
- Mesh particles drawn with Bevy's PBR lighting (`MeshParticleMaterial`) (SE4c).
- Particle events as the message `ParticleEventMessage`; spawned effects that despawn when
  finished (`DespawnWhenFinished`) (SE4a, SE4b).
- Effect lights and a live reflection probe (SE0e, SE2c).
- `EffectControls` and `EffectTargets` on the effect entity (both required by
  `ParticleEffect`): the entity's own control values by name (change-detected, the particles
  kept, the bake shared by entities with equal values, an unknown name logged once) and its
  target points or target entities, read every frame. Effects spawned by an effect take their
  spawner's. `lightning_arc`'s and `tractor_beam`'s far ends follow target 0. The advice to register a copy of an
  effect per surface or colour is gone (SE22).
- A prewarmed effect is full on its first frame; the compute pass replays a GPU emitter's
  prewarm. The looping presets that started empty start full: `rain`, `snow`,
  `falling_leaves`, `fountain`, `water_spray`, `dust_motes` (SE21).
- Presets: `sparks`, `smoke_plume`, `smoke_trail`, `thruster_flame`, `missile_trail`,
  `laser_beam`, `muzzle_flash`, `vortex`, `galaxy_vortex`, `campfire`, `dust_motes`, `portal`,
  `meteor`, `spirit_ribbons`, `storm_cloud`, `rock_impact`, `fl_particle_burst`, `fl_beam`
  (a weapon beam for the Freelancer port, which sets its textures: alone it draws nothing); the combat
  pack (EP1): `explosion` (a fireball, smoke, mesh debris, sparks, a flat shockwave ring, a
  light flash) and `bullet_impact` (a control for the surface: metal sparks or a dirt puff
  with chips); the weather pack (EP2): `rain` (streaks on the GPU, splashes and flat rings
  where the near drops land), `snow` (flakes drifting in turbulence and wind, settling on the
  ground) and `falling_leaves` (tumbling and gliding mesh leaves that come to rest); the
  feedback pack (EP3): `pickup_sparkle` (a burst of star glints and a ring for an item
  collected, or an endless shimmer around one waiting), `heal_levelup` (a pillar of light, a
  double helix of ribbons and motes in a vortex, rings on the ground, a colour control),
  `marker_ping` (rings pulsing out along the ground under a beacon column) and `dust_puff`
  (a low burst of soft dust for footsteps and landings); the magic pack (EP4):
  `magic_projectile` (a glowing orb with ribbon trails and motes shed along its path),
  `magic_impact` (its burst at the hit: a flash, a ring, streaks splashing back, motes and
  wisps), `spell_charge` (motes and streaks drawn into a brightening core as rings close in on
  it, the intensity the charge) and `shield_bubble` (a sphere of drifting, twinkling points
  with a brighter rim and ripples flashing on its surface); the water pack (EP5): `fountain`
  (a jet of lit streaks and drops rising and raining back into its basin, splashes and rings
  where the heavy drops land, mist around it), `water_spray` (a hose or a broken pipe: a cone
  of streaks and drops along `+Z` that frays, falls and splashes on the ground, with a tilt
  control) and `splash` (a one-shot crown of drops, rings on the surface and a little mist,
  from a small drop to a big impact); the electric pack (EP8), made of jittered, branching
  beams: `lightning_arc` (a crackling, forking arc between the origin and a point along `+Z`,
  a white-hot core in a blue glow, sparks and a flickering light at both ends), `tesla_coil`
  (arcs leaping from one point upward and outward to new random directions many times a
  second, around a flickering ball that throws sparks) and `energy_tether` (a calm link along
  `+Z`: two strands wandering around the line, pulses travelling it, a soft glow); the
  weather and sky pack (EP14, SFX-246): `sandstorm_dust_devil` (a wandering funnel of lit
  dust wound up by a vortex, strands that show its spin, grit and scraps, on the GPU), `hail`
  (streaks falling fast; where they land a ball of ice bounces, rolls out and melts, with
  ice chips and a puff of frost), `lightning_strike` (one shot: a leader running down, a
  jagged forked bolt from the sky to the effect's origin, three strokes, a flash, a ring,
  sparks and smoke on the ground, two lights and an afterglow), `aurora` (two curtains of
  thin vertical rays hanging on slowly folding paths, bands of brightness travelling along
  them, their colours shifting along and over time) and `wind_gust_debris` (dust sheets,
  racing streaks of sand, hopping grit and tumbling leaves along one direction, in gusts,
  with a strength control). The four that loop start full (prewarm); the sci-fi pack (EP15,
  SFX-247), made for space: `warp_tunnel` (streaks rushing out of a point ahead and past the
  viewer, longer, faster and brighter with the intensity: a jump to warp; a glow and a star at
  the vanishing point; starts full), `vacuum_explosion` (one shot without air or gravity: a
  flash, a thin ring racing out in one plane, a sphere of sparks, glinting dust and tumbling
  mesh debris that neither slow nor fall, gas that swells and thins), `tractor_beam` (a cone of
  light to target 0 of its instance, rings travelling down it to the source, matter drawn
  along and motes gathered at the far end; the second preset that follows a target),
  `shield_hit` (one shot: a flash, sparks and a ripple of rings and flashing points over a
  patch of the shield's sphere, placed by the entity's position and its `+Y`, the radius a
  control) and `cloak_shimmer` (a body-sized volume that bends the picture behind it, the
  fourth preset with the `distortion` look, and with the intensity a shimmer of points,
  climbing rings and glints; starts full); the status effects pack (EP10, SFX-248), effects
  that sit on a character, the origin at its feet, each with a `height` and a `radius`
  control to fit another body per entity (`EffectControls`): `burning` (flames running up a
  body-sized box, tips that stream behind a body that moves, embers, a little dark smoke, a
  steady and a flickering light, a heat haze: the fifth preset with the `distortion` look),
  `poisoned` (sickly green bubbles rising along the body and bursting into droplets, drips
  that fall and leave rings on the ground, a low mist), `frozen` (frost mist sinking off the
  body, shard mesh crystals that cling to it and break off, frost and cold glints),
  `stunned` (five stars circling evenly in a tilted ring over the head, sparkles, a halo;
  starts full), `buff_aura` (a bright ring on the ground with lights circling on it, motes
  rising along the body, a light; starts full) and `debuff_aura` (a ring of shadow, rings of
  cold light closing in on the feet, motes winding down the body, a dark haze; starts full).
  What belongs to the character is in the effect's space and rides on it; what it sheds
  (flame tips, embers, smoke, drips, mist) is left to the world; the ambience pack (EP11,
  SFX-249), effects that are placed in a level and left running, often many times over, all
  six starting full: `torch_candle` (a small steady flame with a white-hot heart, a rare
  ember and one flickering light; a `size` control from a candle to a brazier that scales
  everything; on a torch that is carried the flame stays on the wick and leans back),
  `fireflies` (a few slow wandering points over a patch, each flashing in its own rhythm,
  two of them carrying a small light; an `area` control that keeps the patch as full),
  `steam_vent` (lit steam shot up in a burst every `interval` seconds with a spray of
  droplets, thinning and drifting, a thin hiss between; starts in mid-burst), `lava_embers`
  (embers that flicker and cool as they rise and fine ash over a patch of hot ground, on the
  GPU, a shifting glow, a light, a low heat haze: the sixth preset with the `distortion`
  look; an `area` control), `underwater_bubbles` (bubbles of many sizes wobbling up, the
  large ones faster, each gone at the surface a `depth` control sets, where it leaves a
  ring; a fizz at the source) and `marker_column` (a slim, see-through tube of soft light
  that shows a place, brighter at its foot and fading out toward its top, small motes
  rising in it slowly and evenly; the quiet one beside `marker_ping`; `height` and `width`
  controls). The flame's heart, the halos, the lights and the marker ride on their entity;
  embers, steam, fireflies and bubbles belong to the place.

### simple_effects_editor

- **`ctl quit` always gets its answer** (SFX-037): the editor exits only when the reply is
  written to its connection; before, the exit could win and `ctl quit` failed once in a while.
- **The guide travels with the binary** (REL2, SFX-250): `simple_effects_editor ctl guide` prints the
  agents' guide (`AGENTS.md`) without an editor or the repository; a test keeps the guide and
  `ctl --help` naming the same commands (`control::cli::COMMANDS`); the repository's root has an `AGENTS.md` for agents
  that read that name.
- **The effects folder of the place the editor starts in** (REL2, SFX-083): without
  `--effects-dir` the editor opens the library's presets when started inside its repository,
  else `./assets/effects` when there is one, else no folder; an installed editor no longer
  lists or saves into the package registry.
- Live tuning of any registered effect with egui: every parameter explained, a curve editor,
  undo and redo, a toolbar and dock, emitters added, duplicated, renamed and removed, named
  controls, a particle spreadsheet, timeline scrubbing (SE0, SE0b, SE2d, SE2n, SE2o, SE2s).
- Scenes: wire, a lit metal PBR scene with a live reflection probe, and a matte scene lit from
  one point for lit and mesh particles; bloom, tonemapping, exposure and anti-aliasing; stress
  copies and per-emitter cost (SE0c, SE4c+).
- A JSON-lines control server and CLI for agents (`--control`, `simple_effects_editor ctl`)
  (SE0d, SE2e).
- Export as RON or Rust; a baker for flipbook atlases and six-way lightmaps (SE2i, SE2k).
- Preview points for the targets a definition's vectors follow: the view settings
  `target0`..`target3` (`ctl view target0=X,Y,Z`), on every copy and in a seek; the follows
  themselves are parameters (`ctl set core.strip.to.follow=target0`) (SE22).

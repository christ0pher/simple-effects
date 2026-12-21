# Spec: simple_effects, the particle/VFX library

A **port addition** (asked by the user, 2026-10-28; unit SE0 of the simple-effects lane,
[docs/STATUS.md](STATUS.md); ADR
[0011](decisions/0011-simple-effects.md)): an open-source particle library of the port's own,
`simple_effects` (the core, no engine) and `bevy_simple_effects` (the Bevy adapter), licensed
MIT OR Apache-2.0. Nothing Freelancer-specific is in it; Freelancer's ALE effects become
extensions in `fl-fx` later. Retail has no such library, so these rules cite the C++ the library
stands next to and will later host: alchemy's ramps (the keyed curves an ALE property is), its
emitters' update (rate, bursts, the LOD curve, the sub-frame spacing of a frame's particles along
the emitter's path, the max-particles cap), its particle submission (start velocity plus the
emitter's), its cone and sphere emitters and its gravity and air fields. The rules say what this
library does; where it does the same as alchemy it is because the design is the same, not a port
(the ALE port in `fl-fx` will have its own rules with retail's numbers and float casts).

Oracle: `derived` throughout (the rules are the library's own definitions; the tests check them
directly). Presentation only: nothing here touches the session, the simulation, a replicated
component or SQL (ADR 0011).

SE0b (2026-10-28) adds authoring: the parameter list (SFX-023), checked loading (SFX-024),
curve edits (SFX-025), live definition swaps (SFX-026), an effect's light (SFX-027), export as
data and as Rust (SFX-028), and the editor, `simple_effects_editor` (SFX-029, SFX-030).

SE0c (2026-10-28) adds several lights per effect (SFX-031), every parameter explained
(SFX-032) with the definition's own notes (SFX-033), a live reflection probe that lets metal
reflect particles (SFX-034), and in the editor a frame-rate cap (SFX-035) and the probe and
explanations in its windows (SFX-036).

SE0d (2026-10-28) adds a control interface for agents: the editor's control server
(SFX-037), its command line and value forms (SFX-038), and the sources and watch stream of
applied actions (SFX-039).

SE0e (2026-10-28) makes an effect's light a list of light layers within a light budget
(SFX-040, SFX-044): lights shaped like an emitter, a spot along a cone (SFX-041), lights that
follow the particles along the emitter's axis (SFX-042), a light on every Nth particle
(SFX-043), smoothing over time (SFX-045), their files (SFX-046), the adapter's point and spot
lights and `thruster_flame`'s spot plus followers (SFX-047), and the editor's light gizmos
and light listing (SFX-048).

SE1 (2026-10-28) brings the curves up to what alchemy's ramps express, so FX2 can convert every
retail effect onto them: the rise/fall eases (SFX-049), Hermite keys with automatic
(Catmull-Rom) or explicit tangents (SFX-050), cubic Bézier keys (SFX-051), loop modes on both
ends (SFX-052), tangent edits and presets (SFX-053), a curve of curves' blend mode (SFX-054), a
sampling table for hot paths (SFX-055), their files (SFX-056) and the curve editor's handles,
loop selectors and `ctl` (SFX-057). The `retail_*` tests of `curve_modes.rs` compare them with a
transcription of alchemy_ramp.cpp's formulas.

SE1c (2026-10-28, the user's verdict "there should be a simple interface to simply change the
effects", after a colour edit on an inner curve of zero weight showed nothing) adds simple,
non-destructive modifiers on the effect and on each emitter (SFX-062..SFX-065), named controls
an effect declares (SFX-066), the definition an instance runs with them baked in, neutral values
the identity bit for bit (SFX-067), recolour tools for colour curves (SFX-068), the inner curves'
weights and the inner curve a curve of curves opens on (SFX-069), their files (SFX-070), the
editor's Simple panel (SFX-071), `ctl quick`, `reset` and `set quick.…` (SFX-072), the presets'
controls (SFX-073) and a green flame casting green light (SFX-074).

SE1d (2026-10-28) makes effects data files: named looks with their numbers as data
(SFX-075..SFX-077), checked files (SFX-078), effect files as Bevy assets with hot reload
(SFX-079, SFX-080), the built-in looks' material (SFX-081), the presets as files (SFX-082) and
the editor's files and their `ctl` commands (SFX-083..SFX-085).

SE2 (2026-10-29) adds emitter shapes and fields up to what alchemy's emitters and fields do, so
FX2 can convert every retail effect, plus the common ones of other engines: spheres and cones
with inner bounds and alchemy's linear sampling (SFX-086, SFX-087), box, disc or ring and line
shapes with an aim (SFX-088), mesh surfaces sampled by area, filled from a Bevy mesh (SFX-089),
emission by distance travelled (SFX-090), air (SFX-091), radial and vortex fields (SFX-092),
curl-noise turbulence and alchemy's jitter (SFX-093), collision planes, kill regions and
bounds (SFX-094), curves over particle speed (SFX-095), their parameters and files (SFX-096),
the editor's shape and field gizmos (SFX-097), alchemy's emitters and fields mapped onto them
(SFX-098) and the presets `smoke_trail` and `vortex` (SFX-099).

The editor's wiring (2026-10-29, the user's question "are all fields in the UI correctly
wired?") is one rule over every widget and every parameter (SFX-100).

The probe's cost (2026-10-29, the user's decision after the probe measured at about 267 % CPU
against 79 % without it): its faces take turns over `every_n_frames` frames, default 3, and a
flash in its reach renders the whole cube at once (SFX-101).

What is **not** covered (later units of the lane): ribbons and trails (SE3), mesh particles, child
effects and events (SE4), sorting and soft particles (SE5), collision with scene geometry (an
optional field behind a feature, never an Avian dependency in the core; SE2's planes are
analytic).

## The core (`crates/simple_effects`)

### SFX-001 A curve's value: clamped outside its keys, its segment's interpolation inside

- **Source:** src/alchemy/alchemy_ramp.cpp:397 FRampSingle::Eval
- **Oracle:** derived
- **Rule:** A curve has one or more keys `(t, value, interp)`. At `x` at or before the first
  key's time (and at a NaN `x`) its value is the first key's; at or after the last key's time
  the last key's; otherwise, with `k_i` the last key whose time is `<= x`, it is
  `lerp(k_i.value, k_i+1.value, s)` with `s = k_i.interp(t)`, `t = (x - k_i.t) / (k_i+1.t - k_i.t)`
  (`1` when the two times are equal). The interpolations: `Step` `s = 0`, `Linear` `s = t`,
  `EaseIn` `s = t²`, `EaseOut` `s = 1 - (1 - t)²`, `Smooth` `s = t²(3 - 2t)` (SE1 adds the
  rise/fall eases, Hermite and Bézier segments, SFX-049..SFX-051, and loop modes in place of
  the clamp, SFX-052; the clamp is the default `Clamp` loop).
- **Tests:** crates/simple_effects/tests/it/curves.rs

### SFX-002 Every interpolation stays within its segment's key values

- **Source:** src/alchemy/alchemy_ramp.cpp:397 FRampSingle::Eval
- **Oracle:** derived
- **Rule:** For every blending interpolation (all but `Hermite` and `Bezier`, which may
  overshoot: `Interp::is_blending`) and every `x` within the keys, a scalar curve's value lies in
  `[min(k_i, k_i+1), max(k_i, k_i+1)]` of the segment holding `x` (so in the keys' range); a
  vector curve per component. `lerp` clamps its result to that range so rounding never leaves it.
- **Tests:** crates/simple_effects/tests/it/curves.rs (proptest)

### SFX-003 Keys are sorted by time, stable for equal times

- **Source:** src/alchemy/alchemy_ramp.cpp:369 FRampSingle::AddKey
- **Oracle:** derived
- **Rule:** A curve's keys are sorted by time on construction; keys with equal times keep their
  given order (the later one's value is reached at that time). A curve needs one key at least and
  finite key times (construction panics otherwise).
- **Tests:** crates/simple_effects/tests/it/curves.rs

### SFX-004 A property is a constant, a curve over one input, or a curve of curves

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** derived
- **Rule:** `Prop::Const(v)` is `v`. `Prop::Curve { input, curve }` is `curve` at the input's
  value: `Intensity` and `Lod` from the instance's `Inputs`, `NodeAge` the instance's age after
  this update's `dt`, `ParticleAgeNorm` the particle's `age / lifetime` clamped to `[0, 1]` (`0`
  while a particle is being emitted), `Param(k)` `Inputs::params[k]` (`0` for `k >= 8`), `Speed`
  the particle's speed over its emitter's speed range (SFX-095). Emission-time properties (rate, lifetime, speed) are evaluated with `ParticleAgeNorm = 0`;
  size, colour and the custom channels per particle at every update.
- **Tests:** crates/simple_effects/tests/it/curves.rs

### SFX-005 A curve of curves blends its two inner curves around the outer value

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** derived
- **Rule:** A curve of curves holds inner curves keyed by outer values (sorted, stable). At
  `(outer, inner)`: at or before the first outer key (or a NaN outer) the first inner curve at
  `inner`; at or after the last the last one; otherwise the inner curves `A`, `B` at the keys
  around `outer` are evaluated at `inner` and blended linearly,
  `lerp(A(inner), B(inner), (outer - a) / (b - a))`. With `outer = Intensity` and
  `inner = ParticleAgeNorm` this is "a life curve per throttle".
- **Tests:** crates/simple_effects/tests/it/curves.rs

### SFX-006 An update's particles are spread over the update along the emitter's path

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** derived
- **Rule:** When an update of `dt` emits `n` particles from the continuous rate, particle
  `k` (`0..n`, in that order) is emitted at the fraction `f = (k + 1) / n` of the update: its
  emitter frame is the last update's frame blended to this one's by `f` (translation and scale
  linearly, rotation by slerp), and it is already `dt·(1 - f)` seconds old, moved along its start
  velocity for that long (fields do not act on that part). So the first particle of the update
  is the oldest and starts nearest the last frame; the last one is `0` s old at the current
  frame. The first update has no last frame: it uses the current one. A degenerate frame (a zero
  scale, whose rotation cannot be extracted) turns by the identity, so its particles stay finite.
- **Tests:** crates/simple_effects/tests/it/instance.rs, crates/simple_effects/tests/it/light_edges.rs

### SFX-007 The continuous rate carries its fraction and is scaled by the level of detail

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** derived
- **Rule:** Each update with `dt > 0` while the effect emits (no duration, or the instance's age
  before the update below it) owes `rate·lod·dt + owed` particles, `rate` the emitter's rate
  property (negative as `0`), `lod = clamp(Inputs::lod, 0, 1)` (NaN as `0`), `owed` the fraction
  left by the last update. The whole part is emitted (SFX-006, capped by SFX-009), the fraction is
  carried. An update with `dt = 0` emits nothing continuously.
- **Tests:** crates/simple_effects/tests/it/instance.rs

### SFX-008 Bursts fire when the instance's age passes their times

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** derived
- **Rule:** A burst `{time, count, repeat}` fires at `time` and, with a `repeat > 0`, at every
  `time + n·repeat` after it, each time the instance's age goes from `age0` to `age1` over an
  update with the firing time in `(age0, age1]` (`[age0, age1]` on the instance's first update, so
  a burst at `0` fires on it, even with `dt = 0`), never after the effect's duration. It emits
  `floor(count·lod)` particles at the current frame, each `age1 - time` seconds old. Bursts of an
  update come before its continuous particles.
- **Tests:** crates/simple_effects/tests/it/instance.rs

### SFX-009 An emitter never holds more than its capacity

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** derived
- **Rule:** An emitter's live particles never exceed its `capacity`: dead particles are removed
  before emitting, and an update emits at most the free room (the continuous particles beyond it
  are dropped, the owed fraction is kept; a burst stops at a full pool).
- **Tests:** crates/simple_effects/tests/it/instance.rs (proptest)

### SFX-010 Fields act on the velocity in order, then the particles move and age

- **Source:** src/alchemy/alchemy_fields.cpp:359 FxGravityField::ApplyFieldToVel, src/alchemy/alchemy_fields.cpp:463 FxAirField::ApplyFieldToVel
- **Oracle:** derived
- **Rule:** Each update with `dt > 0` first steps the live particles: for each particle, every
  field of the emitter in its order changes the velocity (`Gravity(g)`: `v += g·dt`;
  `LinearDrag(k)`: `v *= exp(-k·dt)`; SE2's velocity fields, SFX-091..SFX-093; `Custom`: its
  function with its parameters, the particle's position, velocity, age, lifetime and seed, and
  `dt`), then `position += v·dt` and `age += dt`, then the planes and kill regions in their
  order act on the move (SFX-094); then particles with `age >= lifetime` are removed (SFX-013).
  Particles are not physics bodies: nothing else moves them, and they collide only with the
  emitter's planes.
- **Tests:** crates/simple_effects/tests/it/instance.rs

### SFX-011 A new particle inherits a share of the emitter's velocity

- **Source:** src/alchemy/alchemy_emitters.cpp:517 FFxEmitterBase::SubmitParticle
- **Oracle:** derived
- **Rule:** A particle's start velocity is `dir·speed + v_e·inherit_velocity`: `dir` the
  shape's direction turned by the emitter frame's rotation (SFX-016), `speed` the speed property
  times `1 + speed_jitter·u` (`u` in `[-1, 1)`), `v_e` the emitter's velocity over the update,
  `(t1 - t0) / dt` of its translations (`0` on the first update and for `dt = 0`).
- **Tests:** crates/simple_effects/tests/it/instance.rs

### SFX-012 The same seed and updates give bit-identical batches

- **Source:** src/alchemy/alchemy_emitters.cpp:653 FxConeEmitter::EmitParticle
- **Oracle:** derived
- **Rule:** An instance's emitter `e` draws from its own PCG32 generator `Rng::new(seed, e)`,
  for each particle in a fixed order: the shape's samples, the lifetime jitter, the speed jitter,
  the rotation, the spin, the particle's seed. Two instances of one definition with the same seed
  given the same sequence of `(dt, inputs, transform)` produce bit-identical batches on one
  build; no wall clock or global state is read.
- **Tests:** crates/simple_effects/tests/it/instance.rs (proptest), crates/simple_effects/src/rng.rs

### SFX-013 Particles keep their emission order for their whole life

- **Source:** src/alchemy/alchemy_appearances.cpp:5635 FxParticleAppearance::EraseRecord
- **Oracle:** derived
- **Rule:** An emitter's particles are kept oldest first in emission order (an update's bursts,
  then its continuous particles in SFX-006's order). Removing dead particles shifts the later
  ones down and keeps their order (no swap-remove); a batch lists them in that order.
- **Tests:** crates/simple_effects/tests/it/instance.rs (proptest)

### SFX-014 A batch packs each live particle in the documented layout

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** After each update every emitter's `RenderBatch` holds its live particles, `count`
  of them, `4 + custom` `vec4<f32>`s each: `(position, age_norm)`, `(velocity, size)`, `color`,
  `(rotation, age, lifetime, seed bits)`, then the custom channels in declaration order (at most
  4). `rotation = rotation0 + spin·age`; size, colour and the channels are the properties at the
  particle's `ParticleAgeNorm` (SFX-004). `bounds` is the box of what the particles draw (SFX-174, amended in SE10: once the positions'
  box grown by half the size).
- **Tests:** crates/simple_effects/tests/it/instance.rs

### SFX-015 The WESL module of a layout reads the same fields

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `batch::wesl_module(name, custom, accessor)` writes a WESL module with
  `struct <name>` (the standard fields in SFX-014's order, then one `vec4<f32>` per custom
  channel by name), `const <NAME>_STRIDE` (vec4s per particle) and `fn load_<name>(i: u32)`,
  which reads vec4 `k` of particle `i` through `accessor`; `seed` is `bitcast<u32>` of the fourth
  vec4's `w`. Names become WGSL identifiers (other characters `_`).
- **Tests:** crates/simple_effects/tests/it/instance.rs, crates/bevy_simple_effects/tests/it/registry.rs

### SFX-016 Shapes: point, sphere and cone (SE2: SFX-086..SFX-089)

- **Source:** src/alchemy/alchemy_emitters.cpp:653 FxConeEmitter::EmitParticle, src/alchemy/alchemy_emitters.cpp:829 FxSphereEmitter::EmitParticle
- **Oracle:** derived
- **Rule:** In the emitter's local space: `Point` starts at the origin in a direction uniform
  on the sphere; `Sphere { radius, surface }` at `dir·r` (`r = radius` on the surface, else
  `radius·∛u`) moving along `dir`; `Cone { half_angle, radius }` from a point uniform in the
  disc of `radius` in the XY plane, in a direction uniform over the spherical cap of `half_angle`
  around `-Z`. The point is placed by the emitter frame (offset, scale, rotation, translation),
  the direction turned by its rotation.
- **Tests:** crates/simple_effects/tests/it/instance.rs

## The Bevy adapter (`crates/bevy_simple_effects`)

### SFX-017 A `ParticleEffect` makes one draw entity per emitter

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:177 FFxEffectLibrary::CreateEffect, src/alchemy/alchemy_effectobject.cpp:655 FFxEffectObject::InstantiateNodesFromArchetype
- **Oracle:** derived
- **Rule:** Inserting `ParticleEffect { name, seed }` on an entity (it requires
  `EffectInputs` and `Transform`) builds an `EffectInstance` of the registered effect `name`
  with `seed` (an unknown name: a warning, no instance, no draws, until an effect of that name
  is registered: then it is built as if inserted) and one root entity per emitter
  in definition order, `EmitterDrawOf` the effect (`EmitterDraws`, linked: despawning the effect
  despawns them). Inserting it again (a new name or seed, or the same for a restart) replaces
  the instance and the draws.
- **Tests:** crates/bevy_simple_effects/tests/it/headless.rs

### SFX-018 Effects update once per frame in `PostUpdate` after transforms

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter, src/alchemy/alchemy_genericfx.cpp:1572 FGenericFxObjectBase::UpdateListAppearance
- **Oracle:** derived
- **Rule:** `SimpleEffectsSystems::Update` runs in `PostUpdate` after
  `TransformSystems::Propagate`: every instance is updated with the frame's `Time` delta (Bevy's
  virtual time, so its pause and relative speed apply), its `EffectInputs` and its entity's
  `GlobalTransform` (the instances on Bevy's task pool, several at a time: no instance reads
  another, so the result is that of updating them one after the other; SE7); then each draw
  entity's `EmitterDraw::live` is its emitter's count. In
  `SimpleEffectsSystems::Upload` after it (and before Bevy's `AssetEventSystems`, so the frame's
  extraction carries the frame's batches), a rendering app writes each batch to its draw's
  buffer. (Amended by SFX-283: there, after the GPU frames and before Bevy's
  `VisibilityPropagate`, the draws that draw nothing sleep: hidden, not uploaded. Amended by SFX-293: an
  effect with `EffectIdle` is not updated.)
- **Tests:** crates/bevy_simple_effects/tests/it/headless.rs

### SFX-019 Each emitter draws its capacity of camera-facing quads from a storage buffer

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** (Amended by SFX-154: the mesh has the quads its live particles need, the buffer is
  made uninitialized; by SFX-351: the draws simulated on the CPU share one buffer, where the
  header and particles described here start at the draw's base instead of `vec4` 0.) A draw entity has a mesh of `capacity.next_power_of_two()` quads (positions
  `(corner.x, corner.y, particle index)`, six `u32` indices per quad), identity `Transform`
  (particles are in world space), no frustum culling, no shadows, and a material whose binding 90
  is a storage buffer: vec4 0 holds the live count (`bitcast<f32>` of the `u32`), then the batch
  (SFX-014). The buffer keeps its size (`1 + capacity·stride` vec4s), so it is written in place.
  The vertex shader collapses quads at indices `>= count` and builds the others facing the camera
  (`Facing::Camera`, turned by the rotation) or stretched along the velocity
  (`Facing::Velocity`). The default material is unlit, `AlphaMode::Add`, no depth write, its
  colour unclamped (HDR, bloom). (Amended by SFX-283, SFX-284: a draw with nothing to draw is
  hidden, so it costs no draw call, and its buffer is not written until it wakes.)
- **Tests:** crates/bevy_simple_effects/tests/it/gpu.rs (`FL_GPU_TESTS=1`)

### SFX-020 A custom particle shader is a `MaterialExtension` over `ParticleBase`

- **Source:** src/alchemy/alchemy_material.cpp:236 FALMaterial::ApplyDefaultRenderPipelineState
- **Oracle:** derived
- **Rule:** An emitter's material is `ParticleBase` or `ExtendedMaterial<ParticleBase, E>`:
  the base keeps bindings 90 (particles) and 91 (`ParticleParams`: stride, facing, blend,
  stretch) and its vertex shader; `E` owns bindings 0..=89 and replaces the fragment shader,
  importing `bevy_simple_effects::particle` (`ParticleVertexOutput`, `particle_vec4`,
  `particle_custom`, `particle_seed`, `particle_hash01`, `particle_output`). `particle_output`
  applies the blend: additive `(rgb·a, 0)`, premultiplied `(rgb·a, a)`, alpha `(rgb, a)`.
- **Tests:** crates/bevy_simple_effects/tests/it/gpu.rs (`FL_GPU_TESTS=1`)

### SFX-021 Effects are registered by name, one file each

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:93 FFxEffectLibrary::InsertArchetype, src/alchemy/alchemy_effectlibrary.cpp:348 FFxEffectLibrary::FindByHash
- **Oracle:** derived
- **Rule:** `EffectRegistry` maps names to an `EffectDef` and one material maker per emitter;
  its names list in name order. `SimpleEffectsPlugin` registers the built-in effects (SE1d:
  from their files, SFX-082); apps add their own with `register_effect` or from files
  (SFX-079).
  Registering a name again replaces it. A material maker of an emitter that has none falls back
  to the default material.
- **Tests:** crates/bevy_simple_effects/tests/it/registry.rs

### SFX-022 `thruster_flame`: intensity scales emission, length and brightness

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** derived
- **Rule:** The built-in `thruster_flame` has two emitters, `core` and `glow`, streaming along
  the emitter's `-Z` and inheriting all of its velocity. Its rate, speed, lifetime (so the
  plume's length), size and brightness rise with `intensity` (`0..=1`, a throttle) through
  curves of curves (intensity outer, particle age inner); its colour goes from a hot white-blue at
  the nozzle to orange and transparent at the tail. At a higher intensity more particles are
  live after the same frames; at `0` a small pilot flame remains. Its fragment shader is its own
  (`thruster_flame.wesl`: a soft radial falloff with a flicker from the particle's seed and age,
  and the `heat` custom channel; from SE1d the `flame` look, SFX-081). Amended by SFX-245
  (SE18): a third emitter, `haze`, follows them (the distortion look: it draws no colour and
  bends the picture behind the plume), with its control `haze`.
- **Tests:** crates/bevy_simple_effects/tests/it/headless.rs, crates/bevy_simple_effects/tests/it/gpu.rs

## Authoring (SE0b)

### SFX-023 Every editable value of a definition is a named parameter

- **Source:** src/alchemy/alchemy_ramp.cpp:471 FRampSingle::SetKeyValue, src/alchemy/alchemy_ramp.cpp:485 FRampSingle::SetMode
- **Oracle:** derived
- **Rule:** `param::params(def)` lists, in a fixed order (`effect.duration`, `effect.lights`,
  `effect.light_budget`, each light layer's values `lights[i].…` (SFX-040), then each emitter's by its name: offset, shape, rate, bursts,
  capacity, lifetime and jitter, speed, jitter and inherited share, size, colour, rotation and
  spin, fields, custom channels, facing and blend), every number, choice and list length of the
  definition, each with a unique path, its emitter, its property (group), a kind (float with a
  suggested range, integer with a minimum, toggle, choice of names) and its value. A property
  at `p` has `p.kind` (const/curve/curve2), a constant `p` or `p.x…`/`p.r…`, a curve `p.input`,
  `p.keys`, `p.keys[i].t`, `p.keys[i].value[.c]`, `p.keys[i].interp`, a curve of curves
  `p.outer`, `p.inner`, `p.curves`, `p.curves[j].at` and its keys. `param::set(def, path, v)`
  changes that value and nothing else: a float as given (a non-finite one refused), a key's time
  or an outer key clamped between its neighbours' (the order and indices stay), an integer
  rounded half away from zero and at least its minimum (a list's length, and any integer
  whose maximum is hard, at most its maximum; amended by SE29, SFX-271: a non-finite one
  refused, it was read as the minimum or the largest), a toggle on for
  non-zero, a choice by its rounded index (out of range refused; a custom field cannot be
  chosen). Structural parameters (kinds, list lengths, shape, facing, the light toggle) reshape
  the definition: a constant becomes a curve of two equal keys over its default input (the
  intensity for emission values and the light, the particle's age for size, colour and custom
  channels), a curve a curve of curves of two copies, and back (the first inner curve, the first
  key); a longer key list gets a key in the middle of its last segment, on the curve; a shorter
  one loses its last keys (one stays). An unknown path or a refused value changes nothing.
  `param::props_mut(def)` hands out every property in the same order to edit in place.
- **Tests:** crates/simple_effects/tests/it/authoring.rs

### SFX-024 Curves and definitions read from data are checked

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** `Curve::try_new` and `Curve2::try_new` return `CurveError::Empty` for no keys
  (inner curves) and `CurveError::NonFiniteTime { index }` for a non-finite time (outer key);
  otherwise they sort stably, as `new` does (which panics on the same errors). Deserialising a
  curve (a list of keys; a curve of curves a list of `(outer, curve)`) goes through `try_new`. A
  key's interpolation, an appearance's blend, a definition's duration and light may be left out
  (`Linear`, `Add`, none). `param::validate(def)` lists every problem: a non-finite parameter,
  an emitter name empty, repeated or reserved (`effect`, `light`, `lights`, and from SE1c
  `quick` and `control`, the prefixes of SFX-066/SFX-072), a capacity outside `1..=2^20`, more
  than four custom channels or a repeated or empty channel name, a burst repeat not positive, a
  negative duration. `io::from_ron` (feature `ron`) parses and then validates; either failure is
  an error, never a panic.
- **Tests:** crates/simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/authoring.rs

### SFX-025 Curve edits keep the keys sorted

- **Source:** src/alchemy/alchemy_ramp.cpp:462 FRampSingle::SetKeyTime, src/alchemy/alchemy_ramp.cpp:379 FRampSingle::RemoveKey, src/alchemy/alchemy_ramp.cpp:369 FRampSingle::AddKey
- **Oracle:** derived
- **Rule:** `Curve::insert_key(t, value, interp)` puts a key after the keys with a time at most
  `t` and returns its index (`None` for a non-finite `t` or past 64 keys);
  `insert_key_on_curve(t)` adds the curve's value at `t` with the interpolation of the segment
  it splits. `move_key(i, t, value)` takes key `i` out, gives it `t` (a non-finite `t` keeps the
  old time) and `value`, and puts it back after the keys whose time is at most `t`, returning its
  new index, so a key dragged past a neighbour swaps with it. `remove_key(i)` removes a key but
  never the last one. `set_interp(i, interp)` sets the interpolation of the segment that starts
  at key `i`. `Curve2` has the same for its inner curves (`insert_curve`, `move_curve`,
  `remove_curve`, `curve_mut`). After any sequence of edits a curve has at least one key, its
  times finite and sorted.
- **Tests:** crates/simple_effects/tests/it/authoring.rs (proptest), crates/simple_effects_editor/tests/it/model.rs (proptest)

### SFX-026 A changed definition reaches the running effects

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:93 FFxEffectLibrary::InsertArchetype
- **Oracle:** derived
- **Rule:** `EffectInstance::set_def(def)` keeps the particles, generators, owed fractions, age
  and last frame when `def` has the instance's layout (`EffectDef::same_layout`: as many
  emitters, each with its capacity and number of custom channels) and returns `true`; otherwise
  the instance starts afresh with the same seed and it returns `false`. In the adapter, when the
  `EffectRegistry` changed, every effect whose registered definition is not the one it runs takes
  it before the frame's update: kept as above when its draws fit (`draws_fit`: the same layout,
  each emitter's appearance, a light in both or neither; from SE1d each emitter's look by name,
  a changed appearance remaking the draw's material, SFX-079), else built anew as a re-insert of
  its `ParticleEffect` (new draws and light, the old despawned).
- **Tests:** crates/simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/authoring.rs

### SFX-027 An effect's light is a point light driven by its inputs

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** derived
- **Rule:** A definition's optional `LightDef { offset, color, intensity, range }` (properties,
  evaluated with `ParticleAgeNorm = 0`) gives the instance a `LightSample` after each update: the
  offset through the update's transform, the colour, the intensity in lumens (negative as `0`;
  `0` once the instance is finished) and the range (negative as `0`); none without a light or
  before the first update. The adapter spawns one `PointLight` per effect with a light
  (`EffectLightOf`/`EffectLights`, linked: despawned with the effect, no shadow maps), dark until
  the first update, then each frame after the update at the sample with its colour, range and
  intensity times `EffectLightSettings::scale` (or `0` when disabled). (SE0e: the light is
  the first of the definition's light layers, `EffectDef::lights`, SFX-040; `thruster_flame`'s
  lights are SFX-047's.) (Amended by SFX-285: a dark light, or one of an effect not shown, is
  hidden.)
- **Tests:** crates/simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/gpu.rs (`FL_GPU_TESTS=1`)

### SFX-028 A definition exports as RON and as Rust, and reads back the same

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:202 FFxEffectLibrary::SaveAle
- **Oracle:** derived
- **Rule:** `io::to_ron(def)` writes pretty RON (struct names, four-space indent); its lines
  end with `\n` on every platform, so a saved file is the same bytes wherever it is written
  (amended 2026-11-29: the line end was the RON writer's default, `\r\n` on Windows, and the
  packs' saved-file tests failed there); `io::emitter_to_ron` writes an emitter the same way. A
  custom field cannot be written (an error). `io::from_ron(io::to_ron(def)) == def` for every valid
  definition. `codegen::to_rust(def)` writes `pub fn def() -> EffectDef { … }` as struct
  literals (curves as `Curve::new(vec![Key::with(t, v, interp), …])`), every `f32` as a literal
  that reads back to its bits (`f32::NAN`, `f32::INFINITY` for those), a custom field as a
  comment; with `codegen::IMPORTS` in scope it compiles and returns a definition equal to `def`
  (the flame's snippet is checked in and compiled by the adapter's tests).
- **Tests:** crates/simple_effects/tests/it/authoring.rs (proptest), crates/bevy_simple_effects/tests/it/authoring.rs, crates/simple_effects_editor/tests/it/model.rs

### SFX-029 The editor's core applies actions to plain state and returns effects

- **Source:** src/alchemy/alchemy_ramp.cpp:462 FRampSingle::SetKeyTime, src/alchemy/alchemy_effectlibrary.cpp:202 FFxEffectLibrary::SaveAle
- **Oracle:** derived
- **Rule:** `simple_effects_editor::model` has no egui, ECS or I/O. `EditorState` holds the
  library of definitions, the selected effect and its working definition, the selected emitter,
  parameter, curve, inner curve and key, the inputs, time, view, light, render and stress
  settings, and the undo and redo stacks. `update(state, action)` applies one `EditorAction` and
  returns `Effect`s: an edit of the working definition (a parameter, SFX-023; a key added, moved,
  deleted, its interpolation, a picked colour `rgb·hdr` with alpha; an inner curve added, moved,
  removed, SFX-025) is remembered for undo (consecutive edits of one key or parameter are one
  step), stored in the library and returned as `Register(def)`; a refused edit changes nothing
  and sets the message. Selecting an effect returns `Rebuild`; the view and light `ApplyScene`;
  the render settings `ApplyRender` (non-finite numbers kept, colours clamped); the copies
  `SetCopies` (`1..=1024`); `Export` the two texts as `WriteFiles` (`NAME.ron`, `NAME.rs` in the
  export directory, SFX-028); `Load` `ReadFiles`, and the texts handed back (`Loaded`) are
  parsed and checked (SFX-024), registered and the last one selected. Undo and redo walk the
  stack and register; with an empty stack they are refused (`nothing to undo`/`nothing to
  redo`, nothing changed). A `SetParam` marks its parameter as the selected one only when it
  applied (a refused one keeps the selection). Revert returns to the definition as first
  registered or loaded. The shell
  (the egui windows, the keys and `apply_actions`, the one system that runs actions through the
  core) performs the effects: the registry, files, the camera's components, the copies.
- **Tests:** crates/simple_effects_editor/tests/it/model.rs (proptest), crates/simple_effects_editor/tests/it/shell.rs

### SFX-030 The editor's command line, scene and windows

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** `simple_effects_editor` (and `simple_effects_editor::run` with the app's own
  effects) takes the flags of `config::HELP`: the effect, loads, `--set PATH=VALUE` edits, the
  selected emitter, curve and key, inputs, seed, motion, `--scene wire|pbr`, the light and its
  scale, bloom (on, intensity, threshold, softness, composite), tonemapping, exposure,
  background, anti-aliasing, copies, export directory and `--export`, the camera
  (`--camera`, `--look-at`, `--fov`: SFX-318, amended by ED2), and the fixed-frame
  offscreen screenshots of SE0. `--emitter` names an emitter of the shown effect after the
  loads (the loaded one's with `--load`; `EditorAction::SelectEmitterNamed`). Refused: `--frames
  0`, a `--size` side outside `1..=16384`, a non-finite `--intensity`, `--lod`, `--param` or
  `--light-scale` (intensity and LOD clamped to `0..1`). `StepFrames(n)` runs `n` frames, then
  pauses; `--frames N` ends every run, a headless one too (after an `--export`). The wire view
  is the grid and gizmos; the PBR view adds a
  metallic floor, a chrome sphere and a hull at the emitter, a sun and a hemispherical
  environment light, lit by the effect's light (SFX-027). The windows show the effect's
  parameters (SFX-023), the curve editor (SFX-025, with a gradient and colour picker for colours
  and a live marker at the input's value), FPS and frame time (Bevy's frame time diagnostics),
  the live particles, draws and copies, and the scene and render settings.
- **Tests:** crates/simple_effects_editor/tests/it/config.rs, crates/simple_effects_editor/tests/it/shell.rs, crates/simple_effects_editor/tests/it/model.rs, crates/simple_effects_editor/tests/it/gpu.rs (`FL_GPU_TESTS=1`)

## Lights, explanations and reflections (SE0c)

### SFX-031 An effect's light is several lights along its axis or on its particles

- **Source:** src/freelancer/Client/engine_light.cpp:306 EngineLightSetPosition FUN_00410ef0, src/freelancer/Client/engine_light.cpp:1151 EngineLightApplyList FUN_004102c0
- **Oracle:** derived
- **Rule:** `LightDef` has `count` (`1..=MAX_LIGHTS` = 16; a data file without it: 1) and
  `spread` (without it: `Point`). After each update an instance has `n = clamp(count, 1, 16)`
  `LightSample`s (`lights()`; `light()` is the first), each with `1/n` of the intensity:
  `Point` all at the offset (SFX-027); `Axis { length }` light `k` at
  `offset + (0, 0, -L·u)` through the update's transform, `u = k / (n - 1)` (`0` for one light),
  `L = max(length(inputs), 0)`, its colour, intensity and range evaluated with
  `ParticleAgeNorm = u`; `Particles { emitter }` light `k` at the live particle
  `i = min(floor((k + 0.5)·live / n), live - 1)` of that emitter, evaluated at its age, its
  colour the light's colour times the particle colour's RGB over its largest component (zero for
  black), its intensity times the particle's alpha clamped to `0..1`, the colour and alpha as
  packed in the batch (SFX-014, so SFX-117's wave and SFX-120/121's tints follow); without a live particle
  (or emitter) every light is dark at the offset. `EffectDef::light_count` is `n` (0 without a
  light). Parameters (SE0e: of layer `i`, `lights[i].…`) `light.count` (integer `1..=16`), `light.spread` (`point`/`axis`/
  `particles`, structural: `axis` starts with a constant length 2, `particles` with emitter 0),
  `light.spread.length` (a property, default input the intensity) and `light.spread.emitter`
  (integer, at most the last emitter); `validate` refuses a count outside `1..=16` and a
  particles emitter that does not exist. The adapter spawns `n` point lights (`EffectLights` in
  sample order) and a definition with another count rebuilds the effect (`draws_fit`).
  (SE0c's `thruster_flame` had four lights along its plume; SE0e replaces them, SFX-047.)
- **Tests:** crates/simple_effects/tests/it/explain.rs, crates/bevy_simple_effects/tests/it/authoring.rs

### SFX-032 Every parameter is explained: title, description, unit, typical range

- **Source:** src/alchemy/alchemy_ramp.cpp:485 FRampSingle::SetMode, src/alchemy/alchemy_ramp.cpp:471 FRampSingle::SetKeyValue
- **Oracle:** derived
- **Rule:** Every `Param` of `param::params` has a non-empty `title` (readable, no path
  indices: `Rate`, `Colour · key 1 (alpha)`, `Size · curve 1 key 0 at`, `Custom `heat` (red)`),
  a non-empty `description` (what the value is and does: the property's text from
  `doc::base`, plus its part's: kind, input, outer and inner input, keys, inner curves, a key's
  place, value or interpolation), a `unit` (the property's for values: `particles/s`, `s`,
  `units/s`, `rad`, `linear RGBA`, `lm`, `units/s²`, `1/s`, …; a key's time and an outer key in
  the unit of the input the curve reads: `0..1`, `s`, `fraction of life`; empty for choices) and
  a `typical` range (the kind's suggested range; none for toggles and choices). `doc::input`
  explains each input a curve can read (intensity, LOD, effect age, particle age, app
  parameters). The editor shows a parameter's title as its label, its explanation, unit, range
  and path when hovered, and with the descriptions shown (`--docs`, `D`, the `explain
  parameters` toggle) under it.
- **Tests:** crates/simple_effects/tests/it/explain.rs, crates/simple_effects_editor/tests/it/model.rs

### SFX-033 A definition carries its own notes, exported and read back

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:202 FFxEffectLibrary::SaveAle, src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** `EffectDef`, `EmitterDef` and `CustomChannel` have a `description` (empty for
  none; `describe`, `describe_channel`). A custom channel's description is the `note` of every
  parameter of that channel. RON writes a description only when it is not empty and reads a
  missing one as empty; the Rust snippet writes each (`String::new()` when empty);
  `from_ron(to_ron(def)) == def` and the snippet builds `def` with any descriptions.
  `thruster_flame` explains itself, `core` (the white-hot jet), `glow` (the soft halo) and what
  their `heat` channel drives in `thruster_flame.wesl` (the falloff's sharpness and the white
  centre).
- **Tests:** crates/simple_effects/tests/it/explain.rs (proptest), crates/bevy_simple_effects/tests/it/authoring.rs

### SFX-034 A reflection probe lets nearby metal reflect an effect's particles

- **Source:** src/flmaterials/MaterialImpl.cpp:3704 FMaterialImpl::BindEnvMap, src/freelancer/Client/engine_light.cpp:1151 EngineLightApplyList FUN_004102c0
- **Oracle:** derived
- **Rule:** `EffectReflectionProbe` on an effect entity (immutable: re-inserted it is rebuilt,
  removed its parts are despawned; inserted once the app runs) makes, related by
  `ReflectionProbeOf` (`ReflectionProbeParts`, despawned with the effect), one `EffectProbe`
  entity (six face images and a six-layer cube of `face_size()` texels, `Rgba16Float`; a
  `LightProbe` scaled to `extent` with Bevy's `GeneratedEnvironmentMapLight` of the cube at
  `light_intensity() = max(intensity, 0) / exposure(exposure_ev100)`, parallax correction to its
  box or none) and six `EffectProbeCamera`s (order −40, 90° square, `near`/`far`, `layers`,
  HDR, no tonemapping, no MSAA, the exposure, the clear colour), one per cube face in wgpu's
  layer order. `face_size` is `resolution` clamped to `32..=2048` and rounded up to a power of
  two. Each frame, in `PostUpdate` before transform propagation and Bevy's camera update, the
  probe and its cameras move to the anchor's centre (`Effect(offset)`: the effect's last
  global transform applied to `offset`; `World(p)`: `p`), the cameras of the frame's faces
  render (SFX-101), and after they drew the render world copies those faces into the cube's
  layers. A headless app
  makes no parts. With the probe a mirror sphere next to the flame (its light off, no ambient)
  is brighter on its side facing the flame than without.
- **Tests:** crates/bevy_simple_effects/tests/it/probe.rs, crates/bevy_simple_effects/tests/it/gpu.rs (`FL_GPU_TESTS=1`)

### SFX-035 The editor's window holds a frame-rate cap

- **Source:** src/freelancer/Client/client_timing.cpp:48 TickFrameTimer FUN_0042d770
- **Oracle:** derived
- **Rule:** The editor's window has no vsync (`PresentMode::AutoNoVsync`) and a cap of 30, 60
  (default), 120 or uncapped (`--fps`, the View window, `F`; `EditorAction::SetFps` →
  `Effect::ApplyFps`). The last system of a frame asks `FrameLimiter::deadline(now)`: the last
  deadline plus the period, or `now` on the first frame, after a new period and when more than a
  period behind; never before `now`; none uncapped. It sleeps to 1.5 ms before the deadline,
  then spins to it (`std::time` only). Offscreen, fixed-frame and headless runs are not limited
  (their clock is manual or the schedule runner's); a controlled offscreen run without
  `--frames` is paced at 60 Hz of wall time. The View window shows the measured FPS over the
  target. (Retail busy-waits with `Sleep(1)` to its own cap of 200; the editor is not retail.)
- **Tests:** crates/simple_effects_editor/tests/it/fps.rs, crates/simple_effects_editor/tests/it/model.rs

### SFX-036 The editor's lit scene has the probe on the chrome sphere

- **Source:** src/flmaterials/MaterialImpl.cpp:3704 FMaterialImpl::BindEnvMap
- **Oracle:** derived
- **Rule:** In the PBR scene with the probe on (`--probe`, the View window, `P`;
  `EditorAction::SetProbe`, `ToggleProbe`, settings sanitised: resolution a power of two in
  `32..=2048`, `1..=60` frames, a positive near and a far beyond it, an extent of at least
  `0.1`, non-finite numbers kept), copy 0 has an `EffectReflectionProbe` of the settings,
  anchored on the chrome sphere (or, following the flame, `along` down its plume), with the
  camera's exposure and background; it is inserted again only when those change, and removed
  in the wire scene or when off. The probe sees layer 0; the hull is on layer 1 (the main
  camera sees both), so the probe never sees the host it would sit in. The probe's cameras get
  the scene's environment map as skybox and light, so the cube holds the sky. Thruster_flame in
  the PBR scene shows both the probe and its four lights.
- **Tests:** crates/simple_effects_editor/tests/it/shell.rs, crates/simple_effects_editor/tests/it/model.rs

## The control interface (SE0d)

### SFX-037 The editor serves JSON lines and runs them through its core

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:202 FFxEffectLibrary::SaveAle, src/alchemy/alchemy_ramp.cpp:471 FRampSingle::SetKeyValue
- **Oracle:** derived
- **Rule:** `--control ADDR` (port 0 picks one) binds a TCP listener and prints
  `{"event":"listening","addr":"HOST:PORT"}` as the first stdout line (an address it cannot
  bind: an error line and exit code 2). Each connection sends one request per line
  (`{"cmd":…}`, `control::protocol::Request`) and gets one reply line (a malformed line: an
  error reply, the connection stays). Requests run between frames: in `Update` before the
  editor's actions, `control::protocol::plan` answers read-only requests at once (`status`,
  `effects`, `params`, `get`, `view` without settings, `curve … get`, `schema`) and plans the
  others against the state, checking them on a copy so a request that cannot apply is an error
  reply and changes nothing; `apply_actions` checks a plan's actions again on a copy of the state as
  the frame's user actions and earlier requests left it (a refusal: an error reply, nothing
  changed), then runs them through `model::update` and the shell's effects (the path the windows use), then
  replies `{"ok":true,"changed":…}` plus what the request asks (`values`, `curve`, `message`),
  or the first refusal. `step N` (`1..=100000`) runs `StepFrames(N)` and replies after the N
  frames with the effect's age; `screenshot` saves the next frame (offscreen or windowed; a
  headless editor refuses); `act` takes any `EditorAction` in its JSON form (serde, snake case,
  externally tagged; `schema` lists them all, `wrote` and `loaded` refused); `quit` replies and
  exits, in this order: the editor exits only when the connection has written the reply
  (`ControlServer::reply_written`, which waits at most `server::QUIT_REPLY_WAIT`, 2 s, for a
  client that left), so `ctl quit` never sees its connection end without the answer (amended
  2026-11-29: the reply raced the exit and was lost once on Linux in CI). `--headless` runs the core, the effects' simulation and the server without rendering;
  a controlled offscreen run lasts until `quit`. A request line is at most
  `server::MAX_LINE` (1 MiB): a longer one is skipped to its end with an error reply and the
  connection stays (`server::read_line`, which never holds more than the limit).
- **Tests:** crates/simple_effects_editor/tests/it/control.rs, crates/simple_effects_editor/tests/it/control_tcp.rs (the screenshot `FL_GPU_TESTS=1`)

### SFX-038 `ctl` and the forms of `set` and `view`

- **Source:** src/alchemy/alchemy_ramp.cpp:485 FRampSingle::SetMode
- **Oracle:** derived
- **Rule:** `simple_effects_editor ctl [--addr A] COMMAND …` (the address from `--addr` or
  `SFX_CONTROL`) builds the request (`control::cli::request`, pure; relative paths made
  absolute against its working directory), sends it, prints the reply lines and exits `0` when
  the reply is ok, `1` otherwise (also for a bad command line, no address or no connection, with
  an `{"ok":false,…}` line). `set PATH=VALUE…` applies its pairs in order or none: each value is
  a JSON number, a choice's name, `on`/`off`/`true`/`false` for a toggle, or a number as text;
  each pair is checked against the state the earlier pairs left (a structural pair reshapes the
  list for the next). `view KEY=VALUE…` sets the view (scene, light, probe settings, bloom,
  tonemapping, exposure, background, anti-aliasing, fps, copies, time scale, motion, windows,
  descriptions), every value checked first (no choice outside its names, a probe resolution a
  power of two in `32..=2048`, copies `1..=1024`, …), then one action per setting group.
  `curve PATH …` edits a property's curve by path (`EditorAction::EditCurve`) without touching
  the curve editor's selection.
  **A reply line has a limit** (amended 2026-11-30: `ctl` read its reply lines without one,
  so an endless line from whatever it had connected to grew its memory without end). `ctl`
  reads each reply line, the first and every line of a `watch`, with `cli::reply_line`: at
  most `cli::MAX_REPLY_LINE` bytes (64 MiB) without the line end. A longer line ends `ctl`
  with the one line `{"ok":false,"error":…}` whose error names the limit in bytes
  (`cli::too_long`) and the exit code `1`; nothing of that line is printed or read as a
  reply, lines before it (a `watch`'s) stay printed. `reply_line` is the server's
  `read_line` (SFX-037) over at most the limit and a line end's two bytes, so `ctl` never
  holds more than that and does not wait for the end of a line that may have none.
  The limit is not the server's `MAX_LINE`: `params` of a large effect is longer than a
  request line may be. It stands far above what the editor sends, and tests hold that:
  sixteen times the largest reply whose length no count of the caller's sets (`schema`,
  `effects`, `list`, and for every shipped preset `params`, `get --ron`, `quick`, `status`,
  `lights`, `text`, the default page of `particles`, the reply to showing it and the
  `watch` lines of showing and of applying it) is within the limit, and so is eight times
  every shipped preset's whole particle list four seconds after its start (`particles` with
  a `--limit` above the count; such a list is as long as the caller asks, and a longer one
  comes in pages, `--limit` and `--offset`). Measured on 2026-11-30: `params` of the
  largest preset 1.25 MB, the largest whole particle list 4.3 MB.
- **Tests:** crates/simple_effects_editor/tests/it/control.rs, crates/simple_effects_editor/tests/it/control_tcp.rs

### SFX-039 Every applied action has a source and can be watched

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:93 FFxEffectLibrary::InsertArchetype
- **Oracle:** derived
- **Rule:** Every action `apply_actions` runs is tagged with its `Source`: `user` (the windows,
  the keys, the command line's start actions, `Actions::send`) or `agent` (the control server);
  a result the shell hands back (a write's outcome, a file's text) takes its action's source.
  `watch [--source user|agent|all] [--count N]` replies `{"ok":true,"watching":…}`, then one
  line per applied action of that source: `{"event":"action","frame":F,"source":…,"action":…,
  "changed":{…}}`, `changed` the difference of the state's snapshots around the action (every
  parameter by path, `view.<key>` for the view, the effect, inputs, pause, seed, emitter, dirty;
  new or changed keys with their new values, removed ones `null`); numbers with their shortest
  decimals. With a count the stream ends after it (the server closes its writing side, so
  the client reads the end of the stream on every platform, not a reset; amended by EP24); a
  stream whose connection ended is dropped.
- **Tests:** crates/simple_effects_editor/tests/it/control.rs, crates/simple_effects_editor/tests/it/control_tcp.rs

## Light layers (SE0e)

Bevy's lights are what the adapter draws them with: `PointLight` and `SpotLight`, each with a
`radius` (a spherical area light: it widens the specular highlight and a shadow's penumbra, but
does not spread the diffuse light; Bevy 0.20's own documentation), a `range` and, for a spot,
`inner_angle <= outer_angle < π/2`. A diffuse look comes from several lights, each about as wide
as what it stands for (Unreal's Niagara light renderer does the same per particle). Bevy's
one-sided `RectLight` (feature `area_light_luts`, no shadows) is not used.

### SFX-040 An effect's lights are layers, each a `LightDef`

- **Source:** src/freelancer/Client/engine_light.cpp:1151 EngineLightApplyList FUN_004102c0, src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** `EffectDef::lights` is a list of light layers (`LightDef`, at most
  `MAX_LIGHT_LAYERS` = 8); `EffectDef::light(l)` adds one. Each layer has, besides SE0c's
  `offset`, `color`, `intensity`, `range`, `count` and `spread`, a `radius` (a property, the
  lights' radius, `0` when a file leaves it out) and a `smoothing` (seconds, SFX-045, `0` when
  left out). `LightSpread` adds `Emitter` (SFX-041), `Bins` (SFX-042) and `PerParticle`
  (SFX-043); `LightDef::light_count(emitters)` is a layer's lights and `LightDef::kind` their
  kind (`Spot` for an emitter-shaped cone, else `Point`); `EffectDef::light_kinds()` every
  light's kind in sample order (the layers' in layer order, cut at the budget, SFX-044) and
  `light_count()` their number. `EffectInstance::lights()` after an update holds exactly that
  many `LightSample`s (now with `radius` and, for a spot, `spot: Some(Spot { direction, inner,
  outer })`), whatever the particles. Parameters: `effect.lights` (the layers' number,
  structural; a new layer is `LightDef::default()`), `effect.light_budget`, and per layer
  `lights[i].offset…`, `.color…`, `.intensity…`, `.range…`, `.radius…`, `.count`, `.smoothing`,
  `.spread` (`point`/`axis`/`particles`/`emitter`/`bins`/`per_particle`, structural; a new
  spread starts from its defaults) and the spread's own (`.spread.length…`, `.spread.emitter`,
  `.spread.shape`, `.spread.softness…`, `.spread.falloff…`, `.spread.reach`,
  `.spread.binning`, `.spread.weight`, `.spread.radius_scale`, `.spread.every`), in the group
  `light i`, every one with a title, description, unit and typical range (SFX-032; a layer's
  `lights[i].x` explained as `light.x`). An emitter may not be named `lights`.
- **Tests:** crates/simple_effects/tests/it/lights.rs, crates/simple_effects/tests/it/authoring.rs, crates/simple_effects/tests/it/explain.rs

### SFX-041 An emitter-shaped light: a spot along a cone, a sphere, a disc or a tube

- **Source:** src/freelancer/Client/engine_light.cpp:306 EngineLightSetPosition FUN_00410ef0, src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** derived
- **Rule:** `LightSpread::Emitter { emitter, shape, softness, falloff, reach }` stands at the
  emitter's origin `O` (the update's transform of the layer's offset plus the emitter's offset)
  and along its axis `D` (the transform's `-Z`, unit). `shape` `Auto` is `Cone` for a cone
  emitter of half angle at most `AUTO_CONE_MAX` (1.2 rad), else `Sphere`. The emitter's reach is
  `speed × lifetime` at the inputs (`ParticleAgeNorm = 0`, `>= 0`). Each light's radius is the
  layer's `radius` plus the emitter shape's radius (a sphere's, a cone's disc); its range the
  layer's `range` plus, with `reach`, the reach. `Cone`: one spot at `O` along `D`, outer angle
  `clamp(half + softness, 0, MAX_SPOT_ANGLE = 0.99·π/2)` (`half` the cone's half angle, `π/4`
  for another shape), inner `clamp(outer − max(falloff, 0), 0, outer)`, the whole intensity.
  `Sphere`: one point at `O`. `Disc`: `n` points on a ring of `radius/2` in the emitter's XY
  plane (one: at `O`), each of radius `radius/√n`. `Tube`: `n` points at `O + D·reach·u`,
  `u = (k + 0.5)/n`, their properties at `ParticleAgeNorm = u`. Disc and tube lights share the
  intensity (`1/n` each); cone and sphere cast one light whatever the count.
- **Tests:** crates/simple_effects/tests/it/lights.rs, crates/bevy_simple_effects/tests/it/gpu.rs (`FL_GPU_TESTS=1`: the spot lights the floor ahead of the nozzle more than behind it)

### SFX-042 Lights that follow the particles along the emitter's axis

- **Source:** src/freelancer/Client/engine_light.cpp:306 EngineLightSetPosition FUN_00410ef0, src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** derived
- **Rule:** `LightSpread::Bins { emitter, binning, weight, radius_scale }` groups the emitter's
  live particles (as packed in this update's batch) by `t = (p − O)·D` into `n = count`
  groups (`light::bin`): `EqualCount` sorts them by `t` (ties by index) and gives group `g` the
  ranks `floor(g·live/n)..floor((g+1)·live/n)`; `EqualLength` cuts `[min t, max t]` into `n`
  equal parts (all in group 0 when they share one `t`). Group `g`'s light stands at its
  particles' centroid; with `w = clamp(alpha, 0, 1)·|size|` per particle, its colour is the
  layer's colour times the hue of `Σ max(rgb, 0)·w` (over its largest component), its
  intensity the layer's `intensity / n` times `Σ max(rgb)·w` (`Sum`) or that over the group's
  particles (`Mean`), its radius the layer's radius plus `radius_scale` times the RMS distance of
  its particles from the centroid; its properties are evaluated at the group's mean particle
  age. An empty group is dark (intensity `0`) where its light was last, or before that on the
  axis at `O + D·reach·(g + 0.5)/n`. The groups are ordered down the plume; the count never
  changes with the particles.
- **Tests:** crates/simple_effects/tests/it/lights.rs (proptest), crates/bevy_simple_effects/tests/it/gpu.rs (`FL_GPU_TESTS=1`: the lit floor follows the plume's direction)

### SFX-043 A light on every Nth particle, at most `count`

- **Source:** src/freelancer/Client/engine_light.cpp:306 EngineLightSetPosition FUN_00410ef0
- **Oracle:** derived
- **Rule:** `LightSpread::PerParticle { emitter, every, radius_scale }` picks the live
  particles whose seed is a multiple of `max(every, 1)` (about one in `every`, the same ones for
  their whole life), in pool order, the first `count` of them; light `k` is at picked particle
  `k`, its colour the layer's colour times the particle's hue, its intensity `intensity / count`
  times its alpha (clamped to `0..1`), its radius the layer's radius plus `radius_scale × |size|`,
  its properties at the particle's age. Lights past the picked particles are dark where they were
  last (or at `O`): the pool of lights stays at `count`.
- **Tests:** crates/simple_effects/tests/it/lights.rs (proptest)

### SFX-044 An effect casts at most its light budget

- **Source:** src/freelancer/Client/engine_light.cpp:1151 EngineLightApplyList FUN_004102c0
- **Oracle:** derived
- **Rule:** `EffectDef::light_budget` (`1..=MAX_LIGHT_BUDGET` = 64; `DEFAULT_LIGHT_BUDGET` = 32
  for `EffectDef::new` and a file without it) caps the lights: `light_kinds()` and the samples
  stop at it (a layer cut part way keeps its lights' `1/n` shares). `lights_requested()` is the
  layers' lights before the cap. `validate` refuses a budget outside `1..=64`, layers that ask
  for more lights than the budget, more than 8 layers, a layer's count outside `1..=16`, a spread
  following an emitter that does not exist, a negative smoothing and `every = 0`. `param::set`
  refuses an edit after which the layers would ask for more than the budget (nothing changes);
  `effect.light_budget` is an integer of hard maximum 64.
- **Tests:** crates/simple_effects/tests/it/lights.rs, crates/simple_effects_editor/tests/it/model.rs

### SFX-045 A layer's lights follow their targets with its smoothing

- **Source:** src/freelancer/Client/engine_light.cpp:306 EngineLightSetPosition FUN_00410ef0
- **Oracle:** derived
- **Rule:** With `smoothing = τ > 0`, an update of `dt > 0` with the same number of lights as
  the last moves each light's position, colour, intensity, range and radius from its last value
  toward this update's by `a = 1 − exp(−dt/τ)` (frame-rate independent); the first update, a
  changed number of lights and `τ = 0` take the targets. A spot's direction and angles are not
  smoothed. A finished instance's lights are dark at once.
- **Tests:** crates/simple_effects/tests/it/lights.rs

### SFX-046 Light layers round-trip through RON and Rust; old files read one layer

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:202 FFxEffectLibrary::SaveAle, src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** RON writes `lights: [LightDef(…), …]` and `light_budget`; `from_ron(to_ron(def)) ==
  def` for every spread. An SE0b..SE0d file's `light: Some(LightDef(…))` (without `radius`,
  `smoothing`, maybe `count`/`spread`) reads as the first layer, before any `lights`, and a
  missing budget as `DEFAULT_LIGHT_BUDGET`. `codegen::to_rust` writes every layer and spread as
  struct literals; the checked-in snippet of a definition with every spread compiles to the same
  definition (`tests/it/snippets/lights.rs.txt`, regenerated with `SIMPLE_EFFECTS_BLESS=1`).
- **Tests:** crates/simple_effects/tests/it/lights.rs

### SFX-047 The adapter's point and spot lights; `thruster_flame`'s spot and followers

- **Source:** src/freelancer/Client/engine_light.cpp:1151 EngineLightApplyList FUN_004102c0, src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** derived
- **Rule:** An effect entity gets one light entity per `light_kinds()` entry (`EffectLights` in
  sample order): a `PointLight` or a `SpotLight` (no shadow maps), dark until the first update;
  after each update each takes its sample's position, colour, range, radius and intensity
  (times `EffectLightSettings::scale`, `0` disabled), a spot turned to look along its direction
  with its inner and outer angles. `draws_fit` also asks for the same `light_kinds()`, so a
  definition whose lights' number or kinds change rebuilds the effect. `thruster_flame` has two
  layers: a soft spot at the nozzle along the plume (`Emitter` of `glow`, shape `Cone`, softness
  `0.55`, falloff `0.45`, range `1..2 +` reach, radius `0.3`, `6 000..160 000` lm and orange to
  blue-white with the throttle, smoothing `0.05` s) and four followers of `core` (`Bins`,
  `EqualCount`, `Mean`, radius `0.06 + 0.45 ×` spread, the SE0c lights' colours and
  `9 000..200 000` lm at the nozzle to `3 000..50 000` at the tail, range `4..12`, smoothing `0.06` s).
- **Tests:** crates/bevy_simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/gpu.rs (`FL_GPU_TESTS=1`)

### SFX-048 The editor shows the lights: gizmos, the View window, `ctl lights`

- **Source:** src/freelancer/Client/engine_light.cpp:1151 EngineLightApplyList FUN_004102c0
- **Oracle:** derived
- **Rule:** `EditorState::light_debug` (`--light-debug`, `G`, the View window's `light gizmos`,
  `view light_debug=on|off`; `EditorAction::SetLightDebug`, `ToggleLightDebug`) is the editor's,
  not the effect's. While it is on, every light entity of copy 0 carries Bevy's
  `ShowLightGizmo` (match the light's colour: a point light's radius and range spheres, a spot's
  radius, inner and outer cones and range) and none of the other copies' do; the rendering
  editor also draws a cross at each light (grey while dark) and a spot's direction. The View
  window shows `lights N / budget (L layers)`; `status` has `lights {count, requested, budget,
  layers}`; `ctl lights` (`{"cmd":"lights"}`, read-only) lists copy 0's samples after the last
  frame: index, layer, kind, position, colour, intensity, range, radius and a spot's direction
  and angles.
- **Tests:** crates/simple_effects_editor/tests/it/model.rs, crates/simple_effects_editor/tests/it/control.rs, crates/simple_effects_editor/tests/it/control_tcp.rs, crates/simple_effects_editor/tests/it/shell.rs, crates/simple_effects_editor/tests/it/config.rs

## Curve modes (SE1)

### SFX-049 `EaseByRise` and `EaseByFall` ease in by the direction of the values

- **Source:** src/alchemy/alchemy_ramp.cpp:485 FRampSingle::SetMode, src/alchemy/alchemy_ramp.cpp:397 FRampSingle::Eval
- **Oracle:** derived
- **Rule:** A segment of `EaseByRise` blends as `EaseIn` when its value rises from the key to
  the next (`Lerp::rises(a, b)`: a scalar `a < b`, a vector when the sum of its components is
  smaller), else (falling, equal or unordered) as `EaseOut`; `EaseByFall` as `EaseIn` when it
  falls (`rises(b, a)`), else `EaseOut`. `Interp::BLENDING` lists the seven blending modes in
  alchemy's ramp-mode order: retail's ramp mode `m` in `0..=6` is `Interp::BLENDING[m]`, and a
  curve of those keys equals `FRampSingle::Eval` (the test's transcription) to `1e-5` away from
  interior key times (where retail's cached segment walk picks the side: a `Step` exactly at a
  key reads the earlier value when walking up).
- **Tests:** crates/simple_effects/tests/it/curve_modes.rs (proptest)

### SFX-050 Hermite keys: a cubic from the key's out-slope to the next key's in-slope

- **Source:** src/alchemy/alchemy_ramp.cpp:1894 FFxAnimatedSingle::EvalSegment, src/alchemy/alchemy_ramp.cpp:1815 FFxAnimatedSingle::ComputeTrackSlopes
- **Oracle:** derived
- **Rule:** A key's `tangents` are `None` (automatic) or `Tangents { in_slope, out_slope,
  in_weight, out_weight }` (slopes in value per input unit, weights `1/3` by default). The acting
  tangents of an automatic key are its Catmull-Rom slope on both sides, `(v[i+1] − v[i−1]) /
  (t[i+1] − t[i−1])`, one-sided at the first and last key, `0` for one key or a zero time span.
  A `Hermite` segment from `a` to `b` of length `L` at `u = (x − t_a)/L` is
  `h10·m0·L + h11·m1·L + h00·a + h01·b` (`m0` `a`'s out-slope, `m1` `b`'s in-slope, the basis in
  double precision as alchemy's x87 keeps it). It is continuous at its keys and leaves and
  arrives along their tangents, so C1 where in = out (always for automatic keys). Retail's
  Hermite tracks are Hermite keys with explicit slopes: a track key `(t, v, in, out)` is
  `Key::hermite(t, v, in, out)`, a step marker (`OutSlope` bits `0xFFFFFFFF`) a `Step` key, and
  `ComputeSlopes`' rules are explicit slopes (mode 2: out `0`, in `2·dv/dt`).
- **Tests:** crates/simple_effects/tests/it/curve_modes.rs (proptest)

### SFX-051 Bézier keys: handles along the slopes, their lengths the weights

- **Source:** src/alchemy/alchemy_ramp.cpp:1894 FFxAnimatedSingle::EvalSegment
- **Oracle:** derived
- **Rule:** A `Bezier` segment is the cubic Bézier with the control points `(t_a, a)`,
  `(t_a + w0·L, a + m0·w0·L)`, `(t_b − w1·L, b − m1·w1·L)`, `(t_b, b)` (`w0` `a`'s out-weight,
  `w1` `b`'s in-weight, within `0..=1`, which keeps the time monotone: a curve holds each
  explicit tangent's weights clamped to `0..=1` from when it is built or read, SE34, so a
  file's weight of 1.5 reads as 1 and evaluates as before); at `x` its parameter
  is solved by bisection (30 steps) for the time `x`, then its value is read. It is exactly
  `a` at `t_a` and `b` at `t_b`; with both weights within `1e-6` of `1/3` it is the Hermite
  segment, exactly.
- **Tests:** crates/simple_effects/tests/it/curve_modes.rs (proptest)

### SFX-052 Loop modes before the first key and after the last

- **Source:** src/alchemy/alchemy_ramp.cpp:1938 FFxAnimatedSingle::EvalTrack
- **Oracle:** derived
- **Rule:** A curve has `before` and `after` loop modes (`Clamp` by default). Outside its keys,
  with `t0`, `tl`, `v0`, `vl` the end keys and `span = tl − t0`: `Clamp` the end key's value;
  `Extrapolate` `v0 − in_slope(0)·(t0 − x)` before, `vl − out_slope(last)·(tl − x)` after (the
  acting tangents); the repeating modes (only with `span > 0`, else the end value) map `x` into
  the keys with `fm = (x − t0) mod span` (the sign of `x − t0`, double precision) and the period
  `n = trunc(q)`, `q = (x − t0)/span`, one less when `q < 0`: `Repeat` reads the keys at
  `tl + fm` before and `t0 + fm` after; `RepeatOffset` the same plus `(vl − v0)·n`; `PingPong`
  the same for an even `n`, the mirrored `t0 − fm` before and `tl − fm` after for an odd `n`. So
  `Repeat` is periodic in `span`, `RepeatOffset` rises by `vl − v0` per period, `PingPong` is
  mirrored about each end with period `2·span`. A NaN `x` reads the first key. Retail's loop
  nibbles `0..=4` (before: the low nibble, after: the high one) are `Loop::ALL[k]`, and a
  Hermite curve with them equals `EvalTrack` (the test's transcription) to `2e-5`.
- **Tests:** crates/simple_effects/tests/it/curve_modes.rs (proptest)

### SFX-053 Tangent edits: handles, presets, kept through key moves

- **Source:** src/alchemy/alchemy_ramp.cpp:1746 FFxAnimatedSingle::ComputeSlopes
- **Oracle:** derived
- **Rule:** `Curve::handle(i, side)` is key `i`'s handle offset `(dt, dv)`: `dt = ±weight ×`
  the segment's length on that side (negative `In`), `dv = slope·dt`, none at an end.
  `set_handle(i, side, dt, dv)` stores slope `dv/dt` and weight `|dt|/length` (clamped to
  `0..=1`, kept at an end), the other side's acting tangent stored with it; refused (nothing
  changed) for a missing key, a zero or non-finite `dt` or a non-finite slope.
  `set_tangent_preset(i | all, preset)`: `Auto` clears the tangents, `Flat` zero slopes,
  `Linear` the secants of the segments before and after, `CatmullRom` the automatic slopes
  stored; stored weights stay. A moved key keeps its tangents. The parameter list has per curve
  `p.before`, `p.after` (choices of `LOOPS`) and `p.bake`, per key `p.keys[i].tangents`
  (`auto`/`explicit`, structural: explicit stores the acting tangents) and, when explicit,
  `in_slope[.c]`, `out_slope[.c]` and the weights (clamped to `0..=1`), each explained with its
  unit (`value per input unit`, `fraction of the segment`).
- **Tests:** crates/simple_effects/tests/it/curve_modes.rs

### SFX-054 A curve of curves blends by its blend mode

- **Source:** src/alchemy/alchemy_ramp.cpp:1216 FRampColorRamp::EvalRgb
- **Oracle:** derived
- **Rule:** `Curve2` has a `blend` (`Linear` by default): between the outer keys `ka`, `kb` the
  inner curves' values `A`, `B` blend by `blend.weight(s, rises_outer(A, B), rises_outer(B, A))`
  with `s = (outer − ka)/(kb − ka)`: `Step` holds `A`, the eases shape `s`. `Lerp::rises_outer`
  is `rises` unless a type compares otherwise. Retail's nested ramps (`FxRampSingleRamp`,
  `FxRampColorRamp`) blend by their mode `0..=6`: `0..=4` are `Interp::BLENDING[m]`, and since
  they ease in when the next inner value is *lower*, mode 5 is `EaseByFall` and mode 6
  `EaseByRise` (the colour ramp compares channel sums, which is `rises` of a vector).
  `param::validate` refuses a `Hermite` or `Bezier` blend (`p.blend` offers the seven).
- **Tests:** crates/simple_effects/tests/it/curve_modes.rs

### SFX-055 An optional sampling table per curve

- **Source:** src/alchemy/alchemy_ramp.cpp:397 FRampSingle::Eval
- **Oracle:** derived
- **Rule:** `Curve::bake` (`with_bake`, `set_bake`, `p.bake`; at most `MAX_BAKE` = 4096; fewer
  than 2: none, and `param::set` refuses 1, a count that would be kept and do nothing) holds `n` samples of the keys at `t0 + span·i/(n − 1)` (the last at `tl`); every
  edit rebuilds it (`PartialEq` and the files compare the count, not the samples). Within the
  keys `eval` reads it by linear interpolation; the loop modes map outside points exactly first;
  `eval_direct` skips it. The table equals the keys at `t0` and `tl`, and its error is at most
  `L·h/2` for a curve whose slope is at most `L`, `h = span/(n − 1)` (smaller, falling as `h²`,
  for smooth curves); `table_max_error(p)` measures it over `p + 1` points and every cell's
  middle. A `Step` key or a Bézier near a vertical tangent loses detail inside a cell.
- **Tests:** crates/simple_effects/tests/it/curve_modes.rs (proptest)

### SFX-056 The curve modes round-trip through RON and Rust; old files read as before

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** A curve with both loops `Clamp` and no table is written as its list of keys, a curve
  of curves with a `Linear` blend as its list of `(outer, curve)`, a key without explicit
  tangents without a `tangents` field: SE0..SE0e definitions write and read exactly as before.
  Otherwise a curve is a map `{"keys", "before", "after", "bake"}`, a curve of curves
  `{"curves", "blend"}`, a key `tangents: Some(Tangents(…))` (weights `1/3` when left out); both
  forms read back (`from_ron(to_ron(def)) == def`), the table rebuilt. `codegen::to_rust`
  writes `.with_tangents(Tangents { … })`, `.with_loops(…)`, `.with_bake(n)` and
  `.with_blend(…)`; the checked-in snippet of a definition with every mode compiles to it
  (`tests/it/snippets/curve_modes.rs.txt`, `SIMPLE_EFFECTS_BLESS=1`).
- **Tests:** crates/simple_effects/tests/it/curve_modes.rs

### SFX-057 The curve editor's tangent handles, loop selectors and `ctl curve`

- **Source:** src/alchemy/alchemy_ramp.cpp:1746 FFxAnimatedSingle::ComputeSlopes, src/alchemy/alchemy_ramp.cpp:1938 FFxAnimatedSingle::EvalTrack
- **Oracle:** derived
- **Rule:** `CurveEdit` has `Tangent { key, side, dt, dv }` (fewer components keep their
  slopes), `Tangents { key | null, preset }` and `Loop { side, mode }`, run by
  `EditorAction::EditCurve` (consecutive edits of one key's tangent on one side are one undo
  step). The curve editor draws a square handle per key side next to a Hermite or Bézier segment
  (per component), dragged into `Tangent` edits (its time kept on its side of the key);
  shows the key's acting tangents with the presets' buttons and `all auto`; `before`/`after`
  selectors and the table's size with its measured error; and a looping side one more span of
  the keys, drawn fainter, with a line at the end key. A curve of curves has a `blend`
  selector. `ctl curve PATH tangent I in|out X Y`, `curve PATH auto I|all MODE` and `curve PATH
  loop before|after MODE` send `{"op":"tangent"|"auto"|"loop",…}`; `curve … get` lists each
  key's interpolation, tangents (`auto`/`explicit`), acting slopes, weights and handles, and the
  curve's loops, table size and error (a curve of curves its blend). Refused requests change
  nothing.
- **Tests:** crates/simple_effects_editor/tests/it/curve_modes.rs

## Test presets (SE1b)

Four original effects in the adapter's registry, one file each (plus a fragment shader where
they draw a shape), for the editor and as examples. Each file's header says `kind: original`
and what inspired it; none holds external data. Each validates, runs headless with finite
particles and lights, round-trips through RON and its checked-in Rust snippet
(`tests/it/snippets/NAME.rs.txt`), explains every parameter, and draws something bright
offscreen (`gpu_presets.rs`, `FL_GPU_TESTS=1`).

### SFX-058 `sparks`: a burst plus a spray, cooling streaks, a few lights

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter, src/alchemy/alchemy_fields.cpp:359 FxGravityField::ApplyFieldToVel
- **Oracle:** derived
- **Rule:** One emitter: a cone (half angle `0.55`) along `-Z`, a burst of 90 at `0` repeating
  every `1.5` s plus a rate of `0..70`/s over the intensity, gravity `−9.81 Y` and drag `0.9`,
  velocity-stretched (`stretch 1.2`) default-material streaks whose HDR colour cools white →
  orange → red over life (smooth keys). A light layer of five lights on about one spark in six
  (`PerParticle`, `every 6`), warm, fading with age. At intensity `0` only the bursts emit.
- **Tests:** crates/bevy_simple_effects/tests/it/presets.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs (`FL_GPU_TESTS=1`)

### SFX-059 `muzzle_flash`: a star flare from signed distances, embers, a light pulse

- **Source:** src/freelancer/Client/engine_light.cpp:306 EngineLightSetPosition FUN_00410ef0
- **Oracle:** derived
- **Rule:** A `flare` (one particle per burst, repeating every `0.5` s, life `0.07` s, random
  rotation) drawn by `muzzle_flash.wesl`: a star of `FlashParams::rays` points
  (`sdf_star` of the crate's `sdf.wesl`, the notches by `sharpness` in `2..=rays`), a white-hot
  core and a halo, all faded to `0` at the quad's inscribed circle; eight `embers` along `-Z`
  with drag. One light on the flare (`PerParticle`, `every 1`), `60 000` lm falling to `0` over
  the flare's life. `sdf.wesl` (module `bevy_simple_effects::sdf`, loaded with the base when the
  app renders) has `sdf_circle`, `sdf_capsule`, `sdf_star` (after Inigo Quilez, MIT, notice
  kept; `THIRD_PARTY.md`), `sdf_fill` and `sdf_glow`.
- **Tests:** crates/bevy_simple_effects/tests/it/presets.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs (`FL_GPU_TESTS=1`)

### SFX-060 `laser_beam`: bolts at a fire rate, a stretched core and glow, a travelling light

- **Source:** src/alchemy/alchemy_emitters.cpp:517 FFxEmitterBase::SubmitParticle
- **Oracle:** derived
- **Rule:** The intensity is the trigger: the `bolt` and `flare` rates are `0..6` shots/s over
  it. A bolt flies along `-Z` at `70` (inherits the emitter's velocity) for `0.6` s, a
  `Facing::Velocity` quad (`size 0.45`, `stretch 0.13`) drawn by `laser_beam.wesl`: a Gaussian
  core of `LaserParams::core_width` whitening toward the head, a glow, a tail fading behind with
  exponent `tail`, grown to `beam.y` of the length (its `beam` channel: `0.12` at birth to `1`
  at a tenth of the life) and faded by `beam.x` at the end (`laser_beam_particle.wesl` is
  `wesl_module("LaserParticle", ["beam"], …)`). A muzzle `flare` per shot. A light on each bolt
  in flight (`PerParticle`, at most 4). After one second at full intensity 3 or 4 bolts fly;
  at intensity `0` none. Inspired by Freelancer's laser munition effects; no retail data copied.
- **Tests:** crates/bevy_simple_effects/tests/it/presets.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs (`FL_GPU_TESTS=1`: the bolts' light tints a floor)

### SFX-061 `dust_motes`: faint motes drifting in a ball, alpha-blended

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** derived
- **Rule:** A ball of radius `2.5` filled by a burst of 160 at `0` and kept full by `8..30`/s
  over the intensity; motes drift (speed `0.06 ± 80 %`, lift `0.015`, drag `0.05`), spin
  slowly, live about 7 s, fade in and out (alpha `0 → 0.55 → 0`), drawn with the default
  material in `Blend::Alpha` (unsorted until SE5).
- **Tests:** crates/bevy_simple_effects/tests/it/presets.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs (`FL_GPU_TESTS=1`)

## Simple controls (SE1c)

A definition's keys stay as authored; what a user or agent changes first are modifiers on top
of them (`effect.quick.*` for the whole effect, `<emitter>.quick.*` for one emitter) and the
effect's own named controls (`control.<name>`). Both are data on the definition, exported when
they do something, and folded into the definition an instance runs.

### SFX-062 Simple modifiers: on the effect and on each emitter, explained and bounded

- **Source:** src/alchemy/alchemy_ramp.cpp:397 FRampSingle::Eval, src/alchemy/alchemy_emitters.cpp:517 FFxEmitterBase::SubmitParticle
- **Oracle:** derived
- **Rule:** `EffectDef::quick` and `EmitterDef::quick` are a `Quick`: `color` (linear RGB),
  `color_strength`, `hue` (degrees), `saturation`, `brightness`, `size`, `length`,
  `length_lifetime`, `density`, `lifetime`, `light`; `Quick::NEUTRAL` (white at strength 0, hue
  0, length share 0, every factor 1) is the default. Each is a float parameter (SFX-023) at
  `effect.quick.<field>` (group `quick`, after the light budget) or `<emitter>.quick.<field>`
  (after the emitter's appearance), the colour as `….quick.color.r/.g/.b`, each with a title,
  description, unit and typical range (SFX-032). `param::set` refuses a value outside its hard
  bounds (colour components and factors `0..=100`, strength and length share `0..=1`, hue
  `-360..=360`, saturation `0..=10`) and a non-finite one, changing nothing; `validate` reports
  such a value read from a file at its path.
- **Tests:** crates/simple_effects/tests/it/quick.rs

### SFX-063 The colour modifier recolours at each key's peak, alpha kept

- **Source:** src/alchemy/alchemy_ramp.cpp:1216 FRampColorRamp::EvalRgb
- **Oracle:** derived
- **Rule:** `recolor(c, t) = t / max(t) × max(c)`: the target's hue and saturation at the
  key's own peak (HSV value: no channel above the key's brightest), black for a target without
  a positive finite channel; a picked red gives zero green and blue at every key's peak, so it
  reads red (SE1c's first rule kept the luminance, which scaled a red target ×4.7 and a blue
  ×14 on HDR keys and pushed them to white). On a colour value `Quick::apply_rgb` goes `c → c +
  (recolor(c, color) − c) × color_strength` (exactly `recolor` at 1, a lerp toward it between),
  then turns the hue by `hue` degrees about the grey axis (Rodrigues) and restores the
  luminance (`luminance(rgb) = rgb · (0.2126, 0.7152, 0.0722)`), then `grey + (c − grey) ×
  saturation` around its luminance's grey, clamps to non-negative when one of these ran, and
  (for particles) multiplies by `brightness`. Alpha is never touched. An explicit tangent's
  slope `d` takes the map's derivative (`Quick::apply_rgb_slope`): the recolour's `t / max(t)
  × d[argmax(c)]` (the key's first brightest channel), the hue turn, saturation and brightness
  as on the value (they are linear), unclamped. Setting a modifier colour component while its
  strength is 0 sets the strength to 1 (picking a colour recolours).
- **Tests:** crates/simple_effects/tests/it/quick.rs (proptest)

### SFX-064 Size, length, density, lifetime and light scale their values

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter, src/alchemy/alchemy_emitters.cpp:517 FFxEmitterBase::SubmitParticle
- **Oracle:** derived
- **Rule:** `size` multiplies the size keys; `length` the reach `speed × lifetime`: the speed
  keys by `length^(1 − length_lifetime)`, the lifetime keys by `lifetime ×
  length^length_lifetime`; `density` the rate keys, the per-distance keys (SFX-169's particles
  per unit travelled; amended 2026-11-25, density left a trail's count unchanged before) and
  every burst's count at emission (`floor(count × density × lod)`); `lifetime` the lifetime keys; `light` the light layers'
  intensity keys; `brightness` the particles' colour RGB (SFX-063). Every key of every inner
  curve and explicit tangents scale; tables are rebuilt. Bins and per-particle lights take their
  particles' colour and size, so they follow the brightness and size too.
- **Tests:** crates/simple_effects/tests/it/quick.rs

### SFX-065 The effect's and an emitter's modifiers compose; the lights follow the colour

- **Source:** src/alchemy/alchemy_ramp.cpp:1216 FRampColorRamp::EvalRgb, src/freelancer/Client/engine_light.cpp:1151 EngineLightApplyList FUN_004102c0
- **Oracle:** derived
- **Rule:** An emitter runs the product of its factors and the effect's (`size`, `density`,
  `lifetime`, `light`, the speed and lifetime factors of `length`), and its colour keys take its
  own colour modifiers first, then the effect's over them (the effect-wide colour wins at strength
  1; between, each key lerps from the emitter's recoloured value toward the effect's: a red
  emitter under a magenta effect at strength 1 is magenta, at 0.5 halfway). A light layer that follows an emitter (`Particles`, `Emitter`, `Bins`, `PerParticle`) takes
  that emitter's colour modifiers then the effect's on its colour keys and both light factors on
  its intensity; a `Point` or `Axis` layer the effect's alone. Brightness does not act on a
  layer's colour. So a green flame casts green light.
- **Tests:** crates/simple_effects/tests/it/quick.rs (proptest)

### SFX-066 Named controls: one slider or colour mapped onto modifiers or parameters

- **Source:** src/alchemy/alchemy_ramp.cpp:471 FRampSingle::SetKeyValue, src/alchemy/alchemy_effectlibrary.cpp:202 FFxEffectLibrary::SaveAle
- **Oracle:** derived
- **Rule:** `EffectDef::controls` lists `Control { name, title, description, unit, kind,
  targets }`: `ControlKind::Slider { min, max, default, value }` or `Color { default, value }`;
  a `ControlTarget { path, mode, scale, offset }` maps `x = scale × value + offset` onto a float
  parameter (`Multiply`: `current × x`, `Divide`: `current / x`, `Set`: `x`), a colour control
  onto a modifier colour (`X.quick.color`: whatever the mode, it sets its components `scale ×
  value + offset` and its
  strength 1). A control at its default changes nothing; otherwise its targets apply in order,
  each through `param::set` on the effect as the earlier ones left it. The values are
  parameters `control.<name>` (a slider, refused outside `min..=max`) or `control.<name>.r/.g/.b`
  (group `controls`, titled, described and with the unit from the control). `validate` refuses
  a name that is not ASCII letters, digits and `_`, a repeated name, a range not finite and
  rising, a default or value outside it, a control without targets, and a target that is not a
  non-structural float parameter (a colour control's: a modifier colour). Amended by SE29: a
  slider's target may also be a non-structural integer parameter other than a capacity,
  rounded half away from zero (SFX-271), and a slider may hold whole numbers only
  (`Control::whole`, SFX-272). Amended by SE30: a control may carry a spread (`vary`) that
  each instance rolls a share of from its seed (SFX-273, SFX-274); the definition's value is
  the centre.
- **Tests:** crates/simple_effects/tests/it/quick.rs

### SFX-067 An instance runs the definition with its controls and modifiers baked in

- **Source:** src/alchemy/alchemy_effectobject.cpp:655 FFxEffectObject::InstantiateNodesFromArchetype
- **Oracle:** derived
- **Rule:** `quick::bake(def)` copies the definition, applies its controls (SFX-066), folds the
  modifiers into the copy's keys (SFX-063..SFX-065), empties its controls and makes its
  modifiers neutral; the burst factors per emitter come with it. `EffectInstance::new` and
  `set_def` run that copy (`running()`), keep the definition as given (`def()`), and run the
  definition itself when nothing bakes (`quick::is_plain`: every control at its default, every
  modifier an identity). A neutral definition runs bit for bit as one without modifiers or
  controls, and its bake is the same definition.
- **Tests:** crates/simple_effects/tests/it/quick.rs

### SFX-068 Recolour every key; one key onto every inner curve

- **Source:** src/alchemy/alchemy_ramp.cpp:471 FRampSingle::SetKeyValue, src/alchemy/alchemy_ramp.cpp:369 FRampSingle::AddKey
- **Oracle:** derived
- **Rule:** `quick::recolor_prop(p, target)` sets every key of a colour property (each inner
  curve's, explicit slopes too) to `recolor(value, target)` (SFX-063, explicit slopes by its derivative), alpha kept: an edit of the keys,
  not a modifier. The editor's `RecolorCurve { path, rgb, all_emitters }` does it on one colour
  property (with `all_emitters` on every emitter's same property), refusing a target without a
  positive channel and a property that is not a colour; `KeyToInnerCurves { path, inner, key }` puts
  that key's value on every other inner curve of a curve of curves, on their key at the same
  time or as a new key there. Each is one undo step. The curve editor has a picker, `all
  emitters` and `recolour all keys` on a colour, and `key K to all inner curves` on a selected
  key; `ctl curve PATH recolor R,G,B [--all-emitters]` and `curve PATH --inner J to_inner K`.
- **Tests:** crates/simple_effects/tests/it/quick.rs, crates/simple_effects_editor/tests/it/simple.rs

### SFX-069 A curve of curves shows each inner curve's weight and opens on the nearest

- **Source:** src/alchemy/alchemy_ramp.cpp:1216 FRampColorRamp::EvalRgb, src/alchemy/alchemy_ramp.cpp:397 FRampSingle::Eval
- **Oracle:** derived
- **Rule:** `Curve2::weights(outer)` is each inner curve's share of the value, summing to 1 (the
  nearest alone outside the keys, else the two around `outer` by the blend's weight; the
  rise/fall eases by their rising shape), `nearest(outer)` the closest. The editor's live outer
  value is its intensity, LOD or parameter (0 for the ages). Selecting a curve of curves (the
  curve editor, `--curve`) selects the inner curve nearest that value (`--inner J` overrides);
  the curve editor labels each inner curve `#j @ at, weight w` with the input's live value, and
  when the selected one has weight 0 shows the warning `inner curve #j @ at has weight 0.00 at
  INPUT x: edits to it do not show now…` naming the inner curve that has the weight. `ctl curve
  … get` lists `weights`, `live_outer` and that `warning`.
- **Tests:** crates/simple_effects/tests/it/quick.rs, crates/simple_effects_editor/tests/it/simple.rs

### SFX-070 Modifiers and controls in RON and Rust, left out when they do nothing

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:202 FFxEffectLibrary::SaveAle, src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** RON writes `quick` only when it is not neutral, with only its non-default fields,
  and `controls` only when there are some; a file without them reads neutral and with none, so
  SE0..SE1b files read and write back byte for byte. The Rust snippet writes a `quick: Quick
  { … }` literal (every field) when it is not neutral and the controls as `Control { … }`
  literals, and closes each `EffectDef` and `EmitterDef` literal that leaves one of them out with
  `..Default::default()` (`EffectDef::default()` is `EffectDef::new("")`, `EmitterDef::default()`
  `EmitterDef::new("")`). Both read back equal. (Amended by SE29: a control's `whole` is left
  out of RON when false and always written in its Rust literal, SFX-272. Amended by SE30: a
  control's `vary` is left out of RON without a spread and always written in its Rust
  literal, an effect's `variants` left out of both at 4, SFX-273.)
- **Tests:** crates/simple_effects/tests/it/quick.rs, crates/simple_effects/tests/it/lights.rs, crates/simple_effects/tests/it/curve_modes.rs

### SFX-071 The editor opens on the Simple panel; resets; one drag is one undo step

- **Source:** src/alchemy/alchemy_ramp.cpp:462 FRampSingle::SetKeyTime
- **Oracle:** derived
- **Rule:** The Effect window shows the Simple panel unless `advanced` (`--advanced`,
  `SetAdvanced`, `ToggleAdvanced`): the effect's named controls (a slider or colour picker
  each), then the effect-wide modifiers (colour picker with its strength, hue, saturation,
  brightness, size, length, length by lifetime, density, lifetime, light), then a collapsed `per
  emitter` section with each emitter's colour, brightness and size; every row has a reset
  button (`ResetParam(path)`: a field, a modifier colour with its strength, or a control), and
  `reset all` (`ResetQuick`) puts every modifier and control back as one undo step. A colour
  pick is one `SetParams` (all or none, one step). `quick.…` paths are the effect's
  (`model::alias`). Consecutive edits of one value merge into one undo step until a `Commit`,
  which the windows send when the pointer is released, so one drag is one step.
- **Tests:** crates/simple_effects_editor/tests/it/simple.rs

### SFX-072 `ctl quick`, `reset` and `set quick.…`

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** `ctl quick` replies the named controls (name, path, title, description, unit, kind,
  value, default, range, targets), the effect's modifiers (`quick`: its colour as one entry
  with three values, then each field as `params` lists it) and each emitter's. `set` takes
  `quick.X` for `effect.quick.X`, `control.NAME`, and a vector path (`quick.color`,
  `core.quick.color`, `control.color`) with `R,G,B` text or a JSON array, as one action; a
  wrong number of components or a refused value refuses the whole set. `get` of a vector path
  gives its components as an array. `ctl reset PATH|all` is `ResetParam`/`ResetQuick`. So
  that `quick.…` and `control.…` stay unambiguous, `validate` refuses an emitter named `quick`
  or `control`.
- **Tests:** crates/simple_effects_editor/tests/it/simple.rs, crates/simple_effects_editor/tests/it/control_tcp.rs, crates/simple_effects/tests/it/quick.rs

### SFX-073 Every preset declares its controls

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:177 FFxEffectLibrary::CreateEffect
- **Oracle:** derived
- **Rule:** A preset's colour control sets its emitters' colour modifiers (every light layer
  follows one of them), never `effect.quick.color`, so the Simple panel's Whole effect colour is
  a second, separate value applied over it (SFX-065); while a colour control is off its
  default, the per-emitter colour pickers it sets show its colour, disabled. `thruster_flame`:
  `color` (`core.quick.color`, `glow.quick.color`: the whole flame and its lights), `length`
  (both emitters' `quick.length`, and the haze's) and, amended by SFX-245 (SE18), `haze` (its
  `haze` emitter's `look.strength`; that emitter draws no colour, so `color` leaves it);
  `laser_beam`: `color` (`bolt`, `flare`), `length`
  (`bolt.facing.stretch`), `width`
  (`bolt.quick.size`) and `fire_rate` (shots/s `1..20`, default 6: both emitters' density
  `× value / 6`); `sparks`: `amount` (`sparks.quick.density`) and `cooling` (the colour's middle
  key times and the glints' fade divided by it); `muzzle_flash`: `size` (`effect.quick.size`)
  and `color` (`flare`, `embers`); `dust_motes`: `density` and `drift` (`motes.quick.length` and the lift
  `motes.fields[0].y`). Each validates, is explained, and at its default changes nothing.
- **Tests:** crates/bevy_simple_effects/tests/it/presets.rs

### SFX-074 A green flame casts green light

- **Source:** src/freelancer/Client/engine_light.cpp:1151 EngineLightApplyList FUN_004102c0
- **Oracle:** derived
- **Rule:** `thruster_flame` with `effect.quick.color` green at strength 1, drawn offscreen from
  the side, has its bright pixels' green sum more than twice the red and the blue; its lights
  alone on a grey floor (particles hidden) light it with a green sum more than three times the
  red and the blue.
  The flame's colour control at pure red draws bright pixels whose red sum is more than twice
  the green and the blue; with the Whole effect colour magenta over it, the red and blue sums
  are each more than twice the green.
- **Tests:** crates/bevy_simple_effects/tests/it/gpu.rs (`FL_GPU_TESTS=1`)

## Data-first effects (SE1d)

SE1d (2026-10-28, approved by the user) makes effects data: a definition picks its look by
name with the look's numbers as data (SFX-075, SFX-076), carries its provenance (SFX-077), and
its file is checked with errors that name the file and line (SFX-078). The adapter loads
`*.effect.ron` through Bevy's asset server, from an effects directory too (SFX-079), reloads a
changed file into the running effects (SFX-080) and draws the built-in looks with one material
(SFX-081); the presets are files (SFX-082). The editor opens, saves and saves as files of an
effects directory (SFX-083), shows an outside edit of one live (SFX-084), and its control
interface gets `save`, `save_as`, `open`, `list`, `reload` and `keep` (SFX-085).

### SFX-075 An emitter's look by name, its numbers as data

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance, src/alchemy/alchemy_material.cpp:236 FALMaterial::ApplyDefaultRenderPipelineState
- **Oracle:** derived
- **Rule:** `simple_effects::look` is the catalogue of the built-in looks, in this order:
  `soft_glow` (the default radial falloff, no numbers), `streak` (`width` 8, `head` 1, `taper`
  1, then SFX-114's pulse), `star` (`rays` 6, `sharpness` 4.2, `core` 2.5, `halo` 0.35), `beam` (`core_width` 0.2,
  `white` 0.8, `glow` 0.5, `tail` 1.8; reads the `beam` channel) and `flame` (`flicker` 0.25,
  `core` 3, `noise` 0.2, `white` 0.8; reads the `heat` channel), each number with a title,
  description, unit, default and typical range, at most eight; the SE0..SE1c material names are
  aliases (`default` → `soft_glow`, `thruster_flame` → `flame`, `muzzle_flash` → `star`,
  `laser_beam` → `beam`). An `Appearance` holds `look` (a name; files of SE0..SE1c call it
  `material`, read as `look`), `params` (numbers by name; a number left out is the look's
  default; left out of a file when empty), `facing` and `blend`; `EmitterDef::new`'s look is
  `soft_glow`. `param::params` lists `<emitter>.look` (a structural choice of the built-in looks,
  absent for a look the core does not know) and each of the look's numbers `<emitter>.look.<name>`
  in the catalogue's order with its value (the definition's, else the default), explained from
  the catalogue; setting one writes it into `params`; choosing another look clears `params`. A
  look of an app's own lists the numbers its `params` hold. RON and the Rust snippet write `look`
  and `params` (a snippet's `Appearance` without numbers closes with `..Default::default()`) and
  read back equal.
- **Tests:** crates/simple_effects/tests/it/looks.rs, crates/bevy_simple_effects/tests/it/presets.rs

### SFX-076 A file's looks and their numbers are checked

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** `param::validate` refuses a key of a built-in look's `params` that the look does not
  have (naming its numbers, or saying it has none), more than eight numbers for an app's own
  look, and a number's name that is not ASCII letters, digits and `_`. The core cannot know an
  app's looks: `look::unknown_looks(def, known)` lists each emitter whose look is none of
  `known` as `<emitter>.look: unknown look `NAME` (known looks: …)`, the known ones in name
  order; `io::from_ron_with_looks(text, known)` reads, validates, then checks them. The adapter's
  known looks are its registry's material names (the built-in looks and their aliases, and every
  `register_particle_material`), shared with its loader (`KnownLooks`).
- **Tests:** crates/simple_effects/tests/it/looks.rs, crates/bevy_simple_effects/tests/it/files.rs

### SFX-077 A definition says where it comes from

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:202 FFxEffectLibrary::SaveAle
- **Oracle:** derived
- **Rule:** `EffectDef::provenance` (text; empty by default and then left out of RON and of the
  snippet, which closes with `..Default::default()`) says whether the effect is original, what
  inspired it and the notices of anything ported into its looks; it round-trips through RON and
  Rust. Every built-in preset has one (its SE1b file header's `kind` and `inspired by`); the
  editor shows it with the description, `ctl effects` lists it.
- **Tests:** crates/simple_effects/tests/it/looks.rs, crates/bevy_simple_effects/tests/it/preset_files.rs

### SFX-078 A file's error names the file and line; reading never panics

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** Every struct of a definition file refuses a field it does not know (RON's message
  names it and the fields it expects). `io::report(file, text, error)` gives a parse error as
  `FILE:LINE:COL: message` at RON's position (its span's start), and each validation error as
  `FILE:LINE: path: message` at the line of the value its path names (`io::line_of`: the
  emitter's `name: "…"` line, then the first line after it with the path's next field, `look`
  also as `material`; `effect.…`, `lights[i]…`, `controls`, `quick`, `emitters[i]` from their
  field's first line), or `FILE: …` when it cannot be found. The adapter's loader, the built-in
  presets and the editor's loads read files this way (`files::parse_effect`); an error is a value,
  never a panic. `io::to_ron` writes texts unescaped where it can (`escape_strings(false)`).
- **Tests:** crates/simple_effects/tests/it/looks.rs, crates/bevy_simple_effects/tests/it/files.rs

### SFX-079 Effect files are assets; an effects directory is `effects://`

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle, src/alchemy/alchemy_effectlibrary.cpp:93 FFxEffectLibrary::InsertArchetype, src/alchemy/alchemy_effectlibrary.cpp:348 FFxEffectLibrary::FindByHash
- **Oracle:** derived
- **Rule:** With an asset server, `SimpleEffectsPlugin` adds the asset `EffectAsset { def }`, the
  `EffectLoader` of `*.effect.ron` (SFX-078; checked against the registry's looks) and the
  message `EffectFileEvent` (`Loaded { file, def, reload }`, `Failed { file, error }`).
  `EffectFilesPlugin { dir, hot_reload, poll, register }`, added before Bevy's `AssetPlugin`
  (added after, it panics; a relative `dir` is the working directory's, made absolute),
  makes `dir` the asset source `effects` and inserts `EffectFiles`; at the first frame every
  `*.effect.ron` in it (in name order; other files left alone) is loaded. Each loaded or reloaded
  file is announced and, with `register` (the default), put into the registry under its
  effect's name (`EffectRegistry::insert_shared`, the asset's own `Arc`); `EffectFiles` keeps
  each file's handle and each effect's file. A failed file is announced with its error and
  logged. `ParticleEffect { name, seed, asset }`: `from_asset(handle)` and `from_path(server,
  path)` run the file's definition (built once it is loaded, whatever the registry holds under
  its name); `named` the registry's (`resolve`). A running effect whose definition changes keeps
  its particles when its draws fit (`draws_fit`: the same layout, the same look name per
  emitter, the same lights); an emitter whose appearance changed (a look's numbers, its facing,
  its blend) gets its material made again (`RemakeMaterial`, same buffer); materials are made
  from the definition the instance runs (its controls and modifiers baked in, SFX-067).
- **Tests:** crates/bevy_simple_effects/tests/it/files.rs, crates/bevy_simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs (`FL_GPU_TESTS=1`)

### SFX-080 A changed file reaches its running effects

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:93 FFxEffectLibrary::InsertArchetype
- **Oracle:** derived
- **Rule:** With `hot_reload`, every `poll` (default 250 ms; by each file's contents) the
  directory is looked at: a changed file is reloaded through `AssetServer::reload`, a new one
  loaded. A reloaded definition reaches the effects running it, by name or by its file, through
  the live swap (SFX-026, SFX-079): the same instance goes on with its particles when the layout
  is the same. A file that no longer reads is announced as `Failed`; the effects keep the
  definition they run. Without `hot_reload` a changed file is not reloaded until
  `EffectFiles::poll_now` (the editor's save). The crate's `file_watcher` feature (off) is
  Bevy's: its watcher reloads changed files by itself, the same way.
- **Tests:** crates/bevy_simple_effects/tests/it/files.rs

### SFX-081 The built-in looks are one material

- **Source:** src/alchemy/alchemy_material.cpp:236 FALMaterial::ApplyDefaultRenderPipelineState
- **Oracle:** derived
- **Rule:** `soft_glow` (and `default`) is `ParticleBase` alone. `streak`, `star`, `beam` and
  `flame` (and their aliases) are `ParticleMaterial<LookMaterial>`, one `MaterialPlugin`, whose
  uniform `LookUniform { look, channel, a, b }` holds the look's index in the catalogue, the
  index of the custom channel it reads among the emitter's (`NO_CHANNEL` when the emitter has
  none of that name: read as zero) and its eight numbers (the definition's, else the defaults).
  `looks/look.wesl`'s fragment picks the look's function (`looks/{streak,star,beam,flame}.wesl`);
  `star`, `beam` and `flame` are SE1b's and SE0's shaders with their uniforms' numbers from
  the definition. Every look and alias is a registered material; `register_particle_material`
  still adds an app's own, `register_particle_material_with` one whose extension is made per
  emitter (its numbers from `params`). Every look draws a stream bright over black.
- **Tests:** crates/bevy_simple_effects/tests/it/registry.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs (`FL_GPU_TESTS=1`)

### SFX-082 The presets are files

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** The five presets are `crates/bevy_simple_effects/assets/effects/NAME.effect.ron`
  (`effects::DIR`), embedded (`effects::BUILTINS`, `NAME::def()`) and registered when the
  plugin is built, checked against the app's looks. Each reads into its SE1c definition
  (`tests/it/old_presets`, frozen) migrated once: its materials to their looks, the SE1c
  shaders' uniform defaults (`FlameParams`, `FlashParams`, `LaserParams`, which are the looks'
  defaults) as the looks' numbers, a provenance, and its descriptions naming the looks instead of
  the shader files (amended by SE31: and its preview height, SFX-281); the embedded text is the
  shipped file. Drawn offscreen from its file through
  the asset server, each is the image drawn by name (and, checked once when the files were made,
  the image of the SE1c `.rs` presets with their own shaders, byte for byte). The `.rs` route
  stays: `examples/code_effect.rs` registers a code-defined effect beside a file.
- **Tests:** crates/bevy_simple_effects/tests/it/preset_files.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs (`FL_GPU_TESTS=1`)

### SFX-083 The editor opens and saves the files of an effects directory

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:202 FFxEffectLibrary::SaveAle, src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** `--effects-dir DIR` (`none` for none; `EditorConfig::effects_dir`, none by default;
  the command line's default below) is loaded through
  `EffectFilesPlugin` with `register` off (`--hot-reload on|off`, default on); each file's
  effect comes to the core as `FileChanged` and is listed with its file (the picker's
  `NAME — FILE`, `code` for an effect without one, ` *` while edited; the `effect files` list).
  `Save` (the button, Ctrl+S, `ctl save`) writes the shown effect's RON to its file (refused
  without one); when the directory is the shipped one the file's previous version is copied to
  `EXPORT_DIR/backups/FILE` first. `SaveAs(NAME)` makes a copy named `NAME`, registers it,
  shows it, and writes `DIR/<file_stem(NAME)>.effect.ron`, refused when that file or an effect
  of that name exists (the shell refuses an existing file too), without a name or a directory.
  `Saved(Ok)` clears the edited mark; a save read back by the directory changes nothing.
  `Open(TARGET)`: an effect by name, a file of the directory by its name (with or without its
  extension), or a path (read as `Load` does; a loaded file is its effect's file).
  Amended (REL2, 2026-11-29): a command line without `--effects-dir` no longer always opens
  the directory the presets were built from, which for an installed editor is a folder of the
  package registry. `EditorConfig::parse` sets `effects_dir_auto`, and `run` then takes
  `config::default_effects_dir(shipped, cwd, exists)`, pure: `shipped` (`effects::DIR`) when it
  exists, lies in the library's repository (`ROOT/crates/bevy_simple_effects/assets/effects`)
  and the working directory is inside that `ROOT`; else the working directory's
  `assets/effects` (`PROJECT_EFFECTS_DIR`) when it exists; else none, and `save_as` is refused
  naming the flag. A config an app builds itself (`effects_dir_auto` off) keeps the directory
  it names.
- **Tests:** crates/simple_effects_editor/tests/it/files.rs, crates/simple_effects_editor/tests/it/files_tcp.rs, crates/simple_effects_editor/tests/it/config.rs, crates/simple_effects_editor/tests/it/control_tcp.rs

### SFX-084 An outside edit of a file shows live, or waits while there are unsaved edits

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:93 FFxEffectLibrary::InsertArchetype
- **Oracle:** derived
- **Rule:** A file changed outside (a text editor, an agent) arrives as `FileChanged`, from the
  `file` source (watchable: `watch --source file`). Another effect's replaces it in the library
  and the registry; the shown effect's replaces the working definition (an undo step) when it
  has no unsaved edits; with unsaved edits it waits (`pending`; `status` and `list`:
  `changed_on_disk`; the Effect window: `take the file` / `keep my edits`): `Reload` takes it
  (an undo step; undo brings the edits back), `KeepEdits` drops it. Without a waiting version,
  `Reload` reads the file again (`FileText`, checked: an error names the file and line). A file
  the definition equals, or the version the edits started from, changes nothing. A file that
  failed to load (`FileFailed`) sets the message to its error; its next good load sets it to
  `FILE reads again` when nothing else said more.
- **Tests:** crates/simple_effects_editor/tests/it/files.rs, crates/simple_effects_editor/tests/it/files_tcp.rs

### SFX-085 `ctl save`, `save_as`, `open`, `list`, `reload`, `keep`; `curve` and undo steps

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:202 FFxEffectLibrary::SaveAle
- **Oracle:** derived
- **Rule:** `ctl save`, `save_as NAME`, `open NAME|FILE` (a path made absolute), `reload` and
  `keep` plan their actions (a refused one is an error now) and reply with the message; `list`
  replies the directory, `hot_reload`, `shipped`, each file (name, path, whether it is in the
  directory, its effect, whether it is shown, edited, changed on disk) and the effects without a
  file. `status` gives the shown effect's `file` and `changed_on_disk`. Results of the shell
  (`saved`, `file_changed`, `file_failed`, `file_text`) are refused by `act`. `ctl curve PATH`
  without `--inner` (the request's `inner` left out) opens a curve of curves on the inner curve
  nearest the live input (`model::auto_inner`), as the curve editor does. Every control request
  that applies actions ends with a `Commit`, so two requests setting one path are two undo
  steps.
- **Tests:** crates/simple_effects_editor/tests/it/files.rs, crates/simple_effects_editor/tests/it/files_tcp.rs, crates/simple_effects_editor/tests/it/control.rs

## More emitters and fields (SE2)

SE2 (2026-10-29) covers what alchemy's three emitters and seven fields do, by their semantics
(SFX-098; the table of every retail node and parameter is in docs/STATUS.md),
and the common shapes and fields of other engines. Alchemy's generator is unseeded and its
output not bit-exact, so its emitters are compared by their bounds and distributions, its
fields' maths by transcriptions of the C++.

### SFX-086 Spheres and cones with inner bounds; the old shapes draw as before

- **Source:** src/alchemy/alchemy_emitters.cpp:653 FxConeEmitter::EmitParticle, src/alchemy/alchemy_emitters.cpp:829 FxSphereEmitter::EmitParticle
- **Oracle:** derived
- **Rule:** `Shape::Sphere` gains `inner_radius` (default 0) and `sampling` (SFX-087): a
  particle starts at `dir·r` between `inner_radius` and `radius` (on the outer surface with
  `surface`). `Shape::Cone` gains `inner_angle`, `min_distance`, `max_distance` (default 0) and
  `sampling`: from its disc point, in a direction within `inner_angle..half_angle` of `-Z`,
  then `min_distance..max_distance` along it (drawn only when either is above 0). With every
  new field at its default a sphere and a cone draw from the generator exactly as SE0's
  (`radius·∛u`; `1 − u·(1 − cos h)`), so old definitions run bit for bit. `Shape::sphere(r,
  surface)` and `Shape::cone(h, r)` build them; `Shape::radius` is a sphere's, cone's or disc's
  radius.
- **Tests:** crates/simple_effects/tests/it/shapes.rs

### SFX-087 Uniform or linear sampling

- **Source:** src/alchemy/alchemy_emitters.cpp:653 FxConeEmitter::EmitParticle, src/alchemy/alchemy_emitters.cpp:829 FxSphereEmitter::EmitParticle
- **Oracle:** derived
- **Rule:** `Sampling::Uniform` (default) draws a shell's radius uniform in its volume
  (`∛(a³ + (b³ − a³)·u)`), a cone's angle uniform over the solid angle (`cos θ` linear) and a
  sphere's direction uniform on the sphere. `Sampling::Linear` draws radii, start distances and
  angles linearly between their bounds (`a + (b − a)·u`: denser toward the centre and the
  axis) and a sphere's direction as a point uniform in the cube `[-1, 1]³`, normalised (denser
  toward the corners): alchemy's emitters.
- **Tests:** crates/simple_effects/tests/it/shapes.rs

### SFX-088 Box, disc or ring, and line shapes head by their aim

- **Source:** src/alchemy/alchemy_emitters.cpp:749 FxCubeEmitter::EmitParticle
- **Oracle:** derived
- **Rule:** `Shape::Box { half_extents, surface, aim }` starts uniform in the box `−h..h` (on its
  six faces by area with `surface`); `Shape::Disc { radius, inner_radius, aim }` on the annulus
  in the local XY plane uniform by area (a circle when the radii are equal); `Shape::Line {
  start, end, aim }` uniform along the segment. `Aim::Cone { min_angle, max_angle, sampling }`
  heads within those angles of `-Z` (`0, π`: any direction, `Aim::ANY`; default `0, 0`: along
  `-Z`); `Aim::Outward` along the face's normal (a box's surface), from the centre (inside a
  box) or from the axis (a disc, a line), a random direction where that is undefined. Fields at
  their defaults are left out of files.
- **Tests:** crates/simple_effects/tests/it/shapes.rs

### SFX-089 A mesh surface is sampled by area; the adapter fills it from a Bevy mesh

- **Source:** src/alchemy/alchemy_emitters.cpp:829 FxSphereEmitter::EmitParticle
- **Oracle:** derived
- **Rule:** `Shape::Mesh { mesh, surface, aim }` holds a `MeshSurface` (triangles as data, their
  areas summed once): a particle picks a triangle with probability by area (one draw, a binary
  search of the sums), a point uniform on it (two draws) and heads by `aim` (outward: the
  triangle's normal `(b − a) × (c − a)`); without area it starts at the origin heading `-Z`. A
  new mesh shape starts as a unit octahedron. In files the triangles are a list (left out when
  empty) and `mesh` names a mesh asset. The adapter's `compat::mesh_surface` reads a Bevy
  `Mesh`'s triangles (`Mesh::triangles`); an effect entity's `EmitterMeshes` (emitter name →
  `Handle<Mesh>`), or the shape's `mesh` path loaded through the asset server, fills the
  triangles into the definition the instance runs once the mesh is loaded, again when the mesh
  changes or the definition is swapped (the particles kept).
- **Tests:** crates/simple_effects/tests/it/shapes.rs, crates/bevy_simple_effects/tests/it/meshes.rs

### SFX-090 Emission by distance travelled

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** derived
- **Rule:** `EmitterDef::per_distance` (a property, default `0`, then left out of files) owes
  `per_distance·lod·d + owed_d` particles over an update whose emitter frame moved `d` units
  (its translation), the fraction carried as the rate's (SFX-007). Particle `j` of them is
  emitted at the fraction `(j + 1 − owed_d) / (per_distance·lod·d)` of the update, where the
  distance owed reaches a whole one, so a trail's particles lie evenly along the path whatever
  the frame rate; they are merged with the rate's particles (SFX-006) in fraction order and cut
  at the free room (SFX-009). A still emitter emits none by distance; bursts come first.
- **Tests:** crates/simple_effects/tests/it/shapes.rs

### SFX-091 Air: the velocity approaches a wind

- **Source:** src/alchemy/alchemy_fields.cpp:431 FxAirField::Pad5, src/alchemy/alchemy_fields.cpp:463 FxAirField::ApplyFieldToVel
- **Oracle:** derived
- **Rule:** `Field::Air { wind, rate }`: `v += (wind − v)·b`, `b = min(rate·dt, 1)` (`0` for a
  negative or NaN product, `approach_blend`); `wind` is world space, `rate` a property (1/s).
  With no wind it is drag that stops a particle in about `1/rate` s (alchemy's air: `rate =
  4·AirField_Approach`, SFX-098).
- **Tests:** crates/simple_effects/tests/it/fields.rs, crates/simple_effects/tests/it/alchemy.rs

### SFX-092 Radial and vortex fields with a falloff

- **Source:** src/alchemy/alchemy_fields.cpp:556 FxRadialField::Pad5, src/alchemy/alchemy_fields.cpp:597 FxRadialField::ApplyFieldToVel
- **Oracle:** derived
- **Rule:** `Field::Radial { center, strength, radius, falloff, approach, bounds }` with `d = p −
  center` (the centre in the effect's local space): `f = falloff(min(|d| / radius, 1))` (a
  radius below `0.001` is `0.001`); with `approach == 0` a force `v += strength·f·d̂·dt`
  (positive pushes out), with `approach > 0` the velocity approaches `strength·f·d` at that
  rate (SFX-091's blend). `Field::Vortex { center, axis, strength, pull, radius, falloff,
  bounds }`: with `r⊥` the part of `p − center` across the axis (local) and `r̂` its direction,
  `v += falloff(min(|r⊥| / radius, 1))·(strength·(â × r̂) − pull·r̂)·dt` (counter-clockwise seen
  from the axis's tip; none on the axis). `strength` and `pull` are properties; `falloff` a
  curve over the distance fraction (default `1 → 0`).
- **Tests:** crates/simple_effects/tests/it/fields.rs, crates/simple_effects/tests/it/alchemy.rs

### SFX-093 Turbulence: seeded curl noise, and alchemy's jitter

- **Source:** src/alchemy/alchemy_fields.cpp:687 FxTurbulenceField::Pad5, src/alchemy/alchemy_fields.cpp:716 FxTurbulenceField::ApplyFieldToVel
- **Oracle:** derived
- **Rule:** `Field::Noise { strength, frequency, scroll, seed, bounds }`: `v += strength·c·dt` with
  `c` the curl of three 3D gradient noises (`simple_effects::noise`: Perlin's improved noise,
  gradients by a hash of the lattice point and the seed, its analytic gradient) at the
  particle's world position `·frequency + scroll·age` (the instance's age), their seed a hash
  of the instance's seed and `seed`: divergence-free, deterministic, Bevy-free. `Field::Jitter
  { strength, rate }`: the velocity approaches the direction of a point uniform in the cube
  `[-1, 1]³` times `strength·u` at `rate` (SFX-091's blend), its four numbers a hash of the
  particle's seed and age (`particle_draws`): alchemy's turbulence, deterministic.
- **Tests:** crates/simple_effects/tests/it/fields.rs, crates/simple_effects/tests/it/alchemy.rs

### SFX-094 Collision planes, kill regions and bounds

- **Source:** src/alchemy/alchemy_fields.cpp:880 FxCollideField::ApplyFieldToVel, src/alchemy/alchemy_fields.cpp:1071 FLDustField::ApplyFieldToVel, src/alchemy/alchemy_appearances.cpp:5742 FxParticleAppearance::Pad5
- **Oracle:** derived
- **Rule:** After the velocity fields and the move (SFX-010), each `Field::Plane { point,
  normal, restitution, friction, kill }` in order (point and normal in the effect's local
  space) checks the move `p0 → p1`: ending in front (`(p1 − q)·n >= 0`) nothing; behind, with
  `kill` the particle is removed (its age becomes its lifetime), else having crossed during the
  move it is put at the crossing (`s = d0 / (d0 − d1)`) and goes on for the rest of the step
  along the bounced velocity (normal part `−restitution·v_n`, tangential part `(1 −
  friction)·v_t`), having started behind it is put onto the plane (its velocity bounced when it
  heads in); a particle never stays behind a plane. `Field::Kill { bounds, inside }` removes the
  particles outside its bounds (inside them with `inside`). `Bounds` (`Everywhere`, `Sphere {
  center, radius }`, `Box { center, half_extents }`, local) limit where a radial, vortex or
  noise field acts.
- **Tests:** crates/simple_effects/tests/it/fields.rs (proptest), crates/simple_effects/tests/it/alchemy.rs

### SFX-095 Curves over particle speed

- **Source:** src/alchemy/alchemy_appearances.cpp:5511 FxParticleAppearance::IntegrateRecord
- **Oracle:** derived
- **Rule:** `Input::Speed` reads a particle's speed over its emitter's `speed_range (min, max)`
  (default `(0, 10)`, then left out of files): `Ctx::speed_fraction` = `(|v| − min) / (max −
  min)` clamped to `0..=1` (a range that does not rise: `1` at or above `min`; NaN: `0`); `0`
  for the emission-time properties. Size, colour, the custom channels and the fields'
  properties read it per particle at every update, so size and colour by speed are curves (a
  curve of curves over speed and age keeps a life curve per speed). Orienting by velocity is
  `Facing::Velocity` (SFX-019).
- **Tests:** crates/simple_effects/tests/it/shapes.rs

### SFX-096 SE2's values are parameters, explained, in RON and Rust

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** `param::params` lists every new value (`<e>.shape` with seven kinds, its numbers,
  `.sampling`, `.aim`, `.aim.min_angle`…; `<e>.per_distance`; `<e>.speed_range.min/max`;
  `<e>.fields[i].kind` with ten kinds (custom last, not choosable) and each field's values,
  properties, falloff keys and `.bounds`), each with a title, description, unit and typical
  range (`doc`: a field's values explained by its kind, e.g. `fields.vortex.strength`); a new
  kind starts from its defaults; `props_mut` lists `per_distance` and the fields' properties for
  the curve editor; the `input` choices end with `speed`. Files refuse unknown fields of the
  new shapes and fields; values at their defaults are left out; old files read as before. The
  Rust snippet writes a sphere or cone without SE2 fields through its constructor, the rest as
  literals, and builds an equal definition.
- **Tests:** crates/simple_effects/tests/it/fields.rs, crates/simple_effects/tests/it/shapes.rs, crates/bevy_simple_effects/tests/it/presets.rs

### SFX-097 The editor's shape and field gizmos

- **Source:** src/alchemy/alchemy_emitters.cpp:636 FxConeEmitter::Pad5
- **Oracle:** derived
- **Rule:** `simple_effects_editor::gizmos::plan(def, transform)` (pure) gives world-space lines
  for each emitter's shape outline at its offset (a sphere's great circles, a cone's disc, rims
  and sides, a box's edges, a disc's circles, a line, a mesh's edges up to 3000) and its `-Z`
  axis (cones, and boxes and discs aiming in a cone), and for each field: an arrow along
  gravity or the wind from the emitter, a radial field's sphere with six arrows out or in, a
  vortex's axis and a circle of swirl arrows, a plane's square and normal, the bounds' and kill
  regions' outlines (amended by SE24: an orbit field's axis, circle and band, SFX-265). The
  shell draws copy 0's (shapes yellow, fields cyan) while `shape_debug`
  is on: `J`, `--shape-debug`, the View window, `ctl view shape_debug=on|off`,
  `set_shape_debug`/`toggle_shape_debug`. The new parameters are in the Advanced tree and in
  `ctl params`/`set` as every parameter; the Simple panel is unchanged.
- **Tests:** crates/simple_effects_editor/tests/it/gizmos.rs

### SFX-098 Alchemy's emitters and fields map onto these

- **Source:** src/alchemy/alchemy_emitters.cpp:653 FxConeEmitter::EmitParticle, src/alchemy/alchemy_emitters.cpp:749 FxCubeEmitter::EmitParticle, src/alchemy/alchemy_emitters.cpp:829 FxSphereEmitter::EmitParticle, src/alchemy/alchemy_fields.cpp:359 FxGravityField::ApplyFieldToVel, src/alchemy/alchemy_fields.cpp:463 FxAirField::ApplyFieldToVel, src/alchemy/alchemy_fields.cpp:597 FxRadialField::ApplyFieldToVel, src/alchemy/alchemy_fields.cpp:716 FxTurbulenceField::ApplyFieldToVel, src/alchemy/alchemy_fields.cpp:880 FxCollideField::ApplyFieldToVel, src/alchemy/alchemy_fields.cpp:1071 FLDustField::ApplyFieldToVel
- **Oracle:** derived
- **Rule:** Transcriptions of the C++ agree with ours as the retail mapping table of
  docs/STATUS.md says: alchemy's cone (directions by a spread angle linear in
  `MinSpread..MaxSpread` degrees around `+Y`, starting `MinRadius..MaxRadius` along them) has
  our linear cone's angle and distance distributions, turned from `+Y` to `-Z`; its cube
  (`(u − 0.5)·2·Width`: `Width` a half extent) is our box of those half extents turned from
  `+Y` to `-Z` (`(Width, Depth, Height)`) with a linear aim cone; its sphere (a normalised cube point, a radius linear in `MinRadius..MaxRadius`) our
  linear shell. Gravity is our gravity; air our air at `rate = 4·Approach`; radial (`Target =
  (c − p)·Falloff(min(|c − p| / max(R, 0.001), 1))·−M`, blend `min(4·Approach·dt, 1)`, the
  default `Falloff` an ease-out from 1 to 0.001) our approaching radial field at `approach =
  4·Approach` with that falloff as an `EaseOut` curve; turbulence (a target from a normalised
  cube point times `rand·M`) our jitter; collide's response (the velocity mirrored times
  `Reflectivity`) our bounce with `restitution = R`, `friction = 1 − R` and the normal
  reversed; the dust field our `Field::Dust` (SFX-171). What does not
  map is FX2's (the gap list there).
- **Tests:** crates/simple_effects/tests/it/alchemy.rs

### SFX-099 `smoke_trail` and `vortex`

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** derived
- **Rule:** Two original presets (their `provenance` says so), files in the adapter's
  `assets/effects/` registered with the others: `smoke_trail` (a hot exhaust emitter and grey,
  alpha-blended smoke emitted by distance travelled, stirred by curl noise growing with age,
  slowed toward a slow upward wind; controls `density`, `turbulence`, `rise`, `lifetime`,
  `tint`) and `vortex` (streaks born on a ring spiralling into a core around `-Z`: a vortex,
  drag, a little noise and a kill region; a core emitter; a light; controls `swirl`, `pull`,
  `density`, `color`). Both validate, run with finite values, round-trip through RON and their
  snippets, explain every parameter and change nothing at their controls' defaults; drawn, the
  trail of a moving emitter covers more than twice the columns of a still one and the swirl
  draws.
- **Tests:** crates/bevy_simple_effects/tests/it/presets.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs

### SFX-100 Every editor field edits the value it is labelled with, and the effect takes it

- **Source:** src/alchemy/alchemy_ramp.cpp:471 FRampSingle::SetKeyValue, src/alchemy/alchemy_ramp.cpp:462 FRampSingle::SetKeyTime
- **Oracle:** derived
- **Rule:** Driven headlessly through AccessKit (clicks, set values, pointer input on the curve
  plot), every widget of the Effect window (its header, the Simple panel, every Advanced row of
  every shipped preset), the View window and the curve editor sends the action its label names,
  for the value it shows, and nothing without input: an Advanced row, found by its parameter's
  title under its emitter's header, sends `set_param` of that path with the value set; a picker
  shows linear RGB as egui does (the background its sRGB) and sends only an edit; a drag takes
  the key or handle under the press. Every parameter of every preset (the `ctl params` list),
  and every parameter each structural choice brings, set through that action, reaches the
  editor, the registry and the running instance at that path and nowhere else (a structural one
  within its subtree; a modifier colour turning its strength on), and changes the particles, the
  lights or the draws (their materials, or the draws made again with the new capacities), or
  changes nothing for a documented reason checked on the definition; undo restores the
  definition everywhere. Each View setting changes the Bevy component or resource it names, and
  each named control moves its targets as its mapping says.
- **Tests:** crates/simple_effects_editor/tests/it/ui_wiring.rs, crates/simple_effects_editor/tests/it/wiring.rs

### SFX-101 The probe's faces take turns, and a flash renders the whole cube

- **Source:** src/flmaterials/MaterialImpl.cpp:3704 FMaterialImpl::BindEnvMap
- **Oracle:** derived
- **Rule:** With `every_n_frames` = n (`period() = max(n, 1)`), the probe's frame `k` (counted
  from its build) renders face `f` (wgpu's layer order) when `k % n == ⌊f·n / 6⌋`
  (`face_schedule`): each face once in every n frames, as many faces a frame as the six spread
  evenly (n = 1: all six every frame; 2: 3 + 3; 3: 2 + 2 + 2; 4: 2, 1, 2, 1; 5: 2, 1, 1, 1, 1;
  above 6 some frames none). Only the frame's faces' cameras are active (`Camera::is_active`,
  set in `PostUpdate` after the effects' update and before Bevy's visibility check) and only
  their faces are copied into the cube; the others keep their last picture. Frame 0 renders all
  six (the cube starts black), and so does every frame on which an effect within the probe's
  reach flashed, when `refresh_on_burst` (default on): its origin no farther from the probe's
  centre than the cameras' far plane (`reaches`). The turns go on with the next frame as
  without the flash. An instance flashed (`EffectInstance::flashed`) when its last update was
  its first (a spawn, a restart, a definition the draws do not fit), the first after a
  definition swap, fired a burst of at least one particle, or gave an emitter with no live
  particle some. `EffectProbe` counts the frames with a face (`renders`), the faces
  (`face_renders`), the flash refreshes (`flash_renders`) and the last frame's faces. Bevy
  filters a generated environment map before the frame's cameras draw, so a frame shows the
  cube of the frame before: a flash's refresh is seen one frame after it. The defaults are
  n = 3 and `refresh_on_burst` on, in the library and in the editor, whose View window
  (`refresh on bursts`, with its explanation), `--probe-refresh-on-burst`, `view
  probe_refresh_on_burst` and `EditorAction::ToggleProbeRefreshOnBurst` set it; with the probe
  every 3 frames the mirror sphere reflects the steady flame as with every frame, and a
  muzzle flash's burst on a frame whose turn renders only the face away from it is reflected
  the next frame with the refresh and not without.
- **Tests:** crates/bevy_simple_effects/tests/it/probe.rs, crates/bevy_simple_effects/tests/it/gpu.rs (`FL_GPU_TESTS=1`), crates/simple_effects/tests/it/instance.rs, crates/simple_effects_editor/tests/it/model.rs, crates/simple_effects_editor/tests/it/control.rs, crates/simple_effects_editor/tests/it/ui_wiring.rs, crates/simple_effects_editor/tests/it/wiring.rs

## Emitters on and off, and the editor's structure and control commands (SE2d, SE2e)

SE2d and SE2e (2026-10-29, user requests from the first effect made together over `ctl`,
`missile_trail`) switch emitters off and on (SFX-102), add, duplicate, rename, remove and
move them with what refers to them kept right (SFX-103), and give the control CLI what that
session missed.

### SFX-102 An emitter switched off spawns nothing, draws nothing, and its lights go dark

- **Source:** src/alchemy/alchemy_emitters.cpp:326 FFxEmitterBase::SetNodeFlags, src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** derived
- **Rule:** `EmitterDef::enabled` (default `true`; left out of files and the Rust snippet when
  on, `enabled: false` otherwise; files without it read on) switches an emitter. Off, the
  instance's update clears its pool at once (its particles vanish, they do not die out: while
  tuning, the other emitters show alone at once, and a solo shows only its emitter), owes no
  fraction, fires no burst and emits nothing; its batch is empty and the adapter hides its draw
  (`Visibility::Hidden`, no draw call; from SE32 in the same frame, ordered before Bevy's
  `VisibilityPropagate`, SFX-283). Its fields act on its own particles only, so they act on
  nothing. Each light layer that follows it (`LightSpread::emitter`) is dark (intensity 0; with
  a smoothing it fades as any light does), its lights kept in place, so the light entities and
  the draws stay. On again it starts from nothing, its generator where it was. Switching keeps
  the layout (`EffectDef::same_layout`): the other emitters keep their particles. The
  parameter `<emitter>.enabled` (a toggle, group `emitter`, title `On`) is set by `set_param`
  as every other: the Simple panel's and the Advanced tree's checkbox per emitter, `ctl set
  core.enabled=off`, `ctl emitter NAME on|off`. `EditorAction::SoloEmitter(NAME)` switches every
  other emitter off and `NAME` on, or, when `NAME` is the only one on already, every emitter on
  (`ctl emitter NAME solo`, the solo buttons); each of these is one undo step.
- **Tests:** crates/simple_effects/tests/it/structure.rs, crates/bevy_simple_effects/tests/it/headless.rs, crates/bevy_simple_effects/tests/it/gpu.rs (`FL_GPU_TESTS=1`), crates/simple_effects_editor/tests/it/authoring.rs, crates/simple_effects_editor/tests/it/authoring_ctl.rs, crates/simple_effects_editor/tests/it/ui_authoring.rs, crates/simple_effects_editor/tests/it/shell.rs, crates/simple_effects_editor/tests/it/wiring.rs, crates/simple_effects_editor/tests/it/control_tcp.rs

### SFX-103 Emitters added, duplicated, renamed, removed and moved keep their references

- **Source:** src/alchemy/alchemy_alchemy.cpp:894 FAlchemy::InsertNodeByName, src/alchemy/alchemy_alchemy.cpp:900 FAlchemy::RemoveNodeByHash
- **Oracle:** derived
- **Rule:** An emitter's name is ASCII letters, digits, `_` and `-`, not `effect`, `light`,
  `lights`, `quick` or `control`, and no other emitter's (`structure::name_problem`;
  `param::validate` refuses a file breaking it). `EffectDef::insert_emitter` puts an emitter at
  an index, `remove_emitter` takes one with the light layers that follow it and the control
  targets on it or on those layers (a control left without targets goes too; a target on a
  later layer, `lights[k].…`, follows it to its new index), `rename_emitter` renames one and its
  control targets (`<old>.…` → `<new>.…`), `move_emitter` moves one; after each, every light
  layer follows the same emitter by name as before. A new name, order or emitter count is a new
  layout: the running instance is built anew. In the editor: `EditorAction::AddEmitter {
  name, template, at }` (a template `EMITTER` of the shown effect or `EFFECT/EMITTER`, none:
  `EmitterDef::new`'s defaults; at the end without `at`), `RenameEmitter`, `RemoveEmitter` (the
  last emitter stays; the message names the layers, targets and controls that went with it),
  `MoveEmitter`, each one undo step and refused with nothing changed; `ctl emitter add NAME
  [--template T] [--at I]`, `duplicate NAME [NEW]` (after it, `NAME_2` by default), `rename NAME
  NEW`, `remove NAME`, `move NAME INDEX|up|down`; the Advanced tree's emitter list (solo, up,
  down, duplicate, remove, a new emitter's name and template) and each emitter's name field.
  After each, the selected emitter is the same emitter by name (none when it was removed), the
  curve editor's property and the highlighted parameter follow a rename (`<old>.…` →
  `<new>.…`) and are dropped with a removed emitter; an undo or redo that takes away the curve
  editor's property clears it. The shell follows each rename, copy and removal in the copies'
  `EmitterMeshes` (`Effect::MeshKey`). The draws are built anew with the emitters' names.
- **Tests:** crates/simple_effects/tests/it/structure.rs, crates/simple_effects_editor/tests/it/authoring.rs, crates/simple_effects_editor/tests/it/authoring_ctl.rs, crates/simple_effects_editor/tests/it/ui_authoring.rs, crates/simple_effects_editor/tests/it/shell.rs, crates/simple_effects_editor/tests/it/wiring.rs, crates/simple_effects_editor/tests/it/control_tcp.rs

### SFX-104 The texts, a renamed effect and a new effect

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** `EditorAction::SetText { path, text }` sets `effect.description`,
  `effect.provenance`, `<emitter>.description` or `effect.name`; a new name (not empty, no
  spaces around it, no other effect's) renames the shown effect: its library entry, its
  original (revert), its file (a save writes the same file with the new name) and its copies
  (`Effect::Rebuild`), and the registry drops the old name (`Effect::Unregister`,
  `EffectRegistry::remove`); its undo moves it back the same way. `ctl text PATH` reads a text,
  `ctl text PATH TEXT…` sets it; the Advanced tree's `texts` (name, description, provenance) and
  each emitter's description are fields whose edit is sent once they lose the focus (one edit,
  one action), or sooner when the field goes or another source acts (SFX-288, amended by ED1). `EditorAction::NewEffect(NAME)` (`ctl new NAME`, the header's `new effect`) makes
  an effect `NAME` with one default emitter `core`, shown, its file `NAME.effect.ron` created in
  the effects directory when there is one (never over a file); a taken name is refused. A
  reply's and a watch event's `changed` lists the texts as `text.<path>` and each control's
  definition as `controls.<name>`.
- **Tests:** crates/simple_effects_editor/tests/it/authoring.rs, crates/simple_effects_editor/tests/it/authoring_ctl.rs, crates/simple_effects_editor/tests/it/ui_authoring.rs, crates/simple_effects_editor/tests/it/shell.rs, crates/simple_effects_editor/tests/it/wiring.rs, crates/simple_effects_editor/tests/it/control_tcp.rs

### SFX-105 Named controls made, edited and removed

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** `EditorAction::AddControl(Control)`, `SetControl { name, control }` (renamed when
  the new one has another name) and `RemoveControl(NAME)`, each one undo step; the definition
  with the change must validate (SFX-066: a name of ASCII letters, digits and `_`, no other
  control's, a rising finite range holding the default, at least one target, each a float
  parameter or, for a colour, a modifier colour), else nothing changes. `ctl control add NAME`
  (a slider from 0 to 2 at 1 unless `--kind color`, `--range MIN,MAX`, `--default V|R,G,B`,
  `--title`, `--unit`, `--description`, each `--target PATH` with the `--map
  multiply|divide|set`, `--scale` and `--offset` after it; `quick.…` is `effect.quick.…`), `ctl
  control set NAME` (those over the control's own, its value kept unless the kind, range or
  default changes; a target of a path it has changes, `--rename`,
  `--remove-target PATH`), `ctl control remove NAME`. The Advanced tree's `edit controls`: per
  control its name, title, unit and description fields, a slider's min, max and default or a
  colour's default picker, per target its path field, mapping, scale and offset and its removal
  (not the last), a new target by path, the control's removal; a new slider (on
  `effect.quick.size`) or colour control (setting `effect.quick.color`) by name. A short list
  (three or fewer) shows each control open. Amended by SE29: a target may be a whole-number
  parameter (SFX-271); `--whole true|false` and a `whole numbers` toggle per slider (SFX-272).
- **Tests:** crates/simple_effects_editor/tests/it/authoring.rs, crates/simple_effects_editor/tests/it/authoring_ctl.rs, crates/simple_effects_editor/tests/it/ui_authoring.rs, crates/simple_effects_editor/tests/it/wiring.rs, crates/simple_effects_editor/tests/it/control_tcp.rs

### SFX-106 A whole curve at once, and a curve copied

- **Source:** src/alchemy/alchemy_ramp.cpp:471 FRampSingle::SetKeyValue
- **Oracle:** derived
- **Rule:** `CurveEdit::Set { keys }` replaces every key of a curve (an inner curve of a curve
  of curves) with `keys` (`t`, every component of the value, an interpolation or the old first
  key's), sorted by time, its loops and table kept; a constant becomes a curve over its
  property's default input first. Refused (nothing changed): no key, a wrong number of
  components, a non-finite time or value. `ctl curve PATH [--inner J] set T:V[:INTERP]…`.
  `EditorAction::CopyCurve { from, to }` (`ctl curve copy FROM TO`) copies the whole property
  (constant, curve or curve of curves, inputs, loops, tables) onto another of the same value
  type (a number, a vector or a colour), refused otherwise. One undo step each.
- **Tests:** crates/simple_effects_editor/tests/it/authoring.rs, crates/simple_effects_editor/tests/it/authoring_ctl.rs, crates/simple_effects_editor/tests/it/wiring.rs, crates/simple_effects_editor/tests/it/control_tcp.rs

### SFX-107 The effect or an emitter as RON, read and applied all or none

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** `ctl get --ron [effect|EMITTER]` replies the shown effect (`io::to_ron`) or one
  emitter (`io::emitter_to_ron`, the same text as in the effect's file) as RON.
  `EditorAction::ApplyRon { emitter, text }` (`ctl apply FILE|-|--text RON [--emitter NAME]`, the
  file read by the command line) applies a whole effect (checked as a file is, its looks the
  app's; a new name renames the shown effect, SFX-104, refused when another effect has it) or
  one emitter (`io::emitter_from_ron`): the emitter of that name replaced (renamed, with its
  control targets, when the RON names it otherwise) or, without one, added at the end; the
  result validated. All or none, one undo step.
- **Tests:** crates/simple_effects/tests/it/structure.rs, crates/simple_effects_editor/tests/it/authoring.rs, crates/simple_effects_editor/tests/it/authoring_ctl.rs, crates/simple_effects_editor/tests/it/wiring.rs, crates/simple_effects_editor/tests/it/control_tcp.rs

### SFX-108 The camera placed and read

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** `EditorAction::SetCamera(CameraPlace { position, look_at, fov })` (each left out
  stays; `fov` the vertical field of view in degrees, `1..=170`; finite numbers; not looking at
  its own position) is `Effect::PlaceCamera`: the shell's orbit takes the target, the distance,
  yaw and pitch (within ±1.55 rad) of the position, the camera's perspective projection the field
  of view; no undo step. `ctl camera` reads it (position, target, field of view in degrees),
  `ctl camera --pos X,Y,Z --look-at X,Y,Z --fov DEG` places it and replies the camera as placed;
  `status` lists it too. The mouse orbits from there. A placement naming neither position nor
  target (the field of view alone) leaves the orbit as it is, not rebuilt from its own
  position; one whose position would be the point it looks at (one point given where the
  other already is) changes nothing, and the shell says so (SFX-318, amended by ED2).
- **Tests:** crates/simple_effects_editor/tests/it/authoring.rs, crates/simple_effects_editor/tests/it/authoring_ctl.rs, crates/simple_effects_editor/tests/it/shell.rs, crates/simple_effects_editor/tests/it/control_tcp.rs

### SFX-109 A screenshot of the viewport alone, and of a crop

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** `ctl screenshot OUT.png --viewport` (`viewport: true`) leaves the editor's windows
  out of the frame it captures (they are not drawn from the request until the capture is saved,
  then drawn again); `--crop X,Y,W,H` saves only that rectangle of the frame in pixels (refused
  when it does not fit; an empty rectangle refused at once). The reply has the saved `size`, the
  `frame`'s and `viewport`. In a paused editor the viewport shot is the frame with the windows
  hidden (`view ui=off`).
- **Tests:** crates/simple_effects_editor/tests/it/authoring_ctl.rs, crates/simple_effects_editor/tests/it/control_tcp.rs (`FL_GPU_TESTS=1`)

### SFX-110 Each emitter's cost in `status`

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** derived
- **Rule:** `status` lists per emitter of the shown effect (`emitters`): its name, whether it is
  on, its live particles and capacity over every copy, its draws not hidden, its overdraw (the
  screens its quads cover seen from the camera: each particle a square of `size × f / depth`
  pixels, `f = h / (2·tan(fov/2))`, a velocity-facing one `1 + stretch·|v|` times as long, none
  nearer than 0.05 or behind the camera, at most one screen each, summed and divided by the
  viewport's pixels; `cost::overdraw`, the `viewport` given), and `cpu_us`: one update of copy
  0's instance copied with only that emitter on, the fastest of three, in microseconds (measured
  for `status` only). The View window's and `status`'s `draws` count the draws not hidden.
- **Tests:** crates/simple_effects_editor/tests/it/authoring_ctl.rs, crates/simple_effects_editor/tests/it/control_tcp.rs

### SFX-111 A size's slider is logarithmic

- **Source:** src/alchemy/alchemy_ramp.cpp:471 FRampSingle::SetKeyValue
- **Oracle:** derived
- **Rule:** The Advanced tree's sliders of an emitter's size (its constant or a key's value)
  and the size modifiers (`<emitter>.quick.size`, `effect.quick.size`) are logarithmic, the
  smallest positive step 0.001, over the same range (the typical range grown to the value:
  0..5 units for a size, 0..4 for a factor): a spark of 0.02 units and a cloud of 20 both take
  a fine step at their own scale; a typed value outside the range is kept and widens it.
- **Tests:** crates/simple_effects_editor/tests/it/ui_wiring.rs

## The twinkle look (SE2g)

SE2g (2026-10-31, asked by the user while making `galaxy_vortex` live) adds a sixth built-in
look, `twinkle`: a soft round glow whose brightness pulses per particle, each at its own rate
and phase from its seed, white-hot at the top of each pulse, so neighbouring particles sit at
different glow levels at every moment (SFX-112). Its pulse is a function of the core that the
shader repeats (SFX-113). The `streak` look gets the same pulse, off by default (SFX-114).
A repeating burst's times and counts can vary at random, so an emitter pulses unevenly (SFX-115).
Each particle can respond to the force fields with its own strength, so particles at the same
place race or lag instead of moving in step (SFX-116). Bands of brightness can sweep through an
emitter's particles by where they are, outward, around an axis or in a spiral (SFX-117).

### SFX-112 The `twinkle` look in the catalogue

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `simple_effects::look::LOOKS` has `twinkle` sixth (shader id 5), after `flame`; it
  reads no channel and has no aliases. Its numbers, in this order: `rate` 1.5 (pulses per
  second, typical 0..8), `spread` 0.5 (how much a particle's rate differs from `rate`, 0..1),
  `depth` 0.7 (how dark the bottom of a pulse is: 0 never dims, 1 to black), `sharpness` 3 (the
  pulse's exponent: 1 a soft breath, higher a short flash, typical 1..16), `peak` 2 (the
  brightness factor at the top of a pulse, typical 1..6) and `white` 0.6 (how white the centre
  turns at the top of a pulse, toward the colour's peak channel, 0..1). They are parameters
  `<emitter>.look.<name>` like every look's (SFX-075), and a file naming `twinkle` reads with
  the built-in looks (SFX-076).
- **Tests:** crates/simple_effects/tests/it/looks.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs

### SFX-113 The twinkle's pulse

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `look::twinkle_pulse(age, seed, rate, spread)` is a particle's pulse in `0..=1` at
  `age` seconds: with `h1 = hash01(seed)`, `h2 = hash01(seed ^ 0x9e3779b9)` (`hash01(x)` =
  `rng::hash_u32(x) >> 8` over 2^24, the shader's `particle_hash01`), its rate `r = rate · (1 +
  spread · (2·h2 − 1))` and phase `φ = fract(age · r + h1)`, the pulse is `0.5 − 0.5·cos(2π·φ)`.
  `look::twinkle_gain(pulse, depth, sharpness, peak)` is the brightness factor `(1 − depth) +
  (peak − (1 − depth)) · pulse^sharpness`: `1 − depth` at the bottom, `peak` at the top. The
  shader (`looks/twinkle.wesl`) draws the soft glow's falloff (`particle_soft_glow`) in the
  particle's colour mixed toward its peak channel by `white · pulse^sharpness · exp(−8·d²)` (d
  the distance from the quad's centre over its half side), its alpha times the gain. Two
  particles with different seeds pulse out of step; the same seed and age give the same pulse.
- **Tests:** crates/simple_effects/tests/it/looks.rs

### SFX-114 The streak's pulse

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** The `streak` look's numbers continue after `taper` with the twinkle's pulse: `rate`
  1.5, `spread` 0.5, `depth` 0, `sharpness` 3 and `peak` 1 (eight numbers in all). The shader
  multiplies the streak's alpha by `look::twinkle_gain(look::twinkle_pulse(age, seed, rate,
  spread), depth, sharpness, peak)` (SFX-113; no white flash). With the defaults
  the gain is exactly 1 for every pulse, so a streak that sets none of them draws as before and
  a file that leaves them out reads as before.
- **Tests:** crates/simple_effects/tests/it/looks.rs

### SFX-115 A burst's repeats can vary at random

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** derived
- **Rule:** A `Burst` has `repeat_jitter` and `count_jitter` (default 0, clamped to `0..=1` when
  used, refused outside it by `validate`; left out of files when 0, a Rust snippet's `Burst`
  then closing with `..Default::default()`). With a `repeat > 0` and `repeat_jitter > 0`,
  firing `n` happens at `time + repeat · (n + repeat_jitter · h(n, 0))` instead of `time + repeat·n`:
  within `[time + repeat·n, time + repeat·(n+1))`, so the firings stay in order and SFX-008's walk
  over an update is unchanged otherwise. With `count_jitter > 0` firing `n` emits `floor(count ·
  (1 + count_jitter · (2·h(n, 1) − 1)) · scale · lod)` particles (SFX-064's scale). `h(n, k)` in
  `[0, 1)` is a hash of the instance's seed, the emitter's index, the burst's index, `n` and `k`
  (`rng::hash_u32` chained), drawn from no generator: the particles' own random numbers are as
  without jitter. Both 0: exactly SFX-008. Same seed: same times and counts. The parameters are
  `<emitter>.bursts[i].repeat_jitter` and `.count_jitter` (`0..1`), explained in `doc`.
- **Tests:** crates/simple_effects/tests/it/instance.rs, crates/simple_effects/tests/it/authoring.rs

### SFX-116 Each particle's own response to the force fields

- **Source:** src/alchemy/alchemy_fields.cpp:359 FxGravityField::ApplyFieldToVel
- **Oracle:** derived
- **Rule:** An emitter's `response_jitter` (default 0, clamped to `0..=1` when used, refused
  outside it by `validate`; left out of files and of a Rust snippet when 0) gives each particle
  a response `k = field::response(seed, response_jitter)` = `1 + j · (2·h − 1)` with `h =
  hash01(seed ^ 0x85eb_ca6b)` (SFX-113's `hash01`), in `[1 − j, 1 + j)`. In SFX-010's step,
  each field that `field::responds` (gravity, radial, vortex, noise) changes the velocity by
  `k` times its own change: `v + k · (act(v) − v)`; drag, air, jitter, custom fields, planes
  and kill regions act as before. `k` comes from the particle's seed alone, so no generator
  draws more and every particle starts as without it. With `response_jitter` 0, `k` is exactly
  1 and the step is SFX-010's bit for bit. The parameter is `<emitter>.response_jitter`
  (`0..1`), explained in `doc`.
- **Tests:** crates/simple_effects/tests/it/instance.rs, crates/simple_effects/tests/it/authoring.rs

### SFX-117 Glow waves sweep through an emitter's particles

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** An emitter's `wave` (`GlowWave`: `depth` 0, `peak` 1, `sharpness` 2, `rate` 0.5,
  `radial` 0.5, `turns` 0, `center` 0, `axis` +Z) is off while `depth` is 0 and `peak` 1; it is
  left out of files and of a Rust snippet while every value is the default. On, packing a particle (SFX-014) multiplies its colour's
  red, green and blue (not its alpha) by `wave.gain(p, t)`, with `p` its position in the
  effect's local space and `t` the instance's age: with `r` the distance from the axis through
  `center`, `θ` the angle around it measured from `axis.any_orthonormal_pair()`, `φ =
  fract(rate·t − radial·r − round(turns)·θ/2π)` and `pulse = 0.5 − 0.5·cos(2π·φ)`, the gain is SFX-113's
  `twinkle_gain(pulse, depth, sharpness, peak)`. A crest at `r` reaches `r + 1/radial` one
  `1/rate` later: positive `radial` and `rate` sweep outward, `turns` sweeps around, both a
  spiral. Off, the batch is as without it bit for bit. Nothing else changes: the particles move
  and draw from the generator as before. The parameters are `<emitter>.wave.*`, explained in
  `doc`.
- **Tests:** crates/simple_effects/tests/it/instance.rs, crates/simple_effects/tests/it/authoring.rs

## Richer looks and colours (SE2h)

SE2h (2026-11-01, the user's pick from the shader research of the same day) adds looks and
colour options found in open shader work, each written from its published method (no code
copied): a round `glow` with a choice of falloff, a white-hot core and a rim (SFX-118), a
`spikes` look of diffraction spikes with colour fringes (SFX-119), colours from a cosine
palette (SFX-120) and from a blackbody's temperature (SFX-121), a `wisp` look of noise-torn,
dissolving smoke (SFX-122), ribbons through an emitter's particles (SFX-123) and soft particles
that fade where they meet the scene (SFX-124). As everywhere (CLAUDE.md rule 4), what a shader
computes is a core function a test pins; the colour options are computed by the core alone.

### SFX-118 The `glow` look

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `look::LOOKS` continues after `twinkle` with `glow` (shader id 6), reading no
  channel: `profile` 1, `width` 0.3, `tail` 1.5, `whiten` 0.5, `core` 0, `rim` 0, `rim_power` 3.
  `look::glow_terms(d2, v)` at squared distance `d2` from the quad's centre (over its half
  side), with `x2 = d2 / max(width, 0.001)²` and `mask = clamp(1 − d2, 0, 1)²`, is: `falloff =
  shape · mask` with `shape` = `exp(−x2)` (profile 0), `1 / (1 + x2)` (1) or `(1 + x2)^−max(tail,
  0.1)` (2; profile rounded, ties to even as WGSL's `round`, and clamped to 0..2); `white = clamp(whiten · falloff, 0, 1)`; `core =
  core · exp(−16·x2) · mask`; `rim = rim · (1 − √max(1 − d2, 0))^max(rim_power, 0.1) · clamp(8·(1 −
  d2), 0, 1)`. The shader (`looks/glow.wesl`, the same arithmetic) draws `mix(c, peak, white) ·
  falloff + peak · core + c · rim` (c the particle's colour, peak its peak channel) with the
  particle's alpha; everything is 0 at and beyond the quad's inscribed circle.
- **Tests:** crates/simple_effects/tests/it/looks.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs

### SFX-119 The `spikes` look

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `look::LOOKS` continues with `spikes` (shader id 7), reading no channel: `rays` 4,
  `length` 1, `thinness` 40, `fringe` 0.12, `core` 2, `core_width` 0.12, `bar` 0.
  `look::spike_terms(q, v)` at the quad's point `q` in `[−1, 1]²` (turned with the quad by the
  particle's rotation), with `d2 = |q|²` and `mask = clamp(1 − d2, 0, 1)²`, measures `q` against
  the nearest of `n = max(round(rays), 1)` rays (ties to even, as WGSL's `round`, here and for the
  nearest ray) at angles `2πk/n` (`off` = its angle minus the
  nearest ray's): `along = |q|·cos(off)`, `across = |q|·|sin(off)|`. Channel c (0 red, 1 green,
  2 blue) reaches `len_c = max(length · (1 + fringe · (1 − c)), 0.001)`; with `left = max(1 −
  along/len_c, 0)` its ray is `exp(−thinness · across / left) · left² · mask` where `along > 0`
  and `left > 0`, else 0 (a ray tapers to a point at its tip). `core = core · exp(−d2 /
  max(core_width, 0.001)²) · mask`; `bar = bar · exp(−2·thinness·|q.y|) · max(1 − |q.x|, 0)² ·
  mask`. The shader (`looks/spikes.wesl`, the same arithmetic) draws `c · rays + peak · core + c
  · bar` with the particle's alpha. Red reaches further than green and green than blue, so the
  tips fringe from blue to red.
- **Tests:** crates/simple_effects/tests/it/looks.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs

### SFX-120 Colours from a cosine palette

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** An emitter's `palette` (`Palette`: `amount` 0, `seed` 1, `age` 0, `base` = `swing`
  = (0.5, 0.5, 0.5), `cycles` = (1, 1, 1), `phase` = (0, 1/3, 2/3)) is off while `amount` is 0 and left out
  of files and of a Rust snippet while every value is the default. `Palette::at(t)` is `max(base +
  swing · cos(2π·(cycles·t + phase)), 0)` per channel (Inigo Quilez's palette formula); `Palette::t(seed,
  age_norm)` is `seed · hash01(seed ^ 0x27d4eb2f) + age · age_norm` (SFX-113's `hash01`). On,
  packing a particle (SFX-014) takes its colour's red, green and blue toward `at(t) /
  max(at(t)) · max(rgb)` by `amount` (clamped to 0..1): its hue from the palette, its peak
  channel kept (as SFX-063's recolouring); a palette colour without a positive channel leaves it.
  This comes after SFX-121's blackbody and before SFX-117's wave; the alpha, the particles and
  every random draw are as without it, and off the batch is as without it bit for bit. The
  parameters are `<emitter>.palette.*`, explained in `doc`.
- **Tests:** crates/simple_effects/tests/it/instance.rs, crates/simple_effects/tests/it/authoring.rs

### SFX-121 Colours from a blackbody's temperature

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `tint::blackbody(kelvin)` is a glowing body's hue with its peak channel 1: with `T` =
  `kelvin` clamped to 500..40000 (NaN: 6500) and `C2` = 0.014388 m·K, channel c at wavelength
  `λ_c` (610, 550, 465 nm) is `(e^(C2/(λ_c·6500)) − 1) / (e^(C2/(λ_c·T)) − 1)`, Planck's radiance
  over its value at 6500 K, divided by the largest channel; so 6500 K is white, lower is redder
  (red the peak) and higher bluer (blue the peak). An emitter's `blackbody` (`Blackbody`: `amount`
  0, `temperature` a `Prop<f32>` of 6500, read over the particle's age by default) is off while
  `amount` is 0 and left out of files and of a Rust snippet while it is the default. On, packing
  a particle takes its colour toward `blackbody(temperature)` at its own peak by `amount`, as
  SFX-120 does, before the palette. The parameters are `<emitter>.blackbody.amount` and
  `.temperature` (a property: constant or curves), explained in `doc`.
- **Tests:** crates/simple_effects/tests/it/instance.rs, crates/simple_effects/tests/it/authoring.rs

### SFX-122 The `wisp` look

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `look::LOOKS` continues with `wisp` (shader id 8), reading no channel: `scale` 2.5,
  `warp` 0.35, `speed` 0.4, `texture` 0.6, `dissolve` 0, `edge` 0.08, `edge_glow` 2.
  `look::value_noise(x, y)` hashes its unit cell's corners as `hash01(hash_u32(ix ^
  hash_u32(iy)))` (the integer parts as `u32`, wrapping) and blends them with `6t⁵ − 15t⁴ +
  10t³`; `look::fbm` sums three octaves (frequency ×2, amplitude ×½, octave o shifted by o·(17.3,
  9.1)) over 1.75; both are in `0..1`. `look::wisp_terms(q, age, age_norm, seed, v)`: with the
  particle's offset `o = (hash01(seed ^ 0x165667b1)·64, hash01(seed ^ 0xd3a2646c)·64 + age·speed)`
  and `p = q·scale + o`, `n1 = fbm(p)`, `n2 = fbm(p + (5.2, 1.3))`, the warped point `w = q + warp
  · 2·(n1 − ½, n2 − ½)`: `density = clamp(1 − |w|², 0, 1)² · clamp(1 − |q|², 0, 1) · max(1 −
  texture + texture·2·n2, 0)`; with `e = max(edge, 0.001)` and `th = dissolve · age_norm · (1 + e)
  − e`, `keep = smoothstep(th, th + e, n1)` and `rim = keep · (1 − smoothstep(th + e, th + 2e,
  n1)) · edge_glow · clamp(th/e + 1, 0, 1)`. The shader (`looks/wisp.wesl`, the same arithmetic)
  draws `c · density · keep + peak · rim · density` with the particle's alpha. Without
  `dissolve` nothing burns away (`keep` 1 and no rim for every `n1 ≥ 0`); with `dissolve` 1 all of
  it is gone by the end of the particle's life. Each seed has its own pattern.
- **Tests:** crates/simple_effects/tests/it/looks.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs

### SFX-123 Ribbons through an emitter's particles

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `Facing::Ribbon { max_link }` joins an emitter's particles in pool order (oldest
  first, SFX-013: the order they were born) into one band. `ribbon::linked(p, j, max_link)`:
  particle `j + 1` exists and, when `max_link > 0`, `|p[j+1] − p[j]| ≤ max_link`.
  `ribbon::corner(p, size, i, c, eye, max_link)` is `None` (the quad collapses) when `i` is not
  joined to `i + 1`; else, with `e` = `i + 1` for `c.y > 0` and `i` otherwise, `prev` = `p[e−1]`
  when `e − 1` is joined to `e` (else `p[e]`), `next` = `p[e+1]` when `e` is joined to it (else
  `p[e]`), `along = normalize(next − prev)` and `side = normalize(along × normalize(eye −
  p[e]))` (zero vectors staying zero), it is `p[e] + side · size[e] · c.x`. So both segments at a
  joint share its two corners and the band has no gaps; it is `size` wide and faces the eye.
  The vertex shader (`particle.wesl`, facing 2, `max_link` in `ParticleParams::stretch`) places
  the corners so and gives each its end particle's colour and age, the uv `(c.x + 0.5, 0.5)`
  (a round look draws the band's profile) and particle `i`'s index. The parameter is
  `<emitter>.facing` = `ribbon` with `<emitter>.facing.max_link` (`0..5`; 0: never broken),
  explained in `doc`; RON and Rust write `Ribbon { max_link }`. Amended by SFX-225 (SE20): a band
  is also broken after a joint that carries a cut (`ribbon::linked_cut`; no cut: as here).
- **Tests:** crates/simple_effects/tests/it/instance.rs, crates/simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs, crates/simple_effects/tests/it/beams.rs

### SFX-124 Soft particles fade where they meet the scene

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** An `Appearance` has `soft` (default 0: off, left out of files and of a Rust
  snippet, whose `Appearance` then closes with `..Default::default()`). `soft_fade(behind, soft)`
  is `clamp(behind / soft, 0, 1)`, and 1 when `soft ≤ 0` or either is NaN. The adapter passes
  `soft` in `ParticleParams::soft`; when the view has a depth prepass (Bevy's `DepthPrepass`, the
  shader def `DEPTH_PREPASS`) every fragment of the particle material and of every look takes
  `behind` = its view depth minus the prepass' at its pixel (both through
  `depth_ndc_to_view_z`, so the distance in world units from the fragment back to the opaque scene)
  and is faded by `soft_fade(behind, soft)`: all of its output when added or premultiplied, only
  its alpha when alpha blended (`particle_faded`). Without a depth prepass, or with `soft` 0,
  nothing changes. The editor's camera has a depth prepass. The parameter is `<emitter>.soft`
  (`0..2`), explained in `doc`.
- **Tests:** crates/simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs

## Flipbooks (SE2i)

SE2i (2026-11-01, first of the user's picks from the research of NVIDIA's, Frostbite's,
Unreal's and Unity's VFX work) adds textures and flipbooks: a `sprite` look drawing an image or
an atlas of frames played over a particle's life or at a frame rate (SFX-125), drawn by the
adapter from an image asset (SFX-126).

### SFX-125 The `sprite` look and its flipbook frames

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `look::LOOKS` continues with `sprite` (shader id 9), reading no channel: `columns` 1,
  `rows` 1, `frames` 0, `fps` 0, `cycles` 1, `random_start` 0, `blend` 1. An `Appearance` has
  `texture` (an asset path; empty, the default, is none and left out of files; a Rust snippet
  writes it when set). `look::flipbook_frames(age, age_norm, seed, v)`: with `cells =
  max(round(columns), 1) · max(round(rows), 1)` (rounding ties to even, as WGSL's `round`), `n` =
  `min(round(frames), cells)` when `round(frames) ≥ 1`, else `cells`; `start` = `floor(hash01(seed
  ^ 0x2c1b3c6d) · n)` when `random_start ≥ 0.5`, else 0; `pos` = `age · fps` when `fps > 0`, else
  `clamp(age_norm, 0, 1) · n · max(cycles, 0)`, and in that last case with `start` 0 and
  `cycles ≤ 1` at most `n − 1` (the last frame holds at the end of the life); `f = pos + start`,
  `a = floor(f) mod n`, `b = (floor(f) + 1) mod n` (Euclidean), `t = f − floor(f)` when `blend ≥
  0.5` and `n > 1`, else 0. `look::flipbook_uv(frame, columns, rows, uv)` is `((col + u)/c, (row +
  v)/r)` with `c`, `r` the rounded counts (at least 1), `col = frame mod c` and `row = floor(frame
  / c) mod r`: frames left to right, top to bottom (uv's v down, as images are stored).
- **Tests:** crates/simple_effects/tests/it/looks.rs, crates/simple_effects/tests/it/authoring.rs

### SFX-126 The adapter draws an emitter's texture

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `LookMaterial` binds the emitter's texture at bindings 1 (texture) and 2 (sampler):
  the image the app put in `EffectTextures` under the `texture` path, else the asset server's
  load of that path, none (Bevy's fallback image) for an empty path. The `sprite` shader
  (`looks/sprite.wesl`) takes SFX-125's frames from the particle's age, life share and seed (the
  same arithmetic), samples frames `a` and `b` at `flipbook_uv(frame, columns, rows, (u, 1 −
  v))` (the quad's uv with its v turned down), mixes them by `t` and draws the particle's colour
  times the texture's (RGB and alpha). A changed `texture` remakes the material (SFX-079).
- **Tests:** crates/bevy_simple_effects/tests/it/gpu_presets.rs

### SFX-127 An effect's emitters draw in their definition's order

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** The base material of emitter `i`'s draw has `order = −i · EMITTER_ORDER_STEP`
  (`1e−4`), returned as Bevy's `Material::depth_bias`, which Bevy adds to a transparent draw's
  view distance when it sorts them (back to front). So an effect's emitters, all at its place,
  draw in their definition's order (the first behind), not in an order the materials' asset ids
  pick, and an effect drawn from its file is the same image as the preset (SFX-082) whatever
  materials were made on the way. Effects at different places still sort by distance.
- **Tests:** crates/bevy_simple_effects/tests/it/gpu_presets.rs

### SFX-128 A flipbook bake's frames and atlas

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `bake::BakeSpec::parse` reads `EFFECT OUT` and `--frames` (16), `--columns` (default
  `ceil(√frames)`), `--tile` (128), `--duration` (1), `--warmup` (0), `--fps` (60), `--camera`
  (0,0,5), `--look-at` (0,0,0), `--fov` (45), `--intensity` (1), `--seed` (1); it refuses a frame
  count, tile or fps of 0, a negative duration or warm-up, an unknown option and anything but two
  paths, and `--help` asks for the help. `bake::capture_steps` captures frame `k` of `n` after
  `round((warmup + duration · k/n) · fps)` steps of `1/fps` seconds. `bake::compose(tiles, columns,
  tile)` lays the RGBA8 tiles out left to right, top to bottom (SFX-125's order) in an atlas
  `columns · tile` wide and `ceil(n / columns) · tile` high; each pixel gets the alpha `a = max(r, g,
  b)` and its channels `round(c · 255 / a)` (un-premultiplied over the black it was drawn on, so
  the `sprite` look draws it as it looked, added or blended); black and cells without a frame are
  transparent black. All three are pure.
- **Tests:** crates/simple_effects_editor/tests/it/bake.rs

### SFX-129 `simple_effects_editor bake` writes an effect's flipbook

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `simple_effects_editor bake EFFECT.effect.ron OUT.png [options]` reads the file (its
  looks the built-in ones, errors with file and line), plays it in an offscreen app (its own,
  not a running editor's) whose time advances `1/fps` per frame, the effect placed one frame
  after the start at the origin with its seed and intensity, the camera at `--camera` looking at
  `--look-at` with `--fov` into a `tile`-pixel square over black; at each of SFX-128's capture
  steps time stands still until the frame is captured. The atlas (SFX-128) is written as a PNG
  and a JSON line `{"ok":true,"path","size","frames","columns","rows"}` printed; errors go to
  stderr with exit code 1 (2 for a bad command line). The same file and options write the same
  bytes.
- **Tests:** crates/simple_effects_editor/tests/it/bake.rs

## Lit particles (SE2j)

### SFX-130 Particles lit by the scene's lights

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** An `Appearance` has `lit` (default 0, left out of files and of a Rust snippet).
  `lit_factor(light, lit)` is `1 + (light − 1) · clamp(lit, 0, 1)` per channel. With `lit > 0`
  every fragment of the particle material and of every look has its colour (not its alpha)
  multiplied by `lit_factor` of the light it receives: Bevy's PBR lighting
  (`apply_pbr_lighting`) of a white, fully rough, non-metallic surface without reflectance at the
  fragment, seen along its normal (so Bevy's diffuse does not depend on the camera), once with
  the normal toward the camera and once away from it, averaged, with no
  shadows received; so the scene's lights, its ambient and environment light colour the
  particles. This comes before SFX-124's fade. With `lit` 0 nothing changes. The parameter is
  `<emitter>.lit` (`0..1`), explained in `doc`.
- **Tests:** crates/simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs


### SFX-131 Rounded lighting

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** An `Appearance` has `rounded` (default 0, left out of files and of a Rust snippet).
  `lit_normals(uv, rounded)` gives a lit particle's front and back normals in its quad's frame
  (x its right, y its up, z toward the camera): with `k = clamp(rounded, 0, 1)` and `s` the unit
  ball's normal at `(2u − 1, 2v − 1)` (`sz = sqrt(1 − sx² − sy²)`; outside the inscribed circle
  `(sx, sy)` normalized and `sz = 0`), front `normalize(mix((0, 0, 1), s, k))`, back
  `normalize(mix((0, 0, −1), (sx, sy, −sz), k))`. SFX-130's two lightings use these normals,
  turned into the world by the quad's axes (the camera's right and up turned by the particle's
  rotation, and toward the camera); flat (`k` 0) they are SFX-130's. So a ball-lit particle is
  bright on the side its light is on. The parameter is `<emitter>.rounded` (`0..1`), explained
  in `doc`.
- **Tests:** crates/simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs

## Six-way lighting (SE2k)

SE2k (2026-11-01) lights smoke from six baked directions: two lightmaps, made by our own baker
(SFX-135) or by a volume tool such as EmberGen (docs/six-way.md), lit by the scene's lights from
wherever they are.

### SFX-132 The `six_way` look and its light

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `look::LOOKS` continues with `six_way` (shader id 10, alias `six_way_smoke`), reading
  no channel: `sprite`'s seven flipbook numbers (SFX-125) and `emissive` 1. An `Appearance` has
  `texture2` (an asset path; empty, the default, is none and left out of files; a Rust snippet
  writes it when set). The two images are lightmaps: `texture`'s red, green and blue are the
  smoke lit from the right, the top and the back, its alpha the smoke's alpha; `texture2`'s red,
  green and blue lit from the left, the bottom and the front, its alpha a glow mask.
  `look::six_way_axes(rotation)` gives those six directions in that order in the camera's frame
  (x right, y up, z toward the camera), turned as the particle's quad: right `(cos r, sin r,
  0)`, top `(−sin r, cos r, 0)`, back `(0, 0, −1)` (away from the camera), then their negatives
  (left, bottom, front `(0, 0, 1)`). `look::six_way_light(m, direct, indirect)` is `Σ mᵢ ·
  directᵢ + mean(m) · indirect`. `look::six_way_color(colour, light, alpha, glow, emissive)` is
  rgb `colour · (light + emissive · glow)`, alpha `colour.a · alpha`.
- **Tests:** crates/simple_effects/tests/it/looks.rs, crates/simple_effects/tests/it/authoring.rs

### SFX-133 The adapter lights six-way particles

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `LookMaterial` binds the emitter's `texture2` at bindings 3 (texture) and 4
  (sampler), found as SFX-126 finds `texture`. The `six_way` shader (`looks/six_way.wesl`) takes
  SFX-125's frames, samples and mixes both maps as `sprite` does, and lights them with
  SFX-132's arithmetic: `directᵢ` is Bevy's PBR lighting of SFX-130's surface with the normal
  along axis `i` in the world (the quad's axes of SFX-131) without ambient or environment light
  (Bevy's diffuse occlusion 0), `indirect` that lighting toward the camera with them minus
  without (at least 0). SFX-130's `lit` and SFX-124's fade then apply as to every look.
- **Tests:** crates/bevy_simple_effects/tests/it/gpu_presets.rs

### SFX-134 An effect's draws take its render layers

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** When an effect entity with Bevy's `RenderLayers` is built (SFX-017), each of its
  emitter draws gets a copy of them, so the cameras that see the effect see its particles; an
  effect without them leaves its draws without (Bevy's layer 0).
- **Tests:** crates/bevy_simple_effects/tests/it/headless.rs

### SFX-135 `bake --six-way` writes six-way lightmaps

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `BakeSpec::parse` reads `--six-way NEG` (a path; without one an error).
  `bake::six_way_def(def)` is `def` named `"<name> (six-way lit)"` with every emitter `lit` 1 and
  `rounded` 1 (SFX-130, SFX-131). `bake::six_way_lights(camera, look_at)` are the ways the light
  shines, in SFX-132's order, for the camera's right `R`, up `U` and toward-the-camera `T`:
  `−R, −U, T, R, U, −T` (light from the right shines toward the left; from the back toward the
  camera). `bake::SIX_WAY_LUX` is `2π · 1.2`. `bake::compose_six_way(unlit, lit, columns, tile)`
  lays the frames out as SFX-128's `compose`: a pixel's alpha `a` is its unlit tile's brightest
  channel; direction `i`'s value is `srgb(min(lin(peak(litᵢ)) / lin(a), 1))` (`lin`, `srgb`: the
  sRGB transfer functions); the first atlas holds right, top, back and `a`, the second left,
  bottom, front and 0; where `a` is 0 both are transparent black. All pure. With `--six-way`,
  SFX-129's shell plays the definition on render layer 0 and `six_way_def`'s copy (same seed)
  on layer 1, each seen by its own camera (the lit one with exposure EV100 0), without ambient
  light and with one white `DirectionalLight` of `SIX_WAY_LUX`; at each capture step it captures
  the unlit camera, then for each direction turns the light to shine that way, lets one frame
  pass and captures the lit camera; `OUT` gets the first atlas and `NEG` the second, and the
  JSON line names `negative`.
- **Tests:** crates/simple_effects_editor/tests/it/bake.rs

## The particle spreadsheet (SE2n)

SE2n (2026-11-01, the user's pick from the research: Niagara's debugger and attribute
spreadsheet) shows an effect's particles one by one: in the core as rows, over the control
server, and in a window of the editor, frame by frame with pause and step.

### SFX-136 A batch's particles as rows

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `RenderBatch::rows()` unpacks each of the batch's `count` particles in its order
  (SFX-015's layout) into a `ParticleRow`: `index`, `position`, `age_norm`, `velocity`, `size`,
  `color`, `rotation`, `age`, `lifetime`, `seed` (the `u32` of the bits) and each custom
  channel. `PARTICLE_COLUMNS` are `index age life lifetime x y z speed size r g b a rotation
  seed`; `ParticleRow::column(name)` reads them (`life` the `age_norm`, `speed` the velocity's
  length, `seed` as a float), none for another name.
- **Tests:** crates/simple_effects/tests/it/instance.rs

### SFX-137 `ctl particles`

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `particles::sorted(rows, sort)` orders rows by a column of `PARTICLE_COLUMNS`,
  ascending or descending, ties in the batch's order and NaNs last; an unknown column is an
  error. The request `{"cmd":"particles","emitter","sort","descending","offset","limit"}`
  (all optional; `sort` `index`, `limit` 20) replies the effect, frame, age, whether paused, the
  sort, and per emitter (the named one, an unknown name an error) of the first copy after the
  last frame: its name, live count, capacity, the offset, how many rows it shows and the rows
  `offset .. offset + limit` sorted (each with place, velocity, speed, size, colour, rotation,
  age, lifetime, life, seed and custom channels, numbers rounded to `1e−5`). The command line
  is `ctl particles [EMITTER] [--sort COL] [--desc] [--offset N] [--limit N]`.
- **Tests:** crates/simple_effects_editor/tests/it/control.rs, crates/simple_effects_editor/tests/it/control_tcp.rs

### SFX-138 The Particles window

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `EditorState::show_particles` (`--particles`, the `N` key, the View window's
  checkbox, `view particles=on|off`, the actions `set_particles` and `toggle_particles`) shows
  the Particles window: the selected emitter's particles (the first emitter's without a
  selection) of the first copy after the last frame, its live count and capacity, a table of
  at most 500 rows (index, age, life, place, speed, size, colour with a swatch, rotation, seed;
  the rest counted) sorted by a column the window keeps (SFX-137's order), and buttons to pause
  or resume and to step one frame. Closing it sends `set_particles` false. The shell reads the
  batches only while the window is open.
- **Tests:** crates/simple_effects_editor/tests/it/control.rs, crates/simple_effects_editor/tests/it/ui_wiring.rs

## Timeline scrubbing (SE2o)

SE2o (2026-11-01, the user's pick from the research, after Niagara's and VFX Graph's timeline
scrubbing) shows any moment of an effect again, exactly, from deterministic snapshots.

### SFX-139 A timeline seeks by playing from snapshots

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `Timeline::new(start, dt, every, limit)` holds `start` (an instance before its first
  update) as snapshot 0. `steps(seconds)` is `round(seconds / dt)`, at least 0. `seek(seconds,
  inputs, transform)` clones the latest snapshot at or before `n = steps(seconds)` steps and
  plays the rest, step `k` as `update(dt, inputs, transform(k · dt))`, recording the instance
  after each multiple of `every` steps as the next snapshot while fewer than `limit` are kept.
  The result equals a clone of `start` played the same `n` steps, bit for bit (batches and age).
- **Tests:** crates/simple_effects/tests/it/instance.rs

### SFX-140 The editor's seek

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** The action `seek` (seconds; NaN and negatives as 0) pauses the editor and asks the
  shell to show every copy `t` seconds after its start: each copy's instance becomes its
  timeline's seek (SFX-139) with `dt` `1/60` s, a snapshot every 30 steps, at most 240, from a
  fresh instance of its definition and seed, its inputs, and its pose on the motion path
  (`scene::copy_pose`) at the moment it started plus the step's time; a copy keeps its timeline
  while its definition (the same one), seed, inputs, motion, start and place stay. The path's
  clock (`MotionClock`) then moves so the path shows the same moment. The shell does this after
  the frame's effect update and before the upload, so the frame's own time step does not move
  the moment shown. The request
  `{"cmd":"seek","seconds"}` (a negative or not finite time an error), the command line `ctl seek
  SECONDS` and the Effect window's seek slider (to the effect's duration, else 10 s) send it.
  A live edit still keeps the particles (SFX-026); a seek replays the current definition from
  the start.
- **Tests:** crates/simple_effects_editor/tests/it/shell.rs, crates/simple_effects_editor/tests/it/control.rs

## Child emitters (SE2p)

SE2p (2026-11-01, the user's pick from the research: Niagara's event handlers and VFX Graph's
GPU events, done on the CPU and deterministic) lets an emitter spawn its particles at another
emitter's particles' births, deaths or intervals.

### SFX-141 Child emitters

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** An `EmitterDef` has `trigger: Option<Trigger>` (none, the default, left out of files
  and of a Rust snippet): `parent` (another emitter's name), `event` (`Birth`, `Death`, `Every {
  interval }`) and `count` (default 1). `effect::child_parents` gives each emitter's parent's index:
  none without a trigger, for a parent not in the list, or for itself. In an update, for a child
  of emitter `e`: after `e`'s particles step and before the dead are removed, `Death` takes each
  particle with `age ≥ lifetime` (one event) and `Every` each live particle once per
  `effect::passes(age − dt, age, interval)` (`floor(age/interval) − floor(max(age − dt, 0)/interval)`,
  at most `MAX_PASSES` 64, none for an interval that is not positive), in the pool's order;
  `Birth` takes the particles `e` emitted this update (bursts, rate, distance), in order. After
  every emitter has stepped and emitted, the children in the list's order each spawn, for each
  event in order, `floor(count · density · lod) · times` particles (as a burst's count, SFX-064),
  until their pool is full: each emitted as by the rate (SFX-005) from a frame at the event's
  position with the effect's rotation and scale, no sub-frame age, the parent particle's velocity
  as the emitter's own (so `inherit_velocity` takes a share of it). A child's spawned particles
  are births for the children after it in the list. A disabled parent makes no events, a
  disabled child spawns nothing; a child still has its own rate and bursts. `param::validate`
  refuses a parent that is not another emitter of the effect and an `Every` interval that is not
  positive. Parameters: `<emitter>.trigger` (`none`, `birth`, `death`, `every`; turned on with the
  first other emitter as the parent and count 1, `every` with interval 0.1), `.trigger.parent`
  (the parent's index), `.trigger.count` and `.trigger.interval`, explained in `doc`. Renaming the
  parent renames it in its children's triggers; removing it removes their triggers (named in
  `Removed::children`). Amended by SE29: `every` spawns at every Nth event only (SFX-270).
- **Tests:** crates/simple_effects/tests/it/children.rs

## Axis facing and screen-space size (SE2l)

SE2l (2026-11-01, from the bevy_hanabi comparison: the user's "cheap ones") adds quads lying in a
fixed plane and sizes in pixels.

### SFX-142 Axis facing

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** `Facing::Axis { normal, local }` (the facing choice `axis`, set with normal `+Y`, not
  local; parameters `<emitter>.facing.normal` and `.facing.local`, explained in `doc`; written in
  files and snippets). `axis_basis(normal)` makes the normal unit (`+Y` for a zero or non-finite
  one) and with `r = −Y` (`+Z` when `|n.y| > 0.999`) gives right `normalize(n × r)` and up `n ×
  right`. `facing_normal(facing, rotation)` is the normal turned by the effect's rotation when
  `local`, the normal itself otherwise, none for another facing. The adapter writes it into the
  storage buffer's header (`vec4` 0's `y, z, w`, after the live count) at each upload, from the
  effect entity's global rotation; the vertex shader (facing 3) builds the quad from the basis
  turned by the particle's rotation, its size as the camera facing's. Lit particles (SFX-130,
  SFX-131) take the plane's axes, its normal on the camera's side. The editor's cost estimate
  counts an axis quad as a camera-facing one.
- **Tests:** crates/simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs

### SFX-143 Screen-space size

- **Source:** src/alchemy/alchemy_appearances.cpp:5176 FxParticleAppearance::FxParticleAppearance
- **Oracle:** derived
- **Rule:** An `Appearance` has `screen_size` (default off, left out of files and of a Rust
  snippet; parameter `<emitter>.screen_size`, explained in `doc`). `pixel_world_size(px, depth,
  proj_y, height, ortho)` is `px · 2 · depth / (proj_y · height)`, or `px · 2 / (proj_y · height)`
  orthographic. With it on, the vertex shader takes a particle's size (a ribbon's width at each
  end) as pixels: that function of it with the view's depth of the particle, the projection's
  `[1][1]`, the viewport's height and whether the projection is orthographic (`[3][3]` 1). The
  editor's cost estimate takes such a size as the quad's side on the screen.
- **Tests:** crates/simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs

## Particles in the instance's space and quads across the velocity (SE2q)

SE2q (2026-11-05, asked by the Freelancer port for its effects: a vortex of streaks that turns
with its node, a shield of quads tiling a sphere's shell) lets an emitter keep its particles in
the instance's own frame and adds a facing across the velocity. They should look right; they do
not follow alchemy's arithmetic.

### SFX-144 Particles in the instance's space

- **Source:** src/alchemy/alchemy_emitters.cpp:517 FFxEmitterBase::SubmitParticle FUN_06206ab0
- **Oracle:** derived
- **Rule:** An `EmitterDef` has `space: Space` (`World`, the default, left out of files and of a
  Rust snippet; `Local`; parameter `<emitter>.space`, the choices `world` and `local`, structural,
  explained in `doc`). A `World` emitter is as before. A `Local` emitter's pool holds its particles
  in the instance's frame: in an update it emits and steps as a `World` emitter would at the
  identity frame (no translation, rotation or scale; the emitter's own velocity zero, so
  `inherit_velocity` inherits nothing), so its fields, planes, kill regions and glow wave act in
  that frame; the distance it owes particles for (SFX-090) is still the instance's travel in the
  world. Packing (SFX-014) writes each of its particles through the update's transform: the
  position by `transform_point3`, the velocity by `transform_vector3` (the bounds of the batch from
  those positions), so the batch stays in world space and an instance whose transform turns or
  moves takes its live particles with it at once. A child's event (SFX-141) is taken from its
  parent's space into the child's (`transform` or its inverse; the child's motion the identity
  frame when it is `Local`). A light that follows particles takes their packed positions.
  `EffectDef::same_layout` is false when an emitter's space differs, so a change restarts the
  instance. An axis facing's `local` normal (SFX-142) is in the instance's frame for both spaces.
- **Tests:** crates/simple_effects/tests/it/space.rs

### SFX-145 Quads across the velocity

- **Source:** src/alchemy/alchemy_appearances.cpp:2516 FxPerpAppearance::FillGeometry
- **Oracle:** derived
- **Rule:** `Facing::Perp { viewing_angle_fade }` (the facing choice `perp`, set with fade 0;
  parameter `<emitter>.facing.viewing_angle_fade`, explained in `doc`; written in files and
  snippets, the fade defaulting to 0 when a file leaves it out). Each particle has an `axis` in the
  pool. `perp_normal(v)` is `v / |v|`, `+Y` for a length at or below `1e-6` or not finite.
  `perp_axis(n, prev)` is `prev − n (prev · n)` made unit when its squared length is above `1e-6`,
  else the reference `r` (`+Y`, `+Z` when `|n.y| > 0.999`) so projected and made unit. A particle is
  born with `axis = perp_axis(perp_normal(velocity), 0)` (every facing; no random number); in each
  step of a perp emitter after the fields and planes `axis = perp_axis(perp_normal(v), axis)`, so
  the axis turns with the velocity and never flips. `perp_basis(v, axis)` is right `perp_axis(n,
  axis)` and up `n × right` with `n = perp_normal(v)`. A perp emitter's batch carries one more
  `vec4` per particle after the custom channels (`BatchLayout::axis`, `RenderBatch::axis`): the
  axis in the batch's space (a `Local` emitter's turned by the transform) made `perp_axis` of the
  packed velocity's normal, and 0. The vertex shader (facing 4) builds the quad as the camera
  facing does from `perp_basis` of the packed velocity and axis turned by the particle's rotation,
  so the quad's normal is the velocity. `viewing_fade(n, to_camera, w)` is 1 for `w ≤ 0`, else
  `t²` with `t = clamp(|n · normalize(to_camera)| / w, 0, 1)`: with a positive fade the shader
  multiplies the particle's alpha by it (to 0 edge-on). Lit particles take the quad's axes, its
  normal on the camera's side. `EffectDef::same_layout` is false when an emitter turns perp or
  stops being so (its stride changes). The editor's cost estimate counts a perp quad as a
  camera-facing one.
- **Tests:** crates/simple_effects/tests/it/space.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs

## Simulation on the GPU (SE7)

The user's request (2026-11-15): dense effects (smoke, dust, sparks) should not cost the CPU a
step per particle. One update of the core costs 40 ns (no fields) to 170 ns (curl noise) per
live particle on one thread (`cargo run --release -p simple_effects --example bench`), so
100 000 smoke particles take about 17 ms. An emitter can hand its particles to the GPU: the
core then only decides what is born (the same random draws as before) and keeps count; a
compute shader moves, ages and packs them. The core stays the definition of every number: the
shader repeats the core's functions, and the tests compare what the GPU holds with a CPU
instance of the same effect.

### SFX-146 An emitter's simulation: on the CPU or on the GPU

- **Source:** none (a port addition)
- **Oracle:** derived
- **Rule:** An `EmitterDef` has `simulation: Simulation` (`Cpu`, the default, left out of files
  and of a Rust snippet; `Gpu`; parameter `<emitter>.simulation`, the choices `cpu` and `gpu`,
  structural, explained in `doc`). `gpu::unsupported(effect, e)` lists what keeps emitter `e` on
  the CPU, empty when nothing does: a custom field; more than `gpu::MAX_FIELDS` (8) fields; a
  ribbon facing; a glow wave, palette or blackbody tint that is on; a light layer whose spread
  follows the emitter's particles (`Particles`, `Bins`, `PerParticle`); another emitter whose
  trigger names it as its parent; a property (size, colour, a custom channel, a field's number)
  that reads both per-particle inputs (`ParticleAgeNorm` and `Speed`). `gpu::effective(effect,
  e)` is `simulation == Gpu` with nothing unsupported. An instance has a GPU backend or not
  (`EffectInstance::set_gpu`, off for a new instance): without one every emitter runs as before,
  whatever its `simulation` (a headless app, a timeline's replay, a device without compute
  shaders), bit for bit as the same definition with `Cpu`. With one, the effective emitters run
  as SFX-147..SFX-150 say and the others as before. `EffectDef::same_layout` is false when an
  emitter's effective simulation differs, so such a change restarts the instance. `restart` and
  a `set_def` that starts afresh keep the backend.
- **Tests:** crates/simple_effects/tests/it/gpu.rs

### SFX-147 A GPU emitter's slots

- **Source:** none (a port addition)
- **Oracle:** derived
- **Rule:** The core keeps, for a GPU emitter, `capacity` slots, each free or holding one
  particle's age and lifetime (`gpu::Slots`); no positions, velocities or batches (its batch has
  count 0). In an update, where a CPU emitter steps its particles and removes the dead, the slots
  advance: every held slot's age grows by `dt` and a slot whose age reaches its lifetime becomes
  free (the same test the pool's `remove_dead` makes). Then the emitter emits exactly as a CPU
  emitter does (bursts, rate, distance, a child's events; the same draws from its generator in
  the same order), its room the free slots; each particle born takes the lowest free slot. The
  `high` mark is the highest held slot plus one (0 with none). `EffectInstance::live` counts the
  held slots. So without a field that removes particles early (a kill region, a killing plane)
  the particles born, their order and the emitter's generator are bit for bit those of the same
  emitter on the CPU; with one, a slot stays held until its particle's lifetime ends, so such an
  emitter can hold fewer particles than its capacity says. An emitter switched off (SFX-102)
  frees every slot and asks for a reset (SFX-148).
- **Tests:** crates/simple_effects/tests/it/gpu.rs

### SFX-148 What the core hands the GPU each update

- **Source:** none (a port addition)
- **Oracle:** derived
- **Rule:** After an update `EffectInstance::gpu_frame(e)` is `None` for a CPU emitter, else:
  `reset` (every slot is to be emptied before the spawns: the first frame of a backend, after a
  restart, an adoption, or the emitter was switched off), `spawns` (each particle born in this
  update with its slot, as `emit` made it: position, velocity, age, lifetime, rotation, spin,
  seed, axis; in birth order), `slots` (the slots the step visits: the greater of `high` before
  and after the update), `count` (`high` after it), `live`, the step's numbers (SFX-150) and
  the tables (SFX-149). Spawns and `reset` are those of the last update only; before the first
  update with a backend there is no frame. An emitter that comes to a backend holding particles
  (`set_gpu(true)` on a running instance) is adopted in its next update: that update steps and
  emits it on the CPU once more, then particle `i` of the pool takes slot `i`, the pool is
  emptied, and the frame has `reset` and every particle as a spawn in its state after that update
  (a zero step hands them over as they are). `set_gpu(false)` drops the slots (those particles
  are gone). A spawn record is four `vec4`s (`gpu::SPAWN_VEC4S`):
  position and age; velocity and lifetime; rotation, spin, the seed's bits, the slot as a number
  (exact: a capacity is far below 2²⁴); axis and 0 (amended by SE21: the last float is
  `Spawn::replay`, `0` for every record but those of a prewarm the GPU plays, SFX-229).
- **Tests:** crates/simple_effects/tests/it/gpu.rs

### SFX-149 Tables: properties as the GPU reads them

- **Source:** none (a port addition)
- **Oracle:** derived
- **Rule:** A property the GPU evaluates per particle is a row of `gpu::TABLE_SAMPLES` (128)
  values and a kind: `0` constant (the property reads no per-particle input: its value with the
  update's inputs in every sample), `1` over `ParticleAgeNorm`, `2` over `Speed` (sample `k` is
  the property evaluated with that input at `k / 127` and the update's other inputs), `3` over a
  number the field gives (a falloff curve over the distance fraction). A row is its kind as a
  float, then its samples (`gpu::ROW_FLOATS` = 129). `gpu::lookup(samples, x)` is the value
  between the two samples around `clamp(x, 0, 1) · 127`, linearly (`x` NaN reads sample 0). The
  rows of an emitter, in order: size; colour (four rows: r, g, b, a); each custom channel (four
  rows each); then each field's rows in the fields' order (SFX-150). The tables are built at an
  instance's first update with a backend, when its definition changes and when an input a row
  reads (intensity, LOD, the parameters, the node's age) differs from the one they were built
  with; `GpuFrame::tables_version` grows by one each time. A table's value differs from the
  property's by at most the property's change within one sample step (`1/127`).
- **Tests:** crates/simple_effects/tests/it/gpu.rs

### SFX-150 The step's numbers

- **Source:** none (a port addition)
- **Oracle:** derived
- **Rule:** `gpu::Step` holds what one update's step needs besides the tables: `dt`, `time`
  (the instance's age after the update), `seed` (the instance's, folded to 32 bits as the fields
  take it), `slots`, `count`, `spawns`, `reset`, `perp`, the emitter's `stride` (vec4s per packed
  particle) and `custom` channels, `response_jitter`, `speed_range`, an axis facing's plane
  normal in the world, the field frame (`transform` and `inverse`: the update's for a `World`
  emitter, the identity for a `Local` one, SFX-144), the packing transform (the identity for a
  `World` emitter, the update's for a `Local` one), and the fields in order, each a kind
  (`1` gravity, `2` linear drag, `3` air, `4` radial, `5` vortex, `6` noise, `7` jitter,
  `8` plane, `9` kill), its numbers with centres, axes and planes already in the field frame's
  world (`transform_point3`, `transform_vector3`, `plane_world`), its bounds (kind `0`
  everywhere, `1` sphere, `2` box; tested on the particle through `inverse`), the noise's seed
  already hashed with the instance's, and the first of its table rows (air: rate; radial:
  strength, falloff; vortex: strength, pull, falloff; noise: strength; jitter: strength, rate).
  Amended by SE24: kind `10` an orbit field, its rows radius and speed (SFX-266).
- **Tests:** crates/simple_effects/tests/it/gpu.rs

### SFX-151 The adapter simulates GPU emitters in a compute pass

- **Source:** none (a port addition)
- **Oracle:** derived
- **Rule:** A rendering app whose device has compute shaders, with
  `SimpleEffectsPlugin::gpu_simulation` on (the default), gives every instance a backend
  (`EffectsGpu(true)`; a headless app, a device without compute or the option off: no backend,
  everything on the CPU). An effective emitter's draw keeps its mesh, material and looks; its
  particle buffer is never written by the CPU. Each frame, before any camera draws, a compute
  pass runs per such draw: first the step over `slots` slots (64 per workgroup): a slot is
  emptied on `reset`; a held slot (`age < lifetime`) with `dt > 0` takes the fields in order as
  `field::act` and `step_particles` do (the response of SFX-116, the move, planes and kill
  regions, a perp axis, the age; a removed particle's age its lifetime), the properties from
  the tables; then every visited slot is packed as SFX-014 packs a particle (through the packing
  transform; a slot not held: zeros, a quad of no area), and the buffer's header takes `count`
  and the plane. Then the spawns: each record is written to its slot and packed, not stepped.
  Until the compute pipeline is compiled and the draw's buffer exists a draw's frames wait and
  are run as one (a reset kept, the last step's numbers, their spawns together:
  `merge_spawns` ages each waiting record by a later frame's `dt` along its own velocity, drops
  it when its lifetime has ended or a later record takes its slot, so no slot is written twice).
  An instance put in place of a running one after the update (an editor's seek) is given the
  backend and a zero step at once, so its particles are handed over in the same frame. An effect
  built with another backend than `EffectsGpu` now says (the device turned out to have no
  compute shaders after it was placed) is built anew; without a backend no frame is made. The buffers of
  a draw that is gone are dropped. (Amended by SFX-286: an idle frame is not run.) `EmitterDraw::live` of a GPU emitter is its held slots. What
  the GPU holds after `n` frames equals a CPU instance of the same definition, seed and frames
  particle by particle within the tables' and `f32` rounding's tolerance.
- **Tests:** crates/bevy_simple_effects/tests/it/gpu_sim.rs, crates/bevy_simple_effects/tests/it/headless.rs

## Near-camera fade and live-sized draws (SE8)

SE8 (2026-11-17, asked for by the Freelancer port: flying through a station's smoke column cost
18 ms a frame at 1080p) cuts the fill rate of big particles close to the camera and the fixed
cost of an emitter's capacity.

### SFX-152 Particles fade out near the camera

- **Source:** none (a port addition)
- **Oracle:** derived
- **Rule:** An `Appearance` has `near_fade: NearFade { start, length }` (default `start` 0,
  `length` 0: off; left out of files and of a Rust snippet while both are 0). `near_fade(depth, size,
  fade)` is `clamp((depth − start·s) / (length·s), 0, 1)` with `s = |size|`, and 1 when
  `length ≤ 0`, when `length·s ≤ 0` or when any number is NaN. The adapter passes `start` and
  `length` in `ParticleParams::{near_start, near_length}`; its vertex shader takes `depth` = the
  particle centre's view depth (`−(view_from_world · centre).z`; a ribbon's: each end's own) and
  `size` = its drawn world size (SFX-143's for screen sizes), multiplies the particle's colour
  alpha by `near_fade`, and collapses a quad whose fade is 0 to a point (no fragments; a
  ribbon's ends only take the alpha). It holds
  for every facing, every look and every blend (the looks scale their output by the colour's
  alpha), CPU and GPU draws alike (SFX-151 draws with the same vertex shader). With `length` 0
  nothing changes. The parameters are `<emitter>.near_fade.start` (`0..4`) and
  `<emitter>.near_fade.length` (`0..4`), in particle sizes, explained in `doc`.
- **Tests:** crates/simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs

### SFX-153 Fragments that add nothing are discarded

- **Source:** none (a port addition)
- **Oracle:** derived
- **Rule:** The particle material's fragment shader and every built-in look's discard a fragment
  whose output adds nothing to the target: `fragment_adds(out, blend)` is false when the largest
  of what the blend takes from it is at most `DISCARD_BELOW` (`1/65536`): the colour's channels
  when added, the colour's channels and the alpha when premultiplied, the alpha when alpha
  blended. So a round puff's transparent corners and a faded particle cost no blending. A custom
  fragment shader can do the same with `particle_adds(out)`.
- **Tests:** crates/simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs

### SFX-154 A draw's mesh follows its live particles

- **Source:** none (a port addition)
- **Oracle:** derived
- **Rule:** Amends SFX-019: a draw's own buffer (SFX-351: a shared one has no room kept per
  draw) is still made at `capacity.next_power_of_two()`
  particles (uninitialized, zeroed by the device: a count of 0) and written in place with only
  its header and live particles, but its mesh has `drawn_quads(prev, want, capacity)` quads:
  with `cap = capacity.max(1).next_power_of_two()` and `want` the particles drawn this frame (a
  CPU draw: its batch's count; a GPU draw: its frame's highest slot, SFX-151), the result is
  `prev` when it is a power of two at most `cap`, `want ≤ prev` and `want > prev / 4`, else `max(want, MIN_QUADS).next_power_of_two()`
  (`MIN_QUADS` 64), never above `cap`; a new draw starts at `drawn_quads(0, 0, capacity)`. A GPU
  draw without a frame this update keeps its mesh. Quad meshes are shared by quad count. So an
  emitter with 30 live particles does the vertex work of 64 quads, not its capacity's, and what
  is drawn is unchanged (quads past the count were empty).
- **Tests:** crates/simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/gpu.rs

### SFX-155 Draws sort at their effect's place, in a fixed order

- **Source:** none (a port addition)
- **Oracle:** derived
- **Rule:** Amends SFX-019 and SFX-127. A draw's transparent sort point is its effect's place,
  whatever its quad count or entity id: `quad_mesh(quads)` has one more vertex, never indexed,
  at `(0, 0, −(quads − 1))`, so the mesh's bounds are centred on its origin, and after transform
  propagation each draw's `Transform` and `GlobalTransform` are the translation of its effect's
  `GlobalTransform` (the origin without one; the particles are in world space and the shaders
  ignore the draw's transform). An effect gets a sort slot when its draws are made: the count
  of effects made before it in the app modulo `EFFECT_SLOTS` (16); its draws' `depth_bias` is
  `slot · EFFECT_ORDER_STEP − index · EMITTER_ORDER_STEP` (`EFFECT_ORDER_STEP` 1e−2), so
  effects at one place draw in the order they were made (the later over the earlier), the
  emitters of one effect as SFX-127 orders them, and effects at different places by their
  distance (up to `0.15` of bias). So the same app run twice, with the same frames, draws the
  same images even when its entities get other ids and its meshes grow and shrink (SFX-154),
  once its renderer is ready (its shaders load in the background: the first frames of an app
  may draw nothing).
- **Tests:** crates/bevy_simple_effects/tests/it/gpu.rs, crates/bevy_simple_effects/tests/it/headless.rs

### SFX-156 A velocity quad can lie along the world velocity

- **Source:** src/alchemy/alchemy_appearances.cpp:1977 FxRectAppearance::FillGeometry
- **Oracle:** derived
- **Rule:** An `Appearance` has `velocity_axis: VelocityAxis { world, anchor, end_on_fade }`
  (default `world: false`, `anchor: Centre`, `end_on_fade: None`: the velocity facing as
  before; left out of files and Rust snippets while default; read only with
  `Facing::Velocity`). `velocity_quad(pos, vel, size, stretch, camera, axis)` is what the
  vertex shader draws, corner `(x, y) ∈ [−0.5, 0.5]²` at `centre + side·x + along·y`: the
  length `size·(1 + stretch·|vel|)`, the width `size`. With `world` false (as before): `t =
  normalize(camera − pos)`, `v = vel − t (vel·t)`; above `1e−5` long, `along = v̂ · length`,
  `side = normalize(v̂ × t)·size`, else the camera-facing square. With `world` true: `v̂ =
  vel / |vel|` (`+Y` when not longer than `VELOCITY_TINY` = `1e−6`), `along = v̂ · length`,
  `side = normalize(v̂ × (camera − pos))·size`, and nothing drawn when that cross product is
  not longer than `VELOCITY_TINY` (the camera on the velocity's line): seen at an angle `θ` to
  the velocity its drawn length is `length · sin θ`. CPU and GPU draws alike (one vertex
  shader). Parameter `<emitter>.velocity_axis.world` (toggle; listed for every facing, read only
  by the velocity facing).
- **Tests:** crates/simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/gpu.rs

### SFX-157 A velocity quad's anchor

- **Source:** src/alchemy/alchemy_appearances.cpp:1977 FxRectAppearance::FillGeometry
- **Oracle:** derived
- **Rule:** `VelocityAxis::anchor`: `Centre` (the default) centres the quad on its particle;
  `Tail` puts the particle at its back end, `centre = pos + along / 2` (from the particle
  forward along its velocity), for both axes; the camera-facing square stays centred.
  Parameter `<emitter>.velocity_axis.anchor` (choice `centre`, `tail`, `head`: SFX-357).
- **Tests:** crates/simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/gpu.rs

### SFX-158 A velocity quad's end-on fade

- **Source:** src/alchemy/alchemy_appearances.cpp:1977 FxRectAppearance::FillGeometry
- **Oracle:** derived
- **Rule:** `VelocityAxis::end_on_fade: Option<EndOnFade { cull, fade, scale }>`: with one, `c =
  |v̂ · d̂|`, `v̂` as in SFX-156 and `d̂ = normalize(pos − camera)` (`+Y` when not longer than
  `VELOCITY_TINY`); `c > cull` draws nothing, `c > fade` multiplies the particle's alpha by
  `((cull − c)·scale)²`; for both axes and the square. `EndOnFade::default()` is
  `from_degrees(10, 30)`: `cull = cos 10°`, `fade = cos 30°`, `scale = 1 / (cull − fade)`
  (continuous at `fade`). Parameters `<emitter>.velocity_axis.end_on_fade` (toggle; on: the
  default window), `.end_on_fade.cull`, `.fade` (`0..1`), `.scale` (`0..50`). RON:
  `velocity_axis: (world: true, anchor: Tail, end_on_fade: Some((cull: 0.98480773, fade:
  0.8660254, scale: 8.418759)))`, any field left out its default.
- **Tests:** crates/simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/gpu.rs

## A curve of curves loops its outer value (SE2r)

SE2r (user request 2026-11-20, for the `meteor` effect: "add curve so the colors and size
iterates a bit") lets a curve of curves repeat its outer value, so an outer input that keeps
growing (`NodeAge`) cycles between inner curves: a property can vary over its particle's age
and, slowly and periodically, over the effect's time at once. Alchemy's nested ramps have no
such loop; this is the library's own addition on top of SFX-005 and SFX-054.

### SFX-159 A curve of curves' outer loops

- **Source:** src/alchemy/alchemy_ramp.cpp:1216 FRampColorRamp::EvalRgb
- **Oracle:** derived
- **Rule:** `Curve2` has outer loop modes `outer_before` and `outer_after` (`Loop::Clamp` by
  default; `with_outer_loops(before, after)`, `outer_loops()`, `set_outer_loop(side, mode)`).
  Before reading, the outer value `x` is mapped into the outer keys `[k0, kl]`: on the side
  where it lies outside them, `Repeat` and `PingPong` map it exactly as SFX-052 maps a curve's
  input (the same remainder, period and mirroring, `span = kl − k0`; only with `span > 0`),
  every other mode leaves it as it is (so it reads the end curve, SFX-005); a NaN `x` stays NaN
  (the first inner curve). `eval`, `weights` and `nearest` read at the mapped value, so with
  `Repeat` the value is periodic in `span`, `f(x + span, inner) = f(x, inner)` outside the keys,
  and with `PingPong` mirrored about each end key with period `2·span`. `RepeatOffset` and
  `Extrapolate` (whose shifts and slopes have no meaning between curves) are refused by
  `param::validate` at `<path>.outer_before`/`.outer_after`. Parameters `<path>.outer_before`
  and `<path>.outer_after` (choices `clamp`, `repeat`, `ping_pong`, `OUTER_LOOPS`), each
  explained in `doc`. Files: a curve of curves with a `Linear` blend and both outer loops
  `Clamp` is written as its list of `(outer, curve)` as before; otherwise the map `{curves,
  blend, outer_before, outer_after}`, the outer loops written only when not `Clamp` (so a map
  written before SE2r is written the same) and read as `Clamp` when left out; `from_ron(to_ron(def))
  == def`. `codegen::to_rust` writes `.with_outer_loops(Loop::…, Loop::…)` when either is not
  `Clamp`. The GPU path's tables read through `Prop::eval` and loop the same. An infinite
  outer value maps (as SFX-052's remainder does) to NaN with a repeating mode and so reads the
  first inner curve; `NodeAge` never is one.
- **Tests:** crates/simple_effects/tests/it/curve2_loops.rs (proptest)

### SFX-160 The editor's outer loop selectors and `ctl curve … get`

- **Source:** src/alchemy/alchemy_ramp.cpp:1216 FRampColorRamp::EvalRgb
- **Oracle:** derived
- **Rule:** The curve editor of a curve of curves shows `outer before` and `outer after`
  selectors (the `OUTER_LOOPS`) next to its `blend` selector, each change a
  `SetParam` of `<path>.outer_before`/`.outer_after` (one undo step; `ctl set
  PATH.outer_after=repeat` the same action). `ctl curve PATH get` of a curve of curves lists
  `outer_before` and `outer_after` with its `blend`.
- **Tests:** crates/simple_effects_editor/tests/it/curve_modes.rs

## The editor's toolbar, its dock with tabs, a hovered emitter (SE2s)

SE2s (user requests 2026-11-21: "the emitter management is really hard to configure … keep the
base settings at the top as a tool bar … emitters config wanders to the bottom … an indicator
when hovering emitters where it is", then "the pane on the left should fully go away … the
bottom part should get tabs and have the right sidepanel also be in the bottom") replaces the
floating Effect and View windows with a toolbar and a dock with tabs under the 3D view, and
shows where an emitter is when its row is hovered. The Particles and Curves windows stay
floating windows.

### SFX-161 A toolbar and a dock with tabs

- **Source:** src/alchemy/alchemy_effectlibrary.cpp:247 FFxEffectLibrary::LoadAle
- **Oracle:** derived
- **Rule:** With the windows shown (`ui`), the editor draws two panels, each part an AccessKit
  node of role `Window` named by its title (so a screen reader, and the tests, find every
  widget by panel), and the 3D view in what is left (its camera's viewport, in a window whose
  panels draw on their own egui camera):
  - **Toolbar** (top): the effect picker (with `edited`), `save`, `reload`, `undo`, `redo`,
    `revert`; `restart`, `time ×N`, `pause`/`resume`, `step`, `motion: …`, the `seek` slider;
    `Simple`/`Advanced`; the scene `wire`/`PBR`; the fps cap `30`/`60`/`120`/`uncapped`; the
    measured FPS with the frame time beside it, both shown values taken at most every
    `STATS_EVERY` = 0.5 s (held in between, so they can be read); the live particles over their
    capacity and the draws.
  - **The dock** (bottom, resizable by its top edge, `DOCK_HEIGHT` = 300 px by default) with the
    tabs `Emitters`, `Effect` and `View` (`EditorState::dock_tab`, `SetDockTab`, view state;
    `ctl view dock_tab=emitters|effect|view`), the shown tab's contents named by the tab:
    - **Emitters**: on the left one row per emitter, in order: its on/off checkbox (labelled by
      its name, SFX-102), `solo`, its live particles over its capacity, `edit` (selects it,
      `SelectEmitter`); then `up`, `down`, `duplicate`, `remove` for the selected emitter
      (SFX-103) and the new emitter row. On the right the selected emitter (the first when none
      is): its name and description (SFX-103, SFX-104), then in Simple its colour, brightness
      and size (SFX-071), in Advanced its parameter groups (SFX-023) side by side in columns of
      at least `COLUMN_WIDTH` = 320 px, each group a collapsing header as before, scrolled.
    - **Effect**: on the left the effect files, `save as`, new effect, `seed +`, `export`,
      `load`, `curves`, the message and the effect's texts; on the right `intensity`, `lod`,
      the `params`, then in Simple the effect's named controls and the effect-wide modifiers
      (SFX-071), in Advanced the effect's texts, the control editor (SFX-105) and its own
      parameter groups (not an emitter's).
    - **View**: every other view setting of SFX-030 and SFX-036 (frame details, lights,
      gizmos, particles, probe, bloom, tonemapping, exposure, background, anti-aliasing,
      copies, keys).
  Every widget sends the action it sent in the window it came from; the panels change where
  widgets are, not what they do. The pointer anywhere outside the 3D view's area is the
  windows' (`EguiFocus::pointer`, `ui::over_panels`): the wheel over a panel does not zoom the
  view. The viewport is `ui::viewport_for(free, scale, window, own camera)`: the free area in
  physical pixels (rounded, clamped to the window), none without panels or their own camera; it
  is set in egui's pass, ordered before the cameras' update (`CameraUpdateSystems`), so no frame
  draws with another frame's aspect.
- **Tests:** crates/simple_effects_editor/tests/it/ui_wiring.rs, crates/simple_effects_editor/tests/it/ui_authoring.rs, crates/simple_effects_editor/tests/it/model.rs

### SFX-162 A hovered emitter is shown where it is

- **Source:** src/alchemy/alchemy_emitters.cpp:636 FxConeEmitter::Pad5
- **Oracle:** derived
- **Rule:** Hovering an emitter's row in the Emitters dock sends `HoverEmitter(Some(i))` and
  leaving the rows `HoverEmitter(None)`: view state (`EditorState::hovered`), no undo step, not
  an edit; an index the effect does not have reads as none, and an action that changes the
  emitters (their names or order: a removal, a move, an add, another effect, an undo) drops the
  hover. While an emitter is hovered and its rows are shown (`ui` on, the dock on its Emitters
  tab, `model::shown_hover`; not in a viewport screenshot, SFX-109) the shell draws, for copy 0, `gizmos::highlight(def, transform, i,
  bounds)` (pure) in magenta: emitter `i`'s lines of `gizmos::plan` (its shape and axis, not its
  fields), a cross of three lines `HIGHLIGHT_CROSS` long through its origin (so a point emitter
  shows too) and, when its batch has bounds (SFX-014: its live particles' positions grown by their
  half size), that box's 12 edges; and its name as a label at the emitter's origin
  (`transform · offset`) projected into the view, unless that is behind the camera. Nothing
  else changes: the effect, its particles and the other emitters draw as before.
- **Tests:** crates/simple_effects_editor/tests/it/gizmos.rs, crates/simple_effects_editor/tests/it/model.rs, crates/simple_effects_editor/tests/it/ui_wiring.rs

## The level of detail as a curve and a live limit over time (FX2a)

FX2a (user request 2026-11-21: "go until SE3", the Freelancer port's FX2 gaps first) closes
gaps 5 and 3 of the FX2 retail mapping (docs/STATUS.md): alchemy multiplies an emitter's count
by its LOD curve at the LOD input, and caps what it emits by a maximum that is a ramp over the
node's age. Both are opt-in; without them an emitter does what it did.

### SFX-163 An emitter's LOD factor can be a property

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** transcription
- **Rule:** `EmitterDef::lod_scale: Option<Prop<f32>>` (none by default, left out of files).
  With none, an emitter's counts are scaled by `lod = clamp(Inputs::lod, 0, 1)` as before
  (SFX-007, SFX-008, SFX-090, SFX-141). With one, by `max(0, p)` (`0` for a non-finite value)
  of the property evaluated with the update's inputs (its `Lod` input the instance's LOD as
  given, unclamped; usually a curve over `Lod`, alchemy's `Emitter_LODCurve`): the rate's and
  the distance's owed particles `rate·factor·dt + owed` (the fraction carried), each burst's
  `floor(count·factor)` and each child event's `floor(count·factor)`. With the rate's product
  whole per update, an emitter emits per update what alchemy's `UpdateEmitter` does for the same
  frequency, LOD curve value and frame time (`floor(curve·count + fraction)`, the fraction
  carried). Parameters `<e>.lod_scale` (toggle; on: a linear curve over `lod` from `(0, 0)` to
  `(1, 1)`, the same as none for a LOD in `0..1`) and, when on, `<e>.lod_scale.value` as any
  property (SFX-023, in the curve editor too), explained in `doc`; RON `lod_scale: Some(Curve(…))`, Rust
  `.lod_scale(…)`.
- **Tests:** crates/simple_effects/tests/it/alchemy.rs, crates/simple_effects/tests/it/fx2.rs

### SFX-164 An emitter's live particles can be capped by a property

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** transcription
- **Rule:** `EmitterDef::max_live: Option<Prop<f32>>` (none by default, left out of files): with
  one, an update emits at most `room = trunc(m − live)` particles (none when it is not
  positive, NaN or `-inf`; no cap for `+inf`) besides its capacity's room (SFX-009), `m` the property evaluated
  with the update's inputs (its `NodeAge` the age after the update, alchemy's
  `Emitter_MaxParticles` ramp), `live` the emitter's live particles before it emits (after the
  dead are removed): its bursts' particles first, then the continuous ones, the rest dropped
  (the owed fraction kept). So the emitter never holds more than `max(m, live before)` and,
  for the same counts, emits what `UpdateEmitter` emits (`N = trunc(MaxParticles − Live)` when
  that is below `N`). Alchemy's live count is the appearance's (every emitter feeding it); ours
  the emitter's own (a shared pool stays a gap). Parameters `<e>.max_live` (toggle; on: the
  constant capacity) and `<e>.max_live.value` as any property, explained in `doc`; RON `max_live: Some(…)`, Rust
  `.max_live(…)`.
- **Tests:** crates/simple_effects/tests/it/alchemy.rs, crates/simple_effects/tests/it/fx2.rs, crates/simple_effects/tests/it/gpu.rs

## Shape and field numbers over time (FX2b)

FX2b closes gap 13 of the FX2 retail mapping: every number of an alchemy emitter's shape and of
its fields is a ramp over the node's age; ours were constants. Rather than making each of them a
property (which would change every definition written so far), an emitter gets a list of
animations, each driving one of its shape's or fields' numbers by a property.

### SFX-165 An emitter's animations drive its shape's and fields' numbers

- **Source:** src/alchemy/alchemy_emitters.cpp:636 FxConeEmitter::Pad5
- **Oracle:** derived
- **Rule:** `EmitterDef::animate: Vec<Animate { path, value: Prop<f32> }>` (empty by default,
  left out of files). `path` names a number of the emitter's shape or fields as its parameter
  does without the emitter's name (`shape.radius`, `shape.half_extents.y`,
  `fields[1].frequency`): `animate::animatable(def, path)` is true for a `Float` or `Int`
  parameter of the emitter whose path starts with `shape.` or `fields[`, not a key or inner
  curve's (`.keys[`, `.curves[`), not a choice; `param::validate` refuses any other at
  `<e>.animate[i].path`. Each update (`animate::apply(def, ctx)`, pure) evaluates every
  animation's value with the update's inputs (`NodeAge` the age after the update; the particle
  inputs read `0`) and sets it into a copy of the emitter (as `param::set` would, a value it
  refuses leaving the number as it was), in list order (a later one on the same path wins); the
  update emits from that copy's shape and moves its particles by that copy's fields, on the CPU
  and in the GPU step (SFX-150; its tables built anew each update while an animation drives a
  field's number), and child emitters do the same; the copy is made once per update. The effect's
  light layers that follow an emitter's shape (SFX-041) read the definition, not the copy.
  Without animations (and without SFX-168's turn) the emitter is used as it is (no copy). The definition itself never
  changes, but `param::set` drops an emitter's animations whose number an edit took away (a
  field removed, a shape or field of another kind), so a definition stays valid. Parameters `<e>.animate`
  (the list's length; a new one drives the emitter's first animatable number, its value that
  number's, constant: since FX2c the offset's `x`, SFX-167) and `<e>.animate[i].value` as any property
  (input `node_age` by default, in the curve editor too), explained in `doc`; RON `animate: [(path:
  "shape.radius", value: Curve(…))]`, Rust `.animate("shape.radius", …)`.
- **Tests:** crates/simple_effects/tests/it/fx2.rs

### SFX-166 An animation's path in the editor and over `ctl`

- **Source:** src/alchemy/alchemy_emitters.cpp:636 FxConeEmitter::Pad5
- **Oracle:** derived
- **Rule:** `SetText { path: "<e>.animate[i].path", text }` sets animation `i`'s path (an
  undoable edit, refused with nothing changed when the path is not animatable, SFX-165); the
  dock's Emitters tab shows in Advanced, for each animation of the selected emitter, its path
  as a text field labelled `animate i`, under the emitter's on/off and above its parameter
  groups; `ctl text E.animate[I].path
  PATH` sends the same action.
- **Tests:** crates/simple_effects_editor/tests/it/authoring.rs, crates/simple_effects_editor/tests/it/ui_authoring.rs

## An emitter's orientation and its fields' frame (FX2c)

FX2c closes gaps 6 and 7 of the FX2 retail mapping: alchemy's emitters are nodes with a
rotation (their shapes' axis the node's `+Y`, ours `-Z` after the conversion), and its gravity
and air point along their field node's axes in the appearance's space, turning with it; ours had
an offset only and world-space field vectors. Animated transforms are FX2b's animations on the
new numbers; a field node's own static rotation or offset is folded into its vector or centre
by the conversion.

### SFX-167 An emitter's orientation turns its shape

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** derived
- **Rule:** `EmitterDef::orientation: Vec3` (degrees, `Vec3::ZERO` by default and then left out
  of files) is the rotation `Quat::from_euler(EulerRot::XYZ, x°, y°, z°)` of the emitter's
  shape (about x, then y, then z, each about the already-turned axes: `Rx·Ry·Rz`): each
  sampled position and direction is turned by it about the emitter's origin before
  the offset and the instance's transform apply (SFX-003), so a cone emits around the turned
  `-Z`; zero leaves every sample bit for bit as before. The editor's shape gizmos turn with it
  (SFX-097). Parameters `<e>.orientation.x/.y/.z` (degrees, `-180..180`) in the `offset`
  group, explained in `doc`; `offset.x/y/z` and `orientation.x/y/z` are animatable too
  (SFX-165), so an animated node is an animation of them. RON `orientation: Vec3(0.0, 90.0,
  0.0)`, Rust `.orientation(Vec3::new(…))`. An emitter-shaped light layer (SFX-041) keeps the
  unturned shape.
- **Tests:** crates/simple_effects/tests/it/fx2.rs, crates/simple_effects_editor/tests/it/gizmos.rs

### SFX-168 An emitter's fields can point in the effect's frame

- **Source:** src/alchemy/alchemy_fields.cpp:359 FxGravityField::ApplyFieldToVel, src/alchemy/alchemy_fields.cpp:463 FxAirField::ApplyFieldToVel
- **Oracle:** derived
- **Rule:** `EmitterDef::field_space: FieldSpace` is `World` (the default, left out of files:
  gravity's and the air's vectors are world-space, as before) or `Effect`: each update the
  emitter's gravity vector and air wind are turned by the instance's rotation (its transform's
  rotation, scale left out: a mirroring scale mirrors spawn positions, not these vectors) before
  they act, on the CPU and in the GPU step alike, so a turning
  effect turns its gravity and wind with it, as alchemy's field nodes in the appearance's space
  do. A `Space::Local` emitter's fields already act in the instance's frame (SFX-144); there
  `field_space` changes nothing. Parameter `<e>.field_space` (`world`, `effect`), explained in
  `doc`; RON `field_space: Effect`, Rust `.field_space(FieldSpace::Effect)`. The editor's gravity
  and wind gizmos (SFX-097) turn with it. Animations (SFX-165) are set first, then the vectors
  are turned: an animated gravity is in the effect's frame.
- **Tests:** crates/simple_effects/tests/it/fx2.rs

## Alchemy's emission arithmetic (FX2d)

FX2d closes gaps 1, 2 and 4 of the FX2 retail mapping as one opt-in emission mode: alchemy
counts an emitter's particles from the time since it last emitted (the frequency's fraction
dropped), adds its burst keys to that count before the LOD curve, spreads the particles over the
whole time since the last emit and the path back to where it was, and gives them the emitter's
mean velocity since then. The default mode keeps this library's (SFX-006..SFX-008, SFX-090).

### SFX-169 Alchemy emission counts from the last emit

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter
- **Oracle:** transcription
- **Rule:** `EmitterDef::emission: Emission` is `Carry` (the default, left out of files: SFX-007,
  SFX-008) or `Alchemy`. An `Alchemy` emitter keeps `last_emit` (the instance's age when it last
  emitted, `0` at the start). Each update, while the effect emits (SFX-007), with `age` the age
  after it and `elapsed = age − last_emit` (double precision): `count = trunc(elapsed·rate)` (the
  rate property, negative as `0`); plus, for every firing of every burst (its time and repeats,
  SFX-008, without its jitters, SFX-115) with `last_emit ≤ t ≤ age`, the burst's count times the
  density (SFX-064) (so a key fires again on a later update while nothing is emitted, and a
  firing exactly at the last emit's time counts again on the next update, as alchemy's); then `ext = factor·count + owed` (`factor` SFX-163, `owed` the carried
  fraction, the rate's alone: SFX-007's `owed` is not used), `n = trunc(ext)`, `owed = ext − n`;
  `n = 0`: nothing emitted, and with a zero rate (not a negative one) `last_emit = age`; else
  (a negative `n` too, as alchemy) `n` capped by the room (SFX-009, SFX-164), the particles
  emitted (SFX-170) and `last_emit = age`, even when the room left none. Bursts emit nothing of
  their own (their counts are keys; firings past the effect's duration are not counted); an
  update is a flash (SFX-101) when a key's particles were emitted. Switched off, an emitter's
  `last_emit` follows the age (switched on again it counts from then, SFX-102), and a definition
  that changes an emitter's mode (SFX-026) starts its count at the instance's age. Emission by distance (SFX-090) and child events (SFX-141)
  are unchanged. With the same frequency, keys, LOD value and frame times an emitter emits per
  update what `UpdateEmitter` does. Parameter `<e>.emission` (`carry`, `alchemy`), explained in
  `doc`; RON `emission: Alchemy`, Rust `.emission(Emission::Alchemy)`.
- **Tests:** crates/simple_effects/tests/it/alchemy.rs, crates/simple_effects/tests/it/fx2.rs

### SFX-170 Alchemy emission spreads over the time and path since the last emit

- **Source:** src/alchemy/alchemy_emitters.cpp:336 FFxEmitterBase::UpdateEmitter, src/alchemy/alchemy_emitters.cpp:517 FFxEmitterBase::SubmitParticle
- **Oracle:** transcription
- **Rule:** An `Alchemy` emitter's `n` particles of an update (SFX-169), `k = 0..n` in that order,
  are `elapsed·(1 − (k + 1)/n)` seconds old (the oldest first) and start, besides their shape's
  place (SFX-003, at the instance's current rotation and scale), offset from the emitter's
  current origin by `(last − now)·(1 − (k + 1)/n)`, `last` the emitter's world origin when it
  last emitted (set to its current one on its first update, emitting or not), `now` its current
  one: along the path back to the last emit. Their velocity is the shape's plus
  `inherit_velocity·(now − last)/elapsed` (none for `elapsed ≤ 0`): the mean velocity since the
  last emit, across updates that emitted nothing; each is moved ahead by its age along its
  shape's velocity alone, not the inherited part. `last` becomes `now` when it emits. A
  `Space::Local` emitter (SFX-144) is not offset along the path (as alchemy's emitter sharing its
  appearance's parent) and inherits its own motion in the instance's frame (its offset's,
  e.g. animated).
- **Tests:** crates/simple_effects/tests/it/alchemy.rs

## The dust field and alchemy's spawn-time kill (FX2e)

FX2e closes gaps 10 and 14 of the FX2 retail mapping, and records gap 12 as covered: a field
node's life span is an animation (FX2b) that steps its strength or vector to zero when it ends,
and alchemy's field-by-field order over the pool gives the same particles as ours but for the
shared generator (gap 8).

### SFX-171 The dust field kills outside its radius and sets the age inside

- **Source:** src/alchemy/alchemy_fields.cpp:981 FLDustField::ApplyFieldToVel
- **Oracle:** transcription
- **Rule:** `Field::Dust { center, radius }` (centre in the instance's local space, as a radial
  field's): each update before the particles move (alchemy applies its fields to the pool before
  it integrates), a particle at local `l = p − center` (through the instance's inverse
  transform, a translation back when that is singular) with `|l|² > radius²` dies (a NaN place
  too, which retail's unordered compare would keep); one inside gets the age `10·h·f`,
  `h = 1 − (R − l.z)/(2R)` (its height through the sphere along local `z`, `R` the radius) and
  `f` its fade, `1` for `l.z ≥ 0` or `|l|² ≤ 0.8R²`, else `1 − (|l|² − 0.8R²)/(R² − 0.8R²)`; so
  an appearance's curves over the particle's age read its place. The step then adds `dt`: the
  update ends at `10·h·f + dt` (alchemy's `NewAge + Dt`), and a particle whose age reaches its
  lifetime dies (alchemy: once past it). Several dust fields act in their order and the last
  decides (a later one inside revives what an earlier one killed, as alchemy's field-by-field
  pass overwrites the age). A dust kill is a death (children's `Death` triggers fire, SFX-141). A
  dust field keeps its emitter on the CPU (`gpu::unsupported`). It pushes no velocity.
  Parameters `<e>.fields[i].kind = dust` with `.center.*` and `.radius`, explained in `doc`; the
  editor draws its sphere (SFX-097). RON `Dust(center: Vec3(…), radius: …)`, Rust
  `Field::Dust { … }`.
- **Tests:** crates/simple_effects/tests/it/alchemy.rs, crates/simple_effects/tests/it/fx2.rs, crates/simple_effects_editor/tests/it/gizmos.rs

### SFX-172 Alchemy emission does not spawn what would die at once

- **Source:** src/alchemy/alchemy_common.cpp:666 EmitOneParticle, src/alchemy/alchemy_genericfx.cpp:1437 FGenericFxObjectBase::Pad46
- **Oracle:** derived
- **Rule:** An `Alchemy` emitter (SFX-169) does not spawn a particle whose lifetime is below
  `MIN_ALCHEMY_LIFE` = 0.01 s (compared in f64, as alchemy), nor one whose start place (SFX-170)
  the dust fields kill or give an age past its lifetime (SFX-171; a spawned one keeps its own
  age), or a kill region removes (SFX-094), as alchemy's `Pad46` refusing a spawn its fields
  would age past its duration: its random draws
  are taken all the same (the next particle's are unchanged), it is not counted against the
  room, and nothing is drawn for it. A `Carry` emitter spawns them (a kill removes the particle
  at the next update, SFX-094).
- **Tests:** crates/simple_effects/tests/it/fx2.rs

## Culling bounds (SE10)

SE10 lets the renderer skip the draws out of view: each emitter's batch carries the box its quads
can reach, from its live particles on the CPU and conservatively from its slots on the GPU, and
the adapter gives each draw that box as its `Aabb` instead of `NoFrustumCulling`.

### SFX-173 How far a particle's quad reaches from its centre

- **Source:** crates/bevy_simple_effects/src/particle.wesl (the vertex stage)
- **Oracle:** derived
- **Rule:** `quad_reach(facing, size, speed)` (pure) bounds the distance from a particle's
  centre to any corner of its quad, as the vertex stage places them, with `s = |size|`: a
  camera, axis or perp facing `s·√2/2` (a square of side `s`, turned by its rotation); a
  velocity facing `|s·(1 + stretch·speed)| + s/2` (its length along the velocity, anchored at
  one end or centred, and half its width); a ribbon `s/2` (each end of a segment lies on a
  particle, half the width to the side). Sizes in pixels (`Appearance::screen_size`, SFX-143)
  have no reach in the world: such an emitter is unbounded (SFX-174, SFX-175).
- **Tests:** crates/simple_effects/tests/it/culling.rs

### SFX-174 A CPU emitter's bounds are its particles' quads

- **Oracle:** property
- **Rule:** After each update a CPU emitter's `RenderBatch::bounds` is the box of every live
  particle's packed position grown by its `quad_reach` (SFX-173) for its packed size and speed
  on each axis; `None` with no particles. `RenderBatch::unbounded` is set (no box can be
  given; draw it everywhere) for sizes in pixels or a non-finite box. Property: every corner of
  every quad the vertex stage would place lies inside.
- **Tests:** crates/simple_effects/tests/it/culling.rs, crates/simple_effects/tests/it/instance.rs, crates/simple_effects/tests/it/space.rs

### SFX-175 A GPU emitter's bounds hold every particle the GPU can have moved

- **Oracle:** property
- **Rule:** The core keeps each held slot's spawn place `o`, spawn speed `s0` and age at spawn
  `a0` (SFX-147). After each update a GPU emitter's batch has `bounds` the box of, for each held
  slot of age `a`, its travel box `o ± (S·t + G·t²)` (a `Local` emitter's taken through the
  instance's transform, its eight corners) grown by `quad_reach(size_max, m·(S + G·t))` in
  world units, with `t = a − a0` (the time it was stepped), `S = max(s0, |wind|)` over its air
  fields, `G` the sum of its gravity fields' lengths times `1 + response_jitter` (clamped to
  `[0, 1]`: a particle's response scales its pushes by up to that, SFX-116), `size_max` the
  largest `|sample|` of its size table (SFX-149; sizes are not scaled by the transform) and `m`
  the transform's largest axis scale for a `Local` emitter (its speeds are), else 1. A new
  definition (SFX-026) that keeps the slots but changes the emitter's fields, response jitter
  or animations marks every held slot stale: the emitter is unbounded until they are free (the
  particles keep the speed the old fields gave them). The emitter is
  `unbounded` with sizes in pixels, a radial, vortex, noise, jitter, plane or custom field (they
  can push or place a particle beyond a speed limit), a linear drag below 0, an animation of a
  field's number (FX2b), or a non-finite box. Gravity adds at most `G·dt` a step and the step
  moves by the new velocity, so a particle is at most `S·t + G·t·(t + dt)/2 ≤ S·t + G·t²` from
  `o`; drag at or above 0 and air (a blend in `[0, 1]` towards the wind) never raise the speed
  above `S + G·t`; kill and dust fields only remove. Property: the CPU twin's particles (the
  same definition on the CPU, SFX-146) lie inside the box.
- **Tests:** crates/simple_effects/tests/it/culling.rs

### SFX-176 Draws are culled by their bounds

- **Source:** bevy_camera 0.20.1 `visibility::calculate_bounds`, `NoAutoAabb`
- **Oracle:** property
- **Rule:** A draw entity carries `NoAutoAabb` (Bevy never fits its `Aabb` to the quad mesh).
  Each frame, in `SimpleEffectsSystems::Upload` (ordered before
  `VisibilitySystems::CheckVisibility`), a draw whose batch has bounds gets them as its `Aabb`
  relative to its place (SFX-155) and no `NoFrustumCulling`; one with no particles an empty
  `Aabb` at its place (and it sleeps, SFX-283: hidden, so it is never drawn; an effect whose
  draws all sleep is skipped, its boxes kept); an `unbounded` one `NoFrustumCulling` (which a new draw starts with).
  Bevy's frustum culling then skips the draws out of every view. The boxes hold the quads the
  library's vertex stage places; a custom material extension whose vertex shader moves them
  further must keep `NoFrustumCulling` on its draws itself.
- **Tests:** crates/bevy_simple_effects/tests/it/culling.rs, crates/bevy_simple_effects/tests/it/gpu.rs

## The low-resolution particle pass (SE11)

SE11 draws chosen alpha-blended emitters (large smoke and dust, bound by the fill rate) into a
target half or a quarter the camera's size, tested against the scene's depth taken down to that
size, then composites them over the frame with an upsample that keeps the scene's edges
(NVIDIA's *High-Speed, Off-Screen Particles*, GPU Gems 3 ch. 23).

### SFX-177 An emitter's resolution

- **Oracle:** derived
- **Rule:** `Appearance::resolution: Resolution { Full, Half, Quarter }` (default `Full`, left
  out of files) is the size an emitter's draw is rendered at: `divisor()` 1, 2, 4, for any blend
  (an additive draw writes no alpha and adds through the composite; meant for large soft smoke
  and dust, sharp sparks stay full). Parameter `<e>.resolution` (a choice `full`, `half`,
  `quarter`, with its `doc`), RON `resolution: Half`, Rust `Resolution::Half`. Amended by
  SFX-243 (SE18): an emitter of the look `distortion` is drawn at full size whatever this says.
- **Tests:** crates/simple_effects/tests/it/low_res.rs

### SFX-178 The scene's depth taken down and the upsample's weights

- **Oracle:** derived
- **Rule:** `low_res_depth(block)` (pure) is the depth of a low-resolution texel from the
  `d × d` full-resolution depths it covers: their smallest (reverse Z: the farthest), so a
  particle in front of any part of the block is kept and the upsample decides at the edges.
  `upsample_weights(full, low, frac, threshold)` (pure) weighs the four low-resolution texels
  around a full-resolution pixel (`low` their depths in the order (0,0), (1,0), (0,1), (1,1),
  `frac` the pixel's place between them): bilinear weights when every `|low_i − full|` is at
  most `threshold·max(full, 1e-6)`; else all weight on the texel whose depth is nearest `full`
  (the first on a tie). The weights sum to 1. The composite shader computes the same.
- **Tests:** crates/simple_effects/tests/it/low_res.rs

### SFX-179 Low-resolution draws are drawn apart and composited

- **Source:** bevy_core_pipeline 0.20.1 `main_transparent_pass_3d`
- **Oracle:** screenshot
- **Rule:** A draw whose emitter's `resolution` divisor is 2 or 4, seen by a 3D camera with a
  `DepthPrepass` and `Msaa::Off`, leaves that camera's transparent phase after Bevy batches it
  and is drawn, in its sorted order, into the camera's target of that divisor (the camera's size
  divided and rounded up, the main texture's format, cleared to transparent) with a depth
  attachment holding `low_res_depth` of the prepass's depth; then each such target is composited
  over the camera's main texture before post-processing, `colour·1 + frame·(1 − alpha)` (the
  target holds premultiplied colour), upsampled by `upsample_weights` with threshold
  `LOW_RES_EDGE` = 0.1. Seen by any other camera the draw is drawn at full size in the
  transparent phase as before, and so is an item batched with others (none is today: each draw
  has its own material) or any item while the pass's pipelines are not ready yet. The target
  covers the camera's viewport (its texel `k` the viewport's pixels `[d·k, d·k + d)`), and the
  composite writes only the viewport. Limits: low-resolution draws come after every full-size
  transparent draw of the camera, and quarter-size ones after half-size ones (each layer over
  the last, whatever their depths); a foreground object thinner than a low-resolution texel can
  let particles behind it show through (the downsample keeps the farthest depth); occlusion is by
  the depth prepass, so an opaque material left out of the prepass does not hide them. Particle
  shaders read the scene at a fragment's full-size pixel (`particle_frag`, from its world
  position), not `@builtin(position)`, for soft and lit particles and the `six_way` look; a
  custom fragment shader must do the same. (Amended by SFX-284: a draw carries
  `DrawResolution` only with a divisor above 1, extracted only while a view sees it.) Property (GPU test): a smoke emitter at half size draws an image close to
  its full-size one away from edges, is hidden by an opaque wall in front of it, and costs fewer
  fragments (measured with `gpu_smoke --resolution`), for each blend (an additive draw drawn twice
  would double), in a camera's viewport (the rest of the target untouched), and with MSAA drawn
  at full size bit for bit.
- **Tests:** crates/bevy_simple_effects/tests/it/gpu.rs

## Stateless emitters (SE12)

SE12 lets an emitter's particles move by the exact solution of their forces instead of a step
by step integration, so where a particle is depends only on where it started and its age (after
Niagara's lightweight emitters): the same at any frame rate, computable for any age at once, and
boundable exactly.

### SFX-180 Closed motion

- **Oracle:** derived
- **Rule:** `EmitterDef::motion: Motion { Stepped, Closed }` (default `Stepped`, left out of
  files; parameter `<e>.motion` with its `doc`; RON `motion: Closed`; Rust `Motion::Closed`). A
  `Closed` emitter is closed when `closed::unsupported(def)` is empty: its fields are only
  gravity, linear drag (`k ≥ 0`), air with a constant rate (`Prop::Const`, `≥ 0`), planes, kill
  regions and dust fields, and none of their numbers is animated (FX2b); else it moves `Stepped`
  and `unsupported` names the fields in the way. A closed emitter's particles feel
  `dv/dt = A − K·v` with `K` the drags' `k` plus the airs' rates and `A = r·Σ gravity + Σ
  rate·wind` (`r` the particle's response, SFX-116, which scales gravity only, as stepping does).
  `closed::flow(p, v, t, K, A)` (pure) moves a particle by `t`: with `x = K·t`,
  `v' = v·e^{−x} + A·t·φ(x)` and `p' = p + v·t·φ(x) + A·t²·h(x)`, `φ(x) = (1 − e^{−x})/x` and
  `h(x) = (x − 1 + e^{−x})/x²` (`closed::phi_h`; their series to `x⁶` below `x = 0.1`, so
  `K = 0` is `v' = v + A·t`, `p' = p + v·t + A·t²/2`; no `A/K` that would lose precision). Each update a closed
  particle moves by `flow` over `dt` in place of the pushing fields; planes, kill regions and dust
  fields act after it as for a stepped particle (SFX-094, SFX-171), and a particle born during
  the update is moved by `flow` over its age (not along its velocity; an `Alchemy` emitter's
  own part, its inherited velocity added after as when stepped, SFX-170). Turned gravity and
  wind (`field_space: Effect`, SFX-168) change their directions with the instance, so the
  particles then depend on its turns as they happen. Air approaches its wind
  continuously (a stepped emitter blends by `min(rate·dt, 1)` a step).
- **Tests:** crates/simple_effects/tests/it/closed.rs

### SFX-181 A closed particle's state at any age

- **Oracle:** property
- **Rule:** `closed::state_at(def, position, velocity, seed, age)` (pure) is a closed emitter's
  particle `age` after it was at `position` with `velocity`: `flow` over `age` with its
  response. Property: without planes, kill or dust fields a closed emitter's particles after
  updates of any lengths summing to `T` are where `state_at` puts their birth state over their
  age, within `1e-4` relative (one burst at 0 stepped by 1/30, 1/120, uneven steps or one step of
  `T` gives the same particles); a stepped emitter's differ.
- **Tests:** crates/simple_effects/tests/it/closed.rs

### SFX-182 Closed emitters on the GPU and their exact bounds

- **Oracle:** property
- **Rule:** A closed GPU emitter's step (SFX-150) carries `K`, `Σ gravity` and `Σ rate·wind` and
  a flag; the compute shader moves its particles by the same `flow`. Its bounds (SFX-175) are
  exact: each held slot keeps its spawn velocity and seed, and its box is `state_at` of its
  spawn state over `t = a − a0` grown by `quad_reach` at that state's speed (and a margin of
  `1e-3·(1 + |p|)` for rounding), unless it has a plane (unbounded as before), its field frame
  turns its gravity or wind (`field_space: Effect` in a world emitter: the conservative box of
  SFX-175), or another reason of SFX-175 applies; a live change of `motion` or `field_space`
  marks its slots stale too (SFX-175). Property: the CPU twin's quads lie in the box, which is no larger than the
  conservative one.
- **Tests:** crates/simple_effects/tests/it/closed.rs, crates/bevy_simple_effects/tests/it/gpu_sim.rs

## Ribbons and trails (SE3)

SE3 extends SE2h's ribbon (SFX-123) into trails and beams: what a band runs through, how its
width and colour change along it, how a texture runs along it, and a band between two points.

### SFX-183 Along a ribbon: the strip input

- **Oracle:** derived
- **Rule:** `Input::Strip` reads a ribbon joint's place along its band, `0` at the source (the
  newest joint) to `1` at the tail (the oldest), by length along the band: each run of joined
  joints (SFX-123, broken where `max_link` breaks it) by itself; a lone joint reads `0`.
  `ribbon::strip(p, max_link)` (pure) gives every joint `(s, d)`: `s` that fraction, `d` its
  distance along the band from its run's source. A ribbon emitter's properties (size, colour,
  custom channels) are evaluated at its joints' `Strip`; any other emitter's read `0`. A ribbon
  batch carries `(s, d, 0, 0)` per particle in the `vec4` a perp facing uses for its axis
  (SFX-145; `RenderBatch::axis` is set for both). Amended by SFX-225 (SE20): the third number
  is the joint's cut (`1` after the last joint of a beam's strip that another follows, else
  `0`), and a cut ends a run as `max_link` does. The parameter's input choice lists `strip`
  (`doc`), RON `Strip`, Rust `Input::Strip`.
- **Tests:** crates/simple_effects/tests/it/ribbons.rs

### SFX-184 What a ribbon runs through: particles, a trail or a beam

- **Oracle:** derived
- **Rule:** `EmitterDef::strip: Strip { Particles, Trail { length, spacing }, Beam { to,
  segments } }` (default `Particles`, left out of files; matters only with `Facing::Ribbon`).
  `Particles`: the live particles (SFX-123). `Trail`: the emitter's own origin (through its
  offset, as particles start) recorded at the end of every update when it is at least `spacing`
  from the last record (or none yet), each record dropped once older than `length` seconds or
  beyond the emitter's capacity (the oldest first); the band runs through the records, oldest
  first, then the emitter's current origin, so it stays attached between records. Its joints are
  drawn as particles of age `now − recorded` and lifetime `length` (colour and size over
  `ParticleAgeNorm` fade it), velocity zero; it emits no particles of its own (rate and bursts
  are ignored); each record keeps its own seed (a running count), so tints by seed stay with
  it; the records are cleared whenever the emitter is not a trail (switched off, another strip
  or facing). `Beam`: `segments + 1` joints evenly from the emitter's origin to `to` (in the
  instance's local space, through its transform; `segments` at most capacity − 1, none drawn
  below a capacity of 2 or with no segment), age 0, lifetime 1, seeds 0, 1, …, velocity zero; no
  particles. A trail or beam emitter holds no particles: it takes none as a triggered child, a
  parent's triggers and lights that follow particles see none, and `EffectInstance::is_finished`
  does not wait for its joints. Trail and beam joints are on the CPU only and in a
  `Local` emitter in its frame. Parameters `<e>.strip` (`particles`, `trail`, `beam`),
  `.strip.length`, `.strip.spacing`, `.strip.to.*` (animatable, FX2b), `.strip.segments`, with
  `doc`; RON `strip: Trail(length: 1.5, spacing: 0.1)`; Rust `Strip::Trail { … }`. Amended by
  SFX-223, SFX-224 (SE20): with `EmitterDef::beam_jitter` a beam's joints are thrown off its
  line and branches follow them in the same batch; without it (the default) exactly as here.
- **Tests:** crates/simple_effects/tests/it/ribbons.rs, crates/simple_effects/tests/it/beams.rs

### SFX-185 A texture along a ribbon

- **Oracle:** derived
- **Rule:** `Appearance::ribbon_uv: RibbonUv { Profile, Stretch, Tile { per_unit } }` (default
  `Profile`, left out of files): a ribbon corner's uv is `(c.x + 0.5, v)` with `v` `0.5`
  (`Profile`, SFX-123: a round look draws the band's profile), its joint's `s` (`Stretch`: once
  over the run) or `d / per_unit` (`Tile`: once every `per_unit` units, `per_unit > 0`, else as
  `Stretch`). `ribbon::uv_v(mode, s, d)` (pure) is what the vertex shader computes. Parameter
  `<e>.ribbon_uv` with `.ribbon_uv.per_unit`.
- **Tests:** crates/simple_effects/tests/it/ribbons.rs, crates/bevy_simple_effects/tests/it/gpu.rs

## Sorting blended particles (SE5)

SE5 draws an emitter's particles back to front, so alpha-blended smoke and dust layer the way
they lie in depth instead of in the pool's order. Draws of different effects are already sorted
by Bevy at their effect's place (SFX-155); this orders the particles within one draw. SE5a sorts
the CPU emitters; SE5b the GPU emitters.

### SFX-186 The back-to-front order of a batch

- **Oracle:** derived, property
- **Rule:** `Appearance::sort: ParticleSort { Off, BackToFront }` (default `Off`, left out of
  files; parameter `<e>.sort` with its `doc`; codegen `ParticleSort::BackToFront`).
  `sort::order(batch, view)` (pure) gives the batch's particle indices to draw, for a
  `SortView`: `Perspective { eye }` keys a particle by its squared distance from `eye`,
  `Orthographic { forward }` by `dot(position, forward)`; the order is by key descending (the
  farthest first), equal keys by index ascending (the pool's order), so it is a permutation of
  `0..count` and the same for the same batch and view whatever the platform (`f32::total_cmp`,
  a NaN key, from a NaN or infinite position, made the positive NaN whatever its sign, so drawn
  first). `sort::sorted(batch, view)` is the batch with its particles in
  that order (each particle's `vec4`s moved whole; count, layout, bounds unchanged). A batch of
  an emitter whose sort is `Off`, or whose facing is `Ribbon` (its order is the band's,
  SFX-123), is not reordered (`sort::wants`). The effect's own batches stay in the pool's order
  (the particle spreadsheet, lights and children read them); only what is drawn is reordered.
- **Tests:** crates/simple_effects/tests/it/sorting.rs

### SFX-187 The camera a draw is sorted for

- **Oracle:** derived
- **Rule:** the adapter sorts for one camera a frame: the active camera carrying
  `ParticleSortCamera`, else the active `Camera3d` of the highest `order` (the app's main
  camera, after the reflection probe's), the lower entity index (`Entity::index_u32`) breaking ties
  (`pick_sort_camera`, pure); the view in the resource `ParticleSortView`. Its view is
  `Orthographic { forward: its world forward }` for an orthographic projection and
  `Perspective { eye: its world translation }` otherwise (`camera_sort_view`). `upload_batches` writes a CPU draw whose emitter
  wants sorting (SFX-186) in that order; without a camera, in the pool's order; each draw's `DrawSorted` says whether its last upload was
  sorted. Other cameras
  see the same order (one buffer per draw). A GPU emitter is sorted on the device (SFX-188).
- **Tests:** crates/bevy_simple_effects/tests/it/sorting.rs, crates/bevy_simple_effects/tests/it/gpu.rs

### SFX-188 GPU emitters sorted in compute

- **Oracle:** derived, property, transcription (the shader mirrors `simple_effects::sort`)
- **Rule:** a GPU emitter (`simulation: Gpu`, SFX-151) whose sort is wanted (SFX-186) is sorted
  on the device for the sort view (SFX-187), when there is one: the step and spawn passes pack
  into a scratch buffer of the draw's layout; a keys pass gives each of the frame's drawn slots
  `(sort::key_bits(key), slot)`: `key` the view's key (SFX-186) of the slot's packed world
  position; `key_bits` maps a key to a `u32` that orders as `f32::total_cmp` with every NaN the
  positive NaN (`−∞` is `0x007f_ffff`); a dead slot (lifetime 0) is `(DEAD_KEY_BITS = 1, slot)`,
  below every key; entries up to `n` (the drawn slots rounded up to a power of two, at least 2)
  are padding `(PAD_KEY_BITS = 0, slot)`. A bitonic network
  (`sort::bitonic_stages(n)`: for `k = 2, 4, …, n`, `j = k/2, …, 1`; a smaller `n`'s stages are
  the first of a larger one's) puts the entries in the order: bits descending, equal bits by
  slot ascending (`sort::bitonic_pass` is one stage on the CPU, `sort::bitonic_sort` all of
  them; the same order as sorting the pairs). A gather pass copies the header and each drawn
  slot's particle (all its `vec4`s) from the scratch buffer into the draw's buffer in that
  order, so the live particles are drawn back to front and the dead ones after them. Without a
  view, or an emitter not wanting it, the passes pack into the draw's buffer as before. A GPU
  draw's `DrawSorted` says whether the latest frame it handed the compute pass asks for a sort.
  The step and spawn run once their pipelines are compiled; until the sort's are, frames pack
  unsorted. Read back, the sorted buffer
  holds the CPU twin's live particles, each bit for bit the particle an unsorted run of the same
  emitter holds in its slot, in back-to-front order, then the empty slots.
- **Tests:** crates/simple_effects/tests/it/sorting.rs, crates/bevy_simple_effects/tests/it/gpu_sim.rs

## Particle events out of the effect (SE4a)

SE4 splits into SE4a (events out of the core, as Bevy messages), SE4b (whole effects spawned at
a particle's events), SE4c (mesh particles) and SE4d (physics proxies, an optional `avian`
feature: the user's decision first). SE4a lets a game react to what an effect does: a spark
that dies sets something alight, a burst plays a sound.

### SFX-189 An emitter's events

- **Oracle:** derived
- **Rule:** `EmitterDef::events: EmitterEvents { birth, death, burst }` (three `bool`s, all
  off by default; left out of files and of a Rust snippet when all off; parameters
  `<e>.events.birth`, `.events.death`, `.events.burst`, toggles with their `doc`). Each update
  `EffectInstance::events()` holds this update's `ParticleEvent { emitter, kind, position,
  velocity, seed }` (cleared at the start of every update), in this order: per emitter in the
  list's order, its deaths (`kind: Death`: each particle with `age ≥ lifetime` after its step,
  in the pool's order, at that place and velocity), then its bursts' firings (`Burst { burst,
  count }`: the burst's index and the particles it emitted, also 0 when the count rounds down or
  the pool is full; at the emitter's origin, the instance's transform of its offset, velocity
  zero, seed 0), then its births (`Birth`: the particles it emitted this update, bursts, rate,
  distance and alchemy's, in order); then each triggered child's births (SFX-141) after it has
  spawned. Positions and velocities are in the world (a `Local` emitter's through the
  instance's transform). An emitter simulated on the GPU (SFX-151) reports bursts only (its
  particles live on the device); alchemy emission (SFX-169) reports no bursts (its keys are
  counts, not firings); trail and beam emitters (SFX-184) none. Particles removed
  otherwise are no deaths: an emitter switched off, a strip or simulation switched, a restart or
  a definition that rebuilds the instance (a game counting a death per birth must allow for
  these). Events never change the
  particles: a run with events on is bit for bit the run with them off.
- **Tests:** crates/simple_effects/tests/it/events.rs

### SFX-190 Events as Bevy messages

- **Oracle:** derived
- **Rule:** the adapter adds the message `ParticleEventMessage { effect: Entity, emitter: usize,
  name: String, event: ParticleEvent }` and writes each effect's `events()` after the update
  (`SimpleEffectsSystems::Update`), effects in their query's order, each effect's in its
  order; read with `MessageReader<ParticleEventMessage>` in a system after
  `SimpleEffectsSystems::Update` (the same frame) or in the next frame's `Update`.
- **Tests:** crates/bevy_simple_effects/tests/it/events.rs

## Effects spawned at particle events (SE4b)

An emitter can place a whole effect where its particles die, are born or where its bursts
fire: a spark that lands leaves a scorch and a puff, a shell that bursts plays a full
explosion. The core says what to spawn and where (data, deterministic); the adapter spawns it
as an effect entity that removes itself once finished.

### SFX-191 Spawn rules and requests

- **Oracle:** derived
- **Rule:** `EmitterDef::spawn_effects: Vec<EffectSpawn { on, effect, every, limit }>` (empty by
  default, left out of files): `on: SpawnOn { Birth, Death, Burst }`, `effect` an effect's name
  (empty: nothing), `every` (default 1: each event; `n`: the 1st, `1 + n`th, … of the rule's
  events since the instance started), `limit` (default 4: at most so many requests a rule makes
  in one update; 0 none). Each update `EffectInstance::effect_spawns()` holds this update's
  `EffectSpawnRequest { emitter, rule, effect, position, velocity, seed }` (`seed` a hash of the
  event's seed, the instance's seed, the emitter's index, the rule's count and its index): for each emitter in
  the list's order, each rule in order, the emitter's events of the rule's kind (as SFX-189
  defines them, gathered for the rules whether or not `events` reports them; `events()` still
  holds only those switched on), counted across updates (the instance's count per rule, reset
  by a rebuild and whenever the emitter's rules change), taken every `every`th and at most `limit`. Requests never change the
  particles. Parameters: `<e>.spawn_effects` (the rules' count; a new rule is `on: Death,
  effect: "", every: 1, limit: 4`), `.spawn_effects[i].on` (`birth`, `death`, `burst`),
  `.spawn_effects[i].every`, `.spawn_effects[i].limit`, with `doc` (in RON every field may be left
  out: `on` Death, `effect` empty, `every` 1, `limit` 4); the name is text
  (`ctl text E.spawn_effects[I].effect NAME`, refused unless an effect the editor knows, or
  empty). RON `spawn_effects: [EffectSpawn(on: Death, effect: "sparks")]`, Rust `EffectSpawn
  { … }`.
- **Tests:** crates/simple_effects/tests/it/spawns.rs, crates/simple_effects_editor/tests/it/control_tcp.rs

### SFX-192 Spawned effects in Bevy

- **Oracle:** derived
- **Rule:** after the update (after the event messages, SFX-190) each request of an effect
  entity spawns an entity `(ParticleEffect::named(effect) with the request's seed,
  Transform::from_translation(position), DespawnWhenFinished, EffectDepth(depth + 1))`, where
  `depth` is the requesting entity's `EffectDepth` (0 without one); not when `depth + 1 >
  MAX_SPAWN_DEPTH` (4), when `effect` is empty, when the registry has no such effect, when that
  effect has no `duration` (it would never finish and be removed), or while
  `MAX_SPAWNED_EFFECTS` (256) spawned effects (entities with `EffectDepth` above 0) are alive
  (counted as the frame's requests are spawned: an effect that spawns itself cannot multiply
  without bound). An
  entity with `DespawnWhenFinished` is despawned (with its draws and lights) the first update
  its instance `is_finished` (past the effect's `duration` with no particle left; the duration as
  its controls set it, so a control may lengthen it or make it none); an effect without a duration
  never finishes.
  (Amended by SFX-296: a request whose effect has a pool is fired from it; by SFX-295: a pool
  member that finishes goes back to its pool instead.)
- **Tests:** crates/bevy_simple_effects/tests/it/spawns.rs

## Mesh particles (SE4c)

SE4c draws an emitter's particles as small 3D meshes instead of quads: debris, rocks, shards,
hail, sparks with a body. Each particle draws one copy of a mesh (a built-in shape or a mesh
asset), placed at the particle, scaled by its size, turned by its rotation and lit by the
scene with Bevy's PBR lighting, in the particle's colour.

### SFX-193 Mesh particles in the definition

- **Oracle:** derived
- **Rule:** `Appearance::mesh: Option<ParticleMesh>` (`None` by default: quads; left out of
  files and of a Rust snippet when `None`). `ParticleMesh { shape: MeshShape, path: String,
  scale: Vec3, orient: MeshOrient, roughness: f32, metallic: f32, emissive: f32, opaque: bool }`,
  every field optional in a file (defaults `Cube`, empty, `(1, 1, 1)`, `Tumble`, `0.6`, `0`,
  `0`, `true`). `MeshShape`: `Cube` (side 1), `Sphere` (diameter 1), `Tetrahedron` (its
  corners those of alternate corners of the unit cube), `Shard` (a double pyramid, 1 long on
  its `+Y` axis, 0.3 across), `Asset` (the mesh at `path`, an asset path the adapter loads,
  e.g. `models/rock.glb#Mesh0/Primitive0`). Parameters: `<e>.mesh` (a toggle; on: the default
  `ParticleMesh`), `<e>.mesh.shape` (`cube`, `sphere`, `tetrahedron`, `shard`, `asset`),
  `<e>.mesh.orient` (`tumble`, `velocity`, `upright`), `<e>.mesh.scale` (each axis `0.01..10`),
  `<e>.mesh.roughness` and `.metallic` (`0..1`), `<e>.mesh.emissive` (`0..10`),
  `<e>.mesh.opaque` (a toggle), with `doc`; the path is text (`ctl text E.mesh.path PATH`,
  refused while the emitter has no mesh). Validation: a mesh with a `Ribbon` facing is an error
  (`<e>.mesh`), and so is a scale axis not above 0 (`<e>.mesh.scale`). With a mesh the facing,
  the look, `lit`, `rounded`, `soft`, `screen_size`, the near fade and the resolution are not
  used. RON `mesh: Some(ParticleMesh(shape: Shard, orient: Velocity))`, Rust `mesh:
  Some(ParticleMesh { … })`.
- **Tests:** crates/simple_effects/tests/it/mesh_particles.rs, crates/simple_effects_editor/tests/it/control_tcp.rs

### SFX-194 A mesh particle's place

- **Oracle:** derived, property
- **Rule:** `mesh_rotation(orient, rotation, velocity, seed) -> Quat` (pure): `Upright` turns
  by `rotation` about `+Y`; `Velocity` turns `+Y` onto the velocity's direction `d` (`+Y` for a
  velocity not longer than `VELOCITY_TINY`) after turning by `rotation` about `+Y`, keeping the
  mesh's `+X` level: `turn(+Y, ψ) · turn(+X, acos d.y)` with `ψ = atan2(d.x, d.z)` (`0` for a
  vertical `d`), so turning the velocity about the vertical turns the whole mesh with it
  (amended in EP23b, 2026-12-10: it was glam's `Quat::from_rotation_arc(+Y, d)`, the same for
  `d = +Z`, whose turn about `d` changed with the velocity's heading, so an arc laid in an
  effect's plane moved round its circle as the effect turned); `Tumble` turns by `rotation` about the particle's own axis
  `tumble_axis(seed)`: with `h1 = hash_u32(seed)`, `h2 = hash_u32(h1)`, `z = 1 − 2·(h1 >> 8)/2²⁴`,
  `φ = 2π·(h2 >> 8)/2²⁴`, the axis `(√(1−z²)·cos φ, √(1−z²)·sin φ, z)` (uniform on the
  sphere). `mesh_vertex(mesh, row, local, normal) -> (Vec3, Vec3)`: a mesh vertex at `local`
  with `normal` lies at `position + R·(local ⊙ scale)·size` with the normal
  `normalize(R·(normal ⊘ scale))` (`R` the rotation, `size` the particle's). A built-in
  shape's vertices lie within `MeshShape::extent` of its origin (√3/2 for the cube and the
  tetrahedron, 1/2 for the sphere and the shard); an emitter's box (SFX-174, SFX-175) grows by
  `extent · max(scale) · size` around a mesh particle (`particle_reach`), so it holds every
  vertex; an `Asset` mesh's emitter is unbounded (its extent is not known to the core).
  Opaque mesh particles are not sorted (`sort::wants` is false for them).
- **Tests:** crates/simple_effects/tests/it/mesh_particles.rs

### SFX-195 Drawing mesh particles in Bevy

- **Oracle:** derived, screenshot
- **Rule:** a mesh emitter's draw has a mesh of `drawn_quads` (SFX-154) copies of its shape's
  mesh: positions, normals and `ATTRIBUTE_PARTICLE_INDEX` (`u32`, the copy's index), one
  mesh per (source mesh, copies), at most `MAX_COPIED_VERTICES` (2²²) vertices
  (`copies_within`: fewer copies of a large mesh, at least one, the particles past them not
  drawn; `replicate` refuses more), and the material `MeshParticleMaterial` (bindings 90 and 91 as
  the particle base's, 92 the mesh's numbers) instead of its look. Its vertex shader places each
  copy as SFX-194 (`mesh_vertex`) from the particle's batch row (copies past the live count
  draw nothing); its fragment is Bevy's PBR lighting (`apply_pbr_lighting`, then
  `main_pass_post_lighting_processing`) of a surface of base colour the particle's colour,
  `roughness`, `metallic` and emissive `colour · emissive` (given divided by the alpha, since
  Bevy's lighting scales it by the alpha, so a blended mesh's glow fades with its alpha once,
  as its lit light does; on a camera without `Hdr` Bevy tone maps each draw before it is
  blended, so this holds in linear light on an HDR camera), receiving the scene's shadows. An opaque mesh writes depth and
  ignores the colour's alpha (`AlphaMode::Opaque`); else it blends as the emitter's `blend`, in
  its sort order (SFX-186, SFX-188). Built-ins come from Bevy's primitives (`Cuboid`, `Sphere`
  as an icosphere of 2 subdivisions) and, flat-shaded, the tetrahedron from its four faces
  and the shard from its eight (`builtin_mesh`), every face wound counter-clockwise seen from
  outside; an `Asset` shape loads
  `path` through the asset server and draws nothing until the mesh is loaded, and again when
  it changes (a mesh without positions or normals in the main world draws nothing, with a
  warning; so does an asset shape without a path); the copies of a mesh removed or unused
  are dropped. CPU and GPU
  emitters draw alike. Mesh particles cast no shadows and are not in the depth prepass.
  Turning an emitter's mesh on or off, or changing its shape (or an asset's path), builds its
  draws anew;
  its other numbers remake the material (SFX-079).
  The rendering tests compare each drawn particle's pixels with the box its vertices project
  to through the core's `mesh_vertex`; `assets/meshes/pyramid.gltf` (made by hand for the
  tests) is the asset mesh.
- **Tests:** crates/bevy_simple_effects/tests/it/mesh_particles.rs

### SFX-197 Each mesh particle's own proportions and shade

- **Oracle:** derived, property
- **Rule:** `ParticleMesh::scale_jitter` and `shade_jitter` (`0..1`, default `0`, left out of
  files at 0; parameters `<e>.mesh.scale_jitter`, `<e>.mesh.shade_jitter` with docs; codegen)
  vary each particle's mesh by its seed: `mesh_variation(mesh, seed) -> (Vec3, f32)` with
  `h0 = hash_u32(seed ^ 0x6d2b_79f5)`, `h(k+1) = hash_u32(h(k))`, `u(k) = (h(k) >> 8) / 2²⁴`:
  the axis factors `1 + scale_jitter · (2·u(k) − 1)` for `k = 0, 1, 2` and the shade
  `1 + shade_jitter · (2·u(3) − 1)`. `mesh_vertex` scales the vertex by the factors on top of
  `scale` (its normal divided by both); the base colour and the glow are multiplied by the
  shade. An emitter's box grows by `extent · max(scale) · (1 + scale_jitter) · size`.
- **Tests:** crates/simple_effects/tests/it/mesh_particles.rs, crates/bevy_simple_effects/tests/it/mesh_particles.rs

### SFX-198 A procedural rock surface

- **Oracle:** derived, property
- **Rule:** `ParticleMesh::rock: Option<RockSurface { scale, contrast, bumps }>` (`None` by
  default, left out of files; a new one `scale 3, contrast 0.6, bumps 0.5`; parameters
  `<e>.mesh.rock` (a toggle), `.rock.scale` (`0.1..20`), `.rock.contrast` and `.rock.bumps`
  (`0..1`), with docs; codegen) shades a mesh particle's surface with noise in its own frame:
  `rock_surface(rock, local, normal, seed) -> (f32, Vec3)` (pure) for a point `local` of the
  mesh (after its scale and variation, before its rotation and size) with its unit `normal`
  there: `q = local · scale + rock_offset(seed)` (`rock_offset`: three hashes of the seed in
  `[0, 64)`), two octaves of `noise::gradient_noise` (seed `ROCK_SEED`): `n = n₁(q) + ½·n₂(2q)`
  with its gradient `g` in `q`; the shade `clamp(1 + contrast · n, 0.1, 2)` and the bumped
  normal `normalize(normal − bumps · ½ · (g − normal·(g·normal)))`. The shader multiplies the
  base colour and the glow by the shade and lights the bumped normal (turned as the mesh is),
  so each rock (its own offset) has its own pattern that turns with it.
- **Tests:** crates/simple_effects/tests/it/mesh_particles.rs, crates/bevy_simple_effects/tests/it/mesh_particles.rs

## The editor's point-lit scene (SE4c)

Mesh particles and lit particles are judged by how one light falls on them: which side is lit,
where the shadows go. The PBR scene lights everything from the sky and a sun at once; this
scene lights the effect from one point only.

### SFX-196 A scene lit from one point

- **Oracle:** derived, screenshot
- **Rule:** `SceneView::Point` (`--scene point`, `view scene=point`, the toolbar's `point`; `V`
  cycles wire → PBR → point → wire): a matte grey floor at `y = 0`, where the effect's origin
  stands unless the effect has a preview height (ground effects such as impacts have their
  origin on the ground; amended by SE31: an effect in the air stands its `preview_height`
  above it, SFX-280) and a matte wall behind the
  effect (`z = −6`), lit only by one shadow-casting `PointLight` at
  `POINT_LIGHT_AT` (`(3, 3.5, 2)`, `POINT_LIGHT_LUMENS` 1.2 million lumens, range 40) shown as a
  small glowing bulb there; no environment light, and the global ambient light at
  `POINT_AMBIENT` (brightness 2) while the scene is shown (the app's own ambient light back in
  the others). The PBR scene's metal, hull and probe are not in it; the effect's own lights
  light it as in the PBR scene (`L`). The scene's entities carry `PointScene`, hidden in the
  other scenes.
- **Tests:** crates/simple_effects_editor/tests/it/wiring.rs, crates/simple_effects_editor/tests/it/model.rs, crates/simple_effects_editor/tests/it/config.rs, crates/simple_effects_editor/tests/it/gpu.rs

## Publishing (SE6)

SE6 prepares the three crates for crates.io and a CI that needs none of the repository's own
tooling (devenv, just), hardens the repository (SE6c) and builds the project's pages (SE6d).
Publishing itself is the user's step.

### SFX-199 The packages

- **Oracle:** derived
- **Rule:** every crate's manifest carries a `description`, `license = "MIT OR Apache-2.0"`,
  `repository` and `homepage` (`https://github.com/christ0pher/simple-effects`),
  `documentation` (`https://docs.rs/<name>`), `readme = "README.md"` (present in the crate),
  `keywords` (at most 5) and `categories`, and the workspace's `version` and `rust-version`;
  each dependency on another crate of the workspace names its version as well as its path (the
  workspace's version); Bevy is required at `0.20.1` or later in 0.20 (the storage-buffer fix,
  CLAUDE.md rule 8). `rust-version` is at least that of Bevy 0.20.1 (1.97.1). Each crate holds
  its licence files; `CHANGELOG.md` at the root has the section of the workspace's version,
  `## [VERSION] - YYYY-MM-DD`, as its first below `## [Unreleased]` (amended 2026-11-29 with
  the first release: it read "a section for the workspace's version or `Unreleased`"; the
  release workflow refuses a tag whose version has no section, SFX-258). Packages leave out
  the tests (`exclude = ["tests/"]`): they read the
  repository's spec and need its GPU setup. `cargo doc --workspace --no-deps` with
  `RUSTDOCFLAGS="-D warnings"` passes (`just doc`, part of `just check`), and `cargo package
  --workspace` builds every crate from its package (`just package`).
  **Installing** (amended 2026-11-29: 0.1.0 is released as a signed tag, without crates.io).
  The crates are not on crates.io yet, and every text that says how to get them says so
  with one sentence, "The crates are not on crates.io yet: take them from a release's tag.", and
  gives the lines for the workspace's version `VERSION`: a dependency as `NAME = { git =
  "https://github.com/christ0pher/simple-effects", tag = "vVERSION" }`, and the editor's
  binary as `cargo install --locked --git https://github.com/christ0pher/simple-effects
  --tag vVERSION simple_effects_editor` on a line of its own. These texts and their lines:
  the top-level `README.md` (the adapter's dependency, the editor's installation); each
  crate's `README.md` (its own dependency; the editor's also its installation); the guide's
  "Getting started" (the adapter's dependency: the site's front page shows that block,
  SFX-252) and "Working with an agent" (the installation); the editor's `AGENTS.md`
  (SFX-250), the root's `AGENTS.md` and the skill `effect-live-session` (the installation).
  The compatibility tables of the adapter's and the editor's READMEs name `VERSION`. In the
  repository's Markdown and HTML files (but the spec, which writes `VERSION`, and the
  records `docs/HISTORY.md` and `docs/STATUS.md`) no line names the repository as a git
  dependency without `tag = "vVERSION"`, no line installs the editor with cargo but that
  one, and none gives one of the crates as a registry dependency (`NAME = "…"`): a release
  that changes the version changes every one of these lines, or a test fails.
- **Tests:** crates/simple_effects/tests/it/packages.rs

### SFX-200 CI without the repository's tooling

- **Oracle:** derived
- **Rule:** `.github/workflows/ci.yml` runs on every push to `develop` or `main`, on every
  pull request into one of them and by hand (`workflow_dispatch`; amended 2026-11-29: the
  first push to the newly created repository started no run, and nothing could start one)
  (amended with REL5: it ran on pushes to `main` and on every
  pull request; the two branches are SFX-253's, and so is the workflow's last job,
  `release-only`, which lets only releases into `main`),
  with plain cargo (no devenv, no just; the toolchain `rust-toolchain.toml` pins): a lint job
  (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D
  warnings`, the core alone without its features (`cargo clippy -p simple_effects --lib
  --locked -- -D warnings`; without `--locked` also in `just check`), `scripts/lint-tests.sh`,
  `scripts/spec-coverage.py`, `cargo doc --workspace --no-deps --locked` with
  `RUSTDOCFLAGS=-D warnings`, and, amended with REL3, the guide built with the pinned mdBook
  as SFX-251 says), the tests on Linux, macOS and Windows (`cargo nextest run --workspace
  --locked`, the doc tests, the examples built; GPU tests skip without `FL_GPU_TESTS`), a
  job checking the workspace with its declared `rust-version`, and `cargo package --workspace
  --locked`. Linux jobs install Bevy's system libraries (ALSA, udev, Wayland, xkbcommon).
  Amended with REL6: the commands read the committed lock file (`--locked`) and the jobs run
  on runner images named by their version (`ubuntu-26.04`, `macos-26`, `windows-2025`), as
  SFX-255 says for every workflow; the workflow has a job for the workflows themselves
  (SFX-256); the nextest runs go on after a failure (`--no-fail-fast`), so a run shows every
  test that fails on a platform; and `just check` runs every `cargo clippy` command of the
  lint job (without `--locked`), the adapter alone and the editor without its default
  features among them, so what CI's lint finds is found before a push.
- **Tests:** crates/simple_effects/tests/it/packages.rs

### SFX-201 A hardened repository

- **Oracle:** derived
- **Rule:** every workflow under `.github/workflows/` gives its `GITHUB_TOKEN` read-only
  contents by default (`permissions: contents: read` at the top; a job that needs more names it
  itself) and pins every action it uses to a full 40-character commit (`uses: owner/repo@<sha>
  # vX.Y.Z`), never a movable tag or branch; `pull_request_target` is not used.
  Amended with REL6: the workflows are `bevy-main.yml`, `ci.yml`, `codeql.yml`, `pages.yml`
  and `release.yml` (they were the first, the second and the fourth), and with REL8 `tag.yml`
  (SFX-349). The jobs that ask for
  more than the workflow's token are exactly these four, each with exactly these
  permissions: `pages.yml`'s `deploy` (`pages: write`, `id-token: write`), `codeql.yml`'s
  `analyze` (`contents: read`, `security-events: write`), `release.yml`'s `publish`
  (`contents: read`, `id-token: write`) and `release.yml`'s `github-release` (`contents:
  write`); no other job has a `permissions` key, so `id-token: write` is given to the Pages
  deployment and to the publication alone. Every permission that is not `contents: read`
  carries its reason as a comment on its line.
  `.github/dependabot.yml` asks for weekly updates of the Cargo dependencies (Bevy's crates
  grouped) and of the actions; each entry has a `cooldown` of `default-days: 7` (amended
  with REL6: Dependabot proposes a version a week after its release; its security updates
  do not wait). `deny.toml` at the root, run by a `cargo-deny` job in CI
  (`cargo deny check`): advisories from RustSec (yanked crates denied), licences from an allowed
  list (the workspace's own `MIT OR Apache-2.0` and what its dependencies use), crates only
  from crates.io (no git sources), and duplicate versions only warned. `SECURITY.md` at the root
  says which versions get fixes and how to report a problem privately (GitHub's private
  vulnerability reporting), not in a public issue. The repository's settings on GitHub
  (rulesets, Actions permissions, secret scanning, Dependabot alerts) are payload files and a
  script (SFX-254; amended with REL6: they were a checklist in `SECURITY.md`), and
  `SECURITY.md` says what they enforce and what they do not (SFX-259).
- **Tests:** crates/simple_effects/tests/it/packages.rs

### SFX-202 Bevy's 0.20 range in CI

- **Oracle:** derived
- **Rule:** a Bevy minor version breaks its API, so each release line of these crates supports
  one: the crate READMEs carry a compatibility table (these crates' version, Bevy's version).
  Within it, CI tests both ends of what the manifests allow: a `bevy-range` job whose matrix
  runs the tests once with every crate of Bevy's release at exactly the lowest version the
  manifests name (`cargo update -p <crate> --precise 0.20.1` for each `bevy*` crate at 0.20.x in
  the lock file, `bevy_render` checked) and once with every dependency at its newest
  compatible version (`cargo update`). A separate workflow, `bevy-main.yml`, weekly (and by
  hand), checks the adapter against Bevy's `main` branch with the newest stable Rust (the
  workspace's `bevy` dependency replaced by its git source and the editor removed, in the
  runner's copy only): an early warning for the
  next Bevy version that blocks nothing.
- **Tests:** crates/simple_effects/tests/it/packages.rs

### SFX-203 The project's pages

- **Oracle:** derived
- **Rule:** `.github/workflows/pages.yml` builds the site on every push to `main` (and by hand):
  the API docs of the three crates (`cargo doc --workspace --no-deps`, under `api/`, with
  `site/api-index.html` as their `index.html`), the guide (SFX-251, under `guide/`) and
  everything under `site/` as it is committed (`cp -r site/. _site/`): the front page
  `site/index.html` with a picture of each preset, and the presets' pages, the clips and their
  data (SFX-252). Each preset has two pictures, rendered by `scripts/gallery.sh` with the
  editor offscreen (GitHub's runners have no GPU, so the pictures are committed). Its still
  is `site/gallery/<name>.webp`: a WebP of 960 x 540, lossless (a `VP8L` picture), for the
  preset's page and a clip's poster; `site/gallery/` holds nothing else, and all stills
  together are at most 32 MiB. Its thumbnail is `site/thumbs/<name>.webp`: the still scaled
  to 480 x 270 as a lossy WebP (a `VP8 ` picture, quality 95), for the front page's card;
  `site/thumbs/` holds nothing else, and all thumbnails together are at most 2 MiB. The
  script writes a thumbnail with its still; `scripts/gallery.sh --thumbs` makes every
  thumbnail again from the stills alone (no GPU: a lossless still decodes to the screenshot).
  The deploy job needs `pages: write` and `id-token: write` and runs only while the
  repository is public (`github.event.repository.private` false), so a private repository
  builds the site without failing on a deploy GitHub's plan does not allow. Every preset in
  `crates/bevy_simple_effects/assets/effects/` has its still, its thumbnail and its card on
  the front page, and there are as many cards as presets: a `<figure class="card"
  id="<name>">` with the thumbnail (`thumbs/<name>.webp`, its `width` 480 and `height` 270,
  `loading="lazy"`), the preset's name and its tagline: the opening of its description, which
  is its first sentence (up to the first full stop that ends the text or is followed by a
  space and a capital letter) up to its first colon, or the whole sentence where it has
  none, without the mark at its end. The tagline is also the picture's `alt`. The name is
  the card's one link, to the preset's page (`effects/<name>.html`); the stylesheet
  stretches it over the card. The front
  page refers to no still but the three clips' posters (SFX-252), so it does not load the
  stills.
  Amended (REL4, 2026-11-29): the stills are lossless WebP (they were PNG, 28 MB together).
  Lossless because the pictures are dark gradients that the renderer dithers: a lossy WebP
  of any quality from 90 to 100 drops the dither (its colours are stored with fewer steps
  than the picture's) and shows bands where the PNG showed none. The cards show lossy
  thumbnails instead (at a card's size the bands do not show at quality 95; at 80 the wall
  behind `campfire` shows blocks), carry the tagline and link to the preset's page (a card
  carried the still and the whole description); the workflow copies what it copied
  before.
  Amended (the arena packs, 2026-12-02, the user's choice over lossy stills): the stills'
  budget is 32 MiB (it was 16 MiB, set for 59 presets at 14.7 MB). 85 presets' stills are
  21.2 MB, about 250 kB each; the stills stay lossless, so the budget grows with the presets
  and leaves room for the queued packs.
- **Tests:** crates/simple_effects/tests/it/packages.rs

## The editor's textured floor (SE13)

SE13 lets the editor's lit scenes stand on an uneven floor made from a PBR texture set (base
colour, normal, roughness, metal, height), chosen from the sets in a folder, so lit, mesh and
reflecting effects can be judged on a real surface. The sets are the user's (downloaded, e.g.
CC0 sets from Poly Haven or ambientCG) and stay outside the repository (`local/textures/` by
default, ignored). The arithmetic is the editor core's (`simple_effects_editor::model::floor`):
pure functions over plain pixels; the shell loads the images through Bevy's asset server and
builds the mesh, the images and the material from what they return.

### SFX-204 Texture sets in a folder

- **Oracle:** derived
- **Rule:** `texture_sets(files)` groups image files (`.png`, `.jpg`, `.jpeg`, `.exr`, any case)
  by set, from their names: a file's stem, lower-cased and split at `_` (or `-`), drops trailing
  resolution tokens (`1k`, `2k`, `4k`, `8k`, `16k`); its map is named by the last one or two
  tokens left — base colour `diff`, `diffuse`, `col`, `color`, `albedo`, `basecolor`,
  `base_color`; normal `nor_gl`, `normal_gl`, `normalgl`, `nor`, `normal` (OpenGL convention,
  as Bevy reads it) or `nor_dx`, `normal_dx`, `normaldx` (DirectX: its green flipped, `flip_normal_map_y`), a
  `_gl` map preferred over a `_dx` one; roughness `rough`, `roughness`; metal `metal`,
  `metallic`, `metalness`; height `disp`, `displacement`, `height`; packed `arm` (ambient
  occlusion, roughness, metal in red, green, blue); ambient occlusion `ao`, `ambientocclusion`, `ambient_occlusion`; the tokens before
  it name the set. Other files (a `.blend`, an unknown map, a path with a `#`, which Bevy's
  asset paths read as a label) are left out. A set needs a base colour; sets are sorted by
  name. A set's maps all come from one folder, the first (by path) that holds its base colour;
  a map there in several resolutions takes the smallest of at least 2k, else the largest (an
  unnamed resolution counts as small). The shell lists the folder (`--textures-dir`, default `local/textures`) three levels
  deep, as it lists the effects directory, and reads the images through a Bevy asset source
  (`editor_textures://`, the folder made absolute): PNG and JPG with Bevy's loaders, EXR with
  the editor's own (`ExrMapLoader`: Bevy's reads only RGB EXRs, texture sets keep roughness,
  metal and height as one channel; `R`, `G`, `B`, `A` when it has them, also behind a layer's
  prefix (`layer.R`), else `Y` or its first channel that is no alpha, as grey; rows from the
  top; subsampled channels refused). A subfolder that cannot be read is skipped; linked
  folders are followed.
- **Tests:** crates/simple_effects_editor/tests/it/floor.rs

### SFX-205 Maps as the material takes them

- **Oracle:** derived
- **Rule:** a map's pixels (`Pixels`: width, height, linear RGBA as `f32`; a base colour
  stored without sRGB, e.g. a 16-bit PNG, decoded as sRGB) go to the GPU as 8-bit images with
  a full mip chain, each side at most `MAX_SIDE` (2048). `halved` makes the next level as the
  GPU sizes it, each side `max(1, side / 2)` rounded down, each texel the average of its block
  (2 wide, an odd side's last block 3); `downscaled` halves until a map fits; `mip_chain`
  adds halved levels down to 1 x 1, so level `k` is `max(1, side >> k)` and there are
  `⌊log2(largest side)⌋ + 1` levels. A normal map's texels are decoded, made unit length and
  encoded again at every level (`normalised`, `halved(.., true)`). `material_plan` decides the
  material: an `arm` map as the metal and roughness texture (it wins over separate maps), else
  the roughness and metal maps packed (`pack_metallic_roughness`: green the roughness map's
  red, ½ without one; blue the metal map's red, 0 without one; red 0, alpha 1; at the first
  map's size), else none; occlusion from an `ao` map, else the `arm` map; `metallic` 1 with a
  metal source (`arm` or a metal map), else 0; `perceptual_roughness` 1 with a texture, else
  ½. `to_rgba8` rounds to 8 bits, base colour encoded as sRGB, the others linear.
- **Tests:** crates/simple_effects_editor/tests/it/floor.rs

### SFX-206 The uneven floor

- **Oracle:** derived
- **Rule:** `heightfield(height, shape)` builds the floor: a square of side `2·half_extent`
  (20 m) centred on the origin, `cells` (640) squares a side, two triangles each, counter-
  clockwise seen from above. A vertex at `(x, z)` has `uv = (x, z) / tile` (one texture repeat
  every `tile` metres, default 2) and height `y = relief · (h(uv) − mean)`: `h` the height
  map's red sampled bilinearly with wrap-around at `uv` as the GPU samples a repeating texture
  (texel `i`'s centre at `u = (i + ½) / width`, rows from the top) after the map is halved to
  the power of two at or above the vertices per tile (so its detail cannot alias into
  spikes), `mean` that map's average, so the floor's average height is the scene's
  floor and a flat map gives a flat floor (`relief` default 0.15 m, 0 flat). Normals come from
  central differences of the heights (the neighbour one cell away, the edge's own height
  outside) and are unit length; without a height map the floor is flat. The floor is
  periodic: vertices a whole number of tiles apart in `x` or `z` have the same height.
  Particles still collide with the effect's own planes, not with the floor's relief.
- **Tests:** crates/simple_effects_editor/tests/it/floor.rs

### SFX-207 The floor in the editor

- **Oracle:** derived
- **Rule:** `FloorConfig { texture, tile, relief }` (`texture` none: the scenes' own flat
  floors) is a view setting: flags `--floor NAME|flat`, `--floor-tile M` (> 0),
  `--floor-relief M` (>= 0), `--textures-dir DIR`; `ctl view floor=NAME|flat|rescan
  floor_tile=M floor_relief=M` (`view` lists the sets as `floor`'s allowed values; `rescan`
  goes alone, as the sets are known only after it); the View
  tab's Floor row (the sets, tile, relief, rescan). `SetFloor` refuses a set the folder does
  not have, a tile that is not > 0 or a negative relief (nothing changes); `rescan` (and the
  start) lists the folder again (`TexturesFound`); a start `--floor NAME` waits for that list
  and is dropped with a message if the set is missing. View settings are not undo steps. The
  shell loads the set's maps, builds the images (SFX-205, repeating samplers, anisotropic
  filtering) and the floor (SFX-206, its tangents generated for the normal map) and shows it
  in the PBR scene (at its floor's height, y = −1.2) and the point-lit scene (y = 0) in place
  of their flat floors; the wire scene has none. A map that fails to load leaves the flat
  floors and says why; choosing another set or `flat` lets the old one's mesh and images go
  (the textured floors hold none). Maps load on the CPU only and are prepared on Bevy's async
  compute pool; a tile or relief change rebuilds the mesh once it has rested 6 frames. A
  `--frames` capture holds its count while the floor loads, at most `FLOOR_HOLD` (1200)
  frames, then captures without it and says so.
- **Tests:** crates/simple_effects_editor/tests/it/floor.rs, crates/simple_effects_editor/tests/it/control.rs, crates/simple_effects_editor/tests/it/config.rs, crates/simple_effects_editor/tests/it/wiring.rs, crates/simple_effects_editor/tests/it/gpu.rs

## The editor's ambient light and lamp (SE14)

### SFX-208 Ambient light and lamp as view settings

- **Oracle:** derived
- **Rule:** two view settings scale the lit scenes' own light, so an effect can be judged in
  dark surroundings (both 0: only the effect's own lights): `ambient` (× the ambient
  brightness, the app's own in the wire and PBR scenes, `POINT_AMBIENT` in the point-lit one,
  and × the PBR scene's environment light, its sky; default 1, 0..=100) and `lamp` (× each
  lit scene's main light: the point-lit scene's lamp, `POINT_LIGHT_LUMENS`, and the PBR
  scene's sun, `SUN_LUX`; default 1, 0..=10; at 0 the lamp's bulb is hidden too). Flags
  `--ambient X`, `--lamp X`; `ctl view ambient=X lamp=X`; the View tab's `ambient ×` and
  `lamp ×` sliders. `SetAmbient` and `SetLamp` refuse a negative, non-finite or too large
  value (nothing changes); they are not undo steps. The effect's own lights are not changed
  (`light ×` scales those). Leaving the point-lit scene gives the app its own ambient light
  back, times `ambient`.
- **Tests:** crates/simple_effects_editor/tests/it/model.rs, crates/simple_effects_editor/tests/it/config.rs, crates/simple_effects_editor/tests/it/control.rs, crates/simple_effects_editor/tests/it/wiring.rs

## Self-shadowing particles (SE15)

SE15 lets a lit emitter's particles shadow each other: a puff deep in a cloud, or on its far side
from the light, receives less of it, so smoke and clouds get depth instead of being lit evenly.
After NVIDIA's *Opacity Mapping* (2011) and Simon Green's *Volumetric Particle Shadows*: the
idea of accumulating the particles' opacity in a coarse volume and reading each particle's
transmittance from it; our own arithmetic and numbers, no code taken from either.

### SFX-209 The self-shadow option

- **Oracle:** derived
- **Rule:** `Appearance::self_shadow: Option<SelfShadow>` (default `None`, left out of files):
  `SelfShadow { density, light, cells }`. `density` (≥ 0, default 1) is the optical depth
  through one particle of alpha 1 along its middle, so one such particle lets `e^−density` of
  the light through (`density` 0: no shadow). `light: ShadowLight` is where the light comes
  from in the effect's space: `Direction(v)` (toward the light, normalised when used; a zero
  vector is straight up), the default `Direction((0, 1, 0))`, or `Point(p)` (a point light at
  `p`, e.g. the effect's own fire light). `cells` (8..=64, default 32) is the grid's cells per
  side. Parameters `<e>.self_shadow` (a structural toggle: on gives `SelfShadow::default()`),
  `<e>.self_shadow.density`, `<e>.self_shadow.light` (choice `direction`/`point`),
  `<e>.self_shadow.light.x|y|z` and `<e>.self_shadow.cells` (an integer clamped into 8..=64; a
  negative or non-finite density is refused), each with
  its doc entry; RON with `serde(default)`; the Rust export writes it when on. It shades only
  lit particles (`lit` above 0) and only quads (not mesh particles, not sizes in pixels).
- **Tests:** crates/simple_effects/tests/it/self_shadow.rs

### SFX-210 The shadow grid and each particle's transmittance

- **Oracle:** derived, property
- **Rule:** pure functions in `simple_effects::self_shadow`, which the GPU pass mirrors:
  - `grid_of(min, max, largest, cells)`: a cube of `cells` cells per side around the
    particles' centres' box grown by half the largest particle's size: cell size the largest of
    `(max(extent) + largest) / (cells − 2)`, `largest / MAX_SPAN` (`MAX_SPAN` = 4, so no
    particle spans more than about 4 cells) and `1e-3`, centred on the box.
  - `splat(grid, p, alpha, size)`: a particle's mass `m = alpha·(size/cell)²` (clamped to
    `0..=MAX_MASS`) shared among the cells its footprint covers (a cube `size/cell` cells wide,
    at least 1, at most `MAX_SPAN + 1`, centred on `p`), each by the part of the footprint it
    covers (the product of the three axes' overlaps), cells outside the grid dropped; each share
    in fixed point `floor(w·m·FIXED + ½)` (`FIXED` = 256) added as an integer, so the grid is
    the same whatever order the particles are added in. A ray through a particle's middle then
    meets about `density·alpha` of optical depth.
  - `march(mass, grid, light, density)`: per cell, from its centre toward the light in steps of
    half a cell (samples at `(k + ½)·½` cell), until the grid's edge or, for a point light, the
    light: optical depth `τ = Σ ½·density·mass(sample)` with `mass` read trilinearly (cell
    centres, outside 0) in units of `1/FIXED`; the cell's transmittance `e^−τ`.
  - `transmittance(t, grid, p)`: the cells' transmittances read trilinearly at `p` (clamped
    into the grid), clamped to `0..=1`.
  - `self_shadow(particles, light, shadow)` runs all four over a batch's live particles
    (position, alpha, size; live: a positive lifetime and a finite place, so the empty slots a
    GPU emitter's buffer holds below its count are left out) and gives each live one its
    transmittance, every other slot 1.
  Properties: with density 0 every particle receives 1; a particle's own mass shadows it about
  half its thickness, so a lone particle receives about `e^−density/2`; adding particles that
  leave the grid as it was (inside the box, no larger than the largest) never gives a particle
  more light (a particle far away grows the cells and thins the cloud); empty slots change
  nothing; more density gives less; a particle on the light's side of
  a cloud receives more than one on the far side; a point light inside a shell lights its
  inside; the result does not depend on the particles' order (bit for bit).
- **Tests:** crates/simple_effects/tests/it/self_shadow.rs

### SFX-211 The shadow pass and lit particles in it

- **Oracle:** derived (GPU readback), screenshot
- **Rule:** each draw whose quad emitter has `self_shadow` set has a shadow buffer (one `f32`
  per slot, 1 when made) at the base material's binding 93 (its `self_shadow` flag on); others
  bind a shared buffer of ones. The pass runs only for draws `shades` (SFX-209) accepts; for the
  others the buffer stays 1.
  Every frame, after the GPU emitters' step and sort (SFX-151, SFX-188) and before the cameras
  draw, a compute pass (`self_shadow.wesl`) per self-shadowing draw finds its live particles'
  box (atomic min/max of their centres), splats them, marches the grid toward the light (the
  effect's `light` through its global transform) and writes each drawn slot's transmittance
  into the shadow buffer, the same as `self_shadow` within 1e-3 (the grid's integer shares can
  differ by rounding where the GPU's division or fused arithmetic lands on a half). CPU and GPU
  emitters alike. A draw that stops being shaded (made unlit, sized in pixels) gets its buffer
  back to ones. A lit particle's fragment then receives
  `full − (1 − T)·direct`: the direct light of the scene's lights (`particle_light_along`
  without the indirect light) times its transmittance `T`, the ambient and environment light
  unchanged; the `six_way` look scales its six directions' direct light by `T` the same way.
  Limits: one light direction shades every light's direct part alike; a particle reads `T` at
  its centre; a custom fragment shader that lights with `particle_light_along` itself must
  apply `in.shadow` itself; without compute shaders the buffer stays 1 (unshadowed). Property
  (GPU image test): a cloud lit from above with self-shadow is darker than without, its lower
  part darkened much more than its top.
- **Tests:** crates/bevy_simple_effects/tests/it/gpu_sim.rs, crates/bevy_simple_effects/tests/it/gpu.rs, crates/simple_effects_editor/tests/it/wiring.rs

## Mixed-resolution edges (SE16)

SE16 redraws the pixels of a low-resolution draw (SFX-179) where the upsample cannot be trusted,
at full resolution (GPU Gems 3 ch. 23, *High-Speed, Off-Screen Particles*, "mixed-resolution
rendering"; our own implementation): smoke no longer shows blocky edges along geometry, and a
thin object in front of it hides it again.

### SFX-212 Edge pixels

- **Oracle:** derived
- **Rule:** `simple_effects::low_res::is_edge(full, low, threshold)` (pure): a full-resolution
  pixel is an edge when any of the four low-resolution depths around it is farther than
  `threshold·max(full, 1e-6)` from its own, exactly when `upsample_weights` does not blend
  bilinearly. The shaders compute the same.
- **Tests:** crates/simple_effects/tests/it/low_res.rs

### SFX-213 Edges redrawn at full resolution

- **Oracle:** screenshot (GPU image test)
- **Rule:** amends SFX-179. After a layer's low-resolution draws, a fullscreen pass writes a
  full-resolution depth target over the camera's viewport: an edge pixel (SFX-212) keeps the
  prepass's depth, any other pixel the nearest depth (1, reverse Z), so no particle passes the
  depth test there; the layer's items are drawn again, with the camera's pipelines, into a
  full-resolution colour target (cleared transparent) over that depth; the composite takes that
  target's colour at edge pixels and the upsample elsewhere. So only edge pixels pay full-size
  fragments. Properties (GPU test): a foreground bar about a pixel and a half wide hides the smoke
  behind it at half and a quarter size (every one of its pixels as at full size; the smoke
  showed through before), and along a wall's edge the half and quarter images stay within a
  mean difference of 3 and 5 of 255 of the full-size one.
- **Tests:** crates/bevy_simple_effects/tests/it/gpu.rs

## Moving obstacles (SE4d-a)

SE4d-a lets shapes the game moves (a hand, a ship, a physics body) push an emitter's particles
out of their way and drag them along in their wake: flames part around something moving through
them and close behind it. The particles stay the core's (deterministic given the obstacles);
the adapter feeds each instance the obstacles near it, from an `EffectObstacle` component, with
an Avian body's own velocity when the `avian` feature is on (the user's decision, 2026-11-24:
Avian, as flx uses). The editor has a test body to judge it.

### SFX-214 Obstacles an instance is given

- **Oracle:** derived
- **Rule:** `simple_effects::obstacle::Obstacle { shape, velocity }`, the shape a
  `Sphere { center, radius }` or a `Capsule { a, b, radius }` (the points within `radius` of
  the segment), all in the world. `EffectInstance::set_obstacles(list)` holds up to
  `MAX_OBSTACLES` = 8 of them (more left out; only obstacles whose numbers are all finite, the
  radius not negative) for the following updates until set again, through `restart` and a
  `set_def` that starts afresh (an instance starts with none); they act in the order given. A `Local` emitter's particles meet
  them through the inverse of the instance's transform (`Obstacle::through`: points moved,
  velocity turned and scaled, radius times the largest scale). `distance(o, p)` is the signed
  distance to the surface (negative inside) and the direction out (up on the segment itself).
- **Tests:** crates/simple_effects/tests/it/obstacles.rs

### SFX-215 How an emitter's particles react

- **Oracle:** derived, property
- **Rule:** `EmitterDef::obstacles: Option<ObstacleResponse { push, drag, reach }>` (default
  `None`: particles pass through; left out of files; `Some(ObstacleResponse::default())` is
  push 1, drag 4/s, reach 0.3). Each step, after the move, the planes and the kill regions
  (SFX-094, SFX-180: also after a closed emitter's flow), each obstacle in turn acts on each
  particle (`obstacle_move`): inside it (`d < 0`) the particle moves `push` (clamped to 0..1)
  of the way out to the surface and loses `push` of its velocity into the obstacle, relative to
  the obstacle's velocity; within `reach` of the surface or inside, its velocity approaches the
  obstacle's, `v += (u − v)·(1 − e^(−drag·w·dt))`, `w` 1 inside and at the surface falling
  linearly to 0 at `reach`. A non-finite distance changes nothing; a non-finite `push`, `drag`
  or `reach` acts as 0 (`ObstacleResponse::finite`, on the CPU and the GPU alike). Parameters `<e>.obstacles`
  (a structural toggle: its numbers appear; on gives the default), `<e>.obstacles.push|drag|reach` with
  their docs; codegen writes it when on. GPU emitters do the same in their step (`simulate.wesl`,
  the step's obstacles in the pool's space; SFX-151). While obstacles act, a GPU emitter's
  box is not given (its draw is not culled, SFX-175), nor afterwards until every particle that
  was live while they acted has died. Properties: push 1 leaves no particle
  inside; a particle far from every obstacle is unchanged bit for bit; with no obstacles or no
  response the update is bit for bit as before; the drag never overshoots the obstacle's
  velocity.
- **Tests:** crates/simple_effects/tests/it/obstacles.rs, crates/bevy_simple_effects/tests/it/gpu_sim.rs

### SFX-216 Obstacles in Bevy

- **Oracle:** derived
- **Rule:** `EffectObstacle { shape: ObstacleShape3d::Sphere { radius } | Capsule { half_length,
  radius } }` (a capsule along the entity's local Y) on any entity with a `GlobalTransform`
  makes it an obstacle, its velocity the change of its translation over the frame's delta
  (zero the first frame) or, with the `avian` feature, its `LinearVelocity` when it has one.
  Each frame, before the effects update, every effect's instance gets the obstacles whose
  shapes come within `OBSTACLE_REACH` (4 units) of its origin plus its emitters' largest
  `reach`, nearest first, at most 8 (ties by entity). The adapter's `avian` cargo feature
  (off by default) depends on `avian3d` 0.8 without its default features.
- **Tests:** crates/bevy_simple_effects/tests/it/obstacles.rs

### SFX-217 The editor's test body

- **Oracle:** derived, screenshot
- **Rule:** a view setting `body` moves an obstacle sphere through the effect: `off` (the
  default), `sweep` (back and forth along X through the effect's origin, ±2.5 units, at
  `body_speed`), `orbit` (a circle of radius 1 around the origin's vertical axis at
  `body_speed`), `drop` (with the `avian` feature: an Avian dynamic ball dropped from 3 units
  above the origin onto the scene's floor, dropped again every 4 s);
  `body_size` its radius (default 0.3, 0.05..=2), `body_speed` (default 1.5 units/s,
  0..=20). Flags `--body MODE`, `--body-speed X`, `--body-size X`; `ctl view body=… body_speed=…
  body_size=…`; the View tab's Body row. The body is drawn (a grey sphere) and is an
  `EffectObstacle`. `SetBody*` actions refuse a bad value and change nothing; they are not
  undo steps. Without the `avian` feature `drop` is refused.
- **Tests:** crates/simple_effects_editor/tests/it/model.rs, crates/simple_effects_editor/tests/it/config.rs, crates/simple_effects_editor/tests/it/control.rs, crates/simple_effects_editor/tests/it/gpu.rs

## Particles as physics bodies (SE4d-c)

SE4d-c makes each particle of an emitter that opts in a body of its own in the physics world
(the user, 2026-11-24: "each mote should be a physics thing and they should not be grouped …
the option as alternative that all particles have body"): the motes of a dust cloud bounce off
a ball and off each other one by one, where obstacles (SE4d-a) move them as a group. The core
stays engine-free: it keeps the particles (emission, ages, colours, the fields' forces on their
velocity) and lets its caller move them; the adapter's `avian` feature makes the bodies. One
body per particle costs physics time, so it suits emitters of a few hundred particles.

### SFX-218 The bodies option

- **Oracle:** derived
- **Rule:** `EmitterDef::bodies: Option<ParticleBodies { radius, restitution, friction,
  each_other }>` (default `None`; left out of files; `ParticleBodies::default()` is radius 0.03
  units, restitution 0.5, friction 0.3, each_other true): each particle a sphere of `radius`
  that bounces (`restitution`, 0..=1) and slides (`friction`, >= 0) and, with `each_other`,
  collides with the emitter's other particles and every other effect's. Parameters
  `<e>.bodies` (a structural toggle: on gives the default), `<e>.bodies.radius` (at least `MIN_BODY_RADIUS` = 0.0001),
  `<e>.bodies.restitution` (0..=1), `<e>.bodies.friction` (>= 0), `<e>.bodies.each_other` (a
  toggle) with their docs; codegen writes it when on. An emitter with bodies stays on the CPU
  (`gpu::Unsupported::Bodies`, "particles as physics bodies", SFX-146).
- **Tests:** crates/simple_effects/tests/it/bodies.rs

### SFX-219 Particles the caller moves

- **Oracle:** derived, property
- **Rule:** every particle of a pool has an id (`ParticlePool::id`): the pool's count of the
  particles pushed before it (from 0, never reused while the pool lives), so ids ascend in the
  pool's order. `EffectInstance::set_bodies(on)` (off when made; `restart` keeps it) hands the
  motion of the particles of emitters with `bodies` to the caller: their steps change their
  velocity by the fields as before (a closed emitter's flow too) and age them, the kill regions
  and dust fields still kill them, but their positions stay, and planes and obstacles do not act
  (the physics world collides them). `EffectInstance::bodies(e)` lists such an emitter's live
  particles as `(id, position, velocity)` in the world (through the instance's transform of the
  last update for a `Local` emitter), oldest first; empty for other emitters or with bodies off.
  `EffectInstance::move_bodies(e, moved)` sets the particles with those ids to world positions
  and velocities (into the emitter's space), ignores ids not live, and returns how many it set.
  With bodies off, or for emitters without `bodies`, an update is bit for bit as before.
- **Tests:** crates/simple_effects/tests/it/bodies.rs

### SFX-220 Avian bodies in Bevy

- **Oracle:** derived
- **Rule:** with the adapter's `avian` feature and Avian's physics in the app (its `Time<Physics>`
  resource), every effect's instance has bodies on. Each frame, before the effects update, each
  particle body's Avian `Position` and `LinearVelocity` go back to its particle
  (`move_bodies`); after the update, each live particle of an emitter with `bodies` has exactly
  one entity `ParticleBody { effect, emitter, id }` (`ParticleBodyOf(effect)`, despawned with
  the effect) with `RigidBody::Dynamic`, `Collider::sphere(radius)`, its `Restitution` and
  `Friction`, `GravityScale(0)` (its fields are its gravity), rotation locked, in
  `PARTICLE_LAYER` (filtering it out unless `each_other`), made at its particle's place with its
  velocity the frame it is born, its `LinearVelocity` set to its particle's each frame, and
  despawned the frame its particle dies or its emitter loses `bodies`. Without the feature or
  without Avian's physics, the particles move as without bodies.
- **Tests:** crates/bevy_simple_effects/tests/it/bodies.rs

### SFX-221 The test body against particle bodies

- **Oracle:** derived, screenshot
- **Rule:** with the editor's `avian` feature the test body (SFX-217) is an Avian body in every
  mode: `sweep` and `orbit` a kinematic sphere collider moved along its path with its path's
  velocity as its `LinearVelocity`, `drop` the dynamic ball as before; and the shown scene's
  floor (at its floor height: 0 in the point scene, −1.2 in the others) is a static Avian
  half-space, so the ball and particle bodies land on it. The path's velocity is
  `model::body::velocity` (the change of `place` over time). `ctl set <e>.bodies=1` on `dust_motes`
  makes each mote bounce off the body on its own.
- **Tests:** crates/simple_effects_editor/tests/it/model.rs, crates/simple_effects_editor/tests/it/gpu.rs

## Jittered, branching beams (SE20)

SE20 makes a beam (SFX-184) crackle: its joints between its two ends are thrown sideways by a
seeded noise chosen anew at a flicker rate, with an optional slow wander, and shorter, thinner,
dimmer branches fork off it at seeded joints (lightning, arcs, tethers). Everything is the
core's arithmetic on the CPU (`simple_effects::beam`, pure), from the instance's seed, the
effect's age and the joints' indices; the shader only learns where a band ends (SFX-225). Off by
default: a beam without the option is bit for bit SFX-184's.

### SFX-222 The jitter's noise

- **Oracle:** derived, property
- **Rule:** `beam::hash(seed, a, b, c)` is `hash_u32(seed ^ hash_u32(a ^ hash_u32(b ^
  hash_u32(c))))` (`rng::hash_u32`); `unit(h) = (h >> 8) / 2²⁴`, in `[0, 1)`. `beam::disc(h)`
  is a point of the unit disc: with `x = 2·unit(h) − 1`, `y = 2·unit(hash_u32(h ^ 0x9e37_79b9))
  − 1`, `m = max(|x|, |y|)` and `l = √(x² + y²)`, it is `(x, y)·m / l` (zero when `l = 0`), so
  its length is `m ≤ 1`. `beam::tick(time, flicker)` is the flicker's index `⌊time·flicker⌋`
  (as a `u32`; `0` when `flicker ≤ 0` or the product is not a positive finite number).
  `beam::envelope(i, n, taper)` is how much of the displacement joint `i` of `n` segments
  takes: `0` at both ends (`i = 0`, `i ≥ n`); else, with `u = i / n`, `1` for `taper ≤ 0` and
  `min(min(u, 1 − u) / taper, 1)` otherwise (the share of the length, from each end, over which
  the displacement grows to its full size). `beam::crackle(seed, strip, tick, joint)` is
  `disc(hash(seed ^ 0x6a09_e667, strip, tick, joint))`: one point per strip, tick and joint.
  `beam::wander(seed, strip, x, t)` is value noise over a lattice of such points: with `ix =
  ⌊x⌋`, `it = ⌊t⌋` (as `i32`, wrapping to `u32`) and the fractions' `smoothstep` weights `wx`,
  `wt`, the corners `c(i, j) = disc(hash(seed ^ 0xbb67_ae85, strip, ix + i, it + j))` blended
  `mix(mix(c00, c10, wx), mix(c01, c11, wx), wt)`; a blend of points of the disc, so in it;
  continuous in `x` and `t`, a corner's own point on the lattice. `beam::offset(jitter, seed,
  strip, time, i, n, length)` is joint `i`'s displacement in the plane across its line:
  `envelope(i, n, taper) · (amplitude · crackle(seed, strip, tick(time, flicker), i) + wander ·
  wander(seed, strip, (length·i/n) / wander_scale, time·wander_speed))`, the wander's term
  only with `wander > 0` and `wander_scale > 0`; never longer than `amplitude + wander`. The
  numbers are `BeamJitter::sane`'s: a non-finite one `0`, `amplitude`, `flicker`, `wander`,
  `wander_scale` not below `0`, `taper` in `0..=1`.
- **Tests:** crates/simple_effects/tests/it/beams.rs

### SFX-223 A jittered beam's joints

- **Oracle:** derived, property
- **Rule:** `EmitterDef::beam_jitter: Option<BeamJitter { amplitude, flicker, taper, wander,
  wander_scale, wander_speed, seed, branches }>` (`None` by default and left out of files; `Some`
  default: `amplitude` 0.3 units, `flicker` 20 per second, `taper` 0.25, `wander` 0 units,
  `wander_scale` 2 units a bend, `wander_speed` 0.5 bends a second, `seed` 0, no branches) matters only for
  a ribbon emitter whose strip is a beam (SFX-184). `beam::line(jitter, seed, strip, time, a,
  b, n)` (pure) is the `n + 1` joints of a line from `a` to `b`: joint `i` at `a + (b − a)·i/n
  + u·o.x + v·o.y` (the first `a` and the last `b` themselves) with `o = beam::offset(…, i, n, |b − a|)` (SFX-222) and `(u, v)` =
  `beam::basis(b − a)`, two unit vectors across the line and each other: with `d` the line's
  unit direction and `P = beam::POLE = (0.36, 0.48, 0.8)`, `u = normalize(d × P)` and `v = d ×
  u`, so the frame turns smoothly with the direction (a swaying beam whose end moves does not
  snap) except through `±P`, where (`|d × P|² < 10⁻¹²`) it is `Vec3::any_orthonormal_pair`
  of `d`; both zero for a line of no length, which is not displaced. So both ends stay where they are, every joint moves only across the line, by
  at most `(amplitude + wander) · envelope`, and the joints are the same for the same numbers.
  With `flicker > 0` and a still wander (`wander` or `wander_speed` 0) they change only when
  `tick` does; with `flicker` 0 and a still wander never. A beam emitter with the option packs
  `beam::joints(jitter, seed, time, origin, to, segments, capacity)`: its line from `origin`
  (its offset) to `to` with `segments` capped as in SFX-184, strip 0, in the instance's local
  space (amplitudes in its units; each joint then through the instance's transform, as a
  `Local` emitter's particles are, a world emitter's too), `seed` = `beam::seed(s, own)` =
  `hash_u32(s ^ hash_u32(own ^ 0x3c6e_f372))` of the instance's seed folded to 32 bits and the
  jitter's own `seed` (so two emitters of an effect with the same seed, beam and numbers take
  the same shape, a core and its glow; another seed another), `time` the effect's age after
  the update; laid from `to` to the origin, age
  0, lifetime 1, seeds 0, 1, … as before. Same definition, seed, inputs and steps: bit-identical
  joints (SFX-012). Without the option the batch is SFX-184's bit for bit.
- **Tests:** crates/simple_effects/tests/it/beams.rs

### SFX-224 Branches off a jittered beam

- **Oracle:** derived, property
- **Rule:** `BeamJitter::branches: BeamBranches { count, length, angle, segments, width,
  brightness }` (default `count` 0: none; `length` 0.3 of the beam's, `angle` 30°, `segments` 6,
  `width` 0.5, `brightness` 0.5; `BeamBranches::sane`: non-finite numbers `0`, `length` in
  `0..=1`, `width` and `brightness` not below `0`). After the main line's joints
  `beam::joints` adds `count` side strips, branch `b` (from 0) as strip `s = b + 1`, each
  chosen from `h(k) = hash(seed ^ 0xa54f_f53a, s, tick, k)` (so anew at every flicker tick, and
  fixed with `flicker` 0): its root is the main line's displaced joint `1 + h(0) mod (n − 1)`
  counted from the origin (never an end; `n` the main line's segments); its length `L · length
  · (0.5 + 0.5·unit(h(1)))` (`L` the beam's straight length: between half and all of `length`
  of it); its direction the beam's turned by `angle` degrees toward a seeded side, `d·cos(angle)
  + p·sin(angle)` with `p` the unit vector along `u·q.x + v·q.y`, `q = disc(h(2))` (`u` when
  `q` is zero); its `segments + 1` joints are `beam::line` from its root to `root + direction ·
  length` with the beam's jitter as strip `s` (its own root and tip not displaced), laid tip
  first, so its root is its source (`Strip` 0 there, SFX-183). No branches with `count` 0,
  `segments` 0, a `length` of 0, a beam of fewer than 2 segments or of no length. All joints fit
  the emitter's capacity: the branches are added in order while one fits whole. A joint's seed
  is its index in the batch; a branch joint's size is the emitter's size (at its `Strip`) times
  `width`, its colour's alpha times `brightness`. The last joint of every strip that another
  follows carries a cut (SFX-225), so the strips are separate bands of one draw.
- **Tests:** crates/simple_effects/tests/it/beams.rs

### SFX-225 Cuts: separate bands in one ribbon draw

- **Oracle:** derived, property, screenshot
- **Rule:** `ribbon::linked_cut(p, cut, j, max_link)` is `ribbon::linked` (SFX-123) and joint
  `j` not cut (`cut[j]`, `false` beyond the slice); `ribbon::corner_cut` and
  `ribbon::strip_cut` are `corner` (SFX-123) and `strip` (SFX-183) with that link, so a cut
  collapses the segment after its joint, ends the band's direction there and ends a run of
  `Strip`; with no cuts they are `linked`, `corner` and `strip` exactly. A ribbon batch's last
  `vec4` is `(s, d, cut, 0)`: `cut` `1` for a cut joint, else `0` (only SFX-224's strips set
  it). The vertex shader's `ribbon_linked` (`particle.wesl`) reads it (`> 0.5`: not joined to
  the next), so a jittered beam and its branches are drawn by the emitter's one draw; the
  editor's overdraw estimate (`cost::overdraw`) leaves a cut segment out. Drawn offscreen, a
  jittered beam leaves its line between its fixed ends, and nothing is drawn between the
  beam's origin and the first branch's tip.
- **Tests:** crates/simple_effects/tests/it/beams.rs, crates/bevy_simple_effects/tests/it/gpu.rs, crates/simple_effects_editor/tests/it/authoring_ctl.rs

### SFX-226 The jitter's parameters, files and code

- **Oracle:** derived
- **Rule:** a beam emitter (`<e>.strip` = `beam`) lists `<e>.strip.jitter` (a toggle,
  structural: on makes `Some(BeamJitter::default())`, off `None`) and, while on,
  `.strip.jitter.amplitude` (`0..2`, refused below 0), `.flicker` (`0..60`, refused below 0),
  `.taper` (`0..0.5`, refused outside `0..=1`), `.wander` (`0..2`, refused below 0),
  `.wander_scale` (`0.1..10`, refused below 0), `.wander_speed` (`0..5`), `.seed` (`0..64`),
  `.strip.jitter.branches.count` (`0..16`), `.branches.length` (`0..1`, refused outside),
  `.branches.angle` (`0..90`), `.branches.segments` (`1..32`), `.branches.width` and
  `.branches.brightness` (`0..1`, refused below 0), each with its `doc` entry (title,
  description, unit); the numbers are animatable (SFX-165, as every `strip.` number). A refused
  value changes nothing. RON writes `beam_jitter: Some(BeamJitter(…))` only when set (every
  field optional when read: a file without it, or with some of its numbers, reads the
  defaults); `codegen` writes `beam_jitter: Some(BeamJitter { …, seed, branches: BeamBranches { … }
  })`. The editor's Effect window and `ctl set` edit them through `EditorAction::SetParam` as
  any parameter (undoable, all or none): each reaches the running instance at its path and
  nowhere else and changes what it packs, and undo restores it. Switching `<e>.strip` to
  another kind takes the jitter away (`None`), so no emitter keeps a jitter its list does not
  show; a file's jitter on an emitter that is no ribbon beam is kept as read and does nothing.
- **Tests:** crates/simple_effects/tests/it/beams.rs, crates/simple_effects_editor/tests/it/control.rs, crates/simple_effects_editor/tests/it/wiring.rs

## Prewarm (SE21)

SE21 lets a looping effect start at its steady state instead of empty: rain already in the
air, snow already on the ground, a fountain already running. `EffectDef::prewarm` is the time
the effect has already played when it starts; a fresh instance's first update plays that time
first, with the steps, seed and inputs a normal run would have had, so the start is exactly a
later moment of the same run (deterministic, SFX-012). Off by default (`0`): an effect without
it runs bit for bit as before.

### SFX-227 A prewarmed effect starts as if it had already played

- **Oracle:** derived, property
- **Rule:** `EffectDef::prewarm: f32` is seconds (`0` by default; `EffectDef::prewarm(seconds)`
  sets it). `prewarm_steps(seconds)` is `round(seconds / PREWARM_STEP)` with `PREWARM_STEP` =
  `1/60` s (a frame at 60 a second, the step of the editor's seek, SFX-140), at most
  `MAX_PREWARM_STEPS` = 600 (10 s: a longer prewarm plays these, so no prewarm costs more than
  600 updates); `0` for a time that is not positive (a NaN too). `EffectDef::prewarm_steps()`
  is that of its `prewarm`, and `0` when the effect has a `duration`: a one-shot starts at its
  start, whatever its prewarm (to look into it later is a seek). The first `update(dt, inputs,
  transform)` of a fresh instance (`EffectInstance::new`, `restart`, a `set_def` that starts
  afresh, SFX-026) whose running definition (SFX-067: with its controls baked in) has `n > 0`
  steps first plays `n` updates of `PREWARM_STEP` seconds with these `inputs`, standing at
  this `transform`, and then the update by `dt` itself. So its particles, generators, owed
  fractions, batches, lights and a trail's records are, bit for bit, those of an instance of
  the same definition and seed without the prewarm after `n` updates `(1/60, inputs,
  transform)` and one `(dt, inputs, transform)`, and they stay so, update for update, whatever
  comes after (an emitter simulated on the GPU holds slots instead: SFX-229). `age()` counts the prewarm (that instance's age: `n` times `1/60` added up,
  then `dt`): what `Input::NodeAge`, the bursts' times and animations read, so a burst timed
  within the prewarm has fired and is not fired again, a repeating burst goes on in its
  phase, and the child emitters (SFX-141) have spawned as in that run. `elapsed()` is the
  seconds of the caller's updates alone (their `dt`s added up; without a prewarm `age()` bit
  for bit). That first update `flashed()` (SFX-101). A prewarm is played once, at the start:
  no later update, no `set_def` that keeps the particles (also one that changes `prewarm`;
  the new value counts at the next start) and no emitter switched on plays one. With `n = 0`
  nothing differs from an instance without the field, bit for bit.
- **Tests:** crates/simple_effects/tests/it/prewarm.rs

### SFX-228 What a prewarm does not do

- **Oracle:** derived
- **Rule:** The prewarm's steps report nothing: after the first update `events()` (SFX-189)
  and `effect_spawns()` (SFX-191) hold what the update by `dt` itself made, as that update of
  the run SFX-227 names does (none with `dt = 0`); a birth, death or burst within the prewarm
  is not reported and spawns no effect, while each spawn rule's count of the events it
  followed (its `every`) goes on from the prewarm's, as in that run. What the game gives the
  instance for the present does not act in the steps: its moving obstacles (`set_obstacles`,
  SFX-214) are left out of them (they act from the update by `dt` on, and stay set), and with
  `set_bodies(true)` (SFX-219) the core still moves the particles of the emitters with bodies
  through the steps itself (their fields, planes and kill regions act as with bodies off);
  from the update by `dt` on they are the caller's, and `bodies(e)` lists them where the
  prewarm left them. So the instance is the one of SFX-227's run played without obstacles and
  with bodies off through the `n` steps, and with them from then on, bit for bit.
- **Tests:** crates/simple_effects/tests/it/prewarm.rs

### SFX-229 A prewarmed emitter on the GPU

- **Oracle:** derived, property
- **Rule:** With a backend (`set_gpu(true)` before the first update) an emitter simulated on
  the GPU (SFX-146) is prewarmed in one of two ways. `gpu::steady(def)` says which: no
  animation drives the emitter (SFX-165) and none of its table rows reads the effect's age
  (SFX-149), so nothing its step reads but the time changes from one step of the prewarm to
  the next (the effect stands still with the same inputs).
  **Steady: the GPU plays the prewarm.** The core keeps the emitter's slots from the prewarm's
  first step (which adopts as any first update, SFX-148), ages and frees them through the
  steps and draws every birth from its generator as on the CPU, but holds the births back.
  The first update's `gpu_frame(e)` has `reset` and, before the update's own births, one spawn
  per particle of the prewarm that still holds its slot (none whose lifetime has ended, none
  whose slot a later particle took: no slot twice), in birth order: the particle as it was at
  the end of the step it was born in (what its CPU twin, the same definition with `simulation:
  Cpu`, held then, bit for bit) with `Spawn::replay = n − k + 1` for a birth in step `k` of
  `n`; the update's own births follow with `replay = 0`, as the twin holds them. That frame's
  `Step::replay_dt` is `PREWARM_STEP` and `Step::replay_time` the age after the prewarm (both
  `0` in every frame without such records). The compute pass plays a record with `replay = r >
  0` through the `r − 1` steps of the prewarm after its birth, step `j` (from 0) of
  `replay_dt` seconds at the effect's age `gpu::replay_step_time(replay_time, replay_dt, r,
  j)` = `replay_time − (r − 2 − j)·replay_dt` (the twin's age after that step, to within
  rounding; the last is `replay_time` itself), without the
  obstacles (SFX-228), and then through the update's own step (its `dt` at its age, with the
  obstacles; none for `dt = 0`): `step_particles` (SFX-010) repeated as the twin's updates
  did, ended when the particle's age reaches its lifetime (an empty slot). Records that wait
  for the pipeline (SFX-151) keep the replay numbers of their own frame. This prewarm costs
  the CPU its births and its slots' ages only, however many particles the GPU plays.
  **Not steady: the CPU plays it.** The core moves the emitter's particles through the `n`
  steps and the update by `dt` exactly as its CPU twin's, and that first update hands them
  over as any emitter's that holds particles (SFX-148): `reset`, one spawn per particle the
  twin holds after the same update, in its order, particle `i` in slot `i`, bit for bit the
  twin's, `replay = 0`.
  Either way the slots hold the particles' ages and the pool is empty after the first update;
  from then on it is a GPU emitter as any other (its slots free as the twin's particles die of
  age, its box is SFX-175's from where its particles were born or handed over). In the adapter
  the compute pass therefore holds, after the effect's first frame and after later ones, what
  the CPU twin holds, particle by particle within SFX-151's tolerances.
- **Tests:** crates/simple_effects/tests/it/prewarm.rs, crates/bevy_simple_effects/tests/it/gpu_sim.rs

### SFX-230 The prewarm's parameter, files, code and the editor

- **Oracle:** derived
- **Rule:** `effect.prewarm` is a parameter (SFX-023) after `effect.duration`: a float, `0..10`
  s, refused below 0 and when not finite (a refused value changes nothing), with its `doc`
  entry (title, description, unit). `param::validate` reports a negative `prewarm` at
  `effect.prewarm`. RON writes `prewarm: N` only when it is not `0`; a file without it reads
  `0` (every older file reads as before). `codegen` writes `prewarm: N,` only when it is not
  `0` (`..Default::default()` fills it otherwise). A control (SFX-066) may target it. The
  editor's Effect window and `ctl set effect.prewarm N` edit it through
  `EditorAction::SetParam` as any parameter (undoable, all or none); the running instance
  takes the definition keeping its particles (SFX-026), and the prewarm shows at the effect's
  next start: `restart` builds a fresh instance, which plays it, and a seek (SFX-140) plays a
  fresh instance, whose first step plays it, so `seek T` shows the prewarmed effect `T`
  seconds after its start. A seek that plays no step (`seek 0`) shows the start itself in the
  frame it is made: the fresh instance after an update of no time at its place then, with the
  app's backend (amending SFX-140, whose instance had not started until the next frame). The
  editor's time is `elapsed()`: the Effect window's seek slider (`ViewStats::elapsed`), the
  `age` of `status` and `particles`, and the moment a seek takes the motion path's clock to;
  what shows a curve's input stays the effect's age (`ViewStats::age`: the curve editor's
  marker, the Particles window); `ui::view_times(instance)` is the pair.
- **Tests:** crates/simple_effects/tests/it/prewarm.rs, crates/simple_effects_editor/tests/it/control.rs, crates/simple_effects_editor/tests/it/shell.rs, crates/simple_effects_editor/tests/it/ui_wiring.rs, crates/simple_effects_editor/tests/it/control_tcp.rs

### SFX-231 A prewarmed effect is full on its first frame; the presets

- **Oracle:** derived, property
- **Rule:** In the adapter a `ParticleEffect` whose definition has a prewarm holds, after the
  app's first update with it, the particles of SFX-227's run at its place and inputs (its
  draws' `live` counts are those), and a restart (the component inserted again) plays the
  prewarm again. The shipped presets that loop and start empty (or, `dust_motes`, with every
  mote newborn and still invisible) have one, long enough
  that their first frame holds at least 0.85 of the particles they hold 10 s later (on the
  CPU, at full intensity): `rain` 2 s, `snow` 9 s, `falling_leaves` 10 s, `fountain` 3 s,
  `water_spray` 3.5 s, `dust_motes` 10 s. No preset with a `duration` has one. Amended by
  SFX-246 (EP14): its four looping presets have one too.
  Amended by SFX-247 (EP15): so do `warp_tunnel` (5 s) and `cloak_shimmer` (3.5 s).
  Amended by SFX-248 (EP10): so do `stunned` (1.5 s), `buff_aura` (3.5 s) and `debuff_aura`
  (3.5 s); the pack's other three (`burning`, `poisoned`, `frozen`) loop and have none: they
  start as the status sets in.
  Amended by SFX-249 (EP11): so do `torch_candle` (1.6 s), `fireflies` (7.5 s), `steam_vent`
  (6.2 s: one interval and 1.2 s, so it starts in mid-burst), `lava_embers` (6.5 s),
  `underwater_bubbles` (4 s, following its `depth`) and `marker_column` (2.75 s).
  Amended by SFX-261 (EP18): so do `grinding_sparks` (2 s) and `proximity_mine` (2 s); the
  pack's `disc_projectile` loops and has none: it flies, and its trail starts at its spawn.
  Amended by SFX-262 (EP19): so do `fire_line` (2 s) and `toxic_cloud` (4.5 s), the pack's
  two loops.
  Amended by SFX-263 (EP20): so do `area_telegraph` (1 s), `jump_pad` (2 s), `teleporter_pad`,
  `item_pedestal` and `kill_zone_wall` (3 s each), the pack's five loops; its `launch_burst` is
  a one-shot.
  Amended by SE24 (SFX-261): so does `orbit_discs` (1.8 s, a turn and an eighth of its discs).
- **Tests:** crates/bevy_simple_effects/tests/it/headless.rs, crates/bevy_simple_effects/tests/it/preset_files.rs

## Per-instance controls and target points (SE22)

Until SE22 a named control (SFX-066) belonged to the definition: every instance of
`bullet_impact` had the same `surface`, every `heal_levelup` the same colour, and a game that
wanted two registered a copy of the effect per variant. A beam's far end, a field's centre and
an emitter's offset were vectors of the definition too, so an arc reached a moving target only
by turning and scaling its entity. SE22 gives each instance its own control values (by name;
unset ones keep the definition's) and up to four target points in the world that a definition
can let its vectors follow. Both are opt-in: an instance without values and a definition
without follows run bit for bit as before, and old files read the same.

### SFX-232 An instance's own control values

- **Oracle:** derived, property
- **Rule:** `quick::ControlValues` holds values by control name, in name order: `ControlValue::
  Slider(f32)` or `Color(Vec3)` (linear RGB), compared by their bits (`slider`, `color`, `set`,
  `remove`, `get`, `iter`). `quick::with_values(def, values)` is `def` with each named control's
  `value` replaced: a slider's clamped into its `min..=max`, a colour's components into
  `quick::bounds::COLOR`; the control's default, range and targets stay. A value does nothing,
  and `quick::value_issues(def, values)` reports it (`ControlIssue { name, kind }`), when no
  control has its name (`Unknown`), when it is a colour for a slider or a number for a colour
  (`WrongKind`), or when it is not finite (`NotFinite`); the control then keeps the
  definition's value. `with_values` is `None` when no control's value changes (no values, only
  reported ones, or each equal to the definition's bit for bit). An instance made by
  `EffectInstance::with_controls(def, seed, values)` keeps `def` as given (`def()`, shared), its
  `values` (`controls()`) and runs (`running()`, SFX-067) the bake of `with_values(def,
  values)`; when that is `None` exactly what `EffectInstance::new(def, seed)` runs (`new` is
  `with_controls` without values). So it is, bit for bit and update for update, the instance
  of the same seed of a definition whose controls hold those (clamped) values (`param::set` of
  `control.<name>`, SFX-066): particles, generators, batches, lights, events and effect
  spawns; and without values the instance of before SE22. Two instances of one definition
  with different values run at once, each as its own definition would. Amended by SE30: the
  values it runs are `quick::varied(def, seed, values)` (SFX-274, SFX-275), the given ones
  when no control has a spread or the values are `exact`.
- **Tests:** crates/simple_effects/tests/it/overrides.rs

### SFX-233 An instance's values change while it runs

- **Oracle:** derived
- **Rule:** `EffectInstance::set_controls(values)` with the values it has (bit for bit) does
  nothing and returns `true`: no bake, and the next update does not flash for it (SFX-101).
  With other values the instance runs the bake of `with_values(def(), values)` from its next
  update, exactly as `set_def` (SFX-026) takes a definition of the same layout: its particles,
  generators, owed fractions, age and last frame stay (what a particle drew at its birth, its
  lifetime, start velocity, rotation and seed, stays its own; what is evaluated each update,
  sizes, colours, custom channels, rates, fields and lights, reads the new values at once),
  the next update flashes, a GPU emitter's tables are built anew (SFX-149), a prewarm is not
  played again (SFX-227), and it returns `true`. Only when the values move an emitter between
  the CPU and the GPU (`gpu::effective` of the running definitions differ, SFX-146) does the
  instance start afresh with its seed (the next epoch, SFX-219) and return `false`; no control
  can change the layout otherwise (its targets are float parameters and, amended by SE29,
  integer ones other than a capacity, SFX-066, SFX-271). The values stay
  with the instance: `restart` and a `set_def` (kept or afresh) run the definition with them,
  a value whose control a new definition does not have does nothing while it lacks it and
  applies again with a definition that has it.
- **Tests:** crates/simple_effects/tests/it/overrides.rs

### SFX-234 Instances share their bakes

- **Oracle:** derived
- **Rule:** A bake copies the definition and walks its whole parameter list once per target
  of each control off its default (`param::set_by`: the target's value read, mapped and set
  in one walk, exactly `param::get` and then `param::set`; a colour's target takes four
  walks), which is milliseconds for a preset, so it is made when the definition or the values
  change, never per update, and
  `quick::BakeCache` lets instances share it: `EffectInstance::with_controls_in`,
  `set_controls_in` and `set_def_in` take a cache and are otherwise their plain forms (which
  bake for themselves), bit for bit. `BakeCache::get(def, values)` returns the running
  definition and burst factors of SFX-232: for the same definition (the same `Arc`) and equal
  values the same `Arc` every time (one bake, `bakes()` counts them), and the definition's own
  `Arc` without an entry when nothing bakes (no value changes a control and `quick::is_plain`).
  At a miss the cache drops the entries no instance runs any more beyond the
  `MAX_IDLE_BAKES` = 32 used last, so it holds what runs and a few that just ran (a one-shot
  spawned again finds its bake), and a definition that was replaced is let go. Amended by
  SE30: an instance asks for the values it rolls (SFX-275), so the instances of a varied
  definition share one bake per variant, and `MAX_IDLE_BAKES` is 64 (one-shots of a dozen
  varied effects keep their variants' bakes between hits).
- **Tests:** crates/simple_effects/tests/it/overrides.rs

### SFX-235 Target points and the vectors that follow them

- **Oracle:** derived, property
- **Rule:** An instance has `MAX_TARGETS` = 4 target points in the world, none given at first:
  `EffectInstance::set_targets([Option<Vec3>; 4])` sets them for the following updates (they
  stay until set again, through `restart` and `set_def`; one that is not finite is not given),
  `targets()` reads them. `EmitterDef::follow: Vec<Follow { point, target }>` (empty by
  default, left out of files; `.follow(point, target)`) names vectors of the emitter that
  follow target `target` (`0..4`): `FollowPoint::Offset` its `offset`, `BeamEnd` its
  `Strip::Beam`'s `to`, `FieldCenter(i)` the `center` of its field `i` (radial, vortex or
  dust). Each update (a prewarm's steps too), `target::apply` sets, in a copy of the emitter
  and after its animations (SFX-165), each such vector whose target is given to that point
  taken into the instance's space: `inverse(transform)·point` with the update's `transform`
  (the translation back alone for a transform that has no inverse); a follow whose target is
  not given, whose index is not below 4 or whose vector the emitter does not have leaves the
  authored vector, and of two follows of one vector the later wins. The update runs that copy
  wherever it reads the vector: the emitter's origin for emission, a burst's event place and a
  trail's records; a beam's far end, plain or jittered; a field's centre on the CPU and in the
  GPU step (SFX-150). All three are vectors in the instance's space for `World` and `Local`
  emitters alike, so with the transform `T` a `World` emitter's beam ends at, and its field
  pulls toward, `T·inverse(T)·point`: the target, to within rounding, wherever the instance
  stands and however it is turned, scaled or sheared; a `Local` emitter's joints and
  particles reach the same place through the transform when they are packed. Particles a
  `World` emitter emits during an update are placed through the frame of their moment
  (SFX-006: its scale, rotation and translation), so they start at the target itself when the
  instance stands still and its transform is such a frame; under a shear (a turned child of
  an unevenly scaled parent) they miss it by the shear, as any offset's births do. The light layers read the definition, not the copy
  (as in SFX-165). An emitter without follows, or none of whose targets is given, runs as
  before SE22, bit for bit (no copy is made for it); the same definition, seed, inputs,
  values, targets and updates give the same particles (SFX-012).
- **Tests:** crates/simple_effects/tests/it/targets.rs

### SFX-236 The follows' parameters, validation, files and code

- **Oracle:** derived
- **Rule:** Each vector that can follow has a parameter beside it, right after its
  components and in its group, a choice of `off`, `target0` … `target3`: `<e>.offset.follow`,
  `<e>.strip.to.follow` (only while the emitter's strip is a beam) and
  `<e>.fields[i].center.follow` (for each field `i` with a centre: radial, vortex, dust and,
  amended by SE24, orbit), explained in `doc`; not
  structural, no control's or animation's target. Setting one to a target adds the emitter's
  `Follow` of that point or changes its target; `off` removes it. `param::set` drops the
  follows whose vector an edit took away (the strip no longer a beam, the field removed or of
  a kind without a centre), as it does animations (SFX-165), so a structural edit changes
  parameters within its own subtree only (SFX-100). `param::validate`
  reports, at `<e>.follow[k]`, a target not below `MAX_TARGETS`, a point the emitter does not
  have and a second follow of the same point. RON writes `follow: [Follow(point: BeamEnd,
  target: 0)]` only when there is one (`target` may be left out: 0); files without it read as before.
  `codegen` writes `follow: vec![Follow { point: FollowPoint::BeamEnd, target: 0 }]` only
  then. A change of the follows is a definition of the same layout (SFX-026); a GPU emitter's
  box is stale after it as after a change of its fields (SFX-175).
- **Tests:** crates/simple_effects/tests/it/targets.rs

### SFX-237 Control values and targets on a Bevy entity

- **Oracle:** derived
- **Rule:** `ParticleEffect` requires `EffectControls` and `EffectTargets` (both empty by
  default). `EffectControls` holds values by control name (`slider(name, x)`, `color(name,
  linear RGB)`, `set`, `remove`; reflected); `EffectTargets` up to `MAX_TARGETS` targets, each
  `EffectTarget::Point(world point)` or `Entity(entity)`, whose point is that entity's
  `GlobalTransform` translation in the frame's update and not given once it has none (it was
  despawned). A (re)inserted `ParticleEffect` is built with the entity's values (SFX-232);
  `Changed<EffectControls>` gives them to the running instance before the frame's update
  (SFX-233: the particles stay; the draws whose appearance the values changed get their
  materials made again, and an instance the change started afresh is built anew as a
  re-insert); an entity whose values did not change costs nothing. The targets are read every
  frame's update (after transform propagation), so a target entity that moves is followed in
  the frame it moves. A changed definition (the registry's, a hot-reloaded file's, a filled
  mesh shape's) is taken with the entity's values (SFX-233). The adapter's bakes are shared
  through one `EffectBakes` cache (SFX-234): entities of one definition with equal values run
  the same `Arc`. A value SFX-232 reports is logged once per effect name, control name and
  kind (a warning; nothing panics, the other values apply). An effect spawned by a spawn rule
  (SFX-192) takes its spawner entity's `EffectControls` and `EffectTargets` components as
  they are (what the spawner's definition holds is not handed on): values by name for the
  controls its own definition has; for it nothing is reported. An entity whose
  `EffectControls` is removed runs with its definition's values again from the frame's update
  on, keeping its particles (the required component comes back empty; amended 2026-11-26: it
  kept its last values before). Works alike for registered
  effects and effect files (`asset`), and a despawned entity's bake is let go by the cache.
  Amended by SE30: `EffectControls::exact` turns the entity's variance off (SFX-276).
- **Tests:** crates/bevy_simple_effects/tests/it/overrides.rs

### SFX-238 Values and targets with the GPU and in the picture

- **Oracle:** derived, screenshot
- **Rule:** In a rendering app with the compute backend a `simulation: Gpu` emitter of an
  entity with control values holds what its CPU twin with the same values holds, within
  SFX-151's tolerances, and differs from the entity without values; a GPU emitter whose
  field's centre follows a target is pulled to the target as its CPU twin. Two entities of
  one definition with different colour values are drawn at once, each in its colour, and a
  beam whose end follows a target entity is drawn from its origin to that entity, also after
  the entity moved (bright where the line to the target runs, dark where the authored end
  would be).
- **Tests:** crates/bevy_simple_effects/tests/it/gpu_sim.rs, crates/bevy_simple_effects/tests/it/gpu.rs

### SFX-239 `lightning_arc` reaches for target 0

- **Oracle:** derived
- **Rule:** In the preset `lightning_arc` the far end follows target 0: the `glow` and `core`
  beams' ends (`BeamEnd`) and the offsets of `flare_b` and `sparks_b` (`Offset`), and with
  them the light on `flare_b`'s particles. Without a target it is the effect it was, bit for
  bit (the authored far end, moved by its `length` control); with one the arc runs from the
  entity's origin to the target, wherever the entity is turned, and `length` no longer
  matters. Its description says so. No other preset follows a target. Amended by SFX-247
  (EP15): `tractor_beam` follows target 0 too (the ends of its `haze` and `core` beams, the
  offsets of `rings`, `stream`, `motes` and `grip`, the centres of `motes`' two fields) and
  its description says so; these two are the presets that follow a target. Amended by
  SFX-260 (EP12): `dash_blink` follows target 0 too (the ends of its `trail_glow` and
  `trail_core` beams, the offsets of `arrive_motes`, `arrive_flash`, `arrive_ring` and
  `arrive_sparks`, the centre of `arrive_motes`' field 0: the arrival) and its description
  says so; these three are the presets that follow a target.
- **Tests:** crates/bevy_simple_effects/tests/it/overrides.rs, crates/bevy_simple_effects/tests/it/preset_files.rs

### SFX-240 The editor previews targets

- **Oracle:** derived
- **Rule:** The editor edits the definition as before (its controls' values are the
  definition's, `control.<name>`); it does not hold per-instance values. To see what a follow
  does it holds a preview point per target: the view settings `target0` … `target3`, each
  `X,Y,Z` (finite numbers, world units) or `off` (the default), set by `ctl view target0=X,Y,Z`
  and listed by `view` (an offscreen run takes them over its control server, as the gallery's
  script does); `EditorAction::SetTarget { k, point }` (a view
  setting like the intensity: not in the file, not on the undo stack; refused with nothing
  changed for `k` not below `MAX_TARGETS` or a point that is not finite). Every copy of the
  previewed effect has these targets (`EffectTargets`), a seek (SFX-140) plays with them, and
  the follow parameters themselves are edited as any parameter (`set core.strip.to.follow=target0`,
  the Emitters tab's row beside the vector; SFX-236). Amended by SE30: the copies hold no
  values but run their variants, `exact` with the view setting `variance=off` (SFX-277).
  Amended by SE31: a preview point is given relative to the lifted origin's height, its world
  point raised by the node's height (SFX-280); at a height of 0 (every effect before SE31 in
  the point and wire scenes) the world point is the one given.
- **Tests:** crates/simple_effects_editor/tests/it/control.rs, crates/simple_effects_editor/tests/it/shell.rs, crates/simple_effects_editor/tests/it/control_tcp.rs

## Distortion (SE18)

Until SE18 a particle could only add or blend its own colour: heat over a fire, the front of a
shockwave and a lens had no way to bend what lies behind them. SE18 adds a look whose
particles write no colour but an offset on the screen, and a pass that reads the frame drawn
so far at each pixel's place plus the offsets there. It is opt-in per emitter (the look
`distortion`); a camera that sees no such emitter does no work and draws bit for bit what it
drew before, and old files read the same.

### SFX-241 The `distortion` look and a fragment's offset

- **Oracle:** derived, property
- **Rule:** `look::LOOKS` continues with `distortion` (id 11, no alias), reading no channel:
  `strength` 0.1 (how far the scene behind is shifted at most, in the particle's half sizes),
  `radial` 1 (the share of the push along the line from the centre: above 0 a pixel shows what
  lies further out, so the picture is squeezed toward the centre as behind a shockwave's
  front; below 0 further in, magnified as behind a lens), `radius` 0.6 and `width` 0.25 (where
  the radial push peaks and how wide the ring around that radius is, shares of the half side),
  `noise` 0 (the share of a wobble, for heat), `scale` 3 (how fine the wobble is across the
  quad) and `speed` 1 (how fast it drifts with the particle's age, 1/s).
  `distortion::distortion_offset(q, age, seed, alpha, v)` (pure; `q` the quad's point in
  `[-1, 1]²`, x along its right and y along its up; `v` the seven numbers) is the offset a
  fragment writes, in the quad's frame and in half sizes: with `r = |q|`, `w = max(width,
  0.001)`, `a = clamp(alpha, 0, 1)`, the ring `exp(−((r − radius)/w)²)`, the direction `q /
  max(r, w)` (so it shrinks to nothing at the centre instead of jumping), the edge
  `smoothstep(0, 1, 4·(1 − r²))` and the blob `clamp(1 − r², 0, 1)²`, and the wobble `n = 2 ·
  (fbm(p) − ½, fbm(p + (5.2, 1.3)) − ½)` at `p = q·scale + o`, `o` the `wisp` look's offset of
  the seed drifting by `age·speed` (SFX-122): `strength · a · (radial · ring · edge · direction
  + noise · blob · n)`. It is exactly `(0, 0)` for `strength` 0, for an alpha of 0 or less and
  everywhere on and outside the quad's inscribed circle (`r ≥ 1`); each component is finite
  and at most `|strength| · a · (|radial| + |noise|)` in size for finite numbers; with
  `noise` 0 it points along `q` (outward for `strength · radial > 0`) and has the same length
  all around a circle; each seed has its own wobble. The shader (`looks/distortion.wesl`)
  computes the same.
- **Tests:** crates/simple_effects/tests/it/distortion.rs

### SFX-242 An offset on the screen, summed, and where the frame is read

- **Oracle:** derived, property
- **Rule:** Offsets are held as fractions of the camera's viewport (x to the right, y down), so
  they are the same picture at any resolution. `distortion::distortion_uv(here, there)` (pure)
  is the offset between two clip-space points `(x, y, z, w)`: `uv(there) − uv(here)` with
  `uv(c) = (½ + ½·c.x/c.w, ½ − ½·c.y/c.w)`, computed as `(½·(there.x/there.w − here.x/here.w),
  −½·(there.y/there.w − here.y/here.w))`; `(0, 0)` when either `w` is not above 1e-6 (behind
  the camera) or a component is not finite. A fragment's `here` is its own world point, its
  `there` that point plus `distortion::distortion_step(right, up, half, offset)`: SFX-241's
  offset along the quad's right and up, times half the particle's drawn size: a particle twice as far away shifts the picture half as many pixels,
  and one lying in a plane (an axis facing) shifts it foreshortened as the plane is. The offsets
  of every fragment at a pixel add up (`distortion::distortion_sum`: the plain sum, in any
  order). `distortion::distorts(offset)` says whether a pixel is changed at all: a component
  larger in size than `DISTORTION_MIN` = 1/65536 (NaN: not). `distortion::distortion_read(uv,
  offset, texel)` is where a pixel at `uv` (its centre, in the viewport) reads the frame: each
  component of the offset clamped to `±DISTORTION_MAX` = 0.25 (NaN: 0), added to `uv`, and the
  sum clamped to `[texel/2, 1 − texel/2]` (`texel` one pixel as a fraction of the viewport), so
  a read never leaves the viewport and repeats the frame's outermost pixels where it would.
  With an offset of zero it is `uv` itself (for a `uv` inside that range).
- **Tests:** crates/simple_effects/tests/it/distortion.rs

### SFX-243 Distortion particles are drawn apart and the frame is read through them

- **Source:** bevy_pbr 0.20.1 `main_transmissive_pass_3d` (the frame copied, then read), bevy_core_pipeline 0.20.1 `main_transparent_pass_3d`
- **Oracle:** screenshot
- **Rule:** The adapter draws the look `distortion` with its own material
  (`ParticleMaterial<DistortionMaterial>`, the particle material's vertex stage; registered as
  the look's name like every built-in look, also in a headless app). Its pipeline writes
  `OFFSET_FORMAT` = `Rgba16Float` and adds (`one`, `one`), whatever the emitter's `blend`; its
  fragment writes SFX-242's offset of SFX-241's value in red and green, times `soft_fade`
  (SFX-124) with a depth prepass, and nothing where that is not above `DISTORTION_MIN`. After
  Bevy batches a 3D camera's transparent phase, every item drawn with that material leaves the
  phase (always: it cannot be drawn into the camera's colour target) and, once the pass's
  pipeline is ready, is drawn after the camera's transparent pass and after the low-resolution
  layers' composite (SFX-179), before post-processing, into an offset target of the camera's
  size cleared to zero, with the camera's own depth attachment, viewport (its depth range too)
  and sample count (a multisampled target resolved into a single-sampled one with MSAA): what
  the opaque scene hides writes nothing, with or without a depth prepass. Then the camera's viewport of its main
  texture is copied into a texture of its format (as Bevy's screen-space transmission copies
  it; that pass itself cannot be used: it runs before the transparent pass, so it would not
  bend flames and smoke, and it draws meshes of `StandardMaterial`'s transmission, not
  particles), and one full-screen draw into the camera's colour attachment replaces each pixel of the
  viewport for which `distorts` holds by the copy read with a linear filter at
  `distortion_read`; every other pixel is discarded and keeps its value, bit for bit. Bloom and
  tone mapping see the distorted frame. Works with and without MSAA (all of a changed pixel's
  samples take the read colour), with an HDR or an 8-bit main texture, in a camera's viewport
  (the rest of the target untouched) and offscreen. Without a distortion material in the app
  the pass's systems return at once: no target, no copy, no draw and no work for a view (what
  stays is made once, at startup: the look's material type, the resolve's sampler and the two
  shaders); a camera whose phase holds no
  such item gets no targets, no copy and no draw. A camera that cannot run the pass draws
  without the look (its items still leave the phase, nothing else of its frame changes, one
  warning in the log): `distortion::supported` is false when the main texture's format cannot
  be read with a linear filter (`Rgba32Float` without the device's `FLOAT32_FILTERABLE`),
  when the main texture cannot be copied (the camera's `CameraMainTextureUsages` without
  `COPY_SRC`; Bevy's default has it), or, with MSAA, when `OFFSET_FORMAT` cannot be drawn and
  resolved at the camera's sample count. An emitter's `resolution` (SFX-177) does not
  apply to it: the distortion pass takes its draw before the low-resolution pass looks at the
  phase (their two splits run in that order) and draws it at full size, bit for bit the image
  of the same emitter at `Full`; a mesh emitter (SFX-195) draws its meshes, not this look. Limits, as they are: the pass distorts everything the camera has drawn before it,
  transparent draws in front of the distortion particle included (they have no depth); a
  pixel reads the frame at its offset whatever lies there, so something nearer beside a
  particle can be pulled into the distorted area (the nearer thing's own pixels do not change);
  with MSAA a pixel half covered by something in front takes part of the offset; overlapping
  particles' offsets add, in no order; a velocity-stretched or ribbon emitter's offsets are
  taken along the camera's right and up, not its quad's; a camera with Bevy's
  `MainPassResolutionOverride` or with order-independent transparency is not supported (it
  is not refused: it draws wrongly); the bent pixels have no motion vectors, so temporal
  anti-aliasing and upscalers smear them as they move; the reflection probe's cameras
  (SFX-101) run the pass for each face that sees such a particle. Property (GPU tests): behind one distortion
  particle a smooth pattern is shifted to where the core's functions say (each pixel inside
  close to the undistorted image read at its offset), outside the particle's circle the image
  is bit for bit the one without the emitter, and so is the whole image with `strength` 0 or
  an alpha of 0; a box in front of the particle keeps its pixels, with and without a depth prepass; a
  wobbling lens, one whose wobble drifts with its age, one of half the alpha, one turned by
  its particle's rotation, a `soft` one, one lying in a tilted plane and one reaching past the
  clamp and the viewport's edge are read where the core says too; a camera whose main texture
  cannot be copied draws bit for bit the image without the lens (`supported`'s cases: a
  derived test); with bloom the image changes outside
  the circle as well; with `Msaa::Off` and
  `Msaa::Sample4`, with `Hdr`, in a viewport, and over a half-resolution emitter's layer; and
  only a camera that sees a distortion particle has the pass's targets.
- **Tests:** crates/bevy_simple_effects/tests/it/distortion.rs

### SFX-244 Distortion as data and in the editor

- **Oracle:** derived
- **Rule:** The look is data like every other: `<emitter>.look` = `distortion` and its seven
  numbers `<emitter>.look.<name>` are in the parameter list with their titles, descriptions,
  units, defaults and typical ranges; RON writes `look: "distortion"` and the numbers set, the
  Rust snippet the same, and both read back equal; `param::validate` refuses a number the look
  does not have; a named control can aim at a number (`ControlTarget` with the path
  `<emitter>.look.strength`). The editor edits them through its one action path
  (`EditorAction::SetParam`, the windows and `ctl set <emitter>.look=distortion`, `ctl set
  <emitter>.look.strength=0.2`), undoable, a refused value changing nothing; `ctl params
  --filter look.` lists each number with its explanation; a running effect whose emitter takes the look is drawn with it, and a
  changed number reaches its material (SFX-079).
- **Tests:** crates/simple_effects/tests/it/distortion.rs, crates/simple_effects_editor/tests/it/control.rs, crates/simple_effects_editor/tests/it/wiring.rs (`FL_GPU_TESTS=1`), crates/bevy_simple_effects/tests/it/distortion.rs

### SFX-245 The presets that bend the air

- **Oracle:** derived, screenshot
- **Rule:** Three presets use the look, each lightly, each as their last emitter and each with a
  control that turns it off: `explosion` has the emitter `shock_lens` (one camera-facing
  particle at the blast's centre, growing as the `shockwave` ring does and fading out within
  half a second: a thin ring pushing outward, the blast's front seen from any side) and the
  control `distortion`; `thruster_flame` has the emitter `haze` (wobbling particles carried
  down the plume, their rate, reach and alpha rising with the throttle as the flame's; the
  `length` control stretches them with the plume) and the control `haze`; `campfire` has the
  emitter `haze` (wobbling particles rising above the flames, scaled by its `size` control)
  and the control `haze`. Each control is a slider `0..2`, default 1, multiplying its
  emitter's `look.strength`: at 0 the strength is 0 and the effect draws bit for bit what it
  draws without that emitter (it is the last, so the other emitters' particles do not depend
  on it, SFX-012). Each emitter's `strength` is at most half the look's default (subtle).
  Their descriptions name the emitter and the control. No other shipped preset uses the look.
  Amended by SFX-247 (EP15): `cloak_shimmer` is the fourth, in the same way: its last
  emitter `bend` (wobbling particles in a body-sized box, the same at any intensity) and the
  control `bend`.
  Amended by SFX-248 (EP10): `burning` is the fifth, in the same way: its last emitter `haze`
  (wobbling particles rising from the body's head, more of them with the intensity; in the
  effect's space) and the control `haze`.
  Amended by SFX-249 (EP11): `lava_embers` is the sixth, in the same way: its last emitter
  `haze` (wobbling particles rising slowly off the patch of hot ground, more of them with the
  intensity and the area; in the world) and the control `haze`.
  Amended by SFX-260 (EP12): `ground_slam` is the seventh, in the same way: its last emitter
  `shock_lens` (one quad lying flat on the ground with the shockwave `ring`, born, growing and
  gone as the ring is, its bending fading out) and the control `distortion`.
  Amended by SFX-262 (EP19): `fire_line` is the eighth and `void_singularity` the ninth, in
  the same way: `fire_line`'s last emitter `haze` (wobbling particles rising off the strip,
  more of them along a longer strip, their bending stronger with the intensity) and the
  control `haze`; `void_singularity`'s last emitter `lens` (one quad at the centre whose
  radial push is negative, so it draws the picture inward, strongest just before the pop and
  gone with it: its alpha highest before 2.1 s and the quad gone by 2.25 s) and the control
  `distortion`.
  Amended by SFX-263 (EP20): `teleporter_pad` is the tenth and `kill_zone_wall` the eleventh,
  in the same way: each has the last emitter `shimmer` (wobbling particles rising over the pad,
  or off the wall's circle, their bending stronger with the intensity) and the control
  `shimmer`.
- **Tests:** crates/bevy_simple_effects/tests/it/preset_files.rs, crates/bevy_simple_effects/tests/it/distortion.rs

## The weather and sky pack (EP14)

EP14 (2026-11-26) adds five presets as files and nothing to the library. Its one rule records
what the files claim, so that an edit which breaks a claim fails a test.

### SFX-246 The weather and sky pack's presets

- **Oracle:** derived, property, screenshot
- **Rule:** `sandstorm_dust_devil`, `hail`, `lightning_strike`, `aurora` and `wind_gust_debris`
  ship as files in the form `io::to_ron` writes. Each has its description and provenance, a
  description on every emitter and controls whose descriptions name every target (the
  target's path; for a key of a curve, the curve's path).
  **Loops and prewarm.** Four loop and start full (SFX-231, whose list they extend):
  `sandstorm_dust_devil` 5 s, `hail` 4 s, `aurora` 10 s, `wind_gust_debris` 7 s (its rates
  repeat every 5 s of the effect's age, so the first frame and the one 10 s later stand at the
  same point of a gust: 2 s into one, in mid-blow, where its `dust`, `streaks` and `grit` each
  hold at least 0.6 of the most they hold over the following 5 s). `lightning_strike` is one shot (a `duration`, no prewarm) and
  is finished within 3 s.
  **Pools.** At full intensity, with every slider at its largest, with every slider at its
  smallest, and with each slider alone at either end, no emitter's live particles reach its
  capacity in the first 5 s (`lightning_strike`: until it is finished). A beam's joints are no
  particles: with `lightning_strike`'s `branches` at its largest (12) the `glow` and `core`
  bands pack their 45 joints and twelve branches of 10, 165 joints, within their capacity.
  **On the GPU** (`gpu::effective`) run `sandstorm_dust_devil`'s `skirt`, `dust`, `ropes` and
  `grit`, `hail`'s `sheet` and `wind_gust_debris`'s `dust`, `streaks` and `grit`, and no other
  emitter of the five.
  **`sandstorm_dust_devil`:** its `dust` is wound into a funnel that widens with height (on
  the CPU twin the dust in the upper third of the column is on average more than twice as
  far from the axis as that in the lower third); `width` at 2 halves the pull at every key
  and `height` at 1.5 lifts half as fast again.
  **`hail`:** `bouncers`, `chips` and `puffs` are children of `stones` at their death; the
  `bounce` control sets the restitution of the plane the `bouncers` bounce on; no bouncer
  older than its first step lies below that plane. The `wind` control sets the air's sideways
  speed and moves the slabs the stones are born in upwind by the drift of their fall (0.322
  units for each unit a second), so that at any wind the stones land around the origin (the
  mean `x` where they land within 0.3 of 0, at 0, 0.8, 3 and 6 units a second). The `sheet`,
  on the GPU, holds a stone's slot for its lifetime (SFX-147): its capacity holds its largest
  rate times its lifetime.
  **`lightning_strike`:** `glow` and `core` are beams to the effect's origin (the strike
  point) with the same beam, the same jitter numbers and seed (but their branches'
  brightness) and the same animation of the branches' number, so they take the same shape:
  joint for joint the same places, the beam's 45 joints packed from the origin (the first) to
  the bolt's top (the 45th: their offset, which the `height` and `lean` controls set, so with
  `lean` at 0 the top stands straight over the origin). The `branches` control sets the
  animation's top key and a fifth of it as its low key: the number of branches never falls
  with more intensity, and at 0 the bolt is single (45 joints) at any intensity. The strokes
  come together: at 0.1, 0.215 and 0.325 s of the effect's age the flashes in the sky and on
  the ground burst (the star, the ring and the scorch at the first, sparks at the first two)
  and both lights and both bands peak (each more than twice its dimmest moment since the
  stroke before, each stroke weaker than the one before), dark at 0 and from 0.85 s. The
  light in the air stays half way up the bolt (`height` and `lean` set its offset to half the
  bolt's top); the one at the foot stays. It follows no target
  (SFX-239): the strike point is the entity's place.
  **`aurora`:** `curtain` and `far_curtain` are ribbons through their own particles whose
  colour is a curve of curves over the effect's age (looping back and forth) and the place
  along the band, so it differs along the band and over time; the three ray emitters are
  their children at an interval, and the `rays` control divides the interval (at 2 between
  1.6 and 2.4 times the rays).
  **`wind_gust_debris`:** the `strength` control multiplies the wind along `+X` of each of
  its four emitters (at 2 twice the speed), and each emitter's rate at the gust's peak is
  more than three times its rate in the lull, at every intensity.
- **Tests:** crates/bevy_simple_effects/tests/it/weather_pack.rs

## The sci-fi pack (EP15)

EP15 (2026-11-26) adds five presets as files and nothing to the library. Its one rule records
what the files claim, so that an edit which breaks a claim fails a test.

### SFX-247 The sci-fi pack's presets

- **Oracle:** derived, property, screenshot
- **Rule:** `warp_tunnel`, `vacuum_explosion`, `tractor_beam`, `shield_hit` and `cloak_shimmer`
  ship as files in the form `io::to_ron` writes. Each has its description and provenance, a
  description on every emitter and controls whose descriptions name every target (the
  target's path; for a key of a curve, the curve's path). With every control at its default
  the running definition is the file's own, and every `Set` target of a slider holds, in the
  file, exactly what the slider sets at its default (`scale × default + offset`, bit for bit).
  **Loops, prewarm and one-shots.** `warp_tunnel` (5 s) and `cloak_shimmer` (3.5 s) loop and
  start full (SFX-231, whose list they extend): on the first frame each of their emitters
  holds what it holds 10 s later (within a fifth, or two particles), `warp_tunnel` at
  intensity 0, 0.5 and 1 alike, and its `streaks` and `fine` (within a tenth of what they
  hold 15 s later) also with the `speed` control at 0.5 and 2. `tractor_beam` loops without a prewarm, as a beam switched on:
  its bands are there on the first frame, the first ring leaves the far end in it, and from
  2.5 s on it holds its five or six rings. `vacuum_explosion` (`duration` 0.5 s) and
  `shield_hit` (0.6 s) are one-shots without a prewarm whose bursts all fire within their
  duration; they are finished within 4.5 s and 1.1 s and not before 3 s and 0.7 s.
  **Pools.** At full intensity, with every slider at its largest, with every slider at its
  smallest, and with each slider alone at either end, no emitter's live particles reach its
  capacity in the first 5 s (a one-shot: until it is finished); `warp_tunnel` also at
  intensity 0, over 12 s, and, with `amount` at its largest, through a step of the intensity
  from 0 to 1 and from 1 to 0 on a full tunnel (the jump to warp and out of it). A beam's joints are no particles: `tractor_beam`'s two bands pack
  their 13 joints within their capacity.
  **On the CPU.** No emitter of the five is simulated on the GPU and none has an animation.
  **One quad at any level of detail.** The emitters that are one quad a burst
  (`vacuum_explosion`'s `flash`, `glint`, `ring` and `core`, `shield_hit`'s `flash`, `glint`,
  `film` and `ripple`, `tractor_beam`'s `rings`) have `lod_scale` 1 (SFX-163): at a level of
  detail of 0.5 each still emits its one particle, while the bursts of many emit half.
  **`warp_tunnel`:** every emitter is `Local`. Its `streaks` and `fine` are born on a disc 44
  units ahead along `-Z` (between their shape's two radii from the axis), fly along `+Z`
  (within a degree) and none is ever more than 8.5 units behind the origin. They settle at
  the push of their field 0 over the drag of their field 1: on average 12 units a second at
  intensity 0, 54 at 0.5 and 96 at 1 (within 6 %), and the streaks in flight follow a change
  of the intensity (half a second after a step from 0 to 1 those still in the tunnel fly at
  more than 0.75 of the warp's speed). The number in the tunnel stays (within a fifth) at any intensity, while a streak's
  drawn length (its size times 1 + its stretch times its speed), its size and its
  brightness rise with the intensity (the `streaks` under a unit long at 0, over 8 at 1).
  `rings` emits none up to intensity 0.35. The `speed` control multiplies the speed (at 0.5
  and 2 half and twice, within 6 %) while the number in the tunnel stays (within a fifth) and
  divides the prewarm; `length` multiplies both stretches; `amount` at 2 doubles the streaks
  (within a fifth); `radius` multiplies the discs' radii and the hoops' size; `glow` and
  `rings` at 0 make their emitters draw black.
  **`vacuum_explosion`:** no emitter has a field: every particle keeps the velocity it was
  born with, bit for bit, and moves on a straight line. `debris`, `sparks`, `gas` and
  `glitter` fly out in every direction (the mean of their directions is shorter than 0.35).
  `ring` is one flat quad in the effect's XZ plane (`Axis`, `+Y`, local); `ring_sparks` are
  born with it (the same burst time), fly in that plane, and their speed is the speed of the
  ring's edge (half its growth over its lifetime) at intensity 0, 0.5 and 1, so that they
  stay on its edge (within a seventh of the ring's radius and 0.15 units). The light is dark at 0, brightest
  at 0.03 s, as the ring is born, and dark from 2 s on. The `size` control at 2 doubles
  every particle's speed and size and divides the stretch of `ring_sparks` and `sparks`, so
  that a streak's drawn length (its size times 1 + its stretch times its speed) is the
  control's value times its length at 1 (at 0.25, 2 and 4), not its square; intensity 0 gives 0.55 of the speeds; `debris` and
  `sparks` at 0 throw none and at 3 three times as many; `ring` at 0 makes `ring` and
  `ring_sparks` draw black.
  **`tractor_beam`:** the far end follows target 0: the ends of `haze` and `core`
  (`BeamEnd`), the offsets of `rings`, `stream`, `motes` and `grip` (`Offset`) and the
  centres of `motes`' two fields (`FieldCenter`); its description names `EffectTargets`.
  Without a target the far end is 6 units along `+Z`, where the `length` control puts it.
  With one, wherever the entity stands and however it is turned, both bands run from the
  entity's origin to the target, the rings are born at the target and stay on the straight
  line to the origin (within a thousandth of its length), lying across it (`Perp`), and the
  share of the way a ring has left at an age is the same for a beam of 6 and of 15 units
  (within a hundredth): less than 0.7 after 0.55 s, less than 0.4 after 1 s and less than
  0.06 at 2.35 s. A ring's size is a quarter more than the `haze` band's width at its place
  (within a twentieth of it). The motes are born within 1.8 units of the target and are
  nearer to it the older they are (in their last third less than half as far as in their
  first). `rings`, `stream`, `motes`, `grip` and `source` are `Local`: on a projector that
  flies across its beam at 3 units a second and turns, with the far end riding along (a
  target, or none), every ring stays on the beam's line (within a thousandth of its
  length), no streak is further off it than it was born (0.76 units) and no mote further
  than 1.85 units from the far end. (When the target moves across the beam, what is on its
  way keeps to the line from where the target was at its birth.) Light layer 1 stands at the target (within 0.2 units),
  layer 0 at the origin. The `pull` control takes a ring along the same path in that much
  less time (at 0.4, 2 and 2.5, within 3 % of the way) with as many rings on the beam (one
  more or less); `rings` at 3 gives three
  times the rings and at 0.25 one or two; `motes` at 0 leaves no mote and no streak;
  `width` at 2 doubles the bands' and the rings' size.
  **`shield_hit`:** it follows no target: the hit is the entity's place and its `+Y` the
  shield's outward normal. Wherever the entity stands and however it is turned, `cap`'s
  points lie on the sphere of the `radius` control (1.2 units by default) whose centre is
  that far behind the hit along `-Y`, within 43 degrees of the hit, denser toward it (more
  than 0.4 of them in the inner half of that angle), and the sparks leave along the normal's
  side. The ripple's parts line up: `ripple`'s three rings are born when a front of `cap`'s
  glow wave leaves the hit (at `(n + 0.5) / rate`), their edge grows at the fronts' speed
  (`rate / radial`), and `ripple`'s field 0 is the fall `speed² / radius` toward the centre,
  so that a ring's edge stays within 2 % of the radius of the sphere's surface all its life;
  all three hold at `radius` 0.5, 1.2, 4 and 12. At 0.4 s the points on a front are more
  than five times as bright as those half way between two fronts. `ripples` at 0 makes
  `ripple`, `cap` and `film` draw black; `sparks` at 3 throws three times the sparks, at 0
  none.
  **`cloak_shimmer`:** its last emitter, `bend`, has the look `distortion` with a strength
  of at most 0.05 and one control, `bend` (`0..2`, default 1), that multiplies it (SFX-245,
  whose list it extends). At intensity 0 no other emitter ever holds a particle, and `bend`'s
  particles are bit for bit the same at any intensity. At intensity 1 the `sheen`'s points
  older than a second hang between 0.28 and 0.66 units from the effect's `Y` axis within
  0.76 units of its origin's height, its glow wave's bands climb at `rate / radial` units a
  second, the `rings` lie level and stand at 0.9 units below the origin plus 0.55 units for
  each second of their age, and a glint in the second half of its life is 0.35 to 0.5 units
  from the axis. `sheen` and `glints` move closed (SFX-180), so these distances are the same at
  any frame rate. The `size` control at 2 doubles the axis' length, the distance the points
  come to rest at, the rings' start, speed and size and `bend`'s box and size.
- **Tests:** crates/bevy_simple_effects/tests/it/scifi_pack.rs

## The status effects pack (EP10)

EP10 (2026-11-26) adds six presets as files and nothing to the library: effects that sit on a
character. Its one rule records what the files claim, so that an edit which breaks a claim
fails a test.

### SFX-248 The status effects pack's presets

- **Oracle:** derived, property, screenshot
- **Rule:** `burning`, `poisoned`, `frozen`, `stunned`, `buff_aura` and `debuff_aura` ship as
  files in the form `io::to_ron` writes. Each has its description and provenance, a
  description on every emitter and controls whose descriptions name every target. With every
  control at its default the running definition is the file's own; every `Set` target of a
  slider holds, in the file, exactly what the slider sets at its default (`scale × default +
  offset`, bit for bit); every slider changes the running definition at either end and every
  target is moved by its slider's largest value.
  **The body.** The effect's origin is the character's feet, `+Y` up. Each preset has, as its
  first two controls, `height` (`0.5..6` units, default 1.8) and `radius` (`0.1..2` units,
  default 0.35, the body's half width), in units, for per-entity values through
  `EffectControls` (SFX-232); they are tried at the default, at both ends together and on a
  tall thin body (3 by 0.2).
  **What rides and what is shed.** Every emitter is either in the effect's space (`space:
  Local`) or in the world, and its description says which: `burning`'s `flames`, `glow` and
  `haze`, `poisoned`'s `bubbles`, `pops` and `aura`, `frozen`'s `shards`, `frost`, `glints` and
  `chill` and every emitter of `stunned`, `buff_aura` and `debuff_aura` ride; `burning`'s
  `tips`, `embers` and `smoke`, `poisoned`'s `drips`, `splats` and `mist` and `frozen`'s `mist`
  are shed into the world, and the effect's description names them. On a character that walks
  for 3 s at 1.5 units a second, then runs at 6, turning half a radian a second all the while,
  and jumps half a unit, every riding particle is, in the character's frame, where it is on a
  character that stands (within 0.002 units), and so is every light, but `burning`'s layer 1,
  which follows a particle of `glow` with a time constant of 0.04 s and is at most that long
  behind (0.24 units at a run). Once a particle is shed the body has no hold on it: whether
  the body goes on or stops dead, every particle shed before moves on bit for bit the same
  (but that the plane `poisoned`'s drips end on is the effect's and jumps with the feet). On a
  body that moves straight at a walk and at a run (what an instance sheds in its first update
  aside: it learns its body's velocity from its second update on): a tip of `burning` (which
  takes 0.6 of the body's velocity) lags 0.4 of the way the body went in its age (within 0.05
  of that share over the older tips), at most 0.3 and 1.21 units within its 0.504 s, and none
  is ever more than 1.2 or 2.2 units behind the body's axis; `burning`'s `embers` and `smoke`
  and both mists (no inherited velocity) stay where they were shed, so they are behind the body
  by the way it went in their age (within 0.06 of it on average), up to its speed times their
  longest life (1.43, 2.28, 3.25 and 2.125 s); a drip of `poisoned` (all of the body's
  velocity, a drag of 1.5 a second) is `speed·(age − (1 − e^(−1.5·age)) / 1.5)` behind where
  it left the body's cylinder, 0.12 to 0.29 of the body's speed in units when it lands; a ring
  where a drip landed does not move.
  **Loops and prewarm.** None has a `duration`. `stunned` (1.5 s), `buff_aura` and
  `debuff_aura` (3.5 s) start full (SFX-231, whose list they extend): on the first frame each
  emitter holds what it holds 10 s later (within a fifth, or two particles), at intensity 0,
  0.5 and 1; `stunned` shows its five steady stars and `debuff_aura` two closing rings, one in
  each half of its life. `burning`, `poisoned` and `frozen` have no prewarm: a frame's births
  on the first frame, and within 2.5 s (`burning`) or 3.5 s each emitter holds what it holds
  after 10 s (within three tenths).
  **Pools.** With every slider at its largest, every slider at its smallest and each slider
  alone at either end, no emitter's live particles reach its capacity in 6 s at full
  intensity, nor through a step of the intensity from 0 to 1 and back, 4 s each.
  **On the CPU.** No emitter of the six is simulated on the GPU, none has an animation and
  none follows a target.
  **Levels of detail.** The emitters whose number must not thin have `lod_scale` 1 (SFX-163):
  `stunned`'s `stars` and `halo`, `buff_aura`'s `ring` and `ground`, `debuff_aura`'s `stain`
  and `closing`, `poisoned`'s `splats`; at half the level of detail they hold what they hold at
  full, while every other emitter with a rate holds half. A child's count is whole: `splats`
  gives one ring for each drip that lands at any level of detail, `pops` four droplets a bubble
  at 1, two at 0.5 and none at 0.2, `sparkles` half at 0.5 and none at 0.4.
  **Texts' numbers.** Each emitter's rate at intensity 0 and 1, its particles' shortest and
  longest life and their slowest and fastest start are those its description states.
  **Controls.** A colour control gives every colour of its emitters (and of the lights that
  follow them) its hue at any intensity and age, with the alpha they had, and leaves the
  others' colours as they are: `burning`'s leaves the smoke and the haze, `debuff_aura`'s the
  stain, the dark ring and the gloom. A control of numbers (`amount`, `embers`, `smoke`,
  `drips`, `mist`, `shards`, `sparkle`, `sparkles`, `gloom`) at 0 leaves its emitters without
  a particle and at its largest multiplies their rate (a child's count) by it, at intensity
  0, 0.5 and 1; a brightness control (`buff_aura`'s `ring`, `debuff_aura`'s `rings`) at 0
  makes its emitters draw black with their alpha and at 2 twice as bright; `light` (`burning`,
  `buff_aura`) multiplies every light layer's intensity, 0 at 0.
  **`burning`:** the flames are born on the faces of a box of the body's radius from 0.05 to
  0.85 of its height and leave within 0.3 radians of straight up; the tips on one from 0.32
  to 0.92, the embers inside one from 0.1 to 0.9; the smoke in a ball of the radius a tenth
  of a unit over the head; the haze on a disc of the radius at 0.9 of the height. Layer 0 of
  its lights stands at the glow's origin, half way up, steady (14000 to 26000 lumens over the
  intensity); layer 1 on a particle of the glow, inside its box, and flickers: within 3 s it
  swings by more than half its mean, never above 36000 lumens. The radius multiplies the size
  of the flames, the tips, the glow, the smoke and the haze (at 0.7 twice), not the embers';
  the height leaves every size, speed, lifetime, rate and field alone. `haze` is the last
  emitter, has the look `distortion` with a strength of 0.028 and the control `haze` (`0..2`)
  multiplies it (SFX-245, whose list it extends). The smoke alone is alpha blended and lit.
  **`poisoned`:** the bubbles are born in a cylinder 1.2 radii wide from 0.1 units up to 0.6
  of the height above that and rise at 0.21 to 0.43 units a second, the faster ones larger
  (0.05 to 0.16 units); each ends in four droplets born where it ended. The drips are born in
  a cylinder 1.05 radii wide from 0.35 to 0.8 of the height; every one ends on the plane 0.09
  units over the ground (none of old age in the air: the `height` control sets their lifetime)
  and leaves one ring there, above the ground. The mist is born on a ring from half a radius
  to 2.2 radii out, 0.14 units up; the radius multiplies its and the glow's size. No light;
  every emitter additive.
  **`frozen`:** the mist is born in a cylinder 1.1 radii wide from a quarter to 0.95 of the
  height, sinks at about 0.45 units a second and has no plane (a ground of the effect's would
  lift it in a jump) but a soft edge. The shards are mesh particles of the shard shape, born on
  the faces of a box 0.95 radii wide from 0.14 to 0.9 of the height; each stays where it grew,
  at rest, for the first 0.6 of its life, then falls at 2.2 heights a second (within a
  twentieth, from 0.8 of its life on) and at least 0.95 of them end at the feet, on a body of
  any height. The frost and the glints are at rest on the faces of a box of the radius from
  0.08 to 0.92 of the height. No light; all but the shards additive.
  **`stunned`:** the stars are on a circle of 0.9 radii around a centre 0.22 units over the
  head, in a plane tilted 14 degrees (within `0.01 + 0.03 / turn` of the radius, `turn` the
  seconds a turn takes: the orbit is stepped), evenly spaced: each a whole number of places
  from the first (within a frame's turn and the orbit's unevenness), every place showing a
  star or two handing over whose alphas sum to one (within a frame's share of the hand-over),
  each turning the same way once in 1.25 s (within 2 %), from the first frame on; on a body of
  any size; `count` (3, 4, 8) gives that many places; `speed` (0.4, 1.5, 2) that many turns
  on the same circle (it multiplies the pull by its square: its target is listed twice) and
  divides the lifetime and the prewarm, so the ring still starts full. A star lives a turn and
  a fifth and spins three fifths of a turn a turn, so two stars a turn apart in age stand
  alike. The sparkles are born on the circle (two at each tenth of a second of a star's
  life). The halo lies in the ring's plane and its rim (where `look::glow_terms`' rim is
  brightest) is the stars' circle (within 2 %); its quads (two alive at a time, each fading
  in for the first half of its life and out for the second) show a steady alpha of 0.6 from
  the first frame on with the `speed` control at 0.4, 1, 1.5 and 2 (it fills within half a
  second, less than the shortest prewarm). Nothing follows the intensity; no light.
  **`buff_aura`:** the ring's rim is a circle 1.7 radii out, flat in the effect's XZ plane;
  its quads and those of the light inside it cross-fade to a steady alpha from the first frame
  (the ring's twice as much at intensity 1 as at 0); the points of the circling lights lie at
  rest on that circle and their brightness around it has three crests that move on by 0.12
  turns a second. The motes are born on a band from 0.9 to 1.5 radii out at the feet and each
  ends straight over where it was born, where its own speed took it in its life (0.306
  heights a second on average, three seconds: 0.92 of the height). One light, 0.4 units over
  the ground whatever the body, 20000 to 45000 lumens over the intensity. The radius
  multiplies the size of the ring, of the light inside it and of the glow on the legs.
  Additive, unlit.
  **`debuff_aura`:** its own motion, not `buff_aura`'s: a repeating burst and a shrinking
  size where the other's ring stands, a vortex where the other's motes rise straight, dark
  alpha-blended emitters (`stain`, `dark_ring`, `gloom`: no colour channel above a tenth) and
  no light where the other has one. One ring is born every 0.8 s and lives 1.6 s, so two are
  on the ground at a time, the older smaller; its rim closes from 2.4 to 0.55 of the dark
  ring's radius (1.7 radii) and is brightest at 0.8 of its life. The dark ring's puffs lie at
  rest on the circle 1.7 radii out. The motes are born at rest on a band from 1 to 1.6 radii
  out at 0.95 of the height, sink at 0.278 heights a second, all turn the same way around the
  body and close in from 1.3 radii to about 0.92 (within 0.08 of it), the same spiral in radii
  around a body of any size (the `radius` control sets the vortex's swirl and pull), and end a
  fifth of the height over the ground. The radius multiplies the size of all but the motes.
- **Tests:** crates/bevy_simple_effects/tests/it/status_pack.rs

## The ambience pack (EP11)

EP11 (2026-11-28) adds six presets as files and nothing to the library: effects that are
placed in a level and left running, often many times over. Its one rule records what the
files claim, so that an edit which breaks a claim fails a test.

### SFX-249 The ambience pack's presets

- **Oracle:** derived, property, screenshot
- **Rule:** `torch_candle`, `fireflies`, `steam_vent`, `lava_embers`, `underwater_bubbles`
  and `marker_column` ship as files in the form `io::to_ron` writes. Each has its description and provenance, a
  description on every emitter and controls whose descriptions name every target; the
  effect's description names every control. With every control at its default the running
  definition is the file's own; every `Set` target of a slider holds, in the file, exactly
  what the slider sets at its default (`scale × default + offset`, bit for bit); every slider
  changes the running definition at either end and every target is moved by its slider's
  largest value.
  **Loops and prewarm.** None has a `duration`; all six start full (SFX-231, whose list they
  extend): `torch_candle` 1.6 s, `fireflies` 7.5 s, `steam_vent` 6.2 s, `lava_embers` 6.5 s,
  `underwater_bubbles` 4 s, `marker_column` 2.75 s. On the first frame each emitter holds what it holds 10 s later
  (summed over five seeds: within a fifth, or twelve particles), at intensity 0, 0.5 and 1, and also with a control
  that changes a rate or the prewarm at its ends (`fireflies`' and `lava_embers`' `area`,
  `steam_vent`'s `interval`, `underwater_bubbles`' `depth`, `marker_column`'s `height`). `steam_vent`'s prewarm is its
  interval and 1.2 s (the `interval` control sets it): the first frame stands 1.2 s into a
  burst, holds at least 0.85 of the most puffs it ever holds, and holds what the frame one
  interval later holds, at an interval of 2, 5 and 8 s. `underwater_bubbles`' prewarm is 0.625 s
  and 1.125 s for each unit of depth: on the first frame the column reaches the surface (bubbles in its
  top fifth, and each fifth of it holds what it holds 10 s later, within 0.35 or four
  bubbles over five seeds) at a depth of 0.5, 3 and 8.
  **Pools.** With every slider at its largest, every slider at its smallest and each slider
  alone at either end, no emitter's live particles reach its capacity in 6 s at full
  intensity, nor through a step of the intensity from 0 to 1 and back, 4 s each. The GPU
  emitters' capacity holds their largest rate times their longest lifetime with every slider
  at its largest (a slot is held for the lifetime, SFX-147).
  **On the GPU** (`gpu::effective`) run `lava_embers`' `embers` and `ash` and no other emitter
  of the six. None has an animation and none follows a target.
  **Levels of detail.** Only `underwater_bubbles`' `pops` has `lod_scale` 1 (SFX-163): one
  ring for each bubble that ends, at a level of detail of 1, 0.5 and 0.2. Every emitter with
  a rate holds half at half the level of detail (a beam, `marker_column`'s `tube`, has no
  count).
  **Texts' numbers.** Each emitter's rate at intensity 0 and 1, its particles' shortest and
  longest life and their slowest and fastest start are those its description states
  (`marker_column`'s `tube`, a beam, has no particles).
  **What rides and what stays.** Every emitter is either in the effect's space (`space:
  Local`) or in the world, and its description says which: `torch_candle`'s `core` and `glow`,
  `lava_embers`' `glow` and both emitters of `marker_column` ride; every other emitter is in
  the world, and the effect's
  description names it. On an entity that walks for 3 s at 1.5 units a second, then runs at
  6, turning half a radian a second all the while, and jumps half a unit, every riding
  particle is, in the entity's frame, where it is on an entity that stands (within 0.002
  units); `lava_embers`' light stands where it stands on one that stands, and `torch_candle`'s
  (on a particle of `glow`, a time constant of 0.05 s) is at most that long behind. Once a
  world particle is born the entity has no hold on it: on that path without the jump (the
  planes are the entity's), whether the entity goes on or stops dead, every particle born
  before moves on bit for bit the same.
  On an entity that moves straight at a walk and at a run (what an instance sheds in its
  first update aside): a tongue of `torch_candle`'s `flame` (all of the torch's velocity, a
  drag of 1.2 a second) is `speed·(age − (1 − e^(−1.2·age)) / 1.2)` behind the wick (each
  within a tenth of that and 0.1 units, the flame's own width; the mean over the tongues
  older than 0.2 s within a tenth), 0.17 and 0.68 units at the end of the longest life, the
  youngest (under 0.02 s) within 0.08 units of the wick; the flame leans back 20 to 40
  degrees at a walk and more than 55 at a run (the mean lag over the mean height of the
  tongues older than 0.35 s) and is as tall as at rest (within a tenth). Its `embers` (no
  inherited velocity) stay where they were shed (behind by the way the torch went in their
  age, within a tenth on average). `steam_vent`'s `puffs` (all of the vent's velocity, the
  air's hold of 1.3 a second) are `speed·(age − (1 − e^(−1.3·age)) / 1.3)` behind the vent
  with the drift at 0 (the mean over the puffs older than a second within a tenth), 3.2 and
  13 units at the end of the longest life; its `hiss` likewise with a hold of 2 a second (0.4
  and 1.5 units). `fireflies`' `flies` and
  `underwater_bubbles`' `bubbles` belong to the place: each is born within its shape around
  where the entity then is and does not move with it after (no inherited velocity: a fly's
  first velocity is its own 0.08 to 0.32 units a second, a bubble's 1.2).
  On an entity tilted 30 degrees, `torch_candle`'s `flame` bends toward the world's up (the
  mean place of its tongues older than 0.35 s is 10 to 25 degrees off the plumb line over the
  wick) while `core` leaves along the entity's `+Y` (within 6 degrees); `steam_vent` on an entity turned a quarter turn (its `+Y`
  level) throws its `puffs` along that `+Y` and they then rise.
  **Controls.** A colour control gives every colour of its emitters (and of the lights that
  follow them) its hue at any intensity and age, with the alpha they had, and leaves the
  others' colours as they are (`steam_vent`'s leaves the spray, `lava_embers`' the ash and
  the haze). A control of numbers (`torch_candle`'s `embers`, `fireflies`' `amount`,
  `steam_vent`'s `amount`, `lava_embers`' `amount` and `ash`, `underwater_bubbles`' `amount`,
  `marker_column`'s `amount`)
  at 0 leaves its emitters without a particle and at its largest multiplies their rate by it,
  at intensity 0, 0.5 and 1; `underwater_bubbles`' `rings` at 0 makes `pops` draw black with
  its alpha and at 2 twice as bright, and so `marker_column`'s `brightness` its `tube`
  (three times at 3); `light` (`torch_candle`, `fireflies`, `lava_embers`,
  `0..4`) multiplies every light layer's intensity, 0 at 0.
  **`torch_candle`:** the flame stands 0.27 to 0.38 units over the wick at intensity 1 and
  0.55 to 0.8 of that at 0. One light, on a particle of `glow` (within 0.05 units of the
  glow's origin, 0.16 units over the wick): it flickers (within 3 s it swings by more than a
  quarter of its mean; two seeds flicker apart, more than 1000 lumens in over half the
  frames, and one seed always alike), is never dark (never under 0.45 of its largest) and never above
  15000 lumens at intensity 0 and 30000 at 1. The `size` control scales the whole effect: at
  0.2, 1 and 2.5, at intensity 0 and 1, every particle of every emitter is where the
  particle of the same seed is at size 1, times the size (within a thousandth of it and
  0.0005 units), with its size times the size, and a velocity-stretched quad's drawn length
  (its size times 1 + its stretch times its speed) is times the size, not its square; the
  light's place is times the size, its radius times it, its range `3 + 5·size` and its
  intensity times its square.
  **`fireflies`:** the flies are born in the box `area` wide to each side of the origin
  (at 1, 3 and 8) and half a unit over and under `height` (at 0.7, 1.2 and 5); `area` also
  multiplies their rate by its square over 9. None is ever under the plane 0.12 units over
  the origin, and none strays further than 3 units from where it was born. A fly's alpha
  over its life is four flashes (at 1) with 0.03 of it between them and nothing at its ends,
  each swelling in 0.025 of the life, held for 0.04 and dying away in 0.06;
  each flash is brighter than a half for 0.084 of its life and the gaps between two are at
  least 0.12 of it; at nine moments in ten some flies are lit and some dark, and no two
  flash together nine times in ten. Two lights at any `area` and
  `amount`: each stands on a live fly and has 8000 lumens times that fly's alpha (dark, 240
  lumens, between its flashes).
  **`steam_vent`:** at intensity 0 `puffs` and `spray` never hold a particle and `hiss` runs
  at 18 a second; the number of puffs a burst emits is times the intensity (at 0.5 half of
  that at 1, within a tenth). Bursts come every `interval`: every puff is born within 1.6 s
  after a whole number of intervals of the effect's age (the prewarm counted), and a burst
  emits as many at an interval of 2, 5 and 8 s. On the first frame the column's top is 2.3
  to 3.4 units up; the highest puff of a burst gets 4 to 6 units up. The puffs' rate over a
  burst is 80 a second at 0.08 s, 60 at 1 s and none from 1.6 s on, the spray's 90 at 0.05 s,
  40 at 0.5 s and none from 0.9 s on, each times the intensity. The `power` control multiplies the speed every particle leaves at (at 0.5 and 2) and nothing else. The
  `size` control scales the whole effect: with both drift controls at 0, at 0.4 and 3, every
  particle of every emitter is where the particle of the same seed is at size 1, times the
  size (within a hundredth of it and 0.002 units), with its size times the size, and the
  spray's drawn length is times the size. `drift_x` and `drift_z` set the wind the air field
  of `puffs` and `hiss` carries them with: at 2 (or -2) along `+X` or `+Z` the puffs older
  than 2 s have drifted more than a unit and a half further that way than at 0. No light; `puffs` and
  `hiss` are alpha blended, lit and sorted.
  **`lava_embers`:** the embers and the ash are born on the square `area` wide to each side
  (at 1, 3 and 10) at the ground, the glow and the haze within 0.8 of it; `area` multiplies
  the rate of `embers`, `ash` and `haze` by its square over 9 and the glow's size by it over
  3 while the glow's rate stays. No ember and no flake is ever under the ground (the
  effect's origin plane); the embers wander less than 3 units out of the default patch, the
  ash further, less than 6; the embers reach between 4 and 7 units up; an ember's colour
  dims with its age and turns from white-yellow to red (its green over its red falls). The
  glow's quads lie flat (`Axis`, `+Y`, local) 0.04 units up. One light, steady: at the
  glow's origin plus a quarter of the area up, `50000·(area/3)²` lumens at intensity 0 and
  twice that at 1, reaching `4 + 2·area` units. `height` multiplies the speed the embers
  and the ash leave at and the speed their air carries them up at (at 0.4, 2 and 2.5); at 2
  the embers are on average 1.6 to 2.3 times as high. `haze` is the last
  emitter, has the look `distortion` with a strength of 0.035 and the control `haze`
  (`0..2`) multiplies it (SFX-245, whose list it extends). The ash alone is alpha blended
  and lit.
  **`underwater_bubbles`:** the bubbles are born on a disc of the `spread` control's radius
  (at 0, 0.25 and 1.5) at the source. At a depth of 0.5, 3 and 8 every bubble ends at the
  surface, the plane `depth` over the origin (none of old age: the `depth` control sets
  their lifetime to `0.8 + 1.5·depth` seconds), within a frame's rise of it, and leaves one
  ring there, flat in the surface's plane (`Axis`, `+Y`, local), which does not move; no
  particle of the fizz is ever over the surface. Each bubble settles at its own speed: over
  the second half of its way up its mean rise is between 0.5 and 2 units a second, the
  rises of different bubbles differ by more than a third, and the faster a bubble the larger
  it is (the mean size of the fastest quarter more than 1.3 times that of the slowest;
  sizes from 0.055 to 0.13 units). At the surface no bubble is further than 1 unit from the
  axis at the default depth, nor than 1.8 at a depth of 8. The `size` control multiplies the size of all three emitters (at 0.4 and 3).
  No light; additive.
  **`marker_column`:** `tube` is a beam ribbon of 12 segments in the effect's space: 13
  joints on the effect's `Y` axis from the foot to `height` (at 1.5, 3 and 12), evenly
  spaced, each `width` wide (at 0.1, 0.25 and 1), its alpha 0.5 at the foot, 0.34 a sixth
  of the way up, falling all the way and 0 at the top; its batch is the same bit for bit on
  every frame. The motes are born within 0.3 of the width to each side of the axis from
  0.05 units up to 0.8 under the top, each rises at exactly 0.3 units a second straight up
  all its life, and none passes the top (the highest gets within 0.4 units of it); their
  rate is 8 a second times the height over 3. It is quiet: no emitter has a burst, a field,
  a glow wave, a trigger, a rate that is not a constant or a flat `Axis` quad (`marker_ping`
  has three and repeating bursts), and it runs bit for bit the same at any intensity. No
  light; additive, unlit.
- **Tests:** crates/bevy_simple_effects/tests/it/ambience_pack.rs

## The agents' guide travels with the editor (REL2)

REL2 makes the editor's command line usable by an agent that has only the installed binary
(`cargo install`, SFX-199) and not this repository: the binary prints its own
guide, and a test keeps the guide and the help naming the same commands.

### SFX-250 The command line carries its guide

- **Oracle:** derived
- **Rule:** `simple_effects_editor ctl guide` prints `crates/simple_effects_editor/AGENTS.md`
  as the binary was built with it (`control::cli::GUIDE`) and exits 0. It needs no editor and
  no address; `--addr ADDR` or `--json` anywhere on the line change nothing; with any other
  word beside it the command is refused. `control::cli::offline` is the pure decision: the
  help for `--help` or `-h`, the guide for `guide`, nothing for every other command line.
  `ctl --help` lists `guide`, and the editor's own `--help` names it. `control::cli::COMMANDS`
  is the list of the commands: `request` refuses every other word as unknown, whatever
  follows it; the words of the help's entries (each entry's left column) that are commands are
  exactly that list, and every entry starts with one; every command of the list appears in
  the guide as `sfx COMMAND`. (A command's sub-forms, such as `curve … tangent`, are not
  compared.) The guide says how to call the command line from a checkout and from an
  installed editor (the installation line of SFX-199, with the version the binary was built
  as; amended 2026-11-29: it was `cargo install --locked simple_effects_editor`, which
  needs the crate on crates.io), which opens the
  `assets/effects` of the project it is started in (SFX-083) or the folders it is given; the
  `raw` and `act` examples that set a value are accepted on
  the editor's default effect. The repository's root has an `AGENTS.md` for agents that read
  that name: it points to `CLAUDE.md` (the rules of working on the library) and to the
  editor's guide.
- **Tests:** crates/simple_effects_editor/tests/it/control.rs

## The guide (REL3)

REL3 adds a user guide for a Bevy developer who has never seen the library: an mdBook under
`docs/guide/`, published by the Pages workflow under `guide/` beside the gallery and the API
docs. The READMEs stay the reference; the guide is the way in. Its tests hold it to the code
as far as text can be held: the Rust it shows is the examples' source, the effect file it
shows plays, and the presets, commands, flags and parameters it names exist. That a sentence
of its prose is true is a reviewer's work, not these tests'.

### SFX-251 The guide is a book whose code and names are the library's

- **Oracle:** derived
- **Rule:** `docs/guide/` is an mdBook: `book.toml` (a title, `src = "src"`, no preprocessor,
  the book written to `target/guide`) and `src/SUMMARY.md`, which links nine chapters in this
  order: introduction, getting started, concepts, using the presets, effect files, making an
  effect in the editor, working with an agent, performance, determinism and the spec. Every
  file `SUMMARY.md` links exists, and every Markdown file of `src/` but `SUMMARY.md` is
  linked in it exactly once. Each chapter starts with its one `# ` title and ends with a
  section `## Read on` that links somewhere.
  **Links.** A link from a chapter leads to another chapter's file; or into the repository,
  as `https://github.com/christ0pher/simple-effects/blob/main/PATH` (or `tree/main/PATH`)
  with a `PATH` that exists and, when it has a fragment, a heading of that file with that
  anchor; or to the published site beside the book: the gallery (`../index.html`) and the
  API docs (`../api/index.html`); or to another site.
  **Code.** A fenced block of the language `rust` holds nothing but `{{#include PATH}}` or
  `{{#include PATH:ANCHOR}}` lines, where `PATH` is an example of one of the crates
  (`crates/<crate>/examples/<name>.rs`: built by `just examples` and by CI, so what the guide
  shows compiles) and an `ANCHOR` is the region of that file between a line
  `// ANCHOR: name` and the next line `// ANCHOR_END: name`, with no other anchor inside it;
  a file that has anchors is included by its anchors only. A chapter that shows a part of an
  example also shows that example's `imports` region, which holds every `use` line of the
  file, so the reader has what the shown code needs. Any other Rust block is `rust,ignore` and at
  most 12 lines long; no block has another language string that starts with `rust`. The one
  other directive is a `ron` block that includes an effect file of the guide's own
  (`src/<name>.effect.ron`): each such file is included by a chapter, reads as the adapter's
  loader reads a file (`io::from_ron_with_looks` with the built-in looks), holds the effect
  its file name says, with a description, a provenance and a named control, and plays as its
  description says (`embers`: particles after two seconds at intensity 1, on average along
  the effect's `-Z` and above its origin; none at intensity 0).
  **Presets and effects.** In the guide's text, `ParticleEffect::named("<name>")`,
  `sfx open <name>` and `sfx select <name>` name a preset, a file
  `crates/bevy_simple_effects/assets/effects/<name>.effect.ron`; `--effect <name>` names a
  built-in effect (the editor's start knows no other); `<name>.effect.ron` is a preset's
  file, one of the guide's own, or one the chapter's own `sfx save_as <name>` makes; a link
  to a preset's card in the gallery is `` [`<name>`](../index.html#<name>) ``, its text the
  card's name, which is the card's `id` in `site/index.html`. In a region the guide
  includes, `ParticleEffect::named("<name>")` and `<name>.effect.ron` name a preset or an
  effect that example defines itself (`EffectDef::new("<name>")`). No example the guide
  includes or links defines an effect under a preset's name: a built-in effect or a loaded
  file and the example's own would replace one another in the registry. The presets
  chapter's section `## Built in` holds a table whose first column is exactly the adapter's
  built-in effects, in their order (`bevy_simple_effects::effects`' `builtin!` lines), each
  linked to its card.
  **Commands, flags and parameters.** Every `sfx COMMAND` the guide shows is a command of
  the editor's `control::cli::COMMANDS` (or `sfx --help`). Every flag it shows (`--name`) is
  in the help text of the program it stands with on its line: the editor's
  (`config::HELP`; also for a flag named alone in the prose and after `cargo run … --`),
  the command line's (`control::cli::CTL_HELP`, after `sfx` or `ctl`; `--help` too), or one
  of cargo's that the test names (`--example`, `--locked`, `--git`, `--tag`; the last
  amended 2026-11-29 with the installation line of SFX-199). A parameter path it
  shows, in a code span of its prose (`control.size`, `embers.quick.size`) or as what
  `sfx set` and `sfx get` are given, is a parameter (`param::params`) of one of the two
  effects it walks through, the built-in `thruster_flame` and its own `embers`, with
  `quick.X` read as `effect.quick.X`.
  **Names (a tripwire).** An inline code span of the prose stays on one line. One that is a
  single identifier (a placeholder in capitals without an underscore, as `NAME`, is none)
  is a word of the crates' sources and examples outside their comments (tests left out) or
  of the `justfile`, or a preset's name, an emitter or control of the two walked effects, or
  the guide's own shell function `sfx`; one that is a Rust path (`ParticleEffect::named`)
  stands in that code as that path. This catches a typo and a name that was removed or
  renamed; it does not prove that a name is what the guide says it is.
  **Building and publishing.** `devenv.nix` provides `mdbook`, and the `justfile` names its
  version (`mdbook_version`). The recipe `just guide` compares that version before it
  builds, keeps mdBook's exit status and searches its output, and fails on another version,
  on mdBook's failure and on a `WARN` or `ERROR` line; `just guide-serve` serves the book;
  `just check` runs `just guide`. `ci.yml`'s lint job and `pages.yml` install
  `mdbook@<that version>` with the same pinned install action and build the book in a step
  that fails the same way (`pipefail`, then the search of the log). `pages.yml` copies the
  book to `_site/guide` beside the gallery and `api/`. `scripts/gallery-page.py` writes a
  link to `guide/` into `site/index.html`, and the top-level README links the published
  guide (`https://christ0pher.github.io/simple-effects/guide/`) and its source.
- **Tests:** crates/simple_effects/tests/it/packages.rs

## The site (REL4)

REL4 makes the gallery page the project's site: a front page, a page for every preset and
clips of three of them, static files under `site/` that the Pages workflow publishes as they
are committed (SFX-203). What a page says about a preset is the library's own reading of its
effect file, and tests hold what can be read from that file to it (SFX-252, "What the tests
hold"): a preset whose name, description, duration, prewarm, controls or capacity changed
fails them until the site is made again. What only a rendering shows is not held: the
measured numbers and the pictures themselves. That a page reads well and a picture looks
right is a reviewer's work, not these tests'.

### SFX-252 The site: a front page, a page per preset, clips and their data

- **Oracle:** derived
- **Rule:**
  **Data.** `site/presets.json` holds an entry for every preset and no other, in the order of
  their names: its `name`, `description`, `duration` (seconds; `null` for one that loops),
  `prewarm`, its `controls` in the file's order (each its `name`, `title`, `kind` `slider` or
  `color`, `unit`, `description`, a slider's `range` and `default`, a colour's `default`), its
  `cost` and, for a preset with a clip, the `clip`'s `kind`, `start`, `frames`, `fps` and
  `fade`. `scripts/gallery.sh` writes it from what the running editor's control server replies
  (`effects`, `get effect.duration effect.prewarm`, `quick`, `status`;
  `scripts/gallery-page.py data DIR OUT` puts the replies together), so every value is the
  library's reading of the effect file and nothing reads RON by other means. The cost is
  `status` at the moment the script's `shot` table names for the preset (asked for once six
  frames have been drawn since the seek: a reply's counts are those of the frame before it, a
  GPU emitter's of one earlier still), before the script changes anything for the picture: the
  live `particles`, the `capacity` (the sum of the emitters' capacities), the `draws` and the
  `lights` cast at that moment, with what they were measured under (`at`, the table's seconds
  since the effect's start; `motion`, the table's `still` or `line`; `intensity` 1 and `lod`
  1; `copies` 1; the `viewport`, 960 x 540; every control at its default, without a variant's
  share of a spread: the view's `variance` off, SFX-277). That moment is the still's, but for
  a preset whose still is searched from there (the script's `follow`: `magic_projectile` and
  `disc_projectile`, each shown at the first later moment its node flies the right way).
  Amended with the arena packs (2026-12-02): `disc_projectile` follows too (SFX-261), and the
  intensity a picture's lift set for the preset before is set back to 1 before the data.
  **What the tests hold.** Against the effect file as the library reads it: an entry's `name`,
  `description`, `duration` and `prewarm`; its controls' number, order and each one's `name`,
  `title`, `kind`, `unit`, `description`, `range` and `default`; `capacity` as the emitters'
  sum, `particles` within it and `lights` within the effect's light budget; and in the page
  the description, whether it loops, the controls' table, the snippet and the capacity.
  Against the script: `cost.at` and `cost.motion` as the `shot` table has them (a preset the
  table does not name takes its default line); `intensity`, `lod` and `copies` 1 and the
  viewport 960 x 540; a `clip` entry for the featured presets and no other, each as the `clip`
  table has it, with the script's `fps` and `fade`. Not held, because only a rendering on a
  GPU gives them: the measured `particles`, `draws` and `lights` beyond those bounds, and what
  a picture shows (two stills or thumbnails that changed places pass). That the pages say what
  the data file says is the generator's check.
  **The generator.** `scripts/gallery-page.py` writes the pages from that file alone (and the
  install lines from the guide): `site/index.html`, `site/style.css` and
  `site/effects/<name>.html` for each entry; it refuses a data file whose names are not
  exactly the presets' or whose cost was measured with other than one copy (a page says "one
  effect"). With `--check` it writes nothing and fails when one of these files differs from
  what it would write or `site/effects/` holds a page of no preset. `just pages` writes them
  (no GPU), `just pages-check` checks them, `just check` runs that, and so does `ci.yml`'s
  lint job (`python3 scripts/gallery-page.py --check`); `just gallery` runs
  `scripts/gallery.sh`: the stills, the thumbnails, the clips, the data, then the pages. The
  script refuses a name that is no preset and a flag it does not know before it builds
  anything, renders into a work directory, and moves the stills, thumbnails, clips and the
  data file into `site/` together once all of them are made, so a run that fails leaves
  `site/` as it was and no picture stands beside older data. Besides the editor the script
  calls `jq` and `ffmpeg` (its `libwebp`, `libwebp_anim` and `libx264` encoders), which
  `devenv.nix` provides.
  **The front page** has, in this order: what the library is (the same particles bit for bit
  from the same definition, seed, inputs and time steps, as the guide's chapter on determinism
  says it); the install lines, which are the first `toml` block of the guide's "Getting
  started"; links to the guide (`guide/`), the API docs (`api/`) and the repository; the three
  featured presets `campfire`, `vacuum_explosion` and `wind_gust_debris`, each a `<figure
  class="clip">` with its clip, its name as a link to its page and its tagline (SFX-203);
  then, under the heading "The presets" (built in are only the seven the plugin registers),
  the cards (SFX-203). The two sections, the clips' and the cards', each have an `aria-label`.
  Its only pictures from `gallery/` are these three clips' posters; every card shows a
  thumbnail.
  **A preset's page** has its name; whether it loops (and its prewarm, when it has one) or is
  a one-shot (its duration); its still (`../gallery/<name>.webp`), or for a featured preset
  its clip; its whole description; a table of its controls, one row per control of the effect
  file in the file's order: the name, the kind, the range (`MIN to MAX` and the unit; `linear
  RGB` for a colour), the default (a colour's three numbers) and the control's description,
  and for a preset without controls a sentence saying so instead; the snippet; its cost (live
  particles of the capacity, draws, lights) with a sentence that names the moment, intensity
  1, level of detail 1, the controls at their defaults and whether the effect stood still; a
  link back to its card (`../index.html#<name>`) and links to the pages of the presets before
  and after it by name.
  **The snippet** is Rust that spawns the preset as the adapter's examples do: a function that
  spawns `ParticleEffect::named("<name>")`, `EffectInputs::intensity(1.0)`,
  `EffectControls::new()` followed by `.slider("<control>", <default>)` or
  `.color("<control>", Vec3::new(<r>, <g>, <b>))` for every control in the file's order
  (nothing of it for a preset without controls), `DespawnWhenFinished` exactly when the preset
  has a duration, and `Transform::default()`; its `use` line names exactly the adapter's items
  it uses, each one public at the adapter's root. A second block loads the shipped directory,
  `EffectFilesPlugin::new(effects::DIR)`, with its own `use` line. Every one of the adapter's
  forms among these stands in an example of the adapter (which `just examples` and CI build).
  **The clips.** Each featured preset has `site/clips/<name>.mp4` (H.264 High profile in an
  `avc1` track of 960 x 540, so 8 bit 4:2:0; 30 frames a second; no sound track; the `moov`
  box before the `mdat` box, so it plays while it loads; at most 2 MiB) and
  `site/clips/<name>.webp` (an animated WebP of 640 x 360 that loops for ever and plays as
  long as the MP4, to a tenth of a second; its encoder joins frames that are the same; at most
  2 MiB), and `site/clips/` holds nothing else. `scripts/gallery.sh` renders them in the
  offscreen editor frame by frame, with the still's lift, camera, exposure and scene: a
  `seek`, then one `screenshot --viewport` for every two `step`s. Offscreen the editor's clock
  is a fixed 1/60 s a frame and a seek plays the effect again from its definition and seed, so
  the same command gives the same frames (the particles are the same; of three runs' 495
  frames, 13 differed between the first two and 57 between the last two, each in one to three
  pixels by one step of one colour, which the GPU rounds either way). Its `clip` table names
  the featured presets and no other, each with a kind, a start and a number of frames. A
  `loop` (`campfire`, `wind_gust_debris`) is that many frames from the start, the last 15 of
  them faded into the 15 frames before the start, so the last frame leads into the first; it
  starts at the still's moment (the `shot` table's), so its poster shows its first frame (to
  one step of a colour: `campfire`'s still and first frame differ by that in 4167 pixels
  around the smoke, since a seek and the steps after one count the time a little differently).
  A `once` (`vacuum_explosion`) is the effect from its start (0) for that many frames, at most
  3 s of them, the last 15 faded into the empty scene, which is then held for 15 frames more
  before the clip starts again: the clip shows the effect until its light is nearly gone, not
  its last specks. The empty scene is one more frame, taken 3 s after the clip's last, where
  no particle may be left; and the last frame before the fade may differ from it by no more
  than half a step of 255 in the mean of its grey values (the absolute differences' mean): the
  script fails on either.
  **The markup.** The pages are static HTML and CSS: no `<script`, `<iframe`, `<object` or
  `<embed`, no `style=` or `on…=` attribute, and the stylesheet has no `url(` and no
  `@import`. Nothing is fetched from another site: a `src` or `poster` is relative, and the
  only absolute addresses are links to the repository
  (`https://github.com/christ0pher/simple-effects`…). Every other reference is relative
  without a leading `/`, so the site works under any path, and it resolves: to a file under
  `site/`, with a fragment to an `id` of that page; or into `guide/` (the book itself or a
  chapter of SFX-251's list as `<chapter>.html`); or into `api/` (its index, which is
  `site/api-index.html`, published by the workflow as `api/index.html` and therefore read with
  `api/` as its place; a crate's `index.html`; or
  `api/bevy_simple_effects/[<module>/]struct.<Name>.html` for a `pub struct <Name>` in the
  adapter's `src/lib.rs` or in `src/<module>.rs` of a `pub mod`). Every page has a `lang` and
  a viewport `meta`; the front page and the presets' pages share the stylesheet
  `site/style.css` and have no `<style>` of their own. It declares `color-scheme: light dark`,
  follows `prefers-color-scheme` and, under `prefers-reduced-motion: reduce`, hides a clip
  that plays by itself and shows the one that waits. A clip is two `<video>` elements with the
  still as `poster`: `class="motion"` with `autoplay loop muted playsinline` and `controls` (a
  clip that plays by itself can be paused), whose `<source>` has
  `media="(prefers-reduced-motion: no-preference)"`, and `class="rest"` with `controls` and
  `preload="none"` and without `autoplay`. Every `<img>` has its preset's tagline as its `alt`
  and its picture's `width` and `height` (960 and 540 for a still, 480 and 270 for a
  thumbnail), every `<video>` an `aria-label` that starts with the tagline and 960 and 540.
  What can scroll sideways on a narrow screen, a `<pre>` and the controls' table's `<div
  class="scroll">`, can be reached by keyboard and says what it is: `tabindex="0"`,
  `role="region"` and an `aria-label`.
  **The README** at the top level shows the three animated WebPs and no other picture (`<img
  src="site/clips/<name>.webp" alt="…">`, the alt text naming the preset), each inside a link
  to the preset's page on the published site
  (`https://christ0pher.github.io/simple-effects/effects/<name>.html`).
- **Tests:** crates/simple_effects/tests/it/packages.rs

## The repository: two branches and the files a contributor meets (REL5)

REL5 prepares the repository for people who are not its maintainer: a branch for the work and
a branch for what is released, and the files GitHub shows someone who wants to report a
problem or send a change. The tests hold what a file can hold: the workflows' triggers, the
commands and links the texts name, the forms' shape. What only GitHub's settings hold (the
default branch, the rulesets that protect the two branches) is REL6's script; how GitHub reads
the forms and `CODEOWNERS` is seen on GitHub, not here.

### SFX-253 Work on `develop`, releases on `main`, and the community files

- **Oracle:** derived
- **Rule:**
  **Branches.** `develop` is the branch the work happens on and the one pull requests go to
  (the repository's default branch). `main` holds what is released and nothing else: it
  receives `develop` at a release, the tags `v*` point at it, and the site is built from it
  (SFX-203).
  **Workflows.** `ci.yml`'s `push` and `pull_request` triggers each name exactly the branches
  `develop` and `main`, and it can be started by hand (SFX-200). `pages.yml` is triggered by a push to `main` and by hand
  (`workflow_dispatch`), by nothing else, and names no other branch. `tag.yml` is triggered by
  a push to `main` and by nothing else (SFX-349). `bevy-main.yml` has no
  `push` or `pull_request` trigger (its schedule runs on the default branch).
  `.github/dependabot.yml` gives every `package-ecosystem` entry `target-branch: develop`, so
  the updates' pull requests go where the work goes.
  **The guard.** `ci.yml`'s last job, `release-only` ("main receives releases only"), runs for
  a pull request into `main` (`if: github.event_name == 'pull_request' && github.base_ref ==
  'main'`; for every other event it is skipped, which a required check counts as passed) and
  fails unless the head is a branch of this repository (the head repository's full name is
  `$GITHUB_REPOSITORY`) named `develop`, `release/…` or `hotfix/…` (with something after the
  slash). It needs no checkout and uses no action: it reads only the event. The head's branch
  and repository names are text a pull request's author chooses, so they reach the script as
  environment variables (`HEAD_REF: ${{ github.head_ref }}`, `HEAD_REPO: ${{
  github.event.pull_request.head.repo.full_name }}` under the step's `env:`) and the script
  reads `"$HEAD_REF"` and `"$HEAD_REPO"`; no `run:` script of any workflow holds a `${{`
  expression.
  **`CONTRIBUTING.md`** at the root has these sections, in this order: "The environment"
  (devenv; without Nix the toolchain `rust-toolchain.toml` pins and, of the tools
  `devenv.nix` provides, `just`, `cargo-nextest`, `mdbook` at the `justfile`'s
  `mdbook_version`, and `jq` and `ffmpeg` for the site's pictures), "The checks" (a block
  with `just check`, `just test-gpu`, `just spec`, `just guide` and `just pages`), "How a
  change is made" (the rule in `docs/spec.md` first, tests that name their rules with
  `// spec: SFX-NNN`, a test is never loosened, a new field is opt-in with `serde(default)`,
  a visual change comes with pictures from before and after, `CHANGELOG.md`), "What does
  not go in" (amended 2026-11-29, see below: no copied third-party content, no new
  dependency without the maintainer's agreement, no `unsafe` and no platform-specific code
  in the crates, no personal data), "Branches and pull requests" (against `develop`; what
  `main` is), "Commits", "Working with agents" (welcome under the same rules; `AGENTS.md`), and
  "Licence" (`MIT OR Apache-2.0`, with the sentence Rust projects use: a contribution is
  dual licensed as the work is, without additional terms). Every `just NAME` it shows is a
  recipe of the `justfile` (the word stands in it for nothing else). It links the code of
  conduct, `SECURITY.md` and each crate's own `CONTRIBUTING.md`.
  **What does not go in** (amended 2026-11-29, the user's decision: the rule read "no
  third-party data: no numbers, no names, …", which also forbade what every effect library
  does, taking an idea and building it anew). *No copied third-party content*: nothing is
  copied from a game's files or from another library's assets or sources (no textures,
  meshes, effect definitions or data tables, no code or text taken over); inspiration is
  welcome and expected (how an effect looks in a game, a technique from a book, a paper or
  a talk, how another engine solves a problem), built anew, with where the idea came from
  said in a preset's `provenance` or a rule's `Source:` line; reference material of one's
  own stays under `local/`, which is ignored. The same rule, in a sentence each, stands in
  the pull-request template, the guide's chapter on determinism, the root's `AGENTS.md`, the
  top-level `README.md` and the skill `effect-live-session`; none of them, and no other
  Markdown file but this spec (which quotes it here), `CLAUDE.md` and the records
  `docs/HISTORY.md` and `docs/STATUS.md`, still says "third-party data". *Dependencies*, as the manifests have them: the library uses Bevy's
  own concepts; Avian only behind the optional `avian` feature, for particles as physics
  bodies and obstacles (the adapter's `avian3d` is `optional`, behind its feature `avian`,
  which is not among its defaults, and is its only dependency besides `bevy` and the core;
  the editor's `avian` feature is the adapter's and is among its defaults); egui in the
  editor and nowhere else (`bevy_egui` stands in the editor's manifest alone). *Platforms*:
  the three crates hold no platform-specific code (no `cfg(target_os`, `cfg(windows)`,
  `cfg(unix)`, `target_family` or `target_arch`, as an attribute or as `cfg!`, under
  `crates/*/src`); the repository's scripts are bash and Python, and the tests that run
  them are Unix-only. A citation `src/…` in a rule's Source line points into the Freelancer
  decompilation the library was modelled on, for information; no Markdown file but this
  spec, `CLAUDE.md` and the records calls it public domain.
  **`CODE_OF_CONDUCT.md`** at the root adopts the Contributor Covenant, version 2.1, by
  reference (`https://www.contributor-covenant.org/version/2/1/code_of_conduct/`): the
  Covenant's text is not in the file, which is at most 40 lines long and says in the
  project's own words what that means here, where it applies and how to report a problem.
  The project publishes no e-mail address: a report goes to the maintainer through the GitHub
  profile `https://github.com/christ0pher`, or to GitHub.
  **Templates.** `.github/ISSUE_TEMPLATE/bug_report.yml` and `feature_request.yml` are GitHub
  issue forms: a `name`, a `description` and a `body` whose items each have a `type`
  (`markdown`, `input`, `textarea` or `dropdown`); a `markdown` item has a
  `value`, every other item an `id` (letters, digits, `-` and `_`; no two alike in a form)
  and a `label` (no two alike in a form), a `dropdown` its `options`. The bug report asks
  for the version or commit (`version`), the crate (`where`, a dropdown), the platform
  (`platform`), the GPU and backend (`gpu`), the effect file or a minimal one (`effect`),
  the steps (`steps`), what happened (`happened`), what was expected (`expected`) and
  pictures (`pictures`), in this order, and all but the pictures must be filled in
  (`required: true`); the feature request for the use case (`use-case`), a proposal
  (`proposal`), whether it is data in `EffectDef` (`data`, a dropdown) and what is done
  today instead (`alternatives`), of which the use case and the choice must be filled in.
  `.github/ISSUE_TEMPLATE/config.yml` keeps blank
  issues allowed (`blank_issues_enabled: true`) and has two `contact_links`, each with a
  `name`, a `url` and an `about`: the published guide
  (`https://christ0pher.github.io/simple-effects/guide/`) and, for security problems, the
  repository's private vulnerability reporting (`…/security/advisories/new`; SFX-201).
  `.github/PULL_REQUEST_TEMPLATE.md` is a checklist that says what `CONTRIBUTING.md` says:
  the target `develop`, the rule and its tests, `just check`, `just test-gpu` when drawing
  changed, pictures for a visual change, `CHANGELOG.md`, no copied third-party content; every
  `just NAME` it shows is a recipe.
  **Owners.** `.github/CODEOWNERS` has one rule, `* @christ0pher`.
  **Links.** In `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` and the top-level `README.md` and
  `AGENTS.md`, a relative link leads to a file or folder of the repository, and with a
  fragment to a heading of that file. The templates and forms are shown outside the tree
  (in an issue or a pull request), so they hold no Markdown link at all. In all of these
  files, an address that names `christ0pher` is the maintainer's profile
  (`https://github.com/christ0pher`), the published site
  (`https://christ0pher.github.io/simple-effects/…`), the repository itself, or under it
  `blob/BRANCH/PATH` or `tree/BRANCH/PATH` with `BRANCH` `develop` or `main` and a `PATH`
  that exists, or `security/advisories/new`.
  **Pointers.** The top-level `README.md` has a section `## Contributing` that links
  `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` and `SECURITY.md` and names both branches; the
  root's `AGENTS.md` names both branches and links `CONTRIBUTING.md`; `CHANGELOG.md` names
  the rule.
  **No address.** No text file of the repository holds an e-mail address: a run of letters,
  digits and `._%+-`, an `@`, and a host of two or more labels of letters, digits and `-`
  separated by dots whose last label is two or more letters (so an action's `@<commit>` and a
  tool's `@<version>` are none). The files are the ones git knows, tracked or new and not
  ignored (`git ls-files --cached --others --exclude-standard`); in a copy without `.git`,
  every file outside `target/`. A file that is not UTF-8 is not text. Found on 2026-11-29:
  none, so none is excepted.
- **Tests:** crates/simple_effects/tests/it/packages.rs

## Security: the settings, hardened workflows, a release without a stored token (REL6)

REL6 writes down what GitHub is to enforce for this repository as files that can be reviewed,
with one script that sends them, and hardens the workflows: fixed runner images, the lock
file, exact tool versions, time limits, two linters for the workflows themselves, CodeQL, and
a release workflow that publishes to crates.io without a token stored anywhere. Nothing of
it is applied by this unit: the settings need a public repository on GitHub's free plan (the
script refuses a private one), and the maintainer applies them at the release
(`docs/RELEASING.md`). The tests hold the files to each other: the rulesets' required checks
to the workflows' job names, the allowed actions to the actions used, the texts to the
payloads, and that the script changes nothing unless it is told to. What GitHub does with a
payload is seen only once it is applied.

### SFX-254 The settings on GitHub are payload files and one script that sends them

- **Oracle:** derived
- **Rule:**
  **The script.** `scripts/github-settings.sh OWNER/REPO [--apply]` sends every payload with
  `gh api`. Without `--apply` it changes nothing: it prints `would send: METHOD PATH < FILE`
  for each request and reads the present settings to show them, and every read is `gh api
  --method GET` (gh would send a POST as soon as a request has a field). All its requests
  go through two functions: `now` (the reads) and `change` (everything else), which returns
  after printing unless `--apply` was given; `gh api` stands nowhere else in it. Any other
  argument, a second repository, or a name that is not `OWNER/REPO` ends it with status 2
  before gh is called. Then, before any request: without `gh` on the path, or with a `gh`
  that is not signed in (`gh auth status`), it says so and ends with status 1; so it does
  when the repository itself cannot be read.
  **Reads.** A read has three outcomes: an answer; nothing there (gh's `HTTP 404`); or a
  failure (any other refusal). What the script decides by (the repository's visibility, its
  branches, whether Pages exists, an environment's deployment patterns, the maintainer's id,
  the list of rulesets) is read through `need`: nothing there is an answer, and a failure
  ends an application with status 1 where it stands ("stopped, the rest is not applied"),
  while a dry run says that the read failed and goes on as if nothing were there. What it
  only shows is read through `state` and `switch`, which print the answer, "not there" or
  "not readable" with gh's reason, and decide nothing.
  **Applying.** With `--apply` it first reads the repository and stops with status 1,
  nothing sent, when it is not public or has no branch `develop` or no branch `main`; a dry
  run of a repository that is not public says that `--apply` would refuse it. It is
  idempotent: settings are set (`PATCH`, `PUT`), a ruleset is found by its name and updated
  (`PUT …/rulesets/ID`) or created (`POST …/rulesets`), the Pages site is updated (`PUT`)
  where there is one and created (`POST`) where there is none, and an environment's one
  deployment pattern is added when it is missing while every other pattern is removed
  (`DELETE …/deployment-branch-policies/ID`).
  **Reading back.** A run without `--apply` is also how the settings are read back. Besides
  each setting's present state (Dependabot alerts as on or off, each environment's
  deployment patterns) it reads every ruleset that has a file by its id and says whether it
  is "as its file" or in what it "DIFFERS": the `enforcement`; the `bypass_actors` (as many
  as the file's, each of the file's among them); the refs (`conditions.ref_name`'s `include`
  and `exclude`, equal); the `rules` (as many as the file's, each rule of the file with its
  parameters among them, and the required checks' names equal and in the file's order). A
  ruleset on GitHub that has no file is named, an active one in capitals; the script leaves
  it as it is.
  **Portable.** It runs with the bash of macOS (3.2) and needs nothing but `gh` and the usual
  tools. The tests run it with a stand-in for `gh` first on the path that records its calls
  and answers from a table (on Unix: the script is a maintainer's tool, not the library's),
  with the `bash` of the path and, where `/bin/bash` is version 3.2, with that too.
  **The payloads** are JSON files, each sent as it stands; with `--apply` each of them is
  sent, and nothing else has a body. Under `.github/settings/`: `repository.json` (`PATCH
  /repos/OWNER/REPO`: `default_branch` `develop`, merge commits, squashes and rebases
  allowed, `allow_auto_merge` false, `delete_branch_on_merge` true); `security.json` (the
  same request: `secret_scanning` and `secret_scanning_push_protection` `enabled`);
  `actions-permissions.json` (`PUT …/actions/permissions`: `enabled`, `allowed_actions`
  `selected`, `sha_pinning_required` true); `actions-selected.json` (`PUT
  …/actions/permissions/selected-actions`: `github_owned_allowed` true, `verified_allowed`
  false, and `patterns_allowed` exactly `OWNER/REPO@*` for every action the workflows use
  that is not of the owners `actions` or `github`, in the order of their names);
  `actions-workflow.json` (`PUT …/actions/permissions/workflow`:
  `default_workflow_permissions` `read`, `can_approve_pull_request_reviews` false);
  `actions-fork-approval.json` (`PUT …/actions/permissions/fork-pr-contributor-approval`:
  `approval_policy` `all_external_contributors`); `pages.json` (`POST` or `PUT …/pages`:
  `build_type` `workflow`); `environment-github-pages.json`, `environment-release-tag.json`
  (amended with REL8, SFX-349) and `environment-release.json`
  (`PUT …/environments/NAME`: custom deployment patterns; `release` also with
  `prevent_self_review` false and one reviewer of type `User` whose `id` is the placeholder
  `"MAINTAINER_ID"`, which the script replaces by the numeric id of `OWNER` as it sends the
  file); `environment-github-pages-policy.json` and `environment-release-tag-policy.json`
  (the branch `main`) and `environment-release-policy.json` (the tag pattern `v*`), sent to
  `…/deployment-branch-policies`. Without a payload: `PUT …/vulnerability-alerts`, `PUT
  …/automated-security-fixes`, `PUT …/private-vulnerability-reporting`.
  **The rulesets** are under `.github/rulesets/`, each file's `name` its file name, all
  `active`: `main.json` (the branch `refs/heads/main`: `deletion`, `non_fast_forward`, a
  `pull_request` rule with 0 approvals whose only merge method is `merge`, and
  `required_status_checks`; no bypass); `develop.json` (`refs/heads/develop`: `deletion`,
  `non_fast_forward`; no bypass); `develop-pull-requests.json` (`refs/heads/develop`: a
  `pull_request` rule with 0 approvals and the same `required_status_checks`; bypassed
  `always` by the repository role admin, `actor_id` 5 of `RepositoryRole`: the maintainer and
  their agents push units directly); `tags.json` (the tags `refs/tags/v*`: `deletion`,
  `non_fast_forward`, `update`; no bypass); `tags-creation.json` (the same tags: `creation`,
  bypassed by the admin role and, amended with REL8, by a deploy key, `actor_type` `DeployKey`
  with an `actor_id` of `null`, so only these create a release's tag). A bypass is a ruleset's,
  not a rule's: that is why what the admin may bypass stands in rulesets of its own.
  **The required checks** of `main.json` and `develop-pull-requests.json` are the same list:
  exactly the names GitHub reports for the jobs of the workflows that run for a pull
  request (`ci.yml` and `codeql.yml`): a job's `name`, once for every value of its matrix
  where the name holds `${{ matrix.KEY }}`; each with `integration_id` 15368 (GitHub Actions,
  so no other app's status of that name counts). Neither list asks for a branch that is up
  to date (`strict_required_status_checks_policy` false). A job that an `if:` skips reports
  as passed, but under its name as written: a job with a matrix in its name has no `if:`
  (GitHub evaluates a job's `if` before its matrix), and no job has `continue-on-error` (a
  required job that fails must fail).
  **Public only.** On the free plan the rulesets, secret scanning, private vulnerability
  reporting, the approval of forks' workflows, Pages, the environments and the
  `patterns_allowed` exist for a public repository only; the script's head says so for each.
- **Tests:** crates/simple_effects/tests/it/packages.rs

### SFX-255 Hardened workflows: fixed images, the lock file, exact versions, time limits

- **Oracle:** derived
- **Rule:** in every workflow under `.github/workflows/`: every job runs on a runner image
  named by its version, `ubuntu-26.04`, `macos-26` or `windows-2025` (a `runs-on` names one,
  or `${{ matrix.os }}` whose values are these; no label ends in `-latest`); every job has a
  `timeout-minutes`; every workflow has a `concurrency` group. Every cargo command of a
  script that resolves dependencies (`build`, `check`, `clippy`, `doc`, `nextest`, `package`,
  `publish`, `test`) carries `--locked`, with two exceptions that change the lock file on
  purpose and say so in a comment: `ci.yml`'s `bevy-range` job (`cargo update`) and
  `bevy-main.yml` (the `bevy` dependency replaced). Every tool a workflow installs has an
  exact version: a `tool:` of the install action is `NAME@X.Y.Z` (`cargo-nextest`, `mdbook`,
  `zizmor`), and actionlint is fetched by its version with its checksum (SFX-256); the
  toolchain is the pinned one, but in the `msrv` job, which installs the workspace's
  `rust-version` (a minor version: rustup takes its newest patch), and in `bevy-main.yml`,
  which takes the newest stable Rust on purpose (SFX-202).
  **Nothing else is fetched or installed by a script.** The lines of the workflows' scripts
  that install or fetch something are exactly these: the system libraries (`sudo apt-get
  update && sudo apt-get install -y --no-install-recommends` with the four Bevy libraries,
  the same line wherever it stands), the two `rustup toolchain install` lines, actionlint's
  archive (`curl` to `github.com/rhysd/actionlint/releases/download/`, followed by its
  `sha256sum --check`), and `release.yml`'s read of crates.io's index (`curl` to
  `index.crates.io`). No script pipes anything into a shell, and none calls `cargo install`,
  `cargo binstall`, `pip`, `npm`, `brew`, `docker` or `git clone`.
  **Caches.** The jobs whose output is published restore no cache: `pages.yml`'s `build`
  (a run on `main` could restore a cache that a run on the default branch `develop` wrote)
  and every job of `release.yml`.
  **Age.** Dependabot proposes a version seven days after its release (SFX-201); an action
  or a tool that is taken by hand is at least that old on the day it is taken.
  Not pinned, and said so in `SECURITY.md`: the image behind a label, the system libraries,
  rustup's download, and what the actions fetch themselves.
- **Tests:** crates/simple_effects/tests/it/packages.rs

### SFX-256 The workflows are linted, with the same versions in CI and in `just check`

- **Oracle:** derived
- **Rule:** `ci.yml` has a job `lint-workflows` ("workflow linters") that runs zizmor
  (`zizmor --pedantic --no-progress .github/`, with the run's token as `GH_TOKEN` for its
  online audits) and actionlint (`actionlint -shellcheck= -pyflakes=`: without the two tools
  whose versions would be the runner's). zizmor is installed by the pinned install action as
  `zizmor@VERSION`; actionlint, which that action does not offer, is the release archive
  `actionlint_VERSION_linux_amd64.tar.gz` of `rhysd/actionlint`, fetched by curl and compared
  with a SHA-256 written in the step (`sha256sum --check`) before it is unpacked. The
  `justfile` names both versions (`zizmor_version`, `actionlint_version`), and they are the
  ones `ci.yml` installs; `devenv.nix` provides both tools; the recipe `just lint-workflows`
  compares each tool's version with the justfile's before it runs the same two commands
  (zizmor with `--offline`: it needs no token), and `just check` runs it. A finding is
  mended in the workflow; none is switched off. `.github/actionlint.yaml` names the one label
  actionlint's version does not know yet, `ubuntu-26.04`, with the reason in its comment.
- **Tests:** crates/simple_effects/tests/it/packages.rs

### SFX-257 CodeQL

- **Oracle:** derived
- **Rule:** `.github/workflows/codeql.yml` runs for pushes and pull requests to `develop`
  and `main`, on a weekly schedule and by hand (`workflow_dispatch`). Its one job, `analyze`, has a matrix over the
  languages `actions` and `rust` and is named `analyze (${{ matrix.language }})`; it checks
  the repository out, starts `github/codeql-action/init` with that language and `build-mode:
  none` (Rust is analysed without a build) and ends with `github/codeql-action/analyze`
  with the category `/language:LANGUAGE`, both actions pinned to the same commit. Code
  scanning is free for public repositories only, so while the repository is private the two
  CodeQL steps are skipped (`if: ${{ !github.event.repository.private }}` on each) and the
  job passes. The condition stands on the steps and the job has no `if`: a job's `if` is
  evaluated before its matrix, and a job skipped by it reports the name as written, not
  `analyze (actions)` and `analyze (rust)`, which the rulesets require (SFX-254). Its
  permissions are those of SFX-201.
  **The tests are not analysed** (amended 2026-11-30: the first runs raised alerts in the
  tests, all false positives). The `init` step names a configuration file, `config-file:
  ./.github/codeql/codeql-config.yml`, and has no other input than `languages`, `build-mode`
  and that one. The file's only setting is `paths-ignore`, and its entries are exactly the
  crates' test directories: `crates/NAME/tests` for every crate that has one, by name, each
  the directory's path without a wildcard. The tests are not shipped (no file of a crate's
  `tests/` is part of a library or of the editor's binary), and every test that reads a JSON
  line of the editor's control connection would raise `rust/unsafe-deserialization` on its
  pull request. Nothing under a crate's `src/` is ignored, so the unit tests inside the
  sources stay analysed. No query is switched off: the file has no `query-filters`, no
  `disable-default-queries`, no `queries` and no `packs`, and the step has no `queries`,
  `packs` or `config` input. The file's comment gives the reason and where GitHub documents
  that `paths-ignore` applies to Rust analysed without a build. The file reaches both
  languages; the `actions` analysis reads the same files as before, because the ignored
  directories hold none of the files it reads (`action.yml`, `action.yaml`, `actions.lock`).
- **Tests:** crates/simple_effects/tests/it/packages.rs

### SFX-258 The release workflow publishes without a stored token

- **Oracle:** derived
- **Rule:** `.github/workflows/release.yml` runs for a pushed tag `v*` and for nothing
  else. Each tag is a concurrency group of its own (`release-${{ github.ref_name }}`, nothing
  cancelled), so a release is never cancelled by another tag's and never waits for it (in
  one group, a third run would cancel the second while it waits). Four jobs:
  `verify` checks the tag out with every branch's history (`fetch-depth: 0`) and fails
  unless the tag's commit is on `main` (`git merge-base --is-ancestor HEAD origin/main`), the
  tag without its `v` is the workspace's `version` in `Cargo.toml`, and `CHANGELOG.md` has a
  section `## [VERSION]`.
  `package` needs `verify` and builds every crate from its package (`cargo package
  --workspace --locked`). It is the job that compiles the dependencies, their build scripts
  and procedural macros, so it has the workflow's read-only token, no environment and no
  `permissions` of its own.
  `publish` needs `package` and runs only when the repository says so (amended 2026-11-29:
  0.1.0 is released as a tag, without crates.io): its `if` is `vars.PUBLISH_TO_CRATES_IO ==
  'true'`, a repository variable read where the job is decided, never in a script. A
  variable that is not set reads as an empty string, so without it the job is skipped.
  Everything that can reach crates.io stands in this job and nowhere else in the workflow:
  the environment `release`, `id-token: write`, the auth action, `CARGO_REGISTRY_TOKEN` and
  `cargo publish`. The job compiles nothing: its only cargo command is `cargo publish …
  --no-verify`. It lists the crates whose version is not in crates.io's index yet, in the
  order `simple_effects`, `bevy_simple_effects`, `simple_effects_editor`, which is the order
  of their dependencies on each other in the crates' manifests. For each it reads
  `https://index.crates.io/PREFIX/NAME` (a line per version): the answer 200 with a line of
  that version is a version that is there; 200 without one and 404 (no such crate) are
  versions to publish; any other answer, and a read that fails, ends the job. When there is
  a crate to publish it asks crates.io for a token with the pinned
  `rust-lang/crates-io-auth-action` (trusted publishing) and publishes each listed crate
  with `cargo publish -p NAME --locked --no-verify`, the token given as
  `CARGO_REGISTRY_TOKEN`. When there is none, as after a first publication by hand (trusted
  publishing needs a crate that exists), it publishes nothing.
  `github-release` makes the release for the tag with `gh release create --verify-tag` and
  the changelog's section of that version as its notes, unless the release exists. It
  needs `package` and `publish` and does not depend on `publish` having run: GitHub skips a
  job whose needed job was skipped unless its own condition lets it go on, so its `if` is
  `${{ !cancelled() && needs.package.result == 'success' && (needs.publish.result ==
  'success' || needs.publish.result == 'skipped') }}`: the packages were built, and the
  publication either succeeded or was not asked for; a publication that failed or was
  cancelled makes no release. (`package` needs `verify`, so a tag that `verify` refuses
  makes none either.)
  The workflow names no secret (`secrets.` stands nowhere in it; the tokens are
  `github.token` and the auth step's output), restores no cache, and takes the tag's name
  from `GITHUB_REF_NAME` in its scripts, never from an expression.
- **Tests:** crates/simple_effects/tests/it/packages.rs

### SFX-259 The release checklist and the security policy say what the files do

- **Oracle:** derived
- **Rule:** `docs/RELEASING.md` is the maintainer's checklist. A release is a tag
  `vVERSION` on `main` (amended 2026-11-29: the crates are not published to crates.io with
  it; that is a later section of its own; amended 2026-12-16 with REL8: the merge into
  `main` makes the tag, SFX-349, which was a signed one pushed by hand). Its sections, in this order: "A release" (the
  version and `cargo update --workspace`; the changelog and the texts, the installation
  lines among them, which `just check` holds to the version; the checks; `develop` into
  `main`, by a fast-forward push while the rulesets are not applied and by a pull request
  whose every check must pass once they are; the tag, which `tag.yml` makes; what
  `release.yml`'s jobs do, with the publication skipped; `main` back into `develop` after a
  merge commit); "The key that tags a release" (a pair made for this alone, its public half a
  deploy key with write access, its private half the secret `RELEASE_TAG_KEY` of the
  environment `release-tag`, the files deleted; how it is replaced); "Tagging by hand" (for a
  release `tag.yml` did not tag; the key told to git, an SSH key with `gpg.format` `ssh` or a GPG key, both with
  `user.signingkey`; `git tag -s` and `git tag -v`, which for an SSH key needs
  `gpg.ssh.allowedSignersFile`; the public key on the GitHub account, an SSH key as a
  signing key, for the tag to show as verified); "Once the repository is public" (`develop`
  pushed, `scripts/github-settings.sh` in a dry run, with `--apply` and again to read back,
  Pages, what no script sets); "What the rules mean for the work" (a red `develop` freezes
  `main`: as many required checks as the rulesets have, no bypass; CodeQL's first run; a
  renamed job); "Publishing to crates.io, later" (each crate's first version by hand with a
  token, `cargo publish -p NAME --locked` for the three crates in the order of SFX-258;
  then trusted publishing set up with the workflow `release.yml` and the environment
  `release`; then crates.io's "Require trusted publishing for all new versions"; then, and
  only then, the repository variable `PUBLISH_TO_CRATES_IO` set to `true`, from which on
  the workflow publishes; and the installation lines changed to the registry's form, with
  SFX-199); "Afterwards"; and "A fix for a released version". Every `just NAME` it shows is
  a recipe, every path of the repository it names in a code span or a link exists, the jobs
  it names are the workflow's, and the script is called as SFX-254 says.
  `SECURITY.md` says which versions get fixes, how to report a problem (SFX-201), what
  protects the repository and what does not. It says that the settings are in force only
  once the script is applied. It names every payload file of SFX-254, and what it says of
  one is what the file holds: `main`, `develop`'s deletion and forced pushes and the tags
  have no bypass, `main` is merged as a merge commit, the admin role bypasses `develop`'s
  pull requests and the creation of tags, which a deploy key may create too, no approving
  review is required, a fork's
  workflows wait for approval; Dependabot's days are the `cooldown`'s. Of a release it says
  what SFX-258 holds: a release is a tag that the workflow checks and makes a GitHub
  release of; the merge into `main` is what makes the tag, with the one secret the
  repository stores, and what that key could do in other hands; nothing is published to crates.io while the variable `PUBLISH_TO_CRATES_IO`
  is not `true`, and it is not set. Under "What it does not enforce" it says so of: reviews
  by a second person; direct pushes to `develop`; a release, which a rule does not gate but
  the maintainer's word (the admin role can tag any commit, a commit can carry another
  workflow, and whoever may set the repository's variables can switch the publication on;
  the maintainer's approval of the run is the last gate); the maintainer's own account or
  token, against which nothing holds; signatures; the first publication by hand; the GPU
  tests; what CI downloads unpinned (the image, the system libraries, the toolchain, the
  cargo-deny action's container, the advisory database, CodeQL's tools, Bevy's `main`); and
  a private repository.
- **Tests:** crates/simple_effects/tests/it/packages.rs

## The movement and hits pack (EP12)

EP12 (2026-12-02) adds five presets as files and nothing to the library: one-shots for a
body that moves, hits, appears and goes (a dash, a slam, a critical hit, a respawn, a death),
made first for an arena game's feedback and generic. Its one rule records what the files
claim, so that an edit which breaks a claim fails a test.

### SFX-260 The movement and hits pack's presets

- **Oracle:** derived, property, screenshot
- **Rule:** `dash_blink`, `ground_slam`, `crit_hit`, `spawn_in` and `death_poof` ship as files
  in the form `io::to_ron` writes. Each has its description and provenance (original, no
  data), a description on every emitter and at least four controls, whose descriptions name
  every target's path; the effect's description lists its controls in their order
  (`Controls: a, b, ….`), says how the game
  places it (`DespawnWhenFinished`), what `EffectInputs::intensity` is and that every emitter
  is in the effect's space (`space: Local`), which each is. With every control at its default
  the running definition is the file's own; every `Set` target of a slider holds, in the
  file, exactly what the slider sets at its default (`scale × default + offset`, bit for
  bit); every slider changes the running definition at either end, and back at its default
  it is the file's again. The sliders' ranges and defaults are those this rule names (the
  numbers' and `light` `0..3` and `0..4` at 1, `distortion` `0..2` at 1).
  **One preset for every player.** Each has a colour control `color` (SE22's per-instance
  values give each player's instance the player's colour): at another colour every colour of
  every emitter it reaches, at any intensity, particle age, effect age and place along a
  band, has that hue with the alpha it had, and so has the light layer's colour (a light on
  particles, `dash_blink`'s and `ground_slam`'s, is lit in its colour times the particle's
  hue: the hue's square; the others in the hue itself); `ground_slam`'s reaches
  the flash, the hot spot and both rings (and so the light on the flash) and leaves the
  `dust`, the `chips` and the `shock_lens` bit for bit as they were. A control of numbers
  (`dash_blink`'s and `spawn_in`'s and `death_poof`'s `amount`, `crit_hit`'s `streaks`,
  `ground_slam`'s `dust` and `chips`; each `0..3`) at 0 leaves its emitters without a
  particle all along and at 3 gives three times as many (each burst's count rounded down) at
  intensity 0, 0.5 and 1; `light` (`0..4`) at 0 leaves the light dark all along and at 2
  makes it twice as bright at every moment.
  **One-shots.** Each has a `duration` (`dash_blink` 0.5 s, `crit_hit` 0.2 s, `ground_slam`
  0.6 s, `spawn_in` 1 s, `death_poof` 0.5 s) and no prewarm; no emitter has a rate; every
  emitter but a beam (a band of joints, drawn while the effect plays) emits in bursts, each
  within the duration and none repeating. At intensity 0 and 1, over three seeds, each is
  finished after more than and within: `dash_blink` 0.9 and 1.1 s, `crit_hit` 0.4 and 0.5 s,
  `ground_slam` 1.6 and 2 s, `spawn_in` 1.35 and 1.6 s, `death_poof` 1.8 and 2.1 s.
  **Pools.** With every slider at its largest, every slider at its smallest and each slider
  alone at either end, at intensity 0 and 1 and two seeds, no emitter's live particles reach
  its capacity in 3 s.
  **On the CPU.** No emitter of the five is simulated on the GPU and none has an animation;
  each has one light layer; only `dash_blink` follows a target (SFX-239, whose list it
  extends).
  **One quad at any level of detail.** The emitters of one quad a burst (`dash_blink`'s
  `depart_flash`, `arrive_flash` and `arrive_ring`; `crit_hit`'s `flash`, `star` and `ring`;
  `ground_slam`'s `flash`, `ground_glow`, `ring`, `ring_slow` and `shock_lens`; `spawn_in`'s
  and `death_poof`'s `flash` and `ring`) and no other have `lod_scale` 1 (SFX-163): at a level
  of detail of 0.5 each still emits its one particle, while a single burst of many without a
  jitter on its count emits half (rounded down) and the others at most 0.6 of what they
  emit at full.
  **`dash_blink`:** the effect's origin is the middle of the body at the departure. The
  arrival follows target 0: the far ends of `trail_glow` and `trail_core` (`BeamEnd`), the
  offsets of `arrive_motes`, `arrive_flash`, `arrive_ring` and `arrive_sparks` (`Offset`) and
  the centre of `arrive_motes`' field 0 (`FieldCenter`), and the description names
  `EffectTargets`; without a target the arrival is the `distance` control's units along
  `+Z` (`1..20`, default 4). Wherever the entity stands and however it is turned, with a
  target and without (at a distance of 1.5, 4, 12 and 20): both bands run from the
  departure to the arrival (17 joints, within 0.001 units) while they show (to 0.3 s); the arrival's
  flash and ring stand at the arrival, the flash born 0.1 s after the start (none before) with
  the light on it, lit; a spark is born within 0.12 units of it (and a frame's flight); the
  departure's flash, puffs and motes stay within 1.6 units of the departure all their lives
  (1.1 s); the 18 motes
  are born a unit (0.8 to 1 unit) from the arrival and are drawn in to it, less than 0.2
  units away on average 0.2 s later. The bands are whole on the first frame (their ends
  faded in) and fade from the departure toward the arrival: at 0.06 and 0.1 s their alpha a
  fifth of the way along is less than 0.6 of that at nine tenths; from 0.3 s on it is 0
  everywhere.
  **`crit_hit`:** every emitter faces the camera (`Camera` or `Velocity`) and has no field but
  a drag: nothing falls. At intensity 0 and 1 every particle stays within a unit of the hit
  and no particle is larger than 1.6 units (four seeds); the streaks fly out in every
  direction (over those eight runs the mean of their directions is shorter than 0.25). The `size` control (`0.25..4`) scales the whole
  hit: at 0.25, 0.5, 2 and 4, at intensity 0 and 1, every particle is where the particle of
  the same seed is at size 1, times the size (within a thousandth of it and 0.0005 units),
  with its size times the size, and a streak's drawn length (its size times 1 + its stretch
  times its speed) is times the size, not its square.
  **`ground_slam`:** the effect's origin is the point of impact on the ground, `+Y` up. The
  hot spot, both rings and the lens lie flat on the ground (`Axis`, `+Y`, local) at most 0.05
  units up. The `radius` control (`1..8`, default 3) is the shockwave's reach: at 1, 3 and 8
  the `ring`'s quad ends twice the radius across at intensity 1 and 1.2 times it at 0,
  growing all its life; `ring_slow` is born later and ends smaller. `shock_lens` is the
  ring's twin (the same bursts, size and lifetime; the look `distortion`, its alpha falling
  to 0), the last emitter, with a strength of 0.04 and the control `distortion` (`0..2`)
  multiplying it (SFX-245, whose list it extends). The light stands on the flash, 0.3 units
  over the ground. The chips are mesh particles, never under the plane 0.03 units over the
  ground, and every chip older than 1.3 s lies within 0.25 units of the ground; the dust is
  alpha blended, lit, soft and sorted, born 0.39 to 0.75 units from the impact, never a unit
  up, and a second in its mean distance from the impact is between 0.45 times the radius and
  0.8 times it and half a unit (at a radius of 1, 3 and 8).
  **The body (`spawn_in`, `death_poof`).** The effect's origin is the character's feet, `+Y`
  up. Each has, as its first two controls, `height` (`0.5..6` units, default 1.8) and
  `radius` (`0.1..2` units, default 0.35), for per-entity values through `EffectControls`;
  they are tried on bodies of 1.8 by 0.35, 3 by 0.2, 0.5 by 2 and 6 by 0.1. On each, a beam
  of 9 joints (`spawn_in`'s `column`, `death_poof`'s `shell`) runs from the feet to the head
  and the light stands at the middle of the body.
  **`spawn_in`:** its 60 motes are born on the faces of a box 2.5 radii to each side and the
  body's height tall and drawn in to the body's axis, each at its own height (never under the
  feet or over the head): 0.78 s in, their mean distance from the axis is less than a
  quarter of what it was at their birth and less than 1.2 radii (at least 0.12 units). The
  body resolves at 0.8 s (within a frame and a half): the flash is born then at the middle of
  the body, the light is brightest at 0.82 s (within 0.05 s), and the ring on the ground
  closes in over its life.
  **`death_poof`:** its 90 motes are born inside the body's box (a radius to each side, the
  body's height, within a frame's flight); between 0.8 and 0.9 s of their age their mean
  height is more than 0.3 units over their mean height at birth and their mean distance from
  the axis more than 0.1 units further out. The flash is born at the middle of the body and
  the streaks within 0.2 units of it (and a frame's flight).
  Amended by SE30: what this rule says of a preset is its authored centre (its controls at their
  values, `quick::bake`), which its tests play `exact` (SFX-275); its one-shots' spreads are
  SFX-278's.
- **Tests:** crates/bevy_simple_effects/tests/it/movement_pack.rs, crates/bevy_simple_effects/tests/it/preset_files.rs, crates/bevy_simple_effects/tests/it/pack_variance.rs

## The disc weapons pack (EP18)

EP18 (2026-12-02) adds five presets as files and nothing to the library: the effects of guns
that fire small glowing discs (a disc in flight with its trail, its bounce, a disc spinning in
a surface, a split, a mine), made first for an arena game and generic. SE24 (2026-12-02) adds
a sixth, `orbit_discs` (discs circling a player as a shield), with its orbit field. Its one rule records
what the files claim, so that an edit which breaks a claim fails a test.

### SFX-261 The disc weapons pack's presets

- **Oracle:** derived, property, screenshot
- **Rule:** `disc_projectile`, `disc_ricochet`, `disc_split`, `grinding_sparks`,
  `proximity_mine` and (amended by SE24) `orbit_discs` ship as files in the form `io::to_ron`
  writes. Each has its description and
  provenance (original, no data), a description on every emitter and at least three
  controls, whose descriptions name every target's path; the effect's description lists its
  controls in their order (`Controls: a, b, ….`) and says what `EffectInputs::intensity` is;
  the one-shots' say how the game places them (`DespawnWhenFinished`) and the loops' do not.
  Every emitter's description says where its particles live (`space: Local`, riding on the
  entity, or `space: World`), and the effect's description names each space it uses. With
  every control at its default the running definition is the file's own; every `Set` target
  of a slider holds, in the file, exactly what the slider sets at its default; every slider
  changes the running definition at either end, and back at its default it is the file's
  again. The controls are exactly: a colour `color` first in each, `disc_projectile`'s colour
  `accent`, and the sliders `disc_projectile`'s `size` (`0.25..4`), `trail_length`
  (`0.2..3`), `spin` (`0..3`) and `light`, `disc_ricochet`'s `sparks` (`0..3`) and `light`,
  `disc_split`'s `count` (`0..32` streaks, default 14, a whole slider; amended by SE29) and
  `light`, `grinding_sparks`' `spin` (`0..3`), `smoke`
  (`0..3`) and `light`, `proximity_mine`'s `radius` (`0.5..8` units, default 2.5) and
  `light`, `orbit_discs`' `radius` (`0.4..3` units, default 0.9), `height` (`0..4` units),
  `count` (`1..8` discs, default 3, a whole slider since SE29), `spin` (`0.25..3`) and
  `light`; every `light` is `0..4`, and every default is 1 but the mine's radius, the
  orbit's radius and count and the split's count.
  **One preset for every player.** A colour control gives every colour of every emitter it
  reaches, at any intensity, particle age, effect age and place along a band, its hue with
  the alpha it had, and leaves the other emitters' colours bit for bit: `disc_projectile`'s
  `color` reaches `halo`, `core`, `blades`, `trail`, `trail_glow` and `motes`, its `accent`
  (the element's tint) `rim` and `sparks`; `grinding_sparks`' `color` reaches everything but
  the `smoke`; the other four's reach every emitter. The light takes `color`'s hue: the hue
  itself where it stands on a point or on an emitter's place (`disc_projectile`'s on the
  halo, `grinding_sparks`' on the glare, `orbit_discs`' at the ring's centre) and the hue's square on `proximity_mine`'s blink (a
  light on particles, lit in its colour times the particle's hue; the file gives it the
  colour control's default, so the default colour shows its square too); `accent` leaves it
  as it was. `light` at 0 leaves the light dark all
  along and at 2 makes it twice as bright at every moment.
  **One-shots and loops.** `disc_ricochet` (duration 0.15 s) and `disc_split` (0.1 s) emit in
  bursts within their duration, none repeating, without a rate or a prewarm, and are finished
  after more than 0.4 s and within 0.5 s (the ricochet) and 0.56 s (the split), at intensity
  0 and 1 over three seeds. A control of numbers (`disc_ricochet`'s `sparks` on `fan`) at 0
  leaves its emitters without a particle and at 0.5 and 3 gives half (rounded down) and
  three times as many at intensity 0, 0.5 and 1. Amended by SE29: `disc_split`'s `count` is
  the number of streaks, a whole slider setting `streaks.bursts[0].count` and, at half of
  it, `glints.bursts[0].count` (SFX-271, SFX-272): at 0, 1, 5, 14, 31 and 32 exactly that
  many streaks and 0, 1, 3, 7, 16 and 16 glints at intensity 0, 0.5 and 1; 5.6 set, or an
  instance's 8.4, holds 6 (8) streaks and 3 (4) glints; at half the level of detail the fan
  thins as any burst of many (9 streaks: 4 and 2). Not a number of discs (before SE29 it was
  a density on both, rounded down). The other four
  loop (no duration) and never finish; `disc_projectile` has no prewarm, `grinding_sparks` and
  `proximity_mine` start full (a prewarm of 2 s each, SFX-231, whose list they extend) and
  `orbit_discs` too (1.8 s, a turn and an eighth): on
  the first frame each emitter holds what it holds 10 s later (summed over five seeds: within
  a fifth, or ten particles) at intensity 0, 0.5 and 1.
  **Pools.** With every slider at its largest, every slider at its smallest and each slider
  alone at either end, at intensity 0 and 1 and two seeds, no emitter's live particles reach
  its capacity in 4 s (`disc_projectile` flying on a circle at 40 units a second, the others
  standing), and a trail's records are never dropped for want of room: each band reaches
  back its whole length (within a frame).
  **On the CPU.** No emitter of the six is simulated on the GPU, has an animation or follows
  a target; each preset has one light layer.
  **Levels of detail.** Only these have `lod_scale` 1: the emitters of one quad a burst
  (`disc_projectile`'s `blades`; `disc_ricochet`'s `flash`, `ring` and `spot`; `disc_split`'s
  `flash` and `ring`), which at a level of detail of 0.5 still hold their one particle, and
  the signals, rates that stay whole (`disc_projectile`'s `halo` and `core`, what reads at a
  distance; every emitter of `proximity_mine`, whose blinks are its countdown; `orbit_discs`'
  `halo`, `core`, `rim`, `blades` and `pace`, a repeating burst of one, whose number is the
  number of discs), which hold as
  many at 0.5 as at 1; any other burst of many emits half (rounded down) and a rate about
  half.
  **`disc_projectile`:** the effect's origin is the disc's centre, `+Z` its flight, the disc
  in the effect's XZ plane. `halo`, `core`, `rim` and `blades` ride on the entity (`space:
  Local`): on a disc flying at 30 units a second on a circle of 5 units and on a straight
  way that bounces off a wall at 1 s, every particle of theirs is at the disc (within 0.001
  units) and the light, on the halo, with it. `rim` and `blades` lie in the disc's plane
  (`Axis`, `+Y`, local). `sparks`, `trail`, `trail_glow` and `motes` are left in the world
  (`space: World`); the two bands are trails (`Strip::Trail`) drawn as ribbons. On both ways,
  with `trail_length` at 0.5, 1 and 2, every joint of either band lies on the way the disc
  went (within 0.001 units), none older than the band's length times `trail_length`, the
  oldest within a frame of it and at the place the disc was then; on the bounce the bands
  hold joints on both legs. The sparks are born on the rim, a ring of 0.17 units times
  `size` (at 0.5, 1 and 2) round the disc's axis in its plane (within a frame's flight),
  on a disc that stands flying straight out from the axis (in flight 0.3 of the disc's
  velocity is added), 40 a second at full intensity (36 to 44 in a second);
  their speed is 2.5 units a second times `spin`. At intensity 0 no spark is born, the riding
  emitters draw nothing (alpha 0) and the light is dark. The star (`blades`, one particle)
  turns at 15 radians a second times `spin` (at 0, 1 and 2.5: still at 0). The motes are
  shed by the distance flown: none while the disc stands, three for every unit at 10 and 40
  units a second (within a tenth and one).
  **`disc_ricochet`:** the effect's origin is the bounce on the surface, `+Y` the surface's
  normal, `+Z` the outgoing direction. `ring` and `spot` lie flat on the surface (`Axis`,
  `+Y`, local) at most 0.05 units up. Over four seeds at intensity 0 and 1 the fan's sparks
  are thrown within 0.35 radians (and a frame's fall) of `+Z` raised 22 degrees, never go
  under the surface nor back past the bounce (0.008 units, the cone's own reach back); their
  gravity is the effect's `-Y` (a `Local` emitter's fields are in its frame), so on a wall
  they fall back to the wall; the light stands 0.15 units over the bounce and
  is dark after 0.2 s.
  **`disc_split`:** the effect's origin is the split, `+Z` the flight. The ring lies across
  the flight (`Axis`, `+Z`, local). Over four seeds at intensity 0 and 1 every streak is
  thrown within 0.85 radians of `+Z` and stays within 1.6 units; their mean direction is
  forward (its `z` over 0.75, across it under 0.15).
  **`grinding_sparks`:** the effect's origin is the contact on the surface, `+Y` the
  surface's normal; the disc stands in the effect's YZ plane and its rim moves along `+Z` at
  the contact. `sparks`, `bits` and `smoke` are in the world, `hot_spot` and `glow` ride. At
  intensity 0 and 1 the sparks are thrown within 0.28 radians (and a frame's fall) of `+Z`
  raised 22 degrees, sparks and bits never go under the surface, and sparks reach more than
  half a unit along `+Z`. `spin` multiplies the rate of `sparks` and `bits` and `smoke`
  multiplies the smoke's (at 0 none, at 3 three times, at intensity 0, 0.5 and 1). The light
  stands on the glare (`hot_spot`), 0.18 units over the contact, and flickers without going
  out: within 3 s it swings by more than 0.3 of its largest, between half its largest and its
  largest (reached, within a hundredth), 16000 lumens at full intensity and 5000 at 0; the
  sparks' angles are checked over four seeds.
  **`proximity_mine`:** the effect's origin is the mine on the ground, `+Y` up. Its core
  blinks once a second at intensity 0, three times at 0.5 and eight at 1 (4, 12 and 32
  blinks in 4 s, within one), one at a time, each blink larger than at a lower intensity;
  the light stands
  on the blink and is lit in a share of the frames between 0.15 and 0.35 at 0, 0.2 and 0.75
  at 0.5, 0.5 and 0.8 at 1. `ring` and `pulse` lie flat on the ground (`Axis`, `+Y`, local) at
  most 0.05 units up; at a `radius` of 0.5, 2.5 and 8 the ring's quad is twice the radius
  across and the pulse runs out to it (more than 0.95 of it, never beyond).
  **`orbit_discs`** (added by SE24): discs circling a body as a shield; the effect's origin is
  the body's feet, `+Y` up, and every emitter rides on it (`space: Local`). Its discs are
  four emitters born alike (`halo`, `core`, `rim`, `blades`: a repeating burst of one at one
  point of the ring, the same times, speed and orbit, SFX-264), each held by one orbit field
  round `+Y` through the height with a flat band (low and high 0), so their particles are at
  the same places bit for bit; `rim` and `blades` lie flat (`Axis`, `+Y`, local). At a
  radius, height and spin of (0.9, 1, 1), (0.4, 0, 0.25), (3, 2.5, 3) and (1.5, 1.8, 2),
  standing and walking a circle, every disc particle 0.15 s old is on the ring (within 0.001
  units; a disc is born moving straight along the ring for the part of a frame it is old, and
  its pull of 40 a second takes it onto the ring), every trail glow within `0.001 +
  R·(ω/60)²/2` units of it (`ω` the turn rate: a glow is left on the chord between two
  frames' places) and the light at the ring's centre (within 0.0001). A disc turns
  counter-clockwise seen from above at `2π/1.6·spin` radians a second (within 0.001 radians
  over 20 frames at a spin of 0.25, 1 and 3). One disc is born every `1.6/(count·spin)`
  seconds and lives a turn and an eighth, fading in over its first ninth and out over its
  last while the next one born at that point fades in on it: for a count of 1, 3, 5 and 8 at
  a spin of 1 and 2.5 and intensity 0 and 1, the cores' particles always form `count` discs
  (particles within 0.15 radians of each other one disc) evenly spaced (within 0.05 radians;
  a count between whole numbers is held whole, 4.6 running as 5, amended by SE29),
  each disc's summed alpha one disc's (within 2%: 0.35 at intensity 0, 1 at 1); a count
  changed while it runs (3 to 5) shows fully within a turn and an eighth (five discs so
  spaced and summed). The stars are born unturned and turn ten thirds of a turn in each turn
  of the ring, so at a hand-over (two stars within 0.05 units) they stand alike, three rays
  on three (within 0.01 radians, at a spin of 0.25, 1 and 3). The trail is a child of a fifth
  emitter born as the discs, `pace`, drawn clear (alpha 0) and living exactly one turn, so a
  hand-over does not double a tail (every disc's tail holds as many glows, within four); two
  glows every `0.024/spin` s of its life, gone within `0.4/spin` s (as many at a spin of
  0.25 and 3 as at 1, within 15%), drawn along their motion and held on the ring by their own
  orbit field turning at half the discs' rate: every glow lies behind a disc, against the
  turn, by at most what it falls behind in its life (`0.79` radians at any spin), a frame's
  turn and 0.02 radians. The cuts a disc leaves in a wall (SE19) are not in the pack.
  Amended by SE30: what this rule says of a preset is its authored centre (its controls at their
  values, `quick::bake`), which its tests play `exact` (SFX-275); its one-shots' spreads are
  SFX-278's.
- **Tests:** crates/bevy_simple_effects/tests/it/disc_pack.rs, crates/bevy_simple_effects/tests/it/preset_files.rs, crates/bevy_simple_effects/tests/it/pack_variance.rs

## The elements pack (EP19)

EP19 (2026-12-02) adds nine presets as files and nothing to the library: the hits and the
lingering areas of a disc tagged with an element (fire, frost, shock, poison, void, the steam
where fire meets frost, an electromagnetic pulse), made first for an arena game and generic.
Each element has its own shape: fire rises and flickers, frost is sharp, shock is jagged, toxic
is round, void flows inward. Its one rule records what the files claim, so that an edit which
breaks a claim fails a test.

### SFX-262 The elements pack's presets

- **Oracle:** derived, property, screenshot
- **Rule:** `fire_impact`, `fire_line`, `frost_impact`, `ice_shatter`, `shock_impact`,
  `toxic_cloud`, `void_singularity`, `steam_screen` and `emp_dome` ship as files in the form
  `io::to_ron` writes. Each has its description and provenance (original, no data), a
  description on every emitter and at least three controls, whose descriptions name every
  target's path; the effect's description lists its controls in their order (`Controls: a,
  b, ….`) and says what `EffectInputs::intensity` is; the one-shots' say how the game places
  them (`DespawnWhenFinished`) and the loops' do not. Every emitter's description says where
  its particles live (`space: Local` or `space: World`), and the effect's description names
  each space it uses. With every control at its default the running definition is the file's
  own; every `Set` target of a slider holds, in the file, exactly what the slider sets at its
  default; every slider changes the running definition at either end, and back at its default
  it is the file's again. The controls are exactly: a colour `color` first in each (the
  element's tint, its natural colour by default; no other colour control), and the sliders
  `fire_impact`'s, `frost_impact`'s and `shock_impact`'s `amount` (`0..3`) and `light`,
  `fire_line`'s `length` (`1..12` units, default 4), `light` and `haze`, `ice_shatter`'s
  `height` (`0.5..6`, default 1.8), `radius` (`0.1..2`, default 0.35), `amount` and `light`,
  `toxic_cloud`'s `radius` (`0.5..8`, default 2.5) and `light`, `void_singularity`'s
  `radius` (`1..8`, default 3), `light` and `distortion`, `steam_screen`'s `radius`
  (`0.5..8`, default 2.5) and `amount`, `emp_dome`'s `radius` (`1..10`, default 4) and
  `light`; every `light` is `0..4`, `haze` and `distortion` `0..2`, and every other default 1.
  **One preset for every element's owner.** `color` gives every colour of every emitter it
  reaches, at any intensity, particle age, effect age and place along a band, its hue with the
  alpha it had; it reaches every emitter but `void_singularity`'s black `core` and its `lens`,
  which it leaves bit for bit. The light takes the hue itself (no light stands on particles):
  on a point, on the three lights along `fire_line`'s strip, on the void's `rim`.
  `light` at 0 leaves the light dark all along and at 2 makes it twice as bright at every
  moment; `steam_screen` has no light and no `light` control.
  **Seven one-shots and two loops.** Each one-shot has a duration (`fire_impact` 0.46 s,
  `frost_impact` and `ice_shatter` 0.1 s, `shock_impact` 0.36 s, `void_singularity` 2.25 s,
  `steam_screen` 3.05 s, `emp_dome` 0.72 s) and no prewarm; every burst is within it and none
  repeats, and every rate (one over the effect's age) is 0 from the duration on, at any
  intensity. At intensity 0 and 1, over three seeds, each is finished after more than and
  within: `fire_impact` and `frost_impact` 1.2 and 1.5 s, `ice_shatter` 2.2 and 2.75 s,
  `shock_impact` 0.45 and 0.65 s, `void_singularity` 2.6 and 2.95 s, `steam_screen` 5.5 and
  6.7 s, `emp_dome` 0.9 and 1.25 s. `fire_line` and `toxic_cloud` loop (no duration) and
  never finish; they start full (a prewarm of 2 s and 4.5 s, SFX-231, whose list they
  extend): on the first frame each emitter holds what it holds 10 s later (summed over five
  seeds: within a fifth, or ten particles; a child, the toxic bubbles' droplets, is left out) at intensity
  0.5 and 1. An `amount` control (`0..3`) reaches only its emitters' densities: at 0 the
  emitters that burst at the start (`fire_impact`'s `tongues` and `embers`; `frost_impact`'s
  `shards`, `puff` and `glints`; `ice_shatter`'s `shards`, `chunks`, `mist` and `glints`;
  `shock_impact`'s `sparks` and `crackle`; `steam_screen`'s `billow`) have no particle, at
  0.5 and 3 half (rounded down) and three times as many, at intensity 0, 0.5 and 1.
  **Pools.** With every slider at its largest, every slider at its smallest and each slider
  alone at either end, at intensity 0 and 1 and two seeds, no emitter's live particles reach
  its capacity in 3.5 s (4.5 s for `steam_screen`).
  **On the CPU.** No emitter of the nine is simulated on the GPU, has an animation or follows
  a target; each preset but `steam_screen` has one light layer, of three lights on
  `fire_line` and one on the others.
  **Levels of detail.** Exactly the emitters of single quads (bursts of one particle, no rate,
  not a child) have `lod_scale` 1 and hold, frame by frame, as many particles at a level of
  detail of 0.5 as at 1; a burst of many emits half (rounded down) and a rate about half.
  **Marks on the surface.** `fire_impact`'s and `shock_impact`'s `scorch`, `fire_line`'s
  `bed`, `frost_impact`'s `ring` and `frost`, `ice_shatter`'s and `emp_dome`'s `ring`, and no
  other emitter, lie flat (`Axis`, `+Y`, local) at most 0.05 units over the effect's origin.
  **Fire rises** (`fire_impact`, `fire_line`: the origin the hit on the surface or the strip's
  start on the ground, `+Y` up). The flames and embers are held by air rising along `+Y`: over
  four seeds at intensity 0 and 1, 0.4 s into `fire_impact` its flames (`tongues`, `fire`)
  are on average more than half a unit up and rising faster than half a unit a second, its
  embers rising; `fire_line`'s flames, tips and embers are held by such air too, and
  (over the same seeds and intensities) 1 s in its flames rise faster than a unit a second
  and its embers rise. `fire_line` burns
  along `+Z` for its `length`: at 1, 4 and 12 every particle is born on the line from the
  origin to the length (each emitter at its own height, within a frame's flight), 25 flames a
  second for every unit at full strength (within 15 % and three), and its three lights stand
  0.6 units up from 0.5 units along to the length less 0.5. Its last emitter `haze` bends the
  air over it (SFX-245, whose list it extends; the control `haze`): at a length of 12 it is
  born three times as often as at 4 (within 0.6 of three), its alpha at most 0.3 at
  intensity 0 and 1 at 1.
  **Frost is sharp** (`frost_impact`, `ice_shatter`). The shards are mesh particles
  (`frost_impact`'s the shard shape turned along its flight, `ice_shatter`'s shards and
  tetrahedron chunks) and, over four seeds at intensity 0 and 1, never go under the surface
  in 2.5 s; the frost left on the surface is a star of six rays. `ice_shatter`'s origin is the
  character's feet: on bodies of 1.8 by 0.35, 3 by 0.2, 0.5 by 2 and 6 by 0.1 its shards,
  chunks, mist and glints are born inside the body's box (the radius to each side, from the
  feet to the head, within a frame's flight) and the flash and the light stand at the middle
  of the body; on the default body every shard and chunk left 1.8 s in lies within a quarter
  unit of the ground.
  **Shock is jagged** (`shock_impact`, `emp_dome`). The arcs are SE20 beams' branches: each
  of the arc emitters (`arcs`, `arcs_high`; `arcs`, `arcs_low`) is an unseen stem of two
  segments whose halves are longer than the ribbon's `max_link` (and twice the crackle), with
  at least three branches chosen anew at least 20 times a second (`shock_impact`). At
  intensity 0 and 1 every branch joint of `shock_impact` stays within 1.3 units of the hit,
  and from 0.36 s every joint's alpha is 0; its light turns from brightening to dimming and
  back at least six times in 0.36 s and is out after. A chain between targets is
  `lightning_arc`, one per link. `emp_dome`'s origin is the centre on the ground: at a
  `radius` of 1, 4 and 10 its points are born on the hemisphere of the radius (within a
  thousandth of it, never under the ground), its shell (facing `Perp`) stands 0.6 s in between
  0.9 radii and 1.05 radii and 0.06 units from the centre, over the ground, and every branch
  joint stays within 1.15 radii and 0.1 units of it.
  **Toxic is round** (`toxic_cloud`, the origin the area's middle on the ground). Every
  emitter is in the world; the cloud's puffs are the round `soft_glow`, alpha-blended, lit,
  sorted and soft, and the bubbles pop into four droplets each (a child at their death). At intensity 0
  no bubble is born, the puffs, the glow and the mist draw nothing (alpha 0) and the light is
  dark, so the game fades the cloud by the intensity. At a `radius` of 0.5, 2.5 and 8 every
  puff is born 0.6 units up within 0.85 radii of the axis, at 2.5 and 8 more than half of them
  beyond half the radius.
  **Void flows inward** (`void_singularity`, the origin its centre). At a `radius` of 1.5, 3
  and 8 the motes are born on the sphere of the radius and, with the streaks, move on average
  inward and counter-clockwise round `+Y` (after a tenth of a second of age; checked on
  each kind at least ten frames), every mote is born on the sphere (within a thousandth of
  the radius and a frame's flight); the motes born
  in the first 0.3 s that live 1.1 s into the effect are within 0.3 of their first distance.
  `radius` scales the core, its rim and the pop's flash with the reach (at 1 the motes start
  outside the rim at its largest).
  The pop: the flash and the 40 streaks of `burst` are born together within a frame after
  2.2 s (none before), the light (on the rim) is brightest within 0.05 s after 2.2 s and under
  7000 lumens before 2.18 s. Its last emitter `lens` bends the picture inward (the
  distortion look, its `radial` negative; SFX-245, whose list it extends; the control
  `distortion`).
  **`steam_screen`** (the origin its middle on the ground): `billow`, `fill` and `hiss` are
  alpha-blended, lit, sorted and soft; the intensity is not used (the batches at intensity 0
  and 1 are the same, bit for bit). At a `radius` of 2.5 and 5, from 0.5 s to 4 s at least 25
  puffs of more than half alpha stand within 1.5 radii of the axis, and the furthest such puff
  reaches beyond 0.6 radii and within 1.5.
  Amended by SE30: what this rule says of a preset is its authored centre (its controls at their
  values, `quick::bake`), which its tests play `exact` (SFX-275); its one-shots' spreads are
  SFX-278's.
- **Tests:** crates/bevy_simple_effects/tests/it/elements_pack.rs, crates/bevy_simple_effects/tests/it/preset_files.rs, crates/bevy_simple_effects/tests/it/pack_variance.rs

## The arena pack (EP20)

EP20 (2026-12-02) adds six presets as files and nothing to the library: an arena's level
pieces and fairness cues, placed many times in a map (a warning on the ground before a strike,
jump pads and their launch, teleporter pads, item pedestals, the wall of a shrinking safe
area), made first for an arena game and generic. Its one rule records what the files claim,
so that an edit which breaks a claim fails a test.

### SFX-263 The arena pack's presets

- **Oracle:** derived, property, screenshot
- **Rule:** `area_telegraph`, `jump_pad`, `launch_burst`, `teleporter_pad`, `item_pedestal` and
  `kill_zone_wall` ship as files in the form `io::to_ron` writes. Each has its description and
  provenance (original, no data), a description on every emitter and at least three controls,
  whose descriptions name every target's path; the effect's description lists its controls in
  their order (`Controls: a, b, ….`) and says what `EffectInputs::intensity` is; the one-shot's
  says how the game places it (`DespawnWhenFinished`) and the loops' do not. Every emitter
  lives in the effect's space (`space: Local`) and says so, as does the effect's description.
  With every control at its default the running definition is the file's own; every `Set`
  target of a slider holds, in the file, exactly what the slider sets at its default; every
  slider changes the running definition at either end (amended by SE23: but at an end that is
  its default, which only `area_telegraph`'s `dashes` has), and back at its default it is the
  file's again. The controls are exactly: a colour `color` first in each (no other colour
  control), and the sliders `area_telegraph`'s `radius` (`0.5..12` units, default 4),
  `brightness` (`0.25..4`), `dashes` (`0..32`, default 0) and `spin` (`-0.25..0.25` turns a
  second, default 0.02; both added by SE23),
  `jump_pad`'s `radius` (`0.3..3`, default 1), `height` (`1..12`,
  default 4) and `light`, `launch_burst`'s `radius` (`0.3..3`, default 1) and `light`,
  `teleporter_pad`'s `radius` (`0.4..4`, default 1.25), `light` and `shimmer`,
  `item_pedestal`'s `height` (`0.5..6`, default 2) and `light`, `kill_zone_wall`'s `radius`
  (`2..60`, default 20), `height` (`1..20`, default 8) and `shimmer`; every `light` is `0..4`,
  `shimmer` `0..2`, and every other default 1.
  **One preset for every owner.** `color` (a team's or an owner's colour; `item_pedestal`'s
  the item's rarity) gives every colour of every emitter, at any intensity, particle age,
  effect age and place along a band, its hue with the alpha it had. The light takes the hue
  itself (each is a point light); `light` at 0 leaves it dark all along and at 2 makes it twice
  as bright at every moment (at intensity 0 and 1). `area_telegraph` and `kill_zone_wall` have no light and no `light`
  control (many may show at once; a wall round an arena has no one place); the other four have
  one light layer of one light.
  **One one-shot and five loops.** `launch_burst` has a duration of 0.15 s and no prewarm,
  bursts within it, none repeating, no rate, and is finished after more than 0.6 s and within
  0.8 s at intensity 0 and 1 over three seeds. The other five loop (no duration), never
  finish and start full (SFX-231, whose list they extend): `area_telegraph` with a prewarm of
  1 s, `jump_pad` 2 s, `teleporter_pad`, `item_pedestal` and `kill_zone_wall` 3 s; on the
  first frame each emitter holds what it holds 10 s later (summed over five seeds: within a
  fifth, or ten particles) at intensity 0, 0.5 and 1.
  **Pools.** With every slider at its largest, every slider at its smallest and each slider
  alone at either end, at intensity 0 and 1 and two seeds, no emitter's live particles reach
  its capacity in 4 s.
  **On the CPU.** No emitter of the six is simulated on the GPU, has an animation or follows a
  target.
  **Levels of detail: the cues stay.** Exactly these have `lod_scale` 1 and hold, frame by
  frame, as many particles at a level of detail of 0.5 as at 1: every emitter of
  `area_telegraph` (a fairness cue), `jump_pad`'s `glow`, `rim` and `rings`, `launch_burst`'s
  `flash`, `spot` and `rings`, `teleporter_pad`'s `ring` and `floor`, `item_pedestal`'s `halo`
  and `ring`, `kill_zone_wall`'s `band`; any other emitter of particles (the beams have none)
  emits a burst of many half (rounded down) and a rate about half.
  **Flat on the ground.** Exactly these lie flat (`Axis`, `+Y`, local), born over the effect's
  origin at most 0.05 units up: every emitter of `area_telegraph`, `jump_pad`'s `glow`, `rim`
  and `rings`, `launch_burst`'s `spot` and `rings`, `teleporter_pad`'s `ring` and `floor`,
  `item_pedestal`'s `ring`.
  **`area_telegraph`** (the origin the centre on the ground; the intensity the countdown's
  progress): additive and unlit. At a `radius` of 0.5, 4 and 12 the rim's (`ring`) quads are
  twice the radius across and the pulse's from that to 1.04 times it; the fill's and the
  front's quads are the intensity times twice the radius across, following the intensity at
  once while it runs (0, 0.25, 0.5, 1). The rim pulses (`pulse`, one at a time) 0.7 times a
  second at intensity 0, 1.5 at 0.6, 3 at 0.85 and 6 at 1 (in 6 s within one and a tenth),
  and its brightest pulse at 1 is more than twice as bright as at 0. Amended by SE23: the rim
  is the `shape` look's ring (SFX-267), solid at `dashes` 0 (the default: lit all round its
  circle at any turn); at `dashes` n it shows n separate dashes (rounded; 8, 12.4, 16 and 32,
  the look's numbers the same at a `radius` of 0.5, 4 and 12: the dashes scale with the
  quad), each with its round ends between 0.6 and 0.8 of its period;
  its `shape` channel's x is the same for every particle of the rim at every moment and grows
  by `spin` a second (0.02 by default, −0.1 and 0.25 set; at intensity 0, 0.5 and 1), a
  positive turn counter-clockwise seen from above (the flat quad's right × up is `+Y`).
  **`jump_pad`** (the origin the pad's centre, `+Y` up; the intensity its charge): at a
  `height` of 2, 4 and 8 the column (a beam) reaches the height, the rings rise straight up
  the axis from 0.05 units at the height a second and reach the height within a frame's rise
  (none higher than 0.05 units over it and a frame's rise), and
  the motes are born on the pad (a disc of 0.85 radii at 0.3, 1 and 3) heading up within 0.06
  radians and climb past 0.8 of the height. `launch_burst` (one shot at the pad): the streaks
  are born on a disc of 0.9 radii (at 0.3, 1 and 3), thrown within 0.15 radians of `+Y`,
  reach more than 3 units up at intensity 1 over four seeds and never go under the pad; the
  three rings are out by 0.1 s, the oldest highest and widest, each at least twice the radius
  across; the light is brightest within 0.05 s and dark after 0.35 s.
  **`teleporter_pad`** (the origin the pad's centre): at a `radius` of 0.4, 1.25 and 4 the
  curtain's motes are born on the circle of the radius (within a thousandth and a frame's
  flight) and rise, the core's within 0.25 units of the axis. Its last emitter `shimmer` bends
  the picture (SFX-245, whose list it extends; the control `shimmer`): its particles rise, its
  alpha at most 0.35 at intensity 0 and 1 at its peak at 1. Its arrival and departure flashes
  are EP12's `dash_blink` and `spawn_in` (shipped presets its description names).
  **`item_pedestal`** (the origin the pedestal's top): the beam reaches the `height` (0.5, 2,
  6); the motes, born on a ring of 0.3 to 0.38 units round the axis, spiral up: from half a
  second of age they turn counter-clockwise round `+Y` and rise (on average), stay within 0.6
  units of the axis, and at a height of 1, 2 and 4 the highest reaches past 0.8 of it and none
  goes more than half a unit beyond it.
  **`kill_zone_wall`** (the origin the area's centre on the ground; the intensity the danger):
  at a `radius` of 2, 20 and 60 every particle is born on the circle of the radius (within a
  hundredth and a frame's flight); at a `height` of 4, 8 and 16 the motes climb past 0.8 of
  it. Density: every rate is times `0.4 + 0.03·radius` (over 1.5 s the live particles at a
  radius of 60 are on average 2.2 times those at 20, within a sixth) and the slider's top
  bounds them: at intensity 1, over two seeds and every frame of 1.5 s, fewer than 400 live
  particles at the default radius and fewer than 850 at 60. A radius
  changed while it runs (from 20 to 10 and from 20 to 30, `set_controls`, SFX-233) moves the
  wall: from 3 s after the change every particle is within half a unit of the new circle
  (across the axis). Its last emitter `shimmer` bends the picture (SFX-245, whose list it
  extends; the control `shimmer`): its particles rise, its alpha at most 0.3 at intensity 0
  and 1 at its peak at 1.
  Amended by SE30: what this rule says of a preset is its authored centre (its controls at their
  values, `quick::bake`), which its tests play `exact` (SFX-275); its one-shots' spreads are
  SFX-278's.
- **Tests:** crates/bevy_simple_effects/tests/it/arena_pack.rs, crates/bevy_simple_effects/tests/it/preset_files.rs, crates/bevy_simple_effects/tests/it/pack_variance.rs

## An orbit field (SE24)

SE24 (2026-12-02, research round 2; the arena packs' gap "orbiting discs need SE24") adds a
field that holds particles circling an axis at a radius: stun stars, auras, selection rings, a
helix of rising motes, discs circling a player as a shield. A vortex (SFX-092) can only push
toward such a circle, and holding a particle on it took a pull balanced by hand against the
speed squared over the radius (EP10's `stunned`): right at one step rate only. The orbit field
instead says where the particle is to be after the step and sets the velocity that takes it
there, so it is exact at any step rate.

### SFX-264 The orbit field

- **Source:** none (a library addition)
- **Oracle:** derived, property
- **Rule:** `Field::Orbit { center, axis, radius, speed, pull, band, bounds }` is a velocity
  field (SFX-010) whose centre and axis are in the effect's local space as a vortex's
  (SFX-092, SFX-094: they move and turn with the effect; a `Local` emitter's are in its frame,
  SFX-144; `field_space` changes nothing, SFX-168); radius and heights are world units (not
  scaled by the effect's transform; a `Local` emitter's, simulated in its own frame, are
  drawn through that transform and so scale with it). For a
  particle at `p` with velocity `v`, its seed and a step `dt > 0` (`dt` not above 0: the
  velocity as it is), `field::orbit_velocity` (pure) gives the new velocity: with `a =
  normalize(axis)` (a zero axis: `v` as it is), `c` the centre, `rel = p − c`, its height `h =
  rel·a`, `r⊥ = rel − a·h` and `ρ = |r⊥|`, the direction `r̂ = r⊥/ρ` (on the axis, where it
  has none, the particle's own: `cos φ·u + sin φ·w` with `(u, w) = field::orbit_basis(a)` and
  `φ = 2π·unit(hash_u32(seed ^ 0x2f6b_1a37))`, from its seed alone, no generator drawn);
  `R = max(radius, 0)`, `ω = speed` (radians a second, positive counter-clockwise seen from the
  axis's tip) and `e = exp(−max(pull, 0)·dt)` (a NaN radius or pull: 0). The place the
  particle is to reach is `c + a·h' + r̂'·ρ'` with `ρ' = R + (ρ − R)·e`, `r̂' = r̂·cos(ω·dt) +
  (a × r̂)·sin(ω·dt)`, and, with `band: Some((low, high))` (heights from the centre along `a`;
  `low > high` read as swapped), `h' = h_b + (h − h_b)·e` with `h_b = clamp(h, low, high)`;
  the new velocity is `(r̂'·ρ' − r⊥)/dt + a·(h' − h)/dt` (its first part taken exactly across
  the axis, so no rounding builds up along it). Without a band (`None`, the
  default) the part along the axis is the particle's own, `a·(v·a)`: the field sets only the
  motion across the axis, so gravity, a start speed or an earlier field still raise or drop
  it (a helix). A field before it loses its part across the axis (and along it, with a band);
  a field after it adds to it. It is not a push: a particle's response (SFX-116) does not
  scale it. With `bounds` it acts only on particles inside them. `radius` and `speed` are
  properties (over the particle's age, its speed, the intensity …); `pull` (1/s) is a number.
  Hence, as the last velocity field of an emitter stepped at any rate: a particle on the
  circle (and in the band) stays on it, within `1e-4·R` of it after 10 s at 60 steps a
  second; it turns by `ω·t` (within `1e-3` radians after 10 s); its speed is the chord over
  the step, `2·ρ'·sin(|ω|·dt/2)/dt`, near `|ω|·R`; a particle off the circle comes to it with
  the time constant `1/pull`: its distance from the axis after `t` is `R + (ρ₀ − R)·e^{−pull·t}`
  and its height's distance from the band shrinks alike, the same at 30, 60 and 144 steps a
  second (within `1e-4` units at 0.5, 1 and 2 s); with `pull` 0 it keeps its distance from the
  axis and only turns. Far away it is pulled at the same rate: its speed toward the circle
  grows with its distance (no falloff); `bounds` limit its reach. Emitters with the same birth
  place and times, the same orbit and nothing random in their motion hold their particles at
  the same places (a disc drawn by several emitters). Runs are bit for bit (SFX-012). Closed
  motion (SFX-180) refuses an orbit field, and a GPU emitter with one has no box (SFX-175).
- **Tests:** crates/simple_effects/tests/it/orbit.rs (proptest)

### SFX-265 The orbit field's parameters, explanations, files, code and gizmo

- **Source:** none (a library addition)
- **Oracle:** derived
- **Rule:** The field kind `orbit` is the twelfth of `param::FIELDS` (after `dust`, so the
  earlier kinds keep their numbers); chosen, it starts as `Field::orbit(Vec3::ZERO, Vec3::Y,
  1.0, 3.0, 4.0)` (centre, axis, radius, speed, pull; no band, everywhere). Its parameters:
  `<e>.fields[i].center` (with `.center.follow`, SFX-236, whose list of fields with a centre it
  joins), `.axis`, the properties `.radius` (`0..10`) and `.speed` (`-20..20`), `.pull`
  (`0..20`; a negative value set is kept as 0, as a radial field's `approach`), the structural
  toggle `.band` and, while it is on, `.band.low` and `.band.high`
  (`-5..5`; a band switched on starts at `(0, 0)`), and the bounds as a vortex's; each
  explained in `doc` (`fields.orbit.*`). RON writes `Orbit(center: …, axis: …, radius: …,
  speed: …, pull: …)`, `band: Some((low, high))` only with a band and `bounds` only when not
  everywhere; files without them read as before. `codegen` writes `Field::Orbit { center,
  axis, radius, speed, pull, band, bounds }`, which builds the same definition. The editor's
  gizmo (SFX-097) draws the axis as an arrow through the centre, the circle of the radius
  (the property at age 0) round it at the band's middle (at the centre without a band) with
  every fourth segment an arrow along the turn (reversed for a negative speed), and, with a
  band of some height, its low and high circles; then its bounds.
- **Tests:** crates/simple_effects/tests/it/orbit.rs, crates/simple_effects_editor/tests/it/gizmos.rs

### SFX-266 The orbit field on the GPU

- **Source:** none (a library addition)
- **Oracle:** derived
- **Rule:** An orbit field does not keep an emitter on the CPU (SFX-146). In the step's
  numbers (SFX-150, amended: its kinds gain `10` orbit) it is kind `10`: `a` the centre in the
  field frame's world and `pull` in `w`, `b` the axis (`transform_vector3`), `c` the band's
  `(low, high)` with `flag` 1 (0 without a band), its bounds; its rows `radius` then `speed`.
  The compute step (`simulate.wesl`, SFX-151) repeats `field::orbit_velocity` and
  `orbit_basis`; what the GPU holds after `n` frames equals a CPU instance of the same
  definition within the tables' and `f32` rounding's tolerance (with a band within bounds, a
  helix after gravity, and particles born still on the axis, which take their seed's
  direction). A NaN band end is the CPU's case only (the shader's `min`/`max` of a NaN is the
  device's; `param::validate` refuses one).
- **Tests:** crates/simple_effects/tests/it/orbit.rs, crates/bevy_simple_effects/tests/it/gpu_sim.rs

## Shape looks (SE23)

SE23 (2026-12-02, research round 2; the arena packs' gap "a dashed telegraph ring needs SE23")
adds marks drawn from signed distances on the particle's quad, with no texture: a ring (solid,
dashed or dotted, turning), a heart, a plus, a cross, an arrow, a chevron, an exclamation mark
and a warning triangle; status icons, UI rings, ground telegraphs, cozy effects. They are one
look, `shape`, with a `kind` number, not eight looks: the marks share every other number (size,
line width, softness, glow, outline) and the same arithmetic after the distance, the
catalogue's eight numbers hold them all, a choice of mark is a number a control can set, and
one shader branch (one material pipeline, as every built-in look) draws them. A look per mark
would repeat eight near-identical entries in the parameter list, the explanations and the
shaders. What the shader draws is a core function a test pins (CLAUDE.md rule 4):
`look::shape_distance` and `look::shape_coverage`; the GPU's pixels are compared with them.

### SFX-267 The `shape` look, its numbers and its channel

- **Source:** none (a library addition)
- **Oracle:** derived
- **Rule:** `look::LOOKS` continues after `distortion` with `shape` (id 12, no alias; `NAMES`
  alike, so the earlier looks keep their ids), whose eight numbers are, in this order: `kind`
  0 (which mark, rounded, ties to even as WGSL's `round`, and clamped to 0..7, NaN 0: 0 ring,
  1 heart, 2 plus, 3 cross, 4 arrow, 5 chevron, 6 exclamation, 7 warning; `look::SHAPE_KINDS`
  names them in this order), `size` 0.8 (how far the mark reaches from the quad's centre, a
  share of its half side; a ring's radius at the middle of its line), `width` 0.15 (the line's
  width, a share of the half side), `dashes` 0 (a ring's dashes; below 1 a solid ring), `duty`
  0.5 (a dash's share of its period: 0 dots, 1 solid), `soft` 0.02 (the edge's softness, a
  share of the half side), `glow` 0 (a halo's strength outside the mark, 0..1) and `outline` 0
  (0 filled; above 0 only a line of that width along the mark's edge). Each has a title, a
  description, a unit and a typical range that holds its default. It reads the custom channel
  `shape`: its `x` is a turn of the mark in its quad, in turns (1 a full turn,
  counter-clockwise in the quad's frame: x to its right, y up), added to the particle's
  rotation; an emitter without the channel turns it by nothing. A curve over the effect's age
  (`NodeAge`) with the `Extrapolate` loop after its last key turns a mark steadily across all
  of an emitter's particles (a particle's `spin` would turn each from its own birth). Through
  the catalogue it is in the parameter list (`<emitter>.look` = `shape`,
  `<emitter>.look.kind` …) with its explanations, RON, the Rust snippet, the editor's windows
  and `ctl set` with no code of its own; a file with an unknown number for it is refused
  (SFX-076). The adapter registers it as every built-in look (one `LookMaterial`, shader id
  12). It is drawing only: a particle's simulation (on the CPU or the GPU) is as with any other
  look. NaN numbers are the CPU's case only (here and in SFX-268, SFX-269): the shader's
  `round`, `max`, `clamp` and comparisons of a NaN are the device's, and `param::validate`
  refuses a number that is not finite.
- **Tests:** crates/simple_effects/tests/it/shape_look.rs, crates/simple_effects/tests/it/distortion.rs, crates/simple_effects_editor/tests/it/control.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs, crates/bevy_simple_effects/tests/it/arena_pack.rs

### SFX-268 The marks' signed distances

- **Source:** none (textbook distances: circle, segment, box, triangle; no code copied)
- **Oracle:** derived, property
- **Rule:** `look::shape_distance(p, v)` is the signed distance (negative inside) from the
  point `p` of the quad (in its half sides, `[−1, 1]²`, already turned by the channel's turn)
  to the mark of the numbers `v` (SFX-267's order), in the same units. With `S = max(size, 0)`,
  `W = max(width, 0)`, `h = W/2`, `seg(p, a, b)` the distance to the segment from `a` to `b`,
  `box(p, b)` the signed distance to the axis-aligned box of half extents `b` round the
  origin, `tri(p, a, b, c)` the distance to the nearest of a triangle's three edges, negative
  inside it (on the same side of all three; a triangle of no area has no inside, so a `size`
  of 0 leaves no arrow head or warning triangle), and `r45(p) = ((x + y)/√2, (y − x)/√2)`:
  **ring** (0): `|‖p‖ − S| − h`; dashed when `n = round(dashes)` (ties to even) is at least 1
  and `duty < 1` (a NaN `dashes` or `duty`: solid): the period `P = 2π/n`, the dashes centred
  at angles `k·P` from the quad's x axis, `φ = θ − P·round(θ/P)` with `θ = atan2(y, x)`, the
  dash's half angle `α = max(duty, 0)·P/2`, and with `ρ = ‖p‖`: where `|φ| ≤ α` the ring's
  distance, else `‖(ρ cos φ, ρ |sin φ|) − S·(cos α, sin α)‖ − h` (round ends; `duty` 0 leaves
  dots of diameter `W`). **heart** (1): with `a = S / (½ + 1/(2√2))` and `y₀ = −a·(½ +
  1/(2√2) − 1/√2)/2`, the union (`min`) of the square of side `a` turned by 45° round `(0,
  y₀)` (`box(r45(p − (0, y₀)), (a/2, a/2))`) and the circles of radius `a/2` round `(±a/(2√2),
  y₀ + a/(2√2))`: its point down, `S` to either side, as high above the centre as below.
  **plus** (2): `min(box(p, (S, h)), box(p, (h, S)))`. **cross** (3): the plus at `r45(p)`.
  **arrow** (4, pointing up the quad): `min(box(p − (0, −0.4S), (h, 0.6S)), tri(p, (0, S),
  (−0.6S, 0.1S), (0.6S, 0.1S)))`. **chevron** (5, pointing up): `min(seg(p, (−S, −S/2), (0,
  S/2)), seg(p, (0, S/2), (S, −S/2))) − h`. **exclamation** (6): `min(seg(p, (0, −0.3S), (0,
  S − h)) − h, ‖p − (0, −S + 0.6W)‖ − 0.6W)`. **warning** (7): the triangle `(0, S), (−S,
  −0.75S), (S, −0.75S)` with an exclamation cut out of it: `max(tri, −min(seg(p, (0, −0.1S),
  (0, 0.4S)) − 0.4W, ‖p − (0, −0.4S)‖ − 0.5W))`. With `outline > 0` the distance is then
  `|d| − outline/2` (a line along the edge). Each grows by at most the distance between two
  points (1-Lipschitz, a distance bound), is exact outside a mark built as a union of exact
  distances, and its sign tells inside from outside as the mark's description does (e.g. the
  plus's inside is `|x| ≤ S, |y| ≤ h` or the transpose); `size` scales the marks whose line
  is not `width`. A dashed ring repeats every dash: turning `p` by `P` changes nothing, by
  `P/2` swaps dashes and gaps for `duty` ½.
- **Tests:** crates/simple_effects/tests/it/shape_look.rs (proptest)

### SFX-269 A mark's coverage, its edge and how it is drawn

- **Source:** none (a library addition)
- **Oracle:** derived, property, screenshot
- **Rule:** `look::shape_coverage(q, turn, px, v)` (pure; `q` the quad's point in `[−1, 1]²`,
  `turn` the channel's `x`, `px` the size of one screen pixel in the quad's half sides, `v`
  the numbers) is in `0..=1`: with `p = q` turned by `−2π·turn` (so the mark turns by `turn`
  counter-clockwise) and `d = shape_distance(p, v)`, the edge's half width `e = max(soft, px,
  1e-4)` (a NaN `soft`, `px` or `glow` counts as 0), `fill = 1 − smoothstep(−e, e, d)`, the halo
  `halo = clamp(glow, 0, 1)·exp(−max(d, 0)/0.1)·clamp((1 − ‖q‖)/0.3, 0, 1)` (gone at the
  quad's inscribed circle, so the quad's edge never shows), and coverage `fill + (1 −
  fill)·halo`. So it is 1 at least `e` inside the mark and 0 at least `e` outside it without a
  glow; the edge is never narrower than a pixel (antialiased at any distance and slant, by the
  screen-space derivative), and `soft` blurs it further. The shader (`looks/shape.wesl`, id 12
  of `look.wesl`) computes the same with `px = ‖fwidth(q)‖/√2` (one pixel for a quad facing
  the camera) and draws the particle's colour with its alpha times the coverage
  (`particle_output`: additive, premultiplied and alpha blending alike). A still particle drawn
  so shows its colour where the coverage is 1 and nothing where it is 0, at the places the core
  function says, for every kind, for a dashed ring turned by its channel, for an arrow without
  the channel (no turn) and for an arrow lying flat (`Axis`, `+Y`) turned a quarter, seen from
  above pointing to the left: counter-clockwise.
- **Tests:** crates/simple_effects/tests/it/shape_look.rs, crates/bevy_simple_effects/tests/it/gpu_presets.rs

## Every Nth triggers and whole-number controls (SE29)

SE29 (2026-12-02, research round 2; the gaps EP2, EP5 and EP8 and the arena packs named: "a
burst's count cannot read a control (the split's streak count is a density; SE29 for whole
numbers)") lets a child emitter spawn at every Nth event of its parent (a spawned effect could
already, SFX-191's `every`), lets a slider set whole-number parameters (a burst's count, a
beam's branch count, a trigger's count) so a `count` slider sets an exact number instead of a
density rounded down, and lets a slider hold whole numbers only. A burst's count as a property
over the intensity is not added: a burst's count is a whole number of its firing, a property
would make it a float parameter with its own rounding at emission, and an emitter's
`lod_scale` as a curve over the intensity (SFX-163) already scales its counts by the intensity.

### SFX-270 A child emitter at every Nth event

- **Source:** none (a library addition)
- **Oracle:** derived, property
- **Rule:** `Trigger` (SFX-141) has `every: u32`: default 1, left out of a file when 1 (a
  file without it reads 1), 0 counted as 1. A child counts its parent's events in the order
  SFX-141 gathers them, each `Birth` and each `Death` one and each interval an `Every`
  particle passes one (an event of `times` passes counts `times`), across updates from 0 when
  the instance starts (made, restarted, rebuilt, or a `set_def` started afresh) and again from
  0 when its trigger changes (any of its parent, event, interval, count or `every`), as
  SFX-191's spawn rules count. The pass counted `n` spawns only when `n mod every = 0` (the
  1st, the `1 + every`th, …): an event of `times` passes from count `s` spawns
  `#{j ∈ s..s+times : j mod every = 0} · floor(count · density · lod)` particles. Every event
  is counted, whether its particles fit in the pool or not and with a count of 0 too; a
  disabled child and a trail or beam child (which take no particles, SFX-184) count none. With
  `every` 1 a child is SFX-141's, bit for bit. A trigger's change is seen every update,
  whether or not events come and whether the child is on (A to B and back to A between two
  events restarts the count). Runs are bit for bit (SFX-012), a prewarm's
  steps count as any update's, and what a child spawns is decided on the CPU before any
  particle reaches a GPU child, so a GPU child is thinned as a CPU one. Parameter
  `<e>.trigger.every` (an integer, at least 1, typical `1..16`) after `.trigger.count`,
  explained in `doc`; RON `Trigger(parent: "drops", event: Death, every: 3)`; Rust
  `Trigger { parent, event, count, every }` (always written) and the builder
  `EmitterDef::trigger_every(n)` (on an emitter with a trigger). The editor shows it in the
  Advanced tree and `ctl set E.trigger.every=N` sets it, as every parameter.
- **Tests:** crates/simple_effects/tests/it/children.rs (proptest)

### SFX-271 Whole-number parameters as a slider's targets

- **Source:** none (a library addition)
- **Oracle:** derived, property
- **Rule:** A slider's target (SFX-066) may be an integer parameter (`ParamKind::Int`) that
  is not structural and has no hard maximum, other than an emitter's `capacity` (its pool is
  sized from the definition, SFX-009, which a control does not change): a burst's `count`, a
  trigger's `count` and `every` (SFX-270), a spawn rule's `every` and `limit` (SFX-191), a
  beam's branch count, segments and seed, a trail's segments, a light layer's `every`. Not an
  integer with a hard maximum: an index (a trigger's parent, a light's emitter), a table's
  size, a light layer's count or the light budget (the adapter makes an effect's light
  entities from the definition it is given, not the running one). Its new value is
  SFX-066's `r = map(current, value)` (`current × x`, `current / x` or `x`, with `x = scale ×
  value + offset`) through `param::set`'s integer rule (SFX-023, amended): a non-finite `r` is
  refused (the target is skipped, as a float's), else `r` is rounded half away from zero
  (`f32::round`: 2.5 → 3, 2.49 → 2, 13.999999 → 14, −0.4 → 0), then made at least the
  parameter's minimum. So `Set` with scale 1 sets exactly a whole slider value, and the rounding
  of `scale × value` in `f32` (`0.1 × 30`) never loses one as `floor` would. A burst's count so
  set is the count SFX-008 fires: `floor(count × density × lod)` at emission (SFX-064), exact
  at a level of detail of 1 and a density of 1 and at any level of detail with `lod_scale` 1
  (SFX-163), as any burst's count; runs are bit for bit, and an instance with the control at
  a value runs as the definition whose target holds the rounded number (SFX-067, SFX-232).
  `param::validate` refuses a capacity, an integer with a hard maximum, a structural integer
  (a list's length) and a control's value as a slider's target.
- **Tests:** crates/simple_effects/tests/it/quick.rs (proptest), crates/simple_effects_editor/tests/it/authoring_ctl.rs, crates/bevy_simple_effects/tests/it/disc_pack.rs

### SFX-272 Whole-number sliders

- **Source:** none (a library addition)
- **Oracle:** derived
- **Rule:** `Control::whole: bool` (false by default, left out of a file when false; the Rust
  snippet's `Control { … }` writes it) makes a slider hold whole numbers: `param::set` of
  `control.<name>` refuses a value outside the range as before, else keeps it rounded half
  away from zero; an instance's value (SFX-232) is clamped into the range, then rounded; so
  the value the targets read is whole wherever it is set. `param::validate` refuses `whole`
  on a colour control and on a slider whose min, max, default or value is not a whole number.
  A slider that is not whole behaves as before, bit for bit. `Control::with_whole(on)` sets
  it; turned on, a slider's min, max, default and value are rounded half away from zero. The
  editor's slider for a whole control steps by 1 and shows no decimals; the Advanced tree's
  `edit controls` has a `whole numbers` toggle per slider and `ctl control add|set NAME --whole
  true|false` sets it, both through `with_whole` (a change that leaves the control invalid
  changes nothing, SFX-105).
- **Tests:** crates/simple_effects/tests/it/quick.rs, crates/simple_effects_editor/tests/it/authoring_ctl.rs, crates/bevy_simple_effects/tests/it/disc_pack.rs

## Per-instance variance (SE30)

SE30 (2026-12-02, the user's request: "a way to add a bit of variance to effects so they don't
look uniform all the time"). Particles already vary inside one instance (the seed, per-particle
ranges, the `*_jitter` numbers), but two instances of one effect spawned a second apart looked
the same apart from that noise: the same size, amount and hue. SE30 lets a named control
(SFX-066) carry a spread, and lets each instance run its controls moved by a share of that
spread that it rolls once from its own seed. It builds on SE22's per-instance values: a rolled
value is an instance value (SFX-232), so the instance is, bit for bit, the instance of the
definition holding the rolled values, and instances that roll alike share their bake
(SFX-234). The rolls are quantized into the effect's `variants` (4 by default), so an effect
bakes at most that many definitions per set of given values. A spread is opt-in (a control without one, and
so every file before SE30, runs as before, bit for bit), and `exact` values turn it off for an
instance (tests, replays, a game that wants exact repeats, a fairness cue).

A playback-rate or time-offset spread is not added: the core has no playback rate (the caller's
`dt` is the time), and a game that wants one scales its own `dt` per entity. A uniform scale
spread needs nothing new: a `size` control targeting `effect.quick.size` with a spread is one.

### SFX-273 A control's spread, its parameters, files and code

- **Source:** none (a library addition)
- **Oracle:** derived
- **Rule:** `Control::vary: Vary { amount, hue, saturation }` (all `f32`, default 0: `Vary::
  NONE`; `Vary::is_none` when each is 0). A slider varies by `amount`, in the slider's own
  units, to either side of its centre (chosen over a share of its range: an author reads the
  slider's unit, and a range widened for the editor does not change the spread); a colour
  control by `hue`, degrees to either side (a turn about the grey axis keeping luminance, as
  SFX-063's hue), and `saturation`, a share to either side (the saturation multiplied by `1 ±
  saturation` around the colour's own grey), both as a turn of the modifiers the control
  targets (SFX-274), not of the control's value: a colour control off its default recolours
  every key to its hue (SFX-063), white cores included, while at its default it changes
  nothing, so a colour value rolled a degree off the default would recolour the whole effect
  at once; a turn of the targeted modifiers turns the authored keys at the default (a white
  core stays white) and the picked colour off it, as far either way. A colour does not vary
  in brightness: a brightness spread is a slider's (`brightness` or `light`) `amount`. Builders `Control::vary(Vary)`, `Vary::amount(a)`, `Vary::color(hue,
  saturation)`. `param::validate` refuses, at `controls[i].vary`, a spread that is not finite
  or is negative, a slider's `amount` above its `max − min`, a slider with a `hue` or
  `saturation`, a colour control with an `amount`, a `hue` above 180 and a `saturation` above
  1. Parameters (group `controls`, after the control's value): a slider's
  `control.<name>.vary` (float, typical `0..(max − min)/2`, refused outside `0..=max − min`), a
  colour's `control.<name>.vary.hue` (`0..=180`, typical `0..30`, degrees) and
  `control.<name>.vary.saturation` (`0..=1`, typical `0..0.5`), titled after the control and
  explained in `doc`; not structural and, as every `control.` path, no control's target.
  `EffectDef::variants: u32` (default `quick::DEFAULT_VARIANTS` = 4, `1..=quick::MAX_VARIANTS`
  = 64; `validate` refuses others): how many different rolls the effect's instances take
  (SFX-274), so at most that many bakes per set of given values (SFX-275); parameter
  `effect.variants` (an integer `1..=64`, after `effect.light_budget`), explained in `doc`.
  Four by default: a bake of a varied arena preset measured 1 to 10 ms (test profile, this
  machine; its colour control's targets take four walks each, SFX-234), paid once per variant
  the first time an instance rolls it, so a default of 8 doubled the hitches for little more
  variety beside the particles' own noise. RON writes `vary: Vary(amount: 0.25)` with only
  the non-zero fields and only for a control with a spread, and `variants` only when it is not
  4; a file without them reads no spread and 4, so every file before SE30 reads and writes back
  as before. The Rust snippet writes `vary` in every `Control { … }` literal (`Vary::NONE` or
  `Vary { amount, hue, saturation }`) and `variants` only when it is not 4 (`EffectDef::
  default()` has 4). `quick::bake` reads neither: the bake of a definition is its centre
  (SFX-067), and a spread never changes what the definition with its controls at their
  defaults runs (its controls' "defaults" are their centres).
- **Tests:** crates/simple_effects/tests/it/variance.rs

### SFX-274 An instance's variant and the values it rolls

- **Source:** none (a library addition)
- **Oracle:** derived, property
- **Rule:** `quick::varies(def)` is whether some control has a spread of its kind (a slider a
  non-zero `amount`, a colour a non-zero `hue` or `saturation`). `quick::variant(def, seed,
  values)` is `None` when `values.is_exact()` or nothing varies, else `Some(v)` with `v =
  hash_u32(hash_u32(lo ^ 0x7661_7279) ^ hi) mod variants` (`lo`, `hi` the seed's low and high
  32 bits; `hash_u32` SFX-115's): drawn from no generator, so the particles' draws (SFX-012)
  are those of an instance without a spread. `quick::level(name, part, v, n)` is the share of
  the spread variant `v` of `n` takes for part `part` of control `name` (0 a slider's amount, 1
  a colour's hue, 2 its saturation): 0 for `n ≤ 1`; else `−1 + 2k/(n − 1)` with `k = p[v]` and
  `p` the order of `0..n` that a Fisher–Yates shuffle makes with `j = hash_u32(key ^
  hash_u32(i)) mod (i + 1)` for `i` from `n − 1` down to 1 and `key = fnv1a32(name) ^
  hash_u32(part)`. So over the `n` variants each part of each control takes each of the `n`
  evenly spaced shares from −1 to 1 exactly once (for `n ≥ 2` no two variants roll a varied
  part alike), its order its own (two controls do not rise together), and a renamed or
  reordered other control changes nothing. `quick::varied(def, seed, values)` is the values the
  instance runs: without a variant, `values` without its `exact` flag; with one, `values` (flag
  cleared) with each slider that has a spread at its rolled value and each colour control
  that has one with its rolled turn. A slider's centre is the instance's value for it as
  `with_values` takes it (clamped into its range and held, SFX-272), else the definition's
  value; it rolls `held(clamp(centre + amount × level, min, max))` (so a whole slider stays whole
  and the spread never leaves the range; the shares differ per variant, the rolled values may
  not: a whole slider's `amount` below 0.5 rounds every roll back to its centre, and a centre
  at an end of the range clamps the rolls past it). A colour control's value stays as given
  and it gets `Turn { hue: hue × level₁, saturation: 1 + saturation × level₂ }`
  (`ControlValues::turn`, `set_turn`, `turns`; compared by bits with the values; `Turn::NONE`
  is hue 0, saturation 1). `with_values` (SFX-232 amended) applies a turn after the values:
  it adds its `hue` to the `hue` of each modifier the control targets (`X.quick` for a target
  `X.quick.color`, each once) and multiplies its `saturation`, kept within `bounds::HUE` and
  `bounds::SATURATION`; the control's value stays, so at its default the authored keys turn
  and off it the picked colour (SFX-063 applies the recolour, then the hue, then the
  saturation); a turn that is none, not finite, or names no colour control does nothing.
  A given value SFX-232 reports
  (unknown, of the other kind, not finite) does nothing as before: a control with a spread
  then rolls around the definition's value. All of it is pure: the same definition, seed and
  values give the same variant and values.
- **Tests:** crates/simple_effects/tests/it/variance.rs (proptest)

### SFX-275 An instance runs its variant

- **Source:** none (a library addition)
- **Oracle:** derived, property
- **Rule:** `EffectInstance::with_controls(def, seed, values)` (and `new`, `with_controls_in`)
  runs the bake of `with_values(def, varied(def, seed, values))` (SFX-232 amended): so it is,
  bit for bit and update for update, the instance of the same seed of the definition whose
  controls hold the rolled values and whose targeted modifiers hold the turns (particles, batches, lights, events, effect spawns, a GPU
  emitter's tables), and an instance of a definition without a spread, or with `exact` values,
  runs as before SE30. `controls()` is the values as given, `variant()` the instance's
  `quick::variant`. Instances of one definition with different seeds run their own variants;
  with one seed the same (`restart` and `set_def` keep the seed and so the variant).
  `set_controls(values)`: the values it has do nothing (SFX-233); other values whose `varied`
  equals the running ones (`exact` turned on or off where nothing varies) are kept without a
  bake or a flash, returning `true`; others are taken as SFX-233 says. `set_def` rolls with the
  new definition. Through a `BakeCache` (SFX-234) the instances of one definition with equal
  given values share at most `variants` bakes, one per variant they roll. `ControlValues` has
  `exact` (false by default; `.exact()`, `set_exact`, `is_exact`): it turns the variance off
  and is compared with the values. A bake costs 1 to 10 ms for a varied arena preset
  (SFX-273), once per variant while the cache keeps it (SFX-234).
- **Tests:** crates/simple_effects/tests/it/variance.rs (proptest)

### SFX-276 Variance on a Bevy entity

- **Source:** none (a library addition)
- **Oracle:** derived, screenshot
- **Rule:** `EffectControls` has `exact: bool` (false by default, reflected; `.exact()`), handed
  to the instance with the values (SFX-237): an entity runs the variant of its
  `ParticleEffect`'s seed, and one with `exact` the definition with its values as before SE30;
  a change of `exact` is a change of `EffectControls`, taken as SFX-233 and SFX-275 say. The
  seed stays the one the game gives (`ParticleEffect::with_seed`; 0 when it gives none, so
  entities spawned without seeds are alike, as their particles are), and an effect a spawn
  rule spawns has its own hashed seed (SFX-191) and so its own variant, taking its spawner's
  `EffectControls`, `exact` with them (SFX-237). Entities of one definition with equal values
  share the bake of each variant through `EffectBakes`. In a rendering app two entities of a
  varied definition with different seeds are drawn differently, and with `exact` alike.
- **Tests:** crates/bevy_simple_effects/tests/it/overrides.rs, crates/bevy_simple_effects/tests/it/gpu.rs

### SFX-277 The editor shows and edits variance

- **Source:** none (a library addition)
- **Oracle:** derived
- **Rule:** The editor's copies (`view copies=N`, side by side on a grid; copy `i` the seed
  `seed + i`) each run their own variant, so copies show the effect's variance; the view
  setting `variance` (`on`, the default, or `off`: `EditorAction::SetVariance`, a view setting:
  not in the file, not on the undo stack) gives every copy `exact` values when off, to see the
  authored centre. `ctl next_seed` (as the `seed +` button and the S key) moves every copy to
  the next seed, so to other variants; `status` lists `seed` and copy 0's `variant` (`null`
  without one). The spreads are parameters (SFX-273): `set control.size.vary=0.2`, the Advanced
  tree; `ctl control add|set NAME --vary A` (a slider) and `--vary-hue D --vary-saturation S`
  (a colour) set them, `edit controls` has a `vary ±` field per slider and `vary hue ±` and
  `vary saturation ±` per colour, all through `SetControl` (one undo step; a spread the
  definition refuses changes nothing, SFX-105); `ctl quick` and the control replies list
  `vary`. The gallery's script and the `bake` command show the authored centre
  (`variance=off`, `exact`).
- **Tests:** crates/simple_effects_editor/tests/it/control.rs, crates/simple_effects_editor/tests/it/authoring_ctl.rs, crates/simple_effects_editor/tests/it/shell.rs

### SFX-278 The arena packs' one-shots vary; their cues do not

- **Source:** none (a library addition)
- **Oracle:** derived
- **Rule:** The one-shots of the packs EP12, EP18, EP19 and EP20 carry these spreads (SFX-273),
  so hits one after another differ a little in hue, amount and light; every other control
  of the packs' presets has none, and every preset keeps 4 variants:

  | Preset | Spreads |
  |---|---|
  | `crit_hit` | `color` hue 8, saturation 0.15; `size` 0.12; `streaks` 0.3; `light` 0.2 |
  | `dash_blink` | `color` hue 8, saturation 0.1; `amount` 0.3; `light` 0.2 |
  | `death_poof` | `color` hue 10, saturation 0.15; `amount` 0.3; `light` 0.2 |
  | `ground_slam` | `color` hue 6, saturation 0.15; `dust` 0.3; `chips` 0.4; `light` 0.2; `distortion` 0.2 |
  | `disc_ricochet` | `color` hue 6, saturation 0.1; `sparks` 0.4; `light` 0.2 |
  | `disc_split` | `color` hue 6, saturation 0.1; `light` 0.2 |
  | `fire_impact` | `color` hue 8, saturation 0.15; `amount` 0.3; `light` 0.25 |
  | `frost_impact` | `color` hue 6, saturation 0.15; `amount` 0.3; `light` 0.2 |
  | `ice_shatter` | `color` hue 6, saturation 0.15; `amount` 0.3; `light` 0.2 |
  | `shock_impact` | `color` hue 8, saturation 0.1; `amount` 0.3; `light` 0.25 |
  | `emp_dome` | `color` hue 6, saturation 0.1; `light` 0.2 |
  | `launch_burst` | `color` hue 8, saturation 0.1; `light` 0.2 |

  What a game reads as a rule stays exact: a size or reach that is the gameplay's (`dash_blink`'s
  `distance`, `ground_slam`'s, `emp_dome`'s and `launch_burst`'s `radius`, `death_poof`'s and
  `ice_shatter`'s body `height` and `radius`, `disc_split`'s `count`), and the cues and loops
  (`area_telegraph`, `proximity_mine`, `kill_zone_wall`, `spawn_in` and the packs' other
  presets) have no spread. A hue spread is at most 10 degrees, so a colour keeps what it
  cues (fire orange, frost pale blue, a team's colour), and a game that colour-codes a rule
  plays the effect `exact`. "Default" with variance: the files' controls at their defaults
  are each preset's centre (SFX-260..SFX-263's tests hold for it, `quick::bake` and an
  `exact` instance play it); an instance with a seed plays its variant, each varied slider
  within its spread of its default and inside its range, each colour control turning the
  modifiers it targets by a hue within its hue spread and a saturation within 1 ± its spread
  (SFX-274: the authored colours turn, a white core stays white); the four variants of a varied preset run four
  different definitions; and no emitter's pool fills in any variant at full intensity.
- **Tests:** crates/bevy_simple_effects/tests/it/pack_variance.rs

## The preview height (SE31)

Until SE31 the editor showed every effect with its origin on the scene's floor (`y = 0`), so
an effect whose origin is meant to be in the air (a hit at a body's middle, a disc in flight,
a nozzle, a portal's centre) was cut in half by the floor, and the gallery's script raised
such effects for their pictures by moving every emitter, field and light of each, one preset
at a time. SE31 makes the height data: each effect says how high above the floor a preview
shows its origin, the editor stands its node there, and the gallery takes it from the file.

### SFX-279 An effect's preview height

- **Source:** none (a library addition)
- **Oracle:** derived, property
- **Rule:** `EffectDef::preview_height: f32` (default 0; builder `EffectDef::preview_height(h)`):
  how high above the floor a preview (the editor, the gallery) shows the effect's origin, the
  height that origin is meant to have where the effect is used: about 1 for a hit at a
  body's middle, a nozzle or a muzzle a little higher, 0 for an effect on the ground or on a
  surface. It is a viewing hint only: nothing in the core or the adapter reads it, so an
  instance of a definition that differs only in it runs bit for bit the same (SFX-012), and a
  game places an effect with its entity's transform as before. Named for what reads it
  (`preview`: only previews) and what it is (`height`: a distance up from the floor along the
  world's up, not an offset of the effect: it moves no emitter, field, light or beam end
  relative to the effect's origin, so the effect's own frame stays the game's). Parameter
  `effect.preview_height` (group `effect`, after `effect.variants`; a float, typical
  `0..10`, refused below 0, above `MAX_PREVIEW_HEIGHT` (1000: a kilometre is past any preview,
  and the editor's camera moves by the change of height, SFX-280, which a huge height would
  round away) or not finite; not structural), explained in `doc` (title "Preview
  height", unit "units above the floor", saying that only previews read it and that the
  editor's view setting `lift` overrides it). `validate` refuses a negative height or one
  above 1000 at `effect.preview_height` (a NaN with every number). RON writes `preview_height: 1.2` after
  `duration` and `prewarm` only when it is not 0; a file without it reads 0, so every file
  before SE31 reads and writes back as before. The Rust snippet writes `preview_height` only
  when it is not 0 (`..Default::default()` gives 0).
- **Tests:** crates/simple_effects/tests/it/preview_height.rs (proptest)

### SFX-280 The editor shows an effect at its preview height

- **Source:** none (a library addition)
- **Oracle:** derived
- **Rule:** The editor stands its preview node (every copy's origin) `model::node_height(s)`
  high in the world: the scene's floor (`model::floor_height`: the wire scene's grid and the
  point scene's floor at 0, the PBR scene's metal floor at `PBR_FLOOR` = −1.2; a textured
  floor where its scene's flat one is, SFX-207) plus the lift (`model::lift`): the view
  setting `lift` when it is given, else the edited definition's `preview_height`. So a
  ground effect stands on the floor in every scene (in the PBR scene too, where every effect
  stood 1.2 above the metal before SE31), and the engine presets, raised 1.2 (SFX-281), stand
  in the PBR scene exactly where they stood, beside its hull. The motion paths (`line`,
  `circle`) and the copies' grid run at that height (`scene::node_pose`: `copy_pose` raised);
  what is placed relative to a copy follows it (the shape, light and hover gizmos, the PBR
  scene's hull, which never lies lower than its radius above the floor, the test body's
  sweep, orbit and drop, SFX-217); a seek (SFX-140) plays at that height, its timeline's key
  holding it. The targets' preview points (SFX-240, amended) are given relative to the
  lifted origin's height: the world point of `X,Y,Z` is `(X, Y + node_height, Z)`
  (`model::preview_targets`), so a point at the origin's height reads `Y = 0` in every scene
  and at any lift. The view setting `lift` (`ctl view lift=auto|Y`: `auto`, the default, the
  effect's own; or a height `Y` in `0..=1000`; `EditorAction::SetLift(Option<f32>)`, JSON
  `{"set_lift":1.5}` or `null`) is a view setting like `variance` (SFX-277): not in the file,
  not on the undo stack, kept while other effects are shown (a session's), refused with
  nothing changed for a height outside `0..=1000` or not finite (all or none with the rest of a
  `view`); `view` lists it (`auto` or the number), `status` gives `lift` (the height above
  the floor in use), and the View tab has a row (a check box `lift: the effect's (h)`, off
  for a value of the session). The camera follows the node: whenever an action changes the
  node's height (another effect, another scene, the effect's `preview_height` edited, an
  undo, a reload, the `lift` setting) the orbit's target, and so the camera, moves up by the
  change, so the effect stays framed as it was; a camera placed (`ctl camera`, SFX-108) is
  where it was placed until the height next changes. At the start the orbit's target is at
  the node's height. The effect is the same in its own frame wherever the node stands
  (SFX-279: nothing reads the height), up to what depends on world coordinates: float rounding
  at another height (a few particles more or fewer of an emission by distance on a moving
  node) and world-space noise sampled at other places. The test body's Avian floor for a
  dropped ball stays where it was (SFX-221: −1.2 in the wire scene, under its grid).
- **Tests:** crates/simple_effects_editor/tests/it/model.rs, crates/simple_effects_editor/tests/it/control.rs, crates/simple_effects_editor/tests/it/shell.rs, crates/simple_effects_editor/tests/it/control_tcp.rs, crates/simple_effects_editor/tests/it/gpu.rs

### SFX-281 The presets' preview heights

- **Source:** none (a library addition)
- **Oracle:** derived
- **Rule:** A shipped preset whose origin is meant to be in the air carries a preview height
  (SFX-279): by its description, and for the test presets whose description does not place
  their origin (`sparks`, `fl_particle_burst`) by what they show (a spray from a nozzle, a
  puff in the air). Every other preset has none (0): an origin on the ground, at a
  character's feet, on a surface, a pad, a pedestal's top, a basin's water, a vent's mouth,
  under a cloud or a canopy, and `spirit_ribbons`, whose own offsets already hold the spirit
  about 1.1 over its origin:

  | Height | Presets | Where the origin is |
  |---|---|---|
  | 0.9 | `cloak_shimmer` | a body's middle (its rings start 0.9 below it, at the feet) |
  | 1 | `crit_hit`, `dash_blink`, `pickup_sparkle`, `disc_projectile`, `disc_split`, `magic_projectile`, `magic_impact`, `lightning_arc`, `energy_tether`, `water_spray`, `fl_particle_burst`, `energy_orb` and `energy_orb_shader` (EP23) | a hit at a body's middle, an item, a disc or a bolt in flight, an arc's or a tether's end, a hose's nozzle (its ground control, −1 by default, then on the floor), a demonstration puff |
  | 1.2 | `spell_charge`, `thruster_flame`, `missile_trail`, `smoke_trail`, `meteor`, `muzzle_flash`, `laser_beam`, `sparks`, `fl_beam`, `sword_slash`, `claw_swipe` and their shader versions (EP23) | a caster's hand, a ship's nozzle, a gun's muzzle, a weapon's beam or swing: where the PBR scene showed them before SE31 |
  | 1.3 | `shield_bubble`, `tesla_coil` | a shield around a character's chest, a coil's top electrode (its arcs' unseen stems reach 1.2 below) |
  | 1.4 | `torch_candle` | a torch's head |
  | 1.5 | `tractor_beam` | the projector |
  | 1.6 | `shield_hit` | a hit on top of a shield whose centre is 1.2 below it |
  | 2.2 | `fireball` (SH5) | a fireball's centre, its ball (2.1 at its largest) clear of the floor |
  | 2.6 | `dust_motes` | the middle of a ball of dust 2.5 in radius |
  | 3 | `vortex` | the centre of an upright ring 2.6 in radius |
  | 3.4 | `void_singularity`, `black_hole` (EP23) | a singularity in the air, its spirals or its disc clear of the floor |
  | 3.5 | `portal`, `nebula` (SH5) | the centre of an upright portal whose rim is about 3.2 out, the middle of a nebula's clouds |
  | 6 | `vacuum_explosion`, `ship_explosion`, `missile_explosion`, `mine_explosion` | a blast in space (the last three amended by EP21, SFX-282) |
  | 9 | `galaxy_vortex` | the core of a whirlpool whose disc reaches 8.5 out |
  | 10 | `warp_tunnel` | a viewer in space |

  Amended by SFX-331 (EP22): each shader version `NAME_shader` stands where its particles
  version does, with its height (`shield_bubble_shader`, `tractor_beam_shader`,
  `cloak_shimmer_shader`, `vortex_shader`, `void_singularity_shader`, `portal_shader`,
  `warp_tunnel_shader`; the others none), and the gallery shows it as it shows its particles
  version (`shot` reads the family's name; the changes made for a picture name its emitters).

  The built-in presets' old definitions (SFX-082) migrate with these heights. The gallery's
  script (SFX-203) shows each preset at its own height (`view lift=auto`, with the other view
  settings it resets per preset): what it raised by hand before (every emitter's offset,
  field centres, beam ends and light offsets of `dash_blink`, `crit_hit`, `pickup_sparkle`,
  `disc_projectile`, `disc_split`, `void_singularity`, `magic_projectile`, `magic_impact`,
  `spell_charge`, `shield_bubble`, `water_spray` with its ground control, `lightning_arc`,
  `tesla_coil`, `energy_tether`, `warp_tunnel`, `vacuum_explosion`, `tractor_beam`,
  `shield_hit` and `torch_candle`) is gone. Their stills stay as they were (within the
  renderer's noise), but for `warp_tunnel`, `shield_bubble`, `magic_projectile` and
  `disc_projectile`: the old way moved their emitters off the origin inside the effect's own
  frame, where their noise and spawn shapes then drew other particles; at the preview height
  every emitter is where the file puts it, so the same picture shows other particles (made
  again). It keeps what is not a
  height (the stand-ins, `torch_candle`'s and `warp_tunnel`'s moves along the floor,
  `tractor_beam`'s target, now `5.5,1.5,0` relative to the lifted origin, the lamp,
  `cloak_shimmer`'s picture in the metal scene at its old place, `lift=1.2`,
  `disc_projectile`'s longer trail). The stills of
  the presets it did not raise and the floor cut (`portal`, `vortex`, `galaxy_vortex`,
  `dust_motes`, `thruster_flame`, `missile_trail`, `smoke_trail`, `meteor`, `muzzle_flash`,
  `laser_beam`, `sparks`, `fl_particle_burst`; `fl_beam` draws nothing without the port's
  textures, its still the same) are made again at their heights: the cameras of
  the tall ones (`portal`, `vortex`, `galaxy_vortex`, `dust_motes`) raised and drawn back to
  hold them, the others' cameras, which looked about a unit up already, as they were.
- **Tests:** crates/bevy_simple_effects/tests/it/preview_heights.rs, crates/bevy_simple_effects/tests/it/preset_files.rs

## The space explosions pack (EP21)

EP21 (2026-12-05) adds three one-shot presets as files and nothing to the library, for a
space-combat game's ships, missiles and mines (the Freelancer port's enhanced mode draws its
explosions with the library's presets, ENH-031 there): `ship_explosion`, the second version of
`vacuum_explosion` (which stays as it is), and two variations of it, `missile_explosion` and
`mine_explosion`. The three share one set of controls, so a game configures every explosion
alike (its particle counts, the cloud's colour), and each instance rolls a variant (SE30), so
explosions one after another differ: the cloud's lobes, swell and hue, the ring's tilt, the
debris and the light. Its one rule records what the files claim.

### SFX-282 The space explosions pack's presets

- **Source:** none (a library addition)
- **Oracle:** derived, property, screenshot
- **Rule:** `ship_explosion`, `missile_explosion` and `mine_explosion` ship as files in the
  form `io::to_ron` writes, each with its description, provenance, a description on every
  emitter and controls whose descriptions name every target's path; with every control at
  its default the running definition is the file's own, and every `Set` target of a slider
  holds, in the file, exactly what the slider sets at its default (as SFX-247 says for EP15).
  **One-shots.** Each is a one-shot without a prewarm (`duration` 0.5, 0.4 and 0.4 s) whose
  bursts all fire within its duration; at intensity 0 and 1 it is finished within 4.5, 2.5
  and 3.5 s and not before 3, 1.5 and 2 s. No emitter has a field, an animation or a GPU
  simulation, every emitter is in the world's space, and every particle keeps the velocity it
  was born with, bit for bit, on a straight line. The emitters that are one quad a burst
  (`flash`, `glint`, `ring`, `ring_wake`, `shock`, `core`) have `lod_scale` 1: at a level of
  detail of 0.5 each still emits its quads while the bursts of many emit half.
  **One set of controls.** Each has the sliders `size` (0.25..4, no spread), `particles`,
  `cloud`, `sparks`, `debris`, `ring`, `shimmer` (each 0..2), `cloud_turn` (−50..50°),
  `cloud_lobes` (0..1, 0.5 by default), `cloud_swell` (0.6..1.4), `light` (0..3) and the colours
  `fire_color`, `cloud_color` and `ring_color`; the two with a flat ring (`ship_explosion`,
  `missile_explosion`) also `tilt` (−25..25°). `particles` multiplies the density of every
  emitter of many particles (the gas and its lobes, the debris, the sparks, the glinting dust,
  the ring's streaks) and leaves the single quads one each; `cloud` the gas and its lobes,
  `sparks` the sparks and the dust, `debris` the debris: at 0 none, at 2 twice as many (the
  same seed). `cloud_color` recolours the gas and its lobes and nothing else; `fire_color` the
  core, the sparks and the debris; `ring_color` the ring's emitters. `size` at 2 doubles every
  particle's speed and size and divides the streaks' stretch, so a streak's drawn length is
  twice its length at 1 (as `vacuum_explosion`'s, SFX-247). `ring` at 0 draws the ring's
  emitters black, `shimmer` at 0 gives `shock` no strength, `light` at 0 no light and at 3
  three times its intensity.
  **The ring.** On the flat two, `ring` (the thin leading edge), `ring_wake` (its body, a
  broader rim) and `shock` (the shimmer: the `distortion` look, no colour of its own) are
  quads in the effect's XZ plane (`Axis`, `+Y`, local) born at one time with the streaks that
  ride the edge (`ring_sparks`, `ring_tears`); on the mine they face the camera (a shell, round
  from every side) and `ring_sparks` are born on a sphere. `shock` grows exactly as `ring` does
  (the same size and lifetime). `ring_wake` slows (EaseOut) and is never larger than `ring`
  while both are alive, so the body falls behind the edge. `ring_sparks` fly at the edge's
  speed (half its growth over its life) at intensity 0, 0.5 and 1 and stay on it (within a
  seventh of its radius and 0.15 units), in its plane on the flat two; `ring_tears` (the torn
  edge, the flat two) fly within 7 degrees of the plane at the edge's speed give or take 16 %,
  some above the plane and some below. **`tilt`** turns the ring's plane about the effect's Z:
  at every value the normal of `ring`, `ring_wake` and `shock` and the plane of `ring_sparks`
  and `ring_tears` stay together (within 1 degree), the tilt is the value within 1 degree,
  and exactly at 0 and at either end.
  **The cloud.** Its ball (`gas`) and lobes (`lobe_a`, `lobe_b`, and on the ship and the mine
  `lobe_c`: cones of the same look and colours, turned off the centre) fly out of the centre;
  `cloud_turn` turns each lobe's heading and `cloud_lobes` shares the lobes' puffs between them
  (at 0.5 as written; toward an end one lobe swells and another shrinks to none), so the
  cloud's mean direction leans another way.
  **Variance.** Each has 16 variants and these spreads, and no other control has one: `tilt`
  25 (the flat two), `cloud_turn` 50, `cloud_lobes` 0.5, `cloud_swell` 0.2, `debris` 0.25,
  `light` 0.15, `cloud_color` hue 12 and saturation 0.2, `ring_color` hue 5. `size` and the
  counts a game sets have none. The 16 variants of each preset run 16 different definitions,
  each varied slider within its spread of its default and inside its range, and the cloud's
  lean differs between variants; with every slider at its largest, at its smallest, each alone
  at either end, and in every variant, no emitter's pool fills before the explosion is over.
- **Tests:** crates/bevy_simple_effects/tests/it/space_pack.rs

## Idle effects cost nothing (SE32)

A world places hundreds of small effects and turns the far ones down (`EffectInputs::lod` 0:
they spawn nothing and their particles die out). An effect with nothing alive still cost a
draw call per emitter (an empty batch's box at its place passed the frustum test, so Bevy
queued, sorted and drew 64 quads the vertex shader threw away), a buffer upload, an extracted
component, a light Bevy clustered at intensity 0, a compute dispatch for a GPU emitter and a
full step of the core. From SE32 such an effect sleeps: it costs (almost) nothing and wakes in
the frame it makes particles again. A game changes nothing: it sets `lod` as before.
(Requested by a world built on the library, which measured its forest valley's 555 leaf effects
at 2.2–2.6 ms a frame and 1.2–1.5 ms with nearly all of them empty.)

### SFX-283 A draw sleeps while it draws nothing or its effect is hidden

- **Source:** none (a library addition); bevy_camera 0.20.1 `VisibilitySystems`
- **Oracle:** property
- **Rule:** Each frame, in `SimpleEffectsSystems::Upload` after the GPU frames are gathered
  (SFX-151: a seek's zero step included) and before Bevy's
  `VisibilitySystems::VisibilityPropagate`, every draw's `Visibility` is `Hidden` while it
  sleeps and `Inherited` otherwise (only written when it changes). A draw sleeps while its
  drawn count is 0 (a CPU draw's batch count, a ribbon's joints included; a GPU draw's held
  slots, `live_of`), its emitter is switched off (SFX-102), or its effect is not shown: the
  effect entity has `Disabled`, or its own `Visibility` is `Hidden`, or it is `Inherited` (or
  absent) under a parent whose `InheritedVisibility` is false (as Bevy last propagated it: a
  parent's change reaches the draws a frame later; the effect's own `Visibility` the same
  frame). `Visibility::Visible` on the effect shows it whatever its parents. The decision reads
  the state after the update, never `lod`: an emitter whose `lod_scale` ignores the level of
  detail keeps drawing. So a draw that wakes (the level of detail back above 0, a burst, a
  control or definition change, a re-insert) is drawn in the frame its count rises, and an
  empty draw is no draw call. The effect entity carries `EffectAsleep` while every one of its
  draws sleeps (or it has none), and the systems that only concern drawing (`upload_batches`,
  `fit_meshes`, `place_draws`, `bound_draws`, `gather_shadows`) skip it and bring it up to date
  in the frame it wakes (a draw's `DrawSorted` says how its last upload was sorted, so it can
  lag while it sleeps; its `DrawResolution` is kept current);
  the update, the events, the spawns, the lights, the obstacles and the mesh shapes do not.
  The effect's lights (SFX-027) are hidden while it is not shown, and while their intensity is
  0 (SFX-285). The adapter owns the draws' and lights' `Visibility`: a game sets the effect's.
  (Amended by SFX-293: an effect with `EffectIdle` is not shown; by SFX-290: a warming effect's
  draws do not sleep.)
- **Tests:** crates/bevy_simple_effects/tests/it/culling.rs

### SFX-284 A sleeping draw uploads nothing; only a draw drawn smaller carries its resolution

- **Source:** bevy_extract 0.20.1 `ExtractComponentPlugin::extract_visible`
- **Oracle:** property
- **Rule:** (Amended by SFX-351: of the shared buffer, a sleeping draw has no block in what is
  written, and a frame in which every draw sleeps writes nothing.) `upload_batches` writes a
  draw's buffer (and its `DrawSorted`) only while the draw
  does not sleep (SFX-283): a sleeping draw's `Assets<ShaderBuffer>::get_mut` is never called,
  so Bevy sends no `AssetEvent::Modified` for it and neither clones, prepares nor writes its
  buffer; in the frame it wakes it is written with that frame's batch (one `Modified`). A draw
  carries `DrawResolution` only while its emitter's divisor is above 1 (taken away when it
  goes back to 1; the low-resolution pass reads a missing one as 1, SFX-179), and the component
  is extracted only for draws a view sees (Bevy's `extract_visible`: a draw out of view keeps
  the copy it had in the render world, which the pass, reading only the phase's items, never
  looks at).
- **Tests:** crates/bevy_simple_effects/tests/it/gpu.rs

### SFX-285 A dark light is hidden

- **Source:** bevy_light 0.20.1 `PointLight`, `SpotLight` (they require `Visibility`)
- **Oracle:** property
- **Rule:** An effect's light entity (SFX-027) is `Visibility::Hidden` while its intensity is 0
  (the effect's `EffectLightSettings` off, a light layer that follows an emitter switched off,
  a finished effect, a sample of intensity 0) or while its effect is not shown (SFX-283), so
  Bevy neither extracts it nor assigns it to clusters; it is shown again in the frame it is lit,
  at its sample's place, colour and range.
- **Tests:** crates/bevy_simple_effects/tests/it/culling.rs

### SFX-286 An idle GPU frame is not run

- **Source:** none (a library addition)
- **Oracle:** property
- **Rule:** A GPU draw's frame (SFX-151) whose step visits no slot (`Step::slots` 0: nothing
  held now or in the last update), has no spawn and no reset changes nothing the GPU holds:
  `gather_frames` hands it over as idle (no step uniform built, no tables cloned), and the
  render world keeps the draw's buffers and anything that waits for its next pass but writes
  no uniform, runs no step and no sort for it. The frame in which the last particle dies still
  runs (it visits the slots that held particles and writes the header's count 0), so a draw
  wakes from a GPU that holds nothing.
- **Tests:** crates/bevy_simple_effects/tests/it/gpu_sim.rs (`FL_GPU_TESTS=1`)

### SFX-287 An asleep instance's update is cheap and changes nothing else

- **Source:** none (a library addition)
- **Oracle:** property
- **Rule:** `EffectInstance::update` of a started instance (no prewarm step in it), not just
  redefined, without lights, none of whose emitters keeps slots or would take them (a GPU
  emitter with a backend, switched off or not), whose emitters each are either switched off or
  hold no particle or are paused at the update's inputs (SFX-347: their particles are left as
  they are), are no alchemy emitter, no ribbon drawn from joints (a trail or a beam),
  gather no burst events and, in a step (`dt` above 0) before the duration's end, have a count
  factor of exactly 0 at the update's inputs (`count_factor(lod, ctx)`: `lod_scale`'s value,
  else the level of detail; a zero step or a duration over emits nothing at any factor, a NaN
  duration is never over), takes a short path: the age and the elapsed time advance by `dt`, the last frame becomes `transform`, the
  events and effect spawns are emptied, the flash is off, the switched-off emitters are reset
  as SFX-102 says, the owed fractions follow the same arithmetic as a full step (they stay as
  they were for a finite rate), the children's trigger counts and the spawn rules' counts stay
  (their rules change only with a redefinition, which takes the full step), and every batch is
  empty (count 0, no
  data, no bounds; `unbounded` for a screen-sized emitter, its axis flag as packing sets it).
  No random number is drawn. The result equals a full step's bit for bit (the instance, its
  batches, events, spawns and lights; `EffectInstance: PartialEq`), so SFX-012 holds:
  property, every built-in effect run through a level of detail of 1, then 0 until it is
  empty, then 1 again, with and without the short path (`#[doc(hidden)]
  EffectInstance::update_full`; `update_slept` says which path an update took, and it is taken
  exactly when `sleeps` says it may be), and a looping burst and a repeating effect wake in
  phase. An effect whose particles outlive the level of detail's fall holds them at 0 and
  sleeps only when the emitters holding them pause (SFX-347: the shader-first surfaces, one
  particle each that lives for ever); it is compared bit for bit all the same.
  `is_finished` and `DespawnWhenFinished` are unchanged.
- **Tests:** crates/simple_effects/tests/it/asleep.rs

## The editor's follow-ups (ED1..)

Units from the editor's open items in STATUS.md, made one at a time (the user, 2026-12-06).

### SFX-288 What is typed in a field is not lost

- **Source:** none (an editor addition; the open item of SE2d: a description typed and the
  window closed without leaving the field was lost)
- **Oracle:** derived
- **Rule:** A window's text field (the effect's name, description and provenance, an emitter's
  name and description, an animation's path, a control's name, title, unit, description and
  target paths) keeps what is typed in it as a draft (`model::Drafts`, pure): the action its
  edit sends (`SetText`, `RenameEmitter`, `SetControl`), made anew each frame from the state
  the field shows. A draft exists only while its field has the focus and holds a text other
  than the value it edits; while it exists the field shows it. It is sent once, as the user's
  action:
  - when its field is drawn without the focus (Enter, Escape, a click elsewhere, the focus
    gone while the windows were hidden for a screenshot);
  - at the end of a frame of the windows in which its field was not drawn (its tab, header or
    window closed, the windows hidden by the `ui` view setting, its emitter no longer shown);
  - before an action of another source: a file's change (SFX-084) is applied after the drafts;
    an agent's request that changes or acts on the state (one planned as actions) while a
    draft waits is held to the next frame, the drafts sent in this one, closed as an undo step
    of their own (`Commit`), and it is planned then against the state with what was typed
    (`control::protocol::defers`, pure), so an agent's `control set`, `save`, `export` or
    `open` keeps what was typed; the requests after it in the frame wait with it, in order.
  A request of undo or redo alone is not held and sends no draft: it changes the state under
  the drafts. A draft refused when sent this way (a name taken, an empty name), or under which
  an agent's request changed the state without sending it, is stale: its field still shows
  it, it is not sent before another request, it is made anew (and fresh) when its field is
  drawn again, and it is dropped, not sent, when its field goes. A draft equal to the value
  sends nothing. The fields of a button's input (a new effect's or emitter's name, a file
  name, a template) are not drafts: they send nothing until their button. A frame in which
  the windows are not run (a viewport screenshot, SFX-109) sends nothing; a pass of theirs
  that egui discards sends no draft of a field it did not draw (the pass after it draws the
  fields again), but an edit sent by a field drawn without the focus in it is sent. Reads,
  `watch`, screenshots and `step` send no draft.
- **Tests:** crates/simple_effects_editor/tests/it/drafts.rs, crates/simple_effects_editor/tests/it/ui_authoring.rs, crates/simple_effects_editor/tests/it/shell.rs, crates/simple_effects_editor/tests/it/control_tcp.rs

### SFX-318 The camera placed from the command line

- **Source:** none (a library addition; the flags are named as `bake`'s, the placement is
  SFX-108's)
- **Oracle:** derived
- **Rule:** `--camera X,Y,Z` (the camera's position), `--look-at X,Y,Z` (the point it looks
  at) and `--fov DEG` (the vertical field of view in degrees) place the editor's camera at the
  start, with the names `bake` uses and SFX-108's placement: each flag left out stays as the
  editor starts it, and no flag leaves the start as it was; `--fov` alone changes the
  projection and leaves the orbit exactly as it starts. A point is three finite numbers
  separated by commas (spaces around each allowed); the field of view lies in `FOV_RANGE`
  (`1..=170`); a `--camera` equal to the `--look-at` is refused. A refused value fails the
  command line, as any flag's does (SFX-030), and the editor does not start. Given, they are
  `EditorConfig::camera` (`model::CameraPlace`) and the start's last action is
  `EditorAction::SetCamera` with it, after the loads, the `--set` edits, the selections and
  the refresh, so what those change in the node's height (SFX-280) does not move the camera
  off its place; the camera then is where the flags put it (within SFX-108's pitch limit: a
  camera straight above or below its target is turned off the vertical by at most
  `π/2 − MAX_PITCH`), and moves with the node's height from there as a placed camera does. One
  flag of the two given where the other already is (a `--camera` alone at the point the
  editor starts looking at, or a `--look-at` alone at its starting position) places nothing,
  the camera as it starts, and says so on stderr. The world points are SFX-280's: the
  effect's origin stands at the node's height (`ctl status`'s `lift` above the scene's floor).
  `ctl camera` and `status` read the camera so placed (`scene::camera_view`). Without
  rendering (`--headless`) the camera draws nothing; it is placed and read all the same.
- **Tests:** crates/simple_effects_editor/tests/it/config.rs, crates/simple_effects_editor/tests/it/shell.rs

## Pre-loaded and pooled effects (SE33)

A game fires some effects in rapid succession: muzzle flashes, hits, sparks, a projectile's
impacts (SFX-192 spawns them by the dozen). Each one used to cost a whole effect: a new instance
and its pools, a light and a draw entity per emitter, a GPU buffer and a material per draw, all
freed again when it finished. And the first of its kind waited for Bevy to compile its render
pipelines, so the first shot was late or missing. From SE33 a game can warm effects up while it
loads (`EffectWarmUp`: their pipelines are compiled before play, with a run condition that says
when) and keep a pool of them (`EffectPool`): firing one restarts an idle member in place, keeping
its draws, buffers and materials, and a member that finishes goes back to the pool instead of
being despawned. Firing a member gives the particles a newly spawned effect would have. (The
user's request, 2026-12-09: "pre-load effects that need rapid succession".)

### SFX-289 An instance restarts with a seed and control values

- **Source:** none (a library addition)
- **Oracle:** property
- **Rule:** `EffectInstance::restart_with(seed, values, cache)` makes the instance what
  `EffectInstance::with_controls_in(def, seed, values, cache)` makes of its definition (`def`,
  the one it was made with or last given: the variant rolled from the new seed, SFX-274, the bake
  of the values, SFX-232), keeping what a restart keeps (`restart`: its backend, SFX-151; its
  obstacles, SFX-214; whether bodies are on, SFX-219; its targets, SFX-235) and starting the next
  epoch. Its updates then give, bit for bit, the batches, counts, lights, events and spawns of a
  new instance made that way (with the same backend, obstacles, bodies and targets). The
  memory of its particle pools and batches is kept: an emitter's pool and batch keep their
  capacity, so a restart allocates no particle storage.
- **Tests:** crates/simple_effects/tests/it/restart.rs

### SFX-290 An effect warms up

- **Source:** bevy 0.20.1 `examples/showcase/loading_screen.rs` (pipelines read from the render
  world's `PipelineCache` during extraction)
- **Oracle:** property
- **Rule:** An effect entity with `EffectWarmUp` warms up: its draws are drawn (amending
  SFX-283: they do not sleep, even empty, with their emitter switched off, or their effect not
  shown or idle, SFX-293), so every camera that sees them (by their render layers, SFX-134)
  specializes and compiles their pipelines while they draw nothing; they are not culled by
  their bounds (amending SFX-176: they keep `NoFrustumCulling`, so where the effect stands does
  not matter). It is warm once it has its
  instance and its draws and every draw is ready: at once in an app without rendering
  (`EffectsRender(false)` or no render app), else when SFX-291 says so. Then, in
  `SimpleEffectsSystems::Upload` before the draws sleep, `EffectWarmUp` is removed, the draws
  sleep or wake by SFX-283 that same frame, and the entity event `EffectWarmed` is triggered on
  the effect. An effect whose definition is not there yet (a file still loading, a name not
  registered), a mesh emitter whose mesh has not loaded, or an app with no camera that sees the
  effect stays warming; a `Disabled` one warms as any other. `effects_warm`, a run condition,
  is true while no entity has `EffectWarmUp` (`Disabled` ones included; a loading screen waits
  on it). A re-inserted `ParticleEffect` keeps
  `EffectWarmUp` and warms its new draws.
- **Tests:** crates/bevy_simple_effects/tests/it/pool.rs, crates/bevy_simple_effects/tests/it/gpu.rs

### SFX-291 A warming draw's pipelines are ready

- **Source:** bevy_pbr 0.20.1 `SpecializedMaterialPipelineCache`,
  `SpecializedPrepassMaterialPipelineCache`; bevy_render 0.20.1 `PipelineCache`
- **Oracle:** property
- **Rule:** In Bevy's `ExtractSchedule` (so what the last rendered frame left) the render world
  marks a warming draw (`DrawWarmUp`) ready when at least one view has a material pipeline for
  it, every view's material pipeline and prepass pipeline for it is
  `CachedPipelineState::Ok`, a draw simulated on the GPU (SFX-151) has the simulation's
  pipelines, and a self-shadowing draw (SFX-211) has the shadow pass's while that pass runs
  (`EffectShadows`: not without compute shaders). A draw whose material is made again
  (`RemakeMaterial`, SFX-079) while it warms is not ready again and settling: the next
  extraction (whose caches still hold what its old material specialized; Bevy drops that entry
  while rendering the frame) leaves it alone, and from the one after it is judged anew. A
  pipeline that failed
  never becomes ready (the effect stays warming, and Bevy logs the error). The passes that are
  one per camera, not one per draw (the low-resolution composite, SFX-179; the distortion
  resolve, SFX-243), are not waited for.
- **Tests:** crates/bevy_simple_effects/tests/it/gpu.rs

### SFX-292 An effect pool and its members

- **Source:** none (a library addition)
- **Oracle:** property
- **Rule:** `EffectPool { effect, size, when_full }` (immutable) on an entity makes `size` member
  entities when it is inserted (a re-insert despawns the old members and makes new ones): each
  has the pool's `effect` (seed 0), `PooledIn(pool)` (the pool lists them in `PoolMembers`, in
  the order they were made; despawning the pool despawns them), `EffectIdle` (SFX-293),
  `EffectWarmUp` (SFX-290), the pool's `RenderLayers` when it has one, and a `Transform` at the
  origin. Members are root entities: a fired member stands where it was fired in the world.
- **Tests:** crates/bevy_simple_effects/tests/it/pool.rs

### SFX-293 An idle effect

- **Source:** none (a library addition)
- **Oracle:** property
- **Rule:** An effect entity with `EffectIdle` is not updated (amending SFX-018: its instance,
  clock and particles stay as they were), its events and spawns are not read again (SFX-190,
  SFX-192), and it is not shown (amending SFX-283: its draws and lights sleep; a warming one's
  draws are still drawn, SFX-290), and its particle bodies stop (SFX-220: they are despawned and
  none are made or moved for it). Inserting `EffectIdle` on a running member returns it to its
  pool at once (its particles vanish, its `EffectDepth` is removed); on any other effect it
  pauses and hides it until removed.
- **Tests:** crates/bevy_simple_effects/tests/it/pool.rs,
  crates/bevy_simple_effects/tests/it/bodies.rs

### SFX-294 Firing an effect from a pool

- **Source:** none (a library addition)
- **Oracle:** derived (a fired member against a newly spawned effect, bit for bit)
- **Rule:** The entity event `FireEffect { entity: pool, transform, seed, inputs, controls,
  targets }` takes the pool's first idle member (in `PoolMembers` order) that has its instance,
  and in the observer: sets its `Transform`, `EffectInputs`, `EffectControls` and
  `EffectTargets` to the event's, its `GlobalTransform` to the transform's (a root: so the GPU's
  hand-over of the frame, SFX-148, starts it there), removes its `EffectDepth` and `EffectIdle`,
  takes away its
  particle bodies (SFX-220), and restarts its instance with the seed and the controls' values
  (SFX-289). When the restarted instance runs a definition its draws fit (`draws_fit`, as a
  reloaded definition, SFX-079), the draws, their buffers and materials are kept (a material
  whose numbers changed is remade); otherwise the member's `ParticleEffect` is inserted again
  with the seed (built anew, SFX-017). From then on the member gives, frame for frame, the
  particles of an entity spawned in the same frame as
  `(effect with the seed, transform, inputs, controls, targets)`. When no member is idle the
  pool's `when_full` decides: `PoolFull::Grow` (the default) spawns that entity as a new member
  (`PooledIn`, not warming: its kind's pipelines are compiled; its `GlobalTransform` set too); `PoolFull::Oldest` restarts the
  running member whose instance is oldest (the first in order on a tie) as above;
  `PoolFull::Skip` does nothing. A `FireEffect` on an entity without `EffectPool` does nothing.
  A member fired counts as running at once: two fires before the commands of the first are
  applied (two `World::trigger` calls in a row) take two members.
- **Tests:** crates/bevy_simple_effects/tests/it/pool.rs

### SFX-295 A finished member goes back to its pool

- **Source:** none (a library addition)
- **Oracle:** property
- **Rule:** After the update (where SFX-192 despawns a finished effect), a running pool member
  whose instance `is_finished` becomes idle (`EffectIdle` inserted, so its `EffectDepth` is
  removed, SFX-293)
  and is fired again later; nothing is despawned. A member whose effect has no duration never
  finishes: it runs until the game inserts `EffectIdle` (SFX-293) or fires it with
  `PoolFull::Oldest`.
- **Tests:** crates/bevy_simple_effects/tests/it/pool.rs

### SFX-296 Spawned effects are fired from a pool of their name

- **Source:** none (a library addition)
- **Oracle:** property
- **Rule:** (Amends SFX-192.) A request whose effect has a pool that plays the version it asks
  for is fired from that pool (SFX-294) instead of spawned (with several such pools, one of
  them). The request asks for its family's version in the spawner's style (SFX-329:
  `resolve(effect, style)`); a pool (an entity with an `EffectPool` whose `effect` names no
  file) plays `resolve(name, style)` of its effect's name in the style its members play (a
  member's `PlayedStyle`; before any is built, its effect's own style, else `EffectStyle`), so
  a pool of a shader version's own name serves its family's requests in the shader style, and
  a pool playing particles serves none of them. A request no pool plays is spawned as before,
  in the spawner's style. Fired: at the request's position, with its seed, the spawner's controls and targets,
  default inputs, and `EffectDepth(depth + 1)` on the member fired or grown. The depth limit, the
  effect's `duration`, and the cap of `MAX_SPAWNED_EFFECTS` (running members with `EffectDepth`
  above 0 count; idle ones carry none) apply as before; a pool's `PoolFull::Skip` drops a request
  it has no member for. A request spawned as before (no pool) gets its `GlobalTransform` with its
  `Transform` (it is spawned after the frame's propagation: so the GPU's hand-over of the frame,
  SFX-148, starts it at its place, not at the origin).
- **Tests:** crates/bevy_simple_effects/tests/it/pool.rs
## The capability catalogue and `kit` (AG1)

The first unit of the agents' toolkit (`docs/agent-toolkit.md`; the user, 2026-12-09: "yes
build all of it"): what the library can do, as data an agent can ask for without a running
editor. Rules from SFX-300 on (SFX-283..SFX-299 are taken by work on other branches).

### SFX-300 The capability catalogue

- **Oracle:** property
- **Rule:** `simple_effects::kit::catalogue()` lists every building block as a `Capability`
  (`kind`, `name`, `description`, `set`: where it is set, `params`). The kinds are `kit::KINDS`
  in that order: `look`, `shape`, `field`, `facing`, `blend`, `simulation`, `motion`, `space`,
  `field_space`, `emission`, `strip`, `ribbon_uv`, `trigger`, `sort`, `resolution`,
  `mesh_shape`, `light_spread`, `light_shape`, `curve`, `input`, `interp`, `loop`, `feature`.
  For every kind but `feature` the names are exactly `kit::choices(kind)` (the parameter
  tree's choice lists: `look::NAMES`, `param::SHAPES`, `param::FIELDS`, …) in that order, each
  once, except `field.custom` (it needs a function in code). The features are the optional
  parts an emitter or an effect switches on: `bursts`, `per_distance`, `lod_scale`, `max_live`,
  `animate`, `mesh`, `self_shadow`, `bodies`, `obstacles`, `events`,
  `spawn_effects`, `near_fade`, `soft`, `lit`, `rounded`, `screen_size`, `prewarm`, `lights`.
  Every capability has a description that is not empty (a look's is its catalogue entry's, an
  input's `doc::input`'s, a feature's the parameter tree's explanation of its switch) and a
  `set` of the form `PATH=VALUE` with `EMITTER`, `PROP` and `[I]` standing for an emitter's
  name, a property's path and a list index; keys (`kind.name`) are unique. A capability's
  parameters are the parameter tree's (SFX-023, explained by SFX-032) for a probe emitter with
  that block chosen or switched on, below the block's prefix, with the explanation's title,
  description, unit and typical range, the value the block starts with, and a choice's names;
  a look's are its `LookSpec`'s. Every `EMITTER.…` and `effect.…` switch of a feature is a
  parameter of the probe it is set on. `kit::find(key)` gives the capability of a key, or of a
  bare name exactly one kind has.
- **Tests:** crates/simple_effects/tests/it/kit.rs

### SFX-301 The blocks a definition uses

- **Oracle:** derived, property
- **Rule:** `kit::uses(def)` lists per owner (the effect, `None`, first; then each emitter by
  name, in order) the keys of the blocks it uses, sorted, each once: an emitter's look (by its
  canonical name, an alias resolved), shape, field kinds, facing, blend, simulation, motion,
  space, field frame, emission, strip, ribbon texture, trigger, sort, resolution and mesh shape
  as chosen (defaults included), the field kinds of `fields[N].kind` (not a field's
  properties' kinds), the curve kinds, inputs, interpolations and loops its
  properties' parameters show, and the features it has on; the effect's own features
  (`prewarm`, `lights`) and its light layers' spreads and shapes under the effect.
  `kit::users(def, key)` gives the owners that use a key; `kit::uses_all(def, keys)` whether
  every key is used somewhere in the definition. A key may be a bare name, which matches the
  block of any kind of that name.
- **Tests:** crates/simple_effects/tests/it/kit.rs

### SFX-302 `simple_effects_editor kit`

- **Oracle:** derived
- **Rule:** `simple_effects_editor kit COMMAND …` answers in compact text (SFX-341; one JSON
  line with `--json`; amended by AG7) and needs no
  running editor (it returns before any Bevy app is made). `kit::run(args, effects)` is the
  pure part over the effect files read. Commands (`kit::COMMANDS`): `caps` (each kind of
  `kit::KINDS` with its description and its blocks' names), `caps KIND` (that kind's blocks:
  key, where set, description, the number of parameters), `caps KEY` (one block with every
  parameter: name, title, description, unit, default, typical range, choices, a choice's
  default by name), `explain TERM` (a block, else a parameter by its key or path:
  `doc::base` of the term with its indices dropped, or of the term without its first part),
  `examples KEY [--limit N]` (each emitter of the effects that uses the block, with its
  effect, file, description and RON, which `io::emitter_from_ron` reads back; 3 unless
  `--limit`, 0 for all; `total` counts them all), `find KEY…` (the effects that use every
  block named, with the owners that use each), `effects` (the files with each effect's name,
  number of emitters and first sentence, or the file's error) and `guide` (AGENTS.md, as
  `ctl guide`). The effects are those of `--effects-dir DIR`, else the directory the editor
  would open (SFX-083), else the built-in effects. A refusal is `{"ok":false,"error":…}` with
  `suggestions` (SFX-303) when a name is unknown, and exit code 1; a bare name several kinds
  have is refused with their keys as the suggestions. `kit --help` lists every command of
  `kit::COMMANDS`; the editor's `--help` names `kit`.
- **Tests:** crates/simple_effects_editor/tests/it/kit.rs

### SFX-303 Suggestions for a misspelt name

- **Oracle:** derived, property
- **Rule:** `kit::distance(a, b)` is the edit distance (insertions, deletions,
  substitutions) by characters. `kit::suggest(term, candidates)` gives the candidates within
  a distance of 2 of the term (3 when the term has 8 characters or more), or containing the
  term when it has 3 characters or more, or whose last dotted part is the term's last dotted part, when that part has 3
  characters or more; nearest first, ties by name, each once, at most
  `kit::MAX_SUGGESTIONS` (5), never the term itself.
- **Tests:** crates/simple_effects/tests/it/kit.rs

## Check, lint, diff and headless stats (AG2, AG3)

AG2 and the headless half of AG3 (`docs/agent-toolkit.md`): an effect judged from numbers and
checked for the mistakes that are easy to make and hard to see, and two versions compared by
parameter. The pixel half of AG3 (coverage, luminance) needs rendering and comes with AG4.

### SFX-304 A headless run's numbers

- **Oracle:** derived, property
- **Rule:** `simple_effects::stats::run(def, cfg)` plays a fresh instance of `def`
  (`EffectInstance::with_controls` with `cfg.seed` and `cfg.controls`) for
  `round(cfg.seconds / cfg.dt)` steps (at least 1; a step that is not finite and positive is
  `stats::DT`, 1/60 s) with `cfg.inputs`, the instance placed at `cfg.motion · t` after each step
  of time `t` (zero: at the origin). `RunConfig::of(def)` is 1/60 s, seed 1, the default inputs
  and controls, no motion and `stats::default_seconds(def)`: a one-shot's duration plus
  `stats::longest_life(def)` (each emitter's lifetime peak by its keys times
  `1 + lifetime_jitter`, the largest) plus 0.5 s, a loop's 6 s, at most 20 s. `Stats` holds the
  run's length (`steps · dt`), steps and motion; `finished_at`, the first step's time after which
  `EffectInstance::is_finished`; the most particles alive in all emitters after a step and the
  most lights; the live particles of all emitters at the step nearest each 0.1 s (the
  first whose time is past it less half a step; `live_curve`); per emitter its name, whether it is enabled, its capacity, its most and mean
  live particles over the steps, the steps that ended with its pool full, the first and last
  step that ended with particles alive, the most quads it drew after a step (`peak_drawn`, the
  batch's count), the box of its live particles' positions, and the particle-steps below the
  floor (`y < -preview_height - 0.01`) out of all its particle-steps; and a `fingerprint`, FNV-1a
  (64 bits) over each emitter's appearance as the instance runs it (controls applied) and every
  step's batches (emitter, count, every float's bits) and lights (count, each intensity and
  position). Two runs of one definition and configuration give equal stats; a change to what is
  drawn (a colour, a look parameter a control sets) changes the fingerprint.
  `stats::peak(prop)` is a property's largest value by its keys (a constant's value, the largest
  key of a curve or of any inner curve); `stats::peak4` the same per component of a colour.
- **Tests:** crates/simple_effects/tests/it/stats.rs

### SFX-305 `kit stats`, `kit check` and `kit diff`

- **Oracle:** derived
- **Rule:** `kit stats TARGET [--seconds S] [--intensity X] [--seed N] [--move X,Y,Z]` replies
  with SFX-304's numbers of the target's run (`RunConfig::of`, changed by the options; the
  fingerprint as 16 hexadecimal digits; seconds to the millisecond). A TARGET is a file named
  on the line (a `.ron` path, read as it is given), a file of the directory by its name, or an
  effect of the directory by its name; an unknown one is refused with the nearest effect names.
  `kit check TARGET…` replies with each target's file and effect, or refuses (exit 1) with
  `files` holding each target's result and the errors of those that do not read, each a
  `FILE:LINE[:COL]: message` line (SFX-078). `kit diff A B` replies with `diff::diff` of the two
  (SFX-307). Options out of range (`--seconds` outside 0..=120, a non-number) are refused.
- **Tests:** crates/simple_effects_editor/tests/it/kit.rs

### SFX-306 Lints

- **Oracle:** derived
- **Rule:** `simple_effects::lint::lint(def, cfg)` gives `Finding`s (`lint`, `severity`,
  `path`, `message`, `fix`), warnings before notes, and the main run's stats. The lints
  (`lint::LINTS`):
  `nothing_drawn` (warning): an enabled emitter that drew nothing (`peak_drawn` 0) in the main
  run, in runs at intensities 0, 0.5 and 1, and (with `cfg.controls`) in the runs with each
  control at its ends; `needs_motion` (note) instead when the emitter emits only by distance
  (a `per_distance` peak above 0, a rate peak of 0, no bursts) or is a trail ribbon, or is a
  child of such an emitter (`lint::needs_motion`). `invisible` (warning): an enabled emitter
  whose size peak is 0 or less, or (unless its look is `distortion`) whose colour's alpha peak
  is 0 or less, unless it is a parent of a child emitter, spawns effects or reports events.
  `pool_full` (warning): an enabled emitter of capacity above 1 whose pool ended a step full.
  `below_floor` (note): more than half of an enabled emitter's particle-steps below the floor.
  `never_ends` (warning): a one-shot not finished in a run at least `default_seconds` long.
  `loop_empties` (note): a loop that had particles and has none at its last sample.
  `late_burst` (warning): a burst timed at or after the duration. `unknown_look_param`
  (warning): a look parameter its built-in look does not have. `look_param_range` (note): one
  outside its typical range widened by the range's span on each side. `hot_colour` (note): a
  colour component peak above 64. `missing_text` (note): an empty effect description or
  provenance or emitter description. `dead_control` (warning): a control whose every end
  (`lint::ends`: a slider's min and max that differ from its value, a colour's opposite of green
  or magenta) gives the fingerprint of the baseline run, all runs with exact controls;
  `idle_control` (note) instead when every emitter its targets name drew nothing in the
  baseline. `volume_unshaded` (warning; added in SH5, 2026-12-10): a mesh with a volume and
  no shade stack; `volume_mesh` (warning; SH5): a volume on a shape that holds no ball
  (SFX-336). `LintConfig::of(def)` runs `RunConfig::of(def)` with the controls tried, moving at
  `lint::MOTION` (0, 0, 4 units/s) when an emitter needs motion. `kit lint TARGET [RUN]
  [--no-controls]` replies with the findings, their counts by severity and the main run's
  stats.
- **Tests:** crates/simple_effects/tests/it/lint.rs, crates/simple_effects_editor/tests/it/kit.rs

### SFX-307 Two definitions compared by parameter

- **Oracle:** derived, property
- **Rule:** `simple_effects::diff::diff(a, b)` lists the `Change`s (`path`, `before`,
  `after`; `None` where the path is not on that side), sorted by path: each emitter on one side
  only (its name, `emitter` on its side), each parameter path (SFX-023) whose value differs or
  that is on one side only, with values as `diff::value_text` (a choice's name, `on`/`off`, a
  number as Rust prints an `f32`), and each text that differs (`effect.name`,
  `effect.description`, `effect.provenance`, each emitter's `description`, `look`, `texture`,
  `texture2`, a child's `trigger.parent`, its `custom` channels' names, each `animate[i].path`
  and `spawn_effects[i].effect`, each control's `title`, `description`, `unit`, a slider's
  `range` (`MIN..MAX, default D`), a colour's `default`, and its `targets` (each `PATH MODE ×
  SCALE + OFFSET`)). A definition compared with itself has none; setting one parameter gives exactly that path with its two values.
- **Tests:** crates/simple_effects/tests/it/diff.rs

### SFX-308 The presets' reference numbers

- **Oracle:** derived
- **Rule:** `kit golden` replies with every effect's reference numbers
  (`kit::golden_entry`): its own run (`RunConfig::of`): the effect's name, steps, the time it
  finished (two decimals) or `null`, its peak live particles, and per emitter its name, peak
  and mean live particles (two decimals); no fingerprint (float bits may differ between
  platforms). `just golden` writes the presets' entries to
  `crates/simple_effects_editor/tests/golden/preset_stats.json`. A test holds the shipped
  presets to that file: an entry per preset in file order, each matching
  (`kit::golden_matches`): the same effect, steps and emitters by name and order, each peak
  and mean within 10 % or 2 particles, both finished within 0.2 s of each other or neither. A
  preset whose run changed more than that fails until `just golden` is run again.
- **Tests:** crates/simple_effects_editor/tests/it/kit.rs

## Contact sheets, sweeps and variations (AG4)

### SFX-309 Contact sheets

- **Oracle:** derived (the layout, the framing, the moments), screenshot (the picture)
- **Rule:** `kit render TARGET… --sheet OUT.png`, and `kit sweep` / `kit explore` with
  `--sheet`, play their rows offscreen (`sheet::render`) and write one PNG: a row per effect,
  value or variation, a column per moment and angle (moment by moment, each moment's angles in
  the order given), tiles of `--tile` pixels (256; 32..=1024) with `GAP` (2) black pixels
  between and around them, the background `BACKGROUND`. The moments are `--times` (1..=16,
  seconds, none negative, increasing: the run goes forward once) or `--frames N` (1..=16,
  default 4) in the middle of N equal slices of the run (`seconds · (k + ½) / N`), rounded to
  the step and at least one step; the run is `RunConfig::of` the (first) effect, until it finishes when it is a one-shot, with the RUN
  options (`--seconds`, `--intensity`, `--seed`, `--move`). The angles are `--angles`
  (`front` from +Z, `side` from +X, `top` from +Y with −Z up, `three` from (1, 0.6, 1); default
  `front`). Every row is drawn with the same cameras: each looks at the centre of the box most
  particles are in (per axis the middle 90 % of every row's live particles at the moments,
  `stats::spread`, in the world (a local emitter's particles through the instance's place),
  joined with the whole box of every shaded mesh emitter's particles drawn then, their meshes'
  reach included (SFX-194; amended with EP23: one large surface's centre is not where it is
  seen), and with the effect's place at the start and the last moment) from its
  side, at the distance where a sphere of half the box's diagonal (at least 0.5) fills the
  field of view (40°) with a tenth to spare. Every row has the same seed, inputs, controls at
  their exact defaults and motion. More than `MAX_TILES` (128) tiles is refused; `--frames`,
  `--times`, `--angles` or `--tile` without `--sheet` is refused, and `render` without it.
  The reply adds `sheet`: its path, size, tile, the rows' labels, the columns (`t`, `angle`),
  the cameras, the background as drawn and every tile's pixel numbers (SFX-310).
- **Tests:** crates/simple_effects_editor/tests/it/sheet.rs, crates/simple_effects/tests/it/stats.rs

### SFX-310 Pixel numbers

- **Oracle:** derived
- **Rule:** A tile's numbers (`sheet::pixel_stats`) are measured against the background as the
  renderer drew it (a tile captured before any effect): the pixels whose channel differs from
  it by more than 8 are the effect's; `coverage` is their share of the tile, `mean` and `peak`
  their mean and highest brightness (Rec. 709 weights over the sRGB bytes, 0..1), `clipped` the
  share of them with a channel at 255, `centroid` their centre and `extent` their box
  (`[left, top, right, bottom]`), both 0..1 from the tile's top left; without any, 0 and
  `null`. Numbers are rounded to three decimals.
- **Tests:** crates/simple_effects_editor/tests/it/sheet.rs

### SFX-311 Sweeps and variations

- **Oracle:** property
- **Rule:** `explore::sweep(def, path, from, to, n)` sets `path` to `n` values evenly from
  `from` to `to` (both ends; one value: `from`), each validated; an unknown path or a refused
  value refuses the sweep. `explore::mutate(def, seed, amount, share)` draws, for every
  `mutable` parameter (a non-structural number with a range: its typical one, else its kind's;
  not a key's or burst's time, not the effect's own values, not a control's, not the simple
  panel's) in `param::params` order, two numbers from `Rng::new(seed, 0x5eed)`; it is moved, with probability `share`, by up to `amount` of its range's width
  either way, kept inside its range (or where it was if it was outside); a change that does
  not validate is undone. The same definition, seed, amount and share give the same
  variation. `kit sweep TARGET PATH FROM..TO [--steps N]` (1..=16, default 5) replies with a
  row per value (its label `PATH=VALUE`, value and run numbers: peak live, when it finished,
  fingerprint, peak live by emitter); an unknown PATH is refused with the nearest paths.
  `kit explore TARGET [--n N] [--amount A] [--share S] [--from SEED]` (N 1..=16, default 6; A
  0.2; S 0.3; SEED 1) replies with the effect as it is and N variations (seeds SEED…SEED+N−1,
  each named `NAME_SEED`, seeds wrapping past the largest), each with its changes against the
  effect (`diff`) and its numbers. `--out DIR` writes every row (the effect as it is too) as
  `DIR/NAME.effect.ron`, all or none: nothing when any name is there already or twice.
- **Tests:** crates/simple_effects/tests/it/explore.rs, crates/simple_effects_editor/tests/it/sheet.rs

## Recipes, palettes, archetypes and intent verbs (AG5)

### SFX-312 Colour ramps and curve shapes

- **Oracle:** derived
- **Rule:** `ramp::PALETTES` (fire_cooling, spark, ice, poison, arcane, holy, plasma, smoke) are
  colour ramps and `ramp::PROFILES` (pop, swell, fade_out, fade_in_out, flicker, pulse) curve
  shapes over a particle's life: names unique, keys from life 0 to 1 in increasing order, a
  ramp's keys linear RGBA (alpha 0..1), a shape's values 0..1. `Palette::prop(b)` is a colour
  curve over `particle_age_norm` with the RGB times `b`, alpha kept; `Profile::prop(s)` a curve
  over it with the values times `s`. `ctl curve PATH preset NAME [--scale X]` is `curve PATH
  set` with those keys (no interpolation named); an unknown NAME is refused with every name;
  `--scale` with any other curve operation is refused. `kit palettes` lists both with their
  keys.
- **Tests:** crates/simple_effects/tests/it/recipes.rs, crates/simple_effects_editor/tests/it/kit.rs

### SFX-313 Intent verbs

- **Oracle:** derived
- **Rule:** `intent::rescale(def, f)` (f > 0) multiplies every non-zero number parameter by
  `f` to the power its unit has (`intent::length_power`: `units`, `units/s`, `units/s²`, the
  preview's height 1; `particles/unit` and `1/unit` −1; a light's `lm` 2; not a noise's scroll
  (`noise units/s`, in the noise's own units) nor a mesh's `per unit`), and
  `intent::retime(def, f)` by the power `intent::time_power` gives (seconds 1; any unit per
  second −1; per second squared −2); a note in brackets is not part of a unit. What a unit
  alone does not say is resolved: an animated value (`as its number`) has its number's unit; a
  radial field's strength is `1/s` with an approach above 0 and `units/s²` without; a curve's
  slope (`A per B`) has A's power less B's; the size of an emitter whose size is in pixels
  (`screen_size`) is not scaled. Keys over a life fraction stay; keys over seconds (or over a
  distance) move, the later of an ordered pair first when growing, so no key is held by its
  neighbour's old place. A slider control's `min`, `max`, `default`, value and spread are
  scaled by its own unit's power `c`, and each target's mapping so that the target at any
  place of the slider is the old one at the same place times `f` to the target's power `k`:
  a `Set` target's `scale` times `f^(k−c)` and `offset` times `f^k`, a `Multiply` or `Divide`
  target's `scale` over `f^c` (so applying a control after the change is the change applied
  after the control). Either refuses a factor that is not above 0. `intent::make_loop` removes the duration and makes
  every burst that fires once repeat every period (the old duration, else the longest life plus
  the latest burst; at least 0.1 s). `intent::make_one_shot(def, d)` (d > 0) sets the
  duration. `kit rescale TARGET F`, `kit retime TARGET F`, `kit loop TARGET` and `kit one_shot
  TARGET SECONDS` reply with the result's RON and its changes against the target (`diff`);
  `--out FILE` writes the RON there, never over a file that is there; `--ron` prints the RON
  alone.
- **Tests:** crates/simple_effects/tests/it/recipes.rs, crates/simple_effects_editor/tests/it/kit.rs

### SFX-314 Recipes

- **Oracle:** derived
- **Rule:** A recipe is one emitter kept as data: `*.recipe.ron` (an `EmitterDef`) in the
  adapter's `assets/recipes` (`effects::RECIPES_DIR`), each cut from a preset's emitter (its
  description says which). `recipe::instantiate(recipe, name, knobs)` is the emitter renamed,
  without a trigger, spawned effects or events, with each knob set (a name that is not an
  emitter's name, ASCII letters, digits, `_` and `-`, not reserved, is refused): `size`, `density`,
  `lifetime`, `length` and `brightness` multiply its `quick`, `hue` adds to it, `color` sets
  `quick.color` at strength 1, `at` sets the offset; an unknown knob or a value of the wrong
  kind is refused. `kit recipes` lists the recipes and the knobs; `kit recipe NAME [--as X]
  [--KNOB V]… [--ron]` replies with the emitter's RON (`--ron`: the RON alone, for `ctl apply
  - --emitter X`); an unknown recipe or knob is refused with the nearest names. `kit` reads the
  recipes from `--recipes-dir`, else the `recipes` beside the effects directory, else the
  shipped directory, else the recipes built into the binary (`effects::RECIPES`, the shipped
  files' texts, held to the directory by a test). Every shipped recipe reads, and alone in an effect validates and draws
  (moving, for one that emits by distance).
- **Tests:** crates/simple_effects/tests/it/recipes.rs, crates/simple_effects_editor/tests/it/kit.rs

### SFX-315 Archetypes

- **Oracle:** derived
- **Rule:** `recipe::ARCHETYPES` (impact, loop, trail, aura, projectile, beam, area) each name
  their recipes, the emitters' names and offsets, whether they loop and whether they need to
  move. `recipe::build(arch, name, recipe, scale, duration, color)` makes an effect of those
  emitters (`instantiate`), a one-shot of `duration` (default 1.5 s) or, looping, that made a
  loop (`make_loop`), `rescale`d by `scale`, with a description and provenance, three
  controls: `color` (sets `effect.quick.color`), `size` and `amount` (0.25..4, multiply
  `effect.quick.size` and `effect.quick.density`), and with `color` given that colour at
  strength 1; a missing recipe, a name that is not a file's name (ASCII letters, digits, `_`
  and `-`) and a duration not above 0 are refused. `recipe::paint(def, ramp)` colours every emitter
  that is not alpha blended with the ramp at its own peak brightness (at least 1). `kit new
  NAME --archetype A [--scale S] [--duration D] [--color R,G,B] [--palette P] [--out FILE]`
  replies with the RON (an unknown archetype or ramp refused with the nearest names). Every
  archetype built from the shipped recipes validates and has no lint warning.
- **Tests:** crates/simple_effects/tests/it/recipes.rs, crates/simple_effects_editor/tests/it/kit.rs

## Scripts and snapshots (AG6)

### SFX-316 `ctl run`: a script as one undo step

- **Oracle:** derived
- **Rule:** `ctl run FILE|-` reads command lines, one a line: empty lines and lines starting
  with `#` are skipped, a leading `sfx` or `ctl` is left out, words split at white space with
  `'…'` and `"…"` kept together (`cli::words`); each line becomes its request (`cli::request`);
  a line that does not parse, a `run` or `snapshot` line, or an `apply -` line (standard input
  is the script's, or taken) refuses the script with its line number, and nothing is sent. The
  server plans the requests in order, each against the state the ones before it leave (on a
  copy): every one must be an edit, all its actions edits of the shown effect
  (`EditorAction::is_edit`: its definition, or which of its parts is selected; not a change of
  effect, file, undo, view or playback); the first refused one, or one that is not an edit,
  refuses the run as `request N: …` and nothing changes. The run's actions go as one
  `EditorAction::Group`, which holds the same rules itself: a group with an action that is not
  an edit is refused, and the first refused action refuses the group with the state as it was
  before it (all or none). Applied, a group that changed the definition is one undo step back to
  the state before it (closed: the next edit is its own step), redo dropped; a group that ends
  where it started (nothing changed, or changed and changed back) leaves the undo and redo steps
  as they were.
- **Tests:** crates/simple_effects_editor/tests/it/scripts.rs

### SFX-317 Snapshots

- **Oracle:** derived
- **Rule:** `ctl snapshot save NAME` writes the shown effect's RON (`get --ron`) to
  `DIR/NAME.effect.ron` (over an older snapshot of that name); `restore NAME` applies it
  (`apply`: all or none, undoable); `compare NAME` replies with the changes from the snapshot
  to the effect now (`diff`, SFX-307) and, with `--sheet OUT.png` and `kit render`'s sheet
  options, a contact sheet of the two (rows `NAME (snapshot)` and `now`, the snapshot's run,
  SFX-309); `list` the names kept, sorted. DIR is `--dir`, else `SFX_SNAPSHOTS` when it is
  not empty, else `target/simple_effects_editor/snapshots`. A name is letters, digits, `_` and
  `-` only; any other is refused. `ctl` runs these itself against the editor.
- **Tests:** crates/simple_effects_editor/tests/it/scripts.rs

## The shade stack (SH1)

The first unit of `docs/shader-effects.md`: a surface shader described as data, so an emitter can
draw artist-style patterns (panned noises, polar swirls, erosion with a glowing edge, gradient
maps) on its quads instead of a round glow. Hit points (rings rippling from targets over a
surface) and the fresnel mask need a surface position and a normal, so they come with the
surface primitives (SH2: the fresnel mask, SFX-326).

### SFX-342 The shade stack is data

(Numbered SFX-318 until the stack met `develop`, whose ED2 had taken that number; it keeps its
place among SFX-319..SFX-326.)

- **Source:** idea: the "bread and butter" techniques of realtimevfx.com and the master shaders
  driven by per-particle data (Alisavakis; Niagara's dynamic parameters); built anew.
- **Oracle:** derived
- **Rule:** `Appearance::shade: Option<shade::Shade>` (`None`, the default, left out of files;
  old files read the same). With it set the emitter draws with the shade stack instead of its
  look (a mesh emitter keeps its mesh material). A `Shade` holds `coords` (`Uv` default, `Polar`),
  `layers` (1..=`MAX_LAYERS` = 4; default one `Noise` layer at scale 3), `seeded` (default on),
  `erosion: Option<Erosion>`, `mask` (default `radial` 1), `steps` (0 off, else 2..=16) and
  `ramp: Prop<Vec4>` (default white); each field at its default is left out of a file. Every
  number is a parameter at `<emitter>.shade…` in the group `appearance`, with its `doc` entry:
  `shade` (on/off, from the defaults; structural), `coords`, `seeded`, `steps`, `layers` (a new
  layer copies the last), `layers[i].{source, op, scale.x, scale.y, rotate, twist, pan.x, pan.y,
  flow, low, high}`, `erosion` (on/off, from its defaults) and `erosion.{from, to, ease,
  softness, edge, edge_color.r…a, solid}`, `mask.{radial, edge, intersect}` and the property
  `ramp` (also in `props_mut`, so the curve editor edits it). One step, a negative softness,
  edge or mask width are refused; a ramp's curves read `particle_age` (its value, and the life
  for a curve of curves), so a ramp's input set to anything else is refused, as is a curve
  copied onto it (`curve copy`) that reads another input; other edits leave a ramp read from a
  file as it is. Its inputs (`ramp.input`, `ramp.outer`, `ramp.inner`) are not listed among the
  parameters (they have no other value to pick; amended by EP24, when the built-in
  `smoke_trail` gained a stack and the editor's every-parameter test found them), though `get`
  reads them and `set` takes `particle_age`. `param::validate` reports a stack with no
  layers or more than 4, one step or more than 16, and a ramp reading another input.
  `codegen` writes the stack (`shade: Some(shade::Shade { … })`) and the written Rust builds
  the same definition.
- **Tests:** crates/simple_effects/tests/it/shade.rs

### SFX-319 Coordinates and the layers' transforms

- **Source:** idea: polar coordinates and twist for whirlpools and portals (80.lv, the
  Hearthstone whirlpool), panned multiplied noises (Julian Love, GDC 2013), UV distortion
  (Catlike Coding, *Texture Distortion*); built anew.
- **Oracle:** derived
- **Rule:** With `d = uv·2 − 1` (the quad's point in `[−1, 1]²`), each layer `l`: `d` turned by
  `twist·|d|` turns about the centre; the coordinates `c` are `d·½ + ½` (uv) or `(atan2(d.y,
  d.x)/2π + ½, |d|)` (polar: ½ toward +x, ¾ toward +y); then `c` turned by `rotate` turns about
  its origin (uv) or moved by `(rotate, 0)` (polar: the turn adds to the angle, so the seam
  stays whole), moved by `pan · age` (age in seconds), multiplied by `scale` (a polar layer's x
  scale rounded to a whole number, at least 1, which is also the period its patterns repeat
  along x so they meet themselves all the way round; likewise, on a surface whose `u` goes
  once around and meets itself, `surface::wraps`: a ring, tube, dome, globe or torus of a whole
  sweep (SFX-324), the x scale of a uv pattern layer (`noise`, `cells`, `ridged`, `stripes`,
  `hexagons`) neither turned nor twisted, so it joins across that `u` seam; a turned or
  twisted layer, a gradient and `solid` keep their scale there, and a torus's `v`, which also
  goes around, is not made to join; `shade::pack_on(…, wraps)`, which the adapter calls with
  the emitter's mesh); with `seeded` a pattern layer (`noise`,
  `cells`, `ridged`, `stripes`, `hexagons`: not the gradients nor `solid`, which the move would
  clamp to 1) moved by `(hash01(seed ^
  0x165667b1 ^ k), hash01(seed ^ 0xd3a2646c ^ k)) · 64`, `k = l · 0x9e3779b9` (wrapping); with
  `flow` moved by `2·flow·(fbm(c + (3.1, 7.7)) − ½, fbm(c + (11.3, 1.9)) − ½)` (the same period).
  Same seed, same pattern; another seed, another; unseeded, every particle the same.
- **Tests:** crates/simple_effects/tests/it/shade.rs, crates/bevy_simple_effects/tests/it/surface.rs

### SFX-320 Sources, levels and ops

- **Source:** idea: value and gradient noise, fBm and ridged multifractals (Perlin; Musgrave,
  *Texturing and Modeling*), cellular noise (Worley 1996), a hexagon grid as the nearer of two
  offset rectangular grids (a common shader tutorial technique); built anew.
- **Oracle:** derived, property
- **Rule:** `shade::value_noise(x, y, period)` is `look::value_noise` whose lattice x index is
  wrapped to `0..period` (`rem_euclid`) when the period is above 0 (the same numbers without
  one); `fbm` sums three octaves as `look::fbm` does (octave o at frequency 2^o,
  shifted by o·(17.3, 9.1), its lattice period 2^o·period). `gradient_noise(x, y, period)` is
  gradient noise in about `−1..1`: each corner's gradient at the angle `2π·hash01(hash_u32(cx ^
  hash_u32(cy)))`, the dot products blended by the same quintic, times √2; `ridged` sums its
  octaves as `fbm` does, each folded to `clamp(1 − |n|, 0, 1)⁸`, over 1.75 (thin bright ridges). The sources, each in `0..1`: `noise` = `equalize(fbm)`,
  where `equalize` maps through `FBM_QUANTILES` (fbm's values at its quantiles 0, 1/32 … 1, measured)
  piecewise linearly, so the noise spreads evenly over `0..1`; `cells` the distance to the
  nearest of one point per unit cell (`hash_u32(wrapped cx ^ hash_u32(cy))` = k, the point at the
  cell + `(hash01(k), hash01(k ^ 0x68e31da4))`, the 3 × 3 cells around), at most 1; `ridged`;
  `stripes` `½ − ½cos(2πx)`; `hexagons` `clamp(1 − 2·max(|g.x|, ½|g.x| + 0.866|g.y|), 0, 1)` for
  `g` the offset from the nearest centre of a grid of unit spacing (1 at the centres, 0 on the
  edges); `gradient` x and `gradient_y` y clamped to `0..1`; `solid` 1. Levels map `low` → 0 and
  `high` → 1, clamped (`high` below `low` inverts; equal, 1 at or above `low`, else 0). Each
  layer after the first joins the value before it by its op: multiply, add, max, min,
  subtract, screen `1 − (1 − a)(1 − b)`, clamped to `0..1` (the first layer's op is unused).
- **Tests:** crates/simple_effects/tests/it/shade.rs

### SFX-321 Erosion

- **Source:** idea: erosion with smoothstepped thresholds and a glowing edge on equalised noise
  (realtimevfx.com, erosion workflows; Unity dissolve articles); built anew.
- **Oracle:** derived, property
- **Rule:** The threshold `th` is the emitter's custom channel `erode` (its x) when it has one,
  else `from + (to − from)·ease(age_norm)` (linear `t`, ease_in `t²`, ease_out `1 − (1 − t)²`,
  smooth `t²(3 − 2t)`). With `s = max(softness, 0.001)` and `t = th·(1 + s) − s`: `keep =
  smoothstep(t, t + s, v)` and, with `edge` above 0, `band = keep · (1 − smoothstep(t + s, t + s
  + edge, v)) · clamp(t/s + 1, 0, 1)` (else 0). A threshold of 0 keeps everything with no band;
  1 keeps nothing. On a `noise` layer the share eroded is the threshold within 0.04 (the
  noise is equalised). Without erosion `keep` is 1 and `band` 0.
- **Tests:** crates/simple_effects/tests/it/shade.rs

### SFX-322 Masks, steps, the ramp and the colour drawn

- **Source:** idea: gradient maps and the ramp's row by the lifetime (Simon Trümpler,
  *Fallout 4: the mushroom case*), posterized stylised fire, intersection glows of shields;
  built anew.
- **Oracle:** derived
- **Rule:** From the stack's value `v`: `value = keep` (erosion `solid`) or `v · keep`; times the
  masks (`radial` > 0: `1 − smoothstep(1 − radial, 1, |d|)`; `edge` > 0: `1 − smoothstep(1 −
  edge, 1, |d.x|)`); with `intersect` > 0 and a finite gap (how far the scene lies behind the
  fragment, from the depth prepass) raised to at least `1 − clamp(gap/intersect, 0, 1)`; with
  steps `n`, `min(floor(value·n), n − 1)/(n − 1)`. The ramp is baked to 16 samples over the value
  (0..1) and, for a curve of curves, 4 rows over the life (its outer keys at 0, ⅓, ⅔, 1),
  sampled bilinearly (a constant: every sample; a curve: one row). The fragment is `A = colour.a ·
  ramp.a · value`, `P = colour.rgb · ramp.rgb · A`, plus the band `b = band · masks · edge.a ·
  colour.a`: `P += edge.rgb · b`, `A += b·(1 − A)` (`shade::evaluate_packed` returns `[P, A]`).
- **Tests:** crates/simple_effects/tests/it/shade.rs

### SFX-323 The shade material draws what the core computes

- **Oracle:** derived, screenshot
- **Rule:** `shade::pack(shade, erode_channel)` lays a stack out as 82 `vec4`s (head: (coords,
  layers, seeded, steps), (erosion on, from, to, ease), (softness, edge, the erode channel or
  −1, the ramp's rows), the edge colour, (radial, edge, intersect, solid), (fresnel, fresnel
  floor, 0, 0) (SFX-326); 3 per layer: (source,
  op, low, high), (scale x, scale y, rotate, twist), (pan x, pan y, flow, period); then 4 rows
  × 16 ramp samples; unused slots 0). The adapter draws an emitter with a stack (not a mesh)
  with `ShadeMaterial`, a material extension of the particle base whose uniform is that layout
  and whose shader (`looks/shade.wesl`) repeats `shade::evaluate_packed` function for function
  (its `FBM_QUANTILES` and layout constants equal the core's), reads the particle's age, seed,
  age through its life, colour and `erode` channel, the depth gap (`particle_gap`, none without
  a depth prepass), and draws `particle_output(P/A, A)` lit (SFX-130), soft-faded (SFX-124) and
  discarded when it adds nothing (SFX-153). A stack switched on or off rebuilds the draws; a
  changed stack, or custom channels renamed, added or removed (the `erode` channel is found by
  its name), remakes the material; a channel's value alone does not. Rendered, a still particle's pixels match the core's
  prediction at their uv.
- **Tests:** crates/simple_effects/tests/it/shade.rs, crates/bevy_simple_effects/tests/it/shade.rs

## Surface primitives (SH2)

The second unit of `docs/shader-effects.md`: meshes made for shaders (discs, rings and arcs,
tubes and cones, domes, globes, tori), a mesh orientation that faces the camera, and mesh
particles drawn by the shade stack with a fresnel rim. Hit points stay open (they need data
per instance in the material).

### SFX-324 Surface shapes

- **Source:** idea: the shield, portal, slash and pillar meshes of game VFX (realtimevfx.com
  breakdowns), polar UVs for swirls; built anew.
- **Oracle:** derived, property
- **Rule:** `MeshShape` gains `Disc`, `Ring`, `Tube`, `Dome`, `Globe` and `Torus`, after
  `Asset` (so the older shapes keep their indices in `MESH_SHAPES`), and `ParticleMesh` the
  field `surface: Surface { segments: u32, rings: u32, inner: f32, sweep: f32, taper: f32 }`
  (defaults 48, 16, 0.6, 1, 0; left out of files at the defaults; old files read the same).
  `surface::build(shape, &surface) -> Option<SurfaceMesh>` (pure; the numbers clamped into
  `3..=256`, `1..=64`, `0..=0.95`, `0.01..=1`, `−1..=1`; `None` for the other shapes) makes a
  grid of `segments + 1` columns `u = i/segments` at the angle `θ = 2π·sweep·(u − ½)` around
  `+Y` (direction `(cos θ, 0, sin θ)`) and `rings + 1` rows `v = j/rings`: `Disc` at radius
  `½v`, normal `+Y`, UV `(½ + x, ½ + z)` (so the stack's polar coordinates are the point's angle
  and radius); `Ring` at radius `½(inner + (1 − inner)v)`, normal `+Y`, UV `(u, v)`; `Tube` at
  `y = v − ½`, radius `½(1 − taper·v)`, normal `normalize(dir + ½taper·Y)`, UV `(u, v)`;
  `Dome` at the elevation `½πv` on a sphere of radius ½ (its rim at the origin), `Globe` at
  the latitude `π(v − ½)`, both with the outward normal and UV `(u, v)`; `Torus` with the
  ring radius `¼(1 + inner)`, the tube radius `¼(1 − inner)` and the tube angle `2πv`, its
  outward normal, UV `(u, v)`. A row that closes to a point (the disc's centre, a ring's or a
  torus's centre at `inner` 0, the globe's poles, the dome's top, a taper of 1's tip) is that
  point exactly. Each grid cell is two
  triangles, each wound counter-clockwise seen from the side its vertices' normals point to;
  one with two corners at the same point is left out, every other kept however small. A surface's
  vertices lie within `surface::extent` (½; for the tube `√(r² + ¼)`, `r` its wider end), which
  the emitter's bounds use (SFX-194). Parameters `<e>.mesh.surface.{segments, rings, inner,
  sweep, taper}` exist while the shape is a surface, with `doc`: a fraction outside its range
  is refused, a whole number held in its range (as every whole-number parameter);
  `param::validate` reports a surface's numbers out of range (not a non-surface shape's, which
  nothing reads). The Rust export writes `surface: Surface { … }`.
  The adapter makes a surface's mesh from `build` (positions, normals, `UV_0`, indices; one
  per shape and numbers while a draw uses it: one no draw uses any more is dropped with its
  copies), and a change of the numbers builds the emitter's draws anew.
- **Tests:** crates/simple_effects/tests/it/surface.rs, crates/simple_effects/tests/it/mesh_particles.rs, crates/bevy_simple_effects/tests/it/surface.rs

### SFX-325 Meshes that face the camera

- **Oracle:** derived
- **Rule:** `MeshOrient::Camera` (`camera` in `MESH_ORIENTS`, after the others) turns a mesh
  particle's `+Y` toward the camera: `mesh_rotation_seen(orient, rotation, velocity, seed,
  to_eye)` is `Quat::from_rotation_arc(+Y, unit_or_up(to_eye)) · turn(+Y, rotation)` for it (the
  others as `mesh_rotation`, which is `mesh_rotation_seen` with `to_eye = +Y`), and
  `mesh_vertex_seen(mesh, row, local, normal, eye)` places a vertex as `mesh_vertex` with
  `to_eye = eye − position`. The mesh particles' vertex shader turns a camera mesh toward the
  view's world position.
- **Tests:** crates/simple_effects/tests/it/surface.rs, crates/bevy_simple_effects/tests/it/surface.rs

### SFX-326 Shaded mesh particles and the fresnel rim

- **Source:** idea: fresnel rims of shields and holograms (common shader practice); built anew.
- **Oracle:** derived, screenshot
- **Rule:** `Mask` gains `fresnel` (a power, 0 off, typical `0..8`, refused below 0 or above
  `MAX_FRESNEL` 64) and `fresnel_floor` (`0..1`), left out of files at 0, each reported by
  `param::validate` outside its range; `ShadeInput::facing` is `|n·v|`
  (1 by default, as on a quad): with `fresnel` above 0 the masks are multiplied by `floor +
  (1 − floor)·(1 − clamp(facing, 0, 1))^fresnel`; packed at slot 5 as `(fresnel, floor, 0, 0)`.
  Parameters `<e>.shade.mask.{fresnel, fresnel_floor}` with `doc`. A mesh emitter with a
  shade stack draws with `ShadeMeshMaterial` (bindings 0 the stack's uniform, 90 and 91 the
  particle base's, 92 the mesh's numbers): the mesh particles' vertex stage (which passes the
  mesh's UV, the particle's age, age through its life and index, every copied mesh carrying
  `UV_0`, zeros for a mesh without) and the fragment `shade_mesh.wesl`: `shade_evaluate` at the
  mesh's UV with the facing of the interpolated normal toward the camera, the depth gap and the
  `erode` channel, `particle_output(P/A, A)`, discarded when it adds nothing; unlit, both sides,
  blended as the emitter's blend (`opaque` is not used). Turning the stack on or off on a mesh
  emitter builds its draws anew. Rendered, a camera-facing disc's pixels match the core's
  prediction at the UV their ray meets the disc.
- **Tests:** crates/simple_effects/tests/it/shade.rs, crates/bevy_simple_effects/tests/it/surface.rs

## Two styles of an effect (SH4)

The fourth unit of `docs/shader-effects.md`: an effect can come in two versions, its particles
and a shader-first one, as a family of two files with one contract, so a game swaps them by a
setting and no code. Not called "variant" (SE30 uses that word for an instance's spread).

### SFX-327 Style and family

- **Oracle:** derived
- **Rule:** `EffectDef::style: Style` (`Particles`, the default, or `Shader`; left out of files
  at the default) and `EffectDef::family: String` (empty, the default, left out of files: the
  effect is its own family). `EffectDef::family_name()` is `family`, or `name` when it is
  empty. Parameters: `effect.style` (a choice `particles`, `shader`, with `doc`); the family is
  a text (`ctl text effect.family NAME`). The Rust export writes both when they are not the
  defaults. `simple_effects::family::versions(defs)` groups definitions by family name (in
  name order, each family's versions by style), and `family::problems(defs)` reports a family
  with two versions of one style (path `NAME.style`) and a family naming an effect that is
  not its particles version (path `NAME.family`: a shader version's family is the name of the
  particles version beside it, when there is one, and that effect's own family is itself).
  `diff` compares the family as a text.
- **Tests:** crates/simple_effects/tests/it/family.rs

### SFX-328 The family contract

- **Oracle:** derived
- **Rule:** `family::contract(a, b) -> Vec<String>` (pure) lists how two versions of a family
  break the contract: different controls (names, in order; kinds; a slider's `min`, `max`,
  `default` and `whole`; a colour's `default`), one looping (`duration: None`) and the other
  not, or durations further apart than `max(0.25 s, 10 %)` of the longer. Empty: a game can
  play either under the same controls. Every family of the shipped presets keeps it.
- **Tests:** crates/simple_effects/tests/it/family.rs, crates/bevy_simple_effects/tests/it/family.rs

### SFX-329 Playing a style

- **Oracle:** derived
- **Rule:** The resource `EffectStyle(Style)` (default `Particles`) is the app's preferred
  style. `EffectRegistry::resolve(name, style)`: a registered effect whose family is not its
  own name (a shader version asked for by its own name, as the editor shows it) is itself;
  otherwise `name` is a family's name, and it is that family's registered version in `style`,
  else `name` itself when registered (the other style, or a lone effect), else the family's
  version in the other style, else none. A `ParticleEffect::named(name)` plays
  `resolve(name, style)` with its own `style` when it has one (`ParticleEffect::with_style`),
  else the style of the version it first played (the component `PlayedStyle`, which its first
  build inserts), else `EffectStyle`; so neither a change of `EffectStyle` nor a version
  registered later swaps a running effect (remove `PlayedStyle` to pick again). Effects it
  spawns (SFX-191) ask for their families' versions in its style, and only those whose
  version finishes are spawned (SFX-192). An effect placed by name before any version is
  registered plays one once it is (as SFX-017). An effect file (`ParticleEffect::from_asset`)
  plays its file, whatever the style.
- **Tests:** crates/bevy_simple_effects/tests/it/family.rs,
  crates/bevy_simple_effects/tests/it/pool.rs (the spawned effects' style)

### SFX-330 Styles in the editor and over `ctl`

- **Oracle:** derived
- **Rule:** `ctl style particles|shader` shows the shown effect's family's version in that
  style (a `SelectEffect`), refused with the styles the family has when it has none in that
  style; `ctl effects` lists each effect's `style` and `family`. `kit effects` names an
  effect's style when it is a shader version.
- **Tests:** crates/simple_effects_editor/tests/it/authoring_ctl.rs, crates/simple_effects_editor/tests/it/kit.rs

## The shader versions (EP22)

EP22 (2026-12-10) adds eleven presets as files: a shader version (SH4) of each particles preset
that is a surface in disguise, drawn with the shade stack (SH1) on surface meshes (SH2) or on
the bands it already had, where the particles version draws hundreds or thousands of points
and streaks. The particles versions stay as they are. `sandstorm_dust_devil` and `explosion`,
also in the proposal's first wave, waited for vertex displacement and came with SH3. Building them showed
three defects of SH1 and SH2, fixed with them: a stack's `mask.radial` of 0 was left out of a
saved file and read back as 1 (SFX-342), noise, cells and ridged layers broke at a wrapping
surface's seam (SFX-319), and a ribbon draws a stack along its band only with `ribbon_uv`
`Stretch` or `Tile` (SFX-185, recorded here: a stack across a `Profile` band sees one `v`).

### SFX-331 The shader versions

- **Source:** idea: the same effect as particles or as shaded surfaces (the proposal
  docs/shader-effects.md, EP22); built anew from each particles version's own emitters.
- **Oracle:** derived, property, screenshot
- **Rule:** `shield_bubble_shader`, `portal_shader`, `vortex_shader`,
  `void_singularity_shader`, `emp_dome_shader`, `area_telegraph_shader`,
  `heal_levelup_shader`, `warp_tunnel_shader`, `tractor_beam_shader`, `aurora_shader`,
  `cloak_shimmer_shader` and, with SH3 (SFX-332), `explosion_shader` (its fireball a displaced
  globe) and `sandstorm_dust_devil_shader` (its column a displaced funnel) and, with EP23b
  (SFX-335), `sword_slash_shader`, `claw_swipe_shader`, `magic_circle_shader`,
  `energy_orb_shader`, `tornado_shader` and `fire_pillar_shader` ship as files in the form `io::to_ron` writes, each `NAME_shader` of
  style `Shader` and family `NAME`, a shipped particles preset. Each has its description,
  which begins `The shader version of NAME (style Shader, family NAME)` and lists its controls
  in their order (`Controls (the particles version's): a, b, ….`, none for `portal`), its
  provenance (original, no data) and a description on every emitter; every control's
  description names every target's path. **Either can stand in:** `family::contract` finds no
  difference between each and its particles version (the same controls in the same order,
  kinds, ranges and defaults; both loop or both end, at about the same time), and
  `family::problems` none among all the shipped presets; it has its particles version's preview
  height. With every control at its default the running definition is the file's own, its
  effect-level numbers too (`quick::bake` takes only the controls away); every `Set` target of
  a slider holds in the file what the slider sets at its default; every slider changes the
  running definition at either end that is not its default. `warp_tunnel_shader`'s `radius`
  widens the tube and divides its length scale by the same, so the tunnel keeps its length. **Shaded:** at least one emitter
  of each draws with a stack, every such emitter with a mesh draws one of the surfaces
  (SFX-324), not opaque, and every stack on a ribbon has `ribbon_uv` `Stretch`. **Cheaper or
  equal:** over 6 s at intensity 1 (seed 1) none holds more live particles at any frame than
  the most its particles version holds.
- **Tests:** crates/bevy_simple_effects/tests/it/shader_pack.rs, crates/bevy_simple_effects/tests/it/family.rs

## Vertex displacement (SH3)

SH3 (2026-12-10) moves a mesh particle's vertices along their normals by a scrolling noise
sampled at the vertex's position in the mesh's own frame, not at its UV, so a globe shows no
seam: a boiling fireball from a globe, a wobbling orb, a tornado's waist from a tube. The
surfaces of SH2 have their own subdivision (`segments`, `rings`) for the detail it needs.

### SFX-332 A displaced mesh

- **Source:** idea: vertex displacement by noise, a common technique of real-time effects
  (fireballs and energy orbs from a displaced sphere); built anew on the library's own gradient
  noise (SFX-198).
- **Oracle:** derived, property
- **Rule:** `ParticleMesh::displace: Option<Displace { amount, end, scale, octaves, pan,
  seeded }>` (`None` by default, left out of files; a new one `amount 0.15, end 1, scale 3,
  octaves 2, pan (0, 0.6, 0), seeded`; parameters `<e>.mesh.displace` (a toggle),
  `.displace.amount` (`-1..1`), `.displace.end` (`0..4`), `.displace.scale` (`0.1..20`),
  `.displace.octaves` (`1..=4`, whole), `.displace.pan.x|y|z` (`-10..10`) and
  `.displace.seeded`, with docs; codegen) moves each vertex of a particle's mesh:
  `displace(d, local, normal, age, age_norm, seed) -> (Vec3, Vec3)` (pure) for a point `local`
  of the mesh (after its scale and variation, before its rotation and size), its unit `normal`
  there, the particle's age in seconds, its age share and its seed. With `a = amount · (1 +
  (end − 1) · age_norm)` (the amount at birth, `end` times it at the end of the life) and `q =
  local · scale − pan · age + (seeded ? displace_offset(seed) : 0)` (the pattern moves along
  `pan`, in noise units a second) (`displace_offset`: three
  hashes of the seed in `[0, 64)`, other than the rock's), the octaves `k = 0..octaves` of
  `noise::gradient_noise` (seed `DISPLACE_SEED`) at `2ᵏ·q`, weighted `½ᵏ`, normalised by the
  weights' sum: `F` and its gradient `G` in `local` (`Σ ½ᵏ·2ᵏ·scale·gₖ / Σ ½ᵏ`); `F` clamped
  to `[-1, 1]` (its gradient 0 where it was clamped); the point `local + normal · a · F` and the
  normal `normalize(normal − a · (G − normal·(G·normal)))`. `a = 0` (or not finite) returns the point
  and the normal unchanged. So a vertex moves at most `|amount| · max(1, end)` from its place, and
  vertices at one place with one normal (a seam's two copies, a globe's poles) move alike.
  `mesh_vertex` applies it (the core's placement of a mesh particle is the displaced one), and
  `ParticleMesh::reach` grows by `|amount| · max(1, end)` times the size, so culling holds the
  displaced mesh (SFX-173). A shape with split normals (the cube, the shard, the tetrahedron,
  an asset with hard edges) opens at its edges: the surfaces and the sphere are what it is for.
- **Tests:** crates/simple_effects/tests/it/mesh_particles.rs

### SFX-333 Drawing a displaced mesh

- **Source:** none (a library addition)
- **Oracle:** derived, screenshot
- **Rule:** the mesh particles' vertex stage (`mesh_particle.wesl`, shared by the lit
  `MeshParticleMaterial` and the shaded `ShadeMeshMaterial`) repeats `displace` with the
  displacement's numbers in the mesh's uniform (`MeshParams::displace`, `displace_amount`,
  `displace_end`, `displace_scale`, `displace_octaves`, `displace_pan`, `displace_seeded`): the
  displaced point is what is drawn and lit, its normal what the light and the shade stack's
  fresnel see, and the rock surface (SFX-198) reads the displaced point. A displaced globe is
  drawn where the core's `mesh_vertex` places its vertices, on the CPU and the GPU, within the
  tolerance of SFX-194's test, at an age where the amount (`end`) and the scroll (`pan`)
  have changed it; without `displace` the draw is as before.
- **Tests:** crates/bevy_simple_effects/tests/it/mesh_particles.rs

## Shader-first effects (EP23)

The pack of `docs/shader-effects.md` that a particle swarm does badly. Split in two (STATUS):
EP23a, the six with no particles version of their own (each the one version of its family),
and EP23b, the six that come with one.

### SFX-334 The shader-first effects

- **Source:** ideas: an accretion disc and a photon ring around a black shadow, ripples and
  caustics, cracks opening and cooling, a dissolve with a burning edge, scanline holograms,
  hexagon force fields with an intersection glow (common effects-work practice, talks and
  articles of the craft); built anew.
- **Oracle:** derived, screenshot
- **Rule:** `black_hole`, `water_ripple`, `ground_crack`, `dissolve_out`, `hologram` and
  `force_field_wall` ship as files in the form `io::to_ron` writes, valid, style `Shader` and
  no family (each its own, one version: `family::problems` reports nothing). Each description
  says it is shader-first and names its controls as `Controls: NAME, ….` in their order; each control's description names every path it targets; each emitter has a
  description; the provenance is original and copies no data. Most of what each draws is the
  shade stack: at least one emitter has a mesh and a stack, and the four that loop
  (`black_hole`, `water_ripple`, `hologram`, `force_field_wall`) hold no particle but their
  surfaces (one per emitter, at most 4 live). The one-shots end: `ground_crack` lasts 3 s and
  `dissolve_out` 2 s (their durations), each finished within a second after, when its last
  particle is gone. The files hold their controls' defaults (a bake leaves them as they
  are), and each slider at either end of its range changes the baked effect. The patterns move
  as the texts say (on the core's evaluation of the stack): `water_ripple`'s rings run out from
  the centre, `hologram`'s scanlines and its beam's bands rise, and `hologram`'s `flicker` holds
  it steady at 0 and dips it to `1/(2·flicker)` of full above.
  `black_hole` floats at a preview height of 3.4 (SFX-281); the others stand on the ground.
  `kit render` frames a mesh by its reach (SFX-309), so a sheet of any of them shows the whole
  surface.
- **Tests:** crates/bevy_simple_effects/tests/it/shader_first.rs, crates/simple_effects/tests/it/stats.rs

### SFX-335 The shader-first effects with a particles version

- **Source:** idea: the proposal docs/shader-effects.md (EP23b): a sword's swing and a claw's
  swipe from an arc mesh with an eroded gradient, a magic circle from rings and marks on a disc,
  an orb from a displaced sphere, a tornado from stacked displaced cylinders, a pillar of fire
  from a cylinder of flowing noise eroded upward; each built anew, its particles version too.
- **Oracle:** derived, property, screenshot
- **Rule:** `sword_slash`, `claw_swipe`, `magic_circle`, `energy_orb`, `tornado` and
  `fire_pillar` ship as particles presets (style `Particles`) and each with its shader version
  `NAME_shader`, which keep SFX-331 whole (the form, the texts, either standing in for the
  other, the controls' defaults, the stack on surfaces, no more particles). Their own claims:
  **The swings** (`sword_slash`'s `arc`, `claw_swipe`'s `claw1..3`) are ribbons through
  particles held by an orbit field about the origin: 0.2 s in, each holds at least ten live
  particles, every one in the XY plane (z = 0) within 5 % of its circle's radius (1.1; the
  claws' 0.68, 0.8 and 0.92, side by side about one centre) and moving clockwise as seen from
  +Z; their shader versions' arcs (rings) lie in the same planes about the same centre (each
  ring oriented by its velocity, the emitter turned so that is +Z); `sword_slash`'s `sparks`
  fly from within 0.2 of where the blade's head (the arc's oldest particle) is one step after
  they are thrown (0.08 s), on the circle's right (x > 0). **Size:** `size` at 2 doubles the
  swings' circles (the same claims at twice the radius), the circle's rings of twinkles (their
  mean distance from its axis, 1.8 and 1.1, within 5 %; at size 2 within 10 % of twice) and in
  either `sword_slash` where its sparks fly from. **Colour:** in each shader version a pick of
  its colour control gives every shaded surface its own colour of the picked hue, and every key
  of its ramp holds lightness only (its channels within a factor of 2 of each other), so the
  surface takes the hue. **The circle**'s `spin` at 0 holds what turns: the particles version's
  rings stop (their orbits' speeds are 0) and the shader version's stack has the same value at
  any point at ages 0 and 2, which differ somewhere at its default; at its default the outer
  ring turns counter-clockwise and the inner clockwise as seen from above. **The tornado**'s
  shader version stacks three tubes, each as wide across as deep, standing on the ground (the
  lowest's foot between −0.1 and 0), each part's foot as wide as the top of the part below
  (within 0.01; a tube's top is `1 − taper` times its foot) and overlapping it by 0.3 to 0.5
  units, the top part's top about 10.2 up; its particles version's dust reaches between 8 and
  12 units up; at `amount` 0 the first layer of each part's stack is 0 everywhere at any age
  (more than 0.5 somewhere at the default). **The pillar**'s stack (its layers, without flow)
  is, at every age, on average around its girth less than half as strong a tenth from its top
  as a fifth up from its foot, so its erosion eats it from the top down; the erosion keeps all
  of it for the first half of its life and has eaten its weak parts (0.1) three quarters
  through.
- **Tests:** crates/bevy_simple_effects/tests/it/shader_first.rs, crates/bevy_simple_effects/tests/it/shader_pack.rs

## A raymarched volume (SH5)

A mesh particle with a shade stack can be drawn as a volume instead of a surface: its fragment
marches a bounded number of steps through a ball of scrolling noise density and colours each
step by the stack's ramp. A fireball, a cloud or a nebula with depth from one particle.

### SFX-336 A volume's density

- **Source:** idea: raymarched noise volumes in real-time effects (Inigo Quilez, "dynamic
  clouds", <https://iquilezles.org/articles/dynclouds>, and the emission-absorption model of
  volume rendering); built anew on the library's own gradient noise (SFX-198, SFX-332).
- **Oracle:** derived, property
- **Rule:** `ParticleMesh::volume: Option<Volume { steps, density, scale, octaves, pan,
  coverage, end, edge, lod, seeded }>` (`None` by default, left out of files; a new one `steps
  24, density 6, scale 2, octaves 3, pan (0, 0.4, 0), coverage 0.6, end 1, edge 0.4, lod 0,
  seeded`; every field may be left out of a file; parameters `<e>.mesh.volume` (a toggle),
  `.volume.steps` (`1..=64`, whole), `.volume.density` (`0..50`), `.volume.scale` (`0.1..20`),
  `.volume.octaves` (`1..=4`, whole), `.volume.pan.x|y|z` (`-10..10`), `.volume.coverage`
  (`0..1`), `.volume.end` (`0..4`), `.volume.edge` (`0..1`), `.volume.lod` (`0..1000`) and
  `.volume.seeded`, with docs; codegen). The volume fills the ball of radius `R = size ·
  min(scale ⊙ variation) · hold(mesh) / 2` about the particle's position (`variation` its own
  proportions, SFX-197), unturned (the noise does not turn with the particle).
  `volume::hold(mesh) -> f32` (pure): for a `Globe`, the distance from its centre to the plane
  of its nearest triangle (`surface::build` with the mesh's `surface`; its flat faces lie
  inside its round sphere of ½) less its displacement's reach (`Displace::reach`), over ½; for
  a `Cube` 1; for any other shape 0; clamped to `[0, 1]`. So the ball lies inside the mesh
  of the particle's proportions, which covers it whole, and a volume on another shape draws
  nothing. `volume::density(v, q, age, age_norm, seed) -> f32` (pure) at `q`, a point
  in the ball's own units (`|q| = 1` on its sphere): with `p = q · scale − pan · age + (seeded ?
  volume_offset(seed) : 0)` (`volume_offset`: three hashes of the seed in `[0, 64)`, other than
  the displacement's and the rock's), `F` the octaves `k = 0..octaves` (clamped to `1..=4`) of
  `noise::gradient_noise` (seed `VOLUME_SEED`) at `2ᵏ·p`, weighted `½ᵏ`, normalised by the
  weights' sum and clamped to `[-1, 1]`; `n = ½ + ½F`; the coverage over the life `c =
  clamp(coverage · (1 + (end − 1) · age_norm), 0, 1)`; `d = clamp((n − (1 − c)) / c, 0, 1)`
  (`0` for `c = 0`); times the edge `w = smoothstep(0, edge, 1 − |q|)` (`edge = 0`: `1` inside
  the sphere, `0` outside). So the density is in `[0, 1]`, `0` outside the ball and on its
  sphere for `edge > 0`, `0` everywhere at coverage `0`, and with `end` 0 the volume thins away
  to nothing over the life. A volume is drawn only by a mesh with a shade stack (SFX-338); `kit
  lint` warns of one without (`volume_unshaded`) and of one on a shape that holds no ball
  (`volume_mesh`, `hold` 0).
- **Tests:** crates/simple_effects/tests/it/volume.rs

### SFX-337 Marching a volume

- **Source:** as SFX-336
- **Oracle:** derived, property
- **Rule:** `volume::chord(origin, dir, centre, r) -> Option<(f32, f32)>` (pure): the distances
  `t0 ≤ t1` along the unit `dir` from `origin` where the ray meets the sphere, `None` when it
  misses it or the sphere lies wholly behind (`t1 ≤ 0`). `volume::steps(steps, lod, distance) ->
  u32` (pure): `n = clamp(steps, 1, 64)`; with `lod > 0` and the camera farther than `lod` from
  the particle, `max(min(n, 4), ⌊n · lod / distance + ½⌋)` (halves up, on the CPU and the GPU
  alike); otherwise `n` (fewer steps far away:
  the quality knob). `volume::march(v, packed, input) -> [f32; 4]` (pure; `input` the ray's
  `origin` and unit `dir`, the ball's `centre` and `radius`, the particle's age, age share, seed
  and colour, the camera's `distance`): from `a = max(t0, 0)` to `b = t1` in `n = steps(…)`
  equal steps of `Δ = (b − a)/n`, at `tₖ = a + (k + ½)Δ`, the density `dₖ` at `qₖ = (origin +
  tₖ·dir − centre)/radius` and the ramp's colour `cₖ = ramp(dₖ, age_norm)` (the stack's ramp,
  SFX-322); front to back with the transmittance `T` from 1: `αₖ = (1 − exp(−density · dₖ ·
  Δ/radius)) · cₖ.a`, `rgb += T · αₖ · cₖ.rgb`, `T ← T · (1 − αₖ)`, stopping once `T < 1/512`.
  It returns the premultiplied `P = colour.rgb · rgb · colour.a` and `A = (1 − T) · colour.a`
  (`[0, 0, 0, 0]` for a ray that misses). So a volume of density 0 or a ramp of alpha 0 draws
  nothing, `A ≤ colour.a`, a denser volume covers more along the same ray, and the march does
  not depend on where the ray started before the sphere. `volume::draws(normal, dir) -> bool`
  (pure): a face of the mesh with the outward `normal` draws the volume along `dir` when it is
  turned away from the camera (`normal · dir > 0`): a closed convex mesh (a globe, a cube)
  has one such face on every ray through it, the camera inside it or out, so the volume is
  drawn once a pixel (the meshes wind their triangles counter-clockwise seen from outside,
  SFX-194, SFX-324, so the shader asks the rasterizer: a back face draws it).
- **Tests:** crates/simple_effects/tests/it/volume.rs

### SFX-338 Drawing a volume

- **Source:** none (a library addition)
- **Oracle:** derived, screenshot
- **Rule:** the shaded mesh particles' fragment (`shade_mesh.wesl`, SFX-326) with the volume's
  numbers in the mesh's uniform (`MeshParams::volume`, `volume_steps`, `volume_density`,
  `volume_scale`, `volume_octaves`, `volume_pan`, `volume_coverage`, `volume_end`,
  `volume_edge`, `volume_lod`, `volume_seeded`) repeats `draws` (a back face) and `march` (the
  ray from the camera through the fragment, along the view for an orthographic camera; the
  ball about the particle's position with its size, variation and `hold`, which
  `MeshParams::volume_hold` carries) and draws `particle_output(P / A, A)` (a front face is
  discarded, as is a fragment the march leaves clear); the stack's layers, erosion and masks
  are not used. The march does not stop at opaque scenery inside the ball, and the back face
  is depth-tested: where scenery lies inside the ball, that pixel's gas is hidden whole (keep a
  ball clear of the floor). A still volume globe is drawn as the core's `march` predicts it at
  98% of the pixels whose ray passes within 0.95 of its radius from its centre, within 3/255 a
  channel, seen from outside it and from inside it; without `volume` the draw is as before.
- **Tests:** crates/bevy_simple_effects/tests/it/volume.rs

### SFX-339 The volume presets

- **Source:** idea: fireballs and nebulae from raymarched noise volumes, common in real-time
  effects; built anew (each file's `provenance`).
- **Oracle:** derived, property, screenshot
- **Rule:** `fireball` and `nebula` ship as files in the form `io::to_ron` writes, style
  `Shader`, their own family, linted clean. **The fireball** (a one-shot of 2 s): its `fire`
  is one alpha-blended globe with a volume and a shade stack whose life (1.8 s) ends within the
  duration; its coverage ends at most a quarter of where it starts, and its ramp at the
  density 0.6 is at the end of the life less than a sixth as bright (its brightest channel) as
  at its start, so the ball burns from fire to thin smoke; along the ray through its centre
  it covers more than half at its birth and less than a fifth at the end of its life
  (`volume::march`), and its ball stays clear of the floor (its preview height above its
  largest radius); `size` at 2 doubles the ball, `billow` at 0 holds its pattern (no pan)
  and `sparks` at 0 flings none. **The nebula** (a loop, prewarmed): its `clouds` are five
  additive volume globes whose balls are at least 3 in radius, with fewer steps far away
  (`lod` above 0); `drift` at 0 holds the gas (no pan), `density` at 0 draws nothing along
  any ray through a ball (`volume::march`), and `color` recolours the gas (`quick.color`).
- **Tests:** crates/bevy_simple_effects/tests/it/volume.rs

## A surface follows the level of detail (SH6)

A shader-first effect is mostly surfaces: one particle each that lives for ever. The level of
detail scales how many particles are emitted (SFX-007, SFX-163), which leaves such a surface
drawn at 0 and its effect awake, and drops it at a level below 1 (`floor(1 · 0.5)` is 0). An
emitter can take the level of detail as all or nothing instead.

### SFX-347 An emitter that pauses at a level of detail of 0

- **Source:** none (a library addition: the open item of SH4 and EP23, a shader-first surface
  drawn at a level of detail of 0, its effect never asleep)
- **Oracle:** derived, property
- **Rule:** `EmitterDef::lod_mode: LodMode`: `Scale` (the default, left out of files), whose
  counts are scaled by the factor as SFX-007 and SFX-163 say, or `Pause`, all or nothing:
  `count_factor` is 1 for any factor above 0 (`lod_scale`'s value, else the level of detail),
  and at a factor of exactly 0 an emitter simulated on the CPU (no slots, SFX-146) is paused for
  that update: it emits nothing (its owed fractions follow the arithmetic of a factor of 0), its
  particles are not stepped (they neither move, age nor die: no field, drag or frame moves
  them), they give no death or child events, its batch is empty as packing an empty pool leaves
  it, and no light samples them; particles the caller moves (SFX-219) are not handed to it
  (`bodies` is empty and `move_bodies` sets none, so an adapter's bodies go and are made anew
  where the particles are once it runs) nor moved into a moved frame, and the adapter's draw
  sleeps (SFX-283: a paused draw's count is its batch's, 0; `EffectInstance::paused(e)`). Once
  the factor is above 0 they go on from where they were, as though the paused updates had not
  been (the same particles as a run without them, bit for bit, for an emitter of which nothing
  reads the effect's age or time: no property over it, no field or glow wave that changes with
  it). An emitter on the GPU
  takes the all-or-nothing counts only (its particles are the GPU's). A paused emitter's
  particles are still held: they count as live (`live_of`, the statistics, the editor's counts)
  and a one-shot paused at 0 does not finish (SFX-019) until it runs again. Parameter `<e>.lod_mode` (a choice `scale`, `pause`, with `doc`), RON `lod_mode:
  Pause`, Rust `.lod_mode(LodMode::Pause)`. Every emitter of a shader-first preset (style
  `Shader`) whose particles live for ever pauses: at a level of detail of 0 the effect draws
  nothing once its other particles are gone, and sleeps unless it has lights (SFX-287), and
  started at 0.5 it shows each of its surfaces as at full detail.
- **Tests:** crates/simple_effects/tests/it/lod_pause.rs, crates/simple_effects/tests/it/asleep.rs,
  crates/bevy_simple_effects/tests/it/shader_first.rs, crates/bevy_simple_effects/tests/it/culling.rs

## Shaded puffs (EP24)

The enhance path of docs/shader-effects.md: presets whose puffs were plain round glows draw
them with a shade stack instead, the rest of the preset as it was. A first wave of five, picked
where a stack lifts them most (2026-12-10); the others of STATUS.md's list stay as they are.

### SFX-340 Shaded puffs

- **Source:** idea: smoke and dust sprites as panned noise eroded over the particle's life, a
  greyscale gradient map tinting a coloured particle (realtimevfx.com erosion workflows; Simon
  Trümpler's gradient-map articles); built anew on the library's stack (SFX-320..SFX-323).
- **Oracle:** derived, property, screenshot
- **Rule:** `smoke_trail`'s `smoke`, `dust_puff`'s `puff`, `toxic_cloud`'s `cloud`,
  `steam_vent`'s `puffs` and `death_poof`'s `puff` draw their puffs with a shade stack; nothing
  else in those presets changes but the texts (each emitter's description and the preset's
  provenance gain a sentence), so their particles are as before (`kit golden`'s stats).
  **Colour:** every key of each stack's ramp holds lightness only (its red, green and blue
  equal), so a puff keeps its particle's hue and the colour controls recolour it as before; the
  erosion has no glowing band (`edge` 0). **Born whole:** the erosion's threshold is 0 at the
  particle's birth (a born puff keeps its whole stack), and the emitter has no custom channel
  `erode` (which would set the threshold instead). Over the seeds 0..7 (each particle's
  own patch of the noise; the age in seconds at the emitter's lifetime): **Textured:** a tenth
  into its life, the span of a puff's alpha (`shade::evaluate` with a white colour) over its
  inner circle (the points within half its radius of its centre) is at least 0.3 on average
  and at least 0.1 for every seed: it is not a flat disc, nor an empty one. **Wisps:** of the
  points of the quad where a puff's alpha is above 0.05 a fifth into its life (some for every
  seed), at least a third and at most nine tenths (over all the seeds) are below 0.01 at nine
  tenths of it: it breaks into wisps as it fades, and wisps are left.
- **Tests:** crates/bevy_simple_effects/tests/it/shaded_puffs.rs

### SFX-341 The kit's replies as compact text

- **Source:** the user (2026-12-11): the kit should answer in a format that saves tokens, not
  JSON. The layout follows the idea of TOON (token-oriented object notation, an open format
  for language models: fields as `key: value` lines, arrays with their length, tables with a
  header); the rules below are our own.
- **Oracle:** derived (the written text of hand-built values), property (what is written reads
  back), measured (the shipped replies' sizes).
- **Rule:** `simple_effects_editor kit …` prints its reply (and a refusal, exit code 1 as
  before) as compact text from `kit_text::encode`, the same data as the JSON reply of SFX-302;
  `--json` prints the one JSON line instead; `--ron` prints RON as before. The text:
  - an object is a line per field in key order, `key: value`; a field holding an object is
    `key:` and its fields indented two spaces deeper; an empty object `key: {}`;
  - an array of plain values (strings, numbers, booleans, nulls) and arrays of them is one
    line, `key[N]: a,b,[c d]` (`key[0]:` when empty; an inner array's items separated by
    spaces, as in a table's cell);
  - an array of objects, none empty, whose values are plain, or arrays of plain values, or
    non-empty objects of those one level down (a key an object in every row or in none), every
    key a plain one (below) with no `.`, is a table: `key[N]{c1,c2,…}:`
    with the columns in the order they first appear (a nested object's as `outer.inner`), then
    a row per object one level deeper, its cells separated by commas, an array as
    `[a b c]`, an empty cell for a key the object lacks;
  - any other array is `key[N]:` and an item per line one level deeper, `- value`; an object
    item has its first field after the dash and the others under it; an array item `-[N]…`;
  - a string with line breaks (and no other control character but tabs) that is a field's
    value or a list's item is a block: `key: |` (`- |` as an item; `|-` when it does not end
    in a line break), its lines one level deeper, an empty line left empty; between commas it
    is a JSON string;
  - a string is written as it is unless it could read as something else, then as a JSON
    string: empty, with leading or trailing spaces, with a control character, `"` or `\`,
    `true`, `false`, `null`, anything Rust reads as an `f64`, starting with `[`, `{`, `|` or
    `- `, or `-`; between commas also with a comma; in a cell's array also with a space or
    `]`; as a list's item (or alone) also with `:` or `[`;
  - a key is written as it is when it is ASCII letters, digits, `_`, `.` and `-` and does not
    start with `-`, else as a JSON string;
  - a value that is not an object stands alone: an array as `[N]…`, a block as `|`, an empty
    object as `{}`, a plain value as a list's item would be;
  - an integer as it is; a float that is an `f32` as that `f32`'s shortest digits (the
    replies' numbers are `f32`s: `0.33333334`, not `0.3333333432674408`; `6`, not `6.0`), any
    other with an `f64`'s; with an exponent from 1e16 up and below 1e-5.
  `kit_text::decode` reads what `encode` writes back into the same value, an integer exactly
  and a float by value (an `f32` to the same `f32`; an integral float may come back as an
  integer, `-0` as `0`). Over the replies of `caps`, `caps field`, `caps field.orbit`,
  `explain capacity`, `examples look.wisp`, `find wisp field.radial`, `effects`,
  `lint smoke_trail`, `stats smoke_trail`, `diff smoke_trail dust_puff`, `recipes` and
  `palettes` on the shipped presets and recipes, no reply's text is longer than its JSON, and
  all of them together are at most three quarters of the JSON's bytes (about 72 %: most of the
  rest is prose, descriptions and RON, which no layout shortens; the structured replies such
  as `stats`, `lint`, `caps KIND` and `diff` are 59 to 74 %). SFX-302 is amended: the kit answers in this text, one JSON line with `--json`.
- **Tests:** crates/simple_effects_editor/tests/it/kit_text.rs

## Tests that duplicate other tests (TO1)

The workspace has about 1,500 tests; a unit adds dozens. Two tests that check the same
function under the same rules cost time on every run and say one thing twice, and a test of a
helper that a test of its caller already covers adds nothing either. `cargo xtask
test-overlap` finds both from the real call graph, ported from the tool of the same name in
christ0pher/flx (the user, 2026-12-11: "a check that we dont build multiple tests or touch
the same tested thing tested multiple times", locally and in CI). The tool sees what a test
reaches, not what it asserts: of its first findings (333 strong candidates, 147 merge groups
of 554 tests), the ones read were nearly all tests that check other things through the same
functions (the packs' tests check different presets through the same loader). The user
chose a ratchet (2026-12-11): the findings of that day are listed as a baseline, and only a
new one fails.

### SFX-343 Which test covers which, from the call graph

- **Source:** christ0pher/flx `xtask/src/test_overlap` (the same author's tool, adapted: no
  C++ oracle, retail data, slow tier or behaviour cases here)
- **Oracle:** derived
- **Rule:** `rust-analyzer scip` indexes the workspace as on a unix host wherever it runs
  (its configuration adds `unix` to its default `cfg`s: the tests a `cfg(unix)` gates are
  indexed on Windows too, so every platform finds what CI finds, and a path rust-analyzer
  writes with `\` reads with `/`); its definitions and references make a
  graph of the workspace's functions (an edge per place a function names another; a type's
  implementations of outside traits, such as `Plugin::build`, and a workspace trait's
  implementations are **implied** edges, followed for what a test reaches and never for its
  subjects). A test is a `#[test]` function (each function of a `proptest!` block too). Its
  **subjects** are the first functions outside test code (below `tests/` or in a
  `#[cfg(test)]` item) on each path from it through its helpers; a subject of more tests than
  the hub limit (`--hub`, 25) is **setup**, the others are **distinctive**. Its **rules** are
  the `// spec:` ids in or right above it and on the helpers it calls; it **needs a GPU** when
  it or a helper reads `FL_GPU_TESTS`. Test B **covers** test A when B names every rule A
  names, B needs a GPU only if A does, and either B reaches every distinctive subject of A
  (`called`, at the depth of the deepest), or A has none, names a rule, and B lies in A's
  package (`more rules`) or in a package built on it (`higher level`). Tests with the same
  distinctive subjects and rules, or (without subjects) the same package and rules, are a
  **merge group** and do not count as covering each other. A **candidate** is a test another
  test covers that is not **kept**: property tests, determinism tests (named so:
  `bit_for_bit`, `bit_identical`, `determinis`, `replay`, `twice`, `identical`, …) and the
  last test naming one of its rules are kept. A candidate is **strong** when its best cover
  is `called` at most two calls deep, one way (A does not cover B too), and A names a rule.
  The **plan** drops the slowest candidates first, each for its best cover still kept, and
  never drops a test another was dropped for.
- **Tests:** xtask/src/test_overlap/analyze.rs, xtask/src/test_overlap/graph.rs,
  xtask/src/test_overlap/scip.rs

### SFX-344 The report, its cache and its times

- **Oracle:** derived
- **Rule:** `cargo xtask test-overlap` writes `candidates.md` (the numbers; candidates by
  suite; candidates and strong candidates, slowest first; merge groups; the test files by
  their seconds; the setup functions) and `report.json` (every test with its subjects,
  rules, covers and verdict) into `--out` (`test-overlap` in cargo's target directory:
  `CARGO_TARGET_DIR`, a relative one from where cargo was run, else the repository's
  `target/`), prints the numbers, and deletes no test. The graph is kept there under a hash
  (blake3) of every `.rs` file and manifest of `crates/` and `xtask/`, the lock file,
  `rust-toolchain.toml` (rust-analyzer's version) and the settings rust-analyzer is given:
  unchanged, a run reads it again in seconds; `--refresh` indexes again, `--index FILE`
  reads a given index whatever the cache holds (and keeps it), and the tool's own index is
  removed once read unless `--keep-index`. A test's time comes from nextest's JUnit report
  (`.config/nextest.toml` writes `nextest/default/junit.xml` in the target directory;
  `--junit FILE`), by its binary id and name; without the report the tool says so and ranks
  without times. A test's id is its binary's (`PKG::it` below `tests/`; `PKG::bin/PKG` in a
  package without a library or in its `src/main.rs`; else `PKG`) and its path in it, from
  the package's targets alone: the same with a report and without.
  `--explain TEXT` prints, for each test whose id contains TEXT, its rules, subjects (setup
  marked), covers, siblings and what the plan drops it for, and writes nothing.
- **Tests:** xtask/src/test_overlap/mod.rs

### SFX-345 The check: no new duplicate

- **Oracle:** derived
- **Rule:** `cargo xtask test-overlap --check` fails (exit 1) on each strong candidate whose
  id (`SUITE NAME`) `xtask/test-overlap-accepted.toml` does not accept (`[[candidate]] test =
  ID, reason = TEXT`), on each merge group whose members it does not accept as exactly that
  set (`[[group]] tests = [ID, …], reason = TEXT`; a group that holds an accepted group whole
  is that group grown, and the finding names the tests that joined it), and on each entry
  there that no longer matches (not a strong candidate, or no group of exactly those members
  and none grown from it); an entry without a reason, a key the file does not define, a
  test or a group accepted twice, or a group naming a test twice is refused, and so is a file
  that exists but cannot be read (a missing file accepts nothing). Each finding is one line
  naming the tests (for a candidate, the test covering it). Otherwise it prints `ok`. A new
  duplicate is merged into the test that covers it (or into one test with cases), or
  accepted with the reason its own assertions matter; a test is never kept by loosening
  this check. The entries the check started with (the user's ratchet, 2026-12-11) carry the
  reason `baseline: …`: they were there before it and are reviewed over time.
- **Tests:** xtask/src/test_overlap/check.rs

### SFX-346 It runs locally and in CI

- **Oracle:** derived
- **Rule:** `just test-overlap *ARGS` runs `cargo xtask test-overlap --check ARGS`
  (`cargo xtask` is an alias in `.cargo/config.toml`; the crate `xtask` is a workspace
  member with `publish = false`, and every package of the lock file but xtask is one the
  other members reach: it brings none of its own), and `just check` runs it right after the
  tests (whose JUnit report gives the times). `ci.yml` has a job `test-overlap` ("duplicate
  tests", a required check of both rulesets) whose last step runs `cargo run --locked -q -p
  xtask -- test-overlap --check`; rust-analyzer comes with the toolchain, a component
  `rust-toolchain.toml` names, which rustup installs.
- **Tests:** xtask/src/main.rs

## A bake that walks only where it sets (SE34)

The Freelancer port's trace of a 24-ship battle (2026-12-12): starting an explosion stalled its
frame for 24 to 39 ms, nearly all of it the bake (SFX-067). Each control target was set by
`param::set_by`, which copied the whole definition and walked every one of its parameters
(about 4000 for an explosion of 19 emitters, a path string made for each) to find one, then
checked the animations, follows and light budget, once per target (61 for an explosion), and
the colour turns of a variant (SFX-274) read and set each hue and saturation the same way.

### SFX-348 Sets in a batch, by walks that go only where they set

- **Source:** none (a library fix: the port's report of 2026-12-12, an explosion's bake 24 to
  39 ms on the main thread)
- **Oracle:** property (the same definition and the same particles, bit for bit, as the sets
  made one at a time), derived
- **Rule:** `param::set_all(def, sets)` sets each `(path, value)` of `sets` in order, `value`
  making the new value from the current one: the definition `set_by` gives applied to each in
  turn with its refusals skipped, bit for bit (and so the same particles; a refused or unknown
  set changes nothing). A walk changes only what it sets (a curve's key times are sorted and
  its weights clamped when it is built, SFX-051, so the clamps a walk makes change nothing
  else), so a part it skips is as a full walk leaves it. A float that is not
  structural is set in place, with no copy of the definition, by a walk that goes only under
  its path; the checks `set_by` makes after a set (the animations and follows of a number or
  vector no longer there are dropped, SFX-165, SFX-236) run once after such sets, since a float
  changes nothing they read (and before a set of an animation's number, whose index counts the
  animations they leave); any other parameter is set by `set_by` itself (after those checks,
  when a float was set since); a definition over its light budget is set wholly by `set_by`
  (which refuses each). A read (`param::get`) and such a set walk only the part of the
  definition the path names: the effect's own numbers and modifiers (`effect.…`), one control,
  one light layer or one emitter, and within an emitter only its modifiers, its shape, the
  property, field, look or shade stack named, its bursts, obstacles, bodies, animations, tint,
  wave, velocity axis, mesh or self-shadow when the path is under them; every path the full
  walk lists is found, with the value it lists. The bake (SFX-067) sets its controls' targets
  through one `set_all` (a slider's target mapped from its current value, a colour's components
  and its strength of 1, as before), `with_values` (SFX-232) a variant's colour turns through
  `set_all` (each modifier's hue and saturation always both present, anything else read
  first), and an instance's or the cache's bake (SFX-234) bakes the definition `with_values`
  made without copying it again. The port's ship explosion (19 emitters, 15 controls, 61
  targets, `variants: 16`): a bake with its size set 7.1 ms → about 0.3 ms, a cache miss with a
  variant's values 37 ms → under 1 ms (an optimized build).
- **Tests:** crates/simple_effects/tests/it/set_all.rs

## The merge is the release (REL8)

A release took three steps after the merge into `main`: a tag signed and pushed by hand, the
release the tag starts, and `main` back into `develop`. The user (2026-12-16) asked that
merging the pull request be the release.

### SFX-349 A merge into `main` tags its version

- **Source:** the user's decision; that a merged release pull request makes the release is how
  release-please, changesets and release-plz work (the idea; nothing of theirs is used)
- **Oracle:** derived
- **Rule:** `.github/workflows/tag.yml` runs for a push to `main` and for nothing else, each
  commit a concurrency group of its own with nothing cancelled. Its one job, `tag`, has the
  workflow's read-only token and the environment `release-tag`, and two steps after the
  checkout (which leaves no credentials).
  *The version, and whether it has its tag*: the version is the workspace's in `Cargo.toml`,
  read as `release.yml` reads it (SFX-258); none, or one with a character other than letters,
  digits, `.`, `+` and `-`, fails. When `origin` has the tag `vVERSION` already, on whatever
  commit, the push released nothing new: the job says so, in a warning and in the run's
  summary, and succeeds without tagging. Else
  `CHANGELOG.md` must have the section `## [VERSION]`, or the job fails; then the tag's name is
  handed to the next step. Tags that cannot be read fail the job.
  *The tag, pushed with the deploy key*, only when there is a name: it pushes the pushed commit
  (`$GITHUB_SHA`) to `refs/tags/vVERSION` over SSH, an unsigned, lightweight tag, and writes
  into the run's summary that `main` goes back into `develop`, with the address that opens that
  pull request. The key is the secret `RELEASE_TAG_KEY`, read by this step alone: without it
  the step fails, naming the settings to apply first and the tag to push by hand. It stands in a file only its user reads,
  under the runner's temporary directory, deleted when the script ends, whether the push succeeded or not;
  the host must have GitHub's published Ed25519 key, written in the step (nothing is asked of
  the network, and no other host key is taken, the machine's own list included). Neither step prints the key.
  The tag starts `release.yml`, which is as it was: a tag pushed by hand does the same.
  **Why a deploy key**, and not the workflow's token: what the token pushes starts no workflow;
  GitHub refuses the token a ref to a commit whose workflow files differ from the default
  branch's; and the rule against creating tags `v*` (SFX-254) cannot name GitHub Actions as a
  bypass in a repository a person owns. A deploy key is a bypass a ruleset may name. The key is
  the one stored secret of the workflows (`secrets.` stands once in all of them), and the
  environment gives it to runs on `main` alone (`environment-release-tag-policy.json`).
- **Tests:** crates/simple_effects/tests/it/packages.rs

## One buffer for all draws (SE35)

A space battle of 80 ships in the Freelancer port (2026-12-19) ran up to 7 800 small emitters at
once, with 6 MB of particles in all, and each wrote a storage buffer of its own every frame. A
write costs the same however little it holds (wgpu makes a staging buffer and a copy for
each): 2.7 µs in the game (measured over 449 frames, r 0.91 with the number of
writes), 12 ms a frame in the middle of the fight and 20 to 60 ms at its peak. On an RTX 4090, 7 000
writes of 800 bytes take 8.8 ms, one write of the same 5.6 MB 0.25 ms. SE35 closes the part of
SE7's follow-up "one draw call and bind group per emitter" that costs most: the uploads. Every
draw is still a draw call with a material of its own.

### SFX-350 Where each draw's particles lie in a shared buffer

- **Source:** none (a library addition)
- **Oracle:** property (each slot reads back the batch pushed for it)
- **Rule:** `SharedBatches` fills a frame's buffer of `vec4<f32>`s: first a table of
  `table_vec4s(slots) = slots / 4 + 1` `vec4`s, one `u32` (as an `f32`'s bits) per slot, entry 0
  always 0; then, one after another in the order they are pushed and with nothing between them,
  the blocks: a header (the live count's bits, the axis facing's plane normal, SFX-142) and the
  batch's particles (SFX-014). Entry `s` is the `vec4` slot `s`'s header is at, its *base*; 0
  for a slot nothing was pushed for, where the table's entry 0 reads as a live count of 0: an
  empty draw. A block that would end above `most` `vec4`s is not written at all and its slot
  stays empty. `SharedSlots` gives slots from 1 up, the lowest free one first, so the table has
  as many entries as there were draws at once. `shared_vec4s(prev, want, most)` is `prev` while
  `want ≤ prev`, else `max(want, MIN_SHARED_VEC4S).next_power_of_two()` (`MIN_SHARED_VEC4S`
  65536: 1 MiB), at most `most`: the buffer never shrinks.
- **Tests:** crates/simple_effects/tests/it/shared.rs

### SFX-351 The draws simulated on the CPU share one buffer, written once a frame

- **Source:** none (a library addition)
- **Oracle:** property (GPU image test: a draw among others gives the picture it gives alone)
- **Rule:** Amends SFX-019, SFX-154 and SFX-284. A draw neither simulated on the GPU (SFX-151)
  nor shadowing itself (SFX-211) takes a slot of the shared buffer (SFX-350) when it is made;
  its `ParticleBuffer` names the buffer and the slot, its `ParticleParams::slot` tells the
  shader. The others keep a buffer of their own, which a compute pass reads or writes, with
  slot 0. The batch of every such draw that does not sleep is laid out, sorted as before
  (SFX-186), and written to the GPU's buffer once a frame however many draws there are, not at
  all in a frame without a draw awake (but once after a slot got a new draw, so a warming draw,
  SFX-290, never shows its slot's last owner).
  - Two steps: `gather_batches` finds what is drawn and where it lies and grows the buffer when
    it must, the only change of an asset (`AssetEvent`s only then); `write_batches` copies the
    particles and touches no asset, so it runs beside Bevy's visibility.
  - The frame's data is kept in `SharedUpload`, whose memory is used again: the extraction swaps
    it with the render world's, and the render world writes it with the queue
    (`SharedBatches::reuse`, `into_memory`: what a frame writes in used memory reads as in new
    memory).
  The shader reads through `particle_base()`: 0 for slot 0,
  else the table's entry; `particle_count`, `particle_plane`, `particle_vec4` and
  `particle_custom` go through it, so a custom shader that uses them is unchanged (one that
  reads `particles[…]` itself adds `particle_base()`). The buffer grows when a frame needs
  more, to at most what the device binds; what does not fit then is not drawn, with one
  warning. A draw that goes gives its slot back; one whose emitter starts shadowing itself
  (SFX-079) does too, gets a buffer of its own and keeps it. What is drawn is unchanged.
- **Tests:** crates/bevy_simple_effects/tests/it/shared_buffer.rs, crates/bevy_simple_effects/tests/it/gpu.rs

## Emitters that look the same drawn as one, and cheaper particles (SE36)

The same battle with 100 ships on each side: 7 600 draws in view, each its own draw call with a
material of its own, filled the render thread (30 ms a frame), and simulating 140 000 particles
cost 7 ms on 8 threads.

### SFX-352 Emitters that look the same may be drawn together

- **Source:** none (a library addition)
- **Oracle:** property (GPU image test: the merged picture is the picture of the draws alone)
- **Rule:** Amends SFX-019 and SFX-351. With the resource `MergeDraws(true)` (off by default,
  read when an effect's draws are made), an emitter drawn with quads, simulated on the CPU and
  not shadowing itself has no draw entity, only its look's number in its effect's
  `MergedEmitters`: two emitters have one look when their appearance and the names of their custom
  channels are equal, what their material is made from (SFX-079).
  - Each frame the merged emitters of the effects awake that hold a particle and are in an active
    camera's view (the effect's render layers and the frustum) are gathered by look, render layers and distance step
    `merged_step(d) = floor(log2(d) * 4)`, `0` for `d` at most 1: four steps to each doubling of
    the distance. Each gathering is one block of the shared buffer (SFX-350) for one `MergedGroup`
    entity with the look's mesh and material: one draw call. No particle is left out.
  - Without an entity an emitter costs nothing to start and end and nothing in Bevy's transform
    and visibility passes. The effect sleeps (SFX-283) while none of its merged emitters and no
    draw of its own has anything to draw. One whose appearance changes takes its new look
    (SFX-079); one that cannot lie among others any more gets a draw of its own.
  - In a block the emitters lie back to front, a tie by the effect's entity and the emitter; within one, its
    particles as alone (SFX-186). An axis facing's plane (SFX-142) follows each particle, and a
    ribbon's last joint is cut (SFX-225), so no band runs on into the next emitter's.
  - A group sorts among the other draws at the middle of its step (`merged_step_depth`). Blended
    effects of different looks in one step may therefore change places with each other; additive
    ones look the same in any order.
  - `SharedBatches::lay_out` gives every part of every block a place of its own, so the parts are
    written on the compute pool, in any order, with the result of writing them in turn.
  - A look nobody has had for 600 frames goes, with its groups. A warming effect (SFX-290) draws
    its look even when empty.
- **Tests:** crates/simple_effects/tests/it/shared.rs, crates/bevy_simple_effects/tests/it/merged.rs

### SFX-353 What an emitter's particles share is read once

- **Source:** none (a library addition)
- **Oracle:** property (each value equals the one read for the particle alone)
- **Rule:** `Prop::resolve(ctx)` reads everything of a property that does not depend on a
  particle's own inputs (its normalized age, its speed, its place along a band:
  `Input::is_particles`); `Resolved::eval(p)` then gives `Prop::eval(p)` for every `p` that differs
  from `ctx` in those inputs alone. Bit for bit, with one exception: a curve of curves (SFX-004)
  over a shared outer input whose two inner curves have the same key times and interpolations is
  blended into one curve first, which may differ by rounding. The packing (SFX-014) reads sizes,
  colours and custom channels this way. The curl noises share the lattice cell of a point between
  their three components, bit for bit. So is what a particle is born with before its jitter (its
  lifetime and speed) read once an update, and an emitter whose rows hold only the fixed columns
  (no joints, axis, custom channel, tint, wave or mesh) is packed by a loop of its own, bit for
  bit as by the general one.
- **Tests:** crates/simple_effects/tests/it/resolved.rs

## Particles drawn from what they were born with (SE37)

The battle of 100 against 100 again: 3 900 effects awake with 15 000 emitters and 150 000
particles, half of them engine flames. Stepping, packing and uploading every particle every frame
costs the CPU more than the rest of the frame. Nine in ten of those particles move by gravity,
drag and wind alone, so their whole life follows from their birth.

### SFX-354 An emitter may be kept as its particles' births

- **Source:** none (a library addition)
- **Oracle:** property (as many particles, at the places, of the sizes and colours of an instance
  simulated with `Motion::Closed`, at every frame)
- **Rule:** `EffectInstance::set_recording(true)` keeps every emitter `record::recordable` names as
  birth records: where and when (by the effect's age) each particle was born, its direction
  (octahedral, 16 bits a side), speed, lifetime and seed, 32 bytes.
  - The births are the simulation's: the same draws of the emitter's generator, at the same times,
    the same number. Nothing is stepped or packed: the pool and the batch's particles stay empty,
    the batch's `count` and `bounds` hold. `live`, `live_of`, `is_finished`, `flashed`, `sleeps`,
    restarts and an emitter switched off are the simulated emitter's. A particle's age is the
    effect's less its birth's, not a sum of the updates' steps, so where its lifetime ends exactly
    at an update it may end one update sooner or later than the simulated one.
  - A particle's motion is the exact one (SFX-180) whatever the emitter's `motion` says; its
    rotation and spin come from its seed (`record::turn`) and so differ from the simulated
    particle's.
  - The bounds hold every quad, and may be larger than the simulated emitter's: the starts' box
    grown by the farthest travel and the largest size.
  - Recordable is an emitter of quads (facing the camera, their velocity or an axis) whose fields
    are gravity, drag and air in a fixed frame (SFX-181), whose size, colour and custom channels
    each read at most one of a particle's own inputs (its normalized age or speed, the inner one
    of a curve of curves), and whose particles nothing else reads or changes: no events, effects
    of its own, trigger, followers, lights, obstacles, mesh, self-shadow, animated shape, pause
    out of sight or anything the GPU simulation leaves out (SFX-146).
  - `set_def` that makes an emitter recordable or stops it starts the effect afresh.
- **Tests:** crates/simple_effects/tests/it/record.rs

### SFX-355 One pass makes every recorded particle

- **Source:** none (a library addition)
- **Oracle:** property (GPU readback test: every particle is `record::particle`'s; GPU image test:
  the picture is the simulated emitters')
- **Rule:** With the resource `RecordBirths(true)` (off by default; it needs `MergeDraws(true)`,
  SFX-352, and a device with compute shaders, and is off without them) an effect's instance
  records (SFX-354), and one compute pass a frame, before the cameras draw, writes every recorded
  particle in view in the batch layout (SFX-014) into a buffer laid out as the shared one
  (SFX-350). The merged draws (SFX-352) then draw it as they do the others; a look's recorded and
  simulated emitters are in groups of their own.
  - A definition's numbers and curves are uploaded once (`record::Table`): the pull of its fields
    and, per curve, a row of 128 samples with their places, read linearly between the two around
    the input. The samples are every key of the curve, the value just before a jump, and more
    where the straight line is farthest off, until it is off by no more than 1/1024 of the curve's
    highest value (or the row is full): a flash shorter than an even step is drawn. An emitter one
    of whose curves has more keys than a row holds does not record.
  - Each frame uploads, per emitter, a *job* (the effect's age and transform, where its particles
    go, and for each property the one value or the two rows and their blend that its shared inputs
    give) and 32 bytes per particle; the pass works on 64 particles a workgroup.
  - An emitter that sorts (SFX-186) has its births written back to front.
  - Until the pass is compiled the recorded emitters draw nothing.
- **Tests:** crates/bevy_simple_effects/tests/it/records.rs

## A velocity quad's own length (SE38)

### SFX-356 A velocity-facing quad can have a length of its own

- **Source:** src/alchemy/alchemy_appearances.cpp:1977 FxRectAppearance::FillGeometry
- **Oracle:** derived
- **Rule:** `VelocityAxis::length: Option<QuadLength { ratio, channel }>` (`None`, the default,
  left out of files): with one, a velocity-facing quad is `size · ratio · x + stretch · |v|` long
  instead of `size · (1 + stretch · |v|)` (`|v|` with the projected axis the speed across the
  view, SFX-156's `v`), `x` the first number of the particle's custom channel
  `channel` (SFX-014; `1` without one and for an index past the emitter's channels). Its width,
  axis, anchor and end-on fade stay SFX-156..SFX-158's. So a quad's length and width can each have
  a curve of their own, whatever the speed. The emitter's box (SFX-173..SFX-175, SFX-354) takes
  `ratio` as the bound (`quad_reach_long`): keep `x` within `0..=1`. Parameters
  `<emitter>.velocity_axis.length` (toggle; on: ratio 1) and `.length.ratio` (`0..50`); the
  channel is kept, not edited.
- **Tests:** crates/simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/gpu.rs

### SFX-357 A velocity quad stretched backward only

- **Source:** src/alchemy/alchemy_appearances.cpp:1366 FxBasicAppearance::FillQuadGeometry FUN_06216550
- **Oracle:** derived
- **Rule:** `VelocityAnchor::Head`: the quad's front end lies half its width before the particle and
  the rest behind it, `centre = pos + (size · v̂ − along) / 2`, for both axes; the camera-facing
  square stays centred. With `QuadLength::of(1)` and the projected axis it is alchemy's
  motion-blurred sprite: the round sprite at the particle, stretched back by `stretch` times the
  speed across the view.
- **Tests:** crates/simple_effects/tests/it/authoring.rs, crates/bevy_simple_effects/tests/it/gpu.rs

### SFX-358 A ribbon of particles reaches its source

- **Source:** src/alchemy/alchemy_appearances.cpp:4390 FLBeamAppearance::FillRibbon
- **Oracle:** derived
- **Rule:** `Appearance::ribbon_lead: bool` (`false`, the default, left out of files): a
  `Facing::Ribbon` through particles (`Strip::Particles`) with at least two of them gets one joint
  more after its newest, at `ribbon::lead(newest, before) = p₁ + (p₁ − p₂) · a₁ / (a₂ − a₁)` (`p₁`,
  `a₁` the newest particle's position and age, `p₂`, `a₂` the one before it), where a source moving
  evenly is now: the band stays attached between births instead of ending up to one birth's way
  behind. The joint is the newest particle's in everything else (velocity, age, seed, so colour and
  size). None when the two have one age. `max_link`, the place along the band (SFX-183) and the box
  (SFX-173) take it as any joint. The drawn rows stay within the capacity: with a full pool the
  oldest particle is not drawn. Parameter `<emitter>.ribbon_lead` (toggle), with `doc`.
- **Tests:** crates/simple_effects/tests/it/ribbons.rs

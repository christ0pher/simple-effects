# simple_effects lane: status

The particle/VFX library of ADR [0011](decisions/0011-simple-effects.md), spec
[simple_effects.md](spec.md). It was developed as a lane beside the Freelancer port's main queue
(christ0pher/flx, branch `simple-effects`), one unit at a time, and moved to this repository after SE2e.

| Unit | What | State |
|---|---|---|
| SE0 | Core crate (curves, curve-of-curve props, point/sphere/cone emitters, rate/bursts/capacity, sub-frame emission, velocity inheritance, gravity/drag/custom fields, stable SoA pool, PCG32, packed batches + WESL generator), Bevy adapter (plugin, `ParticleEffect` by name, registry, route (b) drawing from a storage buffer, `ParticleBase` + extension shaders, `compat.rs`), `thruster_flame`, the runner with screenshot flags; SFX-001..SFX-022 | done 2026-10-28 (implementer + independent review: PASS after 4 fixes; `just check` 2134, GPU 6/6) |
| SE0b | Authoring (user review of SE0, 2026-10-28): the parameter list derived from a definition's data (`param`), curve edits keeping keys sorted, checked loading (`Curve::try_new` behind `serde(try_from)`, `param::validate`), RON files and Rust snippets, live definition swaps into running effects, an effect's light (`LightDef` → `PointLight`), the appearance's blend; the third crate **`simple_effects_editor`** (egui via `bevy_egui` 0.43.1, **approved by the user 2026-10-28, editor only**; functional core `model` + shell): every parameter, a curve editor (drag/add/delete keys, numeric edits, interpolation, inner curves, colour gradient and picker, live marker), undo/redo, revert, wire or lit PBR scene with the effect's light, bloom/tonemapping/exposure/background/AA, stress copies, FPS/frame time/particles/draws, export (`E`) and `--load`; replaces the runner; SFX-023..SFX-030 | done 2026-10-28 (screenshots in `screenshots/se0b/`, not committed) |
| SE0c | User requests after SE0b (2026-10-28): the editor's frame-rate cap (30/60/120/uncapped, vsync off and the editor's own sleep-then-spin limiter, `--fps`, View window, `F`); reflections of particles: a live **reflection probe** (`EffectReflectionProbe`: six cameras, faces copied into a cube in the render world, Bevy's `LightProbe` + `GeneratedEnvironmentMapLight`, resolution and rate as cost controls, render layers, an anchor on the effect or in the world) and **several effect lights** (`LightDef::count`, `spread` point/axis/particles, coloured and scaled by the light's curves; thruster_flame: four along its plume); every parameter explained (`simple_effects::doc`: title, description, unit, typical range; hover and inline in the editor, `--docs`, `D`) with the definitions' own notes (effect, emitter, custom channel; RON and Rust); SE0b review leftovers (`--emitter` with `--load`, `--frames 0`, `--size 0x0`, non-finite inputs, the curve's axis labels, an effect under a name registered later); SFX-031..SFX-036 | done 2026-10-28 (screenshots in `screenshots/se0c/`, not committed) |
| SE0d | A control CLI for agents (user request 2026-10-28, not MCP): `--control ADDR` (JSON lines over TCP, first stdout line `{"event":"listening",…}`), `simple_effects_editor ctl` (status, effects, select, params with explanations, get, set all-or-none, curve edits by path, view, intensity/lod, restart/pause/resume/step, export/load, undo/redo/revert, screenshot, act + schema, watch by source, quit), every applied action tagged `user`/`agent`, the same action path as the windows; `--headless`; `AGENTS.md` for agents; SFX-037..SFX-039 | done 2026-10-28 (screenshots in `screenshots/se0d/`, not committed) |
| SE0e | Shaped, diffuse effect lights (user request 2026-10-28): light layers (`EffectDef::lights`) within a light budget; an emitter-shaped light (a spot along a cone emitter: outer angle = half angle + softness, inner softer by a falloff, range from the reach; sphere, disc, tube of point lights with a radius), lights following the particles along the emitter's axis (`Bins`: equal-count or equal-length groups, centroid, hue and sum/mean brightness of colour × alpha × size, radius from the spread, stable count), a light on every Nth particle (`PerParticle`, capped), per-layer radius and smoothing; the old point/axis/particles spreads kept; `thruster_flame` a soft spot at the nozzle plus four followers; the adapter's point and spot lights; the editor's light gizmos (`G`, `--light-debug`, `view light_debug`), `ctl lights`, the budget in the View window and `status`; SE0c/d review leftovers (a `ctl watch` timeout in the binary test, the probe box slider from 0.1, empty undo/redo refused, a refused `SetParam` keeps the selection, request lines at most 1 MiB) and a headless `--frames` run that now ends; SFX-040..SFX-048 | done 2026-10-28 (screenshots in `screenshots/se0e/`, not committed) |
| SE1 | More curve modes, up to what alchemy's ramps express (so FX2 can convert every retail effect): the rise/fall eases (`EaseByRise`/`EaseByFall`, retail ramp modes 5 and 6), Hermite keys with in/out slopes (automatic: Catmull-Rom; explicit: `Tangents`), cubic Bézier keys (handle weights), loop modes on both ends (`Clamp`, `Repeat`, `RepeatOffset`, `PingPong`, `Extrapolate`: retail's track loops), a curve of curves' blend mode (retail's nested ramps), an optional baked table per curve (`bake`, its error measured); tangent handles, presets and loop selectors in the curve editor, the looping curve drawn past its ends; `ctl curve PATH tangent\|auto\|loop`; old files and snippets unchanged; tests against a transcription of alchemy_ramp.cpp; SFX-049..SFX-057 | done 2026-10-28 (screenshots in `screenshots/se1/`, not committed) |
| SE1b | Test presets in the editor (user request 2026-10-28), original effects, one file each: `sparks` (burst + spray, cooling HDR streaks, gravity, drag, per-particle lights), `muzzle_flash` (a star flare from signed distances, embers, a light pulse; `sdf.wesl`, `sdf_star` after Inigo Quilez, MIT, `THIRD_PARTY.md`), `laser_beam` (bolts at a fire rate, an HDR core, a glow and a growing tail, a muzzle flare, a light on each bolt; inspired by Freelancer's laser munitions, no retail data copied), `dust_motes` (alpha-blended motes drifting in a ball); the stock editor opens on `thruster_flame`; SFX-058..SFX-061 | done 2026-10-28 (screenshots in `screenshots/se1/`) |
| SE1c | A simple interface (user verdict 2026-10-28, after a colour edit on an inner curve of zero weight showed nothing): non-destructive modifiers on the effect and each emitter (`Quick`: a target colour keeping each key's luminance and alpha, with strength, hue shift and saturation; brightness, size, length with a lifetime share, density with bursts, lifetime, light strength), composed effect × emitter, light layers following the colour; named controls per effect (`Control`: a slider or colour mapped onto modifiers or parameter paths by multiply/divide/set), on every preset; `quick::bake` folds both into the definition an instance runs, neutral = identity bit for bit; RON and Rust leave them out when neutral (snippets close with `..Default::default()`); the editor's Simple panel as the default view (named controls, the effect's modifiers, per emitter; resets, reset all, one undo step per drag), `Advanced` for the tree; the curve editor opens a curve of curves on the inner curve nearest the live input, shows each one's weight and warns on a zero-weight one, recolours all keys (all inner curves, optionally all emitters), puts a key onto every inner curve; `ctl quick`, `reset`, `set quick.color=0,1,0`, `control.NAME`, `curve PATH recolor`/`to_inner`; `--advanced`, `--inner`; SFX-062..SFX-074 | done 2026-10-28 (screenshots in `screenshots/se1c/`, not committed) |
| SE1d | Data-first effects (user-approved 2026-10-28): named looks with their numbers as data (`look` catalogue: `soft_glow`, `streak`, `star`, `beam`, `flame`; `Appearance { look, params }`, the old material names aliases; parameters, explanations, RON and Rust), `provenance`, files refusing unknown fields with `FILE:LINE[:COL]` errors; the adapter's asset loader (`*.effect.ron` → `EffectAsset`), an effects directory as `effects://` (`EffectFilesPlugin`), loaded files registered by name, `ParticleEffect::from_asset`/`from_path`, hot reload (a poll setting; Bevy's `file_watcher` as a feature, off), one `LookMaterial` for the built-in looks, a changed appearance remaking a draw's material; the five presets as files (`assets/effects/`, generated once from their frozen SE1c definitions, equal to them; drawn byte-identical to SE1c), `examples/code_effect.rs`; the editor's files (`--effects-dir`, `--hot-reload`, picker and file list, save with a backup for shipped presets, save as, open, outside edits live or waiting), `ctl save`/`save_as`/`open`/`list`/`reload`/`keep`; leftovers: `ctl curve` on the auto-selected inner curve, one undo step per control request; SFX-075..SFX-085 | done 2026-10-28 (screenshots in `screenshots/se1d/`, not committed) |
| SE2 | More emitters and fields, up to what alchemy's emitters and fields do (so FX2 can convert every retail effect): spheres with an inner radius and cones with an inner angle and start distances, uniform or alchemy's linear sampling; box (volume or faces by area), disc/ring, line and mesh-surface shapes (triangles as data, sampled by area; the adapter fills them from a Bevy `Mesh`, `EmitterMeshes` or the shape's `mesh` path) with an aim (cone of angles or outward); emission by distance travelled (`per_distance`, even along the path); curves over particle speed (`Input::Speed`, `speed_range`); fields air, radial (force or approach, falloff curve), vortex, curl-noise turbulence (seeded, Bevy-free), jitter (alchemy's turbulence), collision planes (bounce with restitution/friction or kill), kill regions, sphere/box bounds; the editor's shape and field gizmos (`J`, `--shape-debug`, `view shape_debug`), every value in Advanced and `ctl params`; presets `smoke_trail` and `vortex`; one WESL helper for the looks' peak and soft glow (images byte-identical); tests against transcriptions of alchemy's C++; the retail mapping table and FX2 gaps below; SFX-086..SFX-099 | done 2026-10-29 (screenshots in `screenshots/se2/`, not committed) |
| SE2b | The editor's wiring (user question 2026-10-29: "are all fields in the UI correctly wired?"): every widget driven headlessly through AccessKit (a harness over `ui::windows`, now a pure frame function) sends the action its label names for the value it shows; every parameter of every preset and of every kind a structural choice brings reaches the running instance at its path and nowhere else, changes the run, the lights or the draws (the GPU material in a rendering app), or changes nothing for a reason checked on the definition, and undo restores it; each View setting reaches its Bevy component or resource; each control moves its targets by its mapping. Fixed: the background picker (sRGB shown as linear, and sent every frame by its inexact round trip), a colour key's HDR and alpha edits moving its colour, a quick drag taking no key, a one-sample table that did nothing, integer rows offering values above a hard maximum, an undo leaving the curve editor on a removed inner curve; SFX-100 | done 2026-10-29 (screenshots in `screenshots/editor-wiring/`, not committed) |
| SE2c | The probe's cost (user decision 2026-10-29): with `every_n_frames` = n (default **3**) the six faces take turns, about 6/n a frame (`face_schedule`: face f on `k % n == ⌊f·n/6⌋`), through the face cameras' `is_active`, only the rendered faces copied into the cube; frame 0 and a frame on which an effect within the cameras' far plane flashes (`EffectInstance::flashed`: a start, a definition swap, a burst, an emitter's first particle) render all six (`refresh_on_burst`, default on); the editor's View checkbox, `--probe-refresh-on-burst`, `view probe_refresh_on_burst`, action `toggle_probe_refresh_on_burst`. Measured windowed on an M1 Pro (dev profile, PBR scene, thruster_flame, 60 fps cap): probe off 111 % CPU, every frame 272 % (20.4 ms average, cannot hold 60), default 186 % (16.7 ms, p99 22 ms). Fixed on the way: faces chosen after a shadowed sun's cascades panicked in Bevy's render world; SFX-101 | done 2026-10-29 (screenshots in `screenshots/probe-stagger/`, not committed) |
| SE2d | Emitters on and off, and added, duplicated, renamed and removed in the editor and `ctl` (user requests 2026-10-29; during the first effect made together, `missile_trail`, a third emitter had to be added by editing the RON): `EmitterDef::enabled` (default true, left out of files when true), a disabled emitter spawns nothing and draws nothing (its live particles cleared at once or left to die: pick one, explain it) while its lights and fields follow; a checkbox per emitter in the Simple panel and the Advanced tree, a solo toggle (only this emitter), `ctl set core.enabled=false` and `ctl emitter NAME on\|off\|solo`, an undo step each, RON and Rust round trips, the wiring harness and parameter walk covering it. Particle size is already there (each emitter's `size` curve in Advanced and the curve editor, the Simple panel's size per emitter and for the whole effect); keep it, and check its range suits small and large effects | done 2026-10-29 (with SE2e: 43 new tests, 2 GPU-gated; `just check` 2464 green, the three effects crates with `FL_GPU_TESTS=1` 359/359; screenshots in `screenshots/se2d/`, not committed). Decisions: an emitter switched off loses its particles **at once** (not left to die out: while tuning, the other emitters show alone right away and a solo shows only its emitter), its fields act on nothing (they move its own particles only), the light layers that follow it go dark (kept in place, so nothing is rebuilt); solo toggles (alone again: every emitter on) and is saved as the flags; references follow by name (control targets renamed or dropped with the emitter, light layers re-indexed or removed with it, the selection and curve editor by name, the copies' `EmitterMeshes` keys by `Effect::MeshKey`); a rename, move, add or removal is a new layout (the instance and its draws are built anew); the size sliders became logarithmic (0.02 and 20 both tunable); SFX-102, SFX-103, SFX-111 |
| SE2e | The control CLI's missing functionality (user request 2026-10-29, from the first effect made together over `ctl`, `missile_trail`): **emitters** added (default or from a template), duplicated, renamed, removed and reordered (`ctl emitter add|duplicate|rename|remove|move`; SE2d gives the editor the same actions); **a new effect from scratch** (`ctl new NAME`) besides `save_as` of an existing one; **the texts**: the effect's name, description and provenance and each emitter's description (they stayed those of the copied preset); **named controls** made, edited and removed (`ctl control add NAME --target PATH --map multiply|divide|set …`), so a new effect gets its own Simple panel; **a whole curve at once** (`ctl curve PATH set` from a key list) and a curve copied from one property to another (`ctl curve copy FROM TO`); **an emitter or the effect as RON** read and written (`ctl get --ron core`, `ctl apply FILE` all or none), so an agent edits structure without touching the file by hand; **the camera** placed and read (`ctl camera --pos --look-at`, `--fov`; screenshots from a set view, SE2 noted it missing); **a screenshot of the viewport alone** (without the windows) and of a crop; **a frame-time and cost readout** per emitter (particles, draws, overdraw estimate) in `status`, to explain a drop like 60 → 35 fps; each with a test through the same action path as the windows and the wiring harness covering the new actions; AGENTS.md updated | done 2026-10-29 (screenshots in `screenshots/se2e/`, not committed; tried live on a copy of `missile_trail`: its texts, emitters and controls made its own over `ctl`): `ctl emitter`, `text` (a new effect name moves it in the library, registry, copies and file mapping; undo moves it back), `new`, `control add|set|remove` and the Advanced tree's `edit controls`, `curve PATH set` and `curve copy`, `get --ron` and `apply`, `camera`, `screenshot --viewport --crop`, `status`'s per-emitter particles, draws, overdraw estimate (`cost::overdraw`) and CPU time (an update of copy 0 with only that emitter on); `changed` lists texts and control definitions; SFX-104..SFX-110 |
| SE2f | Own repository (user request, 2026-10-30): the three crates, the spec, this status and the decision record moved from christ0pher/flx (branch `simple-effects`, f2ef559) to christ0pher/simple-particle-effects with their own workspace, devenv, justfile (`check`, `test-gpu`, `spec`, `lint-tests`, `editor`), CLAUDE.md and skills (`effects-unit`, `effect-live-session`, `bevy-native`, `spec-coverage`); the preset `missile_trail` (made live with the user: a blue jet of core, diffuse flickering `flame` look, glow and a halo of tiny bloomy sparks over smoke_trail's smoke; its own texts and the controls `jet` and `sparks`) | done 2026-10-30 |
| SE2g | Livelier glows (user requests 2026-10-31..11-01 while making `galaxy_vortex` live): the `twinkle` look (a soft glow whose brightness pulses per particle from its seed, white-hot at the crest) and the same pulse on `streak` (off by default); random burst repeats and counts (`repeat_jitter`, `count_jitter`); each particle's own response to the force fields (`response_jitter`: gravity, radial, vortex and noise push it × 1 ± j, from its seed, drag and air alike for all); glow waves (`GlowWave`: bands sweeping outward, around an axis or in a spiral, computed by the core and multiplied into each particle's colour as the batch is packed, so every look shows them). Functional core, imperative shell written into CLAUDE.md for all three crates; SFX-112..SFX-117 | done 2026-11-01 (`just check` 380/380); `galaxy_vortex` itself awaits the user |
| SE2h | Richer looks and colours (user request 2026-11-01: "build the shortlist" of that day's research of open shader libraries; LYGIA and Shadertoy read for ideas only, nothing copied; iq's palette formula used): looks `glow` (gaussian / inverse-square / lorentzian falloff, whitening, white-hot core, rim), `spikes` (diffraction spikes, colour-fringed tips, anamorphic bar), `wisp` (own value noise mirrored in core and shader, warped puff dissolving with a glowing edge); per-emitter `palette` (cosine) and `blackbody` (Planck ratio at three wavelengths, 6500 K white) tints computed by the core at packing, keeping the colour's peak; `Facing::Ribbon { max_link }` (gapless camera-facing band through the particles in birth order, corners a core function the vertex shader repeats); soft particles (`Appearance::soft`, `soft_fade` from the view's depth prepass; the editor camera got a `DepthPrepass`). Rust snippets of appearances with look numbers now close with `..Default::default()`; SFX-118..SFX-124 | done 2026-11-01 (`just check` 396/396, `just test-gpu` 213/213; screenshots in `screenshots/se2h/`, not committed) |
| SE2i | Flipbooks (user's pick 2026-11-01 from the NVIDIA/Unreal/Unity/Frostbite research): the `sprite` look (texture or flipbook atlas, over the life or at a frame rate, random start, frame blend; `Appearance::texture`, `EffectTextures`), emitters drawn in definition order (depth bias per emitter), the flipbook baker `simple_effects_editor bake`; SFX-125..SFX-129 | done 2026-11-01 (commits 2769fa2, 8217798, 2e166c5) |
| SE2j | Lit particles: `Appearance::lit` (Bevy's PBR light of a matte sheet, both sides, environment included); SFX-130 | done 2026-11-01 (dac84f5) |
| SE2k | Six-way lighting (user 2026-11-01: "lets be able to use both options", own bake and EmberGen, documented): `Appearance::rounded` (lit as balls, SFX-131), the `six_way` look with `Appearance::texture2` (SFX-132, SFX-133), effects' `RenderLayers` on their draws (SFX-134), `bake --six-way` (SFX-135); particle lighting seen along its normal (view-independent diffuse); guide `docs/six-way.md` | done 2026-11-01 (`just check` 420/420, `just test-gpu` 225/225; screenshots in `screenshots/se2k/`, not committed) |
| SE2n | The particle spreadsheet (user's pick from the research, after Niagara's debugger): `RenderBatch::rows` and `ParticleRow` in the core (SFX-136), `ctl particles` sorted and paged (SFX-137), the Particles window with pause and step (`N`, `--particles`, `view particles`, SFX-138) | done 2026-11-01 (`just check` 425/425, `just test-gpu` 229/229; screenshot `screenshots/se2k/particles_window.png`) |
| SE2o | Timeline scrubbing (user's pick from the research): `simple_effects::Timeline` (seek = play from the latest snapshot, bit for bit as from the start, SFX-139), the editor's seek (Effect window slider, `ctl seek`, `seek` action; per-copy timelines, the motion path's clock follows, applied after the frame's update, SFX-140) | done 2026-11-01 (`just check` 428/428, `just test-gpu` 231/231) |
| SE2p | Child emitters (user's pick from the research, after Niagara's event handlers; CPU, deterministic): `EmitterDef::trigger` (`Trigger { parent, event: Birth/Death/Every { interval }, count }`), spawned after every emitter's step in list order, the parent particle's velocity inherited through `inherit_velocity`, chains through births, capacity-bounded; parameters `<e>.trigger*`, validation, renames and removals followed (SFX-141). Covers SE4's child effects within one effect; mesh particles, events out to Bevy and physics proxies remain in SE4 | done 2026-11-01 (`just check` 435/435, `just test-gpu` 231/231) |
| SE2l | Small additions from the bevy_hanabi comparison (user 2026-11-01: "put the cheap ones on the list"): `Facing::Axis { normal, local }` (quads lying in a fixed plane of the world or the effect: shockwave rings, ground decals; the plane's world normal in the particle buffer's header, SFX-142) and `Appearance::screen_size` (sizes in pixels, the same at any distance, SFX-143) | done 2026-11-01 (`just check` 439/439; GPU tests 439/439 at 4 threads: the full parallel `just test-gpu` segfaulted in unrelated tests while the machine ran at load 30, passing alone) |
| SE2q | Two features the Freelancer port's effects need (its D-266, FX2c: the jump holes' turning vortex, a shield of quads tiling a sphere; the user's call: look right on Bevy and this library, not alchemy's exact arithmetic): `EmitterDef::space` (`Space::World`, the default, or `Space::Local`: particles simulated in the instance's frame, their fields acting there, nothing inherited, packed through the instance's current transform so they turn and move with it; children's events taken across spaces; lights on their packed positions; SFX-144) and `Facing::Perp { viewing_angle_fade }` (quads across the velocity with a per-particle axis born from the velocity and `+Y`/`+Z` and carried step to step so it never flips, one more `vec4` per particle in the batch (`BatchLayout::axis`, `RenderBatch::axis`), facing 4 in the shader, an optional fade as a quad turns edge-on; SFX-145); a change of either restarts the instance (`same_layout`) | done 2026-11-05 (`just check` 451/451; GPU tests of `bevy_simple_effects` and the editor 234/234 at 4 threads) |
| SE7 | Simulation on the GPU (user request 2026-11-15: "does not use gpu particles for smokes and stuff ... review it and fix/enhance the lib itself"; the port's D-269). **Review:** drawing was already on the GPU (quads built in the vertex shader from a storage buffer), but every particle was stepped, aged and packed on one CPU thread each frame: 40 ns (no fields) to 170 ns (curl noise) a particle, so 100 000 smoke particles took 17 ms (`cargo run --release -p simple_effects --example bench`); the instances were updated one after the other; every draw is drawn whether in view or not. **Built:** `EmitterDef::simulation` (`Cpu` default, `Gpu`; parameter `<emitter>.simulation`), `simple_effects::gpu` (what keeps an emitter on the CPU, slots, spawn records, tables of the per-particle properties, the step's numbers; the births are bit for bit the CPU's), `EffectInstance::set_gpu`/`gpu_frame`; the adapter's compute pass (`simulate.wesl`, a port of `field::act`, `step_particles` and the packing; `compat/simulate.rs`: pipeline, per-draw buffers, the pass before the cameras; `gpu.rs`: `EffectsGpu`, `GpuDraw`, `GpuSimulationReady`, `SimpleEffectsPlugin::gpu_simulation`), the looks, facings and custom channels unchanged (the pass writes the same particle buffer); an emitter that needs its particles on the CPU (ribbon, a light or child emitter following them, custom field, glow wave, tints) and any app without a backend (headless, no compute shaders) run on the CPU as before; instances update on Bevy's task pool; the effect `smoke_plume` (18 000 particles, a file in the effects directory) and the example `gpu_smoke` (`--particles N`, `--cpu`, `--size S`, `--screenshot`); Bevy 0.20.1 (the vendored `bevy_render` patch removed); SFX-146..SFX-151, SFX-018 amended | done 2026-11-16 (`just check` 484/484, `just test-gpu` 248/248 after the independent review's fixes; see [the review](#se7-review-and-numbers)) |
| SE8 | Near-camera fade and live-sized draws (the Freelancer port's request 2026-11-17: flying through a station's smoke column, ~100 alpha-blended puffs 30 m wide, cost +18 ms a frame at 1080p and +45 ms at 2880 × 1620, all fill rate). **Built:** `Appearance::near_fade: NearFade { start, length }` (in particle sizes of view depth; default `(0, 0)` off; RON `near_fade: (start: 1.0, length: 1.0)`; parameters `<emitter>.near_fade.start` and `.length`; `simple_effects::near_fade`), applied in the vertex shader of every draw (CPU and GPU emitters, every facing and look): the colour's alpha times the fade, a quad faded to 0 collapsed (no fragments); fragments that add nothing to the image discarded in the base and look shaders (`simple_effects::fragment_adds`, WGSL `particle_adds`); a draw's mesh sized by its live particles (`DrawnQuads`, `simple_effects::drawn_quads`: a power of two of at least 64, grown at once, shrunk below a quarter) instead of its capacity, its buffer made uninitialized (no CPU copy until written; the per-frame upload was already header + live particles only); `gpu_smoke` `--width/--height/--inside/--near-fade/--sparse`; SFX-152..SFX-154, SFX-019 amended. **Measured** (`gpu_smoke`, release, M-series GPU): `smoke_plume` (18 000 puffs) with the camera inside, 1920 × 1080: 92.5 ms before, 78.4 ms after (discard alone), 27.5 ms with `near_fade (1, 1)`; 2880 × 1620: 206.8 / 175.4 / 60.0 ms; 120 puffs 12× as big, from outside: 8.8 → 2.4 ms (1080p), 18.7 → 3.3 ms; 50 CPU emitters of capacity 10 000 with ~30 live: 0.95 ms → 0.51 ms over an empty scene | done 2026-11-17 |
| SE8b | Draws sorted at their effect's place in a fixed order (the Freelancer port's D-338: after SE8 its two-run exhaust image differed by ~4 px in one run in three). **Cause:** a draw entity sat at the world's origin with the identity transform and Bevy sorts a transparent draw at its mesh's bounds' centre, `(0, 0, (quads − 1)/2)` for a quad mesh; once SE8 gave small draws one shared 64-quad mesh, the draws of different effects (and emitters of one index) sorted at exactly the same distance, and Bevy breaks such ties by the order of its retained phase, which follows its entity hash sets (other entity ids, another order). **Built:** `quad_mesh` bounded around its origin (one unindexed vertex at `−(quads − 1)`), each draw placed at its effect's translation after propagation (`place_draws`), an effect sort slot by the order effects are made (`EFFECT_ORDER_STEP` 1e-2, `EFFECT_SLOTS` 16, the later over the earlier); SFX-155. Tests: the same frames whatever the entity ids while meshes grow and shrink (60 repeated runs, 0 differing), effects at two places by distance, at one place by the order made, the mesh's bounds. `gpu_smoke` A/B against SE8 on the same (loaded) machine: inside 1080p 39.7-40.1 vs 39.9-41.9 ms, 2880 × 1620 87.0 vs 87.5-88.7 ms, 50 sparse emitters +0.6 vs +0.4-0.5 ms over none | done 2026-11-17 |
| SE9 | Velocity quads along the world velocity (the Freelancer port's TL2: alchemy's rect appearance lies along the particle's world velocity, so the trade lane's tunnel rects seen end-on are slivers, not screen-filling quads). **Built:** `Appearance::velocity_axis: VelocityAxis { world, anchor: VelocityAnchor::{Centre, Tail}, end_on_fade: Option<EndOnFade { cull, fade, scale }> }` (default the old velocity facing, left out of files), `simple_effects::velocity_quad` (the vertex shader's quad, CPU and GPU draws), `EndOnFade::from_degrees`/`default()` (10°, 30°), `VELOCITY_TINY`; parameters `<emitter>.velocity_axis.world`, `.anchor`, `.end_on_fade`, `.end_on_fade.{cull, fade, scale}` with docs; codegen; SFX-156..SFX-158. Tests: the quad's geometry, foreshortening, anchors and fade window (core), the RON form, the parameters, a GPU image test (end-on slivers 244 px vs 868 for the projected axis, all culled with the fade, side-on the same as the projected axis, the tail anchor shifted forward) | done 2026-11-17 |
| SE2r | A curve of curves loops its outer value (user request 2026-11-20 for the `meteor` effect: "add curve so the colors and size iterates a bit"): `Curve2::with_outer_loops(before, after)` (`Clamp` default, `Repeat`, `PingPong`; `RepeatOffset`/`Extrapolate` refused by `param::validate`), the outer value mapped into the outer keys by SFX-052's loop arithmetic (now one function, `curve::loop_into`, that `Curve::wrap` shares, bit for bit as before) before `eval`, `weights` and `nearest`, so an outer `NodeAge` cycles between inner curves over the effect's time on the CPU and in the GPU tables; parameters `<path>.outer_before`/`.outer_after` (`OUTER_LOOPS`) with docs; RON `{curves, blend, outer_before, outer_after}` (left out when `Clamp`: old files read and write as before), Rust `.with_outer_loops(…)`; the curve editor's `outer before`/`outer after` selectors and `ctl curve … get`; SFX-159, SFX-160 | done 2026-11-20 (`just check` 511/511, `just test-gpu` 257/257; independent review PASS with fixes: the spec's test path, file-level and NaN/equal-key tests added. Open: `outer_loop_index` reports an unvalidated Rust-built `RepeatOffset` as `clamp`, harmless since files are validated) |
| SE2s | The editor's toolbar and dock with tabs (user requests 2026-11-21: "the emitter management is really hard to configure", the base settings as a toolbar, the emitters at the bottom with room, an indicator where a hovered emitter is; then no side panels, tabs in the dock, the frame time beside the FPS updated every 0.5 s, the wheel over a panel not zooming). **Built:** the floating Effect and View windows replaced by a **toolbar** (effect, file, history, playback, seek, Simple/Advanced, scene, fps cap, FPS with frame time held for `STATS_EVERY` = 0.5 s, particles, draws) and a resizable **dock** under the 3D view with the tabs Emitters (rows with on/off, solo, live/capacity, edit; the selected one's moves and the new emitter row; its name and description on one line and its settings, Advanced groups in columns), Effect (files; file actions and texts; inputs and the effect-wide controls or own parameters) and View, in plain columns (no nested panels); each part an AccessKit `Window` node named by its title; the 3D camera's viewport is what the panels leave (a windowed editor's panels draw on their own egui camera; offscreen runs unchanged); the pointer outside the view is the panels' (the wheel scrolls them). Hovering an emitter's row (`HoverEmitter`, view state, also `ctl act {"hover_emitter":i}`) draws `gizmos::highlight` (its shape and axis, a cross at its origin, its live particles' box) in magenta and its name at its projected origin. `DockTab`/`SetDockTab`, `ctl view dock_tab=…`; SFX-161, SFX-162. The UI tests moved to the panels (the Advanced and Simple checks per page: the Effect tab and each emitter selected) | done 2026-11-21 (`just check` 516/516, `just test-gpu` 262/262; independent review PASS with fixes: egui's pass ordered before `CameraUpdateSystems` (no frame with a stale aspect), the highlight only while the Emitters tab and the windows show and never in a viewport screenshot, the hover dropped when the emitters change, the description multiline again, `viewport_for`/`over_panels` pure and tested, the Advanced check refusing another page's rows, docs. Open: the hovered name's label is drawn by the shell and not tested itself (its origin is, through `gizmos::highlight`)) |
| FX2a | The level of detail as a curve and a live cap over time (FX2 gaps 5 and 3; user 2026-11-21: "go until SE3"): `EmitterDef::lod_scale` (the factor on the rate's, distance's, bursts' and child events' counts, a property usually over `Lod`, in place of the clamped LOD) and `EmitterDef::max_live` (an update emits at most `trunc(cap − live)`, bursts and children too), both opt-in and left out of files; parameters `<e>.lod_scale`/`.max_live` (toggles starting as the identity) and `.value` properties (curve editor too), docs, RON, Rust (`opt_prop`); tested against a transcription of `UpdateEmitter`'s count (`alchemy.rs`); SFX-163, SFX-164 | done 2026-11-21 (`just check` 526/526, `just test-gpu` 262/262; independent review PASS with fixes: tests added for child events, bursts and per-distance under the factor and the cap, a GPU emitter's cap, a constant in the Rust snippet; a cap of `+inf` is no cap) |
| FX2b | Shape and field numbers over time (FX2 gap 13): `EmitterDef::animate: Vec<Animate { path, value }>`, each driving one number of the emitter's shape or fields (`animate::animatable`: a `Float`/`Int` parameter under `shape.` or `fields[`, not a key) by a property; each update runs on a copy with the values set (`animate::apply`, pure; emission, CPU fields, the GPU step and child emitters), the definition never changes; parameters `<e>.animate` (length; a new one drives the first number at its value; range 0 with nothing to drive) and `.animate[i].value`, docs, RON, Rust; the path typed in the dock or `ctl text E.animate[I].path PATH` (checked, undoable); SFX-165, SFX-166 | done 2026-11-21 (`just check` 537/537, `just test-gpu` 265/265; independent review PASS with fixes: the GPU tables built anew while an animation drives a field's number, the copy made once per update, `param::set` drops animations whose number an edit takes away, the text fields under the on/off, a `ctl text` test. Open: an emitter-shaped light layer (SFX-041) reads the unanimated shape) |
| FX2c | An emitter's orientation and its fields' frame (FX2 gaps 6, 7): `EmitterDef::orientation` (Euler XYZ degrees: the shape's samples turned about the emitter's origin; zero bit for bit as before; the editor's shape gizmo turns too) and `EmitterDef::field_space` (`World`, or `Effect`: gravity and wind turned by the instance's rotation each update, CPU and GPU through the update's copy, `animate::for_update`); `offset.*`/`orientation.*` animatable; parameters, docs, RON, Rust; SFX-167, SFX-168 | done 2026-11-21 (`just check` 543/543, `just test-gpu` 266/266; independent review PASS with fixes: tests for the Euler order with two axes and for an animated gravity turned after it is set, the gravity and wind gizmos turn with the effect's frame, spec wording. Open: an emitter-shaped light layer (SFX-041) keeps the unturned shape) |
| FX2d | Alchemy's emission arithmetic (FX2 gaps 1, 2, 4) as `EmitterDef::emission: Alchemy` (default `Carry`): the count from the time since the last emit (`trunc(elapsed·rate)`, the fraction dropped), the bursts' firings in `[last_emit, age]` as keys in it (before the LOD factor), the carried LOD fraction, the zero-frequency settle, `last_emit` advanced only on an emit; the particles spread over the elapsed time and back along the path to the last emit's place, inheriting the mean velocity since then and moved ahead by their shape's velocity alone; local emitters neither offset nor inherit; parameters, docs, RON, Rust; tested update by update against a transcription of `UpdateEmitter`; SFX-169, SFX-170 | done 2026-11-21 (`just check` 553/553, `just test-gpu` 268/268 (earlier, 267 on a rerun: the first run had one GPU test fail under load, not reproduced; independent review PASS with fixes: a steady stream is no flash, a live mode switch and a re-enabled emitter count from then, the first update sets the last place, local emitters inherit in their frame, the key walk starts at the last emit, no keys past the duration, alchemy's negative counts, eight more tests) |
| FX2e | The dust field and alchemy's spawn-time kill (FX2 gaps 10, 14; gap 12 recorded as covered by FX2b animations): `Field::Dust { center, radius }` (outside the sphere a particle dies, inside its age becomes `10·height·fade`, `field::dust_age` pure and tested against a transcription of `FLDustField::ApplyFieldToVel`; CPU only; kind `dust` appended to the field kinds; the editor draws its sphere) and an `Alchemy` emitter not spawning a particle of a life below 0.01 s, where a kill region removes it, or one a dust field kills or ages past its life (its random draws taken all the same); SFX-171, SFX-172 | done 2026-11-21 (`just check` 563/563, `just test-gpu` 268/268; independent review PASS with fixes: the dust field acts before the move and ends at its age + dt as alchemy, the last of several dust fields decides, the spawn check refuses dust ages past the life and uses the guarded inverse, the shortest life compared in f64, five more tests, docs) |
| SE2m | 2D: effects drawn by a `Camera2d` (particles in the XY plane, sorted with sprites) | proposed |
| SE3 | Ribbons and trails, building on SE2h's `Facing::Ribbon { max_link }` (SFX-123). **Built:** the input `Input::Strip` (a ribbon joint's place along its band, 0 at the source to 1 at the tail by length, each run broken by `max_link` by itself; `ribbon::strip`; size, colour and custom channels along the band; other emitters read 0; a ribbon batch carries `(s, d)` in the extra `vec4` a perp facing uses for its axis, `Facing::has_extra`; SFX-183); `EmitterDef::strip: Strip { Particles, Trail { length, spacing }, Beam { to, segments } }` (a trail records the emitter's origin every `spacing` units for `length` seconds, at most its capacity, and ends at its current origin so it stays attached; a beam is `segments + 1` joints from the emitter to `to`, animatable (FX2b); neither emits particles; parameters, doc, codegen, RON; SFX-184); `Appearance::ribbon_uv: RibbonUv { Profile, Stretch, Tile { per_unit } }` (`ribbon::uv_v`, the vertex shader reads the joint's place, `ParticleParams::ribbon_uv/ribbon_tile`; SFX-185). This is the port's gap 11: a beam whose end follows a field node (animate or set `strip.to`). Tests: places along a band and its breaks, the uv modes, a trail following a moving emitter, forgetting after its length, held to its capacity and cleared when switched off, a beam between two points with size and colour along it and an animated end, particle ribbons carrying their places, the parameters, files and code, and a GPU image test (a beam's profile even along it, stretched once peaking in its middle). Ribbons stay on the CPU. The effect `spirit_ribbons` shows them (three trails braiding around a glowing heart, their emitters' offsets animated along looping curves) | done 2026-11-21 (`just check` 598/598, `just test-gpu` 275/275; independent review PASS with fixes: no beam below a capacity of 2, each trail record keeps its own seed, records cleared whenever the emitter is not a trail, no triggered particles into a trail or beam, codegen's appearance default with `ribbon_uv` and `resolution`, the gaps of an emitter without particles written into SFX-184; tests for capacity, seeds, mode switches, a local trail, a seek, channels before the place, layout switches and the input choice) |
| SE4 | Mesh particles, child effects (sub-emitters on birth/death/time) and events out of the core (particle died, burst fired) as Bevy messages; also the user's **physics proxies** (2026-10-28): one physics-aware particle (an optional `avian` feature in the adapter: a body or a ray/shape query) carries a child emitter whose particles live in its local space, so a cloud of particles collides for one query; measure it as an optimisation **Split 2026-11-22:** SE4a (events out as Bevy messages), SE4b (whole effects spawned at particle events), SE4c (mesh particles), SE4d (physics proxies with an optional `avian` feature; the user's decision first) | split |
| SE4a | Particle events out of the effect (user 2026-11-22: "continue"). **Built:** `EmitterDef::events: EmitterEvents { birth, death, burst }` (off by default, left out of files; toggles `<e>.events.*` with docs; codegen); `EffectInstance::events()`: this update's `ParticleEvent { emitter, kind: Birth/Death/Burst { burst, count }, position, velocity, seed }` in the world, per emitter its deaths (age ≥ lifetime after the step: lifetimes, kill regions, planes, dust), its bursts' firings (the count emitted, 0 when full; at the emitter's origin through the instance) and its births, then each child's births; GPU emitters (and GPU children, their first update included) report bursts only, alchemy no bursts, trails and beams none; events never change the particles (SFX-189). The adapter writes them as the message `ParticleEventMessage { effect, emitter, name, event }` after the update (SFX-190). Tests: the burst's firing, births and later deaths with seeds and places, only the switched-on kinds, a full pool's firing, the order with a child, local emitters in the world, the burst origin with an offset, orientation and a scaled turned instance (world and local), kill-region deaths, trails, beams, GPU emitters and GPU children, alchemy, bit-identical particles with events on, the parameters in files and code, the messages headless (order, frames, none without events); a mutation of the GPU child guard fails a test. Open: each message clones the emitter's name; in the editor a seek to 0 can lose the first frame's events (the zero step after a seek runs after the messages are sent) | done 2026-11-22 (`just check` 631/631, `just test-gpu` 285/285; independent review FAIL, fixed: a GPU child reported its first update's births, `events()` took `batches()`'s doc; tests for kill deaths, the burst origin, trails, beams and GPU children; the event buffer reused; spec: removals that are not deaths) |
| SE4b | Effects spawned at particle events (SFX-191, SFX-192). **Built:** `EmitterDef::spawn_effects: Vec<EffectSpawn { on: Birth/Death/Burst, effect, every, limit }>` (empty by default, left out of files; every field may be left out of a rule; parameters `<e>.spawn_effects` (a list of at most 8), `.on`, `.every`, `.limit` with docs; the name is text, `ctl text E.spawn_effects[I].effect NAME`, refused unless an effect the editor knows or empty; codegen); `EffectInstance::effect_spawns()`: each update's `EffectSpawnRequest { emitter, rule, effect, position, velocity, seed }` from the emitter's events of the rule's kind (gathered for the rules whether or not `events` reports them; `events()` keeps only the reported kinds), every `every`th since the start or the rules' last change, at most `limit` an update, the seed a hash of the event's, the instance's, the emitter's and the rule's; never changing the particles. The adapter (`spawns.rs`): each request becomes `(ParticleEffect, Transform, DespawnWhenFinished, EffectDepth)` after the event messages, not past `MAX_SPAWN_DEPTH` (4), for an unknown or empty name, an effect without a duration, or while `MAX_SPAWNED_EFFECTS` (256) spawned effects live; `DespawnWhenFinished` despawns an effect (draws and lights with it) once finished. Tests: requests at deaths and bursts in order and place, `every` across updates and `limit`, empty names and a limit of 0, determinism and unchanged particles, parameters, files (fields left out) and code, burst seeds by instance and emitter, reported kinds kept while rules gather others, a child's births for its rule, a live edit counting afresh; headless: puffs spawned where particles die and removed when finished, a self-spawning chain stopping at depth 4, unknown names, no effect without a duration, the cap holding a self-spawning swarm; `ctl text` of a rule's effect (known, unknown, missing rule, undo). Open: `is_finished` does not wait for a trail's or beam's joints (a spawned trail vanishes at the end of its duration); a GPU emitter's birth and death rules make no requests (SFX-189's limit; the editor does not warn); the editor's restart leaves spawned effects of its app alive, and renaming an effect leaves rules naming its old name | done 2026-11-22 (`just check` 643/643, `just test-gpu` 289/289; independent review PASS with fixes: burst spawns had the same seed in every instance and emitter, spawned effects could multiply without bound (now only effects with a duration, at most 256 alive), counts followed a rule's index across live edits (now afresh), a rule's name may be left out of a file; tests for each and for the reported kinds) |
| SE4c | Mesh particles (user 2026-11-22: "yes mesh particles"; SFX-193..SFX-195). **Built:** `Appearance::mesh: Option<ParticleMesh { shape: Cube/Sphere/Tetrahedron/Shard/Asset, path, scale, orient: Tumble/Velocity/Upright, roughness, metallic, emissive, opaque }>` (left out of files when `None`, every field optional; parameters `<e>.mesh` (structural toggle), `.shape` (structural), `.orient`, `.scale`, `.roughness`, `.metallic`, `.emissive`, `.opaque` with docs; codegen; validation: not with a ribbon facing, scale above 0; the path is text, `ctl text E.mesh.path`, refused without a mesh). Core (`mesh_particle`): `tumble_axis(seed)`, `mesh_rotation`, `mesh_vertex`, the built-in shapes' extents and `particle_reach`: the CPU and GPU emitter boxes hold every vertex, an asset mesh's emitter is unbounded; opaque meshes are not sorted. Adapter (`mesh_particles.rs`, `mesh_particle.wesl`): a mesh draw copies its source mesh once per particle slot (`replicate`, `ATTRIBUTE_PARTICLE_INDEX`, at most 2²² vertices, `copies_within`), built-ins from Bevy's `Cuboid` and ico `Sphere` and hand-made flat tetrahedron and shard, assets through the asset server (drawn once loaded, copied anew when modified, dropped when removed or unused); `MeshParticleMaterial` (bindings 90..92) places each copy as `mesh_vertex` and lights it with Bevy's PBR (`apply_pbr_lighting`, fog and tone mapping), opaque or blended as the emitter's blend; CPU and GPU emitters alike; resolution forced to full; `draws_fit` rebuilds the draws for another mesh source. `assets/meshes/pyramid.gltf` (hand-made) is the asset test mesh. Tests: definition, files, parameters, code, validation; rotations and the tumble axis by hand; a vertex by hand; extents; every vertex in the emitter's box (all shapes, orientations, scales, local and world space, a moved, turned, scaled instance); asset unbounded; opaque unsorted; built-in meshes within their extents and wound outward; copies and their indices; the cap; draws rebuilt or materials remade; GPU: each drawn particle's pixels match the box the core's `mesh_vertex` projects to (cube tumbling, bar upright, shard along its velocity; CPU and GPU emitters), the asset pyramid once loaded, opaque hides the wall and blended lets it through, the glow fading with alpha once, the face toward a sun lit and the far one dark; `ctl text` of the path with undo; the editor's wiring knows a mesh rebuilds the draws. Open: one copy per particle slot instead of instancing (the cap bounds the memory; a large asset mesh draws fewer particles); mesh particles cast no shadows and are not in the depth prepass (no SSAO, soft-particle depth or motion vectors for them); fog applies to meshes but not to quad looks; back faces are culled, so open or double-sided asset meshes show holes; an asset shape without a path warns once per draw but is not a validation error; the copies of a built-in shape at each power of two stay for the app's life | done 2026-11-22 (`just check` 666/666, `just test-gpu` 300/300; independent review: 1 defect fixed (a blended mesh's glow faded with alpha squared; the test, on an HDR camera since without one Bevy tone maps each draw before blending, fails before the fix), fixes: copies capped at 2²² vertices, no panic on a render-world-only source, copies of removed or unused sources dropped, a built-in shape's path no longer rebuilds the draws, a warning for an asset without a path; tests added for lighting, the cap, and bounds in local space and under a transformed instance; spec: no UVs, shadows received) |
| SE4c+ | The editor's point-lit scene, varied rock meshes and `rock_impact` (user 2026-11-22: "an extra scene that is lit from one point … one prime-example for a mesh particle", then "the rocks are too uniform and the light from the sparks is not showing up on them. can we give the things a material?", choosing a procedural rock). **Built:** `SceneView::Point` (`--scene point`, `view scene=point`, the toolbar, `V` cycles wire, PBR, point): a matte floor at the effect's origin and a wall, one shadow-casting point light at `POINT_LIGHT_AT` with a bulb, no environment light, the ambient light dimmed while shown and the app's restored after (SFX-196). `ParticleMesh::scale_jitter`, `shade_jitter`: each particle's own axis factors and shade from its seed (`mesh_variation`; the reach grows with it; SFX-197). `ParticleMesh::rock: Option<RockSurface { scale, contrast, bumps }>`: two octaves of the core's gradient noise in the mesh's own frame, offset per particle (`rock_offset`), mottle the colour and bump the normals (`rock_surface`, mirrored in `mesh_particle.wesl`; SFX-198); parameters, docs, codegen. `assets/effects/rock_impact.effect.ron`: a 3-second impact (flash with a light, varied rock chunks and pebbles with rock surfaces bouncing on the ground, glowing shards, every second one carrying a small light, lit sorted dust; controls size, debris, heat, dust), tuned in the point scene. Tests: the scene's flag, toggle cycle, entities, light and ambient (headless) and its lit floor (GPU); variation by its formula, within its range and in the emitter's box; the rock surface by its formula, flat at zero, unit normals, shades in range; parameters, files and code; GPU: a varied cube drawn where the core places it, the drawn rock pattern rank-correlated with the core's shade. Open: mesh particles still cast no shadows (the rocks on the floor); bounced rocks keep spinning as they slide | done 2026-11-22 (`just check` 674/674, `just test-gpu` 304/304) |
| SE5 | Sorting: back-to-front per emitter for alpha blend; only where blended particles of one emitter overlap, draws are already sorted (SE8b). Soft particles are done (SE2h, `Appearance::soft`); culling moved to SE10. **Split 2026-11-22:** SE5a (CPU emitters), SE5b (GPU emitters) | done 2026-11-22 (as SE5a, SE5b) |
| SE5a | Back-to-front sorting of CPU emitters (user 2026-11-22: "continue"). **Built:** `Appearance::sort: ParticleSort { Off, BackToFront }` (default off, left out of files; parameter `<e>.sort` with its doc; codegen); `simple_effects::sort`: `order(batch, view)` (keys: squared distance from the eye for a perspective `SortView`, depth along forward for an orthographic one; descending, ties by index, `total_cmp`), `sorted` (whole particles moved, count, layout, bounds kept), `wants` (on and not a ribbon); the effect's own batches stay in the pool's order (SFX-186). The adapter (`sorting.rs`, SFX-187): one camera a frame, the active one marked `ParticleSortCamera`, else the active `Camera3d` of the highest order (`pick_sort_camera`, `camera_sort_view`, resource `ParticleSortView`, `pick_sort_view` before `upload_batches`), which writes a sorting draw's batch back to front and sets its `DrawSorted`. Tests: orders for both views, ties and NaN, whole particles for every layout, a property test (a permutation with keys descending), the option in files and code, the effect's batches unchanged, the camera choice and the view following it headless, a GPU image test (two overlapping alpha particles, the nearer drawn over the farther only when sorted, perspective and orthographic), the appearance wiring test's fingerprint with `DrawSorted`, NaN keys of either sign and from infinities, the upload's `DrawSorted` by emitter and without a camera. Open: one sort camera for all views; GPU emitters unsorted until SE5b | done 2026-11-22 (`just check` 612/612, `just test-gpu` 280/280; independent review FAIL, fixed: a NaN key made the positive NaN whatever its sign (a negative NaN or `inf·0` in an orthographic view was drawn last, platform-dependent), the spec's claim of an inert mark replaced by the parameter's doc saying GPU emitters are not sorted yet, an upload test (a ribbon and a draw without a camera not sorted), an unstable sort with the index tie-break and one copy less, README: mark the main camera when a render-to-texture camera has a higher order. Open: `ParticleSortView` not reflected (the core's `SortView` has no `Reflect`); toggling `sort` remakes the draw's material (harmless)) |
| SE5b | Back-to-front sorting of GPU emitters (SFX-188). **Built:** a GPU emitter that sorts (SFX-186) with a sort view (SFX-187) packs its step and spawns into a scratch buffer of the draw's size; `sort.wesl` then gives each drawn slot `(key_bits(key), slot)` (a dead slot `DEAD_KEY_BITS` = 1 below every key, padding 0 up to `bitonic_size(drawn)`), runs the bitonic network (`bitonic_stages(n)`: one dispatch per stage, `(j, k)` from a dynamic uniform; one stage buffer shared by all draws, grown for the largest `n`, a smaller network using its first stages) and gathers the header and each slot's particle into the draw's buffer in that order; the core holds the arithmetic the shader mirrors (`key_bits`, `bitonic_stage_count`, `bitonic_pass`, `bitonic_sort`). The step and spawn run once their pipelines compile; until the sort's do, frames pack unsorted. A GPU draw's `DrawSorted` follows its frame. Tests: key bits order as `total_cmp` with NaN positive, the stages by prefix, a property test (the network sorts as the pairs sort and as `sort::order`), readbacks (perspective, orthographic, a perp facing with a channel: the CPU twin's live particles, each bit for bit the unsorted run's particle of its slot, in the core's exact order by key bits then slot, the empty slots after), an emitter not sorting in its slots' order, two sorting emitters of different sizes sharing the stages with one of equal keys (by slot), sorting toggled off and on by the parameter and the camera switched off (the slots' order); a mutation of the shader's tie-break fails it. Open: one dispatch per stage in global memory (`m(m+1)/2 + 2` dispatches for `n = 2^m`: 138 at 65 536); a shared-memory kernel for the stages with `j ≤ 128` is the next step; a NaN or infinite position is pinned on the CPU only | done 2026-11-22 (`just check` 618/618, `just test-gpu` 283/283; independent review FAIL on missing tests only, fixed: tests for toggles, a missing view, shared stages and ties by slot, the exact order; dead slots below `−∞` (`DEAD_KEY_BITS`) instead of a constant `−∞` bitcast a later naga could reject; the simulation no longer waits for the sort's pipelines; the stage count without allocating; spec wording) |
| SE10 | Culling bounds (research 2026-11-20; SE7's first follow-up). **Built:** `quad_reach(facing, size, speed)` (how far the vertex stage places a quad's corners: squares `s·√2/2`, velocity quads `|s·(1 + stretch·speed)| + s/2`, ribbons `s/2`, SFX-173); a CPU emitter's `RenderBatch::bounds` is the box of its quads (amending SFX-014's half size, SFX-174); a GPU emitter's from its slots, which now keep each particle's spawn place, speed and age at spawn: `o ± (S·t + G·t² + reach)` with the wind and gravity of its air and gravity fields and the largest size of its size table (`gpu::Reach`, `Slots::bounds`, a `Local` emitter's box through the instance's transform, SFX-175); `RenderBatch::unbounded` for sizes in pixels and, on the GPU, fields without a speed limit (radial, vortex, noise, jitter, plane, custom, negative drag) or animated fields. The adapter: `EmitterDraw` requires `NoAutoAabb`, `bound_draws` (in `Upload`, now before `VisibilitySystems::CheckVisibility`) gives each draw its box as its `Aabb` at its place, an empty one without particles, `NoFrustumCulling` only when unbounded (SFX-176). Tests: corners vs reach for 4000 random particles and facings, CPU boxes holding every quad (world, local, moving and scaled instances), GPU boxes holding the CPU twin's quads (world, local, alchemy, kill, no fields, varying frame times), the unbounded cases, the adapter's components headless, and a GPU test (flames and GPU sprays behind the camera not visible, in front visible and drawn). Open: GPU emitters with planes and pushing fields stay unculled | done 2026-11-21 (`just check` 573/573, `just test-gpu` 271/271; independent review FAIL, fixed: gravity times the response jitter, a local emitter's quads grown in world units after its travel box is transformed (a small instance), slots made stale by a live edit of the fields until they are free; three more tests; custom vertex shaders noted) |
| SE11 | Low-resolution particle pass (research 2026-11-20: NVIDIA's *High-Speed, Off-Screen Particles*, GPU Gems 3 ch. 23). **Built:** `Appearance::resolution: Resolution { Full, Half, Quarter }` (default full, left out of files; parameter `<e>.resolution` with its doc; codegen; SFX-177); `simple_effects::low_res` (`low_res_depth`: a texel's depth the farthest of its block; `upsample_weights`: bilinear on flat depth, the nearest texel's depth at an edge, `LOW_RES_EDGE` 0.1; SFX-178); the adapter (`compat/low_res.rs`, `low_res.wesl`, SFX-179): each draw carries `DrawResolution` into the render world; after Bevy batches a camera's transparent phase, the items of half or quarter draws are copied into a phase per divisor and their batch range emptied (Bevy's transparent pass skips them; the next frame's batching restores them); a `Core3d` system after `main_transparent_pass_3d` takes the prepass depth down into the pass's depth target, draws the items there with the camera's own pipelines and composites the target over the main texture (premultiplied, edge-aware upsample) before post-processing; only cameras with a `DepthPrepass` and `Msaa::Off` (others draw at full size). Soft and lit particles read the scene's depth and light clusters at their full-size pixel (`particle_frag`, from the world position). `gpu_smoke --resolution`. **Measured** (`gpu_smoke`, release, M1 Pro, 18 000 puffs): camera inside at 1920 x 1080: 89.1 ms full (121 ms with the default 4x MSAA), 24.3 ms half, 8.2 ms quarter; from outside at 1280 x 720: 8.1 / 4.8 / 3.2 ms; screenshots alike (screenshots/se11). Tests: the option, the depth and weights (core), a GPU image test (half and quarter close to full, mean difference under 3 and 5 of 255, a wall in front unchanged to its edge, a camera without a prepass drawing it at full size bit for bit), the appearance wiring test (the draw's resolution reaches the render world). Open: low-resolution draws come after the camera's full-size transparent draws (sparks behind smoke are drawn over it); MSAA cameras draw at full size; quarter layers over half ones; thin foreground objects can let smoke through | done 2026-11-21 (`just check` 578/578, `just test-gpu` 273/273; independent review PASS with fixes: cameras with a viewport (the shaders' origin, the composite's viewport), the `six_way` look's light clusters, items kept in the camera's pass until the pipelines are ready, an exact viewport for sizes that do not divide, batched items left alone; a GPU test of every blend, a viewport camera and MSAA; the limits written into SFX-179) |
| SE12 | Stateless emitters (research 2026-11-20, after Niagara's lightweight emitters). **Built:** `EmitterDef::motion: Motion { Stepped, Closed }` (default stepped, left out of files; parameter `<e>.motion` with its doc; codegen; SFX-180); `simple_effects::closed`: `Pull` (`K` = drags' k + airs' rates, gravity scaled by the response, `Σ rate·wind`), `flow` (the exact solution of `dv/dt = A − K·v` in a stable form, `v' = v·e^{−x} + A·t·φ(x)`, `p' = p + v·t·φ(x) + A·t²·h(x)`, `phi_h` by series below `x = 0.01`), `state_at` (a particle at any age from its birth state, SFX-181), `unsupported`/`is_closed` (gravity, drag ≥ 0, air of a constant rate, planes, kill regions and dust fields, none animated; otherwise it moves stepped). A closed particle moves by the flow each update (and over its age when born mid-update, alchemy's own part too); planes, kill regions and dust act after it. On the GPU the step carries the pull and a flag and `simulate.wesl` uses the same flow; slots keep their spawn velocity and seed, so a closed GPU emitter's culling box is exact (each particle's flowed place grown by its quad, SFX-182). Not done: the timeline's seek stays a replay from snapshots (already bit for bit; the emission is still stateful), noise by age. Tests: the flow solves its equation and composes (steps of any length agree), one burst stepped by 1/30, 1/120, uneven steps or one step lands in the same place (a stepped one does not), the option and its limits, the exact box holding the CPU twin's quads and no larger than the conservative one (world, local, moving and scaled), a GPU readback of a closed emitter matching the CPU within 2e-3, the wiring test's reasons | done 2026-11-21 (`just check` 586/586, `just test-gpu` 274/274; independent review PASS with fixes: no exact box while the field frame turns gravity or wind (the conservative one), a live switch of `motion` or `field_space` marks the slots stale, the series widened to `x < 0.1` (to `x⁶`) on both sides, alchemy's inherited part documented; tests for a turning frame and live switches (failing without the fix), a local emitter, a kill region after the flow, alchemy with closed motion) |
| SE6 | Publishing prep: crate docs and examples, MSRV and Bevy-version matrix, CI without the repo's tooling, crates.io metadata, changelog **Split 2026-11-22** (user: "start the publish part"): SE6a (packages ready for crates.io: metadata, versioned dependencies between the crates, rustdoc clean under `-D warnings`, `cargo package` of each crate, CHANGELOG, a test guarding the manifests), SE6b (CI on GitHub Actions without devenv or just: fmt, clippy, tests on Linux, macOS and Windows, docs, packages, the declared MSRV) | split |
| SE6a | Packages ready for crates.io (SFX-199). **Built:** the three names are free on crates.io (checked 2026-11-22); manifests with `repository`, `homepage`, `documentation` (docs.rs), `readme`, `exclude = ["tests/"]` (the tests read the repository's spec and need its GPU setup), docs.rs `all-features` for the core; the crates depend on each other by path and version; Bevy `0.20.1` or later; `publish = true` in the workspace (nothing is published until `cargo publish`); `CHANGELOG.md` (one Unreleased section, by crate and feature, naming every preset); rustdoc clean under `-D warnings` (seven links fixed; `just doc` in `just check`); `just package`: `cargo package --workspace` builds each crate from its package; two serde-only helpers no longer warn in a build without features; the yanked `async-executor` 1.14.0 and `clipboard-win` 5.4.1 updated in the lock file. Tests: the manifests, the dependencies and Bevy's version, the changelog's section and presets (`packages.rs`). Open: `rust-version` stays 1.99 (the pinned toolchain; Bevy 0.20.1 needs 1.97.1, a lower one is unverified here, no rustup on this machine); cargo warns that each package leaves its tests out; relative links in the crate READMEs rely on crates.io resolving them against the repository | done 2026-11-22 (`just check` 678/678; `cargo package --workspace` verified all three) |
| SE6b | CI without the repo's tooling (SFX-200). **Built:** `.github/workflows/ci.yml` on pushes to main and pull requests, plain cargo with the pinned toolchain: lint (fmt, clippy, the core without features, `lint-tests.sh`, `spec-coverage.py`, rustdoc `-D warnings`), tests on Linux, macOS and Windows (nextest, doc tests, examples), the declared `rust-version`, `cargo package --workspace`; Bevy's system libraries on Linux. Test: the workflow runs each check and no devenv or just (`packages.rs`). Open: not run on GitHub yet (it runs on the first push) | written 2026-11-22 (its checks pass locally: `just check`, `cargo test --doc`, `cargo package --workspace`) |
| SE6c | A hardened repository and Bevy's 0.20 range in CI (SFX-201, SFX-202; user, 2026-11-22: "set up everything that can be done now", going public later). **Built:** every workflow read-only by default (`permissions: contents: read`; only the Pages deploy job asks for `pages`/`id-token: write`), every action pinned to a commit with its version as a comment, checkouts without persisted credentials, no `pull_request_target`, a newer run cancels the older; `.github/dependabot.yml` (weekly Cargo updates with Bevy's crates grouped, weekly action updates); `deny.toml` and a `cargo-deny` CI job (RustSec advisories, yanked crates, the licences the 620 locked dependencies use, egui's fonts as the one exception, crates.io only); `SECURITY.md` (private reporting, the settings checklist for the owner); a `bevy-range` CI job testing every crate of Bevy's at exactly 0.20.1 and every dependency at its newest compatible version; `bevy-main.yml` weekly checking the adapter against Bevy's main branch with stable Rust and without the editor (blocks nothing); install instructions (a git dependency) and a Bevy compatibility table in the adapter's and the editor's READMEs. Tests: the workflows' permissions and pins, Dependabot, deny.toml, SECURITY.md, the range jobs, bevy-main's replacement matching the workspace's line (`packages.rs`). Review (independent, 2026-11-22) fixed: `notify`'s CC0-1.0 licence allowed (cargo-deny would have failed); `.gitattributes` (LF) and the tests read text with LF (Windows runners check out CRLF); the lowest-Bevy leg pins all 69 crates of Bevy's release, not only the facade, and checks `bevy_render`; bevy-main drops the editor and uses stable Rust; pushes to main are no longer cancelled; the tests read only `*.effect.ron` presets and find `write-all`. Open: not run on GitHub yet; `cargo deny check` not run locally (no cargo-deny here); the settings in SECURITY.md are the owner's (several need the repository public) | done 2026-11-22 (`just check` 682/682) |
| SE6d | The project's pages (SFX-203). **Built:** `.github/workflows/pages.yml` builds the site on pushes to main (the gallery `site/` and the three crates' API docs under `api/`) and deploys it only while the repository is public; `scripts/gallery.sh` (`just gallery [NAMES]`) renders each preset with the editor offscreen in the point-lit scene, a camera, moment and exposure per preset, into `site/gallery/<name>.png` (committed: the runners have no GPU); `scripts/gallery-page.py` writes `site/index.html` from the presets' own descriptions (light and dark). Tests: the workflow, every preset's image (a 960 x 540 PNG) and its card with its current description (`packages.rs`). Open: Pages needs Settings → Pages → Source "GitHub Actions" once public; the images are 8.4 MB, so re-render only the presets that changed (`just gallery NAME`); portal and vortex stand half in the scene's floor | done 2026-11-22 (`just check` 682/682) |
| SE13 | The editor's textured, uneven floor (SFX-204..SFX-207; user, 2026-11-22: "a mode in the editor to use textures on an uneven floor … select any texture that is in a specific folder"). **Built:** `model::floor` (pure): texture sets from their files' names (Poly Haven and ambientCG names, GL preferred over DX normals, `arm`, resolution tokens), maps halved to at most 2048 px with full mip chains (normal maps renormalised), roughness and metal packed into Bevy's green and blue, 8-bit with sRGB base colour, the floor's heightfield (20 m square, 640 cells, uv per `tile` metres, `relief` around the map's mean, unit normals, periodic); the shell (`src/floor.rs`): the textures folder as the asset source `editor_textures://`, `ExrMapLoader` (the `exr` crate, the user's decision: Bevy's own EXR loader reads only RGB, texture sets keep one-channel roughness, metal and height), maps loaded CPU-only and prepared on the async compute pool, repeating anisotropic samplers, tangents for the normal map, the floor in the PBR (y = −1.2) and point scenes in place of their flat floors, the mesh rebuilt once a tile or relief change rests, a `--frames` capture waiting for it; flags `--floor`, `--floor-tile`, `--floor-relief`, `--textures-dir` (default `local/textures`, ignored); `ctl view floor=NAME|flat|rescan floor_tile floor_relief` (`view` lists the sets); the View tab's Floor row; Bevy's `jpeg` and `exr` features in the editor. Tests: names to sets, downscale and mips, normal mips, packing, 8 bits, flat and uneven floors (winding, uv, mean, periodicity, a ramp's slope, wrap like the GPU, a property test), one-channel and colour EXRs, the core's actions (start, missing set, refusals, rescan, failure), flags, ctl view, the wiring of the scenes' floors, and a GPU test (a generated checker set with a one-channel EXR replaces the point scene's grey floor). Review (independent, 2026-11-22) fixed: mip levels now sized as the GPU expects (`max(1, side >> k)`; rounding up gave one level too many or misread levels for sides that are not powers of two); the textured floors let an old set's mesh and images go; the material's choices (`arm` over separate maps, occlusion, factors, metal without roughness) are the core's `material_plan`; a PNG normal map is renormalised and a 16-bit base colour decoded as sRGB; the height map is averaged down to the vertices per tile (no aliased spikes); a set's maps come from one folder at one resolution (the smallest of at least 2k); EXR channels behind a layer prefix; `view floor=rescan` goes alone; a `--frames` capture waits for the floor at most 1200 frames; paths with `#` left out; linked and unreadable subfolders handled. Open: particles collide with the effects' own planes, not the relief; the floor is 40 m wide (its edge shows from far away in the PBR scene); Poly Haven's `.blend.zip` must be unzipped by hand into `local/textures/NAME/`; no test that an old set's images are freed (needs a rendering app) | done 2026-11-22 (`just check` 709/709) |
| SE15 | Self-shadowing particles (SFX-209..SFX-211; research 2026-11-20: NVIDIA's *Opacity Mapping*, Simon Green's *Volumetric Particle Shadows*; user 2026-11-23: "write 1 and 3 as units and build it"). **Built:** `Appearance::self_shadow: Option<SelfShadow { density, light: ShadowLight::Direction(v) \| Point(p), cells }>` (left out of files; parameters `<e>.self_shadow` (structural), `.density`, `.light`, `.light.x\|y\|z`, `.cells` with their docs; codegen); `simple_effects::self_shadow` (pure): `grid_of` (a cube around the live particles' centres grown by the largest size, cells at least a quarter of it), `splat` (each particle's mass `alpha·(size/cell)²` over the cells its footprint covers, fixed point, order-independent), `march` (half-cell steps toward the light, to the grid's edge or the point light), `transmittance` (nested lerps, exact for equal values), `self_shadow` (empty slots and NaN places left out, 1 for them), `shades` (lit quads in world sizes); the adapter: a shadow buffer per self-shadowing quad draw at the base material's binding 93 (`NO_SHADOW` ones otherwise), a compute pass (`self_shadow.wesl`: clear, bounds, splat, march, apply) after the GPU emitters' step and sort and before the cameras, for CPU and GPU emitters (`EffectShadows`, off without compute shaders); lit fragments receive `full − (1 − T)·direct`, the `six_way` look the same on its six directions; a draw no longer shaded gets its buffer back to ones; `campfire` smoke (a point light at the fire) and `storm_cloud`'s tops and underbelly (light from above) use it. Tests: the option, settings and refusals, the light through the transform, the grid, the splat, a lone particle's own shadow, the far side darker, a point light inside a ring, the march stopping at the light, empty slots, far-away splats, clamped reads, order independence, more density and more particles never brighter (proptests); GPU: the pass against the core within 1e-3 for a CPU burst and a GPU emitter with empty slots moved and turned away from the origin, back to ones once unlit; an image test (a cloud under a sun darker below with the shadow); the editor's wiring test (the setting reaches the material, its numbers the pass's frame). Review (independent, 2026-11-24) fixed: empty GPU slots at the origin counted as particles (the box stretched to the origin, the shadow vanished away from it); a draw made unlit kept stale transmittances; `six_way` ignored the shadow; no image test; two spec claims too strong (adding particles, bit for bit). Measured visually: `storm_cloud`'s inner and lower puffs clearly darker; on `campfire` hardly visible (its smoke is lit 0.8, so 20% of its colour is its own, and sparse: lit 1.0 and density 2..3 would show it). Open: one light direction shades every light's direct part; a custom shader lighting with `particle_light_along` itself must apply `in.shadow`; the pass runs for draws out of view; the march reads atomics (a plain copy would be cheaper at 64 cells) | done 2026-11-24 (`just check` 733/733, `just test-gpu` passed (it runs the adapter's and the editor's tests; 733 was `just check`'s count, corrected 2026-11-24)) |
| SE16 | Mixed-resolution edges for the low-resolution pass (SFX-212, SFX-213; research: GPU Gems 3 ch. 23). **Built:** `low_res::is_edge` (pure: exactly where `upsample_weights` stops blending); per low-resolution layer a full-resolution edge-depth pass (an edge pixel keeps the prepass depth, any other the nearest), the layer's items drawn again into a full-resolution colour target against it, and the composite taking that colour at edge pixels (the upsample elsewhere); both viewport-sized. Tests: `is_edge` against the weights over 2000 samples; a GPU image test: a bar about a pixel and a half wide in front of the smoke keeps every pixel at half and quarter size (failed before: smoke over 280 of its 480 pixels at a quarter), the wall's edge band within 3 and 5 of 255. Open: each layer draws its items' vertices twice and holds two more full-size textures; no test with a viewport offset for the redraw; a fragment exactly at the near plane would pass at non-edge pixels (harmless: the composite reads the redraw only at edges) | done 2026-11-24 (`just check` 733/733, `just test-gpu` passed (it runs the adapter's and the editor's tests; 733 was `just check`'s count, corrected 2026-11-24); reviewed with SE15) |
| SE4d-a | Moving obstacles (SFX-214..SFX-217; user 2026-11-24: Avian approved (flx uses it), "touching fire … the flames move away", "a scene in the editor that works like a physics body moves through the scene and through the effect"): `Obstacle` shapes the game moves push opted-in emitters' particles out of their way and drag them in their wake (CPU and GPU); `EffectObstacle` in the adapter, Avian velocities with the `avian` feature; the editor's test body (`sweep`, `orbit`, Avian `drop`). Split of SE4d (2026-11-24): SE4d-a obstacles, SE4d-b particles colliding through Avian queries, SE4d-c Avian bodies as proxies; **changed 2026-11-24** (user: "implement the option as alternative that all particles have body"): SE4d-c is every particle of an opted-in emitter its own Avian body, the proxies (one body carrying a child emitter) move to SE4d-d **Built:** `simple_effects::obstacle` (pure: `Obstacle` spheres and capsules with a velocity, `distance`, `obstacle_move`: push out of the obstacle taking away the velocity into it, drag toward its velocity within `reach`), `EffectInstance::set_obstacles` (at most 8, only finite ones, kept through `restart` and a fresh `set_def`), `EmitterDef::obstacles: Option<ObstacleResponse>` applied after the planes and kill regions on the CPU and in `simulate.wesl`; parameters, docs, RON and codegen; `EffectObstacle` with its tracked or Avian velocity, each effect fed the 8 nearest within reach; the optional `avian` feature (Avian 0.8); the editor's test body (`--body`, `ctl view body=…`, the View tab), an Avian drop with a floor; `campfire` reacts. Tests: distances, spaces, push and drag, order, finite inputs, bit-for-bit without obstacles, a full push leaving nothing inside (proptest), the instance's list through restart and a new definition, the GPU box, Bevy's feeding (velocity, capsules, the nearest eight, reach, ties), Avian's velocity, the GPU step against the CPU (a World emitter and a ball; a Local emitter on a travelling effect with a ball and a capsule), the editor's model, flags, ctl and a GPU run of the sweep and the drop. Review (independent, 2026-11-24) fixed: the View tab's speed slider (and SE14's ambient and lamp sliders) clamped larger values from ctl back every frame; a GPU emitter's box came back while particles an obstacle had moved still lived; a fresh `set_def` dropped the obstacles; non-finite obstacles or response numbers could spread NaNs (CPU and GPU now act on finite ones only); the spec's drop "when it comes to rest" (it drops every 4 s); CI now lints the adapter and the editor without Avian (the editor turns it on in every workspace build). Open: a moving obstacle's velocity and several moving obstacles are compared CPU against GPU only on the CPU side; a teleport gives one frame of large velocity; only translation counts (a turning capsule drags nothing); a kinematic Avian body moved by its transform has no velocity; obstacles are picked by distance from the effect's origin (a tall column's top may miss them); the drop's floor ignores the floor's relief | done 2026-11-24 (`just check` 759/759, `just test-gpu` 349/349) |
| SE4d-c | Particles as physics bodies (SFX-218..SFX-221; user 2026-11-24: "each mote should be a physics thing and they should not be grouped"): `EmitterDef::bodies` (radius, restitution, friction, each other), stable particle ids, the core leaving body particles' motion to its caller (`set_bodies`, `bodies`, `move_bodies`); the adapter's Avian body per particle; the editor's test body and floor as Avian colliders **Built:** `simple_effects::bodies` (`ParticleBodies` radius 0.03, restitution 0.5, friction 0.3, each other; `BodyParticle`), `EmitterDef::bodies` (parameters `<e>.bodies` structural, `.radius|restitution|friction|each_other`, docs, RON, codegen; such emitters stay on the CPU: `Unsupported::Bodies`); `ParticlePool::id` (ascending, never reused) and `index_of`; `EffectInstance::set_bodies`, `bodies`, `move_bodies`, `epoch`: held particles' places stay (a `Local` one's world place kept as the effect's frame moves), the fields still change their velocity (a closed flow too), kill regions and dust fields still kill, planes and obstacles leave them to the physics; the adapter's `bodies` module (with `avian`): bodies on while `Time<Physics>` exists, `bodies_in` before and `bodies_out` after the effects update, one `ParticleBody` per live particle (`ParticleBodyOf`/`EffectBodies`, linked), dynamic spheres with `GravityScale(0)`, rotation locked, in `PARTICLE_LAYER`, gone when their particle dies, the option or emitter changes, or the instance is rebuilt; the editor's test body a kinematic collider at its path's velocity (`model::body::velocity`) in sweep and orbit, and the shown scene's floor a static half-space under Avian. Tests: the option, params, refusals, RON, codegen, GPU eligibility; ids; bit for bit with bodies off or without the option; velocity by the fields with places kept; planes and obstacles not acting, kill regions and dust fields killing, a closed flow; Local emitters' world places through a moving, turning frame; epochs; in Bevy: one body per particle with its parts and layers, despawned with their particles, the option and the effect, a rebuilt instance's new bodies, motes falling onto a floor and bouncing, nothing without Avian's physics; the path's velocity; an editor GPU run of `dust_motes` with bodies, swept by the ball against a run without it. Review (independent, 2026-11-24) fixed: a rebuilt instance (the effect inserted again, a new layout) kept the old bodies, which carried their places to new particles of the same ids (now despawned in `build_effect`, also when the effect no longer resolves); a moving or turning `Local` emitter shifted its body particles away from their bodies every frame; untested claims (dust fields, closed flows) now tested; the editor test's reference run had no bodies, so floor depenetration alone could pass it. Open: bodies move at Avian's fixed rate and are drawn uninterpolated (stutter above 64 Hz); their velocity is set every frame, so they never sleep; per frame the adapter allocates per effect and emitter (fine for a few hundred); in the point scene the floor is at the effect's origin, so particles born below it are pushed out at once; no preset uses bodies yet | done 2026-11-24 (`just check` 773/773, `just test-gpu` 355/355) |
| SE17 | Original textures (for EP6 and textured looks): a procedural texture kit in the core (tiling noise, flipbook bakes rendered from our own simulations, six-way bakes) and a small set of generated textures shipped with the presets, so flipbooks (SE2i) and `six_way` smoke have something to draw out of the box; nothing third-party (rule 6) | proposed |
| SE18 | Distortion (for EP7, EP15; SFX-241..SFX-245, SFX-022, SFX-073 and SFX-177 amended): particles that draw no colour and bend what the camera drew behind them (heat haze, a shockwave's front, a lens). **Built, core:** the look `distortion` in the catalogue (id 11; `strength` 0.1 in the particle's half sizes, so the same at any resolution and smaller with distance; `radial` 1, `radius` 0.6, `width` 0.25: a push along the line from the centre in a ring, outward read above 0, a magnifying lens below; `noise` 0, `scale` 3, `speed` 1: the `wisp` look's noise as a drifting wobble), so it is a parameter, RON, Rust, a control target and editable like every look; the module `distortion`, pure: `distortion_offset(q, age, seed, alpha, numbers)` (what a fragment writes, in its quad's frame: exactly nothing without strength, without alpha and outside the quad's circle; bounded by `|strength|·alpha·(|radial| + |noise|)`), `distortion_uv` (that step between two clip-space points as a fraction of the viewport), `distortion_step` (the fragment's step in the world along its quad's axes), `distortion_sum`, `distorts` (above `DISTORTION_MIN` = 1/65536) and `distortion_read` (the offset cut to `DISTORTION_MAX` = a quarter of the view per axis, the read kept half a pixel inside the viewport). **Built, adapter:** `ParticleMaterial<DistortionMaterial>` (the particle material's vertex stage, `looks/distortion.wesl`), whose pipeline writes `Rgba16Float` and adds whatever the blend (`compat::distortion::offset_pipeline`, the camera's depth test and sample count kept); `compat/distortion.rs`: after Bevy batches a 3D camera's transparent phase the items of that material leave it (always: they cannot be drawn into the camera's colour; found by their material instance's type, so no marker can go stale), and after the transparent pass and the low-resolution layers they are drawn into an offset target against the camera's own depth attachment (multisampled and resolved with MSAA; works without a depth prepass), the main texture's viewport is copied (`copy_texture_to_texture`, as Bevy's screen-space transmission does) and one full-screen draw into the camera's colour attachment replaces each pixel with an offset by the copy read with a linear filter (`distortion.wesl`); pixels without an offset are discarded, bit for bit as they were. Before bloom and tone mapping; HDR and 8-bit targets, a viewport, offscreen; an emitter's `resolution` does not apply (its split runs before the low-resolution one). No work for a view without a distortion material in the app (`DistortionInUse`), no targets for a camera that sees none. A camera that cannot run the pass (`distortion::supported`: a main texture that cannot be copied or read with a linear filter, or a sample count the offsets' format does not have) draws without the look and warns once. **Presets:** `explosion` (`shock_lens`: a camera-facing ring along the blast's front, control `distortion`), `thruster_flame` (`haze`, control `haze`; `length` stretches it; one particle at the start and lives longer than the gaps between births, so a reflection probe is not refreshed again and again) and `campfire` (`haze`, control `haze`, scaled by `size`); each the effect's last emitter, strength 0.035 to 0.04, and at control 0 bit for bit the effect without it; their gallery images rendered again. **Tests:** core 14 in `distortion.rs` (hand-computed offsets, the wobble against `look::fbm`, properties: finite and bounded, zero cases, a ring the same all around, the screen step shrinking with distance, reads inside the view; the data and a control), adapter 11 in `distortion.rs` (the pipeline, the registered look and its uniform; GPU: a smooth pattern behind one particle is the undistorted image read where the core says, within 1.5 of 255 (2.5 with HDR; measured about 0.7 and 1.7), and bit for bit outside the particle's circle, with strength 0 and with alpha 0, with and without MSAA; a box in front keeps its pixels, with and without a depth prepass; a wobbling lens (the shader's noise against the core's), one whose wobble drifts with its age, one of half the alpha and one turned by its rotation (each far off the image when the core is asked without that one thing), a `soft` one, one lying in a tilted plane and one past the clamp and the viewport's edge; HDR, a viewport with its own depth range, over a half-resolution layer, a half-resolution lens; bloom spreads the bent picture; only the camera that sees a particle has a frame; a camera whose main texture cannot be copied draws bit for bit the image without the lens, and `supported`'s cases; a mesh emitter of the look draws its meshes; the three presets against themselves without the emitter) and 2 in `preset_files.rs` (the three presets' emitter, control and bit-identical other emitters; the lens born, growing and gone as the shockwave ring, the thruster's haze rising with the throttle and stretched by `length`, the campfire's scaled by `size`), the editor's `control.rs` (`ctl set glow.look=distortion glow.look.strength=0.2`, all or none, two undo steps) and its two wiring tests (every parameter of `thruster_flame`'s haze changes the running effect; every appearance value reaches the distortion material). `thruster_flame`'s third emitter moved 22 existing tests' expectations (lists of two emitters and two controls; the editor's two authoring files run a two-emitter flame as before). **Review** (independent, 2026-11-26) found and fixed: the `length` control did not stretch the haze as the rule says (a target added; its test failed before); the offsets were drawn with the depth range 0..1 instead of the camera viewport's own, so a camera with another range lost them (the viewport case failed before); an unused helper and the claims without a test (soft, the prepass, the clamps, the wobble, a tilted plane, bloom's order) got their tests; `distortion_uv` is computed in the shader's form. **Second review** (independent, read-only, 2026-11-26; nothing blocking) found and fixed: a camera whose main texture lacks `COPY_SRC` made wgpu fail validation and Bevy quit (now `supported` skips such a view, as one with an unfilterable format or an unsupported sample count; the GPU test failed before); the image tolerances (3 and 4) would have let half a pixel through (now 1.5 and 2.5); the age's drift, an alpha between 0 and 1 and the particle's rotation were never drawn with a value that matters (three cases added); SFX-245's sentences without a test got one; the rule now says why Bevy's transmission pass is not used and what an app without the look still holds. Sound in its reading: no test loosened, the shaders line by line against the core, the pass's order, MSAA resolve, depth and viewports. **Limits** (in SFX-243): it bends everything drawn before it, transparent draws in front of the particle too; a pixel reads the frame at its offset whatever lies there, so something nearer beside a particle is pulled into the bent area; with MSAA a pixel half covered by something in front takes part of the offset; offsets add without order; velocity and ribbon facings push along the camera's axes; `MainPassResolutionOverride` and order-independent transparency are not supported (not refused: they draw wrongly); the bent pixels have no motion vectors (TAA and upscalers smear them); the reflection probe's cameras run the pass for each face that sees a particle. **Open:** a mask against the nearer-neighbour pull (the nearest distortion particle's depth kept with a max blend in the target's alpha, compared with the scene's depth at the read) for cameras with a depth prepass; `cloak_shimmer` and `portal` are left to their packs (EP15, EP7); the offset target is full size and `Rgba16Float` (a half-size one would do for haze, `Rg16Float` would halve it); the look could be left out of the probe's cameras; `simulation: Gpu` with the look should work by construction and has no test; one GPU run under heavy machine load ended in a SIGSEGV at the renderer's start of `gpu_presets::a_perp_quad_lies_across_its_velocity_and_fades_edge_on` (not a distortion test; 8 runs alone and two full runs since passed) | done 2026-11-26 (`just check` 921/921, `just test-gpu` 403/403) |
| SE19 | Decals from particles (for EP7): a particle event places a Bevy-native decal (scorch, bullet hole, footprint, skid) that fades over its life, with a budget | proposed |
| SE20 | Jittered, branching beams (for EP8; SFX-222..SFX-226): a beam whose joints are re-jittered at a flicker rate, with seeded branches off its length (lightning, arcs, tethers). **Built:** `simple_effects::beam` (pure): `hash`, `unit`, `disc` (a hash as a point of the unit disc, no trigonometry), `tick` (the flicker's index), `envelope` (0 at both ends, growing over `taper`), `crackle` (one disc point per strip, tick and joint), `wander` (smooth value noise along the beam and in time), `offset`, `basis`, `line` (both ends exact, joints moved only across the line by at most `amplitude + wander`), `branch` (a seeded inner joint, a length between half and all of `length` of the beam's, the beam's direction turned by `angle` toward a seeded side), `joints` (the main line, then each branch that fits the capacity whole, tip first, a cut between strips); `EmitterDef::beam_jitter: Option<BeamJitter { amplitude, flicker, taper, wander, wander_scale, wander_speed, seed, branches: BeamBranches { count, length, angle, segments, width, brightness } }>` (a field beside `strip`, left out of files; old files and `Strip::Beam { to, segments }` unchanged); the instance packs the joints in its local space from its seed, the jitter's own `seed` (emitters with the same seed and numbers share a shape: a core and its glow) and the effect's age, then through its transform; a branch joint's size times `width`, its alpha times `brightness`; `Strip` runs along each strip from its root; cuts: a ribbon batch's last `vec4` is `(s, d, cut, 0)`, `ribbon::linked_cut`/`corner_cut`/`strip_cut` (the old functions are these without cuts), `particle.wesl`'s `ribbon_linked` reads the cut, so the beam and its branches are separate bands of the emitter's one draw; the editor's overdraw estimate leaves cut segments out; parameters `<e>.strip.jitter` (structural) and `.strip.jitter.*`, `.strip.jitter.branches.*` with their docs (animatable as every `strip.` number), RON, codegen; no new UI code (the Effect window and `ctl set` list them). Tests (`beams.rs`, 25; 2 GPU; 3 editor): the hash, disc, tick, envelope, crackle, wander and offset against hand-computed values; proptests: the noise in the unit disc, an offset within its amplitudes, a line's ends bit for bit and its joints across it only, the shape changing only at the flicker's ticks (never without one), every branch rooted at an inner joint of the main line and within its length, cuts between strips only, no cuts = the old band; the instance's batch equal to the core's joints through a scaled, turned transform (World and Local), bit-identical runs, another seed another shape, shared seeds one shape, a beam without the option SFX-184's bit for bit; sizes, alphas, `Strip` and cuts in the batch; parameters, refusals, RON (partial and unknown fields), codegen, animation; GPU: the band through every joint the core gives with its ends on the straight line and dark on the line where a joint is thrown off it, both branches drawn and nothing between the beam's origin and the first branch's tip; the editor: `ctl set` all or none with undo, the overdraw without the cut segment, the toggle and each of its 13 numbers through `SetParam` reaching the running instance at its path only, changing what it packs, and undone. Screenshots: `screenshots/se20/`. Review (independent, 2026-11-25) fixed: the spec claimed SFX-100's wiring test covers the jitter (it reaches no beam): a wiring test of its own now sends the toggle and every number through the editor; switching `<e>.strip` to another kind left a jitter the list no longer showed (now taken away); the frame across the beam flipped where the direction crossed the local z = 0 plane (`Vec3::any_orthonormal_pair`), so a swaying beam aimed at a moving target would snap: `beam::basis` is now `normalize(d × POLE)`, `d × u`, smooth except through `±POLE = ±(0.36, 0.48, 0.8)`; a capacity sum that could overflow on 32-bit targets; the overdraw read a cut from a non-ribbon batch; both of a line's ends are now the given points bit for bit (also `−0`); tests added for the typical ranges and units, the jitter's own seed through the instance, a jitter on a ribbon that is no beam. Open: ~~no preset uses it yet~~ (EP8's three presets do); the GPU tests draw branches at width and brightness 1 (thinner and dimmer is proven in the batch only); the wander's bound is its amplitude but most joints move about a third of it (a blend of seeded points); well above a segment's length the amplitude pinches the band thin at sharp bends (SFX-123's unscaled mitre, as every ribbon); the frame across a beam is not smooth through `±POLE` (a beam swept through that direction turns its shape); branches take the beam's amplitude in units whatever their length, do not fork again and end blunt unless a `Strip` curve narrows them; only beams are jittered (not trails or particle ribbons); the two emitters of a core and its glow must repeat the same numbers by hand (a control can drive both) Second independent review (2026-11-25): passed, nothing blocking; the batch layout's last row documented for ribbons (`(s, d, cut, 0)`, batch.rs and particle.wesl's header), SFX-123 and SFX-184 list beams.rs. Open from it: `strip.jitter.seed` goes through an f32 parameter (exact in RON and codegen, not above 2^24 over ctl); branch directions use `sin_cos` (bit-identical per platform, like the core's other trigonometry). | done 2026-11-25 (`just check` 807/807, `just test-gpu` 362/362) |
| SE21 | Prewarm (research round 2, 2026-11-25; for EP11, EP14, auras, and the shipped loops that started empty; SFX-227..SFX-231, SFX-148 amended): an effect starts at its steady state, as if it had already played N seconds. **Built:** `EffectDef::prewarm: f32` seconds (`0` by default, `serde(default)`, left out of files; `EffectDef::prewarm(s)`); `prewarm_steps(s)` = `round(s·60)` steps of `PREWARM_STEP` = 1/60 s (the editor's seek step), at most `MAX_PREWARM_STEPS` = 600 (10 s); none with a `duration` (a one-shot starts at its start). A fresh instance's first `update` (new, `restart`, a `set_def` that starts afresh; by the running definition, so a control can set it) plays the steps with that update's inputs, standing at its transform, then the update's own `dt`: bit for bit the instance of the same definition without the field played those updates (particles, generators, owed fractions, batches, lights, a trail's records), and so on from there. `age()` counts the prewarm (`NodeAge`, bursts and animations read on: a burst at 0 has fired, repeats stay in phase, child emitters have spawned), the new `elapsed()` only the caller's updates; that update `flashed()`. The steps report nothing (no events, no effect spawns; the rules' `every` counts go on), leave the game's obstacles out and move body particles themselves (handed to the caller after); in them only what the next step needs is packed (trails, and everything when a light reads the batches). **GPU emitters:** one whose step stays the same through the prewarm (`gpu::steady`: no animation, no table row over the effect's age) is played by the compute pass: the core keeps slots from the first step and holds the births back; the first frame has `reset` and one spawn per surviving particle as it was at the end of its birth step with `Spawn::replay = n − k + 1` (the record's last float), `Step::replay_dt`/`replay_time`; `simulate.wesl`'s spawn entry plays `replay − 1` steps of the prewarm (its step is now the function `advance`, shared with the step entry; no obstacles in replayed steps) and then the update's own step; records waiting for the pipeline keep their frame's replay numbers. An emitter that is not steady is prewarmed on the CPU and handed over (SFX-148). Cost at full intensity, measured: `snow` 9 s (17 000 flakes on the GPU) 9 ms of CPU with the replay against 790 ms on the CPU; `rain` 25 ms, `fountain` 15 ms, `water_spray` 18 ms, `falling_leaves` 7 ms, `dust_motes` 2 ms. Parameter `effect.prewarm` (0..10 s, refused below 0) with its doc, validation, RON, codegen; no new UI code. Editor: its time is `elapsed()` (the seek slider, `status`'s `age`, the motion clock), so `seek T` is `T` seconds after the prewarmed start and `restart` plays the prewarm again. **Presets:** `rain` 2 s, `snow` 9 s, `falling_leaves` 10 s, `fountain` 3 s, `water_spray` 3.5 s, `dust_motes` 10 s (their first frame holds at least 0.85 of what they hold 10 s later; descriptions updated); their six gallery images were rendered again (a seek counts from the prewarmed start, so each picture is that much later in the effect's life; the page carries the new descriptions). Tests: core `prewarm.rs` 18 (the steps table and a proptest; the prewarmed instance against the played one bit for bit over seeds, steps and 40 further moving updates, with a child emitter, a local emitter, a trail and a smoothed light; a proptest over prewarm, step, seed and intensity; 0, negative, NaN, under half a step and a one-shot change nothing; age and elapsed, bursts within the prewarm; the 10 s cap; restart, a fresh and a kept definition; a control; no events and spawns with the rules' counts going on; obstacles; bodies; the replay records against the CPU twin's births; a slot taken again; a non-steady emitter's handover; the replay's step times against the twin's ages; the parameter, validation, files and code), adapter 2 (`headless.rs`: full on the first frame, bit for bit the core's run, again after a restart; `preset_files.rs`: the six presets and no one-shot), GPU 2 (`gpu_sim.rs`: the compute pass against the CPU twin on the first frame and later for a steady emitter in noise, air and drag, with planes and a kill region, a closed one, a non-steady one, and one with an obstacle left out of the replayed steps; a prewarm that waits for the pipeline), editor 4 (`control.rs`: set, all or none, undo; `shell.rs`: set keeps the particles, restart prewarms, seek counts from the prewarmed start, a seek to 0 shows it in its own frame, the motion clock; `ui_wiring.rs`: the seek slider reads the time since the start; `control_tcp.rs`: `status`'s `age` over the wire). An independent review (read-only, of the diff against the rules) confirmed two defects, both fixed with tests: the curve editor's marker read the time since the start where curves over the effect's age read the age (`ViewStats` now holds both, `ui::view_times`), and a seek to 0 left an instance that had not started for a frame (`perform_seek` now makes the step of no time itself, with the app's backend); from its weaker points: `gpu::replay_step_time` defines the replay's times in the core (the shader's formula), first updates with time for obstacles and bodies, an obstacle in the GPU test, the doc text and SFX-231's wording. Screenshots: `screenshots/se21/` (each preset 0.05 s after its start with and without its prewarm). **Open:** a prewarm stands still (an emitter that moves before its first frame leaves no trail of its path: a ribbon trail starts as one record); a CPU emitter's prewarm costs its updates at once (up to 600: a heavy CPU effect hitches when it starts; a spread over frames or a coarser step is not offered); a non-steady GPU emitter is prewarmed on the CPU; particles that wait for the compute pipeline age without their fields for the frames they wait (SFX-151, as before); `effect.prewarm` changed in the editor shows at the next restart, not at once; the editor's timeline keeps its first snapshot before the prewarm and plays on the CPU, so a seek within the first half second of a prewarmed effect plays the whole prewarm again on the CPU (`snow`: most of a second per drag near 0); the compute pass plays up to 599 steps per record in the effect's first frame (a slow device may stall on a very large prewarmed emitter); a non-steady GPU emitter's spawn rules count the births and deaths of its CPU prewarm, which a GPU run does not count; no prewarm for effects with a `duration` (to start inside a one-shot is a seek, which only the editor has). Second independent review (2026-11-26): nothing blocking. Fixed: the six gallery images and the page were stale; the curve editor's marker reading the age had no test (`ui::live_values`, pinned); the spawn pass packs a record without a replay exactly as before (the core hands over no newborn past its lifetime, so this changed nothing reachable); `Stats::age`'s comment. Open from it: the shader's replay loop is tested only behind `FL_GPU_TESTS` (the core defines its step time, not the whole loop); a replay record that waits for the pipeline ages along its birth velocity first; `ctl status` reports the time since the start while the Particles window shows the age with the prewarm; `gpu::steady` is asserted for sizes and animations, not for a field or custom channel over the effect's age. | done 2026-11-26 (`just check` 834/834, `just test-gpu` 371/371; reviewed twice) |
| SE22 | Per-instance controls, colours and target points (research round 2; the gap EP1, EP3, EP4 and EP8 named: a control belonged to the definition, only the intensity was per entity; SFX-232..SFX-240). **Built, values:** `quick::ControlValues` (by control name, a slider's number or a colour, compared by bits); `EffectInstance::with_controls(def, seed, values)`, `set_controls`, `controls()`: the instance keeps the shared definition and runs the bake of `quick::with_values(def, values)` (a slider's value clamped into its range, a colour's components into 0..100; an unknown name, a value of the other kind or one that is not finite does nothing and `quick::value_issues` reports it), bit for bit the instance of a definition whose controls hold those values; without values exactly what `new` ran before. Other values are taken as `set_def` takes a definition of the same layout (particles, generators, age kept; what is evaluated each update follows at once; the update flashes; a GPU emitter's tables are built anew; no prewarm again); only values that move an emitter between the CPU and the GPU start afresh. `restart` and `set_def` keep the values (and `restart` no longer bakes again). **Cost:** a bake was 15 to 24 ms for a preset with several slider targets (each target a full parameter listing with its explanations and then a second walk); `param::get` is now a plain walk and the new `param::set_by` reads, maps and sets a target in one, so a bake measures 0.4 to 1.0 ms (`explosion` 0.4, `bullet_impact` and `heal_levelup` 0.6, `lightning_arc` 1.0; test profile, this machine; every instance of a definition with a control off its default paid the old cost before, at its start). `quick::BakeCache` (`with_controls_in`, `set_controls_in`, `set_def_in`) shares the bake by definition (its `Arc`) and values: one bake for all equal ones, 60 to 70 ns to find it again, the 32 used last that nobody runs kept (`MAX_IDLE_BAKES`), a replaced definition let go. **Built, targets:** an instance has `MAX_TARGETS` = 4 points in the world (`set_targets`, kept until set again, not finite = not given); `EmitterDef::follow: Vec<Follow { point: Offset / BeamEnd / FieldCenter(i), target }>` (empty by default, left out of files; `.follow(point, target)`) names the vectors that follow one. Each update the emitter runs a copy (after its animations, `animate::for_update_with`, module `target`) with those vectors at the target taken into the instance's space: emission, a burst's event place, a trail's records, a beam's far end (plain or jittered), a radial, vortex or dust field's centre, on the CPU and in the GPU step, for `World` and `Local` emitters; without the target the authored vector, without follows no copy and the run of before, bit for bit. Parameters beside each vector, `<e>.offset.follow`, `<e>.strip.to.follow`, `<e>.fields[i].center.follow` (`off`, `target0`..`target3`), with `doc` entries, validation (`<e>.follow[k]`), RON (`follow: [Follow(point: BeamEnd, target: 0)]`), codegen; `param::set` drops the follows of a vector an edit took away. **Adapter:** `ParticleEffect` requires `EffectControls` (values by name, reflected) and `EffectTargets` (each `Point(world)` or `Entity(e)`: its `GlobalTransform` translation each frame, not given once it is gone); a (re)built effect takes the entity's values, `Changed<EffectControls>` reaches the running instance before the frame's update (system `apply_controls` after `refresh_effects`; materials remade where the appearance changed, a re-insert when it started afresh), the targets are read every frame, a hot-reloaded or re-registered definition is taken with the values, the bakes are shared through the resource `EffectBakes`, a value that does nothing is logged once per effect, control and kind, and an effect spawned by `spawn_effects` takes its spawner entity's `EffectControls` and `EffectTargets` (by name; nothing logged for it). **Preset:** `lightning_arc`'s far end follows target 0 (`glow` and `core` `BeamEnd`, `flare_b` and `sparks_b` `Offset`, the far light on the flare's particles); without a target it is the effect it was (its texts say so; the gallery page regenerated, its image unchanged). **Editor:** the follows are edited as any parameter; preview points as view settings `target0`..`target3` (`ctl view target0=X,Y,Z|off`, `EditorAction::SetTarget`, not in the file, no undo step), on every copy and in a seek. No per-entity control preview (a control's value in the definition shows the same picture). **Docs:** the READMEs' "register a copy per surface or colour" is replaced by `EffectControls` (a new section "Per entity: controls and targets"), `examples/per_entity.rs` (two flames of one definition in their own colours, an arc to a moving entity), AGENTS.md, CHANGELOG. Tests: core `overrides.rs` 19 (the values' type; `with_values`' clamps and reports; the instance against the definition holding the values over seeds, with events, effect spawns and lights, and a proptest; a clamped value; no values = before; two at once; a change against `set_def`'s twin; the same values change nothing; the GPU-or-not restart; restart and new definitions; GPU tables anew and no second prewarm; a value's bits kept; `set_by` = `get` then `set`; the cache: sharing, through-the-cache = without, idle trimming, a replaced definition) and `targets.rs` 22 (the targets kept and finite; beam, offset, trail, radial, vortex and dust against the definition with the vector written out, in both spaces, prewarmed, jittered; a moving target and a moving instance; after animations, the later of two; follows that cannot act; a transform without an inverse; a shear; the GPU step's centre and spawns; lights; a proptest; the parameters, stale follows, validation, RON, codegen, the layout; the README's example), adapter `overrides.rs` 10 (defaults; two entities against registered copies frame by frame; one bake for twenty; a change keeping particles and draws, a touch without a change, a removed value, a re-insert; reports once; a point, an entity on a moving parent, a despawned one; a reloaded file by handle and by name; a spawned effect; bakes let go; `lightning_arc` with and without a target) and `preset_files.rs` 1, GPU 3 (`gpu_sim.rs`: a travelling GPU emitter with values and a followed field centre against its CPU twin; `gpu.rs`: two entities drawn each in its colour and one changed while it runs, a beam drawn to a target entity, after it moved, and to the authored end without), editor 3 (`control.rs`, `shell.rs`, `control_tcp.rs`) and the wiring test's reason for a follow without a target. An independent review (read-only, of the diff against the rules) found no blocking defect in the code; from it: the README's and the rule's cost and inheritance claims corrected (and the bake measured, which led to the faster `get`/`set_by`), the clamp by comparisons (a `-0.0` inside its range was made `+0.0` by `max`/`min`: the new test fails with the old clamp), the shear limit written into SFX-235 with a test for what does hold, more assertions (events and spawns compared, GPU tables, no second prewarm, the far sparks, `length` with a target). Screenshots: `screenshots/se22/`. **Open:** under a shear (a turned child of an unevenly scaled parent) a `World` emitter's births miss a followed offset by the shear, as any offset's do (emission places through scale, rotation and translation); a followed emitter is copied every update while its target is given (as an animated one); an effect without a colour control has no per-entity colour (no per-entity `quick` modifiers); `energy_tether`, `tesla_coil` and `shield_bubble` have no follow flags (a line shape's end and a local cone's direction cannot follow; the shield's hit point is EP15's); the light layers read the definition (a light at a followed offset stays, one on particles follows); a value that changes every frame bakes every frame (use `EffectInputs`); `BakeCache` looks at every entry at a miss (thousands of entities each with values of its own make misses slow); `EffectTargets::Entity` is not remapped by scenes; mesh-shape effects bake for themselves; the editor's windows have no field for a preview target (`ctl` only) and no per-entity control preview; `EffectBakes` is not reflected. Second independent review (2026-11-26): nothing blocking (`param::get`'s plain walk equal to the listing, the bake cache keyed by the definition's `Arc` and the values' bits, no existing assertion loosened). Fixed: an entity whose `EffectControls` was removed kept its last values until an unrelated rebuild (an observer puts the required component back empty, so the definition's values apply from that frame; SFX-237 amended, a test); the wiring test's blanket exemption for `.follow` parameters is gone (its runs give four target points, so a followed vector moves); the example's flames pointed down. Open from it: a target that appears or goes (a despawned target entity) moves a followed offset in one jump, which a `World` emitter spreads its births along; the jitter's frame flips where a followed beam's direction passes its pole; a near target knots an arc whose jitter amplitude is in units; equal values that differ in bits (`-0.0`, out-of-range values clamped alike) bake twice. | done 2026-11-26 (`just check` 893/893, `just test-gpu` 389/389; reviewed twice) |
| SE23 | Shape looks drawn from signed distances, no textures (research round 2; the arena packs' gap "a dashed telegraph ring needs SE23"; SFX-267..SFX-269, SFX-241's test and SFX-263 amended): heart, arrow, plus, a dashed ring, glyph-like marks (status icons, UI rings, cozy effects). **Design:** one look `shape` with a `kind` (0 ring, 1 heart, 2 plus, 3 cross, 4 arrow, 5 chevron, 6 exclamation, 7 warning triangle; `look::SHAPE_KINDS`) rather than eight looks: the marks share every other number and the arithmetic after the distance, the catalogue's eight numbers hold them, a mark is a number a control can set, one shader branch draws them (the justification is in the spec's section). **Built, core:** `look::SHAPE` (id 12, after `distortion`, so earlier ids stay) with `kind` 0, `size` 0.8, `width` 0.15, `dashes` 0 (below 1 solid; rounded ties to even), `duty` 0.5 (0 round dots, 1 solid), `soft` 0.02, `glow` 0, `outline` 0, each with title, description, unit and range; the channel `shape` (x a turn in turns, added to the particle's rotation; a curve over `NodeAge` with `Extrapolate` turns a mark steadily across all of an emitter's particles, which `spin` cannot). `look::shape_distance(p, v)` (pure, textbook circle/segment/box/triangle distances written here, no code copied): 1-Lipschitz, exact outside the unions; the dashed ring by the nearest dash's centre angle with round ends. `look::shape_coverage(q, turn, px, v)`: the edge's half width `max(soft, px)` (never sharper than a pixel), a halo `glow·e^{−d/0.1}` faded to nothing at the quad's inscribed circle, in `0..=1`. Through the catalogue it is in `param`, `doc`, RON, codegen, the editor and `ctl set` with no code of its own. **Adapter:** `looks/shape.wesl` repeats both, `px = ‖fwidth(q)‖/√2` taken in uniform control flow; id 12 in `look.wesl`'s switch; draws the particle's colour with its alpha times the coverage (any blend). Drawing only: a GPU-simulated emitter draws it alike. **Preset:** EP20's `area_telegraph` (SFX-263 amended; its own commit): the rim is the shape look's ring with controls `dashes` (0..32, 0 solid: the default) and `spin` (−0.25..0.25 turns a second, 0.02); gallery image dashed (16). Tests: core `shape_look.rs` 19 (the catalogue, kind rounding, parameter/RON/Rust/validation; each mark's distances at hand-computed points; dashes on their angles, round ends, rounding, dots, one dash; outline and size scaling; proptests: a distance bound for every mark, inside/outside of the plus and the ring, a dashed ring repeating every dash, coverage in range; half a period swaps dashes and gaps; coverage's edge, pixel width and NaNs; the glow and its fade; the channel's turn counter-clockwise; a channel over the effect's age turning every particle alike; a mark of size 0 has no triangle), `distortion.rs` (13 looks), editor `control.rs` 1 (`ctl set` of the look and its numbers, all or none, undone), GPU `gpu_presets.rs` 1 (each mark, a turned dashed ring, a hollow glowing heart, an arrow without the channel and an arrow flat on the ground turned an eighth, seen from above: every pixel the core says is surely in is lit and every one surely out is dark, 0 wrong of 900 to 13000 judged) and `every_built_in_look_draws` (now 13 looks). An independent review (read-only) confirmed the core, the shader line by line, the wiring and the preset, and found: a `size` of 0 or less made the arrow fill the whole quad (a triangle of no area counted as inside; fixed in core and shader, the rule says a triangle of no area has no inside, a test fails before the fix); the rules now say NaN numbers are the CPU's case only; `Tests:` lines and `// spec:` tags made to agree; the GPU test now pins an emitter without the channel and the flat (`Axis`) orientation, counter-clockwise from above; a stale test name and comments. **Other presets that could use the shapes later** (not rewritten here, each its own small change with its pack's rule): `stunned` (its stars could be `shape` marks or a dizzy ring of dots over the head), `marker_ping` (a dashed or chevron ground ping, an arrow down over the place), `debuff_aura` (a slowly turning dashed ring of shadow, a cross or warning mark over the head), `buff_aura` (a plus or chevron rising), `heal_levelup` (plus marks among its motes), `selection_ring`/`move_order` of EP16 (dashed rings, chevrons) and `hearts` of EP17 (the heart). **Open:** the halo's reach is fixed (a tenth of the half side; a ring at the quad's edge glows inward only, its outward halo cut by the circle's fade); `kind` is a number, not a named choice, in the editor (as `glow`'s `profile`); no per-particle mark (a seeded kind) and no flipbook of marks; the shader's NaN handling of `dashes`/`duty` is the device's (the CPU's is solid). | done 2026-12-02 on Windows (`just check` 1115/1115, `just test-gpu` 564/564 with the dashed `area_telegraph`; reviewed) |
| SE24 | An orbit field (research round 2; the arena packs' gap "orbiting discs need SE24"; SFX-264..SFX-266, SFX-097, SFX-150, SFX-231, SFX-236 and SFX-261 amended): holds particles circling an axis at a radius (stun stars, auras, selection rings, the helix of `heal_levelup` without hand-balanced vortex numbers, discs circling a player as a shield). **Built, core:** `Field::Orbit { center, axis, radius: Prop, speed: Prop, pull, band: Option<(low, high)>, bounds }` (`Field::orbit(center, axis, radius, speed, pull)`), a velocity field whose centre and axis are local as a vortex's, radius and heights world units. `field::orbit_velocity` (pure) says where the particle is to be after the step and sets the velocity that takes it there: its distance from the axis `R + (ρ − R)·e^{−pull·dt}`, its direction turned by `speed·dt` about the axis, with a band its height drawn into `[low, high]` alike, without one its velocity along the axis its own (gravity or a start speed make a helix); the part across the axis taken exactly across it (else rounding built up in a kept axial velocity: found by the first test). So it is exact at any step rate: on the circle it stays on it (1e-4·R after 10 s), it turns by `ω·t`, off it it converges with the time constant `1/pull` alike at 30, 60 and 144 steps a second, far away it is pulled at the same rate (`bounds` limit its reach). On the axis the particle takes its own direction from its seed (`orbit_basis`, `ORBIT_SALT`), no generator drawn. Not a push (no response jitter); closed motion refuses it; a GPU emitter with one has no box. **Authoring:** the field kind `orbit` (index 11, after `dust`), parameters `center` (+ `center.follow`), `axis`, the properties `radius` and `speed`, `pull` (a negative one kept as 0), the structural toggle `band` with `band.low`/`band.high`, bounds; `doc` entries; RON (`band` and `bounds` left out when unset); codegen `Field::Orbit { … }`; the editor's gizmo (the axis, the circle at the band's middle with arrows along the turn, the band's circles). **GPU:** kind 10 in the step (`a` centre + pull, `b` axis, `c` band with `flag`), rows radius and speed; `simulate.wesl` repeats `orbit_velocity` and `orbit_basis`. **Preset:** EP18's `orbit_discs` (SFX-261 amended; its own commit). Tests: core `orbit.rs` 15 (on the circle with a tilted axis in a moved and turned effect, either sign; convergence at three step rates; far particles and bounds; world units under a scaled effect; the axial motion kept without a band; the velocity set across the axis and later fields adding, no response; NaN radius and pull, a swapped band, no step, no axis; on the axis by the seed's formula, spread and bit for bit; emitters alike coinciding; closed motion and the GPU box; a proptest of one step against the rule; parameters, files, the Rust snippet `snippets/orbit.rs.txt`, the GPU step's numbers and rows), editor `gizmos.rs` 1, GPU `gpu_sim.rs` (three orbit cases against the CPU twin: a band within a sphere with a speed over the age, a helix after gravity, particles born still on the axis). An independent review (read-only) found no defect in the library; from it the tests pin a negative speed's turn, the on-axis formula (CPU and GPU), NaN radius and pull, the world units under a scaled effect, and the rule says what a `Local` emitter's radius scales with and that a NaN band end is the CPU's case only; a negative pull is clamped in the parameter tree. **Should `stunned` and `heal_levelup` move to it later?** Yes, as their own small changes with their packs' rules (not done here): `stunned`'s stars hold their ring by a vortex pull balanced against the speed squared over the radius (exact only at 60 steps a second, and its `radius` and `speed` controls carry that square), and they are born by a rate, so at the end of a frame and up to a frame's turn off their place; `orbit_discs`' way (an orbit with a flat band, a repeating burst of one at exact times, a hand-over of complementary fades) would make them exact and simplify its controls. `heal_levelup`'s two helix ribbons and their motes ride a vortex with a pull and a lift: the ribbons should take an orbit without a band (their rise their own); the motes, "each its own distance from the axis", cannot (an orbit's radius is a property of the age, not of the particle) and keep the vortex. **Open:** no per-particle radius (a seeded spread of radii, for auras of motes at many distances); a ribbon is one band per emitter, so the discs' tails are streaks held on the ring rather than ribbons; a `count` between whole numbers breaks the even spacing (said in its text; fixed by SE29: the control is whole); the gizmo draws a circle for a zero axis and turns its arrows for a NaN speed, as the vortex's. | done 2026-12-02 on Windows (`just check` 1093/1093, `just test-gpu` 561/561 with `orbit_discs`; reviewed) |
| SE25 | Emission from a skinned mesh or bones (research round 2; was under Later as character auras): burning, frozen and auras covering a real body | proposed |
| SE26 | View-space (camera) emitters (research round 2): speed lines, a warp tunnel, weather that follows the camera | proposed |
| SE27 | Settle and rest (research round 2): particles that come to rest on a plane stop spinning and stay (glass, splinters, confetti, debris piles; replaces `falling_leaves`' lying-leaf children) | proposed |
| SE28 | A thin-film iridescent look (research round 2): soap bubbles, shields, oil | proposed |
| SE29 | "Every Nth" triggers and whole-number control targets (research round 2; gaps EP2, EP5 and EP8 and the arena packs named; SFX-270..SFX-272, SFX-023, SFX-066, SFX-070, SFX-105, SFX-141 and SFX-233 amended). **Found:** a spawned effect could already fire at every Nth event (SFX-191's `every`, a parameter); a child emitter could not; a control could not target a whole number (a burst's count, a branch count: SFX-066 took floats only), so a `count` slider was a density rounded down. **Built, core:** `Trigger::every` (default 1, left out of files; 0 counts as 1): a child counts its parent's events across updates (each `Every` pass one), from the instance's start and afresh when its trigger changes, and spawns at the counts that are multiples of `every` (`effect::multiples`, pure); every event counted whether its particles fit or not; a disabled child counts none; `EmitterDef::trigger_every(n)`; parameter `<e>.trigger.every` with its `doc`, RON, codegen (`Trigger { …, every }` always written). The decision is on the CPU, so a GPU child is thinned alike. A slider's target may be any non-structural integer parameter without a hard maximum but a `capacity` (the pool is sized from the definition; indices, table sizes, light counts and the light budget are refused since the review): the mapped value is rounded half away from zero (`f32::round`; chosen over `floor` so `0.1 × 30` in `f32` still sets 3), at least the minimum and at most a hard maximum; `param::set` now refuses a non-finite integer as it does a float (it read NaN as the minimum and infinity as the largest, which a burst would have tried to emit). A burst's count so set is fired as any (`floor(count × density × lod)`): exact at full detail and density, and at any detail with `lod_scale` 1. `Control::whole` (left out of files when false): a slider of whole numbers, its value rounded wherever it is set (`param::set` of `control.<name>`, an instance's values clamped then rounded); `validate` wants whole min, max, default and value and no `whole` colour; `Control::with_whole` rounds them when turned on. **Editor:** a whole slider steps by 1; a `whole numbers` toggle in `edit controls`; `ctl control add|set --whole true|false`; the target hint names whole-number parameters. **Not built (gap 3):** a burst's count as a property over the intensity: a burst's count is a whole number per firing, a property would make its parameter a float with its own rounding at emission, and `lod_scale` as a curve over the intensity already scales an emitter's counts by it. Tests: core `children.rs` +9 (every Nth of simultaneous and spread deaths beside a child taking each, every 1 bit for bit, intervals passed one by one in a long step, a changed trigger counting afresh and a disabled child counting none, data/parameter/RON/Rust, a GPU child against its CPU twin, proptests of the counts and of `multiples`; events counted into a full pool and with nothing spawned, a restart afresh; a trigger changed and back between two events), core `quick.rs` +8 (a count set exactly with `Set`, `0.1 × v` for every v, multiply and divide; the level of detail and `lod_scale`; an instance with a value bit for bit as the definition holding the rounded count; targets allowed and refused, non-finite refused, negative to the minimum; a proptest of the rounding; a whole slider held whole through `param::set` and instance values; its validation, RON and Rust; `with_whole`), editor `authoring_ctl.rs` +1 (`--whole` on a burst count end to end, a capacity refused). **Review** (independent, read-only, 2026-12-02) found and fixed: a light layer's count and the light budget were allowed as targets, but the adapter makes an effect's light entities from the given definition, not the running one (now refused, with indices and table sizes: integers with a hard maximum); the whole-numbers tooltip and the AGENTS.md example had lost their line continuations (runs of spaces), and the example's bracket path is quoted for zsh; a trigger's change was seen only in an update with events for an enabled child (A→B→A between events kept counting; now seen every update, a test); the controls' min/max/default fields drag by 1 for a whole control; `ctl quick` and control replies say `whole`, and the schema lists it; more tests (full pool, nothing spawned, restart). Left open from it: an instance's value is compared raw, so 8.4 → 8.3 on a whole slider bakes the same definition anew (a flash, GPU tables rebuilt); a target `Multiply`ing a burst's count by a large factor can still make a huge burst loop (the burst loop stops at the live cap, not the pool's room: an older issue, now reachable by a control); no UI test of the toggle or of the slider's step. **Presets:** EP18's `disc_split` (`count` the exact number of streaks, a whole slider `0..32`, half as many glints) and `orbit_discs` (`count` a whole slider: 4.6 runs as 5) (SFX-261 amended; their own commit; screenshots `screenshots/se29/`). **Could use it later (not rewritten):** EP2's `rain` (`splashes` as one ring in N drops rather than brightness), EP5's `fountain` and `water_spray` (the many soft drops splashing at one in N), EP8's `lightning_arc` and `tesla_coil` (`branches`/`arcs` setting `strip.jitter.branches.count` instead of an animation's top key), EP14's `aurora` (`rays` as `trigger.every` rather than the interval). Open: a child's count is still `floor(count × density × lod)`, so a density below 1 on one child per event still gives none (EP2's gap); `every` thins exactly but a density does not carry a fraction to the next event. | done 2026-12-02 on Windows (`just check` 1134/1134, `just test-gpu` 566/566 with the presets and the review's fixes; reviewed) |
| SE30 | Per-instance variance (the user's request, 2026-12-02: "a way to add a bit of variance to effects so they don't look uniform all the time"; SFX-273..SFX-277, SFX-278 for the presets; SFX-066, SFX-070, SFX-232, SFX-234, SFX-237 and SFX-240 amended). **Found:** particles varied inside one instance (seeds, per-particle ranges, `*_jitter`), but two instances of one effect looked alike apart from that noise; a `ParticleEffect`'s seed is 0 unless the game gives one (`with_seed`), and a spawned effect's is a hash of its event (SFX-191), both deterministic and kept so. **Built, core:** `Control::vary: Vary { amount, hue, saturation }` (left out of files without a spread; `Vary::amount`, `Vary::color`): a slider varies by `amount` in its own units to either side (chosen over a share of the range: an author reads the slider's unit, and a range widened for the editor leaves the spread alone), a colour by a hue turn in degrees (luminance kept) and a saturation share, as a `Turn` of the modifiers the control targets rather than a rolled colour value (fixed after the first screenshots: off its default a colour control recolours every key, white cores included, so a value rolled a degree off the default tinted `death_poof`'s white sparks; a turn of the targeted `X.quick` hue and saturation turns the authored keys at the default and the picked colour off it); no brightness for a colour. `EffectDef::variants` (default 4, `1..=64`, left out at 4). `quick::variant(def, seed, values)`: a hash of the seed salted "vary" modulo the variants, drawn from no generator (SFX-012 holds: the particles' draws are those of an instance without a spread); `quick::level(name, part, v, n)`: per control and part a Fisher–Yates order of the `n` evenly spaced shares −1..1 (each share taken by exactly one variant, controls not rising together); `quick::varied(def, seed, values)`: each varied slider at `held(clamp(centre + amount·level))` (centre: the value given, else the definition's), each varied colour control with its `Turn` (`ControlValues::turn`, `set_turn`, `turns`), which `with_values` adds to the targeted modifiers. `ControlValues::exact` (`.exact()`, `set_exact`, `is_exact`) turns it off. `EffectInstance` runs the bake of `with_values(def, varied(…))` (`variant()`; `restart`/`set_def` keep the seed, `set_def` rolls with the new definition; `set_controls` that only toggles `exact` where nothing varies changes nothing). Parameters `control.<name>.vary`, `.vary.hue`, `.vary.saturation`, `effect.variants` with `doc` entries; validation; RON; codegen (`vary` always written, `variants` when not 4). `quick::bake` reads neither: a definition's bake is its centre. **Cost:** a bake of a varied arena preset measured 1 to 10 ms (test profile, this machine; their colour controls' many targets take four walks each), once per variant while the cache keeps it; so the default is 4 variants (8 doubled the first-spawn hitches for little more variety beside the particles' own noise) and `MAX_IDLE_BAKES` is 64 (was 32: a dozen varied one-shots keep their variants between hits). **Adapter:** `EffectControls::exact` (reflected; `.exact()`), handed on with the values (spawned effects take their spawner's); `apply_controls` sees a change of `exact` alone. **Editor:** copies (`view copies=N`, seeds `seed + i`) each play their variant; view setting `variance=on|off` (`SetVariance`, not in the file or undo stack; copies made with it; the seek's key holds the values); `ctl next_seed`; `status` lists `seed`, `variance` and copy 0's `variant`; `ctl control add|set --vary A | --vary-hue D --vary-saturation S` (a new kind drops the old kind's spread), `vary ±` fields in `edit controls`, `vary` in the control replies and the schema; the gallery's script (`variance=off`) and `bake` (`exact`) show the authored centre. **Not built:** a playback-rate or time-offset spread (the core has no playback rate; a game scales its own `dt`); a uniform scale spread needs nothing new (a size control targeting `effect.quick.size` with a spread). Tests: core `variance.rs` 22 (data, RON, Rust and its snippet, validation, parameters, the bake is the centre, the variant and the levels written out, a proptest that each share is taken once, a slider's roll in range (proptest), varied values, `exact`, a proptest of the instance against the definition holding its rolled values, no spread / exact as before, a varied colour leaving the particles' draws, seeds' variants, restart and `set_def`, `set_controls`, one bake per variant, GPU tables, a turn of the targeted modifiers) and `overrides.rs`' cache test for 64; adapter `overrides.rs` +2 (entities against the core per seed, exact, `exact` toggled while running; spawned effects' variants and `exact`), GPU `gpu.rs` +1 (two variants drawn in other hues, exact ones alike); editor `shell.rs` +1, `control.rs` +1, `authoring_ctl.rs` +1, the wiring test's reasons (no spread for `effect.variants`; a grey colour's hue). **Review** (independent, read-only, of the feature commit): no defect in the formulas, determinism or old files; fixed: the spreads' explanations and tooltips had lost their line continuations (a test now checks the parameters' prose), SFX-070 said 8 variants, the `variants` builder carried prewarm's doc comment, the `ctl` schema lacked the spread keys, `EffectControls::exact` is `#[reflect(default)]` for scenes saved before it, SFX-274 says what the shares do not promise (a whole slider's spread below 0.5, a centre at an end), the CHANGELOG names the changed `ControlValues` shape and the new public fields. **Presets** (their own commit; SFX-278, SFX-260..SFX-263 amended): the one-shots `crit_hit`, `dash_blink`, `death_poof`, `ground_slam` (EP12), `disc_ricochet`, `disc_split` (EP18), `fire_impact`, `frost_impact`, `ice_shatter`, `shock_impact`, `emp_dome` (EP19), `launch_burst` (EP20) carry hue spreads of 6 to 10 degrees with saturation 0.1 to 0.15, `amount`/`dust`/`chips`/`sparks`/`streaks` 0.3 to 0.4, `size` 0.12, `light` 0.2 to 0.25, `distortion` 0.2; the gameplay's sizes and counts (`distance`, the radii, the body's height and radius, `disc_split`'s `count`) and every cue and loop (`area_telegraph`, `proximity_mine`, `kill_zone_wall`, `spawn_in`, …) stay exact. "Default" with variance: the files' controls at their defaults are each preset's centre (`quick::bake`, an `exact` instance); the packs' tests play instances `exact` (a helper in each pack test), and `pack_variance.rs` 3 checks the spreads, that each variant stays near its centre and the four variants differ, and that no pool fills in any variant. Screenshots `screenshots/se30/` (`before_*` and `after_*`: six copies side by side of `fire_impact`, `crit_hit`, `death_poof`, `shock_impact`, `frost_impact`, `disc_ricochet`, `ground_slam`; `after_*_variance_off` the centre). **Open:** a game that spawns without seeds gets no variety (seed 0, as before; no adapter-wide seed source); the first instance of each variant pays its bake at spawn (no way to warm a cache ahead yet); `BakeCache` still looks at every entry at a miss. | done 2026-12-02 on Windows (`just check` 1165/1165, `just test-gpu` 575/575 with the presets and the review's fixes; reviewed) |
| SE31 | The preview height (the user, reviewing the effects live in the editor, 2026-12-02: "they are on y=0 and the floor is there as well. Either effects that are not on the ground should go up or the floor go down"; decided: effects go up, data first; SFX-279..SFX-281, SFX-082, SFX-196 and SFX-240 amended). **Found:** the editor stood every effect's origin at `y = 0`, on the point scene's floor and the wire grid (the PBR scene's metal 1.2 lower), so the presets whose origin is in the air (a hit at a body's middle, a disc, a nozzle, a portal's centre) were cut in half; only `scripts/gallery.sh`'s `lift()` raised 19 of them for their pictures, by setting every emitter's offset, field centre, beam end and light offset per preset, and a dozen more stills (`portal`, `vortex`, `galaxy_vortex`, `dust_motes`, the engine and gun presets) showed the floor cutting them. **Built, core:** `EffectDef::preview_height` (default 0, `serde(default)`, left out of files at 0, after `duration`/`prewarm`; builder; parameter `effect.preview_height` after `effect.variants`, typical 0..10, refused below 0 and above `MAX_P**Review** (independent, read-only): fixed: a `preview_height` and `lift` without an upper bound (the camera follows by the change of height, which 1e9 rounds away: now 0..=1000, `MAX_PREVIEW_HEIGHT`), SFX-280's claim that the particles are unchanged (world rounding and world-space noise at another height), a doc comment split by the new functions, the adapter README's optional fields, the camera examples in AGENTS.md and the live-session skill (world points: the origin is `lift` up), SFX-281's wording for `spirit_ribbons`, `sparks`, `fl_particle_burst` and `fl_beam` (which draws nothing without the port's textures: its still is the same), the property test's comment, gpu.rs in SFX-280's tests._HEIGHT` 1000; `doc` entry; validation; codegen only when not 0): a viewing hint no instance reads (a proptest: definitions differing only in it run bit for bit alike). **Editor:** `model::floor_height` (wire grid and point floor 0, PBR metal `PBR_FLOOR` −1.2), `model::lift` (the view's `lift` or the effect's height), `model::node_height`, `model::preview_targets`; every copy stands at `scene::node_pose` (`copy_pose` raised: paths, grid, seek, the timeline key holds the height); the gizmos, hull (kept on the floor) and test body follow the copy; target preview points are relative to the lifted origin's height; view setting `lift=auto|Y` (`EditorAction::SetLift`, not in the file, not on the undo stack, kept across effects, refused outside 0..=1000 or not finite), listed by `view`, `status` gives `lift`, the View tab's `lift` row; the camera moves with the node on every change of its height (the shell, per action, after the core's update) and starts at it. In the PBR scene ground effects now stand on the metal and the engine presets (1.2) exactly where they stood. **Presets:** 33 heights by their descriptions (SFX-281's table: 0.9 `cloak_shimmer`; 1 the hits at a body's middle, discs, bolts, arcs, the hose; 1.2 a hand, the nozzles, the guns, `fl_beam`; 1.3 to 1.6 shields, the coil, the torch, the projector; 2.6 to 3.5 `dust_motes`, `vortex`, `void_singularity`, `portal`; 6, 9, 10 the space effects), every other preset 0; the old built-ins migrate with theirs. **Gallery:** `lift()` keeps only what is not a height (stand-ins, `torch_candle`'s and `warp_tunnel`'s moves along the floor, `tractor_beam`'s target now relative, the lamp, `cloak_shimmer` at `lift=1.2` in the metal scene, `disc_projectile`'s trail); its stills of `crit_hit`, `dash_blink` and the others it raised are the same within the renderer's noise (compared pixel for pixel against renders of the old hack from the same binary), but for `warp_tunnel`, `shield_bubble`, `magic_projectile` and `disc_projectile` (the old way moved their emitters off the origin inside the effect's frame, where their local noise drew other particles: made again); the floor-cut stills of `portal`, `vortex`, `galaxy_vortex`, `dust_motes`, `thruster_flame`, `missile_trail`, `smoke_trail`, `meteor`, `muzzle_flash`, `laser_beam`, `sparks`, `fl_particle_burst` made again at their heights (the tall ones' cameras raised and drawn back), their data in `site/presets.json` with a few particles more or fewer for the moving ones (world rounding at another height); rendered with a Pillow stand-in for ffmpeg (lossless stills, the thumbnails Pillow's WebP). Screenshots `screenshots/se31/` (`before_*`: `lift=0`, `after_*`: the preset's height; `portal`, `crit_hit`, `thruster_flame`, `shield_bubble`). Tests: core `preview_height.rs` 4 (parameter and explanation, files and code, the Rust snippet, the proptest); adapter `preview_heights.rs` 1 (the table, every other preset 0, the files' form), `preset_files.rs` (the migration), the snippets re-blessed; editor `model.rs` +1, `control.rs` +1, `shell.rs` +1, `control_tcp.rs` +1, and amended for the lifted node: the three seek and target tests in `shell.rs`, the target test in `control_tcp.rs`, the test body's height in `gpu.rs`, `wiring.rs`' inert reason. **Review** (independent, read-only): fixed: a `preview_height` and `lift` without an upper bound (the camera follows by the change of height, which 1e9 rounds away: now 0..=1000, `MAX_PREVIEW_HEIGHT`), SFX-280's claim that the particles are unchanged (world rounding and world-space noise at another height), a doc comment split by the new functions, the adapter README's optional fields, the camera examples in AGENTS.md and the live-session skill (world points: the origin is `lift` up), SFX-281's wording for `spirit_ribbons`, `sparks`, `fl_particle_burst` and `fl_beam` (which draws nothing without the port's textures: its still is the same), the property test's comment, gpu.rs in SFX-280's tests. **Open:** the test body's Avian floor stays at −1.2 in the wire scene, under the grid the height counts from (SFX-221 as it was); the hull's clamp and codegen's `..Default::default()` for a definition whose only default field is the height have no test of their own; the three clips were not made again (none of their presets changed). | done 2026-12-02 on Windows (COUNTS) |
| SE32 | Idle effects cost nothing (requested by a world built on the library, 2026-12-05: its forest valley's 555 small leaf effects cost 2.2–2.6 ms a frame, still 1.2–1.5 ms with `EffectInputs::lod` 0 and nearly all of them empty; no API change wanted; SFX-283..SFX-287, SFX-018, SFX-019, SFX-027, SFX-102, SFX-151, SFX-176 and SFX-179 amended). **Found:** an empty draw got a zero `Aabb` at its place, which passes the frustum test, so Bevy queued, sorted and drew 64 quads the vertex shader threw away; every draw's buffer was re-uploaded every frame (`get_mut` sends `AssetEvent::Modified`: an extraction clone, `prepare_asset`, a write); every draw carried `DrawResolution(1)`, extracted every frame; a dark light kept its range, so Bevy extracted and clustered it; an idle GPU emitter dispatched every frame; the core ran a full step (about seven allocations) for an instance with nothing alive; draws are root entities, so a hidden or `Disabled` effect's draws were still drawn; SFX-102's hiding had no order against `VisibilityPropagate` (a frame late). **Built, core:** `EffectInstance::sleeps` and a short step for an asleep instance (started, not just redefined, no lights, no slots, every emitter off or empty with nothing to emit: no alchemy, joints or burst events, a count factor of exactly 0 unless the step is 0 or the duration over): the clock, the last frame, the owed fractions by the full step's own `owe`, the switched-off reset, empty batches, events, spawns and lights; no random number drawn. `#[doc(hidden)]` `update_full` and `update_slept` for the tests. **Built, adapter:** `sleep_effects` (in `Upload`, after `gather_frames`, before Bevy's `VisibilityPropagate` and the drawing systems): a draw is `Visibility::Hidden` while its drawn count (batch count or held slots) is 0, its emitter is off, or its effect is not shown (`effect_shown`: `Disabled`, its own `Visibility`, else its parent's propagated one); `EffectAsleep` on an effect whose draws all sleep, skipped by `upload_batches`, `fit_meshes`, `place_draws`, `bound_draws`, `gather_shadows`; `upload_batches` writes no hidden draw's buffer; `DrawResolution` only above 1, `ExtractComponentPlugin::extract_visible`; lights hidden while dark or their effect not shown; an idle GPU frame (no slot visited, no spawn, no reset) handed over as `SimFrame::idle`, its buffers kept, nothing run. Docs: the adapter README, the guide's performance page, AGENTS.md's `draws`. **Tests:** core `asleep.rs` (every preset through lod 1, 0 until empty, 1 with and without the short path, bit for bit, the path taken exactly when `sleeps` says and by every preset that can: 20 of 85, `falling_leaves` among them; a repeating burst and a looping rate wake in phase; a finished one-shot; switched-off emitters and odd steps; a NaN duration; a zero step at full detail; what never sleeps); headless `culling.rs` (with Bevy's visibility propagation: sleep and wake in the same update, a burst, hidden, `Disabled`, a hidden parent, `Visible` over it, `effect_shown`, lights dark and finished); GPU: no `Modified` for a sleeping draw and one in the frame it wakes, `DrawResolution` only at half size, an idle GPU draw runs nothing and wakes as the CPU does. Two editor tests amended (a solo's draw is drawn while it has particles; `every_appearance_value_reaches_the_gpu_material` waits for a bursty draw to wake). **Review** (independent, read-only): fixed: a NaN duration (built in code) let the short path skip a repeating burst (a test failed before the fix), the tests counted the predicate not the path taken, the short path's unreachable rule refresh, `Quiet` built twice, a doc comment moved off `joints_only`, SFX-284's and SFX-287's wording, the guide not updated. **Open:** not measured in a world yet (the requesting world re-runs its valley); the same-frame wake leans on Bevy's automatic sync point between `sleep_effects` and the drawing systems; `prepare` skipping idle frames is proven through the GPU's contents, not observed directly; an editor TCP watch test flaked once under full load (passes alone). **Numbers:** 286 rules, all named by tests. | done 2026-12-05 on Windows (fmt, clippy, lint-tests, spec, doc, pages-check, 1246 tests; `test-gpu` 601; the guide's build and `lint-workflows` not run here: no mdbook or zizmor on this machine, and neither the workflows nor the guide's structure changed) |
| ED1 | Text fields keep what is typed (the user, 2026-12-07, the first of the editor's follow-ups; SFX-288, SFX-104 amended). **Found:** a text field (an effect's or an emitter's name, description, provenance, an animation's path, a control's name, title, unit, description and target paths) sent its edit only when it lost the focus; what was typed was lost when the field went before that (a tab switched, a header closed, the windows hidden, an emitter selected elsewhere) or was overwritten when an agent or a file change acted first. **Built, core:** `model::drafts::Drafts` (pure): each field drawn reports its text, the focus and the action that sends it; a draft is kept while the field has the focus and differs from the value, sent when the field is drawn without the focus (one edit, as SFX-104), when the field is not drawn by the end of a frame (`end_frame`), or before another source acts (`take`); a refused draft is restored stale (shown in its field, not sent again, made anew from the state when the field is drawn, dropped when it goes); `hold` makes every draft stale (an agent's undo or redo under it); a pass egui discards (`will_discard`) forgets what it drew and sends nothing; `control::protocol::defers` (pure) says which requests wait. **Built, shell:** the windows' scratch is a resource (`ui::UiScratch`, the buttons' input fields apart from the drafts); `apply_actions` sends the drafts as one `user` step before an action of another source (a file change, an agent's action) and before the inbox's held requests; the control server holds an agent's state-changing request one frame while a draft waits, with every request after it in that frame, so its plan is made from the state with the typed text in it; an undo or redo alone is not held and sends no draft (it would undo the user's typing), the drafts held stale instead; reads, `watch`, screenshots and `step` send nothing. AGENTS.md (typed text arrives as a `user` action, a request may wait a frame) and the README's `texts` line. **Tests:** `drafts.rs` (6: kept and sent, not drawn, taken and restored, a discarded pass, stale, which requests wait), `ui_authoring.rs` (a tab switch and hidden windows send the typed description and a rename), `shell.rs` (a draft applied before a file's change and an agent's action, two undo steps), `control_tcp.rs` (a typed control title survives an agent's `control set` over TCP, a refused rename stays in its field; an agent's undo leaves the typing alone). Review (independent, 2026-12-07) fixed: an agent's plan made before the drafts were sent overwrote the typed title (now held a frame; the TCP test fails without it); an agent's undo hit the user's draft step; a refused draft kept its old action and could later hit another effect (stale drafts); the rule's lists (animation paths, `step`) and the discarded pass's wording. **Open:** no end-to-end test of a draft refused before a file change, nor of the frame the windows are hidden for a screenshot (their parts are tested); the editor quits without asking, so unsaved edits, typed or not, are lost; the guide and `lint-workflows` were not run (no mdbook or zizmor on this machine; nothing in their scope changed). | done 2026-12-07 on Windows (`cargo nextest run --workspace` 1249/1249; `FL_GPU_TESTS=1` editor 267/267 after the review's fixes, the whole GPU run 609/609 before them; clippy, fmt, lint-tests, spec 283/283, docs, pages-check) |
| ED2 | The camera from the command line (the user, 2026-12-10, the second of the editor's follow-ups; SFX-318, SFX-030 and SFX-108 amended). **Found:** SFX-108 gave `ctl camera` and `EditorAction::SetCamera`; the command line had no camera, so an offscreen `--screenshot` from another angle needed a control server; the old follow-up of SE0e said so. **Built:** `--camera X,Y,Z`, `--look-at X,Y,Z`, `--fov DEG` (the names `bake` uses), `EditorConfig::camera` (a `CameraPlace`), checked by `model::camera_problem` (pure, SFX-108's checks pulled out of the action, so the command line and the action refuse the same things) and by `config::point`; a bad value fails the command line. The start sends `SetCamera` last, after the loads, the `--set` edits, the selections and the refresh, so a node raised by a loaded file or a `--set effect.preview_height` does not move it. `Orbit::place` is all or nothing and says whether it placed: a placement naming neither point (the field of view alone) leaves the orbit as it is (it was rebuilt from its own position, a rounding error in the pitch: the new test found it), and one that would put the camera at the point it looks at changes nothing and the shell says so on stderr (a `--look-at` alone at the camera's position moved the target before). HELP, the README's flag list, AGENTS.md (a shot from an angle without a control server) and the CHANGELOG. **Tests:** `config.rs` (the three flags, one alone, a signed value, the bounds, ten refusals with their messages, HELP), `shell.rs` (placed after a `--set` that raises the node and moving with it after; `--fov` alone leaves the orbit bit for bit; `--camera` alone in the PBR scene keeps the target and is what `camera_view`, `ctl camera`'s reading, gives; `--look-at` alone keeps the position; one at the other's place places nothing; placed after a `--load` that raises the node). The order is checked: with the camera sent first the test fails (the target 1.8 higher). Review (independent, 2026-12-10) fixed: a `--camera` alone at the start's target was dropped without a word, and `--look-at` alone at the camera's position moved the target; HELP named the lift as the origin's height, wrong in the PBR scene; SFX-108 not amended for `place`; the rule's untested parts (alone flags, a load, the PBR scene, the reading) now tested, its claim about screenshots dropped, the pitch limit and `bake`'s names said exactly. **Open:** a config built in code skips the command line's checks, so a bad camera there is refused only into the editor's message line (as every other field of a code-built config); the guide and `lint-workflows` not run (no mdbook or zizmor here). | done 2026-12-10 on Windows (built on C: because F: was full: `cargo nextest run --workspace --no-fail-fast` 1249 of 1252, `FL_GPU_TESTS=1` adapter and editor 612 of 615; the same three fail in both and only from building on another drive: two compare paths under `CARGO_TARGET_TMPDIR` with the working folder's, one needs a relative path from F: to C:, none touches what ED2 changed; fmt, the four clippy commands, lint-tests, spec 284/284, doc, pages-check) |
| SE33 | Pre-loaded and pooled effects (the user's request, 2026-12-09: "pre-load effects that need rapid succession"; decided: both a warm-up and a pool; SFX-289..SFX-296, SFX-018, SFX-176, SFX-192 and SFX-283 amended). **Found:** each spawn of an effect cost a whole effect (an instance and its pools, a light and a draw entity per emitter, a GPU buffer and a material per draw), freed when it finished; the first of a kind waited for Bevy to specialize and compile its pipelines, so it was drawn late; an effect spawned at a particle event (SFX-192) was spawned after the frame's transform propagation, so a GPU emitter's hand-over (SFX-148) started it at the origin. **Built, core:** `EffectInstance::restart_with(seed, values, cache)`: what `with_controls_in` makes of its definition with that seed and those values (the variant rolled anew), keeping what `restart` keeps, in the memory its pools and batches have (`ParticlePool::reset`; `fresh_in` takes the storage). **Built, adapter:** `EffectWarmUp` (draws drawn, empty, not culled, until ready; then removed and `EffectWarmed` triggered; `effects_warm` run condition; headless: warm once built), `DrawWarmUp` marked ready in `ExtractSchedule` from Bevy's `SpecializedMaterialPipelineCache` and prepass cache (every view's pipeline `Ok`, at least one view; the GPU simulation's and, while the pass runs, the shadow pass's compute pipelines); `EffectPool` (immutable; `size` idle, warming members `PooledIn` it, despawned with it), `FireEffect` (an entity event: the first idle member restarted in place with its transform, global transform, inputs, controls, targets; draws, buffers and materials kept when `draws_fit` (an emitter moving between CPU and GPU does not), else the effect inserted anew; `PoolFull::Grow`, `Oldest`, `Skip`; a member fired counts as running at once), `EffectIdle` (not updated, events, spawns, GPU frames and bodies not read, not shown), a finished member back in its pool; spawned effects fired from a pool of their name; a spawned effect gets its `GlobalTransform` with its `Transform`. Docs: the adapter README (a section with an example), the guide's performance page, the CHANGELOG. **Tests:** core `restart.rs` (every preset on the CPU and the GPU, restarted with a new seed and values against a new instance, every frame bit for bit; the variant; what stays; no reallocation); headless `pool.rs` (members, warm-up without rendering, idle, a fired member bit for bit against a new entity through two rounds, the variant and controls, grow/oldest/skip, back to the pool, spawned effects through a pool with their depth, controls and targets, skip drops, two fires without a flush, a game-idled member's depth, idle events and lights, the place in the starting frame, a fired member whose draws do not fit built anew, `Oldest`'s tie); `bodies.rs` (an idle effect's bodies); GPU `gpu.rs` (a pool warms, its idle draws drawn then sleeping, the first fired frame drawn; out of view; no camera stays warming; a draw whose material is remade while warming waits for it again). **Review** (independent, read-only): fixed, each with a test that failed before: a warm-up hung when its effect stood out of every camera's view (the bounds culled the empty draws, so nothing specialized them); a fired or spawned effect's GPU hand-over started at the old place or the origin; an idle effect's bodies were made again and moved; two fires without a flush took one member; a member made idle by the game kept its depth. Also fixed: a self-shadowing draw waits for the shadow pass only while it runs (no compute: it would never warm); `effects_warm` and the warm-up see `Disabled` effects; SFX-296's "first" pool. **Follow-up** (2026-12-10): the re-insert fallback and `Oldest`'s tie tested (each test checked to fail with the code it covers broken); a warming draw whose material is remade (`RemakeMaterial`) is not ready again and `settling`, so the extraction that still reads its old material's cache entry is skipped (SFX-291 amended; a GPU test that failed before, with either half of the fix taken out); `fire`'s separate backend check dropped (`draws_fit` holds it); 1283 tests, `test-gpu` 634. **Open:** untested: a mesh emitter whose mesh has not loaded stays warming; the prepass and shadow waits; warming draws upload their empty batch every frame; the low-resolution and distortion passes (one per camera) are not waited for; the pool search is linear per spawn request; a member's hot reload that does not fit restarts it with seed 0. **Numbers:** 295 rules, all named by tests. | done 2026-12-09 on Windows (fmt, clippy, lint-tests, spec, doc, pages-check, 1280 tests; `test-gpu` 631; the guide's build and `lint-workflows` not run here: no mdbook or zizmor on this machine, and neither the workflows nor the guide's structure changed) |
| SE34 | A cheap bake (the Freelancer port's report, 2026-12-12: "an effect with control values stalls a frame for 24 to 39 ms"; the user: "fix this", then "once fixed create a PR"; SFX-348 new, SFX-051 amended). **Found:** an explosion's start (`build_effect`, the `ParticleEffect` observer, main thread) spent nearly all its time in the bake (SFX-067): `apply_control` set each control target through `param::set_by`, which copied the whole definition, walked all of its parameters (about 4000 for the port's ship explosion of 19 emitters, a path string made for each: 0.6 ms a walk) and checked the animations, follows and light budget, once per target (61); a variant's colour turns (SFX-274) read and set each hue and saturation the same way (17 ms). **Built:** `param::set_all(def, sets)`: the sets in order, as `set_by` in turn gives them bit for bit; a float that is not structural set in place by a walk that goes only under its path (the walker's `enters`/`enters_in`/`only_in`: the effect's numbers, a control, a light layer, an emitter, and within one its modifiers, shape, a property, field, look, shade stack, bursts, obstacles, bodies, animations, tint, wave, velocity axis, mesh, self-shadow), the checks once after (before a set of an animation's number when pending), anything else through `set_by`; `param::get` walks only under its path too. The bake applies its controls through one `set_all` and bakes the definition it is given without copying it again (`running`, the cache); `with_values` turns through `set_all`. The adapter logs (debug) an instance that needed a bake, with its time. **Measured** (optimized build, the port's files, outside Bevy): ship explosion cache miss 36.7 → 0.6 to 0.9 ms, bake with the size set 7.1 → 0.25 to 0.4 ms, `EffectInstance::new` 29.1 → 0.3 ms, `with_values` of a variant 17 → 0.06 ms; the shipped presets' slowest bake 53 ms (`ship_explosion`) → 0.6 ms (`steam_vent`). **Review** (independent, 2026-12-13) found: a Bézier handle weight above 1 (a file may hold one) was clamped by every full walk, so a set elsewhere changed it under `set_by` and not under `set_all`, and a refused set in place could clamp it (now a curve clamps its weights when built or read, SFX-051 amended: it evaluated clamped before); a definition with a dangling animation (one `validate` refuses) shifted the index of a later set of an animation (the checks now run before such a set); the log's time covered the instance, not just the bake (its text says so). Each now tested, the reviewer's five counterexamples pass; three mutations (a guard misnamed, the slow path skipped, the animation check skipped) each fail a test. The duplicate-test check (TO1) merged the new tests into three. | done 2026-12-13 (core `set_all.rs` 3 tests: every kind of path the presets hold read; set_all against set_by in turn for each kind of path alone, random sets on every preset and the cases that could differ; every preset's bake with two variants and the tops, and an instance's particles; `curve_modes.rs` the weights). Not done, from the report: an instance scale so a uniform `size` control needs no bake (item 2: a feature of its own, with its rule for what scales); baking on a task pool or pre-baking the variants (item 3: a bake is now under 1 ms) |
| SE35 | One upload a frame for all draws (the Freelancer port, 2026-12-19: a battle of 80 ships fell to 6 to 12 frames a second with up to 7 800 small emitters alive; the user: "change it. and send it as a PR"; SFX-350 and SFX-351 new, SFX-019, SFX-154 and SFX-284 amended). **Found:** every draw simulated on the CPU had a storage buffer of its own, written every frame; a write costs the same however little it holds (2.7 µs in the game over 449 frames, r 0.91 with the number of writes; 7 000 writes of 800 bytes 8.8 ms, one of the same 5.6 MB 0.25 ms, RTX 4090). **Built, core:** `shared` (pure): `SharedSlots`, `SharedBatches` (a table of where each slot's block starts, then the blocks), `shared_vec4s` (growth by powers of two from 1 MiB). **Built, adapter:** the resource `SharedParticles`; `ParticleBuffer::slot` and `ParticleParams::slot`; the shader's `particle_base()` behind `particle_count`, `particle_plane` and `particle_vec4`, so the looks and custom shaders are unchanged; `upload_batches` writes the one buffer. A draw simulated on the GPU or shadowing itself keeps a buffer of its own. **Measured** in the game (the same 22 s battle at 3840 × 2160, RTX 4090, two runs each): 38.0 and 36.2 → 51.7 and 52.2 frames a second, 99th percentile 146 and 178 → 108 and 105 ms. | done 2026-12-19 (core `shared.rs` 4 tests; `shared_buffer.rs` 2 GPU tests: one write a frame for 40 effects and the same picture as alone, with slots reused and the buffer grown, a draw that starts shadowing itself; the 505 pictures the GPU tests save are the same bytes before and after). Not done: still one draw call and material per emitter (SE7's follow-up) |
| SE36 | Emitters that look the same drawn as one, cheaper particles (the Freelancer port, 2026-12-19: battles of 100 against 100 ships; the user: every effect and particle stays; SFX-352 and SFX-353 new). **Built, core:** `MergedBlock`, `SharedBatches::lay_out`, `merged_step`; `Prop::resolve`; the curl noises' shared cell. **Built, adapter:** `MergeDraws`, `MergedEmitters`, `MergedGroup` (`merged.rs`), the parts written on the compute pool. **Measured** in the game (3840 x 2160, RTX 4090): 30 to 41 frames a second from the merged draws, 46 with the rest; a particle 129 to 81 ns (an engine flame); then 48 to 54 from the upload in used memory beside visibility (`SharedUpload`), merged draws outside Bevy's passes and the packing's own loop for ordinary particles. | built, not published |
| SE37 | Particles made on the GPU from their births (the Freelancer port, 2026-12-19: the same battles; the user: every effect stays, small differences are fine; SFX-354 and SFX-355 new). **Built, core:** module `record` (births, tables, jobs, the definition of a particle), `EffectInstance::set_recording`, `sort::order_of`. **Built, adapter:** `RecordBirths`, `records.wesl`, `compat/records.rs`, recorded looks of the merged draws. **Open:** ribbons, meshes and emitters in noise stay on the CPU. |
| SE38 | A velocity quad's own length (the Freelancer port, 2026-12-20: a converted flame whose width changes over its life was drawn too long, into the engine in front of it; SFX-356 new). **Built, core:** `QuadLength`, `VelocityAxis::length`, `quad_reach_long`, `VelocityAnchor::Head` (SFX-357: streaks reached as far forward as back), `Appearance::ribbon_lead` and `ribbon::lead` (SFX-358: a trail through particles began up to one birth's way behind its engine). **Built, adapter:** `ParticleParams::{length_ratio, length_vec4}`, the vertex stage. |

## Agent toolkit (AG1..AG7, 2026-12-09)

The user, 2026-12-09: "what are common techniques that could be added for easier development of
new effects in agentic mode? … a 'library' cli system that exposes capabilities to use", then
"yes build all of it" (the proposal: [agent-toolkit.md](agent-toolkit.md); AG1 and AG2 before
the shader units, which were renumbered SH1..SH5 since SE32 and SE33 were taken on other
branches). Decisions taken by default and open to the user: `kit` lives in the editor's binary
only (it carries the presets and the renderer), RON examples instead of a JSON schema, MCP
stays out (the CLI the user chose for SE0d).

| Unit | What landed | State |
|---|---|---|
| AG1 | The capability catalogue (`simple_effects::kit`: 23 kinds, every look, shape, field, facing, blend, … with what it does, where it is set and its parameters; `uses`, `users`, `suggest`), `doc::input_named` public; `simple_effects_editor kit` (`caps`, `explain`, `examples`, `find`, `effects`, `guide`), every refusal with the nearest names. SFX-300..SFX-303. | done 2026-12-10 |
| AG2 | `kit check` (FILE:LINE errors), `kit lint` (14 lints in `simple_effects::lint`: 7 warnings, 7 notes, each with a fix; the effect tried at intensities 0, 0.5, 1 and each control at its ends, moved when it emits by distance), `kit diff` (`simple_effects::diff`, by parameter path). SFX-305..SFX-307. **Found by it:** `missile_trail`'s control `rise` multiplies `smoke.fields[1].wind.y`, which is 0: it does nothing (not fixed: the preset is the user's; a test names it as the only warning of the shipped presets). | done 2026-12-10 |
| AG3 | Headless runs' numbers (`simple_effects::stats`: live particles every 0.1 s, per emitter peak/mean, full-pool steps, bounds, below the floor, when it ends, a fingerprint of everything drawn, look parameters included), `kit stats`, `kit golden` and `just golden` (the presets' reference numbers in `crates/simple_effects_editor/tests/golden/preset_stats.json`, held within 10 % or 2 particles). SFX-304, SFX-308. | done 2026-12-10 |
| AG4 | Contact sheets (`simple_effects_editor::sheet`: rows × moments × angles offscreen in one PNG, one camera for all rows framed on the middle 90 % of the particles (`stats::spread`), every tile's pixel numbers: coverage, mean, peak, clipped, centroid, extent), `kit render A B --sheet`, `kit sweep TARGET PATH FROM..TO` and `kit explore` (`simple_effects::explore`: wedges and seeded mutations within the parameters' ranges), `--out DIR` for the variations. SFX-309..SFX-311. Not built: clips (`just gallery` makes them). | done 2026-12-10 |
| AG5 | Colour ramps and curve shapes (`simple_effects::ramp`, `ctl curve PATH preset NAME`, `kit palettes`), intent verbs (`simple_effects::intent`: `rescale` and `retime` by the parameters' units, `make_loop`, `make_one_shot`; `kit rescale|retime|loop|one_shot`), 14 recipes cut from the presets (`assets/recipes/*.recipe.ron`, `kit recipes`, `kit recipe NAME --as X --size … --ron` into `ctl apply -`), 7 archetypes (`simple_effects::recipe`, `kit new NAME --archetype A --palette P`: recipes with colour, size and amount controls wired). SFX-312..SFX-315. Not built: parent emitters (later, if recipes prove themselves). | done 2026-12-10 |
| AG6 | `ctl run FILE|-` (edit lines as one `EditorAction::Group`: one undo step, all or none, refused by its line or request number), `ctl snapshot save|restore|compare|list` (compare with `--sheet`), the `effect-author` skill, `effect-live-session` with sheets, snapshots and lint. SFX-316, SFX-317. | done 2026-12-10 |
| AG7 | The kit's replies as compact text (the user, 2026-12-11: "the kit should return a token saving format and not json"). `kit_text::encode` writes the JSON reply's data as `key: value` lines, `key[N]: a,b` arrays, tables `key[N]{c1,c2}:` with a row per record (a nested object's keys as `outer.inner`, arrays in a cell as `[a b]`), blocks `key: |` for text with line breaks, strings quoted only where they could be misread, `f32`s by their shortest digits; the layout after the idea of TOON, the rules our own. `kit_text::decode` reads it back. `--json` prints the old JSON line (`just golden` uses it), `--ron` RON as before; refusals too, exit code 1. Over twelve shipped replies the text is 72 % of the JSON's bytes (the structured ones 59 to 74 %; the rest is prose and RON, which no layout shortens). AGENTS.md §9, `kit --help`, the `effect-author` skill. SFX-341; SFX-302 amended. **Tests:** 6 (the written text of a built reply, quoting of every misreadable string and key, a proptest round trip of any value and of tables, the shipped replies, the command line in both forms); editor 304 of 304, spec coverage 324 of 324. **Review** (independent, with 150,000 fuzzed values through a port of the format: no round-trip defect). Fixed: the tests compared integers through `f64`/`f32`, so a corrupted large integer would have passed (now exact); the spec did not say what makes a table, that a block between commas is a JSON string, that plain keys are ASCII, what a value alone looks like, or that an integral float reads back as an integer; the proptest reached no nested table columns, cell arrays or odd keys; no test pinned the cell array's quoting of spaces or `--json` on the early refusals; AGENTS.md's refusal example was JSON. **Open:** `--json` (like `--ron`) is taken from anywhere on the line, so it cannot be an option's value; `ctl` stays JSON lines (its protocol). | done 2026-12-11 |
| TO1 | Duplicate tests checked (the user, 2026-12-11: "a check that we dont build multiple tests or touch the same tested thing tested multiple times. we have such a tool for the flx. we need to adapt it here and run it locally and in the cli"). `cargo xtask test-overlap`, ported from christ0pher/flx (a new workspace member `xtask`, not published, adding no package to the lock file): rust-analyzer's SCIP index as a function graph (cached by a hash of the sources, the toolchain and its settings; indexed as on a unix host everywhere, Windows paths read with `/`), each test's subjects and `// spec:` rules, which test covers which, strong candidates and merge groups, `candidates.md` and `report.json`, `--explain NAME`; `--check` against `xtask/test-overlap-accepted.toml` (a ratchet, the user's pick: the day's 344 strong candidates and 149 groups of 560 tests listed, 456 as `baseline:` not reviewed yet and 37 of the tool's own tests with their reason; a new finding, a test that joins an accepted group, or an entry that no longer matches fails). `just test-overlap`, `just check` after the tests, CI's required job "duplicate tests" (both rulesets); `.config/nextest.toml` writes the JUnit report the times come from; `scripts/spec-coverage.py` reads `xtask/` too. SFX-343..SFX-346 | done 2026-12-11 (xtask 40 tests; `packages.rs` 50/50 with the job, apt-line and checks-block counts and RELEASING's 14 required checks updated; a copied test was caught end to end; an independent review's findings fixed: test ids no longer depend on a JUnit report, `--index` before the cache, the stamp covers the toolchain, duplicates in the accepted file and an unreadable file refused, the strength boundary, stamp, cache, check wiring, target directory and lock closure tested, SFX-346 says what CI does). **Found:** of the first findings the ones read were nearly all tests that check other things through the same functions (the packs' tests check different presets through one loader; the tool cannot see assertions, as in flx). Open: the baseline's entries to review, a file at a time; a cold index takes 1.5 to 3 minutes (8 on a loaded machine); `build.target-dir` of a cargo configuration is not read (pass `--out`) |

**Verification** (2026-12-10, Windows): `cargo fmt`, clippy `-D warnings` (workspace, the
core alone, the adapter, the editor without Avian), all tests 1326 (core 683 + 2, adapter
345, editor 296; one run had the pre-existing `control_tcp::watch_tags_user_and_agent_actions`
fail under the suite's load, 5 of 5 alone), spec coverage 300 of 300 rules named by tests,
GPU tests (`FL_GPU_TESTS=1`) 642 of 642 (adapter 345, editor 296, doc 1; the watch test passed in it). **Review** (independent, read-only; every finding fixed with a test that
failed before it): `ctl run` took requests that were not edits (a `select` in a script left
another effect's definition in the undo stack, which an undo then saved over the other file):
`EditorAction::is_edit`, a group refuses anything else and is all or none itself, and one
that ends where it started keeps undo and redo; `rescale`/`retime` scaled controls twice or
refused them (now a slider's numbers by its own unit and its targets' mappings to match, a
property test that a control applied after the change is the change applied after it),
clamped curve keys against their neighbours' old times, missed a radial field's strength,
an animated value and a curve's slopes, scaled a noise's scroll, a mesh's `per unit` and
pixel sizes (every preset now rescales and retimes ×¼ and ×4 and validates); `never_ends`
missed one-shots whose run rounded half a step short; `needs_motion` and `idle_control` were
not in `lint::LINTS`; `kit` found the directory's file before the one named on the line;
`ctl snapshot restore` exited 0 on a refusal; an installed binary had no recipes (now
`effects::RECIPES`, held to the directory); unordered `--times` labelled tiles wrongly;
`curve … preset` kept the curve's input, stepped first key and loops (now over the life,
linear, clamped); `kit new` took a duration of 0 or a bad name; `--move` took junk;
`explore --from` overflowed; `--out` wrote some files before refusing; `apply -` in a script;
`diff` missed controls' targets, ranges and units, channels, animated paths, spawned effects,
the second texture; the sheet framed with varied controls; rule texts (SFX-303, SFX-304,
SFX-306, SFX-311, SFX-313) and the help and AGENTS.md behind the code. **Open:** `missile_trail`'s
`rise` does nothing (the preset is the user's); the flaky watch test above; MCP not built
(the user chose a CLI); the shader units SH1..SH5 and packs EP22..EP24 next
([shader-effects.md](shader-effects.md)).

## Shader effects (SH1..SH5, EP22..EP24, 2026-12-10)

The user, 2026-12-09: "We dont have super many shader/shading effects. … make a proposal to
build many AND/OR enhance ours so we have 2 different versions: shader effect and normal
ones" (the proposal: [shader-effects.md](shader-effects.md)), then "yes commit it, then start
SH1 and stop when all are done": the order SH1, SH2, SH4, EP22, SH3, EP23, EP24 (a list for the
user to pick from: presets are not rewritten unasked), SH5.

| Unit | What landed | State |
|---|---|---|
| SH1 | The shade stack (`simple_effects::shade`, `Appearance::shade`): uv or polar coordinates, up to four layers (equalised value noise, cells, ridged gradient noise, stripes, hexagons, two gradients, solid) tiled, turned, twisted, panned, flow-distorted, levelled and joined by six ops; an erosion over the life or by an `erode` channel with a glowing edge; radial, edge and intersection masks; posterize steps; a gradient ramp over the value (a curve of curves: it may change over the life). `pack` (82 vec4s) and `evaluate_packed`, which `ShadeMaterial` (`looks/shade.wesl`) repeats; parameters with `doc`, RON, the Rust export, `kit` (`shade`, sources, ops). SFX-342, SFX-319..SFX-323. | done 2026-12-10 |
| SH2 | Surface shapes for the stack (`simple_effects::surface`): `Disc`, `Ring` (an arc below a full `sweep`), `Tube` (a cone with `taper`), `Dome`, `Globe`, `Torus` with UVs laid out for panning and polar coordinates (`ParticleMesh::surface`); `MeshOrient::Camera`; the stack's fresnel rim (`mask.fresnel`, `fresnel_floor`); `ShadeMeshMaterial` (`shade_mesh.wesl`: the mesh particles' vertex stage, the stack per fragment, unlit, both sides); copied meshes carry `UV_0`. SFX-324..SFX-326. | done 2026-12-10 |
| SH4 | Two styles of an effect: `EffectDef::style` (`Particles`, `Shader`) and `family` (module `family`: `versions`, `problems`, `contract`: the same controls, both looping or both ending within max(0.25 s, 10 %)); `EffectStyle`, `EffectRegistry::resolve`, `ParticleEffect::with_style`, `PlayedStyle` (an effect keeps the style of the version it first played; what it spawns asks for that style); `effect.style` and the text `effect.family` in the parameter tree, the windows and `diff`; `ctl style particles\|shader`, style and family in `ctl effects` and `kit effects`. A shader version is named `<name>_shader` (one effect a file, as every preset). SFX-327..SFX-330. | done 2026-12-10 |
| EP22 | The shader versions: eleven presets `NAME_shader` (style `Shader`, family `NAME`) of `shield_bubble`, `portal`, `vortex`, `void_singularity`, `emp_dome`, `area_telegraph`, `heal_levelup`, `warp_tunnel`, `tractor_beam`, `aurora`, `cloak_shimmer`: the stack on globes, discs, rings, domes and tubes or on the particles versions' own bands (`ribbon_uv: Stretch`), each with its particles version's controls (`family::contract` empty), no more live particles (e.g. portal 29 against 1285, aurora 51 against 2217), stills and pages on the site. Fixed with them: uv layers join across a wrapping surface's seam (`surface::wraps`, `shade::pack_on`; SFX-319), and a mask's `radial: 0.0` is kept in a saved file (it read back as 1; SFX-342). SFX-331, SFX-281 amended. | done 2026-12-10 |
| SH3 | Vertex displacement: `ParticleMesh::displace` (`Displace`: amount, end, scale, 1..4 octaves, pan, seeded) moves a mesh particle's vertices along their normals by a scrolling fBm of gradient noise sampled at their place in the mesh's own frame (no seam on a globe) and bends the normal by the noise's gradient (`mesh_particle::displace`, in `mesh_vertex`); the reach grows by `|amount|·max(1, end)`; the vertex stage repeats it for lit and shaded meshes (`MeshParams`). Params, docs, codegen. Two shader versions that waited for it: `explosion_shader` (the fireball a boiling, eroding globe) and `sandstorm_dust_devil_shader` (the dust and ropes a swaying funnel). SFX-332, SFX-333; SFX-331 amended | done 2026-12-10 |
| EP23a | Shader-first effects with no particles version (EP23 split in two: these six stand alone, each its own family; EP23b's six come with a particles version): `black_hole` (shadow, photon ring, tipped accretion disc, lens; floats at 3.4), `water_ripple` (rings over caustics), `ground_crack` (cracks opening by a panned front and cooling, rock_impact's chunks and dust), `dissolve_out` (a globe burning away with a glowing edge, ashes), `hologram` (scanlines, fresnel, flicker, a projector cone), `force_field_wall` (hexagon edges with an intersection glow). `kit render` frames a mesh by its reach (SFX-309 amended). SFX-334 | done 2026-12-10 |
| EP23b | Shader-first effects with a particles version, each `NAME` (particles) and `NAME_shader` (family `NAME`) under SFX-331's contract: `sword_slash` and `claw_swipe` (ribbons through particles an orbit field sweeps round circles in the effect's XY plane; arcs of rings in the same planes, eroded), `magic_circle` (rings of twinkles turning; a disc of rings and a turning band of hexagon marks), `energy_orb` (magic_projectile's core and spell_charge's motes; a displaced globe of veins with a fresnel rim), `tornado` (dust on an orbit whose radius grows with its age; three stacked displaced tubes), `fire_pillar` (flame puffs; a tube of flowing fire eroded from its top). The shaded surfaces carry their hue in their own colour and lightness in their ramps, so colour controls recolour them. SFX-335 | done 2026-12-10 |
| EP24 | Shaded particles (the enhance path): no new presets; existing ones whose fire, smoke, dust or magic puffs are plain round glows get stack-shaded puffs (noise layers, an erosion over the life, a ramp) where it lifts them. Presets are not rewritten unasked, so this is a list for the user to pick from (below); each pick is one reviewed change with stills before and after. First wave (the user left the pick to Claude): `smoke_trail`, `dust_puff`, `toxic_cloud`, `steam_vent`, `death_poof` (SFX-340) | first wave done 2026-12-10; the rest of the list open |
| SH5 | A raymarched volume: `ParticleMesh::volume` (`Volume`: steps, density, scale, 1..4 octaves, pan, coverage, end, edge, lod, seeded) draws a shaded mesh as a ball of scrolling gradient-noise density (the largest ball the particle's globe holds), marched front to back along the view ray and coloured by the shade stack's ramp over the density (module `volume`: `density`, `chord`, `steps` with a distance LOD, `march`, `draws`, which `shade_mesh.wesl` repeats; `MeshParams` has its numbers); parameters with docs, RON, the Rust export; `kit lint` warns of a volume without a stack (`volume_unshaded`). Presets `fireball` (one ball burning from white-hot to thin smoke in 1.8 s, a flash, sparks) and `nebula` (five glowing balls of gas among stars, a loop). SFX-336..SFX-339 | done 2026-12-10 |
| SH6 | The two open items SH4, EP23 and the SE33 merge left (the user, 2026-12-11: "fix the gaps"). **A surface at a level of detail of 0:** the level of detail scales counts only, so a shader-first surface (one particle that lives for ever) stayed drawn at 0, its effect never asleep, and vanished below 1 (`floor(1 · 0.5)` is 0). `EmitterDef::lod_mode` (`LodMode::Scale`, the default, left out of files; `Pause`): all or nothing in `count_factor`, and at a factor of 0 a CPU emitter is paused (no step, no death or child events, an empty batch, no light samples it), its particles going on as though the pause had not been; SFX-287's sleep takes paused emitters (the short path sets the same flag). Parameter `<e>.lod_mode` (doc, RON, codegen, the kit's choices). The 14 shader-style presets with a surface for ever (23 emitters) pause. **A pool that ignored the spawner's style:** SFX-296 fired a request from any pool of the effect's name, so a spawner in the shader style got the pool's particles version; now a pool serves a request only when it plays the version asked for (`resolve` of its effect's name in its members' `PlayedStyle`, else its own style, else `EffectStyle`), else the request is spawned in the spawner's style. SFX-347 new; SFX-287 and SFX-296 amended. **Review** (independent, 2026-12-11) fixed: the adapter's drawn count took the live count for every draw, so a paused surface's empty draw stayed visible and its effect never got `EffectAsleep` (now `EffectInstance::paused(e)`: a paused draw counts its batch, 0); paused particles with bodies were still handed to Avian and moved (now none handed or set while paused); untested: no child at a paused parent's intervals, the frame not moving paused bodies, the pool reading its members' `PlayedStyle` (each now tested; two mutations caught); the spec's "as though the pause had not been" limited to emitters nothing of which reads the effect's age or time. The duplicate-test check (TO1) found the family test of spawned styles inside the new pool test (merged) and the one-shot test inside the events test (merged); the rest accepted with reasons | done 2026-12-11 (core `lod_pause.rs` 7 tests, `asleep.rs` with paused presets; adapter: the shipped surfaces pause, sleep at 0 unless lit and show whole at 0.5, a paused surface's draw sleeps and wakes in the update, a pool serves only its version). Open: a one-shot paused at 0 does not finish until it runs again (none ships with a surface for ever); an effect with lights keeps its lights at 0 (SFX-287), as `shield_bubble_shader`; a GPU-simulated emitter takes the counts only |

**Verification** (2026-12-10, Windows, RTX 4090): `cargo fmt`, clippy `-D warnings` (workspace, the
core alone, the adapter, the editor without Avian), `cargo doc -D warnings`, spec coverage 309 of
309 rules named by tests, lint-tests; every test with `FL_GPU_TESTS=1`: core 708 + 2, adapter 350
(349, and `files::a_relative_directory_is_the_working_directorys`, which needs the target
directory on the checkout's drive: see Open), editor 296 + 1 (the flaky
`control_tcp::watch_tags_user_and_agent_actions` failed once under the suite's load, 3 of 3
alone); the shaded cases match the core within 3/255 on every pixel sampled. **Reviews** (independent,
read-only; every finding fixed with a test that failed before it). SH1: the ramp lock rewrote
curves it was not asked about (now only a ramp's `kind` forces the age inputs, and picking
another input is refused, as is `copy_curve` onto a ramp from another input); the polar
coordinates' turn tore the seam (now a shift of the angle); the seed moved the gradients (now
only the patterns); the ridged noise drew a grid (now gradient noise); the equalisation
left the noise's values unevenly spread (now 33 quantiles); a renamed custom channel kept the old erosion (now the
material is made again). SH2: every surface's numbers a slider passed through kept a mesh and
its copies for good (now a surface's mesh is held only by the draws using it and dropped with
its copies after); triangles with area near a disc's centre were dropped by an area threshold
(now only those with two corners at one point, the closing rows made exact); a file's fresnel
numbers out of range went unreported; a solid shape's unread surface numbers were checked;
`draws_fit` for surface numbers and the stack on a mesh had no test; the rule said whole
numbers out of range were refused (they are held in range, as every whole-number parameter:
the rule now says so). **Open:** hit points on a surface (a ripple where a shot lands) are not
built; the GPU cases do not cover a layer's turn, the ops other than multiply and add, a ramp
of more than one row or premultiplied output; lit (unshaded) open surfaces still cull their
back faces, so a tumbling lit disc vanishes from behind; with an orthographic camera, camera
meshes turn toward the camera's position and the fresnel reads the view direction; the
adapter test `files::a_relative_directory_is_the_working_directorys` fails only because the
build's target directory is on another drive than the checkout (F: is full); the
`EP22..EP24` packs, SH3 and SH5 follow.

**SH4 verification** (2026-12-10): fmt, clippy (4 configurations), docs, spec coverage 313 of
313, lint-tests; core 712 + 2, adapter 361 with `FL_GPU_TESTS=1` (360 and the cross-drive
test above), editor 298 (297 and the flaky watch test under load). **Review** (independent;
each fixed with a test): the editor previewed a shader version as its particles twin (a
version asked for by its own name is now itself; only a family's name is redirected); a family
named after another family's particles effect went unreported; `diff` ignored the family; the
style's doc had lost its line breaks; spawned effects ignored the spawner's style and were
gated on the wrong version's duration; `PlayedStyle` recorded the style asked for, not the
version played (a version registered later swapped a running effect); `effect.family` had no
row in the windows; the API changes were not in the CHANGELOG. **Open:** no shipped family
has two versions until EP22, so the shipped-contract test runs on one-version families;
`family::problems` and `contract` are not yet run by `kit check`/`lint`; `ParticleEffect::style`
is not reflected (the core's `Style` has no `Reflect`); the editor's two-up view of both
versions and the site's pages showing both (in the proposal) are not built.

**EP22 verification** (2026-12-10): fmt, clippy (4 configurations), docs, spec coverage 314 of
314, lint-tests, pages-check; core 713 + 2, adapter 368 with `FL_GPU_TESTS=1` (367 and the
cross-drive test), editor 298 (297 and the flaky watch test under load, which passes alone).
Peak live particles over 6 s, particles version against shader version: shield 1086/180,
portal 1285/29, vortex 958/29, void 119/46, EMP dome 148/33, telegraph 13/9, heal 225/199,
warp 931/284, tractor 177/177, aurora 2217/51, cloak 397/27. **Review** (independent; each
fixed with a test): `warp_tunnel_shader`'s `radius` scaled the tube's length too (now it also
divides `tunnel.mesh.scale.y`); `pack_on` rounded turned and twisted layers and the gradients
on a wrapping surface, where they cannot join (a `length` control moved in steps; now only
unturned pattern layers); `aurora_shader`'s `ray_length` only dimmed the curtains (now it
moves where the fade ends, `layers[2].low`); the torus's `v` seam was claimed to join (the
rule now says `u`); `vortex_shader`'s `swirl` and `pull` moved one of its two patterns; the
pack test compared only emitters and lights and had a check that could not fail, and did not
hold the preview heights to the particles versions'. Found while building: a mask's
`radial: 0.0` was left out of a saved file and read back as 1. **Open:** (the twins of
`sandstorm_dust_devil` and `explosion` came with SH3); `kit render` frames on particle
positions, not mesh sizes, so a large flat mesh (`area_telegraph_shader`'s fill) is seen too
close; on an additive surface the erosion's default edge (0.05, fire orange) glows where the
value is 0 (the twins set `edge: 0.0` or keep a floor); a torus's `v` seam and the UV globe's
pinch at its poles stay; no GPU test draws a wrapping surface (the core's seam test and the
uniform's period are tested); `tractor_beam_shader` holds as many particles as its particles
version (only the haze is shaded); the aurora's rays slant where its band bends.

**SH3 verification** (2026-12-10): fmt, clippy (4 configurations), docs, spec coverage 316 of
316, lint-tests, pages-check; core 719 + 2, adapter 369 with `FL_GPU_TESTS=1` (368 and the
cross-drive test), editor 298 (297 and the flaky watch test under load, which passes alone).
Peak live particles over 6 s, particles version against shader version: explosion 221/186,
sandstorm_dust_devil 3310/982. The GPU case draws a displaced globe at an age where the amount
(`end`) and the scroll (`pan`) have changed it, inside the core's box (it fails with the
vertex stage's age inputs swapped). **Review** (independent; each fixed with a test): `pan`
moved the pattern against its direction (a positive y sank where every text said it rose; now
`q = local·scale − pan·age`, and the scroll test also checks the other way round fails); the
GPU case was blind to age (no scroll, `end` 1; now both, with the clock held while the picture
is taken); the shader drew a non-finite amount where the core leaves the mesh as it is (now
both leave it); the dust devil's texts claimed a swirl its straight drift does not make;
`Reach::mesh`'s doc left out the displacement. **Open:** no GPU test checks a displaced
normal or the rock pattern on a displaced mesh (screenshots only); shapes with hard edges
(cube, shard, tetrahedron) open at their edges when displaced (documented); the dust devil's
column stands still where the particles version's wanders; displacement is per vertex, so a
coarse surface shows its facets (the twins use globes of 64 by 32 and tubes of 64 by 24).

**EP23a verification** (2026-12-10): fmt, clippy (4 configurations), docs, spec coverage 317 of
317, lint-tests, pages-check; core 720 + 2, adapter 373 with `FL_GPU_TESTS=1` (372 and the
cross-drive test), editor 298 (297 and the flaky watch test under load, which passes alone).
Peak live particles over 6 s: black_hole 4, water_ripple 2, hologram 3, force_field_wall 1,
ground_crack 30, dissolve_out 269. Found while building: `kit render` framed a mesh by its
centre (a black hole's sheet was drawn from inside its shadow; now shaded surfaces are framed
whole, SFX-309); the SH4 test that every shader version names a particles version was
stricter than SFX-327 ("when there is one") and now holds only shader versions that name a
family (a `NAME_shader` without one is still caught by SFX-331's test); the gallery's data
test now sees a shader-first effect by its own name. **Review** (independent; each fixed with
a test that failed before it): `water_ripple`'s rings ran inward (the pan after the quarter
turn had the wrong sign); `hologram`'s `flicker` worked backwards (now a screened floor of
`1/(2·flicker)`: 0 steady); its scanlines and its beam's bands stood still (the pan was on the
axis the turned stripes do not read); `dissolve_out`'s `edge_color` could not reach the
edge (a colour control sets only modifier colours: now `color` tints the body and the ashes,
the edge keeps its own colour); `stats::spread` joined local particles in local space with
boxes in the world under `--move`, and every lit mesh's box whole (a stray chunk set the
frame; now only shaded surfaces, and local particles through the instance's place); texts:
the caustics' veins, the beam's fade, the debris count, the wall's faint sheet and its drift,
the dissolve's blotches and timings, a black hole of three surfaces and a lens, the
provenance of the looping four. **Open:** hit ripples on a surface (`force_field_wall`, the
proposal's `water_ripple`) are not built; a colour control cannot set a stack's colours
(an erosion's edge, a ramp); `hologram` and `dissolve_out` show a globe until a game gives
them its own mesh.

**SH5 verification** (2026-12-10): fmt, clippy (4 configurations), docs, spec coverage 322 of 322, lint-tests, pages-check; core 731 + 2, adapter 386 with `FL_GPU_TESTS=1` in the workspace run (384, the cross-drive test, and `a_mesh_particle_is_drawn_where_the_core_places_it`, which drew nothing once under that load and passes alone three times and in the adapter's own run, 380 and the cross-drive test), editor 298 (297 and the flaky watch test under load, which passes alone). A still volume globe drawn on the GPU matches the core's `march` at every sampled pixel within 3/255 (worst 0.002). Found while building: a ball sized by the mesh's largest axis poked out of a globe made an ellipsoid by `scale_jitter` and was cut off flat (the nebula's clouds); the ball is now the largest the globe holds (its narrowest axis). The independent review found seven, all fixed: the volume was drawn by the mesh fragment nearer than the chord's middle, so a camera inside the mesh but outside the ball (a cube's corner, a stretched globe) saw nothing; now the face turned away from the camera draws it (`draws(normal, dir)`, the rasterizer's back face: one on every ray through a closed convex mesh; a GPU test from inside the ball); a globe's flat faces lie inside its round sphere, so the ball's rim poked out of them (now `volume::hold`: the distance to the nearest face, less a displacement's reach; 0 for shapes that cannot hold a ball, with the lint `volume_mesh`); the CPU rounded the LOD's half steps up and the GPU to even (now `floor(x + ½)` in both); the fireball's ball reached through the floor at its preview height (now 2.2); tests that a constant ramp let pass (now a ramp over the density and the life), the nebula's zero density checked on one ray (now five, one from inside), the uniform's field order unpinned (now a test); preset texts (the gas does not turn, the balls' sizes, the colour control tints the stars, the flash's size). Open: the volume is unlit (emission and absorption only, no light or self-shadow through it), so a dense ball reads flat; the march does not stop at opaque scenery inside the ball, and where scenery lies inside it that pixel's gas is hidden whole (the back face is depth-tested); the noise does not turn with the particle; each pixel costs `steps` noise samples times the octaves, so the balls should stay few.

**EP24, the list to pick from** (2026-12-10). The presets whose puffs are plain glows (look
`soft_glow` or `flame`, no stack), by what a stack would do for them:

- **Smoke that billows and thins:** `smoke_plume`, `smoke_trail`, `missile_trail`'s smoke,
  `campfire`'s and `burning`'s smoke, `explosion`'s smoke and dust ring, `lightning_strike`'s
  and `grinding_sparks`' smoke: alpha puffs of two panned noises with an erosion over the life,
  so a puff breaks into wisps as it fades instead of shrinking as a disc.
- **Dust kicked up:** `dust_puff`, `ground_slam`, `rock_impact`, `bullet_impact`,
  `wind_gust_debris`, `hail`'s puffs, `sandstorm_dust_devil`'s dust: grainy cells over noise,
  eroded from the edge in.
- **Clouds and vapour:** `toxic_cloud` (cells drifting with flow), `steam_vent` (stretched wisps
  panned up).
- **Magic puffs (additive):** `death_poof`, `launch_burst`, `dash_blink`'s departing puff,
  `frost_impact`'s puff: a polar swirl or cells burning away with a coloured edge.
- **Flames** (`campfire`, `burning`, `torch_candle`, `fire_impact`, `fire_line`,
  `missile_trail`, `fire_pillar`): the `flame` look already shades its own noise, so these gain
  least; a stack would add an erosion with a hot edge as a tongue dies.

**EP24, the first wave** (2026-12-10; SFX-340). The user left the pick to Claude: one or two
from each kind, no flames (their look already shades its own noise). `smoke_trail`'s smoke,
`dust_puff`'s puffs, `toxic_cloud`'s cloud, `steam_vent`'s puffs and `death_poof`'s puff draw
with a stack: two noises (the second, finer, multiplied in, most of them flowing: bent by a
noise of their own; `toxic_cloud`'s second is cells, `steam_vent`'s both stretched along one
axis of the puff, `death_poof`'s first swirled about the centre), an erosion from 0 at birth to
0.65..0.85 at its death with no glowing band, and a ramp of lightness only (so the colour controls recolour as before). The rest
of each preset is unchanged (the golden stats are identical). Tuned from contact sheets before
and after; left out: `smoke_plume` (thousands of overlapping puffs average the texture away, at
a stack's cost a puff), polar coordinates for `death_poof` (a pinwheel with a hole at its
centre), cells for `dust_puff` (they punched round holes), the erosion's default band (an orange
edge that turned grey smoke yellow). **Verification** (2026-12-11): fmt, clippy (4 configurations), docs, spec coverage 323 of 323, lint-tests, pages-check; core 731 + 2, adapter 388 with `FL_GPU_TESTS=1` (387 and the cross-drive test), editor 298 of 298 with `FL_GPU_TESTS=1`; the golden stats unchanged (the particles are as before). **Review** (independent; each fixed): the descriptions said the noise pans and stretches "up" where it moves along an axis of the puff that turns with it; a stray `rate` the canonicaliser wrote into death_poof's streaks; the texts on `flow` and on erosion from the thin parts; the erosion range in this paragraph; the README's look column; test bounds too loose to fail (now over seeds 0..7: a mean and a least span, a share cleared between a third and nine tenths). **Found by the check** (each fixed, the test failing before): `smoke_trail` is built in, so its Rust snippet was stale (blessed) and the editor's every-parameter test now covered a stack: the ramp's inputs were listed as parameters that refuse every other value (SFX-342 amended: not listed; `get`/`set` still reach them), and the GPU-material test read no stack material (it now reads `ShadeMaterial` and `ShadeMeshMaterial`, and skips what the every-parameter test reports as changing nothing for a documented reason: a stack ignores the look, its ramp is sampled from the curve); `scripts/gallery.sh` asked the editor for its effects before it had read them all (it now waits until every preset asked for is listed); the editor tests' child editors outlived a failed test and held the test run's output open for hours (they are killed when the test ends); the scripts test selected a preset file that may still be loading (now a built-in effect); the `watch` stream ended in a connection reset on Windows, the old flaky `watch_tags_user_and_agent_actions` (the server now closes its writing side and waits for the client; SFX-039 amended). Screenshot: `screenshots/ep24-before-after.png`.

**EP23b verification** (2026-12-10): fmt, clippy (4 configurations), docs, spec coverage 318 of 318, lint-tests, pages-check; core 721 + 2, adapter 380 with `FL_GPU_TESTS=1` (379 and the cross-drive test), editor 298 (297 and the flaky watch test under load, which passes alone). Peak live particles over 6 s (particles / shader version): sword_slash 80 / 41, claw_swipe 120 / 3, magic_circle 358 / 87, energy_orb 128 / 120, tornado 1423 / 207, fire_pillar 291 / 85. Found while building: the editor turns an effect a quarter turn about Y, so a swing in the effect's XY plane is seen edge-on from the gallery's front camera (a ribbon as a vertical line); the swings are shot from the world's +X, their front, as `portal` and `vortex` are (`kit render`'s front is the effect's +Z). A shader arc first faced the camera, which the particles' swing does not (it turns with the entity); now it lies in the swing's plane (velocity orientation, the emitter turned to +Z). That showed a fault in the velocity orientation (SFX-194, amended): the shortest turn of the mesh's +Y onto the velocity turned the mesh about it by an amount that changed with the velocity's heading, so the arc moved round its circle as the effect turned (90° between `kit render` and the editor, which turns an effect a quarter turn); now `velocity_frame` keeps the mesh's +X level and the mesh turns with the effect about the vertical (the same rotation along +Z; in the core and the mesh shader; a test holds it). **Review** (independent; each fixed with a test that failed before it): `size` grew only the particles in the particles versions, not the swings' circles, the claws' spacing or the circle's rings (now their radii and offsets too, and the sparks' place in both); `tornado_shader`'s `amount` at 0 divided by zero, which a slider refuses, so the funnel stayed whole (now it sets the first layer's levels, 0 leaving no dust); the colour controls could not recolour the shader versions, whose hue was in their ramps (`quick` recolours an emitter's colour, not a stack's ramp: now the hue is the surface's colour and the ramp lightness only; the pillar's burning edge keeps its orange, as its control says); the pillar burnt over its last 30 % where its text said half (now from half its life, and it lives until the flames do, 2.6 s); the claws' circles were side by side on x, so their arcs met at the top and bottom (now one centre, 0.12 apart); pools too small for the sliders' tops (the tornado's dust, debris and skirt, the circle's glints, the pillar's embers); the circle's glints drifted 1.26 units, not 2 (now faster); the particles tornado and pillar stood 20 to 30 % taller than their shader versions (slower dust and flames); the shader sword arc covered only the start of the swing's path (now three fifths of the ring, from its top round its right side, as long as the swing lives); texts: the sparks' and embers' lifetimes, the one-shots' lengths, the lowest funnel part's "part below", the funnel's `height`. **Open:** the shader version's arc is a fixed shape where the particles' swing moves; an erosion's edge and a ramp's colours cannot be set by a colour control (the edge keeps its colour); the tubes of `tornado_shader` meet at slightly different widths over their overlap.

## Release as open source (2026-11-28)

The user's plan: build what a release needs and prepare the repository on GitHub first, then
make it public and publish. The guide is an mdBook; the origin story (the port, the
decompilation references) stays in the public files. The repository is private on a free plan:
rulesets, branch protection, secret scanning and Pages cannot be switched on before it is public
(or the plan is upgraded), so REL6 scripts them and REL7 applies them (the user's choice, 2026-11-28, over upgrading the plan). The pack queue below
stays paused meanwhile unless the user says otherwise.

What was found on 2026-11-28: 92 commits on one branch, no tags; 65 messages carry a
`Claude-Session:` link, all 92 a `Co-Authored-By:` line and the author's private mail address;
the three workflows pin every action to a commit and run with `contents: read`; cargo-deny and
Dependabot (cargo, actions) are set up; no rule protects a branch; there is no CONTRIBUTING,
code of conduct, CODEOWNERS or template; `ctl --help` (96 lines) and AGENTS.md agree except for
`raw`, which AGENTS.md does not name; of the five skills only `effect-live-session` is for
people who use the library, and it assumes a checkout (`target/debug/…`).

| Unit | What | State |
|---|---|---|
| REL1 | History: one audit of every commit, one rewrite of the messages and the author's address, one forced push. **Done 2026-11-28.** The audit of all 93 commits' added lines (11 MB of patches) found no personal path, no mail address, no key or token, nothing ever committed under `local/` or `screenshots/`, and no game named but the one the library came from (which stays); the largest file ever committed is 0.8 MB. The rewrite took the `Claude-Session:` line out of 65 messages and set author and committer to the user's GitHub noreply address on all 93; the `Co-Authored-By:` lines stay (the user's choice). Checked against a backup branch: every commit's tree, name, dates and subject identical, the messages identical but for the removed line. `main` was force-pushed (`9cb9c37` became `ea29e2b`); the repository's `user.email` is the noreply address; Dependabot was asked to recreate its two pull requests. **Left for REL7:** the old commits are no longer on a branch, but GitHub keeps unreachable commits (by hash, through old pull-request refs and old workflow runs) until it collects them, so before the repository is public either GitHub's support removes them or the repository is deleted and created again from this history | done |
| REL2 | The agent kit for people who use the library (SFX-250). **Done 2026-11-28.** `simple_effects_editor ctl guide` prints the embedded AGENTS.md without an editor or an address (`control::cli::GUIDE`, the pure `offline`); `control::cli::COMMANDS` is the one list of the 43 commands: the parser refuses any other word, and a test holds the help's entries and the guide (`sfx COMMAND`) to it (on the old guide it failed, naming `raw` and `guide`); AGENTS.md gained `raw`, the installed editor's start line with its own `--effects-dir` and `--export-dir`, and `raw` and `act` examples the default effect accepts (they named a curve's bare path before); `effect-live-session` covers an installed editor; the root has an AGENTS.md pointing to CLAUDE.md and the guide. `just check` 998/998, `just test-gpu` 480/480, spec 250/250. **Review** (independent, read-only): one medium finding and five small ones, the small ones fixed (flags after `guide` and the rule's wording; a reorder in `main` that made `apply -` read stdin before the missing address was reported, undone; the one-directional sync test; the two examples; `--locked`). **The default effects folder** (2026-11-29, an amendment of SFX-083, the user's go): the review's medium finding was that an installed editor's default `--effects-dir` was the folder the presets were built from (`bevy_simple_effects::effects::DIR`, a build-time path: Cargo's registry once installed), listed and saved into. Now a command line without the flag sets `effects_dir_auto`, and `run` takes the pure `config::default_effects_dir`: the presets when started inside the library's repository, else `./assets/effects` when there is one, else none (`save_as` is then refused, naming the flag); a config an app builds itself is unchanged. Pure cases (a checkout, a project, the registry, a git dependency, a moved checkout) and three real starts from different working directories; `just check` 1009/1009 (with REL3's eight tests in the tree), `just test-gpu` 483/483. **Open:** `--export-dir` and `--textures-dir` still default to paths relative to the working directory (`target/simple_effects_editor`, `local/textures`). `cargo install` is true only from REL7 on. A command's sub-forms (`curve … tangent`, `emitter add`) are not compared between help and guide | done |
| REL3 | The guide (SFX-251; SFX-200 amended). **Done 2026-11-29.** An mdBook in `docs/guide/`: nine chapters (introduction, getting started, concepts, the presets, effect files, the editor, working with an agent, performance, determinism and the spec) and a small effect of its own (`embers.effect.ron`). Its Rust is included from compiled examples, with their `use` lines (new: `first_effect`, `presets`, `same_seed`; anchors in `code_effect` and `per_entity`), not doc tests as first planned; ten tests hold the book to the code: the summary and chapters, links, includes and anchors, the effect file reading and playing, preset names, `sfx` commands against `control::cli::COMMANDS`, flags against their program's help, parameter paths against the walked effects, names in code spans (a tripwire against typos, as the rule says), and the build and publishing lines. mdBook 0.5.4 from devenv, pinned in the justfile; `just guide` (in `just check`), `just guide-serve`; `ci.yml`'s lint job and `pages.yml` build the book with the same pinned mdBook and keep its exit status; Pages publishes it under `guide/`; the gallery page and the README link it. Two examples no longer take a preset's name (`code_effect`: `streak_fountain`; the editor's `own_effect`: `own_sparks`, which had replaced the built-in `sparks`). `just check` 1011/1011 with the book built, spec 251/251, `just examples` green; `just test-gpu` not run again (483/483 before it; nothing that draws changed). **Review** (independent, read-only): no wrong API statement; eleven findings, all fixed: shown code without its imports, an installed-editor snippet without an address, a walkthrough that saved into the library's presets, nine statements stronger than the code (prewarm on the GPU, what the editor measures for GPU emitters, when controls restart an effect, what goes into an update, the 10 s prewarm cap, the gallery's scenes), numbers without their conditions, tests looser than the rule, a lost mdBook exit status, no book build before a merge. **Open:** the guide says the crates are on crates.io (true from REL7; the READMEs still say "not yet" and change then); `first_effect` and `presets` are built but were not run on screen; gallery links work only on the published site | done |
| REL4 | The site (SFX-252; SFX-203 amended). **Done 2026-11-29.** A front page `site/index.html`: what the library is, the install lines, three looping clips chosen by the user (`campfire`, `vacuum_explosion`, `wind_gust_debris`) and a card per preset. A page per preset `site/effects/<name>.html`: the still (the clip for the three), the description, the controls as a table, the spawn snippet, and the cost (live particles, draws, lights) with the conditions it was measured under. Stills are lossless WebP, 960×540, in `site/gallery/` (14.7 MB instead of 28 MB as PNG; lossy WebP at any quality drops the renderer's dither and shows bands in the dark gradients); the cards use lossy thumbnails, 480×270 at quality 95, in `site/thumbs/` (0.46 MB). Clips in `site/clips/`: an MP4 (H.264, 960×540, 30 fps) for the pages and an animated WebP (640×360) for the top-level README, rendered frame by frame with the control server (`seek`, then `screenshot --viewport` and `step 2` per frame; no editor code changed) and encoded with devenv's ffmpeg; the two loops cross-fade their end into the half second before their start, the explosion runs 3 s from its start and fades into the empty scene. One data file `site/presets.json`, written by `scripts/gallery.sh` from the library's parser and the editor's `status`; all HTML is generated from it by `scripts/gallery-page.py` (`just pages`), and `just check` and CI fail when the committed pages differ (`pages-check`). Static HTML and CSS: no script, no external request, relative links, both colour schemes, `prefers-reduced-motion` (poster and controls instead of autoplay). **Tests:** `just check` 1018/1018, spec coverage 252/252; `just test-gpu` not run (no Rust that draws changed). Held by tests: every preset's still, thumbnail, card and page; the data against the effect files (name, description, duration, prewarm, the controls with order, kind, range, default, unit, title and description, the capacity sum); the snippet; the cost's moment and motion and the clip entries against the script's tables; the markup; every local reference; the size budgets. Not held: the measured particles, draws and lights beyond their bounds, and what a picture shows (they need the GPU). **Review** (independent): no blocking defect; fixed: the texts claimed more than the tests held (tests added, texts corrected), clips without controls could not be paused, `settled` could loop for ever, a partial run left pictures beside old data (now staged and moved in together), a cost's `copies` ignored, wording and accessibility points. **Open:** (1) no browser has shown the pages (layout, dark mode, phone widths, autoplay, whether GitHub animates the README's WebPs: visible after a push); (2) `fl_beam` (commit `0c031a0`, another session) is on the site with an empty still, a snippet that draws nothing and a description that cites the port's documents: the user decides whether it ships, is left off the site or is reworded; (3) frames are not bit-identical between runs (1 to 3 pixels by one colour step in some frames), and the cost of the four presets pictured in motion (`magic_projectile`, `meteor`, `missile_trail`, `smoke_trail`) changes from run to run, because the node's place depends on the editor's clock; (4) the editor's `status` right after `seek` is stale by one frame, two for GPU emitters (the script waits six frames; the editor is unchanged); (5) a `ctl` call that blocks for ever is not timed out in `gallery.sh`; (6) `guide` and `guide-serve` show the wrong line in `just --list`. | done |
| REL5 | The repository's two branches and community files (SFX-253; SFX-200 amended). **Done 2026-11-29.** `develop` is where the work and its pull requests go and will be the default branch; `main` holds releases only (it receives `develop` at a release; tags `v*` and the Pages site come from it). In the tree: `ci.yml` runs on pushes and pull requests to both branches, `pages.yml` stays on `main`, Dependabot targets `develop`, and a job `release-only` fails a pull request into `main` whose head is not this repository's `develop`, `release/*` or `hotfix/*` (the head's names reach the script through `env`; a test holds that no `run:` script of any workflow contains an expression). `CONTRIBUTING.md` (environment, checks, how a change is made, what stays out, branches, commits, agents, licence), `CODE_OF_CONDUCT.md` (the Contributor Covenant 2.1 by reference, not copied), issue forms for a bug and a feature with `config.yml`, a pull-request template, `.github/CODEOWNERS` (`* @christ0pher`); pointers in the README, the root AGENTS.md, CLAUDE.md, the guide and the changelog. **Tests:** nine (SFX-253), among them a guard that no file of the repository holds an e-mail address (none of the 536 tracked files does); `just check` 1027/1027, spec coverage 253/253. Review: the main session read the diff (text files and one workflow job); the guard script was run by hand against passing and failing branch names. **Open:** (1) the branch `develop` exists locally only after this unit and the settings (default branch, rulesets) are applied at the release by REL6's script; until then the template's `blob/develop/…` links lead nowhere; (2) the code of conduct names no private contact, only the maintainer's GitHub profile and GitHub's "Report content": a private channel is the user's decision; (3) with `develop` as default branch the `github-pages` environment must allow `main` (REL6's script); the site then changes only at a release or hotfix; (4) how GitHub parses the forms, CODEOWNERS and the template, and the guard job on a real pull request, are only visible on GitHub. | done |
| REL6 | Security (SFX-254..SFX-259; SFX-200, SFX-201 amended). **Done 2026-11-29.** **The settings script** `scripts/github-settings.sh OWNER/REPO [--apply]`: without `--apply` it only reads and prints what it would send; with it, it refuses a repository that is not public or lacks `develop` and `main`, stops at the first failed read, and reads every setting back against its file. Payloads in `.github/settings/` and `.github/rulesets/`: default branch `develop`; secret scanning with push protection, Dependabot alerts and security updates, private vulnerability reports; Actions limited to the listed actions, pinned by commit, read-only token, approval for outside contributors' fork runs; Pages by workflow; environment `github-pages` (only `main` deploys) and `release` (only tags `v*`, the maintainer approves). Rulesets: `main` (no deletion, no force push, pull request, 13 required checks, no bypass); `develop` (no deletion, no force push) and `develop-pull-requests` (pull request with the checks; the admin role bypasses, so the maintainer's direct pushes stay possible); `tags` (no deletion, no update) and `tags-creation` (the admin role only). **Workflows:** fixed runner images, `--locked` on cargo (not in the two jobs that change versions on purpose), exact tool versions, a time limit on every job, `--no-fail-fast` on the tests, a seven-day Dependabot cooldown, no cache in the Pages build; zizmor and actionlint in CI and in `just check` (`just lint-workflows`, the same versions); `codeql.yml` (workflows and Rust); `release.yml` (on a tag `v*`: verify the tag is on `main` and equals the version, package, publish the three crates in dependency order by crates.io trusted publishing in a job that compiles nothing, then the GitHub release). `just check` now runs all of CI's clippy commands. **Texts:** `docs/RELEASING.md` (the checklist REL7 follows) and `SECURITY.md` (what protects the repository once the script is applied, and what does not hold against the maintainer's own account). **Tests:** `just check` 1043/1043, spec coverage 259/259; `just test-gpu` not run (nothing that draws changed). **Review** (independent): no blocking defect in the script or the payloads; fixed: the publishing job compiled every dependency with the right to request the publishing identity (split), SECURITY.md said "cannot" where only the maintainer's approval stands, the read-back showed rulesets by name only, gaps in the checklist, a matrix job skipped by a job-level `if` reports no check names, untested sentences (tests added), script messages. **Found on the way and fixed in `4a0e343`:** CI was red since before this unit (an editor test not gated on the `avian` feature; saved effect files with `\r\n` on Windows). **Open:** (1) nothing is applied or proven on GitHub: the payloads' acceptance, the admin bypass on a user-owned repository, the workflows on real runners (the new jobs, CodeQL's Rust analysis of a Bevy workspace within its time limit, `release.yml` end to end), the Windows fix; (2) crates.io allows trusted publishing only for a crate that exists, so 0.1.0 is published by hand with a token that is then revoked (RELEASING.md); (3) the first pull request into `main` needs all 13 checks green, and a red `develop` freezes `main` until fixed or the owner edits the ruleset; if CodeQL's Rust job is slow or flaky, `analyze (rust)` comes out of the two ruleset files; (4) not set: immutable releases; the release workflow cannot verify a tag's signature; apt packages and the stable toolchain of `bevy-main.yml` are not pinned. | done |
| REL7 | The release, starting from one commit (the user, 2026-11-28: "we can squash all to one commit to start the release"): this repository's commits are written into `docs/HISTORY.md` the way the earlier ones were (newest first, full messages and files, found by `scripts/history.py`), the tree becomes one first commit, and the repository is created anew on GitHub from it, which also leaves the old commits behind (see REL1). Then, in the order of `docs/RELEASING.md` (REL6): version 0.1.0 and its CHANGELOG, `develop` and `main` pushed, the repository public, REL6's script applied, the three crates published by hand in order (core, adapter, editor; a crate's first version cannot use trusted publishing) and their trusted publishers configured, then the signed tag (the release workflow makes the GitHub release), Pages checked, the entry in Bevy's assets list. Before it: `fl_beam` decided, the pages seen in a browser, the READMEs' "not on crates.io yet" aligned with the guide. Hashes named in STATUS.md then point into HISTORY.md. **Part 1 done 2026-11-29 (the one commit):** the 103 commits of this repository (SE2f to REL6) are in `docs/HISTORY.md` as its first part, above the 104 of christ0pher/flx, with the trailers left out; `scripts/history.py` shows them as `old` and `flx` and this repository's log as `here`. The user renamed the old repository to `simple-effects-old` (private) and created `christ0pher/simple-effects` anew (private, empty); the tree is its first commit, pushed as `main` and `develop`. The old history stays in the local branch `backup/pre-release-2026-11-29` and is never pushed (its commits before 2026-11-28 are in `backup/pre-rewrite-2026-11-28`, with the private address). **Part 2 done 2026-11-29 (version 0.1.0 as a signed tag, no crates.io; the user: "i only want the crate for now, no need for crates.io for now. i want the first signed tag"):** the workspace is 0.1.0 and the CHANGELOG has its dated section; every text that tells how to get the crates names the tag (`git = …, tag = "v0.1.0"`, `cargo install --locked --git … --tag v0.1.0 simple_effects_editor`) and a test holds those lines to the workspace version (SFX-199); `release.yml` publishes to crates.io only when the repository variable `PUBLISH_TO_CRATES_IO` is `true` and makes the GitHub release either way (SFX-258); `docs/RELEASING.md` is rewritten for a tag-only release with crates.io as a later section (SFX-259). The same day the user loosened the third-party rule to "nothing copied; inspiration is welcome and named" (CLAUDE.md rule 6, CONTRIBUTING.md, the pull-request template), and the dependency and platform sentences were corrected (Avian behind the optional `avian` feature; no platform-specific code in the crates) and are held to the manifests and sources by tests (SFX-253). Signing: this checkout signs tags with the user's SSH key (local git config; the key is a signing key on GitHub). `just check` 1047/1047, spec coverage 259/259. **Part 3 done 2026-11-29 (public, settings applied, the tag):** the user made the repository public; `scripts/github-settings.sh --apply` set the default branch `develop`, the five rulesets, secret scanning with push protection, private vulnerability reports, the Actions policy, Pages by workflow and the two environments, and every setting read back as its file. CI's first full runs found and fixed: the editor exited before its reply to `quit` was written (SFX-037: it now waits for the connection to report the reply written; seen on Linux), and three editor tests that expected `/` in a path inside a message (Windows). The saved-file fix (SFX-028) holds on Windows. CI is green on Linux, macOS and Windows and CodeQL on the workflows and the Rust sources (develop at `390eda4`). Pull request #3 brought `develop` into `main` (`4654f9e`, all 13 required checks green); the tag `v0.1.0` on it is signed with the user's SSH key and GitHub shows it verified; `release.yml` verified the tag, packaged the three crates, skipped the publication and made the GitHub release; Pages deployed the site, the guide and the API docs (<https://christ0pher.github.io/simple-effects/>). **Open:** (1) six CodeQL alerts, read and judged false positives (two egui id salts in `ui.rs` taken for cryptographic salts; four `serde_json::from_str` of the editor's own JSON lines, one in `control/cli.rs` and three in tests), not dismissed: the user decides; (2) the first push into the newly created repository started no workflow (cause unknown; later pushes do); (3) `fl_beam` on the site has an empty still and a description that cites the port's documents; (4) the site's pages are online but nobody has looked at them in a browser, and whether GitHub animates the README's pictures is unchecked; (5) the docs.rs links in the manifests are dead until the crates are on crates.io; crates.io itself is a later step (RELEASING.md); (6) the two Dependabot pull requests (glam, ron) are open against `develop`; (7) the port's pin must name the tag `v0.1.0` or a commit of the new repository | done: 0.1.0 released as a signed tag |
| REL8 | The merge is the release (the user, 2026-12-16: "ideally we just merge the PR and then release is done"; SFX-349 new; SFX-201, SFX-253, SFX-254, SFX-259 amended). **Found:** after the merge into `main` the tag was signed and pushed by hand, from the one machine with the key. **Built:** `.github/workflows/tag.yml`: a push to `main` whose version has no tag yet gets `vX.Y.Z` on its commit, pushed with a deploy key, and the tag starts `release.yml` as before (unchanged); a version that is tagged releases nothing; the run's summary links the pull request that brings `main` back into `develop` (the step 0.2.0 missed). A deploy key and not the workflow's token, because what the token pushes starts no workflow, GitHub refuses it a ref to a commit whose workflow files differ from the default branch's, and a personal repository's ruleset cannot name GitHub Actions as a bypass. Settings: the environment `release-tag` (only `main`), a deploy key as a second bypass of `tags-creation`. The tags are no longer signed. | built 2026-12-16 (`packages.rs`: the workflow's shape on every platform, its two scripts run with a stand-in for git on Unix). Open, the maintainer's: the settings script with `--apply`, then the key ("The key that tags a release" in `docs/RELEASING.md`); the first release made this way is the one after 0.3.0, so the push with a real key has not run yet; `main` back into `develop` stays a click |
| later | A viewer in the browser (WebGPU) on the site | proposed |

## Effect packs: the queue (2026-11-25)

Default effects that make the library useful to games out of the box (research 2026-11-25:
what Unity's Particle Pack and VFX Graph samples, Epic's free Niagara examples, Godot's particle
demo, bevy_hanabi's examples and PopcornFX's library ship, and the effect categories games need;
only categories, no names, numbers or textures from any of them, rule 6). Each pack is a unit of
original presets, made live in the editor (`effect-live-session`) and verified like any unit (a
file with its texts, provenance and named controls, `just check`, screenshots, a gallery image).
Built in this order unless the user reorders; a pack waits for the units in its Needs column.
EP10..EP17 and the features SE21..SE29 come from a second research round (2026-11-25: the
categories asset-store packs fill beyond the engines' samples: status, ambience, movement and
hit feedback, destruction, more weather, sci-fi, strategy and interface, celebration; again only
categories). SE21 (prewarm), SE22 (per-instance controls and targets) and SE18 (distortion,
2026-11-26: `explosion`, `thruster_flame` and `campfire` have their shimmer) are done;
the features serve many packs each. Reordered by the user, 2026-11-26 ("put weather and sci-fi
first"): after SE22 come EP14 Weather and sky and EP15 Sci-fi, then EP10..EP13, EP16, EP17,
and the packs that wait for a feature (EP6, EP7, EP9). Then ("we need SE18 … make it first"):
SE18 (distortion) is built right after SE22 and before those two packs, so EP15 has its
`cloak_shimmer` and `explosion`, `thruster_flame` and `campfire` can get their shimmer. EP15 and EP10 are
done (2026-11-26); EP11 is done (2026-11-28); the queue is paused after it at the user's word.
EP12 is done (2026-12-02), the first of the arena packs' order. EP18 is done (2026-12-02), the second. EP19 is done (2026-12-02), the third. EP20 is done (2026-12-02), the fourth: the arena packs EP12, EP18, EP19 and EP20 are all done.

| Order | Pack | Effects | Needs | State |
|---|---|---|---|---|
| 1 | EP1 Combat | `explosion` (fireball, smoke, mesh debris, sparks, a flat shockwave ring, a light flash), `bullet_impact` (a control for the surface: metal sparks or a dirt puff with chips, along the surface normal), `muzzle_flash` exists | — | done 2026-11-25 (`just check` 775/775, `just test-gpu` 357/357; reviewed) |
| 2 | EP2 Weather | `rain` (velocity-stretched streaks on the GPU, splashes as child effects at a kill plane, flat ripple rings), `snow` (noise drift, wind), `falling_leaves` (tumbling mesh leaves resting on the ground) | — | done 2026-11-25 (`just check` 775/775, `just test-gpu` 357/357; reviewed) |
| 3 | EP3 Feedback | `pickup_sparkle` (a burst and an idle loop), `heal_levelup` (a rising pillar, a vortex spiral of motes, a colour control), `marker_ping` (a pulsing ground ring and a beacon column), `dust_puff` (footsteps, landings) | — | done 2026-11-25 (`just check` 776/776, `just test-gpu` 357/357; reviewed) |
| 4 | EP4 Magic | `magic_projectile` (a glowing orb with ribbon trails and motes shed along its path), `magic_impact` (its burst at the hit, spawned by the game), `spell_charge` (motes and streaks drawn into the hand, the intensity the charge), `shield_bubble` (a shimmering sphere of particles with ripples); `portal` and `spirit_ribbons` exist | — | done 2026-11-25 (`just check` 777/777, `just test-gpu` 357/357; reviewed) |
| 5 | EP5 Water | `fountain` (a jet, falling drops splashing and bouncing in a basin, rings on the water, mist), `water_spray` (a hose or a broken pipe along `+Z`, splashing on the ground), `splash` (a one-shot crown, rings and mist for rain and impacts) | — | done 2026-11-25 (`just check` 777/777, `just test-gpu` 357/357; reviewed) |
| 6 | EP8 Electric | `lightning_arc` (a crackling, branching arc between the origin and a point along `+Z`, a white-hot core in a glow, sparks and a flickering light at both ends), `tesla_coil` (arcs leaping from one point to new random directions at every flicker, a glowing ball, sparks), `energy_tether` (two strands wandering around a line along `+Z`, pulses travelling it, a soft glow) | SE20 | done 2026-11-25 (`just check` 807/807, `just test-gpu` 362/362; reviewed) |
| 7 | EP14 Weather and sky | `sandstorm_dust_devil` (a wandering funnel of lit dust wound up by a vortex, strands that show the spin, grit, scraps, a skirt of dust), `hail` (streaks falling fast, a ball of ice bouncing and rolling out where each lands, ice chips, a puff of frost), `lightning_strike` (one shot: a leader, an SE20 bolt with branches from the sky to the origin in three strokes, a flash, a ring, sparks, smoke and an afterglow on the ground, two lights), `aurora` (two curtains of thin vertical rays on slowly folding paths, bands of brightness travelling along them, colours shifting along and over time), `wind_gust_debris` (dust sheets, streaks of sand, grit and leaves along one direction in gusts, a strength control) | SE21 | done 2026-11-26 (`just check` 938/938, `just test-gpu` 420/420; reviewed) |
| 8 | EP15 Sci-fi | `warp_tunnel` (streaks out of a point ahead and past the viewer, drawn along their real path, faster, longer and brighter with the intensity; a glow and a star at the vanishing point, hoops down the tunnel), `vacuum_explosion` (one shot: a flash, a thin ring in one plane with streaks on its edge, a sphere of sparks, glinting dust and tumbling mesh debris without any field, gas that swells and thins), `tractor_beam` (a cone of light to target 0, rings drawn down it to the source, matter and motes drawn in, a glow and a light at each end), `shield_hit` (one shot at the entity's place and `+Y`: a flash, sparks, three rings that sink with the sphere's curve over a cap of points a glow wave flashes), `cloak_shimmer` (a body-sized volume of `distortion` particles; with the intensity fine points with climbing bands, rising rings and glints) | — (SE22, SE18 for the rest) | done 2026-11-26 (`just check` 961/961, `just test-gpu` 443/443; reviewed) |
| 9 | EP10 Status effects | `burning` (flames running up a body-sized box, tips that stream behind a body that moves, embers, a little dark smoke, a steady and a flickering light, a heat haze), `poisoned` (bubbles rising along the body and bursting into droplets, drips that leave rings on the ground, a low mist), `frozen` (frost mist sinking off the body, shard mesh crystals that cling and break off, frost, glints), `stunned` (five stars circling evenly in a tilted ring over the head, sparkles, a halo), `buff_aura` (a bright ground ring with lights circling on it, motes rising along the body, a light) and `debuff_aura` (a ring of shadow, rings of light closing in on the feet, motes winding down the body, a dark haze); each with `height` and `radius` controls for per-entity bodies | — (SE22; a real body needs SE25) | done 2026-11-26 (`just check` 975/975, `just test-gpu` 457/457; reviewed) |
| 10 | EP11 Ambience | `torch_candle` (a small steady flame with a white-hot heart, a halo, a rare ember and one light that flickers; a `size` control from a candle to a brazier that scales everything; a carried torch's flame stays on the wick and leans back), `fireflies` (a few slow wandering points over a patch, each flashing four times in its life in its own rhythm, two of them carrying a small light; an `area` control), `steam_vent` (lit, sorted steam shot up in a burst every `interval` seconds with a spray of droplets, a thin hiss between; starts in mid-burst), `lava_embers` (embers that flicker and cool as they rise and fine ash over a patch of hot ground, both on the GPU, a shifting ground glow, one light, a low heat haze; an `area` control) `underwater_bubbles` (bubbles of many sizes wobbling up, the large ones faster, a fizz at the source, each gone at the surface a `depth` control sets, where it leaves a ring) and `marker_column` (added by the user, 2026-11-28: a slim, see-through tube of soft light that shows a place, brighter at its foot and fading out toward its top, small motes rising in it slowly and evenly; the quiet one beside `marker_ping`); all six start full | SE21 | done 2026-11-28 (`just check` 995/995, `just test-gpu` 477/477; reviewed) |
| 11 | EP12 Movement and hits | `dash_blink` (a departure poof, a streak along the way to target 0 or a `distance`, an arrival burst with motes gathering), `ground_slam` (shockwave rings flat on the ground, lit dust, mesh chips, a lens on the front), `crit_hit` (a flash, a star, radial streaks, a ring, a light), `spawn_in` (a ring and a column, motes gathering into the body, a flash at 0.8 s) and `death_poof` (the outline bursting, motes drifting out and up, a puff); each with a `color` control; `speed_lines` once SE26 | — | done 2026-12-02 on Windows (`just check` 1011/1014, `just test-gpu` 493/496: the three failures are editor tests that compare paths with `/` and fail on the unchanged baseline there too; reviewed) |
| 12 | EP13 Destruction | `glass_shatter` (lit bouncing shards, glints), `wood_splinters` (long meshes along their velocity, dust), `grinding_sparks` (a spray along a normal), `collapse_dust` (large lit billows), a neutral `liquid_splat` with a colour control | — (pieces that stay need SE27) | queued |
| 13 | EP16 Strategy and interface | `selection_ring`, `move_order` (rotating ground rings), `capture_zone` (a wall of rising motes, intensity the progress), `construction` (dust, sparks, a scan ring); `resource_gather` with SE22 | — (dashed rings: SE23, done 2026-12-02) | queued |
| 14 | EP17 Celebration | `confetti` (tumbling flat meshes), `fireworks` (a rocket trail, a burst at its death, crackle); `soap_bubbles` with SE28, `hearts` with SE23 | — (SE28, SE23 for the rest) | queued |
| 15 | EP6 Textured | `textured_fire`, `textured_smoke` (flipbooks and `six_way` with our own textures), textured debris and leaves cards | SE17 | queued |
| 16 | EP7 Combat II | `heat_shimmer` (over fire and exhausts), the explosion's distortion ring, `scorch_mark` and `bullet_hole` decals | SE18, SE19 | queued |
| 17 | EP9 2D feedback | `jump_dust`, `coin_pop`, `hit_star`, `enemy_poof` for platformers and UI | SE2m | queued |
| 18 | EP18 Disc weapons | `disc_projectile` (a spinning glowing rim, sparks off its edge, a world-space ribbon trail, shed motes), `disc_ricochet` (one shot at a bounce: a flash, a spark fan along the outgoing direction, a flat ring on the surface), `grinding_sparks` (a disc stuck and spinning in a surface: sparks thrown along its plane, a hot spot, smoke; EP13 reuses it), `disc_split` (one shot: a flash and short streaks fanning out where a disc splits), `proximity_mine` (a blinking core and a pulsing warning ring, blinking faster with the intensity) | — (orbiting discs: SE24, its `orbit_discs` added 2026-12-02; cuts in walls SE19) | done 2026-12-02 on Windows (SFX-261; `just check` 1034/1034, `just test-gpu` 516/516; reviewed) |
| 19 | EP19 Elements | `fire_impact` and `fire_line` (a burning strip along `+Z`, a `length` control), `frost_impact` and `ice_shatter` (a frozen body bursting into shards), `shock_impact` (a star of short SE20 arcs, sparks; chains use `lightning_arc`), `toxic_cloud` (a lingering, lit, sorted cloud over a radius), `void_singularity` (a dark core, everything drawn inward, a distortion lens, a collapse and a pop), `steam_screen` (a dense cloud that hides what is behind it), `emp_dome` (a crackling hemisphere and a ground ring) | — | done 2026-12-02 on Windows (SFX-262; `just check` 1055/1055, `just test-gpu` 537/537; reviewed) |
| 20 | EP20 Arena | `area_telegraph` (a ground ring at a radius filling from the centre as the intensity goes 0 → 1, its rim pulsing faster near the end), `jump_pad` (rings and motes rising up a column) and `launch_burst`, `teleporter_pad`, `item_pedestal` (a beam, a spiral of motes, a slow ring; the colour a rarity), `kill_zone_wall` (a cylinder of rising motes and streaks with a shimmer, `radius` and `height` controls) | — (a dashed telegraph ring needs SE23) | done 2026-12-02 on Windows (SFX-263; `just check` 1073/1073, `just test-gpu` 555/555; reviewed) |
| 21 | EP21 Space explosions | `ship_explosion` (the second version of `vacuum_explosion`: the flash ring with a body that slows behind its edge, a torn edge, a shimmer, a rolled tilt; a cloud with three lobes), `missile_explosion` (smaller, faster, hotter, a warm ring), `mine_explosion` (a double flash, a shock shell round from every side, shrapnel riding it); one set of controls for all three (counts, the cloud's colour) and 16 variants each | — | built 2026-12-05 on Windows (SFX-282; tests 1239/1239 with the site made by `just gallery`; `just test-gpu` 602/602; reviewed) |

**Arena packs EP12, EP18..EP20 (planned and built 2026-12-02, with SE23, SE24, SE29 and SE30).** The user's request: the effects a deathmatch
arena shooter whose guns fire small discs needs, the discs augmented with elements and
behaviours (a game of the user's for later). The library ships generic presets only; the game
keeps the rules (cards, element reactions, which effect plays when, who owns a disc).

- **Built on what exists.** One preset serves every player through SE22's per-instance
  controls: each has a `color` (the owner's) and, where an element shows, an `accent`; the
  intensity is the charge, strength or progress. Ribbons (SE3) draw the disc trails as the
  game moves the entity; mesh particles (SE4c) the shards and chips; spawned effects (SE4b)
  chain a hit into its lingering area; SE18 bends the light around the void and the kill zone;
  SE20 crackles the shock; SE5 sorts the clouds; SE21 starts the loops full.
- **Reused, not rebuilt:** `explosion`, `bullet_impact`, `muzzle_flash`, `sparks`, `burning`,
  `frozen`, `poisoned`, `stunned`, `buff_aura`, `debuff_aura`, `shield_bubble`, `shield_hit`,
  `lightning_arc`, `lightning_strike`, `meteor`, `energy_tether` (a drain to the shooter),
  `tractor_beam` (a grapple), `vacuum_explosion` (a shockwave), `portal`, `warp_tunnel`,
  `pickup_sparkle`, `marker_column`, `marker_ping`, `steam_vent`, `smoke_plume`, `cloak_shimmer`,
  `heal_levelup`, `spell_charge`, `lava_embers`, `tesla_coil`, `storm_cloud`.
- **EP12 first.** Its `dash_blink`, `ground_slam`, `crit_hit`, `spawn_in` and `death_poof` are
  the arena's respawn, death, dash, slam and hit feedback, so the proposed order is EP12, EP18,
  EP19, EP20, then EP7 when SE19 lands (scorch marks, frost and cuts left on walls).
- **Readability is part of each preset's check:** an enemy's disc must read against
  `--scene pbr` at distance (a bright core, the trail in the owner's colour, the element only an
  accent); every element has its own shape (fire rises, frost is sharp, shock is jagged, toxic
  is round, void flows inward); anything that hurts an area can be preceded by
  `area_telegraph`; a disc and its trail stay within a particle budget, recorded per preset with
  its cost.
- **Gaps already known:** a burst's count cannot read a control (the split's streak count is
  a density; SE29 for whole numbers; done 2026-12-02: `disc_split`'s `count` is its number of
  streaks, `orbit_discs`' `count` a whole slider), orbiting discs need SE24 (done 2026-12-02: EP18's
  `orbit_discs`), a dashed telegraph ring SE23 (done 2026-12-02: `area_telegraph`'s `dashes`).
- Each pack is a unit (`effects-unit`, made live with `effect-live-session`) with its spec rule
  (SFX-260..SFX-263), screenshots and gallery images. Built at the user's word (2026-12-02:
  "build out everything … building locally in a branch is fine") on the local branch
  `arena-packs`, begun on a base from before the release and moved onto `develop` after
  0.1.0, not pushed until the user has reviewed it; the per-instance variance (SE30) was the
  user's request on the way.
- **Moved onto `develop` (2026-12-02).** The branch's commits were rebased from the old
  `main` onto `develop` after 0.1.0: the rules keep their numbers SFX-260..SFX-278 after
  develop's SFX-259; the CHANGELOG's entries are under `Unreleased`; develop already had the
  `io::to_ron` line-end fix (SFX-028) and the Windows path fix of the editor's tests
  (`390eda4`), so the branch's own versions of both were dropped; `next_seed` joined
  `control::cli::COMMANDS` (SFX-250). The test counts in the pack and unit write-ups above
  were measured on the old base. Then, as REL4 asks of a preset, the 26 presets got their
  stills, thumbnails, data and pages (`scripts/gallery.sh` with their names; this Windows
  machine had no ffmpeg, so its two picture calls went through a stand-in that encodes with
  libwebp through Pillow at the script's settings), SFX-252 amended (`disc_projectile` is
  searched like `magic_projectile`; the data are measured with variance off and intensity
  1), and the guide names the orbit field, the `shape` look, every Nth event, whole-number
  sliders, spreads and `dash_blink`'s target. On `develop`'s base: `cargo nextest run
  --workspace` 1219/1220, `just test-gpu` 587/587, spec coverage 278/278, fmt, every clippy
  command, the test layout, the API docs and `pages-check` green.
  **The stills' budget:** 85 presets' stills are 21.2 MB together, over SFX-203's 16 MiB
  (set for 59 presets, 14.7 MB). Lossy stills band the dark gradients even at quality 100
  (checked on `campfire`'s wall), so the user chose a larger budget (2026-12-02): 32 MiB, in
  the rule and its test, the stills lossless as before. **Open:** (1) `just lint-workflows` (zizmor, actionlint) and `just guide`
  (mdBook) were not run: none of the three is installed on this machine, and the branch
  changes no workflow; (2) `disc_projectile`'s cost, like the other four presets pictured in
  motion, changes from run to run (REL4's open item 3).

**EP1 Combat (done 2026-11-25).** Two files in `assets/effects/`, each with its texts, provenance,
named controls and a gallery image; made offscreen in the editor over its control server and
judged from screenshots (`screenshots/ep1/`), every number invented.

- `explosion` (one shot, 4 s; +Y up, origin on the ground): `flash` (one `glow` quad), `fireball`
  (`wisp` puffs that tear apart and burn away, kept above the ground by a plane), `smoke` (two
  waves of lit, self-shadowed, sorted `soft_glow` puffs, glowing from inside at first), `debris`
  (cube mesh particles with the rock surface, glowing then charred, bouncing), `sparks`
  (`streak`s that bounce), `shockwave` (one `facing: Axis` quad, the `glow` look's rim as the
  ring), `dust_ring` (lit dust born on a ring, running outward); two light layers (on the flash,
  on the fireball's particles); `soft` on the large quads. The intensity is the blast's energy:
  sizes, speeds and lights from 0.4 times at 0 to 1 at 1 (curves of curves over `Intensity`).
  Controls: `size`, `fire_color`, `smoke`, `debris`, `sparks`, `shockwave`, `light`.
- `bullet_impact` (one shot, 1.5 s; +Y the surface's normal, its planes in the effect's frame):
  metal `flash`, `sparks`, `smoke`; dirt `dust`, `chips` (tetrahedron mesh particles), both at
  density 0 until the control; a light on the flash. Controls: `surface` (0 metal to 1 dirt,
  some of both in between), `size`, `amount`, `dust_color`.
- `scripts/gallery.sh` waits until the first preset opens: the server listens before the
  directory's files are loaded, so a first preset that is not built in was refused.
- Gaps found (nothing built for them): `wisp`, `glow`, `star` and `spikes` put their shape in
  the colour only, so under `Alpha` or `Premultiplied` blend their quads show as squares (no
  noise-torn alpha smoke without a texture: SE17, EP6); a burst's count cannot read an input and
  a control belongs to the definition, so the surface is chosen per registered copy, not per
  instance; a light layer's intensity is no control target once it is a curve
  (`effect.quick.light` instead); the intensity and the `size` controls scale sizes and speeds
  but not shape radii, offsets, plane heights, `soft` distances or counts; a mesh particle's
  glow follows its colour (no curve of its own); mesh debris casts no shadows; no distortion
  ring or scorch mark yet (EP7). Review (independent, 2026-11-25) fixed: four `explosion` emitters could not hold what their count controls ask for at 3× (smoke 256, dust_ring 128, sparks 320, debris 96 now; a new test runs every shipped file with each density control at its largest and fails when a driven emitter fills its pool, and another checks every shipped file validates and every control target is a parameter, which no test did for files outside the built-ins; the first test also found `rock_impact` (SE4c) clipping: chunks 64, pebbles 128, embers 48, dust 80 now); the dirt chips flew up to 4 m (now 2 m/s, drag 1.5, a narrower cone); the explosion's light control's text claimed it brightens the particles' glow.

**EP2 Weather (done 2026-11-25).** Three looping files in `assets/effects/`, each with its texts,
provenance, named controls and a gallery image; made offscreen in the editor over its control
server and judged from screenshots (`screenshots/ep2/`, the point-lit scene and the metal one
with `control.ground=-1.2`), every number invented. All three: +Y up, the origin on the ground,
wind along the effect's +X (`field_space: Effect`: turning the entity turns the wind), the
intensity the weather's strength, and a `ground` control (the planes' height, for an effect that
rides on the camera).

- `rain`: `drops` (CPU: `streak`s stretched along their velocity, born in a slab 7.5 up over 8 by
  8 units, 140 to 2200 a second, an air field for the fall and the lean, a kill plane at the
  ground), `sheet` (GPU: 500 to 9000 fainter streaks a second over 20 by 20 units, a near fade),
  `splashes` (a child of `drops` at their death: four droplets in a crown), `ripples` (a child:
  one flat ring, `facing: Axis`, the `glow` look's rim). Controls: `amount`, `wind` (the air
  fields' sideways wind; the slabs move upwind), `drop_length` (the stretch), `splashes`, `ground`.
- `snow`: `flakes` and `big_flakes`, both on the GPU: alpha-blended `soft_glow` dots (`lit` 0.5),
  an air field for the fall and the wind, curl noise for the drift, a plane without bounce and
  with full friction they settle on, fading there at the end of their life; a near fade. 90 to
  2000 small flakes a second. Controls: `amount`, `wind` (the slabs reach further upwind and their
  rates grow with them, so the air over the origin stays full), `flake_size`, `ground`.
- `falling_leaves`: `leaves` (flattened sphere mesh particles, `orient: Tumble`, amber) and
  `gliders` (`orient: Velocity`, flat across their fall, russet), with an air field, curl noise and
  a kill plane; `resting` and `resting_gliders` (children at their deaths: a leaf lying flat,
  `orient: Upright`, for about six seconds, then shrinking away). Controls: `amount`, `wind`,
  `leaf_color`, `leaf_size`, `ground`.
- Gaps found (nothing built for them): a child's count per event is `floor(count × density)`, so a
  density below 1 on one child per event gives none (the `splashes` control drives the rings'
  brightness, the droplets in quarters of four) and there is no "every Nth event" for a trigger
  (SE29, done 2026-12-02: `trigger.every`, which a control can set; `rain`'s `splashes` could
  later thin the splash rings and droplets by it, a ring at one drop in N, instead of their
  brightness and quarters, not rewritten here);
  an emitter with children stays on the CPU, so the drops that splash are a CPU emitter beside
  the GPU sheet; a particle a plane kills dies where its step ended (up to speed × dt behind the
  plane), so its children are born below the ground for a frame and need a plane of their own to
  be put on it; a child takes its parent's place and velocity only (not its seed, turn, size or
  colour), and a tumbling mesh on a plane keeps spinning, so a leaf that lands is replaced by a
  new lying leaf of another turn and tone; no prewarm (a loop starts empty: the snow needs six
  seconds to reach the ground; SE21 added it on 2026-11-25 and the three presets start full); no size per particle for quads (hence `big_flakes`); the wind is a
  number of each air field and a control moves one number, so it blows along one axis and the
  slabs' offsets, extents and rates are compensated by hand per emitter (no wind shared by an
  effect or the app); a quad's fade knows its age only, not the time since it landed (flakes that
  land late lie shorter); additive streaks ignore the scene's light (`effect.quick.brightness` per
  scene) and streaks and thin leaves narrower than a pixel break into dashes far away; mesh leaves
  are ovals (no leaf outline or texture: EP6), cast no shadows and, opaque, cannot fade (they
  shrink); the editor shows no spawned effects, so the splash is child emitters, not a `splash`
  effect per drop (EP5); rain and snow fall through roofs and do not follow the camera (already
  under Later). Review (independent, 2026-11-25): nothing blocking; the splashes' pool raised to 12288 (the tightest margin at every slider's largest), the leaves' landing time and the snow's low-ground fading stated.

**EP3 Feedback (done 2026-11-25).** Four files in `assets/effects/`, each with its texts,
provenance, named controls and a gallery image; made offscreen in the editor over its control
server and judged from screenshots (`screenshots/ep3/`, the point-lit scene and the metal one, from
a third-person camera's distance), every number invented. All four: +Y up.

- `pickup_sparkle` (one shot, about 1 s; the origin at the item): `pop` (one four-pointed
  `spikes` glint), `ring` (one camera-facing ring, the `glow` look's rim, `soft`), `glints`
  (`spikes` stars thrown out, slowed by drag and lifted), `sparks` (`twinkle` dots thrown wider),
  `shimmer` (a looping emitter of glints in a ball around the item, at density 0 until the
  control). The idle shimmer is that separate looping emitter, switched by the control `idle`:
  at 1 it sets the shimmer's density, fades the burst's emitters out and multiplies
  `effect.duration` to 0 (forever), so the same file is the burst of an item collected (0) or
  the endless shimmer of one waiting (1, on a copy registered under its own name). Controls:
  `color`, `size`, `amount`, `idle`.
- `heal_levelup` (one shot, about 3.5 s; the origin on the ground under the character; every
  emitter `space: Local`, so it stays on a character that walks): `ground_glow` and
  `ground_ring` (flat quads, `facing: Axis`: a soft disc for two seconds, two rings running
  out), `pillar` (a beam ribbon straight up, size and colour over `Strip`, its coming and going
  the colour's outer curve over `NodeAge`), `rays` (`streak`s rushing up inside it), `helix_a`
  and `helix_b` (ribbons through particles born at one point each and thrown along the circle:
  a vortex field with pull, drag and an upward pull wind them into a double helix), `motes`
  (`twinkle` motes in the same swirl); one point light over the effect's age. Controls: `color`
  (green heal by default, gold for a level-up; the light follows), `height` (the pillar's top,
  the streaks' reach and the lift of the ribbons and motes), `amount`.
- `marker_ping` (loops; the origin on the ground): `ring` (a flat ring from a repeating burst,
  running out to the radius), `edge` (a thin steady circle at the radius: quads cross-fading
  every second), `spot` (a flat glow flaring with each pulse), `beacon` (a beam ribbon 6 units
  up, fading over `Strip`), `climbers` (`streak`s rising in it). Controls: `color`, `radius`
  (in units), `pulse_rate` (divides the bursts' `repeat`), `beacon` (0 a flat marker only).
- `dust_puff` (one shot, under 1 s; the origin on the ground; the intensity is how hard the
  foot came down, a footstep at 0 to a landing at 1: speeds and sizes as curves over
  `Intensity`): `puff` (alpha-blended lit `soft_glow` puffs born on a small disc aimed outward
  in the ground's plane, drag, a plane), `billow` (a few larger ones rising in the middle),
  `grit` (specks that hop and bounce). Controls: `size`, `amount`, `dust_color`.
- Gaps found (nothing built for them): the editor and the gallery show an effect with its
  origin on the point scene's floor, so `pickup_sparkle` (origin at the item) stands half in
  the floor in its gallery image (as `portal` and `vortex` do); a control is a slider or a
  colour and belongs to the definition, so `idle` is a slider meant for 0 or 1 that also
  multiplies the duration to 0, and the idle item and each heal colour are registered copies,
  not per instance; a `Point` shape throws in every direction, so a ribbon along one path is a
  cone of angle 0 and radius 0 aimed by the emitter's orientation; a helix's radius is a
  balance worked out by hand ((strength / drag)² / pull, the rise lift / drag: no "orbit at
  this radius" field), so `heal_levelup` has a height control but none for its width; a beam
  ribbon's joints have no age, so the pillar comes and goes over the effect's age (it could not
  loop per pulse) and a looping beacon is steady; nothing lives forever, so a steady quad is
  bursts cross-fading; shapes sample at random with no even spacing, so one seed's 40 puffs
  bunch into three or four lobes of the dust ring; `soft_glow` falls off steeply, so a puff
  looks a third of its quad's size (sizes are authored about three times what is seen); the
  flat rings and glows are additive quads a few centimetres over a flat ground (on uneven
  ground they cut into it: decals are SE19); a burst's count cannot read the intensity, so a
  footstep's puff is smaller and slower but as many puffs as a landing's; the metal scene's
  floor is 1.2 below the origin, so ground effects float there (looked at for colour only).
  Review (independent, 2026-11-25): nothing blocking. Fixed: `EffectInstance::is_finished` read the authored duration, not the one the controls set (the running definition's), so `idle` (and any control on `effect.duration`) did not keep an effect from finishing (SFX-192 amended, a test); `dust_puff` read weakly on a grey floor (more and smaller puffs, lighter and denser, a darker billow inside, larger darker grit, the gallery moment later); `pickup_sparkle`'s gallery picture is lifted a unit for the picture only (`lift` in scripts/gallery.sh), its origin stays at the item.

**EP4 Magic (done 2026-11-25).** Four files in `assets/effects/`, each with its texts,
provenance, named controls and a gallery image; made offscreen in the editor over its control
server and judged from screenshots (`screenshots/ep4/`, the point-lit scene and the metal one,
from a third-person camera's distance, still and with the node on the line, at several
intensities and with the controls at other values), every number invented. All four are additive
and unlit, in a violet the `color` control changes (the light with it), each with one point light.

- `magic_projectile` (loops; the origin is the orb, it travels along the effect's +Z, the app
  moves the entity): `halo`, `core` (the `glow` look's white-hot centre) and `glint` (a
  turning `spikes` star), all `space: Local` so they ride on the entity, each a steady glow from
  short-lived quads cross-fading; `trail` and `trail_glow` (ribbons through the origin's own
  path, `strip: Trail`, 0.6 s and 1 s, width over `Strip`, colour over the joints' age); `motes`
  (`twinkle` points, twelve per unit travelled, drag, turbulence, sinking). The intensity is the
  orb's power (the orb's colours' outer curves and the light): at 0 the orb is out while the
  trail and the motes already shed die away. The impact is the separate one-shot below, spawned
  by the game. Controls: `color`, `size`, `trail_length` (the ribbons' seconds and the motes'
  lifetime), `sparkles`.
- `magic_impact` (one shot, about 1 s; spawned at the hit with the bolt's rotation, +Z the
  direction it flew): `flash` (one `glow` quad), `glint` (one `spikes` star), `ring` (one
  camera-facing ring, the `glow` look's rim, `soft`), `streaks` (`streak`s splashing back in a
  wide cone around -Z, drag, gravity), `motes` (`twinkle` points thrown all around and hanging),
  `wisps` (a few `wisp` puffs dissolving); a light flash over the effect's age. Controls:
  `color`, `size`, `amount`.
- `spell_charge` (loops; the origin is the hand; every emitter `space: Local`; the intensity is
  the charge, 0 begun to 1 ready): `motes` (`twinkle` points born at rest in a shell 0.7 to 1.2
  units out) and `streaks` (`streak`s stretched along their motion), both drawn in by a radial
  field with `approach` (their velocity toward the point is a share of their distance, its
  falloff steep toward the middle, so they speed up as they fall in), turned by a vortex around
  +Y and removed by a kill sphere at the core; `ring` (camera-facing rings closing in, a
  repeating burst); `halo`, `core` and `glint` growing and brightening with the intensity
  (sizes over `Intensity`, colours as curves of curves). Controls: `color`, `radius`, `amount`.
- `shield_bubble` (loops; a sphere of 1.2 units around the origin, which goes at the character's
  middle; every emitter `space: Local`; the intensity is the shield's strength): `shell`
  (hundreds of `twinkle` points born at rest on the sphere, held there by a radial field whose
  falloff crosses zero at the sphere, carried around +Y by a vortex against drag, wandering in
  turbulence, two bands of brightness sweeping around through them: a glow wave), `film` (faint
  larger `soft_glow`s the same way), `outline` (a faint camera-facing circle on the silhouette:
  the `glow` look's rim, quads cross-fading), `ripple` (now and then one ring on the surface at a
  random place: `facing: Perp`, sunk toward the centre by a radial field as it widens so its
  edge stays on the sphere) and `ripple_flash` (a child at the ripple's birth: its bright spot).
  The brighter rim comes from the points' and the film's density along the outline, where the
  view runs along the shell. Controls: `color`, `radius`, `flow`, `ripples`.
- `scripts/gallery.sh` has a `follow` hook for a preset whose node moves: the picture is taken
  at the first moment the node flies toward +X at speed, with the camera moved along X to it
  (`magic_projectile`); and `lift` raises the four for their pictures, with the centres of
  their fields and of the glow wave.
- Gaps found (nothing built for them): a ribbon trail and the particles shed live with their
  effect, so a bolt despawned at the hit takes its trail along at once (hence intensity 0 and a
  despawn a second later), and an effect cannot spawn another at its own end (`spawn_effects`
  is per particle event), so the game spawns `magic_impact`; a trail records one joint a frame
  at most and is straight between joints (a bolt at 30 units a second has half-unit segments:
  angular on a curved path); the editor's line moves a node at 4.8 units a second at most, a
  bolt flies several times faster, so the motes' pool for a fast bolt is sized by arithmetic,
  not seen; the node on the line is wherever the editor's clock had it when the preset opened
  (no way to start the path at a known place: the gallery's `follow` hook searches a moment);
  nothing lives forever and quads have no size of their own, so each steady orb is a rate of
  short-lived quads cross-fading; the charge and the shield's strength are the intensity (per
  entity), since a control belongs to the definition, and a burst cannot read the intensity, so
  the closing rings and the ripples come as often at any charge or strength; a control has one
  linear target per path and cannot move a property that is a curve, so the charge's `radius`
  leans on the radial field's `approach` form being free of scale (the pull over `Intensity`
  stays as authored) and the bubble's points grow in number with its radius, not with its
  area, and keep their size; no field holds particles on a surface or moves them along it (the
  hold is a radial spring, the flow one vortex around +Y, slow at the poles); a glow wave's
  bands run by the distance from an axis and around it, not along it, so no band sweeps up the
  bubble, and a wave keeps the shell on the CPU (0.6 ms an update for the 1800 points of
  the largest radius); a ripple is a flat ring sunk into the sphere (right to about 40 degrees
  from its middle; no ring that wraps a sphere) at a random place and time: a hit at a given
  point of the shield cannot be shown by this effect (the app can neither fire a burst nor
  place one), a game spawns an effect of its own there; no look draws a sphere's shell with a
  rim (the rim is density plus a camera-facing circle, which is not cut where the bubble meets
  a wall or the ground, only softened by `soft`); a perp quad takes its normal from its
  velocity, so a ripple creeps along the radius (speed -0.01) to have one; the editor shows an
  effect with its origin on the floor and has no setting to raise it, so a picture of an effect
  with fields is lifted by its offsets, its fields' centres and its wave's centre one by one;
  the metal scene's sphere and capsule stand where a lifted effect is (looked at for colour and
  reflections only). Review (independent, 2026-11-25): one blocking. Fixed: `magic_projectile`'s `sparkles` did nothing, since density scaled rate and bursts but not the particles per unit travelled; the core's density now scales `per_distance` too (SFX-064 amended, a test), which also makes the density controls of `missile_trail`, `meteor` and `smoke_trail` reach their trails; `spell_charge`'s `radius` no longer widens the spheres that remove motes at the core (at 3× they vanished outside it); the gallery's bolt search falls back to 0 instead of stopping the whole run when the core has no particle yet. Open: inside 0.12 units the charge's pull can step a mote past the centre at low frame rates (the kill sphere catches most).

**EP5 Water (done 2026-11-25).** Three files in `assets/effects/`, each with its texts,
provenance, named controls and a gallery image; made offscreen in the editor over its control
server and judged from screenshots (`screenshots/ep5/`, the point-lit scene and the metal one
with the `ground` controls at -1.2, at several moments and intensities and with the controls at
other values; heights and landing places read from `ctl particles`), every number invented. All
three: `+Y` up, pale water as alpha-blended quads that take most of their brightness from the
scene (`lit` 0.6: `soft_glow` drops stretched along their velocity, thin `streak`s, sorted soft
mist), with only the `twinkle` glints and the flat rings (`facing: Axis`, the `glow` look's rim)
additive; world gravity, the water surface or ground a plane in the effect's XZ.

- `fountain` (loops; the origin on the basin's water under the nozzle; the intensity is how far
  it is turned up, a jet of 0.6 units to one of about 2.2: rates and speeds over `Intensity`):
  `column` (a white core of soft puffs over the lower two thirds), `jet` (streaks), `spray` (soft
  drops) and `glints`, all shot up in narrow cones and ended by a kill plane at the surface;
  `drops` (heavy drops thrown wider, the parent of the two children); `splashes` (a child at
  their death: three droplets in a crown that bounce once on a plane) and `ripples` (a child:
  one flat ring); `mist` (large faint puffs carried up, held by drag, sinking and drifting in
  noise). Controls: `height` (the speed of everything shot up, with the core's and the mist's
  lifetimes), `spread` (the cones' angles), `amount`, `mist`, `ground` (the basin's level).
- `water_spray` (loops; the origin the nozzle, the jet along `+Z`, the ground 1 unit below; the
  intensity is how far the valve is open): `core` (white water at the nozzle), `jet`, `spray`,
  `glints` and `drops` as the fountain's, in cones along `+Z` with a little drag, ended by a
  kill plane at the ground; `splashes` (a child of `drops`: three droplets up and forward),
  `spatter` (a child: a soft puff sliding on along the ground, a low haze over the wet patch),
  `ripples` (a child: a faint ring); `mist` along the jet. Controls: `pressure` (speed and
  reach), `spread`, `tilt` (the cones' angle about the effect's X, -30 to 45 degrees; the ground
  stays level), `amount`, `mist`, `ground`.
- `splash` (one shot, over in 1.4 s at `size` 1, about 1.9 s at 2; the origin on the surface at the impact; the intensity is
  the impact, a small drop to a big one: speeds and sizes as curves and curves of curves over
  `Intensity`): `foam` (white water), `crown` (drops in a hollow cone, ended by a kill plane),
  `jet` (heavier drops straight up 0.05 s later), `spray` (finer streaks), `glints`, `mist`,
  `rings` (three rings from three bursts) and `ringlets` (a child of `crown`: a small ring where
  each drop falls back). Controls: `size`, `amount`.
- `scripts/gallery.sh`: `lift` raises `water_spray`'s nozzle a unit and sets its `ground`
  control to 0 for the picture (the point scene's floor is at the origin).
- Gaps found (nothing built for them): a trigger takes every event of one parent (no "every Nth",
  no second parent; SE29, done 2026-12-02, added `trigger.every`: `fountain` and `water_spray`
  could later let the many soft drops splash at one in N instead of only the sparse heavy
  drops, not rewritten here), so only the sparse heavy drops splash and ring while the streaks and soft
  drops end silently at the plane, and `water_spray` needs a child emitter per answer of the
  ground; a control's map is linear (no power), so the fountain's `height` is a speed (the top
  goes with its square) and the splash's `size` moves speeds by 0.5 + 0.5 × the control to come
  out near the square root; planes lie in the effect's frame and know no scene geometry, while
  gravity is the world's, so a tilted entity tilts its ground (hence the `tilt` control on the
  emitters' orientations and "keep it upright"), the ground is a height the game sets, and
  water falls through anything else; a lifetime is fixed at birth and a particle whose life
  ends in the air fires its death children there, so everything a kill plane ends lives 2.6 or
  3 s (`splash`'s 2.2 s), longer than any flight its controls allow, and nothing can fade just before it lands; a
  child takes a share of its parent's velocity (`inherit_velocity`) but nothing reflects it off
  the plane it died on, so the spray's splashes lean forward by a fixed cone instead; no prewarm (the fountain is dry for
  1.3 s; SE21 added it on 2026-11-25: `fountain` and `water_spray` start running); a spawned effect (`spawn_effects`) plays at intensity 1 at the identity rotation, and
  the editor shows none, so `splash` for raindrops is a registered copy with a smaller `size`
  and `rain` keeps its child emitters; water has no refraction, reflection or specular light
  (lit pale quads and `twinkle` glints stand in; distortion is SE18), and `lit` below 1 leaves
  the rest of the colour glowing in the dark; the rings are additive (the `glow` look is a
  square under alpha), so they cannot darken or be lit, and on uneven ground they cut into it
  (decals: SE19); `soft_glow` mist puffs show as discs when few (many faint ones instead; no
  noise-torn alpha without a texture: EP6); a burst's count cannot read the intensity, so a
  small drop's splash has as many drops as a big impact's, only smaller and slower; the point
  scene's floor is at the origin, so the spray is lifted for its picture. Review (independent, 2026-11-25): nothing blocking. Fixed: `water_spray`'s `core` had no ground plane, so at a low tilt or a high ground its puffs passed under the ground (a kill plane, moved by `ground`); the gap list's velocity inheritance and lifetimes; `splash`'s duration stated at `size` 1. Open: `water_spray`'s `ground` allows 0 (only the gallery needs it), where the lower half of the cone ends at the nozzle.

**EP8 Electric (done 2026-11-25).** Three files in `assets/effects/`, each with its texts,
provenance, named controls and a gallery image; made offscreen in the editor over its control
server and judged from screenshots (`screenshots/ep8/`, the point-lit scene and the metal one,
at several moments, since every flicker is another shape, at intensity 0 and 1 and with the
controls at their ends), every number invented. All three loop, are additive and unlit and are
made of SE20's jittered beams; their lights follow particles (`spread: Particles`), so they
flicker or travel with the effect.

- `lightning_arc` (the origin one end, the other 4 units along `+Z`; the intensity is the arc's
  power): `glow` (a soft blue beam ribbon of 28 segments: a crackle of 0.13 units chosen anew 16
  times a second on a sway of 0.3, three branches toward the far end) and `core` (a thin band
  with the `glow` look's white-hot middle), two emitters with the same beam, jitter numbers and
  seed, so they take the same shape; `flare_a` and `flare_b` (short-lived glows at the two
  ends, which hide the bands' blunt ends), `sparks_a` and `sparks_b` (streaks thrown from the
  ends, falling); a light layer on each flare. Controls: `color`, `length` (both beams' `to`,
  the far flare and sparks), `crackle` (the amplitude), `branches` (their number), `flicker`
  (the jitter's rate and the flares' turnover).
- `tesla_coil` (the origin the top electrode, `+Y` the way the crown points; the intensity is
  the coil's power, five short dim arcs to twelve long ones): `crown`, `arcs` and `tendrils`,
  three fans of arcs 15, 46 and 82 degrees off `+Y`; `ball` (the flickering glow they leave),
  `sparks`; a light on the ball. Controls: `color`, `reach` (the fans' scale), `spread` (their
  angles), `arcs` (their number). **Why branches and not a beam per arc:** an arc that is a
  beam of its own ends where its `to` says, and only an authored animation can move that, the
  same for every coil; a branch's side and length are chosen from the effect's seed at every
  flicker tick, so the arcs are random, re-chosen on the flicker, different per coil, and three
  emitters draw up to twenty-four of them. So each fan is the branches of a stem of two
  segments from 1.2 units below the origin to 1.2 above: its one inner joint is the origin,
  where every branch forks, and its two halves are longer than the ribbon's `max_link` and so
  never drawn.
- `energy_tether` (the origin one end, the other 5 units along `+Z`; the intensity is the link's
  strength): `haze` (a wide faint straight beam), `strand_a` and `strand_b` (beams of 48
  segments with a wander of 0.42 units and a crackle of 0.012, each its own seed and drift, so
  they cross and part around the straight line; one band each, the `glow` look's white middle
  in a coloured falloff), `pulses` (glows travelling the straight line from the origin to the
  far end in 2 s, `space: Local`), `motes` (twinkling points born on the line), `anchor_a` and
  `anchor_b` (a steady glow at each end); two lights riding on the pulses. Controls: `color`,
  `length`, `wander`, `pulse_rate`.
- The far end: a beam's `to` is a point in the effect's space, so a game turns the entity
  (`+Z` from one end to the other) and sets the `length` control on a registered copy, or
  scales the entity along its `Z` by distance over length for a moving target (the joints, the
  far end's emitters and the `Local` pulses all go through the transform).
- `scripts/gallery.sh`: `lift` raises the three a unit (the coil 1.3) for their pictures.
- Gaps found (nothing built for them): a control's target must be a float parameter (SE29, done
  2026-12-02: a slider may now set a whole-number parameter but a capacity, so
  `lightning_arc`'s and `tesla_coil`'s `branches` and `arcs` could later set
  `strip.jitter.branches.count` and the segments directly, and `ctl set` on them would show;
  not rewritten here), so the
  branches' number, a beam's segments and a capacity (integers) cannot be on a control: the
  number of branches is set by an animation over the intensity (`animate:
  strip.jitter.branches.count`, which also gives fewer branches at a lower intensity) whose top
  key the `branches` and `arcs` controls move, the number in the parameter list is then
  not the running one (the animation sets that; `ctl set` on it does nothing), and a longer arc or tether keeps its
  segments (coarser); branches fork only off inner joints of their beam, all at one angle off
  it and never again, so a fan of arcs from a point is the unseen stem above, its root thrown up
  to a third of a unit off the origin by the stem's own crackle and sway, one polar angle per
  fan (hence three fans) and no forks on the coil's arcs; the stem is left out by `max_link`, a
  world length, so the coil is sized by its `reach` control (which also scales the crackle, the
  sway and the widths) and holds for an entity scale of about 0.6 to 2 only; a beam's `to` is
  the definition's, not the entity's (no target entity or point per instance: the transform
  turns and stretches it; an animation of `strip.to` over an `Input::Param` would set it per
  entity but then no control could, not used); particles cannot follow a beam, so the tether's
  pulses run the straight line while its strands wander around it; `Strip` runs along the beam
  and along each branch with the same curves, so tapering the branches' tips also thins the
  arc's far end (under the flare) and without it branches end blunt; a core and its glow must
  repeat the same jitter numbers (every control has a target on each), and a band wider than
  its segments shows its mitres at sharp bends (a blocky glow around a jagged core: the glow
  bands are kept narrow, and the coil and the tether draw core and glow as one band with the
  `glow` look); every beam's flicker ticks at multiples of its period from the effect's start
  (the fans have three rates so they do not change in step) and a light's intensity has no
  noise or random input, so the lights flicker by following short-lived flare particles
  (smoothed over 0.04 s), which a `flicker` control can speed up while a curve's time base it
  could not; a beam's joints are no particles (`status` and `particles` show 0), so whether
  every branch fits the capacity is arithmetic (segments + 1 plus the largest number of
  branches times their segments + 1), not read; `ctl get` shows a parameter as authored, not as
  the controls made it (the controls were checked by eye and with `particles`); the editor
  cannot raise or scale an effect's node (lifts by offsets, the entity's Z scale reasoned from
  SFX-223's transform, not seen), and the metal scene's capsule lies along the editor's `+X`,
  where an effect's `+Z` runs (looked at lifted over it). Review (independent, 2026-11-25): nothing blocking (the branch-count animation, the coinciding bands, `max_link` and the Z stretch verified, every pool and branch fits at the controls' largest). Fixed: the parameter list's count is not overwritten but simply not the running one; `branches` is rounded; a Z stretch also changes the branches' angle.

**EP14 Weather and sky (done 2026-11-26).** Five files in `assets/effects/`, each with its texts,
provenance, named controls and a gallery image; made by an agent offscreen in the editor over its
control server and judged from screenshots (`screenshots/ep14/`, the point-lit scene, at several
moments and intensities, with the controls at other values), every number invented. The pack
builds nothing in the library; its rule SFX-246 records what the files claim and
`tests/it/weather_pack.rs` (17 tests, on the core's CPU twin) checks it. All five: `+Y` up, the
origin on the ground; four loop and are prewarmed (SE21), `lightning_strike` is one shot.

- `sandstorm_dust_devil` (loops, prewarm 5 s; the intensity is the devil's strength): `skirt`
  (large faint puffs born on a ring around the foot, drawn in and around), `dust` (the column:
  lit, self-shadowed, sorted `soft_glow` puffs born on a small ring and wound up by a vortex
  about `+Y` against the drag of an air field that also lifts them; the vortex's pull is a
  curve over the particle's age, 34 down to 4.6, and a puff's height follows its age, so the
  funnel widens upward; `response_jitter` fills it), `ropes` (paler puffs stretched along their
  velocity with hardly any response jitter: they keep to the funnel's surface and show the
  spin), `grit` (dark specks whipped round wider, falling and bouncing), all four simulated on
  the GPU, and `scraps` (a few flattened sphere meshes tumbling up it). The column wanders:
  four animations on each emitter (its offset's and its vortex's centre's `x` and `z`, two
  looping curves over the effect's age). Controls: `amount`, `height` (the lift), `width`
  (divides the pull's keys), `grit`, `dust_color`.
- `hail` (loops, prewarm 4 s; the intensity is how hard it hails): `stones` (CPU: alpha-blended
  half-lit soft streaks along their velocity, born in a slab 9 up over 8 by 8 units, 25 to 300
  a second, an air field for the fall at 15 units a second and the lean, a kill plane at the
  ground, a near fade), `sheet` (GPU: 150 to 2200 fainter ones over 22 by 22 units),
  `bouncers` (a child of `stones` at their death: one sphere mesh thrown back up in a cone,
  gravity, a plane with restitution 0.42 and friction 0.35, so it bounces two or three times,
  rolls out, lies and shrinks away at the end of 3.2 s), `chips` (a child: five short streaks
  in a low crown) and `puffs` (a child: one small lit puff). Controls: `amount`, `wind` (the
  slabs move upwind), `stone_size`, `bounce` (the plane's restitution), `ground`.
- `lightning_strike` (one shot, over within 3 s; the origin is
  the strike point; the intensity is the strike's size: the bands' width, the branches' number
  from one to five, the size of the flash, the glare and the ring, the sparks' speed): `glow`
  and `core` (two beam ribbons of 44 segments from 14 units up and 1.6 to the side down to the
  origin, with the same jitter numbers and seed, so one shape: a crackle of 0.34 units and a
  bend of 0.9 that hold for the whole strike, `flicker` 0, each instance its own; branches 34
  degrees off the bolt, downward), their colour a curve of curves over the effect's age and
  the place along the band: a dim leader whose head runs down the band in the first tenth of a
  second, the return stroke at 0.1 s, weaker strokes at 0.215 and 0.325 s, the channel's
  afterglow until 0.85 s; `sky_flash` (a soft glow at the top at each stroke), `ground_flash`
  (a white-hot glow at each stroke, `soft`), `star` (a four-pointed `spikes` glare), `ring`
  (one flat quad, `facing: Axis`, the `glow` look's rim), `scorch` (a flat soft disc cooling
  from white-blue through orange to dark red), `sparks` (streaks thrown up, bouncing), `smoke`
  (lit sorted puffs); two point lights (2.4 units over the strike point, half way up the bolt)
  over the same timeline. Controls: `color`, `height`, `lean`, `crackle`, `branches` (the
  animation's top key, as `lightning_arc`), `sparks`, `light`.
- `aurora` (loops, prewarm 10 s; the intensity is its activity: the rays' brightness and the
  light): `curtain` and `far_curtain` (ribbons through their own particles, which are born at
  one point three a second, leave fast, are slowed by an air field to 2.6 and 2.9 units a
  second along `+Z` and bent by curl noise, so all take one slowly folding path 8 and 11 units
  up; their colour a curve of curves over the effect's age, back and forth over 34 s, and the
  place along the band), `rays_green`, `rays_violet` and `rays_far` (children at an interval:
  each particle of a curtain leaves a `streak` every 0.07 to 0.11 s, a thin quad stretched 7
  to 11 times along its slow fall, so a vertical ray 3 to 5.5 units tall, brightest at its
  lower end; the violet ones are born 1.6 units higher and are taller and fainter; a glow wave
  on each sends bands of brightness along the curtain, the violet rays' half a band out of
  step with the green ones', so the colour shifts along it); one point light of the aurora's
  colour. Controls: `brightness`, `hue`, `rays` (divides the interval), `ray_length`, `folds`
  (the noise), `height`.
- `wind_gust_debris` (loops, prewarm 7 s; the wind along the effect's `+X`, `field_space:
  Effect`; the intensity is how much the wind carries): `dust` (lit sorted puffs stretched
  along the wind, low over a patch 12 by 6 units), `streaks` (thin pale puffs stretched 13
  times along their motion, racing over the ground on wavy paths), `grit` (specks thrown up
  off the ground, hopping on), all three on the GPU, and `leaves` (flattened sphere meshes
  tumbling and skipping). Every rate is a curve of curves over the intensity and the effect's
  age, looping every 5 s: a gust (the prewarm is one gust and 2 s into the next, so a start
  is in mid-blow, where the air is fullest).
  Controls: `strength` (times each air field's wind along `+X`), `amount`, `leaves`,
  `dust_color`, `leaf_color`, `ground`.
- `scripts/gallery.sh` has a row for each of the five (no lifts: all stand on the floor).
- **SFX-231's list:** its test (`preset_files.rs`, `PREWARMED`) holds the list of the
  prewarmed presets; the pack's four rows (`aurora` 10, `hail` 4, `sandstorm_dust_devil` 5,
  `wind_gust_debris` 7) were added by the user's decision (2026-11-26: the builder's edit of
  that test had been refused by the permission system, so it was put to the user).
- **No target:** `lightning_strike` follows no target: SFX-239 says no other preset than
  `lightning_arc` does and its test holds that list. It would be three `Follow` entries (the
  offsets of `glow`, `core` and `sky_flash` to target 0, tried and seen working: the bolt
  then comes from a cloud's place) once that rule may be amended.
- **Review** (independent, read-only, 2026-11-26; nothing blocking) found and fixed, each with
  a test that failed before: `wind_gust_debris` started at the emptiest moment of its gust
  (about a quarter of its peak; the prewarm is now 7 s, 2 s into a gust); `hail`'s `wind`
  moved the slabs upwind by 0.53 units for each unit a second where the stones drift 0.322
  in their fall, so in a strong wind they landed 1.25 units upwind (now 0.322, and the
  file's offsets are the control's default); `lightning_strike`'s `branches` at 0 left one
  branch at low intensities (the control now also sets the animation's low key, a fifth of
  the top); its `lean` at 0 was not straight down (the bands' offset had a fixed `z` of -1,
  now 0) and its light in the air stayed at 7 units whatever the `height` (now half the
  bolt's top by both controls). Tests added for the strokes' timeline (bursts, lights and
  bands at 0.1, 0.215 and 0.325 s) and the GPU `sheet`'s slots; three texts corrected.
  Sound in its reading: axes and signs, every reference and animation path, the GPU
  emitters, capacities at every slider's end, no existing test changed.
- **Cost, measured** (the CPU twin, a debug build, so an upper bound): the first frame with
  its prewarm takes `sandstorm_dust_devil` about 370 ms (300 CPU steps of 3,300 particles:
  its 20 animations make its GPU emitters unsteady, SFX-229, and each update walks the
  parameter tree once per animation; 1.7 ms a frame after), `aurora` 83 ms, `wind_gust_debris`
  82 ms, `hail` 35 ms; these three then take about 0.3 ms a frame. Spawn the dust devil
  ahead of when it is seen, or set its `prewarm` lower. `hail` holds about 960 mesh balls at
  its defaults (at most 2,400 with `amount` at 2), the most of any preset.
- **Known and left:** a child's count is whole (EP2), so at any LOD or effect density below
  1 the aurora's rays and the hail's balls and puffs (one a parent) are not born at all;
  about one branch in five of a strike ends under the ground (an opaque ground hides it);
  the gust's patch is where the debris is picked up, it is carried on some 10 units
  downwind and further with more `strength`.
- Gaps found (nothing built for them): a trigger knows a parent particle's birth, death and
  age, not its bounce, so a stone that lands dies on a kill plane and a child ball is thrown
  up in its place (it takes none of the stone's motion but a share of its velocity, and only
  the first landing throws chips); a particle a plane kills dies up to speed × dt behind it
  (a quarter unit at 15 units a second), so the ball is under the ground for the frame it is
  born in (EP2 named this for quads); a control cannot add to what another control sets, so
  `stone_size` cannot raise the plane that `ground` places and the largest balls sit a little
  into the ground; the falling stone is a streak (no motion blur for meshes) and the lying one
  a mesh; a property has two inputs at most, so the strike's timeline (the effect's age and
  the place along the band) leaves no room for the intensity (its brightness and its lights
  do not follow it) and none for a control that stretches the timeline (its keys are fixed
  times); `Strip` runs along each branch from its root with the same curves (EP8), so the
  leader lights every branch from its root at once, also those its head has not reached yet;
  a glow band wider than its segments shows its mitres at sharp bends (EP8), so the bolt's
  glow is kept under 0.8 units; a plane's point, a light's offset and an `Axis` quad's plane
  cannot follow a target (offsets, beam ends and three fields' centres can), so a strike is
  spawned at the strike point and could only take its top from a target; only a
  velocity-stretched quad is longer than wide, so an aurora's ray is a streak along a slow
  fall, anchored at its middle or its tail (not its head: the curtain's lower edge is as
  ragged as the rays' lengths differ) and moving while it shows; a child gets its parent's
  place and velocity, not its age or its place along a ribbon, so rays cannot fade toward a
  curtain's ends (the curtain thins out instead: its particles leave fast and live 6 to 10 s)
  and cannot take the ribbon's colour at their place (two ray emitters with glow waves out of
  step instead); a glow wave's bands go by the distance from an axis (EP4), so bands along a
  curtain need an axis far off its start and bend with it; every particle of a curtain leaves
  its rays at the same ages, so at the same places of the path (a comb a quarter unit apart,
  loosened by the rays' box); a child's count is `floor(count × density)` (EP2), so the
  `rays` control divides the trigger's interval instead; curl noise bends a path in every
  direction (no noise held to a plane), so the curtains also rise and dip by a few units; a
  prewarm is 10 s at most, so a curtain is as long as its particles travel in 10 s; no field
  depends on height or holds an orbit at a radius (EP3), so the funnel's widening is the
  vortex's pull over the particle's age and its radius the balance (strength / rate)² / pull
  worked out by hand, and `width` divides twelve keys one by one (a control cannot scale a
  curve); an effect has no path of its own, so the devil's wander is four animations on each
  of its five emitters and has no control (its animated GPU emitters' prewarm is played on
  the CPU, SFX-229); every emitter of the wind gusts in step and over the whole patch at once
  (a rate cannot depend on a place: no gust front that travels), and the wind's speed is
  steady (an animation of the air's wind over the effect's age is possible, a control can
  multiply an animation's keys, but it makes the GPU emitters unsteady: tables every update
  and a prewarm on the CPU); `soft_glow` dust shows as round puffs when few (no noise-torn alpha
  without a texture: EP6) and mesh leaves and scraps are ovals; the editor's point scene has
  a wall 6 units behind the origin, so the aurora is built at the size of a stage set along
  the editor's left to right (the effect's `Z`) and a game scales it.

**EP15 Sci-fi (done 2026-11-26).** Five files in `assets/effects/`, each with
its texts, provenance, named controls and a gallery image; written as files by an agent, played
offscreen in the editor over its control server and judged from screenshots
(`screenshots/ep15/`: the point-lit scene, the metal one and a textured floor for the cloak, at
several moments and intensities, with the controls at other values), every number invented.
The pack builds nothing in the library; its rule SFX-247 records what the files claim and
`tests/it/scifi_pack.rs` (23 tests, on the core's CPU twin) checks it. All five are made for
space (no ground, no gravity), additive and unlit but the explosion's mesh debris, and run on
the CPU without animations; `warp_tunnel` and `cloak_shimmer` loop and are prewarmed (SE21),
`tractor_beam` loops and starts as a beam switched on, `vacuum_explosion` and `shield_hit`
are one shot.

- `warp_tunnel` (loops, prewarm 5 s; the origin the viewer, `-Z` the way it flies; every
  emitter `space: Local`; the intensity the drive, a cruise at 12 units a second to the warp
  at 96): `streaks` and `fine` (`streak`s stretched along their velocity and laid along their
  real path, `velocity_axis.world`, born on discs 44 units ahead, 1.4 to 7 and 3 to 17 units
  from the axis; a radial field centred 2000 units ahead pushes them along `+Z` against a
  drag of 3 a second, the push a curve over the intensity, so streaks in flight speed up with
  it; rates that rise with the speed keep about 265 and 640 in the tunnel; a kill box 8 units
  behind the origin), `rings` (flat hoops across the path, `facing: Axis`, none up to
  intensity 0.35), `glow` (a wide lorentzian glow at the vanishing point from cross-fading
  quads) and `core` (a `spikes` star with a lens bar); one light 9 units ahead. Controls:
  `color`, `speed` (the birth speed, the push and the rates; divides the prewarm), `length`
  (the stretch), `amount`, `radius`, `glow`, `rings`, `light`.
- `vacuum_explosion` (one shot, `duration` 0.5 s, over within 4.5 s; the intensity the
  blast's energy, 0.55 to 1 times its sizes and speeds): `flash` and `glint` (one `glow` quad,
  one `spikes` star), `ring` (one `facing: Axis` quad in the effect's XZ plane, the `glow`
  look's rim, growing at a steady 21.3 units a second) and `ring_sparks` (150 streaks born
  with it on a circle in that plane, aimed outward at the ring's own speed, so they ride its
  edge), `core`, `gas` (90 `wisp` puffs that swell, cool to a dim violet and thin), `debris`
  (44 tetrahedron mesh particles, tumbling, glowing then dark), `sparks` and `glitter`
  (`twinkle`); no emitter has a field, so every particle keeps its birth velocity bit for
  bit; one light flash. Controls: `size`, `fire_color`, `ring_color`, `debris`, `sparks`,
  `ring`, `light`.
- `tractor_beam` (loops, no prewarm; the origin the projector; the far end follows target 0,
  else 6 units along `+Z`; the intensity its power): `haze` and `core` (straight beam
  ribbons of 12 segments, the body widening from 0.3 to 1.2 units, the thread swaying 0.05
  units; `BeamEnd` follows), `rings` (one ring every 0.45 s born at the far end, `facing:
  Perp`, drawn to the origin by a radial field in its `approach` form: its velocity 1.1
  times the way left, eased in at 6 a second, so a ring's share of the way at an age is the
  same on a beam of any length; its size over its age is a quarter more than the body's
  width where it then is, the keys computed from that law), `stream` (streaks born in a ball
  at the far end, drawn in by the same field), `motes` (`twinkle` points drawn to the far end
  and swirled, both fields' centres following the target), `grip` and `source` (glows at the
  two ends); a light at the source and one on `grip`'s particles. Controls: `color`,
  `length`, `width`, `pull` (the pulls, their easing and the rates times it, the lifetimes
  and the rings' interval over it: the same paths in that much less time), `rings`, `motes`,
  `light`.
- `shield_hit` (one shot, `duration` 0.6 s, over within 1.1 s; the origin the hit point and
  `+Y` the shield's outward normal, the sphere's centre its `radius` behind the hit; the
  intensity how hard the hit is): `flash`, `glint`, `film` (a soft disc in the surface's
  plane), `ripple` (three `facing: Axis` rings born 0.1, 0.3 and 0.5 s after the hit, growing
  at 1.6 units a second in radius and falling toward the centre at `speed² / radius`, a
  gravity in the effect's frame, so their edges stay within 2 % of the sphere out to 37
  degrees), `cap` (700 points on the sphere within 43 degrees of the hit, a cone's shell with
  linear sampling, dark but where a front of their glow wave passes: five fronts a second at
  the rings' speed), all `space: Local`, and `sparks` (in the world, a cone about the
  normal, drag, no gravity); one light. Controls: `color`, `radius` (sets the sphere and
  scales the ripple with it), `ripples`, `sparks`, `light`.
- `cloak_shimmer` (loops, prewarm 3.5 s; the origin the body's middle, every emitter `space:
  Local`; the intensity how much of the cloak shows, 0 only the bending): `sheen` (fine
  `twinkle` points thrown outward from a line, the body's axis, against a drag, so they hang
  in a shell 0.3 to 0.63 units out; a glow wave measured from an axis 30 units below sends
  bands up through them), `rings` (flat rings rising from 0.9 below the origin at 0.55 units
  a second), `glints` (`spikes` stars thrown from the axis that flash once they are at
  rest), `bend` (the last emitter: a dozen `distortion` particles in a box, strength 0.045,
  the same at any intensity). `sheen` and `glints` move closed (SFX-180), so where they
  come to rest does not depend on the frame rate. Controls: `bend`, `color`, `size`,
  `glints`, `sheen`.
- **The hit's place:** `shield_hit` follows no target. A target moves a point (an offset, a
  beam's end, three fields' centres) and cannot turn anything, while the rings' plane, the
  cone the cap is cut from, the wave's axis and the sparks' cone all need the surface's
  normal; so the effect is spawned at the hit with its `+Y` along the normal (as
  `bullet_impact` takes its surface) and each instance gets its shield's `radius` through
  `EffectControls` (SE22).
- **The three lists:** the tests of SFX-231, SFX-239 and SFX-245 in `preset_files.rs` each
  hold a list over every shipped preset; the builder left them alone and named the rows, the
  three rules' texts are amended, and the rows were added at the review (the queue's own
  plan: `tractor_beam` with SE22, `cloak_shimmer` with SE18; the user was told beforehand):
  `PREWARMED` has `cloak_shimmer` 3.5 and `warp_tunnel` 5; the following presets have
  `tractor_beam` (`haze` and `core` `BeamEnd`, `rings`, `stream` and `motes` `Offset`,
  `motes` `FieldCenter(0)` and `FieldCenter(1)`, `grip` `Offset`, all target 0); the bending
  presets have `cloak_shimmer` (`bend`, `bend`). Two of those tests were renamed to what they
  now hold (`the_presets_that_follow_a_target_say_so`,
  `the_presets_that_bend_the_air_do_it_lightly_and_a_control_turns_it_off`); nothing they
  demand was changed. `cloak_shimmer` meets what SFX-245's test demands as it is (the
  last emitter, one control `0..2` on `look.strength`, a strength of 0.045): a subtle wobble
  is what the cloak is.
- **Review** (independent, read-only, 2026-11-26) found and fixed, each with a test that
  failed before: on a projector that moves, `tractor_beam`'s rings, stream and motes were
  left behind (world particles drawn to a moving origin settle `speed / 1.1` behind it: a
  ring 1.3 units off the beam after half a second at 3 units a second); `rings`, `stream`,
  `motes`, `grip` and `source` are now `Local` and ride along (what is on its way when the
  target moves across the beam keeps to the line from where the target was at its birth:
  said in the text). Also: `vacuum_explosion`'s `size` made its streaks long with the
  square of the size (20.7 units at 4 for 1.35 at 1; the control now divides the two
  stretches, so a streak is 4 times as long); `shield_hit`'s points had faded under the
  second and third ring (they now live 0.92 to 1.08 s and are lit in full for the first six
  tenths; still over within 1.1 s); the round-trip check of the sliders was a tautology
  (it now also demands that the slider at its largest changes the running definition);
  tests added for a slow tunnel starting full and for a jump of the intensity on a full
  tunnel at the largest `amount`; two texts said a burst's count cannot read the intensity
  (it can: see the gaps); the tractor beam's gallery picture showed the scene's lamp bulb
  over the beam (the lamp is off for it) and the shield hit's was taken after its flash
  (now at 0.16 s, from lower: the patch reads as a dome). Sound in its reading: every
  stated number recomputed (speeds, the rings' path, the ripple on the sphere, finish
  times), axes and spaces, every `Set` target, capacities, the rule amendments, no existing
  assertion changed, the gallery script's reset leaves earlier pictures as they were
  (`campfire` rendered again: the same file).
- **Known and left:** `shield_hit`'s `sparks` are in the world and trail behind a shield
  that moves (the text says so); its flash, glare, sparks and light keep their size at any
  `radius`, and a radius above the slider's 12 is cut to it; a `tractor_beam` target at the
  projector itself collapses the beam (no NaN) and its rings lie flat there; `warp_tunnel`'s
  prewarm is sized for intensity 0 (4.3 s of flight at 12 units a second) and costs the same
  at full intensity, and at `speed` 0.5 it is the 10 s cap, about twice the measured first
  frame; its streaks could run on the GPU only with a lifetime that follows the intensity
  (a GPU slot is held for the lifetime, not freed by the kill box: 14 s would need some
  6,700 and 16,000 slots at warp); the colour controls of `shield_hit` and `cloak_shimmer`
  change the whiter keys at once off their default hue.
- **Level of detail:** a burst's count is `floor(count × LOD)`, so a burst of one gives none
  below a level of detail of 1 (as the older presets' single quads do). The pack's one-quad
  emitters (`vacuum_explosion`'s `flash`, `glint`, `ring`, `core`; `shield_hit`'s `flash`,
  `glint`, `film`, `ripple`; `tractor_beam`'s `rings`) have `lod_scale` 1 (SFX-163) and keep
  their quad; the density is on the count too and has no such switch, so with the effect's
  `quick.density` below 1 they emit none. The pack has no child emitters.
- `scripts/gallery.sh`: rows and lifts for the five (the tunnel lifted 10 and seen from its
  origin, the explosion lifted 6, the beam's projector 1.5 with target 0 up to the right, the
  hit 1.6 with its sphere); the cloak's picture is taken in the metal scene in front of the
  sphere (over the point scene's plain wall its bending shows nothing), so the loop now sets
  the scene and target 0 back before each preset.
- **Self-check against EP14's review** (by tests of SFX-247 unless said): every `Set` target
  holds in the file what its slider sets at its default, bit for bit, and the files are their
  controls' defaults; each control is run at its ends (`speed` and `amount` at intensity 0,
  0.5 and 1; `pull` at 0.4, 2 and 2.5; `radius` at 0.5, 1.2, 4 and 12; the amounts at 0 and
  their largest); what is derived is derived (the rings' fall is `speed² / radius`, the wave's
  speed `rate / radial` is the rings', the flash ring's streaks have the ring's edge speed at
  every intensity, the hoops' sizes come from the field's law); the two prewarmed loops are
  steady, so their first frame holds, per emitter, what they hold 10 s later (the tunnel at
  intensity 0, 0.5 and 1); the lights follow what they belong to (the beam's far light its
  target or `length`) or the texts say they stay; the pools hold at every slider's ends
  (the tunnel also at intensity 0 over 12 s); no emitter is on the GPU; both one-shots have
  their bursts within their duration and are finished within their stated times.
- **Cost, measured** (the CPU twin, a debug build, so an upper bound; five seeds): the first
  frame with its prewarm takes `warp_tunnel` 12 ms at intensity 0, 22 ms at 1 and 29 ms at
  0.5 (300 CPU steps of about 900 streaks, and 1,000 to 8,100 births) and then 0.08 ms a
  frame (0.13 ms the slowest); `cloak_shimmer` 1.4 ms (210 steps of about 390 particles),
  then 0.06 ms a frame, 0.001 ms at intensity 0; `shield_hit` 0.17 ms for the frame its 700
  points are born in, then 0.02 ms a frame (0.15 ms the slowest); `vacuum_explosion` 0.05
  ms, then 0.01 ms; `tractor_beam` under 0.02 ms a frame (about 180 particles). Nothing
  here needs the GPU.
- **Known and left:** `tractor_beam`'s rings slow as they close in on the source (their
  speed is a share of the way left: fastest, 0.86 of the beam's length a second, a third of a
  second after they leave) and its glows and far light come up over the first fifth of a
  second (their first quad is born 0.11 s in); the motes swirl about the effect's `+Z`, the
  beam's line only without a target. The tunnel's streaks settle about 2.5 % off the stated
  speeds at 60 frames a second (a stepped push against an exact drag) and its `fine`
  streaks break into dashes far ahead (EP2). `warp_tunnel`'s and `vacuum_explosion`'s colour
  controls change hues that differ on purpose (white dashes to blue streaks; white, orange
  and violet gas): at their defaults the colours are as written, any other colour gives
  every key that one hue. `shield_hit`'s ripple covers the same share of any sphere, so on
  a large shield it is large; its rings are flat, so beyond 37 degrees they would leave the
  surface (they fade there). The cloak's shimmer is a cylinder whatever the body, its bands
  keep their spacing at any `size`, and its bending needs detail behind it.
- Gaps found (nothing built for them): a target moves points only, so nothing can be turned
  toward one: an emitter's orientation, an `Axis` quad's normal, a wave's or a vortex's axis
  (the hit takes its normal from the entity; the motes' swirl does not follow the beam); a
  kill region's bounds, a plane's point and a light's offset cannot follow either (the
  motes fade at the far end instead of being removed; the far light follows the glow's
  particles); particles cannot follow a beam at a steady speed whatever its length (a radial
  field's `approach` form gives a path that is the same share of any length, but it slows
  toward its centre), and a size cannot read the distance to a point, so a ring's size over
  its age is keyed from the field's law by hand; no ring wraps a sphere and no field holds
  particles on a surface (EP4), so the ripple is flat rings falling by a constant
  acceleration (the sphere's curve to second order) over points that stand still; a glow
  wave has no phase and counts from the effect's start, so its first front leaves half a
  period after the hit and the rings' bursts are placed at those moments by hand, and a
  radius control has to divide its bands per unit; a control's map is linear, so the ripple's size is not a control apart from the
  radius (the fall goes with its square; listing a target twice in one control may square it,
  SFX-066 applies targets in order: untried); a velocity facing's stretch and an air field's
  wind are numbers, not properties, and a speed is drawn at birth, so the streaks in
  flight are sped up by a field whose strength reads the intensity (a radial push from far
  ahead, all but parallel) and are longer only as they are faster; a burst's count stays at any
  intensity here by choice (it can read the intensity, and so could those of EP1, EP2, EP3
  and EP5 whose notes say otherwise: `lod_scale` is a property evaluated with the update's
  inputs, SFX-163, so a curve over the intensity scales `floor(count × scale)`; only a
  burst of one cannot be thinned), and a looping burst comes as often at any power; shapes have no ellipsoid or capsule and a body's mesh
  cannot be sampled (SE25), so the cloak's shell is a line's outward flow; no look draws
  an edge or a fresnel rim and the `Perp` facing fades edge-on quads, not face-on ones, so
  the cloak's glints sit on its surface, not on its silhouette; the distortion is an offset
  on the screen, not a refraction, and the editor's point scene has nothing to bend (the
  floor textures are not in git), so the cloak is judged and pictured elsewhere; the editor
  has no empty scene, and no way to lift or move an effect (EP4): a space effect is lifted
  offset by offset over the floor, and a control that sets an offset (`shield_hit`'s
  `radius`) takes the lift back, so the hit on a larger shield was looked at with the
  control's targets set by hand; opaque mesh debris cannot fade (it shrinks, EP1) and is
  lit only by the scene and the flash; a prewarm is one number, so the tunnel's `speed`
  divides it; a one-shot's timeline cannot be stretched by a control (EP14).

**EP10 Status effects (done 2026-11-26).** Six files in `assets/effects/`,
each with its texts, provenance, named controls and a gallery image; written as files by an
agent (generated, then put through `io::to_ron`), played offscreen in the editor over its
control server around a stand-in body (a grey ellipsoid 1.8 units tall and 0.7 across, one
mesh particle added for the pictures) and judged from screenshots (`screenshots/ep10/`: the
point-lit scene; each at its moment, on its first frame, at intensity 0, on the editor's
circle path at 4.5 units a second, and on a body 3.2 units tall and 0.8 in radius), every
number invented. The pack builds nothing in the library; its rule SFX-248 records what the
files claim and `tests/it/status_pack.rs` (14 tests, on the core's CPU twin) checks it. All
six sit on a character: the origin at its feet, `+Y` up, a body of 1.8 by 0.35 units; all
loop, run on the CPU without animations and follow no target; `stunned`, `buff_aura` and
`debuff_aura` are prewarmed (SE21), `burning`, `poisoned` and `frozen` start as the status
sets in.

- **The body controls.** Every preset has, first, `height` (0.5..6 units, default 1.8) and
  `radius` (0.1..2 units, default 0.35), in units, for `EffectControls` per entity (SE22). They
  mostly `Set` (`scale × value + offset`: a box's half height is 0.4 of the height, an offset
  0.45 of it), so each such number in the file is exactly what the slider sets at its
  default (the generator computes it in `f32` as the control does; tested bit for bit), and
  `Multiply` sizes by the radius over 0.35.
- `burning` (loops; the intensity how fiercely): `flames` (`Local`: the `flame` look,
  velocity-stretched, born on the faces of a box around the body, the emitter turned to send
  them up it, lifted by air and torn by turbulence; 150 to 330 a second), `tips` (`World`:
  larger soft tongues from the upper body with `inherit_velocity` 0.6 and a steady lift, no
  drag, so their lag behind a moving body is 0.4 × speed × age), `embers` (`World`, no
  inherited velocity: they hang where they were shed), `smoke` (`World`: a few dark lit
  alpha-blended puffs over the head), `glow` (`Local`: a few large glows in the chest whose
  alpha flares twice in their life), `haze` (`Local`, the last emitter: `distortion`, strength
  0.028, rising from the head); two lights that follow `glow` (layer 0 shaped like the emitter,
  a point at its origin, steady; layer 1 on one of its particles, smoothing 0.04 s, so its
  place and brightness flicker). Controls: `height`, `radius`, `color`, `amount`, `embers`,
  `smoke`, `light`, `haze`. *Follows `height`:* the boxes of `flames`, `tips`, `embers` and
  `glow` (offsets and half heights), the smoke's and the haze's start, and with the glow both
  lights. *Follows `radius`:* those boxes' half widths, the smoke's ball and the haze's disc,
  and the size of the flames, the tips, the glow, the smoke and the haze. *Does not:* any
  speed, lifetime, lift or number (a flame on a giant is larger, not faster or denser), the
  embers' size, the lights' range.
- `poisoned` (loops; the intensity how bad): `bubbles` (`Local`: the `glow` look's rim,
  born in a cylinder around the body, rising and wobbling, their size over their speed),
  `pops` (`Local`, a child at the bubbles' death: four droplets), `drips` (`World`,
  `inherit_velocity` 1: born at rest on the body, gravity against a drag, a kill plane 0.09
  units over the ground), `splats` (`World`, a child at the drips' death: one flat ring,
  `lod_scale` 1), `mist` (`World`: `wisp` puffs on a ring at the feet, soft against the
  ground), `aura` (`Local`: a faint glow on the body); no light. Controls: `height`, `radius`,
  `color` (`effect.quick.color`), `amount`, `drips`, `mist`. *Follows `height`:* the bubbles'
  cylinder's height, the drips' cylinder and their lifetime (0.45 s + 0.22 s a unit: long
  enough to land from any height), the glow's box. *Follows `radius`:* both cylinders'
  radii, the mist's ring and size, the glow's box and size. *Does not:* the bubbles' start
  0.1 units up and their speed, the plane, the mist's height, the sizes of bubbles, droplets,
  drips and rings.
- `frozen` (loops; the intensity how deep): `mist` (`World`: `wisp` puffs born in a cylinder
  around the body, sinking, soft; no plane), `shards` (`Local`: shard mesh particles, the
  first preset with that mesh, on the faces of a box; an air field whose rate over the
  particle's age is 0 for the first 0.6 of its life and 12 after holds them still, then
  drops them at 2.2 heights a second to a kill plane at the feet), `frost` (`Local`:
  `twinkle` points at rest on the box's faces), `glints` (`Local`: `spikes`), `chill`
  (`Local`: a faint glow); no light. Controls: `height`, `radius`, `color`, `mist`, `shards`,
  `sparkle`. *Follows `height`:* the mist's cylinder, the boxes of shards, frost, glints and
  glow, the shards' fall speed. *Follows `radius`:* the cylinder's and the boxes' widths, the
  mist's and the glow's size. *Does not:* the mist's sinking speed, the shards' plane (the
  feet), the size of shards, frost and glints.
- `stunned` (loops, prewarm 1.5 s; the intensity is not used; every emitter `Local`):
  `stars` (the `star` look with five points; all born at one point of the ring and thrown
  along it; a vortex field with no swirl whose pull is speed² / radius bends the path into
  the circle, as `heal_levelup`'s helix is one path; four a second and a turn in 1.25 s give
  five places; a star lives 1.2 turns and fades in and out over a sixth of its life, so the
  star born a turn later at the same point takes over with the two alphas summing to one;
  its spin of 3/5 of a turn a turn keeps the two alike; `lod_scale` 1), `sparkles` (a child
  at every tenth of a second of a star's life, two `twinkle` points), `halo` (cross-fading
  `glow` rim quads in the ring's plane). Controls: `height`, `radius`, `color`, `count` (sets
  the rate), `speed` (multiplies speed, spin and rate, the pull twice, and divides lifetime
  and prewarm), `sparkles`. *Follows `height`:* the ring's centre (the stars' birth point,
  the vortex's centre, the halo), 0.22 units over the head. *Follows `radius`:* the ring's
  radius, 0.9 of it (the birth point, the speed and the pull, each linear in it at a fixed
  turn time) and the halo's size. *Does not:* the stars' and sparkles' size, the tilt, the
  turn time.
- `buff_aura` (loops, prewarm 3.5 s; the intensity its strength; every emitter `Local`):
  `ring` and `ground` (cross-fading flat quads, `facing: Axis`, `lod_scale` 1: the `glow`
  look's rim and a soft disc), `runners` (points at rest on the ring's circle under a glow
  wave of three bands a turn: three bright arcs travelling around), `motes` (`twinkle`,
  rising straight from a band at the feet), `shine` (a faint glow on the legs); one point
  light 0.4 units over the ground. Controls: `height`, `radius`, `color`, `amount`, `ring`,
  `light`. *Follows `height`:* the motes' speed (0.306 heights a second for their three
  seconds), the glow's box. *Follows `radius`:* the ring's, the pool's and the glow's size,
  the runners' circle, the motes' band, the glow's box. *Does not:* the light (it stays 0.4
  units over the ground: it belongs to the ring), the motes' and runners' size, the ring's
  height over the ground.
- `debuff_aura` (loops, prewarm 3.5 s; the intensity its strength; every emitter `Local`):
  `stain` (a dark alpha-blended soft disc), `dark_ring` (dark alpha-blended flat puffs on
  the ring's circle), `closing` (a repeating burst of one `glow` rim quad every 0.8 s whose
  size shrinks from 2.4 to 0.55 of the ring's radius; `lod_scale` 1), `motes`
  (velocity-stretched glows born at rest around the head, an air field for the fall and a
  vortex with a pull that winds them in), `gloom` (dark alpha-blended puffs on the body); no
  light. Controls: `height`, `radius`, `color` (the rings and the motes; the dark parts stay
  dark), `amount`, `rings`, `gloom`. *Follows `height`:* the motes' start and fall speed, the
  gloom's box. *Follows `radius`:* the sizes of stain, dark ring, closing rings and gloom,
  the dark ring's circle, the motes' band, the vortex's swirl and pull (both linear in it:
  the same spiral in body radii), the gloom's box. *Does not:* the motes' size (their streaks
  lengthen with their speed), the heights over the ground.
- **What rides and what trails (tested, `status_pack.rs`).** On a path that walks at 1.5
  units a second, runs at 6, turns half a radian a second and jumps, every `Local` particle
  is where it is on a standing character (within 0.002 units), and every light too but
  `burning`'s flicker light (0.04 s of smoothing: at most 0.24 units behind at a run). What
  is shed: a tip lags 0.4 of the way the body went in its age (0.3 units at most at a walk,
  1.21 at a run; none further than 1.2 or 2.2 units behind the body's axis); embers, smoke
  and the two mists stay where they were shed (a trail of speed × lifetime: 1.43, 2.28,
  3.25 and 2.125 s at most); a drip is held back by the drag by 0.12 to 0.29 of the body's
  speed in units when it lands (0.45 units at a walk, 1.8 at a run); a ring where a drip
  landed does not move. Once shed, a particle moves bit for bit the same whether the body
  goes on or stops (but the drips' plane, which is the effect's).
- **The three lists** (`preset_files.rs`; the builder left them alone and named the rows, the
  rules' texts are amended, the rows were added at the review as for EP15): `PREWARMED` has
  `buff_aura` 3.5, `debuff_aura` 3.5 and `stunned` 1.5; the bending presets have `burning`
  (`haze`, `haze`); no preset of the pack follows a target. Every demand those tests make is
  met (the first frame of the three prewarmed ones holds at least 0.85 of what they hold
  10 s later; `burning`'s `haze` is its last emitter, at most 0.05 strong, with one `0..2`
  control, and the effect draws bit for bit as without it at 0).
- **Review** (independent, read-only, 2026-11-26; nothing blocking) found and fixed:
  `stunned` did not start full (its halo came one quad a second, each living two, so the
  first frame showed half its alpha at the default speed and none at `speed` 1.5 and 2,
  whose prewarm is shorter; it now comes four a second, each living half a second, and is
  steady from the first frame at any speed: the check failed on the old data with 0.3 for
  0.6); the drips' lag at landing was given as 0.2 to 0.3 of the body's speed where it is
  0.12 to 0.29 on the default body (texts corrected, each drip's landing now tested); three
  texts (`burning`'s tips leave along the face's normal; its haze bends the body's own chest
  and head too; `stunned`'s ring stays 0.22 over the head, so above a radius of about 1 unit
  its low side dips under the head's top). Sound in its reading: every emitter against its
  description, every `Set` target, the stars' circle and spacing errors as stated, the
  shards' hold and fall, the pools, the cost figures, the gallery script (the later `trap`
  removes both temp files; the stand-in body is applied to these six pictures only and
  nothing saves it), no existing assertion changed.
- **Known and left** (said in the README where a user needs it): what rides takes up, the
  ground and its fall from the entity, so a tilted entity tilts them (use the upright root);
  at a run the mists and the smoke reach their full alpha only 2 to 5 units behind the body
  (a wake, nothing at the feet), and hang where a jump shed them; a move of many units in
  one frame throws that frame's tips and drips out as streaks tens of units long (they take
  the frame's velocity); a status ends at once when despawned (no wind-down: intensity 0
  still emits); a box's faces include its top and bottom, so a fifth of the flames, shards,
  frost and glints are born on two level squares (a lid of frost points at 0.92 of the
  height); the two stars of a hand-over stand a fixed distance apart that grows with the
  ring's radius and the `speed` (0.014 units at the defaults, 0.31 at radius 2 and `speed`
  2, where they read as two); `height` and `radius` are tried at the default, both ends and
  a tall thin body, not at a short wide or a tall needle one; at radius 2 `burning`'s glow,
  haze and smoke quads are 5 to 8 units across (overdraw near a camera).
- **Self-check against EP14's and EP15's reviews** (by tests of SFX-248): every `Set` target
  holds in the file what its slider sets at its default, bit for bit; every slider changes
  the running definition at both ends and every target is moved by its slider; `height` and
  `radius` are run at the default, both ends and a tall thin body (where the particles are
  born, the lights' places, the rings' rims from `look::glow_terms`, the stars' circle, the
  spiral in radii); the number, brightness, light and colour controls at 0 and their largest
  at intensity 0, 0.5 and 1; no control multiplies both the size and the speed of a
  velocity-stretched particle (`burning`'s `radius` scales the flames' size only; the
  debuff's motes lengthen with their speed and the text says so); the rates, lifetimes and
  start speeds the texts state are compared with the births; the three prewarmed ones are
  steady from the first frame (five stars, two closing rings, the cross-fades); the lights
  follow `glow` (`burning`) or the text says they stay (`buff_aura`); the pools hold at
  every slider's ends over 6 s and through a step of the intensity from 0 to 1 and back; no
  emitter is on the GPU; no field draws world particles to a moving origin (the two vortices
  are `Local`).
- **Level of detail.** `lod_scale` 1 (SFX-163) where a number must not thin: `stunned`'s
  `stars` (a missing star would break the even ring and the hand-over) and `halo`,
  `buff_aura`'s `ring` and `ground`, `debuff_aura`'s `stain` and `closing` (one quad a second
  or a burst), `poisoned`'s `splats` (a child count of one). The density has no such switch:
  with the effect's `quick.density` below 1 those rings flicker or go. The other children
  thin in whole steps: `pops` (four) gives two at half the level of detail and none below a
  quarter, `sparkles` (two) one at half and none below.
- **Cost, measured** (the CPU twin, a debug build, so an upper bound; five seeds): a steady
  frame takes `burning` 0.05 ms at full intensity (265 particles; 0.02 ms and 118 at
  intensity 0), `poisoned` 0.016 ms (113), `frozen` 0.018 ms (214), `stunned` 0.004 ms (44),
  `buff_aura` 0.018 ms (198), `debuff_aura` 0.016 ms (151); the first frame with its
  prewarm takes `buff_aura` 2.8 ms (210 steps), `debuff_aura` 1.2 ms, `stunned` 0.08 ms,
  the others next to nothing. Ten of each at once: `burning` about 2,650 particles, 60 draws
  (one an emitter) and 20 lights, half a millisecond of CPU; `poisoned` 1,130 and 60 draws,
  `frozen` 2,140 and 50 (ten of them mesh draws), `stunned` 440 and 30, `buff_aura` 1,980,
  50 draws and 10 lights, `debuff_aura` 1,510 and 50; the `distortion` pass of `burning` runs
  once a camera, not once an effect. A body of another size is another bake (SE22): 3.3 ms
  for `burning` (24 targets), 2.0 `frozen`, 1.5 `poisoned` and `debuff_aura`, 1.1
  `buff_aura`, 0.4 `stunned`, once for all entities with the same values (`EffectBakes`):
  give the characters of one kind the same values, not each its own.
- **Known and left:** the ground is the effect's origin plane: in a jump the auras' rings and
  the stain, `poisoned`'s drips (they end at the feet in the air and leave their ring there)
  and `frozen`'s shards go up with the feet; what an instance sheds in its first update
  inherits nothing (it learns its body's velocity from its second update on), so an effect
  spawned on a running character leaves its first frame's tips and drips behind; a body
  that is moved in one jump (a teleport) throws that frame's tips and drips at the jump's
  speed; the volumes are boxes and cylinders around the axis (flames at the corners of a box
  0.7 units across stand off a round body); `burning`'s haze bends the body it sits on (and
  its flames), plain to see on a plain grey stand-in, less on a textured character; the
  flicker light follows a particle 0.04 s behind; the stars are born at the ends of frames
  and their orbit is stepped, so their spacing is even within 0.04 of a place at
  the default (measured; 0.15 with eight stars, 0.32 with eight at `speed` 2) and the circle within a few
  hundredths of its radius (more at a faster turn or a lower frame rate), and a hand-over
  shows a frame's share of its fade; `count` wants whole numbers (4.5 gives a ring that does
  not close); the dark parts of `debuff_aura` and the smoke of `burning` show little in a
  dark scene; `buff_aura`'s light stands between the legs (as `heal_levelup`'s stands in the
  body): it lights the ground and what is near, not the character's front; particle sizes do
  not follow `height`, so a tall thin body's fire, frost and glow are thinner; the drips
  fall at up to 4.2 units a second, so below about 34 frames a second a ring may be born
  just under the ground (the plane is 0.09 units up, a frame's fall at 60).
- Gaps found (nothing built for them): a real body cannot be sampled (SE25: no skinned mesh,
  no bones), so the body is a box or a cylinder set by two numbers and the fire does not
  follow an arm; no shape is a cylinder's shell (a box's faces, a filled cylinder from a
  cone's start distances with `sampling: Linear`, or a line's outward flow against a drag as
  the cloak's); a plane's point is in the effect's frame and cannot stay on the world's
  ground under a jumping body (no target can place it, EP14; a depth-buffer collision is
  "Later"), so the frost mist has no ground and the drips' is the feet's; the looks `wisp`,
  `glow`, `star` and `spikes` carry their shape in their colour and hand the blend the
  particle's alpha alone, so alpha blended they are squares: dark smoke, the dark ring and
  the gloom are plain `soft_glow` puffs and no dark ring can be one quad (a ring of dark
  puffs instead); a rate's single birth falls on the end of its frame (the fraction owed
  is carried, not placed within the frame), so particles born one at a time are a frame off
  their beat; nothing emits tangentially and no field holds an orbit at a radius (EP3), so
  the stars are thrown from one point with the pull worked out by hand (speed² / radius)
  and their even spacing is their even birth; a control's map is linear, so `speed` lists
  the pull twice to square it (it works: SFX-066 applies targets in order; tried here), and
  a tilt control would need a sine and a cosine; a light cannot flicker by itself (no noise
  or random input for a property): the flicker is a light on a particle of an emitter whose
  alpha has two humps; a particle has no size jitter (the bubbles' size reads their speed);
  a field's number can read the particle's age (FX2b) but a shape cannot release a particle,
  so "cling, then fall" is an air field with a rate of nothing; a prewarm stands still, so
  an effect spawned on a moving body starts with its shed parts in a heap at the body (only
  `stunned` and the auras are prewarmed: nothing of theirs is shed); the editor has no body
  to stand an effect on but a ball (the pictures' stand-in is an emitter added for them) and
  its motion paths are 4.5 and up to 4.8 units a second (no walk, no jump), so the riding
  and trailing are judged by the tests' numbers and one picture on the circle each.
- `scripts/gallery.sh` has a row for each of the six and adds the stand-in body to their
  pictures (an emitter applied from a temporary file, never saved); `debuff_aura` is taken
  at exposure 10 so its dark parts show.

**EP11 Ambience (done 2026-11-28).** Six files in `assets/effects/` (the sixth,
`marker_column`, added by the user while the pack was built), each with its texts,
provenance, named controls and a gallery image; written as files by an agent (generated,
then put through `io::to_ron`), played offscreen in the editor over its control server and
judged from screenshots (`screenshots/ep11/`: the point-lit scene, its lamp off for all but
the steam), every number invented. The pack builds nothing in the library; its rule SFX-249
records what the files claim and `tests/it/ambience_pack.rs` (20 tests, on the core's CPU
twin) checks it. All six are placed in a level and left running: the origin on the thing
they belong to, `+Y` up; all loop and are prewarmed (SE21); none has an animation or follows
a target; only `lava_embers`' embers and ash are on the GPU.

- `torch_candle` (loops, prewarm 1.6 s; the origin the wick; the intensity how high it
  burns): `flame` (`World`, `inherit_velocity` 1: the `flame` look, velocity-stretched, born
  on a small disc, a lift of 1 unit/s² along the world's up against a drag of 1.2 a second,
  a little turbulence; 70 a second), `core` (`Local`: short white-hot licks at the wick),
  `glow` (`Local`: a faint halo of a few large glows whose alpha has two humps), `embers`
  (`World`, no inherited velocity: 0.3 to 0.9 a second); one light on a particle of `glow`
  (smoothing 0.05 s), so it flickers between about 0.6 and 0.9 of its 30000 lumens and
  shifts a little. Controls: `size`, `color`, `embers`, `light`. *Follows `size`* (0.2 a
  candle, 1 a wall torch, 2.5 a brazier): every offset, shape radius, particle size and
  birth speed, the flame's lift and the embers' air, the turbulence (strength times it,
  frequency over it), the three stretches (divided, so a tongue's length is times the size,
  not its square), and the light: its place (it stands on the glow), its radius, its range
  (`3 + 5·size`) and its intensity (times the square). The whole effect at a size is the
  effect at 1 scaled: tested particle by particle (within a thousandth). *Does not:*
  lifetimes, rates, the drag, the flicker's rhythm, and so the lag behind a torch that moves.
- `fireflies` (loops, prewarm 7.5 s; the origin the patch's middle on the ground; the
  intensity how many are out, about 7 to 20): one emitter, `flies` (`World`: the `glow`
  look, born in a box over the patch, turbulence against a drag of 1 a second, a plane 0.12
  units up that turns them back; a colour curve of four flashes over the life with 0.03 of
  the light between; lifetime 6 s ± 25 %, so each has its own rhythm and its own moment);
  two `PerParticle` lights (8000 lumens each at the top of a flash, 240 between, 3.5 units
  far). Controls: `area`, `height`, `amount`, `color`, `size`, `light`. *Follows `area`* (the
  patch's half width, 1 to 8 units): the box's half extents and, by its square over 9, the
  number (the target listed twice), so a larger patch is as full. *Does not:* the layer's
  height (`height`) and thickness, the flies' size and speed, the plane, the lights (two at
  any area).
- `steam_vent` (loops, prewarm 6.2 s: its interval and 1.2 s; the origin the vent's mouth,
  `+Y` the way it blows; the intensity the pressure: the bursts' steam is times it, none at
  0): `puffs` (lit, sorted, soft alpha-blended `soft_glow` puffs shot up at 2.1 to 3.9 units
  a second, held by an air field that lets them rise on and drift, torn by turbulence that
  grows with their age; their rate a curve of curves over the intensity and the effect's
  age, repeating every interval: 80 a second within 0.08 s, 60 at 1 s, none from 1.6 s on),
  `hiss` (a thin jet of small wisps all the time, 18 to 40 a second), `spray` (additive
  droplets at the start of each burst, falling back); all three `World` with
  `inherit_velocity` 1; no light. Controls: `interval` (the last key's time of both rate
  curves, and the prewarm), `size`, `power`, `amount`, `color`, `drift_x`, `drift_z`.
  *Follows `size`* (0.4 to 3): every offset, shape radius, particle size and birth speed,
  the rise of the air, the turbulence, the droplets' fall and (divided) their stretch; with
  the drift at 0 the whole effect at a size is the effect at 1 scaled (tested particle by
  particle, within a hundredth). *Does not:* lifetimes, rates, the bursts' timing, the air's
  hold, the wind (the drift controls, units a second along the world's `X` and `Z`), `soft`.
- `lava_embers` (loops, prewarm 6.5 s; the origin the patch's middle on the ground; the
  intensity how hot): `glow` (`Local`: large flat `Axis` discs of orange light cross-fading
  on the ground), `embers` (`World`, GPU: `twinkle` specks born all over the patch, an air
  field lifting them at 0.8 units a second, turbulence, a kill plane at the ground, cooling
  from white-yellow to dark red; 18 to 50 a second over the default patch), `ash` (`World`,
  GPU: fine grey lit alpha-blended flakes, slower and wider), `haze` (`World`, the last
  emitter: `distortion`, strength 0.035); one point light over the glow's origin (shaped
  like the emitter, so the colour control reaches it). Controls: `area`, `amount`, `ash`,
  `height`, `color`, `light`, `haze`. *Follows `area`* (the patch's half width, 1 to 10
  units): the squares the embers and the ash are born on, those of the glow and the haze
  (0.8 of it), the number of embers, flakes and haze particles (its square over 9), the
  glow's discs' size (their number stays), and the light: its height (a quarter of the
  area), its range (`4 + 2·area`) and its intensity (the square). *Does not:* how high and
  how fast anything rises (`height`), particle sizes, the haze's start, the ground plane.
- `underwater_bubbles` (loops, prewarm 4 s; the origin the source; the intensity how hard
  it bubbles): `bubbles` (`World`: the `glow` look's rim, born on a disc, each with its own
  buoyancy, `response_jitter` 0.3 on a lift of 2.4 against a drag of 2, so each settles at
  its own 0.84 to 1.56 units a second; its size reads its speed, 0.055 to 0.13 units;
  turbulence for the wobble; a kill plane at the surface), `pops` (`World`, a child at the
  bubbles' death: one flat ring in the surface's plane, `lod_scale` 1), `fizz` (`World`:
  tiny bubbles that dissolve a unit over the source); no light. Controls: `depth`, `spread`,
  `amount`, `size`, `color`, `rings`. *Follows `depth`* (0.5 to 8 units): both planes, the
  bubbles' lifetime (`0.8 + 1.5·depth` s: none dies of old age on its way) and the prewarm
  (`0.625 + 1.125·depth` s: the column full to the surface and the first rings there on the
  first frame). *Does not:* speeds, sizes, numbers a second.
- `marker_column` (loops, prewarm 2.75 s; the origin its foot; the intensity is not used;
  both emitters `Local`): `tube` (a beam ribbon of 12 segments from the foot to 3 units up,
  0.25 units wide all the way, the `glow` look's rim across the band, so its two edges are
  a little brighter than its middle and it reads as a see-through tube from every side; its
  colour over `Strip`: an alpha of 0.5 at the foot falling to 0 at the top; it never
  changes) and `motes` (small `soft_glow` points born anywhere inside the tube, in a box up
  to 0.8 under the top, each rising straight up at the same 0.3 units a second with no
  field, 8 a second); no light, nothing on the ground, no burst, no pulse (what
  `marker_ping` has). Controls: `height`, `width`, `color`, `amount`, `brightness`. *Follows
  `height`* (1.5 to 12 units): the tube's top (its fade runs from foot to top at any
  height), the motes' box and their number (the height over 3, so a taller tube is as
  full). *Follows `width`* (0.1 to 1 unit): the band's width and the motes' box (0.3 of it
  to each side). *Does not:* the motes' speed, life and size.
- **What rides and what stays (tested, `ambience_pack.rs`).** On a path that walks at 1.5
  units a second, runs at 6, turns half a radian a second and jumps, every `Local` particle
  (`torch_candle`'s `core` and `glow`, `lava_embers`' `glow`, `marker_column`'s tube and
  motes) is where it is on an entity that stands (within 0.002 units), the lava's light too, the torch's at most 0.05 s behind
  (0.3 units at a run). The torch's flame takes all of the torch's velocity and the drag
  holds it back: a tongue of age `a` is `speed·(a − (1 − e^(−1.2a))/1.2)` behind the wick
  (each within 0.1 units and a tenth, the mean within a tenth), 0.17 units at a walk and
  0.68 at a run at the end of the longest life, so the flame leans back 20 to 40 degrees at
  a walk and more than 55 at a run, starts on the wick (the youngest within 0.08 units) and
  is as tall as at rest. Its embers stay where they were shed. The steam likewise against
  the air's hold of 1.3 a second (3.2 and 13 units behind at the end of the longest life;
  the hiss 0.4 and 1.5). Fireflies and bubbles belong to the place: born within their shape
  around where the entity then is, with none of its velocity. Once a world particle is born
  the entity has no hold on it: whether the entity goes on or stops dead, it moves on bit
  for bit the same (on the path without the jump: the planes are the entity's). On an
  entity tilted 30 degrees the flame bends toward the world's up (its tip about 20 degrees
  off the plumb line over the wick, tested as 10 to 25) while the heart leaves along the entity's `+Y`; a vent
  turned on its side throws its steam along its `+Y`, which then rises.
- **The three lists** (`preset_files.rs`; the builder left them alone and named the rows,
  the rules' texts are amended, the rows were added at the review as for EP15 and EP10):
  `PREWARMED` has `fireflies` 7.5, `lava_embers` 6.5, `marker_column` 2.75, `steam_vent`
  6.2, `torch_candle` 1.6 and `underwater_bubbles` 4.0; the bending presets have
  `lava_embers` (`haze`, `haze`); no preset of the pack follows a target. Every demand those
  tests make is met (the six hold at least 0.85 of what they hold 10 s later on their first
  frame; `lava_embers`' `haze` is its last emitter, 0.035 strong, with one `0..2` control,
  and the effect runs bit for bit as without it at 0).
- **Review** (independent, read-only, 2026-11-28; nothing blocking) found and fixed in the
  texts: `fireflies`' two lights sit on its two oldest flies (a per-particle light takes the
  pool's first), so the more flies there are the darker they stay (above half a quarter of
  the time at the defaults, a hundredth at `area` 8, never at `area` 8 with `amount` 3): the
  texts now say the lights are for small patches, and a test pins it; the advice to set
  `light` to 0 or `EffectLightSettings` for far lights saved nothing (the light entity stays
  visible and Bevy clusters it whatever its intensity): reworded; the builder had added a
  sentence to SFX-248, the status pack's rule: taken out; the torch's counts (about 40
  particles, 800 for twenty, not 45 and 900); the README's seed advice (a seed moves what is
  random, not when a rate or a burst emits); `marker_column` is one camera-facing band, a
  line from straight above (now in its text). A test added that the lava's GPU emitters are
  steady (SFX-229: the compute pass replays their prewarm). Sound in its reading: every
  prewarm against its longest life (the steam and the bubbles at every `interval` and
  `depth`), every `Set` default bit for bit, every squared target, the stated lags, tilts
  and flash timings, capacities, the spaces, the gallery script, rule 6, no existing
  assertion changed.
- **Open after the review:** a dark or switched-off effect light should be hidden (it costs
  its place in Bevy's light clusters as it is: an adapter change with its rule and test); a
  per-particle light on a chosen particle (the brightest, or a seeded one) instead of the
  pool's first; `size` could also multiply the torch flame's drag, so that a candle's flame
  leans as a torch's does at a walk and does not lie flat (it would no longer be a plain
  scale: about a sixth taller at rest at 0.2); the first-frame check lets small pools pass
  with nothing (the torch's embers at intensity 0, a patch of `area` 1); the fireflies'
  gallery picture is plain dots on black.
- **Self-check against the last three reviews** (by tests of SFX-249 unless said): every
  `Set` target holds in the file what its slider sets at its default, bit for bit, every
  `Multiply` and `Divide` factor is exactly 1 there, every slider changes the running
  definition at both ends and every target is moved by its slider; `size` (torch: 0.2, 1,
  2.5 at intensity 0 and 1; steam: 0.4, 1, 3) by the particle-by-particle scaling, lights
  included; `area` at both ends (where particles are born, the rates, the light's place,
  range and intensity); `interval` at 2, 5, 8; `depth` at 0.5, 3, 8; the marker's `height` and `width` at both ends
  (the tube's joints, where the motes are born, their rate); `spread`, `height`,
  `power`, the drift controls at both ends; the number controls at 0 and their largest at
  intensity 0, 0.5 and 1; no control multiplies both the size and the speed of a
  velocity-stretched particle without dividing its stretch (`power` multiplies the speed
  alone and its text says the streaks lengthen); the rates, lifetimes and start speeds the
  texts state are compared with the births, and the stated lags, heights, flash times and
  burst rates with runs or the curves; all six are full on the first frame per emitter
  (five seeds), also at the ends of every control that changes a rate or the prewarm (the
  check found `underwater_bubbles`' rings missing at a depth of 0.5 with a prewarm of the
  way up alone: it now adds the rings' life); `steam_vent` starts 1.2 s into a burst at
  any interval with at least 0.85 of its most puffs (the prewarm was 1.2 s at first: at an
  interval of 2 the steam left of the burst before was missing; it is now the interval and
  1.2 s); the lights follow what they belong to (the torch's the glow and `size`, the
  lava's `area`, the fireflies' their flies); the pools hold at every slider's ends over 6
  s and through a step of the intensity from 0 to 1 and back, and the two GPU emitters'
  capacity holds their largest rate times their longest life; no field centred on the
  effect acts on a world particle (the planes alone are the entity's).
- **Level of detail.** `lod_scale` 1 only on `underwater_bubbles`' `pops` (a child count
  of one): one ring a bubble at any level of detail. The density has no such switch: with
  the effect's `quick.density` below 1 no ring is born (the `amount` control thins the
  bubbles, and each still leaves its ring). Every rate halves at half the level of detail;
  the steam's bursts thin with it (a rate, not a burst); the marker's tube is a beam and
  has no count.
- **Cost, measured** (the CPU twin, a debug build, so an upper bound; one seed): a steady
  frame takes `torch_candle` 0.007 ms (about 40 particles, 50 at most), `fireflies` 0.005
  ms (20), `steam_vent` 0.012 ms (about 100 in a burst), `lava_embers` 0.065 ms (360; its
  embers and ash are the GPU's in an app with one), `underwater_bubbles` 0.016 ms (76),
  `marker_column` 0.002 ms (19 motes and the tube's 13 joints); the
  first frame with its prewarm takes them 0.6, 1.2, 3.0, 17.8, 2.0 and 0.35 ms (`lava_embers` 400
  ms with every slider at its largest, 8,000 particles: spawn a patch that large ahead of
  when it is seen, or lower its `prewarm`; in an app with a backend the GPU replays the
  prewarm of its two large emitters). Twenty of each at full intensity: `torch_candle`
  about 900 particles, 80 draws (one an emitter) and 20 lights, 0.14 ms of CPU a frame;
  `fireflies` 400 particles, 20 draws and 40 lights, 0.1 ms; `steam_vent` about 2,200
  particles in a burst (if they burst together), 60 draws, no light, 0.24 ms; `lava_embers`
  7,200 particles, 80 draws, 20 lights, 1.3 ms on the CPU twin (20 distortion draws in one
  pass a camera); `underwater_bubbles` 1,600 particles, 60 draws, no light, 0.3 ms; `marker_column` 380
  particles, 40 draws, no light, 0.04 ms. The
  lights are point lights without shadows and the larger cost: `light` at 0 keeps the
  entities dark, `EffectLightSettings` switches them off per entity. A value of a control
  is another bake (SE22), shared by entities with the same values.
- **Known and left** (said in the texts or the README where a user needs it): the lag
  behind a torch that moves is the same at any `size`, so a candle's flame (0.06 units
  tall) lies flat at a walk; the default seed is 0 for every instance, so torches that
  start in the same frame flicker in step and patches of fireflies flash alike unless each
  gets its own seed, and vents spawned together burst together (the rate reads the effect's
  age); a move of many units in one frame throws that frame's flame and steam out as a
  streak; a despawn ends an effect at once with what it left in the air; what an instance
  sheds in its first update inherits nothing and a prewarm stands still (EP10); the planes
  (the fireflies' and the lava's ground, the bubbles' surface) are the entity's and tilt,
  rise and sink with it (`depth` per entity for a diver, a bake a value); all flies play
  the same pattern of four flashes, stretched by their own lifetime and shifted by their
  birth; the two lit flies are the two oldest in the pool, and when one dies its light is
  at once on the next; a fly low over the ground lights a small bright pool; a colour
  control tints a light that stands on particles twice (the layer's colour and the
  particle's hue), so it is a deeper shade of the colour; the fireflies have no ceiling and
  no fence (they stray up to 2.5 units); `steam_vent`'s wind is along the world's axes and
  its interval ends at 8 s (the prewarm's 10 s); `lava_embers` has one light in the middle
  of its patch whatever the area (a patch of 10 is lit from one point 2.5 units up) and at
  an area of 10 holds 114 haze quads of 1.4 to 2.4 units (fill rate for the distortion
  pass); its embers and ash are never culled by the view (turbulence: SE10's open item); a
  bubble's size wobbles a little with its speed, and its ring is born up to 0.04 units over
  the surface (a frame's rise); the steam is round `soft_glow` puffs (EP6) and dark in the
  dark; `marker_column`'s tube is one camera-facing band, so seen from straight above or
  below it is a line, and additive, so it pales in daylight (`brightness`); its motes are
  as bright near its top as at its foot; on a torch tilted 30 degrees the flame still leans about 20 (it bends toward the world's up, it does not stand plumb).
- Gaps found (nothing built for them): a prewarm is 10 s at most, which bounds what may
  follow a control (the bubbles' depth at 8 units, the vent's interval at 8 s, a fly's life
  under 7.5 s); a property has no random input of the particle's own (EP10): a fly's
  rhythm is its lifetime's jitter, the `twinkle` look has a rhythm per seed but a light
  cannot follow a look's pulse, and a bubble's size is read off its speed, which
  `response_jitter` on its buoyancy makes its own (found here: gravity against a drag
  gives each particle a lasting speed of its own); a light cannot flicker by a random or noise input
  (EP10; a curve over the effect's age that repeats is possible, as `lightning_strike`'s); a `PerParticle` light takes the first particles of the pool, not the brightest
  or the nearest; a control's map is linear, so an area's square is its target listed
  twice (tried here for a density and for a light's keys: it works, SFX-066) and a light's
  intensity as a curve is a target a key; a curve key's time as a `Set` target must stay
  between its neighbours, so `interval` starts at 2 s; an emitter-shaped light reads the
  unturned, unanimated shape (FX2b, FX2c), so there is no grid of lights over a patch that
  follows its area; no field keeps world particles in a volume without a centre of the
  effect's, which would drag them after an entity that moves (EP15), so the flies wander
  free; a plane is the effect's and cannot stay with the world (EP10, EP14); a wind is a
  number of each air field along the world's or the effect's axes (EP2), and the effect's
  axes would tilt the steam's rise too, so the drift is two controls along the world's;
  the rate over the effect's age has no phase of its own for an instance (a control on the
  prewarm could shift it, at a bake a value and within the 10 s cap: untried), so vents are
  staggered by their `interval` or by when they are spawned; the default seed is the same for every instance (an app picks
  them); the editor turns an effect a quarter turn and cannot lift or move it (EP4, EP15),
  so the torch's picture moves it by offsets; it has no torch, candle or water to stand an
  effect on or in (the stick is an emitter added for the picture; the bubbles are shown in
  the dark).
- `scripts/gallery.sh` has a row for each of the six; `torch_candle` is lifted onto a
  stand-in stick (one dark box mesh particle, applied for the picture, never saved) and
  moved in front of the scene's wall, which its light shows; the lamp is off for it and for
  `fireflies`, `lava_embers`, `marker_column` and `underwater_bubbles`; `steam_vent` is lit by the lamp and
  seen from where its bulb is out of the frame, on its first frame.

**EP12 Movement and hits (done 2026-12-02).** Five files in `assets/effects/`, each with its
texts, provenance, named controls and a gallery image; written as files by an agent
(generated, then saved through the editor, `io::to_ron`'s form), played offscreen in the
editor over its control server and judged from screenshots (`screenshots/ep12/`: the PBR and
the point-lit scene), every number invented. The first of the arena packs' order (EP12,
EP18, EP19, EP20): the respawn, death, dash, slam and hit feedback, generic (no game, no
rules). The pack builds nothing in the library (the portability fix it needed was already
on `develop`, below); its rule
SFX-260 records what the files claim and `tests/it/movement_pack.rs` (18 tests, on the
core's CPU twin) checks it. All five are one-shots without a prewarm, every emitter in the
effect's space (`Local`; spawn each on its own entity with `DespawnWhenFinished`), each with a
`color` control for the player's colour (SE22 per instance), one light, no animation, all on
the CPU; only `dash_blink` follows a target.

- `dash_blink` (duration 0.5 s, finished by about 1 s; the origin the middle of the body at
  the departure; the intensity the dash's power, about 0.6 times at 0): `depart_flash` (one
  white-hot `glow`), `depart_puff` (20 soft puffs blown out of a ball and stopped by a drag),
  `depart_motes` (22 `twinkle` motes from a body-sized box drifting apart), `trail_glow` and
  `trail_core` (beam ribbons of 16 segments to the arrival, whole on the first frame and
  fading from the departure toward the arrival by 0.3 s: their colour a curve of curves over
  the effect's age and along the band), `arrive_motes` (18 motes on a unit sphere around the
  arrival drawn in by a radial field there in 0.2 s), `arrive_flash`, `arrive_ring` and
  `arrive_sparks` (a flash, a rim ring and 24 streaks at 0.1 s); the light on the arrival's
  flash. The arrival follows target 0 (both bands' ends, the four arrival offsets, the motes'
  field centre); without one it is `distance` units along `+Z`. Controls: `color`,
  `distance`, `amount`, `light`. Cost: about 90 particles and two bands of 17 joints, 9
  draws, one light.
- `ground_slam` (0.6 s, finished by 2 s; the origin the impact on the ground, `+Y` up; the
  intensity the slam's strength): `flash` (with the light on it, 0.3 up), `ground_glow` (a
  flat hot spot), `ring` and `ring_slow` (two `Axis` rings, the `glow` look's rim; the first
  ends twice the `radius` across), `dust` (30 lit, alpha-blended, sorted, soft puffs running
  out along the ground), `chips` (16 tetrahedron mesh particles with the rock surface,
  bouncing on a plane and coming to rest), `shock_lens` (the last: `distortion` 0.04, the
  ring's twin lying flat, its control `distortion`). Controls: `color` (the flash, the hot
  spot and the rings, so the light; the dust and the chips keep their earth), `radius`,
  `dust`, `chips`, `light`, `distortion`. Cost: about 50 particles, 7 draws, one light.
- `crit_hit` (0.2 s, finished by 0.5 s; the origin the hit; the intensity how hard): `flash`,
  `star` (a four-pointed `spikes` glare that pops to 1.6 units and shrinks), `streaks` (12
  bold velocity-stretched streaks every way, stopped by a drag of 10 within about 0.7 units),
  `ring`, `glints`; all camera-facing, nothing falls, all within a unit. Controls: `color`,
  `size` (the whole hit scaled: sizes, the balls the streaks and glints leave, their speed,
  the stretch divided), `streaks`, `light`. Cost: about 25 particles, 5 draws, one light.
- `spawn_in` (1 s, finished by 1.6 s; the origin the feet; `height` and `radius` first, as
  EP10's; the intensity how grand): `ring` (a ground ring closing on the feet), `column` (a
  beam from the feet to the head narrowing and brightening, flaring at 0.8 s), `motes` (60
  born on the faces of a box 2.5 radii around the body, drawn in to its axis by a vortex whose
  pull grows with the distance against a drag, critically damped, each at its own height),
  `flash` (at 0.8 s at the body's middle: the moment to show the model), `sparkle` (30
  thrown off the new body); the light at the middle, brightest at 0.82 s. Controls:
  `height`, `radius`, `color`, `amount`, `light`. Cost: about 90 particles and a band of 9
  joints, 5 draws, one light.
- `death_poof` (0.5 s, finished by 2.1 s; the origin the feet; `height` and `radius`; the
  intensity how violent): `flash`, `shell` (the body's outline as a beam bursting white and
  fading in 0.3 s), `motes` (90 in three waves from inside the body's box, outward, then up on
  the air and stirred by noise), `puff` (10 soft glows), `ring` (over the ground), `streaks`
  (14); the light at the middle. Controls: `height`, `radius`, `color`, `amount`, `light`.
  Cost: about 115 particles and a band of 9 joints, 6 draws, one light.
- **The lists** (`preset_files.rs`, and the rules' texts amended): the presets that follow a
  target have `dash_blink` (SFX-239); the bending presets have `ground_slam` (`shock_lens`,
  `distortion`; SFX-245).
- **A fix found on the way:** `io::to_ron` wrote `\r\n` line ends on Windows (ron's default
  there), so on a Windows machine every file saved by the editor differed from the shipped one
  and three tests that compare files with `to_ron` failed (`presets.rs`, `preset_files.rs`).
  The pack was built on a base without the fix; `develop` has the same fix (SFX-028 amended,
  REL6), which the pack kept when it was moved onto `develop`.
- **Gaps found:** a light layer that follows particles is lit in its own colour times the
  particle's hue, and a colour control recolours both, so `dash_blink`'s and `ground_slam`'s
  light shows the player's hue squared (a deeper shade; the point lights of the other three
  show the hue itself; pinned by a test as it is); a light cannot follow a target, so the
  dash's arrival light rides on a particle of its flash; a shape's numbers cannot follow a
  target, so nothing is born along the dash's path (the streak is two bands, not motes shed
  along the way); a box is the nearest shape to a body (the spawn's motes start on its faces,
  so a third come from its top and bottom); a burst's count is a density, rounded down
  (SE29, done 2026-12-02: a whole slider can now set a burst's count; EP12's presets keep
  their densities); `speed_lines` (camera-space streaks along a dash) waits for SE26 and is not in the
  pack.
- **Review** (independent, read-only, 2026-12-02) found and fixed: the SFX-096 amendment's
  escapes, the rule's claim about the light's colour (now: the hue's square for a light on
  particles), four texts (the departure motes' speed, the arrival motes' timing, the
  death's end time, the spawn column's flare), and tests made tighter (the controls' list
  and ranges, the dash at a distance of 20 and over the departure's whole life, four seeds
  for the crit, the lens' strength, the colours left bit for bit, the motes' heights). The
  crit's streaks reached 1.03 units at one seed: their drag is now 10 (they stay within 0.9).
  `site/index.html` regenerated (it also takes up EP11's reviewed texts it had missed).
- **Windows:** on the old base the editor's tests `files::save_writes_the_shown_effect…`,
  `files::an_outside_edit_shows_live…` and `model::an_export_written_and_loaded_back…`
  failed on Windows (paths with `\`); `develop` fixed them (`390eda4`, REL7).
- `scripts/gallery.sh` has a row for each: `dash_blink` and `crit_hit` are lifted a unit
  (their origin is the body's middle), the dash seen from the side along the world's `+X`.

**EP18 Disc weapons (done 2026-12-02).** Five files in `assets/effects/`, each with its
texts, provenance, named controls and a gallery image; written as files by an agent
(generated, then saved through the editor, `io::to_ron`'s form), played offscreen in the
editor over its control server and judged from screenshots (`screenshots/ep18/`: the point-lit
scene, the PBR scene at 40 units, the disc on a line and a circle), every number invented.
The second of the arena packs' order: the effects of guns that fire small glowing discs,
generic (no game, no rules). The pack builds nothing in the library; its rule SFX-261 records
what the files claim and `tests/it/disc_pack.rs` (20 tests, on the core's CPU twin) checks it.
Each preset has a `color` control (the owner's colour, SE22 per instance) and a `light`
control, one light layer, no animation, no target, all on the CPU.

- `disc_projectile` (a loop, no prewarm; the origin the disc's centre, `+Z` its flight, the
  disc in the effect's XZ plane; the intensity the disc's charge, dark at 0): riding on the
  entity (`Local`) `halo` (a steady soft glow a unit across, what reads at 40 units), `core`
  (a white-hot glow inside the rim), `rim` (thin `Axis` rings in the disc's plane, the
  accent) and `blades` (one three-pointed `star` lying in the plane, turning at 15 radians a
  second); left in the world `sparks` (40 a second flung straight out of the rim with 0.3 of
  the disc's velocity, in the accent), `trail` and `trail_glow` (`Strip::Trail` ribbons over
  the last 0.3 and 0.45 s, so the trail stays where the disc went, round curves and through
  bounces) and `motes` (3 a unit flown). The light stands on the halo (an `Emitter` light, so
  it shows the colour's hue itself). `halo` and `core` keep their rate at any level of
  detail. Controls: `color` (halo, core, star, bands, motes), `accent` (rim and sparks: the
  element's tint), `size`, `trail_length`, `spin` (the star's turn and the sparks' speed),
  `light`. Cost: about 70 particles at 30 units a second and two bands of about 18 and 27
  joints at 60 frames a second, 8 draws, one light. Tested on a circle and on a way that
  bounces off a wall: every joint lies on the way the disc went, the bands reach back their
  whole length, both legs of a bounce are held.
- `disc_ricochet` (0.15 s, finished by 0.5 s; the origin the bounce, `+Y` the surface's
  normal, `+Z` the outgoing direction; the intensity how hard): `flash`, `fan` (22 streaks in
  a cone of 0.35 radians round `+Z` raised 22 degrees, pulled back to the surface and
  bouncing on it), `ring` and `spot` flat on the surface (`Axis`); the light 0.15 over the
  bounce for 0.2 s. Controls: `color`, `sparks`, `light`. Cost: about 25 particles, 4 draws,
  one light.
- `grinding_sparks` (a loop, prewarm 2 s; the origin the contact, `+Y` the surface's normal,
  the disc in the YZ plane, its rim moving along `+Z` there; the intensity how hard it grinds;
  generic: a grinder, a saw, a wheel on metal serve EP13): `sparks` (20 to 110 a second in a
  cone of 0.28 radians round `+Z` raised 22 degrees, the world's gravity, bouncing on the
  surface) and `bits` (larger, slower, higher) in the world, `hot_spot` (a flickering glare)
  and `glow` (the heat flat in the surface) riding, `smoke` (lit, alpha-blended, sorted, its
  grey kept by the colour control) rising in the world. One light on the glare flickering by
  a repeating curve over the effect's age (half to all of 16000 lumens at full intensity).
  Controls: `color`, `spin` (more and faster sparks and bits), `smoke`, `light`. Cost: about
  85 particles at intensity 1 (25 at 0), 5 draws, one light.
- `disc_split` (0.1 s, finished by 0.56 s; the origin the split, `+Z` the flight): `flash`,
  `streaks` (14 fanning forward within 0.85 radians, stopped within 1.6 units), `ring` across
  the flight (`Axis`, `+Z`), `glints`. Controls: `color`, `count` (since SE29, 2026-12-02: the
  number of streaks, a whole slider `0..32` setting `streaks.bursts[0].count` exactly and the
  glints' to half of it, a half rounded up, so 7 glints by default instead of 8; before, a
  density on both rounded down; not a number of discs), `light`. Cost: about 25 particles, 4 draws, one
  light. The game spawns the new discs.
- `proximity_mine` (a loop, prewarm 2 s; the origin the mine on the ground, `+Y` up; the
  intensity how near it is to going off): `core` (one blink at a time, a rate of 1, 3 and 8 a
  second at 0, 0.5 and 1, each larger and brighter), `ember` (a steady dim point), `ring` (a
  thin warning ring at the `radius`, flat) and `pulse` (a ring running out to it, 0.5 to 3 a
  second); the light on the blink (a light on particles: the colour's square, the file's light
  colour the control's default so the default shows its square too). Every emitter keeps its
  rate at any level of detail: the blinks are the countdown. Controls: `color`, `radius`
  (`0.5..8`, default 2.5), `light`. Cost: about 10 particles, 4 draws, one light.
- **The lists:** the prewarmed presets (SFX-231, `preset_files.rs`) have `grinding_sparks`
  and `proximity_mine` (2 s each).
- **Gaps found:** a particle's first, partial step is a straight move that no field sees
  (SFX-010's birth), so a particle born behind or heading through a plane is under it in its
  first frame: the ricochet's and the grinder's sparks start just over the surface and head
  away from it; a rate with an intensity curve changes the blink's frequency only (the mine
  has no "Every Nth" control of a pattern, SE29); a `Local` emitter's gravity is the effect's
  (the ricochet's sparks fall to the surface they hit, on a wall too: kept, and said); a colour
  control recolours a white-hot key to the pure hue at its peak, so the default colour's
  flashes are whiter than another's (as EP12); the disc's sparks leave radially, not
  tangentially (no tangential aim; a vortex on world particles would not follow the disc);
  orbiting discs needed SE24 (since done), cuts in walls SE19, the ricochet's fan has no `accent` of its own
  (the game passes the element's colour as `color` for an element's bounce).
- **Review** (independent, read-only, 2026-12-02) found and fixed: the test file unformatted;
  the mine's particle light white in the file (its default colour then showed the hue, every
  other its square: it now holds the control's default, and a test checks it); the rule's
  claim that the sparks fly straight out (true of a disc that stands; qualified); texts
  (`trail_glow`'s width, the size of the disc, the grinder's smoke rises, the ricochet's
  gravity is the surface's, joints recorded once a frame, turns a second, when to despawn
  the disc, the trail at intensity 0 about a third as bright); tests made tighter (the
  trails reach back their whole length at `trail_length` 3 and 40 units a second, one blink
  at a time, the grinder's light reaches its peak and stands on the glare, four seeds for
  the grinder's angles, the ricochet's reach back 0.008); the mine's emitters and the disc's
  halo and core now keep their rate at any level of detail (the review's design note: a
  lower level of detail made the mine blink as if calmer).
- `scripts/gallery.sh` has a row for each: the disc and the split are lifted a unit, the
  disc flies on the line with its trail three times as long (the editor's node is slow) and
  is followed like `magic_projectile`; `site/index.html` regenerated.
- **`orbit_discs` (added with SE24, 2026-12-02).** A sixth preset: discs circling a body as a
  shield, made as a file by an agent (generated, saved in `io::to_ron`'s form), played
  offscreen in the editor over its control server round the status pack's stand-in body and
  judged from screenshots (`screenshots/se24/`: the point-lit scene from the side and from
  above with six wider discs, a fast spin, the PBR scene near and at 40 units). The origin
  the body's feet, everything riding on it (`space: Local`). Each disc is four emitters born
  alike (`halo`, `core`, `rim`, `blades`) by a repeating burst of one at one point of the
  ring (exact times, unlike a rate's end-of-frame births), held by an orbit field with a flat
  band and a pull of 40; each lives a turn and an eighth and hands over to the next one born
  there by complementary fades, so `count` (1..8, a third of it divides the bursts'
  `repeat`) and `spin` (0.25..3: speeds times it, lifetimes, the repeat, the trail's
  interval and the prewarm over it) change it live and evenly. The stars turn ten thirds of
  a turn a ring's turn, so a hand-over's two stars stand alike. The tails are glows left
  every `0.024/spin` s by a clear fifth emitter `pace` that lives exactly a turn (a parent
  that crossfades would double a tail at every hand-over: the review's catch), drawn along
  their motion and held on the ring by their own orbit at half the discs' rate, so each
  tail is a smooth arc of 0.79 radians at any spin. Controls: color, radius (0.4..3, 0.9),
  height (0..4, 1), count (3; a whole slider since SE29, 2026-12-02, so a value between
  whole numbers no longer breaks the even spacing: 4.6 runs as 5), spin, light; the light at the ring's centre (6000 to 24000
  lumens with the intensity). Cost: about 130 particles for three discs (about 340 for
  eight), 6 draws, one light; prewarm 1.8 s. Tests: `disc_pack.rs` (the pack's 20 extended
  to it and 5 more: the ring at four radii, heights and spins, standing and walking; the
  turn's direction and rate and the emitters together; the count's discs evenly spaced and
  steady in their hand-overs, and a count changed live; the stars alike at a hand-over; the
  tails behind their discs, as many at any spin, none doubled) and `preset_files.rs` (its
  prewarm). Gaps: a ribbon is one band per emitter, so the tails are held streaks, not
  ribbons; the light stands at the ring's centre, inside the body: it shows as a pool on the
  floor round the feet, not on the body's front (lights on the discs would jump from disc to
  disc at the hand-overs).

**EP19 Elements (done 2026-12-02).** Nine files in `assets/effects/`, each with its texts,
provenance, named controls and a gallery image; written as files by an agent (generated, then
saved through the editor, `io::to_ron`'s form), played offscreen in the editor over its
control server and judged from screenshots (`screenshots/ep19/`: the point-lit scene at
exposure 12, the PBR scene at about 15 units), every number invented. The third of the arena
packs' order: the hits and lingering areas of a disc tagged with an element, generic (no game,
no rules, no reactions: the game decides when steam is made). The pack builds nothing in the
library; its rule SFX-262 records what the files claim and `tests/it/elements_pack.rs` (21
tests, on the core's CPU twin) checks it. Each element has its own shape language: fire rises
and flickers (flame-look tongues held by rising air), frost is sharp (shard meshes along their
flight, thin rings, a six-pointed crystal), shock is jagged (SE20 beam branches, zigzag
crackles), toxic is round (round lit puffs, bubbles), void flows inward (spirals, collapsing
rings, an inward lens). Each preset has a `color` control first (the element's tint, its
natural colour by default; SE22 per instance) and no other colour; all on the CPU, no
animation, no target.

- `fire_impact` (0.46 s, finished by 1.5 s; the origin the hit, `+Y` the surface's normal;
  the intensity the hit's strength): `flash`, `tongues` (24 flame-look flames and 16 more
  0.05 s later thrown up within 0.75 rad, caught by air rising at 2.6 units a second, so they
  slow, rise and burn out), `fire` (a moment of fire on a disc of 0.35: 200 a second dying to
  none at 0.45 s), `embers` (30 flickering streaks carried up), `scorch` (flat, cooling from
  white through the colour to a dull red in 1.4 s); a point light that flickers and dies by
  0.9 s. Controls: `color`, `amount` (tongues, fire, embers), `light`. Cost: about 110
  particles at the most, 5 draws, one light.
- `fire_line` (a loop, prewarm 2 s; the origin one end of the strip on the ground, the fire
  along `+Z`; the intensity the fire's strength, a low smoulder at 0): `flames` (25 a second
  a unit), `tips` (larger, softer, licking higher), `embers`, `bed` (flat glows along the
  strip), `haze` (the distortion look, 0.03, last; control `haze`); the lines are `Line`
  shapes turned by the orientation so their `end.y` is the effect's `+Z`, and `length`
  (`1..12`, default 4) sets every line's end, every emitter's density (times the length over
  4) and the three lights (an `Axis` spread from 0.5 to the length less 0.5, flickering by a
  repeating curve). Controls: `color`, `length`, `light`, `haze`. Cost: about 120 particles at
  a length of 4, 5 draws, three lights.
- `frost_impact` (0.1 s, finished by 1.5 s; the origin the hit, `+Y` the normal): `flash`,
  `shards` (14 shard meshes oriented along their flight, falling and skittering on a plane),
  `puff` (soft), `ring` (flat, racing out), `frost` (a flat six-rayed `star`, the crystal left
  on the surface), `glints`; a cold point light. Controls: `color`, `amount`, `light`. Cost:
  about 45 particles, 6 draws, one light.
- `ice_shatter` (0.1 s, finished by 2.75 s; the origin the feet; louder than the impact):
  `flash` (at the body's middle), `shards` (36 tumbling shard meshes) and `chunks` (8
  tetrahedra) born inside the body's box from a tenth to nine tenths of its height (so none
  starts on the ground) and thrown away from its middle, bouncing to rest on a plane, `mist`
  (lit, alpha, sorted, soft, sinking), `glints`, `ring`; the light at the body's middle.
  Controls: `color`, `height` (`0.5..6`, 1.8), `radius` (`0.1..2`, 0.35), `amount`, `light`.
  Cost: about 95 particles, 6 draws, one light.
- `shock_impact` (0.36 s, finished by 0.65 s): `flash`, `arcs` (five arcs 78 degrees off
  `+Y`) and `arcs_high` (three at 40 degrees), each the branches of an unseen stem through the
  hit (tesla_coil's way: its halves longer than `max_link`), 0.56 to 1.12 units long, chosen
  anew 24 and 20 times a second and fading out by 0.35 s; `sparks` (bouncing), `crackle` (16
  tiny streaks a jitter field throws this way and that), `scorch`; a point light flickering on
  and off as it dies. A chain between targets is `lightning_arc` with its far end on the next
  target, one per link (said in the description). Controls: `color`, `amount`, `light`. Cost:
  about 40 particles and two bands, 6 draws, one light.
- `toxic_cloud` (a loop, prewarm 4.5 s; the origin the area's middle on the ground; every
  emitter in the world; the intensity the cloud's thickness): `cloud` (round, lit,
  alpha-blended, sorted, soft puffs on a disc of 0.85 radii, 0.6 up), `glow` (an unlit inner
  glow so it shows in the dark), `bubbles` (rims rising slowly) and `pops` (a child at their
  death), `mist` (additive torn wisps at its feet); a dim light. At intensity 0 nothing shows
  (every alpha and the bubbles' rate follow it), so the game fades it by the intensity.
  Controls: `color`, `radius` (`0.5..8`, 2.5: the discs, the densities and sizes, the light's
  range), `light`. Cost: about 130 particles at the default radius, 5 draws, one light.
- `void_singularity` (2.25 s, finished by 2.95 s; the origin its centre): `core` (an
  alpha-blended black ball, not recoloured), `rim` (the light stands on it), `motes` and
  `streaks` (born on spheres of the radius and 1.2 radii, drawn in by a vortex round `+Y` and
  a radial pull with an approach: inward spirals, faster as they fall), `rings` (four camera
  rings collapsing onto the core), then at 2.2 s the pop: `flash`, `burst` (40 streaks),
  `shock` (a ring racing out), the light flaring from under 7000 to 50000 lumens; `lens` (the
  distortion look at 0.05 with a negative radial push, last; control `distortion`). Controls:
  `color`, `radius` (`1..8`, 3), `light`, `distortion`. Cost: about 120 particles at the most,
  9 draws, one light.
- `steam_screen` (3.05 s, finished by 6.7 s; the origin its middle on the ground; every
  emitter in the world; the intensity not used): `billow` (28 dense lit puffs thrown out and
  held by the air about 2 units out), `fill` (puffs in a ball of 0.7 radii for 3 s), `hiss`
  (thin jets for 0.6 s), `spray` (hot droplets); lit, alpha-blended, sorted, soft; no light.
  Controls: `color`, `radius` (`0.5..8`, 2.5), `amount`. Cost: about 70 particles, 4 draws, no
  light.
- `emp_dome` (0.72 s, finished by 1.25 s; the origin the centre on the ground): `flash`,
  `shell` (90 `Perp` tiles thrown out over the hemisphere and stopped by a drag at the radius,
  `motion: Closed` so they stop exactly there; they twinkle and fade, brighter at the dome's
  rim where they overlap), `points` (twinkling on the hemisphere, a cone of 90 degrees with
  `min_distance` = `max_distance` = the radius), `arcs` and `arcs_low` (beam branches from the
  centre up into the dome, 30 and 70 degrees off `+Y`), `ring`, `sparks`; a flickering point
  light. `radius` (`1..10`, 4) scales the shell's speed and tiles, the points' distance, the
  arcs' stems, `max_link` and crackle, the ring and the light's range. Controls: `color`,
  `radius`, `light`. Cost: about 150 particles and two bands, 7 draws, one light.
- **The lists** (`preset_files.rs`, the rules' texts amended): the prewarmed presets
  (SFX-231) have `fire_line` (2 s) and `toxic_cloud` (4.5 s); the bending presets (SFX-245)
  have `fire_line`'s `haze` and `void_singularity`'s `lens`. The adapter README's prewarm list
  also takes up EP18's `grinding_sparks` and `proximity_mine`, which it had missed.
- **Gaps found:** a rate over a curve (an intensity curve) cannot be a control's target, so
  every size control reaches densities (`quick.density`) instead; a control maps linearly,
  so a cloud's density follows its radius, not its area (a large `toxic_cloud` is a little
  thicker); an alpha-blended black core under additive glows depends on the draw order of
  emitters at one place (the void's rim is a ring with a dark middle so the core shows); a
  particle's first, partial step is a straight move no field sees, so pieces born on a plane
  sink through it (the shatter's boxes start a tenth of the body's height up); `Line` and
  `Disc` shapes lie in the local XY plane and aim along `-Z`, so an orientation turns them
  and the length control targets `shape.end.y`; flames are the soft `flame` look (a textured
  flame waits for EP6). No reaction logic (fire meeting frost makes steam) is in the library:
  the game spawns `steam_screen`.
- **Review** (independent, read-only, 2026-12-02) found and fixed: the rule's prewarm claim
  (the toxic droplets, a child, are left out of the count, not counted with their parent);
  claims that no test checked (the haze's density along the strip and its alpha with the
  intensity, the lens strongest before the pop and gone with it, the toxic puffs alpha-blended,
  the droplets four a bubble at its death, every void mote born on its sphere, the streaks'
  spiral checked on enough frames, the void's light on the rim, `fire_line`'s air and embers
  over four seeds, each shatter mesh's shape pinned, the marks over the origin in x and z, the
  dome's shell whole at 0.6 s); texts (the bands' joints, 53 and 55; the steam's billow stops
  0.8 of the radius out; the void's vortex strengths have no keys, its streaks rise from the
  start, its spirals turn round `+Y`; the toxic glow's own disc and the mist's size; "twenty
  times a second or more"; the fire's factors at intensity 0; the README's cloud is despawned
  once faded); `void_singularity`'s `radius` now scales its core, rim and flash too (at a
  radius of 1 the motes started inside the rim) and `ice_shatter`'s `height` its flash.
- `scripts/gallery.sh` has a row for each: `fire_line` seen from the front along the world's
  `+X`, `void_singularity` lifted 3.4 units, the lit clouds with more light;
  `site/index.html` regenerated.

**EP20 Arena (done 2026-12-02).** Six files in `assets/effects/`, each with its texts,
provenance, named controls and a gallery image; written as files by an agent (generated, then
saved through the editor, `io::to_ron`'s form), played offscreen in the editor over its control
server and judged from screenshots (`screenshots/ep20/`: the PBR scene at exposure 11 from a
player's height and from 22 units, the point-lit scene at exposure 12, the wall from inside and
outside and while its radius changes), every number invented. The fourth and last of the arena
packs' order: an arena's level pieces and fairness cues, placed many times in a map, generic
(no game, no rules). The pack builds nothing in the library; its rule SFX-263 records what the
files claim and `tests/it/arena_pack.rs` (18 tests, on the core's CPU twin) checks it. Each
preset has a `color` control first (a team's or an owner's colour; the pedestal's the item's
rarity; SE22 per instance) and no other colour; every emitter is in the effect's space
(`Local`); all on the CPU, no animation, no target. The loops start full; the cues (the
telegraph whole, the pads' rings and glows, the wall's band) keep their rate at any level of
detail.

- `area_telegraph` (a loop, prewarm 1 s; the origin the centre on the ground, `+Y` up; the
  intensity the countdown's progress): `ring` (the rim, flat rings twice the `radius` across,
  6 a second fading in and out so it stands steady), `pulse` (a flash of the rim, one at a
  time, 0.7 a second at 0, 1.5 at 0.6, 3 at 0.85 and 6 at 1, white-hot at the end), `fill` (a
  soft flat disc whose size is the intensity times the rim's) and `front` (a thin ring at the
  fill's edge sweeping out to the rim); all flat (`Axis`, `+Y`), unlit, additive, the glow
  look's rim; the rings' own glow leaves a small point at the centre. Controls: `color`,
  `radius` (`0.5..12`, 4), `brightness` (`0.25..4`, for a light floor). Cost: about 12
  particles, 4 draws, no light (many may show at once). The most reused preset of the arena (a
  meteor's or a strike's warning). **Dashed rim (added with SE23, 2026-12-02):** the rim is now
  the `shape` look's ring (size 0.965, line 0.035 of the half side, a soft inward glow 0.12),
  solid by default, so the default reads as before with a crisper line
  (`screenshots/se23/area_telegraph_before.png`, `…_after_solid.png`); the controls `dashes`
  (`0..32`, 0: solid; each dash 0.6 of its period, round-ended) and `spin` (`−0.25..0.25` turns
  a second, 0.02: its `shape` channel's slope over the effect's age, so every particle of the
  rim shows the dashes at the same place) are added; the gallery image shows 16 dashes
  (`…_after_dashed.png`). Tests (`arena_pack.rs`, now 19): the controls and their defaults
  (`dashes`' default is its lower end, the one slider allowed so, SFX-263 amended), and a new
  one: solid all round at the default, n dashes (rounded) at three radii, the turn alike for
  every particle and growing by `spin` a second at three intensities, counter-clockwise seen
  from above.
- `jump_pad` (a loop, prewarm 2 s; the origin the pad's centre, `+Y` up; the intensity its
  charge): `glow` and `rim` flat on the pad, `rings` (flat rings rising up the axis at the
  `height` a second for 1 s, narrowing, 0.6 to 2.5 a second), `motes` (streaks rushing up from
  a disc of 0.85 radii, 4 to 24 a second), `column` (a beam ribbon to the height, fading up);
  a point light on the pad. Controls: `color`, `radius` (`0.3..3`, 1), `height` (`1..12`, 4),
  `light`. Cost: about 30 particles and a band of 9 joints, 5 draws, one light.
- `launch_burst` (0.15 s, finished by 0.8 s; the origin the pad's centre; the intensity the
  launch's strength): `flash`, `spot` (flat), `rings` (three flat rings at 0, 0.05 and 0.1 s
  rushing up about 2.2 units and widening), `streaks` (28 thrown up within 0.15 rad, about 3.5
  to 4 units), `puff` (14 soft glows blown out over the pad's edge); a light flashing and dark
  by 0.35 s. Controls: `color`, `radius` (`0.3..3`, 1), `light`. Cost: about 50 particles, 5
  draws, one light.
- `teleporter_pad` (a loop, prewarm 3 s; the origin the pad's centre; the intensity active or
  idle): `ring` and `floor` flat, `curtain` (twinkling motes rising off the circle of the
  `radius`, 10 to 30 a second at 1.25), `core` (motes up the middle), `column` (a soft beam),
  `shimmer` (the distortion look, 0.03, last; control `shimmer`); a point light. Arrivals and
  departures are EP12's `dash_blink` and `spawn_in`. Controls: `color`, `radius` (`0.4..4`,
  1.25), `light`, `shimmer`. Cost: about 100 particles and a band of 11 joints, 6 draws, one
  light.
- `item_pedestal` (a loop, prewarm 3 s; the origin the pedestal's top; the intensity whether
  the item is there): `beam` (a soft beam ribbon to the `height`), `halo`, `motes` (born on a
  ring of 0.3 to 0.38, spiralling up counter-clockwise round `+Y`: a vortex with a pull, a
  drag and a lift), `ring` (a slow ring widening on the pedestal); a point light. Controls:
  `color` (the rarity), `height` (`0.5..6`, 2), `light`. Cost: about 30 particles and a band
  of 11 joints, 4 draws, one light.
- `kill_zone_wall` (a loop, prewarm 3 s; the origin the area's centre on the ground; the
  intensity the danger): on the circle of the `radius` `motes` (twinkling, rising to the
  `height`), `streaks` (rising fast), `band` (soft glows at the foot driven along the circle by
  a vortex and drawn along their motion, so a band flows round the wall; keeps its rate at any
  level of detail), `curtain` (tall faint glows, velocity-stretched to the wall's height),
  `shimmer` (the distortion look, 0.04, last; control `shimmer`); no light. Density: every
  rate times `0.4 + 0.03·radius`, the motes', streaks', band's and shimmer's sizes times
  `0.5 + 0.025·radius`: about 360 particles at the default 20, 160 at 2, 770 at 60 (the
  slider's top bounds it), 5 draws. A radius changed while it runs (SFX-233: the particles
  stay) shows on the new circle within 3 s, as a particle keeps the circle it was born on;
  tested from 20 to 10 and to 30. Controls: `color`, `radius` (`2..60`, 20), `height` (`1..20`,
  8), `shimmer`.
- **The lists** (`preset_files.rs`, the rules' texts amended): the prewarmed presets
  (SFX-231) have `area_telegraph` (1 s), `jump_pad` (2 s), `teleporter_pad`, `item_pedestal`
  and `kill_zone_wall` (3 s); the bending presets (SFX-245) have `teleporter_pad`'s and
  `kill_zone_wall`'s `shimmer`. `scripts/gallery.sh` resets the intensity to 1 for every
  preset (the telegraph's picture is at 0.6).
- **Gaps found:** a dashed telegraph ring waited for SE23 (since done); a flat piece reads less from a low,
  grazing view far off (the telegraph has a `brightness` control for light floors); the glow
  look's falloff cannot be zero, so every ring has a small point at its centre (kept: it marks
  where a strike lands); a particle keeps the shape it was born on, so a wall whose radius
  jumps shows two circles for up to 2.9 s (the game shrinks it in small steps; each new value
  is a bake, shared, so a few times a second rather than every frame); the motes cannot be
  born at a few fixed points (no shape of points with a control on its radius), so the
  teleporter has a curtain on its circle and a column in the middle, not separate columns;
  sliders clamp, so a larger blast or safe area needs a copy with a larger `max`; a picked
  colour recolours the white-hot keys too (as EP12, EP18); the editor's `seek` to the moment
  it already shows, after a control changed while paused, shows the old picture (seek to
  another moment, or step).
- **Review** (independent, read-only, 2026-12-02) found and fixed: texts (the wall's stale
  rates and the curtain's length, 8 units not 5; the launch's rise of the streaks and the
  rings; the shimmer's disc written as a float's artefact; the pedestal's climb; the
  telegraph's and the pad's counts; the wall's sizes, the curtain unscaled); tests made
  tighter or added (the pad's rings reach the height within a frame, the wall's budget over
  every frame and two seeds, the shimmers rise and their alpha follows the intensity, the
  teleporter names the arrival's presets, the launch's rings looked at after 0.1 s, the
  lights at intensity 0 too); the README's "What to know" says the sliders' caps, the band's
  cost at a low level of detail, the white-hot keys and the pedestal's motes below a height
  of 1.
- `scripts/gallery.sh` has a row for each; `site/index.html` regenerated.

Later (no pack yet): tyre smoke and boat wakes (emitters on wheels, decals), character auras and
dissolves (sampling a skinned mesh, a dissolve look), weather following the camera (an emitter
box that wraps its particles), ground fog cards (the low-resolution pass), sparks and rain colliding
with any geometry through the depth buffer.

**EP21 Space explosions (built 2026-12-05, at the user's request for the Freelancer port).**
The user's words: a new set of explosions like `vacuum_explosion` (the port draws every
explosion with it, ENH-031 there) for the port: variations for mines and missiles; the ship
explosion "super but can be enhanced in a second version" with improvements to the ring;
configuration for all explosions of particle count and the cloud's colour; the cloud
altered at random so explosions look variable. The user chose (2026-12-05): all four ring
improvements offered (a shimmer, a double ring, a torn edge, a random tilt), the variation as
data with SE30's spreads (no new library feature), and a library pack (generic names, no game
data; the port copies the files). Three files in `assets/effects/`, written by an agent
(generated by a script, then saved through the editor, `io::to_ron`'s form), played offscreen in
the editor over its control server and judged from screenshots (`screenshots/ep21/`: the
point-lit scene at exposure 12 at several moments, edge-on, six seeds, the shimmer over the wire
scene at 0 and 2), every number invented. `vacuum_explosion` is unchanged. The pack builds
nothing in the library; its rule SFX-282 records what the files claim and
`tests/it/space_pack.rs` (on the core's CPU twin) checks it; SFX-281's table and
`preview_heights.rs` (88 presets) gain the three at 6, `preset_files.rs`' list of the presets
that bend the air gains their `shock`.

- **One set of controls** on all three: `size` (no spread; 1 suits a ship of radius 3, as
  before), `particles` (every burst of many, the single quads stay), `cloud`, `sparks`, `debris`
  (each `0..2`), `ring` (the ring's brightness), `shimmer` (the distortion's strength), `light`,
  the colours `fire_color` (core, sparks, debris), `cloud_color` (the gas and its lobes alone,
  new) and `ring_color`; the variety `cloud_turn` (the lobes' heading, ±50°), `cloud_lobes`
  (which lobe is largest, `0..1`), `cloud_swell` (`0.6..1.4`) and on the flat two `tilt` (±25°,
  the ring quads' normal and the streaks' shapes together; a linear map of a tangent, exact at
  the ends and 0, within 0.7° between). Spreads, 16 variants: `tilt` 25, `cloud_turn` 50,
  `cloud_lobes` 0.5, `cloud_swell` 0.2, `debris` 0.25, `light` 0.15, `cloud_color` hue 12 and
  saturation 0.2, `ring_color` hue 5.
- `ship_explosion` (0.5 s, over within 4.5 s, about 700 particles, 15 emitters): v1's flash,
  glare, `ring`, `ring_sparks`, core, debris, sparks and dust, plus `ring_wake` (the body: a
  broader rim, EaseOut, never ahead of the edge), `ring_tears` (48 streaks in a band about ±6.3° about
  the plane at the edge's speed ±15 %, the torn edge), `shock` (the `distortion` look on the
  ring's quad, strength 0.05, last), and the gas split into a ball of 66 and lobes of 16, 16 and
  12 (cones turned off the centre).
- `missile_explosion` (0.4 s, over within 2.5 s, about 390 particles): a warm white ring at
  13.4 units a second, 160 fast sparks, 14 small fragments, a cloud of 40 and two lobes of 10,
  a light of 400,000.
- `mine_explosion` (0.4 s, over within 3.5 s, about 640 particles): a double flash, a
  six-pointed glare, a camera-facing shell (rim power 16) with a soft body (rim power 2.5) and
  shimmer, 260 shrapnel streaks on a sphere riding it, 34 casing fragments, a cloud of 50 and
  lobes of 12, 12 and 10; no `tilt`.
- `scripts/gallery.sh` has a row for each; their stills, thumbnails, the site's data and
  pages were made on Windows (Git Bash, ffmpeg 9.1 from winget) with
  `just gallery ship_explosion missile_explosion mine_explosion`; the seven tests of
  `simple_effects`' `packages.rs` that waited for them (SFX-203, SFX-252) pass, and
  `gallery-page.py --check` does.
- Review (an independent agent, 2026-12-05) found and this unit fixed: the mine's second flash
  described as smaller (it is alike: the text now says so), `missile_explosion`'s `lobe_b`
  heading 150 + `cloud_turn` reaching 200 (outside `orientation`'s −180..180; now 130), the
  tears' band described as 6° (6.35°), the lobes' cone as 26° wide (26° to either side), the
  descriptions' "sizes from 0.55 times" (the glows' and the gas' sizes; the streaks', dust's and
  debris' are constants); tests added for the mine's sphere of streaks, `cloud_turn`'s
  headings and range, the pools at `cloud_lobes`' ends with the counts largest, `size` on the
  single quads.
- Open: the port's side (copy the files to `crates/fl-fx/effects/`, a definition per kind of
  explosion, the seed it already passes); the user's look at the three in a window.

## SE7: review and numbers

Measured on an M1 Pro, release build, `smoke_plume` scaled to a number of live particles
(`cargo run --release -p bevy_simple_effects --example gpu_smoke -- --particles N [--cpu]
[--size S]`), 1280 x 720 offscreen, a frame's whole cost with the wait for the GPU:

| Live particles | Size | On the CPU | On the GPU | CPU time of the update (CPU / GPU) |
|---|---|---|---|---|
| 100 000 | x 0.05 (dust) | 19.1 ms | 2.6 ms | 18.9 ms / 1.1 ms |
| 400 000 | x 0.05 (dust) | 73.5 ms | 6.6 ms | 72.8 ms / 2.4 ms |
| 1 000 000 | x 0.05 (dust) | not run | 15.3 ms | - / 3.1 ms |
| 18 000 | x 1 (the file) | 11.2 ms | 11.2 ms | 4.4 ms / 1.2 ms |
| 100 000 | x 1 (large puffs) | 80.7 ms | 76.8 ms | 22.9 ms / 1.4 ms |

What the numbers say:
- The simulation's CPU cost is gone on the GPU (a million particles: 3 ms of CPU a frame, all
  of it Bevy's own frame and the births).
- **Large soft puffs are bound by the fill rate, not by the simulation:** 100 000 puffs of up
  to 110 pixels across blend about half a billion pixels a frame, the same on both paths. Dense
  smoke wants fewer, larger, textured particles (the `sprite` flipbooks and the `six_way` look
  are there for it), not more quads; a half-resolution smoke pass would cut the fill cost by
  four (below).
- The GPU's particles are the CPU's: after 150 frames of air and curl noise from a moving
  emitter every particle's position is within 0.2 % (`tests/it/gpu_sim.rs`), and the two
  renders of `smoke_plume` are alike (`screenshots/se7/plume_18k_{cpu,gpu}.png`).

Follow-ups from SE7 (not done, in the order they would pay):
- **Culling**: done in SE10 (draws out of view are culled by their emitters' boxes); GPU
  emitters with fields that have no speed limit (radial, vortex, noise, jitter, plane) are
  still drawn everywhere.
- **Fill rate:** a half- or quarter-resolution pass for alpha-blended smoke composited over
  the frame; quads cut to the look's disc (an octagon saves about a fifth of the pixels). (SE8
  added the near-camera fade, which collapses faded quads, and discards empty fragments.)
- ~~The draw's vertex count is the capacity~~: done in SE8 (`DrawnQuads`).
- **One draw call and bind group per emitter:** many small effects (hundreds of emitters of a
  few particles each) cost draw calls, not particles; their particles lie in one shared buffer
  since SE35, so one draw per look and blend could batch them.
- **What a GPU emitter cannot have yet:** ribbons, a glow wave, palette and blackbody tints,
  lights and child emitters that follow its particles, custom fields, a property over both the
  age and the speed (`gpu::unsupported`). The tints and the wave are packing arithmetic and
  could move into the pass; lights and children need a readback.
- **The editor:** the particle spreadsheet, `ctl particles` and the overdraw estimate read the
  CPU's batches, so a GPU emitter shows no rows and no overdraw (its live count and CPU time
  are right). A readback of the particle buffer (Bevy's `Readback`, as the tests use) would
  fill them.
- **An early removal** (a kill region, a killing plane) keeps its slot until the particle's
  lifetime ends (the CPU does not see it die), so such an emitter holds fewer particles than
  its capacity.
- **Draw order** of a GPU emitter is its slots' (a freed slot is taken again), not the birth
  order: no difference for additive looks; alpha-blended particles of one emitter overlap in
  another order than on the CPU (neither path sorts by depth: SE5).
- The frames an emitter makes before the compute pipeline is compiled are run as one when it
  is: each waiting particle is aged along its own velocity (not through the fields) and dropped
  when its lifetime ends. An app that needs the first frames exact waits for
  `GpuSimulationReady`. If the pipeline never compiles (a backend that rejects the shader) the
  GPU emitters draw nothing: there is no fall back to the CPU after the start.
- Nothing warns when an emitter asks for the GPU but stays on the CPU (`gpu::unsupported` and
  `Unsupported::text` are there for an editor line or a log).
- A lost device that Bevy recovers from (an app that opts into recovery) keeps the old
  buffers; the effects would have to be placed anew.
- `EffectInstance::gpu_frame` holds the last update only: a caller that updates a backend
  instance twice between two frames loses the first update's spawns (the adapter updates once).
- The independent review of SE7 (2026-11-16) found no difference between `simulate.wesl` and
  the core's functions and none in the uniform's layout; its defects are fixed (waiting frames
  writing one slot twice, the no-compute path never rebuilding effects, the editor's
  per-emitter live count, tables built on inputs no row reads, adoption sized by the baked
  capacity). Edge cases it noted that differ only for non-finite numbers: lengths above 3e38,
  a NaN `response_jitter`, noise coordinates beyond `i32`.
- The port (`fl-fx`) does not use it yet: its converted emitters are `Cpu`. Moving the pin and
  choosing which converted emitters go to the GPU (dense ones the conversion can prove
  supported) is the port's unit (its D-269).

Open questions are listed in ADR 0011 and the SE0 hand-off. The FX2 retail mapping of the
emitters and fields and its gaps: [below](#fx2-retail-mapping-se2); the curves' FX2 notes are
in the SE1 follow-ups.

Follow-ups from SE2d/SE2e:
- An undo or redo of a rename or removal drops the curve editor's property and the selection
  when they no longer exist (it does not map them back to the old name).
- A rename, move, add or removal restarts the running effect (its particles built anew); a
  pool permutation would keep them for a move.
- `cpu_us` is one measured update of copy 0 per emitter (noisy at a few microseconds, the
  fastest of three); the light sampling of the layers that follow the other emitters is in each
  emitter's figure. The overdraw counts every quad as its full square (a soft glow's transparent
  corners included) and ignores occlusion and the depth test.
- A viewport screenshot hides the windows for the frames until its capture is saved (one or
  two frames the user sees without windows).
- `apply --emitter` needs a whole `EmitterDef` (every required field); a partial emitter (only
  the fields to change) would need a merge.
- The editor's text fields send their edit when they lose the focus (Enter, Escape, a click
  elsewhere): a description typed and the window closed without leaving the field is lost.

Follow-ups from SE2c:
- Bevy filters a generated environment map before the frame's cameras draw
  (`filtering_system` before `RenderSystems::Render`), so the cube a frame shows is the one
  rendered the frame before: a burst's refresh is reflected one frame after the burst (also
  with n = 1). Removing the lag needs the cube filtered after the probe's cameras, i.e. our own
  filter pass or a Bevy change.
- A following probe (`ProbeAnchor::Effect`) that moves renders its faces from up to n
  different places; faces of a fast-moving probe disagree slightly until the turn comes round.
- The reach is the effect's origin within the cameras' far plane; an effect whose particles
  fly far from its origin (a bolt) is judged by its origin.

Follow-ups from the SE0 review (not defects of SE0's scope):
- ~~`serde` deserialisation of `Curve`/`Curve2` skips `new`'s checks: validate with `serde(try_from)`.~~ Done in SE0b (SFX-024).
- Removing `ParticleEffect` without despawning leaves its state and draws (add an `On<Remove>` cleanup); the draws are root entities, so hiding the effect does not hide them.
- An emitter transform with zero scale gives a NaN rotation; inherited velocity uses the translation only (no tangential part) and a teleport streaks particles; a huge burst count loops when the pool is full.
- Draws sit at the origin, so Bevy sorts all effects as if there (fine for additive, wrong for blended: SE5).
- Particles in the emitter's local space as an option per emitter (retail needs it; the physics proxies too).
- LOD as a curve (as in retail) instead of a factor; the crates' own versioning before SE6.

Follow-ups from SE0d:
- The control server listens on any address it is given and has no authentication: bind it to
  `127.0.0.1` (the examples do). JSON objects come back with their keys sorted (serde_json
  without `preserve_order`, which would change the workspace's other JSON).
- A dragged slider in the windows is one watch event per frame; a `watch` consumer may want to
  coalesce them.

Follow-ups from SE0c:
- The probe's cube is rendered from one point: reflections of a long plume on large surfaces are
  approximate (parallax correction assumes the scene lies on the probe's box). Centred inside a
  plume its cameras see mostly particles; the editor centres it on the chrome sphere.
- The probe's cameras are ordinary Bevy cameras: an app that queries `With<Camera3d>` alone (a
  `single()`) must filter them out (`Without<EffectProbeCamera>` or its own marker).
- A probe must be inserted once the app runs (Bevy's environment-map filter panics on a
  generated map that exists before its plugin finishes).

Follow-ups from SE0b:
- The editor cannot change an emitter's material (a name the app registers), add or remove
  custom channels, or edit a custom field's function; it edits their numbers. (Emitters are
  added and removed since SE2d, SFX-103.)
- ~~`cargo deny` has no `deny.toml` in this repository (no `just` recipe): the editor's new
  dependencies (bevy_egui, egui, epaint with its default fonts under OFL/UFL, …) were not
  licence-checked by a tool.~~ SE6c: `deny.toml` and CI's `cargo-deny` job (SFX-201), egui's
  fonts the one exception.
- ~~The lit scene's reflections are the point light's and the sun's specular and the environment
  light; particles are not in the depth prepass, so screen-space reflections would not show them.~~
  SE0c: a reflection probe and several lights.

Follow-ups from SE0e:
- Bevy's `radius` widens a light's specular highlight, not its diffuse falloff: on the editor's
  glossy floor each follower shows as a soft disc. A one-sided `RectLight` pair or a tube light
  would give a streak; Bevy 0.20 has no tube light.
- `PerParticle` picks particles by their seed (about one in N), not by their spawn order (the
  pool keeps no spawn counter); a light jumps to the next picked particle when its own dies.
- The spot's intensity is a Bevy spot's (a point light's power masked by the cone, not
  concentrated into it); emitter-shaped lights do not follow an emitter's local-space option
  (there is none yet).
- ~~The editor's camera has no command-line or `ctl` placement: screenshots of the lights from
  other angles come from the adapter's GPU tests (`SIMPLE_EFFECTS_SHOTS=DIR`).~~ `ctl camera`
  since SFX-108; `--camera`, `--look-at`, `--fov` since ED2 (SFX-318).

Follow-ups from SE1/SE1b:
- FX2's differential tests need retail's exact float order and quirks on top of these modes:
  the colour ramps' byte quantisation (a packed-colour `Lerp` type, whose `rises`/`rises_outer`
  compare the packed value and the channel sums), the cached segment walk of `FRampSingle::Eval`
  (a `Step` exactly at an interior key reads the earlier value when walking up), the SSE
  smoothstep variant (float-rounded), the color ramp's `EvalPacked` weight bug, the slopes'
  `1e-4` time floor of `ComputeSlopes`. Our curves match the transcribed formulas to `1e-5`.
- More for FX2, found by the SE1 review (alchemy_ramp.cpp, alchemy_common.cpp):
  - Mode bytes outside `0..=6`: `FRampSingle`/`FRampColor::SetMode` index their 14-entry
    table unchecked (on an x87 CPU modes 7..13 are the SSE entries, on an SSE CPU a mode of 7 or
    more reads past it); the nested ramps blend modes 1 and above 6 linearly.
  - Equal key times: `FFxAnimatedSingle`'s `InsertTrackKey` puts a new key *before* the keys of
    its time, `FRampSingle`/`FRampColor`'s `UpperBound` after them; our curves keep the given
    order, so FX2 reverses a track's runs of equal times.
  - Colour and alpha: retail's colour ramp decides its rise on RGB alone (packed or the sums)
    and the alpha is a separate ramp with its own keys, mode and rise; a `Vec4` curve shares its
    keys and `rises` sums the alpha in. FX2 needs separate colour and alpha curves (or its own
    `Lerp` type) where the two differ.
  - `RampPackRgb` truncates `c × 255` without masking, so a channel above 1 (HDR) bleeds into
    its neighbour; the blend's `>> 8` with `W <= 255` stops just short of the next key.
  - A track without keys is its `Weight` (`FFxAnimatedSingle::Eval`); the loader gives an
    empty nested child a `0` key (`ReadNestedSingleRamp`) or the grey default (colour).
  - Precision: our Hermite sums its basis, `u` and `RepeatOffset`'s `vl − v0` in `f32` where
    retail keeps the x87's double; the `retail_*` tests pass at `2e-5` with values in `-1..1` and short spans only.
  - The nested ramps' mode mapping (5 `EaseByFall`, 6 `EaseByRise`, SFX-054) has no
    transcription test yet, only the port's own blend test.
- A Bézier near a vertical time tangent (both weights 1, the segment's middle) is solved to a
  few thousandths only (bisection in `f32`); a table blurs a `Step` within one cell.
- A curve's map form in RON (`{"keys": …, "before": …}`) is less tidy than a struct; it keeps
  old files and the key-list form readable by one visitor.
- `laser_beam`: one camera-facing quad per bolt shrinks to its width seen along its flight
  (retail draws two crossed planes); SE3's ribbons or crossed quads would fix it. The flare's
  rate curve is a copy of the bolt's (SE4's child effects or emission events would tie them).
  The trail is the bolt's own fading tail, not particles left behind (SE3).
- `dust_motes` is alpha-blended and unsorted until SE5.
- The fields' falloff curves (radial, vortex) are plain curves, not properties: Advanced and
  `ctl set` edit their keys, the curve editor cannot open them (`param::props_mut` lists
  properties only). Found by the SE2b audit.
- SE2b compares runs for the presets' own parameters only; the parameters a structural choice
  brings (a box's half extents after switching a cone to a box) are checked for their wiring
  (path, editor, registry, instance, undo), not for a change of the run: at their defaults many
  change nothing (a constant made a curve of two equal keys).

Follow-ups from SE1c:
- The colour first kept each key's luminance, which made a dark-luminance target very bright
  (pure blue ×14, red ×4.7 on HDR keys): bloom and tonemapping washed the flame toward white,
  and the thruster's colour control and the Whole effect colour were one value
  (`effect.quick.color`), so the second overwrote the first (user report "colors are not
  mixed?", 2026-10-28). Fixed in SE1c's verify: the recolour keeps each key's peak (HSV value),
  and the presets' colour controls set their emitters' colours, the effect's colour over them.
  A luminance-matching mode (never above the key's peak) could come back as an option.
- Bins and per-particle lights take their particles' colour and size, so the brightness and size
  modifiers also scale those lights; point and axis layers take only `light`.
- A named control's slider is linear; a fire rate or cooling speed may want a logarithmic slider.
- Controls act on the definition at bake time: a control target that a later edit removes (a key
  deleted) is skipped and reported by `validate`, not re-mapped.
- The Simple panel's per-emitter section shows colour, brightness and size; the other modifiers
  per emitter are in `Advanced` (`<emitter>.quick.*`) and in `ctl quick`.

Follow-ups from SE1d:
- Hot reload polls the effects directory (each file's contents every `poll`, 250 ms by default)
  instead of Bevy's watcher: Cargo unifies Bevy's features across a workspace build, so turning
  `file_watcher` on for the editor would watch files in every Bevy app of the workspace (the
  port's client included). The `file_watcher` feature is there for apps that want Bevy's own
  watcher; it was not built here (its `notify` crates are in the lock file only).
- A file deleted from the directory stays registered (the poll loads and reloads, it never
  unloads); a file renamed outside is a new file, its old name stays until the editor restarts.
- An app's own look (`register_particle_material`) has no catalogue entry: its numbers are
  listed as the file holds them, with a generic explanation and a range around their value, and
  the `look` choice offers the built-in looks only. A look's numbers are `f32`s (eight at most);
  a look with textures or other resources needs Rust.
- The look choice of an emitter changes its material type: the running effect is built anew
  (particles lost); a look's numbers, the facing and the blend only remake the material.
- The editor's save writes the whole definition as RON: comments a person added to a file are
  lost on save (the definition's `description`, notes and `provenance` are kept).
- The streak look is new (no preset uses it); its defaults are tuned on a short test stream
  only.
- A backup of a shipped preset keeps one previous version per file (`EXPORT_DIR/backups/FILE`),
  overwritten by the next save.

## FX2 retail mapping (SE2)

How alchemy's emitters and fields (src/alchemy/alchemy_emitters.cpp, alchemy_fields.cpp, their
headers) map onto this library, node by node and parameter by parameter (spec SFX-098; tests
`crates/simple_effects/tests/it/alchemy.rs` against transcriptions of the C++). "Ramp" means
alchemy evaluates the value as a curve over the node's age each frame; `→ gap` points at the
list below.

| Retail node | Parameter (default) | Ours |
|---|---|---|
| every emitter | `Emitter_Frequency` (100) | `EmitterDef::rate` (a property; ramp over age: `Prop::Curve` over `NodeAge`); the time fraction → gap 1 |
| | `Emitter_EmitCount` keys (0) | `bursts` (`Burst { time, count }` per key) → gap 2 |
| | `Emitter_InitialParticles` (0) | a `Burst { time: 0, count }` → gap 2 |
| | `Emitter_MaxParticles` (10000) | `capacity` (fixed, per emitter) → gap 3 |
| | `Emitter_InitLifeSpan` (2) | `lifetime` (jitter 0) |
| | `Emitter_Pressure` (10) | `speed` (jitter 0) |
| | `Emitter_VelocityApproach` (0) | `inherit_velocity` → gap 4 |
| | `Emitter_LODCurve` (1) | the LOD factor `Inputs::lod` → gap 5 |
| | sub-frame spacing (`AgeOffset`, `PosOffset`) | SFX-006 (same order: oldest first, `dt·(1 − k/N)`) → gap 4 |
| `FxConeEmitter` | `ConeEmitter_MinRadius` / `MaxRadius` (0 / 1) | `Shape::Cone { radius: 0, min_distance, max_distance, sampling: Linear }` |
| | `ConeEmitter_MinSpread` / `MaxSpread` (0 / 0, degrees) | `inner_angle` / `half_angle` (radians; `sampling: Linear`); axis `+Y` → `-Z` → gap 6 |
| `FxCubeEmitter` | `CubeEmitter_Width` / `Height` / `Depth` (5 / 5 / 5) | `Shape::Box { half_extents: (W, D, H) }` (alchemy's are half extents, `(u − 0.5)·2·W`, along its x, y, z; turned `+Y → −Z`, `Height` lies along our z, `Depth` along our y) |
| | `CubeEmitter_MinSpread` / `MaxSpread` (0 / 15, degrees) | `aim: Aim::Cone { min_angle, max_angle, sampling: Linear }` → gap 6 |
| `FxSphereEmitter` | `SphereEmitter_MinRadius` / `MaxRadius` (0 / 1) | `Shape::Sphere { inner_radius, radius, surface: false, sampling: Linear }` (a normalised cube point as direction) |
| `FxGravityField` | `GravityField_Gravity` (9.8) | `Field::Gravity((0, −g, 0))` (world; alchemy: the field node's `−Y`) → gap 7 |
| `FxAirField` | `AirField_Magnitude` (1) | `Field::Air { wind: (0, M, 0) }` (world; alchemy: the node's `+Y`) → gap 7 |
| | `AirField_Approach` (1) | `rate = 4·Approach` (blend `min(rate·dt, 1)`) |
| `FxRadialField` | `RadialField_Magnitude` (10) | `Field::Radial { strength: M }` (positive pushes out) |
| | `RadialField_Approach` (0.3) | `approach = 4·Approach` |
| | `RadialField_Radius` (50) | `radius` (below 0.001: 0.001) |
| | `RadialField_Attenuation` (keys (0, 1) (1, 0.001), ramp mode 3: ease-out) | `falloff` (a curve over `min(d / radius, 1)`; the retail default is `Curve::from_points(EaseOut, [(0, 1), (1, 0.001)])`, ours `default_falloff` is linear to 0) |
| | the node's origin | `center` (local) |
| `FxTurbulenceField` | `TurbulenceField_Magnitude` (10) | `Field::Jitter { strength: M }` → gap 8 |
| | `TurbulenceField_Approach` (1) | `rate = 4·Approach` |
| `FxCollideField` | `CollideField_Reflectivity` (0.7) | `Field::Plane { restitution: R, friction: 1 − R }` |
| | the node's `+Y`, its point `(1, 0, 1)` | `normal = −(node +Y)`, `point` on the node's plane → gap 9 |
| | `CollideField_Width` / `Height` (10 / 10) | none: read by nothing in retail (the plane is infinite) |
| `FLDustField` | `SphereEmitter_MaxRadius` (60.1; the name reused) | `Field::Kill { bounds: Sphere { radius: R }, inside: false }` → gap 10 |
| `FLBeamField` | none (no-op Begin/Apply) | none: a marker the beam appearance reads → gap 11 |
| field application | per field over the pool, before the move (`FxParticleAppearance::Pad5`) | SFX-010 (per particle, the fields in order, then the move) → gap 12 |
| orient to velocity | the particle appearance's flag 1 (`IntegrateRecord`) | `Facing::Velocity { stretch: 0 }` |

Gaps (not expressible, or not the same numbers), for FX2:

1. **Frequency's time fraction.** Alchemy emits `floor((Age − LastEmit)·Frequency)` and, once it
   emits, advances `LastEmit` by the whole elapsed time: the fraction of `elapsed·Frequency` is
   dropped (only the LOD-scaled count's fraction is carried, `EmitFraction_`), so its effective
   rate is below `Frequency` at frame rates where the product is not whole. Our rate carries
   every fraction (SFX-007). A zero frequency settles `LastEmit` at the age. **Done in FX2d:**
   `emission: Alchemy` (SFX-169).
2. **Burst keys.** `Emitter_EmitCount` keys with `LastEmit <= t <= Age` (both ends inclusive)
   add their value to the count *before* the LOD curve, with the rate's particles, so they share
   the sub-frame spacing, the max-particles cut and the carried fraction; while nothing is
   emitted `LastEmit` stays, so a key can count again on a later frame. Ours fire once at the
   current frame, `floor(count·lod)` (SFX-008). `InitialParticles` is added on the first frame
   (and after a re-association) the same way. **Done in FX2d:** an `Alchemy` emitter's bursts are
   keys in its count (SFX-169). `InitialParticles` (added once, on the first update) is close to
   a burst at 0, which counts again on each update until something is emitted.
3. **Max particles.** A ramp over the node's age, compared with the *appearance's* live count
   (all emitters feeding it), not a per-emitter capacity. **FX2a:** `max_live` (SFX-164), a
   property capping the emitter's own live count; still open: the shared appearance pool (the
   port can feed one appearance from one emitter, or sum the ramps).
4. **Inherited velocity and motion compensation.** `VelocityApproach` scales the emitter's
   motion since the last emit in its own local frame (`InverseTransform`), and the sub-frame
   position offsets are skipped when the appearance shares the emitter's parent; ours use the
   frame's world velocity over the update and always spread along the path. A new particle is
   moved ahead by its age offset along its shape's velocity alone (`SubmitParticle`'s
   `Q = W·AgeOffset`, the inherited part left out); ours along its whole velocity. **Done in
   FX2d:** an `Alchemy` emitter spreads back along the path since its last emit and inherits its
   mean velocity since then, moved ahead by its shape's velocity alone (SFX-170); the velocity is
   taken in world space (alchemy's in the emitter's local frame, the same for a rigid motion).
5. **LOD curve.** A curve over the LOD input multiplying the count. **Done in FX2a:**
   `lod_scale` (SFX-163).
6. **Emitter transforms.** Alchemy's emitters are nodes with full (animated) transforms; the
   cone's and cube's axis is the node's `+Y`. Ours have an offset only and emit around `-Z`: FX2
   needs a per-emitter rotation for a turned node (the node's own `+Y → −Z` is folded into the
   shape: the spreads around `-Z`, the cube's `Height` and `Depth` swapped). **Done in FX2c:**
   `orientation` (SFX-167), animated with FX2b's `animate` on `offset.*`/`orientation.*`. Particles live in
   the appearance's space in alchemy, in world space here (STATUS follow-up "particles in the
   emitter's local space").
7. **Field frames.** Gravity and air point along their field node's axes in the appearance's
   space (a turned node turns them); ours are world-space vectors. **Done in FX2c:**
   `field_space: Effect` (SFX-168); a field node's own static rotation or offset is folded into
   its vector or centre by the conversion, an animated one is an animation (FX2b). Radial, vortex, plane and
   bounds are local to the effect, not to a field node of their own.
8. **Random numbers.** Alchemy's generator (`AlchemyRand01`, a 16-bit shift register) returns
   `byte / 255`: 256 levels in `[0, 1]`, unseeded, shared by all nodes in call order; its
   directions are normalised with one Newton step of the fast inverse square root (about 0.2%
   off unit length, no zero guard). Ours: PCG32 per emitter (shapes) and a hash of the
   particle's seed and age (jitter): the same distributions, not the same numbers, finer
   steps.
9. **Collide trigger.** Alchemy reflects a particle within 5 units *behind* the plane
   (`h + 5 >= 0`), heading to its front (`v·N >= 0`), whose step stays behind (`h + dt·v·N <=
   0`): snapped onto the plane, its velocity mirrored ×Reflectivity, moved back by `(1 −
   T)·dt` along it before the move; a particle crossing within one step passes through, below
   speed 0.001 only the position is snapped. Ours bounces a crossing and never leaves a particle
   behind (SFX-094): the response is the same, the trigger is not.
10. **Dust's age rewrite.** Besides the kill, the dust field sets each inside particle's age
    every frame to `10·(1 − (R − z)/2R)·fade` (`z` its local depth, `fade` falling over the
    outer 20% of `R²` on the `z < 0` side), so the appearance's curves read its position; no
    field here sets an age. **Done in FX2e:** `Field::Dust { center, radius }` (SFX-171, CPU only).
11. **Beam field.** No effect on particles; `FLBeamAppearance::FillRibbon` takes its ribbon's tip
    from the field node's position: SE3's ribbons need an end anchor.
12. **Field lifetimes and order.** Fields are nodes with their own lifespan (they die); they act
    only on particles with `Age <= Duration`, field by field over the whole pool. Ours live with
    the emitter and act particle by particle (the same result but for the shared generator's
    order). **Covered (FX2e):** a field's life span is an animation (FX2b) stepping its strength
    or vector to zero when it ends.
13. **Property inputs.** Every shape and field number is a ramp over the node's age (with the
    appearance's outer time for nested ramps). **Done in FX2b:** `EmitterDef::animate`
    (SFX-165) drives any of them by a property each update.
14. **Spawn-time kill.** Before a particle is spawned the appearance runs every field on a copy
    of it (`FGenericFxObjectBase::Pad46`): one a field gives an age past its life span (the
    dust field outside its radius) is never spawned, and none is spawned with a life span below
    0.01 s. Ours spawn it (any lifetime above 0) and a kill region removes it on the next
    update, after its first move, so it is drawn for one frame. **Done in FX2e:** an `Alchemy`
    emitter does not spawn them, nor one a dust field kills or ages past its life, as alchemy's `Pad46` (SFX-172).

Follow-ups from SE2:
- Shape numbers and most field numbers are constants (gap 13); a shape change rebuilds the
  running effect (its particles lost), like a capacity change.
- The noise is one octave of curl noise in world space; its swirls do not follow a moving
  effect (on purpose: smoke stays in the world). Radii and extents are world units while the
  bounds are tested in the effect's local space (a scaled effect scales its bounds, not its
  radial or vortex radius).
- Distance emission reads the frame's translation: an emitter that only turns emits nothing by
  distance; a teleport emits a trail along the jump (as the rate's sub-frame spacing does).
- The jitter's numbers come from the particle's seed and age bits: two particles of the same
  seed and age jitter alike.
- A mesh shape's triangles are written into its file when it has no `mesh` path; the editor
  cannot load a mesh (a new mesh shape is an octahedron; the adapter fills `mesh` paths at run
  time, the editor shows the file's triangles).
- The gizmos are copy 0's; the editor's camera still has no `ctl` placement, so the SE2
  screenshots of the vortex show it from the side.
- Planes are analytic and infinite; collision with scene geometry stays SE4's physics proxies.

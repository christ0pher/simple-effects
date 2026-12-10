# Shader effects: a proposal (2026-12-09)

The user, 2026-12-09: "We don't have super many shader/shading effects. Can you research a bit and
make a proposal to build many AND/OR enhance ours so we have 2 different versions: shader effect
and normal ones." A proposal only: nothing here is built, no spec rules are written yet. The
research behind it is at the end (ideas only, rule 6). The units were first numbered SE32..SE36;
SE32 (idle effects) and SE33 (a preload pool) were taken on other branches meanwhile, so the
shader units are SH1..SH5.

## Where we are

88 presets. Every one is a swarm of particles; what a particle looks like is one of 13 looks,
each a small fragment shader over a camera-facing quad (or a ribbon, or a quad lying in a
plane). Counting the emitters of the shipped files:

| Look | Emitters | What it is |
|---|---|---|
| `soft_glow` | 169 | a round soft sprite, no parameters |
| `glow` | 135 | a round glow with a falloff, a white-hot core, a rim |
| `streak` | 59 | a velocity-stretched glow |
| `twinkle` | 39 | a glow pulsing per particle |
| `wisp` | 17 | value-noise puff with a dissolve edge (the only "eroding" look) |
| `spikes`, `distortion`, `flame`, `star`, `sprite`, `shape`, `beam`, `six_way` | 1..16 each | |

Two thirds of the emitters draw a round glow. Mesh particles (SE4c) exist, but only PBR-lit
solids (cube, sphere, tetrahedron, shard, an asset) for debris.

The consequence: a **surface** is always approximated by many particles. `shield_bubble` is
four emitters of dots, faint glows, outline quads and ripple rings held on a sphere by a radial
field; `portal` is a rim of streaks held on a circle; `emp_dome` is 90 tiles thrown onto a
hemisphere and stopped by drag; `area_telegraph` and `cloak_shimmer` are rings of glows.
They look good, but they are not what a game artist would build. An artist makes these from
**one mesh or one big quad and a shader**: a sphere with a fresnel rim, scrolling hexagons and
an intersection glow; a disc with polar-coordinate swirl; a ring with panning noise and
erosion. That is the missing half of the library.

## What the two versions mean

- **Particles** (what we have): the shape and motion come from many particles; each particle is
  simple.
- **Shader**: the shape comes from a few large primitives (a mesh with good UVs, or one big
  quad), the motion and detail from the shader (scrolling noise, polar swirl, erosion over the
  life, fresnel, gradient maps, vertex displacement). Usually still with a few particles for
  accents (sparks, embers, a flash): a shader effect is an emitter or two of *surfaces* plus the
  particles that sell it.

Both are effects in the same file format, played the same way. A game picks one per effect or
for the whole app (taste, art direction, cost: the shader versions are fewer particles and more
fill).

## The building blocks (features)

Four feature units and one optional, in this order. Each is a normal unit (`effects-unit`:
spec rules first, the core pure and tested, the shader mirroring a core function, the editor
and `ctl` for free through the parameter tree).

### SH1 The shade stack (the core of it)

A data-described surface shader: rule 3 forbids shader code in a file, so instead of a node
graph the definition holds a **fixed-shape stack** that one uber-shader interprets, the way the
looks' numbers are data today. `Appearance::shade: Option<Shade>` (left out of files when
`None`; with it set the look is ignored):

- **Coordinates** (`uv`): the quad's UV, the mesh's UV, the ribbon's `(s, d)` (SE3), or
  **polar** (angle, radius) about the centre; then per layer: tile, rotate, **pan** (units a
  second), **twist** (turn by radius: swirls, portals), and **flow** (offset by a noise layer:
  the "UV distortion" trick that makes fire and water move; two phases half a cycle apart,
  blended so the reset never shows). Each particle offsets its layers by its seed (as `wisp`
  does), so no two puffs share a pattern.
- **Layers** (up to 4), each a scalar from a **source**: value noise / FBM (we have it, `wisp`),
  cellular (Voronoi: cracks, caustics, hexagon-like cells), ridged noise (lightning, energy),
  stripes, hexagon grid, gradient (linear, radial, angular), an SE23 shape kind, a texture
  (when SE17 lands); combined in order by multiply, add, max, min, subtract or screen. "Two
  noises at different scales panned in different directions, multiplied" is the bread and
  butter of game VFX (Diablo III's multiplied scrolling alphas at power-of-two scales), and it
  is one stack.
- **Erosion**: the stack's value against a threshold driven by a property (the particle's age,
  a channel, a control), with a softness (a smoothstep of two inputs, not subtract-and-multiply,
  which gives harsh outlines) and an **edge band** that glows in its own colour: dissolves,
  burning-away fire puffs, a slash that eats itself from tail to tip, spawn-in and spawn-out.
  The core equalises its noises' histograms so the threshold is linear in coverage (0.3 erodes
  about 30%), which makes erosion curves predictable to author.
- **Mask**: radial (quad), fresnel (mesh: the rim of a shield, a hologram's edge), the strip's
  edge (ribbon), the **depth intersection** (bright where the surface cuts the scene: a shield
  touching the ground, a wave hitting a wall; the depth we already read for soft particles).
- **Gradient map** (`ramp`): the final scalar through a colour curve (our `Prop` of colours),
  so one greyscale pattern becomes fire (white, yellow, orange, red, smoke) or ice; the ramp
  can also move with the age (Fallout 4's trick of picking the ramp's row by the lifetime: a
  curve of curves here, `Curve2`). Optional **steps** (posterize into N bands) for the
  stylised, cel-shaded look. Bright stacks default to the premultiplied blend we already have
  (additive glow that still occludes a little, so bright effects do not wash out to white).
- **Hit points**: up to 4 points (SE22's per-instance target points) where rings ripple out
  over the surface: shield hits, water drops, a force field's impacts.

The core gets `simple_effects::shade` with `evaluate(&Shade, ShadeInput) -> Rgba` (pure: UV,
age, seed, channels, fresnel term, depth gap in; colour out), and `shade.wesl` mirrors it
function for function, with GPU tests pinning the two (as the looks are pinned today). The
stack is a fixed size so it packs into a small uniform per emitter (the looks' two `vec4`s are
not enough; about 16 `vec4`s). Every number is a parameter with its `doc` entry, so the editor
shows the stack with no new UI code and `ctl set E.shade.layers[1].pan …` works.

**This also enhances the particle versions**: the stack works on any quad, so a fire puff,
a smoke puff or a spark can be a stack (two panned noises, eroded over the life, through a
fire ramp) instead of a round glow. That is the "enhance ours" path: the existing presets keep
their particles, and their puffs get artist-style shading where it helps (EP24 below).

### SH2 Surface primitives

Meshes made for shaders, with UVs laid out for panning and polar coordinates: **disc**,
**ring** (annulus), **open cylinder** (tornado, pillar of light, warp tunnel), **cone**
(tractor beam, spotlight, a funnel), **dome** (half sphere), **sphere** (UV and normals for
fresnel), **torus**, an **arc** (part of a ring with a width and a sweep: sword slashes, claw
swipes) and a **curtain** (a bent strip: aurora, a wall). Bevy's own mesh primitives
(`Annulus`, `Cylinder`, `Cone`, `ConicalFrustum`, `Sphere`, `Torus`) where they fit (rule 1);
the arc and the curtain built in the core as data (like SE2's shapes). Each is a
`ParticleMesh::shape` and draws with the shade stack: **unlit**, alpha, additive or premultiplied,
both sides or one, no depth write; a particle still carries its colour, size, rotation, age and
channels, so a slash's arc is one particle whose life drives its erosion.

### SH3 Vertex displacement

The stack's noise (or a layer of it) moves a mesh's vertices along their normals, scrolling over
the age: a boiling fireball from a sphere, a wobbling energy orb, a tornado's waist. It samples
a 3D noise at the vertex's position, not the UV, so a sphere shows no seam; the meshes need
enough vertices (a subdivision parameter on SH2's shapes). The core
gives the displaced vertex (`shade::displace`, pure) and the reach the culling bounds need
(SE10's `quad_reach` grows by the amplitude).

### SH4 Two styles of an effect

`EffectDef::style: Style { Particles, Shader }` (default `Particles`, left out of files) and
`EffectDef::family: String` (empty: its own name). Two files of one family are the two versions:
`shield_bubble.effect.ron` and `shield_bubble.shader.effect.ron` (family `shield_bubble`,
style `Shader`). Not called "variant": SE30 already uses that word for an instance's spread.

- **The contract**: versions of a family have the same controls (names, kinds, ranges), the same
  looping, duration within a tolerance, and the same intensity meaning; a test holds every
  family to it, so a game swaps them with no code change.
- **The adapter**: `ParticleEffect::named("shield_bubble")` plays the app's preferred style
  (`EffectStyle` resource, default `Particles`), falling back to the other when a family has
  only one; `.style(Style::Shader)` asks for one.
- **The editor and `ctl`**: a style toggle beside the effect picker (`ctl style shader`), and the
  two side by side with `view copies=2` showing one of each.
- **The site**: each preset page shows both versions and their measured cost.

### SH5 A raymarched volume (optional, later)

A box or sphere proxy whose fragment marches a bounded number of steps through FBM density:
a fireball, a cloud, a nebula with real depth. The most expensive thing here, and the only one
that needs a quality knob (steps by LOD). Worth doing after the rest shows what is missing.

## Effect packs

### EP22 Shader versions of what we have (first wave, 12)

Presets that are surfaces in disguise get a shader twin. The particle version stays.

| Preset | Shader version |
|---|---|
| `shield_bubble` | a sphere: fresnel rim, panned hexagon cells, intersection glow, hit ripples from target points; a few twinkles kept |
| `portal` | a disc in polar coordinates: twisted, panned noise eroded toward the centre, a ring mesh for the rim, distortion behind |
| `emp_dome` | a dome growing over 0.3 s, ridged noise crackle, eroded out from the top; the arcs stay beams |
| `area_telegraph` | a disc: radial fill with a gradient map, a dashed ring from the stack, a stepped pulse |
| `warp_tunnel` | an open cylinder around the camera's path: stripes panned along it, fresnel fade at the ends |
| `vortex` / `void_singularity` | a disc with a polar swirl and a dark centre, the distortion look as the lens |
| `sandstorm_dust_devil` | a cylinder with a waist (displaced), two panned noises, eroded at top and bottom; dust particles stay |
| `tractor_beam` | a cone with stripes panned down it, fresnel edge, intersection glow on the target |
| `heal_levelup` | a cylinder pillar with rising stripes and erosion, a ring at the feet; the motes stay |
| `explosion` | a displaced sphere (SH3) eroded over its life through a fire ramp, a shockwave ring; smoke and debris stay particles |
| `aurora` | curtains with panned noise and a gradient from green to violet |
| `cloak_shimmer` | the body mesh (an asset) with a fresnel hologram: scanlines, flicker, the distortion kept |

### EP23 New shader-first effects (12)

Effects that a particle swarm does badly, each with a particle twin where one makes sense.

| Effect | Built from | Particle twin |
|---|---|---|
| `sword_slash` | an arc mesh, a panned gradient eroded tail to tip, a spark burst | streaks along an arc path |
| `claw_swipe` | three thin arcs, staggered | yes |
| `magic_circle` | a disc: rings, SE23 marks in polar repeat, turning; a column of motes | rings of twinkles |
| `force_field_wall` | a curtain/quad: hexagon cells, hit ripples, intersection glow | no |
| `energy_orb` | a displaced sphere with fresnel and ridged noise, a few sparks | yes (`magic_projectile`'s core) |
| `tornado` | stacked cylinders, displaced, two panned noises | dust devil scaled up |
| `fire_pillar` | a cylinder with flow-distorted noise through a fire ramp, eroded upward | flame puffs |
| `hologram` | a mesh with scanlines, fresnel, flicker, a projector cone | no |
| `dissolve_out` | erosion with a glowing edge on a given mesh (death, teleport, spawn-in reversed) | `death_poof` |
| `black_hole` | a disc: polar accretion swirl, dark core, distortion lens | `void_singularity` |
| `water_ripple` | a disc: ripples from hit points, cellular caustics below | `splash` rings |
| `ground_crack` | a disc: cellular cracks eroded outward with a hot edge, then cooling | debris only |

### EP24 Shaded particles (the enhance path)

No new presets: existing particle presets whose puffs are round glows get stack-shaded puffs where
it lifts them (fire, smoke, magic impacts, explosions, campfire, torch), each as a reviewed
change shown before and after (rule: visual changes come with screenshots). Presets are not
rewritten unasked (CLAUDE.md), so this pack is a list the user picks from.

## Order, size, risks

**Order**: SH1 → SH2 → SH4 → EP22 → SH3 → EP23 → EP24; SH5 when wanted. SH1 is the big
one (core, uber-shader, parameter tree, GPU pins); SH2 and SH4 are medium; SH3 small. EP22
can start with the shield, portal and telegraph as soon as SH1 and SH2 land.

**Risks**:

- **Fill rate.** The common case favours the shader version: one shell or disc is one to three
  layers of overdraw where a swarm of overlapping soft glows is N, at the cost of more
  arithmetic per pixel. It loses for raymarched volumes (steps × covered pixels), dense
  displaced meshes, and screen distortion (a copy of the scene). Close to the camera one sphere
  can still cover the screen. The gallery's measured numbers per style make this visible; the
  low-resolution pass (SE11) and the near fade (SE8) apply to surfaces too.
- **Fresnel is not the default.** Practitioners call fresnel rims rare in effects work (more
  a character-shading tool): it is a mask among the others, used where it helps (shields,
  holograms) and not by default.
- **One uber-shader.** A switch over sources and blend modes per layer is branchy; the layers are
  uniform across a draw, so the branches are coherent. If it is slow, the stack can be
  specialised per emitter by shader defs (Bevy's `specialize`), keeping the data the same.
- **Determinism** is not at stake (shading is display only, particles are unchanged); the CPU
  mirror is there so a test can say what the GPU draws (rule 4).
- **Rule 6.** The techniques are common knowledge of the craft and described in talks and
  articles; no shader code, textures or numbers are taken from them.

## Decisions for the user

1. The interpretation: two **styles per effect** (a family of files with one contract), rather
   than two separate catalogues.
2. Which feature units to build, and in which order (proposed: SH1, SH2, SH4, then EP22).
3. Which presets get a shader twin first (proposed: the 12 of EP22), and whether EP23's new
   effects should all have particle twins.
4. Whether EP24 (shading the existing particle puffs) is wanted, and for which presets.

## Research (ideas only)

Gathered 2026-12-09. About a dozen of these were read in full; the rest are known from search
summaries, so check a page before citing its details in a rule's `**Source:**` line. Nothing is
copied: Shadertoy's default licence is CC BY-NC-SA 3.0 (non-commercial), godotshaders.com mixes
CC0, MIT and GPL-3, and Unity's samples are under the Unity Companion License. Talks, threads
and articles describe techniques, which we build anew and credit.

**The toolkit**

- The craft's own list (panning, UV distortion, gradient maps, erosion, vertex offset,
  premultiplied blending): realtimevfx.com, "Most common / Bread & Butter shaders and
  materials techniques". <https://realtimevfx.com/t/most-common-bread-butter-shaders-and-materials-techniques/19127>
- Erosion workflows (smoothstep thresholds, edge glow, equalised noise): realtimevfx.com.
  <https://realtimevfx.com/t/what-is-your-alpha-opacity-mask-clip-erode-animation-workflow-like/7705>
- Julian Love, "Technical Artist Bootcamp: The VFX of Diablo" (GDC 2013): multiplied scrolling
  noises, polar UVs for the arcane orb, painted smoke gradients. <https://gdcvault.com/play/1017660>;
  a rebuild by JangaFX: <https://jangafx.com/insights/diablo-3-vfx-experiments>
- Flow maps with two blended phases: Catlike Coding, *Texture Distortion*.
  <https://catlikecoding.com/unity/tutorials/flow/texture-distortion/>
- A layered library of shader functions: Veer Sharma, "Shader Sauce" (GDC 2021 VFX Summit).
  <https://gdcvault.com/play/1027131/Visual-Effects-Summit-Shader-Sauce>
- One master shader driven by per-particle custom data: Harry Alisavakis.
  <https://realtimevfx.com/t/unity-shader-tutorial-for-my-vfx-master-shader/9309>,
  <https://unity.com/blog/games/unitytips-dev-takeover-vfx-and-shaders-with-harry-alisavakis>
- Gradient maps, the ramp's row by lifetime: Simon Trümpler, *Fallout 4: the mushroom case*.
  <https://simonschreibt.de/gat/fallout-4-the-mushroom-case>; realtimevfx.com
  <https://realtimevfx.com/t/particle-gradient-mapping/1952>
- Stepped, stylised fire (posterize). <https://sam-hedges.github.io/1-stylized-fire>

**Archetypes**

- Shields (fresnel, hexagons, intersection, hit ripples): <https://gamedev.net/shaderlab/35-energy-shield/>,
  <https://developer.unigine.com/docs/latest/content/materials/graph/samples/energy_shield/>
- Slashes (a sweep mesh, a clamped texture scrolled once, erosion; buildup, climax,
  aftermath): <https://realtimevfx.com/t/sword-slash-help/9407>, <https://80.lv/articles/trail-impact-vfx-production>
- Whirlpools and portals (polar UVs, twist by log radius): <https://80.lv/articles/guide-whirlpool-shader-from-hearthstone>
- Tornadoes (nested cylinders, displaced, panned noise, faster core): <https://80.lv/articles/creating-a-tornado-in-unity/>
- Stylised explosions (a displaced sphere, erosion, a ramp over life): <https://quirkbit.itch.io/adrift-arena/devlog/122433/creating-stylised-explosions>;
  NVIDIA, *Bigger bang with fewer sprites* (cost of displacement):
  <https://developer.download.nvidia.com/SDK/9.5/Samples/DEMOS/OpenGL/src/cg_explosion/docs/Bigger%20bang%20with%20fewer%20sprites.pdf>
- Shockwaves (an expanding ring mask and distortion): <https://mirzabeig.notion.site/Distortion-Shockwave-VFX-395163b830404359b5653c5eb1a49a83>
- Dissolves with a burning edge: <https://gamedeveloper.com/programming/the-great-disappearing-act-creating-dissolve-vfx-with-unity-surface-shaders>
- Volumes (FBM with moving octaves, raymarching; SH5): Inigo Quilez, <https://iquilezles.org/articles/dynclouds>;
  <https://thebookofshaders.com/13/>; Schneider, *The Real-time Volumetric Cloudscapes of
  Horizon Zero Dawn* (SIGGRAPH 2015) <https://www.advances.realtimerendering.com/s2015/The%20Real-time%20Volumetric%20Cloudscapes%20of%20Horizon%20-%20Zero%20Dawn%20-%20ARTR.pdf>
- Aurora: Lawlor, real-time aurora. <https://otik.zcu.cz/bitstream/11025/1242/1/Lawlor.pdf>

**How engines expose it as data** (compare `Appearance::shade` and our channels)

- Unity's custom vertex streams (curves over the life into UV.zw to drive erosion):
  <https://docs.unity3d.com/Manual/PartSysVertexStreams.html>; VFX Graph with Shader Graph
  outputs: <https://docs.unity3d.com/Packages/com.unity.visualeffectgraph@17.0/manual/sg-working-with.html>
- Niagara's dynamic material parameters (named per-particle slots, one called "Erode" in the
  quick start): <https://docs.unrealengine.com/4.26/en-US/RenderingAndGraphics/Niagara/QuickStart>
- Godot's `INSTANCE_CUSTOM`: <https://docs.godotengine.org/en/4.3/tutorials/shaders/shader_reference/particle_shader.html>

**Cost**

- Fewer, larger sprites usually win over many overlapping ones; trim the geometry to the
  visible shape: <https://www.pocketgamer.biz/vfx-optimisation-in-midcore-games-commonly-overlooked-techniques-and-advanced-methods/>,
  <https://docs.imgtec.com/performance-guides/graphics-recommendations/html/topics/optimal-particle-rendering-on-powervr.html>
- Off-screen low-resolution particles (our SE11): GPU Gems 3 ch. 23,
  <https://developer.nvidia.com/gpugems/gpugems3/part-iv-image-effects/chapter-23-high-speed-screen-particles>

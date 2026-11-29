# Particle research: NVIDIA, Unreal, Unity (2026-11-20)

A reading list of papers, talks and docs, each mapped to the unit it informs. Read for ideas
only: no code or numbers are copied into this repository (rule 6).

## Rendering cost (SE5, SE7's follow-ups)

- **Soft particles**: Tristan Lorach, NVIDIA whitepaper (2007). The depth fade we already have
  (SE2h, `Appearance::soft`).
  <https://developer.download.nvidia.com/whitepapers/2007/SDK10/SoftParticles_hi.pdf>
- **High-Speed, Off-Screen Particles**: Iain Cantlay, GPU Gems 3 ch. 23 (NVIDIA). Particles
  drawn into a half/quarter-resolution target against downsampled depth, then composited; mixed
  resolution for edges. This is SE7's "half-resolution smoke pass" follow-up.
  <https://developer.nvidia.com/gpugems/gpugems3/part-iv-image-effects/chapter-23-high-speed-screen-particles>
- **Opacity Mapping**: NVIDIA SDK 11 whitepaper (2011). Low-resolution particle pass with
  depth-aware upsampling, plus self-shadowing for smoke.
  <https://developer.download.nvidia.com/assets/gamedev/files/sdk/11/OpacityMappingSDKWhitePaper.pdf>
  (also the GameWorks *Particle Upsampling* sample:
  <https://docs.nvidia.com/gameworks/content/gameworkslibrary/graphicssamples/opengl_samples/particleupsamplingsample.htm>)
- **Volumetric Particle Shadows**: Simon Green, NVIDIA CUDA sample (half-angle slicing).
  <https://turing.une.edu.au/~cosc330/lectures/cuda-samples/Samples/5_Domain_Specific/smokeParticles/doc/smokeParticles.pdf>

## Sorting and GPU simulation (SE5, SE7)

- **Improved GPU Sorting**: GPU Gems 2 ch. 46 (NVIDIA). Bitonic/odd-even merge sort on the GPU.
  <https://developer.nvidia.com/gpugems/gpugems2/part-vi-simulation-and-numerical-algorithms/chapter-46-improved-gpu-sorting>
- **Holy Smoke! Faster Particle Rendering Using DirectCompute**: Gareth Thomas (AMD, 2014).
  Alive list, bitonic sort per frame, tiled rendering of the particles in compute.
  <https://www.slideshare.net/slideshow/holy-smoke-faster-particle-rendering-using-direct-compute-by-gareth-thomas/35656271>
- **Building a Million Particle System**: Lutz Latta (GDC 2004). The original state-preserving
  GPU particle system (simulation and drawing on the GPU, sort by odd-even merge).
  <https://www.cin.ufpe.br/~sbm/CG/Artigo5.pdf>
- **Niagara lightweight (stateless) emitters**: Epic (UE 5.4+). A fixed module set computed
  from age alone, no per-frame tick: the same idea as our curves over age, and a candidate for
  GPU emitters that need no state.
  <https://dev.epicgames.com/documentation/unreal-engine/niagara-lightweight-emitters-overview>
- **Niagara GPU sprites**: Epic docs. GPU emitters need fixed bounds (our culling question).
  <https://dev.epicgames.com/documentation/en-us/unreal-engine/how-to-create-a-gpu-sprite-effect-in-niagara-for-unreal-engine>

## Ribbons and trails (SE3)

- **Unity VFX Graph strips**: Output ShaderGraph Strip (tiling modes for the strip's UVs).
  <https://docs.unity3d.com/Packages/com.unity.visualeffectgraph@17.1/manual/Context-OutputShaderGraphStrip.html>
  Known pitfall: strips reusing indices stretch across the screen.
  <https://discussions.unity.com/t/particle-strip-trails-glitch-stretching-on-reused-indices-how-do-you-setup-unique-strip-index-for-trails-spawned-from-trigger-to-gpu-event/1631222>
- **Niagara ribbon GPU buffer** (API): <https://dev.epicgames.com/documentation/unreal-engine/API/Plugins/Niagara/FNiagaraRibbonGpuBuffer>

## Lighting (smoke)

- **Six-way lighting**: Unity blog (Mathieu Muller, 2023) and manual. Lighting baked from six
  directions, blended by the scene's lights; we have the `six_way` look (`docs/six-way.md`).
  <https://unity.com/blog/engine-platform/realistic-smoke-with-6-way-lighting-in-vfx-graph>,
  <https://docs.unity3d.com/Packages/com.unity.visualeffectgraph@17.6/manual/six-way-lighting.html>

## Architecture and authoring

- **Niagara design philosophy**: Epic. Namespaces (System, Emitter, Particle, Engine, User) with
  read/write scopes per stage; compare our parameter tree and `EffectInputs`.
  <https://dev.epicgames.com/documentation/en-us/unreal-engine/key-concepts-in-niagara-effects-for-unreal-engine>
- **Programmable VFX with Niagara**: GDC 2018.
  <https://www.unrealengine.com/events/gdc2018/programmable-vfx-with-unreal-engine-s-niagara>
- **Creating explosive real-time visuals with the Visual Effect Graph**: Unite Copenhagen 2019
  (CPU vs GPU particles). <https://www.slideshare.net/unity3d/creating-explosive-realtime-visuals-with-the-visual-effect-graph-unite-copenhagen-2019>

## Physics (SE4's physics proxies)

- **Unified Particle Physics for Real-Time Applications**: Macklin, Müller, Chentanez, Kim
  (NVIDIA, SIGGRAPH 2014), the basis of FleX (position-based dynamics). Far beyond a VFX
  library's needs; read for collision against a scene on the GPU.
  <https://history.siggraph.org/?p=103633>
- **Real-Time Particle-Based Liquid Simulation on the GPU**: Simon Green (NVIDIA). SPH with
  screen-space surface rendering. <https://history.siggraph.org/?p=73439>

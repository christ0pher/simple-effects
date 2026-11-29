# Rendering, transforms, scenes, animation (Bevy 0.20.1, client side only)

Only client crates (`fl-client`, later `fl-ui`, `fl-fx`, `fl-anim`) enable render/window/audio
features (hard rule 10). Port *what* retail draws (RendComp/Shading/flmaterials data and
math), draw it with Bevy (hard rule 1). Crates: `bevy_mesh`, `bevy_image`, `bevy_pbr`,
`bevy_material`, `bevy_camera`, `bevy_light`, `bevy_render`, `bevy_core_pipeline`,
`bevy_gizmos`, `bevy_animation`, `bevy_gltf`, `bevy_scene` (BSN), `bevy_world_serialization`;
0.20 split `bevy_shape` (primitives, bounding volumes) and `bevy_curve` (curves, splines) out
of `bevy_math` (both in the prelude; with default features off enable `bevy/bevy_curve`).

## Need → API

| Need | Bevy 0.20 API | Usage | Read |
|---|---|---|---|
| Position/orientation | `Transform` (`from_translation`, `with_rotation`, `looking_at`, `rotate_local`, `from_matrix`, `mul_transform`), `GlobalTransform` (computed), `TransformPlugin`, `TransformSystems::Propagate` (PostUpdate), `TransformHelper` (up-to-date global transform mid-frame) | `follow_poses` runs `.before(TransformSystems::Propagate)` | `examples/transforms/transform.rs`, `3d_rotation.rs` |
| Hierarchical parts | `ChildOf`/`Children` + `Transform` per part (propagation is Bevy's) | model parts under a visual (`hook_up`) | `examples/3d/parenting.rs` |
| Custom geometry | `Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())`, `insert_attribute(Mesh::ATTRIBUTE_POSITION / ATTRIBUTE_NORMAL / ATTRIBUTE_UV_0 / ATTRIBUTE_UV_1 / ATTRIBUTE_COLOR, ..)`, `insert_indices(Indices::U32(..))`; `Mesh3d(handle)`; custom vertex attributes `MeshVertexAttribute` | `facegroup_mesh` (VMesh facegroup → `Mesh`) | `examples/3d/generate_custom_mesh.rs`, `examples/shader_advanced/custom_vertex_attribute.rs` |
| Primitive shapes | `Sphere::new(r)`, `Cuboid`, … (`bevy_shape` since 0.20, was `bevy_math::primitives`) into `Assets<Mesh>::add` | `PlaceholderAssets` | `examples/3d/3d_shapes.rs` |
| Materials | `StandardMaterial` (`base_color`, `base_color_texture`, `emissive`, `unlit`, `alpha_mode: AlphaMode::{Opaque, Mask, Blend, Add, Premultiplied}`, `double_sided`, `cull_mode`), `MeshMaterial3d(handle)`; retail shader models → custom `Material` (`impl Material`, `#[derive(AsBindGroup)]`, `MaterialPlugin::<M>`) or `ExtendedMaterial<StandardMaterial, E: MaterialExtension>`; `AlphaMode` lives in `bevy_material`; 0.20: `Material::enable_oit` opts a material out of order-independent transparency; custom shaders are WESL (`.wesl`, `import a::b;`, `@if(FLAG)`), naga_oil `#import`/`#ifdef` are gone (plain WGSL still loads) | M3d: `flmaterials` types (DcDt, DcDtEt, Nebula…) as materials | `examples/3d/pbr.rs`, `blend_modes.rs`, `examples/shader/shader_material.rs`, `extended_material.rs` |
| Textures | `Image`, `Image::new`/`new_uninit`/`from_buffer(.., ImageType, ..)`, `ImageSampler`, `ImagePlugin`; formats behind features `dds`, `tga`, `bmp` (retail TXM holds DDS/TGA) | an `AssetLoader` for `.txm` that yields `Image` sub-assets | `examples/3d/texture.rs`, `examples/asset/repeated_texture.rs` |
| Vertex colours / lines | `ATTRIBUTE_COLOR`; `PrimitiveTopology::LineList/LineStrip` | VMesh line lists | `examples/3d/vertex_colors.rs`, `lines.rs` |
| Visibility | `Visibility::{Inherited, Visible, Hidden}`, `InheritedVisibility`, `ViewVisibility`, `NoFrustumCulling`, `VisibilityRange` (LOD distances), `RenderLayers` | retail LODs → `VisibilityRange` if the switch distances match retail | `examples/3d/visibility_range.rs` |
| Camera | `Camera3d`, `Camera { order, is_active, clear_color, .. }`, `Projection::Perspective(PerspectiveProjection { fov, near, far, .. })`, `OrthographicProjection`, `Hdr` (in `bevy_camera`), `Msaa`, `Camera::viewport_to_world`; `Tonemapping` (`bevy::render::view` since 0.20; `Tonemapping::None` is now a full passthrough, use `Tonemapping::Linear` for "no curve"), `ScreenSpaceTransmission` (0.20: opt-in, no longer required by `Camera3d`) | `setup_scene` | `examples/3d/3d_scene.rs`, `examples/camera/*`, `3d_viewport_to_world.rs`, `examples/3d/tonemapping.rs` |
| Render into an image (offscreen) | `Image::new_target_texture(w, h, fmt, ..)` or `new_uninit` + `TextureUsages::RENDER_ATTACHMENT`; `RenderTarget::Image(handle.into())` component on the camera (`bevy::camera::RenderTarget`); `RenderPlugin { synchronous_pipeline_compilation: true, .. }`; `WinitPlugin` disabled, `WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit }` | `ClientMode::Offscreen`, `pump` | `examples/3d/render_to_texture.rs`, `examples/app/headless_renderer.rs`, `externally_driven_headless_renderer.rs` |
| Screenshots | spawn `Screenshot::primary_window()` / `Screenshot::image(handle)`, observe `On<ScreenshotCaptured>`, `save_to_disk(path)` | `fl_client::screenshot` | `examples/window/screenshot.rs` |
| GPU readback | `Readback` / `ReadbackComplete` | | `examples/shader/gpu_readback.rs` |
| Lights | `DirectionalLight`, `PointLight`, `SpotLight`, `AmbientLight` (component on a camera) / `GlobalAmbientLight` (resource); `Skybox` (now `bevy_light`); `DistanceFog`; `Bloom` | retail system lights / ambient from content | `examples/3d/lighting.rs`, `fog.rs`, `skybox.rs`, `bloom_3d.rs` |
| Debug drawing | `Gizmos` param (`line`, `sphere`, `arrow`, `axes`, `ray`, …), `GizmoConfigGroup`/`GizmoConfigStore`, retained `Gizmo`/`GizmoAsset`, text gizmos (new), `AabbGizmoConfigGroup`; Avian `PhysicsDebugPlugin` | colliders, zones, hardpoints in debug views | `examples/gizmos/3d_gizmos.rs`, `3d_text_gizmos.rs` |
| Wireframes | `WireframePlugin`, `Wireframe` | | `examples/3d/wireframe.rs` |
| Animation | `AnimationClip` + `AnimationPlayer` + `AnimationGraph` (`AnimationNodeIndex`), `AnimationTargetId` (0.19 changed its hash: never persist old ids), `AnimatableCurve`, `AnimationCurve`, `VariableCurve`, `EasingCurve`; animation events; morph weights `MorphWeights` / `MeshMorphWeights::{Value, Reference}`; curves from `bevy_curve` (0.20) | retail `.anm` / Cons joint channels → clips, if Bevy's sampling reproduces retail's interpolation; else port retail sampling in a system writing `Transform` | `examples/animation/animated_transform.rs`, `animation_graph.rs`, `morph_targets.rs`, `eased_motion.rs` |
| glTF (tools/tests only; retail models are UTF) | `WorldAssetRoot(asset_server.load("x.gltf#Scene0"))` (was `SceneRoot`), `GltfAssetLabel` | | `examples/gltf/load_gltf.rs` |
| Spawn entity trees from code (new BSN) | `bsn! { Comp { field: v } Other [ children ] }`, `bsn_list!`, `commands.spawn_scene(..)`, `queue_spawn_scene`, `Scene`, `SceneList`, `#[derive(FromTemplate)]`; 0.20: scene references need `@` (`@scene_fn()`, `@{expr}`), components are written bare, `On<Ready>` fires once an entity's whole spawned scene is in place | optional sugar; plain bundles + `children!` are fine | `examples/scene/bsn.rs`, migration `bsn_syntax_improvements.md`, release note `ready_event.md` |
| Serialize a world snapshot | `DynamicWorldBuilder::from_world(world, &registry)` (was `DynamicSceneBuilder`), `DynamicWorld`, `WorldAsset`, `WorldInstanceSpawner` | not for saves (saves are SQLite, ADR 0010); maybe for debug dumps | `examples/scene/world_serialization.rs` |
| Post-processing, custom passes | render graph is gone: passes are systems in `Core3d` schedule (`Core3dSystems::{Prepass, MainPass, EarlyPostProcess, PostProcess}`); `FullscreenMaterial` | nebula/fog effects later | `examples/shader_advanced/custom_post_processing.rs`, `fullscreen_material.rs` |
| Instancing | automatic for same mesh+material; `MeshTag::new(x)` for per-instance data (0.20, was `MeshTag(x)`; value in `tag.value`) | asteroid fields | `examples/shader/automatic_instancing.rs` |

## Rules

- Client visuals are separate entities linked to replicated objects (`VisualOf`), placed from
  `Pose` in `PostUpdate` before `TransformSystems::Propagate`. Never add render components to
  the replicated entity, never write `Pose`/`NetObject`.
- No own transform propagation, frustum culling or draw ordering: use `Transform` hierarchy,
  `Visibility`, `RenderLayers`, `Camera::order`. Port retail's numbers (LOD ranges, FOV,
  near/far, light ranges) into those components.
- Build meshes once per retail slice and share `Handle<Mesh>`; materials likewise.

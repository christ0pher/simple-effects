# Names agents get wrong (Bevy 0.15 → 0.20, Avian → 0.8)

Source: `$(src.sh path)/_release-content/migration-guides/*.md` (0.20 only) for the 0.20
section; the 0.17-0.19 tables were taken from the 0.19.1 guides and re-checked against the
pinned 0.20.1 / Avian 0.8.0 sources: every "now" name below exists there; every "old" name is
gone or a deprecated alias. When in doubt: `src.sh has OldName NewName`.

## Bevy 0.20 (0.19.1 → 0.20.0)

| Old (0.19) | 0.20.0 |
|---|---|
| lifecycle observers `On<Add, T>`, `On<Insert, T>`, `On<Discard, T>`, `On<Remove, T>`, `On<Despawn, T>` | `On<Add<T>>`, `On<Insert<T>>`, `On<Discard<T>>`, `On<Remove<T>>`, `On<Despawn<T>>`; dynamic components `On<Add<()>>` + `Observer::with_component(id)`; custom `On<E, B>` patterns implement `EventPattern` |
| `Query::iter_many(..)` yields items | yields `Result<Item, QueryEntityError>` (also `iter_many_mut`, `iter_many_unique(_mut)`, `par_iter_many*`); `.matched()` for the old skip-missing behaviour |
| `NextState::set_if_neq`, `PendingIfNeq`, `commands.set_state_if_neq` | `set_if_different`, `PendingIfDifferent`, `set_state_if_different` (`Mut::set_if_neq` is unchanged) |
| `ExclusiveFunctionSystem`, `ExclusiveSystemParam`, `&mut World` must be the first parameter | ordinary `FunctionSystem`/`SystemParam`; `&mut World` may appear anywhere; `System::is_exclusive()` → `SystemAccess::is_exclusive()` |
| `FilteredResources(Mut)` + `FilteredResources*ParamBuilder` | `QueryParamBuilder` + `Query<FilteredEntityRef>` (`.with::<IsResource>()`) |
| `ComponentInfo::id()`; `iter_registered()` / `inspect_entity` / `iter_resources` yield infos | removed; they yield `(ComponentId, &ComponentInfo)` (and the pointer) |
| `DeferredWorld::query(&mut state)` | `state.query_mut(world)` |
| `define_label!(Label, INTERNER)` | `define_label!(Label,)` |
| `Access::try_reads_and_writes` | `Access::try_reads` |
| `TypeIdMap` | `TypeIdHashMap` (unordered) or `TypeIdIndexMap` (insertion order) |
| `EntityHashMap<V>` etc. | extra key generic `K` (default `Entity`); `MainEntityHashMap` is an `EntityEquivalentHashMap` |
| `FromType<T>::from_type()` (reflect) | `CreateTypeData<T>::create_type_data(())` |
| `PartialReflect::to_dynamic()` → value | → `Result<_, ReflectCloneError>` (also `to_dynamic_struct`, …) |
| `ReflectFromPtr::as_reflect(ptr)` | `ptr_as_reflect(ptr)` (the new `as_reflect` takes `&dyn Any`) |
| `Name::from(&str)` for any `&str` | only `&'static str`; else `Name::new(s.to_owned())` |
| errors: `anyhow`-style `.context()` only from anyhow | `bevy::prelude` exports `ContextExt` (`context`, `with_context` on `Result`/`Option`): in a file that uses `anyhow::Context`, import Bevy names explicitly instead of `bevy::prelude::*` |
| panics in systems abort | panics reach the `FallbackErrorHandler` (default: re-panic) |
| `bevy_math::primitives::*`, `Bounded3d`, `BoundingVolume`, … | `bevy_shape` (in the prelude); curves `bevy_math::curve` → `bevy_curve` (feature `bevy_curve` without default features) |
| `AssetId::invalid()`, `AssetId::INVALID_UUID` | deprecated: `Option<AssetId<T>>` |
| `AssetLoadError::RequestedHandleTypeMismatch(..)` | boxed |
| `UntypedHandle::meta_transform` | removed |
| `MeshTag(x)`, `tag.0` | `MeshTag::new(x)`, `tag.value` |
| `MeshAabb::compute_aabb` | `get_aabb` |
| `Tonemapping::None` meaning "no curve" | `Tonemapping::Linear`; `None` is a full passthrough (no grading/dither/clamp); `Tonemapping`/`DebandDither` live in `bevy_render::view` |
| `ScreenSpaceTransmission` on every `Camera3d` | opt-in component |
| naga_oil shaders (`#import`, `#ifdef`, `#{MATERIAL_BINDING}`) | WESL (`.wesl`, `import bevy_pbr::render::forward_io::VertexOutput;`, `@if(FLAG)`, `constants::MATERIAL_BINDING`) |
| `UnpreparedBindGroup`, `AsBindGroup::unprepared_bind_group` | `BindGroupBuilder`, `build_bind_group` |
| `ViewDepthTexture`, `DepthAttachment` | `ViewDepthStencilTexture`, `DepthStencilViewAttachment` |
| `ExtractedWindows` resource | `Query<&ExtractedWindow>` (render world); `ExtractComponent` needs `#[extract_app(RenderApp)]` |
| `Pointer<Click>`, `Pointer<Press>`, … (`press.pointer_location.position`) | flat `PointerClick`, `PointerPress`, … (`press.pointer.position`); generic code `E: PointerEvent` |
| `bevy::ui::widget::Button`, `Interaction` | `bevy::ui_widgets::Button`; `Hovered` + `Pressed` components |
| `EditableText` as a widget | `EditableText` (state, `bevy_text`) + `TextInput` (widget, `bevy_ui_widgets`); `TextScroll` → `EditableText::viewport` |
| `TextFont::default()` = `FontSize::Px(20.)`; `FontSource::SansSerif` | `FontSize::Rem(1.)`; `FontSource::sans_serif()` / `GenericFontFamily`; `Font::from_bytes` without a family name |
| `BorderRadius { top_left: px(..), .. }` | fields are `CornerRadius` (`px(..).into()`); `Val::resolve` takes `EmSize`, `RemSize` too |
| `CalculatedClip { clip }` | enum `Rects`/`FullyClipped` |
| `bevy_feathers::cursor` | `bevy_picking::cursor` |
| `UiCameraMapper::current_camera() == Entity::PLACEHOLDER` | returns `Option<Entity>` |
| BSN `bsn! { scene_fn() }`, `template_value(x)` | `bsn! { @scene_fn() }`, components bare |
| `.chain()` on Bevy's render/UI sets | `.chain_weak()` there (ours stay `.chain()`) |
| `ScheduleBuildSettings { .. }` listed exhaustively | add `shuffle_seed: None` (feature `debug`) |

## Events, messages, observers (0.17 + 0.19)

| Old (memory) | 0.19.1 |
|---|---|
| `#[derive(Event)]` + `EventReader`/`EventWriter`, `Events<T>`, `EventCursor`, `app.add_event::<T>()`, `writer.send(e)` | buffered: `#[derive(Message)]`, `MessageReader`/`MessageWriter`, `Messages<T>`, `MessageCursor`, `app.add_message::<T>()`, `writer.write(e)` / `write_batch` / `write_default`; `world.write_message`, `commands.write_message` |
| `Trigger<E>` in observers | `On<E>` (`on.event()`, deref to the event, `on.observer()`, `on.propagate(bool)`) |
| `OnAdd`, `OnInsert`, `OnReplace`, `OnRemove`, `OnDespawn` | `Add`, `Insert`, **`Discard`** (0.19: `Replace` renamed), `Remove`, `Despawn` (0.20: `On<Add<T>>`, see above); hook attribute `#[component(on_discard = ..)]` (was `on_replace`) |
| `trigger.target()` / `entity()` on lifecycle triggers | the event's `entity` field (`add.entity`), `EntityEvent::event_target()` |
| `commands.trigger_targets(e, entity)` | `#[derive(EntityEvent)]` with an `entity`/`#[event_target]` field; `commands.trigger(e)` or `commands.entity(x).trigger(\|x\| E { entity: x })` |
| `EntityComponentsTrigger { components }` pattern | add `..` (0.19 added `old_archetype`, `new_archetype`) |
| observers had no run conditions | `app.add_observer(f.run_if(cond))` (0.19) |

## Entities, hierarchy, components (0.15–0.19)

| Old | 0.19.1 (still in 0.20) |
|---|---|
| `Parent`, `set_parent`, `push_children` | `ChildOf(parent)` component, `Children`, `add_child`/`with_children`/`children![]` |
| `despawn_recursive()` | `despawn()` (recursive over `Children` and `linked_spawn` targets) |
| `PbrBundle`, `Camera3dBundle`, `NodeBundle`, `SpatialBundle`, `TransformBundle`, … | components with required components: `Mesh3d` + `MeshMaterial3d`, `Camera3d`, `Node`, `Transform`/`Visibility` |
| `#[derive(Component, Resource)]` on one type | not allowed: a `Resource` is now a `Component` (0.19). Split the types |
| `#[reflect(Resource)]` gives `ReflectResource` access | `ReflectResource` is a marker; use `ReflectComponent` on the resource entity (0.19) |
| `init_non_send_resource`, `insert_non_send_resource`, `non_send_resource(_mut)` | `init_non_send`, `insert_non_send`, `non_send(_mut)` (0.19; old names deprecated) |
| `impl SystemBuffer { fn apply }` | implement `queue(&mut self, &SystemMeta, DeferredWorld)` (0.19); `apply` optional |
| `impl Command<Result> for X` | `impl Command for X { type Out = Result; .. }` (0.19); `HandleError` folded in |
| `DefaultErrorHandler`, `default_error_handler` | `FallbackErrorHandler`, `fallback_error_handler` (0.19) |
| `World::entities_allocator` | `World::entity_allocator` (0.19) |
| generic `D: QueryData` iterated with `&mut query` | needs `D: IterQueryData` (0.19 nested queries) |
| `System::type_id()` | `System::system_type()` (0.19) |
| `Schedule::set_executor_kind(ExecutorKind::SingleThreaded)` | `Schedule::set_executor(SingleThreadedExecutor::new())` (0.19) |
| `World::clear_entities` keeps resources | it now clears resources too (0.19) |

## Schedules, sets, time, states

| Old | 0.19.1 |
|---|---|
| `TransformSystem::TransformPropagate` | `TransformSystems::Propagate` (set names end in `Systems`: `RenderSystems`, `UiSystems`, `InputSystems`, `AnimationSystems`) |
| `timer.finished()`, `timer.paused()` | `is_finished()`, `is_paused()` |
| `StateScoped(S)`, calling `enable_state_scoped_entities` | `DespawnOnExit(S)`, `DespawnOnEnter(S)`, `DespawnWhen` (also `DisableOnExit`, `EnableOnEnter`, …); enabled automatically by `init_state` |
| `NextState::set` skipped same-state despawns | 0.19: `set` runs `DespawnOnExit/OnEnter` even for same-state transitions; use `set_if_different` (0.20 name) to avoid |
| only `ManualDuration`/`ManualInstant` | also `TimeUpdateStrategy::FixedTimesteps(n)` |
| hand-rolled "do X in 1 s" timers | `commands.delayed().secs(1.0)…` (0.19, virtual time) |
| window exit systems in `Update` | `Last`, set `ExitSystems` (0.19) |

## Assets

| Old | 0.19.1 |
|---|---|
| `load_with_settings`, `load_acquire`, `load_untyped`, … | `AssetServer::load` or `load_builder()…` (0.19; old ones deprecated) |
| `LoadContext::loader().immediate().load(p)` | `ctx.load_builder().load_value(p)` (and `load_untyped`, `load_erased`, `*_from_reader`) |
| `Assets::get_mut -> &mut A` | `-> AssetMut<A>` (mark `mut`; `Modified` only on real writes) |
| `AssetPath::resolve(&str)` | `resolve(&AssetPath)`; string version `resolve_str` |
| `impl Reader` + `AsyncSeekForward` | implement `Reader::seekable` |
| `AssetSaver::save(writer, SavedAsset<'_, A>, settings)` | `SavedAsset<'_, '_, A>` and an extra `AssetPath` argument |

## Scenes, rendering, UI, audio

| Old | 0.19.1 |
|---|---|
| `bevy::scene::{Scene, SceneRoot, DynamicScene, DynamicSceneBuilder, SceneSpawner, ScenePlugin, SceneInstanceReady}` | `bevy::world_serialization::{WorldAsset, WorldAssetRoot, DynamicWorld, DynamicWorldBuilder (needs &TypeRegistry), WorldInstanceSpawner, WorldSerializationPlugin, WorldInstanceReady}`; `bevy::scene` is now BSN (`bsn!`) |
| `RenderGraph`, `ViewNode`, `add_render_graph_node` | render passes are systems in `Core3d`/`Core2d` schedules; sets `Core3dSystems::{Prepass, MainPass, EarlyPostProcess, PostProcess}` |
| `RenderSystems::ManageViews` | `CreateViews`, `Specialize`, `PrepareViews` |
| `bevy_render::AlphaMode`, `bevy_pbr::MaterialProperties` | `bevy_material` (re-exported via prelude) |
| `bevy_render::Hdr`, `bevy_core_pipeline::Skybox` | `bevy_camera::Hdr`, `bevy_light::Skybox` |
| light gizmos in `bevy_gizmos` | `bevy_light` (`LightGizmoPlugin`, …) |
| `Frustum { half_spaces }` | `Frustum(ViewFrustum { half_spaces })`; `HalfSpace` in `bevy_math::primitives` |
| `MeshMorphWeights { weights }`, morph target images | `MeshMorphWeights::Value { weights }` / `::Reference(entity)`; targets inside `Mesh` |
| `3d` feature implied `ui` and `audio` | add `ui`, `audio` explicitly (0.19) |
| add `UiWidgetsPlugins`/`InputDispatchPlugin` | already in `DefaultPlugins` (0.19) |
| `experimental_bevy_ui_widgets` feature | `bevy_ui_widgets` |
| `TextFont { font: handle, font_size }` | `TextFont { font: FontSource, font_size: FontSize }` (0.19; text uses Parley; 0.20 defaults above) |
| `CoreScrollbarThumb`, `CoreSliderDragState` | `ScrollbarThumb`, `SliderDragState` |
| `ViewportNode { camera: Entity }` | `camera: Option<Entity>` |
| `AnimationTargetId` values saved by older versions | recompute (hash changed in 0.19) |
| `rand::RngCore` / `rand::Rng` | `rand` 0.10: `Rng` (was `RngCore`), `RngExt` (was `Rng`) |

## Avian 0.8 (0.7.0 → 0.8.0)

| Old (0.7) | 0.8.0 |
|---|---|
| feature `f32` | gone: single precision is the default, `f64` opts in |
| `Scalar`, `Vector`/`Vector2`/`Vector3`, `Matrix`/`Matrix3`, `Quaternion` (avian3d::math) | `Real`, `RVec2`/`RVec3`, `RMat2`/`RMat3` (precision-dependent aliases); with f32 use Bevy's `Vec3`/`Quat` |
| `Collider::convex_hull(Vec<Vector>)`, `convex_decomposition(Vec, Vec)` | `convex_hull(&[RVector])`, `convex_decomposition(&verts, &indices)` |
| `SpeculativeMargin` | `SpeculativeCcd` |
| `SweptCcdSet` / `SweptCcdSystems` | removed (CCD runs inside the step; `SweptCcd` + `CcdFilter` per body) |
| — | `ColliderAabbMargin`, `BodySizeMetrics` (new) |
| `parry3d 0.27` | `parry3d 0.31` (`avian3d::parry`) |

## Avian (0.4 → 0.7, still valid in 0.8)

| Old | 0.7.0 / 0.8.0 |
|---|---|
| `PhysicsSet`, `PhysicsStepSet`, `NarrowPhaseSet` | `PhysicsSystems`, `PhysicsStepSystems`, `NarrowPhaseSystems` |
| `OnCollisionStart`, `OnCollisionEnd`, `CollisionStarted`/`CollisionEnded` | `CollisionStart`, `CollisionEnd` (both `Message` and `EntityEvent`; need `CollisionEventsEnabled`) |
| `SleepingThreshold`, `TimeSleeping`, `DeactivationTime` | `SleepThreshold`, `SleepTimer`, `TimeToSleep` |
| `ExternalForce`, `ExternalTorque`, `ExternalImpulse` | `Forces` query data (`apply_force`, `apply_linear_impulse`, …) and `ConstantForce`/`ConstantTorque`/`ConstantLocalForce` |
| assuming mesh constructors always succeed | `Collider::trimesh_from_mesh`, `convex_hull_from_mesh`, `convex_hull(points)` return `Option<Collider>` |

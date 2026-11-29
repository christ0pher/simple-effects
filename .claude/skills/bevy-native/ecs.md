# ECS in Bevy 0.20.1 (bevy_ecs)

`$BEVY` = `.claude/skills/bevy-native/src.sh path` (bevy-0.20.1). Crate docs:
`$(src.sh path bevy_ecs)/src/lib.rs` prelude, `lifecycle.rs`, `event/mod.rs`, `message/mod.rs`,
`relationship/mod.rs`, `hierarchy.rs`, `entity_disabling.rs`. Overview: `$BEVY/examples/ecs/ecs_guide.rs`.

## Need → API

| Need | Bevy 0.20 API | Usage | Read |
|---|---|---|---|
| A game object | `Entity`, `Commands::spawn`, `World::spawn`, `EntityCommands::despawn` (despawns `Children` and `linked_spawn` targets too), `try_despawn` | `commands.spawn((SimObject{..}, Transform::from_xyz(..)))` | `examples/ecs/ecs_guide.rs` |
| Per-entity data | `#[derive(Component)]`; `#[component(storage = "SparseSet")]` for often added/removed markers; `#[component(immutable)]` for keys that must never change in place | `NetObject` is immutable | `examples/ecs/immutable_components.rs` |
| Global data | `#[derive(Resource)]`, `Res`/`ResMut`, `init_resource`, `insert_resource`, `FromWorld`. Since 0.19 a resource **is** a component on a resource entity (`IsResource`); never derive both `Component` and `Resource` on one type | `PlaceholderAssets: FromWorld` | `bevy_ecs/src/resource.rs` |
| Per-system state | `Local<T>` | `step_budget`'s `started_at` | `examples/ecs/ecs_guide.rs` |
| Default companions | `#[require(Pose)]`, `#[require(ActiveCollisionHooks = ActiveCollisionHooks::FILTER_PAIRS)]`, `App::register_required_components` | `NetObject` requires `Pose` | `examples/ecs/component_hooks.rs` |
| Constructor/destructor logic tied to a component | hooks `#[component(on_add = f, on_insert = f, on_discard = f, on_remove = f, on_despawn = f)]`, `fn f(world: DeferredWorld, ctx: HookContext)` | invariants of the component itself | `examples/ecs/component_hooks.rs` |
| React to spawn/insert/remove/despawn | lifecycle observers `On<Add<T>>`, `On<Insert<T>>`, `On<Discard<T>>` (was `Replace`), `On<Remove<T>>`, `On<Despawn<T>>` (0.20: the component is the event's parameter, was `On<Add, T>`; dynamic components `On<Add<()>>` + `Observer::with_component`); `app.add_observer(f)`; `event.entity` | `NetIndex` kept by `On<Insert<NetObject>>` / `On<Discard<NetObject>>` | `lifecycle.rs` docs, `examples/ecs/observers.rs` |
| Order of lifecycle events | add: `Add` then `Insert`; overwrite: `Discard` then `Insert`; remove: `Discard` then `Remove`; despawn: `Despawn`, `Discard`, `Remove`. `Insert`+`Discard` together see every value change | | `lifecycle.rs` |
| Removed-component polling (rarely needed) | `RemovedComponents<T>` | prefer `On<Remove<T>>` | `examples/ecs/removal_detection.rs` |
| Immediate, targeted reaction (one-shot happenings) | `#[derive(Event)]` + `commands.trigger(e)` / `world.trigger(e)`; `#[derive(EntityEvent)]` (field `entity` or `#[event_target]`), `commands.entity(e).trigger(|e| Ev{entity: e})`, entity-scoped `EntityCommands::observe(f)`; bubbling `#[entity_event(propagate)]` along `ChildOf`, `on.propagate(false)`; observer run conditions `f.run_if(cond)` | `ScreenshotCaptured` observed on the screenshot entity | `examples/ecs/observers.rs`, `observer_propagation.rs` |
| Buffered stream between systems, in schedule order | `#[derive(Message)]`, `MessageWriter::write`, `MessageReader::read`, `MessageMutator`, `PopulatedMessageReader`, `App::add_message`, `World::write_message`, `Commands::write_message`. **0.17+ naming: "Message" = buffered (old `Event`/`EventReader`/`EventWriter`), "Event" = observer-triggered** | `Intent`, `ServerEvent`, `ObjectCommand`, `SystemLoaded` | `examples/ecs/message.rs`, `message/mod.rs` |
| Messages and the fixed loop | `message_update_system` runs in `First`; with `bevy_time`, buffers rotate only after a fixed step ran (`signal_message_update_system` in `FixedPostUpdate`), so a message written in `Update` is still readable by the next `FixedUpdate`. Each reader sees each message once | | `message/update.rs`, `bevy_time/src/lib.rs` |
| Relation between entities (not a transform hierarchy) | `#[derive(Component)] #[relationship(relationship_target = T)] struct R(pub Entity)` + `#[relationship_target(relationship = R, linked_spawn)] struct T(Vec<Entity>)`; `allow_self_referential` opt-in; target `Vec` keeps insertion order | `InSystem`/`SystemObjects`, `VisualOf`/`Visuals` | `examples/ecs/relationships.rs`, `relationship/mod.rs` |
| Spawn related entities | `children![..]`, `related!(T[..])`, `EntityCommands::with_children`, `with_related::<R>(bundle)`, `with_related_entities::<R>(|s| ..)`, `add_related::<R>(&[e])`, `despawn_related::<T>()`, `SpawnRelated`, `Spawn`, `SpawnIter`, `SpawnWith` | | `examples/ecs/hierarchy.rs`, `spawn.rs` |
| Transform hierarchy | `ChildOf(parent)` (was `Parent`), `Children`; `Query::iter_descendants::<Children>`, `iter_ancestors::<ChildOf>`, `root_ancestor`, `related` | model parts under a visual (`hook_up`) | `examples/ecs/hierarchy.rs`, `examples/3d/parenting.rs` |
| "Did it change?" | `Changed<T>`, `Added<T>`, `Ref<T>::is_changed/is_added/last_changed`, `DetectChangesMut::set_if_neq`, `bypass_change_detection`, `Res::is_changed` | `write_poses` uses `set_if_neq` | `examples/ecs/change_detection.rs` |
| Queries | `Query<D, F>`, `With`, `Without`, `Or`, `Has<T>`, `AnyOf`, `Option<&T>`, `Single<D,F>` (exactly one, else system skipped), `Populated<D,F>` (non-empty), `Query::get`, `get_many`, `iter_many` (0.20: yields `Result<Item, QueryEntityError>`; `.matched()` skips misses as before), `QueryIter::sort::<&K>()` / `sort_by_key` (deterministic order), `iter_combinations`, `contiguous_iter`/`contiguous_iter_mut` (new, SIMD) | | `examples/ecs/ecs_guide.rs`, `iter_combinations.rs`, `contiguous_query.rs` |
| Skip instead of fail on missing params | `Option<Res<T>>`, `If<T>` (wrapper: skip system when invalid), `Single`, `Populated` | | `examples/ecs/fallible_params.rs` |
| Bundled parameters | `#[derive(SystemParam)]`, `ParamSet` for conflicting queries | `ClientEvents`, `SystemCollisionFilter` | `examples/ecs/system_param.rs` |
| Deferred structural changes | `Commands`, `Commands::queue(impl Command)` (`type Out` assoc. type since 0.19), `EntityCommands::insert/try_insert/insert_if_new/remove`, `Deferred<T>` + `SystemBuffer` (implement `queue`, since 0.19), `ApplyDeferred`, `ParallelCommands` | `DbWriter` | `bevy_ecs/src/system/system_param.rs` (`SystemBuffer`), `bevy_ecs/src/system/commands/command.rs` |
| Delay a command | `commands.delayed().secs(1.0).spawn(..)` (`bevy::time::DelayedCommandsExt`) — virtual time, not ticks; for tick-exact retail timers keep a tick counter | | `examples/ecs/delayed_commands.rs` |
| Run a system on demand | one-shot systems: `World::register_system`, `Commands::run_system(id)`, `World::run_system_cached`, `RunSystemOnce::run_system_once` (tests) | | `examples/ecs/one_shot_systems.rs` |
| Exclusive world access | `fn s(world: &mut World)` (0.20: `&mut World` is an ordinary `SystemParam`, in any position; exclusivity is checked at run time), `World::resource_scope`, `SystemState` | `sync_systems`, `flush_db` | `examples/ecs/ecs_guide.rs` |
| Temporarily remove from queries | `Disabled` marker + `DefaultQueryFilters`; `Allow<Disabled>` to see them; `insert_recursive` for trees | instead of a parallel "inactive" list | `examples/ecs/entity_disabling.rs` |
| Copy an entity | `EntityCommands::clone_and_spawn`, `EntityCloner` | | `bevy_ecs/src/system/commands/mod.rs` (`clone_and_spawn*`), `bevy_ecs/src/entity/clone_entities.rs` |
| Errors in systems | systems may return `Result` (`BevyError`); `FallbackErrorHandler` (was `DefaultErrorHandler`); 0.20: `ContextExt::context`/`with_context` on `Result`/`Option` (in the prelude: clashes with `anyhow::Context`, so files that use anyhow import Bevy names explicitly, `flx` `session.rs`); panics in systems/observers reach the fallback handler | | `examples/ecs/error_handling.rs` |
| Entity-keyed maps (if truly needed) | `EntityHashMap`, `EntityHashSet` (`bevy::ecs::entity`; 0.20 adds a key generic `K`, `Entity` by default); `TypeIdHashMap`/`TypeIdIndexMap` (0.20, `TypeIdMap` deprecated) | `CollidingEntities` uses one | |
| Names for tools/logs | `Name`, `NameOrEntity` | `StarSystem` roots get `Name` | |
| Reflection | `#[derive(Reflect)]` + `#[reflect(Component, Debug, PartialEq, Default)]` / `#[reflect(Resource)]`, `App::register_type::<T>()`, `AppTypeRegistry`, `ReflectComponent`, `#[reflect(ignore)]`, `#[reflect(remote = X)]` + `#[reflect_remote(X)]` for foreign types. `reflect_auto_register` (feature, in `default_app`) is **off** in our server crates, so register explicitly | `PlayerIdReflect` in `fl-proto/src/event.rs` | `examples/reflection/reflection.rs`, `reflection_types.rs`, `type_data.rs` |
| Entity references in data | `#[entities]` field attribute / `MapEntities` (default for components and resources since 0.19) | | `bevy_ecs/src/entity/map_entities.rs` |

## Pitfalls in 0.19 / 0.20

- `Event` ≠ `Message`. A per-tick stream that systems poll is a `Message`; something that
  must run code immediately is an `Event` with an observer. Observers run synchronously when
  the triggering command is applied, so they are ordered by the triggering system's position.
- Query iteration order is storage (archetype/table) order, **not spawn order** and not
  stable across component insert/remove. When retail iterates a list in a defined order
  (system-file order, object list order), iterate a relationship target (`SystemObjects`
  keeps insertion order) or `sort_by_key` on a retail key. Never rely on raw query order.
- Lifecycle observer on `Insert` fires for every overwrite; use `Add` for "once".
- Resource broad queries: `Query<EntityRef>`/`Query<Entity>` now also see resource entities
  (filter `Without<IsResource>`).
- `despawn` is recursive over `Children` and every `linked_spawn` relationship target.
- `Commands` closures returning `Result`: `impl Command` (no generic `Command<Result>`).
- Lifecycle observers name the component inside the event: `On<Insert<T>>`; `On<Insert, T>`
  no longer compiles (0.20).
- `iter_many` / `iter_many_mut` / `iter_many_unique` yield `Result`s (0.20); add `.matched()`
  where a missing entity is expected, else handle the error.

## Our conventions

- An id → `Entity` index is acceptable only as a lookup kept by `Insert`/`Discard` observers on
  an **immutable** key component (`NetIndex` on `NetObject`). Ownership/membership is a
  relationship (`InSystem`), never a list in a resource.
- Server components are reflected and registered in the subsystem's plugin
  (`StarSystemPlugin::build`).

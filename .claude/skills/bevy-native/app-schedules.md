# App, schedules, time, states, determinism (Bevy 0.20.1)

`$BEVY` = `src.sh path`. Crate docs: `bevy_app/src/main_schedule.rs` (schedule order),
`bevy_app/src/plugin.rs`, `bevy_time/src/{lib,fixed,virt,timer}.rs`, `bevy_state/src/lib.rs`,
`bevy_ecs/src/schedule/`.

## Need → API

| Need | Bevy 0.20 API | Usage | Read |
|---|---|---|---|
| Subsystem packaging | `impl Plugin for X { fn build(&self, app) }`, optional `finish`/`cleanup`; `PluginGroup` + `PluginGroupBuilder` (`.set`, `.disable::<P>()`, `.add_before`); `App::is_plugin_added` | one plugin per subsystem and half; `ProtoPlugin::ensure` | `examples/app/plugin.rs`, `plugin_group.rs` |
| Schedule order per frame | `Main`: first run `StateTransition`, `PreStartup`, `Startup`, `PostStartup`; then every frame `First`, `PreUpdate`, `StateTransition`, `RunFixedMainLoop` (runs `FixedMain` 0..n times: `FixedFirst`, `FixedPreUpdate`, `FixedUpdate`, `FixedPostUpdate`, `FixedLast`), `Update`, `SpawnScene`, `PostUpdate`, `Last` | server: `Fixed*`; client: `Update`/`PostUpdate` | `bevy_app/src/main_schedule.rs` |
| Fixed timestep | `Time<Fixed>` (`Time::<Fixed>::from_hz(64.0)` default, `from_duration`), `overstep`, `discard_overstep`, `overstep_fraction`; in `Fixed*` schedules `Res<Time>` is the fixed clock | `headless_app` sets `Time::<Fixed>::from_duration(tick)` | `examples/movement/physics_in_fixed_timestep.rs`, `examples/ecs/fixed_timestep.rs` |
| Order variable-rate systems around the fixed loop | `RunFixedMainLoopSystems::{BeforeFixedMainLoop, FixedMainLoop, AfterFixedMainLoop}` | input → intents before the loop | `bevy_app/src/main_schedule.rs` |
| Drive the clock yourself | `TimeUpdateStrategy::ManualDuration(d)` (one `update` advances `d`), `ManualInstant`, **`FixedTimesteps(n)`** (each `update` runs exactly n fixed steps; new) | headless/offscreen: `ManualDuration(tick)` | `bevy_time/src/lib.rs` |
| Pause / speed | `Time<Virtual>::pause/unpause/is_paused/set_relative_speed`, `max_delta` | `StepControl`, `ctl pause` | `examples/time/virtual_time.rs` |
| Phases and ordering | `#[derive(SystemSet)] enum`, `configure_sets(Sched, (A, B).chain())`, `.in_set`, `.before/.after`, `.chain()`, `ApplyDeferred`; 0.20 adds weak orderings `chain_weak`/`before_weak`/`after_weak` (kept only between systems whose accesses conflict; Bevy's `Render`, `Core3d`, UI `PostUpdate` sets now use them). Server phases stay strong `.chain()`: retail order is a rule, not an access conflict | `SimSystems`, `VisualsSystems`, `MeshSystems` | `examples/ecs/ecs_guide.rs` |
| Order against engine sets | `TransformSystems::Propagate` (PostUpdate), Avian `PhysicsSystems::{First,Prepare,StepSimulation,Writeback,Last}` (FixedPostUpdate), `MessageUpdateSystems`, `RenderSystems` (render app) | `SimSystems::Replicate.after(PhysicsSystems::Last)` | |
| Conditional systems | `.run_if(cond)`, `common_conditions::*` (`resource_exists`, `resource_changed`, `on_message`, `any_with_component`, `not`, …), `in_state(S)` | `process_requests.run_if(resource_exists::<ControlReady>)` | `examples/ecs/run_conditions.rs` |
| Find unordered conflicts | `app.edit_schedule(FixedUpdate, \|s\| { s.set_build_settings(ScheduleBuildSettings { ambiguity_detection: LogLevel::Error, ..default() }); })`; `.ambiguous_with(x)` to accept one. 0.20 with feature `debug` (on in fl-sim's dev-dependencies): `ScheduleBuildSettings::shuffle_seed: Some(seed)` randomizes the order of unordered systems, so a bit-identical test run under several seeds proves the order does not matter | a test per plugin | `examples/ecs/nondeterministic_system_order.rs`, release note `schedule_randomization.md` |
| Single-threaded schedule | `Schedule::set_executor(SingleThreadedExecutor::new())` (since 0.19; `set_executor_kind`/`ExecutorKind` are gone) | only if parallelism breaks retail ordering that sets cannot express | `examples/ecs/custom_executor.rs` |
| Own schedule | `#[derive(ScheduleLabel)]`, `App::init_schedule`, `World::run_schedule`, `MainScheduleOrder` | rarely; prefer sets | `examples/ecs/custom_schedule.rs` |
| State machine | `#[derive(States)]`, `init_state`/`insert_state`, `SubStates` (`#[source(Parent = Parent::X)]`) + `add_sub_state`, `ComputedStates` + `add_computed_state`, `NextState::set` / `set_if_different` (0.20, was `set_if_neq`), `Commands::set_state` / `set_state_if_different`, `OnEnter`/`OnExit`/`OnTransition`, `StateTransitionEvent`, `in_state`, `state_changed`; scoping `DespawnOnExit`/`DespawnOnEnter`/`DespawnWhen`, `DisableOnExit`/`EnableOnEnter`…, `clear_messages_on_exit::<M>` | client screens (space / base / menu) | `examples/state/states.rs`, `sub_states.rs`, `computed_states.rs`, `examples/ecs/state_scoped.rs` |
| Timers | `Timer::from_seconds(s, TimerMode::Once/Repeating)`, `tick(time.delta())`, `is_finished` (was `finished`), `just_finished`, `times_finished_this_tick`, `fraction`, `remaining_secs`; `Stopwatch` | client effects; server timers that retail keeps as floats stay retail arithmetic | `examples/time/timers.rs` |
| Delayed action | `commands.delayed().secs(s)` / `.duration(d)` (`DelayedCommandsExt`) | virtual time, not ticks | `examples/ecs/delayed_commands.rs` |
| Frame counter | `FrameCount` (`FrameCountPlugin`, in `MinimalPlugins`) | we keep `SimTick` (ticks, not frames) | |
| Headless app | `MinimalPlugins` = `TaskPoolPlugin`, `FrameCountPlugin`, `TimePlugin`, `ScheduleRunnerPlugin` (no `TransformPlugin`, no `StatesPlugin`: add them); `ScheduleRunnerPlugin::run_loop(d)`/`run_once()`; manual pumping: `app.finish(); app.cleanup(); app.update()` after `plugins_state()` is `Ready` | `fl_sim::headless_app`, `finish_setup` | `examples/app/headless.rs`, `no_renderer.rs`, `externally_driven_headless_renderer.rs` |
| Custom runner (instead of a hand loop around `update`) | `App::set_runner(\|app\| -> AppExit)` | possible home for `flx`'s `drive` | `examples/app/custom_loop.rs` |
| Exit | `AppExit` message, `App::should_exit` | `ctl quit` | |
| Async work off the main thread | `AsyncComputeTaskPool::get().spawn(fut)`, `IoTaskPool`, `ComputeTaskPool`, `Task<T>`, `bevy::tasks::futures::check_ready(&mut task)`, `block_on`; return results as a `CommandQueue` | only for non-sim work (loading, saves); results must enter the sim at a defined tick | `examples/async_tasks/async_compute.rs`, `async_channel_pattern.rs` |
| Diagnostics | `Diagnostics` param + `add_measurement`, `App::register_diagnostic(Diagnostic::new(DiagnosticPath::const_new("fl/x")))`, `DiagnosticsStore`, `FrameTimeDiagnosticsPlugin`, `EntityCountDiagnosticsPlugin`, `LogDiagnosticsPlugin`, `SystemInformationDiagnosticsPlugin`; overlay `DiagnosticsOverlayPlugin`/`FpsOverlayPlugin` (dev_tools, client only) | | `examples/diagnostics/custom_diagnostic.rs`, `log_diagnostics.rs`, `examples/dev_tools/fps_overlay.rs` |
| Logging | `info!`/`warn!`/`error!`/`debug!` (`bevy_log`), `LogPlugin` | | `examples/app/logs.rs` |
| Remote inspection | `bevy_remote` (`RemotePlugin`, BRP) exists in Bevy, but our control channel is `fl-control` (ADR 0007): do not add BRP | | `examples/remote/` |

## Determinism (hard rule 8)

- **Ordering**: Bevy runs unordered systems in parallel in any order. Server systems that
  touch the same data must be ordered (sets/`chain`). Command buffers and `SystemBuffer`s are
  applied in the schedule's topological order, which is fixed for a given build: that is what
  `DbWriter` relies on.
- **Iteration**: query order is storage order, not spawn order (ecs.md). Sort, or iterate a
  relationship target, wherever order reaches state, messages or SQL.
- **Hashing**: `bevy::platform::collections::HashMap` uses the fixed `FixedHasher`
  (deterministic but order still depends on insertion history); `std::collections::HashMap`
  uses a random seed per process. In server code use `BTreeMap`/sorted `Vec` when you iterate.
- **Time**: only `Time<Fixed>`/tick counts in the server; `Time<Real>`, `Instant`,
  `SystemTime` never.
- **States** transition in `StateTransition` once per frame (after `PreUpdate`), not per fixed
  tick. In headless one frame = one tick; in windowed several ticks share a frame. Retail state
  that must flip at an exact tick belongs in a component/resource the server systems update,
  not in `States`.
- **RNG**: Bevy has no game RNG. Retail calls MSVCRT `rand()` (e.g.
  `src/Common/common_aifirecontrol.cpp`); port that generator exactly (fl-core, like `atof`),
  keep its state in a `Resource` (or a per-entity component) seeded from `SimConfig::seed`, and
  call it only from ordered systems so the draw order matches retail. `rand` 0.10 (`Rng` is
  now the old `RngCore`, `RngExt` the old `Rng`) is fine for port-only content, seeded, never
  `rand::rng()`.
- **Floats**: keep the C++ `float`/`double` casts; `bevy::math::ops` maps to `libm` only with
  the `libm` feature; `fl-core::csys` already uses libm trig. Avian runs with
  `enhanced-determinism` in fl-sim.
- **Parallel queries** (`par_iter`) only for order-independent per-entity math.

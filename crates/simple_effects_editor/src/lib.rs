//! `simple_effects_editor`: an editor for [`bevy_simple_effects`] effects, with egui.
//!
//! It edits any effect the app registered: every value of the selected effect's definition
//! (`simple_effects::param`, derived from the definition's data), its curves in a curve editor,
//! its inputs, the scene behind it (gizmos, or lit metal with the effect's light), the camera's
//! bloom, tonemapping, exposure, background and anti-aliasing, a stress multiplier, and frame
//! statistics. Edits go into the [`EffectRegistry`], so the running effect takes them at once
//! (SFX-026). With an effects directory (`--effects-dir`, [`EditorConfig::effects_dir`]) the
//! editor lists its `*.effect.ron` files, saves an effect back to its file (or as a new one) and
//! shows an outside edit of a file live (SFX-083, SFX-084). `E` exports the definition as
//! `NAME.ron` (read back with `--load`) and `NAME.rs` (a Rust snippet).
//!
//! Functional core, imperative shell: [`model`] holds the editor's state as plain data and
//! [`model::update`], which applies an [`EditorAction`] and returns [`Effect`]s, with no egui,
//! ECS or I/O. The shell is the egui windows (they read the state and send actions), the keys,
//! and [`apply_actions`], the one system that runs the actions through the core and performs
//! the effects (files, the registry, the camera, the copies).
//!
//! ```no_run
//! use bevy::prelude::*;
//! use bevy_simple_effects::SimpleEffectsPlugin;
//! use simple_effects_editor::{EditorConfig, EditorPlugin};
//!
//! App::new()
//!     .add_plugins((DefaultPlugins, SimpleEffectsPlugin::default()))
//!     // .register_effect(my_effect::def()) …
//!     .add_plugins(EditorPlugin::new(EditorConfig::default()))
//!     .run();
//! ```
//!
//! The editor owns the app's camera and scene: give it an app of its own. [`run`] builds the
//! whole app from a config (the `simple_effects_editor` binary).

// The `schema` reply's request list is one `json!` literal.
#![recursion_limit = "256"]

pub mod bake;
pub mod body;
pub mod config;
pub mod control;
pub mod cost;
pub mod curve_editor;
pub mod export;
pub mod floor;
pub mod fps;
pub mod gizmos;
pub mod kit;
pub mod kit_text;
pub mod model;
pub mod particles;
pub mod scene;
pub mod sheet;
pub mod ui;

pub use config::{
    Aa, EditorConfig, FloorConfig, FpsCap, Motion, ProbeConfig, RenderConfig, SceneView,
};
pub use control::Source;
pub use model::drafts::Drafts;
pub use model::{EditorAction, EditorState, Effect};

use bevy::diagnostic::FrameTimeDiagnosticsPlugin;
use bevy::prelude::*;
use bevy::time::TimeUpdateStrategy;
use bevy::window::{PresentMode, WindowResolution};
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use bevy_simple_effects::compat::offscreen;
use bevy_simple_effects::simple_effects::EffectDef;
use bevy_simple_effects::{
    EffectFileEvent, EffectFiles, EffectFilesPlugin, EffectRegistry, SimpleEffectsPlugin,
};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

/// The editor: add it after [`SimpleEffectsPlugin`] and the app's effects.
pub struct EditorPlugin {
    pub config: EditorConfig,
    /// Whether to draw the egui windows and take screenshots (off: a headless app for tests;
    /// the core and [`apply_actions`] still run).
    pub ui: bool,
}

impl EditorPlugin {
    pub fn new(config: EditorConfig) -> Self {
        EditorPlugin { config, ui: true }
    }

    /// Without egui, statistics or screenshots (headless apps, tests).
    pub fn headless(config: EditorConfig) -> Self {
        EditorPlugin { config, ui: false }
    }
}

/// The core's state in the app.
#[derive(Resource, Debug)]
pub struct Model(pub EditorState);

/// The actions of this frame with who sent them, applied by [`apply_actions`].
#[derive(Resource, Debug, Default)]
pub struct Actions(pub Vec<(EditorAction, Source)>);

impl Actions {
    /// An action of the user (the windows, the keys, the command line).
    pub fn send(&mut self, action: EditorAction) {
        self.0.push((action, Source::User));
    }

    pub fn send_from(&mut self, action: EditorAction, source: Source) {
        self.0.push((action, source));
    }
}

/// The fixed-frame run: save the frame and exit.
#[derive(Resource, Debug)]
struct Capture {
    frames: u32,
    done: u32,
    path: Option<PathBuf>,
    target: Option<Handle<Image>>,
    requested: bool,
    export: bool,
    /// Frames held while the floor loaded (SFX-207), at most [`FLOOR_HOLD`].
    held: u32,
}

/// The most frames a `--frames` capture waits for the floor (SFX-207): then it goes on flat
/// or half-built, and says so.
pub const FLOOR_HOLD: u32 = 1200;

/// The offscreen camera's target, when there is no window.
#[derive(Resource, Debug, Clone)]
pub struct OffscreenTarget(pub Handle<Image>);

/// Where the camera looks from.
#[derive(Resource, Debug)]
pub struct Orbit {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: Vec3,
}

/// The pitch the orbit keeps within (straight up or down has no up vector), radians.
pub const MAX_PITCH: f32 = 1.55;

impl Orbit {
    /// The camera's position.
    pub fn position(&self) -> Vec3 {
        let dir = Vec3::new(
            self.pitch.cos() * self.yaw.sin(),
            self.pitch.sin(),
            self.pitch.cos() * self.yaw.cos(),
        );
        self.target + dir * self.distance
    }

    /// The camera at `position` looking at `target`, each kept as it is when not given
    /// (SFX-108); the pitch within [`MAX_PITCH`]. Neither given: the orbit as it is (not one
    /// rebuilt from its own position, which rounds). `false`, and nothing changed, for a camera
    /// that would stand at the point it looks at (SFX-318).
    pub fn place(&mut self, position: Option<Vec3>, target: Option<Vec3>) -> bool {
        if position.is_none() && target.is_none() {
            return true;
        }
        let position = position.unwrap_or_else(|| self.position());
        let target = target.unwrap_or(self.target);
        let d = position - target;
        let distance = d.length();
        if !(distance.is_finite() && distance > 0.0) {
            return false;
        }
        self.target = target;
        let dir = d / distance;
        self.distance = distance;
        self.pitch = dir.y.clamp(-1.0, 1.0).asin().clamp(-MAX_PITCH, MAX_PITCH);
        self.yaw = dir.x.atan2(dir.z);
        true
    }
}

/// Whether egui used the pointer or keyboard in the last frame (the 3D view's input waits).
#[derive(Resource, Debug, Default)]
pub struct EguiFocus {
    pub pointer: bool,
    pub keyboard: bool,
}

/// The editor's systems in `Update`, in this order.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EditorSystems {
    /// The keys, the orbit, and the control server's requests.
    Input,
    Apply,
    Scene,
}

impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        let c = &self.config;
        if self.ui {
            if !app.is_plugin_added::<EguiPlugin>() {
                app.add_plugins(EguiPlugin::default());
            }
            // SFX-161: a window's panels draw on their own camera, so the 3D view's viewport
            // can be what they leave free; offscreen runs keep egui on the main camera.
            if !c.offscreen && !c.headless {
                app.insert_resource(bevy_egui::EguiGlobalSettings {
                    auto_create_primary_context: false,
                    ..app
                        .world()
                        .get_resource::<bevy_egui::EguiGlobalSettings>()
                        .cloned()
                        .unwrap_or_default()
                });
                app.init_resource::<scene::EguiCamera>();
                // The viewport the panels leave is set in egui's pass: before the cameras take
                // their projections, so a frame never draws with the last frame's aspect.
                app.configure_sets(
                    PostUpdate,
                    bevy_egui::EguiPostUpdateSet::EndPass.before(bevy::camera::CameraUpdateSystems),
                );
            }
            if !app.is_plugin_added::<FrameTimeDiagnosticsPlugin>() {
                app.add_plugins(FrameTimeDiagnosticsPlugin::default());
            }
            app.init_resource::<ui::UiScratch>();
            app.add_systems(EguiPrimaryContextPass, ui::panels)
                .add_systems(Last, fps::limit_frame.after(capture))
                .add_systems(
                    Update,
                    (
                        scene::draw_reference,
                        scene::draw_light_markers,
                        scene::draw_shape_gizmos,
                        scene::draw_hover_highlight,
                    )
                        .in_set(EditorSystems::Scene),
                );
        }
        // SFX-035: only a window's frames are held to the cap; offscreen, fixed-frame and
        // headless runs keep their manual or loop clock.
        let windowed = self.ui && !c.offscreen && !c.headless && c.frames.is_none();
        app.insert_resource(fps::FrameLimiter::new(c.fps.period(), windowed));
        if c.frames.is_some() || c.offscreen {
            app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 60.0,
            )));
        }
        if c.offscreen {
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            let target = offscreen::target_image(&mut images, c.size.0, c.size.1);
            app.insert_resource(OffscreenTarget(target));
        }
        let library: BTreeMap<String, EffectDef> = {
            let registry = app.world().resource::<EffectRegistry>();
            registry
                .names()
                .filter_map(|n| registry.get(n).map(|d| (n.to_string(), (**d).clone())))
                .collect()
        };
        if let Some(name) = &c.effect
            && !library.contains_key(name)
        {
            eprintln!(
                "simple_effects_editor: no effect {name}; effects: {}",
                library.keys().cloned().collect::<Vec<_>>().join(", ")
            );
        }
        let mut state = EditorState::new(c, library);
        // SFX-076: files are checked against the app's looks; SFX-083: a shipped preset's save
        // keeps a backup.
        state.looks = app
            .world()
            .resource::<EffectRegistry>()
            .material_names()
            .map(String::from)
            .collect();
        state.shipped = c.effects_dir.as_ref().is_some_and(|d| {
            let shipped = std::path::Path::new(bevy_simple_effects::effects::DIR);
            // Two missing directories are not the same one.
            d.canonicalize()
                .is_ok_and(|c| shipped.canonicalize().is_ok_and(|s| s == c))
                || d == shipped
        });
        if let Some(files) = app.world().get_resource::<EffectFiles>() {
            // The directory as the files name it (absolute), so the core's paths match theirs.
            state.effects_dir = Some(files.dir.clone());
            app.add_systems(Update, file_events.in_set(EditorSystems::Input));
        }
        // The start: the files to load, the --set edits, then every setting applied.
        let mut actions = Actions::default();
        if !c.load.is_empty() {
            actions.send(EditorAction::Load(None));
        }
        for (path, value) in &c.set {
            actions.send(EditorAction::SetParam {
                path: path.clone(),
                value: *value,
            });
        }
        // By name, after the loads: the shown effect's emitter, the loaded one's with --load.
        if let Some(name) = &c.emitter {
            actions.send(EditorAction::SelectEmitterNamed(name.clone()));
        }
        if let Some(j) = c.inner {
            actions.send(EditorAction::SelectInner(j));
        }
        if c.key.is_some() {
            actions.send(EditorAction::SelectKey(c.key));
        }
        actions.send(EditorAction::Refresh);
        // SFX-318: the camera last, so nothing the start changes moves it off its place.
        if c.camera != model::CameraPlace::default() {
            actions.send(EditorAction::SetCamera(c.camera));
        }
        // SFX-037: the control server, its first stdout line its address.
        if let Some(addr) = &c.control {
            match control::server::ControlServer::bind(addr) {
                Ok(server) => {
                    println!("{}", server.listening_line());
                    use std::io::Write as _;
                    let _ = std::io::stdout().flush();
                    app.insert_resource(server)
                        .init_resource::<control::server::Inbox>()
                        .init_resource::<control::server::Watchers>()
                        .add_systems(
                            Update,
                            control::server::receive.in_set(EditorSystems::Input),
                        )
                        .add_systems(Last, control::server::finish_steps);
                }
                Err(e) => {
                    println!(
                        "{}",
                        control::protocol::error(format!("--control {addr}: {e}"))
                    );
                    std::process::exit(2);
                }
            }
        }
        // SFX-204: EXR maps of any channels, asked for by type (no extensions); only in an
        // app with Bevy's assets (the floor is a rendering app's).
        if app.world().contains_resource::<AssetServer>() {
            app.init_asset::<floor::ExrMap>()
                .register_asset_loader(floor::ExrMapLoader);
        }
        // SFX-217: the test body, in a rendering app (and Avian's physics with the feature).
        if app.world().contains_resource::<Assets<StandardMaterial>>() {
            body::build(app);
        }
        let target = app
            .world()
            .get_resource::<OffscreenTarget>()
            .map(|t| t.0.clone());
        // SFX-280: the camera frames the effect where its node stands.
        let height = model::node_height(&state);
        app.insert_resource(Model(state))
            .insert_resource(actions)
            .insert_resource(Capture {
                frames: c.frames.unwrap_or(0),
                done: 0,
                path: c.screenshot.clone(),
                target,
                requested: false,
                export: c.export_on_exit,
                held: 0,
            })
            .insert_resource(Orbit {
                yaw: 0.5,
                pitch: 0.3,
                distance: 10.0,
                target: Vec3::new(-3.2, height, 0.0),
            })
            .init_resource::<EguiFocus>()
            .init_resource::<scene::Copies>()
            .init_resource::<scene::MotionClock>()
            .init_resource::<scene::PendingSeek>()
            .init_resource::<scene::AmbientBefore>()
            .init_resource::<floor::FloorRequest>()
            .init_resource::<floor::FloorState>()
            // SFX-207: the textured floor, in a rendering app.
            .add_systems(
                Update,
                (floor::build_floor, floor::show_floors)
                    .chain()
                    .after(apply_actions)
                    .in_set(EditorSystems::Apply)
                    .run_if(resource_exists::<Assets<StandardMaterial>>)
                    .run_if(resource_exists::<Assets<floor::ExrMap>>),
            )
            .add_systems(
                PostUpdate,
                scene::perform_seek
                    .after(bevy_simple_effects::SimpleEffectsSystems::Update)
                    .before(bevy_simple_effects::SimpleEffectsSystems::Upload),
            )
            .init_resource::<ClearColor>()
            .configure_sets(
                Update,
                (
                    EditorSystems::Input,
                    EditorSystems::Apply,
                    EditorSystems::Scene,
                )
                    .chain(),
            )
            // `--frames N` ends every run, a headless one too (it exports, then exits).
            .add_systems(Last, capture)
            .add_observer(scene::dress_probe_camera)
            .add_systems(Startup, scene::setup)
            .add_systems(
                Update,
                (scene::keys, scene::orbit_input)
                    .chain()
                    .in_set(EditorSystems::Input),
            )
            .add_systems(
                Update,
                (apply_actions, scene::apply_frame)
                    .chain()
                    .in_set(EditorSystems::Apply),
            )
            .add_systems(
                Update,
                (
                    scene::move_emitter,
                    scene::place_camera,
                    scene::sync_light_gizmos,
                )
                    .chain()
                    .in_set(EditorSystems::Scene),
            );
    }
}

/// What running one action needs besides the state.
struct Runner<'a, 'w, 's> {
    registry: &'a mut EffectRegistry,
    fx: &'a mut scene::EffectsShell<'w, 's>,
    watchers: Option<&'a mut control::server::Watchers>,
    /// The effects directory, told to look after a save (SFX-083).
    files: Option<&'a mut EffectFiles>,
    frame: u64,
}

impl Runner<'_, '_, '_> {
    /// Runs `action` from `source` through the core and performs its effects; results the
    /// shell hands back (a write's outcome, a file's text) run next, tagged the same. Each
    /// applied action goes to the watchers with what it changed (SFX-039). Returns the first
    /// refusal.
    fn run(
        &mut self,
        model: &mut EditorState,
        action: EditorAction,
        source: Source,
    ) -> Option<String> {
        let mut queue = std::collections::VecDeque::from([action]);
        let mut refused = None;
        while let Some(action) = queue.pop_front() {
            let watching = self.watchers.as_ref().is_some_and(|w| !w.is_empty());
            let before = watching.then(|| control::protocol::snapshot(model));
            let height = model::node_height(model);
            let effects = model::update(model, action.clone());
            if refused.is_none() {
                refused = model.refused.clone();
            }
            for effect in effects {
                match effect {
                    Effect::Register(def) => self.registry.insert(def),
                    // A result goes first, before the frame's later actions: `--load` then
                    // `--set` edits the loaded effect.
                    Effect::WriteFiles(files) => {
                        queue.push_front(EditorAction::Wrote(export::write_files(&files)))
                    }
                    Effect::ReadFiles(paths) => {
                        queue.push_front(EditorAction::Loaded(export::read_files(&paths)))
                    }
                    Effect::SaveFile {
                        path,
                        text,
                        backup,
                        create,
                    } => {
                        let saved = export::save_file(&path, &text, backup.as_deref(), create);
                        // The directory reloads it (or loads a new file) at once; the core
                        // sees its own save come back unchanged.
                        if saved.is_ok()
                            && let Some(f) = self.files.as_mut()
                        {
                            f.poll_now();
                        }
                        queue.push_front(EditorAction::Saved(saved));
                    }
                    Effect::ScanTextures(dir) => {
                        queue.push_front(EditorAction::TexturesFound(export::list_textures(&dir)))
                    }
                    Effect::ReadEffectFile(path) => {
                        let text = export::read_file(&path);
                        queue.push_front(EditorAction::FileText { path, text });
                    }
                    Effect::Print(line) => println!("simple_effects_editor: {line}"),
                    Effect::Unregister(name) => {
                        self.registry.remove(&name);
                    }
                    other => self.fx.perform(other, model),
                }
            }
            // SFX-280: the camera moves with the node, so the effect stays framed as it was.
            self.fx.raise_camera(model::node_height(model) - height);
            if let (Some(before), Some(w)) = (before, self.watchers.as_mut()) {
                let changed = control::protocol::diff(&before, &control::protocol::snapshot(model));
                w.send(
                    source,
                    &control::protocol::event(self.frame, source, &action, changed),
                );
            }
        }
        refused
    }
}

/// The shell's one system of actions (SFX-029, SFX-037): the frame's actions (the user's
/// windows and keys) through [`model::update`] with their effects performed (files written or
/// read, the registry, the copies, the camera), then the control server's planned requests the
/// same way as the agent's, each replied to with what it changed.
#[allow(clippy::too_many_arguments)]
pub fn apply_actions(
    mut model: ResMut<Model>,
    mut actions: ResMut<Actions>,
    mut registry: ResMut<EffectRegistry>,
    mut fx: scene::EffectsShell,
    inbox: Option<ResMut<control::server::Inbox>>,
    watchers: Option<ResMut<control::server::Watchers>>,
    files: Option<ResMut<EffectFiles>>,
    frame: Option<Res<bevy::diagnostic::FrameCount>>,
    scratch: Option<ResMut<ui::UiScratch>>,
) {
    let mut scratch = scratch;
    let mut drafts = scratch.as_deref_mut().map(ui::UiScratch::drafts);
    let mut watchers = watchers;
    let mut files = files;
    let mut runner = Runner {
        registry: &mut registry,
        fx: &mut fx,
        watchers: watchers.as_deref_mut(),
        files: files.as_deref_mut(),
        frame: frame.map_or(0, |f| u64::from(f.0)),
    };
    for (action, source) in std::mem::take(&mut actions.0) {
        if source != Source::User {
            send_drafts(&mut runner, &mut model.0, drafts.as_deref_mut());
        }
        runner.run(&mut model.0, action, source);
    }
    let Some(mut inbox) = inbox else {
        return;
    };
    // SFX-288: requests held for the drafts: the drafts now, the requests next frame.
    if std::mem::take(&mut inbox.send_drafts) {
        send_drafts(&mut runner, &mut model.0, drafts.as_deref_mut());
    }
    for (plan, reply) in std::mem::take(&mut inbox.pending) {
        match plan {
            control::protocol::Plan::Apply { actions, after } => {
                // SFX-288: an undo or a redo (the only requests not held for the drafts)
                // changes the state under them.
                if let Some(d) = drafts.as_deref_mut() {
                    d.hold();
                }
                // All or none against the state as it is now: the frame's user actions and the
                // earlier requests may have changed it since the request was planned.
                if let Err(why) = control::protocol::check(&model.0, &actions) {
                    let _ = reply.send(control::protocol::error(why).to_string());
                    continue;
                }
                let before = control::protocol::snapshot(&model.0);
                let mut refused = None;
                for a in actions {
                    let r = runner.run(&mut model.0, a, Source::Agent);
                    refused = refused.or(r);
                }
                // SFX-085: each request is its own undo step (two `set`s of one path are two).
                model::update(&mut model.0, EditorAction::Commit);
                let mut v = control::protocol::reply_after(&before, &model.0, &after, refused);
                if after == control::protocol::After::Camera && v["ok"] == true {
                    v["camera"] = control::protocol::camera_json(&runner.fx.camera());
                }
                let _ = reply.send(v.to_string());
            }
            control::protocol::Plan::Step { frames } => {
                runner.run(
                    &mut model.0,
                    EditorAction::StepFrames(frames),
                    Source::Agent,
                );
                inbox.steps.push((frames, reply));
            }
            _ => {}
        }
    }
}

/// SFX-288: the windows' drafts sent before another source acts, as the user's, closed as an
/// undo step of their own; a refused one stays a draft.
fn send_drafts(
    runner: &mut Runner<'_, '_, '_>,
    model: &mut EditorState,
    drafts: Option<&mut Drafts>,
) {
    let Some(drafts) = drafts else {
        return;
    };
    let taken = drafts.take();
    if taken.is_empty() {
        return;
    }
    for (key, draft) in taken {
        if runner
            .run(model, draft.action.clone(), Source::User)
            .is_some()
        {
            drafts.restore(key, draft);
        }
    }
    model::update(model, EditorAction::Commit);
}

/// SFX-084: the effects directory's loaded, changed and failed files into the core, as
/// actions of the `file` source.
fn file_events(
    mut events: MessageReader<EffectFileEvent>,
    files: Res<EffectFiles>,
    mut actions: ResMut<Actions>,
) {
    for e in events.read() {
        let action = match e {
            EffectFileEvent::Loaded { file, def, .. } => EditorAction::FileChanged {
                path: files.path(file),
                def: Box::new((**def).clone()),
            },
            EffectFileEvent::Failed { file, error } => EditorAction::FileFailed {
                path: files.path(file),
                error: error.clone(),
            },
        };
        actions.send_from(action, Source::File);
    }
}

/// The effects directory of `config` as an asset source, its files hot reloaded (SFX-083,
/// SFX-084): added before Bevy's `AssetPlugin`; the editor registers their effects itself.
fn effect_files(app: &mut App, config: &EditorConfig) {
    // SFX-204: the textures folder as an asset source, for the floor's maps.
    floor::register_source(app, &config.textures_dir);
    if let Some(dir) = &config.effects_dir {
        let mut files = EffectFilesPlugin::new(dir).hot_reload(config.hot_reload);
        files.register = false;
        app.add_plugins(files);
    }
}

/// `--frames N`: after N frames export (with `--export`), take the screenshot (if any) and exit
/// once it is saved.
fn capture(
    mut capture: ResMut<Capture>,
    mut actions: ResMut<Actions>,
    window: Query<Entity, With<bevy::window::PrimaryWindow>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    floor: Option<Res<floor::FloorState>>,
) {
    if capture.frames == 0 {
        return;
    }
    // SFX-207: a floor still loading holds the count (at most FLOOR_HOLD frames), so the
    // capture shows it.
    if floor.is_some_and(|f| f.busy()) {
        if capture.held < FLOOR_HOLD {
            capture.held += 1;
            return;
        }
        if capture.held == FLOOR_HOLD {
            capture.held += 1;
            eprintln!("simple_effects_editor: the floor is still loading; capturing without it");
        }
    }
    capture.done += 1;
    if capture.done + 1 == capture.frames && capture.export {
        // Applied next frame, before the last one is captured.
        actions.send(EditorAction::Export);
    }
    if capture.done < capture.frames || capture.requested {
        return;
    }
    capture.requested = true;
    let Some(path) = capture.path.clone() else {
        exit.write(AppExit::Success);
        return;
    };
    let shot = match &capture.target {
        Some(target) => offscreen::Screenshot::image(target.clone()),
        None if window.single().is_ok() => offscreen::Screenshot::primary_window(),
        None => {
            eprintln!("simple_effects_editor: no window to capture");
            exit.write(AppExit::error());
            return;
        }
    };
    commands.spawn(shot).observe(
        move |captured: On<offscreen::ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
            let mut save = offscreen::save_to_disk(&path);
            save(captured);
            println!("simple_effects_editor: saved {}", path.display());
            exit.write(AppExit::Success);
        },
    );
}

/// Builds and runs the editor app from `config`: a window (or offscreen, or headless), the
/// effects plugin with the built-in effects, `register` for the app's own effects, then the
/// editor.
pub fn run(config: EditorConfig, register: impl FnOnce(&mut App)) -> AppExit {
    let mut config = config;
    if config.effects_dir_auto {
        // SFX-083: the shell gathers where it is; `default_effects_dir` decides. Real paths
        // on both sides, so a link in either does not hide that one is inside the other.
        let real = |p: &std::path::Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        let shipped = real(std::path::Path::new(bevy_simple_effects::effects::DIR));
        let cwd = std::env::current_dir()
            .map(|d| real(&d))
            .unwrap_or_default();
        config.effects_dir = crate::config::default_effects_dir(&shipped, &cwd, |p| p.is_dir());
        config.effects_dir_auto = false;
    }
    let mut app = App::new();
    effect_files(&mut app, &config);
    if config.headless {
        // No rendering: the core, the effects' simulation, the files and the control server
        // (SFX-037).
        app.add_plugins((
            MinimalPlugins.set(bevy::app::ScheduleRunnerPlugin::run_loop(
                Duration::from_secs_f64(1.0 / 60.0),
            )),
            AssetPlugin::default(),
            bevy::transform::TransformPlugin,
            bevy::input::InputPlugin,
            SimpleEffectsPlugin::headless(),
        ));
        register(&mut app);
        app.add_plugins(EditorPlugin::headless(config));
        return app.run();
    }
    if config.offscreen {
        app.add_plugins(offscreen::plugins());
    } else {
        app.add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "simple_effects editor".into(),
                resolution: WindowResolution::new(config.size.0, config.size.1),
                // SFX-035: vsync off; the editor's limiter holds the cap.
                present_mode: PresentMode::AutoNoVsync,
                ..default()
            }),
            ..default()
        }));
    }
    app.add_plugins(SimpleEffectsPlugin::default());
    // SFX-217: Avian's physics for the test body's drop.
    #[cfg(feature = "avian")]
    app.add_plugins(bevy_simple_effects::avian3d::prelude::PhysicsPlugins::default());
    register(&mut app);
    let offscreen_run = config.offscreen;
    // A controlled offscreen run without --frames lasts until quit: paced at 60 Hz of wall
    // time so it idles (its clock stays the manual 1/60 s).
    let mut pace = fps::FrameLimiter::new(
        Some(Duration::from_secs_f64(1.0 / 60.0)),
        config.frames.is_none(),
    );
    app.add_plugins(EditorPlugin::new(config));
    if offscreen_run {
        offscreen::finish(&mut app);
        loop {
            if let Err(e) = offscreen::pump(&mut app) {
                eprintln!("simple_effects_editor: {e}");
                return AppExit::error();
            }
            if let Some(exit) = app.should_exit() {
                return exit;
            }
            if pace.enabled
                && let Some(deadline) = pace.deadline(std::time::Instant::now())
            {
                fps::wait_until(deadline);
            }
        }
    } else {
        app.run()
    }
}

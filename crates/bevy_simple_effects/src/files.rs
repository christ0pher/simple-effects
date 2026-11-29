//! Effects as data files (spec `simple_effects.md` SFX-078..SFX-081): `*.effect.ron` read by
//! Bevy's asset server into an [`EffectAsset`] holding a checked definition, an effects
//! directory as an asset source of its own, the loaded effects registered under their names,
//! and the files' hot reload.
//!
//! * [`EffectLoader`] reads `*.effect.ron`: RON through `simple_effects::io` (curves and the
//!   whole definition checked, unknown fields refused), the looks' names against the app's
//!   registered looks; an error says `file:line[:col]: …` and never panics.
//! * [`EffectFilesPlugin`] (added **before** `DefaultPlugins`, as asset sources must be) makes a
//!   directory the asset source `effects://` and loads every `*.effect.ron` in it at start.
//!   Each loaded or reloaded file goes into the [`EffectRegistry`] under
//!   its effect's name (unless [`EffectFilesPlugin::register`] is off) and is announced as an
//!   [`EffectFileEvent`]; a running effect of that name takes the new definition through the
//!   live swap (SFX-026), keeping its particles when the layout is the same.
//! * Hot reload: with [`EffectFilesPlugin::hot_reload`] the directory is polled
//!   ([`EffectFilesPlugin::poll`], by the files' contents) and a changed file is reloaded
//!   through `AssetServer::reload`, a new file loaded. Bevy's own watcher (its `file_watcher`
//!   cargo feature, this crate's `file_watcher` feature) reloads the same way; the poll is a
//!   setting instead so a workspace need not switch Bevy's feature on for every app it builds.

use crate::EffectRegistry;
use bevy::asset::io::{AssetSourceBuilder, Reader};
use bevy::asset::{AssetLoader, AssetPath, LoadContext};
use bevy::prelude::*;
use simple_effects::{EffectDef, io};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

/// The asset source of [`EffectFilesPlugin`]'s directory: `effects://NAME.effect.ron`.
pub const EFFECTS_SOURCE: &str = "effects";
/// An effect file's extension.
pub const EXTENSION: &str = "effect.ron";

/// A loaded effect file: its definition, checked (SFX-078).
#[derive(Asset, TypePath, Debug, Clone)]
pub struct EffectAsset {
    pub def: Arc<EffectDef>,
}

/// Why an effect file did not load: `file:line[:col]: message` lines (SFX-078).
#[derive(Debug, Clone, PartialEq)]
pub struct EffectLoadError(pub String);

impl std::fmt::Display for EffectLoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for EffectLoadError {}

/// The look names an app has registered (the registry's materials with their aliases), shared
/// with the loader so a file's looks are checked against them (SFX-076).
#[derive(Debug, Clone, Default)]
pub struct KnownLooks(Arc<RwLock<BTreeSet<String>>>);

impl KnownLooks {
    pub fn insert(&self, name: &str) {
        if let Ok(mut set) = self.0.write() {
            set.insert(name.to_string());
        }
    }

    /// The names in name order.
    pub fn list(&self) -> Vec<String> {
        self.0
            .read()
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default()
    }
}

/// An effect file's text as a checked definition, or the error lines naming `file` (SFX-078).
/// What the loader, the built-in presets and the editor all read files with.
pub fn parse_effect(file: &str, text: &str, looks: &[String]) -> Result<EffectDef, String> {
    let known: Vec<&str> = looks.iter().map(String::as_str).collect();
    io::from_ron_with_looks(text, &known).map_err(|e| io::report(file, text, &e))
}

/// Reads `*.effect.ron` into an [`EffectAsset`] (SFX-078).
#[derive(TypePath)]
pub struct EffectLoader {
    looks: KnownLooks,
    /// The directory of the `effects://` source, to name files by their path on disk.
    dir: Option<PathBuf>,
}

impl EffectLoader {
    pub fn new(looks: KnownLooks, dir: Option<PathBuf>) -> Self {
        EffectLoader { looks, dir }
    }
}

impl AssetLoader for EffectLoader {
    type Asset = EffectAsset;
    type Settings = ();
    type Error = EffectLoadError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        load_context: &mut LoadContext<'_>,
    ) -> Result<EffectAsset, EffectLoadError> {
        let path = load_context.path().clone();
        let file = match (&self.dir, path.source().as_str()) {
            (Some(dir), Some(EFFECTS_SOURCE)) => dir.join(path.path()).display().to_string(),
            _ => path.to_string(),
        };
        let mut bytes = Vec::new();
        reader
            .read_to_end(&mut bytes)
            .await
            .map_err(|e| EffectLoadError(format!("{file}: {e}")))?;
        let text = String::from_utf8(bytes)
            .map_err(|e| EffectLoadError(format!("{file}: not UTF-8 text ({e})")))?;
        parse_effect(&file, &text, &self.looks.list())
            .map(|def| EffectAsset { def: Arc::new(def) })
            .map_err(EffectLoadError)
    }

    fn extensions(&self) -> &[&str] {
        &[EXTENSION]
    }
}

/// An effects directory as the asset source `effects://` (SFX-079): add it **before**
/// `DefaultPlugins` (Bevy builds its asset sources when its `AssetPlugin` is added; added after,
/// it panics), then
/// [`SimpleEffectsPlugin`](crate::SimpleEffectsPlugin) loads every `*.effect.ron` in it.
#[derive(Debug, Clone)]
pub struct EffectFilesPlugin {
    pub dir: PathBuf,
    /// Reload a file when it changes and load new ones (SFX-080).
    pub hot_reload: bool,
    /// How often the directory is looked at with `hot_reload`.
    pub poll: Duration,
    /// Put each loaded file into the registry under its effect's name. Off, the app takes
    /// them from [`EffectFileEvent`]s itself (the editor does, to keep unsaved edits).
    pub register: bool,
}

impl EffectFilesPlugin {
    /// `dir` with hot reload off, registering what it loads.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        EffectFilesPlugin {
            dir: dir.into(),
            hot_reload: false,
            poll: Duration::from_millis(250),
            register: true,
        }
    }

    pub fn hot_reload(mut self, on: bool) -> Self {
        self.hot_reload = on;
        self
    }
}

impl Plugin for EffectFilesPlugin {
    fn build(&self, app: &mut App) {
        // Bevy only logs a source registered too late, and every file would then fail to load:
        // a programming error, so it stops here.
        assert!(
            app.world().get_resource::<AssetServer>().is_none(),
            "bevy_simple_effects: add EffectFilesPlugin before DefaultPlugins (its asset source \
             must exist before the AssetPlugin)"
        );
        // Absolute: Bevy resolves a relative source path against the executable's directory
        // (or CARGO_MANIFEST_DIR), the scan against the working directory.
        let abs = std::path::absolute(&self.dir).unwrap_or_else(|_| self.dir.clone());
        let dir = abs.display().to_string();
        app.register_asset_source(
            EFFECTS_SOURCE,
            AssetSourceBuilder::platform_default(&dir, None),
        );
        app.insert_resource(EffectFiles {
            dir: abs,
            hot_reload: self.hot_reload,
            poll: self.poll,
            register: self.register,
            watched: BTreeMap::new(),
            effects: BTreeMap::new(),
            last_poll: None,
            poll_now: true,
        });
    }
}

/// One watched file.
#[derive(Debug, Clone)]
struct Watched {
    handle: Handle<EffectAsset>,
    /// A hash of its contents when last looked at.
    stamp: Option<u64>,
}

/// The effects directory's files (SFX-079, SFX-080): set by [`EffectFilesPlugin`].
#[derive(Resource, Debug)]
pub struct EffectFiles {
    pub dir: PathBuf,
    pub hot_reload: bool,
    pub poll: Duration,
    pub register: bool,
    watched: BTreeMap<String, Watched>,
    /// Each loaded effect's file, by the effect's name.
    effects: BTreeMap<String, String>,
    last_poll: Option<Instant>,
    poll_now: bool,
}

impl EffectFiles {
    /// The files found so far (names in the directory), in name order.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.watched.keys().map(String::as_str)
    }

    /// A file's handle.
    pub fn handle(&self, file: &str) -> Option<&Handle<EffectAsset>> {
        self.watched.get(file).map(|w| &w.handle)
    }

    /// The file an effect was loaded from, by the effect's name.
    pub fn file_of(&self, effect: &str) -> Option<&str> {
        self.effects.get(effect).map(String::as_str)
    }

    /// A file's path on disk.
    pub fn path(&self, file: &str) -> PathBuf {
        self.dir.join(file)
    }

    /// The `effects://` asset path of a file.
    pub fn asset_path(file: &str) -> AssetPath<'static> {
        AssetPath::from(format!("{EFFECTS_SOURCE}://{file}"))
    }

    /// Look at the directory on the next frame, whatever the poll interval (a file was just
    /// written).
    pub fn poll_now(&mut self) {
        self.poll_now = true;
    }
}

/// What happened to an effect file (SFX-079, SFX-080).
#[derive(Message, Debug, Clone)]
pub enum EffectFileEvent {
    /// Loaded (`reload: false`) or reloaded after a change.
    Loaded {
        /// The file's name in the directory (or its asset path elsewhere).
        file: String,
        def: Arc<EffectDef>,
        reload: bool,
    },
    /// It did not load (the running effect keeps its definition): the loader's error lines.
    Failed { file: String, error: String },
}

/// Adds the asset type, its loader and, with an [`EffectFiles`] directory, the scan, the poll
/// and the registration (called by `SimpleEffectsPlugin` when the app has an asset server).
pub(crate) fn build(app: &mut App) {
    let looks = app.world().resource::<EffectRegistry>().known_looks();
    let dir = app
        .world()
        .get_resource::<EffectFiles>()
        .map(|f| f.dir.clone());
    app.init_asset::<EffectAsset>()
        .register_asset_loader(EffectLoader::new(looks, dir))
        .add_message::<EffectFileEvent>()
        .add_systems(
            PostUpdate,
            announce_loaded
                .before(crate::refresh_effects)
                .in_set(crate::SimpleEffectsSystems::Update),
        );
    if app.world().contains_resource::<EffectFiles>() {
        app.add_systems(PreUpdate, scan_effect_files);
    }
}

/// A file's contents as a stamp; none when it cannot be read.
fn stamp(path: &Path) -> Option<u64> {
    let bytes = std::fs::read(path).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut h);
    Some(h.finish())
}

/// SFX-079, SFX-080: the directory's `*.effect.ron` loaded at the first frame; with hot reload,
/// every [`EffectFiles::poll`] a changed one reloaded and a new one loaded.
fn scan_effect_files(server: Res<AssetServer>, mut files: ResMut<EffectFiles>) {
    let now = Instant::now();
    let due = files.poll_now
        || files
            .last_poll
            .is_none_or(|t| files.hot_reload && now.duration_since(t) >= files.poll);
    if !due {
        return;
    }
    files.last_poll = Some(now);
    files.poll_now = false;
    let mut names: Vec<String> = std::fs::read_dir(&files.dir)
        .map(|d| {
            d.filter_map(|e| e.ok())
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| n.ends_with(&format!(".{EXTENSION}")))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    for name in names {
        let stamp = stamp(&files.path(&name));
        match files.watched.get_mut(&name) {
            None => {
                let handle = server.load(EffectFiles::asset_path(&name));
                files.watched.insert(name, Watched { handle, stamp });
            }
            Some(w) if w.stamp != stamp => {
                w.stamp = stamp;
                server.reload(EffectFiles::asset_path(&name));
            }
            Some(_) => {}
        }
    }
}

/// A file's name in the effects directory (its path under `effects://`), or its asset path
/// elsewhere.
fn file_name(path: &AssetPath) -> String {
    match path.source().as_str() {
        Some(EFFECTS_SOURCE) => path.path().display().to_string(),
        _ => path.to_string(),
    }
}

/// SFX-079: each loaded or reloaded effect file into the registry under its name (when the
/// files register) and announced; a file that failed announced with its error.
#[allow(clippy::too_many_arguments)]
fn announce_loaded(
    mut events: MessageReader<AssetEvent<EffectAsset>>,
    mut failed: MessageReader<bevy::asset::AssetLoadFailedEvent<EffectAsset>>,
    assets: Res<Assets<EffectAsset>>,
    server: Res<AssetServer>,
    files: Option<ResMut<EffectFiles>>,
    mut registry: ResMut<EffectRegistry>,
    mut out: MessageWriter<EffectFileEvent>,
) {
    let mut files = files;
    for event in events.read() {
        let (id, reload) = match *event {
            AssetEvent::Added { id } => (id, false),
            AssetEvent::Modified { id } => (id, true),
            _ => continue,
        };
        let Some(asset) = assets.get(id) else {
            continue;
        };
        let file = server
            .get_path(id)
            .map(|p| file_name(&p))
            .unwrap_or_default();
        let register = files.as_ref().is_none_or(|f| f.register);
        if let Some(f) = files.as_mut() {
            f.effects.insert(asset.def.name.clone(), file.clone());
        }
        if register {
            registry.insert_shared(asset.def.clone());
        }
        out.write(EffectFileEvent::Loaded {
            file,
            def: asset.def.clone(),
            reload,
        });
    }
    for e in failed.read() {
        let file = file_name(&e.path);
        let error = e.error.to_string();
        warn!("bevy_simple_effects: {error}");
        out.write(EffectFileEvent::Failed { file, error });
    }
}

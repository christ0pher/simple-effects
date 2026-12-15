//! The editor's functional core: its state as plain data, every user operation as an
//! [`EditorAction`], and [`update`], which applies an action to the state and returns the
//! [`Effect`]s the shell must perform (write files, swap a definition into the running effect,
//! apply camera settings, spawn copies…). No egui, no Bevy ECS, no I/O: the shell (`ui`,
//! `scene` and the plugin's systems) reads the state to draw it, sends actions, and performs the
//! effects. Undo and redo keep a stack of definitions.

use crate::config::{
    Aa, EditorConfig, FloorConfig, FpsCap, Motion, ProbeConfig, RenderConfig, SceneView, TONEMAPS,
};
use bevy_simple_effects::simple_effects::glam::{Vec3, Vec4};
use bevy_simple_effects::simple_effects::param::{self, PropMut};
use bevy_simple_effects::simple_effects::quick;
use bevy_simple_effects::simple_effects::{
    Control, ControlKind, Curve, EffectDef, Input, Interp, Key, Lerp, Loop, LoopSide, MAX_PARAMS,
    MAX_TARGETS, Prop, Quick, TangentPreset, TangentSide, codegen, io,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

mod authoring;
pub mod body;
pub mod drafts;
pub mod floor;
pub use authoring::{
    CameraPlace, FOV_RANGE, KeySpec, MeshKey, TEXTS, camera_problem, control_index,
    emitter_name_problem, ron, text,
};

/// The most undo steps kept.
pub const UNDO_DEPTH: usize = 256;

/// What the curve editor has selected.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CurveSelection {
    /// The property's path (`core.color`, `lights[0].intensity`, …).
    pub path: Option<String>,
    /// The inner curve of a curve of curves.
    pub inner: usize,
    /// The selected key.
    pub key: Option<usize>,
}

/// The editor's state.
#[derive(Debug, Clone, PartialEq)]
pub struct EditorState {
    /// The effects as the app runs them now (registered, loaded or edited), by name.
    pub library: BTreeMap<String, EffectDef>,
    /// The effects as first registered or loaded, for revert.
    pub originals: BTreeMap<String, EffectDef>,
    /// The library's names in name order.
    pub names: Vec<String>,
    pub effect: usize,
    /// The selected effect's definition as edited.
    pub working: EffectDef,
    /// Edited since it was selected, loaded or last exported.
    pub dirty: bool,
    pub emitter: Option<usize>,
    /// The parameter last set (the panel highlights it).
    pub param: Option<String>,
    pub curve: CurveSelection,
    pub show_curve: bool,
    pub ui: bool,
    pub intensity: f32,
    pub lod: f32,
    pub params: [f32; MAX_PARAMS],
    /// The preview point of each target (SFX-240), in the world; none: not given.
    pub targets: [Option<[f32; 3]>; MAX_TARGETS],
    /// Whether the copies run their variants of the effect's spreads (SFX-277); off: `exact`.
    pub variance: bool,
    /// The view setting `lift` (SFX-280): how high above the scene's floor the preview node
    /// stands for the session; none (`auto`, the default): the effect's own
    /// `preview_height`. Read the height in use through [`lift`] and [`node_height`].
    pub lift: Option<f32>,
    pub time_scale: f32,
    pub paused: bool,
    /// Frames left for a step, plus one (the shell counts it down).
    pub step: u32,
    pub seed: u64,
    pub motion: Motion,
    pub scene: SceneView,
    pub light: bool,
    pub light_scale: f32,
    pub render: RenderConfig,
    pub copies: u32,
    /// The window's frame-rate cap (SFX-035).
    pub fps: FpsCap,
    /// The lit scene's reflection probe (SFX-036).
    pub probe: ProbeConfig,
    /// The lit scenes' floor (SFX-207): its texture set's name is one of `texture_sets` once
    /// the folder is listed (a start `--floor` waits for that).
    pub floor: FloorConfig,
    /// The folder of texture sets (SFX-204).
    pub textures_dir: PathBuf,
    /// × the scenes' ambient and sky light (SFX-208).
    pub ambient: f32,
    /// × the lit scenes' lamp and sun (SFX-208).
    pub lamp: f32,
    /// The test body moving through the effect (SFX-217).
    pub body: crate::config::BodyConfig,
    /// The sets found there at the last listing.
    pub texture_sets: Vec<floor::TextureSet>,
    /// Whether the folder has been listed.
    pub textures_listed: bool,
    /// Show the parameters' descriptions inline (SFX-032).
    pub show_docs: bool,
    /// The dock shows the full parameter tree; off (the default) it shows the Simple
    /// panel: the named controls, the modifiers and the per-emitter ones (SFX-071).
    pub advanced: bool,
    /// Draw the effect's lights as gizmos: place, radius or cone, range (SFX-048).
    pub light_debug: bool,
    /// Draw the emitters' shapes and the fields' influence as gizmos (SFX-097).
    pub shape_debug: bool,
    /// Show the Particles window: the selected emitter's particles as a spreadsheet (SFX-138).
    pub show_particles: bool,
    /// The dock's shown tab (SFX-161).
    pub dock_tab: DockTab,
    /// The emitter whose row the pointer is over, shown in the view (SFX-162): view state, not
    /// an edit; read it through [`hovered_emitter`].
    pub hovered: Option<usize>,
    pub export_dir: PathBuf,
    pub load_paths: Vec<PathBuf>,
    /// The effects directory the editor opens and saves files in (SFX-083); none without one.
    pub effects_dir: Option<PathBuf>,
    /// Whether outside edits of the files show live (SFX-084).
    pub hot_reload: bool,
    /// Whether the directory is the shipped presets' (a save keeps a backup first).
    pub shipped: bool,
    /// Each effect's file, by the effect's name (the directory's files and loaded ones).
    pub files: BTreeMap<String, PathBuf>,
    /// Every file of the directory seen, loaded or not (a save-as never overwrites one).
    pub dir_files: std::collections::BTreeSet<PathBuf>,
    /// The app's look names (its registered materials), files are checked against (SFX-076).
    pub looks: Vec<String>,
    /// The shown effect's file as it changed outside while it had unsaved edits: `Reload`
    /// takes it, `KeepEdits` drops it (SFX-084).
    pub pending: Option<EffectDef>,
    /// The file whose failure to load the message shows (SFX-084): its next good load says so.
    pub failed_file: Option<PathBuf>,
    /// The last export, load or error.
    pub message: String,
    /// Why the last [`update`] refused its action (nothing changed), if it did.
    pub refused: Option<String>,
    undo: Vec<(String, EffectDef)>,
    redo: Vec<EffectDef>,
}

/// What the shell does for the core.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Put this definition into the registry (the running effect takes it, SFX-026).
    Register(EffectDef),
    /// Re-insert the effect on every copy: this name, seeds from this one up.
    Rebuild { name: String, seed: u64 },
    /// Apply the render settings to the camera.
    ApplyRender(RenderConfig),
    /// Apply the view, the effect's light settings and the reflection probe (on copy 0, in the
    /// lit scene, when `probe.on`).
    ApplyScene {
        view: SceneView,
        light: bool,
        light_scale: f32,
        probe: ProbeConfig,
    },
    /// Hold the window to this frame rate (SFX-035).
    ApplyFps(FpsCap),
    /// List the textures folder and send its files back as [`EditorAction::TexturesFound`]
    /// (SFX-204).
    ScanTextures(PathBuf),
    /// Show this floor in the lit scenes: the set's maps on an uneven floor, or (no set) their
    /// flat floors (SFX-207).
    ApplyFloor {
        set: Option<floor::TextureSet>,
        tile: f32,
        relief: f32,
    },
    /// Show this many copies of the effect.
    SetCopies(u32),
    /// Read these files and send their texts back as [`EditorAction::Loaded`].
    ReadFiles(Vec<PathBuf>),
    /// Write these texts and send the outcome back as [`EditorAction::Wrote`].
    WriteFiles(Vec<(PathBuf, String)>),
    /// Save an effect's file (SFX-083): copy the file to `backup` first when it has one (a
    /// shipped preset), refuse to overwrite with `create` (a save-as), write `text`, tell the
    /// effects directory to look, and send the outcome back as [`EditorAction::Saved`].
    SaveFile {
        path: PathBuf,
        text: String,
        backup: Option<PathBuf>,
        create: bool,
    },
    /// Read an effect's file again and send its text back as [`EditorAction::FileText`].
    ReadEffectFile(PathBuf),
    /// Print a line for the user.
    Print(String),
    /// Take this effect out of the registry (a renamed effect's old name, SFX-104).
    Unregister(String),
    /// Follow an emitter's rename, copy or removal in the copies' emitter meshes (SFX-103).
    MeshKey(MeshKey),
    /// Place the camera (SFX-108).
    PlaceCamera(CameraPlace),
    /// Show every copy as it is this many seconds after its start, played at the fixed step
    /// from its definition and seed (SFX-140).
    Seek(f32),
}

/// One edit of a property's curve by its path, leaving the curve editor's selection alone
/// (SFX-037: the control's `curve` command).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurveEdit {
    /// A key at `t` on the curve (its value there), then set to `value` when given.
    Add {
        t: f32,
        value: Option<Vec<f32>>,
    },
    /// Key `key` to `t` and these component values (fewer keep the rest).
    Move {
        key: usize,
        t: f32,
        value: Vec<f32>,
    },
    Remove {
        key: usize,
    },
    Interp {
        key: usize,
        interp: Interp,
    },
    /// Key `key`'s tangent on `side` from a handle at the offset `(dt, dv)` from the key
    /// (SFX-053): slope `dv / dt` per component (fewer components keep the rest), Bézier
    /// weight `|dt|` over the segment's length.
    Tangent {
        key: usize,
        side: TangentSide,
        dt: f32,
        dv: Vec<f32>,
    },
    /// Key `key`'s (every key's for `None`) tangents from a preset (SFX-053).
    Tangents {
        key: Option<usize>,
        preset: TangentPreset,
    },
    /// The loop mode on `side` (SFX-052).
    Loop {
        side: LoopSide,
        mode: Loop,
    },
    /// Every key at once (SFX-106), the loops and the table kept; a constant becomes a curve
    /// over its property's default input first. With `life` (a named ramp or shape, SFX-312)
    /// the curve is over the particle's life whatever it was over, its keys without an
    /// interpolation linear and both its loops `clamp`.
    Set {
        keys: Vec<KeySpec>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        life: bool,
    },
}

/// A user operation, or a result the shell hands back. Its JSON form (serde, externally
/// tagged, snake case: `"toggle_pause"`, `{"set_intensity":0.5}`,
/// `{"set_param":{"path":"core.rate","value":300}}`) is what the control's `act` takes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditorAction {
    /// Sets a parameter of the working definition by its path (SFX-023).
    SetParam {
        path: String,
        value: f32,
    },
    /// Adds a key on the selected property's curve at `t` (its value there).
    AddKey {
        t: f32,
    },
    /// Moves key `key` of the selected curve to `t` with these component values (fewer
    /// components keep the rest).
    MoveKey {
        key: usize,
        t: f32,
        value: Vec<f32>,
    },
    DeleteKey {
        key: usize,
    },
    SetInterp {
        key: usize,
        interp: Interp,
    },
    /// A colour key from the picker: linear RGB in `0..=1`, an HDR multiplier and the alpha.
    PickColor {
        key: usize,
        rgb: [f32; 3],
        hdr: f32,
        alpha: f32,
    },
    /// A curve of curves: adds a copy of the selected inner curve at the outer key `at`.
    AddInnerCurve {
        at: f32,
    },
    RemoveInnerCurve,
    /// Moves the selected inner curve's outer key, keeping them sorted.
    MoveInnerCurve {
        at: f32,
    },
    SelectEffect(usize),
    NextEffect,
    SelectEmitter(Option<usize>),
    SelectCurve(Option<String>),
    SelectInner(usize),
    SelectKey(Option<usize>),
    SetIntensity(f32),
    SetLod(f32),
    SetInput {
        k: usize,
        value: f32,
    },
    /// The preview point of target `k` (SFX-240), or none; refused for a `k` that is no target
    /// or a point that is not finite.
    SetTarget {
        k: usize,
        point: Option<[f32; 3]>,
    },
    /// The copies' variance on (their variants) or off (`exact`, the authored centre) (SFX-277):
    /// a view setting.
    SetVariance(bool),
    /// The view setting `lift` (SFX-280): the preview node this high above the scene's floor,
    /// or none (`auto`: the effect's own `preview_height`); refused for a height that is
    /// negative or not finite. A view setting: not in the file, not on the undo stack.
    SetLift(Option<f32>),
    SetTimeScale(f32),
    TogglePause,
    Step,
    Restart,
    NextSeed,
    NextMotion,
    ToggleUi,
    ToggleCurveEditor,
    SetScene(SceneView),
    ToggleScene,
    SetLight(bool),
    ToggleLight,
    SetLightScale(f32),
    SetRender(RenderConfig),
    ToggleBloom,
    NextTonemap,
    NextAa,
    SetCopies(u32),
    Export,
    /// Writes the outcome of an export.
    Wrote(Result<Vec<PathBuf>, String>),
    /// Reads the `load_paths` (or these).
    Load(Option<Vec<PathBuf>>),
    /// The texts of the files read for a load.
    Loaded(Vec<(PathBuf, Result<String, String>)>),
    Revert,
    Undo,
    Redo,
    /// Every setting the shell applies, as effects (the first frame, after a load).
    Refresh,
    /// Selects the emitter by name (`--emitter` after `--load`: the loaded effect's).
    SelectEmitterNamed(String),
    /// Runs `n` frames, then pauses.
    StepFrames(u32),
    SetPaused(bool),
    /// The effect shown as it is this many seconds after its start, paused (SFX-140).
    Seek(f32),
    SetMotion(Motion),
    SetUi(bool),
    SetFps(FpsCap),
    SetProbe(ProbeConfig),
    ToggleProbe,
    /// The lit scenes' floor (SFX-207); refused for a set the folder does not have.
    SetFloor(FloorConfig),
    /// List the textures folder again (SFX-207).
    RescanTextures,
    /// × the scenes' ambient and sky light (SFX-208).
    SetAmbient(f32),
    /// × the lit scenes' lamp and sun (SFX-208).
    SetLamp(f32),
    /// The test body (SFX-217); refused out of range or `drop` without Avian.
    SetBody(crate::config::BodyConfig),
    /// The textures folder's files (relative to it), or why it could not be listed.
    TexturesFound(Result<Vec<PathBuf>, String>),
    /// The shown set's maps failed to load or prepare: the flat floors again, and why
    /// (SFX-207).
    FloorFailed(String),
    /// The probe's refresh of its whole cube on a start or a burst on or off (SFX-101).
    ToggleProbeRefreshOnBurst,
    ToggleDocs,
    SetShowDocs(bool),
    /// The light overlay on or off (SFX-048).
    SetLightDebug(bool),
    ToggleLightDebug,
    /// The shape and field overlay on or off (SFX-097).
    SetShapeDebug(bool),
    ToggleShapeDebug,
    /// The Particles window shown or not (SFX-138).
    SetParticles(bool),
    ToggleParticles,
    /// The dock's tab (SFX-161).
    SetDockTab(DockTab),
    /// The emitter whose row the pointer is over, or none (SFX-162): no undo step.
    HoverEmitter(Option<usize>),
    SetExportDir(PathBuf),
    /// Edits the curve of the property at `path` (inner curve `inner` of a curve of curves).
    EditCurve {
        path: String,
        inner: usize,
        edit: CurveEdit,
    },
    /// Sets several parameters at once, all or none, as one undo step (a colour's three
    /// components; SFX-071).
    SetParams(Vec<(String, f32)>),
    /// Puts a simple control back to its default: a modifier (`effect.quick.size`,
    /// `core.quick.color`: its colour and strength) or a named control (`control.length`)
    /// (SFX-071).
    ResetParam(String),
    /// Every modifier neutral and every named control at its default, one undo step (SFX-071).
    ResetQuick,
    /// Ends the edit being merged (a drag ended): the next edit is its own undo step (SFX-071).
    Commit,
    /// These actions in order as one undo step (SFX-316), all or none: every one must be an
    /// edit of the shown effect ([`EditorAction::is_edit`]); the first refused one refuses the
    /// group and leaves the state as it was. A group that ends where it started leaves the undo
    /// and redo steps as they were.
    Group(Vec<EditorAction>),
    /// Writes the shown effect back to its file (SFX-083).
    Save,
    /// Writes the shown effect as a new file `NAME.effect.ron` of the effects directory, as a
    /// new effect `NAME`, and shows it (SFX-083).
    SaveAs(String),
    /// The outcome of a save (a result the shell hands back).
    Saved(Result<PathBuf, String>),
    /// Shows an effect by name, or the effect of a file (of the directory by its name, or any
    /// path, loaded as `Load` does) (SFX-085).
    Open(String),
    /// The shown effect's file: the outside version waiting (`pending`), else read again; its
    /// edits are replaced (an undo step) (SFX-084).
    Reload,
    /// Drops a waiting outside version: the edits stay, a save overwrites the file (SFX-084).
    KeepEdits,
    /// A file of the effects directory was loaded or changed outside (a result the shell hands
    /// back from the asset server): its effect, checked (SFX-084).
    FileChanged {
        path: PathBuf,
        def: Box<EffectDef>,
    },
    /// A file of the effects directory did not load (a result the shell hands back).
    FileFailed {
        path: PathBuf,
        error: String,
    },
    /// A file's text read for a `Reload` (a result the shell hands back).
    FileText {
        path: PathBuf,
        text: Result<String, String>,
    },
    /// The dock's full parameter tree (on) or the Simple controls (off).
    SetAdvanced(bool),
    ToggleAdvanced,
    /// Recolours every key of the colour property at `path` (all its inner curves; with
    /// `all_emitters` every emitter's colour) to `rgb`'s hue at each key's peak, alpha kept
    /// (SFX-068).
    RecolorCurve {
        path: String,
        rgb: [f32; 3],
        #[serde(default)]
        all_emitters: bool,
    },
    /// Key `key` of inner curve `inner` of the curve of curves at `path` onto every other inner
    /// curve: its value on their key at the same time, or a new key there (SFX-068).
    KeyToInnerCurves {
        path: String,
        inner: usize,
        key: usize,
    },
    /// Emitter `NAME` alone on, or every emitter on when it is alone already (SFX-102).
    SoloEmitter(String),
    /// A new emitter `name`, from `template` (`EMITTER` of the shown effect or
    /// `EFFECT/EMITTER`; `EmitterDef::new`'s defaults without), at `at` (the end without)
    /// (SFX-103).
    AddEmitter {
        name: String,
        #[serde(default)]
        template: Option<String>,
        #[serde(default)]
        at: Option<usize>,
    },
    /// Emitter `from` renamed `to`, with its control targets (SFX-103).
    RenameEmitter {
        from: String,
        to: String,
    },
    /// The emitter removed with the light layers following it and the control targets on it
    /// (SFX-103).
    RemoveEmitter(String),
    /// Emitter `name` to index `to` (SFX-103).
    MoveEmitter {
        name: String,
        to: usize,
    },
    /// A text: `effect.name` (renames the effect), `effect.description`, `effect.provenance` or
    /// `<emitter>.description` (SFX-104).
    SetText {
        path: String,
        text: String,
    },
    /// A new effect `NAME` with one default emitter, shown (and a new file with an effects
    /// directory) (SFX-104).
    NewEffect(String),
    /// A named control added (SFX-105).
    AddControl(Control),
    /// The named control `name` replaced (SFX-105).
    SetControl {
        name: String,
        control: Control,
    },
    /// The named control removed (SFX-105).
    RemoveControl(String),
    /// The property at `from` copied onto the one at `to` (SFX-106).
    CopyCurve {
        from: String,
        to: String,
    },
    /// RON applied, all or none: the whole effect, or with `emitter` that emitter (SFX-107).
    ApplyRon {
        #[serde(default)]
        emitter: Option<String>,
        text: String,
    },
    /// The camera placed (SFX-108).
    SetCamera(CameraPlace),
}

impl EditorAction {
    /// Whether this is an edit of the shown effect (its definition, or which of its parts is
    /// selected), the only actions a [`EditorAction::Group`] takes (SFX-316): not a change of
    /// effect, file, undo, view or playback.
    pub fn is_edit(&self) -> bool {
        use EditorAction as A;
        match self {
            A::SetParam { .. }
            | A::AddKey { .. }
            | A::MoveKey { .. }
            | A::DeleteKey { .. }
            | A::SetInterp { .. }
            | A::PickColor { .. }
            | A::AddInnerCurve { .. }
            | A::RemoveInnerCurve
            | A::MoveInnerCurve { .. }
            | A::EditCurve { .. }
            | A::SetParams(_)
            | A::ResetParam(_)
            | A::ResetQuick
            | A::Commit
            | A::RecolorCurve { .. }
            | A::KeyToInnerCurves { .. }
            | A::AddEmitter { .. }
            | A::RenameEmitter { .. }
            | A::RemoveEmitter(_)
            | A::MoveEmitter { .. }
            | A::SetText { .. }
            | A::AddControl(_)
            | A::SetControl { .. }
            | A::RemoveControl(_)
            | A::CopyCurve { .. }
            | A::ApplyRon { .. }
            | A::SelectEmitter(_)
            | A::SelectEmitterNamed(_)
            | A::SelectCurve(_)
            | A::SelectInner(_)
            | A::SelectKey(_) => true,
            A::Group(actions) => actions.iter().all(EditorAction::is_edit),
            _ => false,
        }
    }

    /// The action's name, for a refusal (`SelectEffect`, `Undo`, …).
    pub fn name(&self) -> String {
        let d = format!("{self:?}");
        d.split(|c: char| !c.is_alphanumeric())
            .next()
            .unwrap_or("")
            .to_string()
    }
}

impl EditorState {
    /// The state for `config` over the app's registered effects; shows `config.effect` (or the
    /// first).
    pub fn new(config: &EditorConfig, library: BTreeMap<String, EffectDef>) -> Self {
        let names: Vec<String> = library.keys().cloned().collect();
        let effect = config
            .effect
            .as_ref()
            .and_then(|n| names.iter().position(|m| m == n))
            .unwrap_or(0);
        let working = names
            .get(effect)
            .and_then(|n| library.get(n))
            .cloned()
            .unwrap_or_else(|| EffectDef::new(""));
        EditorState {
            originals: library.clone(),
            library,
            names,
            effect,
            emitter: config
                .emitter
                .as_ref()
                .and_then(|n| working.emitters.iter().position(|e| &e.name == n)),
            curve: CurveSelection {
                path: config.curve.clone(),
                inner: config.curve.as_deref().map_or(0, |p| {
                    auto_inner(&working, p, config.intensity, config.lod, &config.params)
                }),
                key: None,
            },
            working,
            dirty: false,
            param: None,
            show_curve: config.curve.is_some(),
            ui: config.ui,
            intensity: finite_or(config.intensity, 1.0).clamp(0.0, 1.0),
            lod: finite_or(config.lod, 1.0).clamp(0.0, 1.0),
            params: config.params.map(|p| finite_or(p, 0.0)),
            targets: [None; MAX_TARGETS],
            variance: true,
            lift: None,
            time_scale: 1.0,
            paused: false,
            step: 0,
            seed: config.seed,
            motion: config.motion,
            scene: config.scene,
            light: config.light,
            light_scale: config.light_scale,
            render: config.render.clone(),
            copies: config.copies.clamp(1, 1024),
            fps: config.fps,
            probe: config.probe.sanitized(&ProbeConfig::default()),
            floor: config.floor.clone(),
            textures_dir: config.textures_dir.clone(),
            ambient: config.ambient,
            lamp: config.lamp,
            body: config.body,
            texture_sets: Vec::new(),
            textures_listed: false,
            show_docs: config.docs,
            advanced: config.advanced,
            light_debug: config.light_debug,
            shape_debug: config.shape_debug,
            show_particles: config.particles,
            dock_tab: DockTab::Emitters,
            hovered: None,
            export_dir: config.export_dir.clone(),
            load_paths: config.load.clone(),
            effects_dir: config.effects_dir.clone(),
            hot_reload: config.hot_reload,
            shipped: false,
            files: BTreeMap::new(),
            dir_files: Default::default(),
            looks: Vec::new(),
            pending: None,
            failed_file: None,
            message: String::new(),
            refused: None,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Undo steps kept.
    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    /// Redo steps kept.
    pub fn redo_depth(&self) -> usize {
        self.redo.len()
    }

    /// Whether the last edit is still open to merging (a drag going on): what a
    /// [`EditorAction::Commit`] would close.
    pub fn merging(&self) -> bool {
        self.redo.is_empty() && self.undo.last().is_some_and(|(t, _)| !t.is_empty())
    }

    /// Keeps the working definition for undo before an edit tagged `tag`; consecutive edits
    /// with one tag (a drag) are one step. An edit after an undo is always a new step and drops
    /// the redo steps, whatever its tag.
    fn remember(&mut self, tag: &str) {
        let merge = self.redo.is_empty() && self.undo.last().is_some_and(|(t, _)| t == tag);
        self.redo.clear();
        if merge {
            return;
        }
        self.undo.push((tag.to_string(), self.working.clone()));
        if self.undo.len() > UNDO_DEPTH {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// The curve editor's selection within the working definition: the inner curve one of the
    /// selected curve of curves' (0 for another property), the key one of that curve's or
    /// none. The editor draws the selection it holds, so an undo that removes the selected
    /// inner curve or key must not leave edits going where nothing is shown.
    fn fit_curve(&mut self) {
        if self
            .emitter
            .is_some_and(|e| e >= self.working.emitters.len())
        {
            self.emitter = None;
        }
        let Some(path) = self.curve.path.as_deref() else {
            return;
        };
        let get = |p: String| param::get(&self.working, &p);
        // A property an undo or a structural edit took away (SFX-103).
        if get(format!("{path}.kind")).is_none() {
            self.curve = CurveSelection::default();
            return;
        }
        let base = match get(format!("{path}.curves")) {
            Some(n) => {
                self.curve.inner = self.curve.inner.min((n as usize).saturating_sub(1));
                format!("{path}.curves[{}]", self.curve.inner)
            }
            None => {
                self.curve.inner = 0;
                path.to_string()
            }
        };
        let keys = get(format!("{base}.keys")).map_or(0, |n| n as usize);
        if self.curve.key.is_some_and(|k| k >= keys) {
            self.curve.key = None;
        }
    }

    /// The emitter selection after the working definition replaced `before` whole (an undo or
    /// redo, SFX-103): the same emitter by name; a renamed one (the same count, the name gone)
    /// at its index; none when it is gone.
    fn follow_emitter(&mut self, before: &EffectDef) {
        let Some(i) = self.emitter else {
            return;
        };
        let name = before.emitters.get(i).map(|e| e.name.as_str());
        self.emitter =
            match name.and_then(|n| self.working.emitters.iter().position(|e| e.name == n)) {
                Some(j) => Some(j),
                None if self.working.emitters.len() == before.emitters.len() => Some(i),
                None => None,
            };
    }

    /// The working definition changed: registered by the returned effect. A new name (a
    /// rename, its undo, a revert) moves the effect to it: its entry, its original, its file, and
    /// the copies (SFX-104).
    fn changed(&mut self) -> Vec<Effect> {
        self.fit_curve();
        self.dirty = true;
        let name = self.working.name.clone();
        let old = self.names.get(self.effect).filter(|n| **n != name).cloned();
        self.library.insert(name.clone(), self.working.clone());
        let mut out = vec![Effect::Register(self.working.clone())];
        if let Some(old) = old {
            self.library.remove(&old);
            if let Some(o) = self.originals.remove(&old) {
                self.originals.insert(name.clone(), o);
            }
            if let Some(f) = self.files.remove(&old) {
                self.files.insert(name.clone(), f);
            }
            self.names = self.library.keys().cloned().collect();
            self.effect = self.names.iter().position(|n| *n == name).unwrap_or(0);
            out.push(self.rebuild());
            out.push(Effect::Unregister(old));
        }
        out
    }

    fn rebuild(&self) -> Effect {
        Effect::Rebuild {
            name: self.working.name.clone(),
            seed: self.seed,
        }
    }

    /// The floor to show: the chosen set's maps once the folder is listed (SFX-207).
    fn floor_effect(&self) -> Effect {
        let set = self
            .floor
            .texture
            .as_ref()
            .and_then(|name| self.texture_sets.iter().find(|t| &t.name == name).cloned());
        Effect::ApplyFloor {
            set,
            tile: self.floor.tile,
            relief: self.floor.relief,
        }
    }

    /// The sets' names, for a message.
    fn texture_names(&self) -> String {
        if self.texture_sets.is_empty() {
            return format!("none in {}", self.textures_dir.display());
        }
        self.texture_sets
            .iter()
            .map(|t| t.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn scene_effect(&self) -> Effect {
        Effect::ApplyScene {
            view: self.scene,
            light: self.light,
            light_scale: self.light_scale,
            probe: self.probe,
        }
    }

    /// Refuses the running action: the message, and [`EditorState::refused`].
    fn refuse(&mut self, why: String) -> Vec<Effect> {
        self.message = why.clone();
        self.refused = Some(why);
        Vec::new()
    }

    fn select(&mut self, i: usize) -> Vec<Effect> {
        self.effect = i.min(self.names.len().saturating_sub(1));
        if let Some(def) = self
            .names
            .get(self.effect)
            .and_then(|n| self.library.get(n))
        {
            self.working = def.clone();
        }
        self.emitter = None;
        self.dirty = false;
        // A waiting outside version was the previous effect's (SFX-084).
        self.pending = None;
        self.curve = CurveSelection {
            path: self.curve.path.clone(),
            ..Default::default()
        };
        self.undo.clear();
        self.redo.clear();
        vec![self.rebuild()]
    }
}

/// A curve's value by component, for the curve operations over any value type.
pub trait Comps: Lerp {
    const NAMES: &'static [&'static str];
    fn get(&self, i: usize) -> f32;
    fn set(&mut self, i: usize, v: f32);
}

impl Comps for f32 {
    const NAMES: &'static [&'static str] = &["value"];
    fn get(&self, _: usize) -> f32 {
        *self
    }
    fn set(&mut self, _: usize, v: f32) {
        *self = v;
    }
}

impl Comps for Vec3 {
    const NAMES: &'static [&'static str] = &["x", "y", "z"];
    fn get(&self, i: usize) -> f32 {
        self[i]
    }
    fn set(&mut self, i: usize, v: f32) {
        self[i] = v;
    }
}

impl Comps for Vec4 {
    const NAMES: &'static [&'static str] = &["r", "g", "b", "a"];
    fn get(&self, i: usize) -> f32 {
        self[i]
    }
    fn set(&mut self, i: usize, v: f32) {
        self[i] = v;
    }
}

/// One edit of a curve.
enum CurveOp<'a> {
    Add(f32),
    Move(usize, f32, &'a [f32]),
    Delete(usize),
    Interp(usize, Interp),
    Handle(usize, TangentSide, f32, &'a [f32]),
    Preset(Option<usize>, TangentPreset),
    SetLoop(LoopSide, Loop),
    SetKeys(&'a [KeySpec]),
}

/// Applies `op` to the curve (or the inner curve `inner`) of the property at `path`; the new
/// selected key, or an error. A constant has no curve.
fn curve_op(
    def: &mut EffectDef,
    path: &str,
    inner: usize,
    op: CurveOp<'_>,
) -> Result<Option<usize>, String> {
    let entry = param::props_mut(def)
        .into_iter()
        .find(|e| e.path == path)
        .ok_or_else(|| format!("no property `{path}`"))?;
    match entry.prop {
        PropMut::Scalar(p) => op_on(p, inner, op),
        PropMut::Vec3(p) => op_on(p, inner, op),
        PropMut::Vec4(p) => op_on(p, inner, op),
    }
}

fn op_on<T: Comps>(
    p: &mut Prop<T>,
    inner: usize,
    op: CurveOp<'_>,
) -> Result<Option<usize>, String> {
    let curve: &mut Curve<T> = match p {
        Prop::Const(_) => return Err("a constant has no keys: make it a curve first".into()),
        Prop::Curve { curve, .. } => curve,
        Prop::Curve2 { curves, .. } => curves
            .curve_mut(inner)
            .ok_or_else(|| format!("no inner curve {inner}"))?,
    };
    let len = curve.keys().len();
    match op {
        CurveOp::Add(t) => curve
            .insert_key_on_curve(t)
            .map(Some)
            .ok_or_else(|| "cannot add a key there".to_string()),
        CurveOp::Move(k, t, comps) => {
            if k >= len {
                return Err(format!("no key {k}"));
            }
            let mut value = curve.keys()[k].value;
            for (i, v) in comps.iter().enumerate().take(T::NAMES.len()) {
                if !v.is_finite() {
                    return Err(format!("not a finite value ({v})"));
                }
                value.set(i, *v);
            }
            Ok(curve.move_key(k, t, value))
        }
        CurveOp::Delete(k) => match curve.remove_key(k) {
            Some(_) => Ok(None),
            None => Err("a curve keeps at least one key".into()),
        },
        CurveOp::Interp(k, interp) => {
            if curve.set_interp(k, interp) {
                Ok(Some(k))
            } else {
                Err(format!("no key {k}"))
            }
        }
        CurveOp::Handle(k, side, dt, comps) => {
            if k >= len {
                return Err(format!("no key {k}"));
            }
            if !dt.is_finite() || dt == 0.0 {
                return Err(format!("a handle needs a non-zero time offset (not {dt})"));
            }
            // The components not given keep the slope they have.
            let t = curve.tangents(k);
            let slope = match side {
                TangentSide::In => t.in_slope,
                TangentSide::Out => t.out_slope,
            };
            let mut dv = slope * dt;
            for (i, v) in comps.iter().enumerate().take(T::NAMES.len()) {
                if !v.is_finite() {
                    return Err(format!("not a finite value ({v})"));
                }
                dv.set(i, *v);
            }
            if curve.set_handle(k, side, dt, dv) {
                Ok(Some(k))
            } else {
                Err("the slope would not be finite".into())
            }
        }
        CurveOp::Preset(k, preset) => {
            if curve.set_tangent_preset(k, preset) {
                Ok(k)
            } else {
                Err(format!("no key {}", k.unwrap_or(len)))
            }
        }
        CurveOp::SetLoop(side, mode) => {
            curve.set_loop(side, mode);
            Ok(None)
        }
        CurveOp::SetKeys(specs) => {
            let first = curve.keys()[0];
            let mut keys = Vec::with_capacity(specs.len());
            for k in specs {
                if k.value.len() != T::NAMES.len() {
                    return Err(format!(
                        "a key of this curve has {} components ({}), not {}",
                        T::NAMES.len(),
                        T::NAMES.join(","),
                        k.value.len()
                    ));
                }
                let mut value = first.value;
                for (i, v) in k.value.iter().enumerate() {
                    if !v.is_finite() {
                        return Err(format!("not a finite value ({v})"));
                    }
                    value.set(i, *v);
                }
                keys.push(Key::with(k.t, value, k.interp.unwrap_or(first.interp)));
            }
            let mut new = Curve::try_new(keys)
                .map_err(|e| format!("not a curve: {e}"))?
                .with_loops(curve.before(), curve.after());
            new.set_bake(curve.bake());
            *curve = new;
            Ok(None)
        }
    }
}

/// Runs an edit of the working definition: remembered for undo under `tag`, the effect
/// registered when it changed anything, an error as the message (nothing changed).
fn edit(
    s: &mut EditorState,
    tag: &str,
    f: impl FnOnce(&mut EffectDef, &mut CurveSelection) -> Result<(), String>,
) -> Vec<Effect> {
    let mut def = s.working.clone();
    let mut sel = s.curve.clone();
    match f(&mut def, &mut sel) {
        Ok(()) => {
            s.curve = sel;
            if def == s.working {
                return Vec::new();
            }
            s.remember(tag);
            s.working = def;
            s.changed()
        }
        Err(e) => s.refuse(e),
    }
}

fn selected_path(sel: &CurveSelection) -> Result<String, String> {
    sel.path
        .clone()
        .ok_or_else(|| "no property selected".into())
}

/// [`update`], or why it refused the action (then nothing changed).
pub fn try_update(s: &mut EditorState, action: EditorAction) -> Result<Vec<Effect>, String> {
    let effects = update(s, action);
    match s.refused.take() {
        Some(why) => Err(why),
        None => Ok(effects),
    }
}

/// The tabs of the editor's dock under the 3D view (SFX-161).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockTab {
    /// The emitters' rows and the selected emitter's settings.
    #[default]
    Emitters,
    /// The effect's files, inputs and effect-wide controls or parameters.
    Effect,
    /// The view and render settings.
    View,
}

impl DockTab {
    /// Every tab, in the dock's order.
    pub const ALL: [DockTab; 3] = [DockTab::Emitters, DockTab::Effect, DockTab::View];

    /// The tab's title (and its contents' AccessKit name), and its name over `ctl`.
    pub fn title(self) -> &'static str {
        match self {
            DockTab::Emitters => "Emitters",
            DockTab::Effect => "Effect",
            DockTab::View => "View",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            DockTab::Emitters => "emitters",
            DockTab::Effect => "effect",
            DockTab::View => "view",
        }
    }
}

use bevy_simple_effects::simple_effects::MAX_PREVIEW_HEIGHT;

/// The height of the PBR scene's metal floor (SFX-280): 1.2 below the point scene's floor and
/// the wire scene's grid.
pub const PBR_FLOOR: f32 = -1.2;

/// The height of `scene`'s floor in the world (SFX-280): the wire scene's grid and the point
/// scene's floor at 0, the PBR scene's metal floor at [`PBR_FLOOR`]; a textured floor lies
/// where its scene's flat one does (SFX-207).
pub fn floor_height(scene: SceneView) -> f32 {
    match scene {
        SceneView::Pbr => PBR_FLOOR,
        SceneView::Wire | SceneView::Point => 0.0,
    }
}

/// How high above the scene's floor the preview node stands (SFX-280): the view setting
/// `lift` when given, else the edited effect's `preview_height` (0 when that is not a finite
/// height of 0 or more, as a definition being edited may briefly hold).
pub fn lift(s: &EditorState) -> f32 {
    let h = s.lift.unwrap_or(s.working.preview_height);
    if h.is_finite() && (0.0..=MAX_PREVIEW_HEIGHT).contains(&h) {
        h
    } else {
        0.0
    }
}

/// The preview node's height in the world (SFX-280): the scene's floor plus the [`lift`].
/// Every copy, its motion path and what is placed relative to it stand this high.
pub fn node_height(s: &EditorState) -> f32 {
    floor_height(s.scene) + lift(s)
}

/// The targets' preview points in the world (SFX-240, SFX-280): each given point raised by the
/// node's height, so a point is given relative to the lifted origin's height.
pub fn preview_targets(s: &EditorState) -> [Option<[f32; 3]>; MAX_TARGETS] {
    let h = node_height(s);
    s.targets.map(|t| t.map(|[x, y, z]| [x, y + h, z]))
}

/// The hovered emitter (SFX-162): [`EditorState::hovered`] when the shown effect has it.
pub fn hovered_emitter(s: &EditorState) -> Option<usize> {
    s.hovered.filter(|i| *i < s.working.emitters.len())
}

/// The hovered emitter the view shows (SFX-162): while its rows are, in the shown windows'
/// Emitters tab.
pub fn shown_hover(s: &EditorState) -> Option<usize> {
    hovered_emitter(s).filter(|_| s.ui && s.dock_tab == DockTab::Emitters)
}

/// Applies `action` to the state; returns what the shell must do (SFX-029). A refused action
/// changes nothing but the message and sets [`EditorState::refused`]. An action that changes the
/// emitters (their names or order) drops the hover (SFX-162), whose index would name another.
pub fn update(s: &mut EditorState, action: EditorAction) -> Vec<Effect> {
    let names = |s: &EditorState| -> Vec<String> {
        s.working.emitters.iter().map(|e| e.name.clone()).collect()
    };
    let before = s.hovered.is_some().then(|| names(s));
    let out = apply(s, action);
    if before.is_some_and(|b| b != names(s)) {
        s.hovered = None;
    }
    out
}

fn apply(s: &mut EditorState, action: EditorAction) -> Vec<Effect> {
    use EditorAction as A;
    s.refused = None;
    match action {
        A::SetParam { path, value } => {
            let path = alias(&path);
            let tag = format!("param {path}");
            let out = edit(s, &tag, |def, sel| {
                let structural = param::set(def, &path, value).map_err(|e| e.to_string())?;
                if structural {
                    sel.key = None;
                    sel.inner = 0;
                }
                Ok(())
            });
            // A refused edit leaves the highlighted parameter alone.
            if s.refused.is_none() {
                s.param = Some(path);
            }
            out
        }
        A::AddKey { t } => edit(s, "add key", |def, sel| {
            let path = selected_path(sel)?;
            sel.key = curve_op(def, &path, sel.inner, CurveOp::Add(t))?;
            Ok(())
        }),
        A::MoveKey { key, t, value } => {
            let tag = format!("move key {:?} {} {key}", s.curve.path, s.curve.inner);
            edit(s, &tag, |def, sel| {
                let path = selected_path(sel)?;
                sel.key = curve_op(def, &path, sel.inner, CurveOp::Move(key, t, &value))?;
                Ok(())
            })
        }
        A::DeleteKey { key } => edit(s, "delete key", |def, sel| {
            let path = selected_path(sel)?;
            curve_op(def, &path, sel.inner, CurveOp::Delete(key))?;
            sel.key = None;
            Ok(())
        }),
        A::SetInterp { key, interp } => edit(s, "interp", |def, sel| {
            let path = selected_path(sel)?;
            sel.key = curve_op(def, &path, sel.inner, CurveOp::Interp(key, interp))?;
            Ok(())
        }),
        A::PickColor {
            key,
            rgb,
            hdr,
            alpha,
        } => {
            let tag = format!("colour {:?} {} {key}", s.curve.path, s.curve.inner);
            edit(s, &tag, |def, sel| {
                let path = selected_path(sel)?;
                let t = key_time(def, &path, sel.inner, key)?;
                let hdr = if hdr.is_finite() { hdr.max(0.0) } else { 1.0 };
                let value = [
                    rgb[0].clamp(0.0, 1.0) * hdr,
                    rgb[1].clamp(0.0, 1.0) * hdr,
                    rgb[2].clamp(0.0, 1.0) * hdr,
                    alpha.clamp(0.0, 1.0),
                ];
                sel.key = curve_op(def, &path, sel.inner, CurveOp::Move(key, t, &value))?;
                Ok(())
            })
        }
        A::AddInnerCurve { at } => edit(s, "add curve", |def, sel| {
            let path = selected_path(sel)?;
            sel.inner = inner_op(def, &path, sel.inner, |c, inner| {
                let of = inner.min(c.len() - 1);
                c.insert_copy(at, of)
                    .ok_or_else(|| "cannot add a curve there".to_string())
            })?;
            sel.key = None;
            Ok(())
        }),
        A::RemoveInnerCurve => edit(s, "remove curve", |def, sel| {
            let path = selected_path(sel)?;
            sel.inner = inner_op(def, &path, sel.inner, |c, inner| {
                if c.remove(inner) {
                    Ok(inner.saturating_sub(1))
                } else {
                    Err("a curve of curves keeps one curve".to_string())
                }
            })?;
            sel.key = None;
            Ok(())
        }),
        A::MoveInnerCurve { at } => {
            let tag = format!("move curve {:?} {}", s.curve.path, s.curve.inner);
            edit(s, &tag, |def, sel| {
                let path = selected_path(sel)?;
                sel.inner = inner_op(def, &path, sel.inner, |c, inner| {
                    c.move_to(inner, at)
                        .ok_or_else(|| "no such curve".to_string())
                })?;
                Ok(())
            })
        }
        A::SelectEffect(i) => s.select(i),
        A::NextEffect => {
            let n = s.names.len().max(1);
            s.select((s.effect + 1) % n)
        }
        A::SelectEmitter(e) => {
            s.emitter = e;
            Vec::new()
        }
        A::SelectCurve(path) => {
            // SFX-069: a curve of curves opens on the inner curve nearest the live outer value.
            let inner = path.as_deref().map_or(0, |p| {
                auto_inner(&s.working, p, s.intensity, s.lod, &s.params)
            });
            s.curve = CurveSelection {
                path,
                inner,
                key: None,
            };
            s.show_curve = true;
            Vec::new()
        }
        A::SelectInner(j) => {
            s.curve.inner = j;
            s.curve.key = None;
            s.fit_curve();
            Vec::new()
        }
        A::SelectKey(k) => {
            s.curve.key = k;
            s.fit_curve();
            Vec::new()
        }
        A::SetIntensity(x) => {
            s.intensity = finite_or(x, s.intensity).clamp(0.0, 1.0);
            Vec::new()
        }
        A::SetLod(x) => {
            s.lod = finite_or(x, s.lod).clamp(0.0, 1.0);
            Vec::new()
        }
        A::SetInput { k, value } => {
            if let Some(p) = s.params.get_mut(k) {
                *p = finite_or(value, *p);
            }
            Vec::new()
        }
        A::SetTarget { k, point } => {
            if k >= MAX_TARGETS {
                return s.refuse(format!(
                    "no target {k}: an effect has targets 0..{MAX_TARGETS}"
                ));
            }
            if point.is_some_and(|p| p.iter().any(|x| !x.is_finite())) {
                return s.refuse(format!("target {k}: not a finite point"));
            }
            s.targets[k] = point;
            Vec::new()
        }
        A::SetVariance(on) => {
            s.variance = on;
            Vec::new()
        }
        A::SetLift(lift) => {
            if let Some(h) = lift
                && !(h.is_finite() && (0.0..=MAX_PREVIEW_HEIGHT).contains(&h))
            {
                return s.refuse(format!(
                    "lift {h}: a height of 0 to {MAX_PREVIEW_HEIGHT}, or auto"
                ));
            }
            s.lift = lift;
            Vec::new()
        }
        A::SetTimeScale(x) => {
            s.time_scale = finite_or(x, s.time_scale).clamp(1.0 / 64.0, 8.0);
            Vec::new()
        }
        A::TogglePause => {
            s.paused = !s.paused;
            Vec::new()
        }
        A::Step => update(s, A::StepFrames(1)),
        A::StepFrames(n) => {
            s.paused = true;
            s.step = n.max(1).saturating_add(1);
            Vec::new()
        }
        A::Seek(t) => {
            s.paused = true;
            s.step = 0;
            vec![Effect::Seek(finite_or(t, 0.0).max(0.0))]
        }
        A::SetPaused(p) => {
            s.paused = p;
            s.step = 0;
            Vec::new()
        }
        A::SetMotion(m) => {
            s.motion = m;
            Vec::new()
        }
        A::SetUi(on) => {
            s.ui = on;
            Vec::new()
        }
        A::SetFloor(f) => {
            if let Some(problem) = f.problem() {
                return s.refuse(problem);
            }
            if let Some(name) = &f.texture
                && !s.texture_sets.iter().any(|t| &t.name == name)
            {
                return s.refuse(format!(
                    "no texture set {name}; sets: {} (rescan after adding one)",
                    s.texture_names()
                ));
            }
            s.floor = f;
            vec![s.floor_effect()]
        }
        A::RescanTextures => vec![Effect::ScanTextures(s.textures_dir.clone())],
        A::SetAmbient(x) => {
            if let Some(p) =
                crate::config::scene_light_problem("ambient", x, crate::config::AMBIENT_MAX)
            {
                return s.refuse(p);
            }
            s.ambient = x;
            vec![s.scene_effect()]
        }
        A::SetLamp(x) => {
            if let Some(p) = crate::config::scene_light_problem("lamp", x, crate::config::LAMP_MAX)
            {
                return s.refuse(p);
            }
            s.lamp = x;
            vec![s.scene_effect()]
        }
        A::SetBody(b) => {
            if let Some(p) = b.problem(crate::config::PHYSICS) {
                return s.refuse(p);
            }
            s.body = b;
            Vec::new()
        }
        A::FloorFailed(why) => {
            s.floor.texture = None;
            s.message = why.clone();
            vec![s.floor_effect(), Effect::Print(why)]
        }
        A::TexturesFound(found) => {
            let mut why = Vec::new();
            match found {
                Ok(files) => s.texture_sets = floor::texture_sets(&files),
                Err(e) => {
                    s.texture_sets.clear();
                    why.push(format!("textures {}: {e}", s.textures_dir.display()));
                }
            }
            s.textures_listed = true;
            if let Some(name) = s.floor.texture.clone()
                && !s.texture_sets.iter().any(|t| t.name == name)
            {
                s.floor.texture = None;
                why.push(format!(
                    "no texture set {name}; sets: {}",
                    s.texture_names()
                ));
            }
            if !why.is_empty() {
                s.message = why.join("; ");
            }
            vec![s.floor_effect()]
        }
        A::SetFps(f) => {
            s.fps = f;
            vec![Effect::ApplyFps(f)]
        }
        A::SetProbe(p) => {
            s.probe = p.sanitized(&s.probe);
            vec![s.scene_effect()]
        }
        A::ToggleProbe => {
            s.probe.on = !s.probe.on;
            vec![s.scene_effect()]
        }
        A::ToggleProbeRefreshOnBurst => {
            s.probe.refresh_on_burst = !s.probe.refresh_on_burst;
            vec![s.scene_effect()]
        }
        A::ToggleDocs => {
            s.show_docs = !s.show_docs;
            Vec::new()
        }
        A::SetShowDocs(on) => {
            s.show_docs = on;
            Vec::new()
        }
        A::SetLightDebug(on) => {
            s.light_debug = on;
            Vec::new()
        }
        A::ToggleLightDebug => {
            s.light_debug = !s.light_debug;
            Vec::new()
        }
        A::SetShapeDebug(on) => {
            s.shape_debug = on;
            Vec::new()
        }
        A::ToggleShapeDebug => {
            s.shape_debug = !s.shape_debug;
            Vec::new()
        }
        A::SetParticles(on) => {
            s.show_particles = on;
            Vec::new()
        }
        A::ToggleParticles => {
            s.show_particles = !s.show_particles;
            Vec::new()
        }
        A::SetDockTab(tab) => {
            s.dock_tab = tab;
            Vec::new()
        }
        A::HoverEmitter(i) => {
            s.hovered = i;
            Vec::new()
        }
        A::SetExportDir(dir) => {
            s.export_dir = dir;
            Vec::new()
        }
        A::SelectEmitterNamed(name) => {
            match s.working.emitters.iter().position(|e| e.name == name) {
                Some(i) => s.emitter = Some(i),
                None => {
                    return s.refuse(format!(
                        "no emitter `{name}` in {} (emitters: {})",
                        s.working.name,
                        s.working
                            .emitters
                            .iter()
                            .map(|e| e.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
            }
            Vec::new()
        }
        A::EditCurve {
            path,
            inner,
            edit: e,
        } => {
            let tag = format!("curve {path} {inner} {e:?}");
            let tag = match &e {
                CurveEdit::Move { key, .. } => format!("move key {path} {inner} {key}"),
                CurveEdit::Tangent { key, side, .. } => {
                    format!("tangent {path} {inner} {key} {side:?}")
                }
                _ => tag,
            };
            edit(s, &tag, |def, _| {
                match e {
                    CurveEdit::Add { t, value } => {
                        let k = curve_op(def, &path, inner, CurveOp::Add(t))?
                            .ok_or("cannot add a key there")?;
                        if let Some(v) = value {
                            let t = key_time(def, &path, inner, k)?;
                            curve_op(def, &path, inner, CurveOp::Move(k, t, &v))?;
                        }
                    }
                    CurveEdit::Move { key, t, value } => {
                        curve_op(def, &path, inner, CurveOp::Move(key, t, &value))?;
                    }
                    CurveEdit::Remove { key } => {
                        curve_op(def, &path, inner, CurveOp::Delete(key))?;
                    }
                    CurveEdit::Interp { key, interp } => {
                        curve_op(def, &path, inner, CurveOp::Interp(key, interp))?;
                    }
                    CurveEdit::Tangent { key, side, dt, dv } => {
                        curve_op(def, &path, inner, CurveOp::Handle(key, side, dt, &dv))?;
                    }
                    CurveEdit::Tangents { key, preset } => {
                        curve_op(def, &path, inner, CurveOp::Preset(key, preset))?;
                    }
                    CurveEdit::Loop { side, mode } => {
                        curve_op(def, &path, inner, CurveOp::SetLoop(side, mode))?;
                    }
                    CurveEdit::Set { mut keys, life } => {
                        let kind = format!("{path}.kind");
                        if param::get(def, &kind) == Some(0.0) {
                            param::set(def, &kind, 1.0).map_err(|e| e.to_string())?;
                        }
                        if life {
                            // A plain curve reads the life; a curve of curves' inner curves
                            // are what the keys set, over their own input.
                            if param::get(def, &kind) == Some(1.0) {
                                let input = param::input_index(Input::ParticleAgeNorm) as f32;
                                param::set(def, &format!("{path}.input"), input)
                                    .map_err(|e| e.to_string())?;
                            }
                            for k in &mut keys {
                                k.interp.get_or_insert(Interp::Linear);
                            }
                        }
                        curve_op(def, &path, inner, CurveOp::SetKeys(&keys))?;
                        if life {
                            for side in [LoopSide::Before, LoopSide::After] {
                                curve_op(def, &path, inner, CurveOp::SetLoop(side, Loop::Clamp))?;
                            }
                        }
                    }
                }
                Ok(())
            })
        }
        A::SetParams(values) => {
            let values: Vec<(String, f32)> =
                values.into_iter().map(|(p, v)| (alias(&p), v)).collect();
            let tag = format!(
                "params {}",
                values
                    .iter()
                    .map(|(p, _)| p.as_str())
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            let out = edit(s, &tag, |def, sel| {
                let mut structural = false;
                for (path, value) in &values {
                    structural |= param::set(def, path, *value).map_err(|e| e.to_string())?;
                }
                if structural {
                    sel.key = None;
                    sel.inner = 0;
                }
                Ok(())
            });
            if s.refused.is_none()
                && let Some((p, _)) = values.last()
            {
                s.param = Some(p.clone());
            }
            out
        }
        A::ResetParam(path) => {
            let path = alias(&path);
            match reset_values(&s.working, &path) {
                Ok(values) if values.is_empty() => Vec::new(),
                Ok(values) => {
                    let tag = format!("reset {path}");
                    edit(s, &tag, |def, _| {
                        for (p, v) in &values {
                            param::set(def, p, *v).map_err(|e| e.to_string())?;
                        }
                        Ok(())
                    })
                }
                Err(e) => s.refuse(e),
            }
        }
        A::ResetQuick => {
            let mut values = Vec::new();
            for path in quick_roots(&s.working) {
                values.extend(reset_values(&s.working, &path).unwrap_or_default());
            }
            edit(s, "reset all", |def, _| {
                for (p, v) in &values {
                    param::set(def, p, *v).map_err(|e| e.to_string())?;
                }
                Ok(())
            })
        }
        A::Commit => {
            if let Some(last) = s.undo.last_mut() {
                last.0.clear();
            }
            Vec::new()
        }
        A::Group(actions) => {
            if let Some(a) = actions.iter().find(|a| !a.is_edit()) {
                return s.refuse(format!(
                    "{} is not an edit (a group takes edits only)",
                    a.name()
                ));
            }
            let saved = s.clone();
            let mut out = Vec::new();
            for a in actions {
                out.extend(update(s, a));
                if let Some(why) = s.refused.take() {
                    // All or none: the state as it was, with the refusal.
                    *s = saved;
                    return s.refuse(why);
                }
            }
            if s.working != saved.working {
                // One step back to where the group started, closed (the next edit is new).
                s.undo = saved.undo;
                s.undo.push((String::new(), saved.working));
                if s.undo.len() > UNDO_DEPTH {
                    s.undo.remove(0);
                }
                s.redo.clear();
            } else {
                s.undo = saved.undo;
                s.redo = saved.redo;
            }
            out
        }
        A::SetAdvanced(on) => {
            s.advanced = on;
            Vec::new()
        }
        A::ToggleAdvanced => {
            s.advanced = !s.advanced;
            Vec::new()
        }
        A::RecolorCurve {
            path,
            rgb,
            all_emitters,
        } => {
            let target = Vec3::from_array(rgb);
            if !target.is_finite() || target.min_element() < 0.0 || target.max_element() <= 0.0 {
                return s.refuse(format!(
                    "recolour needs a colour with some brightness, not {rgb:?} (use brightness \
                     to darken)"
                ));
            }
            let tag = format!("recolor {path} {rgb:?} {all_emitters}");
            edit(s, &tag, |def, _| recolor(def, &path, target, all_emitters))
        }
        A::KeyToInnerCurves { path, inner, key } => {
            let tag = format!("key to inner {path} {inner} {key}");
            edit(s, &tag, |def, _| key_to_inner(def, &path, inner, key))
        }
        A::SoloEmitter(name) => authoring::solo(s, &name),
        A::AddEmitter { name, template, at } => authoring::add(s, &name, template.as_deref(), at),
        A::RenameEmitter { from, to } => authoring::rename(s, &from, &to),
        A::RemoveEmitter(name) => authoring::remove(s, &name),
        A::MoveEmitter { name, to } => authoring::move_to(s, &name, to),
        A::SetText { path, text } => authoring::set_text(s, &path, &text),
        A::NewEffect(name) => authoring::new_effect(s, &name),
        A::AddControl(c) => authoring::add_control(s, c),
        A::SetControl { name, control } => authoring::set_control(s, &name, control),
        A::RemoveControl(name) => authoring::remove_control(s, &name),
        A::CopyCurve { from, to } => authoring::copy_curve(s, &from, &to),
        A::ApplyRon { emitter, text } => authoring::apply_ron(s, emitter.as_deref(), &text),
        A::SetCamera(place) => authoring::camera(s, place),
        A::Restart => vec![s.rebuild()],
        A::NextSeed => {
            s.seed = s.seed.wrapping_add(1);
            vec![s.rebuild()]
        }
        A::NextMotion => {
            s.motion = s.motion.next();
            Vec::new()
        }
        A::ToggleUi => {
            s.ui = !s.ui;
            Vec::new()
        }
        A::ToggleCurveEditor => {
            s.show_curve = !s.show_curve;
            Vec::new()
        }
        A::SetScene(v) => {
            s.scene = v;
            vec![s.scene_effect()]
        }
        A::ToggleScene => {
            s.scene = match s.scene {
                SceneView::Wire => SceneView::Pbr,
                SceneView::Pbr => SceneView::Point,
                SceneView::Point => SceneView::Wire,
            };
            vec![s.scene_effect()]
        }
        A::SetLight(on) => {
            s.light = on;
            vec![s.scene_effect()]
        }
        A::ToggleLight => {
            s.light = !s.light;
            vec![s.scene_effect()]
        }
        A::SetLightScale(x) => {
            s.light_scale = finite_or(x, s.light_scale).max(0.0);
            vec![s.scene_effect()]
        }
        A::SetRender(r) => {
            s.render = sanitize(r, &s.render);
            vec![Effect::ApplyRender(s.render.clone())]
        }
        A::ToggleBloom => {
            s.render.bloom = !s.render.bloom;
            vec![Effect::ApplyRender(s.render.clone())]
        }
        A::NextTonemap => {
            s.render.tonemap = (s.render.tonemap + 1) % TONEMAPS.len();
            vec![Effect::ApplyRender(s.render.clone())]
        }
        A::NextAa => {
            let i = Aa::ALL.iter().position(|a| *a == s.render.aa).unwrap_or(0);
            s.render.aa = Aa::ALL[(i + 1) % Aa::ALL.len()];
            vec![Effect::ApplyRender(s.render.clone())]
        }
        A::SetCopies(n) => {
            s.copies = n.clamp(1, 1024);
            vec![Effect::SetCopies(s.copies)]
        }
        A::Export => match render_export(&s.working) {
            Ok((ron, rust)) => {
                let stem = file_stem(&s.working.name);
                vec![Effect::WriteFiles(vec![
                    (s.export_dir.join(format!("{stem}.ron")), ron),
                    (s.export_dir.join(format!("{stem}.rs")), rust),
                ])]
            }
            Err(e) => {
                let why = format!("export failed: {e}");
                let mut out = s.refuse(why);
                out.push(Effect::Print(s.message.clone()));
                out
            }
        },
        A::Wrote(result) => {
            let failed = result.is_err();
            s.dirty &= failed;
            s.message = match result {
                Ok(paths) => format!(
                    "wrote {}",
                    paths
                        .iter()
                        .map(|p| p.display().to_string())
                        .collect::<Vec<_>>()
                        .join(" and ")
                ),
                Err(e) => format!("export failed: {e}"),
            };
            if failed {
                s.refused = Some(s.message.clone());
            }
            vec![Effect::Print(s.message.clone())]
        }
        A::Load(paths) => {
            if let Some(p) = paths {
                s.load_paths = p;
            }
            if s.load_paths.is_empty() {
                s.refuse("no file to load (--load FILE)".into())
            } else {
                vec![Effect::ReadFiles(s.load_paths.clone())]
            }
        }
        A::Loaded(files) => {
            let mut out = Vec::new();
            let mut last = None;
            let mut failed = Vec::new();
            for (path, text) in files {
                match text.and_then(|t| parse_file(&path, &t, &s.looks)) {
                    Ok(def) => {
                        s.message = format!("loaded {} from {}", def.name, path.display());
                        out.push(Effect::Print(s.message.clone()));
                        last = Some(def.name.clone());
                        // SFX-083: a save writes the effect back to the file it came from.
                        s.files.insert(def.name.clone(), path.clone());
                        s.originals
                            .entry(def.name.clone())
                            .or_insert_with(|| def.clone());
                        s.library.insert(def.name.clone(), def.clone());
                        out.push(Effect::Register(def));
                    }
                    Err(e) => {
                        s.message = format!("{}: {e}", path.display());
                        failed.push(s.message.clone());
                        out.push(Effect::Print(s.message.clone()));
                    }
                }
            }
            s.names = s.library.keys().cloned().collect();
            if let Some(name) = last
                && let Some(i) = s.names.iter().position(|n| *n == name)
            {
                out.extend(s.select(i));
            }
            // A file that failed: refused (the others are loaded all the same).
            if !failed.is_empty() {
                s.refused = Some(failed.join("; "));
            }
            out
        }
        A::Revert => match s.originals.get(&s.working.name).cloned() {
            Some(def) if def != s.working => {
                s.remember("revert");
                s.working = def;
                s.message = format!("reverted {}", s.working.name);
                s.changed()
            }
            _ => Vec::new(),
        },
        A::Undo => match s.undo.pop() {
            Some((_, def)) => {
                let before = std::mem::replace(&mut s.working, def);
                s.follow_emitter(&before);
                s.redo.push(before);
                s.curve.key = None;
                s.changed()
            }
            None => s.refuse("nothing to undo".into()),
        },
        A::Redo => match s.redo.pop() {
            Some(def) => {
                let before = std::mem::replace(&mut s.working, def);
                s.follow_emitter(&before);
                s.undo.push(("redo".into(), before));
                s.curve.key = None;
                s.changed()
            }
            None => s.refuse("nothing to redo".into()),
        },
        A::Save => {
            let Some(path) = s.files.get(&s.working.name).cloned() else {
                let why = format!(
                    "`{}` has no file: save_as NAME writes one in the effects directory",
                    s.working.name
                );
                return s.refuse(why);
            };
            match io::to_ron(&s.working) {
                Ok(text) => vec![Effect::SaveFile {
                    backup: s.shipped.then(|| backup_path(&s.export_dir, &path)),
                    path,
                    text,
                    create: false,
                }],
                Err(e) => s.refuse(format!("save failed: {e}")),
            }
        }
        A::SaveAs(name) => match save_as(s, &name) {
            Ok(out) => out,
            Err(why) => s.refuse(why),
        },
        A::Saved(result) => {
            match result {
                Ok(path) => {
                    s.dirty = false;
                    s.pending = None;
                    s.originals
                        .insert(s.working.name.clone(), s.working.clone());
                    s.dir_files.insert(path.clone());
                    s.message = format!("saved {}", path.display());
                }
                Err(e) => {
                    s.message = format!("save failed: {e}");
                    s.refused = Some(s.message.clone());
                }
            }
            vec![Effect::Print(s.message.clone())]
        }
        A::Open(target) => open(s, &target),
        A::Reload => match s.pending.take() {
            Some(def) => adopt(s, def, true),
            None => match s.files.get(&s.working.name) {
                Some(path) => vec![Effect::ReadEffectFile(path.clone())],
                None => {
                    let why = format!("`{}` has no file to reload", s.working.name);
                    s.refuse(why)
                }
            },
        },
        A::KeepEdits => {
            if s.pending.take().is_some() {
                s.message = format!(
                    "kept your edits of {} (save overwrites its file)",
                    s.working.name
                );
            }
            Vec::new()
        }
        A::FileChanged { path, def } => {
            s.dir_files.insert(path.clone());
            s.files.insert(def.name.clone(), path.clone());
            let fixed = s.failed_file.as_ref() == Some(&path);
            let before = s.message.clone();
            let mut out = adopt(s, *def, false);
            // A file that failed reads again: the message no longer shows its error.
            if fixed {
                s.failed_file = None;
                if s.message == before {
                    s.message = format!("{} reads again", path.display());
                    out.push(Effect::Print(s.message.clone()));
                }
            }
            out
        }
        A::FileFailed { path, error } => {
            s.dir_files.insert(path.clone());
            s.failed_file = Some(path);
            s.message = error;
            vec![Effect::Print(s.message.clone())]
        }
        A::FileText { path, text } => match text.and_then(|t| parse_file(&path, &t, &s.looks)) {
            Ok(def) => adopt(s, def, true),
            Err(e) => s.refuse(e),
        },
        A::Refresh => vec![
            Effect::ApplyRender(s.render.clone()),
            s.scene_effect(),
            Effect::ScanTextures(s.textures_dir.clone()),
            Effect::ApplyFps(s.fps),
            Effect::SetCopies(s.copies),
            s.rebuild(),
        ],
    }
}

fn finite_or(x: f32, old: f32) -> f32 {
    if x.is_finite() { x } else { old }
}

/// Render settings with non-finite numbers kept from `old` and the tonemapping index in range.
fn sanitize(mut r: RenderConfig, old: &RenderConfig) -> RenderConfig {
    r.bloom_intensity = finite_or(r.bloom_intensity, old.bloom_intensity).max(0.0);
    r.bloom_threshold = finite_or(r.bloom_threshold, old.bloom_threshold).max(0.0);
    r.bloom_threshold_softness =
        finite_or(r.bloom_threshold_softness, old.bloom_threshold_softness).clamp(0.0, 1.0);
    r.exposure = finite_or(r.exposure, old.exposure);
    for (c, o) in r.background.iter_mut().zip(old.background) {
        *c = finite_or(*c, o).clamp(0.0, 1.0);
    }
    if r.tonemap >= TONEMAPS.len() {
        r.tonemap = old.tonemap;
    }
    r
}

fn key_time(def: &mut EffectDef, path: &str, inner: usize, key: usize) -> Result<f32, String> {
    let entry = param::props_mut(def)
        .into_iter()
        .find(|e| e.path == path)
        .ok_or_else(|| format!("no property `{path}`"))?;
    fn t<T: Comps>(p: &Prop<T>, inner: usize, key: usize) -> Option<f32> {
        match p {
            Prop::Const(_) => None,
            Prop::Curve { curve, .. } => curve.keys().get(key).map(|k| k.t),
            Prop::Curve2 { curves, .. } => curves
                .curves()
                .get(inner)
                .and_then(|c| c.1.keys().get(key))
                .map(|k| k.t),
        }
    }
    match entry.prop {
        PropMut::Scalar(p) => t(p, inner, key),
        PropMut::Vec3(p) => t(p, inner, key),
        PropMut::Vec4(p) => t(p, inner, key),
    }
    .ok_or_else(|| format!("no key {key}"))
}

/// Runs `f` on the curve of curves at `path` with the selected inner index.
fn inner_op(
    def: &mut EffectDef,
    path: &str,
    inner: usize,
    f: impl FnOnce(&mut dyn InnerCurves, usize) -> Result<usize, String>,
) -> Result<usize, String> {
    let entry = param::props_mut(def)
        .into_iter()
        .find(|e| e.path == path)
        .ok_or_else(|| format!("no property `{path}`"))?;
    let c: &mut dyn InnerCurves = match entry.prop {
        PropMut::Scalar(Prop::Curve2 { curves, .. }) => curves,
        PropMut::Vec3(Prop::Curve2 { curves, .. }) => curves,
        PropMut::Vec4(Prop::Curve2 { curves, .. }) => curves,
        _ => return Err(format!("`{path}` is not a curve of curves")),
    };
    f(c, inner)
}

/// A curve of curves' outer keys, over any value type.
pub trait InnerCurves {
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn insert_copy(&mut self, at: f32, of: usize) -> Option<usize>;
    fn remove(&mut self, j: usize) -> bool;
    fn move_to(&mut self, j: usize, at: f32) -> Option<usize>;
}

impl<T: Comps> InnerCurves for bevy_simple_effects::simple_effects::Curve2<T> {
    fn len(&self) -> usize {
        self.curves().len()
    }
    fn insert_copy(&mut self, at: f32, of: usize) -> Option<usize> {
        let copy = self.curves().get(of)?.1.clone();
        self.insert_curve(at, copy)
    }
    fn remove(&mut self, j: usize) -> bool {
        self.remove_curve(j).is_some()
    }
    fn move_to(&mut self, j: usize, at: f32) -> Option<usize> {
        self.move_curve(j, at)
    }
}

/// The definition as its two export texts: RON (the data file) and the Rust snippet
/// (SFX-028). Pure.
pub fn render_export(def: &EffectDef) -> Result<(String, String), String> {
    let ron = io::to_ron(def).map_err(|e| e.to_string())?;
    Ok((ron, codegen::to_rust(def)))
}

/// A definition from a data file's text, checked (SFX-024). Pure.
pub fn parse_def(text: &str) -> Result<EffectDef, String> {
    io::from_ron(text).map_err(|e| e.to_string())
}

/// A definition from the text of the file at `path`, checked, its looks among `looks` (none:
/// not checked); an error names the file and line (SFX-076, SFX-078). Pure.
pub fn parse_file(
    path: &std::path::Path,
    text: &str,
    looks: &[String],
) -> Result<EffectDef, String> {
    let file = path.display().to_string();
    if looks.is_empty() {
        return io::from_ron(text).map_err(|e| io::report(&file, text, &e));
    }
    bevy_simple_effects::files::parse_effect(&file, text, looks)
}

/// Where a save of a shipped preset keeps the file's previous version (SFX-083):
/// `EXPORT_DIR/backups/FILE`.
pub fn backup_path(export_dir: &std::path::Path, file: &std::path::Path) -> PathBuf {
    export_dir
        .join("backups")
        .join(file.file_name().unwrap_or(file.as_os_str()))
}

/// An effect file's name for an effect name: `file_stem(name).effect.ron`.
pub fn effect_file_name(name: &str) -> String {
    format!(
        "{}.{}",
        file_stem(name),
        bevy_simple_effects::files::EXTENSION
    )
}

/// The picker's label of an effect: its name, its file's name (or `code` for an effect without
/// one) and a mark while it has unsaved edits or a waiting outside version (SFX-083).
pub fn effect_label(s: &EditorState, name: &str) -> String {
    let file = s
        .files
        .get(name)
        .and_then(|p| p.file_name())
        .map_or("code".to_string(), |f| f.to_string_lossy().into_owned());
    let shown = s.working.name == name;
    let mark = if shown && s.pending.is_some() {
        " (changed on disk)"
    } else if shown && s.dirty {
        " *"
    } else {
        ""
    };
    format!("{name} — {file}{mark}")
}

/// SFX-083: the shown effect as a new effect `name` in a new file of the effects directory.
fn save_as(s: &mut EditorState, name: &str) -> Result<Vec<Effect>, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("save_as needs a name".into());
    }
    if s.effects_dir.is_none() {
        return Err("no effects directory (--effects-dir DIR)".into());
    }
    let mut def = s.working.clone();
    def.name = name.to_string();
    create(s, def, true)
}

/// A new effect in the library, shown (SFX-083, SFX-104): its name not taken, its file (with
/// `write`, a new file of the effects directory) not there, the definition valid.
fn create(s: &mut EditorState, def: EffectDef, write: bool) -> Result<Vec<Effect>, String> {
    let name = def.name.clone();
    if name.trim().is_empty() || name.trim() != name {
        return Err(format!(
            "an effect's name is not empty and has no spaces around it: `{name}`"
        ));
    }
    let path = match (&s.effects_dir, write) {
        (Some(dir), true) => Some(dir.join(effect_file_name(&name))),
        _ => None,
    };
    if let Some(path) = &path
        && (s.dir_files.contains(path) || s.files.values().any(|p| p == path))
    {
        return Err(format!(
            "{} exists: open it, or use another name",
            path.display()
        ));
    }
    if s.library.contains_key(&name) && name != s.working.name {
        return Err(format!("an effect named `{name}` exists: use another name"));
    }
    param::validate(&def).map_err(|e| {
        e.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")
    })?;
    let text = io::to_ron(&def).map_err(|e| format!("save failed: {e}"))?;
    s.library.insert(name.clone(), def.clone());
    s.originals.insert(name.clone(), def.clone());
    if let Some(path) = &path {
        s.files.insert(name.clone(), path.clone());
    }
    s.names = s.library.keys().cloned().collect();
    let i = s.names.iter().position(|n| *n == name).unwrap_or(0);
    let mut out = vec![Effect::Register(def)];
    out.extend(s.select(i));
    if let Some(path) = path {
        out.push(Effect::SaveFile {
            path,
            text,
            backup: None,
            create: true,
        });
    }
    s.message = format!("new effect {name}");
    Ok(out)
}

/// SFX-085: an effect by name, a file of the directory by its name (with or without its
/// extension), or any path (loaded as `Load` does).
fn open(s: &mut EditorState, target: &str) -> Vec<Effect> {
    if let Some(i) = s.names.iter().position(|n| n == target) {
        return s.select(i);
    }
    let file_of = |p: &PathBuf| p.file_name().map(|f| f.to_string_lossy().into_owned());
    let by_file = s
        .files
        .iter()
        .find(|(_, p)| file_of(p).is_some_and(|f| f == target || f == effect_file_name(target)));
    if let Some((name, _)) = by_file
        && let Some(i) = s.names.iter().position(|n| n == name)
    {
        return s.select(i);
    }
    let path = PathBuf::from(target);
    let looks_like_path = target.contains('/') || target.contains('\\') || target.ends_with(".ron");
    let in_dir = s
        .effects_dir
        .as_ref()
        .map(|d| d.join(target))
        .filter(|p| s.dir_files.contains(p));
    match (in_dir, looks_like_path) {
        (Some(p), _) => vec![Effect::ReadFiles(vec![p])],
        (None, true) => vec![Effect::ReadFiles(vec![path])],
        (None, false) => {
            let files: Vec<String> = s.dir_files.iter().filter_map(file_of).collect();
            s.refuse(format!(
                "no effect or file `{target}` (effects: {}; files: {})",
                s.names.join(", "),
                files.join(", ")
            ))
        }
    }
}

/// SFX-084: an effect's file as loaded or changed: another effect's (or the shown one's
/// without unsaved edits, or `force`d) replaces it in the library and becomes what revert
/// returns to; the shown one's with unsaved edits waits in `pending`. The shown effect's
/// replacement is an undo step.
fn adopt(s: &mut EditorState, def: EffectDef, force: bool) -> Vec<Effect> {
    let name = def.name.clone();
    let base = s.originals.get(&name).cloned();
    if name != s.working.name {
        s.originals.insert(name.clone(), def.clone());
        if s.library.get(&name) == Some(&def) {
            return Vec::new();
        }
        let new = !s.library.contains_key(&name);
        s.library.insert(name.clone(), def.clone());
        if new {
            s.names = s.library.keys().cloned().collect();
            // The shown effect's index after the new name.
            if let Some(i) = s.names.iter().position(|n| *n == s.working.name) {
                s.effect = i;
            }
        }
        return vec![Effect::Register(def)];
    }
    if def == s.working {
        // Its own save read back, or the file as the editor has it.
        s.originals.insert(name, def);
        s.dirty = false;
        s.pending = None;
        return Vec::new();
    }
    if s.dirty && !force && base.as_ref() != Some(&def) {
        s.message = format!(
            "{name}: its file changed on disk while you have unsaved edits: reload takes the \
             file, keep keeps your edits"
        );
        s.pending = Some(def);
        return vec![Effect::Print(s.message.clone())];
    }
    if s.dirty && !force {
        // The file is the version the edits started from: nothing new.
        return Vec::new();
    }
    s.remember("reload");
    s.originals.insert(name.clone(), def.clone());
    s.working = def;
    s.pending = None;
    s.curve.key = None;
    s.message = format!("reloaded {name} from its file");
    let mut out = s.changed();
    s.dirty = false;
    out.push(Effect::Print(s.message.clone()));
    out
}

/// A file name from an effect name: ASCII letters, digits, `_` and `-`; others `_`.
pub fn file_stem(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() { "effect".into() } else { s }
}

/// A path as typed: `quick.…` is the effect's `effect.quick.…` (SFX-072).
pub fn alias(path: &str) -> String {
    match path.strip_prefix("quick.") {
        Some(rest) => format!("effect.quick.{rest}"),
        None => path.to_string(),
    }
}

/// The parameter paths a typed path stands for (SFX-072): the path itself (after
/// [`alias`]) when it is a parameter, else its components (`.r .g .b [.a]` or `.x .y .z`) when
/// those are; none when neither.
pub fn expand(def: &EffectDef, path: &str) -> Vec<String> {
    let path = alias(path);
    let list = param::params(def);
    if list.iter().any(|p| p.path == path) {
        return vec![path];
    }
    for comps in [&["r", "g", "b", "a"][..], &["x", "y", "z"][..]] {
        let found: Vec<String> = comps
            .iter()
            .map(|c| format!("{path}.{c}"))
            .filter(|p| list.iter().any(|q| q.path == *p))
            .collect();
        if !found.is_empty() {
            return found;
        }
    }
    Vec::new()
}

/// An input's live value in the editor: intensity, LOD, a parameter; `0` for the ages and the
/// speed.
pub fn live_input(input: Input, intensity: f32, lod: f32, params: &[f32; MAX_PARAMS]) -> f32 {
    match input {
        Input::Intensity => intensity,
        Input::Lod => lod,
        Input::Param(k) => params.get(k as usize).copied().unwrap_or(0.0),
        Input::NodeAge | Input::ParticleAgeNorm | Input::Speed | Input::Strip => 0.0,
    }
}

/// A curve of curves' inner curves at the live outer value (SFX-069).
#[derive(Debug, Clone, PartialEq)]
pub struct InnerWeights {
    pub outer: Input,
    /// The live outer value.
    pub live: f32,
    /// Each inner curve's outer key and share of the value now.
    pub curves: Vec<(f32, f32)>,
}

/// The inner curves' weights of the curve of curves at `path`, at the editor's live inputs;
/// `None` for another kind of property (SFX-069).
pub fn inner_weights(s: &EditorState, path: &str) -> Option<InnerWeights> {
    weights_of(&s.working, path, s.intensity, s.lod, &s.params)
}

fn weights_of(
    def: &EffectDef,
    path: &str,
    intensity: f32,
    lod: f32,
    params: &[f32; MAX_PARAMS],
) -> Option<InnerWeights> {
    let mut def = def.clone();
    let entry = param::props_mut(&mut def)
        .into_iter()
        .find(|e| e.path == path)?;
    fn of<T: Lerp>(
        p: &Prop<T>,
        intensity: f32,
        lod: f32,
        params: &[f32; MAX_PARAMS],
    ) -> Option<InnerWeights> {
        let Prop::Curve2 { outer, curves, .. } = p else {
            return None;
        };
        let live = live_input(*outer, intensity, lod, params);
        let w = curves.weights(live);
        Some(InnerWeights {
            outer: *outer,
            live,
            curves: curves.curves().iter().map(|(at, _)| *at).zip(w).collect(),
        })
    }
    match entry.prop {
        PropMut::Scalar(p) => of(p, intensity, lod, params),
        PropMut::Vec3(p) => of(p, intensity, lod, params),
        PropMut::Vec4(p) => of(p, intensity, lod, params),
    }
}

/// The inner curve a curve of curves opens on (SFX-069): the one nearest the live outer
/// value; `0` for another property.
pub fn auto_inner(
    def: &EffectDef,
    path: &str,
    intensity: f32,
    lod: f32,
    params: &[f32; MAX_PARAMS],
) -> usize {
    weights_of(def, path, intensity, lod, params).map_or(0, |w| {
        let mut best = 0;
        for (j, (at, _)) in w.curves.iter().enumerate() {
            if (at - w.live).abs() < (w.curves[best].0 - w.live).abs() {
                best = j;
            }
        }
        best
    })
}

/// The warning for the selected inner curve when it has no weight now (SFX-069): edits to it
/// do not show at the live inputs.
pub fn inner_warning(s: &EditorState) -> Option<String> {
    let path = s.curve.path.as_deref()?;
    let w = inner_weights(s, path)?;
    let j = s.curve.inner.min(w.curves.len().saturating_sub(1));
    let (at, weight) = w.curves[j];
    if weight > 0.0 {
        return None;
    }
    let (best, (bat, bw)) = w
        .curves
        .iter()
        .copied()
        .enumerate()
        .max_by(|a, b| a.1.1.total_cmp(&b.1.1))?;
    Some(format!(
        "inner curve #{j} @ {at:.2} has weight 0.00 at {} {:.2}: edits to it do not show now. \
         #{best} @ {bat:.2} has weight {bw:.2}; select it, or change the {} to see #{j}.",
        input_name(w.outer),
        w.live,
        input_name(w.outer)
    ))
}

/// An input's name in the editor's texts.
pub fn input_name(input: Input) -> String {
    match input {
        Input::Intensity => "intensity".into(),
        Input::Lod => "lod".into(),
        Input::NodeAge => "effect age".into(),
        Input::ParticleAgeNorm => "particle age".into(),
        Input::Param(k) => format!("param{k}"),
        Input::Speed => "particle speed".into(),
        Input::Strip => "along the ribbon".into(),
    }
}

/// Every modifier set and named control of `def` as the paths [`reset_values`] takes.
pub fn quick_roots(def: &EffectDef) -> Vec<String> {
    let mut out: Vec<String> = def
        .controls
        .iter()
        .map(|c| format!("control.{}", c.name))
        .collect();
    out.push("effect.quick".into());
    out.extend(def.emitters.iter().map(|e| format!("{}.quick", e.name)));
    out
}

/// The neutral modifiers by field name (`color_strength`, `hue`, … `light`).
pub fn neutral(field: &str) -> Option<f32> {
    let n = Quick::NEUTRAL;
    Some(match field {
        "color_strength" => n.color_strength,
        "hue" => n.hue,
        "saturation" => n.saturation,
        "brightness" => n.brightness,
        "size" => n.size,
        "length" => n.length,
        "length_lifetime" => n.length_lifetime,
        "density" => n.density,
        "lifetime" => n.lifetime,
        "light" => n.light,
        _ => return None,
    })
}

/// The values that put the simple control at `path` back to its default (SFX-071): a
/// modifier field (`X.quick.size`), a modifier colour (`X.quick.color[.c]`: white at strength
/// 0, set after the components), a whole modifier set (`X.quick`), or a named control
/// (`control.<name>[.c]`). Only the values not at their default.
pub fn reset_values(def: &EffectDef, path: &str) -> Result<Vec<(String, f32)>, String> {
    let current = |p: &str| param::get(def, p);
    let mut out: Vec<(String, f32)> = Vec::new();
    fn want(
        def: &EffectDef,
        out: &mut Vec<(String, f32)>,
        p: String,
        v: f32,
    ) -> Result<(), String> {
        let now = param::get(def, &p).ok_or_else(|| format!("no parameter `{p}`"))?;
        if now.to_bits() != v.to_bits() {
            out.push((p, v));
        }
        Ok(())
    }
    if let Some(rest) = path.strip_prefix("control.") {
        let name = rest.split('.').next().unwrap_or(rest);
        let c = def
            .controls
            .iter()
            .find(|c| c.name == name)
            .ok_or_else(|| format!("no control `{name}`"))?;
        match c.kind {
            ControlKind::Slider { default, .. } => {
                want(def, &mut out, format!("control.{name}"), default)?
            }
            ControlKind::Color { default, .. } => {
                for (i, comp) in ["r", "g", "b"].iter().enumerate() {
                    want(def, &mut out, format!("control.{name}.{comp}"), default[i])?;
                }
            }
        }
        return Ok(out);
    }
    let Some((at, field)) = path.split_once(".quick") else {
        return Err(format!(
            "`{path}` is not a simple control (X.quick.FIELD or control.NAME)"
        ));
    };
    let field = field.trim_start_matches('.');
    let fields: Vec<&str> = if field.is_empty() {
        vec![
            "color",
            "hue",
            "saturation",
            "brightness",
            "size",
            "length",
            "length_lifetime",
            "density",
            "lifetime",
            "light",
        ]
    } else if field.starts_with("color") {
        vec!["color"]
    } else {
        vec![field]
    };
    for f in fields {
        if f == "color" {
            for comp in ["r", "g", "b"] {
                want(def, &mut out, format!("{at}.quick.color.{comp}"), 1.0)?;
            }
            // After the components (which turn a zero strength on).
            out.push((format!("{at}.quick.color_strength"), 0.0));
        } else {
            let v = neutral(f).ok_or_else(|| format!("no modifier `{f}`"))?;
            want(def, &mut out, format!("{at}.quick.{f}"), v)?;
        }
    }
    // The strength alone when the colour is white already and the strength is 0.
    if let Some(i) = out
        .iter()
        .position(|(p, _)| p.ends_with(".quick.color_strength"))
    {
        let p = &out[i].0;
        let touched = out[..i].iter().any(|(q, _)| q.contains(".quick.color."));
        if !touched && current(p) == Some(0.0) {
            out.remove(i);
        }
    }
    Ok(out)
}

/// SFX-068: the colour property at `path` (each emitter's same property with `all`) recoloured
/// to `target`.
fn recolor(def: &mut EffectDef, path: &str, target: Vec3, all: bool) -> Result<(), String> {
    let suffix = path.split_once('.').map(|(_, r)| r).unwrap_or("");
    let emitter_prop = def.emitters.iter().any(|e| {
        path.strip_prefix(&e.name)
            .is_some_and(|r| r.starts_with('.'))
    });
    let mut hit = false;
    for entry in param::props_mut(def) {
        let take = if all && emitter_prop {
            entry.emitter.is_some() && entry.path.split_once('.').map(|(_, r)| r) == Some(suffix)
        } else {
            entry.path == path
        };
        if !take {
            continue;
        }
        match entry.prop {
            PropMut::Vec4(p) if entry.color => quick::recolor_prop(p, target),
            PropMut::Vec3(p) if entry.path.ends_with(".color") => quick::recolor_prop(p, target),
            _ => return Err(format!("`{}` is not a colour", entry.path)),
        }
        hit = true;
    }
    if hit {
        Ok(())
    } else {
        Err(format!("no property `{path}`"))
    }
}

/// SFX-068: key `key` of inner curve `inner` onto every other inner curve of `path`.
fn key_to_inner(def: &mut EffectDef, path: &str, inner: usize, key: usize) -> Result<(), String> {
    let entry = param::props_mut(def)
        .into_iter()
        .find(|e| e.path == path)
        .ok_or_else(|| format!("no property `{path}`"))?;
    fn spread<T: Comps>(p: &mut Prop<T>, inner: usize, key: usize) -> Result<(), String> {
        let Prop::Curve2 { curves, .. } = p else {
            return Err("not a curve of curves".into());
        };
        let n = curves.curves().len();
        let src = curves
            .curves()
            .get(inner)
            .ok_or_else(|| format!("no inner curve {inner}"))?
            .1
            .keys()
            .get(key)
            .copied()
            .ok_or_else(|| format!("no key {key} on inner curve {inner}"))?;
        for j in (0..n).filter(|j| *j != inner) {
            let c = curves.curve_mut(j).expect("in range");
            match c.keys().iter().position(|k| k.t == src.t) {
                Some(i) => {
                    c.move_key(i, src.t, src.value);
                }
                None => {
                    c.insert_key(src.t, src.value, src.interp)
                        .ok_or("a curve has no room for another key")?;
                }
            }
        }
        Ok(())
    }
    match entry.prop {
        PropMut::Scalar(p) => spread(p, inner, key),
        PropMut::Vec3(p) => spread(p, inner, key),
        PropMut::Vec4(p) => spread(p, inner, key),
    }
}

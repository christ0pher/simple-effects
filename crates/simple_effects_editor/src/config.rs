//! The editor's start settings and their command line (the flags in the crate's README).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How the emitter moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    #[default]
    Still,
    Line,
    Circle,
}

impl Motion {
    pub const ALL: [Motion; 3] = [Motion::Still, Motion::Line, Motion::Circle];

    pub fn next(self) -> Self {
        match self {
            Motion::Still => Motion::Line,
            Motion::Line => Motion::Circle,
            Motion::Circle => Motion::Still,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Motion::Still => "still",
            Motion::Line => "line",
            Motion::Circle => "circle",
        }
    }
}

/// The editor's frame-rate cap (SFX-035): a window without vsync, held to the target by the
/// editor's own limiter, or uncapped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FpsCap {
    Fps30,
    #[default]
    Fps60,
    Fps120,
    Uncapped,
}

impl FpsCap {
    pub const ALL: [FpsCap; 4] = [
        FpsCap::Fps30,
        FpsCap::Fps60,
        FpsCap::Fps120,
        FpsCap::Uncapped,
    ];

    pub fn name(self) -> &'static str {
        match self {
            FpsCap::Fps30 => "30",
            FpsCap::Fps60 => "60",
            FpsCap::Fps120 => "120",
            FpsCap::Uncapped => "uncapped",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        FpsCap::ALL.into_iter().find(|f| f.name() == s)
    }

    /// The target frame rate; none uncapped.
    pub fn target(self) -> Option<u32> {
        match self {
            FpsCap::Fps30 => Some(30),
            FpsCap::Fps60 => Some(60),
            FpsCap::Fps120 => Some(120),
            FpsCap::Uncapped => None,
        }
    }

    /// The frame period the limiter holds; none uncapped.
    pub fn period(self) -> Option<Duration> {
        self.target()
            .map(|n| Duration::from_secs_f64(1.0 / f64::from(n)))
    }
}

/// The lit scenes' floor (SFX-207): a texture set from the textures folder on an uneven floor,
/// or (no `texture`) the scenes' own flat floors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FloorConfig {
    /// The set's name (`model::floor::TextureSet::name`).
    pub texture: Option<String>,
    /// Metres per texture repeat (> 0).
    pub tile: f32,
    /// Metres from the height map's 0 to its 1 (>= 0; 0 is flat).
    pub relief: f32,
}

impl Default for FloorConfig {
    fn default() -> Self {
        FloorConfig {
            texture: None,
            tile: 2.0,
            relief: 0.15,
        }
    }
}

impl FloorConfig {
    /// Why these numbers are refused, if they are.
    pub fn problem(&self) -> Option<String> {
        if !(self.tile.is_finite() && self.tile > 0.0) {
            return Some(format!("floor tile {} (metres, > 0)", self.tile));
        }
        if !(self.relief.is_finite() && self.relief >= 0.0) {
            return Some(format!("floor relief {} (metres, >= 0)", self.relief));
        }
        None
    }
}

/// The largest `ambient` and `lamp` factors (SFX-208).
pub const AMBIENT_MAX: f32 = 100.0;
pub const LAMP_MAX: f32 = 10.0;

/// Why a scene light factor is refused, if it is (SFX-208).
pub fn scene_light_problem(name: &str, x: f32, max: f32) -> Option<String> {
    (!(x.is_finite() && (0.0..=max).contains(&x))).then(|| format!("{name} {x}: 0..={max}"))
}

/// How the editor's test body moves (SFX-217).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BodyMode {
    #[default]
    Off,
    /// Back and forth along X through the effect.
    Sweep,
    /// Around the effect's vertical axis.
    Orbit,
    /// An Avian ball dropped onto the floor (the `avian` feature).
    Drop,
}

impl BodyMode {
    pub const ALL: [BodyMode; 4] = [
        BodyMode::Off,
        BodyMode::Sweep,
        BodyMode::Orbit,
        BodyMode::Drop,
    ];

    pub fn name(self) -> &'static str {
        match self {
            BodyMode::Off => "off",
            BodyMode::Sweep => "sweep",
            BodyMode::Orbit => "orbit",
            BodyMode::Drop => "drop",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        BodyMode::ALL.into_iter().find(|m| m.name() == s)
    }
}

/// Whether this build has Avian (the `avian` feature): `drop` needs it (SFX-217).
pub const PHYSICS: bool = cfg!(feature = "avian");

/// The test body's radius range and largest speed (SFX-217).
pub const BODY_SIZE_MIN: f32 = 0.05;
pub const BODY_SIZE_MAX: f32 = 2.0;
pub const BODY_SPEED_MAX: f32 = 20.0;

/// The editor's test body (SFX-217): an obstacle sphere moving through the effect.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BodyConfig {
    pub mode: BodyMode,
    /// Units per second along its path.
    pub speed: f32,
    /// Its radius.
    pub size: f32,
}

impl Default for BodyConfig {
    fn default() -> Self {
        BodyConfig {
            mode: BodyMode::Off,
            speed: 1.5,
            size: 0.3,
        }
    }
}

impl BodyConfig {
    /// Why it is refused, if it is: a size or speed out of range, `drop` without Avian.
    pub fn problem(&self, physics: bool) -> Option<String> {
        if !(self.size.is_finite() && (BODY_SIZE_MIN..=BODY_SIZE_MAX).contains(&self.size)) {
            return Some(format!(
                "body_size {}: {BODY_SIZE_MIN}..={BODY_SIZE_MAX}",
                self.size
            ));
        }
        if !(self.speed.is_finite() && (0.0..=BODY_SPEED_MAX).contains(&self.speed)) {
            return Some(format!("body_speed {}: 0..={BODY_SPEED_MAX}", self.speed));
        }
        if self.mode == BodyMode::Drop && !physics {
            return Some("body drop needs the editor built with the `avian` feature".into());
        }
        None
    }
}

/// The default textures folder (SFX-204): ignored by git, the user's own sets.
pub const TEXTURES_DIR: &str = "local/textures";

/// The live reflection probe on the edited effect in the lit scene (SFX-034, SFX-036).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ProbeConfig {
    pub on: bool,
    /// The cube faces' side in texels (a power of two, 32..=2048).
    pub resolution: u32,
    /// The probe's whole cube renders once in this many frames, its faces taking turns
    /// (SFX-101).
    pub every_n_frames: u32,
    /// All six faces render on a frame the effect starts or bursts (SFX-101).
    #[serde(default = "on")]
    pub refresh_on_burst: bool,
    pub near: f32,
    pub far: f32,
    /// The side of the box the probe lights, around its centre.
    pub extent: f32,
    /// Follow the flame (centred `along` down the plume) instead of sitting on the chrome
    /// sphere (the default: a probe is most accurate centred on the metal it lights).
    pub follow: bool,
    /// With `follow`: the centre this far down the plume (the effect's `-Z`) from the nozzle.
    pub along: f32,
}

impl Default for ProbeConfig {
    fn default() -> Self {
        ProbeConfig {
            on: true,
            resolution: 128,
            every_n_frames: 3,
            refresh_on_burst: true,
            near: 0.05,
            far: 100.0,
            // The chrome sphere (radius 1) with a margin, its box above the floor (y = -1.2):
            // a box through the floor would light a hard-edged square of it with the probe's
            // cube.
            extent: 2.2,
            follow: false,
            along: 1.5,
        }
    }
}

/// `true` (the serde default of [`ProbeConfig::refresh_on_burst`]: older forms lack it).
fn on() -> bool {
    true
}

impl ProbeConfig {
    /// Non-finite numbers kept from `old`, the rest within their bounds.
    pub fn sanitized(mut self, old: &ProbeConfig) -> ProbeConfig {
        let fin = |x: f32, o: f32| if x.is_finite() { x } else { o };
        self.resolution = self.resolution.clamp(32, 2048).next_power_of_two();
        self.every_n_frames = self.every_n_frames.clamp(1, 60);
        self.near = fin(self.near, old.near).max(1e-3);
        self.far = fin(self.far, old.far).max(self.near * 2.0);
        self.extent = fin(self.extent, old.extent).max(0.1);
        self.along = fin(self.along, old.along);
        self
    }
}

/// The scene behind the effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SceneView {
    /// A dark background with a grid and gizmos.
    #[default]
    Wire,
    /// Lit metal: a floor, a sphere and a hull at the emitter, a sun and an environment light.
    Pbr,
    /// A matte floor and wall lit from one point (SFX-196): for judging lit and mesh particles.
    Point,
}

/// The camera's anti-aliasing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Aa {
    Off,
    #[default]
    Msaa4,
    Msaa8,
    Fxaa,
    Smaa,
}

impl Aa {
    pub const ALL: [Aa; 5] = [Aa::Off, Aa::Msaa4, Aa::Msaa8, Aa::Fxaa, Aa::Smaa];
    pub fn name(self) -> &'static str {
        match self {
            Aa::Off => "off",
            Aa::Msaa4 => "msaa4",
            Aa::Msaa8 => "msaa8",
            Aa::Fxaa => "fxaa",
            Aa::Smaa => "smaa",
        }
    }
}

/// Tonemapping operators by name (Bevy's `Tonemapping`).
pub const TONEMAPS: [&str; 9] = [
    "none",
    "reinhard",
    "reinhard_luminance",
    "aces",
    "agx",
    "boring",
    "tony_mc_mapface",
    "blender_filmic",
    "linear",
];

/// The camera's post-processing and look.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RenderConfig {
    pub bloom: bool,
    pub bloom_intensity: f32,
    pub bloom_threshold: f32,
    pub bloom_threshold_softness: f32,
    /// `false` energy conserving, `true` additive.
    pub bloom_additive: bool,
    /// An index into [`TONEMAPS`].
    pub tonemap: usize,
    /// The camera's exposure, EV100.
    pub exposure: f32,
    /// sRGB.
    pub background: [f32; 3],
    pub aa: Aa,
}

impl Default for RenderConfig {
    fn default() -> Self {
        RenderConfig {
            bloom: true,
            bloom_intensity: 0.15,
            bloom_threshold: 0.0,
            bloom_threshold_softness: 0.0,
            bloom_additive: false,
            tonemap: 6,
            exposure: 9.7,
            background: [0.012, 0.014, 0.024],
            aa: Aa::Msaa4,
        }
    }
}

/// Everything the editor starts with.
#[derive(Debug, Clone, PartialEq)]
pub struct EditorConfig {
    pub effect: Option<String>,
    pub intensity: f32,
    pub lod: f32,
    pub params: [f32; 8],
    pub seed: u64,
    pub motion: Motion,
    /// Fixed 1/60 s frames, then exit (with `screenshot`: save the last frame).
    pub frames: Option<u32>,
    pub screenshot: Option<PathBuf>,
    pub offscreen: bool,
    pub size: (u32, u32),
    pub ui: bool,
    pub scene: SceneView,
    pub light: bool,
    pub light_scale: f32,
    pub render: RenderConfig,
    /// Copies of the effect (stress), `1..=1024`.
    pub copies: u32,
    /// Effect definitions (RON) to load and select at start, in order.
    pub load: Vec<PathBuf>,
    /// Where exports go.
    pub export_dir: PathBuf,
    /// The effects directory: its `*.effect.ron` files are listed in the picker, saved back and
    /// reloaded when they change (SFX-083, SFX-084); none without.
    pub effects_dir: Option<PathBuf>,
    /// The effects directory is chosen where the editor starts ([`default_effects_dir`]): what
    /// a command line without `--effects-dir` asks for (SFX-083). Off by default: an app that
    /// builds its own config gets the directory it names, or none.
    pub effects_dir_auto: bool,
    /// Outside edits of the directory's files show live (default on).
    pub hot_reload: bool,
    /// Export the selected effect when a fixed-frame run ends.
    pub export_on_exit: bool,
    /// `path=value` edits of the selected effect, applied at start in order.
    pub set: Vec<(String, f32)>,
    /// The emitter the editor shows first.
    pub emitter: Option<String>,
    /// The property the curve editor opens with.
    pub curve: Option<String>,
    /// The inner curve it selects (a curve of curves; default: the nearest the live input).
    pub inner: Option<usize>,
    /// The key it selects.
    pub key: Option<usize>,
    /// The frame-rate cap of a window (offscreen and headless runs ignore it).
    pub fps: FpsCap,
    /// The reflection probe of the lit scene.
    pub probe: ProbeConfig,
    /// Show every parameter's description under it.
    pub docs: bool,
    /// Open the dock on the full parameter tree instead of the Simple controls.
    pub advanced: bool,
    /// Draw the effect's lights as gizmos (SFX-048).
    pub light_debug: bool,
    /// Draw the emitters' shapes and the fields as gizmos (SFX-097).
    pub shape_debug: bool,
    /// Open the Particles window (SFX-138).
    pub particles: bool,
    /// The control server's address (`--control 127.0.0.1:PORT`; port 0 picks one).
    pub control: Option<String>,
    /// The lit scenes' floor (SFX-207).
    pub floor: FloorConfig,
    /// × the scenes' ambient and sky light (SFX-208).
    pub ambient: f32,
    /// × the lit scenes' lamp and sun (SFX-208).
    pub lamp: f32,
    /// The test body moving through the effect (SFX-217).
    pub body: BodyConfig,
    /// The folder of texture sets for the floor (SFX-204).
    pub textures_dir: PathBuf,
    /// No rendering at all (the core, the effects' simulation and the control server).
    pub headless: bool,
    /// Where the camera starts (`--camera`, `--look-at`, `--fov`; SFX-318): what is left out
    /// stays as the editor starts it.
    pub camera: crate::model::CameraPlace,
}

impl Default for EditorConfig {
    fn default() -> Self {
        EditorConfig {
            effect: None,
            intensity: 1.0,
            lod: 1.0,
            params: [0.0; 8],
            seed: 0,
            motion: Motion::Still,
            frames: None,
            screenshot: None,
            offscreen: false,
            size: (1280, 720),
            ui: true,
            scene: SceneView::Wire,
            light: true,
            light_scale: 1.0,
            render: RenderConfig::default(),
            copies: 1,
            load: Vec::new(),
            export_dir: PathBuf::from("target/simple_effects_editor"),
            effects_dir: None,
            effects_dir_auto: false,
            hot_reload: true,
            export_on_exit: false,
            set: Vec::new(),
            emitter: None,
            curve: None,
            inner: None,
            key: None,
            fps: FpsCap::Fps60,
            probe: ProbeConfig::default(),
            docs: false,
            advanced: false,
            light_debug: false,
            shape_debug: false,
            particles: false,
            control: None,
            floor: FloorConfig::default(),
            ambient: 1.0,
            lamp: 1.0,
            body: BodyConfig::default(),
            textures_dir: PathBuf::from(TEXTURES_DIR),
            headless: false,
            camera: crate::model::CameraPlace::default(),
        }
    }
}

/// The command line's help (also the README's flag list).
pub const HELP: &str = "simple_effects_editor: tune particle effects live.

USAGE: simple_effects_editor [FLAGS]
       simple_effects_editor ctl [--addr HOST:PORT] COMMAND …   (see `ctl --help`)
       simple_effects_editor ctl guide                          (the guide for agents)
       simple_effects_editor kit COMMAND …                       (the library's capabilities,
                                                                no editor needed: `kit --help`)

  --effect NAME            effect to show (default: thruster_flame in the stock binary, else
                           the first by name)
  --load FILE.ron          load an effect definition (repeatable; the last is shown)
  --set PATH=VALUE         set a parameter of the shown effect (repeatable; quick.X is
                           effect.quick.X, control.NAME a named control)
  --emitter NAME           emitter shown first in the editor
  --curve PATH             open the curve editor on a property (e.g. core.color)
  --inner J                select inner curve J of a curve of curves there (default: the
                           one nearest the live intensity or LOD)
  --key N                  select key N there
  --intensity X  --lod X   the effect's inputs (0..1)
  --param K=X              input parameter K (0..7)
  --seed N                 the effect's seed
  --motion still|line|circle
  --scene wire|pbr|point   gizmo view, a lit metal scene, or a matte one lit from one point
  --light on|off           the effect's lights (if it has any)
  --light-scale X          their intensity factor
  --light-debug            draw the effect's lights as gizmos (place, radius or cone, range)
  --shape-debug            draw the emitters' shapes and the fields as gizmos (J)
  --particles              open the Particles window: the emitter's particles (N)
  --bloom on|off  --bloom-intensity X  --bloom-threshold X  --bloom-softness X
  --bloom-composite energy|additive
  --tonemap NAME           none|reinhard|reinhard_luminance|aces|agx|boring|tony_mc_mapface|blender_filmic|linear
  --exposure EV100         camera exposure (default 9.7)
  --camera X,Y,Z           where the camera starts (a world point: the effect's origin is
                           `ctl status`'s lift above the scene's floor, which is at 0, or
                           -1.2 in the pbr scene)
  --look-at X,Y,Z          the point it looks at
  --fov DEG                its vertical field of view in degrees (1..170, default 45)
  --background R,G,B       clear colour, sRGB 0..1
  --aa off|msaa4|msaa8|fxaa|smaa
  --fps 30|60|120|uncapped frame-rate cap of the window (default 60; vsync off)
  --probe on|off           the lit scene's live reflection probe (default on)
  --probe-resolution N     its cube faces' side (power of two, default 128)
  --probe-every N          its whole cube in N frames, the faces in turns (default 3)
  --probe-refresh-on-burst on|off  all six faces on a frame the effect starts or bursts (default on)
  --probe-near X  --probe-far X  --probe-extent X (its box, default 2.2)
  --probe-follow on|off    follow the flame instead of sitting on the chrome sphere
  --probe-along X          following: its centre this far down the plume
  --floor NAME|flat        the lit scenes' floor: a texture set from --textures-dir on an
                           uneven floor (default flat)
  --floor-tile M           metres per texture repeat (default 2)
  --floor-relief M         the height map's relief in metres (default 0.15; 0 flat)
  --textures-dir DIR       the texture sets' folder (default local/textures)
  --ambient X              × the scenes' ambient and sky light (default 1; 0 dark)
  --lamp X                 × the lit scenes' lamp and sun (default 1; 0 off: only the
                           effect's own lights)
  --body MODE              a test body through the effect: off, sweep, orbit, drop (an Avian
                           ball; default off)
  --body-speed X           its speed in units/s (default 1.5, 0..20)
  --body-size X            its radius (default 0.3, 0.05..2)
  --docs                   show every parameter's description inline
  --advanced               open on the full parameter tree (default: the Simple panel)
  --copies N               draw N copies of the effect (stress test)
  --export-dir DIR         where E writes NAME.ron and NAME.rs (default target/simple_effects_editor)
  --effects-dir DIR|none   the effect files' directory: listed in the picker, saved back (Ctrl+S),
                           reloaded when edited outside (default: started inside the
                           library's repository, its presets; else ./assets/effects when
                           there is one; else none. A save of a shipped preset keeps a
                           backup in EXPORT_DIR/backups)
  --hot-reload on|off      show outside edits of the files live (default on)
  --export                 export when a --frames run ends
  --frames N               run N fixed 1/60 s frames, then exit
  --screenshot FILE.png    with --frames: save the last frame
  --offscreen              no window (needs a GPU; implies --frames 120 without --control)
  --size WxH               window or image size (default 1280x720)
  --no-ui                  hide the editor's windows
  --headless               no rendering (simulation, core and --control only)
  --control ADDR           control server, JSON lines over TCP (port 0 picks one); first
                           stdout line {\"event\":\"listening\",\"addr\":…}

KEYS: Up/Down intensity, Left/Right LOD, [ ] time scale, Space pause, . step, R restart,
S next seed, M motion, Tab next effect, H hide the windows, V wire/PBR/point scene, L effect light,
B bloom, T next tonemapping, A next anti-aliasing, = / - copies x2 / /2, C curve editor,
G light gizmos, J shape gizmos, N particles, E export, O reload the --load files, Z revert the effect to its registered
definition, Ctrl+Z undo, Ctrl+Shift+Z or Ctrl+Y redo, Ctrl+S save to its file.
Mouse: drag to orbit, wheel to zoom (outside the windows).";

fn num<T: std::str::FromStr>(flag: &str, v: &str) -> Result<T, String>
where
    T::Err: std::fmt::Display,
{
    v.parse().map_err(|e| format!("{flag} {v}: {e}"))
}

/// A finite number.
fn finite(flag: &str, v: &str) -> Result<f32, String> {
    let x: f32 = num(flag, v)?;
    if x.is_finite() {
        Ok(x)
    } else {
        Err(format!("{flag} {v}: not a finite number"))
    }
}

/// A point: three finite numbers separated by commas.
fn point(flag: &str, v: &str) -> Result<[f32; 3], String> {
    let parts: Vec<&str> = v.split(',').collect();
    if parts.len() != 3 {
        return Err(format!("{flag} X,Y,Z, not {v}"));
    }
    let mut p = [0.0; 3];
    for (c, part) in p.iter_mut().zip(&parts) {
        *c = finite(flag, part.trim())?;
    }
    Ok(p)
}

/// The folder of a project's effect files, looked for in the working directory (SFX-083): a
/// Bevy project's `assets` folder, as the adapter's `effects://` source expects them.
pub const PROJECT_EFFECTS_DIR: &str = "assets/effects";

/// Where the presets' directory lies in the library's repository.
const SHIPPED_IN_REPOSITORY: &str = "crates/bevy_simple_effects/assets/effects";

/// The effects directory of a command line without `--effects-dir` (SFX-083). `shipped` is the
/// directory the presets were built from (`bevy_simple_effects::effects::DIR`), `cwd` the
/// working directory, `exists` the file system's answer for a path.
///
/// - `shipped`, when it exists, lies in the library's repository
///   (`ROOT/crates/bevy_simple_effects/assets/effects`) and `cwd` is inside that `ROOT`: a
///   checkout, whose presets are the files being worked on.
/// - Else `cwd/assets/effects`, when it exists: a project's own effect files.
/// - Else none: the built-in effects without a directory. An installed editor's `shipped` is a
///   folder of the package registry, never a place to list or save into.
///
/// Pure.
pub fn default_effects_dir(
    shipped: &Path,
    cwd: &Path,
    exists: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let root = shipped.ancestors().nth(4);
    let in_checkout = root.is_some_and(|root| {
        shipped.strip_prefix(root) == Ok(Path::new(SHIPPED_IN_REPOSITORY))
            && cwd.starts_with(root)
            && exists(shipped)
    });
    if in_checkout {
        return Some(shipped.to_path_buf());
    }
    let project = cwd.join(PROJECT_EFFECTS_DIR);
    exists(&project).then_some(project)
}

fn on_off(flag: &str, v: &str) -> Result<bool, String> {
    match v {
        "on" | "true" | "1" => Ok(true),
        "off" | "false" | "0" => Ok(false),
        _ => Err(format!("{flag} takes on|off, not {v}")),
    }
}

impl EditorConfig {
    /// Parses the flags (without the program name). `Ok(None)` for `--help`.
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Option<Self>, String> {
        let mut c = EditorConfig::default();
        let mut dir_given = false;
        let mut it = args.into_iter();
        while let Some(flag) = it.next() {
            if flag == "--help" || flag == "-h" {
                return Ok(None);
            }
            let switch = matches!(
                flag.as_str(),
                "--offscreen"
                    | "--no-ui"
                    | "--export"
                    | "--docs"
                    | "--headless"
                    | "--light-debug"
                    | "--shape-debug"
                    | "--particles"
                    | "--advanced"
            );
            let v = if switch {
                String::new()
            } else {
                it.next().ok_or(format!("{flag} needs a value"))?
            };
            let f = flag.as_str();
            match f {
                "--effect" => c.effect = Some(v),
                "--load" => c.load.push(PathBuf::from(v)),
                "--set" => {
                    let (path, value) = v.split_once('=').ok_or("--set PATH=VALUE")?;
                    c.set.push((path.to_string(), num(f, value)?));
                }
                "--emitter" => c.emitter = Some(v),
                "--curve" => c.curve = Some(v),
                "--key" => c.key = Some(num(f, &v)?),
                "--inner" => c.inner = Some(num(f, &v)?),
                "--intensity" => c.intensity = finite(f, &v)?.clamp(0.0, 1.0),
                "--lod" => c.lod = finite(f, &v)?.clamp(0.0, 1.0),
                "--param" => {
                    let (k, x) = v.split_once('=').ok_or("--param K=X")?;
                    let k: usize = num(f, k)?;
                    *c.params.get_mut(k).ok_or("--param K in 0..7")? = finite(f, x)?;
                }
                "--seed" => c.seed = num(f, &v)?,
                "--motion" => {
                    c.motion = match v.as_str() {
                        "still" => Motion::Still,
                        "line" => Motion::Line,
                        "circle" => Motion::Circle,
                        m => return Err(format!("unknown motion {m}")),
                    }
                }
                "--scene" => {
                    c.scene = match v.as_str() {
                        "wire" => SceneView::Wire,
                        "pbr" => SceneView::Pbr,
                        "point" => SceneView::Point,
                        s => return Err(format!("unknown scene {s}")),
                    }
                }
                "--light" => c.light = on_off(f, &v)?,
                "--light-scale" => c.light_scale = finite(f, &v)?.max(0.0),
                "--bloom" => c.render.bloom = on_off(f, &v)?,
                "--bloom-intensity" => c.render.bloom_intensity = num(f, &v)?,
                "--bloom-threshold" => c.render.bloom_threshold = num(f, &v)?,
                "--bloom-softness" => c.render.bloom_threshold_softness = num(f, &v)?,
                "--bloom-composite" => {
                    c.render.bloom_additive = match v.as_str() {
                        "energy" => false,
                        "additive" => true,
                        m => return Err(format!("unknown bloom composite {m}")),
                    }
                }
                "--tonemap" => {
                    c.render.tonemap = TONEMAPS
                        .iter()
                        .position(|t| *t == v)
                        .ok_or(format!("unknown tonemapping {v}"))?
                }
                "--exposure" => c.render.exposure = num(f, &v)?,
                "--camera" => c.camera.position = Some(point(f, &v)?),
                "--look-at" => c.camera.look_at = Some(point(f, &v)?),
                "--fov" => c.camera.fov = Some(finite(f, &v)?),
                "--background" => {
                    let parts: Vec<&str> = v.split(',').collect();
                    if parts.len() != 3 {
                        return Err("--background R,G,B".into());
                    }
                    for (i, p) in parts.iter().enumerate() {
                        c.render.background[i] = num(f, p)?;
                    }
                }
                "--aa" => {
                    c.render.aa = *Aa::ALL
                        .iter()
                        .find(|a| a.name() == v)
                        .ok_or(format!("unknown anti-aliasing {v}"))?
                }
                "--copies" => c.copies = num::<u32>(f, &v)?.clamp(1, 1024),
                "--export-dir" => c.export_dir = PathBuf::from(v),
                "--effects-dir" => {
                    c.effects_dir = (v != "none").then(|| PathBuf::from(v));
                    dir_given = true;
                }
                "--hot-reload" => c.hot_reload = on_off(f, &v)?,
                "--export" => c.export_on_exit = true,
                "--frames" => {
                    let n: u32 = num(f, &v)?;
                    if n == 0 {
                        return Err("--frames takes at least 1".into());
                    }
                    c.frames = Some(n);
                }
                "--screenshot" => c.screenshot = Some(PathBuf::from(v)),
                "--offscreen" => c.offscreen = true,
                "--no-ui" => c.ui = false,
                "--size" => {
                    let (w, h) = v.split_once('x').ok_or("--size WxH")?;
                    let size: (u32, u32) = (num(f, w)?, num(f, h)?);
                    if !(1..=16384).contains(&size.0) || !(1..=16384).contains(&size.1) {
                        return Err(format!("--size {v}: each side in 1..=16384"));
                    }
                    c.size = size;
                }
                "--fps" => {
                    c.fps = FpsCap::parse(&v)
                        .ok_or(format!("--fps takes 30|60|120|uncapped, not {v}"))?
                }
                "--probe" => c.probe.on = on_off(f, &v)?,
                "--probe-resolution" => c.probe.resolution = num(f, &v)?,
                "--probe-every" => c.probe.every_n_frames = num(f, &v)?,
                "--probe-refresh-on-burst" => c.probe.refresh_on_burst = on_off(f, &v)?,
                "--probe-near" => c.probe.near = finite(f, &v)?,
                "--probe-far" => c.probe.far = finite(f, &v)?,
                "--probe-extent" => c.probe.extent = finite(f, &v)?,
                "--probe-along" => c.probe.along = finite(f, &v)?,
                "--probe-follow" => c.probe.follow = on_off(f, &v)?,
                "--floor" => {
                    c.floor.texture = (v != "flat").then_some(v);
                }
                "--floor-tile" => c.floor.tile = finite(f, &v)?,
                "--ambient" => c.ambient = finite(f, &v)?,
                "--lamp" => c.lamp = finite(f, &v)?,
                "--body" => {
                    c.body.mode = BodyMode::parse(&v)
                        .ok_or_else(|| format!("--body {v}: off, sweep, orbit or drop"))?;
                }
                "--body-speed" => c.body.speed = finite(f, &v)?,
                "--body-size" => c.body.size = finite(f, &v)?,
                "--floor-relief" => c.floor.relief = finite(f, &v)?,
                "--textures-dir" => c.textures_dir = PathBuf::from(v),
                "--docs" => c.docs = true,
                "--advanced" => c.advanced = true,
                "--light-debug" => c.light_debug = true,
                "--shape-debug" => c.shape_debug = true,
                "--particles" => c.particles = true,
                "--headless" => c.headless = true,
                "--control" => c.control = Some(v),
                other => return Err(format!("unknown flag {other} (see --help)")),
            }
        }
        if let Some(problem) = c.floor.problem() {
            return Err(format!("--floor: {problem}"));
        }
        if let Some(problem) = scene_light_problem("ambient", c.ambient, AMBIENT_MAX) {
            return Err(format!("--{problem}"));
        }
        if let Some(problem) = scene_light_problem("lamp", c.lamp, LAMP_MAX) {
            return Err(format!("--{problem}"));
        }
        if let Some(problem) = c.body.problem(PHYSICS) {
            return Err(format!("--{problem}"));
        }
        if let Some(problem) = crate::model::camera_problem(&c.camera) {
            return Err(format!("--camera, --look-at, --fov: {problem}"));
        }
        if c.headless && (c.offscreen || c.screenshot.is_some()) {
            return Err("--headless renders nothing: no --offscreen or --screenshot".into());
        }
        // A controlled offscreen run lasts until `ctl quit` (unless --frames is given).
        if c.offscreen && c.frames.is_none() && c.control.is_none() {
            c.frames = Some(120);
        }
        c.probe = c.probe.sanitized(&ProbeConfig::default());
        // SFX-083: without the flag the directory is chosen where the editor starts.
        c.effects_dir_auto = !dir_given;
        Ok(Some(c))
    }
}

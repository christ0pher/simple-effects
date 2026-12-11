//! The control server (shell, spec `simple_effects.md` SFX-037, SFX-039): a TCP listener of
//! JSON lines, one thread per connection; requests reach the app through a channel and run
//! between frames: read-only ones answered from the state at once, the others planned by
//! [`super::protocol::plan`] and run by [`crate::apply_actions`] through the same
//! `EditorAction` → `update` → effects path the windows use, tagged [`Source::Agent`]. `watch`
//! streams one line per applied action.

use super::protocol::{
    self, CameraView, EmitterCost, Plan, Request, Source, Stats, WatchSource, error,
};
use crate::scene::{EffectCopy, MainCamera};
use crate::{Model, OffscreenTarget, Orbit};
use bevy::diagnostic::{DiagnosticsStore, FrameCount, FrameTimeDiagnosticsPlugin};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy_simple_effects::compat::offscreen;
use bevy_simple_effects::{EffectInputs, EffectState, EffectsRender, EmitterDraw};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Mutex, mpsc};

/// One request from a connection, with where its reply lines go.
pub struct Incoming {
    pub request: Request,
    pub reply: mpsc::Sender<String>,
}

/// The listening server: its address and the requests' channel.
#[derive(Resource)]
pub struct ControlServer {
    pub addr: SocketAddr,
    rx: Mutex<mpsc::Receiver<Incoming>>,
    /// A connection reports here when it has written the reply to a `quit` (SFX-037).
    written: Mutex<mpsc::Receiver<()>>,
}

/// How long the editor waits for the reply to `quit` to be written before it exits (SFX-037).
pub const QUIT_REPLY_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

impl ControlServer {
    /// Binds `addr` (port 0 picks one) and accepts connections on a thread of its own.
    pub fn bind(addr: &str) -> std::io::Result<Self> {
        let listener = TcpListener::bind(addr)?;
        let addr = listener.local_addr()?;
        let (tx, rx) = mpsc::channel();
        let (written_tx, written) = mpsc::channel();
        std::thread::Builder::new()
            .name("simple_effects_editor control".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    let Ok(stream) = stream else { continue };
                    let (tx, written) = (tx.clone(), written_tx.clone());
                    std::thread::spawn(move || serve(stream, tx, written));
                }
            })?;
        Ok(ControlServer {
            addr,
            rx: Mutex::new(rx),
            written: Mutex::new(written),
        })
    }

    /// The requests that have arrived since the last call, in their order.
    pub fn incoming(&self) -> Vec<Incoming> {
        match self.rx.lock() {
            Ok(rx) => rx.try_iter().collect(),
            Err(_) => Vec::new(),
        }
    }

    /// SFX-037: waits until a connection has written the reply to a `quit` it was handed, at
    /// most `wait`; whether it has. The editor exits only after this, so the reply is never
    /// lost to the exit.
    pub fn reply_written(&self, wait: std::time::Duration) -> bool {
        match self.written.lock() {
            Ok(written) => written.recv_timeout(wait).is_ok(),
            Err(_) => false,
        }
    }

    /// The line the editor prints first on stdout.
    pub fn listening_line(&self) -> String {
        // Written by hand so `event` comes first (serde_json sorts an object's keys).
        format!(
            r#"{{"event":"listening","addr":{}}}"#,
            Value::String(self.addr.to_string())
        )
    }
}

/// One connection: a request per line, its reply line(s) back; `watch` streams until its count
/// or the connection ends.
fn serve(stream: TcpStream, tx: mpsc::Sender<Incoming>, written: mpsc::Sender<()>) {
    let Ok(read) = stream.try_clone() else { return };
    let mut out = stream;
    let mut read = BufReader::new(read);
    loop {
        let line = match read_line(&mut read, MAX_LINE) {
            Ok(Some(Line::Text(line))) => line,
            Ok(Some(Line::TooLong)) => {
                let e = error(format!(
                    "a request line is at most {MAX_LINE} bytes: dropped"
                ));
                if writeln!(out, "{e}").is_err() {
                    return;
                }
                continue;
            }
            Ok(None) | Err(_) => return,
        };
        if line.trim().is_empty() {
            continue;
        }
        let request = match protocol::parse_request(&line) {
            Ok(r) => r,
            Err(e) => {
                if writeln!(out, "{}", error(e)).is_err() {
                    return;
                }
                continue;
            }
        };
        let watch = matches!(request, Request::Watch { .. });
        // The editor waits for a `quit`'s reply to be on the connection before it exits.
        let quit = matches!(request, Request::Quit);
        let (reply, replies) = mpsc::channel();
        if tx.send(Incoming { request, reply }).is_err() {
            let _ = writeln!(out, "{}", error("the editor quit"));
            return;
        }
        if watch {
            for line in replies {
                if writeln!(out, "{line}").is_err() {
                    return;
                }
            }
            // The stream ends: close the writing side first and read until the client leaves,
            // so the client reads the end of the stream (on Windows a socket dropped at once
            // can reach it as a reset instead).
            let _ = out.flush();
            let _ = out.shutdown(std::net::Shutdown::Write);
            while let Ok(Some(_)) = read_line(&mut read, MAX_LINE) {}
            return;
        }
        match replies.recv() {
            Ok(line) => {
                let wrote = writeln!(out, "{line}").and_then(|()| out.flush());
                if quit {
                    // Written or not (a client that left): the editor need not wait longer.
                    let _ = written.send(());
                }
                if wrote.is_err() {
                    return;
                }
            }
            Err(_) => {
                let _ = writeln!(out, "{}", error("the editor quit"));
                return;
            }
        }
    }
}

/// The longest request line the server reads (1 MiB); a longer one is dropped with an error
/// reply and the connection stays (SFX-037).
pub const MAX_LINE: usize = 1 << 20;

/// One line [`read_line`] read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    Text(String),
    /// Longer than the limit: skipped to its end and dropped.
    TooLong,
}

/// The next line of `r` without its line end, at most `max` bytes (a longer one is read to its
/// newline and dropped, so memory stays bounded); `None` at the end of the stream. Invalid
/// UTF-8 is replaced.
pub fn read_line(r: &mut impl BufRead, max: usize) -> std::io::Result<Option<Line>> {
    // Up to `max` bytes plus a `\r\n` are kept; the rest of a longer line is only skipped.
    let keep = max.saturating_add(2);
    let mut buf = Vec::new();
    let mut seen = false;
    loop {
        let chunk = r.fill_buf()?;
        if chunk.is_empty() {
            break;
        }
        seen = true;
        let (take, done) = match chunk.iter().position(|b| *b == b'\n') {
            Some(i) => (i + 1, true),
            None => (chunk.len(), false),
        };
        let room = keep.saturating_sub(buf.len());
        buf.extend_from_slice(&chunk[..take.min(room)]);
        r.consume(take);
        if done {
            break;
        }
    }
    if !seen {
        return Ok(None);
    }
    if buf.last() == Some(&b'\n') {
        buf.pop();
        if buf.last() == Some(&b'\r') {
            buf.pop();
        }
    }
    if buf.len() > max {
        return Ok(Some(Line::TooLong));
    }
    Ok(Some(Line::Text(String::from_utf8_lossy(&buf).into_owned())))
}

/// The agent's requests waiting for the frame's actions, and the steps under way.
#[derive(Resource, Default)]
pub struct Inbox {
    pub pending: Vec<(Plan, mpsc::Sender<String>)>,
    pub steps: Vec<(u32, mpsc::Sender<String>)>,
    /// Requests held to the next frame while the windows' drafts are sent (SFX-288): planned
    /// then against the state with what the user typed, before the requests that came after.
    pub deferred: Vec<(Request, mpsc::Sender<String>)>,
    /// The windows' drafts are to be sent this frame, before the pending requests (SFX-288).
    pub send_drafts: bool,
}

/// One `watch` stream.
pub struct Watcher {
    pub source: WatchSource,
    /// Events left; none: until the connection ends.
    pub left: Option<u64>,
    pub tx: mpsc::Sender<String>,
}

/// The open `watch` streams.
#[derive(Resource, Default)]
pub struct Watchers(pub Vec<Watcher>);

impl Watchers {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Sends `event` of an action from `source` to every stream that takes it; a stream whose
    /// count is used up or whose connection ended is dropped (its connection closes).
    pub fn send(&mut self, source: Source, event: &Value) {
        let line = event.to_string();
        self.0.retain_mut(|w| {
            if !w.source.takes(source) {
                return true;
            }
            if w.tx.send(line.clone()).is_err() {
                return false;
            }
            match &mut w.left {
                Some(n) => {
                    *n = n.saturating_sub(1);
                    *n > 0
                }
                None => true,
            }
        });
    }
}

/// What `status` reads from the app.
#[derive(SystemParam)]
pub struct StatsParam<'w, 's> {
    draws: Query<'w, 's, (&'static EmitterDraw, Option<&'static Visibility>)>,
    copies: Query<
        'w,
        's,
        (
            &'static EffectCopy,
            &'static EffectState,
            Option<&'static GlobalTransform>,
            Option<&'static EffectInputs>,
        ),
    >,
    diagnostics: Option<Res<'w, DiagnosticsStore>>,
    frame: Option<Res<'w, FrameCount>>,
    orbit: Option<Res<'w, Orbit>>,
    camera: Query<'w, 's, (&'static Camera, &'static Projection), With<MainCamera>>,
}

/// The viewport the overdraw is estimated for without a rendered one (a headless editor).
pub const DEFAULT_VIEWPORT: (u32, u32) = (1280, 720);

impl StatsParam<'_, '_> {
    /// The app's numbers; with `cost`, each emitter's cost too (SFX-110).
    pub fn stats(&self, cost: bool) -> Stats {
        self.stats_with(cost, false)
    }

    /// [`Self::stats`], with copy 0's batches when `batches` (for `particles`, SFX-137).
    pub fn stats_with(&self, cost: bool, batches: bool) -> Stats {
        let camera = self
            .orbit
            .as_ref()
            .map(|o| crate::scene::camera_view(o, self.camera.single().ok().map(|c| c.1)));
        let viewport = self
            .camera
            .single()
            .ok()
            .and_then(|(c, _)| c.physical_viewport_size())
            .map_or(DEFAULT_VIEWPORT, |s| (s.x, s.y));
        Stats {
            camera,
            viewport,
            emitters: if cost {
                self.costs(camera, viewport)
            } else {
                Vec::new()
            },
            frame: self.frame.as_ref().map_or(0, |f| u64::from(f.0)),
            fps: self
                .diagnostics
                .as_ref()
                .and_then(|d| d.get(&FrameTimeDiagnosticsPlugin::FPS))
                .and_then(|d| d.smoothed()),
            live: self.draws.iter().map(|d| d.0.live).sum(),
            capacity: self.draws.iter().map(|d| d.0.capacity).sum(),
            draws: self.draws.iter().filter(|d| crate::ui::drawn(d.1)).count(),
            effects: self.copies.iter().count(),
            // SFX-230: without the prewarm (what a seek sets).
            age: self.first().map_or(0.0, |s| s.0.elapsed()),
            // SFX-277: copy 0's variant.
            variant: self.first().and_then(|s| s.0.variant()),
            lights: self.first().map_or(Vec::new(), |s| s.0.lights().to_vec()),
            batches: match (batches, self.first()) {
                (true, Some(s)) => s.0.batches().to_vec(),
                _ => Vec::new(),
            },
        }
    }

    fn first(&self) -> Option<&EffectState> {
        self.copies.iter().find(|c| c.0.0 == 0).map(|c| c.1)
    }

    /// SFX-110: per emitter of copy 0's definition, its particles and visible draws over every
    /// copy, the overdraw of its quads seen from the camera, and the time one update of copy 0
    /// takes with only it on (the fastest of three, on a copy of the instance).
    fn costs(&self, camera: Option<CameraView>, viewport: (u32, u32)) -> Vec<EmitterCost> {
        use bevy_simple_effects::simple_effects::glam;
        let Some(first) = self.copies.iter().find(|c| c.0.0 == 0) else {
            return Vec::new();
        };
        let def = first.1.0.running().clone();
        let view = camera.map(|c| {
            let at = glam::Vec3::from_array(c.position.to_array());
            let to = glam::Vec3::from_array(c.look_at.to_array());
            crate::cost::View {
                position: at,
                forward: (to - at).normalize_or(glam::Vec3::NEG_Z),
                fov_y: c.fov.to_radians(),
                size: viewport,
            }
        });
        let inputs = first.3.map(|i| i.to_core()).unwrap_or_default();
        let transform = first.2.map_or(glam::Affine3A::IDENTITY, |t| {
            glam::Affine3A::from_cols_array(&t.affine().to_cols_array())
        });
        def.emitters
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let batches = self.copies.iter().filter_map(|c| c.1.0.batches().get(i));
                let mine = self.draws.iter().filter(|d| d.0.emitter == i);
                let cpu_us = (0..3)
                    .map(|_| {
                        let mut alone = (*def).clone();
                        for (j, o) in alone.emitters.iter_mut().enumerate() {
                            o.enabled = j == i && o.enabled;
                        }
                        let mut instance = first.1.0.clone();
                        instance.set_def(std::sync::Arc::new(alone));
                        let start = std::time::Instant::now();
                        instance.update(1.0 / 60.0, &inputs, transform);
                        start.elapsed().as_secs_f32() * 1e6
                    })
                    .fold(f32::INFINITY, f32::min);
                EmitterCost {
                    name: e.name.clone(),
                    enabled: e.enabled,
                    // A GPU emitter's held slots (SFX-147); a CPU emitter's batch count.
                    live: self.copies.iter().map(|c| c.1.0.live_of(i) as u32).sum(),
                    capacity: mine.clone().map(|d| d.0.capacity).sum(),
                    draws: mine.filter(|d| crate::ui::drawn(d.1) && e.enabled).count(),
                    overdraw: view.map_or(0.0, |v| {
                        batches.map(|b| crate::cost::overdraw(b, e, &v)).sum()
                    }),
                    cpu_us: Some(cpu_us),
                }
            })
            .collect()
    }
}

/// Where a control screenshot comes from.
#[derive(SystemParam)]
pub struct ShotTarget<'w, 's> {
    render: Res<'w, EffectsRender>,
    target: Option<Res<'w, OffscreenTarget>>,
    window: Query<'w, 's, (), With<bevy::window::PrimaryWindow>>,
}

/// SFX-037: the frame's requests: answered now, or planned for [`crate::apply_actions`].
#[allow(clippy::too_many_arguments)]
pub fn receive(
    server: Res<ControlServer>,
    model: Res<Model>,
    mut inbox: ResMut<Inbox>,
    mut watchers: ResMut<Watchers>,
    stats: StatsParam,
    shot: ShotTarget,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    scratch: Option<Res<crate::ui::UiScratch>>,
) {
    let waiting = scratch.is_some_and(|s| s.drafts_waiting());
    let mut deferring = false;
    let held = std::mem::take(&mut inbox.deferred)
        .into_iter()
        .map(|(request, reply)| (request, reply, true));
    let new = server
        .incoming()
        .into_iter()
        .map(|Incoming { request, reply }| (request, reply, false));
    for (request, reply, held) in held.chain(new) {
        let cost = matches!(request, Request::Status);
        let batches = matches!(request, Request::Particles { .. });
        let planned = protocol::plan(&model.0, &stats.stats_with(cost, batches), request.clone());
        if protocol::defers(&planned, waiting, deferring, held) {
            deferring = true;
            inbox.send_drafts = true;
            inbox.deferred.push((request, reply));
            continue;
        }
        match planned {
            Plan::Reply(v) => {
                let _ = reply.send(v.to_string());
            }
            plan @ (Plan::Apply { .. } | Plan::Step { .. }) => inbox.pending.push((plan, reply)),
            Plan::Watch { source, count } => {
                if count == Some(0) {
                    let _ = reply.send(error("watch --count must be at least 1").to_string());
                    continue;
                }
                let _ = reply.send(json!({"ok": true, "watching": source}).to_string());
                watchers.0.push(Watcher {
                    source,
                    left: count,
                    tx: reply,
                });
            }
            Plan::Screenshot {
                path,
                viewport,
                crop,
            } => screenshot(&shot, path, viewport, crop, reply, &mut commands),
            Plan::Quit => {
                let _ = reply.send(json!({"ok": true, "quit": true}).to_string());
                // The reply first, then the exit: the connection's thread writes it, and a
                // process that exits before that would leave `ctl quit` without its answer.
                server.reply_written(QUIT_REPLY_WAIT);
                exit.write(AppExit::Success);
            }
        }
    }
}

/// While above 0, the editor's windows are not drawn: a viewport screenshot is being taken
/// (SFX-109).
#[derive(Resource, Debug, Default)]
pub struct HideWindows(pub u32);

/// SFX-037, SFX-109: the next frame of the window or the offscreen image saved to `path`;
/// with `viewport` the windows are not drawn until it is captured; with `crop` only that
/// rectangle is saved (refused when it does not fit the frame).
fn screenshot(
    shot: &ShotTarget,
    path: std::path::PathBuf,
    viewport: bool,
    crop: Option<[u32; 4]>,
    reply: mpsc::Sender<String>,
    commands: &mut Commands,
) {
    if !shot.render.0 {
        let _ = reply.send(error("a headless editor draws nothing: no screenshot").to_string());
        return;
    }
    let capture = match &shot.target {
        Some(t) => offscreen::Screenshot::image(t.0.clone()),
        None if shot.window.single().is_ok() => offscreen::Screenshot::primary_window(),
        None => {
            let _ = reply.send(error("no window or image to capture").to_string());
            return;
        }
    };
    if let Some(dir) = path.parent()
        && !dir.as_os_str().is_empty()
        && let Err(e) = std::fs::create_dir_all(dir)
    {
        let _ = reply.send(error(format!("{}: {e}", dir.display())).to_string());
        return;
    }
    if viewport {
        commands.queue(|w: &mut World| w.get_resource_or_init::<HideWindows>().0 += 1);
    }
    let reply = Mutex::new(reply);
    commands.spawn(capture).observe(
        move |captured: On<offscreen::ScreenshotCaptured>, mut commands: Commands| {
            if viewport {
                commands.queue(|w: &mut World| {
                    let mut hide = w.get_resource_or_init::<HideWindows>();
                    hide.0 = hide.0.saturating_sub(1);
                });
            }
            let (w, h) = (captured.image.width(), captured.image.height());
            let saved = match crop {
                None => {
                    let mut save = offscreen::save_to_disk(&path);
                    save(captured);
                    Ok([w, h])
                }
                Some(rect) => save_crop(&captured.image, rect, &path),
            };
            let line = match saved {
                Ok(size) => json!({
                    "ok": true,
                    "path": path.display().to_string(),
                    "size": size,
                    "frame": [w, h],
                    "viewport": viewport,
                }),
                Err(why) => error(why),
            };
            if let Ok(r) = reply.lock() {
                let _ = r.send(line.to_string());
            }
        },
    );
}

/// The rectangle `[x, y, width, height]` of `image` saved as a PNG at `path` (SFX-109).
fn save_crop(
    image: &Image,
    [x, y, w, h]: [u32; 4],
    path: &std::path::Path,
) -> Result<[u32; 2], String> {
    let (fw, fh) = (image.width(), image.height());
    if x.saturating_add(w) > fw || y.saturating_add(h) > fh {
        return Err(format!(
            "crop {x},{y} {w}x{h} does not fit the frame of {fw}x{fh}"
        ));
    }
    let full = image
        .clone()
        .try_into_dynamic()
        .map_err(|e| format!("screenshot: {e:?}"))?;
    full.crop_imm(x, y, w, h)
        .to_rgba8()
        .save(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok([w, h])
}

/// SFX-037: a step's reply once its frames ran (the state's step count back at 0).
pub fn finish_steps(model: Res<Model>, mut inbox: ResMut<Inbox>, stats: StatsParam) {
    if inbox.steps.is_empty() || model.0.step != 0 {
        return;
    }
    let s = stats.stats(false);
    for (frames, reply) in inbox.steps.drain(..) {
        let _ = reply.send(
            json!({"ok": true, "stepped": frames, "frame": s.frame, "age": protocol::num(s.age), "paused": model.0.paused})
                .to_string(),
        );
    }
}

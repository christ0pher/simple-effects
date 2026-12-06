//! `simple_effects_editor ctl …` (spec `simple_effects.md` SFX-038): a command line to the
//! control server. [`request`] turns the arguments into the request's JSON (pure); [`main`]
//! connects to `--addr` (or `SFX_CONTROL`), sends it and prints the reply lines, each read
//! with a limit ([`MAX_REPLY_LINE`], [`reply_line`]). Every reply is JSON; an error is
//! `{"ok":false,"error":…}` and a non-zero exit.

use super::server::{Line, read_line};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};

/// `ctl --help`.
pub const CTL_HELP: &str = "simple_effects_editor ctl: drive a running editor (--control ADDR).

USAGE: simple_effects_editor ctl [--addr HOST:PORT] COMMAND [ARGS]
       (the address from --addr or SFX_CONTROL)

  status                              effect, inputs, scene, fps, particles, lights, dirty,
                                      undo depth
  lights                              the effect's lights now: layer, kind, place, colour,
                                      intensity, range, radius, a spot's cone
  seek SECONDS                        the effect as it is SECONDS after its start (played
                                      again at 1/60 s steps from its definition and seed, from
                                      snapshots), paused
  particles [EMITTER] [--sort COL] [--desc] [--offset N] [--limit N]
                                      the particles now (first copy): place, velocity, size,
                                      colour, rotation, age, life, seed, custom channels; per
                                      emitter, 20 rows unless --limit; sorted by index, age,
                                      life, lifetime, x, y, z, speed, size, r, g, b, a,
                                      rotation or seed (pause and step to follow them)
  effects                             the effects with their descriptions
  select NAME                         show an effect
  quick                               the simple controls first: the effect's named controls,
                                      its modifiers (quick.*) and each emitter's, with values,
                                      ranges and descriptions
  reset PATH|all                      a simple control back to its default (quick.size,
                                      core.quick.color, control.length), or all of them
  params [--emitter E] [--filter T]   every parameter: path, kind, value, range, unit, title,
                                      description, allowed values
  get PATH…                           parameters' values
  set PATH=VALUE…                     set parameters, all or none (VALUE: a number, a choice's
                                      name, on/off; a colour R,G,B: quick.color=0,1,0;
                                      quick.X is effect.quick.X; control.NAME=V)
  curve PATH [--inner J] get | add T [V] | move I T V | remove I | interp I MODE
                                      edit a curve by path (V: comma-separated components;
                                      without --inner a curve of curves' inner curve nearest
                                      the live input, as the curve editor opens it)
  curve PATH [--inner J] tangent I in|out X Y
                                      key I's tangent from a handle at (X, Y) from the key:
                                      slope Y/X, Bézier weight |X| over the segment (Y:
                                      components)
  curve PATH [--inner J] auto I|all auto|flat|linear|catmull_rom
                                      tangent presets on a key or every key
  curve PATH [--inner J] loop before|after clamp|repeat|repeat_offset|ping_pong|extrapolate
                                      what the curve does outside its keys
  curve PATH recolor R,G,B [--all-emitters]
                                      every key (all inner curves; every emitter's colour) to
                                      this hue at its own peak, alpha kept
  curve PATH [--inner J] to_inner I   key I onto every other inner curve
  view [KEY=VALUE…]                   list or set the view (scene, light, light_debug, probe…,
                                      shape_debug, bloom…, tonemap, exposure, background, aa, fps, copies, …)
  intensity X | lod X                 the inputs
  restart | pause | resume | step [N] run control
  next_seed                           every copy at the next seed (other variants)
  export [--dir D] | load FILE        files (exports and loads)
  list                                the effects directory's files, their effects, the shown
                                      one with its unsaved edits, the effects without a file
  save                                the shown effect back to its file (a shipped preset's
                                      previous version kept in EXPORT_DIR/backups)
  save_as NAME                        the shown effect as a new effect NAME and a new file
                                      NAME.effect.ron of the effects directory
  open NAME|FILE                      an effect by name, a file of the directory, or any file
  reload                              the shown effect's file again: an outside edit waiting
                                      while you had unsaved edits, else re-read; edits replaced
  keep                                drop a waiting outside edit, keep your edits
  undo | redo | revert
  screenshot OUT.png [--viewport] [--crop X,Y,W,H]
                                      the next frame (offscreen or windowed); --viewport
                                      without the editor's windows, --crop that rectangle
  emitter NAME on|off|solo            an emitter on or off, or alone (solo again: all on)
  emitter add NAME [--template T] [--at I]
                                      a new emitter (T: EMITTER or EFFECT/EMITTER)
  emitter duplicate NAME [NEW]        a copy after it (NEW: NAME_2 by default)
  emitter rename NAME NEW | remove NAME | move NAME INDEX|up|down
  text PATH [TEXT…]                   read or set effect.name (renames the effect),
                                      effect.description, effect.provenance,
                                      EMITTER.description
  new NAME                            a new effect with one emitter (and its file)
  control add|set NAME [--title T] [--description D] [--unit U] [--kind slider|color]
          [--range MIN,MAX] [--default V|R,G,B] [--whole true|false] [--rename NEW]
          [--vary A | --vary-hue DEG --vary-saturation S]
          [--remove-target PATH]
          [--target PATH [--map multiply|divide|set] [--scale S] [--offset O]]…
  control remove NAME                 a named control made, changed (a target of a path it
                                      has changes) or removed
  curve PATH [--inner J] set T:V[:INTERP]…
                                      the whole curve (V: components, comma-separated)
  curve copy FROM TO                  a property (constant, curve, curve of curves) onto
                                      another of its value type
  get --ron [effect|EMITTER]          the effect or an emitter as RON
  apply FILE|- [--emitter NAME] | apply --text RON [--emitter NAME]
                                      RON applied, all or none: the effect, or one emitter
                                      (replaced, or added when it has a new name)
  camera [--pos X,Y,Z] [--look-at X,Y,Z] [--fov DEG]
                                      read or place the camera
  act '<EditorAction JSON>'           one raw action (see `schema`)
  schema                              the request and action forms
  watch [--source user|agent|file|all] [--count N]
                                      one JSON line per applied action, as they happen
  raw '<request JSON>'                any request line
  quit
  guide                               the agents' guide to these commands (AGENTS.md), from
                                      the binary: needs no editor and no address";

/// `ctl guide`: the agents' guide to this command line (`AGENTS.md`), carried by the binary
/// (SFX-250).
pub const GUIDE: &str = include_str!("../../AGENTS.md");

/// Every command of the command line (SFX-250). [`request`] refuses any
/// other word as unknown, so a command exists only once it is named here; a test holds the
/// help and the guide to this list.
pub const COMMANDS: [&str; 44] = [
    "status",
    "lights",
    "seek",
    "particles",
    "effects",
    "select",
    "quick",
    "reset",
    "params",
    "get",
    "set",
    "curve",
    "view",
    "intensity",
    "lod",
    "restart",
    "next_seed",
    "pause",
    "resume",
    "step",
    "export",
    "load",
    "list",
    "save",
    "save_as",
    "open",
    "reload",
    "keep",
    "new",
    "text",
    "emitter",
    "control",
    "undo",
    "redo",
    "revert",
    "screenshot",
    "apply",
    "camera",
    "act",
    "schema",
    "watch",
    "raw",
    "quit",
    "guide",
];

/// What a command line prints without an editor (SFX-250): the help for `--help` or `-h`, the
/// guide for `guide`, nothing for every other command line. Pure.
pub fn offline(args: &[String]) -> Option<&'static str> {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        return Some(CTL_HELP);
    }
    let mut rest: Vec<String> = args.iter().filter(|a| *a != "--json").cloned().collect();
    option(&mut rest, "--addr").ok()?;
    (rest.len() == 1 && rest[0] == "guide").then_some(GUIDE)
}

/// A path made absolute against the command line's working directory (the editor may run
/// elsewhere).
fn absolute(p: &str) -> String {
    let path = Path::new(p);
    if path.is_absolute() {
        return p.to_string();
    }
    std::env::current_dir()
        .map(|d| d.join(path))
        .unwrap_or_else(|_| PathBuf::from(p))
        .display()
        .to_string()
}

/// A value as typed: a number when it reads as one, else the text.
fn value(v: &str) -> Value {
    match v.trim().parse::<f64>() {
        Ok(x) if x.is_finite() => json!(x),
        _ => json!(v),
    }
}

fn pairs(args: &[String], what: &str) -> Result<Vec<Value>, String> {
    args.iter()
        .map(|a| {
            let (k, v) = a
                .split_once('=')
                .ok_or_else(|| format!("{what} takes KEY=VALUE, not {a}"))?;
            Ok(json!([k, value(v)]))
        })
        .collect()
}

fn number(what: &str, v: Option<&String>) -> Result<f64, String> {
    let v = v.ok_or_else(|| format!("{what} needs a number"))?;
    v.parse::<f64>()
        .map_err(|_| format!("{what}: not a number: {v}"))
}

fn index(what: &str, v: Option<&String>) -> Result<u64, String> {
    let v = v.ok_or_else(|| format!("{what} needs a key index"))?;
    v.parse::<u64>()
        .map_err(|_| format!("{what}: not an index: {v}"))
}

/// Takes the flag `name` out of `args`: whether it was there.
fn flag(args: &mut Vec<String>, name: &str) -> bool {
    match args.iter().position(|a| a == name) {
        Some(i) => {
            args.remove(i);
            true
        }
        None => false,
    }
}

/// `x,y,z` (or a list of `n`) as numbers.
fn numbers(what: &str, v: &str, n: usize) -> Result<Vec<f64>, String> {
    let c = comps(v).map_err(|_| format!("{what}: {n} numbers, not {v}"))?;
    if c.len() == n {
        Ok(c)
    } else {
        Err(format!("{what}: {n} numbers, not {v}"))
    }
}

/// `control add|set`'s options: the fields, and each `--target` with the `--map`, `--scale`
/// and `--offset` after it.
fn control_spec(args: &[String]) -> Result<Value, String> {
    let mut spec = serde_json::Map::new();
    let mut targets: Vec<serde_json::Map<String, Value>> = Vec::new();
    let mut removes = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let key = args[i].as_str();
        let v = args
            .get(i + 1)
            .ok_or_else(|| format!("control: {key} needs a value"))?;
        fn target<'a>(
            targets: &'a mut [serde_json::Map<String, Value>],
            key: &str,
        ) -> Result<&'a mut serde_json::Map<String, Value>, String> {
            targets
                .last_mut()
                .ok_or_else(|| format!("control: {key} after a --target"))
        }
        match key {
            "--title" | "--description" | "--unit" | "--kind" | "--rename" => {
                spec.insert(key[2..].into(), json!(v));
            }
            "--range" => {
                spec.insert("range".into(), json!(numbers("--range", v, 2)?));
            }
            "--default" => {
                spec.insert("default".into(), json!(comps(v)?));
            }
            "--whole" => {
                let on = match v.as_str() {
                    "true" | "on" | "1" => true,
                    "false" | "off" | "0" => false,
                    other => return Err(format!("control --whole: true|false, not {other}")),
                };
                spec.insert("whole".into(), json!(on));
            }
            "--target" => targets.push(serde_json::Map::from_iter([("path".into(), json!(v))])),
            "--map" => {
                target(&mut targets, key)?.insert("map".into(), json!(v));
            }
            "--scale" | "--offset" => {
                let x = number(key, Some(v))?;
                target(&mut targets, key)?.insert(key[2..].into(), json!(x));
            }
            "--vary" | "--vary-hue" | "--vary-saturation" => {
                let x = number(key, Some(v))?;
                spec.insert(key[2..].replace('-', "_"), json!(x));
            }
            "--remove-target" => removes.push(json!(v)),
            other => return Err(format!("control: unexpected {other}")),
        }
        i += 2;
    }
    spec.insert("targets".into(), json!(targets));
    spec.insert("remove_targets".into(), json!(removes));
    Ok(Value::Object(spec))
}

/// A key of `curve … set`: `T:V[:INTERP]`, V comma-separated components.
fn key(v: &str) -> Result<Value, String> {
    let mut parts = v.split(':');
    let t = parts.next().unwrap_or_default();
    let value = parts
        .next()
        .ok_or_else(|| format!("curve set: T:V[:INTERP], not {v}"))?;
    let interp = parts.next();
    if parts.next().is_some() {
        return Err(format!("curve set: T:V[:INTERP], not {v}"));
    }
    let t = t
        .trim()
        .parse::<f64>()
        .map_err(|_| format!("curve set: not a time: {t}"))?;
    Ok(json!({"t": t, "value": comps(value)?, "interp": interp}))
}

fn comps(v: &str) -> Result<Vec<f64>, String> {
    v.split(',')
        .map(|c| {
            c.trim()
                .parse::<f64>()
                .map_err(|_| format!("not a component list: {v}"))
        })
        .collect()
}

/// Takes `--name VALUE` out of `args`.
fn option(args: &mut Vec<String>, name: &str) -> Result<Option<String>, String> {
    match args.iter().position(|a| a == name) {
        None => Ok(None),
        Some(i) => {
            if i + 1 >= args.len() {
                return Err(format!("{name} needs a value"));
            }
            let v = args.remove(i + 1);
            args.remove(i);
            Ok(Some(v))
        }
    }
}

/// The request JSON of a `ctl` command line (without `--addr`). Pure (relative paths are made
/// absolute against the working directory).
pub fn request(args: &[String]) -> Result<Value, String> {
    let Some((cmd, rest)) = args.split_first() else {
        return Err("no command (see ctl --help)".into());
    };
    if !COMMANDS.contains(&cmd.as_str()) {
        return Err(format!("unknown command {cmd} (see ctl --help)"));
    }
    let mut rest = rest.to_vec();
    let simple = [
        "status",
        "effects",
        "schema",
        "restart",
        "next_seed",
        "pause",
        "resume",
        "undo",
        "redo",
        "revert",
        "lights",
        "quick",
        "quit",
        "save",
        "list",
        "reload",
        "keep",
    ];
    let v = match cmd.as_str() {
        c if simple.contains(&c) => {
            if !rest.is_empty() {
                return Err(format!("{c} takes no arguments"));
            }
            json!({"cmd": c})
        }
        "select" => json!({"cmd": "select", "name": rest.first().ok_or("select NAME")?}),
        "particles" => {
            let sort = option(&mut rest, "--sort")?;
            let count = |v: Option<String>, name: &str| -> Result<Option<usize>, String> {
                v.map(|n| n.parse().map_err(|_| format!("{name}: not a count: {n}")))
                    .transpose()
            };
            let offset = count(option(&mut rest, "--offset")?, "--offset")?.unwrap_or(0);
            let limit = count(option(&mut rest, "--limit")?, "--limit")?;
            let descending = match rest.iter().position(|a| a == "--desc") {
                Some(i) => {
                    rest.remove(i);
                    true
                }
                None => false,
            };
            if rest.len() > 1 {
                return Err(
                    "particles [EMITTER] [--sort COL] [--desc] [--offset N] [--limit N]".into(),
                );
            }
            json!({"cmd": "particles", "emitter": rest.first(), "sort": sort,
                   "descending": descending, "offset": offset, "limit": limit})
        }
        "reset" => json!({"cmd": "reset", "path": rest.first().ok_or("reset PATH|all")?}),
        "params" => {
            let emitter = option(&mut rest, "--emitter")?;
            let filter = option(&mut rest, "--filter")?;
            if let Some(extra) = rest.first() {
                return Err(format!("params: unexpected {extra}"));
            }
            json!({"cmd": "params", "emitter": emitter, "filter": filter})
        }
        "get" if flag(&mut rest, "--ron") => {
            let emitter = match rest.first().map(String::as_str) {
                None | Some("effect") => Value::Null,
                Some(e) => json!(e),
            };
            json!({"cmd": "ron", "emitter": emitter})
        }
        "get" => {
            if rest.is_empty() {
                return Err("get PATH…".into());
            }
            json!({"cmd": "get", "paths": rest})
        }
        "emitter" => {
            const OPS: [&str; 5] = ["add", "duplicate", "rename", "remove", "move"];
            let template = option(&mut rest, "--template")?;
            let at = option(&mut rest, "--at")?
                .map(|i| {
                    i.parse::<u64>()
                        .map_err(|_| format!("--at: not an index: {i}"))
                })
                .transpose()?;
            let (op, name, to) = match rest.as_slice() {
                // `add` and `remove` take a name only; `duplicate`, `rename` and `move` one
                // more (a new name, an index).
                [op, name] if OPS.contains(&op.as_str()) => (op, name, None),
                [op, name, to] if ["duplicate", "rename", "move"].contains(&op.as_str()) => {
                    (op, name, Some(to))
                }
                [op, _, extra, ..] if OPS.contains(&op.as_str()) => {
                    return Err(format!("emitter {op}: unexpected {extra}"));
                }
                [name, op] => (op, name, None),
                _ => {
                    return Err(
                        "emitter NAME on|off|solo, or emitter OP NAME … (see --help)".into(),
                    );
                }
            };
            json!({"cmd": "emitter", "op": op, "name": name, "to": to, "template": template, "at": at})
        }
        "text" => {
            let path = rest.first().ok_or("text PATH [TEXT…]")?;
            let text = (rest.len() > 1).then(|| rest[1..].join(" "));
            json!({"cmd": "text", "path": path, "text": text})
        }
        "new" => json!({"cmd": "new", "name": rest.first().ok_or("new NAME")?}),
        "control" => {
            let (op, name) = match rest.as_slice() {
                [op, name, ..] => (op.clone(), name.clone()),
                _ => return Err("control add|set|remove NAME …".into()),
            };
            let spec = control_spec(&rest[2..])?;
            json!({"cmd": "control", "op": op, "name": name, "spec": spec})
        }
        "apply" => {
            let emitter = option(&mut rest, "--emitter")?;
            let text = match option(&mut rest, "--text")? {
                Some(t) => t,
                None => {
                    let file = rest.first().ok_or("apply FILE|- or apply --text RON")?;
                    if file == "-" {
                        let mut t = String::new();
                        std::io::Read::read_to_string(&mut std::io::stdin(), &mut t)
                            .map_err(|e| format!("apply: stdin: {e}"))?;
                        t
                    } else {
                        std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?
                    }
                }
            };
            json!({"cmd": "apply", "text": text, "emitter": emitter})
        }
        "camera" => {
            let vec3 = |args: &mut Vec<String>, name: &str| -> Result<Option<Vec<f64>>, String> {
                option(args, name)?
                    .map(|v| numbers(name, &v, 3))
                    .transpose()
            };
            let position = vec3(&mut rest, "--pos")?;
            let look_at = vec3(&mut rest, "--look-at")?;
            let fov = option(&mut rest, "--fov")?
                .map(|f| number("--fov", Some(&f)))
                .transpose()?;
            if let Some(extra) = rest.first() {
                return Err(format!("camera: unexpected {extra}"));
            }
            json!({"cmd": "camera", "position": position, "look_at": look_at, "fov": fov})
        }
        "set" => {
            if rest.is_empty() {
                return Err("set PATH=VALUE…".into());
            }
            json!({"cmd": "set", "values": pairs(&rest, "set")?})
        }
        "view" => json!({"cmd": "view", "set": pairs(&rest, "view")?}),
        "curve" if rest.first().is_some_and(|a| a == "copy") => match &rest[1..] {
            [from, to] => json!({"cmd": "curve_copy", "from": from, "to": to}),
            _ => return Err("curve copy FROM TO".into()),
        },
        "curve" => {
            let inner = option(&mut rest, "--inner")?
                .map(|j| {
                    j.parse::<u64>()
                        .map_err(|_| format!("--inner: not an index: {j}"))
                })
                .transpose()?;
            let all_emitters = match rest.iter().position(|a| a == "--all-emitters") {
                Some(i) => {
                    rest.remove(i);
                    true
                }
                None => false,
            };
            let path = rest.first().ok_or("curve PATH OP …")?.clone();
            let op = rest.get(1).map(String::as_str).unwrap_or("get");
            let a = &rest[2.min(rest.len())..];
            let edit = match op {
                "get" => json!({"op": "get"}),
                "add" => {
                    let t = number("curve add T", a.first())?;
                    let value = a.get(1).map(|v| comps(v)).transpose()?;
                    json!({"op": "add", "t": t, "value": value})
                }
                "move" => {
                    let key = index("curve move I", a.first())?;
                    let t = number("curve move I T", a.get(1))?;
                    let v = a.get(2).ok_or("curve move I T V")?;
                    json!({"op": "move", "key": key, "t": t, "value": comps(v)?})
                }
                "remove" => json!({"op": "remove", "key": index("curve remove I", a.first())?}),
                "interp" => {
                    let key = index("curve interp I", a.first())?;
                    let mode = a.get(1).ok_or("curve interp I MODE")?;
                    json!({"op": "interp", "key": key, "mode": mode})
                }
                "tangent" => {
                    let key = index("curve tangent I", a.first())?;
                    let side = a.get(1).ok_or("curve tangent I in|out X Y")?;
                    let x = number("curve tangent I SIDE X", a.get(2))?;
                    let y = a.get(3).ok_or("curve tangent I SIDE X Y")?;
                    json!({"op": "tangent", "key": key, "side": side, "x": x, "y": comps(y)?})
                }
                "auto" => {
                    let which = a.first().ok_or("curve auto I|all MODE")?;
                    let key = if which == "all" {
                        Value::Null
                    } else {
                        json!(index("curve auto I", Some(which))?)
                    };
                    let mode = a.get(1).ok_or("curve auto I|all MODE")?;
                    json!({"op": "auto", "key": key, "mode": mode})
                }
                "loop" => {
                    let side = a.first().ok_or("curve loop before|after MODE")?;
                    let mode = a.get(1).ok_or("curve loop before|after MODE")?;
                    json!({"op": "loop", "side": side, "mode": mode})
                }
                "recolor" => {
                    let rgb = a.first().ok_or("curve PATH recolor R,G,B")?;
                    json!({"op": "recolor", "rgb": comps(rgb)?, "all_emitters": all_emitters})
                }
                "to_inner" => {
                    json!({"op": "to_inner", "key": index("curve to_inner I", a.first())?})
                }
                "set" => {
                    if a.is_empty() {
                        return Err("curve PATH set T:V[:INTERP]…".into());
                    }
                    let keys: Vec<Value> = a.iter().map(|k| key(k)).collect::<Result<_, _>>()?;
                    json!({"op": "set", "keys": keys})
                }
                other => {
                    return Err(format!(
                        "curve: no operation {other} (get, add, move, remove, interp, tangent, \
                         auto, loop, recolor, to_inner, set; or curve copy FROM TO)"
                    ));
                }
            };
            json!({"cmd": "curve", "path": path, "inner": inner, "edit": edit})
        }
        "intensity" | "lod" => {
            json!({"cmd": cmd, "value": number(cmd, rest.first())?})
        }
        "seek" => {
            let t = rest.first().ok_or("seek SECONDS")?;
            let seconds: f32 = t.parse().map_err(|_| format!("seek: not a time: {t}"))?;
            json!({"cmd": "seek", "seconds": seconds})
        }
        "step" => {
            let frames = match rest.first() {
                None => 1,
                Some(n) => n
                    .parse::<u64>()
                    .map_err(|_| format!("step: not a count: {n}"))?,
            };
            json!({"cmd": "step", "frames": frames})
        }
        "export" => {
            let dir = option(&mut rest, "--dir")?.map(|d| absolute(&d));
            json!({"cmd": "export", "dir": dir})
        }
        "load" => json!({"cmd": "load", "file": absolute(rest.first().ok_or("load FILE")?)}),
        "save_as" => json!({"cmd": "save_as", "name": rest.first().ok_or("save_as NAME")?}),
        "open" => {
            let target = rest.first().ok_or("open NAME|FILE")?;
            // A path (not an effect's or a file's name) is taken from here.
            let path_like = target.contains('/') || target.contains('\\');
            let target = if path_like {
                absolute(target)
            } else {
                target.clone()
            };
            json!({"cmd": "open", "target": target})
        }
        "screenshot" => {
            let viewport = flag(&mut rest, "--viewport");
            let crop = option(&mut rest, "--crop")?
                .map(|c| {
                    let n: Vec<u64> = c
                        .split(',')
                        .map(|x| x.trim().parse::<u64>())
                        .collect::<Result<_, _>>()
                        .map_err(|_| format!("--crop: X,Y,W,H in pixels, not {c}"))?;
                    if n.len() == 4 {
                        Ok(n)
                    } else {
                        Err(format!("--crop: X,Y,W,H in pixels, not {c}"))
                    }
                })
                .transpose()?;
            json!({
                "cmd": "screenshot",
                "path": absolute(rest.first().ok_or("screenshot OUT.png [--viewport] [--crop X,Y,W,H]")?),
                "viewport": viewport,
                "crop": crop,
            })
        }
        "act" => {
            let text = rest.first().ok_or("act '<action JSON>'")?;
            let action: Value =
                serde_json::from_str(text).map_err(|e| format!("act: not JSON ({e}): {text}"))?;
            json!({"cmd": "act", "action": action})
        }
        "watch" => {
            let source = option(&mut rest, "--source")?.unwrap_or_else(|| "all".into());
            let count = option(&mut rest, "--count")?
                .map(|n| {
                    n.parse::<u64>()
                        .map_err(|_| format!("--count: not a count: {n}"))
                })
                .transpose()?;
            json!({"cmd": "watch", "source": source, "count": count})
        }
        "raw" => {
            let text = rest.first().ok_or("raw '<request JSON>'")?;
            serde_json::from_str(text).map_err(|e| format!("raw: not JSON ({e}): {text}"))?
        }
        // Alone it is answered by `offline`, before any request is built.
        "guide" => return Err("guide takes no arguments".into()),
        other => return Err(format!("unknown command {other} (see ctl --help)")),
    };
    Ok(v)
}

/// The longest reply line `ctl` reads (64 MiB, SFX-038): whatever it connected to cannot make
/// it hold more. Far above what the editor sends (a test holds the largest replies to a
/// sixteenth of it), and not the server's `MAX_LINE`: `params` of a large effect is longer
/// than a request may be.
pub const MAX_REPLY_LINE: usize = 64 << 20;

/// What `ctl` says of a reply line longer than `max` bytes (SFX-038).
pub fn too_long(max: usize) -> String {
    format!(
        "a reply line of the editor is longer than {max} bytes, the most ctl reads \
         (MAX_REPLY_LINE): not read (a long list of particles comes in pages: --limit, --offset)"
    )
}

/// The next reply line of `r` without its line end, at most `max` bytes (SFX-038); `None` at
/// the end of the stream. A longer one is [`Line::TooLong`] as soon as `max` bytes and a line
/// end's two have come without its end: the rest is not read (it may have no end), and no
/// more than that is ever held.
pub fn reply_line(r: &mut impl BufRead, max: usize) -> std::io::Result<Option<Line>> {
    let most = u64::try_from(max).unwrap_or(u64::MAX).saturating_add(2);
    read_line(&mut r.take(most), max)
}

fn fail(e: impl std::fmt::Display) -> i32 {
    println!("{}", json!({"ok": false, "error": e.to_string()}));
    1
}

/// `simple_effects_editor ctl ARGS`: the exit code (0 when the reply is ok).
pub fn main(args: Vec<String>) -> i32 {
    let mut args = args;
    if let Some(text) = offline(&args) {
        println!("{}", text.trim_end());
        return 0;
    }
    args.retain(|a| a != "--json");
    let addr = match option(&mut args, "--addr") {
        Ok(a) => a,
        Err(e) => return fail(e),
    };
    // `guide` with more words is wrong with or without an address (alone, `offline` has
    // answered it).
    if args.first().map(String::as_str) == Some("guide") {
        return fail("guide takes no arguments");
    }
    let addr = match addr {
        Some(a) => a,
        None => match std::env::var("SFX_CONTROL") {
            Ok(a) if !a.is_empty() => a,
            _ => return fail("no address: --addr HOST:PORT or SFX_CONTROL"),
        },
    };
    let req = match request(&args) {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    let watch = req["cmd"] == "watch";
    let stream = match TcpStream::connect(&addr) {
        Ok(s) => s,
        Err(e) => return fail(format!("{addr}: {e}")),
    };
    let mut out = match stream.try_clone() {
        Ok(s) => s,
        Err(e) => return fail(e),
    };
    if let Err(e) = writeln!(out, "{req}") {
        return fail(e);
    }
    // A line over the limit is neither printed nor read as a reply (SFX-038).
    let mut replies = BufReader::new(stream);
    let first = match reply_line(&mut replies, MAX_REPLY_LINE) {
        Ok(Some(Line::Text(l))) => l,
        Ok(Some(Line::TooLong)) => return fail(too_long(MAX_REPLY_LINE)),
        Ok(None) => return fail("the editor closed the connection"),
        Err(e) => return fail(e),
    };
    println!("{first}");
    let ok = serde_json::from_str::<Value>(&first)
        .map(|v| v["ok"] != json!(false))
        .unwrap_or(false);
    if watch && ok {
        loop {
            match reply_line(&mut replies, MAX_REPLY_LINE) {
                Ok(Some(Line::Text(l))) => {
                    println!("{l}");
                    let _ = std::io::stdout().flush();
                }
                Ok(Some(Line::TooLong)) => return fail(too_long(MAX_REPLY_LINE)),
                Ok(None) | Err(_) => break,
            }
        }
    }
    if ok { 0 } else { 1 }
}

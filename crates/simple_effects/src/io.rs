//! Effect definitions as data files (spec `simple_effects.md` SFX-024, SFX-028): RON text
//! through `serde` (feature `ron`). [`from_ron`] checks what it reads: curves as
//! [`Curve::try_new`](crate::Curve::try_new) does, then the whole definition with
//! [`param::validate`](crate::param::validate). [`from_ron_with_looks`] also checks the looks'
//! names against an app's (SFX-076), and [`report`] says where in a file an error is (SFX-078).

use crate::effect::EffectDef;
use crate::emitter::EmitterDef;
use crate::param::{ValidationError, validate};

/// Why a definition could not be written or read.
#[derive(Debug, Clone, PartialEq)]
pub enum IoError {
    /// The text is not a definition (RON syntax, a missing field, an empty or unsorted-time
    /// curve key list with a non-finite time, …), with RON's message and position.
    Parse(String),
    /// The text is a definition that fails [`validate`].
    Invalid(Vec<ValidationError>),
    /// The definition cannot be written (a custom field holds a function).
    Write(String),
}

impl std::fmt::Display for IoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IoError::Parse(e) => write!(f, "not an effect definition: {e}"),
            IoError::Invalid(errors) => {
                write!(f, "invalid effect definition:")?;
                for e in errors {
                    write!(f, "\n  {e}")?;
                }
                Ok(())
            }
            IoError::Write(e) => write!(f, "cannot write the definition: {e}"),
        }
    }
}

impl std::error::Error for IoError {}

/// `def` as pretty RON (SFX-028): struct names, four-space indent, lines ended by `\n` on
/// every platform, texts unescaped where they can be. A definition with a custom field is
/// refused.
pub fn to_ron(def: &EffectDef) -> Result<String, IoError> {
    pretty(def)
}

/// One emitter as [`to_ron`] writes it in an effect (SFX-107).
pub fn emitter_to_ron(e: &EmitterDef) -> Result<String, IoError> {
    pretty(e)
}

/// One emitter read from RON as [`emitter_to_ron`] writes it (SFX-107): parsed (curves checked
/// as they are read); the effect it goes into is checked with it.
pub fn emitter_from_ron(text: &str) -> Result<EmitterDef, IoError> {
    ron::from_str(text).map_err(|e| IoError::Parse(e.to_string()))
}

fn pretty<T: serde::Serialize>(value: &T) -> Result<String, IoError> {
    let config = ron::ser::PrettyConfig::new()
        .struct_names(true)
        .indentor("    ".to_string())
        // The same file on every platform: ron's default is `\r\n` on Windows.
        .new_line("\n")
        // Readable prose: apostrophes as they are (a raw string only when a text needs one).
        .escape_strings(false);
    ron::ser::to_string_pretty(value, config).map_err(|e| IoError::Write(e.to_string()))
}

/// A definition read from RON and checked (SFX-024).
pub fn from_ron(text: &str) -> Result<EffectDef, IoError> {
    let def: EffectDef = ron::from_str(text).map_err(|e| IoError::Parse(e.to_string()))?;
    validate(&def).map_err(IoError::Invalid)?;
    Ok(def)
}

/// A definition read from RON and checked, its looks among `known` (SFX-076): an app's
/// registered look names, aliases included.
pub fn from_ron_with_looks(text: &str, known: &[&str]) -> Result<EffectDef, IoError> {
    let def = from_ron(text)?;
    let unknown = crate::look::unknown_looks(&def, known);
    if unknown.is_empty() {
        Ok(def)
    } else {
        Err(IoError::Invalid(unknown))
    }
}

/// `e` as lines `FILE:LINE[:COL]: message` (SFX-078): a parse error at RON's position, each
/// validation error at the line of the value its path names (the emitter's `name: "…"` line,
/// then the field's own line after it), or the file alone when it cannot be found.
pub fn report(file: &str, text: &str, e: &IoError) -> String {
    match e {
        IoError::Parse(message) => {
            // RON's messages start with `LINE:COL: ` or a span `LINE:COL-LINE:COL: `.
            let position = message.split_once(": ").and_then(|(at, rest)| {
                let start = at.split('-').next()?;
                let (line, col) = start.split_once(':')?;
                Some((
                    line.parse::<usize>().ok()?,
                    col.parse::<usize>().ok()?,
                    rest,
                ))
            });
            match position {
                Some((line, col, rest)) => format!("{file}:{line}:{col}: {rest}"),
                None => format!("{file}: {message}"),
            }
        }
        IoError::Invalid(errors) => errors
            .iter()
            .map(|v| match line_of(text, &v.path) {
                Some(line) => format!("{file}:{line}: {v}"),
                None => format!("{file}: {v}"),
            })
            .collect::<Vec<_>>()
            .join("\n"),
        IoError::Write(message) => format!("{file}: {message}"),
    }
}

/// The 1-based line of the value at a parameter `path` in a definition's RON text: an
/// emitter's `name: "<emitter>"` line, then the first line after it with the path's next field
/// (`look:`, `capacity:` …); `lights[i]…` and `effect.…` the field's first line.
pub fn line_of(text: &str, path: &str) -> Option<usize> {
    let lines: Vec<&str> = text.lines().collect();
    let field_at = |from: usize, field: &str| {
        let key = format!("{field}:");
        lines[from..]
            .iter()
            .position(|l| l.trim_start().starts_with(&key))
            .map(|i| from + i)
    };
    let mut segs = path.split('.');
    let head = segs.next()?;
    let head = head.split('[').next().unwrap_or(head);
    let start = match head {
        "effect" => 0,
        "lights" | "controls" | "quick" | "emitters" => field_at(0, head)?,
        name => {
            let key = format!("name: {name:?}");
            lines
                .iter()
                .position(|l| l.trim_start().starts_with(&key))?
        }
    };
    let next = segs.next().map(|s| s.split('[').next().unwrap_or(s));
    let at = match next {
        // An emitter's path names a field after its name; its look may be called `material`
        // in older files.
        Some(field) if head != "effect" => field_at(start, field)
            .or_else(|| {
                (field == "look")
                    .then(|| field_at(start, "material"))
                    .flatten()
            })
            .unwrap_or(start),
        Some(field) => field_at(0, field).unwrap_or(start),
        None => start,
    };
    Some(at + 1)
}

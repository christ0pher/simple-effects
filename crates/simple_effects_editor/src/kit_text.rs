//! The kit's replies as compact text (SFX-341): the same data as the JSON reply, written for a
//! reader that pays by the token. Objects are `key: value` lines indented by two spaces per
//! level; an array of plain values is one line (`key[3]: a,b,c`); an array of objects that share
//! their keys is a table (`key[2]{name,peak}:` and a row each); a text with line breaks is a
//! block under `key: |`; strings go unquoted unless they could be read as something else;
//! numbers that are an `f32` are written as that `f32` (`1.5000077`, not `1.5000077486038208`).
//! The layout follows the idea of TOON (token-oriented object notation, an open format made for
//! language models); the rules here are our own, and [`decode`] reads back what [`encode`]
//! writes. Pure: no I/O.

use serde_json::{Map, Number, Value};

/// `v` as compact text, ending in a line break.
pub fn encode(v: &Value) -> String {
    let mut out = Vec::new();
    match v {
        Value::Object(m) if m.is_empty() => out.push("{}".into()),
        Value::Object(m) => fields(&mut out, 0, m),
        Value::Array(a) => array(&mut out, 0, "", a),
        Value::String(s) if block_ok(s) => block(&mut out, 0, "", s),
        // Alone on its line, as a list's item is: what could read as a field is quoted.
        _ => out.push(scalar(v, Ctx::Item)),
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

/// Where a plain value is written, which decides what must be quoted.
#[derive(Clone, Copy, PartialEq)]
enum Ctx {
    /// After `key: `.
    Value,
    /// An item of a list (`- …`).
    Item,
    /// Between commas: an inline array or a table's row.
    Delim,
    /// Between spaces: an array in a table's cell (`[a b]`).
    Cell,
}

fn pad(indent: usize) -> String {
    "  ".repeat(indent)
}

fn fields(out: &mut Vec<String>, indent: usize, m: &Map<String, Value>) {
    for (k, v) in m {
        field(out, indent, &key(k), v);
    }
}

/// One `name: …` line (and what is under it). `name` is a written key, or `-` for a list's item.
fn field(out: &mut Vec<String>, indent: usize, name: &str, v: &Value) {
    let p = pad(indent);
    match v {
        Value::Object(m) if m.is_empty() => out.push(format!("{p}{name}: {{}}")),
        Value::Object(m) => {
            out.push(format!("{p}{name}:"));
            fields(out, indent + 1, m);
        }
        Value::Array(a) => array(out, indent, name, a),
        Value::String(s) if block_ok(s) => block(out, indent, name, s),
        _ => out.push(format!("{p}{name}: {}", scalar(v, Ctx::Value))),
    }
}

/// A text with line breaks as a block: `name: |` (`|-` when it does not end in one), then its
/// lines one level deeper; an empty line stays empty.
fn block(out: &mut Vec<String>, indent: usize, name: &str, s: &str) {
    let (body, mark) = match s.strip_suffix('\n') {
        Some(b) => (b, "|"),
        None => (s, "|-"),
    };
    let head = if name.is_empty() {
        format!("{}{mark}", pad(indent))
    } else if name == "-" {
        format!("{}- {mark}", pad(indent))
    } else {
        format!("{}{name}: {mark}", pad(indent))
    };
    out.push(head);
    let p = pad(indent + 1);
    for line in body.split('\n') {
        out.push(if line.is_empty() {
            String::new()
        } else {
            format!("{p}{line}")
        });
    }
}

/// A string that can be a block: it has a line break and no other control character but tabs.
fn block_ok(s: &str) -> bool {
    s.contains('\n') && !s.chars().any(|c| c.is_control() && c != '\n' && c != '\t')
}

fn array(out: &mut Vec<String>, indent: usize, name: &str, a: &[Value]) {
    let p = pad(indent);
    let n = a.len();
    if a.iter().all(|x| plain(x) || cell_array(x)) {
        let items: Vec<String> = a.iter().map(cell).collect();
        out.push(if n == 0 {
            format!("{p}{name}[0]:")
        } else {
            format!("{p}{name}[{n}]: {}", items.join(","))
        });
        return;
    }
    if let Some(cols) = table(a) {
        let names: Vec<String> = cols.iter().map(|c| c.join(".")).collect();
        out.push(format!("{p}{name}[{n}]{{{}}}:", names.join(",")));
        let rp = pad(indent + 1);
        for row in a {
            let cells: Vec<String> = cols
                .iter()
                .map(|c| match lookup(row, c) {
                    None => String::new(),
                    Some(x) => cell(x),
                })
                .collect();
            out.push(format!("{rp}{}", cells.join(",")));
        }
        return;
    }
    out.push(format!("{p}{name}[{n}]:"));
    for x in a {
        item(out, indent + 1, x);
    }
}

/// A plain value between commas, or an array of plain values as `[a b c]`.
fn cell(v: &Value) -> String {
    match v {
        Value::Array(xs) => {
            let xs: Vec<String> = xs.iter().map(|x| scalar(x, Ctx::Cell)).collect();
            format!("[{}]", xs.join(" "))
        }
        x => scalar(x, Ctx::Delim),
    }
}

/// One item of a list: `- value`, or an object whose first field follows the dash.
fn item(out: &mut Vec<String>, indent: usize, v: &Value) {
    let p = pad(indent);
    match v {
        Value::Object(m) if !m.is_empty() => {
            let start = out.len();
            fields(out, indent + 1, m);
            let first = &mut out[start];
            *first = format!("{p}- {}", &first[p.len() + 2..]);
        }
        Value::Object(_) => out.push(format!("{p}- {{}}")),
        Value::Array(a) => array(out, indent, "-", a),
        Value::String(s) if block_ok(s) => block(out, indent, "-", s),
        _ => out.push(format!("{p}- {}", scalar(v, Ctx::Item))),
    }
}

/// A plain value: not an object, not an array, not a block.
fn plain(v: &Value) -> bool {
    !matches!(v, Value::Object(_) | Value::Array(_))
}

/// A cell's array: of plain values only.
fn cell_array(v: &Value) -> bool {
    matches!(v, Value::Array(xs) if xs.iter().all(plain))
}

/// The columns of `a` as a table, when every item is an object whose values are plain, a cell's
/// array or an object of those one level down (its keys joined by `.`); no key holds a `.`.
fn table(a: &[Value]) -> Option<Vec<Vec<String>>> {
    let mut cols: Vec<Vec<String>> = Vec::new();
    // Per top key: whether it is an object (true) or a value (false), the same in every row.
    let mut kinds: Vec<(String, bool)> = Vec::new();
    for row in a {
        let Value::Object(m) = row else { return None };
        if m.is_empty() {
            return None;
        }
        for (k, v) in m {
            if k.contains('.') || !key_plain(k) {
                return None;
            }
            let nested = matches!(v, Value::Object(_));
            match kinds.iter().find(|(n, _)| n == k) {
                Some((_, was)) if *was != nested => return None,
                Some(_) => {}
                None => kinds.push((k.clone(), nested)),
            }
            if let Value::Object(inner) = v {
                if inner.is_empty() {
                    return None;
                }
                for (ik, iv) in inner {
                    if ik.contains('.') || !key_plain(ik) || !(plain(iv) || cell_array(iv)) {
                        return None;
                    }
                    let c = vec![k.clone(), ik.clone()];
                    if !cols.contains(&c) {
                        cols.push(c);
                    }
                }
            } else {
                if !(plain(v) || cell_array(v)) {
                    return None;
                }
                let c = vec![k.clone()];
                if !cols.contains(&c) {
                    cols.push(c);
                }
            }
        }
    }
    Some(cols)
}

fn lookup<'a>(row: &'a Value, col: &[String]) -> Option<&'a Value> {
    col.iter().try_fold(row, |v, k| v.get(k))
}

/// A key as written: plain when it is letters, digits, `_`, `.` and `-` (not starting with
/// `-`), else quoted.
fn key(k: &str) -> String {
    if key_plain(k) {
        k.to_string()
    } else {
        quote(k)
    }
}

fn key_plain(k: &str) -> bool {
    !k.is_empty()
        && !k.starts_with('-')
        && k.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

fn quote(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

fn scalar(v: &Value, ctx: Ctx) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => number(n),
        Value::String(s) if must_quote(s, ctx) => quote(s),
        Value::String(s) => s.clone(),
        // Not reached: objects and arrays are not plain.
        other => quote(&other.to_string()),
    }
}

/// Whether a string must be quoted to be read back as itself.
fn must_quote(s: &str, ctx: Ctx) -> bool {
    s.is_empty()
        || s != s.trim()
        || s.chars().any(|c| c.is_control() || c == '"' || c == '\\')
        || matches!(s, "true" | "false" | "null")
        || s.parse::<f64>().is_ok()
        || s.starts_with(['[', '{', '|'])
        || s.starts_with("- ")
        || s == "-"
        || (matches!(ctx, Ctx::Delim | Ctx::Cell) && s.contains(','))
        || (ctx == Ctx::Cell && (s.contains(' ') || s.contains(']')))
        || (ctx == Ctx::Item && (s.contains(':') || s.contains('[')))
}

/// A number: an integer as it is; a float that is an `f32` as that `f32`'s shortest digits, any
/// other with an `f64`'s; exponents for the very large and the very small.
fn number(n: &Number) -> String {
    if let Some(i) = n.as_i64() {
        return i.to_string();
    }
    if let Some(u) = n.as_u64() {
        return u.to_string();
    }
    let x = n.as_f64().unwrap_or(0.0);
    let f = x as f32;
    let tiny = |a: f64| a != 0.0 && a < 1e-5;
    if f.is_finite() && f as f64 == x {
        let a = f.abs() as f64;
        if a >= 1e16 || tiny(a) {
            format!("{f:e}")
        } else {
            format!("{f}")
        }
    } else {
        let a = x.abs();
        if a >= 1e16 || tiny(a) {
            format!("{x:e}")
        } else {
            format!("{x}")
        }
    }
}

/// What [`decode`] could not read: the line (counted from 1) and why.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodeError {
    /// The line, counted from 1 (0: the text is empty).
    pub line: usize,
    /// What is wrong there.
    pub message: String,
}

impl std::error::Error for DecodeError {}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

/// Reads text [`encode`] wrote back into the value (numbers as their written digits).
pub fn decode(text: &str) -> Result<Value, DecodeError> {
    let lines: Vec<Line> = text
        .strip_suffix('\n')
        .unwrap_or(text)
        .split('\n')
        .enumerate()
        .map(|(i, l)| Line::new(i + 1, l))
        .collect();
    let mut r = Reader { lines, at: 0 };
    let v = r.top()?;
    if let Some(l) = r.lines.get(r.at) {
        return Err(l.err("more than one value"));
    }
    Ok(v)
}

#[derive(Clone)]
struct Line {
    number: usize,
    /// Leading spaces.
    spaces: usize,
    text: String,
    raw: String,
}

impl Line {
    fn new(number: usize, raw: &str) -> Self {
        let text = raw.trim_start_matches(' ');
        Line {
            number,
            spaces: raw.len() - text.len(),
            text: text.to_string(),
            raw: raw.to_string(),
        }
    }

    fn err(&self, message: impl Into<String>) -> DecodeError {
        DecodeError {
            line: self.number,
            message: message.into(),
        }
    }

    fn at(&self, indent: usize) -> bool {
        !self.raw.is_empty() && self.spaces == indent * 2
    }
}

struct Reader {
    lines: Vec<Line>,
    at: usize,
}

/// A field's head: its key, `[n]`, the table's columns and what follows the colon.
struct Head {
    key: String,
    len: Option<usize>,
    cols: Option<Vec<String>>,
    rest: String,
}

impl Reader {
    fn top(&mut self) -> Result<Value, DecodeError> {
        let Some(first) = self.lines.first().cloned() else {
            return Ok(Value::Null);
        };
        if first.text.starts_with('[') {
            let head = head_of(&first, &first.text)?;
            self.at = 1;
            return self.value(&first, 0, head);
        }
        if first.text == "|" || first.text == "|-" {
            self.at = 1;
            return Ok(Value::String(self.block(1, first.text == "|")));
        }
        if self.lines.len() == 1 && first.text == "{}" {
            self.at = 1;
            return Ok(Value::Object(Map::new()));
        }
        if self.lines.len() == 1 && head_try(&first.text).is_none() {
            self.at = 1;
            return scalar_of(&first, &first.text);
        }
        Ok(Value::Object(self.fields(0)?))
    }

    fn fields(&mut self, indent: usize) -> Result<Map<String, Value>, DecodeError> {
        let mut m = Map::new();
        while let Some(l) = self.lines.get(self.at).cloned() {
            // A key never starts with `-`: such a line is a list's item.
            if !l.at(indent) || l.text.starts_with('-') {
                break;
            }
            let head = head_of(&l, &l.text)?;
            self.at += 1;
            let key = head.key.clone();
            let v = self.value(&l, indent, head)?;
            if m.insert(key, v).is_some() {
                return Err(l.err("a key twice"));
            }
        }
        if m.is_empty() {
            let l = self.lines.get(self.at).or(self.lines.last());
            return Err(l.map_or(
                DecodeError {
                    line: 0,
                    message: "no fields".into(),
                },
                |l| l.err("no fields here"),
            ));
        }
        Ok(m)
    }

    /// The value of a field whose head is `head` (its line read), at `indent`.
    fn value(&mut self, l: &Line, indent: usize, head: Head) -> Result<Value, DecodeError> {
        if let Some(n) = head.len {
            if let Some(cols) = head.cols {
                let mut rows = Vec::with_capacity(n);
                for _ in 0..n {
                    let r = self
                        .lines
                        .get(self.at)
                        .cloned()
                        .filter(|r| r.at(indent + 1))
                        .ok_or_else(|| l.err(format!("{n} rows expected")))?;
                    self.at += 1;
                    rows.push(row_of(&r, &cols)?);
                }
                return Ok(Value::Array(rows));
            }
            if !head.rest.is_empty() || n == 0 {
                let items = split(&head.rest, ',', l)?;
                let items = if n == 0 { Vec::new() } else { items };
                if items.len() != n {
                    return Err(l.err(format!("{n} items expected, {} found", items.len())));
                }
                return items
                    .iter()
                    .map(|t| cell_of(l, t))
                    .collect::<Result<_, _>>()
                    .map(Value::Array);
            }
            let mut items = Vec::with_capacity(n);
            for _ in 0..n {
                items.push(self.item(indent + 1, l)?);
            }
            return Ok(Value::Array(items));
        }
        match head.rest.as_str() {
            "" => Ok(Value::Object(self.fields(indent + 1)?)),
            "{}" => Ok(Value::Object(Map::new())),
            "|" | "|-" => Ok(Value::String(self.block(indent + 1, head.rest == "|"))),
            t => scalar_of(l, t),
        }
    }

    fn item(&mut self, indent: usize, parent: &Line) -> Result<Value, DecodeError> {
        let l = self
            .lines
            .get(self.at)
            .cloned()
            .filter(|l| l.at(indent) && l.text.starts_with('-'))
            .ok_or_else(|| parent.err("an item expected"))?;
        let rest = l.text.strip_prefix("- ").unwrap_or("");
        if l.text.starts_with("-[") {
            let head = head_of(&l, &l.text[1..])?;
            self.at += 1;
            return self.value(&l, indent, head);
        }
        if rest == "{}" {
            self.at += 1;
            return Ok(Value::Object(Map::new()));
        }
        if rest == "|" || rest == "|-" {
            self.at += 1;
            return Ok(Value::String(self.block(indent + 1, rest == "|")));
        }
        if head_try(rest).is_some() {
            // An object: its first field follows the dash, the others one level deeper.
            let mut first = l.clone();
            first.spaces += 2;
            first.text = rest.to_string();
            first.raw = format!("{}{}", " ".repeat(first.spaces), rest);
            self.lines[self.at] = first;
            return Ok(Value::Object(self.fields(indent + 1)?));
        }
        self.at += 1;
        scalar_of(&l, rest)
    }

    /// A block's lines at `indent` and deeper, and the empty lines among them.
    fn block(&mut self, indent: usize, ends_in_break: bool) -> String {
        let mut lines = Vec::new();
        while let Some(l) = self.lines.get(self.at) {
            if l.raw.is_empty() {
                lines.push(String::new());
            } else if l.spaces >= indent * 2 {
                lines.push(l.raw[indent * 2..].to_string());
            } else {
                break;
            }
            self.at += 1;
        }
        let mut s = lines.join("\n");
        if ends_in_break {
            s.push('\n');
        }
        s
    }
}

/// A field's head, or none when `text` is not one (`key: …`, `key:`, `key[n]…:`).
fn head_try(text: &str) -> Option<Head> {
    let (key, rest) = if text.starts_with('"') {
        let end = quoted_end(text)?;
        (
            serde_json::from_str::<String>(&text[..end]).ok()?,
            &text[end..],
        )
    } else {
        let end = text.find([':', '[']).unwrap_or(text.len());
        let k = &text[..end];
        if !key_plain(k) {
            return None;
        }
        (k.to_string(), &text[end..])
    };
    head_rest(key, rest)
}

fn head_rest(key: String, rest: &str) -> Option<Head> {
    let mut rest = rest;
    let mut len = None;
    let mut cols = None;
    if let Some(r) = rest.strip_prefix('[') {
        let end = r.find(']')?;
        len = Some(r[..end].parse().ok()?);
        rest = &r[end + 1..];
        if let Some(r) = rest.strip_prefix('{') {
            let end = r.find('}')?;
            cols = Some(r[..end].split(',').map(str::to_string).collect());
            rest = &r[end + 1..];
        }
    }
    let rest = rest.strip_prefix(':')?;
    let rest = match rest.strip_prefix(' ') {
        Some(r) => r,
        None if rest.is_empty() => "",
        None => return None,
    };
    Some(Head {
        key,
        len,
        cols,
        rest: rest.to_string(),
    })
}

fn head_of(l: &Line, text: &str) -> Result<Head, DecodeError> {
    if text.starts_with('[') {
        return head_rest(String::new(), text).ok_or_else(|| l.err("not an array's head"));
    }
    head_try(text).ok_or_else(|| l.err("not a field"))
}

/// The byte after the closing quote of the JSON string `text` starts with.
fn quoted_end(text: &str) -> Option<usize> {
    let mut escaped = false;
    for (i, c) in text.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return Some(i + 1),
            _ => {}
        }
    }
    None
}

/// `text` split at `sep` outside quotes.
fn split(text: &str, sep: char, l: &Line) -> Result<Vec<String>, DecodeError> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut escaped = false;
    for c in text.chars() {
        if quoted {
            cur.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                quoted = false;
            }
        } else if c == sep {
            out.push(std::mem::take(&mut cur));
        } else {
            if c == '"' {
                quoted = true;
            }
            cur.push(c);
        }
    }
    if quoted {
        return Err(l.err("an unclosed quote"));
    }
    out.push(cur);
    Ok(out)
}

fn row_of(l: &Line, cols: &[String]) -> Result<Value, DecodeError> {
    let cells = split(&l.text, ',', l)?;
    if cells.len() != cols.len() {
        return Err(l.err(format!(
            "{} cells expected, {} found",
            cols.len(),
            cells.len()
        )));
    }
    let mut m = Map::new();
    for (c, cell) in cols.iter().zip(cells) {
        if cell.is_empty() {
            continue;
        }
        let v = cell_of(l, &cell)?;
        match c.split_once('.') {
            Some((outer, inner)) => {
                let o = m
                    .entry(outer.to_string())
                    .or_insert_with(|| Value::Object(Map::new()));
                if let Value::Object(o) = o {
                    o.insert(inner.to_string(), v);
                }
            }
            None => {
                m.insert(c.clone(), v);
            }
        }
    }
    Ok(Value::Object(m))
}

/// A cell: `[a b c]` an array, else a plain value.
fn cell_of(l: &Line, t: &str) -> Result<Value, DecodeError> {
    let Some(inner) = t.strip_prefix('[').and_then(|c| c.strip_suffix(']')) else {
        return scalar_of(l, t);
    };
    if inner.is_empty() {
        return Ok(Value::Array(Vec::new()));
    }
    split(inner, ' ', l)?
        .iter()
        .map(|t| scalar_of(l, t))
        .collect::<Result<_, _>>()
        .map(Value::Array)
}

fn scalar_of(l: &Line, t: &str) -> Result<Value, DecodeError> {
    if t.starts_with('"') {
        return serde_json::from_str::<String>(t)
            .map(Value::String)
            .map_err(|e| l.err(format!("a quoted string: {e}")));
    }
    Ok(match t {
        "null" => Value::Null,
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        _ => {
            if let Ok(i) = t.parse::<i64>() {
                Value::from(i)
            } else if let Ok(u) = t.parse::<u64>() {
                Value::from(u)
            } else if let Some(n) = t.parse::<f64>().ok().and_then(Number::from_f64) {
                Value::Number(n)
            } else {
                Value::String(t.to_string())
            }
        }
    })
}

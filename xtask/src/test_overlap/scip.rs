//! A reader of the SCIP index `rust-analyzer scip` writes (protobuf, `scip.proto` of
//! sourcegraph/scip), for the fields the call graph needs and no more: each document's path,
//! its occurrences (range, symbol, roles, enclosing range) and its symbols (kind, the
//! relationships of an implementation). The wire format is read by hand: four field kinds, so
//! no protobuf crate comes into the workspace for one tool.

use crate::err::{Result, bail};

/// `SymbolRole::Definition`.
pub const ROLE_DEFINITION: i32 = 1;

/// One `Document` of the index.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Document {
    pub path: String,
    pub occurrences: Vec<Occurrence>,
    pub symbols: Vec<Symbol>,
}

/// One `Occurrence`: where a symbol is named. Lines and columns count from 0.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Occurrence {
    /// The start line and column of the name.
    pub line: i32,
    pub col: i32,
    pub symbol: String,
    pub roles: i32,
    /// For a definition: the first and last line of the whole item.
    pub enclosing: Option<(i32, i32)>,
}

/// One `SymbolInformation` of a document.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Symbol {
    pub symbol: String,
    /// `SymbolInformation.Kind` as its number.
    pub kind: i32,
    /// The symbols this one implements (`Relationship.is_implementation`).
    pub implements: Vec<String>,
}

/// One field of a message.
enum Field<'a> {
    Varint(u64),
    Bytes(&'a [u8]),
}

/// A cursor over one message's bytes.
struct Wire<'a> {
    buf: &'a [u8],
    at: usize,
}

impl<'a> Wire<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Wire { buf, at: 0 }
    }

    fn varint(&mut self) -> Result<u64> {
        let mut value = 0u64;
        for shift in (0..64).step_by(7) {
            let Some(&b) = self.buf.get(self.at) else {
                bail!("scip: a varint runs past the end");
            };
            self.at += 1;
            value |= u64::from(b & 0x7f) << shift;
            if b & 0x80 == 0 {
                return Ok(value);
            }
        }
        bail!("scip: a varint of more than ten bytes")
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let Some(end) = self.at.checked_add(n).filter(|e| *e <= self.buf.len()) else {
            bail!("scip: a field runs past the end");
        };
        let out = &self.buf[self.at..end];
        self.at = end;
        Ok(out)
    }

    /// The next field's number and value; `None` at the end.
    fn next(&mut self) -> Result<Option<(u64, Field<'a>)>> {
        if self.at >= self.buf.len() {
            return Ok(None);
        }
        let key = self.varint()?;
        let field = match key & 7 {
            0 => Field::Varint(self.varint()?),
            1 => Field::Bytes(self.take(8)?),
            2 => {
                let n = self.varint()? as usize;
                Field::Bytes(self.take(n)?)
            }
            5 => Field::Bytes(self.take(4)?),
            w => bail!("scip: wire type {w}"),
        };
        Ok(Some((key >> 3, field)))
    }
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// A `repeated int32`: packed (one length-delimited field) or one varint per element.
fn ints(field: Field<'_>, out: &mut Vec<i32>) -> Result<()> {
    match field {
        Field::Varint(v) => out.push(v as i32),
        Field::Bytes(b) => {
            let mut w = Wire::new(b);
            while w.at < b.len() {
                out.push(w.varint()? as i32);
            }
        }
    }
    Ok(())
}

/// Calls `each` with every document of an index, in file order.
pub fn read_index(buf: &[u8], mut each: impl FnMut(Document) -> Result<()>) -> Result<()> {
    let mut w = Wire::new(buf);
    while let Some((n, field)) = w.next()? {
        if let (2, Field::Bytes(b)) = (n, field) {
            each(document(b)?)?;
        }
    }
    Ok(())
}

fn document(buf: &[u8]) -> Result<Document> {
    let mut doc = Document::default();
    let mut w = Wire::new(buf);
    while let Some((n, field)) = w.next()? {
        match (n, field) {
            // The format's paths use `/`; rust-analyzer on Windows writes backslashes (SFX-343: a
            // file below `tests/` is test code on every platform).
            (1, Field::Bytes(b)) => doc.path = text(b).replace('\\', "/"),
            (2, Field::Bytes(b)) => doc.occurrences.push(occurrence(b)?),
            (3, Field::Bytes(b)) => doc.symbols.push(symbol(b)?),
            _ => {}
        }
    }
    Ok(doc)
}

fn occurrence(buf: &[u8]) -> Result<Occurrence> {
    let mut occ = Occurrence::default();
    let (mut range, mut enclosing) = (Vec::new(), Vec::new());
    let mut w = Wire::new(buf);
    while let Some((n, field)) = w.next()? {
        match (n, field) {
            (1, f) => ints(f, &mut range)?,
            (2, Field::Bytes(b)) => occ.symbol = text(b),
            (3, Field::Varint(v)) => occ.roles = v as i32,
            (7, f) => ints(f, &mut enclosing)?,
            _ => {}
        }
    }
    // `[line, col, end col]` or `[line, col, end line, end col]`.
    if range.len() < 3 {
        bail!("scip: an occurrence range of {} numbers", range.len());
    }
    (occ.line, occ.col) = (range[0], range[1]);
    occ.enclosing = match enclosing.len() {
        0 => None,
        3 => Some((enclosing[0], enclosing[0])),
        4 => Some((enclosing[0], enclosing[2])),
        n => bail!("scip: an enclosing range of {n} numbers"),
    };
    Ok(occ)
}

fn symbol(buf: &[u8]) -> Result<Symbol> {
    let mut sym = Symbol::default();
    let mut w = Wire::new(buf);
    while let Some((n, field)) = w.next()? {
        match (n, field) {
            (1, Field::Bytes(b)) => sym.symbol = text(b),
            (4, Field::Bytes(b)) => {
                let (mut target, mut is_impl) = (String::new(), false);
                let mut r = Wire::new(b);
                while let Some((n, field)) = r.next()? {
                    match (n, field) {
                        (1, Field::Bytes(b)) => target = text(b),
                        (3, Field::Varint(v)) => is_impl = v != 0,
                        _ => {}
                    }
                }
                if is_impl {
                    sym.implements.push(target);
                }
            }
            (5, Field::Varint(v)) => sym.kind = v as i32,
            _ => {}
        }
    }
    Ok(sym)
}

/// A writer of the same subset, for the tests: an index of `docs`.
#[cfg(test)]
pub fn write_index(docs: &[Document]) -> Vec<u8> {
    fn varint(out: &mut Vec<u8>, mut v: u64) {
        while v >= 0x80 {
            out.push(v as u8 | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }
    fn bytes(out: &mut Vec<u8>, field: u64, b: &[u8]) {
        varint(out, field << 3 | 2);
        varint(out, b.len() as u64);
        out.extend_from_slice(b);
    }
    fn packed(out: &mut Vec<u8>, field: u64, values: &[i32]) {
        let mut b = Vec::new();
        for v in values {
            varint(&mut b, *v as u32 as u64);
        }
        bytes(out, field, &b);
    }
    let mut index = Vec::new();
    for doc in docs {
        let mut d = Vec::new();
        bytes(&mut d, 1, doc.path.as_bytes());
        for occ in &doc.occurrences {
            let mut o = Vec::new();
            packed(&mut o, 1, &[occ.line, occ.col, occ.col + 1]);
            bytes(&mut o, 2, occ.symbol.as_bytes());
            if occ.roles != 0 {
                varint(&mut o, 3 << 3);
                varint(&mut o, occ.roles as u64);
            }
            if let Some((first, last)) = occ.enclosing {
                packed(&mut o, 7, &[first, 0, last, 1]);
            }
            bytes(&mut d, 2, &o);
        }
        for sym in &doc.symbols {
            let mut s = Vec::new();
            bytes(&mut s, 1, sym.symbol.as_bytes());
            for target in &sym.implements {
                let mut r = Vec::new();
                bytes(&mut r, 1, target.as_bytes());
                varint(&mut r, 3 << 3);
                varint(&mut r, 1);
                bytes(&mut s, 4, &r);
            }
            varint(&mut s, 5 << 3);
            varint(&mut s, sym.kind as u64);
            bytes(&mut d, 3, &s);
        }
        bytes(&mut index, 2, &d);
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;

    // spec: SFX-343
    #[test]
    fn an_index_reads_back_as_written() {
        let docs = vec![
            Document {
                path: "crates/a/src/lib.rs".into(),
                occurrences: vec![
                    Occurrence {
                        line: 3,
                        col: 7,
                        symbol: "rust-analyzer cargo a 0.1.0 f().".into(),
                        roles: ROLE_DEFINITION,
                        enclosing: Some((2, 300)),
                    },
                    Occurrence {
                        line: 200,
                        col: 4,
                        symbol: "rust-analyzer cargo a 0.1.0 g().".into(),
                        roles: 0,
                        enclosing: None,
                    },
                ],
                symbols: vec![Symbol {
                    symbol: "rust-analyzer cargo a 0.1.0 impl#[S][T]m().".into(),
                    kind: 26,
                    implements: vec!["rust-analyzer cargo a 0.1.0 T#m().".into()],
                }],
            },
            Document {
                path: "crates/b/tests/it/main.rs".into(),
                ..Default::default()
            },
        ];
        let mut read = Vec::new();
        read_index(&write_index(&docs), |d| {
            read.push(d);
            Ok(())
        })
        .unwrap();
        assert_eq!(read, docs);
    }

    // spec: SFX-343
    #[test]
    fn a_windows_path_reads_with_slashes() {
        let docs = [Document {
            path: "crates\\b\\tests\\it\\main.rs".into(),
            ..Default::default()
        }];
        let mut read = Vec::new();
        read_index(&write_index(&docs), |d| {
            read.push(d);
            Ok(())
        })
        .unwrap();
        assert_eq!(read[0].path, "crates/b/tests/it/main.rs");
    }

    // spec: SFX-343
    #[test]
    fn a_cut_index_is_an_error() {
        let bytes = write_index(&[Document {
            path: "crates/a/src/lib.rs".into(),
            ..Default::default()
        }]);
        assert!(read_index(&bytes[..bytes.len() - 1], |_| Ok(())).is_err());
    }
}

//! The workspace's function graph, built from a SCIP index: one node per function, method or
//! trait method defined in the workspace, one edge per place a function names another.
//!
//! The edges are references, not only calls: a system handed to `add_systems`, an observer
//! handed to `add_observer` and a function passed as a value are edges of the function that
//! names them, which is how a Bevy plugin reaches its systems. Two kinds of edge come from no
//! reference at all, since the call is made by code outside the workspace or through a trait;
//! they are kept apart as the **implied** edges:
//!
//! * a function that names a workspace type reaches that type's implementations of traits the
//!   workspace does not define (`Plugin::build`, `Default::default`, `Drop::drop`, …);
//! * a workspace trait's method reaches every implementation of it.
//!
//! Both over-approximate (the type may be named without the trait being used). They never
//! lose a path a run can take through a plugin or a trait object, so what a test reaches
//! follows them; what a test is about (its subjects) does not.

use super::scip::{Document, ROLE_DEFINITION};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// `SymbolInformation.Kind` numbers of scip.proto.
mod kind {
    pub const ENUM: i32 = 11;
    pub const FUNCTION: i32 = 17;
    pub const METHOD: i32 = 26;
    pub const MODULE: i32 = 29;
    pub const STRUCT: i32 = 49;
    pub const TRAIT: i32 = 53;
    pub const TRAIT_METHOD: i32 = 70;
    pub const STATIC_METHOD: i32 = 80;
    pub const UNION: i32 = 60;
}

fn is_function(k: i32) -> bool {
    matches!(
        k,
        kind::FUNCTION | kind::METHOD | kind::TRAIT_METHOD | kind::STATIC_METHOD
    )
}

fn is_type(k: i32) -> bool {
    matches!(k, kind::STRUCT | kind::ENUM | kind::UNION)
}

/// One function of the workspace.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Func {
    pub symbol: String,
    /// The cargo package (`simple_effects`).
    pub pkg: String,
    /// The file, relative to the repository.
    pub path: String,
    /// The modules below the target's root, `::`-joined (empty at the root).
    pub module: String,
    pub name: String,
    /// The line of the name, from 1.
    pub line: u32,
    /// The item's lines, from 1, with the attributes and comments right above it.
    pub first: u32,
    pub last: u32,
    /// `#[test]` stands above it.
    pub test: bool,
    /// It is written inside a `proptest!` block.
    pub proptest: bool,
    /// It is test code: below a `tests/` directory, in a `#[cfg(test)]` item or a test.
    pub test_side: bool,
    /// Its text reads `FL_GPU_TESTS`: it is gated on a GPU.
    pub gpu: bool,
    /// The `// spec:` rule ids written in or right above it.
    pub rules: Vec<String>,
}

impl Func {
    /// The name nextest gives a test: its modules and its name.
    pub fn test_name(&self) -> String {
        if self.module.is_empty() {
            self.name.clone()
        } else {
            format!("{}::{}", self.module, self.name)
        }
    }
}

/// The function graph.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Graph {
    pub funcs: Vec<Func>,
    /// `edges[f]`: the functions `f` names, ascending.
    pub edges: Vec<Vec<u32>>,
    /// `implied[f]`: the functions `f` reaches without naming them (module doc), ascending.
    pub implied: Vec<Vec<u32>>,
    /// package → the packages its code and tests can name (itself, its dependencies and
    /// dev-dependencies, and what those are built on).
    pub sees: BTreeMap<String, BTreeSet<String>>,
}

/// A SCIP symbol of rust-analyzer, taken apart.
#[derive(Debug, Default, PartialEq)]
pub struct Parsed {
    pub pkg: String,
    pub namespaces: Vec<String>,
    /// `impl#[Self]…`: the type the method is implemented for, without generics.
    pub impl_self: Option<String>,
    /// `impl#[Self][Trait]…`: the trait, without generics.
    pub impl_trait: Option<String>,
    /// `Trait#method().`: the type or trait that owns a method declared in it.
    pub owner: Option<String>,
    /// The last descriptor's name.
    pub name: String,
}

/// The leading identifier of a type as a descriptor writes it (`Foo<T>` → `Foo`,
/// `&'a mut Foo` → `Foo`).
fn base_name(text: &str) -> String {
    let text = text.trim_start_matches(['&', ' ']);
    let text = text
        .strip_prefix("mut ")
        .or_else(|| text.strip_prefix("dyn "))
        .unwrap_or(text);
    // A lifetime (`'a Foo`).
    let text = match text.strip_prefix('\'') {
        Some(rest) => rest.split_once(' ').map_or("", |(_, t)| t),
        None => text,
    };
    let head = text.split(['<', ' ', '(', '[']).next().unwrap_or("");
    head.rsplit("::").next().unwrap_or("").to_string()
}

/// Parses `rust-analyzer cargo <pkg> <version> <descriptors>`; `None` for a local symbol.
pub fn parse_symbol(symbol: &str) -> Option<Parsed> {
    let mut parts = symbol.splitn(5, ' ');
    let (_scheme, _manager, pkg, _version, rest) = (
        parts.next()?,
        parts.next()?,
        parts.next()?,
        parts.next()?,
        parts.next()?,
    );
    let mut out = Parsed {
        pkg: pkg.to_string(),
        ..Default::default()
    };
    let bytes = rest.as_bytes();
    let mut at = 0;
    // A name: escaped in backticks, or a run up to the next suffix character.
    let name_at = |at: &mut usize| -> String {
        if bytes.get(*at) == Some(&b'`') {
            let start = *at + 1;
            let end = rest[start..].find('`').map_or(rest.len(), |i| start + i);
            *at = (end + 1).min(rest.len());
            rest[start..end].to_string()
        } else {
            let start = *at;
            while *at < bytes.len() && !b"/#.(:![]".contains(&bytes[*at]) {
                *at += 1;
            }
            rest[start..*at].to_string()
        }
    };
    let mut in_impl = false;
    let mut params = Vec::new();
    let mut last_type: Option<String> = None;
    while at < bytes.len() {
        if bytes[at] == b'[' {
            at += 1;
            let name = name_at(&mut at);
            if bytes.get(at) == Some(&b']') {
                at += 1;
            }
            if in_impl {
                params.push(name);
            }
            continue;
        }
        let name = name_at(&mut at);
        match bytes.get(at) {
            Some(b'/') => {
                at += 1;
                out.namespaces.push(name);
            }
            Some(b'#') => {
                at += 1;
                in_impl = name == "impl";
                last_type = (!in_impl).then(|| name.clone());
                out.name = name;
            }
            Some(b'(') => {
                // `name(disambiguator).`
                at = rest[at..].find(')').map_or(rest.len(), |i| at + i + 1);
                if bytes.get(at) == Some(&b'.') {
                    at += 1;
                }
                out.owner = last_type.take();
                out.name = name;
            }
            Some(_) => {
                at += 1;
                out.name = name;
            }
            None => out.name = name,
        }
    }
    out.impl_self = params.first().map(|p| base_name(p));
    out.impl_trait = params.get(1).map(|p| base_name(p));
    Some(out)
}

/// The first line (from 0) of the attributes and comments right above line `name`.
fn lead_start(lines: &[&str], name: usize) -> usize {
    let mut at = name;
    while at > 0 {
        let above = lines.get(at - 1).map_or("", |l| l.trim_start());
        if above.starts_with("#[") || above.starts_with("//") || above.starts_with("#![") {
            at -= 1;
        } else {
            break;
        }
    }
    at
}

/// The files of the modules a file declares out of line under `#[cfg(test)]`
/// (`#[cfg(test)] mod tests;`): `<dir>/tests.rs` and everything below `<dir>/tests/`.
fn cfg_test_module_files(path: &str, text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let (dir, file) = path.rsplit_once('/').unwrap_or(("", path));
    // A module's children lie next to `mod.rs`, `lib.rs` and `main.rs`, else in its own
    // directory.
    let base = match file {
        "mod.rs" | "lib.rs" | "main.rs" => dir.to_string(),
        _ => format!("{dir}/{}", file.strip_suffix(".rs").unwrap_or(file)),
    };
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let decl = line.trim().strip_prefix("pub ").unwrap_or(line.trim());
        let Some(name) = decl
            .strip_prefix("mod ")
            .and_then(|m| m.strip_suffix(';'))
            .map(str::trim)
        else {
            continue;
        };
        if lines[lead_start(&lines, i)..i]
            .iter()
            .any(|l| l.contains("cfg(test)"))
        {
            out.push(format!("{base}/{name}.rs"));
            out.push(format!("{base}/{name}/"));
        }
    }
    out
}

/// A definition of one document, before it is a node.
struct Def {
    symbol: String,
    /// Lines from 0.
    name: usize,
    first: usize,
    last: usize,
    /// The enclosing range as the index gives it.
    enclosing: (i32, i32),
}

/// What a document holds besides its functions.
#[derive(Default)]
struct Names {
    /// Workspace types: symbol → (package, name).
    types: HashMap<String, (String, String)>,
    /// The workspace's traits: name → the packages defining one of that name.
    traits: BTreeMap<String, BTreeSet<String>>,
}

/// package → (its dependencies, its dev-dependencies), workspace packages or not.
pub type Manifests = BTreeMap<String, (BTreeSet<String>, BTreeSet<String>)>;

/// What each package can name, from the workspace's manifests.
pub fn sees(manifests: &Manifests) -> BTreeMap<String, BTreeSet<String>> {
    // What a package is built on: itself and its dependencies' dependencies.
    let built_on = |pkg: &str| -> BTreeSet<String> {
        let mut seen = BTreeSet::from([pkg.to_string()]);
        let mut todo = vec![pkg.to_string()];
        while let Some(p) = todo.pop() {
            for d in manifests.get(&p).into_iter().flat_map(|(deps, _)| deps) {
                if manifests.contains_key(d) && seen.insert(d.clone()) {
                    todo.push(d.clone());
                }
            }
        }
        seen
    };
    manifests
        .iter()
        .map(|(pkg, (_, dev))| {
            let mut all = built_on(pkg);
            for d in dev.iter().filter(|d| manifests.contains_key(*d)) {
                all.extend(built_on(d));
            }
            (pkg.clone(), all)
        })
        .collect()
}

/// Builds the graph of `docs`. `source` reads a document's text by its path; a document it
/// cannot read keeps its functions without their source facts. `sees` is [`sees`]' map; a
/// package it does not hold can name every package.
pub fn build(
    docs: &[Document],
    source: impl Fn(&str) -> Option<String>,
    sees: BTreeMap<String, BTreeSet<String>>,
) -> Graph {
    let mut graph = Graph {
        sees,
        ..Default::default()
    };
    let mut names = Names::default();
    // symbol → its nodes (a library module and a test module of the same name share symbols).
    let mut by_symbol: HashMap<String, Vec<u32>> = HashMap::new();
    // Per document: line (from 0) → the innermost function there.
    let mut owners: Vec<Vec<Option<u32>>> = Vec::with_capacity(docs.len());
    let texts: Vec<String> = docs
        .iter()
        .map(|d| source(&d.path).unwrap_or_default())
        .collect();
    let test_modules: Vec<String> = docs
        .iter()
        .zip(&texts)
        .flat_map(|(d, text)| cfg_test_module_files(&d.path, text))
        .collect();

    for (doc, text) in docs.iter().zip(&texts) {
        let kinds: HashMap<&str, i32> = doc
            .symbols
            .iter()
            .map(|s| (s.symbol.as_str(), s.kind))
            .collect();
        for s in &doc.symbols {
            let Some(p) = parse_symbol(&s.symbol) else {
                continue;
            };
            if is_type(s.kind) {
                names.types.insert(s.symbol.clone(), (p.pkg, p.name));
            } else if s.kind == kind::TRAIT {
                names.traits.entry(p.name).or_default().insert(p.pkg);
            }
        }
        let lines: Vec<&str> = text.lines().collect();
        // The inline modules under `#[cfg(test)]`, as line ranges.
        let mut cfg_test: Vec<(usize, usize)> = Vec::new();
        let mut defs: Vec<Def> = Vec::new();
        for occ in &doc.occurrences {
            let (Some(enclosing), true) = (occ.enclosing, occ.roles & ROLE_DEFINITION != 0) else {
                continue;
            };
            let k = kinds.get(occ.symbol.as_str()).copied().unwrap_or(0);
            let name = occ.line.max(0) as usize;
            let lead = lead_start(&lines, name);
            let under_cfg_test = lines[lead.min(lines.len())..name.min(lines.len())]
                .iter()
                .any(|l| l.contains("cfg(test)"));
            if k == kind::MODULE {
                if under_cfg_test {
                    cfg_test.push((enclosing.0.max(0) as usize, enclosing.1.max(0) as usize));
                }
            } else if is_function(k) {
                if under_cfg_test {
                    cfg_test.push((lead, enclosing.1.max(0) as usize));
                }
                defs.push(Def {
                    symbol: occ.symbol.clone(),
                    name,
                    first: lead.min(enclosing.0.max(0) as usize),
                    last: enclosing.1.max(0) as usize,
                    enclosing,
                });
            }
        }
        // Functions a macro call expands to (a `proptest!` block's tests) share the call's
        // range: each then runs from its own lead to the next one's.
        defs.sort_by_key(|d| (d.enclosing, d.name));
        for i in 0..defs.len() {
            let shared = |a: &Def, b: &Def| a.enclosing == b.enclosing;
            if i > 0 && shared(&defs[i - 1], &defs[i]) {
                defs[i].first = lead_start(&lines, defs[i].name);
            }
            if i + 1 < defs.len() && shared(&defs[i], &defs[i + 1]) {
                defs[i].last = lead_start(&lines, defs[i + 1].name).saturating_sub(1);
            }
        }
        defs.sort_by_key(|d| (d.first, std::cmp::Reverse(d.last)));

        let below_tests = below_tests_dir(&doc.path)
            || test_modules
                .iter()
                .any(|m| doc.path == *m || m.ends_with('/') && doc.path.starts_with(m.as_str()));
        let mut owner: Vec<Option<u32>> = vec![None; lines.len().max(1)];
        for d in &defs {
            let Some(p) = parse_symbol(&d.symbol) else {
                continue;
            };
            let id = graph.funcs.len() as u32;
            let body = || {
                lines[d.first.min(lines.len())..(d.last + 1).min(lines.len())]
                    .iter()
                    .copied()
            };
            let lead = || lines[d.first.min(lines.len())..d.name.min(lines.len())].iter();
            let test = lead().any(|l| {
                let l = l.trim();
                l == "#[test]" || l.ends_with("::test]") && l.starts_with("#[")
            });
            let proptest = lines
                .get(d.enclosing.0.max(0) as usize)
                .is_some_and(|l| l.trim_start().starts_with("proptest!"));
            let mut rules = Vec::new();
            for l in body() {
                if let Some(ids) = l.trim_start().strip_prefix("//").map(str::trim_start)
                    && let Some(ids) = ids.strip_prefix("spec:")
                {
                    rules.extend(
                        ids.split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| is_rule_id(s)),
                    );
                }
            }
            rules.sort();
            rules.dedup();
            let in_cfg_test = cfg_test.iter().any(|(a, b)| *a <= d.name && d.name <= *b);
            graph.funcs.push(Func {
                symbol: d.symbol.clone(),
                pkg: p.pkg,
                path: doc.path.clone(),
                module: p.namespaces.join("::"),
                name: p.name,
                line: d.name as u32 + 1,
                first: d.first as u32 + 1,
                last: d.last as u32 + 1,
                test,
                proptest: test && proptest,
                test_side: test || below_tests || in_cfg_test,
                gpu: body().any(|l| gated_on(l, "FL_GPU_TESTS")),
                rules,
            });
            by_symbol.entry(d.symbol.clone()).or_default().push(id);
            if owner.len() <= d.last {
                owner.resize(d.last + 1, None);
            }
            // Outer items come first, so an inner function overwrites its lines.
            for slot in &mut owner[d.first..=d.last] {
                *slot = Some(id);
            }
        }
        owners.push(owner);
    }

    // Implementations: (package, type) → methods of traits the workspace does not define;
    // (trait, method) → the implementations of a workspace trait's method.
    let mut foreign_impls: HashMap<(String, String), Vec<u32>> = HashMap::new();
    let mut trait_impls: HashMap<(String, String), Vec<u32>> = HashMap::new();
    let can_name = |from: &str, pkg: &str| graph.sees.get(from).is_none_or(|s| s.contains(pkg));
    for (id, f) in graph.funcs.iter().enumerate() {
        let Some(p) = parse_symbol(&f.symbol) else {
            continue;
        };
        if let (Some(ty), Some(tr)) = (p.impl_self, p.impl_trait) {
            // A workspace trait's implementation: a trait of that name the implementing
            // package can name (the descriptor holds the trait's name, not its path).
            let ours = names
                .traits
                .get(&tr)
                .is_some_and(|pkgs| pkgs.iter().any(|t| can_name(&f.pkg, t)));
            if ours {
                trait_impls.entry((tr, p.name)).or_default().push(id as u32);
            } else {
                foreign_impls
                    .entry((f.pkg.clone(), ty))
                    .or_default()
                    .push(id as u32);
            }
        }
    }

    let mut edges: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); graph.funcs.len()];
    let mut implied: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); graph.funcs.len()];
    for (id, f) in graph.funcs.iter().enumerate() {
        let Some(p) = parse_symbol(&f.symbol) else {
            continue;
        };
        if let (Some(tr), None) = (&p.owner, &p.impl_self)
            && let Some(impls) = trait_impls.get(&(tr.clone(), p.name.clone()))
        {
            implied[id].extend(
                impls
                    .iter()
                    .filter(|i| **i != id as u32)
                    .filter(|i| can_name(&graph.funcs[**i as usize].pkg, &f.pkg)),
            );
        }
    }
    for (doc, owner) in docs.iter().zip(&owners) {
        let side = target_of(&doc.path);
        for occ in &doc.occurrences {
            if occ.roles & ROLE_DEFINITION != 0 {
                continue;
            }
            let Some(from) = owner.get(occ.line.max(0) as usize).copied().flatten() else {
                continue;
            };
            if let Some(ids) = by_symbol.get(&occ.symbol) {
                // Several definitions of one symbol: the one of this file, else of this
                // target, else the library's.
                let pick = ids
                    .iter()
                    .copied()
                    .min_by_key(|i| {
                        let f = &graph.funcs[*i as usize];
                        if f.path == doc.path {
                            0
                        } else if target_of(&f.path) == side {
                            1
                        } else if !below_tests_dir(&f.path) {
                            2
                        } else {
                            3
                        }
                    })
                    .unwrap();
                if pick != from {
                    edges[from as usize].insert(pick);
                }
            } else if let Some(key) = names.types.get(&occ.symbol)
                && let Some(impls) = foreign_impls.get(key)
            {
                implied[from as usize].extend(impls.iter().filter(|i| **i != from));
            }
        }
    }
    let lists = |sets: Vec<BTreeSet<u32>>| -> Vec<Vec<u32>> {
        sets.into_iter().map(|e| e.into_iter().collect()).collect()
    };
    // Named wins: an implied edge that is also a named one is only the named one.
    for (named, implied) in edges.iter().zip(&mut implied) {
        implied.retain(|f| !named.contains(f));
    }
    graph.edges = lists(edges);
    graph.implied = lists(implied);
    graph
}

impl Graph {
    /// Everything `f` reaches in one step: what it names, then what that implies.
    pub fn out(&self, f: u32) -> impl Iterator<Item = u32> + '_ {
        self.edges[f as usize]
            .iter()
            .chain(&self.implied[f as usize])
            .copied()
    }
}

/// Whether a line reads an environment variable a test is gated on (not one that sets or
/// removes it for a child process).
fn gated_on(line: &str, variable: &str) -> bool {
    line.contains(variable) && !line.contains(".env(") && !line.contains(".env_remove(")
}

/// `AREA-NNN`.
fn is_rule_id(s: &str) -> bool {
    let Some((area, n)) = s.split_once('-') else {
        return false;
    };
    !area.is_empty()
        && area.bytes().all(|b| b.is_ascii_uppercase())
        && n.len() == 3
        && n.bytes().all(|b| b.is_ascii_digit())
}

/// Whether a file lies below a crate's `tests/` directory (not a `tests/` module of `src/`).
pub fn below_tests_dir(path: &str) -> bool {
    match (path.find("/tests/"), path.find("/src/")) {
        (Some(t), Some(s)) => t < s,
        (Some(_), None) => true,
        (None, _) => false,
    }
}

/// The build target a file belongs to, as far as a path tells: the crate directory and
/// whether the file lies below `tests/`.
fn target_of(path: &str) -> (&str, bool) {
    let tests = below_tests_dir(path);
    let dir = match path.find(if tests { "/tests/" } else { "/src/" }) {
        Some(i) => &path[..i],
        None => path,
    };
    (dir, tests)
}

#[cfg(test)]
mod tests {
    use super::super::scip::{Occurrence, Symbol};
    use super::*;

    const P: &str = "rust-analyzer cargo demo 0.1.0 ";

    fn def(line: i32, symbol: &str, first: i32, last: i32) -> Occurrence {
        Occurrence {
            line,
            col: 3,
            symbol: format!("{P}{symbol}"),
            roles: ROLE_DEFINITION,
            enclosing: Some((first, last)),
        }
    }

    fn name(line: i32, symbol: &str) -> Occurrence {
        Occurrence {
            line,
            col: 8,
            symbol: format!("{P}{symbol}"),
            roles: 0,
            enclosing: None,
        }
    }

    fn sym(symbol: &str, kind: i32) -> Symbol {
        Symbol {
            symbol: format!("{P}{symbol}"),
            kind,
            implements: Vec::new(),
        }
    }

    // spec: SFX-343
    #[test]
    fn symbols_parse_into_package_modules_impl_and_name() {
        let p =
            parse_symbol("rust-analyzer cargo fl-mixer 0.0.1 impl#[MixerPlugin][Plugin]build().")
                .unwrap();
        assert_eq!(p.pkg, "fl-mixer");
        assert_eq!(p.impl_self.as_deref(), Some("MixerPlugin"));
        assert_eq!(p.impl_trait.as_deref(), Some("Plugin"));
        assert_eq!((p.name.as_str(), p.owner), ("build", None));

        let p =
            parse_symbol("rust-analyzer cargo fl-audio 0.0.1 mix/tests/the_pitch_is_clamped().")
                .unwrap();
        assert_eq!(p.namespaces, ["mix", "tests"]);
        assert_eq!(p.name, "the_pitch_is_clamped");
        assert_eq!(p.impl_self, None);

        let p = parse_symbol(
            "rust-analyzer cargo core https://x/y result/impl#[`Result<T, E>`][`From<&'a Foo>`]unwrap().",
        )
        .unwrap();
        assert_eq!(p.namespaces, ["result"]);
        assert_eq!(p.impl_self.as_deref(), Some("Result"));
        assert_eq!(p.impl_trait.as_deref(), Some("From"));

        let p = parse_symbol("rust-analyzer cargo demo 0.1.0 host/Host#spawn().").unwrap();
        assert_eq!(p.owner.as_deref(), Some("Host"));
        assert_eq!(p.name, "spawn");
        assert_eq!(parse_symbol("local 3"), None);
    }

    // spec: SFX-343
    #[test]
    fn references_types_and_trait_methods_become_edges() {
        // 0: fn system()            2: struct Plug        4..6: impl Plugin for Plug { build }
        // 8: trait Host { fn go }   11..13: impl Host for Plug { go }   15..18: fn run()
        let source = "fn system() {}\n\nstruct Plug;\n\nimpl Plugin for Plug {\n    fn build() { system }\n}\n\ntrait Host { fn go(); }\n\n\nimpl Host for Plug {\n    fn go() {}\n}\n\nfn run() {\n    Plug;\n    Host::go();\n}\n";
        let doc = Document {
            path: "crates/demo/src/lib.rs".into(),
            occurrences: vec![
                def(0, "system().", 0, 0),
                def(5, "impl#[Plug][Plugin]build().", 5, 5),
                name(5, "system()."),
                def(8, "Host#go().", 8, 8),
                def(12, "impl#[Plug][Host]go().", 12, 12),
                def(15, "run().", 15, 18),
                name(16, "Plug#"),
                name(17, "Host#go()."),
            ],
            symbols: vec![
                sym("system().", kind::FUNCTION),
                sym("Plug#", kind::STRUCT),
                sym("impl#[Plug][Plugin]build().", kind::METHOD),
                sym("Host#", kind::TRAIT),
                sym("Host#go().", kind::TRAIT_METHOD),
                sym("impl#[Plug][Host]go().", kind::METHOD),
                sym("run().", kind::FUNCTION),
            ],
        };
        let g = build(&[doc], |_| Some(source.to_string()), BTreeMap::new());
        let id = |n: &str| g.funcs.iter().position(|f| f.symbol.ends_with(n)).unwrap() as u32;
        let (system, build_, decl, go, run) = (
            id(" system()."),
            id("[Plugin]build()."),
            id(" Host#go()."),
            id("[Host]go()."),
            id(" run()."),
        );
        // The plugin names its system; the trait's method implies its implementation; `run`
        // names the trait's method, and the type it names implies its foreign-trait methods.
        assert_eq!(g.edges[build_ as usize], [system]);
        assert_eq!(g.implied[decl as usize], [go]);
        assert!(g.edges[decl as usize].is_empty());
        assert_eq!(g.edges[run as usize], [decl]);
        assert_eq!(g.implied[run as usize], [build_]);
        assert_eq!(g.out(run).collect::<Vec<_>>(), [decl, build_]);
        assert!(g.out(system).next().is_none());
    }

    // spec: SFX-343
    #[test]
    fn tests_proptests_rules_and_gates_come_from_the_source() {
        // (Line by line: a line starting with a spec comment would be a test of that rule
        // to the source map.)
        let source = [
            "// spec: AAA-001, AAA-002",
            "#[test]",
            "fn plain() {",
            "    if std::env::var_os(\"FL_GPU_TESTS\").is_none() {}",
            "}",
            "",
            "proptest! {",
            "    // spec: BBB-010",
            "    #[test]",
            "    fn first(x in 0..3) { helper(); }",
            "",
            "    #[test]",
            "    fn second(x in 0..3) {",
            "        // spec: BBB-011",
            "    }",
            "}",
            "",
            "#[cfg(test)]",
            "mod tests {",
            "    fn helper() {}",
            "}",
        ]
        .join("\n");
        let doc = Document {
            path: "crates/demo/src/lib.rs".into(),
            occurrences: vec![
                def(2, "plain().", 1, 4),
                def(9, "first().", 6, 15),
                name(9, "tests/helper()."),
                def(12, "second().", 6, 15),
                def(18, "tests/", 17, 20),
                def(19, "tests/helper().", 19, 19),
            ],
            symbols: vec![
                sym("plain().", kind::FUNCTION),
                sym("first().", kind::FUNCTION),
                sym("second().", kind::FUNCTION),
                sym("tests/", kind::MODULE),
                sym("tests/helper().", kind::FUNCTION),
            ],
        };
        let g = build(&[doc], |_| Some(source.clone()), BTreeMap::new());
        let f = |n: &str| g.funcs.iter().find(|f| f.name == n).unwrap();
        assert!(f("plain").test && !f("plain").proptest && f("plain").gpu);
        assert!(!gated_on("    .env_remove(\"FL_DATA_DIR\")", "FL_DATA_DIR"));
        assert_eq!(f("plain").rules, ["AAA-001", "AAA-002"]);
        assert_eq!((f("plain").first, f("plain").last), (1, 5));
        assert!(f("first").proptest && f("second").proptest);
        assert_eq!(f("first").rules, ["BBB-010"]);
        assert_eq!(f("second").rules, ["BBB-011"]);
        // The first proptest runs from the block's start to where the second one's
        // attributes begin.
        assert_eq!((f("first").first, f("first").last), (7, 11));
        assert_eq!((f("second").first, f("second").last), (12, 16));
        assert!(f("helper").test_side && !f("helper").test);
        assert_eq!(f("helper").module, "tests");
        assert_eq!(f("helper").test_name(), "tests::helper");
        // `first` names the helper; `second` does not.
        let id = |n: &str| g.funcs.iter().position(|f| f.name == n).unwrap();
        assert_eq!(g.edges[id("first")], [id("helper") as u32]);
        assert!(g.edges[id("second")].is_empty());
    }

    // spec: SFX-343
    #[test]
    fn a_tests_module_of_src_is_not_the_tests_directory() {
        assert!(below_tests_dir("crates/fl-sim/tests/it/lane.rs"));
        assert!(!below_tests_dir("crates/fl-flight/src/pilot/tests/dock.rs"));
        assert!(!below_tests_dir("crates/fl-flight/src/pilot.rs"));
        assert_eq!(target_of("crates/a/tests/it/x.rs"), ("crates/a", true));
        assert_eq!(target_of("crates/a/src/b/tests/x.rs"), ("crates/a", false));
    }

    // spec: SFX-343
    #[test]
    fn an_out_of_line_cfg_test_module_is_test_code() {
        assert_eq!(
            cfg_test_module_files(
                "crates/a/src/pilot.rs",
                "mod ai;\n\n/// Tests.\n#[cfg(test)]\nmod tests;\n"
            ),
            ["crates/a/src/pilot/tests.rs", "crates/a/src/pilot/tests/"]
        );
        assert_eq!(
            cfg_test_module_files("crates/a/src/lib.rs", "#[cfg(test)]\npub mod support;\n"),
            ["crates/a/src/support.rs", "crates/a/src/support/"]
        );
        let doc = |path: &str| Document {
            path: path.into(),
            occurrences: vec![def(0, "pilot/tests/helper().", 0, 0)],
            symbols: vec![sym("pilot/tests/helper().", kind::FUNCTION)],
        };
        let g = build(
            &[
                doc("crates/a/src/pilot/tests/mod.rs"),
                Document {
                    path: "crates/a/src/pilot.rs".into(),
                    ..Default::default()
                },
            ],
            |p| {
                Some(
                    if p.ends_with("pilot.rs") {
                        "#[cfg(test)]\nmod tests;\n"
                    } else {
                        "fn helper() {}\n"
                    }
                    .to_string(),
                )
            },
            BTreeMap::new(),
        );
        assert!(g.funcs[0].test_side);
    }

    // spec: SFX-343
    #[test]
    fn a_package_sees_what_it_and_its_dev_dependencies_are_built_on() {
        let set = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
        let manifests = BTreeMap::from([
            ("core".to_string(), (set(&["serde"]), set(&["oracle"]))),
            ("oracle".to_string(), (set(&[]), set(&[]))),
            ("sim".to_string(), (set(&["core"]), set(&["fixtures"]))),
            ("fixtures".to_string(), (set(&["db"]), set(&[]))),
            ("db".to_string(), (set(&["core"]), set(&[]))),
        ]);
        let sees = sees(&manifests);
        assert_eq!(sees["core"], set(&["core", "oracle"]));
        assert_eq!(sees["sim"], set(&["core", "db", "fixtures", "sim"]));
        // A dependency's dev-dependencies are not seen.
        assert_eq!(sees["db"], set(&["core", "db"]));
    }

    // spec: SFX-343
    #[test]
    fn a_trait_of_the_same_name_elsewhere_is_not_implemented_here() {
        // `low` and `top` each define a trait `Host`; `top` sees `low`, `low` does not see
        // `top`. `top`'s implementation implements `top`'s and (by name) `low`'s trait;
        // `low`'s implementation only `low`'s.
        let doc = |pkg: &str| Document {
            path: format!("crates/{pkg}/src/lib.rs"),
            occurrences: vec![
                Occurrence {
                    line: 0,
                    col: 0,
                    symbol: format!("rust-analyzer cargo {pkg} 0.1.0 Host#go()."),
                    roles: ROLE_DEFINITION,
                    enclosing: Some((0, 0)),
                },
                Occurrence {
                    line: 1,
                    col: 0,
                    symbol: format!("rust-analyzer cargo {pkg} 0.1.0 impl#[S][Host]go()."),
                    roles: ROLE_DEFINITION,
                    enclosing: Some((1, 1)),
                },
            ],
            symbols: vec![
                Symbol {
                    symbol: format!("rust-analyzer cargo {pkg} 0.1.0 Host#"),
                    kind: kind::TRAIT,
                    implements: Vec::new(),
                },
                Symbol {
                    symbol: format!("rust-analyzer cargo {pkg} 0.1.0 Host#go()."),
                    kind: kind::TRAIT_METHOD,
                    implements: Vec::new(),
                },
                Symbol {
                    symbol: format!("rust-analyzer cargo {pkg} 0.1.0 impl#[S][Host]go()."),
                    kind: kind::METHOD,
                    implements: Vec::new(),
                },
            ],
        };
        let set = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
        let sees = BTreeMap::from([
            ("low".to_string(), set(&["low"])),
            ("top".to_string(), set(&["low", "top"])),
        ]);
        let g = build(&[doc("low"), doc("top")], |_| Some("x\ny\n".into()), sees);
        // 0: low's trait method, 1: low's impl, 2: top's trait method, 3: top's impl.
        assert_eq!(g.implied[0], [1, 3]);
        assert_eq!(g.implied[2], [3]);
    }
}

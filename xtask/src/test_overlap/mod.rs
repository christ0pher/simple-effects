//! `cargo xtask test-overlap`: which tests another test already covers, from the real call
//! graph. It deletes nothing: it writes a ranked list for a reader to judge
//! (spec `docs/spec.md` SFX-343..SFX-346). Ported from christ0pher/flx's tool of the same
//! name.
//!
//! 1. **The graph** ([`graph`]). `rust-analyzer scip` indexes the workspace once (one
//!    process); the index's definitions and references become a graph of the workspace's
//!    functions. The graph is kept in `target/test-overlap/graph.json` under a hash of every
//!    `.rs` file, manifest and the lock file: a run on unchanged sources reads it and takes a
//!    few seconds. The index itself is removed once read.
//! 2. **The tests** ([`analyze`]). Every `#[test]` function with its subjects, what it
//!    reaches, the `// spec:` rules it names, its time in the last nextest run's JUnit report
//!    and whether it needs a GPU (`FL_GPU_TESTS`).
//! 3. **The verdicts**. A test another test covers (same rules, its subjects reached) is a
//!    candidate, unless it is kept: property tests, determinism tests, the last test of a
//!    rule. Tests with the same subjects and rules are a merge group.
//! 4. **The check** ([`check`]). `--check` fails on a strong candidate or a merge group that
//!    `xtask/test-overlap-accepted.toml` does not list, and on an entry there that no longer
//!    matches: a new duplicate is merged or accepted with its reason, never let through.
//!
//! What it cannot know: whether the covering test's **assertions** check what the covered
//! test checks. Reaching a function is necessary for that, not sufficient; every candidate
//! needs both tests read before anything is removed.

pub mod analyze;
pub mod check;
pub mod graph;
pub mod scip;

use crate::err::{Context, Result, bail};
use analyze::{Analysis, Keep, Options as AnalyzeOptions, Relation, Test};
use graph::{Func, Graph};
use quick_xml::events::Event;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use walkdir::WalkDir;

/// The command's options.
pub struct Options {
    /// The JUnit report with the tests' times.
    pub junit: PathBuf,
    /// Where the graph cache and the outputs go.
    pub out: PathBuf,
    /// A subject of more tests than this is setup, not a subject.
    pub hub: usize,
    /// The rows of each table in `candidates.md`.
    pub top: usize,
    /// Index again though the sources did not change.
    pub refresh: bool,
    /// Keep `index.scip` after the graph is built.
    pub keep_index: bool,
    /// Read this SCIP index of the sources as they are instead of running rust-analyzer.
    pub index: Option<PathBuf>,
    /// rust-analyzer's worker threads and cargo's jobs.
    pub threads: usize,
    /// Print what the tool knows of the tests whose name contains this.
    pub explain: Option<String>,
    /// Fail on a duplicate [`check`] does not find accepted (SFX-345).
    pub check: bool,
}

/// The graph cache: valid while the sources hash to `stamp`.
#[derive(Serialize, Deserialize)]
struct Cached {
    stamp: String,
    graph: Graph,
}

/// The hash of everything the index is built from: the workspace's `.rs` files and manifests
/// by path and content, the lock file, the toolchain (and so rust-analyzer's version) and the
/// settings rust-analyzer is given.
pub fn stamp(root: &Path) -> Result<String> {
    let mut files = vec![
        root.join("Cargo.lock"),
        root.join("Cargo.toml"),
        root.join("rust-toolchain.toml"),
    ];
    for dir in ["crates", "xtask"] {
        for entry in WalkDir::new(root.join(dir))
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let p = entry.path();
            let named = |n: &str| p.file_name().is_some_and(|f| f == n);
            if entry.file_type().is_file()
                && (p.extension().is_some_and(|x| x == "rs") || named("Cargo.toml"))
            {
                files.push(p.to_path_buf());
            }
        }
    }
    files.sort();
    let mut h = blake3::Hasher::new();
    h.update(RA_CONFIG.as_bytes());
    for f in files {
        let rel = f.strip_prefix(root).unwrap_or(&f).to_string_lossy();
        let body = match fs::read(&f) {
            Ok(body) => body,
            // A file the workspace does not have (no toolchain file) hashes as missing.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e).with_context(|| format!("reading {}", f.display())),
        };
        h.update(&(rel.len() as u64).to_le_bytes());
        h.update(rel.as_bytes());
        h.update(&(body.len() as u64).to_le_bytes());
        h.update(&body);
    }
    Ok(h.finalize().to_hex().to_string())
}

/// The graph of the sources as they are: the cache's, or a new index's.
fn load_graph(root: &Path, opts: &Options) -> Result<Graph> {
    let stamp = stamp(root)?;
    let cache = opts.out.join("graph.json");
    // A given index is read, whatever the cache holds.
    if !opts.refresh
        && opts.index.is_none()
        && let Ok(text) = fs::read_to_string(&cache)
        && let Ok(cached) = serde_json::from_str::<Cached>(&text)
        && cached.stamp == stamp
    {
        eprintln!(
            "test-overlap: the graph of these sources is cached ({})",
            cache.display()
        );
        return Ok(cached.graph);
    }
    fs::create_dir_all(&opts.out)?;
    let index = match &opts.index {
        Some(given) => given.clone(),
        None => {
            let index = opts.out.join("index.scip");
            run_rust_analyzer(
                root,
                &index,
                &opts.out.join("rust-analyzer.log"),
                opts.threads,
            )?;
            index
        }
    };
    let bytes = fs::read(&index).with_context(|| format!("reading {}", index.display()))?;
    let mut docs = Vec::new();
    scip::read_index(&bytes, |d| {
        docs.push(d);
        Ok(())
    })?;
    drop(bytes);
    let graph = graph::build(
        &docs,
        |path| fs::read_to_string(root.join(path)).ok(),
        graph::sees(&manifests(root)?),
    );
    fs::write(
        &cache,
        serde_json::to_string(&Cached {
            stamp,
            graph: graph.clone(),
        })?,
    )?;
    if !opts.keep_index && opts.index.is_none() {
        let _ = fs::remove_file(&index);
    }
    Ok(graph)
}

/// rust-analyzer's settings for the index: its default `cfg`s and `unix` (SFX-343).
pub const RA_CONFIG: &str = r#"{"cargo": {"cfgs": ["debug_assertions", "miri", "unix"]}}"#;

/// Writes the workspace's SCIP index to `index` (one rust-analyzer process, its output in
/// `log`).
fn run_rust_analyzer(root: &Path, index: &Path, log: &Path, threads: usize) -> Result<()> {
    eprintln!(
        "test-overlap: indexing the workspace with rust-analyzer (a few minutes; log: {})",
        log.display()
    );
    let threads = threads.max(1).to_string();
    // Indexed as on a unix host wherever it runs, so the tests a `cfg(unix)` gates are there
    // on Windows too and every platform finds what CI finds (SFX-343).
    let config = index.with_file_name("rust-analyzer.json");
    fs::write(&config, RA_CONFIG)?;
    let status = Command::new("rust-analyzer")
        .arg("scip")
        .arg(".")
        .arg("--output")
        .arg(index)
        .arg("--config-path")
        .arg(&config)
        .args(["--exclude-vendored-libraries", "--num-threads", &threads])
        .current_dir(root)
        .env("CARGO_BUILD_JOBS", &threads)
        .stdout(Stdio::from(fs::File::create(log)?))
        .stderr(Stdio::from(fs::File::options().append(true).open(log)?))
        .status()
        .context(
            "running rust-analyzer (a component of the pinned toolchain: rust-toolchain.toml)",
        )?;
    if !status.success() {
        bail!(
            "rust-analyzer scip failed ({status}); see {}",
            log.display()
        );
    }
    Ok(())
}

/// Each workspace package's dependencies and dev-dependencies, as its manifest lists them.
fn manifests(root: &Path) -> Result<graph::Manifests> {
    let mut dirs = vec![root.join("xtask")];
    for entry in fs::read_dir(root.join("crates"))? {
        dirs.push(entry?.path());
    }
    let mut out = BTreeMap::new();
    for dir in dirs {
        let Ok(text) = fs::read_to_string(dir.join("Cargo.toml")) else {
            continue;
        };
        let (name, deps, dev) = parse_manifest(&text)
            .with_context(|| format!("{}", dir.join("Cargo.toml").display()))?;
        out.insert(name, (deps, dev));
    }
    Ok(out)
}

/// A manifest's package name, its `[dependencies]` (with `[build-dependencies]`) and its
/// `[dev-dependencies]`, by their keys.
pub fn parse_manifest(text: &str) -> Result<(String, BTreeSet<String>, BTreeSet<String>)> {
    let table: toml::Table = toml::from_str(text)?;
    let name = table
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(|n| n.as_str())
        .context("no package name")?
        .to_string();
    let keys = |section: &str| -> BTreeSet<String> {
        table
            .get(section)
            .and_then(|t| t.as_table())
            .map(|t| t.keys().cloned().collect())
            .unwrap_or_default()
    };
    let mut deps = keys("dependencies");
    deps.extend(keys("build-dependencies"));
    Ok((name, deps, keys("dev-dependencies")))
}

/// (suite, test) → seconds of a nextest JUnit report.
pub fn junit_times(xml: &str) -> Result<HashMap<(String, String), f64>> {
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut suite = String::new();
    let mut out = HashMap::new();
    loop {
        let e = match reader.read_event()? {
            Event::Start(e) | Event::Empty(e) => e,
            Event::Eof => break,
            _ => continue,
        };
        let mut name = None;
        let mut time = None;
        for a in e.attributes() {
            let a = a?;
            let value = a
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)?
                .into_owned();
            match a.key.as_ref() {
                b"name" => name = Some(value),
                b"time" => time = value.parse::<f64>().ok(),
                _ => {}
            }
        }
        match (e.name().as_ref(), name) {
            (b"testsuite", Some(n)) => suite = n,
            (b"testcase", Some(n)) => {
                out.insert((suite.clone(), n), time.unwrap_or(0.0));
            }
            _ => {}
        }
    }
    Ok(out)
}

/// A function as a reader names it: `simple_effects curve::Curve::eval`,
/// `bevy_simple_effects spawns::spawn_requested_effects`.
pub fn label(f: &Func) -> String {
    let p = graph::parse_symbol(&f.symbol).unwrap_or_default();
    let mut path = f.module.clone();
    if let Some(ty) = p.impl_self.or(p.owner) {
        if !path.is_empty() {
            path.push_str("::");
        }
        path.push_str(&ty);
    }
    if !path.is_empty() {
        path.push_str("::");
    }
    format!("{} {path}{}", f.pkg, f.name)
}

pub fn run(root: &Path, mut opts: Options) -> Result<()> {
    if opts.out.is_relative() {
        opts.out = root.join(&opts.out);
    }
    let graph = load_graph(root, &opts)?;
    let junit = if opts.junit.is_relative() {
        root.join(&opts.junit)
    } else {
        opts.junit.clone()
    };
    let times = match fs::read_to_string(&junit) {
        Ok(xml) => junit_times(&xml)?,
        Err(_) => {
            eprintln!(
                "test-overlap: no JUnit report at {} (run `just test` first): no times",
                junit.display()
            );
            HashMap::new()
        }
    };
    let analysis = analyze::analyze(
        &graph,
        &AnalyzeOptions {
            hub: opts.hub,
            times,
            bin_only: bin_only(root)?,
        },
    );
    if let Some(needle) = &opts.explain {
        print!("{}", explain(&graph, &analysis, needle));
        return Ok(());
    }
    let summary = Summary::of(&analysis);
    fs::create_dir_all(&opts.out)?;
    let json = opts.out.join("report.json");
    fs::write(
        &json,
        serde_json::to_string(&Report::of(&graph, &analysis, &summary))?,
    )?;
    let md = opts.out.join("candidates.md");
    fs::write(&md, markdown(&graph, &analysis, &summary, opts.top))?;
    print!("{}", summary.text());
    println!(
        "test-overlap: wrote {} and {}",
        md.display(),
        json.display()
    );
    if opts.check {
        println!("{}", check_against(root, &analysis)?);
    }
    Ok(())
}

/// `--check` (SFX-345): `ok`, or an error listing each finding against the accepted file
/// (missing: nothing accepted; unreadable: an error).
pub fn check_against(root: &Path, analysis: &Analysis) -> Result<String> {
    let path = root.join(check::ACCEPTED_FILE);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    let findings = check::check(analysis, &check::Accepted::parse(&text)?);
    if findings.is_empty() {
        return Ok("test-overlap --check: ok".into());
    }
    let mut lines: Vec<String> = findings.iter().map(|f| f.to_string()).collect();
    lines.push(format!(
        "test-overlap --check: {} finding(s); `cargo xtask test-overlap --explain NAME` shows \
         a test's subjects and covers",
        findings.len()
    ));
    bail!("{}", lines.join("\n"))
}

/// The workspace's packages without a library (no `src/lib.rs` and no `[lib]`): their tests
/// are their binary's.
fn bin_only(root: &Path) -> Result<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    let mut dirs = vec![root.join("xtask")];
    for entry in fs::read_dir(root.join("crates"))? {
        dirs.push(entry?.path());
    }
    for dir in dirs {
        let Ok(text) = fs::read_to_string(dir.join("Cargo.toml")) else {
            continue;
        };
        let (name, _, _) = parse_manifest(&text)?;
        if !dir.join("src/lib.rs").is_file() && !text.contains("\n[lib]") {
            out.insert(name);
        }
    }
    Ok(out)
}

/// A count of tests and their seconds.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize)]
pub struct Tally {
    pub tests: usize,
    pub secs: f64,
}

impl Tally {
    fn add(&mut self, t: &Test) {
        self.tests += 1;
        self.secs += t.secs.unwrap_or(0.0);
    }

    fn of<'a>(tests: impl Iterator<Item = &'a Test>) -> Self {
        let mut tally = Tally::default();
        tests.for_each(|t| tally.add(t));
        tally
    }
}

impl std::fmt::Display for Tally {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} tests, {:.0} s", self.tests, self.secs)
    }
}

/// The headline numbers.
#[derive(Debug, Default, Clone, Serialize)]
pub struct Summary {
    pub all: Tally,
    /// Tests the JUnit report has no time for.
    pub untimed: usize,
    /// Tests with neither a subject that is not setup nor a rule: nothing to judge by.
    pub unjudged: Tally,
    /// Kept tests by reason, and those of them another test covers.
    pub kept: BTreeMap<Keep, (Tally, Tally)>,
    pub candidates: Tally,
    /// The candidates the consistent plan drops.
    pub plan: Tally,
    pub by_relation: BTreeMap<Relation, Tally>,
    pub by_strength: BTreeMap<Strength, Tally>,
    pub by_suite: BTreeMap<String, Tally>,
    pub gpu: Tally,
    /// Sibling groups, their tests and seconds.
    pub groups: usize,
    pub grouped: Tally,
}

impl Summary {
    pub fn of(a: &Analysis) -> Self {
        let mut s = Summary {
            all: Tally::of(a.tests.iter()),
            untimed: a.tests.iter().filter(|t| t.secs.is_none()).count(),
            unjudged: Tally::of(
                a.tests
                    .iter()
                    .filter(|t| t.distinct.is_empty() && t.rules.is_empty()),
            ),
            candidates: Tally::of(a.tests.iter().filter(|t| t.candidate())),
            plan: Tally::of(a.tests.iter().filter(|t| t.dropped_for.is_some())),
            groups: a.groups.len(),
            grouped: Tally::of(a.tests.iter().filter(|t| t.group.is_some())),
            ..Default::default()
        };
        for t in &a.tests {
            if let Some(k) = t.keep {
                let (all, covered) = s.kept.entry(k).or_default();
                all.add(t);
                if !t.covers.is_empty() {
                    covered.add(t);
                }
            }
            if !t.candidate() {
                continue;
            }
            s.by_relation
                .entry(t.covers[0].relation)
                .or_default()
                .add(t);
            if let Some(strength) = strength(t) {
                s.by_strength.entry(strength).or_default().add(t);
            }
            s.by_suite.entry(t.suite.clone()).or_default().add(t);
            if t.gpu {
                s.gpu.add(t);
            }
        }
        s
    }

    pub fn text(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "test-overlap: {} ({} without a time)",
            self.all, self.untimed
        );
        for (k, (all, covered)) in &self.kept {
            let _ = writeln!(
                out,
                "  kept, {}: {all} (another test covers {covered})",
                k.label()
            );
        }
        let _ = writeln!(
            out,
            "  nothing to judge by (no subject but setup, no rule): {}",
            self.unjudged
        );
        let _ = writeln!(out, "  candidates: {}", self.candidates);
        let _ = writeln!(out, "    dropped by the consistent plan: {}", self.plan);
        for (r, t) in &self.by_relation {
            let _ = writeln!(out, "    {}: {t}", relation_label(*r));
        }
        for (strength, t) in &self.by_strength {
            let _ = writeln!(out, "    {}: {t}", strength.label());
        }
        let _ = writeln!(out, "    gated on a GPU: {}", self.gpu);
        let _ = writeln!(
            out,
            "  merge groups (same subjects and rules): {} groups, {}",
            self.groups, self.grouped
        );
        out
    }
}

fn relation_label(r: Relation) -> &'static str {
    match r {
        Relation::Called => "called (the cover reaches its subjects)",
        Relation::HigherLevel => "rules, from a package above",
        Relation::MoreRules => "rules, same package",
        Relation::Sibling => "sibling",
    }
}

/// How much a candidate's best cover says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Strength {
    /// One way, a rule named, the cover at most two calls from the subjects.
    Strong,
    /// The two cover each other, or no rule is named, or the cover is three calls away.
    Medium,
    /// Deeper, or by rules alone (an app-level test without a subject of its own).
    Weak,
}

impl Strength {
    pub fn label(self) -> &'static str {
        match self {
            Strength::Strong => "strong",
            Strength::Medium => "medium",
            Strength::Weak => "weak",
        }
    }
}

/// The strength of a candidate's best cover.
pub fn strength(t: &Test) -> Option<Strength> {
    let c = t.covers.first()?;
    Some(match c.relation {
        Relation::Called => match (c.depth, t.rules.is_empty() || c.mutual) {
            (0..=2, false) => Strength::Strong,
            (0..=2, true) | (3, false) => Strength::Medium,
            _ => Strength::Weak,
        },
        _ => Strength::Weak,
    })
}

/// The tool's verdict on a candidate's best cover.
pub fn verdict(a: &Analysis, t: &Test) -> String {
    let (Some(c), Some(strength)) = (t.covers.first(), strength(t)) else {
        return String::new();
    };
    let by = &a.tests[c.by];
    let rules = if t.rules.is_empty() {
        "no rule named"
    } else if by.rules.len() == t.rules.len() {
        "same rules"
    } else {
        "its rules and more"
    };
    let how = match (c.relation, c.depth) {
        (Relation::Called, 0) => "the cover names the same functions itself".to_string(),
        (Relation::Called, 1) => "the cover's subjects call its subjects".to_string(),
        (Relation::Called, d) => format!("the cover reaches its subjects {d} calls deep"),
        (Relation::HigherLevel, _) => "app-level, covered from a package above".to_string(),
        (Relation::MoreRules, _) => "app-level, covered in the same package".to_string(),
        (Relation::Sibling, _) => "sibling".to_string(),
    };
    let mutual = if c.mutual {
        "; each covers the other"
    } else {
        ""
    };
    format!("{}: {how}; {rules}{mutual}", strength.label())
}

fn flags(t: &Test) -> String {
    let mut f = Vec::new();
    if t.gpu {
        f.push("gpu");
    }
    f.join(" ")
}

fn secs(t: &Test) -> String {
    t.secs.map_or("?".into(), |s| format!("{s:.1}"))
}

fn rules_cell(rules: &[String]) -> String {
    match rules.len() {
        0 => "none".into(),
        1..=4 => rules.join(" "),
        n => format!("{} … ({n})", rules[..3].join(" ")),
    }
}

/// `candidates.md`: the numbers and the ranked tables.
pub fn markdown(graph: &Graph, a: &Analysis, s: &Summary, top: usize) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# Test overlap (generated by `cargo xtask test-overlap`)\n"
    );
    let _ = writeln!(out, "```\n{}```\n", s.text());

    let _ = writeln!(out, "## Candidates by suite\n");
    let _ = writeln!(out, "| suite | candidates | seconds |\n|---|---:|---:|");
    let mut suites: Vec<_> = s.by_suite.iter().collect();
    suites.sort_by(|x, y| y.1.secs.total_cmp(&x.1.secs));
    for (suite, t) in suites {
        let _ = writeln!(out, "| {suite} | {} | {:.1} |", t.tests, t.secs);
    }

    let mut ranked: Vec<&Test> = a.tests.iter().filter(|t| t.candidate()).collect();
    ranked.sort_by(|x, y| {
        y.secs
            .unwrap_or(0.0)
            .total_cmp(&x.secs.unwrap_or(0.0))
            .then(x.id().cmp(&y.id()))
    });
    let _ = writeln!(
        out,
        "\n## Candidates, slowest first (top {top} of {})\n",
        ranked.len()
    );
    let _ = writeln!(
        out,
        "| # | test | s | tier | rules | covered by | covers | tool verdict |\n|---:|---|---:|---|---|---|---:|---|"
    );
    for (i, t) in ranked.iter().take(top).enumerate() {
        let by = &a.tests[t.covers[0].by];
        let _ = writeln!(
            out,
            "| {} | `{}` | {} | {} | {} | `{}` ({} s) | {} | {} |",
            i + 1,
            t.id(),
            secs(t),
            flags(t),
            rules_cell(&t.rules),
            by.id(),
            secs(by),
            t.covers.len(),
            verdict(a, t)
        );
    }

    let strong: Vec<&&Test> = ranked
        .iter()
        .filter(|t| strength(t) == Some(Strength::Strong))
        .collect();
    let _ = writeln!(
        out,
        "\n## Strong candidates (one way, a rule named, the cover at most two calls away), slowest first (top {top} of {})\n",
        strong.len()
    );
    let _ = writeln!(
        out,
        "| # | test | s | rules | distinctive subjects | covered by | tool verdict |\n|---:|---|---:|---|---|---|---|"
    );
    for (i, t) in strong.iter().take(top).enumerate() {
        let by = &a.tests[t.covers[0].by];
        let subjects: Vec<String> = t
            .distinct
            .iter()
            .take(3)
            .map(|f| label(&graph.funcs[*f as usize]))
            .collect();
        let more = t.distinct.len().saturating_sub(3);
        let _ = writeln!(
            out,
            "| {} | `{}` | {} | {} | {}{} | `{}` | {} |",
            i + 1,
            t.id(),
            secs(t),
            rules_cell(&t.rules),
            subjects.join(", "),
            if more > 0 {
                format!(" +{more}")
            } else {
                String::new()
            },
            by.id(),
            verdict(a, t)
        );
    }

    let _ = writeln!(
        out,
        "\n## Merge groups, most seconds first (top {top} of {})\n",
        a.groups.len()
    );
    let _ = writeln!(
        out,
        "| # | tests | seconds | file(s) | rules | what they share | members |\n|---:|---:|---:|---|---|---|---|"
    );
    for (i, g) in a.groups.iter().take(top).enumerate() {
        let first = &a.tests[g.tests[0]];
        let mut files: Vec<&str> = g.tests.iter().map(|t| a.tests[*t].path.as_str()).collect();
        files.sort();
        files.dedup();
        let shared = if first.distinct.is_empty() {
            "the package and the rules (app-level)".to_string()
        } else {
            let names: Vec<String> = first
                .distinct
                .iter()
                .take(3)
                .map(|f| label(&graph.funcs[*f as usize]))
                .collect();
            let more = first.distinct.len().saturating_sub(3);
            format!(
                "{}{}",
                names.join(", "),
                if more > 0 {
                    format!(" +{more}")
                } else {
                    String::new()
                }
            )
        };
        let members: Vec<String> = g
            .tests
            .iter()
            .take(4)
            .map(|t| format!("`{}` ({})", a.tests[*t].name, secs(&a.tests[*t])))
            .collect();
        let _ = writeln!(
            out,
            "| {} | {} | {:.1} | {} | {} | {} | {}{} |",
            i + 1,
            g.tests.len(),
            g.secs,
            files.join(", "),
            rules_cell(&first.rules),
            shared,
            members.join(", "),
            if g.tests.len() > 4 { ", …" } else { "" }
        );
    }

    // Where the time is: every test file, with what of it is a candidate.
    #[derive(Default)]
    struct FileRow {
        all: Tally,
        candidates: Tally,
        kept: usize,
        gpu: usize,
    }
    let mut files: BTreeMap<(&str, &str), FileRow> = BTreeMap::new();
    for t in &a.tests {
        let row = files
            .entry((t.suite.as_str(), t.path.as_str()))
            .or_default();
        row.all.add(t);
        if t.candidate() {
            row.candidates.add(t);
        }
        row.kept += usize::from(t.keep.is_some());
        row.gpu += usize::from(t.gpu);
    }
    let mut rows: Vec<_> = files.into_iter().collect();
    rows.sort_by(|x, y| y.1.all.secs.total_cmp(&x.1.all.secs));
    let _ = writeln!(
        out,
        "\n## Test files, most seconds first (top {top} of {})\n",
        rows.len()
    );
    let _ = writeln!(
        out,
        "| file | tests | seconds | candidates | their seconds | kept | gpu |\n|---|---:|---:|---:|---:|---:|---:|"
    );
    for ((_, path), r) in rows.iter().take(top) {
        let _ = writeln!(
            out,
            "| {path} | {} | {:.1} | {} | {:.1} | {} | {} |",
            r.all.tests, r.all.secs, r.candidates.tests, r.candidates.secs, r.kept, r.gpu
        );
    }

    let _ = writeln!(
        out,
        "\n## Setup functions (subjects of more tests than the hub limit)\n"
    );
    let _ = writeln!(out, "| function | tests |\n|---|---:|");
    for (f, n) in a.hubs.iter().take(top) {
        let _ = writeln!(out, "| `{}` | {n} |", label(&graph.funcs[*f as usize]));
    }
    out
}

/// What the tool knows of the tests whose id contains `needle`.
pub fn explain(graph: &Graph, a: &Analysis, needle: &str) -> String {
    let mut out = String::new();
    let hubs: std::collections::HashSet<u32> = a.hubs.iter().map(|(f, _)| *f).collect();
    for t in a.tests.iter().filter(|t| t.id().contains(needle)) {
        let _ = writeln!(
            out,
            "{} ({}:{}, {} s) {}",
            t.id(),
            t.path,
            t.line,
            secs(t),
            flags(t)
        );
        let _ = writeln!(out, "  rules: {}", t.rules.join(" "));
        if !t.sole_rules.is_empty() {
            let _ = writeln!(out, "  the only test of: {}", t.sole_rules.join(" "));
        }
        if let Some(k) = t.keep {
            let _ = writeln!(out, "  kept: {}", k.label());
        }
        let _ = writeln!(out, "  subjects:");
        for s in &t.subjects {
            let hub = if hubs.contains(s) { " (setup)" } else { "" };
            let _ = writeln!(out, "    {}{hub}", label(&graph.funcs[*s as usize]));
        }
        let _ = writeln!(out, "  covered by {} tests:", t.covers.len());
        for c in t.covers.iter().take(12) {
            let by = &a.tests[c.by];
            let _ = writeln!(
                out,
                "    {} ({} s) {:?} depth {} rules {}{}",
                by.id(),
                secs(by),
                c.relation,
                c.depth,
                by.rules.len(),
                if c.mutual { " mutual" } else { "" }
            );
        }
        if let Some(g) = t.group {
            let _ = writeln!(out, "  siblings:");
            for s in a.groups[g]
                .tests
                .iter()
                .filter(|s| a.tests[**s].func != t.func)
            {
                let _ = writeln!(out, "    {} ({} s)", a.tests[*s].id(), secs(&a.tests[*s]));
            }
        }
        if let Some(b) = t.dropped_for {
            let _ = writeln!(out, "  the plan drops it for: {}", a.tests[b].id());
        }
        out.push('\n');
    }
    if out.is_empty() {
        let _ = writeln!(out, "test-overlap: no test's id contains {needle:?}");
    }
    out
}

/// `report.json`: the summary and every test, with names in place of ids.
#[derive(Serialize)]
struct Report<'a> {
    summary: &'a Summary,
    tests: Vec<ReportTest<'a>>,
    groups: Vec<Vec<String>>,
    hubs: Vec<(String, usize)>,
}

#[derive(Serialize)]
struct ReportTest<'a> {
    id: String,
    path: &'a str,
    line: u32,
    secs: Option<f64>,
    rules: &'a [String],
    sole_rules: &'a [String],
    subjects: Vec<String>,
    distinct: Vec<String>,
    keep: Option<Keep>,
    gpu: bool,
    candidate: bool,
    strength: Option<Strength>,
    verdict: String,
    covers: Vec<ReportCover>,
    dropped_for: Option<String>,
    group: Option<usize>,
}

#[derive(Serialize)]
struct ReportCover {
    by: String,
    relation: Relation,
    depth: u8,
    mutual: bool,
}

impl<'a> Report<'a> {
    fn of(graph: &Graph, a: &'a Analysis, summary: &'a Summary) -> Self {
        let names = |ids: &[u32]| -> Vec<String> {
            ids.iter()
                .map(|f| label(&graph.funcs[*f as usize]))
                .collect()
        };
        Report {
            summary,
            tests: a
                .tests
                .iter()
                .map(|t| ReportTest {
                    id: t.id(),
                    path: &t.path,
                    line: t.line,
                    secs: t.secs,
                    rules: &t.rules,
                    sole_rules: &t.sole_rules,
                    subjects: names(&t.subjects),
                    distinct: names(&t.distinct),
                    keep: t.keep,
                    gpu: t.gpu,
                    candidate: t.candidate(),
                    strength: strength(t).filter(|_| t.candidate()),
                    verdict: verdict(a, t),
                    // The best covers; the count is in the summary tables.
                    covers: t
                        .covers
                        .iter()
                        .take(8)
                        .map(|c| ReportCover {
                            by: a.tests[c.by].id(),
                            relation: c.relation,
                            depth: c.depth,
                            mutual: c.mutual,
                        })
                        .collect(),
                    dropped_for: t.dropped_for.map(|b| a.tests[b].id()),
                    group: t.group,
                })
                .collect(),
            groups: a
                .groups
                .iter()
                .map(|g| g.tests.iter().map(|t| a.tests[*t].id()).collect())
                .collect(),
            hubs: a
                .hubs
                .iter()
                .map(|(f, n)| (label(&graph.funcs[*f as usize]), *n))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scip::{Document, Occurrence, ROLE_DEFINITION, Symbol};

    // spec: SFX-344
    #[test]
    fn a_manifest_gives_its_name_and_its_dependency_keys() {
        let (name, deps, dev) = parse_manifest(
            "[package]\nname = \"fl-sim\"\n\n[dependencies]\nfl-db.workspace = true\nbevy = { workspace = true }\n\n[build-dependencies]\ncc = \"1\"\n\n[dev-dependencies]\nfl-fixtures.workspace = true\n",
        )
        .unwrap();
        assert_eq!(name, "fl-sim");
        assert_eq!(
            deps.into_iter().collect::<Vec<_>>(),
            ["bevy", "cc", "fl-db"]
        );
        assert_eq!(dev.into_iter().collect::<Vec<_>>(), ["fl-fixtures"]);
        assert!(parse_manifest("[workspace]\n").is_err());
    }

    // spec: SFX-343
    #[test]
    fn the_index_is_made_as_on_a_unix_host() {
        let config: serde_json::Value = serde_json::from_str(RA_CONFIG).unwrap();
        let cfgs = &config["cargo"]["cfgs"];
        assert_eq!(
            cfgs,
            &serde_json::json!(["debug_assertions", "miri", "unix"]),
            "{config}"
        );
    }

    // spec: SFX-344
    #[test]
    fn junit_times_are_read_per_suite() {
        let xml = r#"<?xml version="1.0"?>
<testsuites name="nextest-run" tests="3" time="9.0">
  <testsuite name="fl-sim::it" tests="2">
    <testcase name="lane::a" classname="fl-sim::it" time="1.250"/>
    <testcase name="lane::b" classname="fl-sim::it" time="0.5"><system-out>x</system-out></testcase>
  </testsuite>
  <testsuite name="flx" tests="1">
    <testcase name="lane::a" classname="flx" time="7"/>
  </testsuite>
</testsuites>"#;
        let t = junit_times(xml).unwrap();
        assert_eq!(t.len(), 3);
        assert_eq!(t[&("fl-sim::it".into(), "lane::a".into())], 1.25);
        assert_eq!(t[&("fl-sim::it".into(), "lane::b".into())], 0.5);
        assert_eq!(t[&("flx".into(), "lane::a".into())], 7.0);
    }

    // spec: SFX-343, SFX-344
    /// The whole way on a tiny workspace: an index of a library (`inner`, `outer` calling
    /// it) and a test file (a test of each, naming one rule), read, built and analyzed.
    #[test]
    fn a_tiny_index_yields_the_callees_test_as_the_candidate() {
        const P: &str = "rust-analyzer cargo demo 0.1.0 ";
        let occ = |line: i32, symbol: &str, def: Option<(i32, i32)>| Occurrence {
            line,
            col: 3,
            symbol: format!("{P}{symbol}"),
            roles: if def.is_some() { ROLE_DEFINITION } else { 0 },
            enclosing: def,
        };
        let sym = |symbol: &str| Symbol {
            symbol: format!("{P}{symbol}"),
            kind: 17,
            implements: Vec::new(),
        };
        let lib = "pub fn inner() {}\npub fn outer() {\n    inner();\n}\n";
        let tests = "// spec: DEM-001\n#[test]\nfn inner_works() {\n    demo::inner();\n}\n\n// spec: DEM-001\n#[test]\nfn outer_works() {\n    demo::outer();\n}\n";
        let docs = [
            Document {
                path: "crates/demo/src/lib.rs".into(),
                occurrences: vec![
                    occ(0, "inner().", Some((0, 0))),
                    occ(1, "outer().", Some((1, 3))),
                    occ(2, "inner().", None),
                ],
                symbols: vec![sym("inner()."), sym("outer().")],
            },
            Document {
                path: "crates/demo/tests/it/unit.rs".into(),
                occurrences: vec![
                    occ(2, "unit/inner_works().", Some((1, 4))),
                    occ(3, "inner().", None),
                    occ(8, "unit/outer_works().", Some((7, 10))),
                    occ(9, "outer().", None),
                ],
                symbols: vec![sym("unit/inner_works()."), sym("unit/outer_works().")],
            },
        ];
        let mut read = Vec::new();
        scip::read_index(&scip::write_index(&docs), |d| {
            read.push(d);
            Ok(())
        })
        .unwrap();
        let graph = graph::build(
            &read,
            |p| Some(if p.ends_with("lib.rs") { lib } else { tests }.to_string()),
            BTreeMap::new(),
        );
        let mut options = AnalyzeOptions {
            hub: 20,
            ..Default::default()
        };
        options
            .times
            .insert(("demo::it".into(), "unit::inner_works".into()), 2.0);
        let a = analyze::analyze(&graph, &options);
        let summary = Summary::of(&a);
        assert_eq!(summary.all.tests, 2);
        assert_eq!(
            summary.candidates,
            Tally {
                tests: 1,
                secs: 2.0
            }
        );
        assert_eq!(summary.plan.tests, 1);
        let inner = a
            .tests
            .iter()
            .find(|t| t.name == "unit::inner_works")
            .unwrap();
        assert_eq!(inner.suite, "demo::it");
        assert_eq!(inner.rules, ["DEM-001"]);
        assert_eq!(a.tests[inner.covers[0].by].name, "unit::outer_works");
        assert_eq!(
            verdict(&a, inner),
            "strong: the cover's subjects call its subjects; same rules"
        );
        let outer = a
            .tests
            .iter()
            .find(|t| t.name == "unit::outer_works")
            .unwrap();
        assert!(!outer.candidate());

        let md = markdown(&graph, &a, &summary, 10);
        assert!(
            md.contains("| 1 | `demo::it unit::inner_works` | 2.0 |"),
            "{md}"
        );
        assert!(md.contains("demo inner"), "{md}");
        let text = explain(&graph, &a, "inner_works");
        assert!(
            text.contains("the plan drops it for: demo::it unit::outer_works"),
            "{text}"
        );
        assert!(explain(&graph, &a, "nothing").contains("no test's id"));

        // report.json: every test with its verdict and covers, by id.
        let report = serde_json::to_value(Report::of(&graph, &a, &summary)).unwrap();
        let row = report["tests"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"] == "demo::it unit::inner_works")
            .unwrap();
        assert_eq!(row["candidate"], true);
        assert_eq!(row["strength"], "strong");
        assert_eq!(row["rules"], serde_json::json!(["DEM-001"]));
        assert_eq!(row["covers"][0]["by"], "demo::it unit::outer_works");
        assert_eq!(row["dropped_for"], "demo::it unit::outer_works");
        assert_eq!(row["subjects"], serde_json::json!(["demo inner"]));
        assert_eq!(report["summary"]["candidates"]["tests"], 1);
    }

    /// A fresh directory for one test.
    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("xtask-test-overlap-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    // spec: SFX-344
    #[test]
    fn the_stamp_follows_the_sources_the_toolchain_and_nothing_else() {
        let root = scratch("stamp");
        write(&root.join("Cargo.toml"), "[workspace]\n");
        write(&root.join("Cargo.lock"), "version = 4\n");
        write(
            &root.join("crates/a/Cargo.toml"),
            "[package]\nname = \"a\"\n",
        );
        write(&root.join("crates/a/src/lib.rs"), "pub fn f() {}\n");
        let first = stamp(&root).unwrap();
        assert_eq!(stamp(&root).unwrap(), first);
        // Not a source: the same.
        write(&root.join("crates/a/README.md"), "words\n");
        write(&root.join("docs/spec.md"), "rules\n");
        assert_eq!(stamp(&root).unwrap(), first);
        // A source, a test, a manifest, the toolchain: another.
        let mut seen = vec![first];
        for (file, text) in [
            ("crates/a/src/lib.rs", "pub fn f() { g() }\n"),
            ("crates/a/tests/it/main.rs", "#[test]\nfn t() {}\n"),
            (
                "crates/a/Cargo.toml",
                "[package]\nname = \"a\"\n[dependencies]\n",
            ),
            ("xtask/src/main.rs", "fn main() {}\n"),
            ("rust-toolchain.toml", "[toolchain]\nchannel = \"1.99.1\"\n"),
            ("Cargo.lock", "version = 4\n\n[[package]]\n"),
        ] {
            write(&root.join(file), text);
            let now = stamp(&root).unwrap();
            assert!(!seen.contains(&now), "{file}");
            seen.push(now);
        }
        let _ = fs::remove_dir_all(&root);
    }

    // spec: SFX-344
    #[test]
    fn a_given_index_is_read_whatever_the_cache_holds() {
        let root = scratch("index");
        write(&root.join("Cargo.toml"), "[workspace]\n");
        fs::create_dir_all(root.join("crates")).unwrap();
        let out = root.join("out");
        let options = |index: Option<PathBuf>| Options {
            junit: root.join("none.xml"),
            out: out.clone(),
            hub: 25,
            top: 10,
            refresh: false,
            keep_index: false,
            index,
            threads: 1,
            explain: None,
            check: false,
        };
        // The cache of these sources holds an empty graph.
        fs::create_dir_all(&out).unwrap();
        let empty = Graph {
            funcs: Vec::new(),
            edges: Vec::new(),
            implied: Vec::new(),
            sees: BTreeMap::new(),
        };
        fs::write(
            out.join("graph.json"),
            serde_json::to_string(&Cached {
                stamp: stamp(&root).unwrap(),
                graph: empty,
            })
            .unwrap(),
        )
        .unwrap();
        assert!(load_graph(&root, &options(None)).unwrap().funcs.is_empty());
        // A given index (one function) is read, and kept: it is not the tool's to remove.
        const P: &str = "rust-analyzer cargo demo 0.1.0 ";
        let index = root.join("given.scip");
        fs::write(
            &index,
            scip::write_index(&[Document {
                path: "crates/demo/src/lib.rs".into(),
                occurrences: vec![Occurrence {
                    line: 0,
                    col: 7,
                    symbol: format!("{P}inner()."),
                    roles: ROLE_DEFINITION,
                    enclosing: Some((0, 0)),
                }],
                symbols: vec![Symbol {
                    symbol: format!("{P}inner()."),
                    kind: 17,
                    implements: Vec::new(),
                }],
            }]),
        )
        .unwrap();
        write(&root.join("crates/demo/src/lib.rs"), "pub fn inner() {}\n");
        let read = load_graph(&root, &options(Some(index.clone()))).unwrap();
        assert_eq!(read.funcs.len(), 1);
        assert!(index.is_file());
        let _ = fs::remove_dir_all(&root);
    }

    /// `low` checks `a`; `high` checks `c`, which reaches `a` through `b` (two calls), both
    /// under `rules`.
    fn two_calls(rules: &'static [&'static str]) -> Analysis {
        let g = analyze::tests::graph(
            &[
                ("a", "lib", 'f', &[]),
                ("b", "lib", 'f', &[]),
                ("c", "lib", 'f', &[]),
                ("low", "lib", 't', rules),
                ("high", "lib", 't', rules),
            ],
            &[("c", "b"), ("b", "a"), ("low", "a"), ("high", "c")],
        );
        analyze::analyze(
            &g,
            &AnalyzeOptions {
                hub: 5,
                ..Default::default()
            },
        )
    }

    fn named<'a>(a: &'a Analysis, name: &str) -> &'a Test {
        a.tests
            .iter()
            .find(|t| t.name == format!("t::{name}"))
            .unwrap()
    }

    // spec: SFX-343
    #[test]
    fn strong_is_one_way_two_calls_at_most_and_a_rule_named() {
        // Two calls deep, one way, a rule: strong.
        let a = two_calls(&["AAA-001"]);
        let low = named(&a, "low");
        assert_eq!(low.covers[0].depth, 2);
        assert_eq!(strength(low), Some(Strength::Strong));
        // No rule named: medium.
        let a = two_calls(&[]);
        assert_eq!(strength(named(&a, "low")), Some(Strength::Medium));
        // Each covers the other (`a` and `b` call each other): medium.
        let g = analyze::tests::graph(
            &[
                ("a", "lib", 'f', &[]),
                ("b", "lib", 'f', &[]),
                ("one", "lib", 't', &["AAA-001"]),
                ("other", "lib", 't', &["AAA-001"]),
            ],
            &[("a", "b"), ("b", "a"), ("one", "a"), ("other", "b")],
        );
        let a = analyze::analyze(
            &g,
            &AnalyzeOptions {
                hub: 5,
                ..Default::default()
            },
        );
        let one = named(&a, "one");
        assert!(one.covers[0].mutual);
        assert_eq!(strength(one), Some(Strength::Medium));
    }

    // spec: SFX-343
    #[test]
    fn a_tests_suite_comes_from_its_packages_targets_not_from_the_times() {
        let mut g = analyze::tests::graph(&[("x", "tool", 't', &[])], &[]);
        g.funcs[0].path = "xtask/src/test_overlap/check.rs".into();
        let bin_only = BTreeSet::from(["tool".to_string()]);
        let names = |times: HashMap<(String, String), f64>| {
            let a = analyze::analyze(
                &g,
                &AnalyzeOptions {
                    hub: 5,
                    times,
                    bin_only: bin_only.clone(),
                },
            );
            a.tests[0].id()
        };
        // With a JUnit report that has the test or without one: the binary's.
        assert_eq!(names(HashMap::new()), "tool::bin/tool t::x");
        let timed = HashMap::from([(("tool::bin/tool".into(), "t::x".into()), 1.0)]);
        assert_eq!(names(timed), "tool::bin/tool t::x");
        // A package with a library: the library's, but for its `src/main.rs`; tests/ is `it`.
        let f = &mut g.funcs[0];
        assert_eq!(analyze::suite_of(f, &BTreeSet::new()), "tool");
        f.path = "crates/tool/src/main.rs".into();
        assert_eq!(analyze::suite_of(f, &BTreeSet::new()), "tool::bin/tool");
        f.path = "crates/tool/tests/it/t.rs".into();
        assert_eq!(analyze::suite_of(f, &bin_only), "tool::it");
    }

    // spec: SFX-345
    #[test]
    fn check_reads_the_accepted_file_and_fails_on_what_it_does_not_accept() {
        let root = scratch("check");
        let a = two_calls(&["AAA-001"]);
        // No file: nothing is accepted.
        let err = check_against(&root, &a).unwrap_err().to_string();
        assert!(
            err.starts_with("duplicate: `lib::it t::low` is covered by `lib::it t::high`"),
            "{err}"
        );
        assert!(err.ends_with("1 finding(s); `cargo xtask test-overlap --explain NAME` shows a test's subjects and covers"), "{err}");
        // Accepted: ok.
        write(
            &root.join(check::ACCEPTED_FILE),
            "[[candidate]]\ntest = \"lib::it t::low\"\nreason = \"its own clamp\"\n",
        );
        assert_eq!(
            check_against(&root, &a).unwrap(),
            "test-overlap --check: ok"
        );
        // A file that cannot be read is an error, not an empty list.
        fs::remove_file(root.join(check::ACCEPTED_FILE)).unwrap();
        fs::create_dir_all(root.join(check::ACCEPTED_FILE)).unwrap();
        let err = check_against(&root, &a).unwrap_err().to_string();
        assert!(err.starts_with("reading "), "{err}");
        let _ = fs::remove_dir_all(&root);
    }
}

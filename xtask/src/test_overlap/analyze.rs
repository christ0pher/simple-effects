//! The overlap analysis over the function graph: each test's subjects, what it reaches, the
//! rules it names, and which other test covers it.
//!
//! * A test's **subjects** are the first workspace functions outside test code on each path
//!   from the test: what it names itself or through its helpers (functions below `tests/`,
//!   in `#[cfg(test)]` items). What the test only implies
//!   (the `Plugin::build` of a plugin type it names) is an **entry**: reached, not a subject.
//! * A subject more than [`Options::hub`] tests share is a **hub** (an app constructor, a
//!   database opener): setup, not what the assertions are about. The others are the test's
//!   **distinctive** subjects.
//! * A test **reaches** every function its subjects and entries name or imply, transitively,
//!   each at a depth (0: a subject or an entry).
//! * Its **rules** are the `// spec:` ids in or above it and on the helpers it calls.
//!
//! Test `B` **covers** test `A` when `B` names every rule `A` names, runs wherever `A` runs
//! (a test gated on a GPU covers only tests gated alike) and
//!
//! * (`called`) `A` has distinctive subjects and `B` reaches all of them, or
//! * (`rules`) `A` has none (an app-level test whose subjects are all setup), names at least
//!   one rule, and `B` lies in `A`'s package or in one built on it.
//!
//! Tests with the same distinctive subjects and rules (`called`), or the same package and
//! rules (`rules`), are **siblings**: the same thing checked with other inputs, a group to
//! merge rather than a redundancy. Every other cover makes `A` a **candidate**.

use super::graph::{Func, Graph, below_tests_dir};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// The analysis's inputs besides the graph.
#[derive(Debug, Default)]
pub struct Options {
    /// A subject of more tests than this is setup.
    pub hub: usize,
    /// (suite, test) → seconds, of a JUnit report.
    pub times: HashMap<(String, String), f64>,
    /// The packages without a library: their tests are their binary's.
    pub bin_only: BTreeSet<String>,
}

/// Why a test is never a candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Keep {
    /// A property test: judged separately.
    Proptest,
    /// A bit-for-bit, determinism or replay test: judged separately.
    Determinism,
    /// The only test of one of its rules.
    LastOfRule,
}

impl Keep {
    pub fn label(self) -> &'static str {
        match self {
            Keep::Proptest => "property test (judge separately)",
            Keep::Determinism => "determinism / replay (judge separately)",
            Keep::LastOfRule => "last test of a rule",
        }
    }
}

/// How one test covers another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    /// `B` reaches every distinctive subject of `A` and is not its sibling.
    Called,
    /// `A` has no distinctive subject; `B` names its rules from a package built on `A`'s.
    HigherLevel,
    /// `A` has no distinctive subject; `B` of the same package names its rules and more.
    MoreRules,
    /// The same subjects and rules (or package and rules): a merge group.
    Sibling,
}

/// One cover of a test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Cover {
    /// The covering test's index.
    pub by: usize,
    pub relation: Relation,
    /// The deepest of `A`'s distinctive subjects in `B`'s reach (0: `B` names it itself).
    pub depth: u8,
    /// `A` covers `B` too: the two are each other's cover, a pair to merge.
    pub mutual: bool,
}

/// One test.
#[derive(Debug, Clone, Serialize)]
pub struct Test {
    /// Its function in the graph.
    pub func: u32,
    /// The nextest binary id (`simple_effects::it`, `bevy_simple_effects`).
    pub suite: String,
    pub name: String,
    pub path: String,
    pub line: u32,
    pub secs: Option<f64>,
    pub rules: Vec<String>,
    /// The rules no other test names.
    pub sole_rules: Vec<String>,
    /// Its subjects, as function ids, ascending.
    pub subjects: Vec<u32>,
    /// The subjects that are not hubs.
    pub distinct: Vec<u32>,
    pub proptest: bool,
    pub determinism: bool,
    pub gpu: bool,
    pub keep: Option<Keep>,
    /// Its covers that are not siblings, best first.
    pub covers: Vec<Cover>,
    /// The cover the consistent plan keeps for it: dropping this test and keeping that one
    /// drops no other dropped test's cover.
    pub dropped_for: Option<usize>,
    /// Its sibling group, if it has siblings.
    pub group: Option<usize>,
}

impl Test {
    pub fn id(&self) -> String {
        format!("{} {}", self.suite, self.name)
    }

    /// A candidate: not kept, covered by a non-sibling.
    pub fn candidate(&self) -> bool {
        self.keep.is_none() && !self.covers.is_empty()
    }
}

/// A group of siblings.
#[derive(Debug, Clone, Serialize)]
pub struct Group {
    pub tests: Vec<usize>,
    pub secs: f64,
}

/// The whole analysis.
#[derive(Debug, Clone, Serialize)]
pub struct Analysis {
    pub tests: Vec<Test>,
    pub groups: Vec<Group>,
    /// The hubs: (function id, tests it is a subject of), most shared first.
    pub hubs: Vec<(u32, usize)>,
}

/// The nextest binary id of the target a test belongs to, from the package's targets alone
/// (never from the times, so a run with and without a JUnit report names a test alike): the
/// crate's one integration-test binary for a file below `tests/`; the binary's for a file of
/// a package without a library (`bin_only`) or for its `src/main.rs`; else the library's.
pub fn suite_of(f: &Func, bin_only: &BTreeSet<String>) -> String {
    if below_tests_dir(&f.path) {
        format!("{}::it", f.pkg)
    } else if bin_only.contains(&f.pkg) || f.path.ends_with("/src/main.rs") {
        format!("{0}::bin/{0}", f.pkg)
    } else {
        f.pkg.clone()
    }
}

fn names_determinism(name: &str) -> bool {
    [
        "bit_for_bit",
        "bit_identical",
        "bit_exact",
        "determinis",
        "replay",
        "twice",
        "two_runs",
        "identical",
    ]
    .iter()
    .any(|w| name.contains(w))
}

/// What a walk from a test through its helpers finds.
#[derive(Default)]
struct Walk {
    subjects: BTreeSet<u32>,
    /// What the test and its helpers imply without naming it.
    entries: BTreeSet<u32>,
    rules: BTreeSet<String>,
    gpu: bool,
}

fn walk(graph: &Graph, test: u32) -> Walk {
    let t = &graph.funcs[test as usize];
    let mut w = Walk {
        rules: t.rules.iter().cloned().collect(),
        gpu: t.gpu,
        ..Default::default()
    };
    let mut seen = HashSet::from([test]);
    let mut todo = vec![test];
    while let Some(f) = todo.pop() {
        for &g in &graph.implied[f as usize] {
            let func = &graph.funcs[g as usize];
            if !func.test_side {
                w.entries.insert(g);
            }
        }
        for &g in &graph.edges[f as usize] {
            if !seen.insert(g) {
                continue;
            }
            let func = &graph.funcs[g as usize];
            if func.test {
                // A test named by another: nothing of it runs.
            } else if func.test_side {
                w.rules.extend(func.rules.iter().cloned());
                w.gpu |= func.gpu;
                todo.push(g);
            } else {
                w.subjects.insert(g);
            }
        }
    }
    w.entries.retain(|e| !w.subjects.contains(e));
    w
}

/// The depth of every function reached from `roots` (0: a root), `u8::MAX` capped.
fn reach(graph: &Graph, roots: &[u32]) -> HashMap<u32, u8> {
    let mut depth: HashMap<u32, u8> = roots.iter().map(|s| (*s, 0)).collect();
    let mut level: Vec<u32> = roots.to_vec();
    let mut d = 0u8;
    while !level.is_empty() {
        d = d.saturating_add(1);
        let mut next = Vec::new();
        for f in level {
            for g in graph.out(f) {
                if let std::collections::hash_map::Entry::Vacant(e) = depth.entry(g) {
                    e.insert(d);
                    next.push(g);
                }
            }
        }
        level = next;
    }
    depth
}

/// Runs the analysis.
pub fn analyze(graph: &Graph, opts: &Options) -> Analysis {
    // The tests, in (suite, name) order.
    let mut ids: Vec<u32> = (0..graph.funcs.len() as u32)
        .filter(|i| graph.funcs[*i as usize].test)
        .collect();
    ids.sort_by_key(|i| {
        let f = &graph.funcs[*i as usize];
        (suite_of(f, &opts.bin_only), f.test_name())
    });
    let walks: Vec<Walk> = ids.iter().map(|i| walk(graph, *i)).collect();

    // Hubs.
    let mut shared: HashMap<u32, usize> = HashMap::new();
    for w in &walks {
        for s in &w.subjects {
            *shared.entry(*s).or_default() += 1;
        }
    }
    let mut hubs: Vec<(u32, usize)> = shared
        .iter()
        .filter(|(_, n)| **n > opts.hub)
        .map(|(f, n)| (*f, *n))
        .collect();
    hubs.sort_by_key(|(f, n)| (std::cmp::Reverse(*n), *f));
    let is_hub: HashSet<u32> = hubs.iter().map(|(f, _)| *f).collect();

    // rule → the tests naming it.
    let mut by_rule: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, w) in walks.iter().enumerate() {
        for r in &w.rules {
            by_rule.entry(r.as_str()).or_default().push(i);
        }
    }

    let mut tests: Vec<Test> = ids
        .iter()
        .zip(&walks)
        .map(|(id, w)| {
            let f = &graph.funcs[*id as usize];
            let suite = suite_of(f, &opts.bin_only);
            let name = f.test_name();
            let key = (suite.clone(), name.clone());
            let subjects: Vec<u32> = w.subjects.iter().copied().collect();
            let sole_rules: Vec<String> = w
                .rules
                .iter()
                .filter(|r| by_rule[r.as_str()].len() == 1)
                .cloned()
                .collect();
            let determinism = names_determinism(&f.name);
            let keep = if f.proptest {
                Some(Keep::Proptest)
            } else if determinism {
                Some(Keep::Determinism)
            } else if !sole_rules.is_empty() {
                Some(Keep::LastOfRule)
            } else {
                None
            };
            Test {
                func: *id,
                secs: opts.times.get(&key).copied(),
                suite,
                name,
                path: f.path.clone(),
                line: f.line,
                rules: w.rules.iter().cloned().collect(),
                sole_rules,
                distinct: subjects
                    .iter()
                    .copied()
                    .filter(|s| !is_hub.contains(s))
                    .collect(),
                subjects,
                proptest: f.proptest,
                determinism,
                gpu: w.gpu,
                keep,
                covers: Vec::new(),
                dropped_for: None,
                group: None,
            }
        })
        .collect();

    // Sibling groups.
    #[derive(PartialEq, Eq, Hash, Clone)]
    enum Key {
        Called(Vec<u32>, Vec<String>),
        Rules(String, Vec<String>),
    }
    let key_of = |t: &Test| -> Option<Key> {
        if !t.distinct.is_empty() {
            Some(Key::Called(t.distinct.clone(), t.rules.clone()))
        } else if !t.rules.is_empty() {
            Some(Key::Rules(
                graph.funcs[t.func as usize].pkg.clone(),
                t.rules.clone(),
            ))
        } else {
            None
        }
    };
    let keys: Vec<Option<Key>> = tests.iter().map(key_of).collect();
    let mut members: HashMap<&Key, Vec<usize>> = HashMap::new();
    for (i, k) in keys.iter().enumerate() {
        if let Some(k) = k {
            members.entry(k).or_default().push(i);
        }
    }
    let mut groups: Vec<Group> = members
        .into_values()
        .filter(|m| m.len() > 1)
        .map(|m| Group {
            secs: m.iter().filter_map(|i| tests[*i].secs).sum(),
            tests: m,
        })
        .collect();
    groups.sort_by(|a, b| b.secs.total_cmp(&a.secs).then(a.tests.cmp(&b.tests)));
    for (g, group) in groups.iter().enumerate() {
        for i in &group.tests {
            tests[*i].group = Some(g);
        }
    }

    // What each test reaches, once per distinct set of subjects and entries.
    let roots: Vec<Vec<u32>> = walks
        .iter()
        .map(|w| w.subjects.union(&w.entries).copied().collect())
        .collect();
    let mut reaches: HashMap<&[u32], HashMap<u32, u8>> = HashMap::new();
    for r in &roots {
        reaches
            .entry(r.as_slice())
            .or_insert_with(|| reach(graph, r));
    }
    let pkg = |t: &Test| graph.funcs[t.func as usize].pkg.as_str();

    let all: Vec<usize> = (0..tests.len()).collect();
    let mut covers: Vec<Vec<Cover>> = vec![Vec::new(); tests.len()];
    for (a, ta) in tests.iter().enumerate() {
        if ta.distinct.is_empty() && ta.rules.is_empty() {
            continue;
        }
        // The tests naming every rule of `a`: those of its rarest rule, then checked.
        let pool: &[usize] = ta
            .rules
            .iter()
            .map(|r| by_rule[r.as_str()].as_slice())
            .min_by_key(|p| p.len())
            .unwrap_or(&all);
        for &b in pool {
            let tb = &tests[b];
            if a == b
                || (tb.gpu && !ta.gpu)
                || !ta.rules.iter().all(|r| tb.rules.binary_search(r).is_ok())
            {
                continue;
            }
            let sibling = keys[a].is_some() && keys[a] == keys[b];
            let cover = if !ta.distinct.is_empty() {
                let reached = &reaches[roots[b].as_slice()];
                let mut depth = 0u8;
                if !ta.distinct.iter().all(|s| {
                    reached.get(s).is_some_and(|d| {
                        depth = depth.max(*d);
                        true
                    })
                }) {
                    continue;
                }
                let relation = if sibling {
                    Relation::Sibling
                } else {
                    Relation::Called
                };
                (relation, depth)
            } else if sibling {
                (Relation::Sibling, 0)
            } else if pkg(ta) == pkg(tb) {
                // The same rules in the same package without being siblings: `b` has
                // distinctive subjects or names more rules.
                (Relation::MoreRules, 0)
            } else if graph.sees.get(pkg(tb)).is_some_and(|c| c.contains(pkg(ta))) {
                (Relation::HigherLevel, 0)
            } else {
                continue;
            };
            covers[a].push(Cover {
                by: b,
                relation: cover.0,
                depth: cover.1,
                mutual: false,
            });
        }
    }
    let pairs: HashSet<(usize, usize)> = covers
        .iter()
        .enumerate()
        .flat_map(|(a, list)| list.iter().map(move |c| (a, c.by)))
        .collect();
    for (a, list) in covers.iter_mut().enumerate() {
        for c in list {
            c.mutual = pairs.contains(&(c.by, a));
        }
    }

    // Best first: a one-way cover, the most direct, the nearest (file, package), then the
    // cheapest.
    for (a, list) in covers.iter_mut().enumerate() {
        list.retain(|c| c.relation != Relation::Sibling);
        let ta = &tests[a];
        list.sort_by(|x, y| {
            let rank = |c: &Cover| {
                let tb = &tests[c.by];
                (
                    c.mutual,
                    c.depth,
                    tb.path != ta.path,
                    pkg(tb) != pkg(ta),
                    tb.rules.len(),
                )
            };
            rank(x)
                .cmp(&rank(y))
                .then(
                    tests[x.by]
                        .secs
                        .unwrap_or(0.0)
                        .total_cmp(&tests[y.by].secs.unwrap_or(0.0)),
                )
                .then(x.by.cmp(&y.by))
        });
    }

    // The consistent plan: the slowest candidates first, each dropped for its best cover
    // that stays; a test something was dropped for stays.
    let mut order: Vec<usize> = (0..tests.len())
        .filter(|a| tests[*a].keep.is_none() && !covers[*a].is_empty())
        .collect();
    order.sort_by(|x, y| {
        tests[*y]
            .secs
            .unwrap_or(0.0)
            .total_cmp(&tests[*x].secs.unwrap_or(0.0))
            .then(x.cmp(y))
    });
    let mut dropped = vec![false; tests.len()];
    let mut stays = vec![false; tests.len()];
    for a in order {
        if stays[a] {
            continue;
        }
        if let Some(c) = covers[a].iter().find(|c| !dropped[c.by]) {
            dropped[a] = true;
            stays[c.by] = true;
            tests[a].dropped_for = Some(c.by);
        }
    }
    for (t, list) in tests.iter_mut().zip(covers) {
        t.covers = list;
    }
    Analysis {
        tests,
        groups,
        hubs,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A graph from `(name, package, kind, rules)` nodes and `from -> to` edges. Kinds: `t`
    /// a test, `p` a proptest, `h` a helper, `f` a library function.
    pub(crate) fn graph(nodes: &[(&str, &str, char, &[&str])], edges: &[(&str, &str)]) -> Graph {
        let funcs: Vec<Func> = nodes
            .iter()
            .map(|(name, pkg, kind, rules)| Func {
                symbol: name.to_string(),
                pkg: pkg.to_string(),
                path: if *kind == 'f' {
                    format!("crates/{pkg}/src/lib.rs")
                } else {
                    format!("crates/{pkg}/tests/it/t.rs")
                },
                module: if *kind == 'f' {
                    String::new()
                } else {
                    "t".into()
                },
                name: name.to_string(),
                line: 1,
                first: 1,
                last: 1,
                test: matches!(kind, 't' | 'p'),
                proptest: *kind == 'p',
                test_side: *kind != 'f',
                gpu: false,
                rules: rules.iter().map(|r| r.to_string()).collect(),
            })
            .collect();
        let id = |n: &str| funcs.iter().position(|f| f.name == n).unwrap() as u32;
        let mut out = vec![Vec::new(); funcs.len()];
        for (from, to) in edges {
            out[id(from) as usize].push(id(to));
        }
        for e in &mut out {
            e.sort();
        }
        // Every package is built on `lib` and `sim`; `top` on all.
        let all: BTreeSet<String> = funcs.iter().map(|f| f.pkg.clone()).collect();
        let sees = all
            .iter()
            .map(|p| {
                let below = match p.as_str() {
                    "top" => all.clone(),
                    _ => BTreeSet::from([p.clone()]),
                };
                (p.clone(), below)
            })
            .collect();
        Graph {
            implied: vec![Vec::new(); funcs.len()],
            funcs,
            edges: out,
            sees,
        }
    }

    fn opts() -> Options {
        Options {
            hub: 2,
            ..Default::default()
        }
    }

    fn test<'a>(a: &'a Analysis, name: &str) -> &'a Test {
        a.tests
            .iter()
            .find(|t| t.name == format!("t::{name}"))
            .unwrap()
    }

    fn covers(a: &Analysis, name: &str) -> Vec<(String, Relation, u8)> {
        // (`mutual` is checked where it matters.)
        test(a, name)
            .covers
            .iter()
            .map(|c| (a.tests[c.by].name.clone(), c.relation, c.depth))
            .collect()
    }

    // spec: SFX-343
    /// `low` checks `a`; `high` checks `b`, which calls `a`, and names the same rule.
    #[test]
    fn a_test_of_a_callee_is_covered_by_the_test_of_its_caller() {
        let g = graph(
            &[
                ("a", "lib", 'f', &[]),
                ("b", "lib", 'f', &[]),
                ("low", "lib", 't', &["AAA-001"]),
                ("high", "lib", 't', &["AAA-001", "AAA-002"]),
            ],
            &[("b", "a"), ("low", "a"), ("high", "b")],
        );
        let a = analyze(&g, &opts());
        assert_eq!(covers(&a, "low"), [("t::high".into(), Relation::Called, 1)]);
        assert!(!test(&a, "low").covers[0].mutual);
        assert!(test(&a, "low").candidate());
        assert_eq!(
            a.tests[test(&a, "low").dropped_for.unwrap()].name,
            "t::high"
        );
        // `high` reaches nothing that covers it: `low` does not reach `b`, and `high` is
        // the last test of AAA-002.
        assert!(covers(&a, "high").is_empty());
        assert_eq!(test(&a, "high").keep, Some(Keep::LastOfRule));
        assert_eq!(test(&a, "high").sole_rules, ["AAA-002"]);
    }

    // spec: SFX-343
    #[test]
    fn a_rule_the_caller_does_not_name_keeps_the_callees_test() {
        let g = graph(
            &[
                ("a", "lib", 'f', &[]),
                ("b", "lib", 'f', &[]),
                ("low", "lib", 't', &["AAA-001"]),
                ("high", "lib", 't', &["AAA-002"]),
                ("other", "lib", 't', &["AAA-001"]),
                ("c", "lib", 'f', &[]),
            ],
            &[("b", "a"), ("low", "a"), ("high", "b"), ("other", "c")],
        );
        let a = analyze(&g, &opts());
        // `high` reaches `a` but names another rule; `other` names the rule but never
        // reaches `a`.
        assert!(covers(&a, "low").is_empty());
        assert!(!test(&a, "low").candidate());
    }

    // spec: SFX-343
    #[test]
    fn subjects_are_found_through_helpers_and_rules_come_from_them() {
        let g = graph(
            &[
                ("a", "lib", 'f', &[]),
                ("inner", "lib", 'f', &[]),
                ("helper", "lib", 'h', &["AAA-003"]),
                ("uses", "lib", 't', &[]),
            ],
            &[("uses", "helper"), ("helper", "a"), ("a", "inner")],
        );
        let a = analyze(&g, &opts());
        let t = test(&a, "uses");
        // `a` through the helper; not `inner` (behind a subject).
        let names: Vec<&str> = t
            .subjects
            .iter()
            .map(|s| g.funcs[*s as usize].name.as_str())
            .collect();
        assert_eq!(names, ["a"]);
        assert_eq!(t.rules, ["AAA-003"]);
    }

    // spec: SFX-343
    #[test]
    fn the_same_subjects_and_rules_are_siblings_not_candidates() {
        let g = graph(
            &[
                ("a", "lib", 'f', &[]),
                ("one", "lib", 't', &["AAA-001"]),
                ("two", "lib", 't', &["AAA-001"]),
            ],
            &[("one", "a"), ("two", "a")],
        );
        let a = analyze(&g, &opts());
        assert!(covers(&a, "one").is_empty() && covers(&a, "two").is_empty());
        assert_eq!(a.groups.len(), 1);
        assert_eq!(a.groups[0].tests.len(), 2);
        assert_eq!(test(&a, "one").group, Some(0));
    }

    // spec: SFX-343
    #[test]
    fn property_and_determinism_tests_are_kept() {
        let g = graph(
            &[
                ("a", "lib", 'f', &[]),
                ("b", "lib", 'f', &[]),
                ("prop", "lib", 'p', &[]),
                ("runs_bit_for_bit", "lib", 't', &[]),
                ("high", "lib", 't', &[]),
            ],
            &[
                ("b", "a"),
                ("prop", "a"),
                ("runs_bit_for_bit", "a"),
                ("high", "b"),
            ],
        );
        let a = analyze(
            &g,
            &Options {
                hub: 5,
                ..Default::default()
            },
        );
        assert_eq!(test(&a, "prop").keep, Some(Keep::Proptest));
        assert_eq!(test(&a, "runs_bit_for_bit").keep, Some(Keep::Determinism));
        // Each is covered by `high` all the same, and none is a candidate or dropped.
        for name in ["prop", "runs_bit_for_bit"] {
            assert_eq!(covers(&a, name).len(), 1, "{name}");
            assert!(!test(&a, name).candidate(), "{name}");
            assert_eq!(test(&a, name).dropped_for, None, "{name}");
        }
    }

    // spec: SFX-343
    #[test]
    fn a_hub_is_setup_and_an_app_level_test_is_covered_by_rules_from_above() {
        // `app` is a subject of four tests (> hub 2): setup. `sim_test` has nothing else.
        let g = graph(
            &[
                ("app", "sim", 'f', &[]),
                ("listen", "top", 'f', &[]),
                ("sim_test", "sim", 't', &["DCK-001"]),
                ("sim_more", "sim", 't', &["DCK-001", "DCK-002"]),
                ("sim_else", "sim", 't', &["DCK-009"]),
                ("top_test", "top", 't', &["DCK-001", "DCK-009"]),
            ],
            &[
                ("listen", "app"),
                ("sim_test", "app"),
                ("sim_more", "app"),
                ("sim_else", "app"),
                ("top_test", "listen"),
                ("top_test", "app"),
            ],
        );
        let a = analyze(&g, &opts());
        assert_eq!(g.funcs[a.hubs[0].0 as usize].name, "app");
        assert!(test(&a, "sim_test").distinct.is_empty());
        assert_eq!(
            covers(&a, "sim_test"),
            [
                ("t::sim_more".into(), Relation::MoreRules, 0),
                ("t::top_test".into(), Relation::HigherLevel, 0),
            ]
        );
        // A lower package never covers a higher one by rules alone.
        assert!(covers(&a, "top_test").is_empty());
    }

    // spec: SFX-343
    #[test]
    fn what_a_test_only_implies_is_reached_and_is_no_subject() {
        // `app_test` names a plugin type: its `build` (implied) names the system `step`,
        // which calls `a`. `low` checks `a`.
        let mut g = graph(
            &[
                ("a", "lib", 'f', &[]),
                ("step", "lib", 'f', &[]),
                ("build", "lib", 'f', &[]),
                ("low", "lib", 't', &["AAA-001"]),
                ("app_test", "lib", 't', &["AAA-001"]),
            ],
            &[("build", "step"), ("step", "a"), ("low", "a")],
        );
        g.implied[4] = vec![2];
        let a = analyze(&g, &opts());
        assert!(test(&a, "app_test").subjects.is_empty());
        assert_eq!(
            covers(&a, "low"),
            [("t::app_test".into(), Relation::Called, 2)]
        );
    }

    // spec: SFX-343
    #[test]
    fn a_gated_test_covers_only_tests_gated_alike() {
        let mut g = graph(
            &[
                ("a", "lib", 'f', &[]),
                ("b", "lib", 'f', &[]),
                ("low", "lib", 't', &[]),
                ("high", "lib", 't', &[]),
            ],
            &[("b", "a"), ("low", "a"), ("high", "b")],
        );
        // `high` needs a GPU: it does not run where `low` runs.
        g.funcs[3].gpu = true;
        assert!(covers(&analyze(&g, &opts()), "low").is_empty());
        // Both gated: it covers.
        g.funcs[2].gpu = true;
        assert_eq!(covers(&analyze(&g, &opts()), "low").len(), 1);
    }

    // spec: SFX-343
    #[test]
    fn the_plan_drops_no_test_for_a_dropped_one() {
        // `x` and `y` reach each other's subjects (`a` and `b` call each other) and name no
        // rule: each covers the other, and only the slower is dropped.
        let g = graph(
            &[
                ("a", "lib", 'f', &[]),
                ("b", "lib", 'f', &[]),
                ("x", "lib", 't', &[]),
                ("y", "lib", 't', &[]),
            ],
            &[("a", "b"), ("b", "a"), ("x", "a"), ("y", "b")],
        );
        let mut o = opts();
        o.times.insert(("lib::it".into(), "t::x".into()), 9.0);
        o.times.insert(("lib::it".into(), "t::y".into()), 1.0);
        let a = analyze(&g, &o);
        assert!(test(&a, "x").candidate() && test(&a, "y").candidate());
        assert!(test(&a, "x").covers[0].mutual && test(&a, "y").covers[0].mutual);
        assert_eq!(a.tests[test(&a, "x").dropped_for.unwrap()].name, "t::y");
        assert_eq!(test(&a, "y").dropped_for, None);
        assert_eq!(test(&a, "x").secs, Some(9.0));
    }
}

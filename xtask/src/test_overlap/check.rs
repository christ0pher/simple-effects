//! `test-overlap --check` (spec `docs/spec.md` SFX-345): the duplicates a change may not add.
//!
//! Two kinds of finding fail the check, each unless `xtask/test-overlap-accepted.toml`
//! accepts it with a reason:
//!
//! * a **strong candidate**: a test another test covers one way, naming every rule it names
//!   and reaching its distinctive subjects at most two calls deep ([`super::Strength`]);
//! * a **merge group**: tests with the same distinctive subjects and the same rules, the same
//!   thing checked with other inputs (one test with cases, or a property test, says it once).
//!
//! An accepted entry that no longer matches (the test renamed, removed or no longer covered,
//! the group's members changed) fails too, so the list stays exactly what is accepted.

use super::analyze::Analysis;
use super::{Strength, strength};
use crate::err::{Context, Result};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// The file of accepted duplicates, relative to the repository root.
pub const ACCEPTED_FILE: &str = "xtask/test-overlap-accepted.toml";

/// What `xtask/test-overlap-accepted.toml` accepts.
#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Accepted {
    /// Strong candidates that stay, by test id (`suite name`).
    #[serde(default)]
    pub candidate: Vec<AcceptedCandidate>,
    /// Merge groups that stay, by their members' ids.
    #[serde(default)]
    pub group: Vec<AcceptedGroup>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AcceptedCandidate {
    pub test: String,
    pub reason: String,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AcceptedGroup {
    pub tests: Vec<String>,
    pub reason: String,
}

impl Accepted {
    /// Reads the file's text; every entry needs a reason that is not empty.
    pub fn parse(text: &str) -> Result<Self> {
        let accepted: Accepted = toml::from_str(text).context(ACCEPTED_FILE)?;
        let blank = |r: &str| r.trim().is_empty();
        if let Some(c) = accepted.candidate.iter().find(|c| blank(&c.reason)) {
            crate::err::bail!("{ACCEPTED_FILE}: {} is accepted without a reason", c.test);
        }
        if let Some(g) = accepted.group.iter().find(|g| blank(&g.reason)) {
            crate::err::bail!(
                "{ACCEPTED_FILE}: the group {:?} is accepted without a reason",
                g.tests
            );
        }
        // Each test and each group once: a second entry would hide which reason holds.
        let mut tests = BTreeSet::new();
        if let Some(c) = accepted.candidate.iter().find(|c| !tests.insert(&c.test)) {
            crate::err::bail!("{ACCEPTED_FILE}: {} is accepted twice", c.test);
        }
        let mut groups = BTreeSet::new();
        for g in &accepted.group {
            let mut members = g.tests.clone();
            members.sort();
            if members.windows(2).any(|w| w[0] == w[1]) {
                crate::err::bail!(
                    "{ACCEPTED_FILE}: the group {:?} names a test twice",
                    g.tests
                );
            }
            if !groups.insert(members) {
                crate::err::bail!("{ACCEPTED_FILE}: the group {:?} is accepted twice", g.tests);
            }
        }
        Ok(accepted)
    }
}

/// One reason the check fails.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Finding {
    /// A strong candidate not accepted: the test and the test covering it.
    Candidate { test: String, by: String },
    /// A merge group not accepted, its members' ids in order.
    Group { tests: Vec<String> },
    /// An accepted group that gained members: the tests that joined it, and the group as
    /// accepted.
    GroupGrew {
        joined: Vec<String>,
        accepted: Vec<String>,
    },
    /// An accepted candidate that is not a strong candidate (any more).
    StaleCandidate { test: String },
    /// An accepted group that is not a merge group as listed (any more).
    StaleGroup { tests: Vec<String> },
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Finding::Candidate { test, by } => write!(
                f,
                "duplicate: `{test}` is covered by `{by}` (merge them, or accept it with a reason)"
            ),
            Finding::Group { tests } => write!(
                f,
                "duplicates: the same subjects and rules in {} tests: {} (make them one test, \
                 or accept the group with a reason)",
                tests.len(),
                tests.join(", ")
            ),
            Finding::GroupGrew { joined, accepted } => write!(
                f,
                "duplicates: {} joined an accepted group of the same subjects and rules ({}) \
                 (fold it into one of them, or add it to the group's entry with a reason)",
                joined.join(", "),
                accepted.join(", ")
            ),
            Finding::StaleCandidate { test } => write!(
                f,
                "{ACCEPTED_FILE}: `{test}` is no longer a strong candidate (remove the entry)"
            ),
            Finding::StaleGroup { tests } => write!(
                f,
                "{ACCEPTED_FILE}: no merge group is exactly {} (update or remove the entry)",
                tests.join(", ")
            ),
        }
    }
}

/// What fails the check, in a stable order: nothing when every duplicate is accepted and
/// every accepted entry still matches.
pub fn check(a: &Analysis, accepted: &Accepted) -> Vec<Finding> {
    let mut out = BTreeSet::new();
    let strong: BTreeMap<String, String> = a
        .tests
        .iter()
        .filter(|t| t.candidate() && strength(t) == Some(Strength::Strong))
        .map(|t| (t.id(), a.tests[t.covers[0].by].id()))
        .collect();
    let accepted_tests: BTreeSet<&str> =
        accepted.candidate.iter().map(|c| c.test.as_str()).collect();
    for (test, by) in &strong {
        if !accepted_tests.contains(test.as_str()) {
            out.insert(Finding::Candidate {
                test: test.clone(),
                by: by.clone(),
            });
        }
    }
    for test in accepted_tests {
        if !strong.contains_key(test) {
            out.insert(Finding::StaleCandidate { test: test.into() });
        }
    }
    let groups: BTreeSet<Vec<String>> = a
        .groups
        .iter()
        .map(|g| {
            let mut ids: Vec<String> = g.tests.iter().map(|t| a.tests[*t].id()).collect();
            ids.sort();
            ids
        })
        .collect();
    let accepted_groups: BTreeSet<Vec<String>> = accepted
        .group
        .iter()
        .map(|g| {
            let mut ids = g.tests.clone();
            ids.sort();
            ids
        })
        .collect();
    // A group found that holds an accepted one whole is that group grown: say which tests
    // joined it, not that a group is new and the accepted one stale.
    let mut grown = BTreeSet::new();
    for g in groups.difference(&accepted_groups) {
        let within = accepted_groups
            .difference(&groups)
            .find(|a| a.iter().all(|t| g.contains(t)));
        match within {
            Some(a) => {
                grown.insert(a.clone());
                out.insert(Finding::GroupGrew {
                    joined: g.iter().filter(|t| !a.contains(t)).cloned().collect(),
                    accepted: a.clone(),
                });
            }
            None => {
                out.insert(Finding::Group { tests: g.clone() });
            }
        }
    }
    for g in accepted_groups.difference(&groups) {
        if !grown.contains(g) {
            out.insert(Finding::StaleGroup { tests: g.clone() });
        }
    }
    out.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_overlap::analyze::tests::graph;
    use crate::test_overlap::analyze::{Options, analyze};

    /// `low` checks `a`; `high` checks `b`, which calls `a`, under the same rule: `low` is a
    /// strong candidate. `one` and `two` check `c` under another rule: a merge group.
    fn analysis() -> Analysis {
        let g = graph(
            &[
                ("a", "lib", 'f', &[]),
                ("b", "lib", 'f', &[]),
                ("c", "lib", 'f', &[]),
                ("low", "lib", 't', &["AAA-001"]),
                ("high", "lib", 't', &["AAA-001"]),
                ("one", "lib", 't', &["AAA-002"]),
                ("two", "lib", 't', &["AAA-002"]),
            ],
            &[
                ("b", "a"),
                ("low", "a"),
                ("high", "b"),
                ("one", "c"),
                ("two", "c"),
            ],
        );
        analyze(
            &g,
            &Options {
                hub: 5,
                ..Default::default()
            },
        )
    }

    const LOW: &str = "lib::it t::low";
    const HIGH: &str = "lib::it t::high";
    const ONE: &str = "lib::it t::one";
    const TWO: &str = "lib::it t::two";

    fn accept(text: &str) -> Accepted {
        Accepted::parse(text).unwrap()
    }

    // spec: SFX-345
    #[test]
    fn a_duplicate_not_accepted_fails_and_names_its_cover() {
        let findings = check(&analysis(), &Accepted::default());
        assert_eq!(
            findings,
            [
                Finding::Candidate {
                    test: LOW.into(),
                    by: HIGH.into()
                },
                Finding::Group {
                    tests: vec![ONE.into(), TWO.into()]
                },
            ]
        );
        assert_eq!(
            findings[0].to_string(),
            "duplicate: `lib::it t::low` is covered by `lib::it t::high` (merge them, or \
             accept it with a reason)"
        );
        assert!(
            findings[1]
                .to_string()
                .contains("2 tests: lib::it t::one, lib::it t::two")
        );
    }

    // spec: SFX-345
    #[test]
    fn what_is_accepted_with_a_reason_passes() {
        // The group's members in any order.
        let accepted = accept(&format!(
            "[[candidate]]\ntest = \"{LOW}\"\nreason = \"checks the clamp high does not\"\n\n\
             [[group]]\ntests = [\"{TWO}\", \"{ONE}\"]\nreason = \"two scenes\"\n"
        ));
        assert_eq!(check(&analysis(), &accepted), []);
    }

    // spec: SFX-345
    #[test]
    fn an_entry_that_no_longer_matches_fails() {
        let accepted = accept(&format!(
            "[[candidate]]\ntest = \"{LOW}\"\nreason = \"r\"\n\n\
             [[candidate]]\ntest = \"lib::it t::renamed\"\nreason = \"r\"\n\n\
             [[candidate]]\ntest = \"{HIGH}\"\nreason = \"not a candidate\"\n\n\
             [[group]]\ntests = [\"{ONE}\", \"lib::it t::gone\"]\nreason = \"a member left\"\n"
        ));
        let findings = check(&analysis(), &accepted);
        // The group as found is not the accepted one grown (that one names a test it lacks):
        // a group not accepted, and an entry that matches nothing.
        assert_eq!(
            findings,
            [
                Finding::Group {
                    tests: vec![ONE.into(), TWO.into()]
                },
                Finding::StaleCandidate { test: HIGH.into() },
                Finding::StaleCandidate {
                    test: "lib::it t::renamed".into()
                },
                Finding::StaleGroup {
                    tests: vec!["lib::it t::gone".into(), ONE.into()]
                },
            ]
        );
        assert!(
            findings[1]
                .to_string()
                .contains("no longer a strong candidate")
        );
    }

    // spec: SFX-345
    #[test]
    fn a_test_that_joins_an_accepted_group_is_named() {
        // `three` checks `c` under AAA-002 too: the accepted pair became a group of three.
        let g = graph(
            &[
                ("c", "lib", 'f', &[]),
                ("one", "lib", 't', &["AAA-002"]),
                ("two", "lib", 't', &["AAA-002"]),
                ("three", "lib", 't', &["AAA-002"]),
            ],
            &[("one", "c"), ("two", "c"), ("three", "c")],
        );
        let a = analyze(
            &g,
            &Options {
                hub: 5,
                ..Default::default()
            },
        );
        let accepted = accept(&format!(
            "[[group]]\ntests = [\"{ONE}\", \"{TWO}\"]\nreason = \"two scenes\"\n"
        ));
        let findings = check(&a, &accepted);
        assert_eq!(
            findings,
            [Finding::GroupGrew {
                joined: vec!["lib::it t::three".into()],
                accepted: vec![ONE.into(), TWO.into()],
            }]
        );
        assert!(
            findings[0]
                .to_string()
                .starts_with("duplicates: lib::it t::three joined an accepted group"),
            "{}",
            findings[0]
        );
    }

    // spec: SFX-345
    #[test]
    fn an_entry_needs_a_reason_and_known_keys() {
        assert_eq!(Accepted::parse("").unwrap(), Accepted::default());
        let no_reason = Accepted::parse(&format!("[[candidate]]\ntest = \"{LOW}\"\n"));
        assert!(no_reason.is_err());
        let blank = Accepted::parse(&format!(
            "[[candidate]]\ntest = \"{LOW}\"\nreason = \" \"\n"
        ))
        .unwrap_err()
        .to_string();
        assert!(blank.contains("accepted without a reason"), "{blank}");
        let blank_group =
            Accepted::parse(&format!("[[group]]\ntests = [\"{ONE}\"]\nreason = \"\"\n"));
        assert!(blank_group.is_err());
        let unknown = Accepted::parse(&format!(
            "[[candidate]]\ntest = \"{LOW}\"\nreason = \"r\"\nby = \"{HIGH}\"\n"
        ));
        assert!(unknown.is_err());
        assert!(Accepted::parse("[[dropped]]\ntest = \"x\"\n").is_err());
    }

    // spec: SFX-345
    #[test]
    fn a_test_or_a_group_is_accepted_once() {
        let twice = Accepted::parse(&format!(
            "[[candidate]]\ntest = \"{LOW}\"\nreason = \"a\"\n\n\
             [[candidate]]\ntest = \"{LOW}\"\nreason = \"b\"\n"
        ))
        .unwrap_err()
        .to_string();
        assert!(
            twice.contains("lib::it t::low is accepted twice"),
            "{twice}"
        );
        let group_twice = Accepted::parse(&format!(
            "[[group]]\ntests = [\"{ONE}\", \"{TWO}\"]\nreason = \"a\"\n\n\
             [[group]]\ntests = [\"{TWO}\", \"{ONE}\"]\nreason = \"b\"\n"
        ))
        .unwrap_err()
        .to_string();
        assert!(group_twice.contains("is accepted twice"), "{group_twice}");
        let member_twice = Accepted::parse(&format!(
            "[[group]]\ntests = [\"{ONE}\", \"{ONE}\"]\nreason = \"a\"\n"
        ))
        .unwrap_err()
        .to_string();
        assert!(
            member_twice.contains("names a test twice"),
            "{member_twice}"
        );
    }

    // spec: SFX-345
    #[test]
    fn a_medium_or_kept_cover_does_not_fail() {
        // `high` covers the property test `prop` (kept), and `top` covers `deep` three calls
        // deep (a medium candidate): neither fails the check.
        let g = graph(
            &[
                ("a", "lib", 'f', &[]),
                ("b", "lib", 'f', &[]),
                ("prop", "lib", 'p', &["AAA-001"]),
                ("high", "lib", 't', &["AAA-001"]),
                ("deep", "lib", 't', &["AAA-003"]),
                ("x", "lib", 'f', &[]),
                ("y", "lib", 'f', &[]),
                ("z", "lib", 'f', &[]),
                ("top", "lib", 't', &["AAA-003"]),
            ],
            &[
                ("b", "a"),
                ("prop", "a"),
                ("high", "b"),
                // `top` reaches `deep`'s subject three calls deep: medium.
                ("deep", "z"),
                ("x", "y"),
                ("y", "b"),
                ("b", "z"),
                ("top", "x"),
            ],
        );
        let a = analyze(
            &g,
            &Options {
                hub: 5,
                ..Default::default()
            },
        );
        let deep = a.tests.iter().find(|t| t.name == "t::deep").unwrap();
        assert!(deep.candidate());
        assert_eq!(strength(deep), Some(Strength::Medium));
        assert_eq!(check(&a, &Accepted::default()), []);
    }
}

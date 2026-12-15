//! `cargo xtask <command>`: the repository's development tools (not published).
//!
//! * `test-overlap`: which tests another test already covers, from the call graph
//!   rust-analyzer indexes and the `// spec:` rules (spec `docs/spec.md` SFX-343..SFX-346;
//!   `target/test-overlap/candidates.md`); `--check` fails on a duplicate not accepted in
//!   `xtask/test-overlap-accepted.toml` (`just test-overlap`, CI).

mod err;
mod test_overlap;

use err::{Error, Result};
use std::path::PathBuf;

const HELP: &str = "\
cargo xtask test-overlap [OPTIONS]
  Lists the tests another test already covers: the workspace's call graph (rust-analyzer's
  SCIP index, cached by the sources' hash), the `// spec:` rules each test names and the times
  of the last nextest run. Deletes nothing; writes candidates.md and report.json.

  --check            fail on a strong candidate or merge group not accepted in
                     xtask/test-overlap-accepted.toml, or on an entry there that is stale
  --explain TEXT     print what is known of the tests whose id contains TEXT
  --junit FILE       the JUnit report with the tests' times
                     [default: target/nextest/default/junit.xml]
  --out DIR          the graph cache and the outputs [default: target/test-overlap]
  --hub N            a function more tests than this name is setup [default: 25]
  --top N            the rows of each table in candidates.md [default: 60]
  --refresh          index again though no source changed
  --keep-index       keep rust-analyzer's index next to the graph
  --index FILE       read this SCIP index instead of running rust-analyzer
  --threads N        rust-analyzer's threads and its cargo's jobs [default: 4]
";

/// The repository root (xtask lives one level below it).
fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the repository")
        .to_path_buf()
}

/// Cargo's target directory: `CARGO_TARGET_DIR` (a relative one from where cargo was run),
/// else the repository's `target/`. A `build.target-dir` of a cargo configuration is not read:
/// pass `--out` and `--junit` then.
fn target_dir(env: Option<std::ffi::OsString>, cwd: &std::path::Path) -> PathBuf {
    match env {
        Some(dir) if !dir.is_empty() => cwd.join(dir),
        _ => repo_root().join("target"),
    }
}

/// `test-overlap`'s options from the command line, the outputs under `target`.
fn overlap_options(
    mut args: impl Iterator<Item = String>,
    target: PathBuf,
) -> Result<test_overlap::Options> {
    let mut o = test_overlap::Options {
        junit: target.join("nextest/default/junit.xml"),
        out: target.join("test-overlap"),
        hub: 25,
        top: 60,
        refresh: false,
        keep_index: false,
        index: None,
        threads: 4,
        explain: None,
        check: false,
    };
    while let Some(a) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| Error::msg(format!("{a} needs a value")))
        };
        let number = |v: String| {
            v.parse::<usize>()
                .map_err(|_| Error::msg(format!("{a}: not a number: {v}")))
        };
        match a.as_str() {
            "--check" => o.check = true,
            "--refresh" => o.refresh = true,
            "--keep-index" => o.keep_index = true,
            "--explain" => o.explain = Some(value()?),
            "--junit" => o.junit = value()?.into(),
            "--out" => o.out = value()?.into(),
            "--index" => o.index = Some(value()?.into()),
            "--hub" => o.hub = number(value()?)?,
            "--top" => o.top = number(value()?)?,
            "--threads" => o.threads = number(value()?)?,
            "-h" | "--help" => {
                print!("{HELP}");
                std::process::exit(0);
            }
            other => return Err(Error::msg(format!("unknown option {other}\n\n{HELP}"))),
        }
    }
    Ok(o)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let result = match args.next().as_deref() {
        Some("test-overlap") => {
            let cwd = std::env::current_dir().unwrap_or_else(|_| repo_root());
            let target = target_dir(std::env::var_os("CARGO_TARGET_DIR"), &cwd);
            overlap_options(args, target).and_then(|o| test_overlap::run(&repo_root(), o))
        }
        Some("-h" | "--help") | None => {
            print!("{HELP}");
            Ok(())
        }
        Some(other) => Err(Error::msg(format!("unknown command {other}\n\n{HELP}"))),
    };
    if let Err(e) = result {
        eprintln!("xtask: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(path: &str) -> String {
        std::fs::read_to_string(repo_root().join(path)).unwrap()
    }

    /// A recipe's body in the justfile: its lines up to the next blank line.
    fn recipe(just: &str, header: &str) -> String {
        let start = just
            .find(&format!("\n{header}\n"))
            .unwrap_or_else(|| panic!("no recipe `{header}`"));
        just[start + header.len() + 2..]
            .split("\n\n")
            .next()
            .unwrap()
            .to_string()
    }

    // spec: SFX-346
    #[test]
    fn just_runs_the_check_alone_and_in_check() {
        let just = read("justfile");
        assert_eq!(
            recipe(&just, "test-overlap *ARGS:").trim(),
            "cargo xtask test-overlap --check {{ARGS}}"
        );
        let check: Vec<String> = recipe(&just, "check:")
            .lines()
            .map(|l| l.trim().to_string())
            .collect();
        let tests = check
            .iter()
            .position(|l| l == "cargo nextest run --workspace")
            .unwrap();
        assert_eq!(check[tests + 1], "just test-overlap", "{check:?}");
        let alias = read(".cargo/config.toml");
        assert!(
            alias.contains("[alias]\n") && alias.contains("\nxtask = \"run -q -p xtask --\"\n"),
            "{alias}"
        );
        // The JUnit report the times come from (SFX-344).
        let nextest = read(".config/nextest.toml");
        assert!(nextest.contains("[profile.default.junit]\npath = \"junit.xml\"\n"));
    }

    // spec: SFX-346
    #[test]
    fn ci_runs_the_check_with_the_toolchains_rust_analyzer() {
        let ci = read(".github/workflows/ci.yml");
        let start = ci.find("\n  test-overlap:\n").expect("a job test-overlap");
        let job = &ci[start + 1..];
        let job = &job[..job.find("\n\n").unwrap_or(job.len())];
        assert!(job.contains("\n    name: duplicate tests\n"), "{job}");
        assert!(
            job.ends_with("\n      - run: cargo run --locked -q -p xtask -- test-overlap --check"),
            "{job}"
        );
        let toolchain = read("rust-toolchain.toml");
        assert!(toolchain.contains("\"rust-analyzer\""), "{toolchain}");
    }

    // spec: SFX-346
    #[test]
    fn xtask_is_not_published_and_adds_no_crate() {
        let manifest = read("xtask/Cargo.toml");
        assert!(manifest.contains("\npublish = false\n"), "{manifest}");
        let workspace = read("Cargo.toml");
        assert!(workspace.contains("members = [\"crates/*\", \"xtask\"]"));
        // Every package of the lock file but xtask is reached from the other members: xtask
        // brings none of its own, not even a second version or one a feature turns on.
        let lock = read("Cargo.lock");
        struct Package {
            name: String,
            version: String,
            local: bool,
            deps: Vec<(String, Option<String>)>,
        }
        let packages: Vec<Package> = lock
            .split("\n[[package]]\n")
            .skip(1)
            .map(|p| {
                let field = |key: &str| {
                    p.lines()
                        .find_map(|l| l.strip_prefix(&format!("{key} = \"")))
                        .map(|v| v.trim_end_matches('"').to_string())
                };
                let deps = p
                    .split("dependencies = [\n")
                    .nth(1)
                    .map(|d| {
                        d.split("\n]")
                            .next()
                            .unwrap()
                            .lines()
                            .map(|l| {
                                let entry = l.trim().trim_matches(|c| c == '"' || c == ',');
                                let mut parts = entry.split(' ');
                                let name = parts.next().unwrap().to_string();
                                (name, parts.next().map(str::to_string))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                Package {
                    name: field("name").unwrap(),
                    version: field("version").unwrap(),
                    local: !p.contains("\nsource = "),
                    deps,
                }
            })
            .collect();
        let find = |(name, version): &(String, Option<String>)| {
            let found: Vec<usize> = (0..packages.len())
                .filter(|i| {
                    packages[*i].name == *name
                        && version.as_ref().is_none_or(|v| packages[*i].version == *v)
                })
                .collect();
            assert_eq!(found.len(), 1, "{name} {version:?}");
            found[0]
        };
        let mut reached: Vec<usize> = (0..packages.len())
            .filter(|i| packages[*i].local && packages[*i].name != "xtask")
            .collect();
        let mut i = 0;
        while i < reached.len() {
            for dep in &packages[reached[i]].deps {
                let d = find(dep);
                if !reached.contains(&d) {
                    reached.push(d);
                }
            }
            i += 1;
        }
        let ours = packages.iter().position(|p| p.name == "xtask").unwrap();
        assert!(packages[ours].deps.iter().any(|(n, _)| n == "blake3"));
        let alone: Vec<&str> = (0..packages.len())
            .filter(|i| *i != ours && !reached.contains(i))
            .map(|i| packages[i].name.as_str())
            .collect();
        assert!(alone.is_empty(), "only xtask brings {alone:?}");
    }

    // spec: SFX-346
    #[test]
    fn the_options_have_their_defaults_and_refuse_what_they_do_not_know() {
        let target = PathBuf::from("/t");
        let none = std::iter::empty();
        let o = overlap_options(none, target.clone()).unwrap();
        assert!(!o.check && o.explain.is_none() && o.index.is_none());
        assert_eq!((o.hub, o.top, o.threads), (25, 60, 4));
        assert_eq!(o.out, target.join("test-overlap"));
        assert_eq!(o.junit, target.join("nextest/default/junit.xml"));
        let args = ["--check", "--hub", "30", "--explain", "kit"].map(String::from);
        let o = overlap_options(args.into_iter(), target.clone()).unwrap();
        assert!(o.check);
        assert_eq!((o.hub, o.explain.as_deref()), (30, Some("kit")));
        for bad in [&["--hub"][..], &["--hub", "x"], &["--nope"]] {
            let args = bad.iter().map(|a| a.to_string());
            assert!(overlap_options(args, target.clone()).is_err(), "{bad:?}");
        }
    }

    // spec: SFX-346
    #[test]
    fn the_target_directory_is_cargos() {
        let cwd = PathBuf::from("/work/here");
        assert_eq!(target_dir(None, &cwd), repo_root().join("target"));
        assert_eq!(
            target_dir(Some("".into()), &cwd),
            repo_root().join("target")
        );
        assert_eq!(target_dir(Some("t".into()), &cwd), cwd.join("t"));
        let absolute = std::env::temp_dir().join("t");
        assert_eq!(target_dir(Some(absolute.clone().into()), &cwd), absolute);
    }
}

//! The three crates' packages (spec docs/spec.md SFX-199): what crates.io needs in each
//! manifest, read from the workspace's files.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A text file with LF line ends (a Windows checkout may hold CRLF; `.gitattributes` asks for
/// LF, this keeps the tests right either way).
fn read(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .replace("\r\n", "\n")
}

/// The presets' effect files (only `*.effect.ron`: a stray `.DS_Store` is not a preset).
fn preset_files() -> Vec<PathBuf> {
    let dir = root().join("crates/bevy_simple_effects/assets/effects");
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".effect.ron"))
        .collect();
    files.sort();
    files
}

/// The value of `key = …` on its own line of `text` (the first such line).
fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim() == key).then(|| v.trim())
    })
}

/// `"1.97.1"` as numbers.
fn version(v: &str) -> Vec<u32> {
    v.trim_matches('"')
        .split('.')
        .map(|p| p.parse().unwrap())
        .collect()
}

const CRATES: [&str; 3] = [
    "simple_effects",
    "bevy_simple_effects",
    "simple_effects_editor",
];

const REPOSITORY: &str = "\"https://github.com/christ0pher/simple-effects\"";

// spec: SFX-199
#[test]
fn every_manifest_has_what_crates_io_needs() {
    let workspace = read(&root().join("Cargo.toml"));
    assert_eq!(value(&workspace, "repository"), Some(REPOSITORY));
    assert_eq!(value(&workspace, "homepage"), Some(REPOSITORY));
    assert_eq!(value(&workspace, "license"), Some("\"MIT OR Apache-2.0\""));
    for name in CRATES {
        let dir = root().join("crates").join(name);
        let m = read(&dir.join("Cargo.toml"));
        assert_eq!(value(&m, "name"), Some(format!("\"{name}\"").as_str()));
        let description = value(&m, "description").unwrap_or_default();
        assert!(description.len() > 20, "{name}: a description");
        assert_eq!(
            value(&m, "license"),
            Some("\"MIT OR Apache-2.0\""),
            "{name}"
        );
        for key in [
            "version.workspace",
            "edition.workspace",
            "rust-version.workspace",
            "repository.workspace",
            "homepage.workspace",
        ] {
            assert_eq!(value(&m, key), Some("true"), "{name}: {key}");
        }
        assert_eq!(
            value(&m, "documentation"),
            Some(format!("\"https://docs.rs/{name}\"").as_str()),
            "{name}"
        );
        assert_eq!(value(&m, "readme"), Some("\"README.md\""), "{name}");
        assert_eq!(value(&m, "exclude"), Some("[\"tests/\"]"), "{name}");
        let keywords = value(&m, "keywords").unwrap_or_default();
        let n = keywords.matches('"').count() / 2;
        assert!((1..=5).contains(&n), "{name}: {n} keywords");
        assert!(value(&m, "categories").is_some(), "{name}: categories");
        for file in ["README.md", "LICENSE-MIT", "LICENSE-APACHE"] {
            assert!(dir.join(file).is_file(), "{name}: {file}");
        }
    }
}

// spec: SFX-199
#[test]
fn the_crates_depend_on_each_other_by_version_and_on_bevy_0_20_1() {
    let workspace = read(&root().join("Cargo.toml"));
    let ours = value(&workspace, "version").unwrap();
    for name in ["simple_effects", "bevy_simple_effects"] {
        let dep = value(&workspace, name).unwrap_or_else(|| panic!("no dependency {name}"));
        assert!(dep.contains("path = "), "{name}: {dep}");
        assert!(dep.contains(&format!("version = {ours}")), "{name}: {dep}");
    }
    let bevy = value(&workspace, "bevy").unwrap();
    assert!(bevy.contains("version = \"0.20.1\""), "{bevy}");
    // At least Bevy 0.20.1's own rust-version.
    let msrv = version(value(&workspace, "rust-version").unwrap());
    assert!(msrv >= vec![1, 97, 1], "{msrv:?}");
}

// spec: SFX-199
#[test]
fn the_changelog_has_the_coming_version() {
    let workspace = read(&root().join("Cargo.toml"));
    let ours = value(&workspace, "version").unwrap().trim_matches('"');
    let log = read(&root().join("CHANGELOG.md"));
    // Amended 2026-11-29 with the first release: what is not released yet, then the
    // workspace's version with its date, as the release workflow looks for it (SFX-258).
    let sections: Vec<&str> = log.lines().filter(|l| l.starts_with("## [")).collect();
    assert_eq!(sections[0], "## [Unreleased]");
    let (released, date) = sections[1]
        .split_once(" - ")
        .unwrap_or_else(|| panic!("a version and its date: {}", sections[1]));
    assert_eq!(released, format!("## [{ours}]"), "the workspace's version");
    let parts: Vec<&str> = date.split('-').collect();
    assert_eq!(
        parts.iter().map(|p| p.len()).collect::<Vec<_>>(),
        [4, 2, 2],
        "{date}"
    );
    assert!(
        date.chars().all(|c| c.is_ascii_digit() || c == '-'),
        "{date}"
    );
    // Every preset file is named in it.
    for path in preset_files() {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let stem = name.trim_end_matches(".effect.ron");
        assert!(
            log.contains(&format!("`{stem}`")),
            "{stem} in the changelog"
        );
    }
}

// spec: SFX-200
#[test]
fn ci_runs_the_checks_without_the_repositorys_tooling() {
    let ci = read(&root().join(".github/workflows/ci.yml"));
    for want in [
        // Amended with REL5 (SFX-253): both branches; the triggers are held exactly in
        // `ci_runs_for_develop_and_main_the_pages_for_main_and_dependabot_targets_develop`.
        "branches: [develop, main]",
        "pull_request:",
        "cargo fmt --all --check",
        // Amended with REL6 (SFX-255): the lock file is read, the images are named by
        // their version.
        "cargo clippy --workspace --all-targets --locked -- -D warnings",
        "cargo clippy -p simple_effects --lib --locked -- -D warnings",
        "scripts/lint-tests.sh",
        "scripts/spec-coverage.py",
        "cargo doc --workspace --no-deps --locked",
        "RUSTDOCFLAGS: -D warnings",
        "os: [ubuntu-26.04, macos-26, windows-2025]",
        "cargo nextest run --workspace --locked",
        "cargo test --workspace --doc --locked",
        "cargo build --workspace --examples --locked",
        "cargo +\"$MSRV\" check --workspace --all-targets --locked",
        "cargo package --workspace --locked",
        "libasound2-dev libudev-dev",
    ] {
        assert!(ci.contains(want), "ci.yml runs `{want}`");
    }
    // Neither devenv nor just.
    for tool in ["devenv", "just "] {
        assert!(
            !ci.lines()
                .any(|l| l.trim_start().starts_with("- run:") && l.contains(tool)),
            "ci.yml needs no {tool}"
        );
    }
}

/// Every workflow file under `.github/workflows/`, by name.
fn workflows() -> Vec<(String, String)> {
    let dir = root().join(".github/workflows");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "yml"))
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                read(&p),
            )
        })
        .collect()
}

// spec: SFX-201
#[test]
fn workflows_are_read_only_by_default_and_pin_every_action_to_a_commit() {
    let all = workflows();
    let names: Vec<_> = all.iter().map(|(n, _)| n.as_str()).collect();
    // Amended with REL6: CodeQL and the release workflow joined the three; with REL8 the one
    // that tags a release.
    assert_eq!(
        names,
        [
            "bevy-main.yml",
            "ci.yml",
            "codeql.yml",
            "pages.yml",
            "release.yml",
            "tag.yml"
        ]
    );
    for (name, text) in &all {
        // The token's default, at the top before any job.
        let jobs = text
            .find("\njobs:")
            .unwrap_or_else(|| panic!("{name}: jobs"));
        assert!(
            text[..jobs].contains("\npermissions:\n  contents: read\n"),
            "{name}: read-only contents at the top"
        );
        assert!(!text.contains("pull_request_target"), "{name}");
        let mut uses = 0;
        for line in text.lines() {
            let Some(rest) = line
                .trim_start()
                .trim_start_matches("- ")
                .strip_prefix("uses: ")
            else {
                continue;
            };
            uses += 1;
            let (action, pin) = rest.split_once('@').unwrap_or_else(|| panic!("{line}"));
            let (sha, comment) = pin
                .split_once(" # v")
                .unwrap_or_else(|| panic!("{name}: {action} without its version comment: {line}"));
            assert!(
                sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit()),
                "{name}: {action} pinned to a commit, not {sha}"
            );
            assert!(!comment.is_empty(), "{name}: {line}");
        }
        assert!(uses > 0, "{name} uses actions");
        // A checkout leaves no token behind for later steps.
        assert_eq!(
            text.matches("uses: actions/checkout@").count(),
            text.matches("persist-credentials: false").count(),
            "{name}"
        );
    }
    // Amended with REL6: four jobs ask for more than the workflow's token, each for exactly
    // what it needs; the identity token goes to the Pages deployment and the publication.
    let mut asking = Vec::new();
    for (name, text) in &all {
        assert!(!text.contains("write-all"), "{name}");
        for (job, block) in jobs(text) {
            let permissions = job_permissions(&block);
            if !permissions.is_empty() {
                asking.push((format!("{name}: {job}"), permissions));
            }
        }
    }
    let expected = [
        (
            "codeql.yml: analyze",
            vec!["contents: read", "security-events: write"],
        ),
        ("pages.yml: deploy", vec!["pages: write", "id-token: write"]),
        (
            "release.yml: publish",
            vec!["contents: read", "id-token: write"],
        ),
        ("release.yml: github-release", vec!["contents: write"]),
    ];
    assert_eq!(asking.len(), expected.len(), "{asking:?}");
    for ((job, permissions), (expected_job, expected)) in asking.iter().zip(expected) {
        assert_eq!(job, expected_job);
        let given: Vec<&str> = permissions.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(given, expected, "{job}");
        // More than reading the contents carries its reason on its line.
        for (permission, reason) in permissions {
            assert!(
                permission == "contents: read" || reason.len() > 10,
                "{job}: `{permission}` without its reason"
            );
        }
    }
    // Nothing else in a workflow gives a permission.
    for (name, text) in &all {
        let written = text
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .filter(|l| l.contains(": write"))
            .count();
        let expected: usize = asking
            .iter()
            .filter(|(job, _)| job.starts_with(name.as_str()))
            .map(|(_, p)| p.iter().filter(|(p, _)| p.ends_with(": write")).count())
            .sum();
        assert_eq!(written, expected, "{name}: write permissions");
    }
}

/// A workflow's jobs: each one's id and its block (its lines, from its id to the next job).
fn jobs(workflow: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for line in after(workflow, "\njobs:\n").lines() {
        let id = line
            .strip_prefix("  ")
            .filter(|l| !l.starts_with([' ', '#']))
            .and_then(|l| l.strip_suffix(':'));
        match (id, found.last_mut()) {
            (Some(id), _) => found.push((id.to_string(), format!("{line}\n"))),
            (None, Some(job)) => {
                job.1.push_str(line);
                job.1.push('\n');
            }
            (None, None) => assert!(
                line.trim().is_empty() || line.trim_start().starts_with('#'),
                "before the first job: {line}"
            ),
        }
    }
    found
}

/// The value of a job's own key (`    key: value`), without a comment after it.
fn job_value<'a>(block: &'a str, key: &str) -> Option<&'a str> {
    let start = format!("    {key}:");
    block
        .lines()
        .find_map(|l| l.strip_prefix(start.as_str()))
        .map(|v| v.split(" #").next().unwrap_or_default().trim())
}

/// A job's `permissions`: each `scope: level` under the job's own key, with the comment on
/// its line.
fn job_permissions(block: &str) -> Vec<(String, String)> {
    block
        .lines()
        .skip_while(|l| *l != "    permissions:")
        .skip(1)
        .take_while(|l| l.starts_with("      "))
        .filter(|l| !l.trim_start().starts_with('#'))
        .map(|l| {
            let (permission, reason) = l.trim().split_once(" # ").unwrap_or((l.trim(), ""));
            (permission.trim().to_string(), reason.trim().to_string())
        })
        .collect()
}

/// The names GitHub reports for a job: its `name` (its id where it has none), once for
/// every value of its matrix where the name holds `${{ matrix.KEY }}`.
fn job_names(id: &str, block: &str) -> Vec<String> {
    let name = job_value(block, "name").unwrap_or(id);
    let Some(at) = name.find("${{ matrix.") else {
        return vec![name.to_string()];
    };
    let rest = &name[at + "${{ matrix.".len()..];
    let key = &rest[..rest.find(' ').expect("the expression's end")];
    let expression = format!("${{{{ matrix.{key} }}}}");
    let values = block
        .lines()
        .find_map(|l| l.trim().strip_prefix(format!("{key}: [").as_str()))
        .and_then(|l| l.strip_suffix(']'))
        .unwrap_or_else(|| panic!("{id}: the matrix has no list `{key}`"));
    values
        .split(',')
        .map(|value| name.replace(&expression, value.trim()))
        .collect()
}

// spec: SFX-201
#[test]
fn dependabot_cargo_deny_and_the_security_policy() {
    let bot = read(&root().join(".github/dependabot.yml"));
    for want in [
        "package-ecosystem: cargo",
        "package-ecosystem: github-actions",
        "interval: weekly",
        "patterns: [\"bevy\", \"bevy_*\"]",
    ] {
        assert!(bot.contains(want), "dependabot.yml: {want}");
    }
    // Amended with REL6: a version is proposed a week after its release.
    let entries: Vec<&str> = bot.split("\n  - package-ecosystem: ").skip(1).collect();
    assert_eq!(entries.len(), 2);
    for entry in entries {
        assert!(
            entry.contains("\n    cooldown:\n      default-days: 7\n"),
            "dependabot.yml, {}: a cooldown of 7 days",
            entry.lines().next().unwrap()
        );
    }
    let ci = read(&root().join(".github/workflows/ci.yml"));
    assert!(ci.contains("uses: EmbarkStudios/cargo-deny-action@"));
    assert!(ci.contains("command: check"));

    let deny = read(&root().join("deny.toml"));
    assert_eq!(value(&deny, "yanked"), Some("\"deny\""));
    assert_eq!(value(&deny, "unknown-registry"), Some("\"deny\""));
    assert_eq!(value(&deny, "unknown-git"), Some("\"deny\""));
    assert_eq!(value(&deny, "multiple-versions"), Some("\"warn\""));
    // Our own licence is allowed; nothing copyleft is, except per crate.
    let allow = &deny[deny.find("allow = [").unwrap()..];
    let allow = &allow[..allow.find(']').unwrap()];
    for ours in ["\"MIT\"", "\"Apache-2.0\""] {
        assert!(allow.contains(ours), "deny.toml allows {ours}");
    }
    for copyleft in ["GPL", "LGPL", "MPL", "OFL"] {
        assert!(
            !allow.contains(copyleft),
            "deny.toml allows {copyleft} everywhere"
        );
    }

    let policy = read(&root().join("SECURITY.md"));
    for want in [
        "Report a vulnerability",
        "not in a public issue",
        "Rulesets",
        "secret scanning",
        "trusted publishing",
    ] {
        assert!(policy.contains(want), "SECURITY.md: {want}");
    }
}

// spec: SFX-202
#[test]
fn ci_tests_both_ends_of_bevys_range_and_watches_bevy_main() {
    let ci = read(&root().join(".github/workflows/ci.yml"));
    let workspace = read(&root().join("Cargo.toml"));
    let bevy = value(&workspace, "bevy").unwrap();
    let lowest = bevy
        .split("version = \"")
        .nth(1)
        .and_then(|v| v.split('"').next())
        .unwrap();
    for want in [
        "versions: [lowest-bevy, newest]",
        // Every crate of Bevy's release, not only the facade (its requirements are carets).
        &format!("cargo update -p \"$p\" --precise {lowest}"),
        "/^name = \"bevy/",
        &format!(
            "test \"$(sed -n '/^name = \"bevy_render\"$/{{n;p}}' Cargo.lock)\" = 'version = \"{lowest}\"'"
        ),
        "run: cargo update\n",
    ] {
        assert!(ci.contains(want), "ci.yml: {want}");
    }
    // The range job runs the tests (it is followed by the msrv job).
    let job = &ci[ci.find("\n  bevy-range:").unwrap()..ci.find("\n  msrv:").unwrap()];
    assert!(job.contains("cargo nextest run --workspace"));

    let main = read(&root().join(".github/workflows/bevy-main.yml"));
    for want in [
        "schedule:",
        "workflow_dispatch:",
        "branch = \"main\"",
        "cargo check -p bevy_simple_effects --all-targets",
        // Without the editor (bevy_egui pins Bevy's release) and on the newest Rust.
        "rm -rf crates/simple_effects_editor",
        "RUSTUP_TOOLCHAIN: stable",
    ] {
        assert!(main.contains(want), "bevy-main.yml: {want}");
    }
    // Its replacement matches the workspace's own line (else it would check 0.20 again).
    let line = workspace
        .lines()
        .find(|l| l.starts_with("bevy = "))
        .unwrap();
    assert!(
        line.starts_with("bevy = { version = \"")
            && line.ends_with("\", default-features = false }"),
        "bevy-main.yml's sed expects `{line}`"
    );
    assert!(
        main.contains("grep -q '^bevy = { git"),
        "it fails when nothing was replaced"
    );

    // One Bevy version per release line, in a table.
    for name in ["bevy_simple_effects", "simple_effects_editor"] {
        let readme = read(&root().join("crates").join(name).join("README.md"));
        assert!(
            readme.contains("| Bevy |") && readme.contains("| 0.20 ("),
            "{name}'s README has the compatibility table"
        );
    }
}

// ---- The site's stills and cards (SFX-203); its pages, clips and data are below (SFX-252) ----

/// A preset as the adapter's loader reads its file (checked against the built-in looks);
/// in the order of the presets' names.
fn preset_defs() -> Vec<simple_effects::EffectDef> {
    use simple_effects::{io, look};
    preset_files()
        .iter()
        .map(|path| {
            let file = path.file_name().unwrap().to_string_lossy().into_owned();
            let text = read(path);
            let def = io::from_ron_with_looks(&text, look::NAMES)
                .unwrap_or_else(|e| panic!("{}", io::report(&file, &text, &e)));
            assert_eq!(format!("{}.effect.ron", def.name), file);
            def
        })
        .collect()
}

/// A text as an HTML page holds it.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// A text as an HTML attribute's value holds it.
fn attribute(text: &str) -> String {
    escaped(text).replace('"', "&quot;").replace('\'', "&#x27;")
}

/// A description's first sentence: up to the first full stop that ends the text or is
/// followed by a space and a capital letter.
fn first_sentence(text: &str) -> &str {
    for (at, _) in text.match_indices('.') {
        let mut after = text[at + 1..].chars();
        match (after.next(), after.next()) {
            (None, _) => return text,
            (Some(' '), Some(c)) if c.is_ascii_uppercase() => return &text[..=at],
            _ => {}
        }
    }
    text
}

/// The chunks of a WebP file after its `RIFF` header: each one's name and bytes.
fn webp_chunks(bytes: &[u8]) -> Vec<(String, &[u8])> {
    assert!(bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP");
    let size = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    assert_eq!(size + 8, bytes.len(), "the RIFF size is the file's");
    let (mut at, mut chunks) = (12, Vec::new());
    while at + 8 <= bytes.len() {
        let name = String::from_utf8_lossy(&bytes[at..at + 4]).into_owned();
        let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        chunks.push((name, &bytes[at + 8..at + 8 + len]));
        at += 8 + len + (len & 1);
    }
    assert_eq!(at, bytes.len(), "the chunks fill the file");
    chunks
}

/// The names of a folder's files, sorted (a stray `.DS_Store` is none).
fn folder(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with('.'))
        .collect();
    names.sort();
    names
}

/// A number of 24 bits, lowest byte first.
fn u24(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0])
}

// spec: SFX-203
#[test]
fn the_pages_show_every_preset_and_the_api_docs() {
    let pages = read(&root().join(".github/workflows/pages.yml"));
    for want in [
        "branches: [main]",
        "cargo doc --workspace --no-deps",
        "cp -r site/. _site/",
        "cp -r target/doc _site/api",
        "cp _site/api-index.html _site/api/index.html",
        "uses: actions/upload-pages-artifact@",
        "uses: actions/deploy-pages@",
        "if: ${{ !github.event.repository.private }}",
        "name: github-pages",
    ] {
        assert!(pages.contains(want), "pages.yml: {want}");
    }
    let site = root().join("site");
    assert!(site.join("api-index.html").is_file());
    let page = read(&site.join("index.html"));
    assert!(page.contains("href=\"api/\""));
    // The first sentence, by hand.
    assert_eq!(
        first_sentence("A fire: it burns. It smokes."),
        "A fire: it burns."
    );
    assert_eq!(
        first_sentence("Over in 1.5 s (6 shots/s)."),
        "Over in 1.5 s (6 shots/s)."
    );
    assert_eq!(first_sentence("No full stop"), "No full stop");
    assert_eq!(first_sentence("One. two. Three."), "One. two.");
    // The tagline, by hand: up to the first colon of the first sentence, or all of it.
    assert_eq!(
        tagline("A fire on the ground: flames. Smoke."),
        "A fire on the ground"
    );
    assert_eq!(tagline("A ship's engine flame."), "A ship's engine flame");
    assert_eq!(tagline("Sparks. A burst: big."), "Sparks");
    assert_eq!(
        attribute("a \"b\" & c's <d>"),
        "a &quot;b&quot; &amp; c&#x27;s &lt;d&gt;"
    );
    let (mut n, mut total, mut small) = (0, 0, 0);
    let mut stills = Vec::new();
    for def in preset_defs() {
        let stem = def.name.as_str();
        let image = site.join("gallery").join(format!("{stem}.webp"));
        assert!(image.is_file(), "{stem}: its still (just gallery {stem})");
        // A lossless WebP of 960 x 540: one `VP8L` chunk, whose first byte is its mark and
        // whose next 28 bits are the width and the height, each less one.
        let bytes = std::fs::read(&image).unwrap();
        let chunks = webp_chunks(&bytes);
        assert_eq!(chunks.len(), 1, "{stem}");
        let (kind, data) = &chunks[0];
        assert_eq!((kind.as_str(), data[0]), ("VP8L", 0x2f), "{stem}: lossless");
        let bits = u32::from_le_bytes(data[1..5].try_into().unwrap());
        let (w, h) = ((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1);
        assert_eq!((w, h), (960, 540), "{stem}");
        total += bytes.len();
        stills.push(format!("{stem}.webp"));
        // Its thumbnail, a lossy WebP of 480 x 270: one `VP8 ` chunk, whose key frame has
        // the start code and then the width and the height in 14 bits each.
        let thumb = site.join("thumbs").join(format!("{stem}.webp"));
        assert!(
            thumb.is_file(),
            "{stem}: its thumbnail (scripts/gallery.sh --thumbs)"
        );
        let bytes = std::fs::read(&thumb).unwrap();
        let chunks = webp_chunks(&bytes);
        assert_eq!(chunks.len(), 1, "{stem}");
        let (kind, data) = &chunks[0];
        assert_eq!(kind, "VP8 ", "{stem}: lossy");
        assert_eq!(data[0] & 1, 0, "{stem}: a key frame");
        assert_eq!(data[3..6], [0x9d, 0x01, 0x2a], "{stem}");
        let side = |at: usize| u16::from_le_bytes([data[at], data[at + 1]]) & 0x3fff;
        assert_eq!((side(6), side(8)), (480, 270), "{stem}");
        small += bytes.len();
        // Its card: the thumbnail, the name as the one link to the preset's page, and the
        // tagline of the description as the file has it now, also as the picture's alt.
        assert!(!def.description.is_empty(), "{stem}: a description");
        let what = tagline(&def.description);
        assert!(what.len() >= 5 && !what.ends_with('.') && !what.ends_with(':'));
        let card = format!(
            "      <figure class=\"card\" id=\"{stem}\">\n        \
             <img src=\"thumbs/{stem}.webp\" alt=\"{}\" width=\"480\" height=\"270\" \
             loading=\"lazy\">\n        <figcaption>\n          \
             <h3><a href=\"effects/{stem}.html\"><code>{stem}</code></a></h3>\n          \
             <p>{}</p>\n        </figcaption>\n      </figure>\n",
            attribute(what),
            escaped(what)
        );
        assert!(
            page.contains(&card),
            "{stem}'s card in site/index.html: just pages (after just gallery {stem})"
        );
        n += 1;
    }
    assert!(n >= 58, "{n} presets");
    assert_eq!(page.matches("<figure class=\"card\"").count(), n);
    // The folder holds the stills and nothing else (no picture of a preset that is gone, no
    // PNG left), and all of them stay within their budget.
    assert_eq!(folder(&site.join("gallery")), stills);
    assert!(total <= 32 << 20, "the stills are {total} bytes");
    // So does the thumbnails' folder, within its own budget.
    assert_eq!(folder(&site.join("thumbs")), stills);
    assert!(small <= 2 << 20, "the thumbnails are {small} bytes");
    // The front page loads no still but the three clips' posters (each named by the clip's
    // two players).
    let posters = [
        "poster=\"gallery/campfire.webp\"",
        "poster=\"gallery/vacuum_explosion.webp\"",
        "poster=\"gallery/wind_gust_debris.webp\"",
    ];
    for poster in posters {
        assert_eq!(page.matches(poster).count(), 2, "{poster}");
    }
    assert_eq!(page.matches("gallery/").count(), 2 * posters.len());
    assert_eq!(page.matches("src=\"thumbs/").count(), n);
    // A card has one link, which the stylesheet stretches over it.
    assert_eq!(
        page.matches("<a href=\"effects/").count(),
        n + posters.len()
    );
    let style = read(&site.join("style.css"));
    assert!(style.contains("\n.card { position: relative; }\n"));
    assert!(
        style.contains("\n.card h3 a::after { content: \"\"; position: absolute; inset: 0; }\n")
    );
}

// ---- The guide (SFX-251) ----

/// The guide's chapters, in the order `SUMMARY.md` lists them.
const CHAPTERS: [&str; 9] = [
    "introduction.md",
    "getting-started.md",
    "concepts.md",
    "presets.md",
    "effect-files.md",
    "editor.md",
    "agents.md",
    "performance.md",
    "determinism.md",
];

const REPOSITORY_URL: &str = "https://github.com/christ0pher/simple-effects";

fn guide_src() -> PathBuf {
    root().join("docs/guide/src")
}

/// Each chapter's file name and text.
fn chapters() -> Vec<(&'static str, String)> {
    CHAPTERS
        .iter()
        .map(|name| (*name, read(&guide_src().join(name))))
        .collect()
}

/// A Markdown text's fenced blocks (each one's language string and lines) and its lines
/// outside them.
fn fenced(text: &str) -> (Vec<(String, Vec<String>)>, Vec<String>) {
    let (mut blocks, mut prose) = (Vec::new(), Vec::new());
    let mut open: Option<(String, Vec<String>)> = None;
    for line in text.lines() {
        match (line.strip_prefix("```"), open.take()) {
            (Some(lang), None) => open = Some((lang.trim().to_string(), Vec::new())),
            (Some(_), Some(block)) => blocks.push(block),
            (None, Some(mut block)) => {
                block.1.push(line.to_string());
                open = Some(block);
            }
            (None, None) => prose.push(line.to_string()),
        }
    }
    assert!(open.is_none(), "a fenced block is left open");
    (blocks, prose)
}

/// `{{#include PATH}}` or `{{#include PATH:ANCHOR}}`: the path and the anchor.
fn include(line: &str) -> Option<(String, Option<String>)> {
    let inner = line
        .trim()
        .strip_prefix("{{#include ")?
        .strip_suffix("}}")?;
    Some(match inner.split_once(':') {
        Some((path, anchor)) => (path.to_string(), Some(anchor.to_string())),
        None => (inner.to_string(), None),
    })
}

/// The lines of `text` between `// ANCHOR: name` and the next `// ANCHOR_END: name`.
fn anchored(text: &str, name: &str) -> Option<String> {
    let mut lines = text.lines();
    lines.find(|l| l.trim() == format!("// ANCHOR: {name}"))?;
    let mut region = Vec::new();
    for line in lines {
        if line.trim() == format!("// ANCHOR_END: {name}") {
            return Some(region.join("\n"));
        }
        region.push(line);
    }
    None
}

/// What every chapter includes from the crates' examples: the chapter, the example's path
/// from the repository's root, the anchor and the region's text.
fn included_regions() -> Vec<(&'static str, String, Option<String>, String)> {
    let mut regions = Vec::new();
    for (chapter, text) in chapters() {
        for (lang, lines) in fenced(&text).0 {
            if lang != "rust" {
                continue;
            }
            for line in lines.iter().filter(|l| !l.trim().is_empty()) {
                let (path, anchor) = include(line)
                    .unwrap_or_else(|| panic!("{chapter}: a `rust` block holds `{line}`"));
                // An example of one of the crates, named from the chapter's folder.
                let from_root = path
                    .strip_prefix("../../../")
                    .unwrap_or_else(|| panic!("{chapter}: {path}"));
                let parts: Vec<&str> = from_root.split('/').collect();
                assert!(
                    parts.len() == 4
                        && parts[0] == "crates"
                        && CRATES.contains(&parts[1])
                        && parts[2] == "examples"
                        && parts[3].ends_with(".rs"),
                    "{chapter}: {path} is not an example of a crate"
                );
                let source = read(&root().join(from_root));
                let region = match &anchor {
                    Some(name) => anchored(&source, name)
                        .unwrap_or_else(|| panic!("{chapter}: no anchor {name} in {from_root}")),
                    None => {
                        assert!(
                            !source.contains("ANCHOR"),
                            "{chapter}: {from_root} has anchors, include it by them"
                        );
                        source
                    }
                };
                assert!(!region.trim().is_empty(), "{chapter}: {path} {anchor:?}");
                assert!(
                    !region.contains("ANCHOR"),
                    "{chapter}: an anchor inside {anchor:?} of {from_root} would show"
                );
                regions.push((chapter, from_root.to_string(), anchor, region));
            }
        }
    }
    regions
}

/// The presets' names (their files' stems).
fn preset_names() -> Vec<String> {
    preset_files()
        .iter()
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            name.trim_end_matches(".effect.ron").to_string()
        })
        .collect()
}

/// The word (`[a-z0-9_]+`) at the start of `text`.
fn word(text: &str) -> &str {
    let end = text
        .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
        .unwrap_or(text.len());
    &text[..end]
}

/// The words that follow each `before` in `text` (where one does: `--effect NAME` and a bare
/// `effects://` name nothing).
fn words_after<'a>(text: &'a str, before: &str) -> Vec<&'a str> {
    text.match_indices(before)
        .map(|(at, _)| word(&text[at + before.len()..]))
        .filter(|w| !w.is_empty())
        .collect()
}

/// A heading as GitHub's anchor: lower case, spaces as hyphens, other punctuation left out.
fn slug(heading: &str) -> String {
    heading
        .trim_start_matches('#')
        .trim()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c.to_ascii_lowercase()),
            _ => None,
        })
        .collect()
}

// spec: SFX-251
#[test]
fn the_guide_is_a_book_of_nine_chapters_all_in_its_summary() {
    let book = read(&root().join("docs/guide/book.toml"));
    assert!(value(&book, "title").is_some_and(|t| t.len() > 2));
    assert_eq!(value(&book, "src"), Some("\"src\""));
    assert!(!book.contains("[preprocessor"), "no preprocessor");
    // The summary's links, in order: the nine chapters and nothing else.
    let summary = read(&guide_src().join("SUMMARY.md"));
    let linked: Vec<&str> = summary
        .match_indices("](")
        .map(|(at, _)| {
            let rest = &summary[at + 2..];
            &rest[..rest.find(')').unwrap()]
        })
        .collect();
    assert_eq!(linked, CHAPTERS);
    for name in CHAPTERS {
        assert!(guide_src().join(name).is_file(), "{name}");
    }
    // Every Markdown file of the folder is one of them (or the summary).
    let mut files: Vec<String> = std::fs::read_dir(guide_src())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".md") && n != "SUMMARY.md")
        .collect();
    files.sort();
    let mut expected: Vec<&str> = CHAPTERS.to_vec();
    expected.sort_unstable();
    assert_eq!(files, expected);
    // One title at the top, and the last section says where to read on.
    for (name, text) in chapters() {
        let (_, prose) = fenced(&text);
        assert!(prose[0].starts_with("# "), "{name}: {}", prose[0]);
        let titles = prose.iter().filter(|l| l.starts_with("# ")).count();
        assert_eq!(titles, 1, "{name}: one title");
        let last = prose.iter().rev().find(|l| l.starts_with("## ")).unwrap();
        assert_eq!(last, "## Read on", "{name}");
        // And it leads somewhere.
        let read_on = &text[text.rfind("## Read on").unwrap()..];
        assert!(read_on.contains("]("), "{name}: Read on names no link");
    }
}

// spec: SFX-251
#[test]
fn the_guides_links_lead_to_chapters_files_and_preset_cards() {
    let presets = preset_names();
    let (mut to_repository, mut to_cards) = (0, 0);
    for (name, text) in chapters() {
        for (at, _) in text.match_indices("](") {
            let rest = &text[at + 2..];
            let target = &rest[..rest.find(')').unwrap()];
            let label = &text[text[..at].rfind('[').unwrap() + 1..at];
            let (path, fragment) = target.split_once('#').unwrap_or((target, ""));
            if let Some(file) = path.strip_prefix(REPOSITORY_URL) {
                // The repository itself, or a file or folder of its main branch.
                if file.is_empty() {
                    continue;
                }
                let file = file
                    .strip_prefix("/blob/main/")
                    .or_else(|| file.strip_prefix("/tree/main/"))
                    .unwrap_or_else(|| panic!("{name}: {target}"));
                assert!(root().join(file).exists(), "{name}: no {file}");
                // A fragment is one of that file's headings.
                if !fragment.is_empty() {
                    let target = read(&root().join(file));
                    assert!(
                        target
                            .lines()
                            .any(|l| l.starts_with('#') && slug(l) == fragment),
                        "{name}: no heading #{fragment} in {file}"
                    );
                }
                to_repository += 1;
            } else if path.starts_with("https://") {
                // Another site: not this repository under another address.
                assert!(!path.contains("christ0pher"), "{name}: {target}");
            } else if path == "../index.html" {
                // The gallery; with a fragment, a preset's card under its own name.
                if !fragment.is_empty() {
                    assert!(
                        presets.iter().any(|p| p == fragment),
                        "{name}: no preset {fragment}"
                    );
                    assert_eq!(label, format!("`{fragment}`"), "{name}: {target}");
                    to_cards += 1;
                }
            } else if path == "../api/index.html" {
                assert!(root().join("site/api-index.html").is_file());
            } else {
                assert!(CHAPTERS.contains(&path), "{name}: {target}");
            }
        }
    }
    assert!(to_repository >= 10 && to_cards >= 10);
    assert_eq!(slug("## SE7: review and numbers"), "se7-review-and-numbers");
    assert_eq!(slug("### The file format"), "the-file-format");
    // The gallery gives each card its preset's name as its id.
    let page = read(&root().join("site/index.html"));
    for preset in &presets {
        assert!(page.contains(&format!("<figure class=\"card\" id=\"{preset}\">")));
    }
}

// spec: SFX-251
#[test]
fn the_guides_rust_is_the_examples_source() {
    // Every `rust` block is made of includes from the crates' examples (checked as they are
    // gathered), and the examples are built.
    let regions = included_regions();
    assert!(regions.len() >= 8, "{}", regions.len());
    assert!(regions.iter().any(|(_, _, anchor, _)| anchor.is_some()));
    let just = read(&root().join("justfile"));
    assert!(just.contains("\nexamples:\n    cargo build --workspace --examples\n"));
    // A chapter that shows a part of an example shows its imports too: every `use` line of
    // the file is in its `imports` region.
    let mut shown: Vec<(&str, &str)> = regions.iter().map(|r| (r.0, r.1.as_str())).collect();
    shown.sort_unstable();
    shown.dedup();
    for (chapter, example) in shown {
        let imports = regions
            .iter()
            .find(|r| r.0 == chapter && r.1 == example && r.2.as_deref() == Some("imports"))
            .map(|r| r.3.as_str())
            .unwrap_or_else(|| panic!("{chapter}: {example} without its imports"));
        let source = read(&root().join(example));
        let uses: Vec<&str> = source.lines().filter(|l| l.starts_with("use ")).collect();
        assert!(!uses.is_empty(), "{example}");
        for line in uses {
            assert!(
                imports.lines().any(|l| l == line),
                "{chapter}: {example}: `{line}` is not in its imports"
            );
        }
    }
    for (name, text) in chapters() {
        for (lang, lines) in fenced(&text).0 {
            let body = lines.join("\n");
            match lang.as_str() {
                "rust" => {}
                // The only other Rust: a few lines, not compiled, not an include.
                "rust,ignore" => {
                    assert!(lines.len() <= 12, "{name}: {} lines", lines.len());
                    assert!(!body.contains("{{#"), "{name}: {body}");
                }
                // An effect file of the guide's own (the next test reads it).
                "ron" if body.contains("{{#") => {
                    let (path, anchor) = include(&body).unwrap_or_else(|| panic!("{name}: {body}"));
                    assert!(
                        path.ends_with(".effect.ron") && !path.contains('/'),
                        "{path}"
                    );
                    assert_eq!(anchor, None);
                    assert!(guide_src().join(&path).is_file(), "{name}: {path}");
                }
                other => {
                    assert!(!other.starts_with("rust"), "{name}: a `{other}` block");
                    assert!(!body.contains("{{#"), "{name}: a directive in `{other}`");
                }
            }
        }
        // No directive in the prose either.
        let (_, prose) = fenced(&text);
        assert!(!prose.iter().any(|l| l.contains("{{#")), "{name}");
    }
}

// spec: SFX-251
#[test]
fn the_guides_effect_file_reads_and_runs() {
    use simple_effects::glam::Affine3A;
    use simple_effects::{EffectInstance, Inputs, io, look};
    use std::sync::Arc;
    let mut files: Vec<PathBuf> = std::fs::read_dir(guide_src())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".effect.ron"))
        .collect();
    files.sort();
    assert!(!files.is_empty());
    let all: String = chapters().into_iter().map(|(_, text)| text).collect();
    for path in files {
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let text = read(&path);
        // Checked as the adapter's loader checks a file, against the built-in looks.
        let def = io::from_ron_with_looks(&text, look::NAMES)
            .unwrap_or_else(|e| panic!("{}", io::report(&file, &text, &e)));
        assert_eq!(format!("{}.effect.ron", def.name), file);
        assert!(!def.description.is_empty() && !def.provenance.is_empty());
        assert!(!def.controls.is_empty(), "{file}: a named control");
        // A chapter shows it.
        assert!(all.contains(&format!("{{{{#include {file}}}}}")), "{file}");
        // It plays as its description says: particles after two seconds, thrown along the
        // effect's -Z and bent upward; none at intensity 0 (its rate's curve).
        let run = |intensity: f32| {
            let mut fx = EffectInstance::new(Arc::new(def.clone()), 1);
            let inputs = Inputs {
                intensity,
                ..Inputs::default()
            };
            for _ in 0..120 {
                fx.update(1.0 / 60.0, &inputs, Affine3A::IDENTITY);
            }
            fx
        };
        let fx = run(1.0);
        let batch = &fx.batches()[0];
        let n = batch.count as usize;
        assert!(n > 20 && n == fx.live(), "{file}: {n}");
        let (mut y, mut z) = (0.0, 0.0);
        for i in 0..n {
            // A particle starts with its place.
            y += batch.particle(i)[1] / n as f32;
            z += batch.particle(i)[2] / n as f32;
        }
        assert!(z < -0.5 && y > 0.1, "{file}: mean y {y}, z {z}");
        assert!(def.description.contains("-Z") && def.description.contains("upward"));
        assert_eq!(run(0.0).live(), 0, "{file}");
    }
}

/// The adapter's built-in effects, in their order: the names of its `builtin!` lines.
fn builtins() -> Vec<String> {
    let text = read(&root().join("crates/bevy_simple_effects/src/effects/mod.rs"));
    let names: Vec<String> = text
        .match_indices("\nbuiltin!(\n")
        .map(|(at, m)| word(text[at + m.len()..].trim_start()).to_string())
        .collect();
    assert!(names.len() >= 7, "{names:?}");
    names
}

/// The guide's own effect files' names (`docs/guide/src/<name>.effect.ron`).
fn guide_effects() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(guide_src())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter_map(|n| n.strip_suffix(".effect.ron").map(String::from))
        .collect();
    names.sort();
    names
}

/// The words (`[a-z0-9_]+`) that stand right before each `after` in `text`.
fn words_before<'a>(text: &'a str, after: &str) -> Vec<&'a str> {
    text.match_indices(after)
        .map(|(at, _)| {
            let head = &text[..at];
            let start = head
                .rfind(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
                .map_or(0, |i| i + 1);
            &head[start..]
        })
        .filter(|w| !w.is_empty())
        .collect()
}

/// The examples the guide links to (`…/blob/main/crates/<crate>/examples/<name>.rs`), from the
/// repository's root.
fn linked_examples() -> Vec<String> {
    let mut examples = Vec::new();
    for (_, text) in chapters() {
        let before = format!("]({REPOSITORY_URL}/blob/main/");
        for (at, m) in text.match_indices(&before) {
            let rest = &text[at + m.len()..];
            let path = &rest[..rest.find(')').unwrap()];
            if path.starts_with("crates/") && path.contains("/examples/") && path.ends_with(".rs") {
                examples.push(path.to_string());
            }
        }
    }
    examples.sort();
    examples.dedup();
    examples
}

// spec: SFX-251
#[test]
fn the_presets_the_guide_names_are_preset_files() {
    let presets = preset_names();
    let is_preset = |name: &str| presets.iter().any(|p| p == name);
    let (builtins, own_files) = (builtins(), guide_effects());
    let mut named = 0;
    // In the guide's own text: every form that names a preset.
    for (chapter, text) in chapters() {
        for before in ["ParticleEffect::named(\"", "sfx open ", "sfx select "] {
            for name in words_after(&text, before) {
                assert!(is_preset(name), "{chapter}: `{before}{name}` is no preset");
                named += 1;
            }
        }
        // `--effect` at the editor's start knows the registered built-in effects only.
        for name in words_after(&text, "--effect ") {
            assert!(
                builtins.iter().any(|b| b == name),
                "{chapter}: `--effect {name}` is not built in"
            );
            named += 1;
        }
        // An effect file by its name: a preset's, one of the guide's own, or one the
        // chapter's own `sfx save_as` makes.
        let saved = words_after(&text, "sfx save_as ");
        for name in words_before(&text, ".effect.ron") {
            assert!(
                is_preset(name) || own_files.iter().any(|f| f == name) || saved.contains(&name),
                "{chapter}: no file {name}.effect.ron"
            );
            named += 1;
        }
    }
    // In what it includes: a preset, or an effect that example registers itself.
    for (chapter, example, _, region) in included_regions() {
        let source = read(&root().join(&example));
        let mut names = words_after(&region, "ParticleEffect::named(\"");
        names.extend(words_before(&region, ".effect.ron"));
        for name in names {
            let own = source.contains(&format!("EffectDef::new(\"{name}\")"));
            assert!(
                is_preset(name) || own,
                "{chapter}: {example} names `{name}`, no preset and not its own"
            );
            named += 1;
        }
    }
    assert!(named >= 12, "{named}");
    // An example the guide includes or links defines no effect under a preset's name: a
    // built-in effect or a loaded file of that name and the example's own would replace one
    // another in the registry.
    let mut examples: Vec<String> = included_regions().into_iter().map(|r| r.1).collect();
    examples.extend(linked_examples());
    examples.sort();
    examples.dedup();
    assert!(examples.iter().any(|e| e.ends_with("/own_effect.rs")));
    assert!(examples.iter().any(|e| e.ends_with("/code_effect.rs")));
    let mut defined = 0;
    for example in examples {
        let source = read(&root().join(&example));
        for name in words_after(&source, "EffectDef::new(\"") {
            assert!(
                !is_preset(name),
                "{example} defines `{name}`, a preset's name"
            );
            defined += 1;
        }
    }
    assert!(defined >= 2, "{defined}");
    // The built-in ones, in the presets chapter's table, are the adapter's.
    let chapter = read(&guide_src().join("presets.md"));
    let section = &chapter[chapter.find("\n## Built in\n").expect("## Built in")..];
    let section = &section[..section[1..].find("\n## ").unwrap() + 1];
    let rows: Vec<&str> = section
        .lines()
        .filter_map(|l| l.strip_prefix("| [`"))
        .map(word)
        .collect();
    assert_eq!(rows, builtins);
    for name in rows {
        assert!(is_preset(name), "{name}");
        assert!(section.contains(&format!("| [`{name}`](../index.html#{name}) |")));
    }
}

// spec: SFX-251
#[test]
fn the_ctl_commands_the_guide_shows_are_the_editors() {
    // The editor's list, read as text: the core does not depend on the editor.
    let cli = read(&root().join("crates/simple_effects_editor/src/control/cli.rs"));
    let list = &cli[cli.find("pub const COMMANDS: [&str;").unwrap()..];
    let list = &list[list.find("= [").unwrap()..list.find("];").unwrap()];
    let commands: Vec<&str> = list.split('"').skip(1).step_by(2).collect();
    assert!(
        commands.len() >= 43 && commands.contains(&"guide"),
        "{commands:?}"
    );
    let mut shown: Vec<&str> = Vec::new();
    for (chapter, text) in chapters() {
        for (at, _) in text.match_indices("sfx ") {
            // `sfx` as a word of its own (not the end of another).
            if text[..at].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
                continue;
            }
            let rest = &text[at + 4..];
            if rest.starts_with("--help") {
                continue;
            }
            let Some(command) = commands.iter().find(|c| **c == word(rest)) else {
                let shown: String = rest.chars().take(24).collect();
                panic!("{chapter}: `sfx {shown}` is no command");
            };
            if !shown.contains(command) {
                shown.push(*command);
            }
        }
    }
    assert!(shown.len() >= 8, "{shown:?}");
    assert!(shown.contains(&"guide") && shown.contains(&"quick"));
}

/// Every file under `dir` (and its folders) whose name ends with one of `ends`.
fn files_under(dir: &Path, ends: &[&str], out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_under(&path, ends, out);
        } else if ends.iter().any(|e| path.to_string_lossy().ends_with(e)) {
            out.push(path);
        }
    }
}

/// The crates' code as one text: the Rust and shader sources under each crate's `src/` and
/// `examples/` (no tests), each line cut at its `//` (so without comments; what follows a
/// `//` inside a string goes too).
fn code() -> String {
    let mut files = Vec::new();
    for name in CRATES {
        for folder in ["src", "examples"] {
            files_under(
                &root().join("crates").join(name).join(folder),
                &[".rs", ".wesl"],
                &mut files,
            );
        }
    }
    files.sort();
    let mut text = String::new();
    for file in files {
        for line in read(&file).lines() {
            text.push_str(line.split("//").next().unwrap_or_default());
            text.push('\n');
        }
    }
    text
}

/// The text of the string constant `name` of a Rust source (a help text): from its opening
/// quote to the `";` that closes it.
fn constant(source: &str, name: &str) -> String {
    let start = format!("pub const {name}: &str = \"");
    let at = source
        .find(&start)
        .unwrap_or_else(|| panic!("no constant {name}"))
        + start.len();
    let end = source[at..].find("\";\n").expect("the constant's end");
    source[at..at + end].to_string()
}

/// The flags (`--name`) in `text`, each with where it starts.
fn flags(text: &str) -> Vec<(usize, &str)> {
    text.match_indices("--")
        .filter(|(at, _)| !text[..*at].ends_with('-'))
        .filter_map(|(at, _)| {
            let rest = &text[at + 2..];
            let end = rest
                .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
                .unwrap_or(rest.len());
            let name = rest[..end].trim_end_matches('-');
            name.starts_with(|c: char| c.is_ascii_lowercase())
                .then(|| (at, &text[at..at + 2 + name.len()]))
        })
        .collect()
}

/// The programs whose flags the guide shows.
#[derive(Debug, PartialEq)]
enum Program {
    /// `simple_effects_editor …`, `just editor …`, `cargo run -p simple_effects_editor -- …`,
    /// and a flag named on its own in the prose.
    Editor,
    /// `simple_effects_editor ctl …`, written `sfx …`.
    Ctl,
    /// `cargo …` before any ` -- `.
    Cargo,
}

/// The program a flag belongs to, from what stands before it on its line: the program
/// named last there.
fn program(before: &str) -> Program {
    let last = |words: &[&str]| words.iter().filter_map(|w| before.rfind(w)).max();
    let ctl = last(&["sfx ", " ctl "]);
    let cargo = last(&["cargo "]);
    let editor = last(&["simple_effects_editor ", "just editor"]);
    if ctl.is_some() && ctl >= cargo && ctl >= editor {
        Program::Ctl
    } else if let Some(at) = cargo
        && cargo >= editor
        && !before[at..].contains(" -- ")
    {
        Program::Cargo
    } else {
        Program::Editor
    }
}

/// Cargo's own flags the guide uses (`cargo run --example`, `cargo install --locked --git
/// URL --tag TAG`; the last amended with the installation from a release's tag, SFX-199).
const CARGO_FLAGS: [&str; 4] = ["--example", "--locked", "--git", "--tag"];

// spec: SFX-251
#[test]
fn the_flags_the_guide_shows_are_in_their_programs_help() {
    assert_eq!(
        flags("a --scene pbr, `--effects-dir`|---|--"),
        [(2, "--scene"), (16, "--effects-dir")]
    );
    assert_eq!(program("Started with `"), Program::Editor);
    assert_eq!(program("just editor-ctl 127.0.0.1:7878 "), Program::Editor);
    assert_eq!(
        program("cargo run -p simple_effects_editor -- "),
        Program::Editor
    );
    assert_eq!(program("cargo run -p bevy_simple_effects "), Program::Cargo);
    assert_eq!(program("cargo install "), Program::Cargo);
    assert_eq!(program("sfx screenshot /tmp/flame.png "), Program::Ctl);
    assert_eq!(program("simple_effects_editor ctl watch "), Program::Ctl);

    let editor = root().join("crates/simple_effects_editor/src");
    let help = constant(&read(&editor.join("config.rs")), "HELP");
    let ctl_help = constant(&read(&editor.join("control/cli.rs")), "CTL_HELP");
    let in_help = |help: &str, flag: &str| flags(help).iter().any(|(_, f)| *f == flag);
    assert!(in_help(&help, "--effects-dir") && in_help(&ctl_help, "--viewport"));
    assert!(!in_help(&help, "--viewport") && !in_help(&ctl_help, "--effects-dir"));
    let mut seen = [0; 3];
    for (chapter, text) in chapters() {
        for line in text.lines() {
            for (at, flag) in flags(line) {
                let program = program(&line[..at]);
                let known = match program {
                    Program::Editor => in_help(&help, flag),
                    // `--help` is how its help is asked for.
                    Program::Ctl => in_help(&ctl_help, flag) || flag == "--help",
                    Program::Cargo => CARGO_FLAGS.contains(&flag),
                };
                assert!(
                    known,
                    "{chapter}: {flag} is no flag of {program:?} (`{line}`)"
                );
                seen[program as usize] += 1;
            }
        }
    }
    assert!(seen.iter().all(|n| *n >= 2), "{seen:?}");
}

/// Whether `span` is one identifier or one Rust path (`a`, `A::b`), and not a placeholder in
/// capitals (`NAME`, `E`).
fn is_name(span: &str) -> bool {
    let identifier = |s: &str| {
        s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    let placeholder = span
        .chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    !placeholder && span.split("::").all(identifier)
}

/// The inline code spans of a chapter's prose (a span stays on its line).
fn spans(chapter: &str, text: &str) -> Vec<String> {
    let mut spans = Vec::new();
    for line in fenced(text).1 {
        assert!(
            line.matches('`').count().is_multiple_of(2),
            "{chapter}: {line}"
        );
        spans.extend(line.split('`').skip(1).step_by(2).map(String::from));
    }
    spans
}

/// The two effects the guide walks through: the editor's first one, the built-in
/// `thruster_flame`, and the guide's own `embers`.
fn walked_effects() -> Vec<simple_effects::EffectDef> {
    use simple_effects::{io, look};
    let preset = root().join("crates/bevy_simple_effects/assets/effects/thruster_flame.effect.ron");
    [preset, guide_src().join("embers.effect.ron")]
        .iter()
        .map(|path| {
            io::from_ron_with_looks(&read(path), look::NAMES)
                .unwrap_or_else(|e| panic!("{}: {e:?}", path.display()))
        })
        .collect()
}

// spec: SFX-251
#[test]
fn the_names_the_guide_puts_in_code_spans_are_in_the_code() {
    assert!(is_name("EffectInputs::intensity") && is_name("lod_scale") && is_name("FL_GPU_TESTS"));
    assert!(!is_name("NAME") && !is_name("control.size") && !is_name("save as") && !is_name("E"));
    // A tripwire for typos and for names that are gone, no proof of what a name means: an
    // identifier is a word of the crates' code outside its comments or of the justfile (or a
    // preset, an emitter or control of the effects the guide walks through, or the guide's
    // own shell function `sfx`); a path stands in the code as that path.
    let (code, just) = (code(), read(&root().join("justfile")));
    let words: std::collections::HashSet<&str> = code
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .chain(just.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')))
        .collect();
    assert!(words.contains("EffectInputs") && words.contains("FL_GPU_TESTS"));
    // Neither the tests nor the comments are in it.
    assert!(!words.contains("the_names_the_guide_puts_in_code_spans_are_in_the_code"));
    assert!(code.contains("pub struct EffectInputs") && !code.contains("//"));
    let mut own: Vec<String> = preset_names();
    own.push("sfx".to_string());
    for def in walked_effects() {
        own.extend(def.emitters.iter().map(|e| e.name.clone()));
        own.extend(def.controls.iter().map(|c| c.name.clone()));
    }
    let (mut names, mut paths) = (0, 0);
    for (chapter, text) in chapters() {
        for span in spans(chapter, &text).iter().filter(|s| is_name(s)) {
            if span.contains("::") {
                assert!(
                    code.contains(span.as_str()),
                    "{chapter}: no `{span}` in the code"
                );
                paths += 1;
            } else {
                assert!(
                    words.contains(span.as_str()) || own.contains(span),
                    "{chapter}: `{span}` is not in the code"
                );
                names += 1;
            }
        }
    }
    assert!(names >= 60 && paths >= 4, "{names} names, {paths} paths");
}

// spec: SFX-251
#[test]
fn the_parameter_paths_the_guide_shows_are_the_walked_effects() {
    use simple_effects::param;
    let effects = walked_effects();
    let known: Vec<String> = effects
        .iter()
        .flat_map(|def| param::params(def).into_iter().map(|p| p.path))
        .collect();
    assert!(
        known.iter().any(|p| p == "control.length"),
        "a control is a parameter"
    );
    assert!(known.iter().any(|p| p == "effect.quick.brightness"));
    // The first parts a parameter path can start with: the effect's own, and its emitters.
    let mut heads = vec!["control".to_string(), "quick".into(), "effect".into()];
    for def in &effects {
        heads.extend(def.emitters.iter().map(|e| e.name.clone()));
    }
    let is_path = |s: &str| {
        let mut parts = s.split('.');
        let head = parts.next().unwrap_or_default();
        let rest: Vec<&str> = parts.collect();
        let file = ["ron", "rs", "md", "toml", "png"].contains(rest.last().unwrap_or(&""));
        heads.iter().any(|h| h == head)
            && !rest.is_empty()
            && !file
            && s.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._[]".contains(c))
    };
    assert!(is_path("control.size") && is_path("embers.quick.size") && is_path("quick.hue"));
    assert!(!is_path("embers.effect.ron") && !is_path("control") && !is_path("book.toml"));
    let mut shown = 0;
    for (chapter, text) in chapters() {
        // In the prose's code spans, and as what `sfx set` and `sfx get` are given.
        let mut paths: Vec<String> = spans(chapter, &text)
            .into_iter()
            .filter(|s| is_path(s))
            .collect();
        for line in text.lines() {
            for command in ["sfx set ", "sfx get "] {
                let Some(at) = line.find(command) else {
                    continue;
                };
                let arguments = line[at + command.len()..].split('#').next().unwrap();
                for argument in arguments.split_whitespace() {
                    let path = argument.split('=').next().unwrap().trim_matches('`');
                    assert!(is_path(path), "{chapter}: `{command}{path}`");
                    paths.push(path.to_string());
                }
            }
        }
        for path in paths {
            // `quick.X` is `effect.quick.X`.
            let full = match path.strip_prefix("quick.") {
                Some(rest) => format!("effect.quick.{rest}"),
                None => path.clone(),
            };
            assert!(
                known.contains(&full),
                "{chapter}: `{path}` is no parameter of thruster_flame or embers"
            );
            shown += 1;
        }
    }
    assert!(shown >= 6, "{shown}");
}

/// A recipe's body in the justfile: the indented lines after `name:`.
fn recipe(just: &str, name: &str) -> String {
    let start = format!("\n{name}:\n");
    let at = just
        .find(&start)
        .unwrap_or_else(|| panic!("no recipe {name}"))
        + start.len();
    just[at..]
        .lines()
        .take_while(|l| l.starts_with("    "))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Asserts that `text` holds every one of `parts`, each after the one before.
fn in_order(what: &str, text: &str, parts: &[&str]) {
    let mut from = 0;
    for part in parts {
        let at = text[from..]
            .find(part)
            .unwrap_or_else(|| panic!("{what}: `{part}` is missing or out of its place"));
        from += at + part.len();
    }
}

// spec: SFX-251
#[test]
fn the_guide_is_built_with_the_pinned_mdbook_and_published() {
    // devenv provides mdBook; the justfile names its version.
    let devenv = read(&root().join("devenv.nix"));
    assert!(devenv.lines().any(|l| l.trim() == "mdbook"));
    let just = read(&root().join("justfile"));
    let version = value(&just, "mdbook_version :")
        .expect("mdbook_version in the justfile")
        .trim_matches('"');
    assert!(version.split('.').count() == 3 && self::version(version) >= vec![0, 5, 0]);
    // `just guide`: the version compared before anything is built; mdBook's exit status
    // kept and its output searched, either of which fails the recipe.
    in_order(
        "just guide",
        &recipe(&just, "guide"),
        &[
            "set -euo pipefail",
            "if [ \"$(mdbook --version)\" != \"mdbook v{{mdbook_version}}\" ]; then",
            "exit 1",
            "fi",
            "status=0",
            "out=$(mdbook build docs/guide 2>&1) || status=$?",
            "if [ \"$status\" -ne 0 ] || echo \"$out\" | grep -Eq 'WARN|ERROR'; then",
            "exit 1",
            "fi",
        ],
    );
    assert_eq!(
        recipe(&just, "guide-serve").trim(),
        "mdbook serve docs/guide"
    );
    // `just check` builds it.
    assert!(
        recipe(&just, "check")
            .lines()
            .any(|l| l.trim() == "just guide")
    );
    // The book is written into target/guide wherever it is built from.
    let book = read(&root().join("docs/guide/book.toml"));
    assert_eq!(value(&book, "build-dir"), Some("\"../../target/guide\""));

    // Both workflows install that version with the same pinned action and build the book
    // in a step that mdBook's failure or a WARN or ERROR line fails.
    let pages = read(&root().join(".github/workflows/pages.yml"));
    let ci = read(&root().join(".github/workflows/ci.yml"));
    let lint = &ci[ci.find("\n  lint:\n").unwrap()..ci.find("\n  test:\n").unwrap()];
    let action = lint
        .lines()
        .find(|l| l.trim().starts_with("- uses: taiki-e/install-action@"))
        .expect("the lint job installs mdBook");
    assert!(ci.matches(action).count() >= 2, "one pin for every install");
    let tool = format!("          tool: mdbook@{version}\n");
    for (name, text) in [("ci.yml's lint job", lint), ("pages.yml", pages.as_str())] {
        in_order(
            name,
            text,
            &[
                action,
                "        with:\n",
                &tool,
                "      - name: The guide\n        run: |\n",
                "          set -eo pipefail\n",
                "          mdbook build docs/guide 2>&1 | tee guide.log\n",
                "          if grep -Eq 'WARN|ERROR' guide.log; then exit 1; fi\n",
            ],
        );
    }
    // Pages publishes it under guide/, beside the gallery and api/.
    in_order(
        "pages.yml",
        &pages,
        &[
            "mdbook build docs/guide",
            "cp -r site/. _site/",
            "cp -r target/guide _site/guide",
            "uses: actions/upload-pages-artifact@",
        ],
    );

    // The gallery's page links to it (written by its generator), and so does the README.
    let generator = read(&root().join("scripts/gallery-page.py"));
    assert!(generator.contains("<a href=\"guide/\">Guide</a>"));
    let page = read(&root().join("site/index.html"));
    assert!(page.contains("<a href=\"guide/\">Guide</a>"));
    let readme = read(&root().join("README.md"));
    assert!(readme.contains("https://christ0pher.github.io/simple-effects/guide/"));
    assert!(readme.contains("docs/guide"));
}

// ---- The site (SFX-252) ----

/// The presets the front page shows in motion, in its order.
const FEATURED: [&str; 3] = ["campfire", "vacuum_explosion", "wind_gust_debris"];

/// Where the Pages workflow publishes the site.
const PUBLISHED: &str = "https://christ0pher.github.io/simple-effects";

/// A preset's tagline, the opening of its description: its first sentence up to its first
/// colon, or the whole sentence where it has none, without the mark at its end.
fn tagline(text: &str) -> &str {
    let first = first_sentence(text);
    first.split(": ").next().unwrap().trim_end_matches('.')
}

/// A table of the gallery script: the `case` lines of its function `name`, each one's
/// pattern (a preset's name, or `*` for the others) and the words it echoes. The function
/// picks by its argument, or by its argument without `_shader` (a shader version is seen as
/// its family's particles version: `shot`, SFX-281); comments may stand before the `case`.
fn script_table(script: &str, name: &str) -> Vec<(String, Vec<String>)> {
    let body = between(script, &format!("\n{name}() {{\n"), "    esac\n}\n");
    let cases = ["    case \"$1\" in\n", "    case \"${1%_shader}\" in\n"];
    let from = cases
        .iter()
        .find_map(|case| body.find(case).map(|at| at + case.len()))
        .unwrap_or_else(|| panic!("{name}: no case on its argument"));
    let before = &body[..from];
    assert!(
        before
            .lines()
            .all(|l| l.trim_start().starts_with('#') || l.trim_start().starts_with("case ")),
        "{name}: {before}"
    );
    body[from..]
        .lines()
        .map(|line| {
            let (pattern, echo) = line
                .split_once(')')
                .unwrap_or_else(|| panic!("{name}: {line}"));
            let words = between(echo, "echo \"", "\" ;;");
            (
                pattern.trim().to_string(),
                words.split_whitespace().map(String::from).collect(),
            )
        })
        .collect()
}

/// A JSON value: the site's data file, read without a JSON crate.
#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Map(Vec<(String, Json)>),
}

impl Json {
    fn parse(text: &str) -> Json {
        let (bytes, mut at) = (text.as_bytes(), 0);
        let value = Json::value(bytes, &mut at);
        Json::space(bytes, &mut at);
        assert_eq!(at, bytes.len(), "text after the JSON value");
        value
    }

    fn space(bytes: &[u8], at: &mut usize) {
        while bytes.get(*at).is_some_and(u8::is_ascii_whitespace) {
            *at += 1;
        }
    }

    fn word(bytes: &[u8], at: &mut usize, word: &str, value: Json) -> Json {
        assert!(bytes[*at..].starts_with(word.as_bytes()), "JSON at {at}");
        *at += word.len();
        value
    }

    fn string(bytes: &[u8], at: &mut usize) -> String {
        assert_eq!(bytes[*at], b'"', "a string at {at}");
        *at += 1;
        let mut out = Vec::new();
        loop {
            let byte = bytes[*at];
            *at += 1;
            match byte {
                b'"' => break,
                b'\\' => {
                    let escape = bytes[*at];
                    *at += 1;
                    let c = match escape {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => {
                            let hex = std::str::from_utf8(&bytes[*at..*at + 4]).unwrap();
                            *at += 4;
                            char::from_u32(u32::from_str_radix(hex, 16).unwrap())
                                .expect("no surrogate pairs in the data file")
                        }
                        other => other as char,
                    };
                    out.extend(c.to_string().bytes());
                }
                byte => out.push(byte),
            }
        }
        String::from_utf8(out).unwrap()
    }

    fn value(bytes: &[u8], at: &mut usize) -> Json {
        Json::space(bytes, at);
        match bytes[*at] {
            b'n' => Json::word(bytes, at, "null", Json::Null),
            b't' => Json::word(bytes, at, "true", Json::Bool(true)),
            b'f' => Json::word(bytes, at, "false", Json::Bool(false)),
            b'"' => Json::Text(Json::string(bytes, at)),
            open @ (b'[' | b'{') => {
                *at += 1;
                let (mut list, mut map) = (Vec::new(), Vec::new());
                loop {
                    Json::space(bytes, at);
                    if bytes[*at] == b']' || bytes[*at] == b'}' {
                        break;
                    }
                    if open == b'{' {
                        let key = Json::string(bytes, at);
                        Json::space(bytes, at);
                        assert_eq!(bytes[*at], b':', "a colon at {at}");
                        *at += 1;
                        map.push((key, Json::value(bytes, at)));
                    } else {
                        list.push(Json::value(bytes, at));
                    }
                    Json::space(bytes, at);
                    if bytes[*at] == b',' {
                        *at += 1;
                    }
                }
                let close = bytes[*at];
                *at += 1;
                assert_eq!(close, if open == b'[' { b']' } else { b'}' }, "at {at}");
                if open == b'[' {
                    Json::List(list)
                } else {
                    Json::Map(map)
                }
            }
            _ => {
                let from = *at;
                while bytes
                    .get(*at)
                    .is_some_and(|b| b"+-.eE0123456789".contains(b))
                {
                    *at += 1;
                }
                let number = std::str::from_utf8(&bytes[from..*at]).unwrap();
                Json::Number(
                    number
                        .parse()
                        .unwrap_or_else(|_| panic!("a JSON value at {from}")),
                )
            }
        }
    }

    fn has(&self, key: &str) -> bool {
        matches!(self, Json::Map(map) if map.iter().any(|(k, _)| k == key))
    }

    fn get(&self, key: &str) -> &Json {
        match self {
            Json::Map(map) => map.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
        .unwrap_or_else(|| panic!("no `{key}` in {self:?}"))
    }

    fn list(&self) -> &[Json] {
        match self {
            Json::List(list) => list,
            other => panic!("no list: {other:?}"),
        }
    }

    fn text(&self) -> &str {
        match self {
            Json::Text(text) => text,
            other => panic!("no text: {other:?}"),
        }
    }

    fn number(&self) -> f64 {
        match self {
            Json::Number(number) => *number,
            other => panic!("no number: {other:?}"),
        }
    }
}

/// A preset's page.
fn preset_page(name: &str) -> String {
    let path = root().join("site/effects").join(format!("{name}.html"));
    assert!(path.is_file(), "{name}: its page (just pages)");
    read(&path)
}

/// The text between `before` and the next `after` in `text`.
fn between<'a>(text: &'a str, before: &str, after: &str) -> &'a str {
    let from = text.find(before).unwrap_or_else(|| panic!("no `{before}`")) + before.len();
    let to = text[from..]
        .find(after)
        .unwrap_or_else(|| panic!("no `{after}` after `{before}`"));
    &text[from..from + to]
}

/// A control's row in a preset's page, as the effect file has the control.
fn control_row(control: &simple_effects::quick::Control) -> String {
    use simple_effects::quick::ControlKind;
    let (kind, range, default) = match control.kind {
        ControlKind::Slider {
            min, max, default, ..
        } => {
            let unit = match control.unit.as_str() {
                "" => String::new(),
                unit => format!(" {}", escaped(unit)),
            };
            (
                "slider",
                format!("{min} to {max}{unit}"),
                format!("{default}"),
            )
        }
        ControlKind::Color { default, .. } => (
            "color",
            "linear RGB".to_string(),
            format!("{}, {}, {}", default.x, default.y, default.z),
        ),
    };
    format!(
        "<tr><td><code>{}</code></td><td>{kind}</td><td>{range}</td><td>{default}</td><td>{}</td></tr>",
        control.name,
        escaped(&control.description)
    )
}

// spec: SFX-252
#[test]
fn every_preset_has_a_page_with_its_description_controls_and_cost() {
    let defs = preset_defs();
    let names: Vec<&str> = defs.iter().map(|d| d.name.as_str()).collect();
    // A page for every preset and no other.
    let pages: Vec<String> = names.iter().map(|n| format!("{n}.html")).collect();
    assert_eq!(folder(&root().join("site/effects")), pages);
    let (mut with_controls, mut one_shots, mut colours) = (0, 0, 0);
    for (i, def) in defs.iter().enumerate() {
        let name = names[i];
        let page = preset_page(name);
        assert!(
            page.contains(&format!("<title>{name} · simple-effects</title>")),
            "{name}"
        );
        // Whether it loops, and the whole description.
        let plays = match (def.duration, def.prewarm) {
            (Some(d), _) => {
                one_shots += 1;
                format!(
                    "One shot: it emits for {d} s and is finished once its last particle is gone."
                )
            }
            (None, p) if p > 0.0 => {
                format!("Loops, and starts full: as if it had already played {p} s.")
            }
            (None, _) => "Loops.".to_string(),
        };
        assert!(
            page.contains(&format!(
                "    <h1><code>{name}</code></h1>\n    <p>{plays}</p>\n"
            )),
            "{name}: {plays}"
        );
        assert!(
            page.contains(&format!(
                "  <p class=\"description\">{}</p>\n",
                escaped(&def.description)
            )),
            "{name}'s description in its page: just gallery {name}"
        );
        // Its picture: the clip for a featured preset (the markup test looks at it), else
        // the still.
        let still = format!(
            "<img src=\"../gallery/{name}.webp\" alt=\"{}\" width=\"960\" height=\"540\">",
            attribute(tagline(&def.description))
        );
        assert_eq!(page.contains(&still), !FEATURED.contains(&name), "{name}");
        // The controls' table: exactly the file's controls, in its order.
        let rows: Vec<String> = def.controls.iter().map(control_row).collect();
        let shown: Vec<&str> = page
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("<tr><td>"))
            .collect();
        assert_eq!(shown, rows, "{name}'s controls: just gallery {name}");
        assert_eq!(
            page.contains(&format!(
                "  <div class=\"scroll\" tabindex=\"0\" role=\"region\" \
                 aria-label=\"The controls of {name}\">\n    <table class=\"controls\">\n"
            )),
            !def.controls.is_empty(),
            "{name}"
        );
        assert_eq!(page.contains("<table"), !def.controls.is_empty(), "{name}");
        assert_eq!(
            page.contains("<p>This preset has no named controls.</p>"),
            def.controls.is_empty(),
            "{name}"
        );
        with_controls += usize::from(!def.controls.is_empty());
        colours += rows.iter().filter(|r| r.contains("linear RGB")).count();
        // Its cost: the live particles of the capacity, which is the emitters' together;
        // draws and lights; and what they were measured under.
        let capacity: u32 = def.emitters.iter().map(|e| e.capacity).sum();
        let cost = between(&page, "<dl class=\"cost\">", "</dl>");
        let live: u32 = between(cost, "<dt>Live particles</dt><dd>", " <span>")
            .parse()
            .unwrap();
        assert!(live <= capacity, "{name}: {live} of {capacity}");
        assert!(
            cost.contains(&format!(" <span>of {capacity} at most</span></dd>")),
            "{name}: a capacity of {capacity}"
        );
        let _draws: u32 = between(cost, "<dt>Draws</dt><dd>", "</dd>")
            .parse()
            .unwrap();
        let lights: u32 = between(cost, "<dt>Lights</dt><dd>", "</dd>")
            .parse()
            .unwrap();
        assert!(lights <= def.light_budget, "{name}: {lights} lights");
        let conditions = between(&page, "<p class=\"conditions\">", "</p>").replace('\n', " ");
        let conditions = conditions.split_whitespace().collect::<Vec<_>>().join(" ");
        let at: f32 = between(
            &conditions,
            "Measured in the editor ",
            " s after the effect's start",
        )
        .parse()
        .unwrap();
        assert!((0.0..=60.0).contains(&at), "{name}: {at}");
        for want in [
            "at intensity 1 and level of detail 1,",
            "with every control at its default:",
            "one effect,",
            "in a view of 960 × 540.",
        ] {
            assert!(conditions.contains(want), "{name}: {want}");
        }
        assert!(
            conditions.contains("one effect, standing still,")
                ^ conditions.contains("one effect, moving back and forth along a line,"),
            "{name}"
        );
        // Back to its card, and to its neighbours by name.
        assert_eq!(
            page.matches(&format!("<a href=\"../index.html#{name}\">All presets</a>"))
                .count(),
            2,
            "{name}"
        );
        let before = i.checked_sub(1).map(|j| names[j]);
        let after = names.get(i + 1).copied();
        for (rel, to) in [("prev", before), ("next", after)] {
            let links = page.matches(&format!("<a rel=\"{rel}\" ")).count();
            match to {
                Some(to) => {
                    assert_eq!(links, 2, "{name}: {rel}");
                    assert_eq!(
                        page.matches(&format!("<a rel=\"{rel}\" href=\"{to}.html\">"))
                            .count(),
                        2,
                        "{name}: {rel} is {to}"
                    );
                }
                None => assert_eq!(links, 0, "{name}: no {rel}"),
            }
        }
    }
    // Both kinds of page and of control are among them.
    assert!(with_controls >= 40 && one_shots >= 10 && colours >= 10);
}

/// The snippet a preset's page shows, from the effect file.
fn snippet(def: &simple_effects::EffectDef) -> String {
    use simple_effects::quick::ControlKind;
    let name = &def.name;
    let mut uses = vec!["EffectInputs", "ParticleEffect"];
    if !def.controls.is_empty() {
        uses.push("EffectControls");
    }
    if def.duration.is_some() {
        uses.push("DespawnWhenFinished");
    }
    uses.sort();
    let mut lines = vec![
        "use bevy::prelude::*;".to_string(),
        format!("use bevy_simple_effects::{{{}}};", uses.join(", ")),
        String::new(),
        format!("fn spawn_{name}(mut commands: Commands) {{"),
        "    commands.spawn((".to_string(),
        format!("        ParticleEffect::named(\"{name}\"),"),
        "        // 0 to 1; what it means is the effect's choice (its description says)."
            .to_string(),
        "        EffectInputs::intensity(1.0),".to_string(),
    ];
    if !def.controls.is_empty() {
        lines.push("        // Its controls at their defaults: keep the ones you change.".into());
        lines.push("        EffectControls::new()".into());
        for (i, control) in def.controls.iter().enumerate() {
            let call = match control.kind {
                ControlKind::Slider { default, .. } => {
                    format!(".slider(\"{}\", {default:?})", control.name)
                }
                ControlKind::Color { default, .. } => format!(
                    ".color(\"{}\", Vec3::new({:?}, {:?}, {:?}))",
                    control.name, default.x, default.y, default.z
                ),
            };
            let end = if i + 1 == def.controls.len() { "," } else { "" };
            lines.push(format!("            {call}{end}"));
        }
    }
    if def.duration.is_some() {
        lines.push("        // It finishes by itself; this then removes the entity.".into());
        lines.push("        DespawnWhenFinished,".into());
    }
    lines.push("        Transform::default(),".into());
    lines.push("    ));".into());
    lines.push("}".into());
    lines.join("\n")
}

// spec: SFX-252
#[test]
fn a_presets_snippet_spawns_it_with_the_adapters_api() {
    let lib = read(&root().join("crates/bevy_simple_effects/src/lib.rs"));
    // What the snippets call is in the adapter's examples (built by `just examples` and CI)
    // in the same form, and what they import is public at the adapter's root.
    let mut examples = Vec::new();
    files_under(
        &root().join("crates/bevy_simple_effects/examples"),
        &[".rs"],
        &mut examples,
    );
    let examples: String = examples.iter().map(|p| read(p)).collect();
    let load = "use bevy_simple_effects::{EffectFilesPlugin, effects};\n\n\
                // Once, before DefaultPlugins: the shipped presets, each registered under its name.\n\
                app.add_plugins(EffectFilesPlugin::new(effects::DIR));";
    for form in [
        "ParticleEffect::named(\"",
        "EffectInputs::intensity(",
        "EffectControls::new()",
        ".slider(\"",
        ".color(\"",
        "        DespawnWhenFinished,\n",
        ".add_plugins(EffectFilesPlugin::new(effects::DIR))",
        "commands.spawn((",
    ] {
        assert!(examples.contains(form), "an example with `{form}`");
    }
    let reexports: Vec<&str> = lib
        .match_indices("\npub use ")
        .map(|(at, _)| &lib[at..at + lib[at..].find(';').unwrap()])
        .collect();
    let public = |item: &str| {
        lib.contains(&format!("\npub struct {item} "))
            || lib.contains(&format!("\npub struct {item};"))
            || lib.contains(&format!("\npub mod {item};"))
            || reexports.iter().any(|u| {
                u.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .any(|w| w == item)
            })
    };
    assert!(public("ParticleEffect") && public("DespawnWhenFinished") && public("effects"));
    assert!(!public("NoSuchItem") && !public("spawns::DespawnWhenFinished"));
    let (mut despawning, mut bare) = (0, 0);
    for def in preset_defs() {
        let name = &def.name;
        let page = preset_page(name);
        // Two blocks, each one a region that the keyboard reaches and that says what it is.
        let blocks: Vec<&str> = [
            format!("Rust that spawns {name}"),
            "Rust that loads the shipped presets".to_string(),
        ]
        .iter()
        .map(|label| {
            let open =
                format!("\n<pre tabindex=\"0\" role=\"region\" aria-label=\"{label}\"><code>");
            between(&page, &open, "</code></pre>")
        })
        .collect();
        assert_eq!(page.matches("<pre").count(), 2, "{name}");
        let want = snippet(&def);
        assert_eq!(
            blocks[0],
            escaped(&want),
            "{name}'s snippet: just gallery {name}"
        );
        assert_eq!(blocks[1], escaped(load), "{name}");
        assert_eq!(want.contains("DespawnWhenFinished"), def.duration.is_some());
        assert_eq!(want.contains("EffectControls"), !def.controls.is_empty());
        despawning += usize::from(def.duration.is_some());
        bare += usize::from(def.controls.is_empty());
        // Its imports.
        for block in [want.as_str(), load] {
            let items = between(block, "use bevy_simple_effects::{", "};");
            for item in items.split(", ") {
                assert!(public(item), "{name}: bevy_simple_effects::{item}");
                assert!(block.matches(item).count() >= 2, "{name}: {item} is used");
            }
        }
    }
    assert!(
        despawning >= 10 && bare >= 1,
        "{despawning} one-shots, {bare} without controls"
    );
}

// spec: SFX-252
#[test]
fn the_front_page_has_the_install_lines_the_three_clips_and_every_card() {
    let page = read(&root().join("site/index.html"));
    // The install lines are the guide's.
    let started = read(&guide_src().join("getting-started.md"));
    let (blocks, _) = fenced(&started);
    let install = blocks
        .iter()
        .find(|(lang, _)| lang == "toml")
        .expect("getting-started.md has a toml block")
        .1
        .join("\n");
    assert!(install.starts_with("[dependencies]\n") && install.contains("bevy_simple_effects"));
    let install = format!(
        "<pre tabindex=\"0\" role=\"region\" aria-label=\"The dependency lines\"><code>{}</code></pre>",
        escaped(&install)
    );
    let mut parts = vec![
        "<h1>simple-effects</h1>".to_string(),
        // What gives the same particles, as the guide's chapter on determinism says it.
        "The same definition, seed, inputs and time steps\n    give the same particles, bit for bit."
            .to_string(),
        install,
        "<a href=\"guide/\">Guide</a>".to_string(),
        "<a href=\"api/\">API docs</a>".to_string(),
        format!("<a href=\"{REPOSITORY_URL}\">Repository</a>"),
        "<section class=\"hero\" aria-label=\"Three presets in motion\">".to_string(),
    ];
    // The three in motion, in their order, each with its name and its description's opening.
    let defs = preset_defs();
    for name in FEATURED {
        let def = defs.iter().find(|d| d.name == name).expect(name);
        parts.push(format!("poster=\"gallery/{name}.webp\""));
        parts.push(format!(
            "<source src=\"clips/{name}.mp4\" type=\"video/mp4\""
        ));
        parts.push(format!(
            "<h3><a href=\"effects/{name}.html\"><code>{name}</code></a></h3>\n          \
             <p>{}</p>",
            escaped(tagline(&def.description))
        ));
    }
    parts.push("<h2>The presets</h2>".to_string());
    parts.push("<section class=\"grid\" aria-label=\"Every preset\">".to_string());
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    in_order("site/index.html", &page, &parts);
    assert_eq!(
        page.matches("<figure class=\"clip\">").count(),
        FEATURED.len()
    );
    // Every preset's name is an id, once (the guide links to them), and nothing else is.
    for def in &defs {
        assert_eq!(page.matches(&format!(" id=\"{}\"", def.name)).count(), 1);
    }
    assert_eq!(page.matches(" id=\"").count(), defs.len());
    assert!(page.contains(&format!("<p class=\"lead\">{} effects ship", defs.len())));
}

/// The start tags of an HTML page: each one's name and attributes (a bare attribute has an
/// empty value). Comments, the doctype and end tags are none.
fn start_tags(page: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut tags = Vec::new();
    let mut rest = page;
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        if !rest.starts_with(|c: char| c.is_ascii_alphabetic()) {
            continue;
        }
        let end = rest.find(|c: char| c.is_whitespace() || c == '>').unwrap();
        let name = rest[..end].to_string();
        rest = &rest[end..];
        let mut attributes = Vec::new();
        loop {
            rest = rest.trim_start();
            if let Some(after) = rest.strip_prefix('>') {
                rest = after;
                break;
            }
            let end = rest
                .find(|c: char| c.is_whitespace() || c == '=' || c == '>')
                .unwrap();
            let attribute = rest[..end].to_string();
            assert!(
                !attribute.is_empty(),
                "<{name}: {}",
                &rest[..rest.len().min(40)]
            );
            rest = &rest[end..];
            let mut value = String::new();
            if let Some(after) = rest.strip_prefix("=\"") {
                let close = after.find('"').unwrap();
                value = after[..close].to_string();
                rest = &after[close + 1..];
            } else {
                assert!(
                    !rest.starts_with('='),
                    "<{name} {attribute}: an unquoted value"
                );
            }
            attributes.push((attribute, value));
        }
        tags.push((name, attributes));
    }
    tags
}

/// `target` as it is seen from the folder `base` of the site (`""`, `"effects/"`): the path
/// from the site's root, without `.` and `..`; a folder ends with `/`, the root is `""`.
fn from_root(base: &str, target: &str) -> String {
    let mut parts: Vec<&str> = base.split('/').filter(|p| !p.is_empty()).collect();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => assert!(parts.pop().is_some(), "{base}{target} leaves the site"),
            part => parts.push(part),
        }
    }
    let mut path = parts.join("/");
    if !path.is_empty() && (target.is_empty() || target.ends_with('/') || target.ends_with("..")) {
        path.push('/');
    }
    path
}

// spec: SFX-252
#[test]
fn the_sites_pages_are_static_and_every_reference_resolves() {
    assert_eq!(from_root("effects/", "../gallery/a.webp"), "gallery/a.webp");
    assert_eq!(from_root("effects/", "b.html"), "effects/b.html");
    assert_eq!(from_root("", "guide/"), "guide/");
    assert_eq!(from_root("api/", "../"), "");
    assert_eq!(from_root("api/", "x/index.html"), "api/x/index.html");
    let tags = start_tags("<!doctype html>\n<a href=\"x.html#y\" hidden>t</a><br>&lt;b&gt;");
    assert_eq!(
        tags,
        vec![
            (
                "a".to_string(),
                vec![
                    ("href".to_string(), "x.html#y".to_string()),
                    ("hidden".to_string(), String::new())
                ]
            ),
            ("br".to_string(), vec![])
        ]
    );

    let site = root().join("site");
    let workflow = read(&root().join(".github/workflows/pages.yml"));
    let adapter = root().join("crates/bevy_simple_effects/src");
    let lib = read(&adapter.join("lib.rs"));
    let mut pages = Vec::new();
    files_under(&site, &[".html"], &mut pages);
    pages.sort();
    assert_eq!(
        pages.len(),
        preset_names().len() + 2,
        "the front page, the presets', the API's"
    );
    let (mut to_guide, mut to_api, mut to_files, mut to_cards, mut clips) = (0, 0, 0, 0, 0);
    let (mut regions, mut pictures) = (0, 0);
    // A picture's preset, from its file's name, and that preset's tagline as an attribute.
    let defs = preset_defs();
    let said = |picture: &str| -> String {
        let stem = picture
            .rsplit('/')
            .next()
            .unwrap()
            .trim_end_matches(".webp");
        let def = defs
            .iter()
            .find(|d| d.name == stem)
            .unwrap_or_else(|| panic!("{picture}: no preset {stem}"));
        attribute(tagline(&def.description))
    };
    for path in &pages {
        let name = path
            .strip_prefix(&site)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let page = read(path);
        // The API's index is published as api/index.html and read from there.
        let base = match name.as_str() {
            "api-index.html" => "api/".to_string(),
            name => name[..name.rfind('/').map_or(0, |at| at + 1)].to_string(),
        };
        assert!(
            page.starts_with("<!doctype html>\n<html lang=\"en\">\n"),
            "{name}"
        );
        assert!(
            page.contains(
                "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">"
            ),
            "{name}"
        );
        let tags = start_tags(&page);
        let mut waiting: Option<&str> = None;
        for (tag, attributes) in &tags {
            let get = |key: &str| {
                attributes
                    .iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, v)| v.as_str())
            };
            // Static: no script, no styles or handlers on an element.
            assert_ne!(tag, "script", "{name}");
            assert!(
                !["iframe", "object", "embed"].contains(&tag.as_str()),
                "{name}"
            );
            for (key, _) in attributes {
                assert!(
                    key != "style" && !key.starts_with("on"),
                    "{name}: <{tag} {key}>"
                );
            }
            // Pictures say what they show and keep their place while they load.
            if tag == "img" {
                // Its alt is its preset's tagline. A still is 960 x 540; a thumbnail
                // 480 x 270, and loaded when it is reached.
                let src = get("src").unwrap_or_else(|| panic!("{name}: an img without src"));
                assert_eq!(get("alt"), Some(said(src).as_str()), "{name}: {src}");
                pictures += 1;
                let size = if src.contains("thumbs/") {
                    assert_eq!(get("loading"), Some("lazy"), "{name}: {src}");
                    (Some("480"), Some("270"))
                } else {
                    assert!(src.contains("gallery/"), "{name}: {src}");
                    (Some("960"), Some("540"))
                };
                assert_eq!((get("width"), get("height")), size, "{name}: {src}");
            }
            // A clip: one that plays by itself, and one that waits.
            if tag == "video" {
                assert_eq!((get("width"), get("height")), (Some("960"), Some("540")));
                let poster = get("poster").unwrap_or_else(|| panic!("{name}: a poster"));
                let label = get("aria-label").unwrap_or_else(|| panic!("{name}: a label"));
                assert!(
                    label.starts_with(&said(poster)) && label.len() > said(poster).len(),
                    "{name}: {label}"
                );
                assert!(
                    poster.contains("gallery/") && poster.ends_with(".webp"),
                    "{name}"
                );
                for key in ["loop", "muted", "playsinline"] {
                    assert!(get(key).is_some(), "{name}: <video {key}>");
                }
                assert!(waiting.is_none(), "{name}: a video without a source");
                match get("class") {
                    Some("motion") => {
                        // It plays by itself, so it can be paused.
                        assert!(get("autoplay").is_some() && get("controls").is_some());
                        assert_eq!(get("preload"), None, "{name}");
                        waiting = Some("motion");
                    }
                    Some("rest") => {
                        assert!(get("autoplay").is_none() && get("controls").is_some());
                        assert_eq!(get("preload"), Some("none"), "{name}");
                        waiting = Some("rest");
                    }
                    other => panic!("{name}: <video class={other:?}>"),
                }
            }
            if tag == "source" {
                assert_eq!(get("type"), Some("video/mp4"), "{name}");
                let media = get("media");
                match waiting.take() {
                    Some("motion") => {
                        assert_eq!(media, Some("(prefers-reduced-motion: no-preference)"));
                        clips += 1;
                    }
                    Some("rest") => assert_eq!(media, None, "{name}"),
                    _ => panic!("{name}: a source outside a video"),
                }
            }
            // What can scroll sideways is reached by the keyboard and says what it is.
            if tag == "pre" || (tag == "div" && get("class") == Some("scroll")) {
                assert_eq!(get("tabindex"), Some("0"), "{name}: <{tag}>");
                assert_eq!(get("role"), Some("region"), "{name}: <{tag}>");
                assert!(
                    get("aria-label").is_some_and(|l| l.len() > 10),
                    "{name}: <{tag}>"
                );
                regions += 1;
            } else {
                assert_eq!(get("tabindex"), None, "{name}: <{tag}>");
            }
            if tag == "section" {
                assert!(get("aria-label").is_some_and(|l| l.len() > 10), "{name}");
            }
            // Every reference.
            for (key, value) in attributes {
                if !["href", "src", "poster"].contains(&key.as_str()) {
                    assert!(!value.contains("://"), "{name}: <{tag} {key}=\"{value}\">");
                    continue;
                }
                if value.contains("://") {
                    // Another site: only a link, and only to the repository.
                    assert!(tag == "a" && key == "href", "{name}: {value} is fetched");
                    assert!(
                        value == REPOSITORY_URL || value.starts_with(&format!("{REPOSITORY_URL}/")),
                        "{name}: {value}"
                    );
                    continue;
                }
                assert!(
                    !value.starts_with('/') && !value.contains(':'),
                    "{name}: {value}"
                );
                let (target, fragment) = value.split_once('#').unwrap_or((value, ""));
                let to = from_root(&base, target);
                if let Some(chapter) = to.strip_prefix("guide/") {
                    // The book (SFX-251), which the workflow copies there.
                    assert!(workflow.contains("cp -r target/guide _site/guide"));
                    assert!(fragment.is_empty(), "{name}: {value}");
                    if !chapter.is_empty() {
                        let source = chapter.strip_suffix(".html").map(|c| format!("{c}.md"));
                        assert!(
                            source.is_some_and(|s| CHAPTERS.contains(&s.as_str())),
                            "{name}: {value} is no chapter"
                        );
                    }
                    to_guide += 1;
                } else if let Some(doc) = to.strip_prefix("api/") {
                    // The API docs, which the workflow builds and copies there.
                    assert!(workflow.contains("cp -r target/doc _site/api"));
                    assert!(fragment.is_empty(), "{name}: {value}");
                    let parts: Vec<&str> = doc.split('/').collect();
                    match parts.as_slice() {
                        [""] => assert!(
                            workflow.contains("cp _site/api-index.html _site/api/index.html")
                        ),
                        [one, "index.html"] => assert!(CRATES.contains(one), "{name}: {value}"),
                        ["bevy_simple_effects", rest @ ..] => {
                            let (source, file) = match rest {
                                [file] => (lib.clone(), *file),
                                [module, file] => {
                                    assert!(lib.contains(&format!("\npub mod {module};\n")));
                                    (read(&adapter.join(format!("{module}.rs"))), *file)
                                }
                                _ => panic!("{name}: {value}"),
                            };
                            let item = file
                                .strip_prefix("struct.")
                                .and_then(|f| f.strip_suffix(".html"))
                                .unwrap_or_else(|| panic!("{name}: {value}"));
                            assert!(
                                source.contains(&format!("\npub struct {item} "))
                                    || source.contains(&format!("\npub struct {item};")),
                                "{name}: {value}: no pub struct {item}"
                            );
                        }
                        _ => panic!("{name}: {value}"),
                    }
                    to_api += 1;
                } else {
                    // A file of the site; the root and a folder are their index.html.
                    let file = match to.as_str() {
                        "" => "index.html".to_string(),
                        to if to.ends_with('/') => format!("{to}index.html"),
                        to => to.to_string(),
                    };
                    assert_ne!(file, "api-index.html", "{name}: it is published as api/");
                    assert!(
                        site.join(&file).is_file(),
                        "{name}: {value}: no site/{file}"
                    );
                    if !fragment.is_empty() {
                        let target = read(&site.join(&file));
                        assert_eq!(
                            target.matches(&format!(" id=\"{fragment}\"")).count(),
                            1,
                            "{name}: {value}"
                        );
                        to_cards += 1;
                    }
                    to_files += 1;
                }
            }
        }
        assert!(waiting.is_none(), "{name}: a video without a source");
        if name != "api-index.html" {
            // The site's own pages share one stylesheet and carry no style of their own.
            assert!(!tags.iter().any(|(tag, _)| tag == "style"), "{name}");
            let sheet = format!("{}style.css", "../".repeat(base.matches('/').count()));
            assert!(
                page.contains(&format!("<link rel=\"stylesheet\" href=\"{sheet}\">")),
                "{name}"
            );
        }
    }
    // Three clips on the front page and one on each of their pages; links of every kind.
    assert_eq!(clips, 2 * FEATURED.len());
    let n = preset_names().len();
    // A still on every page without a clip, a thumbnail on every card; and as regions the
    // install lines, two blocks a page and the table of every preset that has controls.
    assert_eq!(pictures, 2 * n - FEATURED.len());
    let tables = defs.iter().filter(|d| !d.controls.is_empty()).count();
    assert_eq!(regions, 1 + 2 * n + tables);
    assert!(to_guide >= 2 * n && to_api >= 5 * n && to_files >= 6 * n && to_cards >= 2 * n);

    // The stylesheet: nothing fetched, both colour schemes, and less motion when asked for.
    let style = read(&site.join("style.css"));
    assert!(!style.contains("url(") && !style.contains("@import") && !style.contains("://"));
    assert!(style.contains("\n:root {\n  color-scheme: light dark;\n"));
    assert!(style.contains("@media (prefers-color-scheme: dark) {"));
    let reduced = between(&style, "@media (prefers-reduced-motion: reduce) {", "\n}\n");
    assert!(reduced.contains("video.motion { display: none; }"));
    assert!(reduced.contains("video.rest { display: block; }"));
    let before = &style[..style
        .find("@media (prefers-reduced-motion: reduce) {")
        .unwrap()];
    assert!(before.contains("video.rest { display: none; }"));
}

/// The boxes of an MP4 file (or of a box's contents): each one's name and contents.
fn mp4_boxes(bytes: &[u8]) -> Vec<(String, &[u8])> {
    let (mut at, mut boxes) = (0, Vec::new());
    while at + 8 <= bytes.len() {
        let size = u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let name = String::from_utf8_lossy(&bytes[at + 4..at + 8]).into_owned();
        assert!(
            size >= 8 && at + size <= bytes.len(),
            "the box {name} of {size} bytes"
        );
        boxes.push((name, &bytes[at + 8..at + size]));
        at += size;
    }
    assert_eq!(at, bytes.len(), "the boxes fill their place");
    boxes
}

/// The contents of the one box `name` among `boxes`.
fn mp4_box<'a>(boxes: &[(String, &'a [u8])], name: &str) -> &'a [u8] {
    let found: Vec<&'a [u8]> = boxes
        .iter()
        .filter(|(n, _)| n == name)
        .map(|(_, b)| *b)
        .collect();
    assert_eq!(found.len(), 1, "one {name} box");
    found[0]
}

/// A big-endian number of 32 bits at `at`.
fn be32(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap())
}

// spec: SFX-252
#[test]
fn the_featured_presets_have_their_clips() {
    let dir = root().join("site/clips");
    let mut want: Vec<String> = FEATURED
        .iter()
        .flat_map(|n| [format!("{n}.mp4"), format!("{n}.webp")])
        .collect();
    want.sort();
    assert_eq!(folder(&dir), want);
    // The script's table: the featured presets and no other, each a kind, a start and a
    // number of frames; 30 frames a second, 15 frames of fade or hold.
    let script = read(&root().join("scripts/gallery.sh"));
    assert!(script.contains("\nclip_fps=30\nclip_fade=15\n"));
    let rows = script_table(&script, "clip");
    assert_eq!(
        rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(),
        FEATURED,
        "the clip table"
    );
    // Frame by frame, from a seek, a screenshot every second step.
    in_order(
        "scripts/gallery.sh's frames",
        between(&script, "\nframes() {\n", "\n}\n"),
        &[
            "sfx seek \"$start\"",
            "sfx screenshot \"$dir/$(printf %04d \"$i\").png\" --viewport",
            "sfx step $((60 / clip_fps))",
            // A one-shot's empty scene, 3 s after its last frame and with no particle left;
            // and the last frame before the fade at most half a step from it.
            "BEGIN { print t + c / f + 3 }",
            "settled | jq -e '.particles.live == 0' >/dev/null ||\n",
            "exit 1; }\n",
            "sfx screenshot \"$dir/empty.png\" --viewport",
            "last=$dir/$(printf %04d $((count - clip_fade - 1))).png",
            "-i \"$last\" -i \"$dir/empty.png\"",
            "blend=all_mode=difference,format=gray,signalstats",
            "BEGIN { exit !(d != \"\" && d <= 0.5) }' ||\n",
            "exit 1; }\n",
        ],
    );
    // The fade into the empty scene and its hold: 15 frames each.
    in_order(
        "scripts/gallery.sh's encode",
        between(&script, "\nencode() {\n", "\n}\n"),
        &[
            "-loop 1 -framerate \"$clip_fps\" -i \"$dir/empty.png\"",
            "[1:v]trim=end_frame=$((2 * clip_fade)),setpts=PTS-STARTPTS[empty];",
            "[0:v][empty]xfade=transition=fade:duration=$fade_s:offset=$offset_s",
        ],
    );
    // The stills' moments (the `shot` table's first number).
    let shots = script_table(&script, "shot");
    let shot_at = |name: &str| -> f32 {
        let (_, words) = shots
            .iter()
            .find(|(pattern, _)| pattern == name)
            .unwrap_or_else(|| panic!("{name} in the shot table"));
        words[0].parse().unwrap()
    };
    assert!(script.contains("--offscreen --size 960x540"));
    for (name, words) in &rows {
        let name = name.as_str();
        let [kind, start, count] = words.as_slice() else {
            panic!("{name}: {words:?}");
        };
        let kind = &kind.as_str();
        let (start, count): (f32, u32) = (start.parse().unwrap(), count.parse().unwrap());
        // A loop needs the 15 frames before its start, which is its still's moment; a
        // one-shot starts at its start, shows at most 3 s of the effect (the last half
        // second fading) and holds the empty scene for 15 frames more.
        let frames = match *kind {
            "loop" => {
                assert!(start >= 0.5, "{name}");
                assert_eq!(start, shot_at(name), "{name}: the still's moment");
                count
            }
            "once" => {
                assert_eq!(start, 0.0, "{name}");
                assert!((45..=90).contains(&count), "{name}: {count} frames");
                count + 15
            }
            kind => panic!("{name}: {kind}"),
        };
        assert!((90..=240).contains(&frames), "{name}: {frames} frames");

        // The MP4: the index before the data, one track, H.264 High in 960 x 540, 30 frames
        // a second, every frame there, no sound.
        let bytes = std::fs::read(dir.join(format!("{name}.mp4"))).unwrap();
        assert!(
            bytes.len() <= 2 << 20,
            "{name}.mp4 is {} bytes",
            bytes.len()
        );
        let top = mp4_boxes(&bytes);
        let order: Vec<&str> = top.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(order[0], "ftyp", "{name}");
        let place = |b: &str| order.iter().position(|n| *n == b).expect(b);
        assert!(place("moov") < place("mdat"), "{name}: {order:?}");
        let moov = mp4_boxes(mp4_box(&top, "moov"));
        let trak = mp4_boxes(mp4_box(&moov, "trak"));
        let mdia = mp4_boxes(mp4_box(&trak, "mdia"));
        assert_eq!(&mp4_box(&mdia, "hdlr")[8..12], b"vide", "{name}");
        let timescale = be32(mp4_box(&mdia, "mdhd"), 12);
        let minf = mp4_boxes(mp4_box(&mdia, "minf"));
        let stbl = mp4_boxes(mp4_box(&minf, "stbl"));
        // stts: one run of frames, all of one length.
        let stts = mp4_box(&stbl, "stts");
        assert_eq!(be32(stts, 4), 1, "{name}: one frame length");
        assert_eq!(be32(stts, 8), frames, "{name}: its frames");
        assert_eq!(timescale, 30 * be32(stts, 12), "{name}: 30 frames a second");
        // stsd: one `avc1` entry; its width and height, then its `avcC` with the profile.
        let stsd = mp4_box(&stbl, "stsd");
        assert_eq!(be32(stsd, 4), 1, "{name}");
        let entry = mp4_boxes(&stsd[8..]);
        let avc1 = mp4_box(&entry, "avc1");
        let size = |at: usize| u16::from_be_bytes(avc1[at..at + 2].try_into().unwrap());
        assert_eq!((size(24), size(26)), (960, 540), "{name}");
        let avcc = mp4_box(&mp4_boxes(&avc1[78..]), "avcC");
        assert_eq!(
            (avcc[0], avcc[1]),
            (1, 100),
            "{name}: H.264 High, so 8 bit 4:2:0"
        );

        // The animated WebP: 640 x 360, for ever, as long as the MP4.
        let bytes = std::fs::read(dir.join(format!("{name}.webp"))).unwrap();
        assert!(
            bytes.len() <= 2 << 20,
            "{name}.webp is {} bytes",
            bytes.len()
        );
        let chunks = webp_chunks(&bytes);
        let (first, header) = &chunks[0];
        assert_eq!(first, "VP8X", "{name}");
        assert_eq!(header[0] & 0x02, 0x02, "{name}: animated");
        assert_eq!((u24(&header[4..]) + 1, u24(&header[7..]) + 1), (640, 360));
        let anim = chunks
            .iter()
            .find(|(n, _)| n == "ANIM")
            .unwrap_or_else(|| panic!("{name}: ANIM"))
            .1;
        assert_eq!(
            u16::from_le_bytes([anim[4], anim[5]]),
            0,
            "{name}: loops for ever"
        );
        // Each frame's milliseconds (the encoder joins frames that are the same).
        let shown: Vec<u32> = chunks
            .iter()
            .filter(|(n, _)| n == "ANMF")
            .map(|(_, frame)| u24(&frame[12..]))
            .collect();
        assert!(shown.len() as u32 <= frames && shown.len() >= 90, "{name}");
        let (ms, want) = (shown.iter().sum::<u32>(), frames * 1000 / 30);
        assert!(ms.abs_diff(want) <= 100, "{name}: {ms} ms of {want}");
    }

    // The README shows the three, each with an alt text and linked to its page on the
    // published site.
    let readme = read(&root().join("README.md"));
    for name in FEATURED {
        let open = format!(
            "<a href=\"{PUBLISHED}/effects/{name}.html\"><img src=\"site/clips/{name}.webp\" alt=\""
        );
        let alt = between(&readme, &open, "\"");
        assert!(
            alt.len() > 20 && alt.contains(name),
            "{name}: an alt text, not `{alt}`"
        );
    }
    assert_eq!(
        readme.matches("<img src=\"site/clips/").count(),
        FEATURED.len()
    );
    assert_eq!(readme.matches("<img ").count(), FEATURED.len());
}

// spec: SFX-252
#[test]
fn the_data_file_holds_what_the_effect_files_and_the_script_say() {
    use simple_effects::quick::ControlKind;
    // The reader, by hand.
    let value = Json::parse("{\"a\": [1, -2.5e1, \"x\\\"y\\u00e9\\n\", null, true], \"b\": {}}\n");
    assert_eq!(
        value,
        Json::Map(vec![
            (
                "a".to_string(),
                Json::List(vec![
                    Json::Number(1.0),
                    Json::Number(-25.0),
                    Json::Text("x\"y\u{e9}\n".to_string()),
                    Json::Null,
                    Json::Bool(true)
                ])
            ),
            ("b".to_string(), Json::Map(vec![]))
        ])
    );
    assert!(value.has("a") && !value.has("c") && value.get("a").list().len() == 5);

    let data = Json::parse(&read(&root().join("site/presets.json")));
    let entries = data.get("presets").list();
    let defs = preset_defs();
    // An entry for every preset and no other, in the order of their names.
    assert_eq!(
        entries
            .iter()
            .map(|e| e.get("name").text())
            .collect::<Vec<_>>(),
        defs.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(),
        "site/presets.json: just gallery"
    );
    // The script's tables and numbers.
    let script = read(&root().join("scripts/gallery.sh"));
    let shots = script_table(&script, "shot");
    assert_eq!(
        shots.last().unwrap().0,
        "*",
        "the shot table's default line"
    );
    let clips = script_table(&script, "clip");
    let setting = |name: &str| -> f64 {
        between(&script, &format!("\n{name}="), "\n")
            .parse()
            .unwrap()
    };
    let (mut slid, mut coloured, mut moving) = (0, 0, 0);
    for (entry, def) in entries.iter().zip(&defs) {
        let name = def.name.as_str();
        // What the effect file says.
        assert_eq!(entry.get("description").text(), def.description, "{name}");
        match (entry.get("duration"), def.duration) {
            (Json::Null, None) => {}
            (Json::Number(d), Some(want)) => assert_eq!(*d as f32, want, "{name}"),
            (have, want) => panic!("{name}: duration {have:?}, the file's {want:?}"),
        }
        assert_eq!(entry.get("prewarm").number() as f32, def.prewarm, "{name}");
        let controls = entry.get("controls").list();
        assert_eq!(controls.len(), def.controls.len(), "{name}'s controls");
        for (have, want) in controls.iter().zip(&def.controls) {
            let control = &want.name;
            assert_eq!(have.get("name").text(), want.name, "{name}");
            assert_eq!(have.get("title").text(), want.title, "{name}.{control}");
            assert_eq!(have.get("unit").text(), want.unit, "{name}.{control}");
            assert_eq!(
                have.get("description").text(),
                want.description,
                "{name}.{control}"
            );
            let numbers = |key: &str| -> Vec<f32> {
                have.get(key)
                    .list()
                    .iter()
                    .map(|n| n.number() as f32)
                    .collect()
            };
            match want.kind {
                ControlKind::Slider {
                    min, max, default, ..
                } => {
                    assert_eq!(have.get("kind").text(), "slider", "{name}.{control}");
                    assert_eq!(numbers("range"), [min, max], "{name}.{control}");
                    assert_eq!(
                        have.get("default").number() as f32,
                        default,
                        "{name}.{control}"
                    );
                    slid += 1;
                }
                ControlKind::Color { default, .. } => {
                    assert_eq!(have.get("kind").text(), "color", "{name}.{control}");
                    assert!(!have.has("range"), "{name}.{control}");
                    assert_eq!(
                        numbers("default"),
                        [default.x, default.y, default.z],
                        "{name}.{control}"
                    );
                    coloured += 1;
                }
            }
        }
        // The cost: bounded by the file, measured as the script's table says.
        let cost = entry.get("cost");
        let whole = |key: &str| -> u32 {
            let n = cost.get(key).number();
            assert!(n >= 0.0 && n.fract() == 0.0, "{name}: {key} {n}");
            n as u32
        };
        let capacity: u32 = def.emitters.iter().map(|e| e.capacity).sum();
        assert_eq!(whole("capacity"), capacity, "{name}");
        assert!(whole("particles") <= capacity, "{name}");
        assert!(whole("lights") <= def.light_budget, "{name}");
        // A shader version is seen as its family's particles version (SFX-281, SFX-331); a
        // shader-first effect with no family (SFX-334) as itself.
        let seen = match def.style {
            simple_effects::Style::Shader if def.family.is_empty() => name,
            simple_effects::Style::Shader => {
                assert!(script.contains("case \"${1%_shader}\" in"), "{name}");
                assert_eq!(name, format!("{}_shader", def.family), "{name}");
                def.family.as_str()
            }
            simple_effects::Style::Particles => name,
        };
        let (_, shot) = shots
            .iter()
            .find(|(pattern, _)| pattern == seen || pattern == "*")
            .unwrap();
        let [at, _, _, motion, _] = shot.as_slice() else {
            panic!("{name}: {shot:?}");
        };
        assert_eq!(
            cost.get("at").number(),
            at.parse::<f64>().unwrap(),
            "{name}"
        );
        assert_eq!(cost.get("motion").text(), motion, "{name}");
        assert!(["still", "line"].contains(&motion.as_str()), "{name}");
        moving += usize::from(motion == "line");
        for (key, want) in [("intensity", 1.0), ("lod", 1.0), ("copies", 1.0)] {
            assert_eq!(cost.get(key).number(), want, "{name}: {key}");
        }
        assert_eq!(
            cost.get("viewport").list(),
            [Json::Number(960.0), Json::Number(540.0)],
            "{name}"
        );
        // Its page shows these numbers.
        let page = preset_page(name);
        let shown = between(&page, "<dl class=\"cost\">", "</dl>");
        for (label, key, after) in [
            ("Live particles", "particles", " <span>"),
            ("Draws", "draws", "</dd>"),
            ("Lights", "lights", "</dd>"),
        ] {
            let number: u32 = between(shown, &format!("<dt>{label}</dt><dd>"), after)
                .parse()
                .unwrap();
            assert_eq!(number, whole(key), "{name}: {label}");
        }
        let said = between(&page, "<p class=\"conditions\">", "</p>");
        let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
        let moment: f64 = between(&said, "Measured in the editor ", " s after")
            .parse()
            .unwrap();
        assert_eq!(moment, cost.get("at").number(), "{name}");
        assert_eq!(
            said.contains("one effect, moving back and forth along a line,"),
            motion == "line",
            "{name}"
        );
        // A clip's entry: the featured presets', as the script's table has each.
        match clips.iter().find(|(pattern, _)| pattern == name) {
            None => assert!(!entry.has("clip"), "{name} has no clip"),
            Some((_, words)) => {
                let [kind, start, frames] = words.as_slice() else {
                    panic!("{name}: {words:?}");
                };
                let clip = entry.get("clip");
                assert_eq!(clip.get("kind").text(), kind, "{name}");
                for (key, want) in [
                    ("start", start.parse::<f64>().unwrap()),
                    ("frames", frames.parse::<f64>().unwrap()),
                    ("fps", setting("clip_fps")),
                    ("fade", setting("clip_fade")),
                ] {
                    assert_eq!(clip.get(key).number(), want, "{name}'s clip: {key}");
                }
            }
        }
    }
    assert!(slid >= 100 && coloured >= 10 && moving >= 3);
    assert_eq!(
        clips.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(),
        FEATURED
    );
    assert_eq!((setting("clip_fps"), setting("clip_fade")), (30.0, 15.0));
    // The generator refuses a cost that was not measured with one copy: its page says
    // "one effect".
    let generator = read(&root().join("scripts/gallery-page.py"));
    assert!(
        generator
            .contains("        if p[\"cost\"][\"copies\"] != 1:\n            raise SystemExit(")
    );
}

// spec: SFX-252
#[test]
fn the_sites_pages_are_generated_from_its_data_and_checked() {
    // The script asks the editor and reads no effect file; the generator reads none either.
    let script = read(&root().join("scripts/gallery.sh"));
    for ask in [
        "ask effects >\"$work/data/effects.json\"",
        "settled >\"$work/data/$name.status.json\"",
        "ask quick >\"$work/data/$name.quick.json\"",
        "ask get effect.duration effect.prewarm >\"$work/data/$name.get.json\"",
    ] {
        assert!(script.contains(ask), "gallery.sh: {ask}");
    }
    in_order(
        "scripts/gallery.sh",
        &script,
        &[
            // What is asked for is looked at before anything is built.
            "        -*) echo \"gallery: an unknown flag $arg",
            "exit 2 ;;\n",
            "            [ -f \"$presets/$arg.effect.ron\" ] ||\n",
            "exit 2; }\n",
            "\ncargo build -p simple_effects_editor\n",
            // The data before the picture's changes; pictures and data made in the work
            // directory and moved into site/ together, then the pages.
            "    sfx seek \"$at\"\n    settled >",
            "    lift \"$name\"\n",
            "    still \"$work/$name.png\" \"$name\"\n    thumb \"$stage/gallery/$name.webp\" \"$name\"\n",
            "python3 scripts/gallery-page.py data \"$work/data\" \"$stage/presets.json\"\npublish\npython3 scripts/gallery-page.py\n",
        ],
    );
    assert!(script.ends_with("publish\npython3 scripts/gallery-page.py\n"));
    // Nothing is written into site/ but by `publish` and the generator.
    let publish = between(&script, "\npublish() {\n", "\n}\n");
    assert!(publish.contains("mv \"$f\" \"site/$dir/\""));
    assert!(publish.contains("mv \"$stage/presets.json\" site/presets.json"));
    for line in script.lines().filter(|l| !l.trim_start().starts_with('#')) {
        let outside = !publish.contains(line.trim());
        for write in [">site/", "> site/", "\"$out/$", "\"$thumbs/$", "\"$clips/$"] {
            assert!(!(outside && line.contains(write)), "gallery.sh: {line}");
        }
    }
    // Its wait for the editor ends: 200 tries, then it fails.
    let settled = between(&script, "\nsettled() {\n", "\n}\n");
    in_order(
        "scripts/gallery.sh's settled",
        settled,
        &[
            "tries=0",
            "return 1 ;;\n",
            "while :; do",
            "tries=$((tries + 1))",
            "[ \"$tries\" -lt 200 ] ||\n",
            "return 1; }\n",
            "done",
        ],
    );
    // Neither it nor the generator opens an effect file: both only list the files' names.
    let generator = read(&root().join("scripts/gallery-page.py"));
    let naming = |text: &str, word: &str| -> Vec<String> {
        text.lines()
            .filter(|l| l.contains(word))
            .map(|l| l.trim().to_string())
            .collect()
    };
    assert_eq!(
        naming(&script, "effect.ron"),
        [
            "[ -f \"$presets/$arg.effect.ron\" ] ||",
            "for f in \"$presets\"/*.effect.ron; do",
            "names+=(\"${n%.effect.ron}\")",
        ]
    );
    assert!(script.contains("\npresets=crates/bevy_simple_effects/assets/effects\n"));
    assert_eq!(
        naming(&generator, "EFFECTS"),
        [
            "EFFECTS = ROOT / \"crates/bevy_simple_effects/assets/effects\"",
            "return sorted(f.name.removesuffix(\".effect.ron\") for f in EFFECTS.glob(\"*.effect.ron\"))",
        ]
    );
    assert!(
        generator
            .contains("FEATURED = [\"campfire\", \"vacuum_explosion\", \"wind_gust_debris\"]\n")
    );

    // devenv provides what the script calls besides the editor.
    let devenv = read(&root().join("devenv.nix"));
    for tool in ["ffmpeg", "jq"] {
        assert!(
            devenv.lines().any(|l| l.trim() == tool),
            "devenv.nix: {tool}"
        );
        assert!(
            script.contains(&format!("{tool} ")),
            "gallery.sh uses {tool}"
        );
    }
    for encoder in ["libwebp", "libwebp_anim", "libx264"] {
        assert!(
            script.contains(&format!("-c:v {encoder} ")),
            "gallery.sh: {encoder}"
        );
    }

    // The recipes, and the check in `just check` and in CI's lint job.
    let just = read(&root().join("justfile"));
    assert_eq!(
        recipe(&just, "gallery *NAMES").trim(),
        "scripts/gallery.sh {{NAMES}}"
    );
    assert_eq!(recipe(&just, "pages").trim(), "scripts/gallery-page.py");
    assert_eq!(
        recipe(&just, "pages-check").trim(),
        "scripts/gallery-page.py --check"
    );
    assert!(
        recipe(&just, "check")
            .lines()
            .any(|l| l.trim() == "just pages-check")
    );
    let ci = read(&root().join(".github/workflows/ci.yml"));
    let lint = &ci[ci.find("\n  lint:\n").unwrap()..ci.find("\n  test:\n").unwrap()];
    assert!(lint.contains("      - run: python3 scripts/gallery-page.py --check\n"));
}

// ---- Two branches and the community files (SFX-253) ----

/// The maintainer's profile on GitHub: the one way the project names to reach them.
const PROFILE: &str = "https://github.com/christ0pher";

/// The texts a contributor reads in the tree.
const COMMUNITY_TEXTS: [&str; 4] = [
    "CONTRIBUTING.md",
    "CODE_OF_CONDUCT.md",
    "README.md",
    "AGENTS.md",
];

/// The templates and forms GitHub shows outside the tree, in an issue or a pull request.
const TEMPLATES: [&str; 4] = [
    ".github/PULL_REQUEST_TEMPLATE.md",
    ".github/ISSUE_TEMPLATE/bug_report.yml",
    ".github/ISSUE_TEMPLATE/feature_request.yml",
    ".github/ISSUE_TEMPLATE/config.yml",
];

/// A workflow's triggers: each key under its top-level `on:`, with the lines under that key
/// (trimmed; comments and blank lines left out).
fn triggers(workflow: &str) -> Vec<(String, Vec<String>)> {
    let mut found: Vec<(String, Vec<String>)> = Vec::new();
    let under = workflow
        .lines()
        .skip_while(|l| *l != "on:")
        .skip(1)
        .take_while(|l| l.is_empty() || l.starts_with(' '));
    for line in under {
        let text = line.trim();
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        if line.len() - line.trim_start().len() == 2 {
            let key = text
                .strip_suffix(':')
                .unwrap_or_else(|| panic!("a trigger with a value on its line: {line}"));
            found.push((key.to_string(), Vec::new()));
        } else {
            let last = found.last_mut().expect("a line under a trigger");
            last.1.push(text.to_string());
        }
    }
    found
}

/// The scripts of a workflow's `run:` steps: what follows `run:` on its line, or for a block
/// (`run: |`) the lines after it that are indented deeper than the key.
fn run_scripts(workflow: &str) -> Vec<String> {
    let lines: Vec<&str> = workflow.lines().collect();
    let mut scripts = Vec::new();
    for (n, line) in lines.iter().enumerate() {
        let key = line.trim_start().trim_start_matches("- ");
        let Some(value) = key.strip_prefix("run:") else {
            continue;
        };
        let column = line.len() - key.len();
        let value = value.trim();
        if value.starts_with('|') || value.starts_with('>') {
            let block: Vec<&str> = lines[n + 1..]
                .iter()
                .take_while(|l| l.trim().is_empty() || l.len() - l.trim_start().len() > column)
                .copied()
                .collect();
            scripts.push(block.join("\n"));
        } else {
            scripts.push(value.to_string());
        }
    }
    scripts
}

/// The names of the justfile's recipes.
fn recipes(just: &str) -> Vec<&str> {
    just.lines()
        .filter(|l| {
            l.starts_with(|c: char| c.is_ascii_lowercase()) && l.ends_with(':') && !l.contains(":=")
        })
        .map(|l| l.split([' ', ':']).next().unwrap())
        .collect()
}

/// The recipes a text calls: the word after every `just ` that stands as a word of its own.
/// A flag (`just --list`) is none; anything else that follows is taken as it stands (an
/// empty word for "just A"), so the word cannot be used for something else unseen.
fn just_commands(text: &str) -> Vec<&str> {
    text.match_indices("just ")
        .filter(|(at, _)| {
            !text[..*at]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-')
        })
        .map(|(at, _)| {
            let rest = &text[at + "just ".len()..];
            let end = rest
                .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'))
                .unwrap_or(rest.len());
            &rest[..end]
        })
        .filter(|word| !word.starts_with("--"))
        .collect()
}

/// A text as one line: every run of white space a single space (a sentence wrapped over
/// lines reads as written).
fn unwrapped(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What follows `before` in `text`, to its end.
fn after<'a>(text: &'a str, before: &str) -> &'a str {
    let at = text.find(before).unwrap_or_else(|| panic!("no `{before}`"));
    &text[at + before.len()..]
}

/// A Markdown text's section: from the line `heading` to the next heading of its level.
fn section<'a>(text: &'a str, heading: &str) -> &'a str {
    let start = format!("\n{heading}\n");
    let from = text
        .find(&start)
        .unwrap_or_else(|| panic!("no section `{heading}`"))
        + start.len();
    let level = &heading[..heading.find(' ').unwrap() + 1];
    let to = text[from..]
        .find(&format!("\n{level}"))
        .map_or(text.len(), |at| from + at);
    &text[from..to]
}

// spec: SFX-253
#[test]
fn the_repository_has_its_community_files_and_one_owner() {
    for file in COMMUNITY_TEXTS.iter().chain(&TEMPLATES) {
        assert!(root().join(file).is_file(), "{file}");
    }
    assert_eq!(
        folder(&root().join(".github/ISSUE_TEMPLATE")),
        ["bug_report.yml", "config.yml", "feature_request.yml"]
    );
    // One rule: the maintainer owns every file.
    let owners = read(&root().join(".github/CODEOWNERS"));
    let rules: Vec<&str> = owners
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    assert_eq!(rules, ["* @christ0pher"]);
    // The pointers: the README's section, the agents' file, the changelog.
    let readme = read(&root().join("README.md"));
    let contributing = section(&readme, "## Contributing");
    for want in [
        "](CONTRIBUTING.md)",
        "](CODE_OF_CONDUCT.md)",
        "](SECURITY.md)",
        "`develop`",
        "`main`",
    ] {
        assert!(contributing.contains(want), "README, Contributing: {want}");
    }
    let agents = read(&root().join("AGENTS.md"));
    for want in ["](CONTRIBUTING.md)", "`develop`", "`main`"] {
        assert!(agents.contains(want), "AGENTS.md: {want}");
    }
    assert!(read(&root().join("CHANGELOG.md")).contains("SFX-253"));
}

// spec: SFX-200, SFX-253
#[test]
fn ci_runs_for_develop_and_main_the_pages_for_main_and_dependabot_targets_develop() {
    let workflow = |name: &str| read(&root().join(".github/workflows").join(name));
    let both = vec!["branches: [develop, main]".to_string()];
    assert_eq!(
        triggers(&workflow("ci.yml")),
        [
            ("push".to_string(), both.clone()),
            ("pull_request".to_string(), both),
            // By hand too (amended 2026-11-29 with SFX-200).
            ("workflow_dispatch".to_string(), Vec::new()),
        ]
    );
    // The site is built from what is released, and by hand.
    assert_eq!(
        triggers(&workflow("pages.yml")),
        [
            ("push".to_string(), vec!["branches: [main]".to_string()]),
            ("workflow_dispatch".to_string(), Vec::new()),
        ]
    );
    // What reaches main is tagged (amended with REL8, SFX-349).
    assert_eq!(
        triggers(&workflow("tag.yml")),
        [("push".to_string(), vec!["branches: [main]".to_string()])]
    );
    // The early warning runs by its schedule (on the default branch) and by hand.
    let warning = triggers(&workflow("bevy-main.yml"));
    let names: Vec<&str> = warning.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["schedule", "workflow_dispatch"]);

    // Every ecosystem's updates go to develop.
    let bot = read(&root().join(".github/dependabot.yml"));
    let entries: Vec<&str> = bot.split("\n  - package-ecosystem: ").skip(1).collect();
    assert!(entries.len() >= 2, "cargo and the actions");
    assert_eq!(entries.len(), bot.matches("package-ecosystem:").count());
    for entry in entries {
        let targets: Vec<&str> = entry
            .lines()
            .filter(|l| l.trim_start().starts_with("target-branch:"))
            .collect();
        assert_eq!(
            targets,
            ["    target-branch: develop"],
            "dependabot.yml, {}",
            entry.lines().next().unwrap()
        );
    }
}

// spec: SFX-253
#[test]
fn only_releases_reach_main_and_no_script_holds_an_expression() {
    let ci = read(&root().join(".github/workflows/ci.yml"));
    let job = &ci[ci
        .find("\n  release-only:\n")
        .expect("ci.yml's job release-only")
        + 1..];
    // It is the last job: no other key of its level follows.
    let later = job
        .lines()
        .skip(1)
        .filter(|l| l.starts_with("  ") && !l.starts_with("   ") && !l.starts_with("  #"))
        .count();
    assert_eq!(later, 0, "release-only is ci.yml's last job");
    in_order(
        "ci.yml's release-only",
        job,
        &[
            "    name: main receives releases only\n",
            // Only a pull request into main; skipped (passed) for everything else.
            "    if: github.event_name == 'pull_request' && github.base_ref == 'main'\n",
            "    steps:\n",
            // What the author chose reaches the script as environment variables.
            "        env:\n",
            "          HEAD_REF: ${{ github.head_ref }}\n",
            "          HEAD_REPO: ${{ github.event.pull_request.head.repo.full_name }}\n",
            "        run: |\n",
        ],
    );
    // No checkout and no action: it reads only the event.
    assert!(!job.contains("uses:"), "release-only uses no action");
    let scripts = run_scripts(job);
    assert_eq!(scripts.len(), 1, "one step");
    in_order(
        "release-only's script",
        &scripts[0],
        &[
            // A branch of this repository …
            "if [ \"$HEAD_REPO\" != \"$GITHUB_REPOSITORY\" ]; then\n",
            "exit 1\n",
            "fi\n",
            // … named develop, release/… or hotfix/… (something after the slash).
            "case \"$HEAD_REF\" in\n",
            "develop | release/?* | hotfix/?*) ;;\n",
            "*)\n",
            "exit 1\n",
            "esac",
        ],
    );
    // The names appear nowhere else in the workflow, and quoted wherever the script reads
    // them.
    assert_eq!(ci.matches("github.head_ref").count(), 1);
    assert_eq!(ci.matches("github.event.pull_request").count(), 1);
    for name in ["$HEAD_REF", "$HEAD_REPO"] {
        assert_eq!(
            scripts[0].matches(name).count(),
            scripts[0].matches(&format!("\"{name}\"")).count(),
            "{name} is read in quotes"
        );
    }

    // No script of any workflow has an expression pasted into it.
    let mut seen = 0;
    for (name, text) in workflows() {
        for script in run_scripts(&text) {
            assert!(!script.contains("${{"), "{name}: `{script}`");
            seen += 1;
        }
    }
    assert!(seen >= 30, "{seen} scripts read");
    assert_eq!(
        run_scripts(
            "    steps:\n      - run: a ${{ b }}\n      - name: c\n        run: |\n          d\n\n          e\n      - uses: f\n"
        ),
        ["a ${{ b }}", "          d\n\n          e"]
    );
}

// spec: SFX-253
#[test]
fn contributing_says_how_a_change_is_made_with_commands_that_exist() {
    let text = read(&root().join("CONTRIBUTING.md"));
    let (_, prose) = fenced(&text);
    let headings: Vec<&str> = prose
        .iter()
        .filter(|l| l.starts_with("## "))
        .map(String::as_str)
        .collect();
    assert_eq!(
        headings,
        [
            "## The environment",
            "## The checks",
            "## How a change is made",
            "## What does not go in",
            "## Branches and pull requests",
            "## Commits",
            "## Working with agents",
            "## Licence",
        ]
    );

    // Every command it shows is a recipe; the checks' block shows these six.
    let just = read(&root().join("justfile"));
    let recipes = recipes(&just);
    for known in ["check", "test-gpu", "editor-ctl", "gallery", "guide-serve"] {
        assert!(recipes.contains(&known), "the justfile's recipe {known}");
    }
    assert!(!recipes.contains(&"mdbook_version"));
    let commands = just_commands(&text);
    assert!(commands.len() >= 8, "{commands:?}");
    for command in &commands {
        assert!(recipes.contains(command), "no recipe `just {command}`");
    }
    assert_eq!(
        just_commands("`just check`, adjust it, just --list, `just` alone, just A"),
        ["check", ""]
    );
    let (blocks, _) = fenced(section(&text, "## The checks"));
    assert_eq!(blocks.len(), 1, "the checks' block");
    let shown: Vec<&str> = blocks[0]
        .1
        .iter()
        .filter_map(|l| l.strip_prefix("just "))
        .map(|l| l.split(' ').next().unwrap())
        .collect();
    assert_eq!(
        shown,
        [
            "check",
            "test-gpu",
            "test-overlap",
            "spec",
            "guide",
            "pages"
        ]
    );

    // The environment: devenv, or the pinned toolchain and the tools devenv provides, the
    // guide's mdBook at the justfile's version.
    let environment = section(&text, "## The environment");
    let devenv = read(&root().join("devenv.nix"));
    for file in ["rust-toolchain.toml", "devenv.nix", "justfile"] {
        assert!(environment.contains(&format!("]({file})")), "{file}");
        assert!(root().join(file).is_file());
    }
    for tool in ["just", "cargo-nextest", "mdbook", "jq", "ffmpeg"] {
        assert!(environment.contains(&format!("`{tool}`")), "{tool}");
        assert!(
            devenv.lines().any(|l| l.trim() == tool),
            "devenv.nix: {tool}"
        );
    }
    let mdbook = value(&just, "mdbook_version :").unwrap().trim_matches('"');
    assert!(
        unwrapped(environment).contains(&format!("(`mdbook_version`, {mdbook} today)")),
        "mdBook {mdbook}"
    );
    for name in CRATES {
        let own = format!("crates/{name}/CONTRIBUTING.md");
        assert!(environment.contains(&format!("]({own})")), "{own}");
    }

    // How a change is made, and what does not go in.
    in_order(
        "How a change is made",
        section(&text, "## How a change is made"),
        &[
            "1. **The rule first.**",
            "](docs/spec.md)",
            "2. **Tests that name their rules.**",
            "`// spec: SFX-NNN`",
            "3. **Never loosen a test.**",
            "4. **New fields are opt-in.**",
            "`serde(default)`",
            "5. **The core stays engine-free and deterministic.**",
            "6. **Visual changes come with pictures.**",
            "before the change",
            "after it",
            "7. **The texts move with the code.**",
            "](CHANGELOG.md)",
        ],
    );
    in_order(
        "What does not go in",
        section(&text, "## What does not go in"),
        &[
            // Amended 2026-11-29: what is copied stays out; inspiration is welcome.
            "- **No copied third-party content.**",
            "Inspiration is welcome and expected",
            "`provenance`",
            "`local/`",
            "- **No new dependency without the maintainer's yes.**",
            "- **No `unsafe`**",
            "- **No personal data.**",
        ],
    );
    assert!(read(&root().join(".gitignore")).contains("\n/local/\n"));

    // The branches, as the guard job has them.
    let branches = unwrapped(section(&text, "## Branches and pull requests"));
    for want in [
        "**`develop`** is the default branch",
        "**`main`** holds releases only",
        "`release/…`",
        "`hotfix/…`",
        "open the pull request against `develop`",
    ] {
        assert!(branches.contains(want), "Branches: {want}");
    }
    let ci = read(&root().join(".github/workflows/ci.yml"));
    assert!(ci.contains("develop | release/?* | hotfix/?*) ;;"));

    // Agents under the same rules; what comes in is licensed as what goes out.
    let agents = section(&text, "## Working with agents");
    assert!(agents.contains("](AGENTS.md)") && agents.contains("under the same rules"));
    let licence = unwrapped(section(&text, "## Licence"));
    assert!(licence.contains("MIT OR Apache-2.0"));
    assert!(licence.contains(
        "Unless you explicitly state otherwise, any contribution intentionally submitted for \
         inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual \
         licensed as above, without any additional terms or conditions."
    ));
    for want in ["](CODE_OF_CONDUCT.md)", "](SECURITY.md)"] {
        assert!(text.contains(want), "CONTRIBUTING.md: {want}");
    }
}

// spec: SFX-253
#[test]
fn the_code_of_conduct_adopts_the_covenant_by_reference() {
    let text = read(&root().join("CODE_OF_CONDUCT.md"));
    assert!(text.contains("](https://www.contributor-covenant.org/version/2/1/code_of_conduct/)"));
    assert!(text.contains("Contributor Covenant, version 2.1"));
    // Adopted, not copied: a short text of the project's own, with none of the Covenant's
    // sections.
    assert!(text.lines().count() <= 40, "{} lines", text.lines().count());
    let headings: Vec<&str> = text.lines().filter(|l| l.starts_with('#')).collect();
    assert_eq!(
        headings,
        [
            "# Code of conduct",
            "## What that means here",
            "## Where it applies",
            "## Reporting a problem",
        ]
    );
    // A report goes to the maintainer through the profile, or to GitHub; no address.
    let report = section(&text, "## Reporting a problem");
    assert!(report.contains(&format!("<{PROFILE}>")));
    assert!(report.contains("no e-mail address") && report.contains("**Report content**"));
    assert!(!text.contains("mailto:") && addresses(&text).is_empty());
}

/// One item of an issue form's `body`.
#[derive(Debug)]
struct Field {
    kind: String,
    id: Option<String>,
    label: Option<String>,
    /// The keys under its `attributes`.
    attributes: Vec<String>,
    /// The entries of its `options`.
    options: usize,
    required: bool,
}

/// An issue form's `body`, read as the forms here are written: each item starts with
/// `  - type: `, its keys stand four spaces in, the keys of `attributes` and `validations`
/// six, an option eight.
fn form_fields(form: &str) -> Vec<Field> {
    let body = after(form, "\nbody:\n");
    let mut fields: Vec<Field> = Vec::new();
    let mut under = "";
    for line in body.lines() {
        let indent = line.len() - line.trim_start().len();
        let text = line.trim();
        if let Some(kind) = line.strip_prefix("  - type: ") {
            fields.push(Field {
                kind: kind.to_string(),
                id: None,
                label: None,
                attributes: Vec::new(),
                options: 0,
                required: false,
            });
            under = "";
            continue;
        }
        let field = fields.last_mut().expect("the body starts with an item");
        let (key, value) = text.split_once(':').unwrap_or((text, ""));
        let value = value.trim().to_string();
        match (indent, under) {
            (4, _) => {
                under = match key {
                    "attributes" => "attributes",
                    "validations" => "validations",
                    "id" => {
                        field.id = Some(value);
                        ""
                    }
                    other => panic!("an item's key {other}: {line}"),
                };
            }
            (6, "attributes") => {
                if key == "label" {
                    field.label = Some(value);
                }
                field.attributes.push(key.to_string());
            }
            (6, "validations") => {
                assert_eq!(text, "required: true", "{line}");
                field.required = true;
            }
            (8, "attributes") if text.starts_with("- ") => field.options += 1,
            // The lines of a block of text (a `value: |`, a folded description).
            (8.., "attributes") => {}
            (0, _) if text.is_empty() => {}
            _ => panic!("out of place: {line}"),
        }
    }
    fields
}

// spec: SFX-253
#[test]
fn the_issue_forms_have_what_github_requires() {
    let dir = root().join(".github/ISSUE_TEMPLATE");
    let mut ids = Vec::new();
    for name in ["bug_report.yml", "feature_request.yml"] {
        let form = read(&dir.join(name));
        assert!(!form.contains('\t'), "{name}: YAML takes no tab");
        // The keys GitHub requires at the top, each with a value.
        for key in ["name", "description"] {
            let line = form
                .lines()
                .find_map(|l| l.strip_prefix(&format!("{key}: ")))
                .unwrap_or_else(|| panic!("{name}: {key}"));
            assert!(line.trim().len() > 5, "{name}: {key}: {line}");
        }
        assert_eq!(form.matches("\nbody:\n").count(), 1, "{name}: body");
        let fields = form_fields(&form);
        assert_eq!(
            fields.len(),
            form.matches("- type: ").count(),
            "{name}: every item read"
        );
        let (mut seen_ids, mut seen_labels) = (Vec::new(), Vec::new());
        for field in &fields {
            match field.kind.as_str() {
                "markdown" => {
                    assert_eq!(field.attributes, ["value"], "{name}: {field:?}");
                    assert!(field.id.is_none());
                    continue;
                }
                "input" | "textarea" => {}
                "dropdown" => {
                    assert!(field.attributes.contains(&"options".to_string()));
                    assert!(field.options >= 2, "{name}: {field:?}");
                }
                other => panic!("{name}: an item of type {other}"),
            }
            let id = field.id.clone().unwrap_or_else(|| panic!("{field:?}"));
            assert!(
                !id.is_empty()
                    && id
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
                "{name}: the id {id}"
            );
            let label = field.label.clone().unwrap_or_else(|| panic!("{field:?}"));
            assert!(label.len() > 3, "{name}: the label of {id}");
            assert!(!seen_ids.contains(&id), "{name}: {id} twice");
            assert!(!seen_labels.contains(&label), "{name}: {label} twice");
            seen_ids.push(id);
            seen_labels.push(label);
        }
        // What must be said cannot be left out; pictures and a proposal can.
        let required: Vec<&str> = fields
            .iter()
            .filter(|f| f.required)
            .filter_map(|f| f.id.as_deref())
            .collect();
        let optional: Vec<&str> = seen_ids
            .iter()
            .map(String::as_str)
            .filter(|id| !required.contains(id))
            .collect();
        if name == "bug_report.yml" {
            assert_eq!(optional, ["pictures"]);
        } else {
            assert_eq!(optional, ["proposal", "alternatives"]);
            // Whether it is data in the effect definition: a choice, not a text.
            let data = fields
                .iter()
                .find(|f| f.id.as_deref() == Some("data"))
                .unwrap();
            assert_eq!(data.kind, "dropdown");
            assert!(between(&form, "    id: data\n", "    validations:").contains("EffectDef"));
        }
        ids.push(seen_ids);
    }
    assert_eq!(
        ids[0],
        [
            "version", "where", "platform", "gpu", "effect", "steps", "happened", "expected",
            "pictures"
        ]
    );
    assert_eq!(ids[1], ["use-case", "proposal", "data", "alternatives"]);

    // Before a new issue: blank issues stay allowed; the guide, and the private way for a
    // security problem.
    let config = read(&dir.join("config.yml"));
    assert!(config.contains("\nblank_issues_enabled: true\n"));
    let links: Vec<&str> = after(&config, "\ncontact_links:\n")
        .split("  - name: ")
        .skip(1)
        .collect();
    let urls: Vec<&str> = links
        .iter()
        .map(|link| {
            assert!(link.contains("\n    about: "), "{link}");
            between(link, "\n    url: ", "\n")
        })
        .collect();
    assert_eq!(
        urls,
        [
            format!("{PUBLISHED}/guide/"),
            format!("{REPOSITORY_URL}/security/advisories/new"),
        ]
    );
}

// spec: SFX-253
#[test]
fn the_pull_request_template_is_contributings_checklist() {
    let text = read(&root().join(".github/PULL_REQUEST_TEMPLATE.md"));
    let boxes = text.lines().filter(|l| l.starts_with("- [ ] ")).count();
    assert_eq!(boxes, 8, "the checklist's boxes");
    in_order(
        "the pull-request template",
        &text,
        &[
            &format!("{REPOSITORY_URL}/blob/develop/CONTRIBUTING.md"),
            "- [ ] This pull request targets `develop`.",
            "`docs/spec.md`",
            "`// spec: SFX-NNN`",
            "No test was loosened",
            "- [ ] `just check` passes.",
            "`just test-gpu`",
            "- [ ] A visual change comes with pictures",
            "- [ ] `CHANGELOG.md`",
            "- [ ] No copied third-party content",
            "- [ ] No new dependency",
            "No `unsafe`.",
        ],
    );
    let just = read(&root().join("justfile"));
    let commands = just_commands(&text);
    assert_eq!(commands, ["check", "test-gpu"]);
    for command in commands {
        assert!(
            recipes(&just).contains(&command),
            "no recipe `just {command}`"
        );
    }
}

/// The targets of a Markdown text's links (`[text](target)`).
fn link_targets(text: &str) -> Vec<&str> {
    text.match_indices("](")
        .map(|(at, _)| {
            let rest = &text[at + 2..];
            &rest[..rest.find(')').expect("a link's end")]
        })
        .collect()
}

/// The `https://` addresses in a text, each up to the white space, bracket or quote that
/// ends it, without the full stop or comma of its sentence.
fn addresses_of_pages(text: &str) -> Vec<&str> {
    text.match_indices("https://")
        .map(|(at, _)| {
            let rest = &text[at..];
            let end = rest
                .find(|c: char| c.is_whitespace() || ")>\"'`<".contains(c))
                .unwrap_or(rest.len());
            rest[..end].trim_end_matches(['.', ',', ';', ':'])
        })
        .collect()
}

/// Asserts that `file` is a file or folder of the repository and, when a `fragment` is
/// given, that it has a heading with that anchor. `from` names the text that links it.
fn assert_in_tree(from: &str, file: &Path, fragment: &str) {
    assert!(file.exists(), "{from}: no {}", file.display());
    if !fragment.is_empty() {
        assert!(
            read(file)
                .lines()
                .any(|l| l.starts_with('#') && slug(l) == fragment),
            "{from}: no heading #{fragment} in {}",
            file.display()
        );
    }
}

// spec: SFX-253
#[test]
fn the_community_files_links_and_addresses_lead_somewhere() {
    let mut relative = 0;
    for name in COMMUNITY_TEXTS {
        let text = read(&root().join(name));
        for target in link_targets(&text) {
            assert!(!target.starts_with("http://"), "{name}: {target}");
            if target.starts_with("https://") {
                continue;
            }
            assert!(!target.starts_with('/'), "{name}: {target}");
            let (path, fragment) = target.split_once('#').unwrap_or((target, ""));
            // A fragment alone is a heading of the text itself. Every one of these texts
            // is at the root, so a path is one from the root.
            let file = root().join(if path.is_empty() { name } else { path });
            assert_in_tree(name, &file, fragment);
            relative += 1;
        }
    }
    assert!(relative >= 30, "{relative} relative links");
    // Shown in an issue or a pull request, a relative link would lead nowhere.
    for name in TEMPLATES {
        assert!(
            link_targets(&read(&root().join(name))).is_empty(),
            "{name}: no Markdown link"
        );
    }

    // An address that names the maintainer: the profile, the published site, or the
    // repository, there a file or folder of one of the two branches, or the private report.
    let (mut to_files, mut to_profile) = (0, 0);
    for name in COMMUNITY_TEXTS.iter().chain(&TEMPLATES) {
        let text = read(&root().join(name));
        for address in addresses_of_pages(&text) {
            if !address.contains("christ0pher") {
                continue;
            }
            if address == PROFILE {
                to_profile += 1;
            } else if address == REPOSITORY_URL || address.starts_with(&format!("{PUBLISHED}/")) {
                // The repository's front page; a page of the site (SFX-252 holds the
                // README's).
            } else {
                let rest = address
                    .strip_prefix(&format!("{REPOSITORY_URL}/"))
                    .unwrap_or_else(|| panic!("{name}: {address}"));
                if rest == "security/advisories/new" {
                    continue;
                }
                let (place, fragment) = rest.split_once('#').unwrap_or((rest, ""));
                let path = ["blob/develop/", "blob/main/", "tree/develop/", "tree/main/"]
                    .iter()
                    .find_map(|branch| place.strip_prefix(branch))
                    .unwrap_or_else(|| panic!("{name}: {address}"));
                assert!(!path.is_empty(), "{name}: {address}");
                assert_in_tree(name, &root().join(path), fragment);
                to_files += 1;
            }
        }
    }
    assert!(to_files >= 2 && to_profile >= 1, "{to_files}, {to_profile}");
    assert_eq!(
        addresses_of_pages("see <https://a.b/c>, (https://d.e/f#g). `https://h.i`"),
        ["https://a.b/c", "https://d.e/f#g", "https://h.i"]
    );
}

/// The e-mail addresses in a text: around an `@`, a run of letters, digits and `._%+-`
/// before it and a host after it of two or more labels (letters, digits, `-`) separated by
/// dots, the last one two or more letters. So `action@<commit>` and `tool@1.2.3` are none.
fn addresses(text: &str) -> Vec<&str> {
    let local = |c: char| c.is_ascii_alphanumeric() || "._%+-".contains(c);
    let host = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
    text.match_indices('@')
        .filter_map(|(at, _)| {
            let start = text[..at]
                .char_indices()
                .rev()
                .take_while(|(_, c)| local(*c))
                .last()
                .map(|(i, _)| i)?;
            let rest = &text[at + 1..];
            let end = rest.find(|c: char| !host(c)).unwrap_or(rest.len());
            let name = rest[..end].trim_end_matches(['.', '-']);
            let labels: Vec<&str> = name.split('.').collect();
            let last = labels.last()?;
            (labels.len() >= 2
                && labels.iter().all(|l| !l.is_empty())
                && last.len() >= 2
                && last.chars().all(|c| c.is_ascii_alphabetic()))
            .then(|| &text[start..at + 1 + name.len()])
        })
        .collect()
}

/// The repository's files as git knows them: tracked, or new and not ignored. In a copy
/// without `.git` (a source archive), every file outside `target/`.
fn repository_files() -> Vec<PathBuf> {
    let root = root();
    if !root.join(".git").exists() {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(&root).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n != "target") {
                    files_under(&path, &[""], &mut files);
                }
            } else {
                files.push(path);
            }
        }
        return files;
    }
    let listed = std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .output()
        .expect("git lists the repository's files");
    assert!(
        listed.status.success(),
        "git ls-files: {}",
        String::from_utf8_lossy(&listed.stderr)
    );
    String::from_utf8(listed.stdout)
        .expect("file names in UTF-8")
        .split('\0')
        .filter(|name| !name.is_empty())
        .map(|name| root.join(name))
        // A file deleted in the working tree is still listed.
        .filter(|path| path.is_file())
        .collect()
}

// spec: SFX-253
#[test]
fn no_file_of_the_repository_holds_an_e_mail_address() {
    // The search finds an address and takes a pin for none (the samples are put together
    // here, so this file holds no address either).
    let sample = ["someone", "example.org"].join("@");
    let dotted = ["first.last+tag", "mail.example.co.uk"].join("@");
    assert_eq!(
        addresses(&format!("Write to <{sample}>, or to {dotted}.")),
        [sample.as_str(), dotted.as_str()]
    );
    for none in [
        "uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1",
        "tool: mdbook@0.5.4",
        "@group(0) @binding(1) var<storage>",
        "a@b",
        "@christ0pher",
        "name@host.",
    ] {
        assert_eq!(addresses(none), Vec::<&str>::new(), "{none}");
    }

    let files = repository_files();
    assert!(files.len() > 500, "{} files", files.len());
    let (mut texts, mut found) = (0, Vec::new());
    for file in files {
        // A file that is not UTF-8 (a picture, a clip) is not text.
        let Ok(text) = String::from_utf8(std::fs::read(&file).unwrap()) else {
            continue;
        };
        texts += 1;
        for address in addresses(&text) {
            found.push(format!("{}: {address}", file.display()));
        }
    }
    assert!(texts > 300, "{texts} text files");
    assert!(found.is_empty(), "e-mail addresses: {found:#?}");
}

// ---- Security: settings, hardened workflows, the release (SFX-254..SFX-259) ----

/// What the payload files' tests ask of a JSON value (the reader is the site's, above).
impl Json {
    /// A map's entry, where it has one.
    fn find(&self, key: &str) -> Option<&Json> {
        self.has(key).then(|| self.get(key))
    }

    /// A map's keys, in the file's order.
    fn keys(&self) -> Vec<&str> {
        match self {
            Json::Map(entries) => entries.iter().map(|(k, _)| k.as_str()).collect(),
            other => panic!("no map: {other:?}"),
        }
    }

    /// A list of strings.
    fn texts(&self) -> Vec<&str> {
        self.list().iter().map(Json::text).collect()
    }
}

/// A payload file of `.github/`, read.
fn payload(path: &str) -> Json {
    Json::parse(&read(&root().join(".github").join(path)))
}

/// The runner images the workflows name (SFX-255).
const IMAGES: [&str; 3] = ["ubuntu-26.04", "macos-26", "windows-2025"];

/// The id of the GitHub Actions app: a required check must come from it.
const ACTIONS_APP: f64 = 15368.0;

/// The repository role admin, as a ruleset's bypass actor names it.
const ADMIN_ROLE: f64 = 5.0;

/// `X.Y.Z`, three numbers.
fn is_exact_version(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

// spec: SFX-255
#[test]
fn every_job_runs_on_a_fixed_image_within_a_time_limit() {
    let mut seen = 0;
    for (name, text) in workflows() {
        // One run of a kind at a time (or the newer one alone).
        assert!(
            text.contains("\nconcurrency:\n  group: "),
            "{name}: a concurrency group"
        );
        for (job, block) in jobs(&text) {
            let image = job_value(&block, "runs-on")
                .unwrap_or_else(|| panic!("{name}: {job} has no runs-on"));
            if image == "${{ matrix.os }}" {
                let values = block
                    .lines()
                    .find_map(|l| l.trim().strip_prefix("os: ["))
                    .and_then(|l| l.strip_suffix(']'))
                    .unwrap_or_else(|| panic!("{name}: {job}'s matrix"));
                let values: Vec<&str> = values.split(',').map(str::trim).collect();
                assert_eq!(values, IMAGES, "{name}: {job}");
            } else {
                assert!(IMAGES.contains(&image), "{name}: {job} runs on {image}");
            }
            let limit = job_value(&block, "timeout-minutes")
                .unwrap_or_else(|| panic!("{name}: {job} has no timeout-minutes"));
            let minutes: u32 = limit.parse().expect("minutes");
            assert!((1..=60).contains(&minutes), "{name}: {job}: {minutes}");
            seen += 1;
        }
        // No label that moves, wherever it stands.
        for line in text.lines().filter(|l| !l.trim_start().starts_with('#')) {
            assert!(!line.contains("-latest"), "{name}: {line}");
        }
    }
    assert_eq!(seen, 18, "the jobs of the six workflows");
    for (name, text) in workflows() {
        // A job that fails must fail: a required check is not let through.
        assert!(!text.contains("continue-on-error"), "{name}");
        // A job whose name takes a value of its matrix has no `if`: GitHub evaluates a
        // job's `if` before its matrix, and the skipped job reports the name as written.
        for (job, block) in jobs(&text) {
            let named_by_matrix =
                job_value(&block, "name").is_some_and(|n| n.contains("${{ matrix."));
            assert!(
                !(named_by_matrix && job_value(&block, "if").is_some()),
                "{name}: {job}"
            );
        }
    }
}

/// The cargo commands of a script that resolve dependencies: each line that calls one, with
/// the command's name. A toolchain (`cargo +NAME`) before the command is passed over.
fn resolving_cargo_commands(script: &str) -> Vec<(&str, &'static str)> {
    const RESOLVING: [&str; 8] = [
        "build", "check", "clippy", "doc", "nextest", "package", "publish", "test",
    ];
    let mut found = Vec::new();
    for line in script.lines() {
        for (at, _) in line.match_indices("cargo ") {
            let mut words = line[at + "cargo ".len()..].split(' ');
            let mut command = words.next().unwrap_or_default();
            if command.starts_with('+') {
                command = words.next().unwrap_or_default();
            }
            if let Some(command) = RESOLVING.iter().find(|c| **c == command) {
                found.push((line.trim(), *command));
            }
        }
    }
    found
}

// spec: SFX-255
#[test]
fn cargo_reads_the_lock_file_and_every_tool_has_an_exact_version() {
    let (mut locked, mut free) = (Vec::new(), Vec::new());
    let mut tools = Vec::new();
    for (name, text) in workflows() {
        for (job, block) in jobs(&text) {
            // The two places that change the lock file on purpose.
            let changes_the_lock = (name == "ci.yml" && job == "bevy-range")
                || (name == "bevy-main.yml" && job == "check");
            for script in run_scripts(&block) {
                for (line, command) in resolving_cargo_commands(&script) {
                    if changes_the_lock {
                        assert!(!line.contains("--locked"), "{name}: {line}");
                        free.push(format!("{name}: {job}: {command}"));
                    } else {
                        assert!(
                            line.contains(" --locked"),
                            "{name}: {job}: `{line}` without --locked"
                        );
                        locked.push(command);
                    }
                }
            }
            for line in block.lines() {
                if let Some(tool) = line.trim().strip_prefix("tool: ") {
                    let (tool, version) = tool
                        .split_once('@')
                        .unwrap_or_else(|| panic!("{name}: {job}: `{tool}` without a version"));
                    assert!(is_exact_version(version), "{name}: {job}: {tool}@{version}");
                    tools.push(tool.to_string());
                }
            }
        }
    }
    // Every kind of command was seen with the lock file, and the two exceptions are the
    // range job's tests and the check against Bevy's main branch.
    locked.sort_unstable();
    locked.dedup();
    assert_eq!(
        locked,
        [
            "build", "check", "clippy", "doc", "nextest", "package", "publish", "test"
        ]
    );
    assert_eq!(
        free,
        ["bevy-main.yml: check: check", "ci.yml: bevy-range: nextest"]
    );
    // Both say why, where they are.
    let ci = read(&root().join(".github/workflows/ci.yml"));
    assert!(
        ci.contains("The one job without `--locked`: it changes\n  # the lock file on purpose.")
    );
    let main = read(&root().join(".github/workflows/bevy-main.yml"));
    assert!(main.contains("its cargo command has no `--locked`"));
    assert!(ci.contains("run: cargo update\n") && main.contains("sed -i 's|^bevy = "));
    tools.sort();
    assert_eq!(
        tools,
        [
            "cargo-nextest",
            "cargo-nextest",
            "mdbook",
            "mdbook",
            "zizmor"
        ]
    );
    assert_eq!(
        resolving_cargo_commands(
            "cargo fmt --all\nfor p in a; do cargo update -p \"$p\"; done\ncargo +\"$MSRV\" check --locked\n  cargo nextest run"
        ),
        [
            ("cargo +\"$MSRV\" check --locked", "check"),
            ("cargo nextest run", "nextest")
        ]
    );
    assert!(is_exact_version("0.9.146") && !is_exact_version("0.9") && !is_exact_version("1.x.0"));
}

// spec: SFX-256
#[test]
fn the_workflows_are_linted_with_the_versions_devenv_gives() {
    let just = read(&root().join("justfile"));
    let zizmor = value(&just, "zizmor_version :")
        .expect("zizmor_version")
        .trim_matches('"');
    let actionlint = value(&just, "actionlint_version :")
        .expect("actionlint_version")
        .trim_matches('"');
    assert!(is_exact_version(zizmor) && is_exact_version(actionlint));
    let devenv = read(&root().join("devenv.nix"));
    for tool in ["zizmor", "actionlint"] {
        assert!(
            devenv.lines().any(|l| l.trim() == tool),
            "devenv.nix: {tool}"
        );
    }

    // CI's job: zizmor from the pinned install action, actionlint by its release's archive
    // and checksum, then the two commands.
    let ci = read(&root().join(".github/workflows/ci.yml"));
    let all = jobs(&ci);
    let (_, job) = all
        .iter()
        .find(|(id, _)| id == "lint-workflows")
        .expect("ci.yml's job lint-workflows");
    assert_eq!(job_value(job, "name"), Some("workflow linters"));
    let install = ci
        .lines()
        .find(|l| l.trim().starts_with("- uses: taiki-e/install-action@"))
        .unwrap();
    in_order(
        "ci.yml's lint-workflows",
        job,
        &[
            "uses: actions/checkout@",
            install,
            &format!("          tool: zizmor@{zizmor}\n"),
            &format!("          ACTIONLINT_VERSION: {actionlint}\n"),
            "          ACTIONLINT_SHA256: ",
            "curl -sSfL -o actionlint.tar.gz \"https://github.com/rhysd/actionlint/releases/download/v${ACTIONLINT_VERSION}/actionlint_${ACTIONLINT_VERSION}_linux_amd64.tar.gz\"\n",
            "echo \"${ACTIONLINT_SHA256}  actionlint.tar.gz\" | sha256sum --check\n",
            "tar -xzf actionlint.tar.gz",
            "          GH_TOKEN: ${{ github.token }}\n",
            "        run: zizmor --pedantic --no-progress .github/\n",
            "        run: actionlint -shellcheck= -pyflakes=\n",
        ],
    );
    let checksum = between(job, "ACTIONLINT_SHA256: ", "\n");
    assert!(checksum.len() == 64 && checksum.chars().all(|c| c.is_ascii_hexdigit()));

    // The recipe: the versions compared, then the same two commands (zizmor without the
    // network); `just check` runs it.
    in_order(
        "just lint-workflows",
        &recipe(&just, "lint-workflows"),
        &[
            "set -euo pipefail",
            "if [ \"$(zizmor --version)\" != \"zizmor {{zizmor_version}}\" ]; then",
            "exit 1",
            "if [ \"$(actionlint -version | head -n 1)\" != \"{{actionlint_version}}\" ]; then",
            "exit 1",
            "zizmor --offline --pedantic --no-progress .github/",
            "actionlint -shellcheck= -pyflakes=",
        ],
    );
    assert!(
        recipe(&just, "check")
            .lines()
            .any(|l| l.trim() == "just lint-workflows")
    );

    // Nothing is switched off: no ignore comment, no ignore list, no zizmor settings. The
    // one setting names the image actionlint's version does not know yet, with the reason.
    for (name, text) in workflows() {
        assert!(!text.contains("zizmor: ignore"), "{name}");
    }
    let github = root().join(".github");
    for settings in ["zizmor.yml", "zizmor.yaml", "actionlint.yml"] {
        assert!(!github.join(settings).exists(), "{settings}");
    }
    let settings = read(&github.join("actionlint.yaml"));
    let lines: Vec<&str> = settings
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .collect();
    assert_eq!(
        lines,
        ["self-hosted-runner:", "  labels:", "    - ubuntu-26.04"]
    );
    assert!(settings.contains("does not\n# know the runner image `ubuntu-26.04` yet"));
    assert!(IMAGES.contains(&"ubuntu-26.04"));
}

// spec: SFX-257
#[test]
fn codeql_analyses_the_workflows_and_the_rust_sources() {
    let text = read(&root().join(".github/workflows/codeql.yml"));
    let both = vec!["branches: [develop, main]".to_string()];
    let on = triggers(&text);
    assert_eq!(on.len(), 4);
    assert_eq!(on[0], ("push".to_string(), both.clone()));
    assert_eq!(on[1], ("pull_request".to_string(), both));
    assert_eq!(on[2].0, "schedule");
    assert_eq!(on[3], ("workflow_dispatch".to_string(), Vec::new()));
    // Weekly: a minute, an hour and a day of the week, every month.
    let cron = between(&on[2].1[0], "- cron: \"", "\"");
    let fields: Vec<&str> = cron.split(' ').collect();
    assert_eq!(fields.len(), 5, "{cron}");
    assert!(fields[..2].iter().all(|f| f.parse::<u32>().is_ok()));
    assert_eq!(&fields[2..4], ["*", "*"]);
    assert!(fields[4].parse::<u32>().is_ok_and(|day| day < 7));

    let all = jobs(&text);
    assert_eq!(all.len(), 1);
    let (id, job) = &all[0];
    assert_eq!(id, "analyze");
    assert_eq!(job_names(id, job), ["analyze (actions)", "analyze (rust)"]);
    in_order(
        "codeql.yml",
        job,
        &[
            "        language: [actions, rust]\n",
            "uses: actions/checkout@",
            // Code scanning is free for public repositories only: the two CodeQL steps
            // are skipped while the repository is private.
            "uses: github/codeql-action/init@",
            "        if: ${{ !github.event.repository.private }}\n",
            "          languages: ${{ matrix.language }}\n",
            "          build-mode: none\n",
            // Amended 2026-11-30: the configuration file that leaves the tests out.
            "          config-file: ./.github/codeql/codeql-config.yml\n",
            "uses: github/codeql-action/analyze@",
            "        if: ${{ !github.event.repository.private }}\n",
            "          category: /language:${{ matrix.language }}\n",
        ],
    );
    // On the steps, not on the job: a job's `if` is evaluated before its matrix, and the
    // skipped job would not report the two names the rulesets require.
    assert_eq!(job_value(job, "if"), None);
    assert_eq!(text.matches("if: ").count(), 2);
    // One version of the action for both steps; nothing is built.
    let pins: Vec<&str> = job
        .lines()
        .filter_map(|l| l.trim().strip_prefix("- uses: github/codeql-action/"))
        .map(|l| l.split_once('@').unwrap().1)
        .collect();
    assert_eq!(pins.len(), 2);
    assert_eq!(pins[0], pins[1]);
    assert!(run_scripts(job).is_empty(), "no script, no build");
}

/// The inputs of the step of `job` that uses `action`: each `key: value` under its `with:`.
fn step_inputs<'a>(job: &'a str, action: &str) -> Vec<(&'a str, &'a str)> {
    let step = format!("      - uses: {action}@");
    job.lines()
        .skip_while(|l| !l.starts_with(step.as_str()))
        .skip(1)
        .take_while(|l| !l.starts_with("      - "))
        .skip_while(|l| *l != "        with:")
        .skip(1)
        .take_while(|l| l.starts_with("          "))
        .map(|l| {
            l.trim()
                .split_once(": ")
                .unwrap_or_else(|| panic!("not an input: {l}"))
        })
        .collect()
}

/// The crates' test directories from the repository's root (`crates/NAME/tests`), by name.
fn test_directories() -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(root().join("crates"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("tests").is_dir())
        .map(|p| format!("crates/{}/tests", p.file_name().unwrap().to_string_lossy()))
        .collect();
    found.sort();
    found
}

// spec: SFX-257
#[test]
fn codeql_leaves_the_crates_tests_out_and_switches_no_query_off() {
    let workflow = read(&root().join(".github/workflows/codeql.yml"));
    let all = jobs(&workflow);
    let job = &all[0].1;
    // The step names the file. It has no input that adds, picks or drops queries (`queries`,
    // `packs`, `config`), and neither has the analysing step.
    let inputs = step_inputs(job, "github/codeql-action/init");
    assert_eq!(
        inputs,
        [
            ("languages", "${{ matrix.language }}"),
            ("build-mode", "none"),
            ("config-file", "./.github/codeql/codeql-config.yml"),
        ]
    );
    assert_eq!(
        step_inputs(job, "github/codeql-action/analyze"),
        [("category", "/language:${{ matrix.language }}")]
    );
    let named = inputs[2].1.strip_prefix("./").expect("from the workspace");
    let file = root().join(named);
    assert!(file.is_file(), "{named} exists");
    let text = read(&file);
    let settings: Vec<&str> = text
        .lines()
        .filter(|l| !l.trim_start().starts_with('#') && !l.trim().is_empty())
        .collect();

    // No query is switched off, none replaces the default ones, and no `paths` narrows the
    // analysis to a part of the sources.
    let keys: Vec<&str> = settings
        .iter()
        .filter_map(|l| l.trim_start().trim_start_matches("- ").split_once(':'))
        .map(|(key, _)| key.trim())
        .collect();
    for key in [
        "query-filters",
        "exclude",
        "include",
        "disable-default-queries",
        "queries",
        "packs",
        "paths",
    ] {
        assert!(!keys.contains(&key), "{named} sets `{key}`");
    }

    // Its one setting: the directories that are not analysed, which are exactly the crates'
    // test directories.
    let (key, entries) = settings.split_first().expect("a setting");
    assert_eq!(*key, "paths-ignore:", "{named}'s one setting");
    let ignored: Vec<&str> = entries
        .iter()
        .map(|l| {
            l.strip_prefix("  - ")
                .unwrap_or_else(|| panic!("{named}: not an entry of paths-ignore: {l}"))
        })
        .collect();
    let tests = test_directories();
    assert_eq!(tests.len(), CRATES.len(), "every crate has its tests");
    assert_eq!(ignored, tests, "exactly the crates' test directories");
    for dir in &ignored {
        // A directory's own path: no wildcard, no quotes, and no `src` in it.
        assert!(
            dir.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '/'),
            "{dir}"
        );
        assert!(!dir.split('/').any(|part| part == "src"), "{dir}");
        // It holds Rust tests, and none of the files the `actions` analysis reads outside
        // `.github/` (so that analysis is unchanged).
        let mut rust = Vec::new();
        files_under(&root().join(dir), &[".rs"], &mut rust);
        assert!(!rust.is_empty(), "{dir} holds tests");
        let mut read_by_actions = Vec::new();
        files_under(
            &root().join(dir),
            &["action.yml", "action.yaml", "actions.lock"],
            &mut read_by_actions,
        );
        assert!(read_by_actions.is_empty(), "{read_by_actions:?}");
    }
    // Nothing under a crate's `src/` is ignored: every source file stays analysed.
    for name in CRATES {
        let mut sources = Vec::new();
        files_under(
            &root().join("crates").join(name).join("src"),
            &[".rs"],
            &mut sources,
        );
        assert!(!sources.is_empty(), "{name}");
        for source in sources {
            let path = source.strip_prefix(root()).unwrap();
            assert!(
                !ignored.iter().any(|dir| path.starts_with(Path::new(dir))),
                "{} is not analysed",
                path.display()
            );
        }
    }

    // The reason and the documentation it stands on are written in the file.
    let comment: String = text
        .lines()
        .filter_map(|l| l.strip_prefix('#'))
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ");
    for part in [
        "(spec docs/spec.md SFX-257)",
        "The crates' tests are not analysed. They are not shipped:",
        "`rust/unsafe-deserialization`",
        "Rust is analysed without a build (`build-mode: none`)",
        "\"Specifying directories to scan\"",
        "Nothing under a crate's `src/` is ignored",
        "No query is switched off",
    ] {
        assert!(comment.contains(part), "{named}'s comment: {part}");
    }
}

/// The crates in the order of their dependencies on each other: a crate after every crate
/// of the workspace its manifest's `[dependencies]` name (by name where two could go next).
fn dependency_order() -> Vec<&'static str> {
    let needs = |name: &str| -> Vec<&'static str> {
        let manifest = read(&root().join("crates").join(name).join("Cargo.toml"));
        let section = between(&manifest, "\n[dependencies]\n", "\n[");
        CRATES
            .into_iter()
            .filter(|other| {
                section.lines().any(|l| {
                    l.strip_prefix(other)
                        .is_some_and(|rest| rest.starts_with([' ', '.', '=']))
                })
            })
            .collect()
    };
    let mut order: Vec<&'static str> = Vec::new();
    while order.len() < CRATES.len() {
        let mut ready: Vec<&'static str> = CRATES
            .into_iter()
            .filter(|c| !order.contains(c) && needs(c).iter().all(|n| order.contains(n)))
            .collect();
        ready.sort_unstable();
        order.push(
            *ready
                .first()
                .expect("the crates' dependencies form no circle"),
        );
    }
    order
}

// spec: SFX-258
#[test]
fn the_release_workflow_publishes_in_dependency_order_without_a_secret() {
    let text = read(&root().join(".github/workflows/release.yml"));
    // A pushed tag `v*`, nothing else; each tag a group of its own, nothing cancelled, so
    // no release is lost to another tag's.
    assert_eq!(
        triggers(&text),
        [("push".to_string(), vec!["tags: [\"v*\"]".to_string()])]
    );
    assert!(text.contains(
        "\nconcurrency:\n  group: release-${{ github.ref_name }}\n  cancel-in-progress: false\n"
    ));

    let all = jobs(&text);
    let ids: Vec<&str> = all.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["verify", "package", "publish", "github-release"]);
    let (verify, package, publish, release) = (&all[0].1, &all[1].1, &all[2].1, &all[3].1);
    assert_eq!(job_value(verify, "needs"), None);
    assert_eq!(job_value(package, "needs"), Some("verify"));
    assert_eq!(job_value(publish, "needs"), Some("package"));
    // Amended 2026-11-29: the release needs the packages and the publication, and its own
    // condition lets it go on where the publication was skipped
    // (`nothing_reaches_crates_io_unless_the_repository_says_so`).
    assert_eq!(job_value(release, "needs"), Some("[package, publish]"));
    // Only the publication runs in the protected environment.
    assert_eq!(job_value(publish, "environment"), Some("release"));
    assert_eq!(text.matches("environment:").count(), 1);

    // The build is a job of its own, with the read-only token and nothing else: it runs
    // the dependencies' build scripts and procedural macros.
    assert!(job_permissions(package).is_empty());
    assert_eq!(job_value(package, "environment"), None);
    let built: Vec<String> = run_scripts(package)
        .iter()
        .filter(|script| !script.contains("apt-get"))
        .cloned()
        .collect();
    assert_eq!(built, ["cargo package --workspace --locked"]);
    // The job with the identity compiles nothing: its one cargo command uploads what the
    // job before it built, without building it again.
    assert!(
        job_permissions(publish)
            .iter()
            .any(|(permission, _)| permission == "id-token: write")
    );
    let scripts = run_scripts(publish).join("\n");
    let commands = resolving_cargo_commands(&scripts);
    assert_eq!(
        commands,
        [(
            "cargo publish -p \"$crate\" --locked --no-verify",
            "publish"
        )]
    );
    assert!(!scripts.contains("apt-get") && !scripts.contains("cargo package"));

    in_order(
        "release.yml's verify",
        verify,
        &[
            "          fetch-depth: 0\n",
            "version=\"${GITHUB_REF_NAME#v}\"\n",
            "if ! git merge-base --is-ancestor HEAD origin/main; then\n",
            "exit 1\n",
            "workspace=$(sed -n 's/^version = \"\\(.*\\)\"$/\\1/p' Cargo.toml)\n",
            "if [ \"$workspace\" != \"$version\" ]; then\n",
            "exit 1\n",
            "if ! grep -q \"^## \\[$version\\]\" CHANGELOG.md; then\n",
            "exit 1\n",
        ],
    );
    // The sed finds the workspace's version, and only that.
    let manifest = read(&root().join("Cargo.toml"));
    let versions: Vec<&str> = manifest
        .lines()
        .filter(|l| l.starts_with("version = \"") && l.ends_with('"'))
        .collect();
    assert_eq!(versions.len(), 1);
    assert_eq!(
        versions[0],
        format!("version = {}", value(&manifest, "version").unwrap())
    );

    // The crates in the order of their dependencies, as the manifests have them.
    let order = dependency_order();
    assert_eq!(
        order,
        [
            "simple_effects",
            "bevy_simple_effects",
            "simple_effects_editor"
        ]
    );
    let listed = between(publish, "          for crate in ", "; do\n");
    assert_eq!(listed.split(' ').collect::<Vec<_>>(), order);
    in_order(
        "release.yml's publish",
        publish,
        &[
            "        id: todo\n",
            "version=\"${GITHUB_REF_NAME#v}\"\n",
            // The index's file of a crate: its first two letters, the next two, its name.
            "path=\"$(printf '%s' \"$crate\" | cut -c1-2)/$(printf '%s' \"$crate\" | cut -c3-4)/$crate\"\n",
            "status=$(curl -sS -o index.txt -w '%{http_code}' \"https://index.crates.io/$path\")\n",
            // There already; to publish (a crate without that version, or no such crate);
            // any other answer ends the release.
            "if [ \"$status\" = 200 ] && grep -qF \"\\\"vers\\\":\\\"$version\\\"\" index.txt; then\n",
            "elif [ \"$status\" = 200 ] || [ \"$status\" = 404 ]; then\n",
            "todo=\"$todo $crate\"\n",
            "else\n",
            "echo \"::error::index.crates.io answered $status for $crate\"\n",
            "exit 1\n",
            "echo \"crates=${todo# }\" >> \"$GITHUB_OUTPUT\"\n",
            // The token only when something is left to publish.
            "uses: rust-lang/crates-io-auth-action@",
            "        id: auth\n",
            "        if: steps.todo.outputs.crates != ''\n",
            "        if: steps.todo.outputs.crates != ''\n",
            "          CARGO_REGISTRY_TOKEN: ${{ steps.auth.outputs.token }}\n",
            "          CRATES: ${{ steps.todo.outputs.crates }}\n",
            "          for crate in $CRATES; do\n",
            "            cargo publish -p \"$crate\" --locked --no-verify\n",
        ],
    );
    in_order(
        "release.yml's github-release",
        release,
        &[
            "          GH_TOKEN: ${{ github.token }}\n",
            "          GH_REPO: ${{ github.repository }}\n",
            "version=\"${GITHUB_REF_NAME#v}\"\n",
            "awk -v head=\"## [$version]\" 'index($0, head) == 1 { on = 1; next } on && /^## \\[/ { exit } on { print }' CHANGELOG.md > notes.md\n",
            "if ! [ -s notes.md ]; then\n",
            "exit 1\n",
            "if gh release view \"$GITHUB_REF_NAME\" > /dev/null 2>&1; then\n",
            "gh release create \"$GITHUB_REF_NAME\" --verify-tag --title \"$GITHUB_REF_NAME\" --notes-file notes.md\n",
        ],
    );

    // No secret, no cache, no expression in a script (SFX-253 holds the last for all).
    assert!(!text.contains("secrets."), "release.yml names no secret");
    assert!(!text.contains("rust-cache") && !text.contains("actions/cache"));
    let expressions: Vec<&str> = text
        .lines()
        .filter(|l| l.contains("${{"))
        .map(str::trim)
        .collect();
    assert_eq!(
        expressions,
        [
            "group: release-${{ github.ref_name }}",
            "CARGO_REGISTRY_TOKEN: ${{ steps.auth.outputs.token }}",
            "CRATES: ${{ steps.todo.outputs.crates }}",
            "if: ${{ !cancelled() && needs.package.result == 'success' && (needs.publish.result == 'success' || needs.publish.result == 'skipped') }}",
            "GH_TOKEN: ${{ github.token }}",
            "GH_REPO: ${{ github.repository }}",
        ]
    );
}

/// The names of a manifest's dependencies: the keys of its `[dependencies]` section.
fn dependencies(manifest: &str) -> Vec<&str> {
    between(manifest, "\n[dependencies]\n", "\n[")
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| l.split([' ', '.', '=']).next().unwrap())
        .collect()
}

// spec: SFX-253
#[test]
fn what_contributing_says_of_dependencies_and_platforms_is_what_the_crates_hold() {
    let text = read(&root().join("CONTRIBUTING.md"));
    let said = unwrapped(section(&text, "## What does not go in"));
    let manifest = |name: &str| read(&root().join("crates").join(name).join("Cargo.toml"));

    // Dependencies: Bevy's own concepts; Avian behind an optional feature; egui in the
    // editor alone.
    assert!(said.contains(
        "The library uses Bevy's own concepts; Avian only behind the optional `avian` feature, \
         for particles as physics bodies and obstacles; egui in the editor and nowhere else."
    ));
    let (core, adapter, editor) = (
        manifest("simple_effects"),
        manifest("bevy_simple_effects"),
        manifest("simple_effects_editor"),
    );
    // The core has no engine at all.
    assert_eq!(dependencies(&core), ["glam", "serde", "ron"]);
    // The adapter: the core, Bevy, and Avian as an option that is off unless asked for.
    assert_eq!(
        dependencies(&adapter),
        ["simple_effects", "bevy", "avian3d"]
    );
    let avian = adapter
        .lines()
        .find(|l| l.starts_with("avian3d = "))
        .expect("the adapter's avian3d");
    assert!(avian.ends_with("optional = true }"), "{avian}");
    assert_eq!(value(&adapter, "avian"), Some("[\"dep:avian3d\"]"));
    assert_eq!(value(&adapter, "default"), Some("[]"));
    // The editor: its `avian` is the adapter's, on by default; egui is its own.
    assert_eq!(
        value(&editor, "avian"),
        Some("[\"bevy_simple_effects/avian\"]")
    );
    assert_eq!(value(&editor, "default"), Some("[\"avian\"]"));
    assert!(dependencies(&editor).contains(&"bevy_egui"));
    assert!(!dependencies(&editor).contains(&"avian3d"));
    // No other manifest names egui or Avian as a dependency.
    let workspace = read(&root().join("Cargo.toml"));
    for (name, text) in [
        ("the workspace", &workspace),
        ("simple_effects", &core),
        ("bevy_simple_effects", &adapter),
    ] {
        assert!(
            !text
                .lines()
                .any(|l| l.starts_with("bevy_egui") || l.starts_with("egui")),
            "{name} depends on egui"
        );
    }
    for (name, text) in [("the workspace", &workspace), ("simple_effects", &core)] {
        assert!(
            !text.lines().any(|l| l.starts_with("avian")),
            "{name} depends on Avian"
        );
    }

    // Platforms: the crates' sources hold nothing for one platform only.
    assert!(said.contains(
        "no platform-specific code in the three crates (the repository's scripts are bash and \
         Python, and the tests that run them are Unix-only)"
    ));
    let mut sources = Vec::new();
    for name in CRATES {
        files_under(
            &root().join("crates").join(name).join("src"),
            &[".rs"],
            &mut sources,
        );
    }
    assert!(sources.len() > 60, "{} source files", sources.len());
    for file in sources {
        for line in read(&file).lines() {
            for platform in [
                "target_os",
                "target_family",
                "target_arch",
                "cfg(windows",
                "cfg(unix",
                "cfg!(windows",
                "cfg!(unix",
                "(not(windows",
                "(not(unix",
            ] {
                assert!(
                    !line.contains(platform),
                    "{}: `{platform}` in `{}`",
                    file.display(),
                    line.trim()
                );
            }
        }
    }
    // The scripts are bash and Python.
    for script in folder(&root().join("scripts")) {
        let first = read(&root().join("scripts").join(&script));
        let first = first.lines().next().unwrap_or_default();
        if script.ends_with(".sh") {
            assert_eq!(first, "#!/usr/bin/env bash", "{script}");
        } else {
            assert!(script.ends_with(".py"), "{script}");
            assert_eq!(first, "#!/usr/bin/env python3", "{script}");
        }
    }
}

// spec: SFX-253
#[test]
fn what_is_copied_stays_out_and_inspiration_is_welcome_wherever_the_rule_stands() {
    // The rule, in the contributors' file.
    let contributing = read(&root().join("CONTRIBUTING.md"));
    let said = unwrapped(section(&contributing, "## What does not go in"));
    assert!(said.contains(
        "**No copied third-party content.** Nothing is copied from a game's files or from \
         another library's assets or sources: no textures, meshes, effect definitions or data \
         tables, no code or text taken over. Inspiration is welcome and expected: how an \
         effect looks in a game, a technique from a book, a paper or a talk, how another \
         engine solves a problem. Build it anew and say where the idea came from (a preset's \
         `provenance`, a rule's `Source:` line). Keep reference material of your own under \
         `local/`, which is ignored."
    ));
    // And in a sentence each where else it stands.
    for (file, sentence) in [
        (
            ".github/PULL_REQUEST_TEMPLATE.md",
            "- [ ] No copied third-party content: nothing copied from a game's files or from \
             another library's assets or sources",
        ),
        (
            "docs/guide/src/determinism.md",
            "- **No copied third-party content.** Nothing is copied from a game's files or from \
             another library's assets or sources. Inspiration is welcome",
        ),
        ("AGENTS.md", "no copied third-party content in git"),
        ("README.md", "what stays out (copied third-party content,"),
        (
            ".claude/skills/effect-live-session/SKILL.md",
            "- **No copied third-party content**: nothing copied from a game's files or from \
             another library's assets or sources goes into a committed effect, test or doc. \
             Inspiration is welcome",
        ),
    ] {
        assert!(
            unwrapped(&read(&root().join(file))).contains(&unwrapped(sentence)),
            "{file}: {sentence}"
        );
    }
    // A preset says where it came from, and a rule can.
    for def in preset_defs() {
        assert!(!def.provenance.trim().is_empty(), "{}", def.name);
    }
    assert!(read(&root().join("docs/spec.md")).contains("\n- **Source:** "));

    // The old wording is gone, and nothing calls the decompilation public domain: in every
    // Markdown file but the spec (which quotes the old rule where it amends it), CLAUDE.md
    // and the records, and in .gitignore.
    let kept = [
        "docs/spec.md",
        "docs/HISTORY.md",
        "docs/STATUS.md",
        "CLAUDE.md",
    ];
    let mut files = 0;
    for file in repository_files() {
        let name = file.to_string_lossy().replace('\\', "/");
        if !(name.ends_with(".md") || name.ends_with(".gitignore"))
            || kept.iter().any(|k| name.ends_with(k))
        {
            continue;
        }
        files += 1;
        let text = unwrapped(&read(&file)).to_lowercase();
        for old in [
            "third-party data",
            "no numbers, no names",
            "public-domain",
            "public domain",
        ] {
            assert!(!text.contains(old), "{name} still says `{old}`");
        }
    }
    assert!(files > 35, "{files} files");
    // The citations into the decompilation are said to be for information.
    let guide = unwrapped(&read(&guide_src().join("determinism.md")));
    assert!(guide.contains(
        "Those point into the Freelancer decompilation the library was modelled on. They are \
         there for information only."
    ));
}

// spec: SFX-258
#[test]
fn nothing_reaches_crates_io_unless_the_repository_says_so() {
    let text = read(&root().join(".github/workflows/release.yml"));
    let all = jobs(&text);
    let job = |id: &str| -> &str {
        all.iter()
            .find(|(job, _)| job == id)
            .map(|(_, block)| block.as_str())
            .unwrap_or_else(|| panic!("release.yml's job {id}"))
    };
    let code = |text: &str| -> Vec<String> {
        text.lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .map(str::to_string)
            .collect()
    };
    // The publication is decided by a repository variable, where the job is decided: a
    // variable that is not set reads as an empty string, so the job is skipped.
    let publish = job("publish");
    assert_eq!(
        job_value(publish, "if"),
        Some("vars.PUBLISH_TO_CRATES_IO == 'true'")
    );
    // The variable is read there and nowhere else (no script reads it: SFX-253 holds that
    // no script holds an expression).
    let reads: Vec<String> = code(&text)
        .into_iter()
        .filter(|l| l.contains("vars.") || l.contains("PUBLISH_TO_CRATES_IO"))
        .collect();
    assert_eq!(reads, ["    if: vars.PUBLISH_TO_CRATES_IO == 'true'"]);
    // Everything that can reach crates.io stands in that job: the environment, the
    // identity, the token's action and variable, the index and the upload.
    for part in [
        "environment: release",
        "id-token: write",
        "rust-lang/crates-io-auth-action@",
        "CARGO_REGISTRY_TOKEN",
        "cargo publish",
        "crates.io",
    ] {
        let everywhere = code(&text).iter().filter(|l| l.contains(part)).count();
        let in_publish = code(publish).iter().filter(|l| l.contains(part)).count();
        assert!(in_publish >= 1, "release.yml's publish: {part}");
        assert_eq!(everywhere, in_publish, "`{part}` outside the job publish");
    }
    // The other jobs run for every tag: none of them has a condition of the repository's.
    for id in ["verify", "package"] {
        assert_eq!(job_value(job(id), "if"), None, "{id}");
    }

    // The release does not depend on the publication having run. GitHub skips a job that
    // needs a skipped job unless its own condition lets it go on: the packages were built,
    // and the publication succeeded or was skipped; not one that failed or was cancelled.
    let release = job("github-release");
    assert_eq!(job_value(release, "needs"), Some("[package, publish]"));
    assert_eq!(
        job_value(release, "if"),
        Some(
            "${{ !cancelled() && needs.package.result == 'success' && \
             (needs.publish.result == 'success' || needs.publish.result == 'skipped') }}"
        )
    );
    // And what comes before stays as strict: the packages need the tag to be a release of
    // main, so a tag that is none makes no release either.
    assert_eq!(job_value(job("package"), "needs"), Some("verify"));
    assert_eq!(job_value(publish, "needs"), Some("package"));
}

/// The one sentence of every text that says how to get the crates (SFX-199).
const NOT_ON_CRATES_IO: &str =
    "The crates are not on crates.io yet: take them from a release's tag.";

// spec: SFX-199
#[test]
fn the_texts_take_the_crates_from_the_tag_of_the_workspaces_version() {
    let workspace = read(&root().join("Cargo.toml"));
    let version = value(&workspace, "version").unwrap().trim_matches('"');
    assert!(is_exact_version(version), "{version}");
    let dependency =
        |name: &str| format!("{name} = {{ git = \"{REPOSITORY_URL}\", tag = \"v{version}\" }}");
    let install = format!(
        "cargo install --locked --git {REPOSITORY_URL} --tag v{version} simple_effects_editor"
    );
    // The texts that say how to get the crates: each says that they are not on crates.io,
    // and has its lines, each a line of its own.
    let adapter = dependency("bevy_simple_effects");
    for (file, lines) in [
        ("README.md", vec![&adapter, &install]),
        (
            "crates/simple_effects/README.md",
            vec![&dependency("simple_effects")],
        ),
        ("crates/bevy_simple_effects/README.md", vec![&adapter]),
        (
            "crates/simple_effects_editor/README.md",
            vec![&dependency("simple_effects_editor"), &install],
        ),
        ("docs/guide/src/getting-started.md", vec![&adapter]),
        ("docs/guide/src/agents.md", vec![&install]),
        ("crates/simple_effects_editor/AGENTS.md", vec![&install]),
        ("AGENTS.md", vec![&install]),
        (
            ".claude/skills/effect-live-session/SKILL.md",
            vec![&install],
        ),
    ] {
        let text = read(&root().join(file));
        assert!(
            unwrapped(&text).contains(NOT_ON_CRATES_IO),
            "{file} does not say: {NOT_ON_CRATES_IO}"
        );
        for line in lines {
            assert!(
                text.lines().any(|l| l == line),
                "{file} has no line `{line}`"
            );
        }
    }
    // The site's front page shows the guide's block (SFX-252 holds that it is the guide's).
    let page = read(&root().join("site/index.html"));
    assert!(page.contains(&adapter), "site/index.html: {adapter}");
    // The compatibility tables name the version.
    for name in ["bevy_simple_effects", "simple_effects_editor"] {
        let readme = read(&root().join("crates").join(name).join("README.md"));
        assert!(
            readme.contains(&format!("\n| {version} | 0.20 (")),
            "{name}'s compatibility table names {version}"
        );
    }

    // Nowhere else is another form: no line of a Markdown or HTML file names the
    // repository as a git dependency without that tag, installs the editor with cargo
    // otherwise, or gives a crate as a dependency from the registry. (The spec writes
    // VERSION; the history and the status are records.)
    let records = ["docs/spec.md", "docs/HISTORY.md", "docs/STATUS.md"];
    let (mut files, mut git_lines, mut install_lines) = (0, 0, 0);
    for file in repository_files() {
        let name = file.to_string_lossy().replace('\\', "/");
        if !(name.ends_with(".md") || name.ends_with(".html"))
            || records.iter().any(|record| name.ends_with(record))
        {
            continue;
        }
        files += 1;
        for line in read(&file).lines() {
            if line.contains(&format!("git = \"{REPOSITORY_URL}\"")) {
                assert!(
                    line.contains(&format!("\", tag = \"v{version}\"")),
                    "{name}: a git dependency without the tag v{version}: {line}"
                );
                git_lines += 1;
            }
            if line.contains("cargo install") && line.contains("simple_effects_editor") {
                assert_eq!(line.trim(), install, "{name}");
                install_lines += 1;
            }
            for crate_name in CRATES {
                assert!(
                    !line.trim_start().starts_with(&format!("{crate_name} = \"")),
                    "{name}: {crate_name} as a dependency from the registry: {line}"
                );
                assert!(
                    !(line.contains("cargo add") && line.contains(crate_name))
                        || line.contains("--git"),
                    "{name}: {line}"
                );
            }
        }
    }
    assert!(files > 100, "{files} Markdown and HTML files");
    assert_eq!((git_lines, install_lines), (7, 6));
}

/// The names GitHub reports for the jobs that run for a pull request: `ci.yml`'s and
/// `codeql.yml`'s, in the workflows' order.
fn pull_request_checks() -> Vec<String> {
    let mut names = Vec::new();
    for workflow in ["ci.yml", "codeql.yml"] {
        let text = read(&root().join(".github/workflows").join(workflow));
        assert!(triggers(&text).iter().any(|(on, _)| on == "pull_request"));
        for (id, block) in jobs(&text) {
            names.extend(job_names(&id, &block));
        }
    }
    names
}

/// A ruleset's rule of a type; its parameters where it has them.
fn rule<'a>(ruleset: &'a Json, kind: &str) -> Option<&'a Json> {
    ruleset
        .get("rules")
        .list()
        .iter()
        .find(|r| r.get("type").text() == kind)
}

// spec: SFX-254
#[test]
fn the_rulesets_require_exactly_the_jobs_the_workflows_report() {
    let checks = pull_request_checks();
    assert_eq!(
        checks,
        [
            "fmt, clippy, test layout, spec coverage, site, docs",
            "test (ubuntu-26.04)",
            "test (macos-26)",
            "test (windows-2025)",
            "dependencies (lowest-bevy)",
            "dependencies (newest)",
            "the declared rust-version",
            "packages as crates.io gets them",
            "cargo-deny",
            "workflow linters",
            "duplicate tests",
            "main receives releases only",
            "analyze (actions)",
            "analyze (rust)",
        ]
    );
    // No two jobs report the same name: a required check would be ambiguous.
    let mut unique = checks.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), checks.len());
    // No other workflow runs for a pull request.
    for (name, text) in workflows() {
        let for_pull_requests = triggers(&text).iter().any(|(on, _)| on == "pull_request");
        assert_eq!(
            for_pull_requests,
            name == "ci.yml" || name == "codeql.yml",
            "{name}"
        );
    }

    for file in ["rulesets/main.json", "rulesets/develop-pull-requests.json"] {
        let ruleset = payload(file);
        let required = rule(&ruleset, "required_status_checks")
            .unwrap_or_else(|| panic!("{file}: required_status_checks"))
            .get("parameters");
        let contexts: Vec<&str> = required
            .get("required_status_checks")
            .list()
            .iter()
            .map(|check| {
                assert_eq!(check.keys(), ["context", "integration_id"], "{file}");
                // From GitHub Actions, not any app that reports the name.
                assert_eq!(check.get("integration_id"), &Json::Number(ACTIONS_APP));
                check.get("context").text()
            })
            .collect();
        assert_eq!(contexts, checks, "{file}");
        assert_eq!(
            required.get("strict_required_status_checks_policy"),
            &Json::Bool(false)
        );
        assert_eq!(required.get("do_not_enforce_on_create"), &Json::Bool(false));
    }
    assert_eq!(
        job_names(
            "a",
            "  a:\n    name: x (${{ matrix.k }})\n    strategy:\n      matrix:\n        k: [1, two]\n"
        ),
        ["x (1)", "x (two)"]
    );
    assert_eq!(job_names("a", "  a:\n    runs-on: b\n"), ["a"]);
}

/// The actions a workflow uses, as `owner/repo`.
fn actions_used() -> Vec<String> {
    let mut used = Vec::new();
    for (_, text) in workflows() {
        for line in text.lines() {
            let Some(action) = line
                .trim_start()
                .trim_start_matches("- ")
                .strip_prefix("uses: ")
            else {
                continue;
            };
            let action = action.split_once('@').expect("a pinned action").0;
            let mut parts = action.split('/');
            let name = format!("{}/{}", parts.next().unwrap(), parts.next().unwrap());
            if !used.contains(&name) {
                used.push(name);
            }
        }
    }
    used.sort();
    used
}

// spec: SFX-254
#[test]
fn the_payloads_are_the_settings_the_rule_names() {
    // The files, and no other.
    assert_eq!(
        folder(&root().join(".github/rulesets")),
        [
            "develop-pull-requests.json",
            "develop.json",
            "main.json",
            "tags-creation.json",
            "tags.json",
        ]
    );
    assert_eq!(
        folder(&root().join(".github/settings")),
        [
            "actions-fork-approval.json",
            "actions-permissions.json",
            "actions-selected.json",
            "actions-workflow.json",
            "environment-github-pages-policy.json",
            "environment-github-pages.json",
            "environment-release-policy.json",
            "environment-release-tag-policy.json",
            "environment-release-tag.json",
            "environment-release.json",
            "pages.json",
            "repository.json",
            "security.json",
        ]
    );

    // The rulesets: each named as its file, active, for one ref, with its rules and who
    // bypasses them.
    let admin = Json::parse(
        "[{\"actor_id\": 5, \"actor_type\": \"RepositoryRole\", \"bypass_mode\": \"always\"}]",
    );
    assert_eq!(admin.list()[0].get("actor_id"), &Json::Number(ADMIN_ROLE));
    // Amended with REL8: a release's tag is pushed with a deploy key (SFX-349).
    let admin_and_deploy_key = Json::parse(
        "[{\"actor_id\": 5, \"actor_type\": \"RepositoryRole\", \"bypass_mode\": \"always\"}, \
         {\"actor_id\": null, \"actor_type\": \"DeployKey\", \"bypass_mode\": \"always\"}]",
    );
    let nobody = Json::List(Vec::new());
    for (name, target, reference, rules, bypass) in [
        (
            "main",
            "branch",
            "refs/heads/main",
            vec![
                "deletion",
                "non_fast_forward",
                "pull_request",
                "required_status_checks",
            ],
            &nobody,
        ),
        (
            "develop",
            "branch",
            "refs/heads/develop",
            vec!["deletion", "non_fast_forward"],
            &nobody,
        ),
        (
            "develop-pull-requests",
            "branch",
            "refs/heads/develop",
            vec!["pull_request", "required_status_checks"],
            &admin,
        ),
        (
            "tags",
            "tag",
            "refs/tags/v*",
            vec!["deletion", "non_fast_forward", "update"],
            &nobody,
        ),
        (
            "tags-creation",
            "tag",
            "refs/tags/v*",
            vec!["creation"],
            &admin_and_deploy_key,
        ),
    ] {
        let ruleset = payload(&format!("rulesets/{name}.json"));
        assert_eq!(
            ruleset.keys(),
            [
                "name",
                "target",
                "enforcement",
                "bypass_actors",
                "conditions",
                "rules"
            ],
            "{name}"
        );
        assert_eq!(ruleset.get("name").text(), name);
        assert_eq!(ruleset.get("target").text(), target, "{name}");
        assert_eq!(ruleset.get("enforcement").text(), "active", "{name}");
        assert_eq!(ruleset.get("bypass_actors"), bypass, "{name}");
        let refs = ruleset.get("conditions").get("ref_name");
        assert_eq!(refs.get("include").texts(), [reference], "{name}");
        assert!(refs.get("exclude").list().is_empty(), "{name}");
        let kinds: Vec<&str> = ruleset
            .get("rules")
            .list()
            .iter()
            .map(|r| r.get("type").text())
            .collect();
        assert_eq!(kinds, rules, "{name}");
        // A pull request, with no approval asked for: there is one maintainer.
        if let Some(pulls) = rule(&ruleset, "pull_request") {
            let parameters = pulls.get("parameters");
            assert_eq!(
                parameters.get("required_approving_review_count"),
                &Json::Number(0.0),
                "{name}"
            );
            for off in [
                "dismiss_stale_reviews_on_push",
                "require_code_owner_review",
                "require_last_push_approval",
                "required_review_thread_resolution",
            ] {
                assert_eq!(parameters.get(off), &Json::Bool(false), "{name}: {off}");
            }
            // main takes merge commits only; develop whatever the repository allows.
            let methods = parameters.find("allowed_merge_methods").map(Json::texts);
            assert_eq!(methods, (name == "main").then(|| vec!["merge"]), "{name}");
        }
    }

    // The repository, security, Actions, Pages and the environments.
    let settings = |file: &str| payload(&format!("settings/{file}.json"));
    assert_eq!(
        settings("repository"),
        Json::parse(
            "{\"default_branch\": \"develop\", \"allow_merge_commit\": true, \
             \"allow_squash_merge\": true, \"allow_rebase_merge\": true, \
             \"allow_auto_merge\": false, \"delete_branch_on_merge\": true}"
        )
    );
    assert_eq!(
        settings("security"),
        Json::parse(
            "{\"security_and_analysis\": {\"secret_scanning\": {\"status\": \"enabled\"}, \
             \"secret_scanning_push_protection\": {\"status\": \"enabled\"}}}"
        )
    );
    assert_eq!(
        settings("actions-permissions"),
        Json::parse(
            "{\"enabled\": true, \"allowed_actions\": \"selected\", \
             \"sha_pinning_required\": true}"
        )
    );
    assert_eq!(
        settings("actions-workflow"),
        Json::parse(
            "{\"default_workflow_permissions\": \"read\", \
             \"can_approve_pull_request_reviews\": false}"
        )
    );
    assert_eq!(
        settings("actions-fork-approval"),
        Json::parse("{\"approval_policy\": \"all_external_contributors\"}")
    );
    assert_eq!(
        settings("pages"),
        Json::parse("{\"build_type\": \"workflow\"}")
    );
    let patterns = Json::parse(
        "{\"deployment_branch_policy\": {\"protected_branches\": false, \
         \"custom_branch_policies\": true}}",
    );
    assert_eq!(settings("environment-github-pages"), patterns);
    assert_eq!(
        settings("environment-github-pages-policy"),
        Json::parse("{\"name\": \"main\", \"type\": \"branch\"}")
    );
    // The key that tags a release is main's alone (SFX-349).
    assert_eq!(settings("environment-release-tag"), patterns);
    assert_eq!(
        settings("environment-release-tag-policy"),
        Json::parse("{\"name\": \"main\", \"type\": \"branch\"}")
    );
    assert_eq!(
        settings("environment-release-policy"),
        Json::parse("{\"name\": \"v*\", \"type\": \"tag\"}")
    );
    // The maintainer approves a publication, their own included; the id is put in as the
    // file is sent.
    let release = settings("environment-release");
    assert_eq!(
        release.keys(),
        [
            "prevent_self_review",
            "reviewers",
            "deployment_branch_policy"
        ]
    );
    assert_eq!(release.get("prevent_self_review"), &Json::Bool(false));
    assert_eq!(
        release.get("reviewers"),
        &Json::parse("[{\"type\": \"User\", \"id\": \"MAINTAINER_ID\"}]")
    );
    assert_eq!(
        release.get("deployment_branch_policy"),
        patterns.get("deployment_branch_policy")
    );
    // The workflows name these environments, and the Pages workflow runs for main.
    let pages = read(&root().join(".github/workflows/pages.yml"));
    assert!(pages.contains("      name: github-pages\n"));
    let release = read(&root().join(".github/workflows/release.yml"));
    assert!(release.contains("    environment: release\n"));

    // The allowed actions: GitHub's own, and exactly the others the workflows use.
    let selected = settings("actions-selected");
    assert_eq!(
        selected.keys(),
        [
            "github_owned_allowed",
            "verified_allowed",
            "patterns_allowed"
        ]
    );
    assert_eq!(selected.get("github_owned_allowed"), &Json::Bool(true));
    assert_eq!(selected.get("verified_allowed"), &Json::Bool(false));
    let used = actions_used();
    assert!(used.len() >= 8, "{used:?}");
    let others: Vec<String> = used
        .iter()
        .filter(|a| !a.starts_with("actions/") && !a.starts_with("github/"))
        .map(|a| format!("{a}@*"))
        .collect();
    assert_eq!(selected.get("patterns_allowed").texts(), others);
    assert_eq!(others.len(), 4);

    // The reader, by hand.
    assert_eq!(
        Json::parse(" {\"a\": [1, -2.5, true, null, \"b\\\"c\"], \"d\": {}} "),
        Json::Map(vec![
            (
                "a".to_string(),
                Json::List(vec![
                    Json::Number(1.0),
                    Json::Number(-2.5),
                    Json::Bool(true),
                    Json::Null,
                    Json::Text("b\"c".to_string()),
                ])
            ),
            ("d".to_string(), Json::Map(Vec::new())),
        ])
    );
}

/// Where a program of the path is.
#[cfg(unix)]
fn on_path(program: &str) -> Option<PathBuf> {
    std::env::var("PATH")
        .unwrap_or_default()
        .split(':')
        .map(|dir| Path::new(dir).join(program))
        .find(|file| file.is_file())
}

/// The shells the settings script is run with: the path's `bash`, and `/bin/bash` where
/// that is version 3.2, as on macOS (the oldest bash the script is written for).
#[cfg(unix)]
fn shells() -> Vec<String> {
    let mut shells = vec!["bash".to_string()];
    let old = std::process::Command::new("/bin/bash")
        .arg("--version")
        .output();
    if old.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("version 3.2")) {
        shells.push("/bin/bash".to_string());
    }
    shells
}

/// A fresh directory for one run of a script under the tests' temporary directory.
#[cfg(unix)]
fn run_dir(name: &str) -> PathBuf {
    static RUNS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}-{run}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A program for a test's path: a shell script that can be run.
#[cfg(unix)]
fn stand_in(dir: &Path, name: &str, script: &str) {
    use std::os::unix::fs::PermissionsExt;
    let file = dir.join(name);
    std::fs::write(&file, script).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// What a run of the settings script gave.
#[cfg(unix)]
struct Run {
    status: i32,
    /// What it printed, standard output and then standard error.
    printed: String,
    /// The stand-in's calls: each call's arguments on a line.
    calls: Vec<String>,
}

#[cfg(unix)]
impl Run {
    /// The requests that are no reads, as the dry run prints them: `METHOD PATH < FILE`.
    fn sent(&self) -> Vec<String> {
        self.calls
            .iter()
            .filter(|c| c.starts_with("api ") && method(c) != "GET")
            .map(|c| {
                let rest = after(c, "2022-11-28 ");
                let (path, file) = rest.split_once(" --input ").unwrap_or((rest, ""));
                // The one payload sent from a copy: the maintainer's id in the
                // placeholder's place.
                let file = if file.ends_with("/environment-release.json") {
                    ".github/settings/environment-release.json (MAINTAINER_ID: the id of owner, 4242)"
                } else {
                    file
                };
                let body = if file.is_empty() {
                    String::new()
                } else {
                    format!(" < {file}")
                };
                format!("{} {path}{body}", method(c))
            })
            .collect()
    }

    /// What the run said it would send.
    fn would(&self) -> Vec<&str> {
        self.printed
            .lines()
            .filter_map(|l| l.strip_prefix("would send: "))
            .collect()
    }
}

/// A public repository with both branches, as the stand-in answers: what `--apply` asks
/// for before it sends anything.
#[cfg(unix)]
const READY: &str = "--jq .visibility|0|public\n\
                     /branches/develop --jq .name|0|develop\n\
                     /branches/main --jq .name|0|main\n\
                      users/|0|4242\n";

/// The settings script run by `shell` with a stand-in for `gh` first on the path. The
/// stand-in records its calls and answers from `answers`, a table of lines
/// `PART|STATUS|ANSWER`: the first line whose `PART` is in the call's arguments decides.
/// Status `0` prints the answer; `jq` runs the call's `--jq` filter over the file the answer
/// names (the real `jq`, for the one filter that decides something); any other status is a
/// refusal with that HTTP status, as gh words one. A read no line answers is a 404, anything
/// else succeeds, and `gh auth status` says "signed in".
#[cfg(unix)]
fn settings_script(shell: &str, arguments: &[&str], answers: &str) -> Run {
    let dir = run_dir("github-settings");
    let log = dir.join("calls.txt");
    std::fs::write(&log, "").unwrap();
    let table = dir.join("answers.txt");
    std::fs::write(&table, answers).unwrap();
    stand_in(
        &dir,
        "gh",
        "#!/bin/sh\n\
         printf '%s\\n' \"$(printf '%s' \"$*\" | tr '\\n' ' ')\" >> \"$GH_CALLS\"\n\
         while IFS='|' read -r part status answer; do\n\
         case \"$*\" in\n\
         *\"$part\"*)\n\
         case \"$status\" in\n\
         0) printf '%b\\n' \"$answer\"; exit 0 ;;\n\
         jq) for filter; do :; done; jq -r \"$filter\" \"$answer\"; exit $? ;;\n\
         *) echo \"gh: $answer (HTTP $status)\" >&2; exit 1 ;;\n\
         esac ;;\n\
         esac\n\
         done < \"$GH_ANSWERS\"\n\
         case \"$*\" in\n\
         'auth status'*) exit 0 ;;\n\
         *'--method GET'*) echo 'gh: Not Found (HTTP 404)' >&2; exit 1 ;;\n\
         esac\n\
         exit 0\n",
    );
    let path = format!(
        "{}:{}",
        dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let output = std::process::Command::new(shell)
        .arg(root().join("scripts/github-settings.sh"))
        .args(arguments)
        .env("PATH", path)
        .env("GH_CALLS", &log)
        .env("GH_ANSWERS", &table)
        .output()
        .unwrap_or_else(|e| panic!("{shell} runs the script: {e}"));
    let calls = read(&log).lines().map(str::to_string).collect();
    let printed = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    std::fs::remove_dir_all(&dir).unwrap();
    Run {
        status: output.status.code().unwrap_or(-1),
        printed,
        calls,
    }
}

/// A call's method: what follows `--method`.
#[cfg(unix)]
fn method(call: &str) -> &str {
    between(call, "api --method ", " ")
}

// spec: SFX-254
#[cfg(unix)]
#[test]
fn the_settings_script_changes_nothing_unless_it_is_told_to_apply() {
    let shells = shells();
    for shell in &shells {
        // A dry run: reads only, and it says what it would send.
        let dry = settings_script(shell, &["owner/repo"], READY);
        assert_eq!(dry.status, 0, "{shell}: {}", dry.printed);
        let reads = dry.calls.iter().filter(|c| c.starts_with("api ")).count();
        assert!(reads >= 17, "{shell}: {:?}", dry.calls);
        assert_eq!(dry.calls[0], "auth status");
        for call in &dry.calls[1..] {
            assert_eq!(method(call), "GET", "a dry run only reads: {call}");
            assert!(!call.contains("--input"), "{call}");
        }
        assert!(dry.printed.contains("a dry run: nothing is changed"));
        assert!(dry.printed.ends_with("nothing was changed.\n"));
        assert_eq!(dry.would().len(), 21, "{:#?}", dry.would());
        assert!(!dry.printed.contains("sending:"));
        assert!(dry.sent().is_empty());

        // Anything but OWNER/REPO and --apply: refused before gh is called.
        for arguments in [
            vec![],
            vec!["--apply"],
            vec!["owner"],
            vec!["owner/repo", "--aply"],
            vec!["owner/repo", "other/repo"],
            vec!["owner/repo/more", "--apply"],
            vec!["owner/re po", "--apply"],
            vec!["-h"],
        ] {
            let refused = settings_script(shell, &arguments, READY);
            assert_eq!(refused.status, 2, "{arguments:?}: {}", refused.printed);
            assert!(
                refused.calls.is_empty(),
                "{arguments:?}: {:?}",
                refused.calls
            );
        }

        // With --apply every request the dry run named is sent, in its order, and nothing
        // else.
        let applied = settings_script(shell, &["owner/repo", "--apply"], READY);
        assert_eq!(applied.status, 0, "{shell}: {}", applied.printed);
        let sent = applied.sent();
        assert_eq!(sent, dry.would(), "{shell}");
        assert!(applied.printed.contains("\napplied. "));
        // Every payload file is sent, each rulesets' file as a new ruleset.
        for dir in ["rulesets", "settings"] {
            for file in folder(&root().join(".github").join(dir)) {
                let sends = sent
                    .iter()
                    .filter(|s| s.contains(&format!(" < .github/{dir}/{file}")))
                    .count();
                assert_eq!(sends, 1, ".github/{dir}/{file}");
            }
        }
        assert_eq!(
            sent.iter()
                .filter(|s| s.starts_with("POST repos/owner/repo/rulesets < "))
                .count(),
            5
        );
        // Every request names the API's version.
        for call in applied.calls.iter().filter(|c| c.starts_with("api ")) {
            assert!(
                call.contains("-H X-GitHub-Api-Version: 2022-11-28 "),
                "{call}"
            );
        }
    }
    // Where this is macOS, the script ran with its bash 3.2 as well.
    if cfg!(target_os = "macos") {
        assert_eq!(shells, ["bash", "/bin/bash"]);
    }

    // The script's two doors: reads spell their method out, and everything else goes
    // through the function that returns unless --apply was given.
    let script = read(&root().join("scripts/github-settings.sh"));
    for line in script.lines().filter(|l| !l.trim_start().starts_with('#')) {
        assert_eq!(
            line.matches("gh api").count(),
            line.matches("gh api --method ").count(),
            "{line}"
        );
    }
    let now = between(&script, "\nnow() {\n", "\n}\n");
    assert!(now.contains("gh api --method GET \"${headers[@]}\" \"$@\" 2> \"$work/error\""));
    assert_eq!(now.matches("gh ").count(), 1);
    let change = between(&script, "\nchange() {\n", "\n}\n");
    in_order(
        "the script's change",
        change,
        &[
            "if [ \"$apply\" != 1 ]; then\n",
            "echo \"would send: ",
            "return 0\n",
            "fi\n",
            "gh api --method \"$method\"",
            "gh api --method \"$method\"",
        ],
    );
    let outside = script.replace(now, "").replace(change, "");
    let others: Vec<&str> = outside
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .map(str::trim)
        .filter(|l| l.contains("gh ") && !l.starts_with("echo "))
        .collect();
    assert_eq!(
        others,
        [
            "if ! command -v gh > /dev/null 2>&1; then",
            "if ! gh auth status > /dev/null 2>&1; then",
        ]
    );
    // Bash as macOS has it: nothing newer than 3.2 offers.
    for newer in ["declare -A", "mapfile", "readarray", "${!", "&>>", "|&"] {
        assert!(!script.contains(newer), "the script uses `{newer}`");
    }
}

// spec: SFX-254
#[cfg(unix)]
#[test]
fn the_settings_script_refuses_what_is_not_ready_and_stops_where_a_read_fails() {
    for shell in shells() {
        // Without gh: said, and nothing run. The path holds nothing but what the script
        // needs before it looks for gh.
        let dir = run_dir("github-settings-no-gh");
        std::os::unix::fs::symlink(on_path("dirname").expect("dirname"), dir.join("dirname"))
            .unwrap();
        let bash = if shell == "bash" {
            on_path("bash").expect("bash")
        } else {
            PathBuf::from(&shell)
        };
        let output = std::process::Command::new(bash)
            .arg(root().join("scripts/github-settings.sh"))
            .args(["owner/repo", "--apply"])
            .env("PATH", &dir)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(
            said.contains("not run: gh, GitHub's command line, is not installed"),
            "{said}"
        );
        std::fs::remove_dir_all(&dir).unwrap();

        // Not signed in: said, and no request made.
        let signed_out =
            settings_script(&shell, &["owner/repo"], "auth status|401|not logged in\n");
        assert_eq!(signed_out.status, 1, "{}", signed_out.printed);
        assert!(signed_out.printed.contains("not run: gh is not signed in"));
        assert_eq!(signed_out.calls, ["auth status"]);

        // A repository that cannot be read (no such one, no access): neither run goes on.
        for arguments in [vec!["owner/repo"], vec!["owner/repo", "--apply"]] {
            let unread = settings_script(&shell, &arguments, "");
            assert_eq!(unread.status, 1, "{}", unread.printed);
            assert!(
                unread
                    .printed
                    .contains("not run: owner/repo could not be read: Not Found (HTTP 404)"),
                "{}",
                unread.printed
            );
            assert_eq!(unread.calls.len(), 2, "{:?}", unread.calls);
        }

        // Not public, or a branch missing: --apply sends nothing.
        for (answers, reason) in [
            ("--jq .visibility|0|private\n", "need a public repository"),
            ("--jq .visibility|0|\n", "need a public repository"),
            ("--jq .visibility|0|public\n", "has no branch develop"),
            (
                "--jq .visibility|0|public\n/branches/develop --jq .name|0|develop\n",
                "has no branch main",
            ),
            (
                "--jq .visibility|0|public\n/branches/develop --jq .name|0|develop\n\
                 /branches/main --jq .name|500|Server Error\n",
                "repos/owner/repo/branches/main could not be read: Server Error (HTTP 500)",
            ),
        ] {
            let refused = settings_script(&shell, &["owner/repo", "--apply"], answers);
            assert_eq!(refused.status, 1, "{answers}: {}", refused.printed);
            assert!(
                refused.printed.contains(reason),
                "{answers}: {}",
                refused.printed
            );
            assert!(refused.sent().is_empty(), "{answers}: {:?}", refused.calls);
            assert!(!refused.printed.contains("applied."));
        }
        // A dry run of a private repository says that --apply would refuse it.
        let private = settings_script(&shell, &["owner/repo"], "--jq .visibility|0|private\n");
        assert_eq!(private.status, 0);
        assert!(private.printed.contains("owner/repo is private\n"));
        assert!(
            private
                .printed
                .contains("--apply would refuse this repository: it is not public")
        );
        let public = settings_script(&shell, &["owner/repo"], READY);
        assert!(!public.printed.contains("would refuse"));

        // A read the script decides by fails half way: an application stops there, says
        // so, and does not end as applied; what came before it was sent, nothing after.
        let answers = format!(
            "{READY}/environments/github-pages/deployment-branch-policies --jq|502|Bad Gateway\n"
        );
        let stopped = settings_script(&shell, &["owner/repo", "--apply"], &answers);
        assert_eq!(stopped.status, 1, "{}", stopped.printed);
        assert!(stopped.printed.contains(
            "stopped, the rest is not applied: \
             repos/owner/repo/environments/github-pages/deployment-branch-policies could not \
             be read: Bad Gateway (HTTP 502)"
        ));
        assert!(!stopped.printed.contains("applied."));
        let sent = stopped.sent();
        assert_eq!(
            sent.last().map(String::as_str),
            Some(
                "PUT repos/owner/repo/environments/github-pages < \
                 .github/settings/environment-github-pages.json"
            )
        );
        assert!(!sent.iter().any(|s| s.contains("/rulesets")));
        // The same failure in a dry run: said, and taken as nothing there.
        let dry = settings_script(&shell, &["owner/repo"], &answers);
        assert_eq!(dry.status, 0, "{}", dry.printed);
        assert!(dry.printed.contains(
            "deployment-branch-policies could not be read: Bad Gateway (HTTP 502); taken as \
             not there in this dry run)"
        ));
        assert_eq!(dry.would().len(), 21);
    }
}

// spec: SFX-254
#[cfg(unix)]
#[test]
fn the_settings_script_updates_what_is_there_and_reads_it_back() {
    // Answers of GitHub for two rulesets, as it would give them back: the file's content
    // with what GitHub adds, and one with another bypass.
    let dir = run_dir("github-settings-rulesets");
    let main = read(&root().join(".github/rulesets/main.json"));
    let same = main
        .replace(
            "\"name\": \"main\",",
            "\"id\": 11, \"name\": \"main\", \"source_type\": \"Repository\",",
        )
        .replace(
            "\"required_approving_review_count\": 0,",
            "\"required_approving_review_count\": 0, \"required_reviewers\": [],",
        );
    assert_ne!(same, main);
    std::fs::write(dir.join("same.json"), &same).unwrap();
    let tags = read(&root().join(".github/rulesets/tags.json"));
    let other = tags.replace(
        "\"bypass_actors\": [],",
        "\"bypass_actors\": [{\"actor_id\": 5, \"actor_type\": \"RepositoryRole\", \
         \"bypass_mode\": \"always\"}],",
    );
    assert_ne!(other, tags);
    std::fs::write(dir.join("other.json"), &other).unwrap();
    let fewer = main.replacen("{\n      \"type\": \"deletion\"\n    },\n", "", 1);
    assert_ne!(fewer, main);
    std::fs::write(dir.join("fewer.json"), &fewer).unwrap();
    // The comparison is the script's own filter, run by jq where there is one.
    let jq = on_path("jq").is_some();
    if !jq {
        eprintln!("without jq: the rulesets' comparison is answered, not computed");
    }
    let compared = |file: &str, answer: &str| -> String {
        if jq {
            format!("jq|{}", dir.join(file).display())
        } else {
            format!("0|{answer}")
        }
    };
    for shell in shells() {
        let answers = format!(
            "{READY}\
             /pages --jq .build_type|0|legacy\n\
             /vulnerability-alerts|0|\n\
             /environments/github-pages/deployment-branch-policies --jq|0|7 branch develop\\n8 branch main\n\
             /environments/release/deployment-branch-policies --jq|0|9 tag v*\n\
             /environments/release-tag/deployment-branch-policies --jq|0|10 branch main\n\
             /rulesets?per_page=100 --jq .[] |0|11 active main\\n12 active another\\n13 active tags\\n14 disabled old\n\
             /rulesets/11 --jq|{}\n\
             /rulesets/13 --jq|{}\n",
            compared("same.json", "as its file"),
            compared("other.json", "DIFFERS from its file in: bypass_actors"),
        );
        for arguments in [vec!["owner/repo"], vec!["owner/repo", "--apply"]] {
            let run = settings_script(&shell, &arguments, &answers);
            assert_eq!(run.status, 0, "{}", run.printed);
            let requests: Vec<String> = if arguments.len() == 1 {
                assert!(run.sent().is_empty());
                run.would().iter().map(|s| s.to_string()).collect()
            } else {
                run.sent()
            };
            let has = |request: &str| requests.iter().any(|r| r == request);
            // The site is there: updated, not made again.
            assert!(has(
                "PUT repos/owner/repo/pages < .github/settings/pages.json"
            ));
            assert!(
                !requests
                    .iter()
                    .any(|r| r.starts_with("POST repos/owner/repo/pages"))
            );
            // Only main deploys the site: the other pattern goes, main's is not sent again.
            assert!(has(
                "DELETE repos/owner/repo/environments/github-pages/deployment-branch-policies/7"
            ));
            assert_eq!(
                requests.iter().filter(|r| r.starts_with("DELETE ")).count(),
                1
            );
            assert!(!requests.iter().any(|r| r.contains("-policy.json")));
            for line in [
                "  now, the patterns that may deploy: branch develop; branch main\n",
                "  the branch pattern main is there\n",
                "  now, the patterns that may deploy: tag v*\n",
                "  the tag pattern v* is there\n",
                "  now, the build type: legacy\n",
                "  now, Dependabot alerts: on\n",
                "  now, private vulnerability reporting: not there\n",
            ] {
                assert!(run.printed.contains(line), "{line}: {}", run.printed);
            }
            // A ruleset that is there is updated by its id, the others are made.
            let rulesets: Vec<&str> = requests
                .iter()
                .filter(|r| r.contains("/rulesets"))
                .map(String::as_str)
                .collect();
            assert_eq!(
                rulesets,
                [
                    "POST repos/owner/repo/rulesets < .github/rulesets/develop-pull-requests.json",
                    "POST repos/owner/repo/rulesets < .github/rulesets/develop.json",
                    "PUT repos/owner/repo/rulesets/11 < .github/rulesets/main.json",
                    "POST repos/owner/repo/rulesets < .github/rulesets/tags-creation.json",
                    "PUT repos/owner/repo/rulesets/13 < .github/rulesets/tags.json",
                ]
            );
            // Read back: each ruleset against its file, and the ones that have none.
            for line in [
                "  now, the ruleset main (11): as its file\n",
                "  now, the ruleset tags (13): DIFFERS from its file in: bypass_actors\n",
                "  now, the ruleset develop: not there\n",
                "  now, an ACTIVE ruleset that has no file here: another (12). It is left as it is.\n",
                "  now, a ruleset that has no file here (disabled): old (14)\n",
            ] {
                assert!(run.printed.contains(line), "{line}: {}", run.printed);
            }
            assert!(
                !requests
                    .iter()
                    .any(|r| r.contains("/rulesets/12") || r.contains("/rulesets/14"))
            );
        }
        // Dependabot alerts that are off read as off; a ruleset with a rule less differs.
        let answers = format!(
            "{READY}/rulesets?per_page=100 --jq .[] |0|11 active main\n/rulesets/11 --jq|{}\n",
            compared("fewer.json", "DIFFERS from its file in: rules"),
        );
        let run = settings_script(&shell, &["owner/repo"], &answers);
        assert!(run.printed.contains("  now, Dependabot alerts: off\n"));
        assert!(
            run.printed
                .contains("  now, the ruleset main (11): DIFFERS from its file in: rules\n"),
            "{}",
            run.printed
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

// spec: SFX-255
#[test]
fn the_workflows_scripts_install_and_fetch_only_what_the_rule_names() {
    // Every line of a script that installs or fetches something, or hands something to a
    // shell: the words such a line would hold.
    const WORDS: [&str; 11] = [
        "curl",
        "wget",
        "install",
        "pip3",
        "npm",
        "brew",
        "choco",
        "docker",
        "git clone",
        "eval ",
        "source ",
    ];
    let to_a_shell = |line: &str| {
        ["sh", "bash", "zsh"].iter().any(|shell| {
            [format!("| {shell}"), format!("|{shell}")]
                .iter()
                .any(|pipe| line.ends_with(pipe.as_str()) || line.contains(&format!("{pipe} ")))
        })
    };
    assert!(to_a_shell("curl https://a.b | sh") && to_a_shell("curl a |bash -s -- -y"));
    assert!(!to_a_shell("echo \"x  y\" | sha256sum --check"));
    let mut found: Vec<(String, String)> = Vec::new();
    for (name, text) in workflows() {
        for script in run_scripts(&text) {
            for line in script.lines() {
                if WORDS.iter().any(|word| line.contains(word)) || to_a_shell(line) {
                    found.push((name.clone(), line.trim().to_string()));
                }
            }
        }
    }
    // Bevy's system libraries, the same line wherever it stands.
    let libraries = "sudo apt-get update && sudo apt-get install -y --no-install-recommends \
                     libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev";
    let count = |name: &str| {
        found
            .iter()
            .filter(|(workflow, line)| workflow == name && line == libraries)
            .count()
    };
    assert_eq!(
        [
            count("bevy-main.yml"),
            count("ci.yml"),
            count("codeql.yml"),
            count("pages.yml"),
            count("release.yml")
        ],
        [1, 6, 0, 1, 1]
    );
    // Everything else: the two toolchains, actionlint's archive, crates.io's index.
    let others: Vec<(&str, &str)> = found
        .iter()
        .filter(|(_, line)| line != libraries)
        .map(|(name, line)| (name.as_str(), line.as_str()))
        .collect();
    assert_eq!(
        others,
        [
            (
                "bevy-main.yml",
                "rustup toolchain install stable --profile minimal"
            ),
            (
                "ci.yml",
                "rustup toolchain install \"$msrv\" --profile minimal"
            ),
            (
                "ci.yml",
                "curl -sSfL -o actionlint.tar.gz \"https://github.com/rhysd/actionlint/releases/download/v${ACTIONLINT_VERSION}/actionlint_${ACTIONLINT_VERSION}_linux_amd64.tar.gz\""
            ),
            (
                "release.yml",
                "status=$(curl -sS -o index.txt -w '%{http_code}' \"https://index.crates.io/$path\")"
            ),
        ]
    );
    // The toolchain the msrv job installs is the workspace's `rust-version`.
    let ci = read(&root().join(".github/workflows/ci.yml"));
    assert!(ci.contains("msrv=$(sed -n 's/^rust-version = \"\\(.*\\)\"/\\1/p' Cargo.toml)\n"));

    // What is published is built without a cache: the site, and everything of a release.
    let pages = read(&root().join(".github/workflows/pages.yml"));
    let all = jobs(&pages);
    let (_, build) = all.iter().find(|(id, _)| id == "build").unwrap();
    assert!(build.contains("uses: actions/upload-pages-artifact@"));
    for workflow in [
        build.as_str(),
        &read(&root().join(".github/workflows/release.yml")),
    ] {
        for cache in ["rust-cache", "actions/cache", "sccache"] {
            assert!(
                !workflow
                    .lines()
                    .any(|l| !l.trim_start().starts_with('#') && l.contains(cache)),
                "a cache in a job whose output is published: {cache}"
            );
        }
    }
    assert!(build.contains("# No build cache here: this job's output is published"));
}

// spec: SFX-200
#[test]
fn just_check_runs_the_lint_jobs_clippy_commands() {
    let ci = read(&root().join(".github/workflows/ci.yml"));
    let lint = &ci[ci.find("\n  lint:\n").unwrap()..ci.find("\n  test:\n").unwrap()];
    let in_ci: Vec<String> = run_scripts(lint)
        .iter()
        .filter(|script| script.starts_with("cargo clippy "))
        .map(|script| script.replace(" --locked", ""))
        .collect();
    assert_eq!(in_ci.len(), 4, "{in_ci:?}");
    let just = read(&root().join("justfile"));
    let in_check: Vec<String> = recipe(&just, "check")
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("cargo clippy "))
        .map(str::to_string)
        .collect();
    assert_eq!(in_check, in_ci);
    // The two a workspace build does not cover: the adapter alone, the editor without Avian.
    assert!(in_check.contains(
        &"cargo clippy -p simple_effects_editor --all-targets --no-default-features -- -D warnings"
            .to_string()
    ));
    assert!(
        in_check.contains(
            &"cargo clippy -p bevy_simple_effects --all-targets -- -D warnings".to_string()
        )
    );
    // CI's test runs show every failure, not only the first.
    let runs: Vec<&str> = ci
        .lines()
        .map(str::trim)
        .filter(|l| l.contains("cargo nextest run"))
        .collect();
    assert_eq!(runs.len(), 2);
    for run in runs {
        assert!(run.ends_with(" --no-fail-fast"), "{run}");
    }
}

/// The step of the release that lists the crates to publish, run with a stand-in for
/// `curl` that answers for each crate as `index` says (lines `CRATE STATUS VERSIONS`, the
/// versions separated by commas; the status `fail` is a request that fails): the step's
/// exit status, what it printed and the line it wrote for the next steps.
#[cfg(unix)]
fn crates_to_publish(tag: &str, index: &str) -> (i32, String, String) {
    let text = read(&root().join(".github/workflows/release.yml"));
    let all = jobs(&text);
    let (_, publish) = all.iter().find(|(id, _)| id == "publish").unwrap();
    let script = run_scripts(publish)
        .into_iter()
        .find(|s| s.contains("index.crates.io"))
        .expect("the step that reads the index");
    let dir = run_dir("release-index");
    std::fs::write(dir.join("step.sh"), script).unwrap();
    std::fs::write(dir.join("index-answers.txt"), index).unwrap();
    std::fs::write(dir.join("output.txt"), "").unwrap();
    stand_in(
        &dir,
        "curl",
        "#!/bin/sh\n\
         for url; do :; done\n\
         while [ $# -gt 0 ]; do\n\
         if [ \"$1\" = -o ]; then file=\"$2\"; fi\n\
         shift\n\
         done\n\
         while read -r crate status versions; do\n\
         if [ \"${url##*/}\" = \"$crate\" ]; then\n\
         [ \"$status\" = fail ] && exit 7\n\
         : > \"$file\"\n\
         for version in $(printf '%s' \"$versions\" | tr ',' ' '); do\n\
         printf '{\"name\":\"%s\",\"vers\":\"%s\",\"deps\":[]}\\n' \"$crate\" \"$version\" >> \"$file\"\n\
         done\n\
         printf '%s' \"$status\"\n\
         exit 0\n\
         fi\n\
         done < \"$INDEX_ANSWERS\"\n\
         printf '404'\n",
    );
    let path = format!(
        "{}:{}",
        dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    // As GitHub runs a step: bash, stopping at the first command that fails.
    let output = std::process::Command::new("bash")
        .args(["-e", "step.sh"])
        .current_dir(&dir)
        .env("PATH", path)
        .env("GITHUB_REF_NAME", tag)
        .env("GITHUB_OUTPUT", dir.join("output.txt"))
        .env("INDEX_ANSWERS", dir.join("index-answers.txt"))
        .output()
        .expect("bash runs the step");
    let written = read(&dir.join("output.txt"));
    let printed = String::from_utf8_lossy(&output.stdout).into_owned();
    std::fs::remove_dir_all(&dir).unwrap();
    (output.status.code().unwrap_or(-1), printed, written)
}

// spec: SFX-258
#[cfg(unix)]
#[test]
fn the_release_publishes_only_the_versions_the_index_does_not_have() {
    // No such crates (the first release, before the crates are published by hand): all
    // three, in their order.
    let (status, _, written) = crates_to_publish("v0.1.0", "");
    assert_eq!(status, 0);
    assert_eq!(
        written,
        "crates=simple_effects bevy_simple_effects simple_effects_editor\n"
    );
    // All three there (the first release, after they were): nothing.
    let all = "simple_effects 200 0.1.0\n\
               bevy_simple_effects 200 0.1.0\n\
               simple_effects_editor 200 0.1.0\n";
    let (status, printed, written) = crates_to_publish("v0.1.0", all);
    assert_eq!(status, 0);
    assert_eq!(written, "crates=\n");
    assert_eq!(
        printed.matches(" 0.1.0 is on crates.io already\n").count(),
        3
    );
    // A run that stopped after the core: the two that are left. A version is there as a
    // whole: 0.1.0 is not 0.1.01, nor 0x1y0 (the dots are no wildcards), nor 10.1.0.
    let some = "simple_effects 200 0.0.9,0.1.0\n\
                bevy_simple_effects 200 0.1.01,0x1y0,10.1.0\n\
                simple_effects_editor 404\n";
    let (status, _, written) = crates_to_publish("v0.1.0", some);
    assert_eq!(status, 0);
    assert_eq!(
        written,
        "crates=bevy_simple_effects simple_effects_editor\n"
    );
    // Any other answer is no "not there": the release ends, and nothing is handed on.
    for answer in ["500", "403", "429", "301", "000"] {
        let index = format!("simple_effects 404\nbevy_simple_effects {answer}\n");
        let (status, printed, written) = crates_to_publish("v0.1.0", &index);
        assert_eq!(status, 1, "{answer}");
        assert!(
            printed.contains(&format!(
                "::error::index.crates.io answered {answer} for bevy_simple_effects"
            )),
            "{printed}"
        );
        assert_eq!(written, "", "{answer}");
    }
    // So does a request that fails.
    let (status, _, written) = crates_to_publish("v0.1.0", "simple_effects fail\n");
    assert_ne!(status, 0);
    assert_eq!(written, "");
}

// spec: SFX-349
#[test]
fn a_push_to_main_tags_its_version_with_the_one_stored_key() {
    let text = read(&root().join(".github/workflows/tag.yml"));
    assert_eq!(
        triggers(&text),
        [("push".to_string(), vec!["branches: [main]".to_string()])]
    );
    assert!(
        text.contains(
            "\nconcurrency:\n  group: tag-${{ github.sha }}\n  cancel-in-progress: false\n"
        )
    );
    let all = jobs(&text);
    assert_eq!(all.len(), 1);
    let (id, job) = &all[0];
    assert_eq!(id, "tag");
    assert_eq!(job_value(job, "environment"), Some("release-tag"));
    assert_eq!(job_value(job, "if"), None);
    assert!(job_permissions(job).is_empty());
    // The checkout and two scripts; nothing is compiled.
    assert_eq!(job.matches("uses: ").count(), 1);
    let scripts = run_scripts(job);
    assert_eq!(scripts.len(), 2);
    assert!(!job.contains("cargo "));
    // The version is read as release.yml reads it, and the section looked for the same way.
    let release = read(&root().join(".github/workflows/release.yml"));
    for same in [
        "sed -n 's/^version = \"\\(.*\\)\"$/\\1/p' Cargo.toml)\n",
        "if ! grep -q \"^## \\[$version\\]\" CHANGELOG.md; then\n",
    ] {
        assert!(scripts[0].contains(same), "tag.yml: {same}");
        assert!(release.contains(same), "release.yml: {same}");
    }
    // The second step, with the key, only where the first handed on a name.
    let with_key = job
        .find("      - name: The tag, pushed with the deploy key\n        if: steps.version.outputs.tag != ''\n")
        .expect("the step with the key and its condition");
    let expressions: Vec<&str> = job[with_key..]
        .lines()
        .filter(|l| l.contains("${{"))
        .map(str::trim)
        .collect();
    assert_eq!(
        expressions,
        [
            "RELEASE_TAG_KEY: ${{ secrets.RELEASE_TAG_KEY }}",
            "TAG: ${{ steps.version.outputs.tag }}",
        ]
    );
    assert!(!job[..with_key].contains("${{"));
    // The one secret of all the workflows.
    let secrets: Vec<String> = workflows()
        .iter()
        .flat_map(|(name, text)| {
            text.lines()
                .filter(|l| l.contains("secrets."))
                .map(|l| format!("{name}: {}", l.trim()))
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(
        secrets,
        ["tag.yml: RELEASE_TAG_KEY: ${{ secrets.RELEASE_TAG_KEY }}"]
    );
}

/// A step of `tag.yml` run as GitHub runs it, in a directory with the files given and a
/// stand-in for `git` first on the path. The stand-in answers `ls-remote` from `remote` (the
/// text `fail` is a remote that cannot be read), and for a `push` records its arguments, the
/// `GIT_SSH_COMMAND` and the two files that names with the key's mode.
#[cfg(unix)]
struct TagStep {
    status: i32,
    printed: String,
    /// The line for the next step.
    output: String,
    summary: String,
    calls: String,
    /// The files left in the runner's temporary directory.
    left: Vec<String>,
}

#[cfg(unix)]
fn tag_step(number: usize, files: &[(&str, &str)], remote: &str, env: &[(&str, &str)]) -> TagStep {
    let text = read(&root().join(".github/workflows/tag.yml"));
    let dir = run_dir("tag-step");
    let temp = dir.join("runner-temp");
    std::fs::create_dir(&temp).unwrap();
    std::fs::write(dir.join("step.sh"), &run_scripts(&text)[number]).unwrap();
    for empty in ["output.txt", "summary.txt", "calls.txt"] {
        std::fs::write(dir.join(empty), "").unwrap();
    }
    std::fs::write(dir.join("remote.txt"), remote).unwrap();
    for (name, content) in files {
        std::fs::write(dir.join(name), content).unwrap();
    }
    stand_in(
        &dir,
        "git",
        "#!/bin/sh\n\
         printf '%s\\n' \"$*\" >> calls.txt\n\
         case \"$1\" in\n\
         ls-remote)\n\
         if [ \"$(cat remote.txt)\" = fail ]; then echo 'fatal: no answer' >&2; exit 128; fi\n\
         cat remote.txt ;;\n\
         push)\n\
         printf '%s\\n' \"$GIT_SSH_COMMAND\" >> calls.txt\n\
         ls -l \"$RUNNER_TEMP/release-tag-key\" | cut -c1-10 >> calls.txt\n\
         cat \"$RUNNER_TEMP/release-tag-key\" \"$RUNNER_TEMP/release-tag-hosts\" >> calls.txt\n\
         exit \"${PUSH_STATUS:-0}\" ;;\n\
         esac\n",
    );
    let path = format!(
        "{}:{}",
        dir.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let output = std::process::Command::new("bash")
        .args(["-e", "step.sh"])
        .current_dir(&dir)
        .env("PATH", path)
        .env("RUNNER_TEMP", &temp)
        .env("GITHUB_OUTPUT", dir.join("output.txt"))
        .env("GITHUB_STEP_SUMMARY", dir.join("summary.txt"))
        .env("GITHUB_REPOSITORY", "owner/repo")
        .env("GITHUB_SHA", "0123abcd")
        .envs(env.iter().copied())
        .output()
        .expect("bash runs the step");
    let step = TagStep {
        status: output.status.code().unwrap_or(-1),
        printed: format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
        output: read(&dir.join("output.txt")),
        summary: read(&dir.join("summary.txt")),
        calls: read(&dir.join("calls.txt")),
        left: folder(&temp),
    };
    std::fs::remove_dir_all(&dir).unwrap();
    step
}

// spec: SFX-349
#[cfg(unix)]
#[test]
fn only_a_version_without_a_tag_is_tagged_and_the_key_is_not_left_behind() {
    let manifest = "[workspace.package]\nversion = \"1.2.3\"\n\n[workspace.dependencies]\n\
                    a = { path = \"a\", version = \"1.2.3\" }\n";
    let changelog = "# Changelog\n\n## [Unreleased]\n\n## [1.2.3] - 2026-12-16\n\n- A thing.\n";
    let version = |manifest: &str, changelog: &str, remote: &str| {
        tag_step(
            0,
            &[("Cargo.toml", manifest), ("CHANGELOG.md", changelog)],
            remote,
            &[],
        )
    };
    // A version without a tag, with its section: its tag's name is handed on.
    let new = version(manifest, changelog, "");
    assert_eq!(new.status, 0, "{}", new.printed);
    assert_eq!(new.output, "tag=v1.2.3\n");
    assert_eq!(new.calls, "ls-remote --tags origin refs/tags/v1.2.3\n");
    // Tagged already: no failure, and nothing handed on.
    let old = version(manifest, changelog, "89ab\trefs/tags/v1.2.3\n");
    assert_eq!(old.status, 0, "{}", old.printed);
    assert_eq!(old.output, "");
    assert!(old.printed.contains("::warning::v1.2.3 is tagged already"));
    assert!(
        old.summary
            .starts_with("Nothing is released: v1.2.3 is tagged already.")
    );
    // No section, no version, a version that is no tag's name, a remote that does not
    // answer: failures, nothing handed on.
    for (manifest, changelog, remote) in [
        (manifest, "## [Unreleased]\n\n## [1.2.2] - 2026-12-01\n", ""),
        ("[workspace]\n", changelog, ""),
        ("version = \"1.2.3 x\"\n", changelog, ""),
        ("version = \"1.2.3\"\nversion = \"1.2.4\"\n", changelog, ""),
        (manifest, changelog, "fail"),
    ] {
        let refused = version(manifest, changelog, remote);
        assert_ne!(refused.status, 0, "{manifest}{changelog}{remote}");
        assert_eq!(refused.output, "", "{manifest}{changelog}{remote}");
    }

    // The push: this commit to that tag, over SSH with the key and GitHub's host key alone.
    let key = "-----BEGIN A KEY-----\nabc\n-----END A KEY-----";
    let env = [("TAG", "v1.2.3"), ("RELEASE_TAG_KEY", key)];
    let pushed = tag_step(1, &[], "", &env);
    assert_eq!(pushed.status, 0, "{}", pushed.printed);
    let calls: Vec<&str> = pushed.calls.lines().collect();
    assert_eq!(
        calls[0],
        "push ssh://github.com/owner/repo.git 0123abcd:refs/tags/v1.2.3"
    );
    for option in [
        "ssh -l git -i '",
        "/release-tag-key' -o IdentitiesOnly=yes -o StrictHostKeyChecking=yes ",
        "-o GlobalKnownHostsFile=/dev/null ",
        "-o UserKnownHostsFile='",
    ] {
        assert!(calls[1].contains(option), "{}", calls[1]);
    }
    // Only its user reads the key, which is whole, its last line ended.
    assert_eq!(calls[2], "-rw-------");
    assert_eq!(calls[3..6].join("\n"), key);
    assert!(calls[6].starts_with("github.com ssh-ed25519 "));
    assert_eq!(calls.len(), 7);
    assert!(
        pushed
            .summary
            .contains("https://github.com/owner/repo/compare/develop...main?expand=1")
    );
    // A push that is refused fails the step, and says nothing of a tag.
    let refused = tag_step(1, &[], "", &[env[0], env[1], ("PUSH_STATUS", "1")]);
    assert_ne!(refused.status, 0);
    assert_eq!(refused.summary, "");
    // Either way the key is gone and was not printed.
    for step in [&pushed, &refused] {
        assert_eq!(step.left, Vec::<String>::new());
        assert!(!step.printed.contains("abc"), "{}", step.printed);
    }
    // Without the secret (an empty text): said, with the tag to make by hand; no push.
    let without = tag_step(1, &[], "", &[env[0], ("RELEASE_TAG_KEY", "")]);
    assert_eq!(without.status, 1);
    // The settings before the key: only they keep the secret to main.
    in_order(
        "tag.yml without the key",
        &without.printed,
        &[
            "apply scripts/github-settings.sh, then add the key",
            "push v1.2.3 by hand",
        ],
    );
    assert_eq!(without.calls, "");
}

/// A Markdown text's lines inside fenced blocks and outside them, where a block may stand
/// indented in a list (its lines come without their indentation).
fn fenced_in_lists(text: &str) -> (Vec<String>, Vec<String>) {
    let (mut inside, mut prose) = (Vec::new(), Vec::new());
    let mut open = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            open = !open;
        } else if open {
            inside.push(line.trim().to_string());
        } else {
            prose.push(line.to_string());
        }
    }
    assert!(!open, "a fenced block is left open");
    (inside, prose)
}

/// The texts in a Markdown text's code spans (`` `text` ``), fenced blocks left out.
fn code_spans(text: &str) -> Vec<String> {
    let (_, prose) = fenced_in_lists(text);
    let mut spans = Vec::new();
    for line in prose {
        let parts: Vec<&str> = line.split('`').collect();
        for span in parts.iter().skip(1).step_by(2) {
            spans.push(span.to_string());
        }
    }
    spans
}

// spec: SFX-259
#[test]
fn releasing_names_commands_and_files_that_exist() {
    let text = read(&root().join("docs/RELEASING.md"));
    let headings: Vec<&str> = text.lines().filter(|l| l.starts_with("## ")).collect();
    assert_eq!(
        headings,
        [
            "## A release",
            "## The key that tags a release",
            "## Tagging by hand",
            "## Once the repository is public",
            "## What the rules mean for the work",
            "## Publishing to crates.io, later",
            "## Afterwards",
            "## A fix for a released version",
        ]
    );
    // Its recipes are the justfile's.
    let just = read(&root().join("justfile"));
    let commands = just_commands(&text);
    assert_eq!(commands, ["check", "pages", "check", "test-gpu", "package"]);
    for command in commands {
        assert!(
            recipes(&just).contains(&command),
            "no recipe `just {command}`"
        );
    }
    // The merge is the release (SFX-349); crates.io is a later step of its own.
    assert!(unwrapped(&text).contains(
        "Merging the release's pull request into `main` is the release. \
         [tag.yml](../.github/workflows/tag.yml) puts the tag `vX.Y.Z` on the merge, and the \
         tag starts [release.yml](../.github/workflows/release.yml), which checks it, builds every crate \
         from its package and makes the GitHub release. The crates are not published to \
         crates.io with it"
    ));

    // A release: the steps in their order; `develop` into `main` both ways.
    let checks = pull_request_checks().len();
    let release = section(&text, "## A release");
    in_order(
        "A release",
        release,
        &[
            "1. **On `develop`: the version.**",
            "cargo update --workspace",
            "2. **On `develop`: the changelog and the texts.**",
            "`## [Unreleased]` becomes `## [X.Y.Z] - YYYY-MM-DD`",
            "just pages",
            "3. **On `develop`: the checks.**",
            "just check",
            "4. **`develop` into `main`.**",
            // While the rulesets are not applied: a push that only moves main forward.
            "git merge --ff-only develop",
            "git push origin main",
            // Once they are: a pull request.
            "open a pull request from `develop` into `main`",
            "**Merge it: that is the release**",
            "5. **The tag** is made by `tag.yml`",
            "6. **The workflow**",
            "*the tag is a release of main*",
            "*every crate builds from its package*",
            "*publish to crates.io*",
            "*the GitHub release*",
            "7. **Back to `develop`**",
            // What GitHub has, not a local main nothing has updated.
            "git fetch origin\n",
            "git merge origin/main\n",
        ],
    );
    let said = unwrapped(release);
    assert!(said.contains(&format!(
        "Every check must pass: all {checks} are required, and nobody bypasses them on `main`."
    )));
    // The jobs it names are the workflow's, all of them, in their order; the publication is
    // skipped unless the variable the workflow reads says otherwise.
    let workflow = read(&root().join(".github/workflows/release.yml"));
    let names: Vec<String> = jobs(&workflow)
        .iter()
        .flat_map(|(id, block)| job_names(id, block))
        .collect();
    let named: Vec<&str> = release
        .lines()
        .filter_map(|l| l.trim().strip_prefix("- *"))
        .map(|l| &l[..l.find('*').unwrap()])
        .collect();
    assert_eq!(named, names);
    assert!(said.contains(
        "*publish to crates.io*: skipped. It runs only when the repository's variable \
         `PUBLISH_TO_CRATES_IO` is `true`"
    ));
    assert!(said.contains("It does not wait for a publication."));
    assert!(workflow.contains("    if: vars.PUBLISH_TO_CRATES_IO == 'true'\n"));
    // The version's section as the workflow looks for it, and as the changelog has one.
    assert!(workflow.contains("grep -q \"^## \\[$version\\]\" CHANGELOG.md"));

    // The deploy key: made after the settings are there, under the names the workflow and
    // the payloads have, and left nowhere but in the environment.
    let tagging = read(&root().join(".github/workflows/tag.yml"));
    let key = section(&text, "## The key that tags a release");
    in_order(
        "The key that tags a release",
        key,
        &[
            "scripts/github-settings.sh … --apply",
            "ssh-keygen -t ed25519 ",
            "gh repo deploy-key add release-tag-key.pub ",
            "--allow-write",
            "gh secret set RELEASE_TAG_KEY --env release-tag ",
            "< release-tag-key\n",
            "rm release-tag-key release-tag-key.pub\n",
        ],
    );
    assert!(tagging.contains("${{ secrets.RELEASE_TAG_KEY }}"));
    assert!(tagging.contains("    environment: release-tag\n"));

    // By hand: the tag made and verified, the key told to git (SSH or GPG), the key on GitHub.
    let signing = section(&text, "## Tagging by hand");
    in_order(
        "Tagging by hand",
        signing,
        &[
            "git fetch origin\n",
            "git tag -s vX.Y.Z -m \"simple-effects X.Y.Z\" origin/main\n",
            "git tag -v vX.Y.Z",
            "git push origin vX.Y.Z",
            "git config gpg.format ssh\n",
            "git config user.signingkey ~/.ssh/KEY.pub\n",
            "git config --unset gpg.format\n",
            "git config user.signingkey KEYID\n",
            "`git tag -v vX.Y.Z` verifies a tag.",
            "`gpg.ssh.allowedSignersFile`",
            "git config gpg.ssh.allowedSignersFile ",
            "GitHub shows the tag as verified when the public key is on the maintainer's account",
        ],
    );
    let said = unwrapped(signing);
    assert!(said.contains("an SSH key in the same place, added as a signing key"));
    assert!(said.contains("Nothing in the repository or the workflow checks the signature"));

    // Once public: the branch on GitHub, the settings script (a dry run, the application,
    // a dry run again to read back), Pages, what no script sets.
    let once = section(&text, "## Once the repository is public");
    in_order(
        "Once the repository is public",
        once,
        &[
            "1. **`develop` is on GitHub**",
            "git push -u origin develop",
            "2. **The settings.**",
            "scripts/github-settings.sh christ0pher/simple-effects ",
            "scripts/github-settings.sh christ0pher/simple-effects --apply",
            "scripts/github-settings.sh christ0pher/simple-effects ",
            "every ruleset must read \"as its file\"",
            "3. **Pages.**",
            "4. **What no script sets.**",
        ],
    );
    let (shown, _) = fenced_in_lists(once);
    let calls: Vec<&str> = shown
        .iter()
        .filter(|l| l.contains("scripts/github-settings.sh"))
        .map(|l| l.split('#').next().unwrap().trim())
        .collect();
    assert_eq!(
        calls,
        [
            "scripts/github-settings.sh christ0pher/simple-effects",
            "scripts/github-settings.sh christ0pher/simple-effects --apply",
            "scripts/github-settings.sh christ0pher/simple-effects",
        ]
    );
    // What the script prints for a ruleset that is as its file.
    let script = read(&root().join("scripts/github-settings.sh"));
    assert!(script.contains("then \\\"as its file\\\" else"));
    // The files and folders it names are there: in code spans, and its links from docs/.
    let mut named = 0;
    for span in code_spans(&text) {
        let path = span.split(' ').next().unwrap();
        let in_tree = [".github/", "scripts/", "docs/", "crates/"]
            .iter()
            .any(|dir| path.starts_with(dir))
            || [
                "Cargo.toml",
                "CHANGELOG.md",
                "release.yml",
                "tag.yml",
                "AGENTS.md",
            ]
            .contains(&path);
        if in_tree {
            let path = match path {
                "release.yml" => ".github/workflows/release.yml",
                "tag.yml" => ".github/workflows/tag.yml",
                path => path,
            };
            assert!(root().join(path).exists(), "RELEASING.md names `{path}`");
            named += 1;
        }
    }
    assert!(named >= 8, "{named}");
    for target in link_targets(&text) {
        assert!(
            root().join("docs").join(target).exists(),
            "RELEASING.md links {target}"
        );
    }

    // What the rules mean: as many required checks as the rulesets have, and no bypass.
    let means = unwrapped(section(&text, "## What the rules mean for the work"));
    for want in [
        "**A red `develop` freezes `main`.**".to_string(),
        format!(
            "only when all {checks} required checks have passed, and its ruleset has no bypass"
        ),
        "**CodeQL runs for the first time once the repository is public.**".to_string(),
        "**A renamed job needs the script.**".to_string(),
        "still reports the old names".to_string(),
    ] {
        assert!(means.contains(&want), "RELEASING.md: {want}");
    }
    assert!(
        payload("rulesets/main.json")
            .get("bypass_actors")
            .list()
            .is_empty()
    );

    // crates.io, later and in this order: each crate's first version by hand, in the order
    // the workflow publishes them, with the lock file; trusted publishing for that workflow
    // and its environment; crates.io's setting that takes nothing else; and only then the
    // variable that switches the workflow's publication on.
    let later = section(&text, "## Publishing to crates.io, later");
    assert!(unwrapped(later).contains(
        "Nothing reaches crates.io while the repository's variable `PUBLISH_TO_CRATES_IO` is \
         not `true`, and it is not set."
    ));
    let (shown, _) = fenced_in_lists(later);
    let by_hand: Vec<&str> = shown
        .iter()
        .filter_map(|l| l.strip_prefix("cargo publish -p "))
        .collect();
    let expected: Vec<String> = dependency_order()
        .iter()
        .map(|name| format!("{name} --locked"))
        .collect();
    assert_eq!(by_hand, expected);
    in_order(
        "Publishing to crates.io, later",
        later,
        &[
            "after a release and with its tag checked out (`git fetch\norigin --tags`",
            "1. **Each crate's first version, by hand.**",
            "`cargo login`",
            "cargo publish -p ",
            "2. **The trusted publishers.**",
            "the repository owner `christ0pher`",
            "repository `simple-effects`",
            "the workflow `release.yml` and the environment `release`",
            "3. **Nothing but trusted publishing.**",
            "\"Require\n   trusted publishing for all new versions\"",
            "Only after step 2",
            "`cargo logout`",
            "5. **The variable**",
            "gh variable set PUBLISH_TO_CRATES_IO --body true --repo christ0pher/simple-effects",
            "6. **The texts.**",
            "(SFX-199)",
            "7. The next release, as above: from it on the workflow publishes",
        ],
    );
    assert!(workflow.contains("    environment: release\n"));
}

// spec: SFX-259
#[test]
fn the_security_policy_says_what_the_payloads_hold() {
    let text = read(&root().join("SECURITY.md"));
    let headings: Vec<&str> = text.lines().filter(|l| l.starts_with("## ")).collect();
    assert_eq!(
        headings,
        [
            "## Supported versions",
            "## Reporting a problem",
            "## What protects the repository",
            "## What it does not enforce",
        ]
    );
    let protects = unwrapped(section(&text, "## What protects the repository"));
    // The settings are in force once the script is applied, and it says so: at the top,
    // and over each list of them.
    assert!(protects.contains(
        "they are in force only once the maintainer has applied the script, which needs a \
         public repository"
    ));
    assert!(
        protects.contains("Until then this section says what is set up, not what GitHub enforces.")
    );
    let titles: Vec<&str> = section(&text, "## What protects the repository")
        .lines()
        .filter(|l| l.starts_with("**"))
        .collect();
    assert_eq!(
        titles,
        [
            "**The workflows**",
            "**The branches and tags, once the script is applied** (Rulesets)",
            "**The repository's settings, once the script is applied**",
        ]
    );
    // Every payload is named where the policy says what it sets.
    let spans = code_spans(section(&text, "## What protects the repository"));
    let mut payloads = Vec::new();
    for dir in ["rulesets", "settings"] {
        for file in folder(&root().join(".github").join(dir)) {
            payloads.push(format!(".github/{dir}/{file}"));
        }
    }
    for file in &payloads {
        assert!(spans.contains(file), "SECURITY.md does not name {file}");
    }
    for span in &spans {
        if span.starts_with(".github/") && span.ends_with(".json") {
            assert!(payloads.contains(span), "SECURITY.md names {span}");
        }
    }

    // What it says of a ruleset is what the file holds.
    let said = |file: &str| -> String {
        let from = protects
            .find(&format!("(`.github/rulesets/{file}.json`)"))
            .unwrap_or_else(|| panic!("{file}"));
        let rest = &protects[from..];
        rest[..rest.find(" - ").unwrap_or(rest.len())].to_string()
    };
    let bypassed = |file: &str| -> bool {
        !payload(&format!("rulesets/{file}.json"))
            .get("bypass_actors")
            .list()
            .is_empty()
    };
    for (file, words) in [
        (
            "main",
            vec![
                "no deletion",
                "no forced push",
                "pull request",
                "merge commit",
            ],
        ),
        ("develop", vec!["no deletion", "no forced push"]),
        ("tags", vec!["is not moved and not deleted"]),
    ] {
        let said = said(file);
        assert!(said.contains("no bypass"), "{file}: {said}");
        assert!(!said.contains("admin role"), "{file}: {said}");
        assert!(!bypassed(file), "{file}");
        for word in words {
            assert!(said.contains(word), "{file}: {word}");
        }
    }
    for file in ["develop-pull-requests", "tags-creation"] {
        let said = said(file);
        assert!(said.contains("admin role"), "{file}: {said}");
        assert!(!said.contains("no bypass"), "{file}: {said}");
        assert!(bypassed(file), "{file}");
    }
    let main = payload("rulesets/main.json");
    let pulls = rule(&main, "pull_request").unwrap().get("parameters");
    assert_eq!(pulls.get("allowed_merge_methods").texts(), ["merge"]);
    assert_eq!(
        pulls.get("required_approving_review_count"),
        &Json::Number(0.0)
    );

    // And of the settings.
    let settings = |file: &str| payload(&format!("settings/{file}.json"));
    let repository = settings("repository");
    assert!(protects.contains("The default branch is `develop`"));
    assert_eq!(repository.get("default_branch").text(), "develop");
    assert!(protects.contains("merged head branches are deleted"));
    assert_eq!(repository.get("delete_branch_on_merge"), &Json::Bool(true));
    assert!(protects.contains("auto-merge is off"));
    assert_eq!(repository.get("allow_auto_merge"), &Json::Bool(false));
    assert!(protects.contains("secret scanning with push protection"));
    assert!(protects.contains("pinned to a commit (`.github/settings/actions-permissions.json`"));
    assert_eq!(
        settings("actions-permissions").get("sha_pinning_required"),
        &Json::Bool(true)
    );
    assert!(protects.contains("is read-only and cannot approve a pull request"));
    assert!(protects.contains("the fork of anyone outside the repository runs no workflow"));
    assert_eq!(
        settings("actions-fork-approval")
            .get("approval_policy")
            .text(),
        "all_external_contributors"
    );
    assert!(protects.contains("only `main` deploys the site"));
    assert!(protects.contains("only for a tag `v*` and only after the maintainer approved"));
    assert!(protects.contains("no API token is stored"));
    // A release is a tag; nothing is published while the variable the workflow reads is
    // not `true`.
    assert!(protects.contains(
        "A release is a tag on `main`. `tag.yml` makes it when a merge brings `main` a version \
         that has no tag. `release.yml` checks it (its commit is on `main`, it is \
         the workspace's version, the changelog has that version), builds every crate from \
         its package and makes the GitHub release. It publishes nothing to crates.io while \
         the repository's variable `PUBLISH_TO_CRATES_IO` is not `true`, and the variable is \
         not set"
    ));
    assert!(
        read(&root().join(".github/workflows/release.yml"))
            .contains("    if: vars.PUBLISH_TO_CRATES_IO == 'true'\n")
    );

    // The one stored secret, main's alone (SFX-349), and what it could do elsewhere.
    assert!(protects.contains(
        "One secret is stored: the deploy key that pushes a release's tag (`RELEASE_TAG_KEY`). \
         One step of one workflow, `tag.yml`, reads it"
    ));
    assert!(
        protects.contains("The key that pushes a release's tag is given to runs on `main` only")
    );
    assert!(said("tags-creation").contains("by the admin role or by a deploy key only"));

    // And of the workflows: the four jobs that ask for more, the job with the identity
    // that compiles nothing, the two jobs without the lock file, the two toolchains that
    // are not the pinned one, Dependabot's days.
    assert!(protects.contains("Four jobs ask for more"));
    assert!(protects.contains("The job that holds the identity for crates.io compiles nothing."));
    assert!(protects.contains(
        "Cargo reads the committed lock file (`--locked`) in every job but two, which change \
         the dependencies on purpose: the tests at both ends of Bevy's range, and the weekly \
         check against Bevy's main branch."
    ));
    assert!(protects.contains(
        "the job that checks the declared `rust-version`, which takes the newest patch of that \
         minor version"
    ));
    let workspace = read(&root().join("Cargo.toml"));
    let declared = value(&workspace, "rust-version").unwrap().trim_matches('"');
    assert_eq!(
        declared.split('.').count(),
        2,
        "a minor version: {declared}"
    );
    let bot = read(&root().join(".github/dependabot.yml"));
    let days: Vec<&str> = bot
        .lines()
        .filter_map(|l| l.trim().strip_prefix("default-days: "))
        .collect();
    assert_eq!(days, ["7", "7"]);
    assert!(
        protects.contains(&format!(
            "each {} days after its release at the earliest",
            days[0]
        )),
        "Dependabot's days"
    );

    // What it does not enforce, said plainly.
    let unenforced = section(&text, "## What it does not enforce");
    let (_, prose) = fenced_in_lists(unenforced);
    let points: Vec<&str> = prose
        .iter()
        .filter_map(|l| l.strip_prefix("- **"))
        .map(|l| &l[..l.find("**").unwrap()])
        .collect();
    assert_eq!(
        points,
        [
            "One maintainer.",
            "`develop` can be pushed to directly by the maintainer",
            "A release is the maintainer's word, not a rule's.",
            "Nothing here holds against the maintainer's own account or token.",
            "The key that tags a release.",
            "Signatures.",
            "The first version of each crate",
            "The GPU tests",
            "What CI downloads that this repository does not pin",
            "A private repository",
        ]
    );
    let unenforced = unwrapped(unenforced);
    // A release: the admin role tags any commit, the workflow as it is here refuses a tag
    // that is not on main, and the last gate is the maintainer's own approval.
    for want in [
        "Merging a new version into `main` releases it",
        "push branches other than `main` and `develop`",
        "It cannot move or delete a tag, push to `main` or `develop`, or approve a publication. \
         But a branch can carry a workflow of its own that asks for a token with more than reading",
        "treat a lost key as write access to everything here but the account",
        "the tag does not wait for `main`'s own run of CI",
        "The tags `tag.yml` makes are not signed",
        "The admin role may put a tag `v*` on any commit",
        "refuses a tag whose commit is not on `main` and publishes only when the variable says \
         so, but a commit can carry another workflow of that name, without either",
        "While no trusted publisher is set up on crates.io, no workflow can publish there at all",
        "The variable itself can be set by anyone with collaborator access to the repository",
        "the maintainer must approve the run, and may approve their own",
    ] {
        assert!(unenforced.contains(want), "SECURITY.md: {want}");
    }
    assert!(bypassed("tags-creation"));
    assert_eq!(
        settings("environment-release").get("prevent_self_review"),
        &Json::Bool(false)
    );
    // It claims nothing a rule cannot hold: no "cannot reach".
    assert!(!text.contains("cannot reach"));
    // What CI downloads unpinned: each named.
    for want in [
        "the runner image itself",
        "the system libraries",
        "the Rust toolchain",
        "the container the cargo-deny action builds",
        "the RustSec advisory database",
        "CodeQL's analysis tools",
        "Bevy's `main` branch",
    ] {
        assert!(unenforced.contains(want), "SECURITY.md, unpinned: {want}");
    }

    // How to report (SFX-201), with the address the issue forms give.
    let report = section(&text, "## Reporting a problem");
    assert!(report.contains(&format!("<{REPOSITORY_URL}/security/advisories/new>")));
    assert!(addresses(&text).is_empty());
}

# simple-effects: run inside `devenv shell` (or with direnv).

default:
    @just --list

# fmt + clippy + the test layout and workflow lints + the guide + the site's pages + all tests + duplicate tests (= devenv test)
check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    # the core alone, without its features (the workspace build turns `ron` on; SFX-200)
    cargo clippy -p simple_effects --lib -- -D warnings
    # the adapter alone, and the editor without Avian: the workspace build turns the
    # adapter's `avian` on for both (CI's lint job runs the same four commands; SFX-200)
    cargo clippy -p bevy_simple_effects --all-targets -- -D warnings
    cargo clippy -p simple_effects_editor --all-targets --no-default-features -- -D warnings
    just lint-tests
    just lint-workflows
    just spec
    just doc
    just guide
    just pages-check
    cargo nextest run --workspace
    just test-overlap

# the API docs, every warning an error (SFX-199)
doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps

# every crate built from its package, as crates.io would get it (SFX-199; slow: builds Bevy)
package:
    cargo package --workspace --allow-dirty

# Every preset, or the ones named (the others' pictures and data stay); `--thumbs` makes only
# the thumbnails again, from the stills (no GPU). Needs a GPU and devenv's ffmpeg; about ten
# minutes for all. SFX-203, SFX-252. (`just --list` shows a comment's last line.)
# the site's stills, thumbnails, clips and data (needs a GPU), then its pages
gallery *NAMES:
    scripts/gallery.sh {{NAMES}}

# The front page, the stylesheet and a page per preset (SFX-252).
# the site's pages again from site/presets.json (no GPU)
pages:
    scripts/gallery-page.py

# fails when a committed page is not what `just pages` writes (SFX-252)
pages-check:
    scripts/gallery-page.py --check

# the presets' reference numbers again (SFX-308; a test holds the presets to them)
golden:
    cargo run -q -p simple_effects_editor -- kit --json --effects-dir crates/bevy_simple_effects/assets/effects golden | jq '.effects' > crates/simple_effects_editor/tests/golden/preset_stats.json

# every test file a module of tests/it/main.rs; no #[cfg(test)] under `[lib] test = false`
lint-tests:
    scripts/lint-tests.sh

# The workflow linters: the versions devenv.nix gives, and the ones CI's lint-workflows job
# installs (SFX-256). Change them together.
zizmor_version := "1.30.1"
actionlint_version := "1.7.12"

# zizmor (security) and actionlint (syntax, expressions) over .github/, as CI's lint-workflows
# job runs them (SFX-256), after comparing their versions. zizmor here asks GitHub nothing
# (`--offline`); CI's has a token and also asks about the pinned actions. actionlint runs
# without shellcheck and pyflakes: their versions would be the machine's.
# the workflow linters, zizmor and actionlint, over .github/
lint-workflows:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "$(zizmor --version)" != "zizmor {{zizmor_version}}" ]; then
        echo "the workflows are linted with zizmor {{zizmor_version}} (devenv.nix; ci.yml pins it), not $(zizmor --version)" >&2
        exit 1
    fi
    if [ "$(actionlint -version | head -n 1)" != "{{actionlint_version}}" ]; then
        echo "the workflows are linted with actionlint {{actionlint_version}} (devenv.nix; ci.yml pins it), not $(actionlint -version | head -n 1)" >&2
        exit 1
    fi
    zizmor --offline --pedantic --no-progress .github/
    actionlint -shellcheck= -pyflakes=

# the spec's rule coverage (docs/spec.md); `just spec SFX-012` for one rule
spec *ARGS:
    scripts/spec-coverage.py {{ARGS}}

# all tests
test *ARGS:
    cargo nextest run --workspace {{ARGS}}

# Tests another test already covers, from the call graph (SFX-343..SFX-346): fails on a
# duplicate xtask/test-overlap-accepted.toml does not accept; the report is in
# target/test-overlap/candidates.md. `just test-overlap --explain NAME` for one test.
# tests that duplicate other tests (rust-analyzer's index; cached while no source changes)
test-overlap *ARGS:
    cargo xtask test-overlap --check {{ARGS}}

# offscreen rendering tests and screenshots (needs a GPU)
test-gpu:
    FL_GPU_TESTS=1 cargo nextest run -p bevy_simple_effects -p simple_effects_editor

# the effect editor (windowed); pass editor flags, e.g. `just editor --effect missile_trail`
editor *ARGS:
    cargo run -p simple_effects_editor -- {{ARGS}}

# the editor with its control server for agents (see crates/simple_effects_editor/AGENTS.md)
editor-ctl ADDR="127.0.0.1:7878" *ARGS:
    cargo run -p simple_effects_editor -- --control {{ADDR}} {{ARGS}}

# the examples
examples:
    cargo build --workspace --examples

# The mdBook the guide is built with: the one devenv.nix gives, and the one the Pages workflow
# installs (SFX-251). Change both together.
mdbook_version := "0.5.4"

# the guide (docs/guide, SFX-251) into target/guide (book.toml's build-dir: mdBook 0.5 takes
# a --dest-dir relative to the working directory, not to the book). mdBook only logs an
# include it cannot read and still exits 0, so a WARN or ERROR line fails the recipe, as
# another mdBook version and mdBook's own failure do.
guide:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "$(mdbook --version)" != "mdbook v{{mdbook_version}}" ]; then
        echo "the guide is built with mdBook {{mdbook_version}} (devenv.nix; the workflows pin it), not $(mdbook --version)" >&2
        exit 1
    fi
    status=0
    out=$(mdbook build docs/guide 2>&1) || status=$?
    echo "$out"
    if [ "$status" -ne 0 ] || echo "$out" | grep -Eq 'WARN|ERROR'; then
        echo "the guide did not build cleanly (exit $status)" >&2
        exit 1
    fi

# the guide served at http://localhost:3000, rebuilt as its files change (its links to the
# gallery and the API docs, ../index.html and ../api/, lead nowhere there: they are pages of
# the published site)
guide-serve:
    mdbook serve docs/guide

fmt:
    cargo fmt --all

# Security

## Supported versions

The crates (`simple_effects`, `bevy_simple_effects`, `simple_effects_editor`) share one version.
Fixes go into the newest release only; before 1.0 there are no back-ported fixes.

## Reporting a problem

Please report a vulnerability **privately**, not in a public issue: on GitHub, open the
repository's **Security** tab and choose **Report a vulnerability** (GitHub's private
vulnerability reporting), or use
<https://github.com/christ0pher/simple-effects/security/advisories/new>. Say what is affected,
how to reproduce it and what it allows. The maintainer aims to answer within a week; a fix and
an advisory follow when one is ready, crediting you unless you ask otherwise.

What counts: anything in these crates that lets an effect file, a mesh asset or a message to
the editor's control server (`--control`, which listens only where you tell it to) do more
than describe and draw an effect, such as reading or writing files outside the effects
directory, running code, or crashing a game that loads untrusted effect files.

## What protects the repository

Two kinds of protection, both held by tests in
`crates/simple_effects/tests/it/packages.rs`. The workflows are what they are as soon as they
are in the repository. The settings on GitHub are files under `.github/settings/` and
`.github/rulesets/` that `scripts/github-settings.sh` sends; they are in force only once the
maintainer has applied the script, which needs a public repository
([docs/RELEASING.md](docs/RELEASING.md)): GitHub's free plan has most of them for a public
repository only. Until then this section says what is set up, not what GitHub enforces.

**The workflows**

- Every workflow's token is read-only. Four jobs ask for more, each for one thing: the Pages
  deployment, the upload of CodeQL's findings, the publication to crates.io (an identity
  token and nothing stored) and the creation of the GitHub release. The job that holds the
  identity for crates.io compiles nothing.
- One secret is stored: the deploy key that pushes a release's tag (`RELEASE_TAG_KEY`). One
  step of one workflow, `tag.yml`, reads it; that job compiles nothing and runs nothing but
  the checkout and its own two scripts.
- Every action is pinned to a commit, and no workflow runs a fork's code with more than a
  read-only token (`pull_request_target` is not used). No expression is pasted into a
  script, so text a pull request's author chooses does not become part of one.
- Runner images are named by their version, and every job has a time limit. Cargo reads the
  committed lock file (`--locked`) in every job but two, which change the dependencies on
  purpose: the tests at both ends of Bevy's range, and the weekly check against Bevy's main
  branch. The tools CI installs have exact versions; the Rust toolchain is the pinned one,
  but for the job that checks the declared `rust-version`, which takes the newest patch of
  that minor version, and for the check against Bevy's main branch, which takes the newest
  stable Rust.
- `cargo deny check` (`deny.toml`): RustSec advisories, yanked crates, allowed licences,
  crates from crates.io only. zizmor and actionlint check the workflows themselves, CodeQL
  the workflows and the Rust sources (once the repository is public).
- Dependabot proposes weekly updates of the Cargo dependencies and the actions, each 7 days
  after its release at the earliest; security updates do not wait.
- A release is a tag on `main`. `tag.yml` makes it when a merge brings `main` a version that
  has no tag. `release.yml` checks it (its commit is on `main`, it is the
  workspace's version, the changelog has that version), builds every crate from its package
  and makes the GitHub release. It publishes nothing to crates.io while the repository's
  variable `PUBLISH_TO_CRATES_IO` is not `true`, and the variable is not set: the crates
  are not on crates.io yet. Once it is, the publication goes through crates.io's trusted
  publishing: no API token is stored in the repository or on GitHub.

**The branches and tags, once the script is applied** (Rulesets)

- `main` (`.github/rulesets/main.json`): no deletion, no forced push, changes only by pull
  request, merged as a merge commit once every job of CI and CodeQL has passed. The ruleset
  has no bypass, for the maintainer either.
- `develop` (`.github/rulesets/develop.json`): no deletion and no forced push; no bypass.
- `develop` (`.github/rulesets/develop-pull-requests.json`): changes by pull request with the
  same checks passed. The repository's admin role bypasses this ruleset: see below.
- Tags `v*` (`.github/rulesets/tags.json`): a tag is not moved and not deleted; no bypass.
- Tags `v*` (`.github/rulesets/tags-creation.json`): a tag is created by the admin role or by
  a deploy key only (both bypass the rule that forbids creating one).

**The repository's settings, once the script is applied**

- The default branch is `develop`; merged head branches are deleted; auto-merge is off
  (`.github/settings/repository.json`).
- Dependabot alerts and security updates, secret scanning with push protection
  (`.github/settings/security.json`), private vulnerability reporting.
- Actions: only GitHub's own actions and the ones the workflows name may run, pinned to a
  commit (`.github/settings/actions-permissions.json`,
  `.github/settings/actions-selected.json`); the workflows' token is read-only and cannot
  approve a pull request (`.github/settings/actions-workflow.json`); a pull request from the
  fork of anyone outside the repository runs no workflow before the maintainer approved it
  (`.github/settings/actions-fork-approval.json`).
- Pages is built by the workflow (`.github/settings/pages.json`), and only `main` deploys the
  site (`.github/settings/environment-github-pages.json`,
  `.github/settings/environment-github-pages-policy.json`).
- The key that pushes a release's tag is given to runs on `main` only
  (`.github/settings/environment-release-tag.json`,
  `.github/settings/environment-release-tag-policy.json`).
- The publication to crates.io runs only for a tag `v*` and only after the maintainer
  approved the run (`.github/settings/environment-release.json`,
  `.github/settings/environment-release-policy.json`).

## What it does not enforce

- **One maintainer.** A pull request needs no approving review: there is nobody else to give
  one, and GitHub does not let an author approve their own pull request. The checks are the
  only review a rule asks for.
- **`develop` can be pushed to directly by the maintainer** (the admin role's bypass above),
  and by agents working with the maintainer's rights. Such a commit is on `develop` before
  CI has run on it. `main` takes it only through a pull request whose checks nobody
  bypasses.
- **A release is the maintainer's word, not a rule's.** Merging a new version into `main`
  releases it: the checks must have passed, and nobody else is asked. They are the pull
  request's checks, which may be older than the last change of `main`; the tag does not wait
  for `main`'s own run of CI. The admin role may put a tag `v*` on any commit, and the tag
  starts the `release.yml` of that commit. The workflow as it is
  here refuses a tag whose commit is not on `main` and publishes only when the variable
  says so, but a commit can carry another workflow of that name, without either. While no
  trusted publisher is set up on crates.io, no workflow can publish there at all. Once one
  is, what stands between such a tag and crates.io is the environment: the maintainer must
  approve the run, and may approve their own. So the last gate is the maintainer looking at
  what they approve; crates.io ties its trust to the repository, the workflow's file name
  and the environment, not to the workflow's content. The variable itself can be set by
  anyone with collaborator access to the repository.
- **Nothing here holds against the maintainer's own account or token.** A personal
  repository's owner can edit or remove every ruleset and setting, create tags and approve
  deployments. The rules guard against mistakes, against a compromised workflow or
  dependency and against anyone with less than the owner's rights; the account itself is
  guarded by its two-factor authentication, which no file here can show.
- **The key that tags a release.** Whoever has it can create a tag `v*` on any commit, with
  what the point above says of such a tag, and push branches other than `main` and `develop`.
  It cannot move or delete a tag, push to `main` or `develop`, or approve a publication. But a
  branch can carry a workflow of its own that asks for a token with more than reading: such a
  token can change or delete the GitHub releases, report a check under a required name and
  merge a pull request. So treat a lost key as write access to everything here but the
  account: delete it on GitHub at once (it does not expire). The environment keeps it to runs
  on `main`.
- **Signatures.** The tags `tag.yml` makes are not signed (the ones made by hand
  before it are); no rule requires signed commits or tags, and the release workflow does not
  check a signature.
- **The first version of each crate** on crates.io will be published by hand with an API
  token that lives a day, because trusted publishing needs a crate that exists
  (docs/RELEASING.md).
- **The GPU tests** do not run in CI (the runners have no GPU); the maintainer runs them
  before a release.
- **What CI downloads that this repository does not pin**: the runner image itself, which
  GitHub rebuilds under the same name; the system libraries from the runner's package
  manager; the Rust toolchain, which rustup fetches (the version is pinned, the download is
  rustup's); the container the cargo-deny action builds at each run (its base image is
  pinned by the action, its packages and the cargo-deny program are fetched without a
  checksum); the RustSec advisory database, the newest at each run on purpose; CodeQL's
  analysis tools, which its action takes from the runner image or fetches; and Bevy's `main`
  branch in the weekly check, on purpose.
  The tools the install action fetches are checked against the checksums that action
  carries, actionlint against the one written in the workflow.
- **A private repository** has none of the settings above on the free plan, and CodeQL's
  analysis and the Pages deployment are skipped while it is private.

# Releasing

The checklist a maintainer follows for a release of the three crates (`simple_effects`,
`bevy_simple_effects`, `simple_effects_editor`; one version for all). The rules behind it are
SFX-253 (the branches), SFX-254 (the settings on GitHub) and SFX-258 (the release workflow) in
[spec.md](spec.md); what protects the repository and what does not is in
[SECURITY.md](../SECURITY.md).

In short: the version and the changelog on `develop`, a pull request from `develop` into
`main`, a signed tag `vX.Y.Z` on `main`, and
[release.yml](../.github/workflows/release.yml) does the rest. The first time, in this order:
the repository public, the settings applied, the crates published by hand, then the tag.

## Once, before the first release

1. **`develop` is on GitHub.** The branch must be there before it can be the default branch
   and before the first pull request into `main`:

   ```sh
   git push -u origin develop
   ```

2. **The repository is public.** On GitHub's free plan the rulesets, secret scanning, private
   vulnerability reporting, the approval of forks' workflows, Pages and the environments exist
   only for a public repository.
3. **The settings.** Everything GitHub lets a program set is in one script, with its payloads
   under `.github/settings/` and `.github/rulesets/`:

   ```sh
   scripts/github-settings.sh christ0pher/simple-effects            # prints what it would send
   scripts/github-settings.sh christ0pher/simple-effects --apply    # sends it
   scripts/github-settings.sh christ0pher/simple-effects            # reads the settings back
   ```

   Read the first run's output before the second. The script refuses a private repository
   and a repository without the branches `develop` and `main`. The third run shows what is
   there: every ruleset must read "as its file", and no active ruleset may be without a
   file. Run the script again whenever a payload changed, and after a job of a workflow was
   renamed (the rulesets name the jobs).
4. **Pages.** The script switches Pages to "built by a workflow" and lets only `main` deploy.
   The site appears with the next push to `main`, or run the workflow by hand: on GitHub,
   Actions, "Pages", "Run workflow", branch `main`.
5. **What no script sets.** Two-factor authentication on the maintainer's GitHub account
   (crates.io has no login of its own: it signs in through GitHub, so that account guards the
   crates too); a signing key for tags, known to GitHub (Settings, "SSH and GPG keys"), so a
   tag shows as verified.

## What the rules mean for the work

- **A red `develop` freezes `main`.** `main` takes a pull request only when all 13 required
  checks have passed, and its ruleset has no bypass. While a job fails on `develop`, nothing
  can be released, and a fix for a released version waits too if the same job fails on its
  branch. The owner's only way around is to edit the ruleset, which is the thing the ruleset
  is there to make deliberate.
- **CodeQL runs for the first time once the repository is public.** Its two jobs are among
  the required checks, so the first pull request after the settings are applied shows
  whether the analysis of the Rust sources works here and how long it takes. If it does not,
  the two `analyze` checks leave both ruleset files, and the script is applied again.
- **A renamed job needs the script.** The rulesets name the jobs. After a rename, a branch
  cut before it (a `hotfix/…` from an older `main`) still reports the old names, and its
  pull request waits for the new ones for ever: bring the workflow's change into that branch.

## Every release

1. **On `develop`: the version.** In the top-level `Cargo.toml`, `version` under
   `[workspace.package]` and the `version` of `simple_effects` and `bevy_simple_effects`
   under `[workspace.dependencies]` (a test holds the three equal). Then the lock file, which
   CI reads with `--locked`:

   ```sh
   cargo update --workspace
   ```

2. **On `develop`: the changelog and the texts.** In `CHANGELOG.md` the section
   `## [Unreleased]` becomes `## [X.Y.Z]` with the date, and a new, empty `## [Unreleased]`
   goes above it. The compatibility tables in the crates' READMEs and the install lines in
   the guide's "Getting started" name the new version; the site's front page takes them from
   the guide:

   ```sh
   just pages
   ```

3. **On `develop`: the checks.**

   ```sh
   just check
   just test-gpu     # CI has no GPU
   just package      # every crate built from its package, as crates.io gets it (slow)
   ```

4. **The pull request** from `develop` into `main`, named after the version. Every check
   must pass: all 13 are required, and nobody bypasses them on `main`. `main` takes merge
   commits only. Merge it.
5. **Only for a crate's first version:** do "The first publication of a crate" below now,
   before the tag. Trusted publishing needs a crate that exists, so a tag pushed first would
   start a release whose publication fails.
6. **The tag**, signed, on the merge commit:

   ```sh
   git switch main
   git pull --ff-only
   git tag -s vX.Y.Z -m "simple-effects X.Y.Z"
   git push origin vX.Y.Z
   ```

   A tag `v*` cannot be moved or deleted afterwards. A mistake is mended by the next
   version, not by a new tag of the same name.
7. **The workflow** `release.yml` starts with the tag:
   - *the tag is a release of main*: the tag's commit is on `main`, the tag is the
     workspace's version, `CHANGELOG.md` has that version's section;
   - *every crate builds from its package*: the build, in a job that has no identity and no
     access to the environment;
   - *publish to crates.io*: waits for the maintainer's approval (on GitHub: Actions, the
     run, "Review deployments", the environment `release`), then publishes the crates whose
     version is not on crates.io yet, in the order `simple_effects`, `bevy_simple_effects`,
     `simple_effects_editor`. It holds no stored token: crates.io's trusted publishing gives
     it one for half an hour. Look at what you approve: the approval is the last gate
     (SECURITY.md);
   - *the GitHub release*: the release `vX.Y.Z` with the changelog's section as its notes.

   A run that failed half way can be run again: what is published is left alone.
8. **Back to `develop`.** `main` is now one merge commit ahead; `develop` takes it (a
   fast-forward while nothing new is on `develop`), so nothing on `main` is missing there:

   ```sh
   git switch develop
   git merge main
   git push origin develop
   ```

## The first publication of a crate

Trusted publishing works only for a crate that is on crates.io already: its first version is
published with an API token. So for the first release, after step 4 above and with the merge
commit of `main` checked out:

1. A token from crates.io (Account Settings, "API Tokens": the scope `publish-new` alone, an
   expiry of a day), given to cargo with `cargo login`.
2. The three crates, in this order; each must be in the index before the next one, and cargo
   waits for that:

   ```sh
   cargo publish -p simple_effects --locked
   cargo publish -p bevy_simple_effects --locked
   cargo publish -p simple_effects_editor --locked
   ```

3. On crates.io, for each of the three crates: Settings, "Trusted Publishing", "Add", GitHub,
   with the repository owner `christ0pher`, the repository `simple-effects`, the workflow
   `release.yml` and the environment `release`.
4. Then, in the same place and for each crate, "Require trusted publishing for all new
   versions": from then on crates.io rejects a version published with an API token. Only
   after step 3: with the setting on and no publisher configured, the crate takes no new
   version at all.
5. The token revoked on crates.io, and `cargo logout`.
6. The tag, as in step 6 above. The workflow finds the three versions on crates.io, publishes
   nothing and makes the GitHub release. From the next version on it publishes.

## Afterwards

- crates.io shows the version of each crate, and docs.rs has built its documentation.
- The GitHub release is there, with the changelog's section.
- The Pages workflow ran for the push to `main`, and the site shows the new version's install
  lines.
- `scripts/github-settings.sh christ0pher/simple-effects` prints the settings as they are;
  every ruleset reads "as its file".
- The crates' READMEs and the guide no longer say that the crates are not on crates.io.

## A fix for a released version

A branch `hotfix/NAME` from `main` with the fix, the new version and its changelog section;
a pull request into `main` (besides `develop`, `main` takes only branches named `release/…`
and `hotfix/…`); then the tag as above, and step 8, so the fix is on `develop` too.

A version that must not be used any more is yanked (`cargo yank`), not deleted: crates.io
never gives a version's number to other contents.

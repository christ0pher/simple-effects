# Releasing

The checklist a maintainer follows for a release of the three crates (`simple_effects`,
`bevy_simple_effects`, `simple_effects_editor`; one version for all). The rules behind it are
SFX-199 (the version in the texts), SFX-253 (the branches), SFX-254 (the settings on GitHub),
SFX-258 (the release workflow) and SFX-349 (the tag) in [spec.md](spec.md); what protects the repository and
what does not is in [SECURITY.md](../SECURITY.md).

Merging the release's pull request into `main` is the release.
[tag.yml](../.github/workflows/tag.yml) puts the tag `vX.Y.Z` on the merge, and the tag starts
[release.yml](../.github/workflows/release.yml), which checks it, builds every crate from its
package and makes the GitHub release. The crates are not published to crates.io with it:
people depend on the tag. Publishing to crates.io is a later step of its own, at the end of
this file.

## A release

1. **On `develop`: the version.** In the top-level `Cargo.toml`, `version` under
   `[workspace.package]` and the `version` of `simple_effects` and `bevy_simple_effects`
   under `[workspace.dependencies]` (a test holds the three equal). Then the lock file, which
   CI reads with `--locked`:

   ```sh
   cargo update --workspace
   ```

2. **On `develop`: the changelog and the texts.** In `CHANGELOG.md` the section
   `## [Unreleased]` becomes `## [X.Y.Z] - YYYY-MM-DD`, and a new, empty `## [Unreleased]`
   goes above it. The lines that say how to get the crates name the tag: in the top-level
   README, the three crates' READMEs (with their compatibility tables), the guide's "Getting
   started" and "Working with an agent", the editor's `AGENTS.md`, the root's `AGENTS.md`
   and the skill `effect-live-session`. A test holds every one of them to the workspace's
   version, so `just check` names the ones that were forgotten. The site's front page takes
   its lines from the guide:

   ```sh
   just pages
   ```

3. **On `develop`: the checks.**

   ```sh
   just check
   just test-gpu     # CI has no GPU
   just package      # every crate built from its package (slow)
   ```

4. **`develop` into `main`.** Which way depends on whether the rulesets are applied (see
   "Once the repository is public").

   While they are not (the repository is private, or the script has not been applied),
   `main` is moved forward by a push, without a merge commit:

   ```sh
   git switch main
   git merge --ff-only develop
   git push origin main
   ```

   Once they are, `main` takes no push: open a pull request from `develop` into `main`,
   named after the version. Every check must pass: all 14 are required, and nobody bypasses
   them on `main`. `main` takes merge commits only. **Merge it: that is the release**, and the
   last thing done by hand but step 7.
5. **The tag** is made by `tag.yml`, which runs for the push to `main`: the workspace's version
   has no tag yet and the changelog has its section, so it pushes `vX.Y.Z` on that commit. A
   push to `main` with a version that is tagged already releases nothing, and the run says so
   in a warning: step 1 was forgotten. Where the run fails
   (the key is missing or was replaced), mend it and run it again, or tag by hand ("Tagging by
   hand" below).

   Once the rulesets are applied a tag `v*` cannot be moved or deleted. A mistake is mended
   by the next version, not by a new tag of the same name.
6. **The workflow** `release.yml` starts with the tag:
   - *the tag is a release of main*: the tag's commit is on `main`, the tag is the
     workspace's version, `CHANGELOG.md` has that version's section;
   - *every crate builds from its package*: the build, in a job that has no identity and no
     access to an environment;
   - *publish to crates.io*: skipped. It runs only when the repository's variable
     `PUBLISH_TO_CRATES_IO` is `true` ("Publishing to crates.io, later");
   - *the GitHub release*: the release `vX.Y.Z` with the changelog's section as its notes.
     It does not wait for a publication.

   A run that failed half way can be run again.
7. **Back to `develop`**, where `main` got a merge commit (the pull request's): `develop`
   takes it, so nothing on `main` is missing there. This matters most after a release from a
   branch `release/…`: the version's commit is not on `develop` either. The summary of
   `tag.yml`'s run links the pull request that does it; merge that one with a merge commit. Or
   by a push, which the admin role may do. After a fast-forward push the two branches are the
   same commit already.

   ```sh
   git switch develop
   git pull --ff-only
   git fetch origin
   git merge origin/main
   git push origin develop
   ```

## The key that tags a release

`tag.yml` pushes the tag with a deploy key: an SSH key that is good for this repository alone.
Once, and only after `scripts/github-settings.sh … --apply` made the environment `release-tag`
(before that nothing keeps the secret to `main`) and the rule that lets a deploy key create
tags `v*`; in bash (on Windows, Git Bash: PowerShell has no `<`):

```sh
ssh-keygen -t ed25519 -N "" -C "tags a release" -f release-tag-key
gh repo deploy-key add release-tag-key.pub --title "tags a release" --allow-write --repo christ0pher/simple-effects
gh secret set RELEASE_TAG_KEY --env release-tag --repo christ0pher/simple-effects < release-tag-key
rm release-tag-key release-tag-key.pub
```

The private half is then nowhere but in the environment's secret, which only a run on `main`
can read. Have no other deploy key with write access: the rule names deploy keys, not this
one. To replace the key, do the same again and delete the old one (Settings, "Deploy keys").

## Tagging by hand

For a release `tag.yml` did not tag; the admin role may create a tag `v*`. On the commit
`main` is at on GitHub, signed:

```sh
git fetch origin
git tag -s vX.Y.Z -m "simple-effects X.Y.Z" origin/main
git tag -v vX.Y.Z
git push origin vX.Y.Z
```

`git tag -s` signs with the key git is told about, an SSH key or a GPG key. Once, in this
repository (or with `--global` for every repository):

```sh
# an SSH key (git 2.34 or later): the public key's file
git config gpg.format ssh
git config user.signingkey ~/.ssh/KEY.pub

# or a GPG key: its id
git config --unset gpg.format
git config user.signingkey KEYID
```

`git tag -v vX.Y.Z` verifies a tag. For a GPG key that needs nothing more. For an SSH key
git must know whose keys to trust: a file with a line for each signer, the signer's address
as in `user.email` followed by the public key, named in `gpg.ssh.allowedSignersFile`;
without it git cannot verify an SSH signature and says so.

```sh
git config gpg.ssh.allowedSignersFile ~/.ssh/allowed_signers
```

GitHub shows the tag as verified when the public key is on the maintainer's account: a GPG
key under Settings, "SSH and GPG keys"; an SSH key in the same place, added as a signing
key (a key that is there for authentication can be added a second time for signing).
Nothing in the repository or the workflow checks the signature (SECURITY.md).

## Once the repository is public

On GitHub's free plan the rulesets, secret scanning, private vulnerability reporting, the
approval of forks' workflows, Pages and the environments exist only for a public repository.

1. **`develop` is on GitHub**, so it can be the default branch:

   ```sh
   git push -u origin develop
   ```

2. **The settings.** Everything GitHub lets a program set is in one script, with its payloads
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
3. **Pages.** The script switches Pages to "built by a workflow" and lets only `main` deploy.
   The site appears with the next push to `main`, or run the workflow by hand: on GitHub,
   Actions, "Pages", "Run workflow", branch `main`.
4. **What no script sets.** Two-factor authentication on the maintainer's GitHub account;
   the key that tags a release ("The key that tags a release"); the signing key on that
   account, for a tag made by hand ("Tagging by hand").

From then on `main` is changed by pull requests only (step 4 of a release), a tag `v*`
stays where it is, and what the next section says holds.

## What the rules mean for the work

- **A red `develop` freezes `main`.** `main` takes a pull request only when all 14 required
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

## Publishing to crates.io, later

Nothing reaches crates.io while the repository's variable `PUBLISH_TO_CRATES_IO` is not
`true`, and it is not set. To publish from a version on: the repository is public and its
settings are applied (the publication runs in the environment `release`, which the script
makes); then, in this order, after a release and with its tag checked out (`git fetch
origin --tags`, then `git switch --detach vX.Y.Z`):

1. **Each crate's first version, by hand.** Trusted publishing works only for a crate that
   is on crates.io already. A token from crates.io (Account Settings, "API Tokens": the
   scope `publish-new` alone, an expiry of a day), given to cargo with `cargo login`; then
   the three crates in this order, each in the index before the next one (cargo waits for
   that):

   ```sh
   cargo publish -p simple_effects --locked
   cargo publish -p bevy_simple_effects --locked
   cargo publish -p simple_effects_editor --locked
   ```

2. **The trusted publishers.** On crates.io, for each of the three crates: Settings,
   "Trusted Publishing", "Add", GitHub, with the repository owner `christ0pher`, the
   repository `simple-effects`, the workflow `release.yml` and the environment `release`.
3. **Nothing but trusted publishing.** In the same place and for each crate, "Require
   trusted publishing for all new versions": from then on crates.io rejects a version
   published with an API token. Only after step 2: with the setting on and no publisher
   configured, the crate takes no new version at all.
4. The token revoked on crates.io, and `cargo logout`.
5. **The variable**, which switches the workflow's publication on:

   ```sh
   gh variable set PUBLISH_TO_CRATES_IO --body true --repo christ0pher/simple-effects
   ```

   From then on a tag's publication waits for the maintainer's approval (on GitHub:
   Actions, the run, "Review deployments", the environment `release`). Look at what you
   approve: the approval is the last gate (SECURITY.md).
6. **The texts.** The lines that say how to get the crates become the registry's (a crate
   by its version, the editor by its name alone), and with them the rule that holds them
   (SFX-199) and its test.
7. The next release, as above: from it on the workflow publishes,
   in the order `simple_effects`, `bevy_simple_effects`, `simple_effects_editor`, with a
   token crates.io gives it for half an hour; no token is stored.

## Afterwards

- The GitHub release is there, with the changelog's section.
- A project that depends on the tag builds: the dependency line of the adapter's README in
  a fresh project, and the editor's `cargo install` line.
- Once Pages is on: the Pages workflow ran for the push to `main`, and the site shows the
  new version's lines.
- Once the settings are applied: `scripts/github-settings.sh christ0pher/simple-effects`
  prints the settings as they are; every ruleset reads "as its file".
- Once the crates are published: crates.io shows the version of each crate, and docs.rs has
  built its documentation.

## A fix for a released version

A branch `hotfix/NAME` from `main` with the fix, the new version and its changelog section;
into `main` as `develop` goes (a pull request once the rulesets are applied: besides
`develop`, `main` takes only branches named `release/…` and `hotfix/…`), which tags and
releases it; then step 7, so the fix is on `develop` too.

A version that must not be used any more stays a tag; once it is on crates.io it is yanked
there (`cargo yank`), not deleted: crates.io never gives a version's number to other
contents.

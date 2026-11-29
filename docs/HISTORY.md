# History before the release

The public repository starts from one commit: the library as it was on 2026-11-29, when it was
prepared for its release as open source. What led there is written down here in two parts,
each **newest first**, each commit with its full message and the files it changed. The
`Co-Authored-By` and `Claude-Session` trailers are left out. Later history is this repository's
`git log`. Search all of it with `scripts/history.py` (skill `history-search`).

1. **This repository before its release** (103 commits, 2026-10-30 to 2026-11-29,
   from unit SE2f to REL6): the commits of the private repository this one replaces. Their
   hashes exist only there; `docs/STATUS.md` names units by them.
2. **The Freelancer port's repository** (christ0pher/flx, private; branch `simple-effects`,
   units SE0 to SE2e): where the library was built first. This repository started from its
   state at `f2ef559` (`docs/STATUS.md`, row SE2f). Paths are as they are in this repository;
   files of the port that stayed there are marked `(flx)`. Hashes refer to christ0pher/flx.

# This repository before its release

## 9c0465a6 2026-11-29 REL6: security for the release (SFX-254..SFX-259)

```text
scripts/github-settings.sh holds everything that is set on GitHub at the
release, with its payloads as files: the default branch, rulesets for main,
develop and the tags v*, secret scanning with push protection, private
vulnerability reports, the Actions policy, the Pages and release environments.
It only prints what it would send; --apply refuses a repository that is not
public and reads every setting back against its file.

Workflows: fixed runner images, --locked, exact tool versions, a time limit on
every job, a seven-day Dependabot cooldown, zizmor and actionlint in CI and in
just check, CodeQL for the workflows and the Rust sources, and a release
workflow that publishes the three crates by trusted publishing in a job that
compiles nothing. just check now runs all of CI's clippy commands.

docs/RELEASING.md is the release checklist; SECURITY.md says what protects the
repository once the script is applied and what does not hold against the
maintainer's own account. Nothing was changed on GitHub.

just check 1043/1043, spec coverage 259/259.
```

Files: `.github/actionlint.yaml`, `.github/dependabot.yml`, `.github/rulesets/develop-pull-requests.json`, `.github/rulesets/develop.json`, `.github/rulesets/main.json`, `.github/rulesets/tags-creation.json`, `.github/rulesets/tags.json`, `.github/settings/actions-fork-approval.json`, `.github/settings/actions-permissions.json`, `.github/settings/actions-selected.json`, `.github/settings/actions-workflow.json`, `.github/settings/environment-github-pages-policy.json`, `.github/settings/environment-github-pages.json`, `.github/settings/environment-release-policy.json`, `.github/settings/environment-release.json`, `.github/settings/pages.json`, `.github/settings/repository.json`, `.github/settings/security.json`, `.github/workflows/bevy-main.yml`, `.github/workflows/ci.yml`, `.github/workflows/codeql.yml`, `.github/workflows/pages.yml`, `.github/workflows/release.yml`, `CHANGELOG.md`, `CLAUDE.md`, `CONTRIBUTING.md`, `README.md`, `SECURITY.md`, `crates/simple_effects/tests/it/packages.rs`, `devenv.nix`, `docs/RELEASING.md`, `docs/STATUS.md`, `docs/spec.md`, `justfile`, `scripts/github-settings.sh`

## 4a0e3436 2026-11-29 Fix the two red CI jobs: an ungated physics test, Windows line ends (SFX-028)

```text
The editor's test of a body sweeping through dust needs the avian feature and
was built without it by CI's clippy run with no default features; it is gated
on the feature now and still runs by default.

io::to_ron ended its lines with the RON writer's default, \r\n on Windows, so
the packs' saved-file tests failed there. Saved files end their lines with \n
on every platform; SFX-028 says so and a test holds it. Not run on Windows.
```

Files: `CHANGELOG.md`, `crates/simple_effects/src/io.rs`, `crates/simple_effects/tests/it/authoring.rs`, `crates/simple_effects_editor/tests/it/gpu.rs`, `docs/spec.md`

## d3da4619 2026-11-29 REL5: two branches and the files a contributor meets (SFX-253)

```text
develop is where the work and its pull requests go; main holds releases only.
CI runs for both, Pages for main, Dependabot targets develop, and a job fails
a pull request into main that does not come from this repository's develop,
release/* or hotfix/*.

CONTRIBUTING.md, a code of conduct that adopts the Contributor Covenant 2.1 by
reference, issue forms, a pull-request template and CODEOWNERS. Nine tests hold
them to the justfile, the workflows and each other; one of them fails on any
e-mail address in a file of the repository.

just check 1027/1027, spec coverage 253/253.
```

Files: `.github/CODEOWNERS`, `.github/ISSUE_TEMPLATE/bug_report.yml`, `.github/ISSUE_TEMPLATE/config.yml`, `.github/ISSUE_TEMPLATE/feature_request.yml`, `.github/PULL_REQUEST_TEMPLATE.md`, `.github/dependabot.yml`, `.github/workflows/ci.yml`, `.github/workflows/pages.yml`, `AGENTS.md`, `CHANGELOG.md`, `CLAUDE.md`, `CODE_OF_CONDUCT.md`, `CONTRIBUTING.md`, `README.md`, `crates/simple_effects/tests/it/packages.rs`, `docs/STATUS.md`, `docs/guide/src/determinism.md`, `docs/spec.md`

## ba78d7f6 2026-11-29 REL4: the site, a front page, a page per preset and three clips (SFX-252)

```text
A front page with the install lines, three looping clips (campfire,
vacuum_explosion, wind_gust_debris) and a card per preset; a page per preset
with its controls as a table, the spawn snippet and its measured cost.

Stills are lossless WebP now (SFX-203 amended; lossy WebP shows bands in the
dark gradients), the cards use small lossy thumbnails. The clips are rendered
frame by frame over the control server and encoded with ffmpeg: an MP4 for
the pages, an animated WebP for the README.

scripts/gallery.sh writes one data file from the library's parser and the
editor's numbers; scripts/gallery-page.py generates all HTML from it, and
just check and CI fail when the committed pages differ. Tests hold the data
to the effect files, the snippet, the markup, every local reference and the
size budgets.

just check 1018/1018, spec coverage 252/252.
```

Files: `.gitattributes`, `.github/workflows/ci.yml`, `.github/workflows/pages.yml`, `CHANGELOG.md`, `CLAUDE.md`, `README.md`, `crates/bevy_simple_effects/README.md`, `crates/simple_effects/tests/it/packages.rs`, `devenv.nix`, `docs/STATUS.md`, `docs/guide/src/introduction.md`, `docs/guide/src/presets.md`, `docs/spec.md`, `justfile`, `scripts/gallery-page.py`, `scripts/gallery.sh`, `site/clips/campfire.mp4`, `site/clips/campfire.webp`, `site/clips/vacuum_explosion.mp4`, `site/clips/vacuum_explosion.webp`, `site/clips/wind_gust_debris.mp4`, `site/clips/wind_gust_debris.webp`, `site/effects/aurora.html`, `site/effects/buff_aura.html`, `site/effects/bullet_impact.html`, `site/effects/burning.html`, `site/effects/campfire.html`, `site/effects/cloak_shimmer.html`, `site/effects/debuff_aura.html`, `site/effects/dust_motes.html`, `site/effects/dust_puff.html`, `site/effects/energy_tether.html`, `site/effects/explosion.html`, `site/effects/falling_leaves.html`, `site/effects/fireflies.html`, `site/effects/fl_beam.html`, `site/effects/fl_particle_burst.html`, `site/effects/fountain.html`, `site/effects/frozen.html`, `site/effects/galaxy_vortex.html`, `site/effects/hail.html`, `site/effects/heal_levelup.html`, `site/effects/laser_beam.html`, `site/effects/lava_embers.html`, `site/effects/lightning_arc.html`, `site/effects/lightning_strike.html`, `site/effects/magic_impact.html`, `site/effects/magic_projectile.html`, `site/effects/marker_column.html`, `site/effects/marker_ping.html`, `site/effects/meteor.html`, `site/effects/missile_trail.html`, `site/effects/muzzle_flash.html`, `site/effects/pickup_sparkle.html`, `site/effects/poisoned.html`, `site/effects/portal.html`, `site/effects/rain.html`, `site/effects/rock_impact.html`, `site/effects/sandstorm_dust_devil.html`, `site/effects/shield_bubble.html`, `site/effects/shield_hit.html`, `site/effects/smoke_plume.html`, `site/effects/smoke_trail.html`, `site/effects/snow.html`, `site/effects/sparks.html`, `site/effects/spell_charge.html`, `site/effects/spirit_ribbons.html`, `site/effects/splash.html`, `site/effects/steam_vent.html`, `site/effects/storm_cloud.html`, `site/effects/stunned.html`, `site/effects/tesla_coil.html`, `site/effects/thruster_flame.html`, `site/effects/torch_candle.html`, `site/effects/tractor_beam.html`, `site/effects/underwater_bubbles.html`, `site/effects/vacuum_explosion.html`, `site/effects/vortex.html`, `site/effects/warp_tunnel.html`, `site/effects/water_spray.html`, `site/effects/wind_gust_debris.html`, `site/gallery/aurora.png`, `site/gallery/aurora.webp`, `site/gallery/buff_aura.png`, `site/gallery/buff_aura.webp`, `site/gallery/bullet_impact.png`, `site/gallery/bullet_impact.webp`, `site/gallery/burning.png`, `site/gallery/burning.webp`, `site/gallery/campfire.png`, `site/gallery/campfire.webp`, `site/gallery/cloak_shimmer.png`, `site/gallery/cloak_shimmer.webp`, `site/gallery/debuff_aura.png`, `site/gallery/debuff_aura.webp`, `site/gallery/dust_motes.png`, `site/gallery/dust_motes.webp`, `site/gallery/dust_puff.png`, `site/gallery/dust_puff.webp`, `site/gallery/energy_tether.png`, `site/gallery/energy_tether.webp`, `site/gallery/explosion.png`, `site/gallery/explosion.webp`, `site/gallery/falling_leaves.png`, `site/gallery/falling_leaves.webp`, `site/gallery/fireflies.png`, `site/gallery/fireflies.webp`, `site/gallery/fl_beam.webp`, `site/gallery/fl_particle_burst.png`, `site/gallery/fl_particle_burst.webp`, `site/gallery/fountain.png`, `site/gallery/fountain.webp`, `site/gallery/frozen.png`, `site/gallery/frozen.webp`, `site/gallery/galaxy_vortex.png`, `site/gallery/galaxy_vortex.webp`, `site/gallery/hail.png`, `site/gallery/hail.webp`, `site/gallery/heal_levelup.png`, `site/gallery/heal_levelup.webp`, `site/gallery/laser_beam.png`, `site/gallery/laser_beam.webp`, `site/gallery/lava_embers.png`, `site/gallery/lava_embers.webp`, `site/gallery/lightning_arc.png`, `site/gallery/lightning_arc.webp`, `site/gallery/lightning_strike.png`, `site/gallery/lightning_strike.webp`, `site/gallery/magic_impact.png`, `site/gallery/magic_impact.webp`, `site/gallery/magic_projectile.png`, `site/gallery/magic_projectile.webp`, `site/gallery/marker_column.png`, `site/gallery/marker_column.webp`, `site/gallery/marker_ping.png`, `site/gallery/marker_ping.webp`, `site/gallery/meteor.png`, `site/gallery/meteor.webp`, `site/gallery/missile_trail.png`, `site/gallery/missile_trail.webp`, `site/gallery/muzzle_flash.png`, `site/gallery/muzzle_flash.webp`, `site/gallery/pickup_sparkle.png`, `site/gallery/pickup_sparkle.webp`, `site/gallery/poisoned.png`, `site/gallery/poisoned.webp`, `site/gallery/portal.png`, `site/gallery/portal.webp`, `site/gallery/rain.png`, `site/gallery/rain.webp`, `site/gallery/rock_impact.png`, `site/gallery/rock_impact.webp`, `site/gallery/sandstorm_dust_devil.png`, `site/gallery/sandstorm_dust_devil.webp`, `site/gallery/shield_bubble.png`, `site/gallery/shield_bubble.webp`, `site/gallery/shield_hit.png`, `site/gallery/shield_hit.webp`, `site/gallery/smoke_plume.png`, `site/gallery/smoke_plume.webp`, `site/gallery/smoke_trail.png`, `site/gallery/smoke_trail.webp`, `site/gallery/snow.png`, `site/gallery/snow.webp`, `site/gallery/sparks.png`, `site/gallery/sparks.webp`, `site/gallery/spell_charge.png`, `site/gallery/spell_charge.webp`, `site/gallery/spirit_ribbons.png`, `site/gallery/spirit_ribbons.webp`, `site/gallery/splash.png`, `site/gallery/splash.webp`, `site/gallery/steam_vent.png`, `site/gallery/steam_vent.webp`, `site/gallery/storm_cloud.png`, `site/gallery/storm_cloud.webp`, `site/gallery/stunned.png`, `site/gallery/stunned.webp`, `site/gallery/tesla_coil.png`, `site/gallery/tesla_coil.webp`, `site/gallery/thruster_flame.png`, `site/gallery/thruster_flame.webp`, `site/gallery/torch_candle.png`, `site/gallery/torch_candle.webp`, `site/gallery/tractor_beam.png`, `site/gallery/tractor_beam.webp`, `site/gallery/underwater_bubbles.png`, `site/gallery/underwater_bubbles.webp`, `site/gallery/vacuum_explosion.png`, `site/gallery/vacuum_explosion.webp`, `site/gallery/vortex.png`, `site/gallery/vortex.webp`, `site/gallery/warp_tunnel.png`, `site/gallery/warp_tunnel.webp`, `site/gallery/water_spray.png`, `site/gallery/water_spray.webp`, `site/gallery/wind_gust_debris.png`, `site/gallery/wind_gust_debris.webp`, `site/index.html`, `site/presets.json`, `site/style.css`, `site/thumbs/aurora.webp`, `site/thumbs/buff_aura.webp`, `site/thumbs/bullet_impact.webp`, `site/thumbs/burning.webp`, `site/thumbs/campfire.webp`, `site/thumbs/cloak_shimmer.webp`, `site/thumbs/debuff_aura.webp`, `site/thumbs/dust_motes.webp`, `site/thumbs/dust_puff.webp`, `site/thumbs/energy_tether.webp`, `site/thumbs/explosion.webp`, `site/thumbs/falling_leaves.webp`, `site/thumbs/fireflies.webp`, `site/thumbs/fl_beam.webp`, `site/thumbs/fl_particle_burst.webp`, `site/thumbs/fountain.webp`, `site/thumbs/frozen.webp`, `site/thumbs/galaxy_vortex.webp`, `site/thumbs/hail.webp`, `site/thumbs/heal_levelup.webp`, `site/thumbs/laser_beam.webp`, `site/thumbs/lava_embers.webp`, `site/thumbs/lightning_arc.webp`, `site/thumbs/lightning_strike.webp`, `site/thumbs/magic_impact.webp`, `site/thumbs/magic_projectile.webp`, `site/thumbs/marker_column.webp`, `site/thumbs/marker_ping.webp`, `site/thumbs/meteor.webp`, `site/thumbs/missile_trail.webp`, `site/thumbs/muzzle_flash.webp`, `site/thumbs/pickup_sparkle.webp`, `site/thumbs/poisoned.webp`, `site/thumbs/portal.webp`, `site/thumbs/rain.webp`, `site/thumbs/rock_impact.webp`, `site/thumbs/sandstorm_dust_devil.webp`, `site/thumbs/shield_bubble.webp`, `site/thumbs/shield_hit.webp`, `site/thumbs/smoke_plume.webp`, `site/thumbs/smoke_trail.webp`, `site/thumbs/snow.webp`, `site/thumbs/sparks.webp`, `site/thumbs/spell_charge.webp`, `site/thumbs/spirit_ribbons.webp`, `site/thumbs/splash.webp`, `site/thumbs/steam_vent.webp`, `site/thumbs/storm_cloud.webp`, `site/thumbs/stunned.webp`, `site/thumbs/tesla_coil.webp`, `site/thumbs/thruster_flame.webp`, `site/thumbs/torch_candle.webp`, `site/thumbs/tractor_beam.webp`, `site/thumbs/underwater_bubbles.webp`, `site/thumbs/vacuum_explosion.webp`, `site/thumbs/vortex.webp`, `site/thumbs/warp_tunnel.webp`, `site/thumbs/water_spray.webp`, `site/thumbs/wind_gust_debris.webp`

## 5481c0e6 2026-11-29 CHANGELOG: name the preset fl_beam

```text
The preset came in with 0c031a0 without its line; the changelog test (every
preset file is named) failed since then.
```

Files: `CHANGELOG.md`

## 0c031a03 2026-11-29 fl_beam: the Freelancer port's weapon beam definition (its row 114b4, WPN-076)

```text
Copied by path from the port's crates/fl-fx/effects/fl_beam.effect.ron.
```

Files: `crates/bevy_simple_effects/assets/effects/fl_beam.effect.ron`

## 6cf867bc 2026-11-29 REL3: the guide, an mdBook held to the code by tests (SFX-251)

```text
Nine chapters in docs/guide, their Rust included from compiled examples
(first_effect, presets, same_seed; anchors in code_effect and per_entity);
ten tests hold chapters, links, includes, preset names, ctl commands, flags
and parameter paths to the code. mdBook 0.5.4 pinned: just guide (in just
check), ci.yml and pages.yml build the book; Pages publishes it under guide/.
Two examples no longer take a preset's name (streak_fountain, own_sparks).
```

Files: `.github/workflows/ci.yml`, `.github/workflows/pages.yml`, `CHANGELOG.md`, `CLAUDE.md`, `README.md`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/examples/code_effect.rs`, `crates/bevy_simple_effects/examples/first_effect.rs`, `crates/bevy_simple_effects/examples/per_entity.rs`, `crates/bevy_simple_effects/examples/presets.rs`, `crates/bevy_simple_effects/examples/same_seed.rs`, `crates/simple_effects/tests/it/packages.rs`, `crates/simple_effects_editor/examples/own_effect.rs`, `devenv.nix`, `docs/STATUS.md`, `docs/guide/book.toml`, `docs/guide/src/SUMMARY.md`, `docs/guide/src/agents.md`, `docs/guide/src/concepts.md`, `docs/guide/src/determinism.md`, `docs/guide/src/editor.md`, `docs/guide/src/effect-files.md`, `docs/guide/src/embers.effect.ron`, `docs/guide/src/getting-started.md`, `docs/guide/src/introduction.md`, `docs/guide/src/performance.md`, `docs/guide/src/presets.md`, `docs/spec.md`, `justfile`, `scripts/gallery-page.py`, `site/index.html`

## c5e504f5 2026-11-29 REL2: the editor opens the effects folder of the place it starts in (SFX-083)

```text
Without --effects-dir the editor no longer always opens the folder the
presets were built from (the package registry once installed): the
library's presets inside its repository, else ./assets/effects, else none.
The choice is the pure config::default_effects_dir; run gathers the facts.
```

Files: `.claude/skills/effect-live-session/SKILL.md`, `CHANGELOG.md`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `crates/simple_effects_editor/src/config.rs`, `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/tests/it/config.rs`, `crates/simple_effects_editor/tests/it/control.rs`, `crates/simple_effects_editor/tests/it/control_tcp.rs`, `docs/STATUS.md`, `docs/spec.md`

## 898d6ecd 2026-11-29 REL2: the agents' guide travels with the editor (SFX-250)

```text
`simple_effects_editor ctl guide` prints the embedded AGENTS.md without an
editor; control::cli::COMMANDS is the one list of commands the parser, the
help and the guide are held to; AGENTS.md gains `raw`, the installed
editor's start line and examples the default effect accepts; a root
AGENTS.md; effect-live-session covers an installed editor.
```

Files: `.claude/skills/effect-live-session/SKILL.md`, `AGENTS.md`, `CHANGELOG.md`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `crates/simple_effects_editor/src/config.rs`, `crates/simple_effects_editor/src/control/cli.rs`, `crates/simple_effects_editor/tests/it/control.rs`, `docs/STATUS.md`, `docs/spec.md`

## ae1f0074 2026-11-28 STATUS: REL1 done (history audited, messages and author address rewritten)

Files: `docs/STATUS.md`

## ea29e2bb 2026-11-28 STATUS: the release as open source, units REL1..REL7

Files: `docs/STATUS.md`

## d87ee32e 2026-11-28 EP11: ambience pack (SFX-249)

```text
Six presets made to be placed many times over, all looping and starting
full: `torch_candle`, `fireflies`, `steam_vent`, `lava_embers`,
`underwater_bubbles` and `marker_column` (a slim see-through tube of
light with motes rising in it). SFX-231 and SFX-245 amended and their
lists extended.

Review fixes, in the texts: the fireflies' two lights sit on its oldest
flies and stay dark in a large patch (said, and pinned by a test); a
dark effect light is still a light for the renderer, so the advice for
many lights is reworded; the torch's counts; the seed advice; the
marker is one camera-facing band. A sentence added to SFX-248 by
mistake is taken out.

just check 995/995, just test-gpu 477/477.
```

Files: `CHANGELOG.md`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/assets/effects/fireflies.effect.ron`, `crates/bevy_simple_effects/assets/effects/lava_embers.effect.ron`, `crates/bevy_simple_effects/assets/effects/marker_column.effect.ron`, `crates/bevy_simple_effects/assets/effects/steam_vent.effect.ron`, `crates/bevy_simple_effects/assets/effects/torch_candle.effect.ron`, `crates/bevy_simple_effects/assets/effects/underwater_bubbles.effect.ron`, `crates/bevy_simple_effects/tests/it/ambience_pack.rs`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/bevy_simple_effects/tests/it/preset_files.rs`, `crates/simple_effects_editor/AGENTS.md`, `docs/STATUS.md`, `docs/spec.md`, `scripts/gallery.sh`, `site/gallery/fireflies.png`, `site/gallery/lava_embers.png`, `site/gallery/marker_column.png`, `site/gallery/steam_vent.png`, `site/gallery/torch_candle.png`, `site/gallery/underwater_bubbles.png`, `site/index.html`

## e4a14e16 2026-11-26 EP10: status effects pack (SFX-248)

```text
Six presets that sit on a character (origin at the feet, `height` and
`radius` controls for other bodies): `burning`, `poisoned`, `frozen`,
`stunned`, `buff_aura` and `debuff_aura`. What belongs to the character
is `Local` and rides on it; what it sheds is left to the world; both
are tested on a path that walks, runs, turns and jumps. SFX-231 and
SFX-245 amended and their lists extended.

Review fixes: `stunned`'s halo is steady from the first frame at any
speed (it came too slowly to fill within the prewarm; the check failed
on the old data), the drips' lag at landing is stated as it is (0.12 to
0.29 of the body's speed) and tested per drip, three texts corrected.

just check 975/975, just test-gpu 457/457.
```

Files: `CHANGELOG.md`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/assets/effects/buff_aura.effect.ron`, `crates/bevy_simple_effects/assets/effects/burning.effect.ron`, `crates/bevy_simple_effects/assets/effects/debuff_aura.effect.ron`, `crates/bevy_simple_effects/assets/effects/frozen.effect.ron`, `crates/bevy_simple_effects/assets/effects/poisoned.effect.ron`, `crates/bevy_simple_effects/assets/effects/stunned.effect.ron`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/bevy_simple_effects/tests/it/preset_files.rs`, `crates/bevy_simple_effects/tests/it/status_pack.rs`, `crates/simple_effects_editor/AGENTS.md`, `docs/STATUS.md`, `docs/spec.md`, `scripts/gallery.sh`, `site/gallery/buff_aura.png`, `site/gallery/burning.png`, `site/gallery/debuff_aura.png`, `site/gallery/frozen.png`, `site/gallery/poisoned.png`, `site/gallery/stunned.png`, `site/index.html`

## ed33a55e 2026-11-26 EP15: sci-fi pack (SFX-247)

```text
Five presets, each with its texts, controls and a gallery image:
`warp_tunnel`, `vacuum_explosion`, `tractor_beam` (its far end follows
target 0, SE22), `shield_hit` and `cloak_shimmer` (the distortion look,
SE18). SFX-231, SFX-239 and SFX-245 amended and their lists of
prewarmed, target-following and bending presets extended.

Review fixes, each with a test that failed first: the tractor beam's
rings, stream and motes ride along with a moving projector (`Local`);
the vacuum explosion's `size` no longer squares its streaks' length;
the shield hit's points stay lit for all three rings.

just check 961/961, just test-gpu 443/443.
```

Files: `CHANGELOG.md`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/assets/effects/cloak_shimmer.effect.ron`, `crates/bevy_simple_effects/assets/effects/shield_hit.effect.ron`, `crates/bevy_simple_effects/assets/effects/tractor_beam.effect.ron`, `crates/bevy_simple_effects/assets/effects/vacuum_explosion.effect.ron`, `crates/bevy_simple_effects/assets/effects/warp_tunnel.effect.ron`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/bevy_simple_effects/tests/it/preset_files.rs`, `crates/bevy_simple_effects/tests/it/scifi_pack.rs`, `crates/simple_effects_editor/AGENTS.md`, `docs/STATUS.md`, `docs/spec.md`, `scripts/gallery.sh`, `site/gallery/cloak_shimmer.png`, `site/gallery/shield_hit.png`, `site/gallery/tractor_beam.png`, `site/gallery/vacuum_explosion.png`, `site/gallery/warp_tunnel.png`, `site/index.html`

## d7474dd8 2026-11-26 devenv: ffmpeg

```text
For cutting recordings of the effects into a showcase video.
```

Files: `devenv.nix`

## 67546b3f 2026-11-26 EP14: weather and sky pack (SFX-246)

```text
Five presets, each with its texts, controls and a gallery image:
`sandstorm_dust_devil`, `hail`, `lightning_strike`, `aurora` and
`wind_gust_debris`. Four loop and start full (their rows added to
SFX-231's list of prewarmed presets by the user's decision); the strike
is one shot.

Review fixes, each with a test that failed first: the gust starts in
mid-blow (prewarm 7 s), hail lands around the origin in any wind, the
strike's `branches` at 0 is a single bolt at any intensity, `lean` at 0
is straight down and the light in the air follows `height` and `lean`.

just check 938/938, just test-gpu 420/420.
```

Files: `CHANGELOG.md`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/assets/effects/aurora.effect.ron`, `crates/bevy_simple_effects/assets/effects/hail.effect.ron`, `crates/bevy_simple_effects/assets/effects/lightning_strike.effect.ron`, `crates/bevy_simple_effects/assets/effects/sandstorm_dust_devil.effect.ron`, `crates/bevy_simple_effects/assets/effects/wind_gust_debris.effect.ron`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/bevy_simple_effects/tests/it/preset_files.rs`, `crates/bevy_simple_effects/tests/it/weather_pack.rs`, `docs/STATUS.md`, `docs/spec.md`, `scripts/gallery.sh`, `site/gallery/aurora.png`, `site/gallery/hail.png`, `site/gallery/lightning_strike.png`, `site/gallery/sandstorm_dust_devil.png`, `site/gallery/wind_gust_debris.png`, `site/index.html`

## 5ef2ffe1 2026-11-26 SE18: distortion (SFX-241..SFX-245)

```text
The look `distortion`: particles that draw no colour and bend what the
camera drew behind them (heat haze, a shockwave's front, a lens).

- core: `simple_effects::distortion` (the fragment's offset, the step on
  the screen, the sum, where the frame is read), the look's seven numbers
  as parameters, RON and Rust
- adapter: `DistortionMaterial` and the distortion pass (offsets drawn
  against the camera's depth, the frame copied, one full-screen resolve),
  after the transparent pass and the low-resolution layers, before bloom
  and tone mapping; a camera that cannot run it draws without the look
- presets: `explosion` (`shock_lens`), `thruster_flame` and `campfire`
  (`haze`), each with a control down to none
- SFX-022, SFX-073 and SFX-177 amended

just check 921/921, just test-gpu 403/403.
```

Files: `CHANGELOG.md`, `README.md`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/assets/effects/campfire.effect.ron`, `crates/bevy_simple_effects/assets/effects/explosion.effect.ron`, `crates/bevy_simple_effects/assets/effects/thruster_flame.effect.ron`, `crates/bevy_simple_effects/src/compat.rs`, `crates/bevy_simple_effects/src/compat/distortion.rs`, `crates/bevy_simple_effects/src/compat/low_res.rs`, `crates/bevy_simple_effects/src/distortion.wesl`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/looks/distortion.wesl`, `crates/bevy_simple_effects/src/looks/mod.rs`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/tests/it/authoring.rs`, `crates/bevy_simple_effects/tests/it/distortion.rs`, `crates/bevy_simple_effects/tests/it/files.rs`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/bevy_simple_effects/tests/it/headless.rs`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/bevy_simple_effects/tests/it/old_presets/mod.rs`, `crates/bevy_simple_effects/tests/it/old_presets/thruster_flame.rs`, `crates/bevy_simple_effects/tests/it/preset_files.rs`, `crates/bevy_simple_effects/tests/it/presets.rs`, `crates/bevy_simple_effects/tests/it/registry.rs`, `crates/bevy_simple_effects/tests/it/snippets/thruster_flame.rs.txt`, `crates/simple_effects/README.md`, `crates/simple_effects/src/distortion.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/look.rs`, `crates/simple_effects/tests/it/distortion.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/proptest-regressions/distortion.txt`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/tests/it/authoring.rs`, `crates/simple_effects_editor/tests/it/authoring_ctl.rs`, `crates/simple_effects_editor/tests/it/control.rs`, `crates/simple_effects_editor/tests/it/control_tcp.rs`, `crates/simple_effects_editor/tests/it/shell.rs`, `crates/simple_effects_editor/tests/it/ui_authoring.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`, `site/gallery/campfire.png`, `site/gallery/explosion.png`, `site/gallery/thruster_flame.png`, `site/index.html`

## 3b8a2555 2026-11-26 SE22: per-instance controls and target points (SFX-232..SFX-240)

```text
- An instance's own values for its effect's named controls (ControlValues, by name;
  sliders and colours): it runs a bake of the shared definition with them, bit for bit
  the instance of a definition holding those values; without values as before. A change
  keeps the particles unless it moves an emitter between the CPU and the GPU. Bakes are
  shared (quick::BakeCache: one per definition and equal values); param::get is a plain
  walk and param::set_by is new, so a bake costs 0.4-1.0 ms instead of 15-24 ms.
- Four target points per instance (world): EmitterDef::follow lets an emitter's offset,
  a beam's far end or a field's centre follow one (parameters `.follow` beside each
  vector, RON, codegen); without a target the authored vector applies.
- Adapter: EffectControls and EffectTargets (a point or an entity) on the effect entity,
  required components; unknown names warned once; hot reload keeps the values; a spawned
  effect takes its spawner's; a removed EffectControls gives the definition's values
  back. examples/per_entity.rs. The READMEs' "register a copy per variant" advice is
  replaced.
- lightning_arc's far end, flare and sparks follow target 0; `ctl view target0=X,Y,Z`.
- About 60 tests (core overrides and targets, adapter, GPU parity and pictures, editor).
- Built by an agent; two independent reviews: the second fixed the removed component
  keeping its values, the wiring test's blanket `.follow` exemption (its runs now give
  targets) and the example's orientation.

just check 893/893, just test-gpu 389/389.
```

Files: `CHANGELOG.md`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/assets/effects/lightning_arc.effect.ron`, `crates/bevy_simple_effects/examples/per_entity.rs`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/spawns.rs`, `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/bevy_simple_effects/tests/it/gpu_sim.rs`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/bevy_simple_effects/tests/it/overrides.rs`, `crates/bevy_simple_effects/tests/it/preset_files.rs`, `crates/simple_effects/README.md`, `crates/simple_effects/src/animate.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/quick.rs`, `crates/simple_effects/src/target.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/overrides.rs`, `crates/simple_effects/tests/it/targets.rs`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/scene.rs`, `crates/simple_effects_editor/tests/it/control.rs`, `crates/simple_effects_editor/tests/it/control_tcp.rs`, `crates/simple_effects_editor/tests/it/shell.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`, `site/index.html`

## 1d1c6c36 2026-11-26 STATUS: SE18 (distortion) before the weather and sci-fi packs

```text
The user, 2026-11-26: "we need SE18 … make it first". Order: SE22, SE18, EP14, EP15.
```

Files: `docs/STATUS.md`

## 01ff9ba1 2026-11-26 STATUS: weather and sci-fi packs first

```text
The user, 2026-11-26: "put weather and sci-fi first". After SE22 the queue continues
with EP14 Weather and sky and EP15 Sci-fi, then EP10..EP13, EP16, EP17, and the packs
that wait for a feature (EP6, EP7, EP9).
```

Files: `docs/STATUS.md`

## ca5f9690 2026-11-26 SE21: prewarm (SFX-227..SFX-231)

```text
- EffectDef::prewarm (seconds; 0 and left out of files by default): a fresh instance's
  first update first plays round(s*60) steps of 1/60 s (at most 600), bit for bit the
  run it stands for. age() counts the prewarm (curves, bursts and animations read on);
  the new elapsed() is the caller's time, which the editor's seek and status use. An
  effect with a duration is not prewarmed; a kept instance never prewarms.
- The prewarm steps report no events, spawn no effects and leave the game's obstacles
  out; the core moves body particles itself.
- GPU emitters: when nothing but time changes through the prewarm (gpu::steady) the core
  hands each survivor over with a replay count and the compute pass plays those steps
  (gpu::replay_step_time; SFX-148 amended: a spawn record's last float), otherwise the
  CPU plays the prewarm and hands over. snow's 9 s cost ~790 ms on the CPU, ~9 ms so.
- Parameter effect.prewarm with its doc, RON, codegen, editor and ctl.
- rain (2 s), snow (9), falling_leaves (10), fountain (3), water_spray (3.5) and
  dust_motes (10) start filled; their gallery images rendered again.
- 27 tests (core bit-for-bit equality, 0 unchanged, the cap, restart and set_def, no
  events; adapter; GPU parity on the first frame and later; editor and ctl).
- Built by an agent; two independent reviews: fixed the curve editor's marker and
  seek 0, then the stale gallery, an unpinned fix (ui::live_values) and a comment.

just check 834/834, just test-gpu 371/371.
```

Files: `CHANGELOG.md`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/assets/effects/dust_motes.effect.ron`, `crates/bevy_simple_effects/assets/effects/falling_leaves.effect.ron`, `crates/bevy_simple_effects/assets/effects/fountain.effect.ron`, `crates/bevy_simple_effects/assets/effects/rain.effect.ron`, `crates/bevy_simple_effects/assets/effects/snow.effect.ron`, `crates/bevy_simple_effects/assets/effects/water_spray.effect.ron`, `crates/bevy_simple_effects/src/compat/simulate.rs`, `crates/bevy_simple_effects/src/simulate.wesl`, `crates/bevy_simple_effects/tests/it/gpu_sim.rs`, `crates/bevy_simple_effects/tests/it/headless.rs`, `crates/bevy_simple_effects/tests/it/old_presets/dust_motes.rs`, `crates/bevy_simple_effects/tests/it/preset_files.rs`, `crates/bevy_simple_effects/tests/it/snippets/dust_motes.rs.txt`, `crates/simple_effects/README.md`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/gpu.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/gpu.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/prewarm.rs`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/control/server.rs`, `crates/simple_effects_editor/src/scene.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/control.rs`, `crates/simple_effects_editor/tests/it/control_tcp.rs`, `crates/simple_effects_editor/tests/it/shell.rs`, `crates/simple_effects_editor/tests/it/ui_wiring.rs`, `docs/STATUS.md`, `docs/spec.md`, `site/gallery/dust_motes.png`, `site/gallery/falling_leaves.png`, `site/gallery/fountain.png`, `site/gallery/rain.png`, `site/gallery/snow.png`, `site/gallery/water_spray.png`, `site/index.html`

## c42225e2 2026-11-25 STATUS: effect packs EP10..EP17 and features SE21..SE29 queued

```text
A second research round (2026-11-25; categories only, nothing copied): status effects,
ambience, movement and hit feedback, destruction, more weather, sci-fi, strategy and
interface, celebration. The features they reveal are proposed units: prewarm (SE21),
per-instance controls, colours and target points (SE22), signed-distance shape looks
(SE23), an orbit field (SE24), skinned-mesh emission (SE25), view-space emitters (SE26),
settle and rest (SE27), an iridescent look (SE28), every-Nth triggers and integer
control targets (SE29). Suggested next: SE21, SE22, then EP10.
```

Files: `docs/STATUS.md`

## 547b49e8 2026-11-25 EP8 Electric: lightning_arc, tesla_coil, energy_tether

```text
Built on SE20's jittered, branching beams; all loop, additive, intensity the power.
- lightning_arc (origin to +Z, 4 units): a glow and a core band with the same jitter
  numbers and seed (they coincide), crackling branches, flares and sparks at both ends,
  two flickering lights; color, length, crackle, branches, flicker.
- tesla_coil (origin the electrode, +Y up): fans of arcs forking off an unseen stem
  (`max_link` keeps it out of the draw), tendrils, a glowing ball, sparks, a light;
  color, reach, spread, arcs.
- energy_tether (origin to +Z, 5 units): two calmly wandering strands, pulses running
  along the line with lights riding them, motes, anchors; color, length, wander,
  pulse_rate.
- Branch counts are integers, which a control cannot target: they go through an
  animation over intensity whose top key the branches/arcs controls set.
- Made by an agent offscreen in the editor; gallery images and cards, CHANGELOG, README,
  STATUS with the gaps found.
- Independent review: nothing blocking; three wordings corrected (the parameter list's
  count is not the running one, branches are rounded, a Z stretch changes the angles).

just check 807/807, just test-gpu 362/362.
```

Files: `CHANGELOG.md`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/assets/effects/energy_tether.effect.ron`, `crates/bevy_simple_effects/assets/effects/lightning_arc.effect.ron`, `crates/bevy_simple_effects/assets/effects/tesla_coil.effect.ron`, `docs/STATUS.md`, `scripts/gallery.sh`, `site/gallery/energy_tether.png`, `site/gallery/lightning_arc.png`, `site/gallery/tesla_coil.png`, `site/index.html`

## a411b254 2026-11-25 SE20: jittered, branching beams (SFX-222..SFX-226)

```text
- EmitterDef::beam_jitter (Option<BeamJitter>, beside Strip::Beam; old files read the
  same): a beam's joints displaced across the line by seeded noise (amplitude, a taper
  to 0 at both ends, a sharp crackle re-chosen at a `flicker` rate, a smooth `wander`
  along the beam and in time, its own `seed`), the ends fixed bit for bit; branches
  forking at seeded inner joints (count, length, angle, segments, width, brightness),
  re-chosen with the flicker, fitted whole into the capacity.
- simple_effects::beam (pure: hash, disc, tick, envelope, crackle, wander, line, joints,
  branches); a ribbon batch's last vec4 is (s, d, cut, 0) and ribbon_linked in
  particle.wesl reads the cut, so a beam and its branches are separate bands of one draw
  (ribbon::linked_cut/corner_cut/strip_cut define it); SFX-123, SFX-183, SFX-184
  amended. Without a jitter every batch is bit for bit as before.
- Parameters <e>.strip.jitter (structural) and .strip.jitter.*, docs, RON, codegen,
  animation, editor and ctl; the editor's overdraw skips cut segments.
- 30 tests: hand-computed values, proptests (bounds, fixed ends, across-only motion,
  flicker ticks, branch attachment and length, cuts), bit-identical runs, the instance
  against the core through a transform, two GPU tests (the band through every joint; no
  band between the origin and a branch's tip), editor wiring and ctl.
- Built by an agent; two independent reviews: fixed a hidden jitter left by switching
  the strip, a frame flipping across z = 0, a possible overflow, the overdraw reading a
  cut from a non-ribbon batch, and the batch layout docs for ribbons.

just check 807/807, just test-gpu 362/362.
```

Files: `CHANGELOG.md`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/src/particle.wesl`, `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/simple_effects/README.md`, `crates/simple_effects/src/batch.rs`, `crates/simple_effects/src/beam.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/ribbon.rs`, `crates/simple_effects/tests/it/beams.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/src/cost.rs`, `crates/simple_effects_editor/tests/it/authoring_ctl.rs`, `crates/simple_effects_editor/tests/it/control.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## 0d457281 2026-11-25 EP5 Water: fountain, water_spray, splash

```text
- fountain (loops, origin on the basin's water, +Y up; intensity how far it is turned
  up): a column, streaks and droplets rising and arcing down, glints, sorted mist, and
  splashes and ripple rings as children where the heavy drops land; height, spread,
  amount, mist, ground.
- water_spray (loops, origin the nozzle spraying along +Z; intensity the valve): a white
  core, streaks and droplets breaking up and falling, glints, mist, splashes, spatter and
  rings on the ground; pressure, spread, tilt (the ground stays level), amount, mist,
  ground.
- splash (one shot, ~1.4 s at size 1, origin on the surface; intensity small drop to big
  impact): foam, a crown of drops, a jet, spray, glints, mist, three spreading rings and
  ringlets; size, amount.
- Made by an agent offscreen in the editor; gallery images and cards, CHANGELOG, README,
  STATUS with the gaps found.
- Independent review: nothing blocking. Fixed: water_spray's core had no ground plane
  (its puffs passed under the ground at a low tilt or high ground); the gap list's
  velocity inheritance and lifetimes; splash's duration stated at size 1.

just check 777/777, just test-gpu 357/357.
```

Files: `CHANGELOG.md`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/assets/effects/fountain.effect.ron`, `crates/bevy_simple_effects/assets/effects/splash.effect.ron`, `crates/bevy_simple_effects/assets/effects/water_spray.effect.ron`, `docs/STATUS.md`, `scripts/gallery.sh`, `site/gallery/fountain.png`, `site/gallery/splash.png`, `site/gallery/water_spray.png`, `site/index.html`

## ee8c2b11 2026-11-25 EP4 Magic: magic_projectile, magic_impact, spell_charge, shield_bubble

```text
- magic_projectile (loops, origin the orb, travelling +Z): halo, core and glint, two
  ribbon trails and motes shed per unit travelled, a light; color, size, trail_length,
  sparkles; intensity is the orb's power.
- magic_impact (one shot, ~1 s, +Z the flight direction): flash, glint, ring, streaks
  splashing back, motes, wisps; spawned by the game at the hit.
- spell_charge (loops, Local, origin the hand): motes and streaks drawn in by a radial
  pull and a vortex, closing rings, a brightening core; color, radius, amount.
- shield_bubble (loops, Local, origin the character's middle): points held on a sphere
  with a glow wave, a film, an outline, ripples flashing on the surface; color, radius,
  flow, ripples.
- Made by an agent offscreen in the editor; gallery images and cards (scripts/gallery.sh
  follows the moving bolt for its picture), CHANGELOG, README, STATUS with the gaps.
- Independent review: one blocking, fixed: density scaled rate and bursts but not the
  particles per unit travelled, so magic_projectile's sparkles did nothing; the core's
  density now scales per_distance too (SFX-064 amended, a test), which also lets the
  density controls of missile_trail, meteor and smoke_trail reach their trails.
  spell_charge's radius no longer widens the core's kill spheres; the gallery's bolt
  search no longer aborts the run when the core has no particle yet.

just check 777/777, just test-gpu 357/357.
```

Files: `CHANGELOG.md`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/assets/effects/magic_impact.effect.ron`, `crates/bevy_simple_effects/assets/effects/magic_projectile.effect.ron`, `crates/bevy_simple_effects/assets/effects/shield_bubble.effect.ron`, `crates/bevy_simple_effects/assets/effects/spell_charge.effect.ron`, `crates/simple_effects/src/quick.rs`, `crates/simple_effects/tests/it/quick.rs`, `docs/STATUS.md`, `docs/spec.md`, `scripts/gallery.sh`, `site/gallery/magic_impact.png`, `site/gallery/magic_projectile.png`, `site/gallery/shield_bubble.png`, `site/gallery/spell_charge.png`, `site/index.html`

## f06f7ec2 2026-11-25 EP3 Feedback: pickup_sparkle, heal_levelup, marker_ping, dust_puff

```text
- pickup_sparkle (one shot, ~1 s, origin at the item): a glint pop, a ring, rising star
  glints and twinkling sparks; an `idle` control turns it into a looping shimmer.
- heal_levelup (one shot, ~3.5 s, Local: follows the character): a ground glow and ring,
  a beam pillar, rays, a double helix of ribbons wound by a vortex, motes and a light; a
  colour control (green heal, gold level-up), height, amount.
- marker_ping (loops): a ground ring pulsing outward, a steady edge, a spot, a beam
  beacon and climbing motes; color, radius, pulse_rate, beacon.
- dust_puff (one shot, <1 s; intensity footstep to landing): soft lit dust thrown out
  along the ground, a darker billow, grit; size, amount, dust_color.
- Made by an agent offscreen in the editor; gallery images and cards, CHANGELOG, README,
  STATUS with the gaps found.
- Independent review: nothing blocking. Fixed: EffectInstance::is_finished read the
  authored duration, not the one the controls set, so a control on effect.duration (the
  idle shimmer) did not keep an effect alive (SFX-192 amended, a test); dust_puff reads
  better on a grey floor; the gallery lifts pickup_sparkle off the floor for the picture
  only (scripts/gallery.sh `lift`).

just check 776/776, just test-gpu 357/357.
```

Files: `CHANGELOG.md`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/assets/effects/dust_puff.effect.ron`, `crates/bevy_simple_effects/assets/effects/heal_levelup.effect.ron`, `crates/bevy_simple_effects/assets/effects/marker_ping.effect.ron`, `crates/bevy_simple_effects/assets/effects/pickup_sparkle.effect.ron`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/tests/it/authoring.rs`, `docs/STATUS.md`, `docs/spec.md`, `scripts/gallery.sh`, `site/gallery/dust_puff.png`, `site/gallery/heal_levelup.png`, `site/gallery/marker_ping.png`, `site/gallery/pickup_sparkle.png`, `site/index.html`

## 1c4b47fe 2026-11-25 EP2 Weather: rain, snow and falling_leaves

```text
Looping effects over an area, +Y up, the origin on the ground, the wind along +X, the
intensity the weather's strength; each with amount, wind and ground controls (the ground
control moves every plane together, for an effect riding on the camera or a player).
- rain: CPU streaks over 8 x 8 units with splashes and flat ripple rings as children at
  their death on the ground, and a GPU sheet of streaks over 20 x 20; drop_length,
  splashes.
- snow: small and large flakes on the GPU sinking with the air, drifting in curl noise,
  settling on the ground and fading there; flake_size.
- falling_leaves: flattened mesh leaves tumbling or gliding down, replaced on landing by
  lying leaves that rest about six seconds and shrink away; leaf_color, leaf_size.
- Made by an agent offscreen in the editor; gallery images and cards, CHANGELOG, README,
  STATUS (with the gaps found: children per event in whole counts, parents stay on the
  CPU, no prewarm, one wind axis per air field, no leaf outlines yet).
- Independent review: nothing blocking; the splashes' pool raised, two texts made exact.

just check 775/775, just test-gpu 357/357.
```

Files: `CHANGELOG.md`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/assets/effects/falling_leaves.effect.ron`, `crates/bevy_simple_effects/assets/effects/rain.effect.ron`, `crates/bevy_simple_effects/assets/effects/snow.effect.ron`, `docs/STATUS.md`, `scripts/gallery.sh`, `site/gallery/falling_leaves.png`, `site/gallery/rain.png`, `site/gallery/snow.png`, `site/index.html`

## dc407dcf 2026-11-25 EP1 Combat: explosion and bullet_impact; the effect pack queue

```text
- docs/STATUS.md: the queue of effect packs (research 2026-11-25: the categories engine
  samples and starter packs ship; no names, numbers or textures copied), EP1..EP9, and
  the features later packs need as proposed units SE17..SE20.
- explosion (one shot, 4 s): a flash, a wisp fireball, lit self-shadowed smoke, charred
  mesh debris, streak sparks, a flat shockwave ring, a dust ring and two light layers;
  controls size, fire_color, smoke, debris, sparks, shockwave, light.
- bullet_impact (one shot, 1.5 s, +Y the surface normal): a surface control from metal
  (flash, sparks, smoke) to dirt (dust and mesh chips); size, amount, dust_color.
- Made by an agent offscreen in the editor; their gallery images and cards, the
  CHANGELOG and README; scripts/gallery.sh waits until the editor has loaded its files.
- Independent review fixed: four explosion emitters could not hold what their count
  controls ask for at 3x; the dirt chips flew up to 4 m; the light control's text.
  New tests over every shipped file: it validates and every control target is a
  parameter; a density control at its largest does not fill a driven emitter's pool.
  The latter found rock_impact clipping too (chunks, pebbles, embers, dust raised).

just check 775/775, just test-gpu 357/357.
```

Files: `CHANGELOG.md`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/assets/effects/bullet_impact.effect.ron`, `crates/bevy_simple_effects/assets/effects/explosion.effect.ron`, `crates/bevy_simple_effects/assets/effects/rock_impact.effect.ron`, `crates/bevy_simple_effects/tests/it/preset_files.rs`, `docs/STATUS.md`, `scripts/gallery.sh`, `site/gallery/bullet_impact.png`, `site/gallery/explosion.png`, `site/index.html`

## d436464d 2026-11-25 dust_motes: each mote a physics body

```text
The user, 2026-11-24: "yes turn them on". dust_motes' emitter has `bodies` on
(SE4d-c's defaults: radius 0.03, restitution 0.5, friction 0.3, each other): with
Avian's physics in the app each mote is a body of its own that a passing object knocks
away; without it the motes drift as before (the emitter stays on the CPU). Its
descriptions say so; the file and its Rust snippet are regenerated from the old
definition.
```

Files: `CHANGELOG.md`, `crates/bevy_simple_effects/assets/effects/dust_motes.effect.ron`, `crates/bevy_simple_effects/tests/it/old_presets/dust_motes.rs`, `crates/bevy_simple_effects/tests/it/snippets/dust_motes.rs.txt`

## 572c9a21 2026-11-24 SE4d-c: particles as physics bodies (SFX-218..SFX-221)

```text
- Core: EmitterDef::bodies (ParticleBodies: radius, restitution, friction,
  each_other) in the parameter tree, RON and the Rust export; such emitters stay on
  the CPU. Stable particle ids (ParticlePool::id). EffectInstance::set_bodies hands
  the motion of body particles to the caller (bodies, move_bodies, epoch): their
  places stay (a Local one's world place as the effect's frame moves), the fields
  still change their velocity, kill regions and dust fields still kill, planes and
  obstacles leave them to the physics. Off, or without the option, bit for bit as
  before.
- Adapter (avian feature): with Avian's physics in the app, each live particle of
  such an emitter is one dynamic Avian sphere (ParticleBody, ParticleBodyOf the
  effect, PARTICLE_LAYER, gravity scale 0, rotation locked), its place and velocity
  read back before the effects update and its velocity written after; despawned with
  its particle, the option, the effect, or a rebuilt instance.
- Editor: the test body is a kinematic collider at its path's velocity in sweep and
  orbit, and the shown scene's floor is a static half-space under Avian, so
  `motes.bodies=1` lets the ball knock dust motes one by one.
- Independent review fixed: a rebuilt instance's particles taken over by the old
  bodies; a moving or turning Local emitter drifting from its bodies; untested
  claims (dust fields, closed flows); an editor test that floor depenetration alone
  could pass.

just check 773/773, just test-gpu 355/355.
```

Files: `CHANGELOG.md`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/src/bodies.rs`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/tests/it/bodies.rs`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/simple_effects/README.md`, `crates/simple_effects/src/bodies.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/gpu.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/pool.rs`, `crates/simple_effects/tests/it/bodies.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `crates/simple_effects_editor/src/body.rs`, `crates/simple_effects_editor/src/model/body.rs`, `crates/simple_effects_editor/tests/it/gpu.rs`, `crates/simple_effects_editor/tests/it/model.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## 4c30a17c 2026-11-24 SE4d-a: review fixes; the unit is done

```text
The independent review's findings, each with a test that failed before:
- The View tab's body speed slider, and SE14's ambient and lamp sliders, clamped
  larger values from ctl or a flag back to their ends every frame (egui's default
  clamping marks the slider changed); they no longer clamp.
- A GPU emitter's culling box came back as soon as obstacles stopped acting, while
  particles they had moved still lived: their slots are now stale, as after a field
  change (SFX-175).
- A set_def that starts the instance afresh dropped its obstacles; they stay, as
  through restart (SFX-214).
- Non-finite obstacles are not held, and a non-finite push, drag or reach acts as 0,
  on the CPU and the GPU alike.
- The GPU parity test also covers a Local emitter on a travelling effect with a
  capsule, and checks the obstacles move particles; the reach filter and tie order of
  the nearest obstacles have their own test.
- CI lints the adapter and the editor without Avian; the spec's drop re-drops every
  4 s (not "when it comes to rest"); STATUS's SE15/16 GPU count corrected.

just check 759/759, just test-gpu 349/349.
```

Files: `.github/workflows/ci.yml`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/tests/it/gpu_sim.rs`, `crates/bevy_simple_effects/tests/it/obstacles.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/gpu.rs`, `crates/simple_effects/src/obstacle.rs`, `crates/simple_effects/tests/it/culling.rs`, `crates/simple_effects/tests/it/obstacles.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/ui_wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## 9adbb47a 2026-11-24 SE4d-a: moving obstacles and the editor's test body (SFX-214..SFX-217)

```text
- Core: Obstacle (sphere or capsule with a velocity) handed to an instance
  (set_obstacles, at most 8); EmitterDef::obstacles opts an emitter in with an
  ObstacleResponse (push out, drag in the wake within reach), applied after the planes
  and kill regions on the CPU and in the GPU step alike. In the parameter tree, RON and
  the Rust export.
- Adapter: EffectObstacle on any entity; each reacting effect gets the eight nearest
  within reach, with the velocity its transform moved or, with the new optional `avian`
  feature (Avian 0.8, the user's decision), its Avian LinearVelocity.
- Editor: a test body that sweeps, orbits or (Avian, on by default) drops through the
  effect: --body, --body-speed, --body-size, `ctl view body=…`, the View tab.
- campfire's flames, tongues, sparks and smoke react to obstacles.

Not yet done for this unit: the full GPU suite and the independent review.
```

Files: `CHANGELOG.md`, `Cargo.lock`, `crates/bevy_simple_effects/Cargo.toml`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/assets/effects/campfire.effect.ron`, `crates/bevy_simple_effects/src/compat/simulate.rs`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/obstacles.rs`, `crates/bevy_simple_effects/src/simulate.wesl`, `crates/bevy_simple_effects/tests/it/gpu_sim.rs`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/bevy_simple_effects/tests/it/obstacles.rs`, `crates/simple_effects/README.md`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/gpu.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/obstacle.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/obstacles.rs`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/Cargo.toml`, `crates/simple_effects_editor/README.md`, `crates/simple_effects_editor/src/body.rs`, `crates/simple_effects_editor/src/config.rs`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/model/body.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/config.rs`, `crates/simple_effects_editor/tests/it/control.rs`, `crates/simple_effects_editor/tests/it/gpu.rs`, `crates/simple_effects_editor/tests/it/model.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## a1208380 2026-11-24 SE15, SE16: self-shadowing particles, mixed-resolution edges (SFX-209..SFX-213)

```text
- Appearance::self_shadow: lit particles shadow each other toward a direction or a
  point light. The core's grid, footprint splat, march and transmittance; the adapter's
  compute pass (self_shadow.wesl) after the GPU emitters' step, for CPU and GPU
  emitters; lit fragments receive full − (1 − T)·direct, six_way too. In the parameter
  tree, RON and the Rust export.
- campfire's smoke (a point light at the fire) and storm_cloud's tops and underbelly
  (light from above) use it.
- The low-resolution pass redraws the pixels at the scene's edges at full size: an edge
  depth pass, the layer's items again, the composite taking them there (is_edge in the
  core matches where the upsample stops blending).
```

Files: `CHANGELOG.md`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/assets/effects/campfire.effect.ron`, `crates/bevy_simple_effects/assets/effects/storm_cloud.effect.ron`, `crates/bevy_simple_effects/src/compat.rs`, `crates/bevy_simple_effects/src/compat/low_res.rs`, `crates/bevy_simple_effects/src/compat/self_shadow.rs`, `crates/bevy_simple_effects/src/compat/simulate.rs`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/looks/six_way.wesl`, `crates/bevy_simple_effects/src/low_res.wesl`, `crates/bevy_simple_effects/src/material.rs`, `crates/bevy_simple_effects/src/particle.wesl`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/src/self_shadow.wesl`, `crates/bevy_simple_effects/src/shadow.rs`, `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/bevy_simple_effects/tests/it/gpu_sim.rs`, `crates/simple_effects/README.md`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/low_res.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/self_shadow.rs`, `crates/simple_effects/tests/it/low_res.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/self_shadow.rs`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## 236b3648 2026-11-24 SE13, SE14: the editor's textured floor, ambient light and lamp (SFX-204..SFX-208)

```text
- A texture set from a folder (--textures-dir, default local/textures, ignored) on an
  uneven floor in the PBR and point scenes: maps recognised by their names, shrunk with
  full mip chains, roughness and metal packed as Bevy takes them, one-channel EXRs
  through the editor's own loader, a periodic heightfield from the height map.
- --floor, --floor-tile, --floor-relief; `ctl view floor=…`; the View tab's Floor row.
- Ambient light and lamp as view settings (--ambient, --lamp, `ctl view`, the View
  tab), down to a dark scene lit only by the effect's own lights.
- campfire lights its surroundings (a steady warm light and flickering lights on the
  ember bed) with a control for them.
```

Files: `Cargo.lock`, `crates/bevy_simple_effects/assets/effects/campfire.effect.ron`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/Cargo.toml`, `crates/simple_effects_editor/README.md`, `crates/simple_effects_editor/src/config.rs`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/export.rs`, `crates/simple_effects_editor/src/floor.rs`, `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/model/floor.rs`, `crates/simple_effects_editor/src/scene.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/config.rs`, `crates/simple_effects_editor/tests/it/control.rs`, `crates/simple_effects_editor/tests/it/floor.rs`, `crates/simple_effects_editor/tests/it/gpu.rs`, `crates/simple_effects_editor/tests/it/main.rs`, `crates/simple_effects_editor/tests/it/model.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## 1a953f9d 2026-11-24 SE6c, SE6d: a hardened repository, Bevy's range in CI, the project's pages (SFX-201..SFX-203)

```text
- Every workflow read-only by default, actions pinned to commits, checkouts without
  persisted credentials, newer pull-request runs cancel older ones; failed runs keep
  their cache.
- Dependabot (Cargo with Bevy grouped, actions), deny.toml and a cargo-deny job,
  SECURITY.md, .gitattributes (LF).
- CI tests Bevy at exactly 0.20.1 and every dependency at its newest; bevy-main.yml
  checks the adapter weekly against Bevy's main branch.
- Pages: the preset gallery (scripts/gallery.sh, `just gallery`, site/) and the API
  docs, deployed while the repository is public.
- Install instructions and a Bevy compatibility table in the READMEs.
```

Files: `.gitattributes`, `.github/dependabot.yml`, `.github/workflows/bevy-main.yml`, `.github/workflows/ci.yml`, `.github/workflows/pages.yml`, `SECURITY.md`, `crates/bevy_simple_effects/README.md`, `crates/simple_effects/tests/it/packages.rs`, `crates/simple_effects_editor/README.md`, `deny.toml`, `docs/STATUS.md`, `docs/spec.md`, `justfile`, `scripts/gallery-page.py`, `scripts/gallery.sh`, `site/api-index.html`, `site/gallery/campfire.png`, `site/gallery/dust_motes.png`, `site/gallery/fl_particle_burst.png`, `site/gallery/galaxy_vortex.png`, `site/gallery/laser_beam.png`, `site/gallery/meteor.png`, `site/gallery/missile_trail.png`, `site/gallery/muzzle_flash.png`, `site/gallery/portal.png`, `site/gallery/rock_impact.png`, `site/gallery/smoke_plume.png`, `site/gallery/smoke_trail.png`, `site/gallery/sparks.png`, `site/gallery/spirit_ribbons.png`, `site/gallery/storm_cloud.png`, `site/gallery/thruster_flame.png`, `site/gallery/vortex.png`, `site/index.html`

## f8900685 2026-11-24 Dev profile without debug info

```text
Our crates at opt-level 1 and dependencies at 3, now with debug = false instead of
line tables (the user's choice, 2026-11-24): smaller artifacts and faster links; panics
still name their file and line, backtraces do not.
```

Files: `CLAUDE.md`, `Cargo.toml`

## d29ef26e 2026-11-22 SE6a, SE6b: packages ready for crates.io and CI without the repo's tooling (SFX-199, SFX-200)

```text
Packages: manifests with repository, homepage, docs.rs, readme and the tests left out; the
crates depend on each other by version as well as path; Bevy 0.20.1 or later; publishing
allowed (nothing is published until `cargo publish`). CHANGELOG.md for the first release.
Rustdoc clean under -D warnings (`just doc`, part of `just check`); `just package` builds every
crate from its package. Two serde-only helpers no longer warn without features (a lint of the
core alone joins `just check`); the yanked async-executor and clipboard-win updated.

CI: GitHub Actions with plain cargo and the pinned toolchain, no devenv or just: lint (fmt,
clippy, the core without features, the test layout and spec coverage scripts, rustdoc), tests
on Linux, macOS and Windows with the doc tests and examples, the declared rust-version, and
every crate packaged.
```

Files: `.claude/skills/bevy-native/SKILL.md`, `.github/workflows/ci.yml`, `CHANGELOG.md`, `CLAUDE.md`, `Cargo.lock`, `Cargo.toml`, `README.md`, `crates/bevy_simple_effects/Cargo.toml`, `crates/bevy_simple_effects/assets/meshes/pyramid.gltf`, `crates/bevy_simple_effects/src/effects/mod.rs`, `crates/bevy_simple_effects/src/files.rs`, `crates/bevy_simple_effects/src/looks/mod.rs`, `crates/bevy_simple_effects/src/meshes.rs`, `crates/simple_effects/Cargo.toml`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/light.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/packages.rs`, `crates/simple_effects_editor/Cargo.toml`, `crates/simple_effects_editor/src/curve_editor.rs`, `crates/simple_effects_editor/src/model/authoring.rs`, `crates/simple_effects_editor/src/ui.rs`, `devenv.nix`, `docs/STATUS.md`, `docs/spec.md`, `justfile`

## aa28d89c 2026-11-22 Point-lit editor scene, varied rock meshes and rock_impact (SFX-196..SFX-198)

```text
The editor's third scene (`--scene point`, `V` cycles wire, PBR, point): a matte floor at the
effect's origin and a wall, lit only by one shadow-casting point light, for judging lit and
mesh particles. Mesh particles get their own proportions and shade per particle
(scale_jitter, shade_jitter) and an optional procedural rock surface (gradient noise in the
mesh's own frame mottles the colour and bumps the normals; the shader mirrors the core).
rock_impact is the example of mesh particles in a game: a one-shot hit on rocky ground with
a lit flash, bouncing rock chunks and pebbles, glowing shards carrying small lights, and dust.
```

Files: `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/assets/effects/rock_impact.effect.ron`, `crates/bevy_simple_effects/src/mesh_particle.wesl`, `crates/bevy_simple_effects/src/mesh_particles.rs`, `crates/bevy_simple_effects/tests/it/mesh_particles.rs`, `crates/simple_effects/README.md`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/gpu.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/mesh_particle.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/mesh_particles.rs`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `crates/simple_effects_editor/src/config.rs`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/scene.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/config.rs`, `crates/simple_effects_editor/tests/it/gpu.rs`, `crates/simple_effects_editor/tests/it/model.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## f99ba066 2026-11-22 SE4c: mesh particles (SFX-193..SFX-195)

```text
An emitter's appearance can draw each particle as a small 3D mesh: a built-in cube, sphere,
tetrahedron or shard, or a mesh asset, scaled by the particle's size, turned by its rotation
(tumbling about its own axis, along its velocity, or upright) and lit with Bevy's PBR lighting
in its colour; opaque or blended. The core places each vertex (mesh_vertex) and bounds the
emitter by the mesh's extent; the adapter draws one copy of the mesh per particle slot with
MeshParticleMaterial, whose shader mirrors the core. CPU and GPU emitters draw alike.
```

Files: `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/assets/meshes/pyramid.gltf`, `crates/bevy_simple_effects/src/compat.rs`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/mesh_particle.wesl`, `crates/bevy_simple_effects/src/mesh_particles.rs`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/bevy_simple_effects/tests/it/mesh_particles.rs`, `crates/simple_effects/README.md`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/gpu.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/mesh_particle.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/sort.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/mesh_particles.rs`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/src/model/authoring.rs`, `crates/simple_effects_editor/tests/it/control_tcp.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## 8a523b24 2026-11-22 fl_particle_burst: the Freelancer port's particle-appearance burst (its effects.md ALE-095)

```text
A soft camera-facing flash per particle that swells and fades; the port draws each particle of
an alchemy FxParticleAppearance with it, scaled and coloured by the child effect. The same file
as the port's crates/fl-fx/effects/fl_particle_burst.effect.ron.
```

Files: `crates/bevy_simple_effects/assets/effects/fl_particle_burst.effect.ron`

## bc83badf 2026-11-22 SE4b: effects spawned at particle events (SFX-191, SFX-192)

```text
EmitterDef::spawn_effects rules (on birth, death or burst; every nth,
at most limit an update) make EffectInstance::effect_spawns() requests
with world places and seeds, never changing the particles. The adapter
spawns each as an effect entity with DespawnWhenFinished and
EffectDepth: only effects with a duration, at most 4 deep and 256 alive.
The editor edits a rule's effect name as checked text.
```

Files: `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/spawns.rs`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/bevy_simple_effects/tests/it/spawns.rs`, `crates/simple_effects/README.md`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/spawns.rs`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/src/model/authoring.rs`, `crates/simple_effects_editor/tests/it/control_tcp.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## 81f07102 2026-11-22 SE4a: particle events out of the effect as Bevy messages (SFX-189, SFX-190)

```text
EmitterDef::events (birth, death, burst; off by default, left out of
files) makes EffectInstance::events() report each update's deaths
(lifetimes, kill regions, planes, dust), burst firings (the count
emitted) and births, in the world, then children's births. GPU emitters
report bursts only, alchemy no bursts, trails and beams none; events
never change the particles. The adapter writes them as
ParticleEventMessage after the update. SE4 is split into SE4a..SE4d.
```

Files: `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/src/events.rs`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/tests/it/events.rs`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/simple_effects/README.md`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/events.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## d6f0148e 2026-11-22 storm_cloud: a thundercloud of sorted, lit puffs with lightning and rain

```text
Made for SE5: nearly opaque alpha puffs drawn back to front on the GPU
(tops) and the CPU (underbelly), dark between strikes and lit from inside
by the lightning's lights (lit particles), with rain falling from the
base. Controls: size, rain, lightning. AGENTS.md: a set of several pairs
is one undo step per pair.
```

Files: `crates/bevy_simple_effects/assets/effects/storm_cloud.effect.ron`, `crates/simple_effects_editor/AGENTS.md`

## 12879174 2026-11-22 SE5b: back-to-front sorting of GPU emitters (SFX-188)

```text
A GPU emitter that sorts packs its step and spawns into a scratch
buffer; sort.wesl keys each drawn slot for the sort view (dead slots
below every key, padding below that), runs a bitonic network (one
dispatch per stage, stages from a shared dynamic uniform buffer) and
gathers the particles into the draw's buffer back to front. The core
holds the arithmetic the shader mirrors (key_bits, the stages, a CPU
model of the network). The simulation runs without waiting for the
sort's pipelines.
```

Files: `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/src/compat/simulate.rs`, `crates/bevy_simple_effects/src/gpu.rs`, `crates/bevy_simple_effects/src/sort.wesl`, `crates/bevy_simple_effects/src/sorting.rs`, `crates/bevy_simple_effects/tests/it/gpu_sim.rs`, `crates/simple_effects/README.md`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/sort.rs`, `crates/simple_effects/tests/it/sorting.rs`, `crates/simple_effects/tests/proptest-regressions/sorting.txt`, `docs/STATUS.md`, `docs/spec.md`

## 7c30a0b0 2026-11-22 SE5a: back-to-front sorting of CPU emitters (SFX-186, SFX-187)

```text
Appearance::sort (ParticleSort { Off, BackToFront }, off by default and
left out of files) draws an emitter's particles farthest first so
alpha-blended smoke and dust layer by depth. The core's sort module
orders a packed batch for a perspective or orthographic SortView
(descending key, ties by index, NaN keys canonical and drawn first);
ribbons keep their band's order and the effect's own batches stay in
the pool's order. The adapter sorts for one camera a frame (marked
ParticleSortCamera, else the active Camera3d of the highest order),
uploads sorting draws back to front and records DrawSorted. GPU
emitters are sorted in SE5b.
```

Files: `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/src/sorting.rs`, `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/bevy_simple_effects/tests/it/sorting.rs`, `crates/simple_effects/README.md`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/sort.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/sorting.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## b9e79cc3 2026-11-21 spirit_ribbons: three ribbons of light braiding around a glowing heart

```text
A new effect for SE3's ribbons: three trails whose emitters circle the axis
and bob along looping curves of their offsets, white-hot at their heads,
tapering and turning from cyan, rose and gold to violet and red along their
length (size and colour over Strip), around a breathing glow with twinkling
motes. Controls: trail, width, glow. Original, tuned by eye; no data or
numbers copied from anywhere.
```

Files: `crates/bevy_simple_effects/assets/effects/spirit_ribbons.effect.ron`

## 1ca03b21 2026-11-21 SE3: ribbons and trails (SFX-183..SFX-185)

```text
A ribbon's band can run through its particles, a trail of the emitter's own
path (recorded every spacing units for a length of seconds, attached to the
emitter) or a beam to a point (the port's gap 11: animate or set its end).
The input Strip (0 at the source to 1 at the tail, by length) shapes size,
colour and custom channels along the band; ribbon_uv runs a texture across
it, stretched once along it or tiled. Ribbons stay on the CPU. Independent
review: PASS with fixes.
```

Files: `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/src/material.rs`, `crates/bevy_simple_effects/src/particle.wesl`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/bevy_simple_effects/tests/it/presets.rs`, `crates/simple_effects/README.md`, `crates/simple_effects/src/animate.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/prop.rs`, `crates/simple_effects/src/ribbon.rs`, `crates/simple_effects/tests/it/curve2_loops.rs`, `crates/simple_effects/tests/it/curves.rs`, `crates/simple_effects/tests/it/fx2.rs`, `crates/simple_effects/tests/it/gpu.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/quick.rs`, `crates/simple_effects/tests/it/ribbons.rs`, `crates/simple_effects_editor/src/curve_editor.rs`, `crates/simple_effects_editor/src/gizmos.rs`, `crates/simple_effects_editor/src/model.rs`, `docs/STATUS.md`, `docs/spec.md`

## e6d606eb 2026-11-21 campfire: a fire with sharp and soft flames, sparks and smoke

```text
A new effect made live in the editor on the new features: an ember bed, soft
billowing flames mixed with sharp white-hot tongues, sparks in closed motion
(their arcs the same at any frame rate), and smoke simulated on the GPU and
drawn at half resolution. Controls: size, sparks, smoke. Original, tuned by
eye; no data or numbers copied from anywhere.
```

Files: `crates/bevy_simple_effects/assets/effects/campfire.effect.ron`

## beaf85bc 2026-11-21 SE12: closed motion (SFX-180..SFX-182)

```text
EmitterDef::motion: Closed moves an emitter's particles by the exact solution
of their gravity, drag and air (simple_effects::closed: flow in a stable form,
state_at for any age), so a particle's state depends only on its birth state
and its age: the same at any frame rate. Planes, kill regions and dust act
after the flow; other fields keep the emitter stepped. The GPU step uses the
same flow, and a closed GPU emitter's culling box is exact while its forces
keep their directions. Independent review: PASS with fixes (turning field
frame, live switches, series precision).
```

Files: `crates/bevy_simple_effects/src/compat/simulate.rs`, `crates/bevy_simple_effects/src/simulate.wesl`, `crates/bevy_simple_effects/tests/it/gpu_sim.rs`, `crates/simple_effects/README.md`, `crates/simple_effects/src/closed.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/gpu.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/closed.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## 1149eb43 2026-11-21 SE11: the low-resolution particle pass (SFX-177..SFX-179)

```text
Appearance::resolution (Full, Half, Quarter) draws an emitter at half or a
quarter of the camera's size: after Bevy batches a camera's transparent phase
(depth prepass, no MSAA), those items are drawn apart with the camera's own
pipelines into a smaller target tested against its depth taken down, then
composited over the frame before post-processing with an edge-aware upsample
(simple_effects::low_res, mirrored in low_res.wesl). Soft and lit particles
read the scene at their full-size pixel. smoke_plume from inside at 1080p on
an M1 Pro: 89 ms full, 24 ms half, 8 ms quarter. Independent review: PASS with
fixes (viewports, six_way lights, pipeline readiness, exact viewport).
```

Files: `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/examples/gpu_smoke.rs`, `crates/bevy_simple_effects/src/compat.rs`, `crates/bevy_simple_effects/src/compat/low_res.rs`, `crates/bevy_simple_effects/src/looks/look.wesl`, `crates/bevy_simple_effects/src/looks/six_way.wesl`, `crates/bevy_simple_effects/src/low_res.wesl`, `crates/bevy_simple_effects/src/particle.wesl`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/simple_effects/README.md`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/low_res.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/low_res.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## 25c492ae 2026-11-21 SE10: culling bounds (SFX-173..SFX-176)

```text
Draws out of view are culled: quad_reach bounds how far the vertex stage
places a quad's corners; a CPU emitter's batch bounds are its quads' box; a GPU
emitter's a conservative box from its slots (spawn place, speed and age at
spawn, gravity times the response jitter, wind, largest size; local emitters
through the instance's transform), unbounded for fields without a speed limit,
sizes in pixels, and slots made stale by a live edit of the fields. The
adapter gives each draw its box as its Aabb (EmitterDraw requires NoAutoAabb)
before Bevy's visibility checks, NoFrustumCulling only when unbounded.
Independent review: FAIL, fixed (jitter, small local instances, live edits).
```

Files: `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/src/compat.rs`, `crates/bevy_simple_effects/src/culling.rs`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/tests/it/culling.rs`, `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/bevy_simple_effects/tests/it/gpu_sim.rs`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/simple_effects/src/batch.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/gpu.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/tests/it/culling.rs`, `crates/simple_effects/tests/it/instance.rs`, `crates/simple_effects/tests/it/light_edges.rs`, `crates/simple_effects/tests/it/lights.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/space.rs`, `docs/STATUS.md`, `docs/spec.md`

## ad79afbe 2026-11-21 FX2e: alchemy's dust field and spawn-time kill (SFX-171, SFX-172)

```text
The Freelancer port's FX2 gaps 10 and 14 (gap 12 recorded as covered by FX2b
animations): Field::Dust { center, radius } kills particles outside its sphere
and sets the age of those inside from their height through it (before the
move, as alchemy's fields before its integration; the last of several decides;
CPU only; the editor draws its sphere), tested against a transcription of
FLDustField::ApplyFieldToVel. An Alchemy emitter does not spawn a particle of a
life under 0.01 s, one a kill region removes, or one a dust field kills or ages
past its life, its random draws taken all the same. Independent review: PASS
with fixes.
```

Files: `crates/bevy_simple_effects/README.md`, `crates/simple_effects/README.md`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/field.rs`, `crates/simple_effects/src/gpu.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/alchemy.rs`, `crates/simple_effects/tests/it/fx2.rs`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/src/gizmos.rs`, `crates/simple_effects_editor/tests/it/gizmos.rs`, `docs/STATUS.md`, `docs/spec.md`

## c3ce9c8f 2026-11-21 FX2d: alchemy's emission arithmetic as an option (SFX-169, SFX-170)

```text
The Freelancer port's FX2 gaps 1, 2 and 4: EmitterDef::emission: Alchemy counts
an emitter's particles from the time since it last emitted (the fraction
dropped), adds its bursts' firings in [last_emit, age] as keys before the LOD
factor, carries the LOD fraction, settles a zero frequency, and spreads the
particles over the elapsed time and back along the path to the last emit's
place, inheriting the mean velocity since then. Carry stays the default. Tested
update by update against a transcription of UpdateEmitter. Independent review:
PASS with fixes (state handling: flash, live switches, first place, local
emitters, key walk, duration).
```

Files: `crates/simple_effects/README.md`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/alchemy.rs`, `crates/simple_effects/tests/it/fx2.rs`, `crates/simple_effects/tests/it/gpu.rs`, `docs/STATUS.md`, `docs/spec.md`

## 427f5f44 2026-11-21 FX2c: an emitter's orientation and its fields' frame (SFX-167, SFX-168)

```text
The Freelancer port's FX2 gaps 6 and 7: EmitterDef::orientation (Euler XYZ
degrees, the shape's samples turned about the emitter's origin; zero bit for bit
as before; the editor's shape gizmo turns too) and EmitterDef::field_space
(World, or Effect: gravity and wind turned by the instance's rotation each update,
on the CPU and the GPU through the update's copy, after animations). offset.* and
orientation.* are animatable. Parameters, docs, RON, Rust. Independent review:
PASS with fixes.
```

Files: `crates/simple_effects/README.md`, `crates/simple_effects/src/animate.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/fx2.rs`, `crates/simple_effects_editor/src/gizmos.rs`, `crates/simple_effects_editor/tests/it/gizmos.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## 80deb10f 2026-11-21 FX2b: shape and field numbers over time (SFX-165, SFX-166)

```text
The Freelancer port's FX2 gap 13: EmitterDef::animate, a list of animations each
driving one number of the emitter's shape or fields (animate::animatable: a Float
or Int parameter under shape. or fields[) by a property. Each update runs on a
copy with the values set (animate::apply, pure, once per update): emission, the
CPU fields, the GPU step and its tables, child emitters. param::set drops
animations whose number an edit takes away. Parameters, docs, RON, Rust; the path
typed in the dock or over ctl text, checked and undoable. Independent review: PASS
with fixes.
```

Files: `crates/simple_effects/README.md`, `crates/simple_effects/src/animate.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/gpu.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/fx2.rs`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/src/model/authoring.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/authoring.rs`, `crates/simple_effects_editor/tests/it/ui_authoring.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## 6d32d027 2026-11-21 FX2a: the LOD as a curve and a live cap over time (SFX-163, SFX-164)

```text
The Freelancer port's FX2 gaps 5 and 3: EmitterDef::lod_scale, a property (usually
a curve over Lod) that replaces the clamped LOD as the factor on an emitter's
counts (rate, per distance, bursts, child events), and EmitterDef::max_live, a
property capping the live particles (an update emits at most trunc(cap - live);
+inf is no cap). Both opt-in and left out of files; parameters (toggles that
start as the identity, .value properties in the curve editor), docs, RON and
Rust. Tested against a transcription of alchemy's UpdateEmitter count.
Independent review: PASS with fixes (more tests).
```

Files: `crates/simple_effects/README.md`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/alchemy.rs`, `crates/simple_effects/tests/it/fx2.rs`, `crates/simple_effects/tests/it/gpu.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/snippets/fx2.rs.txt`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## c5119106 2026-11-21 meteor: coma switched off (the user's edit in the editor)

```text
Saved from the editor, which also writes the file in its own longer format.
```

Files: `crates/bevy_simple_effects/assets/effects/meteor.effect.ron`

## b0f3a899 2026-11-21 SE2s: the editor's toolbar, a dock with tabs, a hovered emitter shown (SFX-161, SFX-162)

```text
The floating Effect and View windows become a toolbar (effect, file, history,
playback, seek, Simple/Advanced, scene, fps cap, FPS with the frame time held
for 0.5 s, particles, draws) and a resizable dock under the 3D view with the
tabs Emitters (rows with on/off, solo, live/capacity, edit; the selected
emitter's settings, Advanced groups in columns), Effect and View, laid out in
plain columns. The 3D camera's viewport is what the panels leave (a windowed
editor's panels draw on their own egui camera, ordered before the cameras'
update; offscreen runs unchanged), and the wheel over a panel no longer zooms.
Hovering an emitter's row draws its shape, a cross at its origin and its live
particles' box in magenta with its name (HoverEmitter, view state; ctl
hover_emitter, view dock_tab). The UI tests moved to the panels, per page.
Independent review: PASS with fixes.
```

Files: `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `crates/simple_effects_editor/src/config.rs`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/gizmos.rs`, `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/scene.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/gizmos.rs`, `crates/simple_effects_editor/tests/it/harness/mod.rs`, `crates/simple_effects_editor/tests/it/model.rs`, `crates/simple_effects_editor/tests/it/ui_authoring.rs`, `crates/simple_effects_editor/tests/it/ui_wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## 6654f125 2026-11-21 portal: an entry portal effect made during the Freelancer port's work

```text
A glowing rim with alternating cyan and magenta rings of streaks swirling to the
middle and sucked down a funnel; original, no data copied from anywhere.
```

Files: `crates/bevy_simple_effects/assets/effects/portal.effect.ron`

## d344eb6a 2026-11-21 meteor: a comet-like meteor tail that follows a moving asteroid

```text
An original effect made live in the editor, judged against a reference picture
the user chose: a white-hot head streak with a compact glare, a core ribbon from
white through ice blue to violet, a teal-to-violet veil, a faint wide haze, six
fine filaments fanning out with a slight downward curve, sparkles off by default.
Its ribbons breathe (widths cycle over the effect's time) and the core's and
veil's colours swing to green and back, via SE2r's looping curves of curves.
Controls: glow, tail length, sparkle.
```

Files: `crates/bevy_simple_effects/assets/effects/meteor.effect.ron`

## fa16d961 2026-11-21 SE2r: a curve of curves loops its outer value (SFX-159, SFX-160)

```text
Curve2::with_outer_loops(before, after): Clamp (default), Repeat or PingPong map
the outer value back into the outer keys with SFX-052's loop arithmetic (now one
function, curve::loop_into, shared with Curve::wrap bit for bit) before eval,
weights and nearest, so an outer NodeAge cycles between inner curves over the
effect's time, on the CPU and in the GPU tables. RepeatOffset and Extrapolate
are refused by param::validate. Parameters <path>.outer_before/.outer_after with
docs, RON {curves, blend, outer_before, outer_after} (left out when Clamp: old
files read and write as before), Rust .with_outer_loops(...), the curve
editor's selectors and ctl curve get. Independent review: PASS with fixes.
```

Files: `crates/simple_effects/README.md`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/curve.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/prop.rs`, `crates/simple_effects/tests/it/curve2_loops.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/snippets/curve2_loops.rs.txt`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/curve_editor.rs`, `crates/simple_effects_editor/tests/it/curve_modes.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## 494b496c 2026-11-20 docs: particle research and proposed units SE10..SE12

```text
A reading list from NVIDIA, Unreal and Unity mapped to units (docs/research-particles.md).
SE3 builds on SE2h's ribbon facing; SE5 is sorting only (soft particles done in SE2h);
new proposed units SE10 culling bounds, SE11 low-resolution particle pass, SE12 stateless
emitters.
```

Files: `docs/STATUS.md`, `docs/research-particles.md`

## 33efd290 2026-11-20 devenv: ship git in the shell

```text
Apple's /usr/bin/git stub resolves through xcrun, which the devenv shell points at a
Nix SDK without git ("error: tool 'git' not found").
```

Files: `devenv.nix`

## 0af467c2 2026-11-17 SE9: velocity quads along the world velocity, tail anchor, end-on fade (SFX-156..SFX-158)

```text
Appearance::velocity_axis: VelocityAxis { world, anchor, end_on_fade } (default: the velocity
facing as before, left out of files). world lays the quad along the particle's velocity in the
world, so seen end-on it shortens to a sliver and exactly end-on draws nothing; anchor: Tail
puts the particle at the quad's back end; end_on_fade culls within cull and fades from fade as
((cull - c) * scale)^2. simple_effects::velocity_quad is the shader's quad (CPU and GPU draws),
with parameters, docs, codegen and a GPU image test.
```

Files: `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/src/material.rs`, `crates/bevy_simple_effects/src/particle.wesl`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/authoring.rs`, `docs/STATUS.md`, `docs/spec.md`

## 464c0bc5 2026-11-17 SE8b: draws sort at their effect's place in a fixed order (SFX-155)

```text
A draw entity sat at the world's origin and Bevy sorts a transparent draw at its mesh's bounds'
centre, (0, 0, (quads - 1)/2) for a quad mesh. Since SE8 gave small draws one shared 64-quad
mesh, the draws of different effects sorted at exactly the same distance and Bevy broke the tie
by its retained phase's order, which follows entity hash sets: other entity ids, another image.

quad_mesh is now bounded around its origin (one unindexed vertex), each draw sits at its
effect's translation after propagation (place_draws), and each effect gets a sort slot by the
order effects are made (EFFECT_ORDER_STEP, EFFECT_SLOTS; the later over the earlier).
```

Files: `crates/bevy_simple_effects/src/compat.rs`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/material.rs`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/bevy_simple_effects/tests/it/headless.rs`, `docs/STATUS.md`, `docs/spec.md`

## 7b49eebf 2026-11-17 proptest seed: an edited near_fade start round-trips through RON (SFX-152)

Files: `crates/simple_effects/tests/proptest-regressions/authoring.txt`

## d6825555 2026-11-17 SE8: near-camera fade, empty fragments discarded, draws sized by their live particles (SFX-152..SFX-154)

```text
Appearance::near_fade: NearFade { start, length } (particle sizes of view depth, default off)
fades a particle's alpha in the vertex shader of every CPU and GPU draw and collapses a quad
faded to 0; the base and look fragment shaders discard fragments that add nothing; a draw's
mesh holds the quads its live particles need (DrawnQuads, drawn_quads) instead of its
capacity, and its buffer is made uninitialized. gpu_smoke gains --near-fade.
```

Files: `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/examples/gpu_smoke.rs`, `crates/bevy_simple_effects/src/compat.rs`, `crates/bevy_simple_effects/src/gpu.rs`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/looks/look.wesl`, `crates/bevy_simple_effects/src/material.rs`, `crates/bevy_simple_effects/src/particle.wesl`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/bevy_simple_effects/tests/it/gpu_sim.rs`, `crates/bevy_simple_effects/tests/it/headless.rs`, `crates/simple_effects/src/batch.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/authoring.rs`, `docs/STATUS.md`, `docs/spec.md`

## 1a293153 2026-11-17 gpu_smoke: --width/--height, --inside, --sparse N emitters, --no-plume (fill-rate and fixed-cost measurements)

Files: `crates/bevy_simple_effects/examples/gpu_smoke.rs`

## 52ce8d58 2026-11-16 SE7 review fixes: waiting frames, the no-compute path, the editor's live count, the tables' key

```text
The independent review found no difference between simulate.wesl and the core and none in
the uniform's layout. Fixed:
- Frames waiting for the compute pipeline could hold two spawn records for one slot (a race in
  the spawn pass) and records of particles already dead: merge_spawns ages each waiting record
  along its velocity, drops it at its lifetime's end or when its slot is taken again.
- sync_backend never ran (is_added on a system's first run): it now compares with what it last
  saw, so effects placed before a device turned out to have no compute shaders are built anew;
  gather_frames makes no frame without a backend.
- The editor's per-emitter live count of a GPU emitter (live_of, not the empty batch).
- The tables were built anew on inputs no row reads (SFX-149's rule): the key holds only what
  the rows read.
- Adoption sized the slots by the baked definition's capacity; the pool's is the one the
  adapter's buffers have.
- Dispatches clamped to 65 535 workgroups.
Tests for the rules' untested sentences (a GPU child emitter, birth order, a reset after a
restart, both inputs in a colour/channel/field, the drawn picture against the CPU's, the
header's plane). just check 484/484, just test-gpu 248/248.
```

Files: `crates/bevy_simple_effects/src/compat/simulate.rs`, `crates/bevy_simple_effects/src/gpu.rs`, `crates/bevy_simple_effects/tests/it/gpu_sim.rs`, `crates/bevy_simple_effects/tests/it/headless.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/gpu.rs`, `crates/simple_effects/tests/it/gpu.rs`, `crates/simple_effects_editor/src/control/server.rs`, `docs/STATUS.md`, `docs/spec.md`

## 306df023 2026-11-16 SE7: simulation on the GPU (EmitterDef::simulation, a compute pass; SFX-146..SFX-151)

```text
Review (the user, 2026-11-15: the library does not simulate on the GPU): every particle was
stepped, aged and packed on one CPU thread, 40 to 170 ns a particle a frame (the new
simple_effects example bench), so 100 000 smoke particles took 17 ms.

- Core: EmitterDef::simulation (Cpu default, Gpu; parameter, doc, RON, Rust export),
  simple_effects::gpu (what keeps an emitter on the CPU, Slots, Spawn, the tables of the
  per-particle properties, Step), EffectInstance::set_gpu / gpu_frame / on_gpu / live_of. The
  births are the CPU's bit for bit; without a backend everything runs as before.
- Adapter: simulate.wesl (field::act, step_particles and the packing on the GPU),
  compat/simulate.rs (pipeline, per-draw buffers, the pass before the cameras), gpu.rs
  (EffectsGpu, GpuDraw, GpuSimulationReady), SimpleEffectsPlugin::gpu_simulation; the looks
  read the same particle buffer. The instances update on Bevy's task pool (SFX-018).
- The effect smoke_plume (a file) and the example gpu_smoke (timings, --cpu, --size).
- Measured on an M1 Pro: 100 000 small particles 19.1 ms a frame on the CPU, 2.6 ms on the
  GPU; a million 15.3 ms. Large soft puffs are bound by the fill rate on both paths
  (docs/STATUS.md, SE7: review and numbers, with the follow-ups).

just check 479/479 (151 rules tested), just test-gpu 244/244.
```

Files: `CLAUDE.md`, `README.md`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/assets/effects/smoke_plume.effect.ron`, `crates/bevy_simple_effects/examples/gpu_smoke.rs`, `crates/bevy_simple_effects/src/compat.rs`, `crates/bevy_simple_effects/src/compat/simulate.rs`, `crates/bevy_simple_effects/src/gpu.rs`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/src/simulate.wesl`, `crates/bevy_simple_effects/tests/it/gpu_sim.rs`, `crates/bevy_simple_effects/tests/it/headless.rs`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/simple_effects/README.md`, `crates/simple_effects/examples/bench.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/gpu.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/gpu.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/decisions/0011-simple-effects.md`, `docs/spec.md`

## 7010bad9 2026-11-15 Bevy 0.20.1: the vendored bevy_render patch is gone

```text
Bevy 0.20.1 holds the fix bevyengine/bevy#26090 the particle storage buffers need, so
vendor/bevy_render-0.20.0 and the [patch.crates-io] section are removed (CLAUDE.md rule 8).
just test-gpu: 234/234 on 0.20.1.
```

Files: `.claude/skills/bevy-native/SKILL.md`, `.claude/skills/bevy-native/app-schedules.md`, `.claude/skills/bevy-native/assets.md`, `.claude/skills/bevy-native/ecs.md`, `.claude/skills/bevy-native/input-ui-audio.md`, `.claude/skills/bevy-native/migrations.md`, `.claude/skills/bevy-native/rendering.md`, `CLAUDE.md`, `Cargo.lock`, `Cargo.toml`, `README.md`, `vendor/bevy_render-0.20.0/.cargo-ok`, `vendor/bevy_render-0.20.0/.cargo_vcs_info.json`, `vendor/bevy_render-0.20.0/Cargo.toml`, `vendor/bevy_render-0.20.0/LICENSE-APACHE`, `vendor/bevy_render-0.20.0/LICENSE-MIT`, `vendor/bevy_render-0.20.0/README.md`, `vendor/bevy_render-0.20.0/src/batching/gpu_preprocessing.rs`, `vendor/bevy_render-0.20.0/src/batching/mod.rs`, `vendor/bevy_render-0.20.0/src/batching/no_gpu_preprocessing.rs`, `vendor/bevy_render-0.20.0/src/bindless.wesl`, `vendor/bevy_render-0.20.0/src/camera.rs`, `vendor/bevy_render-0.20.0/src/color_operations.wesl`, `vendor/bevy_render-0.20.0/src/combined_bind_group.rs`, `vendor/bevy_render-0.20.0/src/diagnostic/erased_render_asset_diagnostic_plugin.rs`, `vendor/bevy_render-0.20.0/src/diagnostic/internal.rs`, `vendor/bevy_render-0.20.0/src/diagnostic/mesh_allocator_diagnostic_plugin.rs`, `vendor/bevy_render-0.20.0/src/diagnostic/mod.rs`, `vendor/bevy_render-0.20.0/src/diagnostic/render_asset_diagnostic_plugin.rs`, `vendor/bevy_render-0.20.0/src/diagnostic/tracy_gpu.rs`, `vendor/bevy_render-0.20.0/src/erased_render_asset.rs`, `vendor/bevy_render-0.20.0/src/error_handler.rs`, `vendor/bevy_render-0.20.0/src/globals.rs`, `vendor/bevy_render-0.20.0/src/globals.wesl`, `vendor/bevy_render-0.20.0/src/gpu_component_array_buffer.rs`, `vendor/bevy_render-0.20.0/src/gpu_readback.rs`, `vendor/bevy_render-0.20.0/src/lib.rs`, `vendor/bevy_render-0.20.0/src/material_bind_groups.rs`, `vendor/bevy_render-0.20.0/src/maths.wesl`, `vendor/bevy_render-0.20.0/src/mesh/allocator.rs`, `vendor/bevy_render-0.20.0/src/mesh/metadata_types.wesl`, `vendor/bevy_render-0.20.0/src/mesh/mod.rs`, `vendor/bevy_render-0.20.0/src/mesh/morph.rs`, `vendor/bevy_render-0.20.0/src/occlusion_culling/mesh_preprocess_types.wesl`, `vendor/bevy_render-0.20.0/src/occlusion_culling/mod.rs`, `vendor/bevy_render-0.20.0/src/pipelined_rendering.rs`, `vendor/bevy_render-0.20.0/src/render_asset.rs`, `vendor/bevy_render-0.20.0/src/render_phase/draw.rs`, `vendor/bevy_render-0.20.0/src/render_phase/draw_state.rs`, `vendor/bevy_render-0.20.0/src/render_phase/mod.rs`, `vendor/bevy_render-0.20.0/src/render_phase/rangefinder.rs`, `vendor/bevy_render-0.20.0/src/render_resource/atomic_pod.rs`, `vendor/bevy_render-0.20.0/src/render_resource/batched_uniform_buffer.rs`, `vendor/bevy_render-0.20.0/src/render_resource/bind_group.rs`, `vendor/bevy_render-0.20.0/src/render_resource/bind_group_entries.rs`, `vendor/bevy_render-0.20.0/src/render_resource/bind_group_layout.rs`, `vendor/bevy_render-0.20.0/src/render_resource/bindless.rs`, `vendor/bevy_render-0.20.0/src/render_resource/buffer.rs`, `vendor/bevy_render-0.20.0/src/render_resource/buffer_vec.rs`, `vendor/bevy_render-0.20.0/src/render_resource/gpu_array_buffer.rs`, `vendor/bevy_render-0.20.0/src/render_resource/mod.rs`, `vendor/bevy_render-0.20.0/src/render_resource/pipeline.rs`, `vendor/bevy_render-0.20.0/src/render_resource/pipeline_cache.rs`, `vendor/bevy_render-0.20.0/src/render_resource/pipeline_specializer.rs`, `vendor/bevy_render-0.20.0/src/render_resource/sparse_buffer_update.wesl`, `vendor/bevy_render-0.20.0/src/render_resource/sparse_buffer_vec.rs`, `vendor/bevy_render-0.20.0/src/render_resource/specializer.rs`, `vendor/bevy_render-0.20.0/src/render_resource/storage_buffer.rs`, `vendor/bevy_render-0.20.0/src/render_resource/texture.rs`, `vendor/bevy_render-0.20.0/src/render_resource/uniform_buffer.rs`, `vendor/bevy_render-0.20.0/src/renderer/mod.rs`, `vendor/bevy_render-0.20.0/src/renderer/raw_vulkan_init.rs`, `vendor/bevy_render-0.20.0/src/renderer/render_context.rs`, `vendor/bevy_render-0.20.0/src/renderer/render_device.rs`, `vendor/bevy_render-0.20.0/src/renderer/wgpu_wrapper.rs`, `vendor/bevy_render-0.20.0/src/settings.rs`, `vendor/bevy_render-0.20.0/src/slab_allocator.rs`, `vendor/bevy_render-0.20.0/src/storage.rs`, `vendor/bevy_render-0.20.0/src/test_utils.rs`, `vendor/bevy_render-0.20.0/src/texture/fallback_image.rs`, `vendor/bevy_render-0.20.0/src/texture/gpu_image.rs`, `vendor/bevy_render-0.20.0/src/texture/manual_texture_view.rs`, `vendor/bevy_render-0.20.0/src/texture/mod.rs`, `vendor/bevy_render-0.20.0/src/texture/texture_attachment.rs`, `vendor/bevy_render-0.20.0/src/texture/texture_cache.rs`, `vendor/bevy_render-0.20.0/src/uniform.rs`, `vendor/bevy_render-0.20.0/src/utils.wesl`, `vendor/bevy_render-0.20.0/src/view.wesl`, `vendor/bevy_render-0.20.0/src/view/composition.rs`, `vendor/bevy_render-0.20.0/src/view/mod.rs`, `vendor/bevy_render-0.20.0/src/view/visibility/mod.rs`, `vendor/bevy_render-0.20.0/src/view/visibility/range.rs`, `vendor/bevy_render-0.20.0/src/view/window/mod.rs`, `vendor/bevy_render-0.20.0/src/view/window/screenshot.rs`, `vendor/bevy_render-0.20.0/src/view/window/screenshot.wesl`

## 28d25955 2026-11-05 SE2q: particles in the instance's space and quads across the velocity (SFX-144, SFX-145)

```text
EmitterDef::space (Space::World default, Space::Local: simulated in the instance's frame,
packed through its current transform, fields in that frame, children's events taken across
spaces) and Facing::Perp { viewing_angle_fade } (quads across the velocity with a kept
per-particle axis carried in one more batch vec4, facing 4 in the shader, an edge-on fade).
```

Files: `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/src/material.rs`, `crates/bevy_simple_effects/src/particle.wesl`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/simple_effects/README.md`, `crates/simple_effects/src/batch.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/light.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/pool.rs`, `crates/simple_effects/tests/it/light_edges.rs`, `crates/simple_effects/tests/it/lights.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/space.rs`, `crates/simple_effects_editor/src/cost.rs`, `docs/STATUS.md`, `docs/spec.md`

## 4c0c7ed1 2026-11-01 SE2l: axis facing (quads in a fixed plane) and screen-space size (SFX-142, SFX-143)

Files: `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/src/compat.rs`, `crates/bevy_simple_effects/src/material.rs`, `crates/bevy_simple_effects/src/particle.wesl`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/authoring.rs`, `crates/simple_effects_editor/src/cost.rs`, `docs/STATUS.md`, `docs/spec.md`

## cb96a6f9 2026-11-01 SE2p: child emitters (EmitterDef::trigger: birth, death, every interval; SFX-141)

Files: `README.md`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/structure.rs`, `crates/simple_effects/tests/it/children.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/src/model/authoring.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## d23e1908 2026-11-01 SE2o: timeline scrubbing (simple_effects::Timeline, the editor's seek slider and ctl seek; SFX-139, SFX-140)

Files: `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/timeline.rs`, `crates/simple_effects/tests/it/instance.rs`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `crates/simple_effects_editor/src/control/cli.rs`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/scene.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/control.rs`, `crates/simple_effects_editor/tests/it/shell.rs`, `docs/STATUS.md`, `docs/spec.md`

## 727ec380 2026-11-01 SE2n: the particle spreadsheet (ParticleRow, ctl particles, the Particles window; SFX-136..SFX-138)

Files: `crates/simple_effects/src/batch.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/tests/it/instance.rs`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `crates/simple_effects_editor/src/config.rs`, `crates/simple_effects_editor/src/control/cli.rs`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/control/server.rs`, `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/particles.rs`, `crates/simple_effects_editor/src/scene.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/control.rs`, `crates/simple_effects_editor/tests/it/control_tcp.rs`, `crates/simple_effects_editor/tests/it/ui_wiring.rs`, `docs/STATUS.md`, `docs/spec.md`

## 8a629061 2026-11-01 STATUS: SE2l (axis facing, screen-space size) and SE2m (2D) proposed

Files: `docs/STATUS.md`

## 52ce3d84 2026-11-01 Docs: six-way lighting guide (own bake and EmberGen), READMEs, AGENTS, STATUS SE2i..SE2k

Files: `README.md`, `crates/bevy_simple_effects/README.md`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `docs/STATUS.md`, `docs/six-way.md`

## 9527afcf 2026-11-01 SE2k: bake --six-way writes six-way lightmaps (SFX-134, SFX-135)

```text
Effects' draws take the effect's RenderLayers; particle lighting is seen along
its normal so Bevy's diffuse no longer depends on the camera.
```

Files: `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/particle.wesl`, `crates/bevy_simple_effects/tests/it/headless.rs`, `crates/simple_effects_editor/src/bake.rs`, `crates/simple_effects_editor/tests/it/bake.rs`, `docs/spec.md`

## ea218b1a 2026-11-01 SE2k: the six_way look (two lightmaps lit by the scene; Appearance::texture2, SFX-132, SFX-133)

Files: `crates/bevy_simple_effects/src/looks/look.wesl`, `crates/bevy_simple_effects/src/looks/mod.rs`, `crates/bevy_simple_effects/src/looks/six_way.wesl`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/look.rs`, `crates/simple_effects/tests/it/authoring.rs`, `crates/simple_effects/tests/it/looks.rs`, `docs/spec.md`

## 33533ff4 2026-11-01 SE2k: rounded lighting for lit particles (Appearance::rounded, SFX-131)

```text
Lit particles can be lit as balls instead of flat sheets, so a light from the
side brightens that side; the six-way baker needs it.
```

Files: `crates/bevy_simple_effects/assets/effects/galaxy_vortex.effect.ron`, `crates/bevy_simple_effects/src/looks/look.wesl`, `crates/bevy_simple_effects/src/material.rs`, `crates/bevy_simple_effects/src/particle.wesl`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/authoring.rs`, `docs/spec.md`

## 4eaca862 2026-11-01 SE2j: lit particles (Appearance::lit, SFX-130)

```text
Every look's fragment can take the light it receives: Bevy's PBR lighting of a
white rough sheet seen from both sides (the scene's lights, ambient and
environment light), mixed by lit_factor; off, nothing changes.
```

Files: `crates/bevy_simple_effects/src/looks/look.wesl`, `crates/bevy_simple_effects/src/material.rs`, `crates/bevy_simple_effects/src/particle.wesl`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/authoring.rs`, `docs/spec.md`

## 14f09e6d 2026-11-01 SE2i: the flipbook baker (simple_effects_editor bake; SFX-128, SFX-129)

```text
An effect file played offscreen at a fixed step, its frames captured into an
atlas the sprite look plays; plan and atlas are pure, the shell renders.
```

Files: `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `crates/simple_effects_editor/src/bake.rs`, `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/src/main.rs`, `crates/simple_effects_editor/tests/it/bake.rs`, `crates/simple_effects_editor/tests/it/main.rs`, `docs/spec.md`

## 7144ff52 2026-11-01 SE2i: flipbooks (the sprite look, Appearance::texture, EffectTextures; SFX-125, SFX-126, SFX-127 rule)

```text
The frames are a core function the shader repeats; the adapter binds the
emitter's texture (an app's EffectTextures, else the asset server).
```

Files: `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/looks/look.wesl`, `crates/bevy_simple_effects/src/looks/mod.rs`, `crates/bevy_simple_effects/src/looks/sprite.wesl`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/look.rs`, `crates/simple_effects/tests/it/authoring.rs`, `crates/simple_effects/tests/it/looks.rs`, `docs/spec.md`

## 98253b9b 2026-11-01 Emitters draw in their definition's order (depth bias per emitter, SFX-127)

```text
Transparent draws at the same distance were ordered by the materials' asset
ids; a new texture binding changed them and the additive sums by a few levels.
```

Files: `crates/bevy_simple_effects/src/material.rs`, `crates/bevy_simple_effects/src/render.rs`

## 9840bcda 2026-11-01 SE2h review fixes: halves round to even as WGSL does, particle lights take the packed colour, whole wave turns

```text
- glow's profile and spikes' rays rounded with round_ties_even, as the shaders'
  round() (4.5 rays were 5 on the CPU, 4 on the GPU).
- Particles-spread lights read the colour as packed, so the tints and the wave
  follow (they re-evaluated the colour curve).
- wave.turns rounded to a whole number: a fraction left a seam at θ = ±π.
```

Files: `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/light.rs`, `crates/simple_effects/src/look.rs`, `crates/simple_effects/src/wave.rs`, `crates/simple_effects/tests/it/explain.rs`, `crates/simple_effects/tests/it/instance.rs`, `crates/simple_effects/tests/it/looks.rs`, `docs/spec.md`

## 4edb4072 2026-11-01 READMEs and STATUS: SE2h

Files: `README.md`, `crates/bevy_simple_effects/README.md`, `crates/simple_effects/README.md`, `docs/STATUS.md`

## 6656b527 2026-11-01 SE2h: soft particles fade where they meet the scene (Appearance::soft, SFX-124)

```text
Every look's fragment faded by the core's soft_fade of how far the opaque scene
lies behind it, read from the view's depth prepass (none: unchanged). The
editor's camera gets a DepthPrepass; the Rust snippets of appearances with look
numbers now close with ..Default::default().
```

Files: `crates/bevy_simple_effects/src/looks/look.wesl`, `crates/bevy_simple_effects/src/material.rs`, `crates/bevy_simple_effects/src/particle.wesl`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/bevy_simple_effects/tests/it/snippets/laser_beam.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/muzzle_flash.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/thruster_flame.rs.txt`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/authoring.rs`, `crates/simple_effects_editor/src/scene.rs`, `docs/spec.md`

## 76d8c0e5 2026-11-01 SE2h: ribbons through an emitter's particles (Facing::Ribbon, SFX-123)

```text
The particles joined in the order they were born into one camera-facing band;
the corners are a core function the vertex shader repeats, both segments at a
joint sharing its corners so the band has no gaps.
```

Files: `crates/bevy_simple_effects/src/material.rs`, `crates/bevy_simple_effects/src/particle.wesl`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/ribbon.rs`, `crates/simple_effects/tests/it/authoring.rs`, `crates/simple_effects/tests/it/instance.rs`, `crates/simple_effects_editor/src/cost.rs`, `docs/spec.md`

## a64ebe33 2026-11-01 SE2h: the wisp look (value-noise smoke, dissolving with a glowing edge; SFX-122)

Files: `crates/bevy_simple_effects/src/looks/look.wesl`, `crates/bevy_simple_effects/src/looks/mod.rs`, `crates/bevy_simple_effects/src/looks/wisp.wesl`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/simple_effects/src/look.rs`, `crates/simple_effects/tests/it/looks.rs`, `docs/spec.md`

## b6d4c2d1 2026-11-01 SE2h: colours from a cosine palette and a blackbody's temperature (SFX-120, SFX-121)

```text
Both computed by the core as it packs the batch: the hue from the formula, the
colour's peak channel kept, so every look shows them.
```

Files: `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/tint.rs`, `crates/simple_effects/tests/it/authoring.rs`, `crates/simple_effects/tests/it/instance.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/spec.md`

## b041de04 2026-11-01 SE2h: the spikes look (diffraction spikes, colour fringes, anamorphic bar; SFX-119)

Files: `crates/bevy_simple_effects/src/looks/look.wesl`, `crates/bevy_simple_effects/src/looks/mod.rs`, `crates/bevy_simple_effects/src/looks/spikes.wesl`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/simple_effects/src/look.rs`, `crates/simple_effects/tests/it/looks.rs`, `docs/spec.md`

## b904b993 2026-11-01 SE2h: the glow look (falloff profiles, white-hot core, rim; SFX-118)

Files: `crates/bevy_simple_effects/src/looks/glow.wesl`, `crates/bevy_simple_effects/src/looks/look.wesl`, `crates/bevy_simple_effects/src/looks/mod.rs`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/simple_effects/src/look.rs`, `crates/simple_effects/tests/it/looks.rs`, `docs/spec.md`

## 284b3118 2026-11-01 STATUS: SE2g

Files: `docs/STATUS.md`

## 6ff150db 2026-11-01 SE2g: glow waves sweeping outward, around or in a spiral (GlowWave, SFX-117)

```text
The core multiplies each particle's colour by the wave's gain as it packs the
batch, so every look draws the waves without a shader of its own.
```

Files: `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/wave.rs`, `crates/simple_effects/tests/it/authoring.rs`, `crates/simple_effects/tests/it/instance.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/spec.md`

## 1ebc13f8 2026-11-01 SE2g: each particle's own response to the force fields (response_jitter, SFX-116)

Files: `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/field.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/authoring.rs`, `crates/simple_effects/tests/it/instance.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/spec.md`

## 86f964a6 2026-11-01 CLAUDE.md: functional core, imperative shell across all three crates

Files: `CLAUDE.md`

## 41701722 2026-10-31 SE2g: random burst pulses (repeat_jitter, count_jitter)

```text
A repeating burst can fire late in its interval and emit more or fewer particles
at random: `repeat_jitter` places firing n at time + repeat·(n + j·h), `count_jitter`
scales its count by 1 ± j (SFX-115). The random numbers are hashes of the seed,
emitter, burst and firing, drawn from no generator, so the particles' own random
numbers are unchanged; both 0 keep SFX-008 exactly. Parameters, docs, validation,
RON (left out when 0) and the Rust snippet (`..Default::default()`); `Burst` is
`Default` now, so the literals in tests, snippets and the example close with it.

Asked by the user while making galaxy_vortex: pulses of emission with a random factor.
```

Files: `crates/bevy_simple_effects/examples/code_effect.rs`, `crates/bevy_simple_effects/tests/it/old_presets/dust_motes.rs`, `crates/bevy_simple_effects/tests/it/old_presets/muzzle_flash.rs`, `crates/bevy_simple_effects/tests/it/old_presets/sparks.rs`, `crates/bevy_simple_effects/tests/it/snippets/dust_motes.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/muzzle_flash.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/sparks.rs.txt`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/alchemy.rs`, `crates/simple_effects/tests/it/authoring.rs`, `crates/simple_effects/tests/it/explain.rs`, `crates/simple_effects/tests/it/fields.rs`, `crates/simple_effects/tests/it/instance.rs`, `crates/simple_effects/tests/it/quick.rs`, `crates/simple_effects/tests/it/shapes.rs`, `crates/simple_effects/tests/it/snippets/quick.rs.txt`, `crates/simple_effects/tests/it/structure.rs`, `crates/simple_effects_editor/tests/it/authoring_ctl.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/spec.md`

## b1272613 2026-10-31 SE2g: the twinkle look and the streak's pulse

```text
A sixth built-in look, `twinkle`: a soft glow whose brightness pulses per particle,
each at its own rate and phase from its seed, white-hot at the top of a pulse
(SFX-112). The pulse and gain are core functions the shader repeats (SFX-113).
The `streak` look takes the same pulse as five more numbers, off by default
(gain exactly 1), so existing streaks draw as before (SFX-114).

Asked by the user while making galaxy_vortex live in the editor.
```

Files: `crates/bevy_simple_effects/src/looks/look.wesl`, `crates/bevy_simple_effects/src/looks/mod.rs`, `crates/bevy_simple_effects/src/looks/streak.wesl`, `crates/bevy_simple_effects/src/looks/twinkle.wesl`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/simple_effects/src/look.rs`, `crates/simple_effects/tests/it/looks.rs`, `docs/spec.md`

## 504a3813 2026-10-30 History newest first with each commit's files; history-search skill and scripts/history.py; CLAUDE.md's next work for the port's effects

Files: `.claude/skills/history-search/SKILL.md`, `CLAUDE.md`, `docs/HISTORY.md`, `scripts/history.py`

## 976a4a0c 2026-10-30 docs/HISTORY.md: the 104 commits of the simple-effects branch in christ0pher/flx

Files: `README.md`, `docs/HISTORY.md`

## 45c340a5 2026-10-30 simple-particle-effects: the library and its editor in their own repository

```text
Moved from christ0pher/flx (branch simple-effects, f2ef559, units SE0..SE2e):
simple_effects (the engine-free core), bevy_simple_effects (the Bevy 0.20
adapter and presets) and simple_effects_editor (the egui editor and its
control CLI for agents), with the spec (docs/spec.md, SFX-001..), the status
(docs/STATUS.md) and the decision record.

Own workspace with bevy_render 0.20.0 patched from vendor/ (bevyengine/bevy#26090),
devenv, justfile (check, test-gpu, spec, lint-tests, editor), CLAUDE.md and the
skills effects-unit, effect-live-session, bevy-native and spec-coverage.

New preset missile_trail (SE2f): a blue jet (core, diffuse flickering flame,
glow, a halo of tiny bloomy sparks) over smoke_trail's smoke, with its own
texts and the controls jet and sparks.

just check: 364 tests, 111/111 spec rules named by tests; just test-gpu: 211.
```

Files: `.claude/skills/bevy-native/SKILL.md`, `.claude/skills/bevy-native/app-schedules.md`, `.claude/skills/bevy-native/assets.md`, `.claude/skills/bevy-native/ecs.md`, `.claude/skills/bevy-native/input-ui-audio.md`, `.claude/skills/bevy-native/migrations.md`, `.claude/skills/bevy-native/rendering.md`, `.claude/skills/bevy-native/src.sh`, `.claude/skills/bevy-native/suspects.sh`, `.claude/skills/effect-live-session/SKILL.md`, `.claude/skills/effects-unit/SKILL.md`, `.claude/skills/spec-coverage/SKILL.md`, `.envrc`, `.gitignore`, `CLAUDE.md`, `Cargo.lock`, `Cargo.toml`, `LICENSE-APACHE`, `LICENSE-MIT`, `README.md`, `crates/bevy_simple_effects/CONTRIBUTING.md`, `crates/bevy_simple_effects/Cargo.toml`, `crates/bevy_simple_effects/LICENSE-APACHE`, `crates/bevy_simple_effects/LICENSE-MIT`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/THIRD_PARTY.md`, `crates/bevy_simple_effects/assets/effects/dust_motes.effect.ron`, `crates/bevy_simple_effects/assets/effects/laser_beam.effect.ron`, `crates/bevy_simple_effects/assets/effects/missile_trail.effect.ron`, `crates/bevy_simple_effects/assets/effects/muzzle_flash.effect.ron`, `crates/bevy_simple_effects/assets/effects/smoke_trail.effect.ron`, `crates/bevy_simple_effects/assets/effects/sparks.effect.ron`, `crates/bevy_simple_effects/assets/effects/thruster_flame.effect.ron`, `crates/bevy_simple_effects/assets/effects/vortex.effect.ron`, `crates/bevy_simple_effects/examples/code_effect.rs`, `crates/bevy_simple_effects/src/compat.rs`, `crates/bevy_simple_effects/src/effects/mod.rs`, `crates/bevy_simple_effects/src/files.rs`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/looks/beam.wesl`, `crates/bevy_simple_effects/src/looks/flame.wesl`, `crates/bevy_simple_effects/src/looks/look.wesl`, `crates/bevy_simple_effects/src/looks/mod.rs`, `crates/bevy_simple_effects/src/looks/star.wesl`, `crates/bevy_simple_effects/src/looks/streak.wesl`, `crates/bevy_simple_effects/src/material.rs`, `crates/bevy_simple_effects/src/meshes.rs`, `crates/bevy_simple_effects/src/particle.wesl`, `crates/bevy_simple_effects/src/probe.rs`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/src/sdf.wesl`, `crates/bevy_simple_effects/tests/it/authoring.rs`, `crates/bevy_simple_effects/tests/it/files.rs`, `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/bevy_simple_effects/tests/it/headless.rs`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/bevy_simple_effects/tests/it/meshes.rs`, `crates/bevy_simple_effects/tests/it/old_presets/dust_motes.rs`, `crates/bevy_simple_effects/tests/it/old_presets/laser_beam.rs`, `crates/bevy_simple_effects/tests/it/old_presets/mod.rs`, `crates/bevy_simple_effects/tests/it/old_presets/muzzle_flash.rs`, `crates/bevy_simple_effects/tests/it/old_presets/sparks.rs`, `crates/bevy_simple_effects/tests/it/old_presets/thruster_flame.rs`, `crates/bevy_simple_effects/tests/it/preset_files.rs`, `crates/bevy_simple_effects/tests/it/presets.rs`, `crates/bevy_simple_effects/tests/it/probe.rs`, `crates/bevy_simple_effects/tests/it/registry.rs`, `crates/bevy_simple_effects/tests/it/snippets/dust_motes.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/laser_beam.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/muzzle_flash.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/smoke_trail.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/sparks.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/thruster_flame.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/vortex.rs.txt`, `crates/simple_effects/CONTRIBUTING.md`, `crates/simple_effects/Cargo.toml`, `crates/simple_effects/LICENSE-APACHE`, `crates/simple_effects/LICENSE-MIT`, `crates/simple_effects/README.md`, `crates/simple_effects/src/batch.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/curve.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/field.rs`, `crates/simple_effects/src/io.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/light.rs`, `crates/simple_effects/src/look.rs`, `crates/simple_effects/src/noise.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/pool.rs`, `crates/simple_effects/src/prop.rs`, `crates/simple_effects/src/quick.rs`, `crates/simple_effects/src/rng.rs`, `crates/simple_effects/src/shape.rs`, `crates/simple_effects/src/structure.rs`, `crates/simple_effects/tests/it/alchemy.rs`, `crates/simple_effects/tests/it/authoring.rs`, `crates/simple_effects/tests/it/curve_modes.rs`, `crates/simple_effects/tests/it/curves.rs`, `crates/simple_effects/tests/it/explain.rs`, `crates/simple_effects/tests/it/fields.rs`, `crates/simple_effects/tests/it/instance.rs`, `crates/simple_effects/tests/it/light_edges.rs`, `crates/simple_effects/tests/it/lights.rs`, `crates/simple_effects/tests/it/looks.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/quick.rs`, `crates/simple_effects/tests/it/shapes.rs`, `crates/simple_effects/tests/it/snippets/curve_modes.rs.txt`, `crates/simple_effects/tests/it/snippets/fields.rs.txt`, `crates/simple_effects/tests/it/snippets/lights.rs.txt`, `crates/simple_effects/tests/it/snippets/quick.rs.txt`, `crates/simple_effects/tests/it/structure.rs`, `crates/simple_effects/tests/proptest-regressions/curve_modes.txt`, `crates/simple_effects/tests/proptest-regressions/fields.txt`, `crates/simple_effects/tests/proptest-regressions/lights.txt`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/CONTRIBUTING.md`, `crates/simple_effects_editor/Cargo.toml`, `crates/simple_effects_editor/LICENSE-APACHE`, `crates/simple_effects_editor/LICENSE-MIT`, `crates/simple_effects_editor/README.md`, `crates/simple_effects_editor/examples/own_effect.rs`, `crates/simple_effects_editor/src/config.rs`, `crates/simple_effects_editor/src/control/cli.rs`, `crates/simple_effects_editor/src/control/mod.rs`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/control/server.rs`, `crates/simple_effects_editor/src/cost.rs`, `crates/simple_effects_editor/src/curve_editor.rs`, `crates/simple_effects_editor/src/export.rs`, `crates/simple_effects_editor/src/fps.rs`, `crates/simple_effects_editor/src/gizmos.rs`, `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/src/main.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/model/authoring.rs`, `crates/simple_effects_editor/src/scene.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/authoring.rs`, `crates/simple_effects_editor/tests/it/authoring_ctl.rs`, `crates/simple_effects_editor/tests/it/config.rs`, `crates/simple_effects_editor/tests/it/control.rs`, `crates/simple_effects_editor/tests/it/control_tcp.rs`, `crates/simple_effects_editor/tests/it/curve_modes.rs`, `crates/simple_effects_editor/tests/it/files.rs`, `crates/simple_effects_editor/tests/it/files_tcp.rs`, `crates/simple_effects_editor/tests/it/fps.rs`, `crates/simple_effects_editor/tests/it/gizmos.rs`, `crates/simple_effects_editor/tests/it/gpu.rs`, `crates/simple_effects_editor/tests/it/harness/mod.rs`, `crates/simple_effects_editor/tests/it/main.rs`, `crates/simple_effects_editor/tests/it/model.rs`, `crates/simple_effects_editor/tests/it/shell.rs`, `crates/simple_effects_editor/tests/it/simple.rs`, `crates/simple_effects_editor/tests/it/ui_authoring.rs`, `crates/simple_effects_editor/tests/it/ui_wiring.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `devenv.lock`, `devenv.nix`, `devenv.yaml`, `docs/STATUS.md`, `docs/decisions/0011-simple-effects.md`, `docs/spec.md`, `justfile`, `rust-toolchain.toml`, `scripts/lint-tests.sh`, `scripts/spec-coverage.py`, `vendor/bevy_render-0.20.0/.cargo-ok`, `vendor/bevy_render-0.20.0/.cargo_vcs_info.json`, `vendor/bevy_render-0.20.0/Cargo.toml`, `vendor/bevy_render-0.20.0/LICENSE-APACHE`, `vendor/bevy_render-0.20.0/LICENSE-MIT`, `vendor/bevy_render-0.20.0/README.md`, `vendor/bevy_render-0.20.0/src/batching/gpu_preprocessing.rs`, `vendor/bevy_render-0.20.0/src/batching/mod.rs`, `vendor/bevy_render-0.20.0/src/batching/no_gpu_preprocessing.rs`, `vendor/bevy_render-0.20.0/src/bindless.wesl`, `vendor/bevy_render-0.20.0/src/camera.rs`, `vendor/bevy_render-0.20.0/src/color_operations.wesl`, `vendor/bevy_render-0.20.0/src/combined_bind_group.rs`, `vendor/bevy_render-0.20.0/src/diagnostic/erased_render_asset_diagnostic_plugin.rs`, `vendor/bevy_render-0.20.0/src/diagnostic/internal.rs`, `vendor/bevy_render-0.20.0/src/diagnostic/mesh_allocator_diagnostic_plugin.rs`, `vendor/bevy_render-0.20.0/src/diagnostic/mod.rs`, `vendor/bevy_render-0.20.0/src/diagnostic/render_asset_diagnostic_plugin.rs`, `vendor/bevy_render-0.20.0/src/diagnostic/tracy_gpu.rs`, `vendor/bevy_render-0.20.0/src/erased_render_asset.rs`, `vendor/bevy_render-0.20.0/src/error_handler.rs`, `vendor/bevy_render-0.20.0/src/globals.rs`, `vendor/bevy_render-0.20.0/src/globals.wesl`, `vendor/bevy_render-0.20.0/src/gpu_component_array_buffer.rs`, `vendor/bevy_render-0.20.0/src/gpu_readback.rs`, `vendor/bevy_render-0.20.0/src/lib.rs`, `vendor/bevy_render-0.20.0/src/material_bind_groups.rs`, `vendor/bevy_render-0.20.0/src/maths.wesl`, `vendor/bevy_render-0.20.0/src/mesh/allocator.rs`, `vendor/bevy_render-0.20.0/src/mesh/metadata_types.wesl`, `vendor/bevy_render-0.20.0/src/mesh/mod.rs`, `vendor/bevy_render-0.20.0/src/mesh/morph.rs`, `vendor/bevy_render-0.20.0/src/occlusion_culling/mesh_preprocess_types.wesl`, `vendor/bevy_render-0.20.0/src/occlusion_culling/mod.rs`, `vendor/bevy_render-0.20.0/src/pipelined_rendering.rs`, `vendor/bevy_render-0.20.0/src/render_asset.rs`, `vendor/bevy_render-0.20.0/src/render_phase/draw.rs`, `vendor/bevy_render-0.20.0/src/render_phase/draw_state.rs`, `vendor/bevy_render-0.20.0/src/render_phase/mod.rs`, `vendor/bevy_render-0.20.0/src/render_phase/rangefinder.rs`, `vendor/bevy_render-0.20.0/src/render_resource/atomic_pod.rs`, `vendor/bevy_render-0.20.0/src/render_resource/batched_uniform_buffer.rs`, `vendor/bevy_render-0.20.0/src/render_resource/bind_group.rs`, `vendor/bevy_render-0.20.0/src/render_resource/bind_group_entries.rs`, `vendor/bevy_render-0.20.0/src/render_resource/bind_group_layout.rs`, `vendor/bevy_render-0.20.0/src/render_resource/bindless.rs`, `vendor/bevy_render-0.20.0/src/render_resource/buffer.rs`, `vendor/bevy_render-0.20.0/src/render_resource/buffer_vec.rs`, `vendor/bevy_render-0.20.0/src/render_resource/gpu_array_buffer.rs`, `vendor/bevy_render-0.20.0/src/render_resource/mod.rs`, `vendor/bevy_render-0.20.0/src/render_resource/pipeline.rs`, `vendor/bevy_render-0.20.0/src/render_resource/pipeline_cache.rs`, `vendor/bevy_render-0.20.0/src/render_resource/pipeline_specializer.rs`, `vendor/bevy_render-0.20.0/src/render_resource/sparse_buffer_update.wesl`, `vendor/bevy_render-0.20.0/src/render_resource/sparse_buffer_vec.rs`, `vendor/bevy_render-0.20.0/src/render_resource/specializer.rs`, `vendor/bevy_render-0.20.0/src/render_resource/storage_buffer.rs`, `vendor/bevy_render-0.20.0/src/render_resource/texture.rs`, `vendor/bevy_render-0.20.0/src/render_resource/uniform_buffer.rs`, `vendor/bevy_render-0.20.0/src/renderer/mod.rs`, `vendor/bevy_render-0.20.0/src/renderer/raw_vulkan_init.rs`, `vendor/bevy_render-0.20.0/src/renderer/render_context.rs`, `vendor/bevy_render-0.20.0/src/renderer/render_device.rs`, `vendor/bevy_render-0.20.0/src/renderer/wgpu_wrapper.rs`, `vendor/bevy_render-0.20.0/src/settings.rs`, `vendor/bevy_render-0.20.0/src/slab_allocator.rs`, `vendor/bevy_render-0.20.0/src/storage.rs`, `vendor/bevy_render-0.20.0/src/test_utils.rs`, `vendor/bevy_render-0.20.0/src/texture/fallback_image.rs`, `vendor/bevy_render-0.20.0/src/texture/gpu_image.rs`, `vendor/bevy_render-0.20.0/src/texture/manual_texture_view.rs`, `vendor/bevy_render-0.20.0/src/texture/mod.rs`, `vendor/bevy_render-0.20.0/src/texture/texture_attachment.rs`, `vendor/bevy_render-0.20.0/src/texture/texture_cache.rs`, `vendor/bevy_render-0.20.0/src/uniform.rs`, `vendor/bevy_render-0.20.0/src/utils.wesl`, `vendor/bevy_render-0.20.0/src/view.wesl`, `vendor/bevy_render-0.20.0/src/view/composition.rs`, `vendor/bevy_render-0.20.0/src/view/mod.rs`, `vendor/bevy_render-0.20.0/src/view/visibility/mod.rs`, `vendor/bevy_render-0.20.0/src/view/visibility/range.rs`, `vendor/bevy_render-0.20.0/src/view/window/mod.rs`, `vendor/bevy_render-0.20.0/src/view/window/screenshot.rs`, `vendor/bevy_render-0.20.0/src/view/window/screenshot.wesl`

# The Freelancer port's repository (christ0pher/flx)

## f2ef559e 2026-10-29 simple_effects_editor: `ctl emitter` refuses extra arguments (SFX-103)

```text
`emitter remove a b` removed `a` and dropped `b`, `emitter add x y` added `x`: a word too many
was silently ignored. `add` and `remove` now take a name only, `duplicate`, `rename` and `move`
one more, and anything after is an error.
```

Files: `crates/simple_effects_editor/src/control/cli.rs`, `crates/simple_effects_editor/tests/it/authoring_ctl.rs`

## 91ce3875 2026-10-29 simple_effects_editor: `ctl camera` refuses a place looking at its own position (SFX-108)

```text
What a `camera` request leaves out stays, so `--pos` on the kept target (or `--look-at` on the
kept position) asked the camera to look at its own position: the core only refused that when
both were given, and the shell's orbit then ignored the place while the reply said ok. The
request is now checked against the camera as it is.
```

Files: `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/tests/it/authoring_ctl.rs`

## ee15feaf 2026-10-29 simple_effects_editor: `ctl control set` keeps the control's value (SFX-105)

```text
Every `control set` rebuilt the control's kind with its value at the default, so changing only
its title, unit or a target moved a slider the user had set, and with it the effect's look; the
windows' fields keep it. The value now goes to the default only when the kind, range or default
changes.
```

Files: `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/tests/it/authoring_ctl.rs`, `docs/spec.md`

## 02f63017 2026-10-29 simple_effects_editor: an undo or redo keeps the selected emitter by name (SFX-103)

```text
Undo and redo replaced the definition but kept the selection's index, so undoing a move or a
removal before the selected emitter left another emitter selected. The selection now follows
the same emitter by name (a renamed one at its index; none when it is gone).
```

Files: `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/tests/it/authoring.rs`

## d7a2808f 2026-10-29 simple_effects: a removed emitter's light layers take their control targets, later ones move down (SFX-103)

```text
`EffectDef::remove_emitter` removed the light layers that followed the emitter but left the
named controls' targets on light layers (`lights[k].…`) as they were: a target on a removed
layer stayed (or pointed at the next layer), and a target on a later layer pointed at the layer
after its own. Such targets now go with their layer or follow it to its new index.
```

Files: `crates/simple_effects/src/structure.rs`, `crates/simple_effects/tests/it/structure.rs`, `docs/spec.md`

## 8e187ca4 2026-10-29 docs: emitters on and off, the emitter list and the control commands (SE2d, SE2e done)

```text
The editor's README (Simple and Advanced additions, the command table), AGENTS.md (a section
per new command: emitter switches and solo, the emitter list, new effects and texts, named
controls, whole curves and copies, RON read and applied, the camera and viewport shots, the
per-emitter cost), the crates' READMEs (`enabled`, `structure`, an emitter as RON), the lane's
STATUS rows with the decisions and follow-ups.
```

Files: `crates/bevy_simple_effects/README.md`, `crates/simple_effects/README.md`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `docs/STATUS.md`

## 22a605cb 2026-10-29 simple_effects_editor: emitters switched, soloed and restructured; texts, controls, curves, RON, camera, viewport shots and costs over ctl (SE2d, SE2e; SFX-102..SFX-111)

```text
Every new operation is an EditorAction through the core (one undo step, refusals change
nothing): solo, add (defaults or a template), duplicate, rename, remove and move emitters with
the control targets, light layers, selection, curve editor and the copies' EmitterMeshes kept
right; the effect's and emitters' texts (a new effect name moves it in the library, the
registry and on the copies); a new effect; named controls added, edited and removed; a whole
curve set and a curve copied; the effect or an emitter as RON, applied all or none; the camera
placed. ctl: emitter, text, new, control, curve set|copy, get --ron, apply, camera, screenshot
--viewport --crop, status's per-emitter cost (particles, draws, overdraw, cpu). The Simple
panel switches and solos emitters; Advanced has the texts, the emitter list and the control
editor. Size sliders are logarithmic.
```

Files: `crates/simple_effects_editor/src/control/cli.rs`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/control/server.rs`, `crates/simple_effects_editor/src/cost.rs`, `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/model/authoring.rs`, `crates/simple_effects_editor/src/scene.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/authoring.rs`, `crates/simple_effects_editor/tests/it/authoring_ctl.rs`, `crates/simple_effects_editor/tests/it/control.rs`, `crates/simple_effects_editor/tests/it/control_tcp.rs`, `crates/simple_effects_editor/tests/it/gpu.rs`, `crates/simple_effects_editor/tests/it/harness/mod.rs`, `crates/simple_effects_editor/tests/it/main.rs`, `crates/simple_effects_editor/tests/it/shell.rs`, `crates/simple_effects_editor/tests/it/ui_authoring.rs`, `crates/simple_effects_editor/tests/it/ui_wiring.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/spec.md`

## 1b1beeb2 2026-10-29 simple_effects: an emitter as RON; bevy_simple_effects: EffectRegistry::remove (SFX-104, SFX-107)

```text
io::emitter_to_ron / emitter_from_ron read and write one emitter as an effect file holds it;
the registry can drop an effect (an editor's renamed effect).
```

Files: `crates/bevy_simple_effects/src/lib.rs`, `crates/simple_effects/src/io.rs`

## ad02550a 2026-10-29 simple_effects: emitters on and off, and the emitter list changed with its references (SFX-102, SFX-103)

```text
EmitterDef::enabled (default on, left out of files and snippets when on): off, the emitter's
particles go at once, it emits nothing, its draw is hidden and the light layers that follow it
are dark. structure: emitter names checked, insert/remove/rename/move with the light layers'
indices and the control targets kept right; same_layout compares names.
```

Files: `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/bevy_simple_effects/tests/it/headless.rs`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/light.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/structure.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/structure.rs`, `docs/spec.md`

## 1eacfb05 2026-10-29 simple_effects STATUS: SE2e, the control CLI's missing functionality (user request)

Files: `docs/STATUS.md`

## 438f4a3f 2026-10-29 simple_effects STATUS: SE2d also adds, duplicates, renames and removes emitters

Files: `docs/STATUS.md`

## 35f0ea57 2026-10-29 simple_effects STATUS: SE2d, emitters on and off (user request)

Files: `docs/STATUS.md`

## 3c5c33f1 2026-10-29 docs: the probe's faces in turns and its burst refresh (SFX-101, SE2c)

```text
The editor's README and AGENTS.md (the View settings, the flag, the view key and the action),
the adapter's README, and the lane STATUS row with the measured cost and the follow-ups (the
one-frame lag of Bevy's filter, a following probe's faces from several places, the reach by
the effect's origin).
```

Files: `crates/bevy_simple_effects/README.md`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `docs/STATUS.md`

## 730129d3 2026-10-29 bevy_simple_effects: choose the probe's faces before a sun's cascades (SFX-101)

```text
Bevy builds a directional light's cascades for the active cameras only and the render world
unwraps one for every active camera a shadowed sun lights; faces chosen after the cascades
panicked in the editor's PBR scene (bevy_pbr light.rs:1922). ProbeSystems::Faces now runs
before SimulationLightSystems::UpdateDirectionalLightCascades. GPU test: the turns under a
shadowed sun (fails without the ordering).
```

Files: `crates/bevy_simple_effects/src/probe.rs`, `crates/bevy_simple_effects/tests/it/gpu.rs`

## 8d528892 2026-10-29 editor: the probe's faces in turns over 3 frames, the burst refresh as a setting (SFX-101)

```text
ProbeConfig defaults to every 3 frames with refresh_on_burst on (serde default on for older
forms); the View window's "refresh on bursts" checkbox with its explanation and the slider's
new one, --probe-refresh-on-burst on|off, view probe_refresh_on_burst, and the action
toggle_probe_refresh_on_burst, all through SetProbe/the model like the other probe settings.
Tests: the defaults and the toggle, the flag, the ctl round trip, the View window's checkbox
(the slider now moved to 2, 3 being the default) and the setting reaching the component.
```

Files: `crates/simple_effects_editor/src/config.rs`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/scene.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/config.rs`, `crates/simple_effects_editor/tests/it/control.rs`, `crates/simple_effects_editor/tests/it/model.rs`, `crates/simple_effects_editor/tests/it/ui_wiring.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`

## c4f9f318 2026-10-29 bevy_simple_effects: the probe's faces take turns, a flash renders the whole cube (SFX-101)

```text
every_n_frames = n renders about 6/n faces a frame (face_schedule: face f on k % n ==
f*n/6), each once in n frames, through the face cameras' is_active; only the frame's faces
are copied into the cube. Frame 0 and a frame on which an effect within the cameras' far
plane flashed render all six (refresh_on_burst, default on). Default n = 3. Placement stays
before propagation (ProbeSystems::Place); the faces are chosen after the effects' update and
before Bevy's visibility check (ProbeSystems::Faces). GPU tests: the sphere still reflects
with n = 1, 2, 3; a muzzle flash's burst on a frame whose turn is the face away from it is
reflected with the refresh, not without (seen the next frame: Bevy filters the cube before the
frame's cameras draw). The offscreen app and the capture folded into one helper each.
```

Files: `crates/bevy_simple_effects/src/compat.rs`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/probe.rs`, `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/bevy_simple_effects/tests/it/probe.rs`

## 59bebcb3 2026-10-29 simple_effects: an instance reports a flash (a start, a burst, a first particle); SFX-101

```text
EffectInstance::flashed: the last update was the first, the first after set_def, fired a
burst of at least one particle, or gave an emitter with no live particle some. The spec's
SFX-101 (the probe's faces in turns, a flash refreshing the cube) and SFX-034's rate text
pointing to it.
```

Files: `crates/simple_effects/src/effect.rs`, `crates/simple_effects/tests/it/instance.rs`, `docs/spec.md`

## ab8c20dc 2026-10-29 editor tests: every parameter reaches the running effect, every View setting Bevy (SFX-100)

```text
wiring.rs, one test per shipped preset: every parameter (the ctl params list) and every one a
structural choice brings, set through the action the Effect window sends, reaches the editor,
the registry and the running instance at that path and nowhere else, and undo restores them.
A preset's own parameter must change the particles, lights or spins of a seeded run, a draw's
material, or the draws, or change nothing for a reason checked on the definition (the last
key's interpolation, a flat segment, loop modes inside the keys' span, explicit tangents equal
to the automatic ones, ...). Each View setting reaches its component or resource (bloom,
tonemapping, exposure, clear colour, MSAA/FXAA/SMAA, the frame limiter, the lit scene and its
environment light, the probe, the effect lights, the light gizmos, time, the inputs, the
motion); each named control runs the definition its mapping makes, each reset puts it back.
GPU-gated: every appearance value remakes its draw's material with the new uniforms, undo the
old; the shape and light gizmos draw while on. The per_preset! macro moves to the harness.
STATUS records SE2b and two follow-ups.
```

Files: `crates/simple_effects_editor/tests/it/gpu.rs`, `crates/simple_effects_editor/tests/it/harness/mod.rs`, `crates/simple_effects_editor/tests/it/main.rs`, `crates/simple_effects_editor/tests/it/ui_wiring.rs`, `crates/simple_effects_editor/tests/it/wiring.rs`, `docs/STATUS.md`

## 0efc79f2 2026-10-29 simple_effects: a light offset's description says lights on particles stand on them

```text
The editor's wiring walk found the offset of a particles, bins or per_particle layer changing
nothing a run shows: those lights stand on their particles, the offset only places the ones
without a particle, dark. The description said it placed the layer's light.
```

Files: `crates/simple_effects/src/doc.rs`

## 44deecc2 2026-10-29 editor: fields that took values doing nothing, offered values they clamp, or edited a hidden curve

```text
Found by the widget tests (SFX-100):
- A sampling table of one sample was kept and made no table: param::set refuses 1 (SFX-055),
  and the curve editor's table steps from none to 2 and from 2 to none.
- An integer row offered four times its maximum also where the maximum is hard (lists'
  lengths, tables, counts, indices) and clamped the value back: ParamKind::Int carries
  'hard', the row's range ends there, ctl params lists it as hard_max.
- An undo that removed the selected inner curve (or key) left the selection on it: the curve
  editor drew the last inner curve, its edits went to the removed one and were refused. The
  selection is fitted to the definition after every change and every selection.
- The Simple panel's reset buttons had their own copy of the neutral values: they use the
  model's.
```

Files: `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/authoring.rs`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/curve_editor.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/ui_wiring.rs`, `docs/spec.md`

## 17a7d0bc 2026-10-29 editor tests: every widget driven through AccessKit sends what its label names (SFX-100)

```text
A headless harness runs ui::windows on an egui context with AccessKit on and acts on widgets
as a screen reader does (click, set value, focus, text, pointer input). The tests: every
Advanced row of every preset (found by its parameter's title under its emitter's header,
showing its value, sending its path), the Simple panel at and off its defaults (each control,
modifier and reset in order, the pickers in linear RGB), the Effect window's header, the View
window (each setting with the rest kept, the background in sRGB), and the curve editor (a curve
of curves, a curve, constants, the plot's clicks, double click, right click and drags). No
widget sends an action without input.
```

Files: `crates/simple_effects_editor/tests/it/harness/mod.rs`, `crates/simple_effects_editor/tests/it/main.rs`, `crates/simple_effects_editor/tests/it/ui_wiring.rs`, `docs/spec.md`

## 13b38f0a 2026-10-29 curve editor: a colour key's picker sends only its edit; a drag takes the key under the press

```text
The colour key's HDR multiplier and alpha sent the picker's colour back with them, which its
round trip had moved (0.46666664 came back 0.46666652). A drag of a key or a tangent handle
looked for it at the pointer when egui started the drag, which it does only once the pointer
has moved past its click distance: by then as far from the key as a key's reach, so a quick
drag took nothing. It now looks at the press origin.
```

Files: `crates/simple_effects_editor/src/curve_editor.rs`

## ea529d7d 2026-10-29 editor: the windows as one pure frame function; the background picker edits sRGB

```text
ui::windows(ctx, state, scratch, stats) draws the windows and returns the actions, so a test
drives them on a bare egui context; panels reads the frame statistics into ViewStats.

The View window's background is sRGB (the clear colour is Color::srgb of it) but egui's
picker edits linear RGB: the swatch showed another colour than the background. Its round trip
is also not exact (0.014 came back 0.014000004), so the render settings were sent and applied
every frame without input. The picker now edits the colour converted to linear and writes the
sRGB back only on an edit.
```

Files: `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/src/ui.rs`

## a57123a8 2026-10-29 SE2 verify: distance emission lists at most the pool's room; degenerate shapes tested

```text
- With emission by distance, an update listed every particle the rate and the distance owed
  before keeping the pool's room: a teleport of a billion units with 3 per unit tried to list
  three billion. Both lists rise, so only the room's earliest of each are listed (the same
  particles as before). Test: the teleport.
- A test samples every shape at zero sizes (spheres, cones, a disc, a point line, flat and
  empty boxes) and meshes without area (empty, collapsed, collinear, a NaN corner): finite
  points and unit directions.
```

Files: `crates/simple_effects/src/effect.rs`, `crates/simple_effects/tests/it/shapes.rs`

## 96bf2f8b 2026-10-29 SE2 verify: a field falloff's key times have a unit and an axis

```text
`ctl params` showed a radial or vortex falloff's `keys[i].t` with no unit and "the curve's
input axis ()": the falloff is a plain curve over the distance, without an input to name. Its
key times now read "the distance over the radius", unit "fraction of the radius"; the
parameter test asks every number for a unit.
```

Files: `crates/simple_effects/src/doc.rs`, `crates/simple_effects/tests/it/fields.rs`

## a058b5c1 2026-10-29 SE2 verify: one set of serde default helpers; the new fields' defaults left out

```text
- SE2 added three more copies of `zero_prop`/`is_zero_prop`/`is_zero` (emitter, field, shape)
  next to quick's and light's: one set in `prop`, used by all.
- SFX-096 says values at their defaults are left out of files, but a box's `surface`, the
  noise's `scroll` and `seed`, a plane's `friction` and `kill` and a kill region's `inside`
  were always written: `prop::is_default` skips them. The two SE2 preset files lose their
  `seed: 0` and zero `scroll`; the older presets are unchanged.
- A test keeps every shipped preset file in the form the library writes (the SE2 files had no
  such check).
```

Files: `crates/bevy_simple_effects/assets/effects/smoke_trail.effect.ron`, `crates/bevy_simple_effects/assets/effects/vortex.effect.ron`, `crates/bevy_simple_effects/tests/it/presets.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/field.rs`, `crates/simple_effects/src/light.rs`, `crates/simple_effects/src/prop.rs`, `crates/simple_effects/src/quick.rs`, `crates/simple_effects/src/shape.rs`

## 3ce23db2 2026-10-29 SE2 verify: one sampling choice and one scalar entry in the parameter walk

```text
- The shape's and the aim's sampling choices were the same code twice: `param::sampling`.
- `props_mut` pushed `per_distance` and each field's properties as hand-written copies of its
  `scalar` helper: the helper takes the path and group, the emitter's scalars are one list.
- The noise's strength listed for the curve editor as -20..20, the walk as 0..20: 0..20 both.
```

Files: `crates/simple_effects/src/param.rs`

## 84447d5a 2026-10-29 SE2 verify: two retail behaviours missing from the FX2 gap list

```text
- Gap 4: SubmitParticle moves a new particle ahead by its age offset along its shape's
  velocity only (`Q = W·AgeOffset`), not the inherited part; ours along the whole velocity.
- Gap 14 (new): FGenericFxObjectBase::Pad46 runs the fields on a copy of each particle before
  spawning it and drops one a field ages past its span (the dust field outside its radius), and
  any with a span below 0.01 s; ours spawn it and remove it one update later.
```

Files: `docs/STATUS.md`

## fbeca58c 2026-10-29 SE2 verify: the cube's axes turned onto -Z and the radial default as ease-out

```text
Two rows of the FX2 mapping did not follow the C++:
- FxCubeEmitter's Height is along its spread axis (+Y), so with the spread turned onto -Z its
  half extents are (Width, Depth, Height), not (W, H, D); the test compared x only and missed
  it. It now turns retail's points onto -Z and compares all three axes.
- RadialField_Attenuation's default ramp is in mode 3 (RampSingleEaseOut), not linear; the
  test used the same linear curve on both sides. It now transcribes the ease-out and maps it
  to an EaseOut curve.
STATUS, gap 6 and SFX-098 say so.
```

Files: `crates/simple_effects/tests/it/alchemy.rs`, `docs/spec.md`, `docs/STATUS.md`

## 760bb150 2026-10-29 SE2 verify: a plane's normal through the inverse transpose

```text
A plane's local normal went to world space through `transform_vector3`, so under a
non-uniform scale it was no longer at right angles to the plane: particles stopped on a turned
plane. `field::plane_world` maps it through the inverse transpose; the field and the editor's
gizmo share it. Test: a stretched effect's plane.
```

Files: `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/field.rs`, `crates/simple_effects/tests/it/fields.rs`, `crates/simple_effects_editor/src/gizmos.rs`

## 2f9d2b03 2026-10-29 SE2 verify: an old cone samples bit for bit (no `dir · 0` on its disc point)

```text
A cone without start distances added `dir · 0.0` to its disc point, which turns a `-0.0`
component into `+0.0`: equal as floats, not as bits. The cone now returns the disc point as
SE0 did; the old-shape test compares bits, a zero-radius cone included.
```

Files: `crates/simple_effects/src/shape.rs`, `crates/simple_effects/tests/it/shapes.rs`

## 4d07d3c6 2026-10-29 SE2 docs: lane status with the FX2 retail mapping and gaps, ADR 0011, READMEs, AGENTS.md

```text
STATUS: SE2 done, the table mapping every alchemy emitter and field parameter onto ours, the
thirteen FX2 gaps (frequency's dropped fraction, burst keys, max particles, inherited velocity,
LOD curve, node transforms, field frames, quantised random numbers, the collide trigger band,
dust's age rewrite, the beam field, field lifetimes, ramps on every number) and SE2's
follow-ups. ADR 0011's SE2 paragraph; the file format's new shapes and fields; the editor's
shape gizmos, flag, key and view key; AGENTS.md's shape, field and trail commands; CLAUDE.md's
crate rows.
```

Files: `CLAUDE.md (flx)`, `crates/bevy_simple_effects/README.md`, `crates/simple_effects/README.md`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `docs/decisions/0011-simple-effects.md`, `docs/STATUS.md`

## 33444c04 2026-10-29 SE2 spec: SFX-086..SFX-099

```text
Shapes with inner bounds and linear sampling, box/disc/line/mesh shapes with an aim, emission by
distance, air, radial and vortex fields, curl noise and jitter, planes, kill regions and
bounds, curves over speed, the new parameters and files, the editor's gizmos, alchemy's
emitters and fields mapped onto ours, the two presets; SFX-004, SFX-010 and SFX-016 point at
them.
```

Files: `docs/spec.md`

## db668b62 2026-10-29 SE2 editor: shape and field gizmos, the shape_debug switch

```text
gizmos::plan (pure) gives world-space lines for every emitter's shape outline and axis and
every field's influence (arrows for gravity, air and a vortex's axis and swirl, a sphere and
in/out arrows for a radial field, a square and normal for a plane, bounds and kill regions);
the shell draws copy 0's with Bevy's gizmos while shape_debug is on (J, --shape-debug, the View
window, `ctl view shape_debug=on`, `set_shape_debug`/`toggle_shape_debug`). Tests: outlines
bound their shapes' samples, the plan's arrows and boxes, the switch, ctl params and sets of
SE2's fields and shapes.
```

Files: `crates/simple_effects_editor/src/config.rs`, `crates/simple_effects_editor/src/control/cli.rs`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/gizmos.rs`, `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/scene.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/gizmos.rs`, `crates/simple_effects_editor/tests/it/main.rs`

## ea2239da 2026-10-29 SE2 presets: smoke_trail and vortex

```text
smoke_trail: exhaust glow and grey smoke left along a moving emitter's path (emission by
distance), stirred by curl-noise turbulence growing with the smoke's age, slowed by the air
toward a slow upward wind; controls density, turbulence, rise, trail length, smoke colour.
vortex: streaks born on a ring spiral into a glowing core around the -Z axis (a vortex field,
drag, a little noise, a kill region at the core) with a light; controls swirl, pull, density,
colour. Both original, with their provenance; their Rust snippets; a GPU test that the trail
stretches along a moving emitter and the swirl draws.
```

Files: `crates/bevy_simple_effects/assets/effects/smoke_trail.effect.ron`, `crates/bevy_simple_effects/assets/effects/vortex.effect.ron`, `crates/bevy_simple_effects/src/effects/mod.rs`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/bevy_simple_effects/tests/it/presets.rs`, `crates/bevy_simple_effects/tests/it/registry.rs`, `crates/bevy_simple_effects/tests/it/snippets/smoke_trail.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/vortex.rs.txt`

## dc1503d6 2026-10-29 SE1d review cleanup: one WESL helper for the peak and the soft glow, no unreachable default look

```text
particle.wesl gains particle_peak (a colour's brightest channel) and particle_soft_glow (the
squared smoothstep falloff), used by the default fragment and the beam, flame and star looks;
look.wesl's unreachable default branch is gone (the last look takes WGSL's default). Every GPU
test's image is byte-identical before and after (20 shots compared).
```

Files: `crates/bevy_simple_effects/src/looks/beam.wesl`, `crates/bevy_simple_effects/src/looks/flame.wesl`, `crates/bevy_simple_effects/src/looks/look.wesl`, `crates/bevy_simple_effects/src/looks/star.wesl`, `crates/bevy_simple_effects/src/particle.wesl`

## e8cb17cb 2026-10-29 SE2 adapter: mesh-surface emitters from Bevy meshes

```text
compat::mesh_surface reads a Mesh's triangles through Bevy's Mesh::triangles; an effect entity's
EmitterMeshes (emitter name -> Handle<Mesh>), or the shape's `mesh` path loaded through the
asset server, fills the triangles into the definition the instance runs once the mesh is
loaded, again when the mesh asset changes or the definition is swapped (particles kept).
```

Files: `crates/bevy_simple_effects/src/compat.rs`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/meshes.rs`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/bevy_simple_effects/tests/it/meshes.rs`

## 22d8a754 2026-10-29 SE2 core: box, disc, line and mesh emitters, retail sphere/cone bounds, distance emission, new fields

```text
Shapes move to simple_effects::shape: the sphere gains an inner radius and a sampling (uniform by
volume or linear, alchemy's), the cone an inner angle, start distances along its direction and a
sampling; new box (volume or faces by area), disc/ring, line and mesh-surface shapes (triangles
sampled by area) heading by an aim (a cone of angles around -Z, or outward). Old shapes draw
bit for bit as before.

Emission by distance travelled (per_distance, evenly along the path, merged with the rate),
the particle speed as a curve input over a per-emitter speed range, and the fields air, radial
(force or approach, falloff curve), vortex, curl-noise turbulence (seeded, Bevy-free), jitter
(alchemy's turbulence), collision planes and kill regions, with optional bounds. Parameters,
explanations, RON and Rust for all of them; tests against transcriptions of alchemy's emitters
and fields.
```

Files: `crates/bevy_simple_effects/examples/code_effect.rs`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/bevy_simple_effects/tests/it/old_presets/dust_motes.rs`, `crates/bevy_simple_effects/tests/it/old_presets/laser_beam.rs`, `crates/bevy_simple_effects/tests/it/old_presets/muzzle_flash.rs`, `crates/bevy_simple_effects/tests/it/old_presets/sparks.rs`, `crates/bevy_simple_effects/tests/it/old_presets/thruster_flame.rs`, `crates/bevy_simple_effects/tests/it/presets.rs`, `crates/bevy_simple_effects/tests/it/snippets/dust_motes.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/laser_beam.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/muzzle_flash.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/sparks.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/thruster_flame.rs.txt`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/field.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/light.rs`, `crates/simple_effects/src/noise.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/prop.rs`, `crates/simple_effects/src/shape.rs`, `crates/simple_effects/tests/it/alchemy.rs`, `crates/simple_effects/tests/it/authoring.rs`, `crates/simple_effects/tests/it/curves.rs`, `crates/simple_effects/tests/it/explain.rs`, `crates/simple_effects/tests/it/fields.rs`, `crates/simple_effects/tests/it/instance.rs`, `crates/simple_effects/tests/it/lights.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/quick.rs`, `crates/simple_effects/tests/it/shapes.rs`, `crates/simple_effects/tests/it/snippets/fields.rs.txt`, `crates/simple_effects/tests/it/snippets/lights.rs.txt`, `crates/simple_effects/tests/it/snippets/quick.rs.txt`, `crates/simple_effects/tests/proptest-regressions/fields.txt`, `crates/simple_effects_editor/examples/own_effect.rs`, `crates/simple_effects_editor/src/curve_editor.rs`, `crates/simple_effects_editor/src/model.rs`

## c02efa43 2026-10-29 SE1d docs: the files plugin's order (it panics after the AssetPlugin) and its relative directory

Files: `crates/bevy_simple_effects/README.md`, `docs/spec.md`

## 0b7094c3 2026-10-29 SE1d test: the shell's save copies the backup and a save-as never overwrites

```text
`export::save_file` had no test of its own: dropping its backup copy (a
mutation) left every test green, since the core's test checks only that a
shipped preset's save asks for a backup. The test saves over a file with a
backup, refuses a save-as onto it, and writes a new file whose backup is
not there yet.
```

Files: `crates/simple_effects_editor/tests/it/files.rs`

## f1dc1d2c 2026-10-29 SE1d test: a look's material is made from the baked definition

```text
The SE1c latent bug SE1d fixed (a draw's material made from the registered
definition instead of the one the instance runs, so a control on an appearance
value never showed) had no test. A GPU-gated test sets a control on the star
look's `core` and checks the draw's LookMaterial uniform holds the controlled
value; made from the registered definition (mutation) it fails, 2.5 for 5.0.
```

Files: `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `docs/spec.md`

## a2e4b355 2026-10-28 SE1d fix: a file that failed and reads again clears its error from the editor's message

```text
A broken outside edit set the message (and `status`'s `message`) to the error;
putting the file back as the editor had it changed nothing, so the error stayed
and an agent following AGENTS.md ("fix the file and it reloads") could not see
that the fix took. The core keeps the failed file and, at its next good load,
says `FILE reads again` unless the load said more (SFX-084).
```

Files: `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/tests/it/files.rs`, `docs/spec.md`

## 102ace85 2026-10-28 SE1d fix: curve keys, tangents and the struct variants refuse fields they do not know

```text
SFX-078 says every struct of a definition file refuses an unknown field, but
`Key`, `Tangents` and the struct variants of `Shape`, `Facing`, `Prop`,
`LightSpread` and `ControlKind` still ignored one: a typo such as
`Key(t: 0.0, value: 1.0, intrp: Smooth)` read silently as a linear key. A test
gives every struct-like form of the shipped presets one field more and expects
each refused, naming the field.
```

Files: `crates/simple_effects/src/curve.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/light.rs`, `crates/simple_effects/src/prop.rs`, `crates/simple_effects/src/quick.rs`, `crates/simple_effects/tests/it/looks.rs`

## 597a3412 2026-10-28 SE1d fix: an effects directory given relatively is the working directory's; the files plugin after the AssetPlugin panics

```text
Bevy resolves a relative asset source against the executable's directory (or
CARGO_MANIFEST_DIR) while the scan read the working directory, so
`--effects-dir rel` listed the files but never loaded them. EffectFilesPlugin
now makes its directory absolute, and the editor's core takes that directory.
Added after the AssetPlugin it panics instead of logging while every file fails.
Two missing directories no longer count as the shipped one.
```

Files: `crates/bevy_simple_effects/src/files.rs`, `crates/bevy_simple_effects/tests/it/files.rs`, `crates/simple_effects_editor/src/lib.rs`

## b840f9ff 2026-10-28 SE1d docs: spec SFX-075..SFX-085, lane STATUS, ADR 0011 (data-first effects, named looks), READMEs, AGENTS.md (edit the RON directly), CLAUDE.md rows

Files: `CLAUDE.md (flx)`, `crates/simple_effects/README.md`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `docs/decisions/0011-simple-effects.md`, `docs/spec.md`, `docs/STATUS.md`

## 1a17ceaa 2026-10-28 SE1d: the README's file example tested, a waiting outside edit dropped when another effect is shown, spec ids SFX-077/079/081/085 on their tests

```text
bevy_simple_effects' README gains the file format and the named looks;
a test reads its RON example.
```

Files: `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/tests/it/authoring.rs`, `crates/bevy_simple_effects/tests/it/files.rs`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/bevy_simple_effects/tests/it/preset_files.rs`, `crates/bevy_simple_effects/tests/it/registry.rs`, `crates/simple_effects/tests/it/looks.rs`, `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/tests/it/control.rs`

## 8ee1a12c 2026-10-28 bevy_simple_effects: Cargo.lock entries of the file_watcher feature; rustfmt of files.rs

Files: `Cargo.lock (flx)`, `crates/bevy_simple_effects/src/files.rs`

## 8561ad44 2026-10-28 simple_effects_editor: effect files (open, save, save as, live outside edits), ctl save/save_as/open/list/reload/keep

```text
The editor opens an effects directory (--effects-dir, the shipped
presets' by default on the command line; --hot-reload on|off) through
bevy_simple_effects' EffectFilesPlugin and lists its files in the
picker and an "effect files" list. Save (Ctrl+S) writes the shown
effect back to its file, a shipped preset's previous version kept in
EXPORT_DIR/backups; save as writes a new effect and file and never
overwrites. An outside edit of a file (a text editor, an agent) shows
live; with unsaved edits it waits: reload takes the file (an undo
step), keep keeps the edits. The core does it all as actions
(FileChanged, FileFailed, Save, SaveAs, Saved, Open, Reload,
KeepEdits, FileText) and effects (SaveFile, ReadEffectFile); file
events carry the new `file` source.

ctl gets save, save_as NAME, open NAME|FILE, list, reload and keep;
status and watch events report the file and a waiting outside edit.
Leftovers: `ctl curve PATH` without --inner opens the inner curve
nearest the live input, as the curve editor does; every control request
ends with a Commit, so two sets of one path are two undo steps.
```

Files: `crates/simple_effects_editor/src/config.rs`, `crates/simple_effects_editor/src/control/cli.rs`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/export.rs`, `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/scene.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/control.rs`, `crates/simple_effects_editor/tests/it/curve_modes.rs`, `crates/simple_effects_editor/tests/it/files.rs`, `crates/simple_effects_editor/tests/it/files_tcp.rs`, `crates/simple_effects_editor/tests/it/main.rs`, `crates/simple_effects_editor/tests/it/simple.rs`

## 4f510d00 2026-10-28 bevy_simple_effects: every look drawn (GPU), a thinner default streak, the file_watcher feature

```text
A GPU test draws a stream with each built-in look. The streak's width
falloff defaults to 8 (a line, not a blob). The `file_watcher` feature
forwards to Bevy's, off by default (Cargo would switch it on for every
Bevy app of a workspace build).
```

Files: `crates/bevy_simple_effects/Cargo.toml`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/simple_effects/src/look.rs`

## 6de8b5ac 2026-10-28 simple_effects, bevy_simple_effects: data-first effects (SE1d)

```text
Effects are data files. The core gets a catalogue of named looks
(soft_glow, streak, star, beam, flame: their parameters with titles,
descriptions, units, defaults and ranges, the custom channel each
reads, the old material names as aliases); an emitter's Appearance
names its look (`look`, read from older files' `material`) and holds
its numbers (`params`), listed, explained, set, written to RON and Rust,
checked by validate. EffectDef gains `provenance`. Files refuse unknown
fields, `from_ron_with_looks` checks look names against an app's, and
`io::report` names the file and line of every error.

The adapter reads `*.effect.ron` through Bevy's asset server
(EffectLoader into EffectAsset), loads an effects directory as the
`effects://` source (EffectFilesPlugin, before DefaultPlugins),
registers loaded files under their names, announces EffectFileEvents,
and polls the directory for hot reload (a setting, so Bevy's
file_watcher need not be on for every app of a workspace). An effect
can be placed by its file (ParticleEffect::from_asset/from_path). The
built-in looks are one LookMaterial (looks/*.wesl) whose uniform comes
from the definition; a change of a look's numbers, facing or blend
remakes the draw's material and keeps the particles; materials are now
made from the baked definition, so a control on the facing shows.

The five presets are files in assets/effects/, embedded and registered
as before, generated once from their frozen SE1c definitions
(tests/it/old_presets) and checked equal to them; drawn from their
files they render as by name, and byte-identical to the SE1c shaders.
examples/code_effect.rs keeps the code route.
```

Files: `crates/bevy_simple_effects/assets/effects/dust_motes.effect.ron`, `crates/bevy_simple_effects/assets/effects/laser_beam.effect.ron`, `crates/bevy_simple_effects/assets/effects/muzzle_flash.effect.ron`, `crates/bevy_simple_effects/assets/effects/sparks.effect.ron`, `crates/bevy_simple_effects/assets/effects/thruster_flame.effect.ron`, `crates/bevy_simple_effects/examples/code_effect.rs`, `crates/bevy_simple_effects/src/effects/laser_beam.wesl`, `crates/bevy_simple_effects/src/effects/laser_beam_particle.wesl`, `crates/bevy_simple_effects/src/effects/mod.rs`, `crates/bevy_simple_effects/src/effects/muzzle_flash.wesl`, `crates/bevy_simple_effects/src/effects/thruster_flame.wesl`, `crates/bevy_simple_effects/src/effects/thruster_flame_particle.wesl`, `crates/bevy_simple_effects/src/files.rs`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/looks/beam.wesl`, `crates/bevy_simple_effects/src/looks/flame.wesl`, `crates/bevy_simple_effects/src/looks/look.wesl`, `crates/bevy_simple_effects/src/looks/mod.rs`, `crates/bevy_simple_effects/src/looks/star.wesl`, `crates/bevy_simple_effects/src/looks/streak.wesl`, `crates/bevy_simple_effects/src/material.rs`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/tests/it/authoring.rs`, `crates/bevy_simple_effects/tests/it/files.rs`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/bevy_simple_effects/tests/it/old_presets/dust_motes.rs`, `crates/bevy_simple_effects/tests/it/old_presets/laser_beam.rs`, `crates/bevy_simple_effects/tests/it/old_presets/mod.rs`, `crates/bevy_simple_effects/tests/it/old_presets/muzzle_flash.rs`, `crates/bevy_simple_effects/tests/it/old_presets/sparks.rs`, `crates/bevy_simple_effects/tests/it/old_presets/thruster_flame.rs`, `crates/bevy_simple_effects/tests/it/preset_files.rs`, `crates/bevy_simple_effects/tests/it/presets.rs`, `crates/bevy_simple_effects/tests/it/registry.rs`, `crates/bevy_simple_effects/tests/it/snippets/dust_motes.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/laser_beam.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/muzzle_flash.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/sparks.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/thruster_flame.rs.txt`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/io.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/light.rs`, `crates/simple_effects/src/look.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/quick.rs`, `crates/simple_effects/tests/it/looks.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/quick.rs`, `crates/simple_effects/tests/it/snippets/curve_modes.rs.txt`, `crates/simple_effects/tests/it/snippets/lights.rs.txt`, `crates/simple_effects/tests/it/snippets/quick.rs.txt`

## 1ef3cafe 2026-10-28 simple_effects: a picked colour keeps each key's peak; colour controls set the emitters' colours

```text
User report "colors are not mixed?": the thruster's Flame colour at red and the
Whole effect colour at magenta drew a red-to-white flame. Two causes:

- recolor kept each key's luminance, so a saturated target was scaled up
  (red x4.7, blue x14) on HDR keys and tonemapping pushed it to white. It now
  keeps the key's peak (HSV value): target / max(target) x max(key), alpha
  kept; explicit slopes take the map's derivative (apply_rgb_slope,
  recolor_slope).
- the presets' colour controls targeted effect.quick.color, the same value as
  the Whole effect picker, and overwrote it at bake. They now set their
  emitters' colour modifiers (every light layer follows one), the effect's
  colour applies over them (a lerp at its strength); the per-emitter pickers
  a control sets show it, disabled.

Tests: red keeps every key's peak with zero green and blue, red then magenta
at strength 1 is magenta, 0.5 halfway; GPU: the red control draws red and a
magenta effect over it magenta. Spec SFX-063, SFX-065, SFX-066, SFX-068,
SFX-073, SFX-074, descriptions and docs follow.
```

Files: `CLAUDE.md (flx)`, `crates/bevy_simple_effects/src/effects/laser_beam.rs`, `crates/bevy_simple_effects/src/effects/muzzle_flash.rs`, `crates/bevy_simple_effects/src/effects/thruster_flame.rs`, `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/bevy_simple_effects/tests/it/snippets/laser_beam.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/muzzle_flash.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/thruster_flame.rs.txt`, `crates/simple_effects/README.md`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/quick.rs`, `crates/simple_effects/tests/it/quick.rs`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `crates/simple_effects_editor/src/control/cli.rs`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/curve_editor.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/simple.rs`, `docs/decisions/0011-simple-effects.md`, `docs/spec.md`, `docs/STATUS.md`

## 20976d85 2026-10-28 simple_effects: reserve the emitter names quick and control

```text
An emitter named quick had every typed path quick.X rewritten to effect.quick.X
(model::alias), and one named control shared control.NAME with the named
controls (the walker hits the controls first, so its parameters were
unreachable). validate now refuses both names (SFX-072).
```

Files: `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/quick.rs`, `docs/spec.md`

## c33abe0c 2026-10-28 bevy_simple_effects: rustfmt of the green-flame GPU test

Files: `crates/bevy_simple_effects/tests/it/gpu.rs`

## 104e56bc 2026-10-28 simple_effects_editor: rustfmt of the quick-colour TCP test

Files: `crates/simple_effects_editor/tests/it/control_tcp.rs`

## 4ecc9f1b 2026-10-28 SE1c docs: spec SFX-062..SFX-074, lane STATUS, ADR 0011, READMEs, AGENTS.md (simple controls first), CLAUDE.md rows

Files: `CLAUDE.md (flx)`, `crates/bevy_simple_effects/README.md`, `crates/simple_effects/README.md`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `docs/decisions/0011-simple-effects.md`, `docs/spec.md`, `docs/STATUS.md`

## 57bff1b2 2026-10-28 simple_effects_editor: --inner J; the curve editor's key-to-inner button without an arrow glyph

Files: `crates/simple_effects_editor/src/config.rs`, `crates/simple_effects_editor/src/curve_editor.rs`, `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/src/ui.rs`

## 158791a5 2026-10-28 bevy_simple_effects: tests of the presets' controls and a green flame casting green light (GPU)

Files: `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/bevy_simple_effects/tests/it/presets.rs`

## cc3af962 2026-10-28 simple_effects_editor: the Simple panel, resets, one undo step per drag, the inner curve by the live input, colour tools, ctl quick/reset/recolor

```text
The Effect window opens on the Simple panel: the effect's named controls, the effect-wide
modifiers and a per-emitter section, a reset per control and for all; Advanced shows the
full tree. SetParams (one step), ResetParam, ResetQuick, Commit (a released drag closes its
step). A curve of curves opens on the inner curve nearest the live intensity/LOD and shows
each one's weight, warning on a zero-weight selection. Recolour all keys (all inner curves,
optionally all emitters) and one key onto every inner curve. ctl: quick, reset PATH|all,
set quick.X / control.NAME / R,G,B vectors, get vectors, curve PATH recolor|to_inner, the
weights in curve get. --advanced. SFX-068..SFX-072.
```

Files: `crates/simple_effects_editor/src/config.rs`, `crates/simple_effects_editor/src/control/cli.rs`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/curve_editor.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/control_tcp.rs`, `crates/simple_effects_editor/tests/it/main.rs`, `crates/simple_effects_editor/tests/it/simple.rs`

## dfd84280 2026-10-28 bevy_simple_effects: named controls on every preset

```text
thruster_flame: colour, plume length; laser_beam: colour, length, width, fire rate; sparks:
amount, cooling speed; muzzle_flash: size, colour; dust_motes: density, drift. Snippets
regenerated.
```

Files: `crates/bevy_simple_effects/src/effects/dust_motes.rs`, `crates/bevy_simple_effects/src/effects/laser_beam.rs`, `crates/bevy_simple_effects/src/effects/muzzle_flash.rs`, `crates/bevy_simple_effects/src/effects/sparks.rs`, `crates/bevy_simple_effects/src/effects/thruster_flame.rs`, `crates/bevy_simple_effects/tests/it/snippets/dust_motes.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/laser_beam.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/muzzle_flash.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/sparks.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/thruster_flame.rs.txt`

## 23f7e1be 2026-10-28 simple_effects: simple modifiers (effect.quick, <emitter>.quick) and named controls, baked into the definition an instance runs

```text
Colour by a target at each key's luminance (alpha kept) with a strength, hue shift and
saturation; brightness, size, length (speed, with an optional lifetime share), density
(bursts included), lifetime and light strength. Effect-wide times per emitter; light layers
follow the colour. Named controls map one slider or colour onto modifiers or parameter paths
(multiply, divide, set). Parameters with titles, units and bounds; RON and the Rust snippet
leave neutral values out (..Default::default()). Curve2::weights and nearest. SFX-062..SFX-070.
```

Files: `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/prop.rs`, `crates/simple_effects/src/quick.rs`, `crates/simple_effects/tests/it/authoring.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/quick.rs`, `crates/simple_effects/tests/it/snippets/curve_modes.rs.txt`, `crates/simple_effects/tests/it/snippets/lights.rs.txt`, `crates/simple_effects/tests/it/snippets/quick.rs.txt`

## 192ab2c1 2026-10-28 simple_effects lane STATUS: the gaps FX2 must cover that the SE1 review found

```text
Mode bytes outside 0..=6, the track's key order for equal times, colour and alpha as separate
ramps, the unmasked colour packing, keyless tracks and empty nested children, the f32 sums,
and the nested ramps' missing transcription test.
```

Files: `docs/STATUS.md`

## 56958e4b 2026-10-28 simple_effects: a key added by `p.keys` takes the keys' value, not the table's

```text
`resize_keys` read the new key's value with `eval`, which reads a baked curve's table (and,
on the second key added, the table of the keys before the first insert). `eval_direct` reads
the keys.
```

Files: `crates/simple_effects/src/param.rs`

## da5aac44 2026-10-28 simple_effects: test that a parameter edit rebuilds a curve's table (SFX-055)

```text
The review's mutation of `param`'s rebake after a walk that sets (a stale table after
`param::set` of a key's value, time or interpolation) survived every test.
```

Files: `crates/simple_effects/tests/it/curve_modes.rs`

## dedf614f 2026-10-28 SE1/SE1b docs: lane status, ADR 0011, READMEs, AGENTS.md and CLAUDE.md rows

```text
SE1 done, SE1b (test presets) added with its follow-ups for FX2, the
Bézier solve, the laser's single quad and the unsorted dust.
```

Files: `CLAUDE.md (flx)`, `crates/bevy_simple_effects/README.md`, `crates/simple_effects/README.md`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `docs/decisions/0011-simple-effects.md`, `docs/STATUS.md`

## f792457a 2026-10-28 simple_effects_editor: the stock binary opens on thruster_flame; the picker lists every preset

Files: `crates/simple_effects_editor/src/config.rs`, `crates/simple_effects_editor/src/main.rs`

## 4aa45ed0 2026-10-28 SE1b: test presets sparks, muzzle_flash, laser_beam and dust_motes; an sdf.wesl helper

```text
Four original effects in the registry, one file each: sparks (a burst plus
a spray, cooling HDR streaks, gravity and drag, per-particle lights),
muzzle_flash (a star flare from signed distances, embers, a light pulse),
laser_beam (bolts at a fire rate from the intensity, a stretched core and
glow with a growing tail, a muzzle flare, a light on each bolt; inspired by
Freelancer's laser munition effects, no retail data copied) and dust_motes
(faint alpha-blended motes drifting in a ball). sdf.wesl holds 2D distance
helpers (sdf_star after Inigo Quilez, MIT; THIRD_PARTY.md). Tests: each
validates, runs headless, round-trips through RON and its Rust snippet,
explains its parameters, and draws offscreen (GPU-gated). Spec
SFX-058..SFX-061.
```

Files: `crates/bevy_simple_effects/THIRD_PARTY.md`, `crates/bevy_simple_effects/src/effects/dust_motes.rs`, `crates/bevy_simple_effects/src/effects/laser_beam.rs`, `crates/bevy_simple_effects/src/effects/laser_beam.wesl`, `crates/bevy_simple_effects/src/effects/laser_beam_particle.wesl`, `crates/bevy_simple_effects/src/effects/mod.rs`, `crates/bevy_simple_effects/src/effects/muzzle_flash.rs`, `crates/bevy_simple_effects/src/effects/muzzle_flash.wesl`, `crates/bevy_simple_effects/src/effects/sparks.rs`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/src/sdf.wesl`, `crates/bevy_simple_effects/tests/it/gpu_presets.rs`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/bevy_simple_effects/tests/it/presets.rs`, `crates/bevy_simple_effects/tests/it/registry.rs`, `crates/bevy_simple_effects/tests/it/snippets/dust_motes.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/laser_beam.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/muzzle_flash.rs.txt`, `crates/bevy_simple_effects/tests/it/snippets/sparks.rs.txt`, `docs/spec.md`

## 7c65c067 2026-10-28 simple_effects_editor: tangent handles, presets, loop selectors and tables in the curve editor; ctl curve tangent|auto|loop

```text
The curve editor drags tangent handles of Hermite and Bézier keys, has
auto-tangent preset buttons, before/after loop selectors, the table size
with its measured error, a curve of curves' blend, and draws a looping
curve past its ends. ctl: curve PATH tangent I in|out X Y, auto I|all MODE,
loop before|after MODE; curve get lists tangents, handles and loops.
Spec SFX-057.
```

Files: `crates/simple_effects_editor/src/control/cli.rs`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/curve_editor.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/tests/it/curve_modes.rs`, `crates/simple_effects_editor/tests/it/main.rs`

## c9033b97 2026-10-28 SE1: curve modes: rise/fall eases, Hermite and Bézier keys with tangents, loop modes, a curve of curves' blend, sampling tables

```text
Curves can now express every mode of alchemy's ramps (alchemy_ramp.cpp):
the seven ramp modes, Hermite tracks with in/out slopes (automatic:
Catmull-Rom), cubic Bézier keys with handle weights, the track loops
(clamp, repeat, repeat with offset, ping-pong, extrapolate) on both ends,
the nested ramps' blend modes, plus an optional baked table per curve.
Old files and snippets read and write as before. Tests compare against a
transcription of the C++ formulas. Spec SFX-049..SFX-056; .gitignore
keeps local/ out.
```

Files: `.gitignore (flx)`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/curve.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/prop.rs`, `crates/simple_effects/tests/it/curve_modes.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/snippets/curve_modes.rs.txt`, `crates/simple_effects/tests/proptest-regressions/curve_modes.txt`, `docs/spec.md`

## 9a9f0be0 2026-10-28 simple_effects spec: SFX-006 names the degenerate frame's identity turn

Files: `crates/simple_effects/tests/it/light_edges.rs`, `docs/spec.md`

## bed51e8b 2026-10-28 bevy_simple_effects: test that light entities stay over frames and none leak on a rebuild

Files: `crates/bevy_simple_effects/tests/it/authoring.rs`

## 067280ec 2026-10-28 simple_effects: a zero-scale frame turns by the identity; lights on degenerate inputs

```text
Affine3A::to_scale_rotation_translation gives a NaN rotation for a zero
scale, so every particle emitted under a zero-scale transform was NaN
and the Bins/PerParticle lights placed on them NaN too. The frame now
turns by the identity (particles at its translation). New tests: one
particle, K > particles, particles at one point, a zero axis, dt 0 /
huge / inf keep every light finite and the count stable.
```

Files: `crates/simple_effects/src/effect.rs`, `crates/simple_effects/tests/it/light_edges.rs`, `crates/simple_effects/tests/it/main.rs`

## 9116efa5 2026-10-28 SE0e docs: SFX-023 and the curve selection name the lights[i] paths

```text
SFX-023 still listed effect.light and light.… after the param paths
became effect.lights, effect.light_budget and lights[i].…
```

Files: `crates/simple_effects_editor/src/model.rs`, `docs/spec.md`

## fe8275b7 2026-10-28 SE0e docs: spec SFX-040..SFX-048, ADR 0011's light layers, lane status, READMEs, AGENTS.md

Files: `CLAUDE.md (flx)`, `crates/bevy_simple_effects/README.md`, `crates/simple_effects/README.md`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `docs/decisions/0011-simple-effects.md`, `docs/spec.md`, `docs/STATUS.md`

## 209e0216 2026-10-28 simple_effects_editor: test the headless --frames run; undo rules under SFX-029

Files: `crates/simple_effects_editor/tests/it/control_tcp.rs`, `crates/simple_effects_editor/tests/it/model.rs`

## e9400038 2026-10-28 simple_effects_editor: a headless --frames run exits after its frames

```text
Its capture system ran only with the windows, so --headless --frames N
(with --export) never ended.
```

Files: `crates/simple_effects_editor/src/lib.rs`

## 5a6fb970 2026-10-28 thruster_flame: lights tuned in the editor's PBR scene; GPU tests save their images

```text
A softer, wider highlight for the nozzle's spot (radius 0.3), smaller diffuse
followers (radius 0.06 plus 0.45 of their group's spread) and a brighter
nozzle follower at full throttle. SIMPLE_EFFECTS_SHOTS=DIR saves the floor
images of the spot and follower tests.
```

Files: `crates/bevy_simple_effects/src/effects/thruster_flame.rs`, `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/bevy_simple_effects/tests/it/snippets/thruster_flame.rs.txt`

## c2c8f142 2026-10-28 bevy_simple_effects: GPU tests of the nozzle's spot and the following lights

Files: `crates/bevy_simple_effects/tests/it/gpu.rs`

## 7d858ed8 2026-10-28 simple_effects_editor: light gizmos, the lights listed, SE0c/d review leftovers

```text
The light overlay (G, --light-debug, view light_debug) gives copy 0's lights
Bevy's light gizmo (radius, range, a spot's cones) plus a cross at each light;
ctl lights lists each light's layer, kind, place, colour, intensity, range,
radius and cone, status counts them against the budget, the View window too.
Leftovers: an empty undo or redo is refused, a refused SetParam keeps the
selected parameter, the probe's box slider starts at 0.1, request lines are at
most 1 MiB (an error reply, the connection stays), and the binary test's ctl
calls (watch included) fail after 30 s instead of hanging.
```

Files: `crates/simple_effects_editor/src/config.rs`, `crates/simple_effects_editor/src/control/cli.rs`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/control/server.rs`, `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/scene.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/config.rs`, `crates/simple_effects_editor/tests/it/control.rs`, `crates/simple_effects_editor/tests/it/control_tcp.rs`, `crates/simple_effects_editor/tests/it/model.rs`, `crates/simple_effects_editor/tests/it/shell.rs`

## f3d0dc3e 2026-10-28 simple_effects: keep the binning proptest's regression seed

Files: `crates/simple_effects/tests/proptest-regressions/lights.txt`

## 9e013c08 2026-10-28 SE0e: light layers: emitter-shaped spots, lights following the particles, per-particle lights, smoothing and a budget

```text
The core's LightDef becomes one of an effect's light layers (EffectDef::lights,
light_budget; old files' light: Some(..) read as the first). New spreads: Emitter
(a spot along a cone emitter, a sphere, disc or tube, range from the reach), Bins
(the live particles grouped along the emitter's axis, one diffuse light per group)
and PerParticle (about every Nth particle, capped); a radius and a smoothing time
per layer. The adapter spawns point or spot lights by the definition's light
kinds. thruster_flame: a soft spot at the nozzle plus four followers.
```

Files: `crates/bevy_simple_effects/src/compat.rs`, `crates/bevy_simple_effects/src/effects/thruster_flame.rs`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/tests/it/authoring.rs`, `crates/bevy_simple_effects/tests/it/snippets/thruster_flame.rs.txt`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/light.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/authoring.rs`, `crates/simple_effects/tests/it/explain.rs`, `crates/simple_effects/tests/it/lights.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects/tests/it/snippets/lights.rs.txt`, `crates/simple_effects_editor/tests/it/control.rs`

## d2b7d92c 2026-10-28 simple_effects_editor: test every fps cap's target and period

```text
A mutation of the 30 fps cap's target (to 60) survived the tests: only 120
and uncapped were checked. Now each cap's target, period and name.
```

Files: `crates/simple_effects_editor/tests/it/model.rs`

## bb62e628 2026-10-28 simple_effects_editor: AGENTS.md finds the listening line among the log lines

```text
A background run's output holds Bevy's log (stderr) before the listening
line, so "read the first line" gave a log line. Also: a load starts a new
undo history, and the two spellings of interpolation names.
```

Files: `crates/simple_effects_editor/AGENTS.md`

## 2807aa16 2026-10-28 simple_effects_editor: the probe's default box stays above the floor

```text
With an extent of 3 the probe's box around the chrome sphere (radius 1)
reached below the floor (y = -1.2), and the floor inside it took the probe's
cube: a hard-edged dark square under the sphere in the default lit view.
2.2 encloses the sphere with a margin and ends above the floor.
```

Files: `crates/simple_effects_editor/src/config.rs`

## 39b03539 2026-10-28 simple_effects_editor: check a control plan again before running it

```text
A request is planned against the state as the frame began; the frame's user
actions (and earlier requests) run first, so a `set` whose later pair no
longer applied ran its earlier pairs and replied an error: not all or none.
`apply_actions` now checks the plan's actions on a copy of the current state
first (`protocol::check`); a refusal changes nothing. Test: a user's
structural edit in the same frame outdates an agent's two-pair set.
```

Files: `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/tests/it/control_tcp.rs`, `docs/spec.md`

## f125578e 2026-10-28 SE0d: a control CLI for agents in the effect editor

```text
- simple_effects_editor --control ADDR: JSON lines over TCP (port 0 picks one; first stdout
  line {"event":"listening","addr":…}); requests run between frames through the same
  EditorAction -> update -> effects path as the windows (apply_actions), every applied action
  tagged user or agent.
- control::protocol (pure): requests, plans checked on a copy (all or none), set/view value
  forms (choice names, on/off), curve edits by path, snapshots and diffs for `changed`, the
  action schema; control::server: listener, connections, inbox, steps, screenshots, watch
  streams; control::cli: `simple_effects_editor ctl` (status, effects, select, params, get,
  set, curve, view, intensity, lod, restart, pause, resume, step, export, load, undo, redo,
  revert, screenshot, act, schema, watch, raw, quit).
- Failed exports and loads are refusals; numbers in replies with their shortest decimals.
- Tests: the protocol and the command line as pure functions, a headless editor driven over
  TCP (set/get, all or none, watch tagged user and agent, export/load, step, view, curve,
  quit), the binary's ctl end to end, an offscreen screenshot (FL_GPU_TESTS).
- AGENTS.md (a guide for agents), README Control CLI section, spec SFX-037..SFX-039, ADR 0011,
  lane STATUS (SE0d), CLAUDE.md's workspace rows for the three crates.
```

Files: `CLAUDE.md (flx)`, `crates/simple_effects_editor/AGENTS.md`, `crates/simple_effects_editor/README.md`, `crates/simple_effects_editor/src/control/cli.rs`, `crates/simple_effects_editor/src/control/mod.rs`, `crates/simple_effects_editor/src/control/protocol.rs`, `crates/simple_effects_editor/src/control/server.rs`, `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/src/main.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/control.rs`, `crates/simple_effects_editor/tests/it/control_tcp.rs`, `crates/simple_effects_editor/tests/it/main.rs`, `docs/decisions/0011-simple-effects.md`, `docs/spec.md`, `docs/STATUS.md`

## 94c608f8 2026-10-28 SE0c: reflections of particles, several effect lights, explained parameters, the editor's fps cap

```text
- bevy_simple_effects: EffectReflectionProbe, a live reflection probe around an effect (six
  cameras, the faces copied into a cube in the render world as fl-client's sky light does,
  Bevy 0.20's LightProbe + GeneratedEnvironmentMapLight; resolution and every_n_frames as the
  cost controls, render layers, an anchor on the effect or in the world; render types in
  compat.rs). An effect under a name registered later is built then.
- simple_effects: LightDef::count and LightSpread (point, along -Z, on an emitter's particles),
  each light coloured and scaled by the light's curves; doc: every parameter's title,
  description, unit and typical range, the inputs explained; descriptions on effects, emitters
  and custom channels, in RON and the Rust snippet. thruster_flame: four lights along its
  plume, its own notes (core, glow, the heat channel's use in its shader).
- simple_effects_editor: the frame-rate cap (30/60/120/uncapped: vsync off and a
  sleep-then-spin limiter, --fps, View, F), the probe on the chrome sphere in the PBR scene
  (P, settings in View, the hull on a layer the probe does not see, the sky in the probe's
  views), explanations on hover and inline (D, --docs), --headless; SE0b leftovers: --emitter
  after --load, --frames 0 and --size 0x0 refused, non-finite inputs refused, the curve's time
  labels under the plot. The model gains the actions the control server of SE0d drives
  (serde forms, EditCurve, StepFrames, try_update/refused); --control is parsed for SE0d.
- Spec SFX-031..SFX-036, ADR 0011, lane STATUS (SE0c), READMEs.
```

Files: `Cargo.lock (flx)`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/src/compat.rs`, `crates/bevy_simple_effects/src/effects/thruster_flame.rs`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/probe.rs`, `crates/bevy_simple_effects/tests/it/authoring.rs`, `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/bevy_simple_effects/tests/it/headless.rs`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/bevy_simple_effects/tests/it/probe.rs`, `crates/bevy_simple_effects/tests/it/snippets/thruster_flame.rs.txt`, `crates/simple_effects/README.md`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/doc.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/tests/it/authoring.rs`, `crates/simple_effects/tests/it/explain.rs`, `crates/simple_effects/tests/it/main.rs`, `crates/simple_effects_editor/Cargo.toml`, `crates/simple_effects_editor/README.md`, `crates/simple_effects_editor/src/config.rs`, `crates/simple_effects_editor/src/curve_editor.rs`, `crates/simple_effects_editor/src/fps.rs`, `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/scene.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/config.rs`, `crates/simple_effects_editor/tests/it/fps.rs`, `crates/simple_effects_editor/tests/it/main.rs`, `crates/simple_effects_editor/tests/it/model.rs`, `crates/simple_effects_editor/tests/it/shell.rs`, `docs/decisions/0011-simple-effects.md`, `docs/spec.md`, `docs/STATUS.md`

## f9fa9ea9 2026-10-28 simple_effects_editor: README names the third-party notices a binary needs

```text
bevy_egui is MIT only, and the binary embeds egui's default fonts under the
Ubuntu Font Licence, the OFL and MIT/Bitstream Vera, whose texts must ship
with them.
```

Files: `crates/simple_effects_editor/README.md`

## 8608c8bf 2026-10-28 simple_effects_editor: copies kept as a list; no panic on fewer copies plus a restart

```text
The shell counted and rebuilt the copies through a query that does not see
the frame's pending spawns and despawns: fewer copies and a restart in one
frame inserted into a despawned entity (Bevy's error handler panics), and a
second copy count in one frame spawned too few. The shell now keeps the
copies' entities in a Copies resource as it spawns and despawns them. Copy
seeds wrap instead of overflowing at the largest seed.
```

Files: `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/src/scene.rs`, `crates/simple_effects_editor/tests/it/shell.rs`

## 7f335dbe 2026-10-28 simple_effects_editor: rustfmt the undo test

Files: `crates/simple_effects_editor/tests/it/model.rs`

## ec1bb921 2026-10-28 simple_effects_editor: a key drag no longer moves the previously selected key

```text
egui reports dragged() on the frame a drag starts, when the core's selected
key is still the one picked before the drag: that key jumped to the pointer
and stayed there. The move now waits for the drag's second frame, when the
dragged key is the selected one.
```

Files: `crates/simple_effects_editor/src/curve_editor.rs`

## c2937919 2026-10-28 simple_effects_editor: --set edits the effect --load loaded

```text
apply_actions queued a file read's result behind the frame's other actions,
so the start's --set edits went to the effect shown before the load and the
load then replaced the view with the unedited file. Results now run next.
```

Files: `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/tests/it/shell.rs`

## fd5a4955 2026-10-28 simple_effects_editor: an edit after an undo always drops the redo steps

```text
An edit whose tag matched the step on top of the undo stack merged into it
and kept the redo stack, so Redo afterwards restored the undone state over
the new edit. A merge now needs an empty redo stack, and every edit clears it.
```

Files: `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/tests/it/model.rs`

## 51d913f8 2026-10-28 SE0b docs: spec SFX-023..SFX-030, ADR 0011 (three crates, egui in the editor only), lane status, READMEs and CONTRIBUTING

```text
The spec's authoring rules (parameter list, checked loading, curve edits, live swaps,
effect lights, RON and Rust export, the editor's core and shell); ADR 0011: the editor
crate with egui approved by the user 2026-10-28, its functional-core shape, the standalone
rules (one test executable per crate, sccache optional); STATUS: SE0b done and its
follow-ups; the editor's README (run, keys, flags, export and load formats).
```

Files: `crates/bevy_simple_effects/CONTRIBUTING.md`, `crates/bevy_simple_effects/README.md`, `crates/simple_effects/CONTRIBUTING.md`, `crates/simple_effects/README.md`, `crates/simple_effects_editor/CONTRIBUTING.md`, `crates/simple_effects_editor/README.md`, `crates/simple_effects_editor/src/config.rs`, `docs/decisions/0011-simple-effects.md`, `docs/port/spec/README.md (flx)`, `docs/spec.md`, `docs/STATUS.md`

## a2a9de43 2026-10-28 simple_effects_editor: the effect editor, egui over bevy_simple_effects (replaces the runner)

```text
A third crate of the library (MIT OR Apache-2.0), the only one with egui (bevy_egui 0.43.1
for Bevy 0.20, approved by the user 2026-10-28). Functional core, imperative shell: model
holds the state, EditorAction and update() returning Effects, with no egui, ECS or I/O;
the egui windows send actions, apply_actions performs the effects. It edits any registered
effect: the parameter list, a curve editor (drag, add, delete, numeric keys, interpolation,
inner curves, colour gradient and picker, live marker), inputs, undo/redo, revert; a wire
or lit PBR scene with the effect's light; bloom, tonemapping, exposure, background,
anti-aliasing; stress copies; FPS, frame time, particle and draw counts; export as RON and
Rust, --load. Tests: the core without an app (unit and proptest), the shell on a headless
app, a GPU-gated offscreen run. bevy_simple_effects' runner example is gone.
```

Files: `Cargo.lock (flx)`, `crates/bevy_simple_effects/Cargo.toml`, `crates/bevy_simple_effects/examples/runner.rs`, `crates/simple_effects_editor/Cargo.toml`, `crates/simple_effects_editor/LICENSE-APACHE`, `crates/simple_effects_editor/LICENSE-MIT`, `crates/simple_effects_editor/examples/own_effect.rs`, `crates/simple_effects_editor/src/config.rs`, `crates/simple_effects_editor/src/curve_editor.rs`, `crates/simple_effects_editor/src/export.rs`, `crates/simple_effects_editor/src/lib.rs`, `crates/simple_effects_editor/src/main.rs`, `crates/simple_effects_editor/src/model.rs`, `crates/simple_effects_editor/src/scene.rs`, `crates/simple_effects_editor/src/ui.rs`, `crates/simple_effects_editor/tests/it/config.rs`, `crates/simple_effects_editor/tests/it/gpu.rs`, `crates/simple_effects_editor/tests/it/main.rs`, `crates/simple_effects_editor/tests/it/model.rs`, `crates/simple_effects_editor/tests/it/shell.rs`, `justfile (flx)`, `port/layers.toml (flx)`

## b71560e0 2026-10-28 bevy_simple_effects: live definition swaps, effect lights, blending from the definition

```text
SFX-026: a registered definition that changes reaches running effects (kept particles
when the draws fit, rebuilt otherwise); SFX-027: an effect's LightDef drives a point light
(EffectLightOf/EffectLights, EffectLightSettings); SFX-020: the appearance's blend picks
the alpha mode. thruster_flame gets a light near the nozzle; its Rust snippet is checked
in and compiled by the tests; a GPU test sees the flame's light on a floor.
```

Files: `crates/bevy_simple_effects/Cargo.toml`, `crates/bevy_simple_effects/src/compat.rs`, `crates/bevy_simple_effects/src/effects/thruster_flame.rs`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/tests/it/authoring.rs`, `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/bevy_simple_effects/tests/it/snippets/thruster_flame.rs.txt`

## e7335480 2026-10-28 simple_effects: parameter list, curve edits, validation, RON files, Rust snippets, live definition swaps, effect lights

```text
The core's authoring side for SE0b (spec SFX-023..SFX-028): param::params/set/get over
every number, choice and list length of a definition, props_mut for curve editors,
Curve/Curve2 insert/remove/move keeping keys sorted, try_new and serde(try_from) checks,
param::validate, io::{to_ron, from_ron} behind the ron feature, codegen::to_rust,
EffectInstance::set_def, LightDef and the instance's light, Blend in the appearance.
```

Files: `Cargo.lock (flx)`, `Cargo.toml (flx)`, `crates/simple_effects/Cargo.toml`, `crates/simple_effects/src/codegen.rs`, `crates/simple_effects/src/curve.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/io.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/param.rs`, `crates/simple_effects/src/prop.rs`, `crates/simple_effects/tests/it/authoring.rs`, `crates/simple_effects/tests/it/main.rs`

## 7dffdb97 2026-10-28 simple_effects lane: SE0 done, the review's follow-ups and the physics proxies idea

Files: `docs/STATUS.md`

## b3836cfe 2026-10-28 SE0 review: the SFX area code gets its own row in the spec README

```text
It had been appended to the DLR row.
```

Files: `docs/port/spec/README.md (flx)`

## b1c4e5b9 2026-10-28 SE0 review: upload the batches before AssetEventSystems

```text
The buffers' Modified events then go out in the same frame, as Bevy's
camera system orders itself (SFX-018).
```

Files: `crates/bevy_simple_effects/src/lib.rs`, `docs/spec.md`

## 29f731f4 2026-10-28 SE0 review: a curve's lerp no longer panics on NaN key values

```text
f32::clamp panics on a NaN bound; the comparisons pass the NaN through
and equal clamp otherwise (SFX-002).
```

Files: `crates/simple_effects/src/curve.rs`, `crates/simple_effects/tests/it/curves.rs`

## 35982e70 2026-10-28 SE0 review: repeating bursts start at the first repeat that can fire

```text
The walk started at repeat 0 every update and stopped at 100 000, so a
repeating burst grew costlier with the age and stopped for good after
100 000 repeats (SFX-008).
```

Files: `crates/simple_effects/src/effect.rs`, `crates/simple_effects/tests/it/instance.rs`

## 471ae610 2026-10-28 SE0: ADR 0011 (simple_effects), lane status, crate table rows

Files: `CLAUDE.md (flx)`, `docs/decisions/0011-simple-effects.md`, `docs/STATUS.md`

## c30356d9 2026-10-28 SE0: bevy_simple_effects adapter, thruster_flame and the runner

```text
SimpleEffectsPlugin, ParticleEffect by name from the registry, one draw
entity per emitter, quads from a storage buffer (ParticleBase), custom
particle shaders as ExtendedMaterial<ParticleBase, E>, Bevy render names
in compat.rs. thruster_flame with its own fragment shader. The runner
example with --frames/--screenshot/--offscreen. Classed client in
port/layers.toml; GPU test in just test-gpu.
```

Files: `crates/bevy_simple_effects/Cargo.toml`, `crates/bevy_simple_effects/LICENSE-APACHE`, `crates/bevy_simple_effects/LICENSE-MIT`, `crates/bevy_simple_effects/README.md`, `crates/bevy_simple_effects/examples/runner.rs`, `crates/bevy_simple_effects/src/compat.rs`, `crates/bevy_simple_effects/src/effects/mod.rs`, `crates/bevy_simple_effects/src/effects/thruster_flame.rs`, `crates/bevy_simple_effects/src/effects/thruster_flame.wesl`, `crates/bevy_simple_effects/src/effects/thruster_flame_particle.wesl`, `crates/bevy_simple_effects/src/lib.rs`, `crates/bevy_simple_effects/src/material.rs`, `crates/bevy_simple_effects/src/particle.wesl`, `crates/bevy_simple_effects/src/render.rs`, `crates/bevy_simple_effects/tests/it/gpu.rs`, `crates/bevy_simple_effects/tests/it/headless.rs`, `crates/bevy_simple_effects/tests/it/main.rs`, `crates/bevy_simple_effects/tests/it/registry.rs`, `justfile (flx)`, `port/layers.toml (flx)`

## cf1174ad 2026-10-28 SE0: simple_effects core crate and its spec (SFX-001..SFX-022)

```text
Curves, curve-of-curve properties, point/sphere/cone emitters with rate,
bursts, capacity, sub-frame emission and velocity inheritance, fields,
a stable SoA pool, PCG32 per emitter, packed render batches and the WESL
module generator. No engine; MIT OR Apache-2.0.
```

Files: `Cargo.lock (flx)`, `Cargo.toml (flx)`, `crates/simple_effects/Cargo.toml`, `crates/simple_effects/LICENSE-APACHE`, `crates/simple_effects/LICENSE-MIT`, `crates/simple_effects/README.md`, `crates/simple_effects/src/batch.rs`, `crates/simple_effects/src/curve.rs`, `crates/simple_effects/src/effect.rs`, `crates/simple_effects/src/emitter.rs`, `crates/simple_effects/src/field.rs`, `crates/simple_effects/src/lib.rs`, `crates/simple_effects/src/pool.rs`, `crates/simple_effects/src/prop.rs`, `crates/simple_effects/src/rng.rs`, `crates/simple_effects/tests/it/curves.rs`, `crates/simple_effects/tests/it/instance.rs`, `crates/simple_effects/tests/it/main.rs`, `docs/port/spec/README.md (flx)`, `docs/spec.md`

<!--
Pull requests go to `develop`; `main` receives releases only. How a change is made here:
https://github.com/christ0pher/simple-effects/blob/develop/CONTRIBUTING.md
-->

## What changes, and why

<!-- What someone who uses the crates will notice, and the issue or unit it belongs to. -->

## Checklist

- [ ] This pull request targets `develop`.
- [ ] A change of behaviour has its rule in `docs/spec.md`, added or amended before the code,
      and tests that name it (`// spec: SFX-NNN`). No test was loosened, deleted or exempted.
- [ ] `just check` passes.
- [ ] Something that is drawn changed (rendering, a shader, a look, a preset): `just test-gpu`
      passes on my GPU, which is named below. Otherwise this does not apply.
- [ ] A visual change comes with pictures from before and after it, attached below.
- [ ] `CHANGELOG.md` has a line under `Unreleased` for what a user of the crates will notice,
      and the READMEs and the guide say what the code now does.
- [ ] No third-party data: nothing taken from a game's data files or from another effect
      library (numbers, names, textures, effect definitions, text).
- [ ] No new dependency, or the maintainer agreed to it in an issue. No `unsafe`.

## Pictures and notes

<!-- Before and after for visual changes; the GPU the rendering tests ran on; anything a reviewer should know. -->

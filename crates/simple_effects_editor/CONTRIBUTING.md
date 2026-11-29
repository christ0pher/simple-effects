# Contributing to simple_effects_editor

## Tests: one test executable per crate

- Integration tests are modules of `tests/it/main.rs`: a test file is `tests/it/<name>.rs` plus
  `mod <name>;` in `main.rs`; shared helpers are modules of `main.rs` too
  (`tests/it/<dir>/mod.rs`). There are no other `tests/*.rs` files, so the crate builds one
  test binary (`it`) and links once.
- A crate without unit tests in `src/` sets `[lib] test = false` (and no `#[cfg(test)]` in
  `src/`).
- `just lint-tests` (part of `just check`)
  enforces both rules for every crate under `crates/`.
- GPU tests run only with `FL_GPU_TESTS=1`.

```text
cargo test -p simple_effects_editor                # or: cargo nextest run -p simple_effects_editor
FL_GPU_TESTS=1 cargo test -p simple_effects_editor  # with the GPU tests (offscreen rendering)
```

## Faster builds with sccache (optional)

Bevy builds are long; [sccache](https://github.com/mozilla/sccache) caches compiled
dependencies across target directories and clean builds. It is optional: without it everything
builds as usual.

- Install it (`cargo install sccache`, or your package manager).
- Use it for one shell: `export RUSTC_WRAPPER=sccache`, or for yourself in a local, uncommitted
  `.cargo/config.toml` (or `~/.cargo/config.toml`):

  ```toml
  [build]
  rustc-wrapper = "sccache"
  ```

  Do not commit a config that forces it on everyone.
- `sccache --show-stats` shows the hits; `sccache --zero-stats` resets them.

The repository's devenv shell already sets `RUSTC_WRAPPER=sccache`.

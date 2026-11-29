{ pkgs, lib, ... }:

{
  # Rust toolchain: stable, version pinned in rust-toolchain.toml.
  languages.rust = {
    enable = true;
    toolchainFile = ./rust-toolchain.toml;
  };

  packages = with pkgs; [
    # Apple's /usr/bin/git stub resolves through xcrun, which the devenv shell points at a
    # Nix SDK without git; ship our own.
    git
    ripgrep
    just
    cargo-nextest
    cargo-watch
    # jq and ffmpeg (with libwebp and libx264): the site's data, stills and clips (`just
    # gallery`, SFX-252).
    jq
    sccache
    ffmpeg
    # The guide (docs/guide, `just guide`); the Pages workflow pins the same version (SFX-251).
    mdbook
    # The workflow linters (`just lint-workflows`); CI's lint-workflows job pins the same
    # versions (SFX-256).
    zizmor
    actionlint
  ] ++ lib.optionals stdenv.isLinux [
    # Bevy runtime/build deps on Linux (CI); macOS needs nothing extra.
    pkg-config alsa-lib udev vulkan-loader libxkbcommon wayland
    xorg.libX11 xorg.libXcursor xorg.libXi xorg.libXrandr
  ];

  env = {
    RUST_LOG = "info,wgpu=warn,naga=warn";
    # Compiler cache: dependencies come from the cache instead of a cold build. Workspace crates
    # build incrementally and bypass it; cargo still decides what changed.
    RUSTC_WRAPPER = "sccache";
    SCCACHE_CACHE_SIZE = "40G";
  };

  enterShell = ''
    echo "simple-effects devenv: $(rustc --version)"
  '';

  enterTest = ''
    set -e
    just check
  '';
}

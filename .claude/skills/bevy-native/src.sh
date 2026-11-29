#!/usr/bin/env bash
# Look up APIs in the Bevy/Avian sources pinned by Cargo.lock (offline, exact versions).
#
#   src.sh path  [crate]          directory of a pinned crate (default: bevy)
#   src.sh grep  PATTERN [crate…] rg in the pinned crates (default: all bevy_* + avian3d)
#   src.sh def   NAME [crate…]    where a type/fn/trait/macro NAME is defined
#   src.sh has   NAME…            NAMEs that do NOT occur as a whole word in any pinned crate
#   src.sh ex    PATTERN          Bevy/Avian examples mentioning PATTERN
#
# Versions come from Cargo.lock, so the script follows engine bumps (ADR 0006). A crate that is
# only declared in the workspace manifest (bevy-tnua) resolves to the newest matching registry dir.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
LOCK="$ROOT/Cargo.lock"
REG="$(ls -d "$HOME"/.cargo/registry/src/*/ | head -1)"

version() { # crate name -> version from Cargo.lock (first match)
  awk -v n="$1" '$0=="name = \""n"\""{getline; gsub(/version = |"/,""); print; exit}' "$LOCK"
}
manifest_req() { # crate declared in [workspace.dependencies] but unused -> its version requirement
  sed -n "s/^$1 *= *{\{0,1\} *\(version *= *\)\{0,1\}\"\([0-9.]*\)\".*/\2/p" "$ROOT/Cargo.toml" | head -1
}
dir_of() {
  local v d r; v="$(version "$1")"
  if [ -z "$v" ]; then
    # Not in Cargo.lock (declared, no crate uses it yet, e.g. bevy-tnua): newest registry dir
    # matching the manifest requirement.
    r="$(manifest_req "$1")"
    [ -n "$r" ] || { echo "not in Cargo.lock or the workspace manifest: $1" >&2; return 1; }
    d="$(ls -d "$REG$1-$r"* 2>/dev/null | sort -V | tail -1)"
    [ -n "$d" ] || { echo "not in registry: $1 $r (add it to a crate and run cargo fetch)" >&2; return 1; }
    echo "note: $1 is not in Cargo.lock; using $(basename "$d") from the manifest" >&2
    echo "$d"; return 0
  fi
  [ -d "$REG$1-$v" ] || { echo "not in registry: $1-$v (run cargo fetch)" >&2; return 1; }
  echo "$REG$1-$v"
}
all_dirs() {
  local bv av
  bv="$(version bevy)"; av="$(version avian3d)"
  ls -d "$REG"bevy*-"$bv" 2>/dev/null
  [ -n "$av" ] && ls -d "$REG"avian3d-"$av" 2>/dev/null
  return 0
}
dirs_for() { if [ $# -eq 0 ]; then all_dirs; else for c in "$@"; do dir_of "$c"; done; fi; }

cmd="${1:-}"; shift || true
case "$cmd" in
  path) dir_of "${1:-bevy}" ;;
  grep) p="$1"; shift; rg -n -t rust "$p" $(dirs_for "$@") ;;
  def)
    n="$1"; shift
    rg -n -t rust "(pub(\(crate\))? (struct|enum|trait|fn|type|const) $n\b|macro_rules! $n\b|pub use .*\b$n\b)" $(dirs_for "$@") ;;
  has)
    D=$(all_dirs)
    for n in "$@"; do rg -q -w -t rust -F "$n" $D || echo "MISSING $n"; done ;;
  ex)
    p="$1"; b="$(dir_of bevy)"; a="$(dir_of avian3d || true)"
    rg -l "$p" "$b/examples" ${a:+"$a/examples"} ;;
  *) sed -n '2,10p' "$0"; exit 2 ;;
esac

#!/usr/bin/env bash
# One test binary per crate (CONTRIBUTING.md): every crate's integration tests are modules of
# tests/it/main.rs, there are no other tests/*.rs files, and a crate with `[lib] test = false`
# has no #[cfg(test)] in src/.
set -euo pipefail
cd "$(dirname "$0")/.."
fail=0
for crate in crates/*/; do
  crate=${crate%/}
  if [ -d "$crate/tests" ]; then
    for f in "$crate"/tests/*.rs; do
      [ -e "$f" ] || continue
      echo "$f: integration tests belong in tests/it/ as modules of main.rs"; fail=1
    done
    main="$crate/tests/it/main.rs"
    if [ -d "$crate/tests/it" ]; then
      [ -f "$main" ] || { echo "$crate/tests/it: no main.rs"; fail=1; continue; }
      for f in "$crate"/tests/it/*.rs "$crate"/tests/it/*/mod.rs; do
        [ -e "$f" ] || continue
        [ "$f" = "$main" ] && continue
        case "$f" in
          */mod.rs) name=$(basename "$(dirname "$f")") ;;
          *) name=$(basename "$f" .rs) ;;
        esac
        grep -qE "^\s*(pub(\([a-z]+\))? )?mod $name;" "$main" \
          || { echo "$f: not declared in $main (mod $name;)"; fail=1; }
      done
    fi
  fi
  if awk '/^\[lib\]/{l=1;next} /^\[/{l=0} l && /^test *= *false/{found=1} END{exit !found}' "$crate/Cargo.toml"; then
    if grep -rlE '#\[cfg\(test\)\]' "$crate/src" >/dev/null 2>&1; then
      grep -rlE '#\[cfg\(test\)\]' "$crate/src" | sed 's/$/: #[cfg(test)] in a crate with [lib] test = false/'
      fail=1
    fi
  fi
done
[ $fail -eq 0 ] && echo "lint-tests: ok"
exit $fail

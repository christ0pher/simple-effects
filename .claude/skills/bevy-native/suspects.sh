#!/usr/bin/env bash
# Prints suspects for the bevy-native verification checklist (SKILL.md, V1-V19), grouped by
# check id. Hits are suspects, not verdicts: judge each one with the table in SKILL.md.
#
#   suspects.sh                 all Bevy-side crates
#   suspects.sh PATH…           only these files/dirs (e.g. the files of a diff)
#   suspects.sh --diff [REV]    files changed against REV (default: HEAD), plus untracked ones
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
cd "$ROOT"
GIT="env -u DEVELOPER_DIR -u SDKROOT git"

if [ "${1:-}" = "--diff" ]; then
  rev="${2:-HEAD}"
  mapfile -t paths < <({ $GIT diff --name-only "$rev"; $GIT ls-files --others --exclude-standard; } \
    | grep -E '^crates/.*\.rs$' | sort -u)
  [ ${#paths[@]} -gt 0 ] || { echo "no changed Rust files under crates/"; exit 0; }
elif [ $# -gt 0 ]; then
  paths=("$@")
else
  # Crates that use Bevy (simple_effects is plain Rust by design; V1/V8 still apply to it).
  paths=()
  for c in simple_effects bevy_simple_effects simple_effects_editor; do
    [ -d "crates/$c/src" ] && paths+=("crates/$c/src")
  done
fi

# Server-side subset for the determinism / wall-clock checks.
server=()
for p in "${paths[@]}"; do
  # The determinism checks apply to the simulation: the core and the adapter's simulation side.
  case "$p" in crates/simple_effects/*|crates/simple_effects|crates/bevy_simple_effects*) server+=("$p") ;; esac
done
client=()
for p in "${paths[@]}"; do
  case "$p" in crates/bevy_simple_effects*|crates/simple_effects_editor*) client+=("$p") ;; esac
done

check() { # id title pattern paths…
  local id="$1" title="$2" pat="$3"; shift 3
  [ $# -gt 0 ] || return 0
  local out
  out="$(rg -n -t rust --no-heading -e "$pat" "$@" 2>/dev/null | grep -v '^\s*$')"
  if [ -n "$out" ]; then printf '\n== %s %s\n%s\n' "$id" "$title" "$out"; fi
}

check V1 "state outside the ECS" 'static mut|thread_local!|OnceLock<|LazyLock<|lazy_static!' "${paths[@]}"
check V2 "entity collections / id->Entity maps" 'Map<[^>]*Entity|Map<Entity|Set<Entity>|Vec<Entity>' "${paths[@]}"
check V3 "manual parent/owner bookkeeping" '(parent|owner|children|root)\s*:\s*(Option<)?(Entity|Vec<Entity>)' "${paths[@]}"
check V4 "custom queues / channels" 'VecDeque<|Vec<[A-Za-z:]*Event>|mpsc::|crossbeam|callbacks\s*:' "${paths[@]}"
check V5 "custom loops / manual schedule runs" 'loop \{|\.update\(\)|run_schedule|Schedule::new|run_system_once|set_runner' "${paths[@]}"
check V6 "wall clock in the server" 'Instant::now|SystemTime|Time<Real>|std::thread::sleep' "${server[@]}"
check V7 "manual timers" '(-=|\+=)\s*(dt|delta|time\.delta)|cooldown|countdown' "${paths[@]}"
check V8 "non-determinism in the server" 'HashMap|HashSet|RandomState|par_iter|thread_rng|rand::rng\(|from_entropy|OsRng' "${server[@]}"
check V10 "polling for changes" '(prev|previous|last|old|seen)[a-z_]*\s*:\s*(Local|ResMut)<' "${paths[@]}"
check V11 "file IO bypassing AssetServer (effect files: EffectFilesPlugin and the editor's save are the exceptions)" 'std::fs::|File::open|fs::read' "${client[@]}"
check V15 "the core depends on Bevy or egui" 'bevy|egui' crates/simple_effects/src
check V15 "egui outside the editor" 'egui' crates/bevy_simple_effects/src
check V19 "old API names (pre-0.19)" '\b(EventReader|EventWriter|EventCursor|add_event|send_event|OnAdd|OnInsert|OnReplace|OnRemove|StateScoped|despawn_recursive|SceneRoot|DynamicScene|DefaultErrorHandler|ExecutorKind|init_non_send_resource|insert_non_send_resource|PbrBundle|Camera3dBundle|NodeBundle|TransformBundle|SpatialBundle|OnCollisionStart|OnCollisionEnd|PhysicsSet|PhysicsStepSet)\b|On<Replace|Query<&Parent>|\.finished\(\)' "${paths[@]}"
check V19 "old API names (0.20 / Avian 0.8)" 'On<(Add|Insert|Discard|Remove|Despawn),|\b(set_state_if_neq|PendingIfNeq|FilteredResources[A-Za-z]*|TypeIdMap|SpeculativeMargin|SweptCcdSystems|UnpreparedBindGroup|ExclusiveSystemParam|ExclusiveFunctionSystem)\b|NextState[^;]*set_if_neq|next_state[^;]*\.set_if_neq|\bInteraction\b|AssetId::invalid|Pointer<[A-Z]|avian3d::math::(Scalar|Vector[23]?|Matrix[23]?)\b|\.compute_aabb\(|MeshTag\(|Tonemapping::None' "${paths[@]}"

# V12: components/resources without Reflect (one line per derive without Reflect).
out="$(rg -n -t rust --no-heading '#\[derive\([^)]*\b(Component|Resource)\b[^)]*\)\]' "${paths[@]}" 2>/dev/null | grep -v 'Reflect')"
[ -n "$out" ] && printf '\n== V12 Component/Resource without Reflect\n%s\n' "$out"

# V16: new dependencies.
deps="$($GIT diff HEAD -- Cargo.toml 'crates/*/Cargo.toml' 2>/dev/null | grep -E '^\+[a-z0-9_-]+ *=' | grep -vE '^\+(version|edition|name|description|license|publish|path|workspace)')"
[ -n "$deps" ] && printf '\n== V16 dependencies added (allowed: bevy, bevy_egui in the editor only, non-Bevy std-like crates; anything else needs the user's decision)\n%s\n' "$deps"

echo
echo "Done. V9, V13, V17, V18 need reading the plugin and the diff (SKILL.md)."

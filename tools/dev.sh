#!/usr/bin/env bash
# One lock for everything that touches the GPU or city_bridge.dll.
#   tools/dev.sh build                  build the bridge library
#   tools/dev.sh godot <godot args...>  run Godot with --path godot
# Windows open off-screen so they do not cover the desktop; DEV_WINDOW=show keeps them visible.
#   tools/dev.sh test                   cargo tests, then every scene in godot/dev/tests
#   tools/dev.sh export                 Windows build in target/export (needs export templates)
#   tools/dev.sh import                 import assets headlessly
# DEV_TIMEOUT (seconds, default 120) stops a hung Godot run.
set -u
root="$(cd "$(dirname "$0")/.." && pwd)"
godot="${GODOT_BIN:-/c/Users/waffle/Documents/Godot_v4.7.2-stable_win64.exe}"
lock="$root/target/dev.lock"
mkdir -p "$root/target"
waited=0
until mkdir "$lock" 2>/dev/null; do
  owner="$(cat "$lock/pid" 2>/dev/null || true)"
  if [ -n "$owner" ] && ! kill -0 "$owner" 2>/dev/null; then rm -rf "$lock"; continue; fi
  sleep 1; waited=$((waited + 1))
  if [ $waited -ge 900 ]; then echo "dev.sh: lock held for 15 minutes by $owner" >&2; exit 75; fi
done
echo $$ > "$lock/pid"
trap 'rm -rf "$lock"' EXIT
[ $waited -gt 0 ] && echo "dev.sh: waited ${waited}s for the lock" >&2
cd "$root"
run_godot() {
  local place=()
  if [ "${DEV_WINDOW:-}" != show ]; then export CITY_SIM_BACKGROUND=1; place=(--position 4000,0); fi
  timeout "${DEV_TIMEOUT:-120}" "$godot" --path godot "${place[@]}" "$@"
}
run_tests() {
  local failed=() scene name log="$root/target/test.log"
  cargo test --workspace -q > "$log" 2>&1 || { failed+=(cargo); grep -E '^error|panicked|FAILED|failed' "$log" | head -30; }
  cargo build -p city_bridge --release -q || return 1
  for scene in godot/dev/tests/*.tscn; do
    name="$(basename "$scene" .tscn)"
    DEV_TIMEOUT="${DEV_TIMEOUT:-600}" run_godot "res://dev/tests/$name.tscn" > "$log" 2>&1 || failed+=("$name")
    # A script error can abort a test that then still reports success.
    if grep -q 'SCRIPT ERROR' "$log" && [ "${failed[*]: -1}" != "$name" ]; then failed+=("$name"); fi
    grep -E 'FAIL|SCRIPT ERROR|^TEST |^terrain_test:' "$log" | head -20
  done
  rm -rf "$root/target/test_worlds" # generated worlds are not kept; the log is
  if [ ${#failed[@]} -gt 0 ]; then echo "dev.sh test: FAILED ${failed[*]}"; return 1; fi
  echo "dev.sh test: all passed"
}
case "${1:-}" in
  test) run_tests ;;
  export)
    cargo build -p city_bridge --release || exit 1
    mkdir -p target/export/mapssources/presets
    DEV_TIMEOUT="${DEV_TIMEOUT:-600}" timeout 600 "$godot" --headless --path godot --export-release "Windows Desktop" ../target/export/CitySim.exe || exit 1
    cp mapssources/presets/*.csmap target/export/mapssources/presets/ ;;
  build) cargo build -p city_bridge --release ;;
  import) timeout "${DEV_TIMEOUT:-600}" "$godot" --headless --path godot --import ;;
  godot) shift; run_godot "$@"; status=$?; rm -rf "$root/target/test_worlds"; exit $status ;;
  *) sed -n 2,9p "$0"; exit 2 ;;
esac

#!/usr/bin/env bash
# One lock for everything that touches the GPU or city_bridge.dll.
#   tools/dev.sh build                  build the bridge library
#   tools/dev.sh godot <godot args...>  run Godot with --path godot
# Windows open off-screen so they do not cover the desktop; DEV_WINDOW=show keeps them visible.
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
case "${1:-}" in
  build) cargo build -p city_bridge --release ;;
  import) timeout "${DEV_TIMEOUT:-600}" "$godot" --headless --path godot --import ;;
  godot)
    shift; place=()
    if [ "${DEV_WINDOW:-}" != show ]; then export CITY_SIM_BACKGROUND=1; place=(--position 4000,0); fi
    timeout "${DEV_TIMEOUT:-120}" "$godot" --path godot "${place[@]}" "$@" ;;
  *) sed -n 2,7p "$0"; exit 2 ;;
esac

#!/usr/bin/env bash
# Proves the Rust `binaria` matches the TypeScript original, output for output.
# Runs every command on an app with both tools and diffs every file they write.
#   tools/parity/parity.sh <app dir> [--rust port.rs] [--use crate::x::*] [--port dir]
# Needs Node 23.6+ and cargo, and runs in bash 3.2 (macOS) or later. Exit code 0 means byte-for-byte identical.
set -u
repo="$(cd "$(dirname "$0")/../.." && pwd)"
app="$1"; shift
nextra=$#
extra=("$@")
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
(cd "$repo/crates/binaria" && cargo build --release -q) || exit 1
bin="$repo/crates/binaria/target/release/binaria"
[[ -x "$bin.exe" ]] && bin="$bin.exe"
fail=0
run() { # name, then the command's arguments
  local name="$1"; shift
  node "$repo/src/cli.ts" "$@" --out "$work/ts-$name" > "$work/ts-$name.log" 2>&1
  "$bin" "$@" --out "$work/rs-$name" > "$work/rs-$name.log" 2>&1
  # The two runs write to different folders; compare the logs without them.
  sed "s#ts-$name#OUT#g" "$work/ts-$name.log" > "$work/ts.log"; sed "s#rs-$name#OUT#g" "$work/rs-$name.log" > "$work/rs.log"
  if diff -r "$work/ts-$name" "$work/rs-$name" > "$work/$name.diff" && diff "$work/ts.log" "$work/rs.log" >> "$work/$name.diff"; then
    echo "same      $name"
  else
    echo "DIFFERENT $name"; head -40 "$work/$name.diff"; fail=1
  fi
}
run scan   scan   "$app" --target all
run design design "$app"
run tests  tests  "$app" --to rust ${extra[@]+"${extra[@]}"}
target_args=()
for ((i = 0; i < nextra; i++)); do
  [[ "${extra[$i]}" == "--use" ]] && { i=$((i + 1)); continue; }
  target_args+=("${extra[$i]}")
done
run checks checks "$app" --target windows ${target_args[@]+"${target_args[@]}"}
exit $fail

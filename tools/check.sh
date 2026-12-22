#!/usr/bin/env bash
# Every check Pax Binaria must pass, run on the machine you are on (Mac, Windows in Git Bash, Linux).
# There are no GitHub Actions: run this before pushing, on each machine the change matters to.
#   tools/check.sh           builds and tests binaria, and the TypeScript original
#   tools/check.sh --apps    also checks it against Usage and Combray (needs GitHub access to both)
set -euo pipefail
cd "$(dirname "$0")/.."

# The two suites don't depend on each other, so they run at the same time.
node --test 'test/*.test.ts' & original=$!
(cd crates/binaria && cargo test --release && cargo build --release)
wait "$original"

if [ "${1:-}" = "--apps" ]; then
  apps="$(mktemp -d)"
  trap 'rm -rf "$apps"' EXIT
  git clone -q --depth 1 -b windows/port https://github.com/Labern/usage "$apps/usage"
  git clone -q --depth 1 https://github.com/Labern/Combray "$apps/combray"
  tools/parity/parity.sh "$apps/usage" --rust "$apps/usage/windows/src-tauri/src/core.rs" --use 'crate::core::*' --port examples/usage
  tools/parity/parity.sh "$apps/combray"
  tools/prove/usage.sh "$apps/usage" 41
fi
echo "All checks passed on $(uname -s)."

#!/usr/bin/env bash
# Proof, not resemblance: translates Usage's Swift tests with `binaria`, compiles
# them against the real Windows port's logic (windows/src-tauri/src/core.rs) and
# runs them. Works on Windows (Git Bash), macOS and Linux.
#   tools/prove/usage.sh <checkout of Labern/usage on windows/port> [expected passes]
set -eu
repo="$(cd "$(dirname "$0")/../.." && pwd)"
usage="$(cd "$1" && pwd)"
expect="${2:-41}"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
(cd "$repo/crates/binaria" && cargo build --release -q)
bin="$repo/crates/binaria/target/release/binaria"
[[ -x "$bin.exe" ]] && bin="$bin.exe"
"$bin" tests "$usage" --to rust --rust "$usage/windows/src-tauri/src/core.rs" --use 'crate::core::*' --out "$work/out"
mkdir -p "$work/proof/src"
cat > "$work/proof/Cargo.toml" <<'TOML'
[package]
name = "usage-proof"
version = "0.1.0"
edition = "2021"
[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
chrono = { version = "0.4", features = ["serde"] }
uuid = { version = "1", features = ["v4"] }
TOML
cp "$usage/windows/src-tauri/src/core.rs" "$work/proof/src/core.rs"
cp "$work/out/tests.rs" "$work/proof/src/binaria_tests.rs"
printf 'pub mod core;\n#[cfg(test)]\nmod binaria_tests;\n' > "$work/proof/src/lib.rs"
log="$(cd "$work/proof" && cargo test --lib binaria_tests 2>&1)" || true
result="$(echo "$log" | grep 'test result' || true)"
if [[ -z "$result" ]]; then
  echo "The translated tests didn't compile against the port:"; echo "$log" | grep -E '^(error|warning: unused)' -A4 | head -60; exit 1
fi
echo "$result"
passed="$(echo "$result" | sed -E 's/.* ([0-9]+) passed; ([0-9]+) failed.*/\1/')"
failed="$(echo "$result" | sed -E 's/.* ([0-9]+) passed; ([0-9]+) failed.*/\2/')"
if [[ "$failed" != 0 || "$passed" -lt "$expect" ]]; then
  echo "Expected at least $expect passing and none failing."; exit 1
fi
echo "Usage proof holds: $passed translated tests pass against the port, $failed fail."

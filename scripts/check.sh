#!/usr/bin/env bash
# Runs the full gate (format, lint, tests), or one command with the project's
# toolchain: scripts/check.sh cargo test place
set -euo pipefail
cd "$(dirname "$0")/.."
tools="$PWD/target/build-tools"
if ! command -v cargo >/dev/null && [ -x "$tools/cargo/bin/cargo.exe" ]; then
    export PATH="$tools/cargo/bin:$tools/mingw64/bin:$PATH"
    CARGO_HOME="$(cygpath -m "$tools/cargo")"
    RUSTUP_HOME="$(cygpath -m "$tools/rustup")"
    export CARGO_HOME RUSTUP_HOME
fi
if [ $# -gt 0 ]; then exec "$@"; fi
cargo fmt --all --check
cargo clippy --quiet --locked --workspace --all-targets -- -D warnings
cargo test --quiet --locked --workspace
echo "CHECK OK"

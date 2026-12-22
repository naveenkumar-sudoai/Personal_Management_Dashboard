#!/usr/bin/env bash
# Run all quality gates. Missing optional Rust components are reported, never installed.
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
export CARGO_HOME="$root/.cargo-home"
export CARGO_TARGET_DIR="$root/target"
if [ -d "$root/.tools/rust-components/usr/bin" ]; then
    export PATH="$root/.tools/rust-components/usr/bin:$PATH"
fi

cd "$root"

if cargo fmt --version >/dev/null 2>&1; then
    echo "== cargo fmt --check =="
    cargo fmt --check
else
    echo "== cargo fmt --check SKIPPED: rustfmt is not installed =="
fi

echo "== cargo check --workspace --all-targets =="
cargo check --workspace --all-targets

if cargo clippy --version >/dev/null 2>&1; then
    echo "== cargo clippy --workspace --all-targets =="
    cargo clippy --workspace --all-targets -- -D warnings
else
    echo "== cargo clippy SKIPPED: clippy is not installed =="
fi

echo "== cargo test --workspace =="
cargo test --workspace

#!/usr/bin/env bash
# Make rustfmt and clippy available without modifying the system installation.
#
# Strategy:
#   1. Use components already visible on PATH.
#   2. On Fedora-like systems, download matching RPMs and unpack them into
#      .tools/rust-components (project-local, ignored by Git).
#   3. If rustup exists, fall back to adding the components to the active
#      rustup toolchain.
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
tools_dir="$root/.tools/rust-components"
upload_dir="$root/.tools/rust-rpms"
local_bin="$tools_dir/usr/bin"

if [ -d "$local_bin" ]; then
    export PATH="$local_bin:$PATH"
fi

if cargo fmt --version >/dev/null 2>&1 && cargo clippy --version >/dev/null 2>&1; then
    echo "rustfmt and clippy are available."
    exit 0
fi

if command -v dnf >/dev/null 2>&1 &&
   command -v rpm2cpio >/dev/null 2>&1 &&
   command -v cpio >/dev/null 2>&1; then
    echo "rustfmt/clippy are missing; installing project-local Fedora RPM components..."
    rm -rf "$tools_dir" "$upload_dir"
    mkdir -p "$tools_dir" "$upload_dir"

    dnf download --destdir "$upload_dir" rustfmt clippy

    for rpm in "$upload_dir"/*.rpm; do
        rpm2cpio "$rpm" | cpio -idmu --quiet -D "$tools_dir"
    done

    if cargo fmt --version >/dev/null 2>&1 && cargo clippy --version >/dev/null 2>&1; then
        echo "Installed project-local rustfmt and clippy under .tools/rust-components."
        exit 0
    fi

    echo "RPM extraction did not yield working rustfmt/clippy binaries." >&2
    exit 1
fi

if command -v rustup >/dev/null 2>&1; then
    echo "No local RPM route; adding components to the active rustup toolchain..."
    rustup component add rustfmt clippy
    exit 0
fi

cat >&2 <<'MESSAGE'
Could not install rustfmt/clippy automatically.
Install the Rust components for your toolchain, then rerun ./scripts/verify.sh.
  - Fedora: sudo dnf install rustfmt clippy
  - rustup: rustup component add rustfmt clippy
This repository intentionally does not modify the system or toolchain without
your action.
MESSAGE
exit 1

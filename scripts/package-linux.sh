#!/usr/bin/env bash
# Build and stage a user-installable Linux release package.
#
# Output:
#   dist/pcc-<version>-<target-triple>.tar.gz
#   dist/SHA256SUMS
#   dist/pcc-<version>/ (staging tree, also usable for inspection)
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
export CARGO_HOME="${CARGO_HOME:-$root/.cargo-home}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target}"
if [ -d "$root/.tools/rust-components/usr/bin" ]; then
    export PATH="$root/.tools/rust-components/usr/bin:$PATH"
fi

cd "$root"
cargo build --locked --release -p pcc-app

version="$("$CARGO_TARGET_DIR/release/personal-command-center" --version | awk '{print $NF}')"
target="$(rustc -vV | awk '/^host:/{print $2}')"
case "$target" in
    x86_64-unknown-linux-gnu|aarch64-unknown-linux-gnu) ;;
    *)
        echo "Unsupported release target for the in-app updater: $target" >&2
        echo "The updater currently recognises Linux GNU x86_64 and aarch64." >&2
        exit 1
        ;;
esac

package_name="pcc-$version"
asset_name="$package_name-$target.tar.gz"
staging="$root/dist/$package_name"
archive="$root/dist/$asset_name"
rm -rf "$staging"
rm -f "$archive" "$root/dist/SHA256SUMS"
mkdir -p \
    "$staging/bin" \
    "$staging/share/icons/hicolor/scalable/apps"

install -m 0755 "$CARGO_TARGET_DIR/release/personal-command-center" "$staging/bin/personal-command-center"
install -m 0644 "$root/assets/personal-command-center.svg" \
    "$staging/share/icons/hicolor/scalable/apps/personal-command-center.svg"
install -m 0755 "$root/packaging/linux/install.sh" "$staging/install.sh"
install -m 0755 "$root/packaging/linux/uninstall.sh" "$staging/uninstall.sh"
install -m 0644 "$root/LICENSE" "$staging/LICENSE"
printf '%s\n' "$version" > "$staging/VERSION"

tar -C "$root/dist" -czf "$archive" "$package_name"
(
    cd "$root/dist"
    sha256sum "$asset_name" > SHA256SUMS
)

echo "Built $asset_name"
echo "Checksum: $(awk '{print $1}' "$root/dist/SHA256SUMS")"
echo "Staged tree: $staging"
echo "Verify: (cd dist && sha256sum -c SHA256SUMS)"

#!/usr/bin/env bash
# Exercise the built user-level package without touching the real home directory.
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

version="$("$root/target/release/personal-command-center" --version | awk '{print $NF}')"
target="$(rustc -vV | awk '/^host:/{print $2}')"
archive="$root/dist/pcc-$version-$target.tar.gz"
if [ ! -f "$archive" ] || [ ! -f "$root/dist/SHA256SUMS" ]; then
    echo "Build the package first: ./scripts/package-linux.sh" >&2
    exit 1
fi

(cd "$root/dist" && sha256sum -c SHA256SUMS)

base="$root/target/package-smoke"
rm -rf "$base"
mkdir -p "$base/unpacked" "$base/home dir" "$base/data dir/personal-command-center" \
    "$base/config dir/personal-command-center"
printf 'keep-data\n' > "$base/data dir/personal-command-center/sentinel.txt"
printf 'schema_version = 1\n' > "$base/config dir/personal-command-center/config.toml"
tar -xzf "$archive" -C "$base/unpacked"
bundle="$base/unpacked/pcc-$version"

install_root="$base/home dir/.local/opt/pcc"
bin_dir="$base/home dir/.local/bin"
desktop="$base/data dir/applications/personal-command-center.desktop"
icon="$base/data dir/icons/hicolor/scalable/apps/personal-command-center.svg"
autostart="$base/config dir/autostart/personal-command-center.desktop"

HOME="$base/home dir" \
XDG_DATA_HOME="$base/data dir" \
XDG_CONFIG_HOME="$base/config dir" \
PCC_BIN_DIR="$bin_dir" \
PCC_INSTALL_ROOT="$install_root" \
"$bundle/install.sh" >/dev/null

if ! "$bin_dir/personal-command-center" --version | grep -Fq " $version"; then
    echo "Installed launcher did not report version $version" >&2
    exit 1
fi
if command -v desktop-file-validate >/dev/null 2>&1; then
    desktop-file-validate "$desktop"
fi
test -L "$install_root/current"
test -f "$install_root/current/bin/personal-command-center"
test -f "$desktop"
test -f "$icon"

mkdir -p "$(dirname "$autostart")"
cat > "$autostart" <<EOF
[Desktop Entry]
Type=Application
Name=Personal Command Center
Exec="$bin_dir/personal-command-center"
X-PCC-Managed=true
EOF

HOME="$base/home dir" \
XDG_DATA_HOME="$base/data dir" \
XDG_CONFIG_HOME="$base/config dir" \
PCC_BIN_DIR="$bin_dir" \
PCC_INSTALL_ROOT="$install_root" \
"$install_root/current/uninstall.sh" >/dev/null

for removed in "$bin_dir/personal-command-center" "$install_root" "$desktop" "$icon" "$autostart"; do
    if [ -e "$removed" ] || [ -L "$removed" ]; then
        echo "Uninstall left managed path behind: $removed" >&2
        exit 1
    fi
done
test -f "$base/data dir/personal-command-center/sentinel.txt"
test -f "$base/config dir/personal-command-center/config.toml"

# A foreign menu entry must block installation rather than being overwritten.
protected="$root/target/package-smoke-protected"
rm -rf "$protected"
mkdir -p "$protected/home" "$protected/data/applications" "$protected/config"
foreign="$protected/data/applications/personal-command-center.desktop"
printf '[Desktop Entry]\nType=Application\nName=Other\nExec=/bin/true\n' > "$foreign"
if HOME="$protected/home" \
    XDG_DATA_HOME="$protected/data" \
    XDG_CONFIG_HOME="$protected/config" \
    PCC_BIN_DIR="$protected/home/.local/bin" \
    PCC_INSTALL_ROOT="$protected/home/.local/opt/pcc" \
    "$bundle/install.sh" >/dev/null 2>&1; then
    echo "Installer unexpectedly overwrote a foreign menu entry" >&2
    exit 1
fi
grep -q 'Name=Other' "$foreign"
test ! -e "$protected/home/.local/opt/pcc"

echo "Linux package smoke test passed (version $version, target $target)."

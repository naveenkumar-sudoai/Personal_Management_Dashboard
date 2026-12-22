#!/usr/bin/env bash
# User-level installer for a Personal Command Center release bundle.
#
# Nothing outside the user's application installation, launcher, menu entry and
# icon paths is touched. Application data is deliberately not modified.
set -euo pipefail

APP_NAME="Personal Command Center"
BIN_NAME="personal-command-center"
BUNDLE_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
FORCE=0

usage() {
    cat <<'USAGE'
Install Personal Command Center for the current user.

Usage: ./install.sh [--force]

Environment:
  PCC_INSTALL_ROOT  Versioned app installation root (default: ~/.local/opt/pcc)
  PCC_BIN_DIR       Stable launcher directory (default: ~/.local/bin)
  XDG_DATA_HOME     Desktop entry and icon root (default: ~/.local/share)

The stable desktop launcher uses ~/.local/bin/personal-command-center by default.
Close a running Personal Command Center before running this script.

--force replaces an already installed copy of the same version. It never changes
or deletes Personal Command Center databases, configuration or attachments.
USAGE
}

while [ "$#" -gt 0 ]; do
    case "$1" in
        --force)
            FORCE=1
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "Unknown argument: $1" >&2
            usage >&2
            exit 2
            ;;
    esac
    shift
done

require_absolute() {
    local variable="$1"
    local value="$2"
    if [ -z "$value" ] || [ "${value#/}" = "$value" ]; then
        echo "$variable must be an absolute path; received: $value" >&2
        exit 2
    fi
}

INSTALL_ROOT="${PCC_INSTALL_ROOT:-$HOME/.local/opt/pcc}"
BIN_DIR="${PCC_BIN_DIR:-$HOME/.local/bin}"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
require_absolute PCC_INSTALL_ROOT "$INSTALL_ROOT"
require_absolute PCC_BIN_DIR "$BIN_DIR"
require_absolute XDG_DATA_HOME "$DATA_HOME"

APPLICATIONS_DIR="$DATA_HOME/applications"
ICONS_DIR="$DATA_HOME/icons/hicolor/scalable/apps"
DESKTOP_FILE="$APPLICATIONS_DIR/$BIN_NAME.desktop"
ICON_FILE="$ICONS_DIR/$BIN_NAME.svg"
LAUNCHER="$BIN_DIR/$BIN_NAME"
VERSIONS_DIR="$INSTALL_ROOT/versions"
CURRENT_LINK="$INSTALL_ROOT/current"
PREVIOUS_LINK="$INSTALL_ROOT/previous"

for required in \
    "$BUNDLE_DIR/VERSION" \
    "$BUNDLE_DIR/bin/$BIN_NAME" \
    "$BUNDLE_DIR/share/icons/hicolor/scalable/apps/$BIN_NAME.svg" \
    "$BUNDLE_DIR/uninstall.sh"; do
    if [ ! -f "$required" ]; then
        echo "Incomplete installation bundle; missing: $required" >&2
        exit 1
    fi
done

VERSION="$(tr -d '\r\n' < "$BUNDLE_DIR/VERSION")"
if ! printf '%s\n' "$VERSION" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+([.-][0-9A-Za-z.-]+)?$'; then
    echo "Invalid version in bundle: $VERSION" >&2
    exit 1
fi
if ! "$BUNDLE_DIR/bin/$BIN_NAME" --version | grep -Fq " $VERSION"; then
    echo "The bundled executable does not report version $VERSION." >&2
    exit 1
fi

if [ -L "$LAUNCHER" ]; then
    target="$(readlink "$LAUNCHER")"
    resolved="$(readlink -f "$LAUNCHER" 2>/dev/null || true)"
    if [[ "$target" != "$INSTALL_ROOT/"* && "$resolved" != "$INSTALL_ROOT/"* ]]; then
        echo "Refusing to replace unmanaged launcher: $LAUNCHER" >&2
        echo "Remove it manually if it is no longer needed." >&2
        exit 1
    fi
elif [ -e "$LAUNCHER" ]; then
    echo "Refusing to replace existing non-symlink file: $LAUNCHER" >&2
    exit 1
fi

if [ -e "$DESKTOP_FILE" ] && ! grep -q '^X-PCC-Managed=true$' "$DESKTOP_FILE"; then
    echo "Refusing to overwrite unmanaged desktop entry: $DESKTOP_FILE" >&2
    exit 1
fi
if [ -e "$ICON_FILE" ] && ! grep -q 'X-PCC-Managed' "$ICON_FILE"; then
    echo "Refusing to overwrite unmanaged icon: $ICON_FILE" >&2
    exit 1
fi
if [ -e "$CURRENT_LINK" ] && [ ! -L "$CURRENT_LINK" ]; then
    echo "Installation has an unexpected non-symlink current entry: $CURRENT_LINK" >&2
    exit 1
fi

VERSION_DIR="$VERSIONS_DIR/$VERSION"
if [ -e "$VERSION_DIR" ] && [ "$FORCE" -ne 1 ]; then
    echo "Version $VERSION is already installed at $VERSION_DIR." >&2
    echo "Re-run with --force to reinstall that version." >&2
    exit 1
fi

mkdir -p "$INSTALL_ROOT" "$VERSIONS_DIR" "$BIN_DIR" "$APPLICATIONS_DIR" "$ICONS_DIR"
STAGE=""
DESKTOP_TMP=""
ICON_TMP=""
cleanup() {
    if [ -n "${STAGE:-}" ] && [ -d "$STAGE" ]; then
        rm -rf -- "$STAGE"
    fi
    if [ -n "${DESKTOP_TMP:-}" ]; then
        rm -f -- "$DESKTOP_TMP"
    fi
    if [ -n "${ICON_TMP:-}" ]; then
        rm -f -- "$ICON_TMP"
    fi
}
trap cleanup EXIT
STAGE="$(mktemp -d "$VERSIONS_DIR/.install-$VERSION.XXXXXX")"
cp -a "$BUNDLE_DIR/." "$STAGE/"
chmod 0755 "$STAGE/bin/$BIN_NAME"
find "$STAGE" -type d -exec chmod 0755 {} +
find "$STAGE" -type f ! -path "$STAGE/bin/$BIN_NAME" ! -name '*.sh' -exec chmod 0644 {} +
find "$STAGE" -type f -name '*.sh' -exec chmod 0755 {} +

escape_desktop() {
    local value="$1"
    value="${value//\\/\\\\}"
    value="${value//\"/\\\"}"
    value="${value//\`/\\\`}"
    value="${value//\$/\\\$}"
    value="${value//%/%%}"
    printf '%s' "$value"
}

EXEC_ESCAPED="$(escape_desktop "$LAUNCHER")"
DESKTOP_TMP="$(mktemp "$APPLICATIONS_DIR/.$BIN_NAME.XXXXXX.desktop")"
cat > "$DESKTOP_TMP" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=$APP_NAME
Comment=Local-first personal desktop environment
Exec="$EXEC_ESCAPED"
Icon=$BIN_NAME
Terminal=false
Categories=Utility;
Keywords=personal;tasks;planning;local-first;
StartupNotify=true
StartupWMClass=$BIN_NAME
X-PCC-Managed=true
EOF
if command -v desktop-file-validate >/dev/null 2>&1; then
    desktop-file-validate "$DESKTOP_TMP"
fi

ICON_TMP="$(mktemp "$ICONS_DIR/.$BIN_NAME.XXXXXX.svg")"
cp -- "$BUNDLE_DIR/share/icons/hicolor/scalable/apps/$BIN_NAME.svg" "$ICON_TMP"
chmod 0644 "$ICON_TMP"

if [ -e "$VERSION_DIR" ]; then
    rm -rf -- "$VERSION_DIR"
fi
mv "$STAGE" "$VERSION_DIR"
STAGE=""

old_target=""
if [ -L "$CURRENT_LINK" ]; then
    old_target="$(readlink "$CURRENT_LINK")"
fi

atomic_symlink() {
    local link="$1"
    local target="$2"
    local dir temporary
    dir="$(dirname -- "$link")"
    temporary="$dir/.$(basename -- "$link").tmp.$$"
    rm -f -- "$temporary"
    ln -s -- "$target" "$temporary"
    mv -Tf -- "$temporary" "$link"
}

if [ -n "$old_target" ] && [ "$old_target" != "versions/$VERSION" ]; then
    atomic_symlink "$PREVIOUS_LINK" "$old_target"
fi
atomic_symlink "$CURRENT_LINK" "versions/$VERSION"
atomic_symlink "$LAUNCHER" "$CURRENT_LINK/bin/$BIN_NAME"

mv -Tf -- "$DESKTOP_TMP" "$DESKTOP_FILE"
DESKTOP_TMP=""
mv -Tf -- "$ICON_TMP" "$ICON_FILE"
ICON_TMP=""

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APPLICATIONS_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t "$DATA_HOME/icons/hicolor" >/dev/null 2>&1 || true
fi

echo "Installed $APP_NAME $VERSION"
echo "  Application: $VERSION_DIR"
echo "  Launcher:    $LAUNCHER"
echo "  Menu entry:  $DESKTOP_FILE"
if [ -n "$old_target" ] && [ "$old_target" != "versions/$VERSION" ]; then
    echo "  Previous:    $INSTALL_ROOT/$old_target"
fi
echo
echo "Your databases, settings, backups and attachments were not modified."
echo "Launch PCC from the application menu or run: $LAUNCHER"

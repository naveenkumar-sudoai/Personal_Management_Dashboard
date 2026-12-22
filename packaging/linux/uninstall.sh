#!/usr/bin/env bash
# User-level uninstaller for Personal Command Center.
#
# Removes the application versions, launcher, menu entry and icon only.
# Databases, configuration, backups and attachments are always preserved.
set -euo pipefail

BIN_NAME="personal-command-center"
INSTALL_ROOT="${PCC_INSTALL_ROOT:-$HOME/.local/opt/pcc}"
BIN_DIR="${PCC_BIN_DIR:-$HOME/.local/bin}"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
APPLICATIONS_DIR="$DATA_HOME/applications"
ICONS_DIR="$DATA_HOME/icons/hicolor/scalable/apps"
DESKTOP_FILE="$APPLICATIONS_DIR/$BIN_NAME.desktop"
ICON_FILE="$ICONS_DIR/$BIN_NAME.svg"
LAUNCHER="$BIN_DIR/$BIN_NAME"
AUTOSTART_FILE="${XDG_CONFIG_HOME:-$HOME/.config}/autostart/$BIN_NAME.desktop"

usage() {
    cat <<'USAGE'
Uninstall Personal Command Center for the current user.

Usage: ./uninstall.sh

Environment:
  PCC_INSTALL_ROOT  Versioned app installation root (default: ~/.local/opt/pcc)
  PCC_BIN_DIR       Stable launcher directory (default: ~/.local/bin)
  XDG_DATA_HOME     Desktop entry and icon root (default: ~/.local/share)

This removes the managed application-menu entry, icon, launcher, versioned
application files and managed autostart entry. It never removes Personal Command
Center databases, configuration, backups or attachments; those remain available
if you reinstall the application.
USAGE
}

case "${1:-}" in
    -h|--help)
        usage
        exit 0
        ;;
    "")
        ;;
    *)
        echo "Unknown argument: $1" >&2
        usage >&2
        exit 2
        ;;
esac

require_absolute() {
    local variable="$1"
    local value="$2"
    if [ -z "$value" ] || [ "${value#/}" = "$value" ]; then
        echo "$variable must be an absolute path; received: $value" >&2
        exit 2
    fi
}
require_absolute PCC_INSTALL_ROOT "$INSTALL_ROOT"
require_absolute PCC_BIN_DIR "$BIN_DIR"
require_absolute XDG_DATA_HOME "$DATA_HOME"

if [ "$INSTALL_ROOT" = "/" ] || [ "$INSTALL_ROOT" = "$HOME" ]; then
    echo "Refusing to remove unsafe installation root: $INSTALL_ROOT" >&2
    exit 1
fi

if [ -L "$LAUNCHER" ]; then
    target="$(readlink "$LAUNCHER")"
    resolved="$(readlink -f "$LAUNCHER" 2>/dev/null || true)"
    case "$target|$resolved" in
        "$INSTALL_ROOT"/*\|"$INSTALL_ROOT"/*)
            rm -f -- "$LAUNCHER"
            ;;
        *)
            echo "Leaving unmanaged launcher in place: $LAUNCHER" >&2
            ;;
    esac
elif [ -e "$LAUNCHER" ]; then
    echo "Leaving non-symlink launcher in place: $LAUNCHER" >&2
fi

if [ -e "$DESKTOP_FILE" ]; then
    if grep -q '^X-PCC-Managed=true$' "$DESKTOP_FILE"; then
        rm -f -- "$DESKTOP_FILE"
    else
        echo "Leaving unmanaged desktop entry in place: $DESKTOP_FILE" >&2
    fi
fi

if [ -e "$ICON_FILE" ]; then
    if grep -q 'X-PCC-Managed' "$ICON_FILE"; then
        rm -f -- "$ICON_FILE"
    else
        echo "Leaving unmanaged icon in place: $ICON_FILE" >&2
    fi
fi

if [ -e "$AUTOSTART_FILE" ]; then
    if grep -q '^X-PCC-Managed=true$' "$AUTOSTART_FILE"; then
        rm -f -- "$AUTOSTART_FILE"
    else
        echo "Leaving unmanaged autostart entry in place: $AUTOSTART_FILE" >&2
    fi
fi

if [ -d "$INSTALL_ROOT/versions" ]; then
    rm -rf -- "$INSTALL_ROOT"
    echo "Removed application files under $INSTALL_ROOT"
elif [ -e "$INSTALL_ROOT" ]; then
    echo "Leaving $INSTALL_ROOT in place because it does not look like a PCC installation." >&2
else
    echo "No PCC application files found under $INSTALL_ROOT"
fi

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APPLICATIONS_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t "$DATA_HOME/icons/hicolor" >/dev/null 2>&1 || true
fi

cat <<MESSAGE

Uninstalled Personal Command Center.

Preserved user data:
  Configuration: ${XDG_CONFIG_HOME:-$HOME/.config}/personal-command-center
  Data:          ${XDG_DATA_HOME:-$HOME/.local/share}/personal-command-center

Remove those directories manually only if you intend to erase all tasks,
settings, backups and attachments.
MESSAGE

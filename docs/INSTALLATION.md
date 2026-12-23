# Install, update and uninstall

This guide covers the supported Linux distribution path for Personal Command Center:
a versioned user-level tarball, desktop integration, and explicit in-app updates
from GitHub Releases.

## Current release status

The current public release is **v0.5.0**:
`https://github.com/naveenkumar-sudoai/Personal_Management_Dashboard/releases/tag/v0.5.0`.
The release page contains `pcc-0.5.0-x86_64-unknown-linux-gnu.tar.gz` and
`SHA256SUMS`.

The release workflow and in-app updater are implemented, and the GitHub release
is published. A live in-app update/restart against this release has not been
exercised in this session; the update workflow itself (verification, download,
checksum, install, rollback) is covered by tests. You can also build, install and
use the application locally with the commands below.

## What gets installed

The package format is:

```text
pcc-<version>-<target-triple>.tar.gz
SHA256SUMS
```

For example, on this Fedora x86_64 machine the archive is
`pcc-0.5.0-x86_64-unknown-linux-gnu.tar.gz`.

A user-level installation uses this layout:

```text
~/.local/opt/pcc/
├── current -> versions/0.5.0
├── previous -> versions/<older-version>   (after an update)
└── versions/
    └── 0.5.0/
        ├── bin/personal-command-center
        ├── VERSION
        ├── LICENSE
        ├── install.sh
        └── uninstall.sh

~/.local/bin/personal-command-center
  -> ~/.local/opt/pcc/current/bin/personal-command-center

~/.local/share/applications/personal-command-center.desktop
~/.local/share/icons/hicolor/scalable/apps/personal-command-center.svg
```

The launcher, desktop entry and icon are stable paths. Versions live in their
own directories, and the `current` symlink is changed atomically after a complete,
verified version is installed. The previous version directory is retained.
If you enable launch-at-login, installed builds update that managed entry to use
the stable `current` launcher, so an update does not leave login startup pointing
at an old version.

The installation root, launcher directory and XDG data root can be overridden
for testing or custom layouts:

```bash
PCC_INSTALL_ROOT=/absolute/path/pcc
PCC_BIN_DIR=/absolute/path/bin
XDG_DATA_HOME=/absolute/path/share
```

No administrator privileges are required. The installer does not use `sudo`.

## Requirements

- Linux with a graphical session (Fedora GNOME is the primary target; X11 and
  Wayland are supported).
- Runtime libraries provided by the desktop: X11/Wayland, xkbcommon,
  OpenGL/EGL, and fontconfig. These are already present on a normal Fedora
  Workstation. The tarball is not a fully self-contained AppImage.
- To build from source: Rust 1.95 or newer (this tree uses 1.100.1), a C
  compiler, `pkg-config`, and the development packages listed in
  [DEVELOPMENT_GUIDE.md](DEVELOPMENT_GUIDE.md).

There is no Node.js, webview, database server, account or runtime cloud service.

## Build and install from this checkout

```bash
# Project-local Cargo state
export CARGO_HOME="$PWD/.cargo-home"
export CARGO_TARGET_DIR="$PWD/target"

# Build the optimized binary and release tarball
./scripts/package-linux.sh

# Verify the generated checksum
(cd dist && sha256sum -c SHA256SUMS)

# Install for the current user
tar -xzf dist/pcc-0.5.0-x86_64-unknown-linux-gnu.tar.gz -C /tmp
/tmp/pcc-0.5.0/install.sh
```

The installer prints the final paths. It creates a menu entry and a launcher
that can be used immediately. Close a running PCC before manually installing a
package, especially when using `--force` to reinstall the same version.

The installer refuses to overwrite a launcher, desktop entry or icon that it
does not own. It uses explicit managed markers for those files.

## Install from a published GitHub release

Once a release exists, open the project's releases page:

<https://github.com/naveenkumar-sudoai/Personal_Management_Dashboard/releases>

Download both the matching `pcc-<version>-<target>.tar.gz` and `SHA256SUMS`, then:

```bash
sha256sum -c SHA256SUMS
tar -xzf pcc-<version>-<target>.tar.gz -C /tmp
/tmp/pcc-<version>/install.sh
```

Use `sha256sum -c` before extracting. In-app updates perform the same checksum
verification automatically before offering installation.

## Launch

- GNOME: open **Personal Command Center** from the application menu.
- Any desktop: run `~/.local/bin/personal-command-center`.
- Hyprland: bind the launcher explicitly if you prefer, for example
  `bind = SUPER, P, exec, ~/.local/bin/personal-command-center`. This repository
  does not edit Hyprland configuration.
- Terminal version information: `~/.local/bin/personal-command-center --version`.

The menu entry uses the stable launcher path and the installed
`personal-command-center` icon.

## Update from inside PCC

Open **Settings → Updates** and select **Check for updates**. The check is
explicit: no update check happens automatically at startup.

If a newer stable release exists, the card shows:

- the version and publication date;
- the release notes from GitHub;
- the matching package asset and its size;
- whether the release includes the required `SHA256SUMS` asset.

Select **Download update**. PCC downloads into its application data directory
and verifies the package against the expected SHA-256 digest from the release's
`SHA256SUMS` asset. If the checksum is missing, mismatched or the asset is
unexpected, installation is refused.

After verification, select **Install update** and approve the confirmation
dialog. The confirmation states that the current version will be retained and
that PCC will restart. The sequence is:

1. Re-check the downloaded archive's SHA-256 digest.
2. Extract it into a staging directory under the installation root.
3. Reject unsafe archive paths, links and unexpected package content.
4. Validate the packaged `VERSION` file and executable.
5. Move the complete version into `versions/<new-version>`.
6. Update the `previous` and `current` symlinks atomically.
7. Launch the new version after the old process exits.

The updater only modifies the installed application. It never opens or replaces
your database, configuration, backups or attachments.

### Development builds

If PCC is launched with `cargo run` or from `target/`, the Settings card says
that automatic installation is disabled. A source build may check release
metadata, but it will not download or overwrite itself. Build a release package
and install it first to use in-app updates.

If the repository has no releases, the check shows that clearly rather than
offering a fake update.

### Retained version and rollback

The update keeps the old version directory and updates `previous`. The Updates
card shows the retained recovery copy. When a previous version is available,
**Restore <version>** in the card performs an explicit, confirmed version switch
back and restarts PCC. The replaced version becomes the new recovery copy.

Manual recovery is also possible if a new version cannot start. With PCC closed:

```bash
cd ~/.local/opt/pcc
readlink current previous
# After checking that previous points at the expected versions/<version>:
ln -s "$(readlink previous)" .current.rollback
mv -Tf .current.rollback current
```

Then run `~/.local/bin/personal-command-center` again. If the previous version
has a specific issue, you can run its executable directly from
`versions/<previous>/bin/personal-command-center`. User data is stored outside
this directory and is never rolled back by a version switch.

## Uninstall

The installer bundle and each installed version contain `uninstall.sh`:

```bash
~/.local/opt/pcc/current/uninstall.sh
```

Uninstall removes:

- the versioned application files under the installation root;
- the stable launcher;
- the managed menu entry;
- the managed icon;
- the managed autostart entry, if present.

It **does not** remove:

```text
~/.config/personal-command-center/
~/.local/share/personal-command-center/
```

Those directories contain configuration, the SQLite database, backups and
attachments. Delete them manually only if you intend to erase your personal
data. The uninstaller leaves unmanaged launcher, menu or icon files in place.

The installer supports `--force` to replace an already installed copy of the
same version. Uninstall has no data-purge option by design.

## Publishing a release

The application derives its update source from the `repository` field in
`Cargo.toml`, which is the actual project remote:

`https://github.com/naveenkumar-sudoai/Personal_Management_Dashboard`

No fake release URL is compiled into the application. The workflow uses the
real GitHub repository and the GitHub Releases API.

To publish a future release, the repository owner must:

1. Bump the workspace package version in `Cargo.toml`.
2. Commit the change.
3. Create a tag matching the version, for example `v0.5.0`.
4. Push the commit and tag.

The `.github/workflows/release.yml` workflow then runs formatting, lint, tests,
a release build, package creation and a GitHub release creation. The workflow
requires the tag to match the binary's version. It uploads:

- `pcc-<version>-x86_64-unknown-linux-gnu.tar.gz` (the workflow currently builds
  x86_64 Linux GNU);
- `SHA256SUMS`.

GitHub generates the release notes from the tag and commit history; those notes
are what the in-app update card displays. No release is created by this
development commit, and development agents must not push.

## Security properties and limitations

- Update metadata and assets are requested over HTTPS using rustls.
- The production GitHub source uses HTTPS-only requests.
- The archive is verified against a SHA-256 digest from the release's
  `SHA256SUMS` asset before extraction or installation.
- The SHA-256 asset comes from the same release as the package. It detects
  corruption and tampering with the downloaded archive, but it is not a
  cryptographic signature. A future release process should add independently
  verified signatures if the threat model requires them.
- Archive extraction rejects path traversal, links, unexpected entry types and
  oversized content.
- The download uses a temporary `.part` file and only a fully verified archive
  is kept.
- Installation is confirmed by the user and is never silent.
- Downloads and installations require an installed release layout. Development
  and source builds are protected from self-replacement.
- The package relies on system graphics/windowing libraries and is not a
  fully static bundle.

## Why not an AppImage or package repository?

AppImage and system package formats were considered. AppImage would make a
single-file distribution possible, but it requires bundling platform libraries,
its own packaging tooling and FUSE, and it complicates atomic in-app replacement
and rollback. A versioned tarball with explicit desktop integration gives the
same normal user-level installation experience while keeping the update logic
simple and testable. The decision and alternatives are recorded in
[ADR 0010](decisions/0010-distribution-and-in-app-updates.md).

An RPM, Flatpak or self-updating AppImage can be added later as additional
distribution channels. The user-level installation remains the reference path
for in-app updates.

# ADR 0010 — User-level tarball distribution and explicit in-app updates

- Status: Accepted
- Date: 2026-12-23

## Context

Personal Command Center V1 was usable only by running the Cargo binary. The
actual Git remote is `https://github.com/naveenkumar-sudoai/Personal_Management_Dashboard`.
At the time of this decision the repository has no tags and no published GitHub
releases.

The project needs a normal Linux desktop installation that works without
administrator privileges, a simple uninstall path, and an update flow that is
honest about the absence of a release source. The update experience must not
silently replace binaries, must verify downloaded files, and must preserve user
data. Existing decisions favor a native Rust shell, project-local tooling and a
small dependency set.

The release assets and updater must use the real repository. Hard-coding an
unrelated GitHub release URL or claiming updates work before a release exists
would be misleading.

## Decision

Use a **versioned user-level tarball** as the V1 distribution artifact, with:

- a user-level installation root, `~/.local/opt/pcc`, containing
  `versions/<version>`, `current` and `previous` symlinks;
- a stable launcher at `~/.local/bin/personal-command-center`;
- a managed desktop entry and scalable icon under the user's XDG data directory;
- `install.sh` and `uninstall.sh` scripts that do not require `sudo` and never
  touch user data;
- a package format `pcc-<version>-<target-triple>.tar.gz` plus a `SHA256SUMS`
  asset.

The in-app update system uses the **GitHub Releases API** of the repository
configured in Cargo package metadata. It:

- checks only the latest stable release, and only when the user asks;
- shows release notes and asset information;
- requires the matching package and `SHA256SUMS` assets;
- downloads over HTTPS to an application-owned cache and verifies SHA-256;
- requires a user-only installed layout, so source and development builds cannot
  self-replace;
- asks for explicit confirmation before installation;
- extracts into a staging directory, validates the package, and swaps the
  `current` symlink atomically;
- retains the prior version and exposes a confirmed rollback action;
- restarts PCC after the old process exits;
- never modifies configuration, the database, backups or attachments.

The release workflow runs on `v*` tags, verifies the tree, packages the release,
checks the tag against the binary version, and publishes the package and
checksum to the real repository's GitHub Releases.

The install and update logic lives in a separate `pcc-updates` crate with no
egui dependency, so archive validation, checksum handling, layout detection and
symlink replacement are tested without a window. The application crate only
owns UI state, background-channel orchestration and the restart helper.

## Alternatives considered

### AppImage

Advantages: one file, familiar desktop distribution, can bundle more runtime
libraries. Problems for this milestone:

- producing a reliable AppImage requires bundling graphics/windowing libraries
  and handling FUSE/runtime integration;
- the environment has no AppImage tooling and adding a separate build stack
  would increase maintenance;
- replacing a running AppImage and retaining a recoverable previous copy needs
  another layer of staged replacement;
- the application relies on system GL/EGL and font stacks that are already
  present on the primary Fedora target.

An AppImage can be added as another channel later. It is not required for the
V1 reference installation and would not remove the need for checksum and
explicit confirmation.

### System package (RPM, DEB or Flatpak)

Advantages: package-manager discovery and updates. Problems: system installs
require administrator privileges, and in-app self-replacement of package-managed
files can conflict with the package manager. The V1 goal is user-level install
and an in-app flow; a distribution package can coexist later but should not
replace the user-level reference path.

### `cargo install` / plain binary

A plain binary has no menu integration, icon, stable launcher, previous-version
retention or clean install/uninstall story. `cargo install` modifies Cargo's
global binary directory and does not provide desktop integration. Neither is a
normal desktop installation.

### Automatic update checks or automatic installation

Rejected. Update checks are explicit. Installation requires a confirmation
dialog after download and verification. Automatic replacement would violate the
project's reliability and user-control principles and has no reliable recovery
story across restarts.

### Signature verification in addition to SHA-256

Desirable later, but this milestone has no release signing key or distribution
of a public key. The checksum asset provides download integrity but is
same-origin, not an independent authenticity guarantee. Adding a fake or unused
signature mechanism would be worse than documenting the limitation.

## Consequences

- A Fedora GNOME user can install and remove the application without `sudo`.
- The desktop integration and version switch are simple, inspectable filesystem
  operations.
- Updates can be tested against a local release server without a window.
- The binary relies on system graphics, windowing and font libraries; it is not
  a fully static or AppImage distribution.
- Only Linux GNU targets are recognised by the updater. The current release
  workflow builds x86_64; aarch64 is recognised by the library but is not built
  yet.
- Release publication remains an explicit, tag-driven maintainer action. No
  release or tag is pushed from the development environment.
- The update source is the actual Cargo package repository. A repository URL
  that is not a supported GitHub URL yields a clear "no usable update source"
  message rather than a fake feed.
- The SHA-256 checksum detects corruption/tampering of the archive, but is not a
  cryptographic signature. Release signing is a future improvement.
- Both the previous version and the `previous` symlink are retained for recovery.
  The UI exposes a confirmed rollback action when a previous version exists.

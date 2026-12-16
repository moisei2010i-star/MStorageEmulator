# Linux x86_64 packaging

## AppImage (recommended)

Run release.sh prepare as described below on a baseline x86_64 glibc 2.35 builder.
Then run `./packaging/build-appimage.sh` on the same clean commit with squashfs-tools, curl and GNU tar. Set APPIMAGE_RUNTIME to a local copy of type2-runtime x86_64 fedfad5 if continuous has changed. The script checks its pinned SHA-256, reuses the verified .run and writes the image, SHA256SUMS and LICENSES.tar.gz to dist/releases/vVERSION. Qt sources remain inside the image. Use `./packaging/test-appimage.sh PATH_TO_IMAGE` with FUSE and GPU rendering on Wayland (or QT_QPA_PLATFORM=xcb) before drafting. The .run installer stays available locally.

## Alternative installer

The Linux x86_64 `.run` bundles the application, Qt, both interface
languages and the NBD helper. It extracts to a temporary directory on each
launch. A graphical launch opens the setup window, where you can choose
portable mode, portable mode with local data, or per-user installation.
The setup window has English and Russian language choices.
After downloading, grant execute permission before opening the file.

| Mode | Command | Data location |
| --- | --- | --- |
| Setup window | `./MStorageEmulator-VERSION-linux-x86_64.run --setup` | Select a mode in the window. |
| Portable app | `./MStorageEmulator-VERSION-linux-x86_64.run --portable` | Existing user settings and projects. |
| Portable app and data | `./MStorageEmulator-VERSION-linux-x86_64.run --portable-data ./MStorageEmulator-data` | The chosen writable folder. Move it along with the app file. |
| Install or update | `./MStorageEmulator-VERSION-linux-x86_64.run --install` | Existing user settings and projects. |

A plain terminal launch starts the portable app. The setup window's
local-data option creates `MStorageEmulator-data` next to the executable
and uses it for default project locations, settings and caches. Projects
explicitly saved outside that directory remain where you saved them. After
moving the portable data folder to a different path, reopen projects from
their new location if they are missing from the recent list.

Installation keeps a copy under `${XDG_DATA_HOME:-$HOME/.local/share}/mstorage-emulator`
and creates a standard desktop entry under the same XDG data directory's
`applications` folder. Reopening a newer setup file offers an update.
The installer copies and compares the new file before replacing the
installed executable. In Niri or another standalone compositor, open the
desktop entry using an application launcher that reads XDG desktop entries.
Calling the `.run` from a terminal also works without an application launcher.

## Compatibility

| System | Evidence |
| --- | --- |
| CachyOS x86_64, kernel 7.3.6-1-cachyos, glibc 2.44 | Tested the packaged GUI in KDE on Wayland and through XWayland (XCB). Both languages, saved language preference, SSD presets and NAND map checks passed. The host NBD module and tools were found. |
| Ubuntu 22.04.5 userspace, glibc 2.35, SQLite 3.37 | Built and tested the package in an isolated userspace on the CachyOS kernel. Offscreen language, SSD startup and NAND grid checks passed. The non-privileged disk protocol verifiers passed. A native Ubuntu graphical session and kernel integration remain untested. |
| Arch Linux | A clean QEMU/KVM guest ran the portable application and verified NBD, ext4 and RAID 0 against temporary images. See [clean KVM verification](../docs/TESTING.md#clean-vm-verification). |
| Debian 12 | A clean QEMU/KVM guest ran the portable application after installing the graphics libraries, including libxcb-shape0. NBD attachment was not run. See [clean KVM verification](../docs/TESTING.md#clean-vm-verification). |
| Fedora | Current x86_64 releases generally meet the glibc requirement. Check the listed desktop libraries and helper paths. Launch remains untested. |
| Linux Mint 21 or later | The Ubuntu-derived userspace provides the expected baseline. Confirm the graphics libraries on the installed edition. Launch remains untested. |
| openSUSE | Current glibc-based editions are candidates when glibc is 2.35 or later. Check libraries and helper paths on the installed edition. Launch remains untested. |

The shipped ELF files require glibc **2.35** or later. Other CPU architectures,
musl-based distributions and older glibc environments are outside this build's
support. A Linux desktop installation needs a working GPU driver stack or Qt
software rendering, with the appropriate Wayland or X11 libraries. The host
also supplies SQLite 3, libstdc++, libgcc, fontconfig, FreeType, libGL/EGL and
common desktop libraries. On minimal X11 installations, install the host's
XCB and XKB runtime libraries, including libxcb-cursor and libxkbcommon-x11.

NBD attachment uses the host kernel, polkit with an authentication agent,
udev, kmod and util-linux. RAID 0 additionally needs mdadm and kernel MD support.
Creating ext4 requires e2fsprogs. The helper looks for system commands
under `/usr/bin`. Distributions that install required commands only under
`/usr/sbin` can run the GUI and local emulation, while attachment or formatting
may fail. The launcher reports missing tools. See [the test matrix](../docs/TESTING.md) for what was verified on the host and in guests.

## Rebuild

Use a Linux x86_64 build environment with glibc 2.35, GCC 11 or later, Rust 1.85
or later, CMake, Ninja, pkg-config, SQLite development files, patchelf and the
Qt 6.8.3 desktop SDK. Install the Qt Base, Declarative, Wayland, Svg and
Translations archives and the matching ICU 73.2 runtime. Keep host GL/EGL
development libraries available for linking.

Run `cargo vendor --locked dist/vendor` to collect crate notices. Download the
matching Qt module source archives from the Qt 6.8.3 release into
`dist/source-archives`, together with the ICU 73.2 license as
`ICU-73.2-LICENSE.txt`. The output includes these notices and Qt sources.
Set `QT_PREFIX` to the Qt SDK root and run `./packaging/build-portable.sh`.
Use `dist` for generated artifacts and keep it outside Git.

For source development, create a branch from `main`, then use `./build.sh`,
`./run.sh` and `cargo test --locked`. The ext4 unit test uses the fixed
`/usr/bin/mkfs.ext4` path. It passed on CachyOS. It was excluded from the final
Ubuntu userspace test run because that environment supplies `/sbin/mkfs.ext4`.
Keep changes focused and write each commit message in English.

## Release automation

Use `./packaging/release.sh check vVERSION` to validate release metadata
and show the previous tag, source changes and working tree. Update the
versioned build metadata and the changelog heading for a release. The user
guide keeps one version-independent download path.

Use `./packaging/release.sh preflight vVERSION OWNER/REPO` to verify repository
identity, write access and release immutability without changing GitHub.
Run `prepare vVERSION` on a clean `main` in the compatible build environment.
It runs Rust and non-privileged emulator checks, builds the single-file
artifact and verifies its SHA-256. It tests Qt offscreen. Record manual
Wayland, X11 or other platform checks in the test report.

For an authorized release from the same commit, fill in the
[bilingual release notes](release-notes.template.md). Run
`./packaging/release.sh draft vVERSION OWNER/REPO dist/release-notes.md`.
It pushes main and the tag without forcing, creates a draft and verifies
that all three downloaded GitHub assets match the prepared files. Use an
authenticated GitHub CLI. Preserve the repository's configured visibility.

Test the downloaded draft artifact in a clean environment. Complete the
[test report](test-report.template.md), including the exact tag, commit and
artifact SHA-256. Then run
`./packaging/release.sh publish vVERSION OWNER/REPO dist/test-report.md`.
This rechecks the draft, tag, artifact and immutability before publishing.
Keep reports and generated artifacts under `dist/`.

### Contributor automation boundary

The repository has no GitHub Actions workflow. Any future workflow for
untrusted pull requests should use the `pull_request` event, a read-only
token and no release secrets. Avoid checking out or running contributor
code with `pull_request_target` or another privileged event. Keep publishing
in a separate, maintainer-authorized workflow restricted to reviewed commits,
with explicitly scoped write permissions and protected credentials.

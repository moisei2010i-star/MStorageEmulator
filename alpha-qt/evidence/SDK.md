# Official SDK evidence

Qt Online Repository component qt.qt6.683.linux_gcc_64, package
6.8.3-0-202503201345, Linux RHEL 8.10 GCC x86_64, released 2025-03-20.
The local aqtinstall log identifies the same module archives.
Updates.xml and the package installer script identify the target and package.
The official archives include the SPDX records under official/sbom.
The installer script sets up the SDK and is separate from the SDK build recipe.

| Module | SDK SPDX source revision | Release source archive .tag |
| --- | --- | --- |
| Qt Base | c07c2d5a527a644d36e7853d55132ae38921682f | same |
| Qt Declarative | 2ec235a2235a119887683e55787b93f99dc5f12f | cd56f4a2653c4aa84067378da61d39f12c5a4a16 |
| Qt SVG | c75099a75e81df35e7347a65e301bbf1011831a5 | same |
| Qt Translations | 6.8.3, full revision absent | abe01d7de31d311db8bc485d4e7e8d0c30493425 |
| Qt Wayland | 6.8.3, full revision absent | 8ab0d5b4cd2db654eb01eb74c9a8bbf7efc87d94 |

The Qt Project GitHub mirror supplies a source snapshot of the SDK's
Qt Declarative revision. It is included beside the original archive.
The SPDX file records identify both Russian QM catalogs as BSD-3-Clause
under the open licensing option. Their SHA-1 values match the Alpha files.

The installed qconfig.pri, qconfig.h and CMake configuration excerpts
identify GCC 10.3.1, x86_64 LP64, shared release libraries, separate debug
info, RPATH, ICU support and OpenSSL runtime loading. The SPDX records
and sdk-dependencies.tsv distinguish dependency relationships, bundled
targets and SDK-only components. For example Qt Base records bundled
PCRE2 10.45, libpng 1.6.47 and HarfBuzz 10.4.0, alongside system wrappers
for zlib and zstd. The SDK list is broader than the Alpha payload.

Remaining evidence needed: build and install options/scripts sufficient to
rebuild the covered modules, any changes outside the stated source revisions,
and correspondence of Wayland and Translations to the provided archives.
A byte-identical rebuild and copies of general-purpose build tools are not
required. Do not treat the SDK inventory as proof that all SDK targets shipped
in the application. Provide the notices applicable to the shipped subset.

Official URLs:
- https://download.qt.io/online/qtsdkrepository/linux_x64/desktop/qt6_683/qt6_683/Updates.xml
- https://download.qt.io/archive/qt/6.8/6.8.3/submodules/
- https://github.com/qt/qtdeclarative/tree/2ec235a2235a119887683e55787b93f99dc5f12f

## Alpha source correspondence follow-up

All 1,028 paths and SHA-1 values listed by the SDK Wayland source SPDX
match the official 6.8.3 Wayland archive. The Qt Base and Declarative
release archive comparison found differences in .tag and Git metadata.
The full SDK revision snapshot is provided for Declarative.

One per-binary licensing discrepancy remains. The actual Alpha
plugins/wayland-shell-integration/libwl-shell-plugin.so identifies
QWaylandWlShellIntegrationPlugin. The exact SDK SPDX entry for that
file and target lists commercial or GPL-3.0-only. The corresponding
src/plugins/shellintegration/wl-shell/main.cpp has an explicit LGPL
option. The aggregate target terms must be resolved from its complete
inputs or clarified by Qt before relying on LGPL for this SDK binary.
The other client buffer integrations are distinct from the similarly
named GPL compositor targets.

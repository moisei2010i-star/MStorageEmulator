# Qt 6.8.3 wl-shell plugin license

For the Alpha distribution we use the LGPL-3.0 option for
`libwl-shell-plugin.so`. The shipped and official SDK binaries have
the same ELF Build ID, `c7956687c80778dc7654e801a7773c6a649b570f`.
The SDK file's SHA-1 matches the SDK SPDX record. Alpha packaging
changes the ELF library search path.

The SDK SPDX record names `QWaylandWlShellIntegrationPlugin` and
identifies `src/plugins/shellintegration/wl-shell/main.cpp` as its
source. The [target and source](https://code.qt.io/cgit/qt/qtwayland.git/tree/src/plugins/shellintegration/wl-shell?h=v6.8.3)
show an explicit LGPL-3.0 option in that source and in the files of
the linked `WlShellIntegrationPrivate` implementation, for which
CMake also sets `QT_COMMERCIAL_OR_LGPL3`. Its Wayland protocol XML
carries a permissive copyright notice.

The plugin target omits `QT_LICENSE_ID`. The
[Qt Wayland CMake default](https://code.qt.io/cgit/qt/qtwayland.git/tree/src/CMakeLists.txt?h=v6.8.3)
is `QT_COMMERCIAL_OR_GPL3`. The
[Qt Base SPDX generator](https://code.qt.io/cgit/qt/qtbase.git/tree/cmake/QtPublicSbomQtEntityHelpers.cmake?h=v6.8.3)
uses that default for modules and plugins without an override. This
explains the SDK SPDX record. The LGPL grant used here is the one
expressly provided in the corresponding source. The upstream SPDX
record is retained in the source companion.

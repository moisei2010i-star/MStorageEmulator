# Build and install compatible Qt libraries

Use an x86_64 Linux development environment with GCC (the SDK used 10.3.1),
CMake, Ninja, Python, pkg-config, and development packages for ICU, OpenSSL,
zlib, zstd, XCB/X11, EGL/OpenGL, Wayland and wayland-protocols. The SDK
feature settings and dependency versions are recorded in evidence/SDK.md
and evidence/official. Keep the Qt components on one compatible build.

Extract Qt Base, SVG and Wayland from sources/qt. For Qt Declarative use
qtdeclarative-sdk-2ec235a.tar.gz. Use separate build directories. Set
PREFIX to an absolute writable install directory and SOURCE to the absolute
directory containing the extracted sources.

```sh
mkdir -p build-qtbase
cd build-qtbase
"$SOURCE/qtbase-everywhere-src-6.8.3/configure" -prefix "$PREFIX" \
  -opensource -confirm-license -release -shared -nomake tests -nomake examples \
  -xcb -opengl desktop -icu -openssl-runtime -qt-pcre -qt-libpng -qt-harfbuzz
cmake --build . --parallel
cmake --install .
cd ..

for module in qtdeclarative-2ec235a2235a119887683e55787b93f99dc5f12f \
              qtsvg-everywhere-src-6.8.3 qtwayland-everywhere-src-6.8.3; do
  mkdir -p "build-$module"
  (
    cd "build-$module"
    "$PREFIX/bin/qt-configure-module" "$SOURCE/$module"
    cmake --build . --parallel
    cmake --install .
  ) || exit
done
```

Check the configure summaries for XCB, EGL, Wayland client and the Qt Quick
features required by the replacement. Use compatible plugins from the
same build where the Qt private ABI is involved. Follow REPLACE-QT.md for
deployment into an extracted Alpha. These commands describe a compatible
build starting point and have not been run as part of this source release.
The two original BSD-licensed translation catalogs can be reused.

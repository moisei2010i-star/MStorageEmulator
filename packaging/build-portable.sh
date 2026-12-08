#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
project_dir=$PWD
version=$(sed -n 's/^version = "\([0-9][^"]*\)"$/\1/p' Cargo.toml)
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || exit 2
qt_prefix=${QT_PREFIX:?Set QT_PREFIX to the Qt 6.8.3 desktop SDK directory}
crate_notices=${MSTORAGE_VENDOR_DIR:-$project_dir/dist/vendor}
qt_sources=${MSTORAGE_QT_SOURCES:-$project_dir/dist/source-archives}
output=${MSTORAGE_OUTPUT_DIR:-$project_dir/dist}
cargo_target="$output/cargo"
mkdir -p "$output"
output=$(realpath "$output")
staging=$(mktemp -d "$output/package.XXXXXXXX")
trap 'rm -rf -- "$staging"' EXIT
app="$staging/app"
mkdir -p "$app"/{bin,lib,libexec,plugins/platforms,qml,translations,notices/rust,notices/qt,sources/qt}

CARGO_TARGET_DIR="$cargo_target" cargo build --release --locked "$@"
cmake -S . -B "$output/cmake" -G Ninja -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_PREFIX_PATH="$qt_prefix" -DMSL_RUST_PROFILE=release \
    -DMSTORAGE_RUST_TARGET="$cargo_target" -DMSTORAGE_PORTABLE=ON
cmake --build "$output/cmake" --parallel 4
install -m 755 "$output/cmake/MStorageEmulator" "$app/bin/"
install -m 755 "$cargo_target/release/mstorage-helper" "$app/libexec/"
install -m 755 "$cargo_target/release/libmstorage_emulator.so" "$app/lib/"

# Bundle the QML modules the two workspaces import, including their nested controls.
for module in QtQuick QtQml; do
    cp -a "$qt_prefix/qml/$module" "$app/qml/"
done
rm -rf -- "$app/qml/QtQuick/Scene2D" "$app/qml/QtQuick/Scene3D"
for plugin in libqxcb.so libqoffscreen.so libqwayland-egl.so libqwayland-generic.so libqwayland.so; do
    if [[ -f "$qt_prefix/plugins/platforms/$plugin" ]]; then
        install -m 755 "$qt_prefix/plugins/platforms/$plugin" "$app/plugins/platforms/"
    fi
done
for group in xcbglintegrations wayland-decoration-client wayland-graphics-integration-client wayland-shell-integration; do
    if [[ -d "$qt_prefix/plugins/$group" ]]; then
        cp -a "$qt_prefix/plugins/$group" "$app/plugins/"
    fi
done
cp "$qt_prefix/translations/"{qtbase,qtdeclarative}_ru.qm "$app/translations/"
cat > "$app/bin/qt.conf" <<'CONFIG'
[Paths]
Prefix=..
Libraries=lib
Plugins=plugins
QmlImports=qml
Translations=translations
CONFIG

# Pick up the Qt libraries needed by the executable, QML modules and platform plugins.
# The graphics driver and common Linux desktop libraries stay with the host.
while IFS= read -r -d '' binary; do
    while read -r soname; do
        [[ -n $soname ]] || continue
        if [[ ! -e "$app/lib/$soname" ]]; then
            cp -L "$qt_prefix/lib/$soname" "$app/lib/$soname"
        fi
    done < <(LD_LIBRARY_PATH="$qt_prefix/lib:$app/lib" ldd "$binary" |
        awk '/lib(Qt6|icu)/ && $2 == "=>" { print $1 }' |
        while read -r library; do
            [[ ! -f "$qt_prefix/lib/$library" ]] || printf '%s\n' "$library"
        done)
done < <(find "$app/bin" "$app/lib" "$app/plugins" "$app/qml" -type f \( -name '*.so*' -o -name MStorageEmulator \) -print0)
if [[ -n $(find "$app/qml" "$app/plugins" -xtype l -print -quit) ]]; then
    echo "The bundle contains a broken runtime link." >&2
    exit 1
fi

while IFS= read -r -d '' binary; do
    relative=$(realpath --relative-to="$(dirname "$binary")" "$app/lib")
    patchelf --force-rpath --set-rpath "\$ORIGIN/$relative" "$binary"
done < <(find "$app/bin" "$app/lib" "$app/plugins" "$app/qml" -type f \( -name '*.so*' -o -name MStorageEmulator \) -print0)

# Keep the release sources and license notices for the bundled Qt build.
for module in qtbase qtdeclarative qttranslations qtwayland qtsvg; do
    archive="$qt_sources/$module-everywhere-src-6.8.3.tar.xz"
    cp "$archive" "$app/sources/qt/"
    tar -xf "$archive" -C "$app/notices/qt" --wildcards '*/LICENSES/*'
done
while IFS= read -r -d '' notice; do
    relative=${notice#"$crate_notices/"}
    install -D -m 644 "$notice" "$app/notices/rust/$relative"
done < <(find "$crate_notices" -type f \( -iname 'license*' -o -iname 'copying*' -o -iname 'notice*' -o -iname 'copyright*' \) -print0)
install -m 644 "$qt_sources/ICU-73.2-LICENSE.txt" "$app/notices/qt/"
cp packaging/THIRD-PARTY.txt "$app/"
cat packaging/launcher.sh > "$staging/launcher.sh"
payload_line=$(($(wc -l < "$staging/launcher.sh") + 1))
sed -i "s/@MSTORAGE_PAYLOAD_LINE@/$payload_line/" "$staging/launcher.sh"
file=MStorageEmulator-v${version}-linux-x86_64.run
cat "$staging/launcher.sh" > "$staging/$file"
tar -C "$app" -czf - . >> "$staging/$file"
install -m 755 "$staging/$file" "$output/$file"
(cd "$output" && sha256sum "$file" > "$file.sha256")
printf '%s\n' "$output/$file"

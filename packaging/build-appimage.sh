#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml)
out=$(realpath -m "${MSTORAGE_OUTPUT_DIR:-dist/releases/v$version}")
run="$out/MStorageEmulator-v$version-linux-x86_64.run"
name="MStorageEmulator-$version-linux-x86_64.AppImage"
[[ $(cat "$out/source-commit") == "$(git rev-parse HEAD)" ]]
(cd "$out" && sha256sum -c "${run##*/}.sha256")
tmp=$(mktemp -d "$out/.image.XXXXXXXX")
trap 'rm -rf -- "$tmp"' EXIT
app="$tmp/AppDir"
"$run" --extract "$app"
runtime=${APPIMAGE_RUNTIME:-$tmp/runtime}
if [[ -z ${APPIMAGE_RUNTIME:-} ]]; then
    curl -fsSL https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64 -o "$runtime"
fi
# type2-runtime fedfad5. Reject a changed continuous build until reviewed.
echo "617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46  $runtime" | sha256sum -c -
cp packaging/AppImage-runtime-LICENSE LICENSE "$app/notices/"
cat > "$app/AppRun" <<'EOF'
#!/bin/sh
set -eu
unset QT_PLUGIN_PATH QT_QPA_PLATFORM_PLUGIN_PATH QML_IMPORT_PATH QML2_IMPORT_PATH QT_QPA_PLATFORMTHEME QT_STYLE_OVERRIDE
export MSTORAGE_APPIMAGE=1
exec "${APPDIR:-$(dirname "$0")}/bin/MStorageEmulator" "$@"
EOF
chmod 755 "$app/AppRun"
cat > "$app/MStorageEmulator.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=MStorageEmulator
Exec=AppRun
Icon=MStorageEmulator
Categories=Utility;
Terminal=false
EOF
cp packaging/MStorageEmulator.svg "$app/"
ln -s MStorageEmulator.svg "$app/.DirIcon"
cp "$runtime" "$tmp/$name"
mksquashfs "$app" "$tmp/$name" -noappend -all-root -comp gzip -no-progress -offset "$(stat -c %s "$runtime")"
chmod 755 "$tmp/$name"
"$tmp/$name" --appimage-offset
tar -C "$app" -czf "$tmp/LICENSES.tar.gz" notices THIRD-PARTY.txt
mv "$tmp/$name" "$tmp/LICENSES.tar.gz" "$out/"
(cd "$out" && sha256sum "$name" > SHA256SUMS)

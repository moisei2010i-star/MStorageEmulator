#!/bin/bash
set -euo pipefail

app_name=MStorageEmulator
if [[ $(uname -sm) != "Linux x86_64" ]]; then
    echo "$app_name requires Linux x86_64." >&2
    exit 1
fi

if [[ $(getconf GNU_LIBC_VERSION 2>/dev/null || true) != glibc\ * ]]; then
    echo "$app_name requires a glibc-based Linux distribution." >&2
    exit 1
fi

for utility in tail tar gzip mktemp ldd readlink; do
    command -v "$utility" >/dev/null || { echo "Missing utility: $utility" >&2; exit 1; }
done

app_dir=$(mktemp -d "${MSTORAGE_RUNTIME_DIR:-${TMPDIR:-/tmp}}/mstorage.XXXXXXXX")
trap 'rm -rf -- "$app_dir"' EXIT
self=$(readlink -f -- "$0")
payload=@MSTORAGE_PAYLOAD_LINE@
tail -n +"$payload" "$self" | tar -xzf - -C "$app_dir"

if [[ ${1:-} == --third-party-notices ]]; then
    cat "$app_dir/THIRD-PARTY.txt"
    exit
fi
if [[ ${1:-} == --extract ]]; then
    destination=${2:?Usage: --extract NEW_DIRECTORY}
    mkdir -- "$destination"
    cp -a -- "$app_dir/." "$destination/"
    exit
fi

unset QT_PLUGIN_PATH QT_QPA_PLATFORM_PLUGIN_PATH QML_IMPORT_PATH QML2_IMPORT_PATH
check_libraries() {
    local dependencies
    if ! dependencies=$(ldd "$1" 2>&1) || [[ $dependencies == *"not found"* ]]; then
        printf 'Missing or incompatible host libraries for %s:\n%s\n' "${1##*/}" "$dependencies" >&2
        exit 1
    fi
}

check_libraries "$app_dir/bin/MStorageEmulator"
case "${QT_QPA_PLATFORM:-${XDG_SESSION_TYPE:-}}" in
    x11|xcb) check_libraries "$app_dir/plugins/platforms/libqxcb.so" ;;
    wayland*)
        if [[ -f "$app_dir/plugins/platforms/libqwayland.so" ]]; then
            check_libraries "$app_dir/plugins/platforms/libqwayland.so"
        else
            check_libraries "$app_dir/plugins/platforms/libqwayland-generic.so"
        fi
        ;;
esac

data_home=${XDG_DATA_HOME:-"$HOME/.local/share"}
[[ $data_home == /* ]] || data_home="$HOME/.local/share"
install_dir="$data_home/mstorage-emulator"
installed="$install_dir/MStorageEmulator.run"
desktop="$data_home/applications/MStorageEmulator.desktop"

install_package() (
    set -e
    local candidate= shortcut= exec_path=$installed
    trap '[[ -z $candidate ]] || rm -f -- "$candidate"; [[ -z $shortcut ]] || rm -f -- "$shortcut"' EXIT
    mkdir -p -- "$install_dir" "${desktop%/*}" || exit
    if [[ -e $desktop || -L $desktop ]]; then
        if ! grep -Fxq 'X-MStorageEmulator-Managed=true' "$desktop"; then
            printf 'Existing desktop entry: %s\n' "$desktop" >&2
            exit 1
        fi
    fi
    if [[ $exec_path == *[[:cntrl:]]* ]]; then
        printf 'Unsupported control character in install path: %q\n' "$exec_path" >&2
        exit 1
    fi
    # Escape an Exec argument, then escape backslashes for the desktop entry.
    exec_path=${exec_path//\\/\\\\}
    exec_path=${exec_path//\"/\\\"}
    exec_path=${exec_path//\$/\\\$}
    exec_path=${exec_path//\`/\\\`}
    exec_path=${exec_path//%/%%}
    exec_path=${exec_path//\\/\\\\}
    shortcut=$(mktemp -- "${desktop}.XXXXXXXX") || exit
    cat > "$shortcut" <<EOF || exit
[Desktop Entry]
Type=Application
Name=MStorageEmulator
Exec="$exec_path" --portable
Icon=drive-harddisk
Terminal=false
Categories=Utility;
X-MStorageEmulator-Managed=true
EOF
    chmod 644 -- "$shortcut" || exit
    if [[ $self != "$installed" ]]; then
        candidate=$(mktemp -- "$install_dir/.application.XXXXXXXX") || exit
        install -m 755 -- "$self" "$candidate" || exit
        cmp -- "$self" "$candidate" || exit
        mv -fT -- "$candidate" "$installed" || exit
        candidate=
    fi
    mv -fT -- "$shortcut" "$desktop" || exit
    shortcut=
)

use_portable_data() {
    local directory
    directory=$(realpath -m -- "$1") || return
    mkdir -p -- "$directory/data" "$directory/config" "$directory/cache" || return
    export XDG_DATA_HOME="$directory/data" XDG_CONFIG_HOME="$directory/config"
    export XDG_CACHE_HOME="$directory/cache"
}

show_setup=false
if [[ ${1:-} == --setup ]]; then
    show_setup=true
    shift
elif [[ $# == 0 && ! -t 0 && ( -n ${WAYLAND_DISPLAY:-} || -n ${DISPLAY:-} ) ]]; then
    show_setup=true
fi

if $show_setup; then
    if [[ -f $installed ]]; then export MSTORAGE_PACKAGE_INSTALLED=1; fi
    choice=0
    "$app_dir/bin/MStorageEmulator" --package-menu || choice=$?
    case $choice in
        20|21|22) package_language=en ;;
        30|31|32) package_language=ru; choice=$((choice - 10)) ;;
        *) exit "$choice" ;;
    esac
    set -- --language "$package_language" "$@"
    case $choice in
        20) ;;
        21)
            if ! (install_package) 2>"$app_dir/install-error"; then
                MSTORAGE_PACKAGE_ERROR=$(cat "$app_dir/install-error") \
                    "$app_dir/bin/MStorageEmulator" --package-menu "$@"
                exit 1
            fi ;;
        22)
            if ! use_portable_data "${self%/*}/MStorageEmulator-data"; then
                MSTORAGE_PACKAGE_ERROR="${self%/*}/MStorageEmulator-data" \
                    "$app_dir/bin/MStorageEmulator" --package-menu "$@"
                exit 1
            fi ;;
        *) exit "$choice" ;;
    esac
elif [[ ${1:-} == --install ]]; then
    install_package
    exit
elif [[ ${1:-} == --portable-data ]]; then
    use_portable_data "${2:?Usage: --portable-data DIRECTORY [APP OPTIONS]}"
    shift 2
elif [[ ${1:-} == --portable ]]; then
    shift
fi

missing_nbd=()
if ! command -v pkexec >/dev/null; then
    missing_nbd+=(pkexec)
fi
for utility in modprobe udevadm blkid mount umount; do
    if [[ ! -x /usr/bin/$utility ]]; then
        missing_nbd+=("/usr/bin/$utility")
    fi
done
if (( ${#missing_nbd[@]} > 0 )); then
    printf 'Optional NBD attachment tools missing at expected locations: %s\n' "${missing_nbd[*]}" >&2
fi
for utility in mdadm mkfs.ext4; do
    if [[ ! -x /usr/bin/$utility ]]; then
        printf 'Optional RAID or ext4 tool missing at expected location: /usr/bin/%s\n' "$utility" >&2
    fi
done
if command -v modinfo >/dev/null && [[ ! -d /sys/module/nbd ]] &&
   ! modinfo -F filename nbd >/dev/null 2>&1; then
    echo 'Optional Linux NBD kernel support was not detected.' >&2
fi

status=0
"$app_dir/bin/MStorageEmulator" "$@" || status=$?
exit "$status"

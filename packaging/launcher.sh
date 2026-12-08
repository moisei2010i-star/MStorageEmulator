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
status=0
"$app_dir/bin/MStorageEmulator" "$@" || status=$?
exit "$status"

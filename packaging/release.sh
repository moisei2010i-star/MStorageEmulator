#!/usr/bin/env bash
set -euo pipefail

usage() {
    cat <<'HELP'
Usage: packaging/release.sh check vVERSION
       packaging/release.sh prepare vVERSION
       packaging/release.sh publish vVERSION OWNER/REPO BILINGUAL_NOTES.md
HELP
}
fail() { printf '%s\n' "$*" >&2; exit 1; }

case "${1:-}" in -h|--help) usage; exit 0 ;; esac
action=${1:-}
tag=${2:-}
case "$action" in
    check|prepare) [[ $# == 2 ]] || { usage >&2; exit 2; } ;;
    publish) [[ $# == 4 ]] || { usage >&2; exit 2; } ;;
    *) usage >&2; exit 2 ;;
esac
[[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+([.-][0-9A-Za-z]+)*)?$ ]] ||
    fail "Expected a version tag such as v0.5.1-alpha."
cd "$(dirname "$0")/.."
root=$PWD
version=${tag#v}
commit=$(git rev-parse --verify HEAD)
current=$(sed -n 's/^version = "\([^"]*\)"$/\1/p' Cargo.toml)
[[ $current == "$version" ]] || fail "Cargo version is $current, expected $version."
grep -Fq "project(MStorageEmulator VERSION ${version%%-*} LANGUAGES" CMakeLists.txt ||
    fail "CMake version does not match $tag."
grep -Fq "setApplicationVersion(\"$version\")" gui/main.cpp ||
    fail "Application version does not match $tag."
for document in CHANGELOG.md README.md README.ru.md; do
    grep -Fq "$version" "$document" || fail "Update the version in $document."
done

previous=$(git describe --tags --abbrev=0 --match 'v[0-9]*' --exclude "$tag" HEAD 2>/dev/null || :)
printf 'Release %s at %s\nPrevious reachable version tag: %s\n' "$tag" "$commit" "${previous:-none}"
if [[ -n $previous ]]; then
    git log --oneline "$previous..HEAD"
    git diff --stat "$previous" HEAD
else
    git log --oneline HEAD
    git diff-tree --root --stat --no-commit-id HEAD
fi
git status --short
[[ $action != check ]] || exit 0

[[ $(git branch --show-current) == main ]] || fail "Release from main."
[[ -z $(git status --porcelain) ]] || fail "Commit the reviewed changes before releasing."
artifact=MStorageEmulator-$tag-linux-x86_64.run
release_dir="$root/dist/releases/$tag"

if [[ $action == prepare ]]; then
    [[ ! -e $release_dir ]] || fail "A prepared release already exists at $release_dir."
    mkdir -p "$root/dist/releases"
    output=$(mktemp -d "$root/dist/releases/.prepare.XXXXXXXX")
    test_home=$(mktemp -d /tmp/mstorage-test.XXXXXXXX)
    trap 'rm -rf -- "$test_home"' EXIT
    mkdir -m 700 "$test_home/run"
    export XDG_RUNTIME_DIR="$test_home/run"
    export XDG_CONFIG_HOME="$test_home/config"
    export XDG_DATA_HOME="$test_home/data"
    export QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software
    export CARGO_TARGET_DIR="$output/cargo"
    if [[ -x /usr/bin/mkfs.ext4 ]]; then
        cargo test --locked
    else
        printf '%s\n' 'Skipping ext4_bitmap_matches_free_count: /usr/bin/mkfs.ext4 is unavailable.' >&2
        cargo test --locked -- --skip ext4_bitmap_matches_free_count
    fi
    MSTORAGE_OUTPUT_DIR="$output" ./packaging/build-portable.sh
    (cd "$output" && sha256sum -c "$artifact.sha256")
    (
        cd "$test_home"
        "$output/$artifact" --language en --language-check
        "$output/$artifact" --language ru --ssd --smoke
        "$output/$artifact" --language en --ssd-grid-check
    )
    "$output/cargo/release/mstorage-hdd-verify"
    "$output/cargo/release/mstorage-hdd-verify" --creation-failure-check
    "$output/cargo/release/mstorage-ssd-verify"
    printf '%s\n' "$commit" > "$output/source-commit"
    # Move only the verified release files. Build objects stay outside Git.
    mkdir "$release_dir"
    mv "$output/$artifact" "$output/$artifact.sha256" "$output/source-commit" "$release_dir/"
    printf 'Verified artifacts: %s\n' "$release_dir"
    exit 0
fi

repo=$3
notes=$4
[[ $repo == moisei2010i-star/MStorageEmulator ]] ||
    fail "Select moisei2010i-star/MStorageEmulator."
check_repository() {
    local actual
    actual=$(gh repo view "$repo" --json nameWithOwner,url,visibility \
        --jq '[.nameWithOwner, .url, .visibility] | @tsv')
    [[ $actual == "$repo"$'\t'"https://github.com/$repo"$'\t'PRIVATE ]] ||
        fail "GitHub did not confirm the expected repository name, URL and private visibility."
}
check_repository
[[ -s $notes ]] && grep -Fxq '## English' "$notes" && grep -Fxq '## Русский' "$notes" ||
    fail "Provide completed release notes with English and Russian headings."
if grep -Eq '<(VERSION|PREVIOUS_TAG|features|подтверждённые)' "$notes"; then
    fail "Replace the remaining release-note placeholders."
fi
[[ -f $release_dir/source-commit && $(cat "$release_dir/source-commit") == "$commit" ]] ||
    fail "Prepare and test an artifact from the current commit first."
(cd "$release_dir" && sha256sum -c "$artifact.sha256")
origin_url=$(git remote get-url origin)
case "$origin_url" in
    "https://github.com/$repo"|"https://github.com/$repo.git"|"git@github.com:$repo.git") ;;
    *) fail "Git origin does not match $repo." ;;
esac
if gh release view "$tag" --repo "$repo" >/dev/null 2>&1; then
    fail "$tag already has a GitHub release."
fi
if git show-ref --verify --quiet "refs/tags/$tag"; then
    [[ $(git rev-parse "$tag^{commit}") == "$commit" ]] ||
        fail "$tag already points to another commit."
else
    git tag -a "$tag" -m "MStorageEmulator $tag"
fi

git -c credential.helper= -c 'credential.helper=!gh auth git-credential' \
    push --atomic origin refs/heads/main:refs/heads/main "refs/tags/$tag:refs/tags/$tag"
release_flags=()
if [[ $version == *-* ]]; then release_flags+=(--prerelease); fi
gh release create "$tag" --repo "$repo" --draft --verify-tag "${release_flags[@]}" \
    --title "MStorageEmulator $tag" --notes-file "$notes" \
    "$release_dir/$artifact" "$release_dir/$artifact.sha256"
[[ $(gh release view "$tag" --repo "$repo" --json isDraft --jq .isDraft) == true ]] ||
    fail "Expected a draft release."
remote_assets=$(gh release view "$tag" --repo "$repo" --json assets \
    --jq '.assets | map(.name) | sort | join("\n")')
[[ $remote_assets == $(printf '%s\n' "$artifact" "$artifact.sha256" | sort) ]] ||
    fail "The draft asset list differs from the two expected files."
download=$(mktemp -d)
trap 'rm -rf -- "$download"' EXIT
gh release download "$tag" --repo "$repo" --dir "$download" \
    --pattern "$artifact" --pattern "$artifact.sha256"
cmp "$release_dir/$artifact.sha256" "$download/$artifact.sha256"
cmp "$release_dir/$artifact" "$download/$artifact"
(cd "$download" && sha256sum -c "$artifact.sha256")
check_repository
gh release edit "$tag" --repo "$repo" --draft=false
gh release view "$tag" --repo "$repo" --json url,isDraft,isPrerelease,tagName,assets

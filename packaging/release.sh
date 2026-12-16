#!/usr/bin/env bash
set -euo pipefail

usage() {
    cat <<'HELP'
Usage: packaging/release.sh check vVERSION
       packaging/release.sh prepare vVERSION
       packaging/release.sh preflight vVERSION OWNER/REPO
       packaging/release.sh draft vVERSION OWNER/REPO BILINGUAL_NOTES.md
       packaging/release.sh publish vVERSION OWNER/REPO CLEAN_TEST_REPORT.md
HELP
}
fail() { printf '%s\n' "$*" >&2; exit 1; }

case "${1:-}" in -h|--help) usage; exit 0 ;; esac
action=${1:-}
tag=${2:-}
case "$action" in
    check|prepare) [[ $# == 2 ]] || { usage >&2; exit 2; } ;;
    preflight) [[ $# == 3 ]] || { usage >&2; exit 2; } ;;
    draft|publish) [[ $# == 4 ]] || { usage >&2; exit 2; } ;;
    *) usage >&2; exit 2 ;;
esac
[[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+([.-][0-9A-Za-z]+)*)?$ ]] ||
    fail "Expected vMAJOR.MINOR.PATCH with an optional prerelease suffix."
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
grep -Fxq -e "## $version" -e "## $tag" CHANGELOG.md ||
    fail "Add a changelog heading for $tag."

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

if [[ $action != preflight ]]; then
    [[ $(git branch --show-current) == main ]] || fail "Release from main."
    [[ -z $(git status --porcelain) ]] || fail "Commit the reviewed changes before releasing."
fi
installer=MStorageEmulator-$tag-linux-x86_64.run
artifact=MStorageEmulator-$version-linux-x86_64.AppImage
assets=("$artifact" SHA256SUMS LICENSES.tar.gz)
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
    (cd "$output" && sha256sum -c "$installer.sha256")
    (
        cd "$test_home"
        "$output/$installer" --language en --language-check
        "$output/$installer" --language ru --ssd --smoke
        "$output/$installer" --language en --ssd-grid-check
    )
    "$output/cargo/release/mstorage-hdd-verify"
    "$output/cargo/release/mstorage-hdd-verify" --creation-failure-check
    "$output/cargo/release/mstorage-ssd-verify"
    printf '%s\n' "$commit" > "$output/source-commit"
    # Move only the verified release files. Build objects stay outside Git.
    mkdir "$release_dir"
    mv "$output/$installer" "$output/$installer.sha256" "$output/source-commit" "$release_dir/"
    printf 'Verified artifacts: %s\n' "$release_dir"
    exit 0
fi

repo=$3
[[ $repo == moisei2010i-star/MStorageEmulator ]] ||
    fail "Select moisei2010i-star/MStorageEmulator."
repo_url="https://github.com/$repo"
origin_url=$(git remote get-url origin)
case "$origin_url" in
    "$repo_url"|"$repo_url.git"|"git@github.com:$repo.git") ;;
    *) fail "Git origin does not match $repo." ;;
esac
check_repository() {
    local actual permission
    actual=$(gh repo view "$repo" --json nameWithOwner,url,viewerPermission \
        --jq '[.nameWithOwner, .url, .viewerPermission] | @tsv')
    permission=${actual##*$'\t'}
    [[ $actual == "$repo"$'\t'"$repo_url"$'\t'"$permission" ]] ||
        fail "GitHub did not confirm the expected repository name and URL."
    case "$permission" in
        ADMIN|MAINTAIN|WRITE) ;;
        *) fail "GitHub did not confirm write access." ;;
    esac
    [[ $(gh api "repos/$repo/immutable-releases" --jq .enabled) == true ]] ||
        fail "Enable release immutability before publishing."
}
check_repository
if [[ $action == preflight ]]; then
    printf 'Read-only preflight passed for %s. No tag, draft or release written.\n' "$repo_url"
    exit 0
fi

verify_checksum() {
    local directory=$1 digest
    digest=$(sha256sum -- "$directory/$artifact")
    [[ $(cat "$directory/SHA256SUMS") == "${digest%% *}  $artifact" ]] ||
        fail "Checksum or checksum filename mismatch for $artifact."
}
[[ -f $release_dir/source-commit && $(cat "$release_dir/source-commit") == "$commit" ]] ||
    fail "Prepare and test an artifact from the current commit first."
verify_checksum "$release_dir"

expected_prerelease=false
release_flags=()
if [[ $version == *-* ]] || grep -Fq "Alpha development status" README.md; then
    expected_prerelease=true
    release_flags+=(--prerelease)
fi
verify_draft() {
    local state remote_assets download
    state=$(gh release view "$tag" --repo "$repo" --json isDraft,isPrerelease,tagName \
        --jq '[.tagName, .isDraft, .isPrerelease] | @tsv')
    [[ $state == "$tag"$'\t'true$'\t'"$expected_prerelease" ]] ||
        fail "Expected an unpublished draft with the release's prerelease status."
    [[ $(gh api "repos/$repo/commits/$tag" --jq .sha) == "$commit" ]] ||
        fail "The remote tag does not resolve to the prepared commit."
    remote_assets=$(gh release view "$tag" --repo "$repo" --json assets \
        --jq '.assets | map(.name) | sort | join("\n")')
    [[ $remote_assets == $(printf '%s\n' "${assets[@]}" | sort) ]] ||
        fail "The draft asset list differs from the expected files."
    download=$(mktemp -d)
    trap "rm -rf -- $(printf '%q' "$download")" EXIT
    gh release download "$tag" --repo "$repo" --dir "$download" \
        --pattern "$artifact" --pattern SHA256SUMS --pattern LICENSES.tar.gz
    cmp "$release_dir/LICENSES.tar.gz" "$download/LICENSES.tar.gz"
    cmp "$release_dir/SHA256SUMS" "$download/SHA256SUMS"
    cmp "$release_dir/$artifact" "$download/$artifact"
    verify_checksum "$download"
    rm -rf -- "$download"
    trap - EXIT
}

if [[ $action == draft ]]; then
    notes=$4
    [[ -s $notes ]] && grep -Fxq '## English' "$notes" && grep -Fxq '## Русский' "$notes" ||
        fail "Provide completed release notes with English and Russian headings."
    if grep -Eq '<(VERSION|PREVIOUS_TAG|features|подтверждённые)' "$notes"; then
        fail "Replace the remaining release-note placeholders."
    fi
    if gh release view "$tag" --repo "$repo" >/dev/null 2>&1; then
        fail "$tag already has a GitHub release or draft."
    fi
    if git show-ref --verify --quiet "refs/tags/$tag"; then
        [[ $(git rev-parse "$tag^{commit}") == "$commit" ]] ||
            fail "$tag already points to another commit."
    else
        git tag -a "$tag" -m "MStorageEmulator $tag"
    fi
    GIT_TERMINAL_PROMPT=0 git -c credential.helper= -c 'credential.helper=!gh auth git-credential' \
        push --atomic "$repo_url.git" refs/heads/main:refs/heads/main "refs/tags/$tag:refs/tags/$tag"
    gh release create "$tag" --repo "$repo" --draft --verify-tag "${release_flags[@]}" \
        --title "MStorageEmulator $tag" --notes-file "$notes" \
        "${assets[@]/#/$release_dir/}"
    verify_draft
    printf '%s\n' 'Draft verified. Test the downloaded artifact in a clean environment before publishing.'
    exit 0
fi

report=$4
checksum=$(sha256sum -- "$release_dir/$artifact")
[[ -s $report ]] && grep -Fq "$tag" "$report" && grep -Fq "$commit" "$report" &&
    grep -Fq "${checksum%% *}" "$report" ||
    fail "Provide the completed clean-environment report with the tag, source commit and artifact SHA-256."
verify_draft
check_repository
gh release edit "$tag" --repo "$repo" --draft=false
[[ $(gh release view "$tag" --repo "$repo" --json isDraft,isImmutable,isPrerelease \
    --jq '[.isDraft, .isImmutable, .isPrerelease] | @tsv') == false$'\t'true$'\t'"$expected_prerelease" ]] ||
    fail "GitHub did not report the expected published immutable state."
gh release view "$tag" --repo "$repo" --json url,isImmutable,isPrerelease,tagName,assets

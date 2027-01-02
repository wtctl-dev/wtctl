#!/usr/bin/env bash
# Makes a draft of a release from the files that a run of the workflow `Release` has built:
#
#   release/draft.sh <ID of the run>
#
# Only maintainers see a draft. GitHub creates the tag when it is published, on the commit
# that was built.
set -euo pipefail

fail() {
  echo "error: $1" >&2
  exit 1
}

run="${1:-}"
[ -n "$run" ] || fail "name the ID of a run, as \`gh run list --workflow release.yml\` shows it"
cd "$(dirname "$0")/.."

built="$(gh run view "$run" --json workflowName,headBranch,status,conclusion,headSha \
  --jq '[.workflowName, .headBranch, .status, .conclusion, .headSha] | join("|")')"
IFS='|' read -r workflow branch status conclusion commit <<<"$built"
[ "$workflow" = Release ] || fail "run $run is one of the workflow $workflow, and not of Release"
[ "$branch" = main ] || fail "run $run has built the branch $branch, and releases are made from main"
[ "$status" = completed ] || fail "run $run has not ended yet"
[ "$conclusion" = success ] || fail "run $run has not passed: $conclusion"

git fetch --quiet origin main
version="$(git show "$commit:Cargo.toml" |
  sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"$/\1/p')"
[ -n "$version" ] || fail "Cargo.toml has no version in the commit $commit"
tag="v$version"
existing="$(git ls-remote --tags origin "refs/tags/$tag")"
[ -z "$existing" ] || fail "$tag is released already; bump the version, and build again"
drafts="$(gh release list --limit 100 --json tagName --jq '.[].tagName')"
if grep -qxF "$tag" <<<"$drafts"; then fail "there is a draft of $tag already; delete it first"; fi

files="$(mktemp -d)"
trap 'rm -rf "$files"' EXIT
gh run download "$run" --name release --dir "$files"
if command -v sha256sum >/dev/null; then sums=(sha256sum); else sums=(shasum -a 256); fi
(cd "$files" && "${sums[@]}" --check SHA256SUMS)

# The install script passes over a pre-release, such as v0.2.0-rc.1.
case "$version" in *-*) prerelease=true ;; *) prerelease=false ;; esac
gh release create "$tag" --draft --prerelease="$prerelease" --target "$commit" \
  --title "$tag" --generate-notes "$files"/*
echo "This is a draft of $tag, from the commit $commit. Edit its notes, and publish it."

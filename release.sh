#!/bin/sh
# Release a new version of tsym.
#
# Sets the version in compiler/Cargo.toml (and Cargo.lock), runs cargo test,
# commits the change to main as "compiler: release v<version>", tags it
# v<version>, and, once you confirm, pushes main and the tag to origin.
# Pushing the tag starts .github/workflows/release.yml, which builds tsym
# for each platform and publishes the GitHub Release that install.sh
# downloads.
#
# Usage: ./release.sh <version>      e.g. ./release.sh 0.1.0
set -eu

root=$(cd "$(dirname "$0")" && pwd)
manifest="$root/compiler/Cargo.toml"

die() {
  printf 'release: %s\n' "$*" >&2
  exit 1
}

[ $# -eq 1 ] || die "usage: ./release.sh <version>, e.g. ./release.sh 0.1.0"
version=${1#v}
tag="v$version"

# A version as Cargo writes one: 1.2.3, or 1.2.3-rc.1.
printf '%s\n' "$version" | grep -Eq '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z.-]+)?$' \
  || die "$1 is not a version like 0.1.0"

cd "$root"

[ "$(git rev-parse --abbrev-ref HEAD)" = main ] || die "releases are made from main"
[ -z "$(git status --porcelain)" ] || die "the working tree has changes; commit or stash them first"

git fetch --quiet --tags origin main
[ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] \
  || die "main and origin/main differ; pull or push first"
if git rev-parse -q --verify "refs/tags/$tag" >/dev/null; then
  die "the tag $tag already exists"
fi

current=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$manifest")
[ "$(printf '%s\n' "$current" | wc -l | tr -d ' ')" = 1 ] \
  || die "expected one version line in compiler/Cargo.toml"
[ "$current" != "$version" ] || die "compiler/Cargo.toml is already at $version"

echo "release: $current -> $version"

sed "s/^version = \"$current\"\$/version = \"$version\"/" "$manifest" > "$manifest.tmp"
mv "$manifest.tmp" "$manifest"
# Brings the workspace's own entries in Cargo.lock to the new version.
cargo update --quiet --workspace --manifest-path "$manifest"

if ! cargo test --quiet --manifest-path "$manifest"; then
  git checkout -- compiler/Cargo.toml compiler/Cargo.lock
  die "cargo test failed; the version is back at $current"
fi

git add compiler/Cargo.toml compiler/Cargo.lock
git commit --quiet -m "compiler: release $tag" -m "Sets the workspace version to $version with ./release.sh, which ran cargo test.
Pushing the tag $tag publishes the release (.github/workflows/release.yml)."
git tag -a "$tag" -m "tsym $tag"

echo "release: committed and tagged $tag"
printf 'Push main and %s to origin now? [y/N] ' "$tag"
read -r answer || answer=
case "$answer" in
  y | Y | yes)
    git push --atomic origin main "$tag"
    url=$(git remote get-url origin | sed -e 's/\.git$//' -e 's#^git@github.com:#https://github.com/#')
    echo "release: pushed. Follow the build at $url/actions"
    ;;
  *)
    echo "release: not pushed. To push later: git push --atomic origin main $tag"
    echo "release: to undo instead: git tag -d $tag && git reset --hard HEAD~1"
    ;;
esac

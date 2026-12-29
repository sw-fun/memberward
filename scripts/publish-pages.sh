#!/usr/bin/env bash
# Publish the live demo from this machine: test, build, then make the build
# the only commit of the gh-pages branch, which GitHub Pages serves. The
# branch is replaced every time, so built files never pile up in git.
# Refuses unless this is a clean, pushed main, so the footer names a commit
# that is on GitHub.
#   scripts/publish-pages.sh             publish
#   scripts/publish-pages.sh --dry-run   test and build anything, push nothing
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
fail() { echo "publish: $*" >&2; exit 1; }

dry=
case "${1:-}" in
  "") ;;
  --dry-run) dry=1 ;;
  *) fail "unknown option $1" ;;
esac

if [ -z "$dry" ]; then
  [ -z "$(git status --porcelain)" ] || fail "commit your changes first"
  git fetch --quiet origin main
  [ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] ||
    fail "this is not the latest main: git switch main && git pull"
fi

cargo test --locked
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
touch build.rs   # stamp this build's time in the footer
trunk build --release --public-url "/the-bard-dimensional/" --dist "$out/site"
[ -f "$out/site/index.html" ] || fail "the build has no index.html"
touch "$out/site/.nojekyll"   # serve the files as they are

head="$(git rev-parse --short HEAD)"
export GIT_INDEX_FILE="$out/index"
git --work-tree="$out/site" add -A -f .
tree="$(git write-tree)"
unset GIT_INDEX_FILE
commit="$(git commit-tree "$tree" -m "pages: built from main $head")"

if [ -n "$dry" ]; then
  echo "dry run, nothing pushed. gh-pages would hold:"
  git ls-tree -r --name-only "$commit"
  exit
fi
git push --quiet --force origin "$commit:refs/heads/gh-pages"
echo "published main $head: https://sw-fun.github.io/the-bard-dimensional/"

#!/usr/bin/env bash
# Builds iso/sprites.blood, the film that renders the isometric sprites, into work/iso/bin/.
#
# Bloodshot compiles a film only from inside its own checkout, so this clones the
# sibling checkout (../../anomalyco/bloodshot, only read) at a fixed commit into
# work/bloodshot-src/ (not in git), links its Blood toolchain, copies its pkg/,
# and stages the film there. BLOODSHOT_SRC overrides the sibling's path.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$PWD"
BLOODSHOT_COMMIT=c5612c0df46951f28f5bdbe543177db1345400e1
SRC="${BLOODSHOT_SRC:-$ROOT/../../anomalyco/bloodshot}"
CLONE="$ROOT/work/bloodshot-src"
BIN="$ROOT/work/iso/bin"

die() { echo "iso-build: $1" >&2; exit 1; }
[[ -d "$SRC/.git" ]] || die "no Bloodshot checkout at $SRC"
toolchain="$(ls -d "$SRC"/.toolchain/blood-* 2>/dev/null | head -1 || true)"
[[ -n "$toolchain" && -x "$toolchain/bin/blood" ]] || die "no Blood toolchain in $SRC/.toolchain (run its setup there)"

if [[ ! -d "$CLONE/.git" ]]; then
  mkdir -p "$(dirname "$CLONE")"
  git clone --quiet "$SRC" "$CLONE"
fi
if [[ "$(git -C "$CLONE" rev-parse HEAD)" != "$BLOODSHOT_COMMIT" ]]; then
  git -C "$CLONE" -c advice.detachedHead=false checkout --quiet --force "$BLOODSHOT_COMMIT"
fi
mkdir -p "$CLONE/.toolchain"
ln -sfn "$toolchain" "$CLONE/.toolchain/$(basename "$toolchain")"
[[ -d "$CLONE/pkg/abi" ]] || rsync -a "$SRC/pkg/" "$CLONE/pkg/"

mkdir -p "$CLONE/src/examples/bard" "$BIN"
rsync -a -c "$ROOT/iso/sprites.blood" "$CLONE/src/examples/bard/sprites.blood"
(cd "$CLONE" && ./scripts/bloodshot build sprites)
cp -p "$CLONE/target/sprites" "$BIN/sprites"
echo "iso-build: work/iso/bin/sprites"

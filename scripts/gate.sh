#!/usr/bin/env bash
# Checks to pass before code leaves this machine. The git hooks run them:
#   git config core.hooksPath .githooks      (once per clone)
#
#   scripts/gate.sh quick [FILE...]   only what the changed files can break
#                                     (default: everything not on origin/main)
#   scripts/gate.sh full              all tests, the bot games and the web
#                                     build, side by side
#   scripts/gate.sh due               is a full gate due? Yes if game code
#                                     changed since the last one and that was
#                                     over a day or MANY_LINES lines ago
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
MANY_LINES=400
CODE=(src sound Cargo.toml Cargo.lock build.rs index.html)
stamp="$(git rev-parse --git-path gate-full)"
say() { echo "gate: $*"; }

quick() {
  local file need=none
  for file in "$@"; do
    case "$file" in
      src/app.rs | src/render.rs | src/main.rs)   # drawing: no tests of its own
        [ $need = tests ] || need=compile ;;
      *.rs | Cargo.toml | Cargo.lock | sound/*) need=tests ;;
      *) ;;                                       # docs, pictures, styles, scripts
    esac
  done
  case $need in
    none) say "quick: nothing here that tests cover" ;;
    compile) say "quick: does it compile?"; cargo test --quiet --locked --no-run ;;
    tests) say "quick: all tests"; cargo test --quiet --locked ;;
  esac
}

full() {
  local failed=0 name
  out="$(mktemp -d)"
  trap 'rm -rf "$out"' EXIT
  say "full: tests, bot games and web build"
  local -A pids
  cargo test --locked >"$out/tests" 2>&1 & pids[tests]=$!
  cargo test --locked --release balance_report -- --ignored --nocapture >"$out/bots" 2>&1 & pids[bots]=$!
  trunk build --release --dist "$out/site" >"$out/build" 2>&1 & pids[build]=$!
  for name in tests bots build; do
    if wait "${pids[$name]}"; then
      say "full: $name ok"
    else
      say "full: $name FAILED"; tail -n 40 "$out/$name"; failed=1
    fi
  done
  [ $failed = 0 ] || return 1
  grep -E '^mixed|^game +(1|5|20):' "$out/bots" || true
  # Only a clean tree can be named by its commit.
  if [ -z "$(git status --porcelain -- "${CODE[@]}")" ]; then
    echo "$(date +%s) $(git rev-parse HEAD)" >"$stamp"
  fi
}

due() {
  local when=0 commit= lines
  [ ! -f "$stamp" ] || read -r when commit <"$stamp"
  if ! git cat-file -e "${commit:-none}^{commit}" 2>/dev/null; then
    say "full gate due: none on record"; return 0
  fi
  lines="$(git diff --numstat "$commit" HEAD -- "${CODE[@]}" | awk '{n += $1 + $2} END {print n + 0}')"
  [ "$lines" -gt 0 ] || return 1
  if [ $(($(date +%s) - when)) -gt 86400 ]; then
    say "full gate due: the last was over a day ago"
  elif [ "$lines" -ge $MANY_LINES ]; then
    say "full gate due: $lines lines changed since the last"
  else
    return 1
  fi
}

case "${1:-}" in
  quick)
    shift
    if [ $# = 0 ]; then
      mapfile -t files < <(git diff --name-only "$(git merge-base origin/main HEAD)")
      set -- "${files[@]}"
    fi
    quick "$@" ;;
  full) full ;;
  due) due ;;
  *) echo "usage: scripts/gate.sh quick [FILE...] | full | due" >&2; exit 2 ;;
esac

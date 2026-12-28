# memberward

A simple clone of **Emberward**: rotate and drop tetromino-like pieces to build the maze,
then place towers on your pieces to defend the Flame at the center. Built with Rust + Yew + WASM.

## How to play

- **Flame** (center) starts at 20 HP. Creeps walk from the map edges toward it. If it hits 0, you lose.
- **Next wave**: while you build, `IN` markers and moving dots show where creeps will enter and the
  route they'll take; the sidebar lists what's coming. From wave 6 there can be a second entrance.
- **Pieces** block creeps — your placements carve the channels they must walk.
  - The shop draws the offered piece. `Buy piece` → move the ghost → `R` / right-click rotates → click to drop.
  - `Esc` or `Put back` returns a held piece for a full refund.
  - Pieces can't be dropped on creeps. If you wall the flame in completely, creeps break through.
  - **Rare pieces** turn up in about 1 offer in 10: a hollow X, diagonals, a U and more. Creeps can't cut
    corners, so diagonal cells still form a wall.
- **Towers** go only on piece cells. Click a tower family, then click a piece cell. It stays selected
  while you can afford another. Hover a tower for its type, stats and boosts.
  - Families: **Normal** (cheap dps), **Ice** (slows), **Fire** (burn), **Electric** (chains),
    **Poison** (stacking dot), **Arcane** (pierce resist, long range), **Fragile** (huge dmg, tiny range, x2 vs boss).
- **Upgrades**: each tower can take a **Red** (damage) or **Blue** (range/rate) path — mutually exclusive, 3 levels.
- **Bomb** (60g): click a block or tower; after a 3s fuse that one square is cleared, tower included, no
  refund. It works on protected pieces. Open a path with it and block another to turn creeps around mid-wave.
- **Creeps resist some families and are weak to others** — e.g. Firelings resist Fire, fear Ice;
  bosses resist almost everything except Fragile towers.
- **Boost markers** appear on the map and on pieces. Hover one for details. A tower on the cell gets the
  effect; map and piece markers stack.

  | Marker | Effect | Marker | Effect |
  |---|---|---|---|
  | `R` | +20% range | `C` | Ice tower +25% damage |
  | `F` | +20% fire rate | `!` | Fire tower +25% damage |
  | `D` | +20% damage | `Z` | Electric tower +25% damage |
  | `G` | +1 gold per kill | `A` | Arcane tower +25% damage |
  | `P` | creeps can't break the piece (no tower needed) | `x` | Poison tower +25% damage |

- **Cards** are drawn each wave clear: flame refill/chill conversion, global boosts, or target-a-tower power-ups.
- Survive **20 waves** to win. `Space` starts the next wave, `Esc` cancels a selected tower, card or bomb.

## Dev

```sh
cargo test          # game-logic tests (native)
trunk serve         # dev server
trunk serve --address 0.0.0.0   # reachable from other machines on your network
trunk build         # dist/
trunk build --release --public-url "/memberward/"   # gh-pages build
```

## Deploy

Pushing to `main` runs `.github/workflows/deploy.yml`, which builds with trunk and publishes
`dist/` to GitHub Pages. Enable Pages (GitHub Pages → Source: GitHub Actions) on the repo.

# memberward

A simple clone of **Emberward**: rotate and drop tetromino-like pieces to build the maze,
then place towers on your pieces to defend the Flame at the center. Built with Rust + Yew + WASM.

## How to play

- **Flame** (center) starts at 20 HP. Creeps walk from the map edges toward it. If it hits 0, you lose.
- **Pieces** block creeps — your placements carve the channels they must walk.
  - `Buy piece` → move the ghost → `R` / right-click rotates → click to drop.
- **Towers** go only on piece cells. Click a tower family, then click a piece cell.
  - Families: **Normal** (cheap dps), **Ice** (slows), **Fire** (burn), **Electric** (chains),
    **Poison** (stacking dot), **Arcane** (pierce resist, long range), **Fragile** (huge dmg, tiny range, x2 vs boss).
- **Upgrades**: each tower can take a **Red** (damage) or **Blue** (range/rate) path — mutually exclusive, 3 levels.
- **Creeps resist some families and are weak to others** — e.g. Firelings resist Fire, fear Ice;
  bosses resist almost everything except Fragile towers.
- **Boost tiles** (letters on the map and on pieces): range, firerate, damage, gold/kill,
  protected (pieces can't be broken), and family damage boosts. Towers standing on them get the effect.
- **Cards** are drawn each wave clear: flame refill/chill conversion, global boosts, or target-a-tower power-ups.
- Survive **20 waves** to win. `[Space]` starts the next wave, `[Esc]` cancels placement modes.

## Dev

```sh
cargo test          # game-logic tests (native)
trunk serve         # dev server
trunk build         # dist/
trunk build --release --public-url "/memberward/"   # gh-pages build
```

## Deploy

Pushing to `main` runs `.github/workflows/deploy.yml`, which builds with trunk and publishes
`dist/` to GitHub Pages. Enable Pages (GitHub Pages → Source: GitHub Actions) on the repo.

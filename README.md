# The Bard Dimensional

A 2D tower defense game. Rotate and drop pieces to build the maze, place towers on them to defend the Flame
at the center, and unlock new towers and upgrades as you play. Built with Rust + Yew + WASM.

Inspired by Desktop Tower Defense, Vector Tower Defense, Bloons Tower Defense, Emberward and others.

**[▶ Play the live demo](https://sw-fun.github.io/the-bard-dimensional/)** in your browser. No install needed.

![Rotating and placing blocks, adding towers, then starting a wave](images/demo.gif)

![Wave 9 in progress: towers on a maze of blocks firing at creeps around the Flame](images/gameplay.png)

The Research screen, where towers you use unlock upgrades:

![Research screen: bought upgrades have a green check, available ones show a price, locked ones say "need XP"](images/research.png)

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
  while you can afford another, until the next wave starts. Hover a tower for its type, stats and boosts.
  - Families: **Normal** (cheap dps), **Ice** (slows), **Fire** (burn), **Electric** (chains),
    **Poison** (stacking dot), **Arcane** (pierce resist, long range), **Fragile** (huge dmg, tiny range, x2 vs boss).
- **Upgrades**: every tower has a **Red** and a **Blue** path with 4 tiers each. Taking tier 3 on one path
  caps the other at tier 2. Selling returns half of everything spent.
- **Progress** is kept between games in the browser. You start with Normal and Ice towers.
  - Kills earn xp. Player levels unlock towers (Fragile 2, Fire 3, Electric 4, Poison 5, Arcane 6) and
    allow tier 3 (level 4) and tier 4 (level 7) upgrades.
  - Every tower type that hit a creep before it died gains mastery, which unlocks that type's upgrades
    one at a time. The `Research` screen has a card per tower with 8 upgrade slots. A slot stays hidden until
    unlocked, then shows its gold price, or a green check once a tower on the board has it. Hover for details.
    The `Research` button glows when something new has unlocked since you last looked.
    To buy an upgrade, click it, then click a tower blinking green on the board (`Esc` cancels). You can also
    click a tower first and use the buttons in the sidebar.
- **Waves** get tougher: more hp each wave, faster creeps from wave 6, gold-ringed elites (2.2x hp, double
  gold and xp) from wave 8, and two bosses on wave 20.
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
- Survive **20 waves** to win. `Space` starts the next wave, `Esc` cancels a selected tower, card, bomb or upgrade.

## Dev

```sh
cargo test          # game-logic tests (native)
cargo test --release balance -- --ignored --nocapture   # bot-played balance report
trunk serve         # dev server
trunk serve --address 0.0.0.0   # reachable from other machines on your network
trunk build         # dist/
```

## Deploy

```sh
scripts/publish-pages.sh             # from an up-to-date main
scripts/publish-pages.sh --dry-run   # test and build only
```

The script runs the tests, builds with trunk and replaces the `gh-pages` branch, which
[GitHub Pages](https://sw-fun.github.io/the-bard-dimensional/) serves. A failing test stops it. Merging to `main`
does not publish by itself. On a fork, set Pages to serve the `gh-pages` branch
(Settings → Pages → Deploy from a branch) and change the path in the script.

## License

Copyright (c) 2026 Michael A Wright. [MIT License](LICENSE).

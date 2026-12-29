# The Bard Dimensional — Plan

A 2D tower defense game. You build the maze itself out of rotating pieces, then place towers on those pieces
to defend the Flame at the center of the map.

Inspired by Desktop Tower Defense, Vector Tower Defense, Bloons Tower Defense, Emberward and others.

This is the design outline. The [README](../README.md) has the current rules and numbers.

## Stack

- **Rust** + **cargo**, compiled to **wasm32-unknown-unknown**
- **Yew** for UI/HUD, **canvas** for game rendering
- **trunk** for building/serving; `scripts/publish-pages.sh` publishes to **GitHub Pages**; **GitHub Actions** runs the tests
- Live demo: <https://sw-fun.github.io/the-bard-dimensional/>

## Core gameplay

1. **Maze building**
   - Grid map (~21x21), Flame at center with 20 HP.
   - Each build phase you buy/are dealt **pieces** (tetromino-like shapes).
   - You can **rotate** a piece, then **drop** it onto the grid. Towers go on pieces.
   - Placed pieces **block** creeps, which path around them, so your placement creates the
     maze from the map edges to the Flame.
   - Pathing: BFS flow-field from Flame, recomputed on every placement.

2. **Towers** (placed only on cells covered by placed pieces)
   - Families: **normal, ice, fire, electric, poison, arcane, fragile**.
   - Each family: distinct behavior (ice slows, fire AoE/burn, electric chain,
     poison DoT, arcane pierces resistance, normal cheap jack-of-trades, fragile high
     damage/low range with a bonus vs bosses).
   - **Red and Blue upgrade paths** with 4 tiers each per tower. As in Bloons TD, taking
     tier 3 on one path caps the other at tier 2.

3. **Creeps & bosses**
   - Spawn at map edges, walk to the Flame, damage it on arrival.
   - Each creep type has **resistances** (e.g. 50% dmg from fire) and possibly a
     **weakness** (e.g. takes 150% from electric).
   - Periodic **bosses**: big HP, resist several families, weak to one.

4. **The Flame**
   - 20 HP. Creeps reaching it deal damage.
   - Refill via **store purchase** or a **card**.

5. **Cards**
   - Playable effects, e.g.: convert Flame to Chill aura (slows nearby creeps),
     boost all electric damage, target a tower to temporarily boost
     range/damage/fire-rate, slow all creeps, or slow creeps around a tower.

6. **Boost tiles**
   - Some **map cells** and some **piece cells** carry boosts:
     `range, firerate, damage, gold-per-kill, protected, chill, fire, electric, arcane, poison`.
   - A tower standing on a boosted cell gets that effect. Piece-boost + map-boost can
     overlap; the tower gets both.

7. **Economy & shop**
   - Gold from kills (boosted by gold-per-kill). Shop sells: pieces, towers,
     Flame refill, piece rerolls.
   - Also sells a **bomb**: high cost, short fuse, clears one square (block and tower) so
     players can open paths and juggle creeps.

8. **Waves**
   - Waves the player starts, mixed creep types, boss every 5th wave. Win = survive 20 waves
     lose = Flame at 0.

9. **Progress between games**
   - Kills earn xp; player levels unlock towers and higher upgrade tiers.
   - Towers that hit creeps earn mastery, which unlocks that family's upgrades one at a time.
   - The Research screen shows what is unlocked; pick an upgrade there, then click a tower.

## Milestones

| # | Milestone | Done when |
|---|-----------|-----------|
| 1 | Scaffold: Yew + trunk + WASM build + CI gh-pages | `trunk build` works; demo page deploys |
| 2 | Grid + pieces: rotate & place, pathing recompute | You can build a maze; debug path renders |
| 3 | Creeps: spawn, follow path, hit Flame, waves tick | Wave 1 leaks damage the Flame |
| 4 | Towers: place on pieces, shoot, families + resist table | Kills happen; resist/weakness visible |
| 5 | Economy + shop: gold, buy pieces/towers/flame refill | Loop is playable start→lose/win |
| 6 | Upgrades: red/blue paths per tower | Upgrading works, tier 3 caps the other path |
| 7 | Boost tiles: map + piece boosts | Towers on boosts behave differently |
| 8 | Cards: deck, draw/play, all effect types | Cards change the fight |
| 9 | Bosses + wave scaling + win screen | 20 waves survivable, boss waves |
| 10 | Polish: sprites/colors, particles, game feel | Fun enough to share |

## Repo layout

```
the-bard-dimensional/
├── Cargo.toml
├── Trunk.toml
├── index.html
├── build.rs         # build host, commit and time for the footer
├── .github/workflows/test.yml
├── scripts/publish-pages.sh
├── docs/plan.md
├── images/          # README pictures
└── src/
    ├── main.rs      # entry point
    ├── app.rs       # Yew component: HUD, sidebar, Research, input, saves
    ├── game.rs      # game state, rules, shop
    ├── grid.rs      # grid, pieces, rotation, boost tiles
    ├── path.rs      # BFS flow field
    ├── creep.rs     # creep defs, movement, resistances
    ├── tower.rs     # tower defs, families, projectiles
    ├── upgrades.rs  # upgrade paths and effects
    ├── profile.rs   # xp, mastery, unlocks, save format
    ├── cards.rs     # card defs + effects
    ├── waves.rs     # wave definitions/spawning
    ├── rng.rs       # random numbers
    ├── balance.rs   # bot-played balance report (tests only)
    ├── render.rs    # canvas drawing
    └── style.css    # page styles
```

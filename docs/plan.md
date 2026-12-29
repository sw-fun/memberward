# The Bard Dimensional — Plan

A 2D tower defense game. You build the maze itself out of rotating pieces, then place towers on those pieces
to defend the Bard at the center of the map.

Inspired by Desktop Tower Defense, Vector Tower Defense, Bloons Tower Defense, Emberward and others.

This is the design outline. The [README](../README.md) has the current rules and numbers.

## Stack

- **Rust** + **cargo**, compiled to **wasm32-unknown-unknown**
- **Yew** for UI/HUD, **canvas** for game rendering
- **trunk** for building/serving; `scripts/publish-pages.sh` publishes to **GitHub Pages**; `scripts/gate.sh` runs the checks, from git hooks
- Live demo: <https://sw-fun.github.io/the-bard-dimensional/>

## Core gameplay

1. **Maze building**
   - Grid map (~21x21), Bard at center with 20 HP.
   - Each build phase you buy/are dealt **pieces** (tetromino-like shapes).
   - You can **rotate** a piece, then **drop** it onto the grid. Towers go on pieces.
   - Placed pieces **block** creeps, which path around them, so your placement creates the
     maze from the map edges to the Bard.
   - Pathing: BFS flow-field from the Bard, recomputed on every placement.

   - **Two views**, front and side. Each piece has a depth, kept as a shift along its rows, and the grid
     always holds the view on show. Pieces keep facing the player, so none is hidden after a turn.
   - The depth is picked on placement: room and an open way in the other view first, then a walk about
     as long as in this view and the same distance from the Bard.
   - From wave 4 every third wave attacks the side. The board turns to the next wave's view as soon
     as a wave is cleared, never as one starts, so everything is built with its gaps in sight.
   - Before waves 6, 9, 12, 15 and 18 the board may also roll a quarter turn, both views as one block: the
     way that lengthens the creeps' path before 6 and 9, the way that shortens it later. Pieces' depth line
     rolls along, so after an odd number of rolls they move up and down between the views.

2. **Towers** (placed only on cells covered by placed pieces)
   - Families: **white, blue, red, yellow, orange, purple, black**.
   - Each family: distinct behavior (blue slows, red splash and burn, yellow chains,
     orange poison, purple halves a poor colour match, white cheap jack-of-trades, black high
     damage/low range with a bonus vs bosses).
   - **Power and Reach upgrade paths** with 4 tiers each per tower. As in Bloons TD, taking
     tier 3 on one path caps the other at tier 2.

3. **Creeps & bosses**
   - Spawn at map edges, walk to the Bard, damage it on arrival.
   - Damage depends on the RGB distance between the tower's shade and the creep's colour.
   - Periodic **bosses**: big HP, and every hit does less.

   - Pests of old wood, one per colour: termite, fire blight, winter moth, leafhopper, honey fungus,
     lanternfly, scale insect, and a termite queen as boss. No birds, mammals or lizards.

4. **The Bard**
   - Walks up to 3 squares in a wave, to a spot chosen while building; strides over single blocks on the way; climbs one block a wave when hurt,
     and climbs back afterwards. It has a cell in each view, in the same row where there is room.
   - Changes colour every 20 seconds of combat, among the unlocked ones, each once before any repeats.
     Towers of that colour get +25% damage and fire rate.
   - Speaks in bubbles: original couplets that hint at the next wave, and lines from Shakespeare.
   - 20 HP. Creeps reaching it deal damage.
   - Refill via **store purchase** or a **card**.

5. **Cards**
   - Playable effects, e.g.: give the Bard to a slowing aura (slows nearby creeps),
     boost all yellow damage, target a tower to temporarily boost
     range/damage/fire-rate, slow all creeps, or slow creeps around a tower.
   - Grouped in the sidebar as everything, one tower, or the Bard. How long each works is for tuning
     the balance: `secs` in `cards.rs`.

6. **Boost tiles**
   - Some **map cells** and some **piece cells** carry boosts:
     `range, firerate, damage, gold-per-kill, protected, blue, red, yellow, purple, orange`.
   - A tower standing on a boosted cell gets that effect. Piece-boost + map-boost can
     overlap; the tower gets both.

7. **Economy & shop**
   - Gold from kills (boosted by gold-per-kill). Shop sells: pieces, towers,
     Bard refill, piece rerolls.
   - Also sells a **bomb**: high cost, short fuse, clears one square (block and tower) so
     players can open paths and juggle creeps.
   - And the **Crescendo**: a one-wave tower that strikes only bosses, for a share of their full health, so it
     matters as much on wave 20 as on wave 5. Its numbers are in `crescendo.rs`.

8. **Waves**
   - Waves the player starts, mixed creep types, boss every 5th wave. Win = survive 20 waves
     lose = Bard at 0.

9. **Progress between games**
   - Kills earn xp; player levels unlock towers and higher upgrade tiers.
   - Towers that hit creeps earn mastery, which unlocks that family's upgrades one at a time.
   - The Research screen shows what is unlocked; pick an upgrade there, then brush it onto towers.
   - A tower's own menu on the board sells the same upgrades, several tiers at a time.

10. **Learning by playing**
   - New players are offered lessons in the first waves: a shape, towers, the Bard's colour, an upgrade. The next step
     follows from the state of the game (`tutorial.rs`), so any way through it works.

## Milestones

| # | Milestone | Done when |
|---|-----------|-----------|
| 1 | Scaffold: Yew + trunk + WASM build + CI gh-pages | `trunk build` works; demo page deploys |
| 2 | Grid + pieces: rotate & place, pathing recompute | You can build a maze; debug path renders |
| 3 | Creeps: spawn, follow path, hit Bard, waves tick | Wave 1 leaks damage the Bard |
| 4 | Towers: place on pieces, shoot, families + resist table | Kills happen; resist/weakness visible |
| 5 | Economy + shop: gold, buy pieces/towers/flame refill | Loop is playable start→lose/win |
| 6 | Upgrades: two paths per tower | Upgrading works, tier 3 caps the other path |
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
├── .githooks/        # run the gates on commit and push
├── scripts/gate.sh
├── scripts/publish-pages.sh
├── docs/plan.md
├── docs/sound-plan.md   # soundtrack and effects: what is built, what comes next
├── sound/           # sound effects
├── art/             # pictures for pop-ups and docs
├── images/          # README pictures
└── src/
    ├── main.rs      # entry point
    ├── app.rs       # Yew component: HUD, sidebar, Research, input, saves
    ├── game.rs      # game state, rules, shop
    ├── grid.rs      # grid, pieces, rotation, boost tiles
    ├── path.rs      # BFS flow field
    ├── colour.rs    # colour distance and damage multiplier
    ├── creep.rs     # creep defs, movement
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

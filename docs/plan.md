# Memberward — Plan

A simple, less-polished clone of **Emberward**: a tower-defense where you build the maze
itself out of rotating tetromino-like pieces, then place towers on those pieces to defend
the Flame at the center of the map.

## Stack

- **Rust** + **cargo**, compiled to **wasm32-unknown-unknown**
- **Yew** for UI/HUD, **canvas** for game rendering
- **trunk** for building/serving; **GitHub Actions** dep `dist/` to **gh-pages**
- Live demo: `https://<user>.github.io/memberward/`

## Core gameplay

1. **Maze building**
   - Grid map (~21x21), Flame at center with 20 HP.
   - Each build phase you buy/are dealt **pieces** (tetromino-like shapes).
   - You can **rotate** a piece, then **drop** it onto the grid. Pieces are walkable
     platforms (towers go on them); everything else is open ground creeps walk through.
   - Wait — mirror Emberward: placed pieces **block** creeps; creeps path around them,
     so your placement creates the channels/maze from spawn edges to the Flame.
   - Pathing: BFS flow-field from Flame, recomputed on every placement.

2. **Towers** (placed only on cells covered by placed pieces)
   - Families: **normal, ice, fire, electric, poison, arcane, fragile**.
   - Each family: distinct behavior (ice slows, fire AoE/burn, electric chain,
     poison DoT, arcane pierces/shields, normal cheap jack-of-trades, fragile high
     dps/low range cheap but dies?—simplify: glass cannon, bonus vs bosses).
   - **Red/Blue mutually exclusive upgrade path** per tower (e.g. red = damage/fire-rate,
     blue = range/utility/CC). Picking one locks the other.

3. **Creeps & bosses**
   - Spawn at map edges, walk to the Flame, damage it on arrival (or explode on it).
   - Each creep type has **resistances** (e.g. 50% dmg from fire) and possibly a
     **weakness** (e.g. takes 150% from electric).
   - Periodic **bosses**: big HP, resist several families, weak to one.

4. **The Flame**
   - 20 HP. Creeps reaching it deal damage.
   - Refill via **store purchase** or a **card**.

5. **Cards**
   - Playable effects, e.g.: convert Flame to Chill aura (slows nearby creeps),
     boost all electric damage, target a tower to temporarily boost
     range/damage/fire-rate, slow nearby creeps, or yank creeps toward a tower.

6. **Boost tiles**
   - Some **map cells** and some **piece cells** carry boosts:
     `range, firerate, damage, gold-per-kill, protected, chill, fire, electric, arcane, poison`.
   - A tower standing on a boosted cell gets that effect. Piece-boost + map-boost can
     overlap (take both, or strongest—decide in impl).

7. **Economy & shop**
   - Gold from kills (boosted by gold-per-kill). Shop sells: pieces, towers,
     Flame refill, reroll cards.

   Also sells a **bomb**: high cost, short fuse, clears one square (block and tower) so
   players can open paths and juggle creeps.

8. **Waves**
   - Timed waves, mixed creep types, boss every 5th wave. Win = survive N waves
     (target 20 for MVP), lose = Flame at 0.

## Milestones

| # | Milestone | Done when |
|---|-----------|-----------|
| 1 | Scaffold: Yew + trunk + WASM build + CI gh-pages | `trunk build` works; demo page deploys |
| 2 | Grid + pieces: rotate & place, pathing recompute | You can build a maze; debug path renders |
| 3 | Creeps: spawn, follow path, hit Flame, waves tick | Wave 1 leaks damage the Flame |
| 4 | Towers: place on pieces, shoot, families + resist table | Kills happen; resist/weakness visible |
| 5 | Economy + shop: gold, buy pieces/towers/flame refill | Loop is playable start→lose/win |
| 6 | Upgrades: red/blue paths per tower | Upgrading works, locks the other path |
| 7 | Boost tiles: map + piece boosts | Towers on boosts behave differently |
| 8 | Cards: deck, draw/play, all effect types | Cards change the fight |
| 9 | Bosses + wave scaling + win screen | 20 waves survivable, boss waves |
| 10 | Polish: sprites/colors, particles, game feel | Fun enough to share |

## Repo layout

```
memberward/
├── Cargo.toml
├── Trunk.toml
├── index.html
├── .github/workflows/deploy.yml
├── docs/plan.md
└── src/
    ├── main.rs      # Yew entry + HUD components
    ├── app.rs       # game state, loop, input
    ├── grid.rs      # grid, pieces, rotation, boost tiles
    ├── path.rs      # BFS flow field
    ├── creep.rs     # creep defs, movement, resistances
    ├── tower.rs     # tower defs, families, upgrades, projectiles
    ├── cards.rs     # card defs + effects
    ├── waves.rs     # wave definitions/spawning
    ├── shop.rs      # store logic
    └── render.rs    # canvas drawing
```

## Milestone 1 first steps

1. `cargo init`, add yew + wasm-bindgen deps
2. install/verify `trunk`, add `index.html`, minimal canvas component
3. commit, push, GitHub Actions → gh-pages

# The Bard Dimensional

A 2D tower defense game. Rotate and drop pieces to build the maze, place towers on them to defend the Bard
at the center, and unlock new towers and upgrades as you play. Built with Rust + Yew + WASM.

<p>
  <img src="art/bard-standing.webp" alt="The Bard, a pale being of bark and roots in a ragged robe, playing a lute" height="300">
  <img src="art/bard-walking.webp" alt="The Bard walking, lute slung over one shoulder" height="300">
</p>

Inspired by Desktop Tower Defense, Vector Tower Defense, Bloons Tower Defense, Emberward and others.

**[▶ Play the live demo](https://sw-fun.github.io/the-bard-dimensional/)** in your browser. No install needed.

![Rotating and placing blocks, adding towers, turning the board, then starting a wave](images/demo.gif)

![Wave 7 attacks the side view from two sides while the Bard and its red towers glow in tune](images/gameplay.png)

The Research screen, where towers you use unlock upgrades:

![Research screen: bought upgrades have a green check, available ones show a price, locked ones say "need XP"](images/research.png)

## The story

Before there were colours, there was a song. Its singers had bark for skin, vines for sinew and roots for feet, and
they walked from one dimension to the next. Now only one is left. It has forgotten its name, so we call it the Bard.

Pests that plague old wood have followed it here. Each verse of its song holds one colour in the world, and when the
song ends, the colours go with it. The Bard cannot fight, but stone remembers music, and it answers. Keep the Bard
singing through twenty waves, and the colours will stay.

The game tells this before your first game, and again from the title screen.

## How to play

The title screen has a **Sound** checkbox, off until you tick it, and three ways on: **Intro** tells the story,
**Tutorial** teaches the game, **Play** starts it.

New here? The game offers to show you how during your first two waves: what to click next glows green, and you can skip
it at any time. The last lesson sends the Bard for a walk. **The Grimoire** (the 📖 button, or `G`) is the game's book: the Bard and its story, every pest you have met,
the towers, markers and cards, and how the board turns and rolls. A pest's page is written when you first meet it.

**Tips** come up once each, the first time something new
happens: the board turning to its side or rolling, a queen on the way, a second entrance, cards, a weak Bard. A note on
the board says what the board did every time. The title screen has a box to turn the tips off. **Tutorial** on the title screen starts the lessons again.

- **The Bard** starts in the center with 20 health. Hover it for its health, mood and last words. Creeps walk from the map edges toward it. If it hits 0, you lose.
  - **Click it** at any time, whatever you are holding, for a menu that pauses the game: hear a song, or choose where
    it walks.
  - **Walking**: between waves, choose it in the menu, then click a square up to 3 steps away. The Bard walks there
    slowly during the next wave, and creeps turn to follow. Faint dots show the way they will take once it arrives.
    It never strays more than 6 squares from the center in any direction, and gives up the walk if a piece bars the
    way, if it has to climb, or when the wave ends. If it can't walk, its menu says why.
  - **Escape routes**: the Bard strides over a single block in one step, though never over two in a row, and creeps
    can't. So a walk can end on another lane, which turns the creeps around, or in a sealed pocket, where they stop to
    break the shapes in their way.
  - **Climbing**: once a wave, when a creep reaches it, the Bard strides over a single block beside it if that gets
    it further from the others. It climbs back after the wave.
  - **Songs**: a lute song at rest, and a walking song while it is on the move or after a creep hit it in this wave.
    Each plays once, with a replay button. From the song you can go on to choose a walk, or back to the menu, and
    after choosing a walk you can still ask for the song. Without sound, a song waits until you unmute it.
  - It speaks in verse: couplets of its own that hint at the next wave and the colour to build, and lines from
    Shakespeare. The words give way when you place something or move the mouse over them.
- **Music**: in the manner of Shakespeare's time, for lute, recorder, viols and drum. Greensleeves on the title screen,
  a pavan for the story, an almain for the lessons; one piece while you build and another during a wave. From wave 11
  a wave gets a jig while the Bard is well and a war march once its health is 10 or less. A queen arrives to a bell and a drum roll and
  fights to "The Battell"; the last wave, or a queen while the Bard has 10 health or less, gets a whirling volta. Winning ends
  in a march with trumpets, drums and pipes; losing fades into tolling bells, and a few notes lead from each piece to the next.
- **Sound**: the speaker button in the top bar sets how loud the music and the effects are, and `M` mutes everything. The effects are
  simple placeholders for now.
- **Speed**: the list beside `Next wave` runs waves at 0.5x, 1x, 2x or 4x, creeps and towers alike. Building is not affected.
- **Next wave**: while you build, `IN` markers and moving dots show where creeps will enter and the
  route they'll take; the sidebar lists what's coming. From wave 6 there can be a second entrance.
- **Turning the board**: every piece also has a hidden depth. Press `T` or click the small map to turn the board
  between its front and side views; each piece, with its towers, slides along its row to its place in the other view
  (or its column, after an odd number of rolls).
  - From wave 4, every third wave comes from the side, so both views need a good maze. The wave box says so.
  - The game picks each piece's depth and keeps a way to the Bard open in the other view if it can. If there is
    none, creeps chew through the walls. While you hold a piece, the small map shows in green where it would go.
  - When a wave is cleared, the board turns by itself to the view the next wave attacks, so you see the gaps before
    you spend anything. You can turn it to look at or build in the other view; `Next wave` then first turns it back.
- **Rolling the board**: after some waves the whole board also rolls a quarter turn, clockwise or counterclockwise,
  with every shape, tower and marker, and the Bard. The entrances stay, so creeps meet another side of your maze.
  - Before waves 6 and 9 it rolls the way that makes the creeps' path longer. Before waves 12, 15 and 18 it rolls the
    way that makes it shorter. If neither way would do that, it stays put.
  - It rolls when a wave is cleared, never as one starts, and a note says how many steps the path gained or lost.
- **Pieces** block creeps — your placements carve the channels they must walk.
  - The shop draws the offered piece. `Buy piece` → move the ghost → `R` / right-click rotates → click to drop.
  - `Esc` or `Put back` returns a held piece for a full refund.
  - Pieces can't be dropped on creeps. If you wall the Bard in completely, creeps break through.
  - **Rare pieces** turn up in about 1 offer in 10: a hollow X, diagonals, a U and more. Creeps can't cut
    corners, so diagonal cells still form a wall.
- **Towers** go only on piece cells. Click a tower family, then click a piece cell. It stays selected
  while you can afford another, until the next wave starts. Hover a tower for its type, stats and boosts.
  - Each family has its own colour, shape and texture. The shape grows and deepens with each upgrade tier:

    | | Family | Shape, from new to tier 4 | Attack |
    |---|---|---|---|
    | <img src="art/tower-white.webp" alt="White tower" width="90"> | **White** | <img src="images/icons/tower-white.svg" alt="White tower shapes" height="34"><br>square | cheap, steady damage |
    | <img src="art/tower-blue.webp" alt="Blue tower" width="90"> | **Blue** | <img src="images/icons/tower-blue.svg" alt="Blue tower shapes" height="34"><br>hexagon | slows |
    | <img src="art/tower-red.webp" alt="Red tower" width="90"> | **Red** | <img src="images/icons/tower-red.svg" alt="Red tower shapes" height="34"><br>teardrop | splash and burn |
    | <img src="art/tower-yellow.webp" alt="Yellow tower" width="90"> | **Yellow** | <img src="images/icons/tower-yellow.svg" alt="Yellow tower shapes" height="34"><br>jagged star | chains to nearby creeps |
    | <img src="art/tower-orange.webp" alt="Orange tower" width="90"> | **Orange** | <img src="images/icons/tower-orange.svg" alt="Orange tower shapes" height="34"><br>blob | poison that stacks |
    | <img src="art/tower-purple.webp" alt="Purple tower" width="90"> | **Purple** | <img src="images/icons/tower-purple.svg" alt="Purple tower shapes" height="34"><br>diamond | long range, halves a poor colour match |
    | <img src="art/tower-black.webp" alt="Black tower" width="90"> | **Black** | <img src="images/icons/tower-black.svg" alt="Black tower shapes" height="34"><br>shard | big hits, short range, x2 vs boss |

- **Colours decide damage.** The closer a tower's colour is to the creep's (by RGB distance), the harder it hits:
  from 1.5x for a match down to 0.5x. Hover a tower to see how it does against the wave, or a creep in the wave
  list to see which towers suit it. Creeps carry the shape of their colour too.
- **The Bard changes colour** about every 20 seconds of a wave, among the colours you have unlocked. Towers of its
  colour are in tune: they glow, show a `♪`, and get +25% damage and fire rate. The top bar shows the colour, the
  next one and the time left. The colour holds while you build, so you can plan for what comes next.
- **Creeps** are the pests that plague old wood:

  | | Pest | Colour | Notes |
  |---|---|---|---|
  | <img src="images/icons/pest-termite.svg" alt="Termite" height="40"> | Termite | White | the first to arrive |
  | <img src="images/icons/pest-fire-blight.svg" alt="Fire blight" height="40"> | Fire blight | Red | |
  | <img src="images/icons/pest-winter-moth.svg" alt="Winter moth" height="40"> | Winter moth | Blue | |
  | <img src="images/icons/pest-leafhopper.svg" alt="Leafhopper" height="40"> | Leafhopper | Yellow | fastest |
  | <img src="images/icons/pest-honey-fungus.svg" alt="Honey fungus" height="40"> | Honey fungus | Orange | |
  | <img src="images/icons/pest-lanternfly.svg" alt="Lanternfly" height="40"> | Lanternfly | Purple | hurts the Bard twice as much |
  | <img src="images/icons/pest-scale-insect.svg" alt="Scale insect" height="40"> | Scale insect | Slate, suits Black | slow, with a thick shell; also hurts twice as much |
  | <img src="images/icons/pest-termite-queen.svg" alt="Termite queen" height="40"> | Termite queen | Black | the boss, every 5th wave |

- **Upgrades**: every tower has a **Power** and a **Reach** path with 4 tiers each. Taking tier 3 on one path
  caps the other at tier 2. Selling returns half of everything spent. A tower's menu sells that
  one; **Sell towers** (`S`) lets you click one after another, even during a wave, to pay for a last stand.
  - **One tower**: click it for a menu with its 8 upgrades. Clicking a later tier also buys the ones before it, and
    the price covers them all. The menu also lists what the tower has: upgrades to keep, and help for now. `1` and `2` buy the next Power and Reach tier. The menu stays open until `Esc`.

    ![A tower's menu on the board, with prices for its Power and Reach upgrades](images/tower-menu.png)

  - **Many towers**: the 🖌 under an upgrade takes it on a brush. Click every tower that should get it. The brush
    stays until you press `Esc`, the gold runs out or no tower can take it. `B` picks up the last upgrade again.
  - Each tier also deepens the tower's shade and makes it bigger, which shifts what it is best against.
- **Progress** is kept between games in the browser. You start with White and Blue towers.
  - Kills earn xp. Player levels unlock towers (Black 2, Red 3, Yellow 4, Orange 5, Purple 6) and
    allow tier 3 (level 4) and tier 4 (level 7) upgrades.
  - Every tower type that hit a creep before it died gains mastery, which unlocks that type's upgrades
    one at a time. The `Research` screen has a card per tower with 8 upgrade slots. A slot stays hidden until
    unlocked, then shows its gold price, or a green check once a tower on the board has it. Hover for details.
    The `Research` button glows when something new has unlocked since you last looked.
    Clicking an upgrade there takes it on the brush, for the towers blinking green on the board.
- **Waves** get tougher: more hp each wave, faster creeps from wave 6, gold-ringed elites (2.2x hp, double
  gold and xp) from wave 8, and two bosses on wave 20.
- **Bomb** (60g): click a block or tower; after a 3s fuse that one square is cleared, tower included, no
  refund. It works on protected pieces. Open a path with it and block another to turn creeps around mid-wave.
- **Bosses** take 40% less from every tower, on top of the colour match.
- <img src="images/icons/crescendo.svg" alt="" height="24"> **Crescendo**: a last stand against a boss, all seven
  colours in one tower. You can raise it only while a boss wave is on, on a free block, for 75g. Every 1.5s it
  takes 6% of the full health of the boss nearest the Bard, anywhere on the board. It ignores other creeps, can't be
  upgraded or sold, and is gone when the wave ends.
- **Boost markers** appear on the map and on pieces. Hover one for details. A tower on the cell gets the
  effect; map and piece markers stack.

  | Marker | Effect | Marker | Effect |
  |---|---|---|---|
  | <img src="images/icons/marker-r.svg" alt="R" height="20"> | +20% range | <img src="images/icons/marker-blue.svg" alt="Hexagon" height="20"> | Blue tower +25% damage |
  | <img src="images/icons/marker-f.svg" alt="F" height="20"> | +20% fire rate | <img src="images/icons/marker-red.svg" alt="Teardrop" height="20"> | Red tower +25% damage |
  | <img src="images/icons/marker-d.svg" alt="D" height="20"> | +20% damage | <img src="images/icons/marker-yellow.svg" alt="Star" height="20"> | Yellow tower +25% damage |
  | <img src="images/icons/marker-g.svg" alt="G" height="20"> | +1 gold per kill | <img src="images/icons/marker-purple.svg" alt="Diamond" height="20"> | Purple tower +25% damage |
  | <img src="images/icons/marker-p.svg" alt="P" height="20"> | creeps can't break the piece while others stand (no tower needed) | <img src="images/icons/marker-orange.svg" alt="Blob" height="20"> | Orange tower +25% damage |

- **Cards**: you draw one each time you clear a wave. Their time only runs during waves, so you can
  play them while building. The sidebar groups them by what they act on:
  - **Everything at once**: Overcharge (Yellow towers), Frost Nova (all creeps), Gold Rush (all kills).
  - **One tower**: Power Surge, Farsight and Haste, of which a tower holds one at a time, and Gravity Well. Its menu has
    buttons for the cards you hold, and shows what is at work and for how long.
  - **The Bard**: Ballad heals it, Lullaby makes it slow the creeps near it.
- **On a phone**: the shape you buy waits on the board. Drag it from anywhere on the board, or tap where it should go,
  then use the buttons at the bottom to turn it, place it or put it back. The same bar cancels a tower, card or bomb.
  Tap an upgrade once to read what it does and again to take it; tap a pest, a marker or a number at the top to
  read about it.
- Survive **20 waves** to win. `Space` starts the next wave, `T` turns the board, `M` mutes, `B` takes or drops the
  upgrade brush, `1` and `2` upgrade the selected tower, `Esc` cancels a selected tower, card, bomb, Crescendo or upgrade.

## The 2.5D view (a trial)

The **2.5D** button at the top shows the same game from above and to one side, with modelled towers, pests and Bard
standing on the board; **2D** goes back. It is a trial: the rules, the clicks and the keys are the same, and the flat
board is still where the game starts.

- **Look around** with the pad at the board's corner, or with the keys. The arrows move the view, `+` and `-`
  zoom (so does the mouse wheel), `0` goes home, and `Q` and `E` go round the board an eighth of a turn at a time.
- **The Bard** has smoke rising from its crown in the colour of the towers that are in tune, so it is found behind a
  tower. In the last seconds before the colour changes, the next colour climbs the smoke.
- **Room**: in a desktop window the board fills everything but a narrow list on the right. On a phone, drag a finger to
  look around and pinch to zoom; the list shows one part at a time, and `☰` holds the lesser buttons of the top bar.

The models are written as code in `iso/sprites.blood` and rendered ahead of time into one picture,
`art/iso/sprites.png`, which is fetched the first time the view is opened. Rebuilding it needs a checkout of the
Bloodshot renderer (the script says where it looks for it): `scripts/iso-build.sh` builds the film, `scripts/iso-sprites.py` renders and packs
it. Playing and building the game need neither.

## Flying pests, fireworks and the endless wave

In waves 4, 9, 14 and 19 some Lanternflies come on the wing: they fly straight at the Bard, over every shape, and only
White, Yellow and Purple towers can shoot one on the wing. The first hit brings it down to a hop: it goes on in its
straight line, but slower, and now any tower reaches it. Towers of two colours on one flying pest do half as much
damage again. The wave box says how many are coming.

When wave 20 is won, fireworks go up from the marker squares and from the shapes, with or without a tower. The game
then offers a choice: "All's well that ends well", which starts a new game, or "The rest is silence" (Hamlet's last
words), one wave with no end. Pests come from every side in a stream
that grows thicker and tougher, with queens and flying pests more and more often, until the Bard is overwhelmed. The
time held is shown. In it the Crescendo may be bought at any time, up to four of them, and they stay to the end.

The Grimoire's Pests chapter has a page on flying pests, and its Towers chapter says for each tower whether it reaches
them on the wing and lists every upgrade with its price and what it does.

To try later waves without playing up to them, add `?wave=12` to the address (with `&` after another flag, as in
`?flat&wave=19`): the game starts before that wave, with gold to build for it. `?wave=21` starts at the win.

## The globe

The board has no edge: it is the top of a large
ball, with far more ground than is ever in sight. Pests have four drop points, over the corners of what is in sight,
fourteen squares each way from the Bard's first place, and they take the shortest way, so no wall can be closed against
the board's side: they go round it. The flat view shows the 31 by 31 squares round the middle. The 2.5D view shows the
ball's curve, and what stands on it leans away from its middle. A wormhole, a slowly spinning funnel, hangs past the
ball's far rim; as a wave starts a ship flies out of it to the wave's drop point and lets its pests fall, and after the
wave it flies back in. Pests dropped past the rim come up over it. The fleet grows: one ship for each of the
first four waves, which between them go round all four corners; two ships at two corners for waves 5 to 10, three for
waves 11 to 15, and four for waves 16 to 19. The last wave brings eight, four of them to drop points straight north,
south, east and west, twenty squares out. Each ship drops a stream of its own: they take turns. After the win an endless wave is on offer, "The rest is
silence": sixteen ships at sixteen drop points. They ferry: two leave the wormhole together, each drops a dozen
pests and flies back for another load while the next two set off, so the attack ebbs and flows from one side to
another. With time more go together (up to four), sooner, faster and fuller (up to 24 pests). The wormhole is
large, leans, and hangs a little to one side of the Bard. Add `?flat` to the address for the flat
board with edges as it was before, and `?2d` to start in the flat picture in place of the 2.5D view (the 2D button
does the same). `?globe` and `?iso`, which used to ask for these, are no longer needed.

## The start screen, a saved game, and a game that plays itself

A game in progress is kept in the browser every few seconds, and when the page is left or hidden. The start screen
then offers "Resume saved game" beside "Start new game". A game that is won or lost is not kept, and a new game
replaces the kept one once something is done in it.

Left alone for 25 seconds, the start screen is swept aside and a game in progress is shown, played by a simple bot, in
silence; "Watch a game" shows it at once. "Back to the menu" (or Esc) returns to the start screen. The shown game
earns nothing and is not kept.

## On a phone, full screen

A browser's own bars take a good part of a phone's screen, most of all held sideways. Two ways round them:

- **Install it**: "Add to Home screen" in the browser's menu (the share sheet on an iPhone). The game then opens from
  its own icon without the browser's bars. It still needs the network: nothing is kept for playing offline.
- **`⛶` in the top bar** (under `☰` in the 2.5D view on a phone) gives the page the whole screen, and takes it back.
  An iPhone's browser does not allow this, so the button is not shown there.

## Dev

```sh
cargo test          # game-logic tests (native)
UPDATE_ICONS=1 cargo test icons   # redraw images/icons after changing shapes or colours
cargo test --release balance -- --ignored --nocapture   # bot-played balance report
trunk serve         # dev server
trunk serve --address 0.0.0.0   # reachable from other machines on your network
trunk build         # dist/
```

### Gates

Checks run on your own machine, from git hooks. Turn them on once per clone:

```sh
git config core.hooksPath .githooks
```

- **Commit**: a quick gate for the files in the commit. Game rules run all tests (seconds), drawing code only has to
  compile, and docs, pictures and styles run nothing.
- **Push**: a full gate (tests, bot games and web build, side by side) if game code changed and the last one was over a
  day or 400 changed lines ago. Otherwise nothing more than the commit already checked.
- `scripts/gate.sh full` runs the full gate at any time.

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

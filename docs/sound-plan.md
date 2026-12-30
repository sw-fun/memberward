# Sound plan

A soundtrack and sound effects, built so that every sound can start as a placeholder and be replaced later by dropping
in a file with the same name. No code changes are needed for a replacement.

## Rules

- **The title screen decides.** "Play without sound" means no music and no effects, as it does for the songs now.
- **Sound never carries news alone.** Everything heard is also seen.
- **The Bard's songs come first.** The soundtrack stops while a song plays, then picks up again.
- **Busy waves stay bearable.** Each effect has a shortest gap between two plays, and at most 8 effects sound at once,
  whatever the wave speed. Shots and dying pests use 5 of those, so the rest is always heard. Music does not speed up at 2x or 4x.
- **Nothing sounds in a hidden tab.**

## How it fits in the code

| Part | Job |
|---|---|
| `Game` | Notes what happened in a list, such as `Sound::Shot(Red)`. It plays nothing, so the rules stay testable. |
| `src/sound.rs` | The table of sounds: file, loudness, shortest gap. Also picks which music fits the moment. No browser code, so tested natively. |
| `src/audio.rs` | Empties the list each frame and plays it through Web Audio. Music, effects and overall volume are separate. |
| `sound/` | The files, copied into the build like `art/`. |

- One test checks that every file in the table exists, so a missing file fails the gate instead of the live site.
- A **Sound** button in the top bar opens a mute and an Effects slider; the Music slider comes with the music. `M` mutes.
  Choices are remembered.
- Files load after the title screen, effects first, so the game starts as fast as it does now.
- Size budget: 3 MB of music and 0.5 MB of effects. `art/` is 3 MB today.

**To prove first: gapless loops in Safari.** Compressed files can gain a short silence at each end, which is heard as a
hiccup when music loops. The plan is to store exact loop points beside each file and loop between those. This gets a
small trial on a Mac before the rest of the music is built.

## Soundtrack

**Built**, and as period music from the start: `examples/elizabethan.py` in music-pipe-rs renders it, so the mood sets
below were not used. What plays when:

| Moment | Piece |
|---|---|
| Title screen, once the Sound box is ticked | Greensleeves |
| The story | Pavan of Tears |
| The lessons | Master Fletcher's Almain |
| Building | Divisions upon a Ground |
| A wave, up to wave 10 | The Queen's Galliard |
| A wave from 11 on, health above 10 | Will's Jig |
| A wave from 11 on, health 10 or less | The Host Approaches |
| Boss wave | a bell and drum roll, then "The Battell" |
| Last wave, or a boss wave with the Bard at 10 health or less | "The Tyrant's Volta" |
| Won | the triumphant ending once, then its march on a loop |
| Lost | the music dies away over four seconds into tolling bells |

Between them: a lute flourish, a fanfare into a wave, a cadence out of it, drums when it turns bad. Loops are kept
clear of the ends of their files, which settles the Safari question below without exact loop points. Not used yet:
the two boss pieces, the lament, and three more dances.

The first plan, kept for the record:

[music-pipe-rs](https://github.com/softwarewrighter/music-pipe-rs) already makes what is needed.
`examples/game-music.py` renders ten mood sets, each of four phrases that loop exactly. All sets share one key centre
and one short tune, and there are bridges for quick changes. Its `catalog.json` lists bar lengths and hand-over points.

| Moment | Set | Notes |
|---|---|---|
| Title screen | none | browsers allow no sound before the first click |
| Building | `calm`, from wave 8 `explore` | quiet, since most thinking happens here |
| Wave from the front | `march`, from wave 11 `battle` | |
| Wave from the side | `eerie` | the turned board gets its own mood |
| Building for a boss | `sinister` | a warning, along with the Bard's verse |
| Boss wave | `threat` | |
| Bard at 5 health or less | the wave's faster variant | |
| Won, lost | `victory`, `defeat` | once, then silence |

- Changes happen at the next bar line, through a bridge when the mood jumps.
- Phrases play A, B, B, C, D, as the generator suggests, so a long build phase does not repeat one phrase.
- That is nine of the ten sets. To stay within the budget, start with `calm`, `march`, `eerie`, `threat`, `victory` and
  `defeat`, with those standing in for the rest.
- **Later: the Bard joins in.** A quiet extra layer whose instrument follows the Bard's colour, so a change of tune is
  heard as well as seen.
- **The goal is period music**: lute, recorder, viol and hand drum, in the manner of Shakespeare's time. Tunes from then
  are in the public domain. The first version can stay closer to the music in the Bard's videos; the sets are restyled
  in step 5. The generator picks instruments by number, so that changes its script, not the game.

## Effects

First the ones that tell the player something, then the rest.

| File in `sound/fx/` | When | Shortest gap | First? |
|---|---|---|---|
| `piece-place`, `piece-turn` | a shape is placed or rotated | none | yes |
| `tower-build`, `tower-upgrade`, `tower-sell` | buying and selling | none | yes |
| `refused` | not enough gold, or no room | 0.3s | yes |
| `wave-start`, `wave-clear` | horn; short flourish | none | yes |
| `bard-hurt` | a pest reaches the Bard | 0.6s | yes |
| `bard-climb`, `bard-step` | climbing and walking | 0.4s | yes |
| `board-turn` | the board turns: wood and stone sliding | none | yes |
| `shot-white` to `shot-black` (7) | a tower fires | 0.12s each | yes |
| `pest-die` | any pest dies | 0.08s | yes |
| `bomb-fuse`, `bomb-blast` | | none | yes |
| `crescendo` | the Crescendo shoots: one big chord | 0.3s | yes |
| `tune-change` | the Bard takes a new colour | none | later |
| `card-play`, `research-buy` | | none | later |
| `pest-<name>-arrive` (8) | the first of its kind in a wave | once a wave | later |
| `pest-<name>-die` (8) | replaces `pest-die` for that pest | 0.15s | later |
| `chew` | pests eat through a wall | 0.5s | later |

Repeated sounds vary a little in pitch and loudness, so 20 White shots do not sound like one sound 20 times.

### Where they come from

1. **Placeholders**: a script in `scripts/` makes every effect from tones and filtered noise with fixed seeds. They are
   ours, tiny, and good enough to tune timing and loudness.
2. **Made by code**: [text-to-sfx-gen](https://github.com/softwarewrighter/text-to-sfx-gen) works in the same way and
   reports that impacts and clicks turn out well. That suits placing, building, shots and `bard-climb` creaks.
3. **From your short videos**: best for the pests, where picture and sound belong together. See below.

### Pest videos

One clip per pest can supply three things: a picture for its pop-up, a short moving version, and its sounds.

- 2 to 5 seconds, square, on the same green screen as the Bard. Avoid green on the pest itself where possible; for the
  leafhopper, say so and it will be handled by hand.
- One clear sound, no music or speech, with a short quiet moment before it.
- If easy, two clips: arriving and dying. Otherwise arriving; `pest-die` covers the rest.
- Any file name; say which pest it is.

| Pest | Sound idea |
|---|---|
| Termite | dry clicking of many small jaws |
| Fire blight | crackle and hiss |
| Winter moth | soft dusty flutter |
| Leafhopper | spring and snap |
| Honey fungus | wet, slow bubbling |
| Lanternfly | glassy buzz |
| Scale insect | heavy scraping shell |
| Termite queen | deep rumble under the clicking |

## Steps, one pull request each

| # | Step | Needs from you |
|---|---|---|
| 1 | Sound list in the rules, player, Sound button, placeholder effects marked "yes" (built) | an opinion on them |
| 2 | Soundtrack: loop trial in Safari, then six sets from music-pipe-rs | the tools below; a listen in Safari |
| 3 | Better effects by code, replacing placeholders one at a time | opinions on which grate |
| 4 | Pest pictures and sounds, as clips arrive; any order, any number | the clips |
| 5 | Period music, and the layer that follows the Bard's colour | a listen |

### Needed for step 2

- A clone of `music-pipe-rs` (done).
- The sound font `GeneralUser_GS.sf2`. The script looks for it in `midi-cli-rs/soundfonts/`, but it is not kept in that
  repository; it has to be downloaded or copied from a machine that has it. `SF2=<path>` points the script to it.
- `sox`. `fluidsynth` and `ffmpeg` are already installed.
- A look at the sound font's licence, since the rendered music is published with the game.

Rendered files go in this repository, with the seeds and commands noted in `sound/README.md`, so that building and
publishing the game never needs the music tools.

## Tests

- Rules: each event above is noted once when it should be; a full wave at 4x keeps within the gaps and the limit of 8.
- Music choice: the right set for each wave, view, boss and health.
- Browser: sound on, off, muted, hidden tab, and a song interrupting the music, with no errors.
- By ear, by you: loudness, whether anything grates after ten waves, and loops in Safari.

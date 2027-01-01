# Sounds

The game plays the files in `fx/`; `src/sound.rs` lists them with their loudness and shortest gap. To replace a sound,
put a file with the same name here. Any length works, but short is best: under a second for anything heard often.

Format: MP3, mono, about 96 kb/s. Bring a new sound to the level of the others, since the table assumes they are alike.

All of these are placeholders for now, made by `scripts/make-placeholder-sounds.py` from tones and noise. The script
never overwrites a file unless you name it: `scripts/make-placeholder-sounds.py shot-red`.

## Music

`music/` holds the soundtrack: ten pieces that loop, four short ones that lead from one to the next, and the minute-long ending of a won game that lead from one to the next.
`src/sound.rs` says which plays when, and how long each is.

They are rendered by `examples/elizabethan.py` in [music-pipe-rs](https://github.com/softwarewrighter/music-pipe-rs),
with fixed seeds, through `fluidsynth` and the GeneralUser GS sound font. Only Greensleeves is a tune of the time, and
long out of copyright; the rest is newly written in the forms of the time. `scripts/make-music.py` encodes the rendered
WAV files into this folder and prints the lengths for `src/sound.rs`.

The title screen can play any of four versions of Greensleeves: set `TITLE_MUSIC` in `src/sound.rs` to `GREENSLEEVES`,
`GREENSLEEVES_IN_SHADOW`, `GREENSLEEVES_IN_SEVEN` or `GREENSLEEVES_IN_FIVE`.

Format: MP3, mono, 64 kb/s. A looping piece starts and ends with half a second more of itself, and the game loops
inside that, so the silence MP3 adds at the ends is never played. To replace a piece, keep that shape and give its
exact length in `src/sound.rs`.

`../docs/sound-plan.md` says what comes next.

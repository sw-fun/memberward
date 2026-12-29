# Sounds

The game plays the files in `fx/`; `src/sound.rs` lists them with their loudness and shortest gap. To replace a sound,
put a file with the same name here. Any length works, but short is best: under a second for anything heard often.

Format: MP3, mono, about 96 kb/s. Bring a new sound to the level of the others, since the table assumes they are alike.

All of these are placeholders for now, made by `scripts/make-placeholder-sounds.py` from tones and noise. The script
never overwrites a file unless you name it: `scripts/make-placeholder-sounds.py shot-red`.

`../docs/sound-plan.md` says what comes next.

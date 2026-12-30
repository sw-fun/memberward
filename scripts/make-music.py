#!/usr/bin/env python3
"""Encodes the soundtrack from the clips that music-pipe-rs renders.

    (in music-pipe-rs)  python3 examples/elizabethan.py
    scripts/make-music.py [SOURCE_DIR]

SOURCE_DIR holds the WAV files; by default ../../softwarewrighter/music-pipe-rs/work/elizabethan.
Writes sound/music/*.mp3 and prints the table for src/sound.rs.

A loop is written with half a second of itself before and after, and the game
loops inside that. MP3 decoders differ in how much silence they add or drop at
the ends, and this way none of it is ever played.
"""
import subprocess
import sys
import wave
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT.parent.parent / "softwarewrighter/music-pipe-rs/work/elizabethan"
OUT = ROOT / "sound" / "music"
PAD = 0.5
LOOPS = ["menu-greensleeves", "menu-pavan", "play-almain", "play-ground", "play-galliard", "play-jig", "doom-march",
         "menu-greensleeves-aeolian", "play-greensleeves-seven", "play-greensleeves-five", "defeat-bells-loop", "ending-triumph-loop",
         "boss-battle", "boss-volta"]
STINGS = ["sting-flourish", "sting-fanfare", "sting-interlude", "sting-warning", "ending-triumph", "sting-boss-arrival"]
MP3 = ["-ac", "1", "-ar", "44100", "-c:a", "libmp3lame", "-b:a", "64k"]


def secs(path):
    with wave.open(str(path)) as w:
        return w.getnframes() / w.getframerate()


def run(*args):
    subprocess.run(["ffmpeg", "-v", "error", "-y", *map(str, args)], check=True)


OUT.mkdir(parents=True, exist_ok=True)
for name in LOOPS:
    wav, n = SRC / f"{name}.wav", secs(SRC / f"{name}.wav")
    run("-i", wav, "-filter_complex",
        f"[0]atrim={n - PAD}:{n},asetpts=N/SR/TB[a];[0]atrim=0:{PAD},asetpts=N/SR/TB[c];[a][0][c]concat=n=3:v=0:a=1",
        *MP3, OUT / f"{name}.mp3")
    print(f'    ("{name}", {n:.4f}),')
for name in STINGS:
    wav = SRC / f"{name}.wav"
    run("-i", wav, *MP3, OUT / f"{name}.mp3")
    print(f'    ("{name}", {secs(wav):.4f}),')

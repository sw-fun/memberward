#!/usr/bin/env python3
"""Make simple stand-ins for the sound effects, from tones and filtered noise.

    scripts/make-placeholder-sounds.py [NAME...]     default: all that are missing

Never overwrites a file unless it is named, so real sounds are safe. Needs numpy
and ffmpeg. The same name always gives the same sound.
"""
import subprocess, sys, zlib
from pathlib import Path
import numpy as np

RATE = 44100
OUT = Path(__file__).resolve().parent.parent / "sound" / "fx"
rng = np.random.default_rng(0)   # reseeded for each sound


def t(secs): return np.arange(int(secs * RATE)) / RATE
def fade(secs, fall): return np.exp(-t(secs) / fall)
def tone(secs, f0, f1=None):
    """A sine, gliding from f0 to f1."""
    f = np.geomspace(f0, f1 or f0, len(t(secs)))
    return np.sin(2 * np.pi * np.cumsum(f) / RATE)
def noise(secs, low, high):
    """Noise between two frequencies, with soft edges."""
    n = len(t(secs)); f = np.fft.rfftfreq(n, 1 / RATE) + 1e-9
    band = 1 / (1 + (low / f) ** 4) / (1 + (f / high) ** 4)
    x = np.fft.irfft(np.fft.rfft(rng.standard_normal(n)) * band, n)
    return x / np.abs(x).max()
def pluck(freq, secs, dull=0.5):
    """A gut string (Karplus-Strong)."""
    p = int(RATE / freq); buf = rng.uniform(-1, 1, p)
    for _ in range(3): buf = (buf + np.roll(buf, 1)) / 2
    out = np.empty(int(secs * RATE))
    for i in range(0, len(out), p):
        n = min(p, len(out) - i); out[i:i + n] = buf[:n]
        buf = 0.996 * ((1 - dull) * buf + dull * np.roll(buf, 1))
    return out * fade(secs, secs / 2.5)[:len(out)]
def horn(freq, secs):
    s = t(secs); swell = np.minimum(1, s / 0.06) * np.minimum(1, (secs - s) / 0.15)
    return sum(np.sin(2 * np.pi * freq * k * s) / k ** 1.3 * swell ** (k / 2) for k in range(1, 9)) * swell
def mix(*parts):
    """Adds (start, loudness, samples) together."""
    out = np.zeros(max(int(a * RATE) + len(x) for a, _, x in parts))
    for a, v, x in parts: i = int(a * RATE); out[i:i + len(x)] += v * x
    return out
def thud(freq, secs): return tone(secs, freq * 1.6, freq) * fade(secs, secs / 4)
def knock(freq, secs=0.12): return (tone(secs, freq) + 0.5 * tone(secs, freq * 2.7)) * fade(secs, 0.018)
def creak(secs, f0, f1):
    """Wood under strain: clicks that speed up or slow down, ringing briefly."""
    phase = np.cumsum(np.geomspace(f0, f1, len(t(secs)))) / RATE
    clicks = (np.diff(np.floor(phase), prepend=0) > 0) * rng.uniform(0.4, 1, len(phase))
    ring = tone(0.02, 640) * fade(0.02, 0.005) + 0.6 * tone(0.02, 1130) * fade(0.02, 0.003)
    return np.convolve(clicks, ring)[:len(phase)] * np.sin(np.pi * np.linspace(0, 1, len(phase))) ** 0.5


SOUNDS = {
    "piece-place": lambda: mix((0, 1, thud(75, 0.3)), (0, 0.5, noise(0.25, 200, 1800) * fade(0.25, 0.04))),
    "piece-turn": lambda: mix((0, 1, knock(520)), (0.05, 0.6, knock(690))),
    "tower-build": lambda: mix((0, 1, thud(95, 0.25)), (0.13, 0.7, knock(900)), (0.26, 0.8, knock(980))),
    "tower-upgrade": lambda: mix(*[(i * 0.08, 0.8, pluck(f, 0.7)) for i, f in enumerate([294, 370, 440, 587])]),
    "tower-sell": lambda: mix(*[(a, 0.6, (tone(0.25, f) + 0.6 * tone(0.25, f * 1.52)) * fade(0.25, 0.05))
                                for a, f in [(0, 2900), (0.06, 3400), (0.1, 2600), (0.17, 3700)]]),
    "refused": lambda: mix((0, 1, thud(150, 0.12)), (0.12, 1, thud(120, 0.16))),
    "wave-start": lambda: mix((0, 0.8, horn(147, 0.4)), (0.36, 1, horn(220, 0.9))),
    "wave-clear": lambda: mix(*[(i * 0.11, 0.8, pluck(f, 1.1)) for i, f in enumerate([294, 440, 370, 587, 740])]),
    "board-turn": lambda: mix((0, 0.8, noise(0.7, 90, 700) * np.sin(np.pi * np.linspace(0, 1, len(t(0.7))))),
                              (0.05, 0.5, creak(0.55, 25, 60)), (0.66, 1, thud(70, 0.25))),
    "bard-hurt": lambda: mix((0, 1, noise(0.12, 500, 4000) * fade(0.12, 0.02)), (0, 0.9, thud(110, 0.2)),
                             (0.06, 0.8, creak(0.45, 95, 40))),
    "bard-climb": lambda: mix((0, 1, creak(0.6, 30, 95)), (0.5, 0.7, creak(0.45, 80, 35)), (0.85, 0.8, thud(80, 0.2))),
    "bard-step": lambda: mix((0, 1, thud(65, 0.22)), (0.02, 0.35, noise(0.25, 900, 5000) * fade(0.25, 0.06))),
    "shot-white": lambda: pluck(392, 0.22, 0.6),
    "shot-blue": lambda: sum(tone(0.3, f) * fade(0.3, 0.09 / (i + 1)) for i, f in enumerate([1570, 2489, 3820])),
    "shot-red": lambda: noise(0.3, 250, 1600) * np.sin(np.pi * np.linspace(0, 1, len(t(0.3))) ** 0.5),
    "shot-yellow": lambda: np.sign(tone(0.16, 1500, 220)) * fade(0.16, 0.05) * (0.6 + 0.4 * noise(0.16, 800, 9000)),
    "shot-orange": lambda: tone(0.16, 190, 520) * np.sin(np.pi * np.linspace(0, 1, len(t(0.16)))),
    "shot-purple": lambda: (tone(0.3, 311, 294) + tone(0.3, 316, 297)) * fade(0.3, 0.09),
    "shot-black": lambda: mix((0, 1, thud(58, 0.3)), (0, 0.5, noise(0.08, 400, 2500) * fade(0.08, 0.015))),
    "pest-die": lambda: mix(*[(a, v, noise(0.05, 900, 6000) * fade(0.05, 0.008)) for a, v in [(0, 1), (0.03, 0.7), (0.075, 0.5)]]),
    "bomb-fuse": lambda: noise(0.9, 3000, 9000) * (0.5 + 0.5 * np.abs(noise(0.9, 1, 25))) * np.minimum(1, (0.9 - t(0.9)) / 0.3),
    "bomb-blast": lambda: mix((0, 1, tone(0.9, 95, 32) * fade(0.9, 0.22)), (0, 0.8, noise(0.9, 40, 1500) * fade(0.9, 0.13))),
    "portal-fly": lambda: mix((0, 1, noise(1.2, 250, 2600) * np.sin(np.pi * np.linspace(0, 1, len(t(1.2)))) ** 2),
                              (0, 0.35, tone(1.2, 140, 620) * np.sin(np.pi * np.linspace(0, 1, len(t(1.2)))) ** 2)),
    "crescendo": lambda: mix((0, 0.8, thud(49, 1.1)), *[(i * 0.012, 0.5, pluck(f, 1.1, 0.4)) for i, f in enumerate([98, 147, 196, 247, 294, 392, 587])]),
}


def loudness(x):
    """Level of the loudest 50 ms."""
    n = min(int(0.05 * RATE), len(x))
    return np.sqrt(np.convolve(x ** 2, np.ones(n) / n, "valid").max())


def make(name):
    global rng
    rng = np.random.default_rng(zlib.crc32(name.encode()))
    x = np.asarray(SOUNDS[name](), float)
    end = min(len(x), int(0.01 * RATE)); x[-end:] *= np.linspace(1, 0, end)
    x *= min(0.2 / loudness(x), 0.89 / np.abs(x).max())   # alike in level, never clipped
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE), "-ac", "1", "-i", "-",
                    "-b:a", "96k", str(OUT / f"{name}.mp3")], input=x.astype("<f4").tobytes(), check=True)
    print(f"{name:14} {len(x) / RATE:.2f}s  level {20 * np.log10(loudness(x)):.0f} dB  peak {np.abs(x).max():.2f}")


if __name__ == "__main__":
    unknown = [n for n in sys.argv[1:] if n not in SOUNDS]
    if unknown: sys.exit(f"no such sound: {', '.join(unknown)}")
    OUT.mkdir(parents=True, exist_ok=True)
    for n in sys.argv[1:] or [n for n in SOUNDS if not (OUT / f"{n}.mp3").exists()]: make(n)

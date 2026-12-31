#!/usr/bin/env python3
"""Renders the isometric sprites and packs them into art/iso/sprites.png.

    scripts/iso-build.sh       (once, and after editing iso/sprites.blood)
    scripts/iso-sprites.py

The film gives two frames per object: the lit picture on black, and the object
glowing white. The second becomes the first one's transparency. Every cell of
the sheet is CELL wide and high, with the object's foot at ANCHOR; one square of
the board is TILE pixels wide and half that high. src/iso.rs has the same numbers.
"""
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
BIN = ROOT / "work/iso/bin/sprites"
STILLS = ROOT / "work/iso/stills"
OUT = ROOT / "art/iso/sprites.png"
# Models are seen from eight sides, an eighth of a turn of the eye to the right each time. The Bard is there standing
# and in the two halves of a stride; a pest in the two halves of its step or wingbeat.
TOWERS = ["tower-white", "tower-blue", "tower-red", "tower-yellow", "tower-orange", "tower-purple", "tower-black"]
PESTS = ["pest-white", "pest-red", "pest-blue", "pest-yellow", "pest-orange", "pest-purple", "pest-slate", "pest-queen"]
MODELS = (TOWERS + [f"bard-{pose}" for pose in range(3)]
          + [f"{name}-{pose}" for name in PESTS for pose in range(2)] + ["crescendo"])
NAMES = ["tile", "block"] + [f"{name}-{side}" for name in MODELS for side in range(8)]
SIZE = (256, 384)       # what the film renders
TILE = 128              # a square's width in it: SIZE[1] / 4.2426 * sqrt(2)
FOOT = (128, 288)       # where the origin lands
CELL = (144, 256)
ANCHOR = (72, 192)
COLS = 16

if not BIN.exists():
    sys.exit("run scripts/iso-build.sh first")
STILLS.mkdir(parents=True, exist_ok=True)
frames = ",".join(f"f{i}" for i in range(2 * len(NAMES)))
subprocess.run([BIN, "--size", f"{SIZE[0]}x{SIZE[1]}", "--scale", "1", "--stills", STILLS, "--at", frames],
               check=True, stdout=subprocess.DEVNULL)

rows = -(-len(NAMES) // COLS)
sheet = Image.new("RGBA", (COLS * CELL[0], rows * CELL[1]))
left, top = FOOT[0] - ANCHOR[0], FOOT[1] - ANCHOR[1]
for i, name in enumerate(NAMES):
    lit = np.asarray(Image.open(STILLS / f"f{2 * i}.png").convert("RGB"), dtype=np.float32)
    glow = np.asarray(Image.open(STILLS / f"f{2 * i + 1}.png").convert("L"), dtype=np.float32)
    # The black is not quite black after the film's grade and dither.
    floor = float(np.percentile(glow, 1)) + 2.0
    alpha = np.clip((glow - floor) / (glow.max() - floor), 0.0, 1.0)
    # The picture is over black, so it is already multiplied by its coverage.
    rgb = np.clip(lit / np.maximum(alpha, 1 / 255)[..., None], 0, 255)
    rgba = np.dstack([rgb, alpha * 255]).astype(np.uint8)
    cell = Image.fromarray(rgba, "RGBA").crop((left, top, left + CELL[0], top + CELL[1]))
    if int(rgba[..., 3].astype(np.int64).sum()) != int(np.asarray(cell)[..., 3].astype(np.int64).sum()):
        sys.exit(f"{name} does not fit its cell")
    sheet.paste(cell, ((i % COLS) * CELL[0], (i // COLS) * CELL[1]))
OUT.parent.mkdir(parents=True, exist_ok=True)
# 256 colours with their own alpha: a sixth of the bytes, and no change the eye finds at the size it is drawn
sheet = sheet.quantize(colors=256, method=Image.Quantize.FASTOCTREE, dither=Image.Dither.NONE)
sheet.save(OUT, optimize=True)
print(f"{OUT.relative_to(ROOT)}: {len(NAMES)} sprites, {sheet.size[0]}x{sheet.size[1]}, {OUT.stat().st_size // 1024} KB")

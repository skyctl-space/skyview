#!/usr/bin/env python3
"""Make the bundled demo landscapes from the Poly Haven originals (CC0).

  tools/landscapes/build.py <folder with the downloaded JPGs> <output folder>

Each original is an 8192 x 4096 equirectangular tonemapped JPG (a full sphere). We keep the band from 45 degrees above to 45 degrees
below the horizon (rows 1024 to 3072), scale it to 4096 x 1024 (5.3 arcminutes a pixel), and fade the sky out: alpha is 1 up to 4
degrees above the horizon, falls linearly to 0 at 12 degrees and stays 0 above, so the stars of the demo show over the trees and the
photographed sky (and its stars) is not drawn twice. Output is lossy WebP with alpha, quality 80. EXIF is not copied.
The originals and their md5 sums (from the Poly Haven API, read 2026-12-16) are listed in sources.json.
Needs Pillow with WebP support.
"""
import hashlib, json, sys
from pathlib import Path
from PIL import Image

Image.MAX_IMAGE_PIXELS = None
SRC, OUT = Path(sys.argv[1]), Path(sys.argv[2])
OUT.mkdir(parents=True, exist_ok=True)
FADE_FROM, FADE_TO = 4.0, 12.0   # degrees above the horizon
BAND = 45.0                      # degrees above and below the horizon that are kept
W, H, QUALITY = 4096, 1024, 80

for name in ["dikhololo_night", "moonless_golf"]:
    im = Image.open(SRC / f"{name}.jpg").convert("RGB")
    w, h = im.size
    assert (w, h) == (8192, 4096), (name, im.size)
    top, bottom = round(h * (90 - BAND) / 180), round(h * (90 + BAND) / 180)
    band = im.crop((0, top, w, bottom)).resize((W, H), Image.LANCZOS)
    a = Image.new("L", (W, H), 255)
    px = a.load()
    for y in range(H):
        alt = BAND * (1 - 2 * (y + 0.5) / H)          # altitude of this row
        v = 1.0 if alt <= FADE_FROM else max(0.0, (FADE_TO - alt) / (FADE_TO - FADE_FROM))
        for x in range(W):
            px[x, y] = round(255 * v)
    band.putalpha(a)
    out = OUT / f"{name}.webp"
    band.save(out, "WEBP", quality=QUALITY, method=6, exact=False)
    print(out, out.stat().st_size, hashlib.sha256(out.read_bytes()).hexdigest())

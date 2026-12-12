#!/usr/bin/env python3
"""Generate Atonacht's Android launcher/splash icons from the canonical 1024px brand mark.

    python3 tools/branding/android_icons.py

Android adaptive icons are split into a 108dp canvas where the central 66dp
is guaranteed visible; the outer ~21dp on each side can be cropped by the
launcher mask. So the legacy launcher / foreground art places the mark inside
that safe zone, on a transparent/background-matched canvas. Splash art uses
the same safe-zone placement on the paper colour the splash screen already
uses.

The geometry lives in tools/branding/atonacht_icon.py; this script imports
its mark() so Android never drifts from the desktop icon.
"""
from pathlib import Path
import sys

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "branding"))
from atonacht_icon import mark  # noqa: E402

RES = ROOT / "packaging" / "android" / "app" / "src" / "main" / "res"
INK = (27, 30, 46, 255)       # #1B1E2E, the mark's square
PAPER = (244, 241, 237, 255)  # matches @color/paper in values/colors.xml

# Density buckets Android expects for launcher art: (name, canvas px).
# Adaptive-icon canvas is 108dp; each dp is bucket/160 px on that bucket.
LAUNCHER = [("mdpi", 108), ("hdpi", 162), ("xhdpi", 216), ("xxhdpi", 324), ("xxxhdpi", 432)]
SPLASH = [("mdpi", 240), ("hdpi", 360), ("xhdpi", 480), ("xxhdpi", 720), ("xxxhdpi", 960)]


def placed(canvas_side: int, mark_side: int, background) -> Image.Image:
    """Transparent/background canvas with the mark centred at mark_side px."""
    canvas = Image.new("RGBA", (canvas_side, canvas_side), background)
    m = mark(mark_side)
    off = (canvas_side - mark_side) // 2
    canvas.alpha_composite(m, (off, off))
    return canvas


def save(img: Image.Image, path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    img.save(path, optimize=True)
    print(path.relative_to(ROOT))


for bucket, side in LAUNCHER:
    # Legacy launcher icon (pre-adaptive devices and roundIcon fallback):
    # the mark scaled to fill the tile.
    save(mark(side).convert("RGB"), RES / f"mipmap-{bucket}" / "ic_launcher.png")
    # Adaptive foreground: transparent canvas, mark in the central 66dp safe
    # zone so launcher masks cannot crop the crescent or dot.
    save(placed(side, (side * 66) // 108, (0, 0, 0, 0)), RES / f"mipmap-{bucket}" / "ic_launcher_foreground.png")

for bucket, side in SPLASH:
    save(placed(side, (side * 120) // 288, PAPER).convert("RGB"), RES / f"drawable-{bucket}" / "splash_icon.png")

print("android icons regenerated from assets/branding mark")

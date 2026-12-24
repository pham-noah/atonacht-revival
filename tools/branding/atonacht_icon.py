#!/usr/bin/env python3
"""Atonacht's app icon, drawn from Atonacht's own mark.

    python3 tools/branding/atonacht_icon.py   # writes app-icon.png / .ico / -dev.png and -352.png

The mark is the `Logo` component in Atonacht's own `src/ui/common.tsx`:
a dark indigo square, a pale-lavender crescent (one circle cut by another),
and the blue dot that is the night light. This script is the only place the
geometry is spelled out; if the phone app's Logo changes, change it here too.

Needs Pillow. Everything is drawn at SS× the final size and reduced, so the
circle edges are smooth at 16 px and at 1024.
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parents[2]
BRAND = ROOT / "assets/branding"
SS = 16                                    # supersampling factor
SIZE = 1024

INK = (27, 30, 46, 255)                    # #1B1E2E — the square and the crescent's cut
MOON = (217, 212, 240, 255)                # #D9D4F0 — the crescent
LIGHT = (91, 157, 255, 255)                # #5B9DFF — the dot
ICO_SIZES = [16, 24, 32, 48, 64, 128, 256]


def mark(side: int) -> Image.Image:
    """The 64-unit mark scaled to `side` px, on a transparent canvas."""
    k = side / 64.0
    img = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([0, 0, side - 1, side - 1], radius=round(18 * k), fill=INK)
    d.ellipse([(28 - 20) * k, (34 - 20) * k, (28 + 20) * k, (34 + 20) * k], fill=MOON)
    d.ellipse([(37 - 17) * k, (27 - 17) * k, (37 + 17) * k, (27 + 17) * k], fill=INK)
    d.ellipse([(40 - 9) * k, (24 - 9) * k, (40 + 9) * k, (24 + 9) * k], fill=LIGHT)
    return img


def font(size: int) -> ImageFont.FreeTypeFont:
    for path, index in (("C:/Windows/Fonts/seguisb.ttf", 0), ("C:/Windows/Fonts/arialbd.ttf", 0),
                        ("/System/Library/Fonts/SFNSRounded.ttf", 0), ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 0)):
        try:
            return ImageFont.truetype(path, size, index=index)
        except OSError:
            continue
    raise SystemExit("no bold font found for the dev ribbon")


def dev(icon: Image.Image) -> Image.Image:
    """The preview build's icon: a blue 'dev' ribbon across the top-right corner."""
    w, h = icon.size
    layer = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    near, far = 0.62 * w, 0.96 * w          # distance along the 45° normal
    d = ImageDraw.Draw(layer)
    d.polygon([(near, 0), (far, 0), (w, w - far), (w, w - near)], fill=(10, 132, 255, 255))
    f = font(round(0.20 * w))
    word = Image.new("RGBA", (1, 1))
    x0, y0, x1, y1 = ImageDraw.Draw(word).textbbox((0, 0), "dev", font=f)
    word = Image.new("RGBA", (x1 - x0, y1 - y0), (0, 0, 0, 0))
    ImageDraw.Draw(word).text((-x0, -y0), "dev", font=f, fill=(255, 255, 255, 255))
    word = word.rotate(-45, resample=Image.BICUBIC, expand=True)
    # Centre the word on the ribbon's midline, at the corner.
    mid = (near + far) / 2
    cx, cy = w - 0.5 * mid, 0.5 * mid
    layer.paste(word, (round(cx - word.width / 2), round(cy - word.height / 2)), word)
    layer.putalpha(Image.composite(layer.getchannel("A"), Image.new("L", (w, h), 0),
                                   icon.getchannel("A")))
    return Image.alpha_composite(icon, layer)


icon = mark(SIZE * 4).resize((SIZE, SIZE), Image.LANCZOS)
icon.save(BRAND / "app-icon.png", optimize=True)
print((BRAND / "app-icon.png").relative_to(ROOT))

icon.save(BRAND / "app-icon.ico", sizes=[(s, s) for s in ICO_SIZES])
print((BRAND / "app-icon.ico").relative_to(ROOT))

# The 352px copy embedded in the binary (About page, tray, macOS bare binary).
icon.resize((352, 352), Image.LANCZOS).save(BRAND / "app-icon-352.png", optimize=True)
print((BRAND / "app-icon-352.png").relative_to(ROOT))

dev(icon).save(BRAND / "app-icon-dev.png", optimize=True)
print((BRAND / "app-icon-dev.png").relative_to(ROOT))

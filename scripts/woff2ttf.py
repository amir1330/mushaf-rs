#!/usr/bin/env python3
"""Decompress the bundled woff2 fonts to ttf (iced/egui need ttf/otf)."""
from pathlib import Path

from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent

for src in sorted((ROOT / "data/fonts").glob("*.woff2")):
    dst = src.with_suffix(".ttf")
    if dst.exists():
        continue
    font = TTFont(src)
    font.flavor = None
    font.save(dst)
    print(f"font: {dst.name}")

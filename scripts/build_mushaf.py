#!/usr/bin/env python3
"""Build the official Madinah mushaf pages and ayah hit-boxes.

Pages: PDF 2..605 of the King Fahd 15-line edition -> data/pages/001..604.webp
Hitboxes: the Quran Android `ayahinfo` glyph database (real word/glyph bounds
for the same 604-page Madinah text) -> ayah_segments in data/quran.db.

This mirrors what Quran Android does: group glyph bounds by ayah and line,
union the x bounds per line, and align the result with the line on the page.

Build dependencies: pillow, numpy, pdftoppm (poppler).
"""
from __future__ import annotations

import argparse
import json
import shutil
import sqlite3
import subprocess
import tempfile
import urllib.request
import zipfile
from pathlib import Path

import cv2
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
PDF_URL = "https://archive.org/download/quran-madinah/quran-madina.pdf"
AYAHINFO_URL = "https://files.quran.app/hafs/madani/databases/ayahinfo/ayahinfo_1920.zip"
AYAHINFO_WIDTH = 1920.0

# PDF has 622 pages: cover + 604 mushaf pages (PDF 2..605) + back matter.
PDF_FIRST = 2
# White mushaf sheet inside the 200 dpi PDF render (1700x2200).
CROP = (155, 17, 1546, 2183)

SEGMENTS_SQL = """
CREATE TABLE IF NOT EXISTS ayah_segments (
    page INTEGER NOT NULL,
    surah INTEGER NOT NULL,
    ayah INTEGER NOT NULL,
    x0 REAL NOT NULL,
    y0 REAL NOT NULL,
    x1 REAL NOT NULL,
    y1 REAL NOT NULL
);
CREATE INDEX IF NOT EXISTS ayah_segments_page ON ayah_segments(page);
CREATE INDEX IF NOT EXISTS ayah_segments_ayah ON ayah_segments(surah, ayah);
"""


def log(*a):
    print(*a, flush=True)


def download(url: str, dest: Path):
    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp = dest.with_suffix(dest.suffix + ".part")
    log(f"  GET {url}")
    with urllib.request.urlopen(url, timeout=180) as r, open(tmp, "wb") as f:
        shutil.copyfileobj(r, f)
    tmp.replace(dest)


def ensure_pdf(pdf: Path):
    if not pdf.exists():
        download(PDF_URL, pdf)


def ensure_ayahinfo(db: Path):
    if db.exists():
        return
    zip_path = db.with_suffix(".zip")
    if not zip_path.exists():
        download(AYAHINFO_URL, zip_path)
    with zipfile.ZipFile(zip_path) as z:
        names = [n for n in z.namelist() if n.endswith(".db")]
        if not names:
            raise SystemExit("no .db inside ayahinfo zip")
        with z.open(names[0]) as src, open(db, "wb") as out:
            shutil.copyfileobj(src, out)
    log(f"  ayahinfo: {db}")


def build_pages(pdf: Path, pages_dir: Path, jpg_dir: Path | None, force: bool):
    pages_dir.mkdir(parents=True, exist_ok=True)
    if not force and (pages_dir / "604.webp").exists() and (pages_dir / "001.webp").exists():
        log("pages: already built")
        return
    rendered: Path | None = jpg_dir
    temp_rendered = False
    if rendered is None:
        rendered = Path(tempfile.mkdtemp(prefix="mushaf-jpg-"))
        temp_rendered = True
        ensure_pdf(pdf)
        log("rendering 604 pages from the official PDF at 200 dpi…")
        subprocess.run(
            ["pdftoppm", "-f", str(PDF_FIRST), "-l", "605", "-r", "200",
             "-jpeg", "-jpegopt", "quality=95", str(pdf), str(rendered / "p")],
            check=True,
        )
    log("cropping and encoding pages…")
    for p in range(1, 605):
        dest = pages_dir / f"{p:03}.webp"
        if dest.exists() and not force:
            continue
        src = rendered / f"p-{p + PDF_FIRST - 1:03}.jpg"
        im = Image.open(src).convert("RGB").crop(CROP)
        im.save(dest, "WEBP", quality=90, method=6)
        if p % 50 == 0:
            log(f"  {p}/604")
    if temp_rendered:
        shutil.rmtree(rendered, ignore_errors=True)


def line_grid(slots: int):
    if slots <= 8:
        return 0.3485, 0.06228
    return 0.04895, 0.06102


def marker_at(colored: np.ndarray, ya: int, yb: int, boundary: float):
    """The end-of-ayah rosette that sits at a boundary between two ayahs."""
    h, w = colored.shape[:2]
    xa = max(0, int((boundary - 0.14) * w))
    xb = min(w, int((boundary + 0.06) * w))
    sub = colored[ya:yb, xa:xb]
    if sub.size == 0:
        return None
    sub = cv2.dilate(sub, np.ones((5, 5), np.uint8))
    n, _lab, stats, _cent = cv2.connectedComponentsWithStats(sub, 8)
    cands = []
    for i in range(1, n):
        x, y, bw, bh, area = stats[i]
        fw, fh = bw / w, bh / h
        if not (0.024 <= fw <= 0.075 and 0.014 <= fh <= 0.055 and area >= 300):
            continue
        bx0 = (x + xa) / w
        bx1 = (x + bw + xa) / w
        if bx0 > boundary + 0.02:
            continue
        cands.append((area, abs((bx0 + bx1) / 2.0 - boundary), bx0, bx1))
    if not cands:
        return None
    # A rosette can break into several components (ring, petals, dots): keep
    # the ones that are large enough to be the whole rosette, then take the
    # one closest to the boundary.
    max_area = max(c[0] for c in cands)
    cands = [c for c in cands if c[0] >= max_area * 0.5]
    cands.sort(key=lambda c: c[1])
    return (cands[0][2], cands[0][3])


def build_rects(db: Path, ayahinfo: Path, pages_dir: Path):
    conn = sqlite3.connect(db)
    conn.execute("PRAGMA journal_mode=WAL")
    conn.executescript(SEGMENTS_SQL)
    conn.execute("DELETE FROM ayah_segments")

    info = sqlite3.connect(f"file:{ayahinfo}?mode=ro", uri=True)
    total_segments = 0
    missing = []
    for page in range(1, 605):
        # Real glyph bounds from Quran Android's ayahinfo db, grouped the same
        # way PageGlyphsCoords.getBoundsForAyah does: per line, union of the
        # ayah's glyphs.
        rows = info.execute(
            """SELECT line_number, sura_number, ayah_number, MIN(min_x), MAX(max_x)
               FROM glyphs WHERE page_number = ?
               GROUP BY line_number, sura_number, ayah_number
               ORDER BY line_number, MAX(max_x) DESC""",
            (page,),
        ).fetchall()
        if not rows:
            missing.append(page)
            continue

        im = np.asarray(Image.open(pages_dir / f"{page:03}.webp").convert("RGB"))
        hsv = cv2.cvtColor(im, cv2.COLOR_RGB2HSV)
        colored = ((hsv[:, :, 1] > 18) & (hsv[:, :, 2] > 60)).astype(np.uint8)
        h, w = colored.shape[:2]

        slots = 8 if page <= 2 else 15
        top, slot = line_grid(slots)
        by_line = {}
        for line, surah, ayah, x0, x1 in rows:
            if 1 <= line <= slots:
                by_line.setdefault(line, []).append(
                    (surah, ayah, x0 / AYAHINFO_WIDTH, x1 / AYAHINFO_WIDTH)
                )
        # Text column of the page: full-width lines are flushed to it so all
        # their highlights end on the same vertical line.
        col_x0 = min(x0 for line_rows in by_line.values() for _, _, x0, _ in line_rows)
        col_x1 = max(x1 for line_rows in by_line.values() for _, _, _, x1 in line_rows)

        seg_rows = []
        for line, line_rows in by_line.items():
            # Right-to-left reading order: the rightmost run is read first.
            line_rows.sort(key=lambda r: -r[3])
            y0 = top + (line - 1) * slot
            y1 = top + line * slot
            # End-of-ayah rosettes sit between two ayahs on a shared line.
            # They belong to the ayah that ends there, so the band boundary
            # must pass left of the rosette. Detect them from the page pixels.
            if len(line_rows) > 1:
                ya, yb = int(y0 * h), int(y1 * h)
                for i in range(len(line_rows) - 1):
                    b = line_rows[i][2]
                    blob = marker_at(colored, ya, yb, b)
                    if blob is None:
                        continue
                    bx0, _bx1 = blob
                    if bx0 < b - 0.002 and bx0 >= line_rows[i + 1][2] - 0.005:
                        surah, ayah, _, x1 = line_rows[i]
                        line_rows[i] = (surah, ayah, bx0, x1)
                        surah, ayah, x0, _ = line_rows[i + 1]
                        line_rows[i + 1] = (surah, ayah, x0, bx0)
            # Adjacent ayahs on one line share one boundary: no overlap and no
            # gap between their bands.
            for i in range(len(line_rows) - 1):
                _, _, boundary, _ = line_rows[i]
                surah, ayah, x0, _ = line_rows[i + 1]
                line_rows[i + 1] = (surah, ayah, x0, boundary)
            for idx, (surah, ayah, x0, x1) in enumerate(line_rows):
                if idx == 0:
                    x1 = x1 + 0.0015
                if idx == len(line_rows) - 1:
                    x0 = x0 - 0.0015
                if x1 >= col_x1 - 0.004:
                    x1 = col_x1
                if x0 <= col_x0 + 0.004:
                    x0 = col_x0
                x0 = max(0.0, x0)
                x1 = min(1.0, x1)
                if x1 > x0:
                    seg_rows.append((page, surah, ayah, x0, y0, x1, y1))
        conn.executemany(
            "INSERT INTO ayah_segments (page,surah,ayah,x0,y0,x1,y1) VALUES (?,?,?,?,?,?,?)",
            seg_rows,
        )
        total_segments += len(seg_rows)
        if page % 50 == 0:
            log(f"  hitboxes {page}/604")

    conn.commit()
    covered = conn.execute(
        "SELECT COUNT(DISTINCT printf('%d:%d', surah, ayah)) FROM ayah_segments"
    ).fetchone()[0]
    bad = conn.execute(
        "SELECT COUNT(*) FROM ayah_segments WHERE x0 < 0 OR x1 > 1 OR y0 < 0 OR y1 > 1 OR x0 >= x1 OR y0 >= y1"
    ).fetchone()[0]
    conn.close()
    info.close()
    log(f"hitboxes: {total_segments} segments, {covered} ayahs, {len(missing)} pages without glyphs, {bad} invalid")
    if missing:
        log(f"  pages without glyphs: {missing[:20]}{'…' if len(missing) > 20 else ''}")
    if covered != 6236:
        log(f"  WARNING: expected 6236 ayahs, got {covered}")
    if bad:
        raise SystemExit("invalid coordinates")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--pdf", type=Path, default=ROOT / "data/raw/mushaf.pdf")
    ap.add_argument("--pages", type=Path, default=ROOT / "data/pages")
    ap.add_argument("--db", type=Path, default=ROOT / "data/quran.db")
    ap.add_argument("--ayahinfo", type=Path, default=ROOT / "data/raw/ayahinfo_1920.db")
    ap.add_argument("--jpg-dir", type=Path, default=None,
                    help="already rendered PDF pages p-002.jpg…p-605.jpg")
    ap.add_argument("--skip-images", action="store_true")
    ap.add_argument("--force", action="store_true")
    args = ap.parse_args()

    if not args.db.exists():
        raise SystemExit(f"{args.db} not found — run quran-seed first")
    ensure_ayahinfo(args.ayahinfo)
    if not args.skip_images:
        build_pages(args.pdf, args.pages, args.jpg_dir, args.force)
    build_rects(args.db, args.ayahinfo, args.pages)


if __name__ == "__main__":
    main()

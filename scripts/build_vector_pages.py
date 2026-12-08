#!/usr/bin/env python3
"""Сборка страниц мусхафа и разметки аятов из векторных исходников 1441 H.

Для каждой страницы:
  * рендер .ai (вектор) → PNG в памяти;
  * зелёная рамка листа = границы страницы;
  * зелёные медальоны = концы аятов (номер внутри);
  * строки текста = 15 полос по тёмной маске;
  * сегменты: идём сверху вниз, внутри строки справа налево, режем по медальонам.

Пишет:
  data/pages/NNN.webp          — страница (1200×1843)
  data/quran_vec.db (таблица)  — нет, пишем сразу в data/quran.db: ayah_segments

Запуск:
  .venv/bin/python scripts/build_vector_pages.py --from 1 --to 604
"""

import argparse
import os
import sqlite3
import sys
import time

import cv2
import numpy as np
import pymupdf

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
AI_DIR = os.environ.get("QURAN_AI_DIR", "/tmp/mushaf_ai/1441-mushaf-hafs-ai")
DB = os.path.join(os.environ.get("QURAN_ROOT", ROOT), "data/quran.db")
OUT_DIR = os.path.join(os.environ.get("QURAN_ROOT", ROOT), "data/pages")

DPI = 300
OUT_W = 1200
OUT_H = 1843
DRAW_DEBUG = os.environ.get("QURAN_DEBUG_PAGES")


def render(page: int) -> np.ndarray:
    doc = pymupdf.open(f"{AI_DIR}/{page:03}___Hafs39__DM.ai")
    pix = doc[0].get_pixmap(matrix=pymupdf.Matrix(DPI / 72, DPI / 72), alpha=False)
    img = np.frombuffer(pix.samples, dtype=np.uint8).reshape(pix.height, pix.width, pix.n)
    return img[:, :, :3].copy()


def green_mask(img: np.ndarray) -> np.ndarray:
    a = img.astype(int)
    return ((a[:, :, 1] > a[:, :, 0] + 15) & (a[:, :, 1] > a[:, :, 2] + 10)).astype(np.uint8)


def page_box(green: np.ndarray, img: np.ndarray | None = None) -> tuple[int, int, int, int]:
    """Границы листа: крупнейшая зелёная рамка, иначе — bbox всей графики."""
    n, lab, stats, _ = cv2.connectedComponentsWithStats(green, 8)
    img_h, img_w = green.shape
    if n <= 1:
        return 0, 0, img_w, img_h
    best = None
    for i in range(1, n):
        x, y, w, h, area = (int(v) for v in stats[i, :5])
        if w > img_w * 0.6 and h > img_h * 0.6:
            if best is None or w * h > best[2] * best[3]:
                best = (x, y, w, h)
    if best is None and img is not None:
        dark = img.min(axis=2) < 242
        ys, xs = np.where(dark)
        best = (int(xs.min()), int(ys.min()), int(xs.max() - xs.min()), int(ys.max() - ys.min()))
    if best is None:
        i = max(range(1, n), key=lambda k: stats[k, 4])
        best = tuple(int(v) for v in stats[i, :4])
    x, y, w, h = best
    pad_x, pad_y = int(w * 0.015), int(h * 0.012)
    return max(0, x - pad_x), max(0, y - pad_y), min(img_w, x + w + pad_x), min(img_h, y + h + pad_y)


def rosettes(green: np.ndarray, box) -> list[tuple[float, float, int, int]]:
    x0, y0, x1, y1 = box
    mask = np.zeros_like(green)
    mask[y0:y1, x0:x1] = green[y0:y1, x0:x1]
    n, lab, stats, cent = cv2.connectedComponentsWithStats(mask, 8)
    out = []
    for i in range(1, n):
        x, y, w, h, area = stats[i]
        if not (900 <= area <= 9000):
            continue
        if not (30 <= w <= 90 and 40 <= h <= 110):
            continue
        if not (0.55 <= w / h <= 1.05):
            continue
        out.append((float(cent[i][0]), float(cent[i][1]), int(w), int(h)))
    return out


def line_bands(text: np.ndarray, box) -> list[tuple[int, int]]:
    """Строки текста как локальные максимумы профиля чернил по строкам."""
    x0, y0, x1, y1 = box
    prof = text[y0:y1, x0 + 6 : x1 - 6].sum(axis=1).astype(float)
    if prof.max() < 10:
        return []
    prof = np.convolve(prof, np.ones(5) / 5, mode="same")
    prof /= prof.max()
    height = y1 - y0
    min_dist = max(40, int(height / 22))  # не больше 22 строк на страницу
    thr = 0.12

    peaks: list[int] = []
    for i in range(1, len(prof) - 1):
        if prof[i] <= thr or prof[i] < prof[i - 1] or prof[i] < prof[i + 1]:
            continue
        if peaks and i - peaks[-1] < min_dist:
            if prof[i] > prof[peaks[-1]]:
                peaks[-1] = i
            continue
        peaks.append(i)

    if len(peaks) > 1:
        pitch = float(np.median(np.diff(peaks)))
    else:
        pitch = height / 15
    bands = []
    for p in peaks:
        lo = p
        while lo > 0 and prof[lo] > 0.10:
            lo -= 1
        hi = p
        while hi < len(prof) - 1 and prof[hi] > 0.10:
            hi += 1
        lo = max(lo, int(p - pitch * 0.55))
        hi = min(hi, int(p + pitch * 0.50))
        # слишком высокая полоса = слипшиеся строки: режем по шагу
        hgt = hi - lo
        if hgt > pitch * 1.35:
            parts = max(1, round(hgt / pitch))
            step = hgt / parts
            for k in range(parts):
                bands.append((y0 + int(lo + k * step), y0 + int(lo + (k + 1) * step)))
        else:
            bands.append((y0 + lo, y0 + hi))
    # выравниваем высоту полос: одинаковая толщина, центр сохраняем
    if bands:
        med = float(np.median([b - a for a, b in bands]))
        out = []
        for a, b in bands:
            c = (a + b) / 2
            out.append((int(c - med / 2), int(c + med / 2)))
        bands = out
    return bands


def build(page: int):
    img = render(page)
    h, w, _ = img.shape
    gm = green_mask(img)
    box = page_box(gm, img)
    ros = rosettes(gm, box)

    gray = cv2.cvtColor(img, cv2.COLOR_RGB2GRAY)
    hsv = cv2.cvtColor(img, cv2.COLOR_RGB2HSV)
    text = (gray < 130) & (hsv[:, :, 1] < 110)
    bands = line_bands(text, box)
    if not (6 <= len(bands) <= 22):
        return None, f"строк {len(bands)}"

    con = sqlite3.connect(DB)
    ayahs = con.execute(
        "select surah, ayah from verses where page=? order by surah, ayah", (page,)
    ).fetchall()
    if not ayahs:
        con.close()
        return None, "нет аятов для страницы"
    con.close()
    # в мусхафе каждая страница заканчивается концом аята — хвоста быть не может
    order = list(ayahs)

    def band_of(y):
        for bi, (a, b) in enumerate(bands):
            if a - 12 <= y <= b + 30:
                return bi
        return None

    per_line: dict[int, list] = {}
    for r in ros:
        bi = band_of(r[1])
        if bi is not None:
            per_line.setdefault(bi, []).append(r)

    # текстовая протяжённость строки
    def line_x(bi):
        a, b = bands[bi]
        cols = text[a:b, box[0] : box[2]].sum(axis=0)
        xs = np.where(cols > 0)[0]
        if len(xs) == 0:
            return box[0], box[2]
        return box[0] + int(xs[0]), box[0] + int(xs[-1])

    segs = []  # (surah, ayah, x0, x1, band_index)
    ai = 0
    panel_r = box[2]
    panel_w = box[2] - box[0]
    for bi in range(len(bands)):
        left, right = line_x(bi)
        # басмала: короткая центрированная строка без медальона — не аят
        narrow = (right - left) < panel_w * 0.62
        centered = (right < panel_r - panel_w * 0.08) and (left > box[0] + panel_w * 0.08)
        if narrow and centered and not per_line.get(bi):
            continue
        items = sorted(per_line.get(bi, []), key=lambda r: -r[0])  # справа налево
        cursor = right
        for (cx, cy, rw, rh) in items:
            if ai >= len(order):
                break
            s, a = order[ai]
            left_edge = int(cx - rw / 2)
            # медальон принадлежит ТОЛЬКО аяту, который им заканчивается
            segs.append((s, a, left_edge, cursor, bi))
            cursor = left_edge - 2
            ai += 1
        if ai < len(order) and cursor - left > 8:
            s, a = order[ai]
            segs.append((s, a, left, cursor, bi))

    # обрезка страницы и нормализация
    x0, y0, x1, y1 = box
    cw, ch = x1 - x0, y1 - y0
    crop = img[y0:y1, x0:x1]
    page_img = cv2.resize(crop, (OUT_W, OUT_H), interpolation=cv2.INTER_AREA)

    norm = []
    for (s, a, xa, xb, bi) in segs:
        ny0 = (bands[bi][0] - y0) / ch
        ny1 = (bands[bi][1] - y0) / ch
        norm.append(
            (
                s,
                a,
                max(0.0, min(1.0, (xa - x0) / cw)),
                max(0.0, min(1.0, ny0)),
                max(0.0, min(1.0, (xb - x0) / cw)),
                max(0.0, min(1.0, ny1)),
            )
        )

    if DRAW_DEBUG:
        dbg = img.copy()
        palette = [(220, 40, 40), (40, 120, 220), (30, 150, 80), (200, 60, 200), (230, 150, 30)]
        for (s, a, xa, xb, bi) in segs:
            y0b, y1b = bands[bi]
            col = palette[(s * 31 + a) % len(palette)]
            cv2.rectangle(dbg, (xa, y0b), (xb, y1b), col, 3)
        os.makedirs(DRAW_DEBUG, exist_ok=True)
        cv2.imwrite(f"{DRAW_DEBUG}/{page:03}.png", cv2.cvtColor(dbg, cv2.COLOR_RGB2BGR))

    return (page_img, norm), None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--from", dest="start", type=int, default=1)
    ap.add_argument("--to", dest="end", type=int, default=604)
    ap.add_argument("--keep-old", action="store_true")
    args = ap.parse_args()

    os.makedirs(OUT_DIR, exist_ok=True)
    con = sqlite3.connect(DB)
    t0 = time.time()
    done = 0
    for page in range(args.start, args.end + 1):
        res, err = build(page)
        if res is None:
            print(f"{page:03}: {err}", flush=True)
            continue
        page_img, norm = res
        cv2.imwrite(
            f"{OUT_DIR}/{page:03}.webp",
            cv2.cvtColor(page_img, cv2.COLOR_RGB2BGR),
            [cv2.IMWRITE_WEBP_QUALITY, 90],
        )
        con.execute("delete from ayah_segments where page=?", (page,))
        con.executemany(
            "insert into ayah_segments (page,surah,ayah,x0,y0,x1,y1) values (?,?,?,?,?,?,?)",
            [(page, *row) for row in norm],
        )
        done += 1
        if done % 20 == 0:
            con.commit()
            el = time.time() - t0
            print(f"{page:03} ok ({done} страниц, {el:.0f}s)", flush=True)
    con.commit()
    con.close()
    print(f"готово: {done} страниц за {time.time()-t0:.0f}s", flush=True)


if __name__ == "__main__":
    sys.exit(main())

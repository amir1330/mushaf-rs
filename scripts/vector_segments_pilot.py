#!/usr/bin/env python3
"""Пилот: построить геометрию аятов (segments) по векторным страницам 1441 H.

Идея: в этом издании номера аятов — зелёные медальоны, которые лежат на той же
строке, где заканчивается аят. Значит:
  1) берём векторную страницу, рендерим;
  2) зелёная маска → центры медальонов;
  3) тёмная маска → 15 строк текста;
  4) идём по странице сверху вниз, внутри строки — справа налево,
     и режем строку по медальонам: текст справа от медальона — его аят.
"""

import json
import sqlite3
import sys

import cv2
import numpy as np
import pymupdf

ROOT = "/home/amir1330/projects/quran-reader"
AI = "/tmp/mushaf_ai/1441-mushaf-hafs-ai"
DB = f"{ROOT}/data/quran.db"
DPI = 300


def render(page: int) -> np.ndarray:
    doc = pymupdf.open(f"{AI}/{page:03}___Hafs39__DM.ai")
    pix = doc[0].get_pixmap(matrix=pymupdf.Matrix(DPI / 72, DPI / 72), alpha=False)
    img = np.frombuffer(pix.samples, dtype=np.uint8).reshape(pix.height, pix.width, pix.n)
    return img[:, :, :3].copy()


def page_ayahs(page: int) -> list[tuple[int, int]]:
    con = sqlite3.connect(DB)
    rows = con.execute(
        "select surah, ayah from verses where page=? order by surah, ayah", (page,)
    ).fetchall()
    con.close()
    return rows


def find_frame(green: np.ndarray) -> tuple[int, int, int, int]:
    """Внешняя зелёная рамка листа — по ней обрезаем страницу."""
    n, lab, stats, _ = cv2.connectedComponentsWithStats(green.astype(np.uint8), 8)
    best = max(range(1, n), key=lambda i: stats[i, 4])
    x, y, w, h = stats[best, 0], stats[best, 1], stats[best, 2], stats[best, 3]
    return int(x), int(y), int(x + w), int(y + h)


def rosettes(green: np.ndarray, box) -> list[tuple[float, float, int, int]]:
    x0, y0, x1, y1 = box
    mask = np.zeros_like(green, dtype=np.uint8)
    mask[y0:y1, x0:x1] = green[y0:y1, x0:x1]
    n, lab, stats, cent = cv2.connectedComponentsWithStats(mask, 8)
    out = []
    for i in range(1, n):
        x, y, w, h, area = stats[i]
        if area < 900 or area > 9000:
            continue
        if not (30 <= w <= 90 and 40 <= h <= 110):
            continue
        if not (0.55 <= w / h <= 1.05):
            continue
        out.append((float(cent[i][0]), float(cent[i][1]), int(w), int(h)))
    return out


def line_bands(img: np.ndarray, box) -> list[tuple[int, int]]:
    x0, y0, x1, y1 = box
    g = cv2.cvtColor(img, cv2.COLOR_RGB2GRAY)
    hsv = cv2.cvtColor(img, cv2.COLOR_RGB2HSV)
    # текст — тёмный и не цветной
    text = (g < 130) & (hsv[:, :, 1] < 110)
    prof = text[y0:y1, x0 + 6 : x1 - 6].sum(axis=1).astype(float)
    if prof.max() < 10:
        return []
    prof = prof / prof.max()
    # автокорреляция для оценки шага строки
    ac = np.correlate(prof, prof, "full")[len(prof) - 1 :]
    lo, hi = int(len(prof) / 20), int(len(prof) / 10)
    pitch = lo + int(np.argmax(ac[lo:hi])) if hi > lo else 0
    if pitch <= 0:
        pitch = (y1 - y0) // 16
    bands = []
    thr = 0.18
    i = 0
    while i < len(prof):
        if prof[i] > thr:
            j = i
            while j < len(prof) and prof[j] > thr:
                j += 1
            bands.append((y0 + i, y0 + j))
            i = j
        else:
            i += 1
    # склеиваем близкие полосы, пока не получим ожидаемое число строк
    merged = True
    while merged and len(bands) > 15:
        merged = False
        gaps = [(bands[k + 1][0] - bands[k][1], k) for k in range(len(bands) - 1)]
        if not gaps:
            break
        gap, k = min(gaps)
        if gap < pitch * 0.25:
            bands[k] = (bands[k][0], bands[k + 1][1])
            del bands[k + 1]
            merged = True
    return bands


def build(page: int, debug_path=None):
    img = render(page)
    h, w, _ = img.shape
    a = img.astype(int)
    green = ((a[:, :, 1] > a[:, :, 0] + 15) & (a[:, :, 1] > a[:, :, 2] + 10)).astype(np.uint8)
    box = find_frame(green)
    ros = rosettes(green, box)
    bands = line_bands(img, box)
    ayahs = page_ayahs(page)

    # какая строка у медальона
    def band_of(y):
        for bi, (a, b) in enumerate(bands):
            if a - 10 <= y <= b + 30:
                return bi
        return None

    per_line: dict[int, list[tuple[float, float, int, int]]] = {}
    for r in ros:
        bi = band_of(r[1])
        if bi is not None:
            per_line.setdefault(bi, []).append(r)

    # текстовая протяжённость строки
    g = cv2.cvtColor(img, cv2.COLOR_RGB2GRAY)
    hsv = cv2.cvtColor(img, cv2.COLOR_RGB2HSV)
    text = (g < 130) & (hsv[:, :, 1] < 110)

    def line_x(bi):
        a, b = bands[bi]
        cols = text[a:b, box[0] : box[2]].sum(axis=0)
        xs = np.where(cols > 0)[0]
        if len(xs) == 0:
            return box[0], box[2]
        return box[0] + int(xs[0]), box[0] + int(xs[-1])

    # сборка сегментов: сверху вниз, внутри строки справа налево
    segs = []  # (surah, ayah, x0, x1, band_index)
    order = [(s, a) for (s, a) in ayahs]
    ai = 0
    for bi in range(len(bands)):
        left, right = line_x(bi)
        items = sorted(per_line.get(bi, []), key=lambda r: -r[0])  # RTL
        cursor = right
        for (cx, cy, rw, rh) in items:
            if ai >= len(order):
                break
            s, a = order[ai]
            segs.append((s, a, int(cx - rw / 2) + 2, cursor, bi))
            cursor = int(cx + rw / 2) - 2
            ai += 1
        if ai < len(order) and cursor > left:
            s, a = order[ai]
            segs.append((s, a, left, cursor, bi))

    if debug_path:
        out = img.copy()
        palette = [
            (220, 40, 40), (40, 120, 220), (30, 150, 80), (200, 60, 200),
            (230, 150, 30), (30, 190, 200), (120, 80, 220), (200, 200, 40),
        ]
        for (s, a, xa, xb, bi) in segs:
            y0, y1 = bands[bi]
            col = palette[(s * 31 + a) % len(palette)]
            cv2.rectangle(out, (xa, y0), (xb, y1), col, -1)
        out = cv2.addWeighted(out, 0.45, img, 0.55, 0)
        for (s, a, xa, xb, bi) in segs:
            y0, y1 = bands[bi]
            col = palette[(s * 31 + a) % len(palette)]
            cv2.rectangle(out, (xa, y0), (xb, y1), col, 2)
        cv2.imwrite(debug_path, cv2.cvtColor(out, cv2.COLOR_RGB2BGR))

    return {
        "page": page,
        "size": (w, h),
        "box": box,
        "bands": bands,
        "rosettes": ros,
        "ayahs": ayahs,
        "raw_segs": segs,
    }


if __name__ == "__main__":
    page = int(sys.argv[1]) if len(sys.argv) > 1 else 42
    r = build(page)
    print(json.dumps({k: v for k, v in r.items() if k != "raw_segs"}, ensure_ascii=False)[:800])
    print("segs", len(r["raw_segs"]))
    for s in r["raw_segs"][:20]:
        print(s)

#!/usr/bin/env python3
"""Erzeugt das Programm-Icon von „Compressed PDF“ als PNG (ohne Zusatzpakete).

Motiv: abgerundetes Quadrat mit rotem Farbverlauf (Karmin → Zinnober), wie die
Icons von Leveled Audio und Ducked Audio aufgebaut. Darauf ein weißes Dokument
mit Eselsohr und Textzeilen, oben und unten von zwei Pfeilen zusammengedrückt.

Aufruf:  scripts/make-icon.py [Größe] [Ziel.png]
  Default: 1024 → assets/icon.png
"""
import math
import os
import struct
import sys
import zlib

SIZE = int(sys.argv[1]) if len(sys.argv) > 1 else 1024
OUT = sys.argv[2] if len(sys.argv) > 2 else os.path.join(
    os.path.dirname(__file__), "..", "assets", "icon.png")

S = SIZE / 1024.0
TOP = (0xB7, 0x1C, 0x2C)     # Karmin
BOTTOM = (0xE8, 0x5D, 0x3A)  # Zinnober
WHITE = (0xFF, 0xFF, 0xFF)
LINE = (0xE7, 0xB4, 0xB0)
FOLD = (0xF3, 0xCF, 0xCB)

buf = [[0.0, 0.0, 0.0, 0.0] for _ in range(SIZE * SIZE)]


def rrect_sd(px, py, x0, y0, x1, y1, r):
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    hx, hy = (x1 - x0) / 2 - r, (y1 - y0) / 2 - r
    dx, dy = abs(px - cx) - hx, abs(py - cy) - hy
    return math.hypot(max(dx, 0.0), max(dy, 0.0)) + min(max(dx, dy), 0.0) - r


def cov(sd):
    return min(max(0.5 - sd, 0.0), 1.0)


def blend(x, y, rgb, a):
    if a <= 0:
        return
    p = buf[y * SIZE + x]
    na = a + p[3] * (1 - a)
    for i in range(3):
        p[i] = (rgb[i] * a + p[i] * p[3] * (1 - a)) / na if na > 0 else 0
    p[3] = na


def shape(x0, y0, x1, y1, r, color, alpha=1.0, grad=False):
    x0, y0, x1, y1, r = (v * S for v in (x0, y0, x1, y1, r))
    for y in range(max(0, int(y0) - 1), min(SIZE, int(y1) + 2)):
        t = (y - y0) / max(y1 - y0, 1)
        for x in range(max(0, int(x0) - 1), min(SIZE, int(x1) + 2)):
            a = cov(rrect_sd(x + 0.5, y + 0.5, x0, y0, x1, y1, r)) * alpha
            if a <= 0:
                continue
            if grad:
                u = min(max(0.75 * t + 0.25 * (x - x0) / max(x1 - x0, 1), 0), 1)
                rgb = tuple(TOP[i] + (BOTTOM[i] - TOP[i]) * u for i in range(3))
            else:
                rgb = color
            blend(x, y, rgb, a)


def polygon(pts, color, alpha=1.0, grad=False):
    """Konvexes Polygon mit 4×4-Überabtastung (Koordinaten im 1024er-Raster)."""
    pts = [(px * S, py * S) for px, py in pts]
    xs, ys = [p[0] for p in pts], [p[1] for p in pts]

    def inside(px, py):
        sign = 0
        for i in range(len(pts)):
            (ax, ay), (bx, by) = pts[i], pts[(i + 1) % len(pts)]
            c = (bx - ax) * (py - ay) - (by - ay) * (px - ax)
            if c != 0:
                if sign == 0:
                    sign = 1 if c > 0 else -1
                elif (c > 0) != (sign > 0):
                    return False
        return True

    for y in range(max(0, int(min(ys)) - 1), min(SIZE, int(max(ys)) + 2)):
        for x in range(max(0, int(min(xs)) - 1), min(SIZE, int(max(xs)) + 2)):
            n = sum(inside(x + (i + 0.5) / 4, y + (j + 0.5) / 4) for i in range(4) for j in range(4))
            if n:
                blend(x, y, color, alpha * n / 16)


# Schatten und Grundfläche (Apple-Raster: 824 px Körper bei 1024 px)
shape(100, 112, 924, 936, 185, (0, 0, 0), alpha=0.18)
shape(100, 100, 924, 924, 185, None, grad=True)

# Dokument mit Eselsohr
PX0, PY0, PX1, PY1, EAR = 330, 270, 694, 754, 110
shape(PX0 + 6, PY0 + 14, PX1 + 6, PY1 + 14, 28, (0, 0, 0), alpha=0.16)
polygon([(PX0, PY0 + 28), (PX0 + 28, PY0), (PX1 - EAR, PY0), (PX1, PY0 + EAR),
         (PX1, PY1 - 28), (PX1 - 28, PY1), (PX0 + 28, PY1), (PX0, PY1 - 28)], WHITE)
polygon([(PX1 - EAR, PY0), (PX1 - EAR, PY0 + EAR), (PX1, PY0 + EAR)], FOLD)
# Textzeilen
for k, w in enumerate([0.62, 0.86, 0.78, 0.86, 0.70, 0.86, 0.52]):
    y = PY0 + 150 + k * 60
    shape(PX0 + 52, y, PX0 + 52 + (PX1 - PX0 - 104) * w, y + 22, 11, LINE)

# Zwei Pfeile, die das Dokument von oben und unten zusammendrücken
for (tip, base) in [(PY0 - 34, PY0 - 150), (PY1 + 34, PY1 + 150)]:
    d = 1 if tip > base else -1
    polygon([(512 - 96, base + d * 10), (512 + 96, base + d * 10), (512, tip)], WHITE, alpha=0.95)


def png(path):
    raw = bytearray()
    for y in range(SIZE):
        raw.append(0)
        for x in range(SIZE):
            p = buf[y * SIZE + x]
            raw += bytes((round(p[0]), round(p[1]), round(p[2]), round(p[3] * 255)))

    def chunk(t, d):
        c = struct.pack(">I", len(d)) + t + d
        return c + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)

    data = b"\x89PNG\r\n\x1a\n"
    data += chunk(b"IHDR", struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0))
    data += chunk(b"IDAT", zlib.compress(bytes(raw), 9))
    data += chunk(b"IEND", b"")
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    with open(path, "wb") as f:
        f.write(data)


png(OUT)
print(OUT)

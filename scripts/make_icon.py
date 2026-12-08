#!/usr/bin/env python3
"""アプリアイコン（app/icons/icon.png と icon.icns）を生成する。外部ライブラリ不要。"""
import math
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "app", "icons")


def seg_dist(px, py, ax, ay, bx, by):
    dx, dy = bx - ax, by - ay
    t = max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)))
    return math.hypot(px - (ax + t * dx), py - (ay + t * dy))


def render(size):
    s = size / 1024.0
    margin, radius = 100 * s, 180 * s
    lo, hi = margin, size - margin
    strokes = [
        ((420, 330), (250, 512), (420, 694)),  # <
        ((604, 330), (774, 512), (604, 694)),  # >
    ]
    width = 62 * s
    rows = []
    for y in range(size):
        row = bytearray([0])
        for x in range(size):
            px, py = x + 0.5, y + 0.5
            # 角丸四角形までの符号付き距離
            qx = max(lo + radius - px, px - (hi - radius), 0)
            qy = max(lo + radius - py, py - (hi - radius), 0)
            d = math.hypot(qx, qy) - radius
            a = max(0.0, min(1.0, 0.5 - d))
            if a == 0:
                row += b"\0\0\0\0"
                continue
            t = (py - lo) / (hi - lo)
            r, g, b = 30 + 10 * t, 41 + 12 * t, 59 + 20 * t
            sd = min(
                seg_dist(px, py, p[0] * s, p[1] * s, q[0] * s, q[1] * s)
                for (p0, p1, p2) in strokes
                for (p, q) in ((p0, p1), (p1, p2))
            )
            ca = max(0.0, min(1.0, width / 2 - sd + 0.5))
            cr, cg, cb = 125, 211, 252
            r, g, b = r + (cr - r) * ca, g + (cg - g) * ca, b + (cb - b) * ca
            row += bytes([int(r), int(g), int(b), int(a * 255)])
        rows.append(bytes(row))
    raw = zlib.compress(b"".join(rows), 9)

    def chunk(tag, data):
        c = struct.pack(">I", len(data)) + tag + data
        return c + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    ihdr = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", raw) + chunk(b"IEND", b"")


def main():
    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, "icon.png"), "wb") as f:
        f.write(render(512))
    if shutil.which("iconutil") is None:
        print("iconutil が無いため icns は作りません", file=sys.stderr)
        return
    with tempfile.TemporaryDirectory() as tmp:
        iconset = os.path.join(tmp, "icon.iconset")
        os.makedirs(iconset)
        for base in (16, 32, 128, 256, 512):
            for scale in (1, 2):
                px = base * scale
                name = f"icon_{base}x{base}{'@2x' if scale == 2 else ''}.png"
                with open(os.path.join(iconset, name), "wb") as f:
                    f.write(render(px))
        subprocess.run(["iconutil", "-c", "icns", iconset, "-o", os.path.join(OUT, "icon.icns")], check=True)


if __name__ == "__main__":
    main()

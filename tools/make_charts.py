#!/usr/bin/env python3
"""Generate the synthetic test charts (P0-8) into testdata/charts/.

The charts are deterministic and generated with the Python standard library
only (struct + zlib), so nobody needs Pillow to reproduce them. They are
committed because they are small and the golden harness reads them on every
run. Run this again only when a chart definition changes; then update the
goldens with `just golden-update`.

Chart set (docs/09 §3, docs/09 §4):
  gray_ramp_1024x256.png   16 steps + continuous ramp (tone/quantisation)
  color_patches_768x512.png 24 reference patches (colour/vibrance)
  siemens_star_1024.png    radial star + rings (sharpening/halos)
  noise_patch_512.png      deterministic noise (denoise/noise estimate)
"""

from __future__ import annotations

import math
import struct
import zlib
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "testdata" / "charts"


def write_png(path: Path, width: int, height: int, rows: list[bytes]) -> None:
    assert len(rows) == height and all(len(r) == width * 3 for r in rows)

    def chunk(tag: bytes, data: bytes) -> bytes:
        body = tag + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    raw = b"".join(b"\x00" + row for row in rows)
    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(raw, 9))
    png += chunk(b"IEND", b"")
    path.write_bytes(png)


def clamp8(v: float) -> int:
    return max(0, min(255, int(round(v))))


def gray_ramp(width: int = 1024, height: int = 256) -> list[bytes]:
    rows = []
    for y in range(height):
        row = bytearray()
        for x in range(width):
            if y < height // 2:
                # 16 steps of 8-bit gray.
                step = x * 16 // width
                v = step * 255 // 15
            else:
                # Continuous ramp.
                v = x * 255 // (width - 1)
            row += bytes((v, v, v))
        rows.append(bytes(row))
    return rows


# sRGB approximations of the 24-patch reference chart (row-major, 6x4). These
# are our own rendering targets; no vendor profile is copied (CLAUDE.md §6
# rule 2 and docs/10).
PATCHES = [
    (115, 82, 68), (194, 150, 130), (98, 122, 157), (87, 108, 67),
    (133, 128, 177), (103, 189, 170),
    (214, 126, 44), (80, 91, 166), (193, 90, 99), (94, 60, 108),
    (157, 188, 64), (224, 163, 46),
    (56, 61, 150), (70, 148, 73), (175, 54, 60), (231, 199, 31),
    (187, 86, 149), (8, 133, 161),
    (243, 243, 242), (200, 200, 200), (160, 160, 160), (122, 122, 121),
    (85, 85, 85), (52, 52, 52),
]


def color_patches(width: int = 768, height: int = 512) -> list[bytes]:
    cols, rows_n = 6, 4
    pad = 12
    cell_w = (width - pad * (cols + 1)) // cols
    cell_h = (height - pad * (rows_n + 1)) // rows_n
    rows = []
    for y in range(height):
        row = bytearray()
        for x in range(width):
            cx = (x - pad) // (cell_w + pad)
            cy = (y - pad) // (cell_h + pad)
            inside_x = pad + cx * (cell_w + pad) <= x < pad + cx * (cell_w + pad) + cell_w
            inside_y = pad + cy * (cell_h + pad) <= y < pad + cy * (cell_h + pad) + cell_h
            if 0 <= cx < cols and 0 <= cy < rows_n and inside_x and inside_y:
                r, g, b = PATCHES[cy * cols + cx]
            else:
                # Mid-gray background, always in the middle of the tone range.
                r = g = b = 128
            row += bytes((r, g, b))
        rows.append(bytes(row))
    return rows


def siemens_star(size: int = 1024) -> list[bytes]:
    cx = cy = (size - 1) / 2.0
    radius = size * 0.46
    spokes = 36
    rows = []
    for y in range(size):
        row = bytearray()
        for x in range(size):
            dx, dy = x - cx, y - cy
            r = math.hypot(dx, dy)
            if r <= radius:
                theta = math.atan2(dy, dx)
                # Two-level star; +1 so the first spoke is white.
                v = 255 if math.cos(spokes * theta / 2.0) >= 0 else 0
                # Thin mid-gray ring every 64 px for scale reference.
                if abs((r % 64.0) - 32.0) < 1.0:
                    v = 128
            else:
                v = 255
            row += bytes((v, v, v))
        rows.append(bytes(row))
    return rows


def noise_patch(width: int = 512, height: int = 512) -> list[bytes]:
    state = 0x12345678
    rows = []
    for _y in range(height):
        row = bytearray()
        for _x in range(width):
            # xorshift32, deterministic across Python versions.
            state ^= (state << 13) & 0xFFFFFFFF
            state ^= state >> 17
            state ^= (state << 5) & 0xFFFFFFFF
            v = 64 + ((state >> 24) & 0x7F)
            row += bytes((v, v, v))
        rows.append(bytes(row))
    return rows


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    charts = {
        "gray_ramp_1024x256.png": gray_ramp(),
        "color_patches_768x512.png": color_patches(),
        "siemens_star_1024.png": siemens_star(),
        "noise_patch_512.png": noise_patch(),
    }
    for name, rows in charts.items():
        path = OUT / name
        write_png(path, len(rows[0]) // 3, len(rows), rows)
        print(f"wrote {path.relative_to(OUT.parent.parent)} ({path.stat().st_size} bytes, 8-bit RGB)")


if __name__ == "__main__":
    main()

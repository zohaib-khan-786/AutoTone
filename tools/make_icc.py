#!/usr/bin/env python3
"""Generate small ICC matrix/TRC profiles and PNGs that embed them.

Python standard library only (docs follow tools/make_charts.py). The profiles
are real ICC v2 display profiles: D50-adapted 3x3 matrix, one parametric tone
curve, `desc` text. The PNGs are 8x1 patches of the primaries plus white, so the
`at-io::tests` suite can check that a decode lands on the right chromaticities.

Run: python tools/make_icc.py
"""

import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "testdata", "icc")

D65 = (0.3127, 0.3290)
D50 = (0.3457, 0.3585)
SRGB = ((0.640, 0.330), (0.300, 0.600), (0.150, 0.060))
P3 = ((0.680, 0.320), (0.265, 0.690), (0.150, 0.060))
ADOBE = ((0.640, 0.330), (0.210, 0.710), (0.150, 0.060))

BRADFORD = (
    (0.8951, 0.2664, -0.1614),
    (-0.7502, 1.7135, 0.0367),
    (0.0389, -0.0685, 1.0296),
)


def mat_mul(a, b):
    return tuple(
        tuple(sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3))
        for i in range(3)
    )


def mat_vec(m, v):
    return tuple(sum(m[i][k] * v[k] for k in range(3)) for i in range(3))


def inverse(m):
    det = (
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    )
    c = [
        [
            (m[1][1] * m[2][2] - m[1][2] * m[2][1]),
            (m[0][2] * m[2][1] - m[0][1] * m[2][2]),
            (m[0][1] * m[1][2] - m[0][2] * m[1][1]),
        ],
        [
            (m[1][2] * m[2][0] - m[1][0] * m[2][2]),
            (m[0][0] * m[2][2] - m[0][2] * m[2][0]),
            (m[0][2] * m[1][0] - m[0][0] * m[1][2]),
        ],
        [
            (m[1][0] * m[2][1] - m[1][1] * m[2][0]),
            (m[0][1] * m[2][0] - m[0][0] * m[2][1]),
            (m[0][0] * m[1][1] - m[0][1] * m[1][0]),
        ],
    ]
    return tuple(tuple(v / det for v in row) for row in c)


def cone_xyz(xy):
    x, y = xy
    return (x / y, 1.0, (1.0 - x - y) / y)


def bradford(src, dst):
    s, d = cone_xyz(src), cone_xyz(dst)
    b = BRADFORD
    src_c = mat_vec(b, s)
    dst_c = mat_vec(b, d)
    scale = tuple(
        tuple((dst_c[i] / src_c[i]) if i == j else 0.0 for j in range(3))
        for i in range(3)
    )
    return mat_mul(inverse(b), mat_mul(scale, b))


def rgb_to_xyz(primaries, white):
    cols = [cone_xyz(p) for p in primaries]
    p = tuple(tuple(cols[j][i] for j in range(3)) for i in range(3))  # columns
    w = cone_xyz(white)
    s = mat_vec(inverse(p), w)
    return tuple(tuple(p[i][j] * s[j] for j in range(3)) for i in range(3))


def s15f16(v):
    return struct.pack(">i", int(round(v * 65536.0)))


def xyz_tag(xyz):
    return b"XYZ " + b"\0" * 4 + b"".join(s15f16(v) for v in xyz)


def para_tag():
    # type 3: sRGB curve, (a, b, c, d, gamma).
    g, a, b, c, d = 2.4, 1 / 1.055, 0.055 / 1.055, 1 / 12.92, 0.04045
    return b"para" + b"\0" * 4 + struct.pack(">H", 3) + b"".join(
        s15f16(v) for v in (g, a, b, c, d)
    )


def desc_tag(text):
    ascii_text = text.encode("ascii") + b"\0"
    body = struct.pack(">I", len(ascii_text)) + ascii_text
    body += b"\0" * ((-len(body)) % 4)
    body += b"\0" * 4 * 4  # empty unicode + script code fields
    return b"desc" + b"\0" * 4 + body


def profile(name, primaries, white):
    m = mat_mul(bradford(white, D50), rgb_to_xyz(primaries, white))
    tags = [
        (b"desc", desc_tag(name)),
        (b"wtpt", xyz_tag(cone_xyz(D50))),
        (b"rXYZ", xyz_tag((m[0][0], m[1][0], m[2][0]))),
        (b"gXYZ", xyz_tag((m[0][1], m[1][1], m[2][1]))),
        (b"bXYZ", xyz_tag((m[0][2], m[1][2], m[2][2]))),
        (b"rTRC", para_tag()),
        (b"gTRC", para_tag()),
        (b"bTRC", para_tag()),
    ]
    offset = 128 + 4 + 12 * len(tags)
    directory = b""
    data = b""
    for sig, body in tags:
        padded = body + b"\0" * ((-len(body)) % 4)
        directory += sig + struct.pack(">II", offset + len(data), len(body))
        data += padded
    total = offset + len(data)
    header = bytearray(128)
    header[0:4] = struct.pack(">I", total)
    header[4:8] = b"atm "  # preferred CMM (unused)
    header[8:12] = struct.pack(">I", 0x02100000)  # version 2.1
    header[12:16] = b"mntr"
    header[16:20] = b"RGB "
    header[20:24] = b"XYZ "
    header[36:40] = b"acsp"
    header[68:72] = s15f16(D50[0] / D50[1])
    header[72:76] = s15f16(1.0)
    header[76:80] = s15f16((1.0 - D50[0] - D50[1]) / D50[1])
    assert len(header) == 128, len(header)
    return header + struct.pack(">I", len(tags)) + directory + data


def png_with_icc(path, rgb_rows, icc):
    def chunk(kind, body):
        return (
            struct.pack(">I", len(body))
            + kind
            + body
            + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)
        )

    height = len(rgb_rows)
    width = len(rgb_rows[0])
    raw = b"".join(
        b"\0" + bytes(v for pixel in row for v in pixel) for row in rgb_rows
    )
    iccp = b"Autotone\0" + b"\0" + zlib.compress(icc, 9)
    out = b"\x89PNG\r\n\x1a\n"
    out += chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
    out += chunk(b"iCCP", iccp)
    out += chunk(b"IDAT", zlib.compress(raw, 9))
    out += chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(out)


def gradient(width=256, height=160):
    """Hue sweep across x, exposed ramp on y, in encoded profile values."""
    rows = []
    for y in range(height):
        gain = 0.15 + 0.85 * (y / (height - 1))
        row = []
        for x in range(width):
            t = 3.0 * x / (width - 1)
            seg = int(min(t, 2.999))
            f = t - seg
            r = int(255 * (1.0 - f if seg == 0 else (f if seg == 1 else 0.0)) * gain)
            g = int(255 * (f if seg == 0 else (1.0 - f if seg == 1 else 0.0)) * gain)
            b = int(255 * (f if seg == 2 else 0.0) * gain)
            row.append([r, g, b])
        rows.append(row)
    return rows


def main():
    os.makedirs(OUT, exist_ok=True)
    specs = [
        ("srgb", "sRGB IEC61966-2.1", SRGB, D65),
        ("display_p3", "Display P3", P3, D65),
        ("adobe_rgb", "Adobe RGB (1998)", ADOBE, D65),
    ]
    patches = [
        [255, 0, 0],
        [0, 255, 0],
        [0, 0, 255],
        [255, 255, 255],
        [128, 128, 128],
    ]
    for slug, name, primaries, white in specs:
        bytes_ = profile(name, primaries, white)
        with open(os.path.join(OUT, slug + ".icc"), "wb") as f:
            f.write(bytes_)
        png_with_icc(os.path.join(OUT, slug + "_patches.png"), [patches], bytes_)
        png_with_icc(os.path.join(OUT, slug + "_gradient.png"), gradient(), bytes_)
        print(slug, len(bytes_), "bytes")


if __name__ == "__main__":
    main()

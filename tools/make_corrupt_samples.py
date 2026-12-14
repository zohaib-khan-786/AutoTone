#!/usr/bin/env python3
"""Regenerate the deliberately-corrupt RAW fixtures in testdata/raw/.

Deterministic by construction, so testdata/MANIFEST can pin their sha256:

- nikon_d2h_lossy12.truncated.nef : first 256 KiB of the source NEF
                                    (simulates an interrupted download)
- nikon_d2h_lossy12.bitflip.nef   : full copy with exactly one bit flipped
                                    at byte offset 4096 (XOR 0x01)

Usage:  python tools/make_corrupt_samples.py
Exits non-zero if the source is missing or the derived digests drift from
testdata/MANIFEST (which is the single source of truth).
"""
from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
RAW = REPO / "testdata" / "raw"
MANIFEST = REPO / "testdata" / "MANIFEST"

SOURCE = "nikon_d2h_lossy12.nef"
TRUNCATED = "nikon_d2h_lossy12.truncated.nef"
BITFLIP = "nikon_d2h_lossy12.bitflip.nef"

TRUNC_BYTES = 262144  # 256 KiB
FLIP_OFFSET = 4096  # byte offset of the flipped bit
FLIP_MASK = 0x01  # XOR mask (bit 0 of that byte)


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def main() -> int:
    src_path = RAW / SOURCE
    if not src_path.is_file():
        print(f"error: missing source sample {src_path}", file=sys.stderr)
        return 1

    data = src_path.read_bytes()

    truncated = data[:TRUNC_BYTES]
    (RAW / TRUNCATED).write_bytes(truncated)

    flipped = bytearray(data)
    before = flipped[FLIP_OFFSET]
    flipped[FLIP_OFFSET] ^= FLIP_MASK
    if flipped[FLIP_OFFSET] == before:
        print("error: bit flip had no effect", file=sys.stderr)
        return 1
    bitflip = bytes(flipped)
    (RAW / BITFLIP).write_bytes(bitflip)

    differing = sum(bin(a ^ b).count("1") for a, b in zip(data, bitflip))
    if differing != 1:
        print(f"error: expected 1 differing bit, got {differing}", file=sys.stderr)
        return 1

    derived = {
        TRUNCATED: (len(truncated), sha256_bytes(truncated)),
        BITFLIP: (len(bitflip), sha256_bytes(bitflip)),
    }

    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    expected = {
        Path(entry["path"]).name: (entry["bytes"], entry["sha256"])
        for entry in manifest["files"]
        if entry["path"].startswith("testdata/raw/")
    }

    ok = True
    for name, (size, digest) in derived.items():
        want = expected.get(name)
        if want is None:
            print(f"error: {name} not listed in {MANIFEST}", file=sys.stderr)
            ok = False
        elif want != (size, digest):
            print(
                f"error: {name} drifted from MANIFEST\n"
                f"  manifest: {want[0]} bytes sha256={want[1]}\n"
                f"  actual:   {size} bytes sha256={digest}",
                file=sys.stderr,
            )
            ok = False
        else:
            print(f"ok: {name} {size} bytes sha256={digest}")

    print(f"bit-difference between {SOURCE} and {BITFLIP}: {differing}")
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())

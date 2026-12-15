#!/usr/bin/env python3
"""Derive corrupt fuzz seeds from the committed RAW samples (roadmap P0-9).

Every seed is *derived by this script* from the files testdata/MANIFEST pins -
no corrupt binaries are ever committed (CLAUDE.md section 6 rule 7: every
decoder path is fuzzed; the seeds live in gitignored testdata/fuzz/).

For each committed RAW (NEF/CR3/ARW/RAF/DNG, excluding fixtures that are
already corrupt) five deterministic variants are written:

  headerflip  first byte XOR 0x01          (magic/header damage)
  midflip     byte at floor(size/2) XOR 0x01 (payload damage)
  trunc25     first 25% of the bytes
  trunc50     first 50% of the bytes
  trunc90     first 90% of the bytes

Usage:  python tools/make_fuzz_seeds.py [--check]
  --check   verify existing seeds against the sources; never rewrite

Exit code 0 when every seed matches its derivation, 1 otherwise.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
MANIFEST = REPO / "testdata" / "MANIFEST"
FUZZ = REPO / "testdata" / "fuzz"

RAW_FORMATS = {"NEF", "CR3", "ARW", "RAF", "DNG"}
IO_FORMATS = {"JPEG", "PNG", "TIFF"}
TRUNC_POINTS = (25, 50, 90)
# Seeds for the at-io fuzz targets live in a subdirectory: decoded image
# containers, ICC profiles and sidecar JSON (docs/09 §7, ADR 0004).
IO_DIR_NAME = "io"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def derive(source: bytes, variant: str) -> bytes:
    if variant == "intact":
        return source
    if variant == "headerflip":
        out = bytearray(source)
        out[0] ^= 0x01
        return bytes(out)
    if variant == "midflip":
        out = bytearray(source)
        out[len(source) // 2] ^= 0x01
        return bytes(out)
    if variant.startswith("trunc"):
        pct = int(variant[len("trunc"):])
        return source[: (len(source) * pct) // 100]
    raise ValueError(f"unknown variant {variant}")


def variant_name(src: Path, variant: str) -> str:
    return f"{src.stem}.{variant}{src.suffix}"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--check",
        action="store_true",
        help="verify existing seeds against their sources; never rewrite",
    )
    args = parser.parse_args()

    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    sources = [
        e
        for e in manifest["files"]
        if e["storage"] == "git-lfs" and e["format"] in RAW_FORMATS
    ]
    if not sources:
        print("fuzz-seeds: no committed RAW entries in MANIFEST", file=sys.stderr)
        return 1

    FUZZ.mkdir(parents=True, exist_ok=True)
    failed = False
    index: list[dict] = []

    for entry in sources:
        src = REPO / entry["path"]
        source_bytes = src.read_bytes()
        if sha256_bytes(source_bytes) != entry["sha256"]:
            print(
                f"SOURCE MISMATCH: {entry['path']} no longer matches MANIFEST",
                file=sys.stderr,
            )
            failed = True
            continue

        for variant in ("headerflip", "midflip", *(f"trunc{p}" for p in TRUNC_POINTS)):
            data = derive(source_bytes, variant)
            dest = FUZZ / variant_name(src, variant)
            want_sha = sha256_bytes(data)

            if args.check:
                if not dest.is_file():
                    print(f"missing: {dest.name} (run `just fuzz-seeds`)")
                    failed = True
                    continue
                got = dest.read_bytes()
                if sha256_bytes(got) != want_sha or len(got) != len(data):
                    print(f"STALE: {dest.name} does not match its derivation")
                    failed = True
                    continue
                print(f"ok: {dest.name} {len(got)} bytes sha256={want_sha[:16]}...")
            else:
                dest.write_bytes(data)
                print(f"ok: {dest.name} {len(data)} bytes sha256={want_sha[:16]}...")

            index.append(
                {
                    "path": f"testdata/fuzz/{dest.name}",
                    "bytes": len(data),
                    "sha256": want_sha,
                    "variant": variant,
                    "source": entry["path"],
                    "source_sha256": entry["sha256"],
                }
            )

    io_dir = FUZZ / IO_DIR_NAME
    io_dir.mkdir(parents=True, exist_ok=True)
    io_sources: list[tuple[Path, bytes, str]] = []
    for entry in manifest["files"]:
        if entry["storage"] != "git-lfs" or entry["format"] not in IO_FORMATS:
            continue
        src = REPO / entry["path"]
        source_bytes = src.read_bytes()
        if sha256_bytes(source_bytes) != entry["sha256"]:
            print(f"SOURCE MISMATCH: {entry['path']}", file=sys.stderr)
            failed = True
            continue
        io_sources.append((src, source_bytes, "manifest"))
    for icc in sorted((REPO / "testdata" / "icc").glob("*.icc")):
        io_sources.append((icc, icc.read_bytes(), "committed-icc"))
    sidecar = REPO / "testdata" / "sidecar" / "example.atedit.json"
    if sidecar.is_file():
        io_sources.append((sidecar, sidecar.read_bytes(), "committed-sidecar"))

    for src, source_bytes, origin in io_sources:
        variants = ("intact", "headerflip", "midflip", "trunc50")
        if origin == "manifest":
            variants = ("headerflip", "midflip", *(f"trunc{p}" for p in TRUNC_POINTS))
        for variant in variants:
            data = derive(source_bytes, variant)
            dest = io_dir / variant_name(src, variant)
            want_sha = sha256_bytes(data)
            if args.check:
                if not dest.is_file():
                    print(f"missing: {dest.name} (run `just fuzz-seeds`)")
                    failed = True
                    continue
                got = dest.read_bytes()
                if sha256_bytes(got) != want_sha or len(got) != len(data):
                    print(f"STALE: {dest.name} does not match its derivation")
                    failed = True
                    continue
                print(f"ok: {dest.name} {len(got)} bytes")
            else:
                dest.write_bytes(data)
                print(f"ok: {dest.name} {len(data)} bytes sha256={want_sha[:16]}...")
            index.append(
                {
                    "path": f"testdata/fuzz/{IO_DIR_NAME}/{dest.name}",
                    "bytes": len(data),
                    "sha256": want_sha,
                    "variant": variant,
                    "source": src.name,
                    "origin": origin,
                }
            )

    if not args.check:
        (FUZZ / "SEEDS.json").write_text(
            json.dumps(
                {
                    "schema": "autotone-fuzz-seeds/1",
                    "generated_by": "tools/make_fuzz_seeds.py",
                    "note": "derived artifacts - never committed (gitignored)",
                    "seeds": index,
                },
                indent=2,
            )
            + "\n",
            encoding="utf-8",
        )
        print(f"fuzz-seeds: wrote {len(index)} seeds + SEEDS.json to testdata/fuzz/")

    if failed:
        print("fuzz-seeds: FAILED", file=sys.stderr)
        return 1
    print("fuzz-seeds: OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

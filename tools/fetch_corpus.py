#!/usr/bin/env python3
"""Fetch the external test corpus described in testdata/MANIFEST.

Files whose `storage` is `corpus` live outside git (the committed set must stay
under the 50 MB budget in MANIFEST). This script downloads each one into
testdata/corpus/, verifies its sha256 against the manifest, and skips files
that already verify - so it is safe to re-run and works offline once populated.

Usage:  python tools/fetch_corpus.py [--check]
  --check   verify existing corpus files only; never touch the network

Exit code 0 when every corpus file verifies, 1 otherwise.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
MANIFEST = REPO / "testdata" / "MANIFEST"
CORPUS = REPO / "testdata" / "corpus"

RETRIES = 5
BACKOFF_S = 2.0


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def download(url: str, dest: Path) -> None:
    last: Exception | None = None
    for attempt in range(RETRIES):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "autotone-testdata/1"})
            with urllib.request.urlopen(req, timeout=120) as resp, dest.open("wb") as out:
                while True:
                    chunk = resp.read(1 << 20)
                    if not chunk:
                        break
                    out.write(chunk)
            return
        except (urllib.error.URLError, OSError) as exc:  # network flakiness: back off
            last = exc
            print(f"  attempt {attempt + 1}/{RETRIES} failed: {exc}")
            time.sleep(BACKOFF_S * (2**attempt))
    raise RuntimeError(f"download failed after {RETRIES} attempts: {url}") from last


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--check",
        action="store_true",
        help="verify existing corpus files only; never touch the network",
    )
    args = parser.parse_args()

    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    corpus_files = [e for e in manifest["files"] if e.get("storage") == "corpus"]
    if not corpus_files:
        print("corpus: no files with storage=corpus in MANIFEST")
        return 0

    CORPUS.mkdir(parents=True, exist_ok=True)
    failed = False

    for entry in corpus_files:
        dest = REPO / entry["path"]
        name = Path(entry["path"]).name
        want_size, want_sha = entry["bytes"], entry["sha256"]

        if dest.is_file():
            got_size = dest.stat().st_size
            got_sha = sha256_file(dest)
            if (got_size, got_sha) == (want_size, want_sha):
                print(f"ok: {name} {got_size} bytes (already present)")
                continue
            print(
                f"stale: {name} ({got_size} bytes sha256={got_sha[:16]}...); "
                f"want {want_size} bytes sha256={want_sha[:16]}..."
            )
            if args.check:
                failed = True
                continue
            dest.unlink()
        elif args.check:
            print(f"missing: {name} (run `just setup-corpus`)")
            failed = True
            continue

        print(f"fetching: {name} from {entry['source']}")
        download(entry["source"], dest)

        got_size, got_sha = dest.stat().st_size, sha256_file(dest)
        if (got_size, got_sha) == (want_size, want_sha):
            print(f"ok: {name} {got_size} bytes sha256={got_sha}")
        else:
            print(
                f"CHECKSUM MISMATCH: {name}\n"
                f"  want {want_size} bytes sha256={want_sha}\n"
                f"  got  {got_size} bytes sha256={got_sha}",
                file=sys.stderr,
            )
            dest.unlink()
            failed = True

    if failed:
        print("corpus: FAILED", file=sys.stderr)
        return 1
    print("corpus: OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

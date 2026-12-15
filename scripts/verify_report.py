#!/usr/bin/env python3
"""Generate verify-report output: git status, git log, GitHub Actions, md5, neutral checks."""

import json
import os
import subprocess
import sys


def main():
    # Git status
    result = subprocess.run(["git", "status", "-sb"], capture_output=True, text=True)
    print("--- git status ---")
    print(result.stdout)

    # Git log
    result = subprocess.run(["git", "log", "--oneline", "-5"], capture_output=True, text=True)
    print("--- git log ---")
    print(result.stdout)

    # GitHub Actions run
    print("--- GitHub Actions run ---")
    url = "https://api.github.com/repos/Autotone/freebuff/actions/runs?per_page=1"
    try:
        proc = subprocess.run(["curl", "-s", url], capture_output=True, text=True, timeout=30)
        data = json.loads(proc.stdout)
        runs = data.get("workflow_runs", [])
        if runs:
            run = runs[0]
            rid = run.get("id", "unknown")
            sha = run.get("head_sha", "")[:7]
            conclusion = run.get("conclusion", run.get("status", ""))
            print(f"run: id={rid} sha={sha} conclusion={conclusion}")
            # Also print first 300 bytes of response for debugging
            print(f"  (API response first 300 chars: {proc.stdout[:300]})")
        else:
            print("no completed run yet")
            # Print HTTP status
            print(f"  HTTP status: implied 200 (no runs found)")
    except Exception as e:
        print(f"error fetching GitHub Actions: {e}")

    # HEAD == origin/main
    head = subprocess.run(["git", "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    origin_main = subprocess.run(["git", "rev-parse", "origin/main"], capture_output=True, text=True).stdout.strip()
    is_same = head == origin_main
    print(f"HEAD == origin/main: {'yes' if is_same else 'no'}")

    # md5 of preview files
    print("--- md5 of preview files ---")
    demo_dir = "testdata/previews/demo"
    if os.path.isdir(demo_dir):
        for f in sorted(os.listdir(demo_dir)):
            if f.endswith(".png"):
                path = os.path.join(demo_dir, f)
                try:
                    with open(path, "rb") as fh:
                        md5 = hashlib.md5(fh.read()).hexdigest()
                    size = os.path.getsize(path)
                    print(f"{f}: md5={md5} size={size}")
                except Exception as e:
                    print(f"{f}: error={e}")
    else:
        print(f"demo directory not found: {demo_dir}")

    # Neutral checks
    print("--- neutral checks ---")
    for f in os.listdir("testdata/previews"):
        if f.endswith(".png"):
            path = os.path.join("testdata/previews", f)
            try:
                result = subprocess.run(
                    ["cargo", "run", "-q", "-p", "at-cli", "--", "neutral-check", path],
                    capture_output=True, text=True, timeout=60
                )
                print(f"{f}: {result.stdout.strip()}")
            except Exception as e:
                print(f"{f}: error={e}")

    print("Report complete")


if __name__ == "__main__":
    import hashlib
    main()
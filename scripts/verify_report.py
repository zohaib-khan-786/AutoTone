#!/usr/bin/env python3
"""Generate verify-report output: git status, git log, GitHub Actions, md5, neutral checks.

Exits non-zero if the GitHub Actions run for current HEAD is missing or not completed
with conclusion success.
"""

import hashlib
import json
import os
import subprocess
import sys


def main():
    exit_code = 0

    # Git status
    result = subprocess.run(["git", "status", "-sb"], capture_output=True, text=True)
    print("--- git status ---")
    print(result.stdout, end="")

    # Git log
    result = subprocess.run(["git", "log", "--oneline", "-5"], capture_output=True, text=True)
    print("--- git log ---")
    print(result.stdout, end="")

    # GitHub Actions run - use ?head_sha=<HEAD> to filter
    print("--- GitHub Actions run ---")
    head_sha = subprocess.run(
        ["git", "rev-parse", "HEAD"], capture_output=True, text=True
    ).stdout.strip()
    url = f"https://api.github.com/repos/Autotone/freebuff/actions/runs?per_page=1&head_sha={head_sha}"
    try:
        proc = subprocess.run(["curl", "-s", url], capture_output=True, text=True, timeout=30)
        http_status = getattr(proc, "status_code", 0)
        data = json.loads(proc.stdout)
        runs = data.get("workflow_runs", [])
        if runs:
            run = runs[0]
            run_id = run.get("id", "unknown")
            sha = run.get("head_sha", "")[:7] if run.get("head_sha") else ""
            conclusion = run.get("conclusion", "")
            status = run.get("status", "")
            print(f"run: id={run_id} sha={sha} conclusion={conclusion} status={status}")
            if conclusion != "success" and conclusion is not None:
                print(f"  WARNING: run not completed with success conclusion")
                exit_code = 1
        else:
            print(f"HTTP status: {http_status} (no runs found for HEAD {head_sha})")
            print("run: none sha=none conclusion=none status=none")
            exit_code = 1
    except Exception as e:
        print(f"error fetching GitHub Actions: {e}")
        print("run: error sha=error conclusion=error status=error")
        exit_code = 1

    # HEAD == origin/main
    head = subprocess.run(["git", "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    origin_main = subprocess.run(["git", "rev-parse", "origin/main"], capture_output=True, text=True).stdout.strip()
    is_same = head == origin_main
    print(f"HEAD == origin/main: {'yes' if is_same else 'no'}")

    # md5 of preview files
    print("--- md5 of preview files ---")
    demo_dir = "testdata/previews"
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
    for f in sorted(os.listdir("testdata/previews")):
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
    sys.exit(exit_code)


if __name__ == "__main__":
    main()
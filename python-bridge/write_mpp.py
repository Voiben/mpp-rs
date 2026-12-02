#!/usr/bin/env python3
"""Write a native MPP14 file from a JSON spec using pymppwriter.

Called by the Rust CLI (`mpp-rs export --format mpp`). Keeping this as a small
script instead of shelling out to the pymppwriter console entry point avoids
argument/encoding differences between Windows shells and lets us report clean
errors.

Usage:
    python write_mpp.py --spec project.json --template template.mpp --out plan.mpp
"""
from __future__ import annotations

import argparse
import os
import sys

# Windows consoles default to cp1252/cp437 and blow up on Vietnamese paths.
for stream in (sys.stdout, sys.stderr):
    try:
        stream.reconfigure(encoding="utf-8", errors="replace")
    except Exception:
        pass


def main() -> int:
    ap = argparse.ArgumentParser(prog="write_mpp")
    ap.add_argument("--spec", required=True)
    ap.add_argument("--template", required=True)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    try:
        from pymppwriter.cli import load_project
        from pymppwriter.writer import MppWriter
    except Exception as exc:  # pragma: no cover - environment problem
        print(f"pymppwriter is not installed: {exc}", file=sys.stderr)
        print("Install it with: python -m pip install pymppwriter", file=sys.stderr)
        return 10

    if not os.path.exists(args.template):
        print(f"template not found: {args.template}", file=sys.stderr)
        return 11

    try:
        project = load_project(args.spec)
        MppWriter(args.template).write(project, args.out)
    except Exception as exc:  # pragma: no cover - library errors
        print(f"write failed: {exc}", file=sys.stderr)
        return 12

    if not os.path.exists(args.out) or os.path.getsize(args.out) == 0:
        print("writer reported success but produced no file", file=sys.stderr)
        return 13

    print(f"OK {args.out} {os.path.getsize(args.out)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

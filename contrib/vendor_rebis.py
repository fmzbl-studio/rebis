#!/usr/bin/env python3
"""Sync Rebis's host bundle into a Kaos checkout; --check reports drift only.

Run from the Rebis checkout that owns the implementation. Source, tests,
examples, host documentation and crate metadata are copied byte-for-byte.
Kaos's own framework and host adapters are outside this bundle.
"""

import argparse
from pathlib import Path
import shutil
import sys

ROOT = Path(__file__).resolve().parents[1]
DIRECTORIES = ("src", "tests", "examples")
FILES = (
    "Cargo.toml", "README.md", "CHANGELOG.md", "CONTRIBUTING.md", "LICENSE",
    "rustfmt.toml",
)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kaos", type=Path, help="Kaos workspace root")
    parser.add_argument("--check", action="store_true", help="fail on any bundle difference")
    args = parser.parse_args()
    workspace = args.kaos.resolve()
    destination = workspace / "vendor/rebis-lang"
    if not (workspace / "Cargo.toml").is_file() or not destination.is_dir():
        parser.error("expected a Kaos workspace with vendor/rebis-lang")
    if destination == ROOT or ROOT in destination.parents:
        parser.error("destination must be outside the Rebis checkout")
    expected = {Path(name) for name in FILES}
    for directory in DIRECTORIES:
        expected.update(path.relative_to(ROOT) for path in (ROOT / directory).rglob("*") if path.is_file())
    # Refuse to erase local extensions; expose them for explicit reconciliation.
    extras = sorted(path.relative_to(destination) for directory in DIRECTORIES
                    for path in (destination / directory).rglob("*")
                    if path.is_file() and path.relative_to(destination) not in expected)
    if extras:
        for path in extras:
            print(f"extra vendored file: {path}", file=sys.stderr)
        return 1
    changed = []
    for relative in sorted(expected):
        source, target = ROOT / relative, destination / relative
        if target.is_file() and source.read_bytes() == target.read_bytes():
            continue
        changed.append(relative)
        if args.check:
            print(f"differs: {relative}")
        else:
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, target)
    if args.check and changed:
        return 1
    print(f"{destination}: {len(expected)} files identical" if args.check
          else f"{destination}: synced {len(changed)} files")
    return 0


if __name__ == "__main__":
    sys.exit(main())

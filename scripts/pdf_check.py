#!/usr/bin/env python3
"""Section 19 text-overflow gate for the Rebis guide.

The guide prints programs and a wide tabular; LaTeX reports every line that does
not fit as an "Overfull \\hbox" warning in the run log. docs/build.py renders
inside a TemporaryDirectory and keeps no log, so nothing could see that warning:
the step that claimed to check it grepped a file that never exists and passed on
the missing file. This script renders guide.tex in a directory it controls,
keeps the log and fails the build on any Overfull box, so the check is real.

Exit codes: 0 clean, 1 overfull or render failure.
"""

from __future__ import annotations

import pathlib
import shutil
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parent
GUIDE = REPO / "docs" / "guide.tex"
# guide.tex pulls these with \VerbatimInput; docs/build.py stages them the same
# way. Rendering guide.tex alone would fail with "No verbatim file triage.rebis".
STAGED = ["triage.rebis", "echo.rs"]


def main() -> int:
    if shutil.which("tectonic") is None:
        print("pdf: tectonic not found on PATH", file=sys.stderr)
        return 1
    if not GUIDE.is_file():
        print(f"pdf: missing {GUIDE}", file=sys.stderr)
        return 1
    with tempfile.TemporaryDirectory() as temp:
        work = pathlib.Path(temp)
        (work / "guide.tex").write_bytes(GUIDE.read_bytes())
        for name in STAGED:
            (work / name).write_bytes((REPO / "examples" / name).read_bytes())
        run = subprocess.run(
            ["tectonic", "--keep-logs", "guide.tex"],
            cwd=work,
            capture_output=True,
            text=True,
        )
        log = work / "guide.log"
        if run.returncode != 0 or not log.is_file():
            print(f"pdf: tectonic rc={run.returncode}; no usable log")
            print(run.stdout[-2000:])
            print(run.stderr[-2000:])
            return 1
        overfull = [
            line
            for line in log.read_text(errors="replace").splitlines()
            if "Overfull \\hbox" in line
        ]
    if overfull:
        print(f"pdf: {len(overfull)} overfull box(es) in the guide:")
        for line in overfull:
            print(f"  {line}")
        return 1
    print("pdf: guide renders, 0 overfull boxes")
    return 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""
This script checks the documented Rebis surface for relative links, anchors and
real CLI commands. This repository needs its own gate rather than inheriting
Kaos's. This script owns the three checks that bind here:

  links     every relative link target exists on disk
  anchors   every `#fragment` names a heading in its own page
  commands  every `rebis ...` line inside a shell fence names a real subcommand,
            resolved against the binary's own dispatch table (src/main.rs)

Nothing here runs a `rebis` subcommand: the check reads source text, so it
cannot mutate a machine that merely builds the docs.

Historical compatibility entries may be exempted by name -- see EXEMPT_* below. An exemption must say why; a
renamed page must fail loudly rather than silently skip.

Exit codes: 0 clean, 1 findings, 2 bad usage.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent

# Documentation this check owns. Missing entries are findings, not silent skips.
DOC_PAGES = ["README.md", "CONTRIBUTING.md", "tests/README.md"] + [
    f"docs/{p.name}" for p in sorted((REPO / "docs").glob("*.md"))
]

EXEMPT_PREFIXES = {
    "CHANGELOG.md": "historical release log: records the past, not current behaviour",
}

EXEMPT_URLS = {}

FENCE = re.compile(r"^```")
INLINE_LINK = re.compile(r"!?\[[^\]]*\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)")
REF_LINK = re.compile(r"^\[[^\]]+\]:\s*(\S+)")
REBIS_CMD = re.compile(r"^\s*(?:\$\s+)?rebis\s+(.*)$")
HEADING = re.compile(r"^(#{1,6})\s+(.*?)\s*$")

# Shell fences only. A results block or a diagram also mentions `rebis` but
# names no command; those live in ```text fences, so the tag is the signal.
SHELL_TAGS = {"sh", "bash", "console", "shell", "zsh", "terminal"}

# The dispatch table in src/main.rs matches on argument slices:
#   [cmd, path] if cmd == "check" => check_cmd(path),
#   [cmd] if cmd == "repl" => repl::run(),
#   [one] if one == "-h" || one == "--help" || one == "help" => ...
DISPATCH_ARM = re.compile(
    r"\[\s*(?:cmd|one)(?:\s*,\s*\w+(?:\s*@\s*\.\.)?)?\s*\]\s*if\s*(?:cmd|one)\s*=="
    r"\s*\"([A-Za-z0-9_-]+)\""
)
ALWAYS_OK = {"--help", "-h", "help"}


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8", errors="replace")


def slug(text: str) -> str:
    """GitHub-style anchor for a heading."""
    text = re.sub(r"`", "", text)
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", text)
    text = text.strip().lower()
    text = re.sub(r"[^\w\s-]", "", text)
    return re.sub(r"\s+", "-", text)


def headings(text: str) -> set[str]:
    out: set[str] = set()
    for line in text.splitlines():
        match = HEADING.match(line)
        if match:
            out.add(slug(match.group(2)))
    return out


def strip_fences(text: str) -> str:
    """Prose only: a link inside a fence is a program, not a citation."""
    out, fenced = [], False
    for line in text.splitlines():
        if FENCE.match(line):
            fenced = not fenced
            continue
        if not fenced:
            out.append(line)
    return "\n".join(out)


def fenced_lines(text: str):
    """(line number, line, tag) for every line inside a fence."""
    tag: str | None = None
    for number, line in enumerate(text.splitlines(), start=1):
        stripped = line.strip()
        if stripped.startswith("```"):
            body = stripped[3:].strip()
            tag = None if tag is not None else (body.split()[0] if body else "")
            continue
        if tag is not None:
            yield number, line, tag


def is_exempt(page: str) -> str | None:
    for prefix, why in EXEMPT_PREFIXES.items():
        if page == prefix or page.startswith(prefix):
            return why
    return None


def exempt_url_reason(url: str) -> str | None:
    for prefix, why in EXEMPT_URLS.items():
        if url == prefix or url.startswith(prefix):
            return why
    return None


def check_links(pages: list[str]) -> list[str]:
    findings: list[str] = []
    total = 0
    exempt_seen: dict[str, int] = {}
    for page in pages:
        path = REPO / page
        for number, line in enumerate(strip_fences(read(path)).splitlines(), start=1):
            targets = INLINE_LINK.findall(line)
            ref = REF_LINK.match(line)
            if ref:
                targets.append(ref.group(1))
            for target in targets:
                total += 1
                url = target.split("#", 1)[0]
                if not url:
                    continue  # same-page anchor: the anchors check owns it
                if re.match(r"^[a-z][a-z0-9+.-]*:", url):
                    if exempt_url_reason(url):
                        exempt_seen[url] = exempt_seen.get(url, 0) + 1
                    continue  # remote reachability is not this gate
                resolved = (path.parent / url).resolve()
                if not resolved.exists():
                    findings.append(f"{page}:{number}: broken relative link -> {target}")
    for url in sorted(exempt_seen):
        print(f"exempt (by name): {url}\n  reason: {exempt_url_reason(url)}"
              f"\n  cited {exempt_seen[url]} time(s)")
    for prefix in EXEMPT_URLS:
        if not any(u == prefix or u.startswith(prefix) for u in exempt_seen):
            findings.append(
                f"stale URL exemption -> {prefix} (no page cites it; drop the name)"
            )
    print(f"links: {total} relative links checked, {len(findings)} broken")
    return findings


def check_anchors(pages: list[str]) -> list[str]:
    findings: list[str] = []
    total = 0
    for page in pages:
        path = REPO / page
        for number, line in enumerate(strip_fences(read(path)).splitlines(), start=1):
            for target in INLINE_LINK.findall(line):
                if "#" not in target:
                    continue
                total += 1
                where, fragment = target.split("#", 1)
                if not fragment:
                    continue
                host = path if not where else (path.parent / where).resolve()
                if not host.exists():
                    continue  # the links check already reported it
                if host.suffix != ".md":
                    continue
                if fragment.lower() not in headings(read(host)):
                    findings.append(f"{page}:{number}: no such anchor -> {target}")
    print(f"anchors: {total} anchors checked, {len(findings)} bad")
    return findings


def dispatch_commands() -> set[str]:
    """Every top-level command name the binary accepts (src/main.rs)."""
    names: set[str] = set()
    for line in read(REPO / "src" / "main.rs").splitlines():
        match = DISPATCH_ARM.search(line)
        if match:
            names.add(match.group(1))
    names |= ALWAYS_OK
    return names


def check_commands(pages: list[str]) -> list[str]:
    findings: list[str] = []
    top = dispatch_commands()
    total = 0
    for page in pages:
        path = REPO / page
        for number, line, tag in fenced_lines(read(path)):
            if tag.lower() not in SHELL_TAGS:
                continue
            match = REBIS_CMD.match(line)
            if not match:
                continue
            rest = match.group(1).strip()
            if not rest or rest.startswith("#"):
                continue
            word = rest.split()[0]
            if word.startswith("-") or word.startswith("<") or word.startswith("["):
                continue
            total += 1
            if word not in top:
                findings.append(f"{page}:{number}: unknown subcommand -> rebis {word}")
    print(f"commands: {total} documented commands checked, {len(findings)} unknown")
    return findings


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", nargs="?", default="all", choices=["all", "links", "anchors", "commands"])
    args = parser.parse_args(argv)

    pages: list[str] = []
    for page in DOC_PAGES:
        why = is_exempt(page)
        if why:
            print(f"exempt: {page} ({why})")
            continue
        if not (REPO / page).is_file():
            print("links: 0 relative links checked, 1 broken")
            print(f"  missing page: {page}")
            return 1
        pages.append(page)

    findings: list[str] = []
    if args.command in ("all", "links"):
        findings += check_links(pages)
    if args.command in ("all", "anchors"):
        findings += check_anchors(pages)
    if args.command in ("all", "commands"):
        findings += check_commands(pages)

    for finding in findings:
        print(f"  {finding}")
    if findings:
        print(f"FAILED: {len(findings)} findings across {len(pages)} pages")
        return 1
    print(f"OK: {len(pages)} pages clean")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

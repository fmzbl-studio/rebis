"""Render the pinned grammar and semantics with the specification front matter."""
from pathlib import Path
import re
import subprocess
import tempfile

here = Path(__file__).resolve().parent
source = here.parent / "src/reference_docs/docs/SPEC.md"
body = subprocess.check_output(
    ["pandoc", "-f", "gfm", "-t", "latex", "--no-highlight"],
    # End before the design discussion. The operand rule is formalized below.
    input=source.read_text().split("## `$` does not run its operands", 1)[0],
    text=True,
)
body = r"\section{Grammar and evaluation rules}" + "\n" + body.split("\n\n", 1)[1]
body = body.replace("@{}ll@{}", "@{}p{.27\\linewidth}p{.67\\linewidth}@{}")
body = body.replace("@{}lll@{}", "@{}p{.16\\linewidth}p{.32\\linewidth}p{.43\\linewidth}@{}")
base = "https://github.com/fmzbl-studio/rebis/blob/main/src/reference_docs/"
body = re.sub(r"\\href\{([^}]+\.md)\}", lambda m: r"\href{" + base +
              (m[1][3:] if m[1].startswith("../") else "docs/" + m[1]) + "}", body)
for char, op in [("∩", "cap"), ("≡", "equiv"), ("−", "mathord{-}")]:
    body = body.replace(char, "$\\" + op + "$")
with tempfile.TemporaryDirectory() as temp:
    work = Path(temp)
    (work / "language.tex").write_text(body)
    (work / "rebis.tex").write_bytes((here / "rebis.tex").read_bytes())
    subprocess.run(["tectonic", "rebis.tex"], cwd=work, check=True)
    for name in ["triage.rebis", "echo.rs"]:
        (work / name).write_bytes((here.parent / "examples" / name).read_bytes())
    (work / "guide.tex").write_bytes((here / "guide.tex").read_bytes())
    subprocess.run(["tectonic", "guide.tex"], cwd=work, check=True)
    for name in ["rebis.pdf", "guide.pdf"]:
        (here / name).write_bytes((work / name).read_bytes())

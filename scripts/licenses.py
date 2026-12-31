#!/usr/bin/env python3
"""Check that every package sunrise uses, on every platform, has a license that fits MIT OR Apache-2.0,
and write the notices of what is inside the web simulator: scripts/licenses.py FOLDER"""

import json
import re
import subprocess
import sys
from html import unescape
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WEB = "wasm32-unknown-unknown"
NOTICE = re.compile(r"(licen[sc]e|copying|copyright|notice|unlicense|authors)", re.I)
# These only ask that notices are kept. Never add a copyleft license (GPL, LGPL, AGPL, MPL) without asking Eric.
FITS = {
    "MIT", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "0BSD",
    "BSL-1.0", "Unlicense", "Unicode-3.0", "OFL-1.1", "Ubuntu-font-1.0",
}  # fmt: skip


def output(*command):
    return subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True).stdout


def packages(*options):
    found = json.loads(output("cargo", "metadata", "--locked", "--format-version", "1", *options))["packages"]
    return sorted((p for p in found if p["source"]), key=lambda p: (p["name"], p["version"]))


def fits(license):
    """Whether a license expression, such as "(MIT OR GPL-3.0) AND ISC", can be met with FITS alone."""

    def answer(match):
        word = match[0]
        return word.lower() if word in ("AND", "OR") else str(word in FITS)

    test = re.sub(r"[\w.+-]+(?: WITH [\w.-]+)?", answer, (license or "none").replace("/", " OR "))
    assert re.fullmatch(r"(True|False|and|or|[() ])+", test), f"cannot read the license {license!r}"
    return eval(test)


def notices(package):
    folder = Path(package["manifest_path"]).parent
    files = [f for f in folder.rglob("*") if f.is_file() and NOTICE.match(f.relative_to(folder).parts[0])]
    files = [f for f in files if f.suffix != ".rs"]
    files += folder.glob("fonts/*.txt")
    if not any(re.match(r"(licen[sc]e|copying|unlicense)", f.relative_to(folder).parts[0], re.I) for f in files):
        project = (package["repository"] or "").removeprefix("https://github.com/").split("/")
        fallback = ROOT / f"web/licenses/{project[1] if len(project) > 1 else package['name']}.txt"
        if not fallback.is_file():
            sys.exit(f"{package['name']} {package['version']} has no license file: add {fallback}")
        files.append(fallback)
    return [f.read_text().strip() for f in sorted(files)]


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    folder = Path(sys.argv[1])

    everything = packages()
    unfit = [f"{p['name']} {p['version']}: {p['license']}" for p in everything if not fits(p["license"])]
    if unfit:
        sys.exit("These licenses do not fit MIT OR Apache-2.0:\n" + "\n".join(unfit))

    # What is linked into the program, without build-time macros.
    tree = output("cargo", "tree", "--locked", "-p", "sunrise-app", "--target", WEB,
                  "-e", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}")  # fmt: skip
    linked = {tuple(line.split()[:2]) for line in tree.splitlines()}
    inside = [p for p in packages("--filter-platform", WEB) if (p["name"], f"v{p['version']}") in linked]
    assert len(inside) > 50, "the list of packages in the web simulator is far too short"

    line = "=" * 80
    parts = [
        "sunrise is made by Eric Gottlieb, and licensed under MIT or Apache 2.0, whichever you prefer.\n",
        (ROOT / "LICENSE-MIT").read_text(),
        f"{line}\nEarthSHAB\nsunrise's heat formulas follow this model.\n{line}\n",
        (ROOT / "web/licenses/EarthSHAB.txt").read_text(),
        f"{line}\nThe simulator includes the open-source packages below, and the Rust standard library, whose\n"
        f"notices are in licenses-rust.txt.\n{line}\n",
    ]
    first_seen = {}
    for package in inside:
        name = f"{package['name']} {package['version']}"
        parts.append(f"{line}\n{name}\nLicense: {package['license']}\n{line}\n")
        for text in notices(package):
            if text in first_seen:
                parts.append(f"(The same text as under {first_seen[text]}.)\n")
            else:
                first_seen[text] = name
                parts.append(text + "\n")
    (folder / "licenses.txt").write_text("\n".join(parts))

    page = (Path(output("rustc", "--print", "sysroot").strip()) / "share/doc/rust/COPYRIGHT-library.html").read_text()
    body = unescape(re.sub(r"<[^>]*>", "", page[page.index("<body") :]))
    (folder / "licenses-rust.txt").write_text(re.sub(r"\n\s*\n\s*\n+", "\n\n", body).strip() + "\n")
    print(f"{len(everything)} packages have licenses that fit; notices written for the {len(inside)} in the web simulator")


main()

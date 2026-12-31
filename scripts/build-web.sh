#!/usr/bin/env bash
# Builds the web site in dist/. dist/app/index.html is the whole simulator in one file.
# Needs only the installed Rust, wasm-bindgen and python3.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked -p sunrise-app --lib --target wasm32-unknown-unknown
work=target/web
mkdir -p "$work"
wasm-bindgen --target web --no-typescript --out-dir "$work" target/wasm32-unknown-unknown/release/sunrise_app.wasm
scripts/licenses.py "$work"
commit=$(git rev-parse --short HEAD 2>/dev/null || echo "not committed")
python3 - "$work" "$commit" <<'PY'
import base64, gzip, hashlib, pathlib, re, shutil, sys, tomllib, urllib.parse
work, web, dist = pathlib.Path(sys.argv[1]), pathlib.Path("web"), pathlib.Path("dist")
package = tomllib.loads(pathlib.Path("Cargo.toml").read_text())["workspace"]["package"]

version = package["version"]
assert f"Version {version}\n" in pathlib.Path("README.md").read_text(), f"README.md does not say Version {version}"

def fill(name, **values):
    text = (web / name).read_text()
    for key, value in values.items():
        assert f"@{key}@" in text, f"@{key}@ is missing from web/{name}"
        text = text.replace(f"@{key}@", value)
    return text

glue = (work / "sunrise_app.js").read_text()
assert "</script" not in glue, "the generated script would end the page's script early"
def pack(data):
    return base64.b64encode(gzip.compress(data, 9, mtime=0)).decode()

# The simulator is also downloaded on its own, so the notices have to be inside it.
notices = ["licenses.txt", "licenses-rust.txt"]
app = fill("app.html", PROGRAM=pack((work / "sunrise_app_bg.wasm").read_bytes()), GLUE=glue,
           NOTICES=pack(b"\n".join((work / name).read_bytes() for name in notices)),
           ICON=urllib.parse.quote((web / "icon.svg").read_text().strip()))

# The security policy allows only this one inline script, by its digest.
[script] = re.findall(r'<script type="module">(.*?)</script>', app, re.S)
allowed = base64.b64encode(hashlib.sha256(script.encode()).digest()).decode()

if dist.exists():
    shutil.rmtree(dist)
(dist / "app").mkdir(parents=True)
(dist / "app/index.html").write_text(app)
(dist / "index.html").write_text(fill("index.html", SITE_URL=package["homepage"], VERSION=f"{version} ({sys.argv[2]})"))
(dist / "_headers").write_text(fill("_headers", SCRIPT_HASH=f"'sha256-{allowed}'"))
for name in ["404.html", "site.css", "icon.svg"]:
    shutil.copy(web / name, dist / name)
for name in notices:
    shutil.copy(work / name, dist / name)
shutil.copytree(web / "images", dist / "images")
size = (dist / "app/index.html").stat().st_size
assert size < 25 * 1024**2, "Cloudflare refuses files over 25 MiB"
print(f"dist/ is ready; the simulator is {size / 1e6:.1f} MB")
PY

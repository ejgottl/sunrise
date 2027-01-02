#!/usr/bin/env python3
"""Check that a published copy of the site matches dist/: scripts/check-site.py URL

Waits up to two minutes for a new version to reach Cloudflare's servers."""

import re
import sys
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

DIST = Path(__file__).resolve().parent.parent / "dist"
# Cloudflare refuses Python's default User-Agent on workers.dev (error 1010).
HEADERS = {"User-Agent": "Mozilla/5.0 (compatible; site-check)", "Cache-Control": "no-cache"}
WAIT_S = 120


def fetch(url):
    try:
        with urllib.request.urlopen(urllib.request.Request(url, headers=HEADERS), timeout=30) as r:
            return r.status, r.headers, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.headers, e.read()
    except OSError as e:  # the address may not answer yet
        return 0, {}, str(e).encode()


def check_one(site, policy, item):
    name, wanted = item
    path = "no-such-page" if name == "404.html" else re.sub(r"(^|/)index\.html$", r"\1", name)
    status, headers, body = fetch(f"{site}/{path}")
    if status != wanted:
        return f"/{path}: status {status}, expected {wanted}"
    if body != (DIST / name).read_bytes():
        return f"/{path}: differs from dist/{name}"
    if name.endswith(".html") and headers.get("Content-Security-Policy") != policy:
        return f"/{path}: wrong or missing security policy"
    return None


def problems(site):
    policy = re.search(r"Content-Security-Policy: (.*)", (DIST / "_headers").read_text())[1].strip()
    pages = {p.relative_to(DIST).as_posix(): 200 for p in DIST.rglob("*") if p.is_file()}
    del pages["_headers"]  # read by Cloudflare, not served
    pages["404.html"] = 404
    items = sorted(pages.items())
    with ThreadPoolExecutor(8) as pool:
        found = [f for f in pool.map(lambda it: check_one(site, policy, it), items) if f]
    return found, len(pages)


def main():
    if len(sys.argv) != 2 or not sys.argv[1].startswith("https://"):
        sys.exit(__doc__)
    site = sys.argv[1].rstrip("/")
    deadline = time.monotonic() + WAIT_S
    while True:
        found, count = problems(site)
        if not found:
            print(f"ok    {site}: {count} files match")
            return
        if time.monotonic() > deadline:
            sys.exit("\n".join([f"FAIL  {site}", *found]))
        time.sleep(5)


main()

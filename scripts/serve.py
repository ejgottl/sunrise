#!/usr/bin/env python3
"""Serve dist/ on this computer with the headers Cloudflare will send: http://127.0.0.1:8417"""

import http.server
import sys
from pathlib import Path

DIST = Path(__file__).resolve().parent.parent / "dist"


class Handler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args):
        super().__init__(*args, directory=DIST)

    def end_headers(self):
        everywhere = (DIST / "_headers").read_text().split("\n\n")[0]
        for line in everywhere.splitlines()[1:]:
            name, value = line.strip().split(": ", 1)
            self.send_header(name, value)
        super().end_headers()


if not (DIST / "_headers").is_file():
    sys.exit("There is no site in dist/ yet. Build it first: scripts/build-web.sh")
print("The site is at http://127.0.0.1:8417. Press Ctrl+C to stop.", flush=True)
http.server.ThreadingHTTPServer(("127.0.0.1", 8417), Handler).serve_forever()

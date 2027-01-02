#!/usr/bin/env bash
# Print one digest of the built site, its publishing settings and the current commit, so that a check
# only counts for what it ran on.
set -euo pipefail
cd "$(dirname "$0")/.."
other=$(find dist ! -type f ! -type d)
if [[ -n "$other" ]]; then
    echo "error: dist/ may only hold plain files, not: $other" >&2
    exit 1
fi
commit=$(git rev-parse HEAD)
files=$(find dist wrangler.jsonc -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum)
printf '%s\n' "$commit" "$files" | sha256sum | cut -d ' ' -f 1

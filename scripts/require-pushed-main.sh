#!/usr/bin/env bash
# Fail unless the working tree is clean and main matches GitHub, so that the published site
# always corresponds to a pushed commit.
set -euo pipefail
cd "$(dirname "$0")/.."
fail() { echo "error: $1" >&2; exit 1; }
[[ "$(git branch --show-current)" == main ]] || fail "switch to main first"
[[ -z "$(git status --porcelain)" ]] || fail "commit or remove local changes first (see git status)"
git fetch --quiet origin main
[[ "$(git rev-parse HEAD)" == "$(git rev-parse origin/main)" ]] || fail "main does not match GitHub; push or pull first"

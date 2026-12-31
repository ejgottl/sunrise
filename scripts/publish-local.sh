#!/usr/bin/env bash
# Publish from this computer: scripts/publish-local.sh [--first]
# Runs every check, then asks for the Cloudflare token without showing or saving it.
# Use --first only the first time, when the Worker does not exist at Cloudflare yet.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ $# -gt 1 || "${1:---first}" != --first ]]; then
    echo "usage: scripts/publish-local.sh [--first]" >&2
    exit 2
fi
scripts/require-pushed-main.sh
scripts/check-all.sh
env -u CLOUDFLARE_API_TOKEN scripts/publish.sh --prepare

if [[ -z "${CLOUDFLARE_ACCOUNT_ID:-}" ]]; then
    read -rp "Cloudflare account ID: " CLOUDFLARE_ACCOUNT_ID
fi
if [[ -z "${CLOUDFLARE_API_TOKEN:-}" ]]; then
    read -rsp "Cloudflare API token (hidden): " CLOUDFLARE_API_TOKEN
    echo
fi
export CLOUDFLARE_ACCOUNT_ID CLOUDFLARE_API_TOKEN
scripts/publish.sh "$@"

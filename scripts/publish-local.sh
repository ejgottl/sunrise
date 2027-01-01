#!/usr/bin/env bash
# Publish from this computer: scripts/publish-local.sh [--first]
# Asks for the Cloudflare token without showing or saving it, then runs every check and publishes.
# Use --first only the first time, when the Worker does not exist at Cloudflare yet.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ $# -gt 1 || "${1:---first}" != --first ]]; then
    echo "usage: scripts/publish-local.sh [--first]" >&2
    exit 2
fi
scripts/require-pushed-main.sh

account=${CLOUDFLARE_ACCOUNT_ID:-}
[[ -n "$account" ]] || read -rp "Cloudflare account ID: " account
account=${account//[[:space:]]/}
if [[ ! "$account" =~ ^[0-9a-f]{32}$ ]]; then
    echo "error: an account ID is 32 digits and letters a to f" >&2
    exit 1
fi

# Asks Cloudflare whether the token may work with this account's Workers. The token goes in through
# standard input, so that it does not show up in the list of running programs.
accepted() {
    local status
    status=$(printf 'header = "Authorization: Bearer %s"\n' "$token" |
        curl --silent --max-time 20 --config - --output /dev/null --write-out '%{http_code}' \
            "https://api.cloudflare.com/client/v4/accounts/$account/workers/scripts") || true
    [[ "$status" == 200 ]] && return
    if [[ "$status" == 000 ]]; then
        echo "Cloudflare could not be reached."
    else
        echo "Cloudflare refused it (status $status). It needs Account > Workers Scripts > Edit for this account."
    fi
    return 1
}
token=${CLOUDFLARE_API_TOKEN:-}
unset CLOUDFLARE_API_TOKEN # the checks below have no use for it
while true; do
    if [[ -z "$token" ]]; then
        read -rsp "Cloudflare API token (hidden, paste it and press Enter): " token
        echo
        token=${token//[[:space:]]/}
    fi
    if [[ ! "$token" =~ ^[A-Za-z0-9_-]+$ ]]; then
        echo "That doesn't look like a token: ${#token} characters, not all of them letters, digits, - or _."
    elif accepted; then
        break
    fi
    token=
done
echo "Cloudflare accepts the token."

scripts/check-all.sh
scripts/publish.sh --prepare
CLOUDFLARE_ACCOUNT_ID=$account CLOUDFLARE_API_TOKEN=$token scripts/publish.sh "$@"

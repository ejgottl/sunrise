#!/usr/bin/env bash
# Upload a checked dist/ to Cloudflare, test it at its private address, then make it live.
# Called by scripts/publish-local.sh and .github/workflows/deploy.yml, which provide
# CLOUDFLARE_API_TOKEN and CLOUDFLARE_ACCOUNT_ID.
#
# --first: the Worker does not exist yet. Wrangler cannot upload a version for later in that case, so
# this deploys directly and then checks it.
# --prepare: only download Wrangler, so that npm install scripts run before the token is present.
set -euo pipefail
cd "$(dirname "$0")/.."
fail() { echo "error: $1" >&2; exit 1; }

mode=${1:-}
[[ $# -le 1 && "$mode" =~ ^(--first|--prepare)?$ ]] || fail "usage: scripts/publish.sh [--first | --prepare]"

version=4.176.2
if [[ "$mode" == --prepare ]]; then
    [[ -z "${CLOUDFLARE_API_TOKEN:-}" ]] || fail "run --prepare without the token"
    npx --yes "wrangler@$version" --version
    exit
fi
wrangler() { npx --no -- "wrangler@$version" "$@"; } # --no: never install anything now
check() { env -u CLOUDFLARE_API_TOKEN -u CLOUDFLARE_ACCOUNT_ID scripts/check-site.py "$1"; }

# On GitHub, deploy.yml only runs for main.
[[ -n "${GITHUB_ACTIONS:-}" ]] || env -u CLOUDFLARE_API_TOKEN scripts/require-pushed-main.sh
[[ -s dist.sha256 && -d dist ]] || fail "run scripts/check-all.sh first"
digest=$(scripts/dist-digest.sh)
[[ -n "$digest" && "$digest" == "$(cat dist.sha256)" ]] ||
    fail "dist/ is missing or changed after it was checked; run scripts/check-all.sh"
[[ -n "${CLOUDFLARE_API_TOKEN:-}" && -n "${CLOUDFLARE_ACCOUNT_ID:-}" ]] ||
    fail "CLOUDFLARE_API_TOKEN and CLOUDFLARE_ACCOUNT_ID must be set"

records=$(mktemp)
trap 'rm -f "$records"' EXIT
export WRANGLER_OUTPUT_FILE_PATH=$records WRANGLER_SEND_METRICS=false

# Read one value from the records Wrangler writes, one JSON object per line.
record() {
    python3 - "$records" "$1" "$2" <<'PY'
import json, sys
path, kind, key = sys.argv[1:]
rows = [json.loads(line) for line in open(path) if line.strip()]
value = [row for row in rows if row["type"] == kind][-1][key]
if isinstance(value, list):
    value = next(v for v in value if "workers.dev" in v)
if not value:
    sys.exit(f"error: Wrangler reported no {key}; are preview URLs switched on for the Worker?")
print(value if "://" in value or key != "targets" else f"https://{value}")
PY
}

if [[ "$mode" == --first ]]; then
    wrangler deploy
    live=$(record deploy targets)
    check "$live"
    echo "Published: $live"
    echo "Now attach the domain, as described in PUBLISHING.md"
    exit
fi

wrangler versions upload
uploaded=$(record version-upload version_id)
preview=$(record version-upload preview_url)
check "$preview" || fail "the uploaded version failed its checks; the live site was not changed"
wrangler versions deploy "$uploaded@100%" --yes
public=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["workspace"]["package"]["homepage"])')
check "$public" || fail "the new version is live but failed its checks at $public. Try again with: scripts/check-site.py $public
If it still fails, roll back at Cloudflare: Workers & Pages > sunrise > Deployments"
echo "Published: $public"

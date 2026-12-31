#!/usr/bin/env bash
# Publish through GitHub Actions: start deploy.yml on main and follow it to the end.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ $# -gt 0 ]]; then
    echo "usage: scripts/publish-github.sh (no options)" >&2
    exit 2
fi
scripts/require-pushed-main.sh
# Only runs started by hand for this commit, so that another run is not mistaken for this one.
newest() {
    gh run list --workflow deploy.yml --event workflow_dispatch --commit "$(git rev-parse HEAD)" \
        --limit 1 --json databaseId --jq '.[0].databaseId // 0'
}
before=$(newest)
gh workflow run deploy.yml --ref main
for _ in {1..30}; do
    sleep 2
    run=$(newest)
    if [[ "$run" != "$before" ]]; then
        exec gh run watch "$run" --exit-status
    fi
done
echo "error: the run did not appear; look at: gh run list --workflow deploy.yml" >&2
exit 1

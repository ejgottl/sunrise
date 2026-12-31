#!/usr/bin/env bash
# Every check, then the site in dist/. Publishing requires this to have passed: dist.sha256 records
# exactly what did. The two parts build for different targets, so they run side by side.
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
rm -f dist.sha256
logs=$(mktemp -d)
trap 'rm -rf "$logs"' EXIT
rustc --version

native() {
    cargo fmt --check &&
        cargo clippy --locked --workspace --all-targets -- -D warnings &&
        cargo test --locked --workspace
}
web() {
    cargo clippy --locked -p sunrise-app --lib --target wasm32-unknown-unknown -- -D warnings &&
        scripts/build-web.sh
}

declare -A jobs
for part in native web; do
    "$part" >"$logs/$part" 2>&1 &
    jobs[$part]=$!
done
failed=0
for part in native web; do
    if wait "${jobs[$part]}"; then
        echo "ok    $part"
        grep -E '^(test result: .* [1-9][0-9]* passed|dist/ is ready)' "$logs/$part"
    else
        failed=1
        echo "FAIL  $part"
        cat "$logs/$part"
    fi
done
((failed)) && exit 1
scripts/dist-digest.sh >dist.sha256 || exit 1
echo "All checks passed. dist/ is $(cat dist.sha256)"

#!/usr/bin/env bash
# The app image's allocator (E24 T6): docker/app.Dockerfile builds ssp-app with
# mimalloc unless a build names another, so an export ships it; the feature it
# names is the app's own, and its global allocator is mimalloc's.
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
FAILED=0

check() {
    if [[ "$2" == "$3" ]]; then
        printf 'ok    %s\n' "$1"
    else
        printf 'FAIL  %s\n      expected: %s\n      found:    %s\n' "$1" "$3" "$2"
        FAILED=1
    fi
}

check "the app image builds with mimalloc unless told otherwise" \
    "$(grep -m1 '^ARG SSP_APP_FEATURES=' "$ROOT/docker/app.Dockerfile")" 'ARG SSP_APP_FEATURES="mimalloc"'
check "the build passes that feature to cargo" \
    "$(grep -c -- '--features "$SSP_APP_FEATURES"' "$ROOT/docker/app.Dockerfile")" "1"
check "ssp-app declares the mimalloc feature" \
    "$(grep -m1 '^mimalloc = ' "$ROOT/crates/ssp-app/Cargo.toml")" 'mimalloc = ["dep:mimalloc"]'
check "the feature makes mimalloc the global allocator" \
    "$(grep -A2 '^#\[cfg(feature = "mimalloc")\]$' "$ROOT/crates/ssp-app/src/main.rs" | grep -c 'mimalloc::MiMalloc')" "1"

exit "$FAILED"

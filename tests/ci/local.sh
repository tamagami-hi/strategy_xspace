#!/usr/bin/env bash
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
LOCAL="$ROOT/tools/ci/local.sh"
FAILED=0

expect() {
    local name="$1" want_status="$2" want_text="$3" output status
    shift 3
    output="$("$LOCAL" "$@" 2>&1)"
    status=$?
    if [[ "$status" == "$want_status" && "$output" == *"$want_text"* ]]; then
        printf 'ok    %s\n' "$name"
    else
        printf 'FAIL  %s\n      expected: status %s holding %s\n      found:    status %s: %s\n' \
            "$name" "$want_status" "$want_text" "$status" "$output"
        FAILED=1
    fi
}

expect 'help lists the jobs in CI order' 0 'rust python dashboard e2e release images' --help
expect 'help names the containers it makes' 0 'ssp-ci-postgres-<pid>' -h
expect 'an unknown option is refused' 1 "unknown option '--frob'" --frob
expect 'an unknown job is refused' 1 "unknown job 'deploy'" --only rust,deploy
expect 'an empty job list is refused' 1 '--only needs at least one job' --only ''
expect 'a port must be a number' 1 '--port needs a port number' --port five
expect 'build jobs must be a whole number' 1 '--jobs needs a whole number above 0' --jobs 0

if [[ "$(id -u)" -eq 0 ]]; then
    expect 'root is refused before anything runs' 1 'refusing to run as root' --only release
else
    printf 'skip  root is refused before anything runs (not running as root)\n'
fi

exit "$FAILED"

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
expect 'help describes the shards' 0 '--shards <n>' --help
expect 'help names the serial run' 0 '--serial' --help
expect 'more than 16 shards are refused' 1 '--shards needs a whole number from 1 to 16' --shards 17
expect 'zero shards are refused' 1 '--shards needs a whole number from 1 to 16' --shards 0
expect 'logs need a folder' 1 '--logs needs a folder' --logs ''

shards() {
    bash -c 'source "$1"; shard_count "$2" "$3"' _ "$LOCAL" "$1" "$2" 2>&1
}

check() {
    local name="$1" found="$2" want="$3"
    if [[ "$found" == "$want" ]]; then
        printf 'ok    %s\n' "$name"
    else
        printf 'FAIL  %s\n      expected: %s\n      found:    %s\n' "$name" "$want" "$found"
        FAILED=1
    fi
}

check 'sourcing the runner runs nothing' "$(bash -c 'source "$1"; echo sourced' _ "$LOCAL" 2>&1)" sourced
check 'six shards fit in 12 GiB free' "$(shards 6 12288)" 6
check 'four shards when 7.8 GiB are free' "$(shards 6 7800)" 4
check 'one shard at least when memory is short' "$(shards 6 1000)" 1
check 'never more shards than asked' "$(shards 2 30000)" 2

side() {
    local folder
    folder="$(mktemp -d)"
    bash -c '
        source "$1"
        set +e
        LOGS="$2"
        SIDE_BY_SIDE=(early late)
        SELECTED=(early late)
        job_early() { false; true; }
        job_late() { true; }
        (side_by_side >/dev/null 2>&1)
        printf "status %s: " "$?"
        sort "$2/summary.txt" | cut -f1,2 | tr "\t\n" ": "
    ' _ "$LOCAL" "$folder" 2>&1
    rm -rf "$folder"
}

check 'a job whose early step fails is failed, the others still run' "$(side)" 'status 1: early:failed late:passed '

if [[ "$(id -u)" -eq 0 ]]; then
    expect 'root is refused before anything runs' 1 'refusing to run as root' --only release
else
    printf 'skip  root is refused before anything runs (not running as root)\n'
fi

exit "$FAILED"

#!/usr/bin/env bash
# shellcheck disable=SC2034,SC2154

ensure_logs() {
    if [[ -z "$LOGS" ]]; then
        LOGS="$ROOT/.temp/ci-and-deploy/localci/$(date +%Y%m%d-%H%M%S)-$(git -C "$ROOT" rev-parse --short HEAD)"
    fi
    mkdir -p "$LOGS"
}

stop_tree() {
    local pid="$1" child
    for child in $(pgrep -P "$pid" 2>/dev/null); do
        stop_tree "$child"
    done
    kill "$pid" 2>/dev/null || true
}

prepare() {
    if selected python || selected e2e; then need uv python; uv_sync; fi
    if selected dashboard || selected e2e; then need npm dashboard; npm_ci; fi
}

side_by_side() {
    local logs="$LOGS" job pid failed=() pids=() names=()
    for job in "${SIDE_BY_SIDE[@]}"; do
        selected "$job" || continue
        (
            set +e
            started=$SECONDS
            (set -e; "job_$job") >"$logs/$job.log" 2>&1
            status=$?
            printf '%s\t%s\t%ss\n' "$job" "$([[ $status -eq 0 ]] && echo passed || echo failed)" \
                "$((SECONDS - started))" >>"$logs/summary.txt"
            exit "$status"
        ) &
        pids+=("$!")
        names+=("$job")
        RUNNING+=("$!")
        step "$job started: $logs/$job.log"
    done
    for pid in "${!pids[@]}"; do
        wait "${pids[$pid]}" || failed+=("${names[$pid]}")
    done
    step "side by side:"
    [[ -f "$logs/summary.txt" ]] && column -t -s $'\t' "$logs/summary.txt"
    for job in ${failed[@]+"${failed[@]}"}; do
        printf '\n--- the end of %s.log\n' "$job"
        tail -n 30 "$logs/$job.log"
    done
    [[ ${#failed[@]} -eq 0 ]] || die "failed: ${failed[*]}; logs in $logs"
}

available_mib() {
    awk '/^MemAvailable:/ { print int($2 / 1024) }' /proc/meminfo 2>/dev/null || true
}

shard_count() {
    local asked="$1" available="$2" fit
    fit=$(((available - RESERVE_MIB) / SHARD_MIB))
    ((fit < 1)) && fit=1
    ((fit < asked)) && asked="$fit"
    printf '%s\n' "$asked"
}

journeys() {
    local available shards i pids=() failed=() logs
    available="$(available_mib)"
    shards="$SHARDS"
    [[ -n "$available" ]] && shards="$(shard_count "$SHARDS" "$available")"
    if [[ "$shards" -eq 1 ]]; then
        in_dir ui npm run e2e
        return
    fi
    logs="$LOGS"
    step "the journeys as $shards shards (asked $SHARDS, ${available:-unknown} MiB free), logs in $logs/e2e-<n>.log"
    for i in $(seq 1 "$shards"); do
        (cd "$ROOT/ui" && SSP_E2E_PORT=$((31450 + 10 * (i - 1))) npx playwright test --shard="$i/$shards") \
            >"$logs/e2e-$i.log" 2>&1 &
        pids+=("$!")
        RUNNING+=("$!")
    done
    for i in $(seq 1 "$shards"); do
        wait "${pids[$((i - 1))]}" || failed+=("$i")
        printf 'shard %s: %s\n' "$i" "$(grep -E '^ +[0-9]+ (passed|failed|flaky)' "$logs/e2e-$i.log" | tr -s ' ' | tr '\n' ' ')"
    done
    [[ ${#failed[@]} -eq 0 ]] || die "journey shards failed: ${failed[*]}; see $logs/e2e-<n>.log"
}

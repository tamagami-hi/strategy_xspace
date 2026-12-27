#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# shellcheck source=tools/ci/parallel.sh
source "$ROOT/tools/ci/parallel.sh"
ORDER=(rust python dashboard e2e release images)
PG_IMAGE=postgres:17-alpine
RUN_ID="$$"
PG_NAME="ssp-ci-postgres-$RUN_ID"
PG_PORT=""
COVERAGE=true
AUDIT=true
ALLOW_ROOT=false
SELECTED=(rust python dashboard release)
STARTED=()
BUILT=()
UV_READY=false
NPM_READY=false
SERIAL=false
SHARDS=6
SHARD_MIB=1400
RESERVE_MIB=2048
LOGS=""
SIDE_BY_SIDE=(rust python dashboard release)
RUNNING=()

usage() {
    cat <<USAGE
usage: tools/ci/local.sh [options]

Runs the checks of .github/workflows/ci.yml on this machine:
rust (fmt, clippy, the tests under cargo llvm-cov with the 80% line gate,
cargo audit), python (ruff, pytest with the 80% gate), dashboard (typecheck,
Vitest with coverage, build, npm audit), e2e (the Playwright journeys),
release (shell syntax, ShellCheck when installed, the release and CI script
tests, the path contract, the two env examples) and images (each image built,
started under the compose hardening, its two log lines and uid 10001).

rust, python, dashboard and release run side by side, each into its own log
under the run's folder, then e2e and images, if those passed. The journeys
run as shards, each a Playwright run with its own app, database and port
block (SSP_E2E_PORT 31450, 31460, ...): fewer than asked when the memory
free leaves less than $SHARD_MIB MiB a shard after $RESERVE_MIB MiB, and
never fewer than one. --serial runs every job in order in this terminal.

The tests get their own Postgres ($PG_IMAGE, the image and credentials CI
uses, max_connections 300 for the side-by-side jobs and the shards) in a
container named ssp-ci-postgres-<pid> on a free 127.0.0.1 port, removed at
exit with every other ssp-ci-* container and image it made. It touches no
other container. Run it under nice and, when other checkouts build Rust,
under their shared build lock.

options:
  --plain         Rust tests with cargo test, without coverage
  --e2e           also run the Playwright journeys
  --images        also build and check the three images
  --only <jobs>   run only these jobs, comma-separated, from:
                  ${ORDER[*]}
  --no-audit      skip cargo audit and npm audit (they need the network)
  --jobs <n>      cargo's build jobs, also passed to the image builds
  --port <n>      the test Postgres's port on 127.0.0.1 (default: a free one)
  --serial        run the jobs one after another in this terminal
  --shards <n>    the journeys as n shards at most, 1 to 16 (default $SHARDS)
  --logs <dir>    the run's folder (default .temp/ci-and-deploy/localci/
                  <date>-<time>-<commit>)
  --allow-root    run as root or under sudo, which is refused otherwise
  -h, --help      show this and exit
USAGE
}

die() {
    printf 'local.sh: %s\n' "$*" >&2
    exit 1
}

step() { printf '\n==> %s\n' "$*"; }

run() {
    step "$*"
    "$@"
}

in_dir() {
    local dir="$1"
    shift
    step "($dir) $*"
    (cd "$ROOT/$dir" && "$@")
}

need() {
    command -v "$1" >/dev/null 2>&1 || die "$1 is not installed; it is needed for the $2 checks"
}

selected() {
    local job
    for job in "${SELECTED[@]}"; do
        [[ "$job" == "$1" ]] && return 0
    done
    return 1
}

add_job() {
    selected "$1" || SELECTED+=("$1")
}

only_jobs() {
    local job wanted=()
    SELECTED=()
    IFS=, read -r -a wanted <<<"$1"
    for job in ${wanted[@]+"${wanted[@]}"}; do
        [[ " ${ORDER[*]} " == *" $job "* ]] || die "unknown job '$job'; the jobs are: ${ORDER[*]}"
        add_job "$job"
    done
    [[ ${#SELECTED[@]} -gt 0 ]] || die "--only needs at least one job"
}

parse() {
    while [[ $# -gt 0 ]]; do
        case "$1" in
            -h | --help) usage; exit 0 ;;
            --plain) COVERAGE=false ;;
            --e2e) add_job e2e ;;
            --images) add_job images ;;
            --no-audit) AUDIT=false ;;
            --allow-root) ALLOW_ROOT=true ;;
            --serial) SERIAL=true ;;
            --shards)
                [[ $# -ge 2 && "$2" =~ ^[1-9][0-9]*$ && "$2" -le 16 ]] || die "--shards needs a whole number from 1 to 16"
                SHARDS="$2"
                shift ;;
            --logs)
                [[ $# -ge 2 && -n "$2" ]] || die "--logs needs a folder"
                LOGS="$2"
                shift ;;
            --only)
                [[ $# -ge 2 ]] || die "--only needs a list of jobs"
                only_jobs "$2"
                shift ;;
            --jobs)
                [[ $# -ge 2 && "$2" =~ ^[1-9][0-9]*$ ]] || die "--jobs needs a whole number above 0"
                export CARGO_BUILD_JOBS="$2"
                shift ;;
            --port)
                [[ $# -ge 2 && "$2" =~ ^[1-9][0-9]*$ && "$2" -le 65535 ]] || die "--port needs a port number"
                PG_PORT="$2"
                shift ;;
            *) usage >&2; die "unknown option '$1'" ;;
        esac
        shift
    done
}

cleanup() {
    local status=$? item
    for item in ${RUNNING[@]+"${RUNNING[@]}"}; do
        stop_tree "$item"
    done
    wait 2>/dev/null || true
    for item in ${STARTED[@]+"${STARTED[@]}"}; do
        docker rm -f "$item" >/dev/null 2>&1 || true
    done
    for item in ${BUILT[@]+"${BUILT[@]}"}; do
        docker image rm "$item" >/dev/null 2>&1 || true
    done
    exit "$status"
}

free_port() {
    local port
    for port in $(seq 54330 54399); do
        if ! (exec 3<>"/dev/tcp/127.0.0.1/$port") 2>/dev/null; then
            printf '%s\n' "$port"
            return 0
        fi
    done
    return 1
}

start_postgres() {
    need docker postgres
    if [[ -z "$PG_PORT" ]]; then
        PG_PORT="$(free_port)" || die "no free port from 54330 to 54399 for the test Postgres; pass --port"
    fi
    step "the test Postgres: $PG_NAME on 127.0.0.1:$PG_PORT"
    docker run -d --name "$PG_NAME" \
        -e POSTGRES_USER=ssp_test -e POSTGRES_PASSWORD=ssp_test -e POSTGRES_DB=strategy_space \
        -p "127.0.0.1:$PG_PORT:5432" --tmpfs /var/lib/postgresql/data "$PG_IMAGE" \
        -c max_connections=300 >/dev/null
    STARTED+=("$PG_NAME")
    local tries
    for tries in $(seq 60); do
        if docker exec "$PG_NAME" pg_isready -h 127.0.0.1 -U ssp_test -d postgres >/dev/null 2>&1; then
            export SSP_TEST_DATABASE_URL="postgres://ssp_test:ssp_test@127.0.0.1:$PG_PORT/postgres"
            return 0
        fi
        sleep 1
    done
    die "the test Postgres was not ready after $tries s"
}

uv_sync() {
    [[ "$UV_READY" == true ]] && return 0
    in_dir python uv sync --locked
    UV_READY=true
}

npm_ci() {
    [[ "$NPM_READY" == true ]] && return 0
    in_dir ui npm ci --no-fund --no-audit
    NPM_READY=true
}

job_rust() {
    need cargo rust
    run cargo fmt --check
    run cargo clippy --all-targets --locked -- -D warnings
    run cargo clippy -p ssp-app --features jemalloc --all-targets --locked -- -D warnings
    run cargo clippy -p ssp-app --features mimalloc --all-targets --locked -- -D warnings
    if [[ "$COVERAGE" == true ]]; then
        cargo llvm-cov --version >/dev/null 2>&1 || die "cargo-llvm-cov is not installed; install it or pass --plain"
        run cargo llvm-cov --workspace --locked --ignore-filename-regex '/tests/' --fail-under-lines 80
    else
        run cargo test --locked
    fi
    if [[ "$AUDIT" == true ]]; then
        cargo audit --version >/dev/null 2>&1 || die "cargo-audit is not installed; install it or pass --no-audit"
        run cargo audit
    fi
}

job_python() {
    need uv python
    uv_sync
    in_dir python uv run --locked ruff check
    in_dir python uv run --locked pytest ../tests/python --cov=ssp_worker --cov-report=term-missing --cov-fail-under=80
}

job_dashboard() {
    need npm dashboard
    npm_ci
    in_dir ui npm run typecheck
    in_dir ui npm run coverage
    in_dir ui npm run build
    if [[ "$AUDIT" == true ]]; then
        in_dir ui npm audit --omit=dev --audit-level=high
    fi
}

job_e2e() {
    need cargo e2e
    need uv e2e
    need npm e2e
    run cargo build --locked -p ssp-app --bin ssp-app --example whatif_day
    uv_sync
    npm_ci
    in_dir ui npm run build
    in_dir ui npx playwright install chromium
    journeys
}


job_release() {
    local scripts=(release_manager/status.sh release_manager/lib/*.sh release_manager/stacks/*/*.sh
        tests/release/*.sh tools/ci/*.sh tests/ci/*.sh)
    local file
    step "shell syntax of ${#scripts[@]} scripts"
    for file in "${scripts[@]}"; do bash -n "$file"; done
    if command -v shellcheck >/dev/null 2>&1; then
        run shellcheck -x -S warning "${scripts[@]}"
    else
        step "shellcheck is not installed: skipped here, CI runs it"
    fi
    for file in tests/release/*.sh tests/ci/*.sh; do run "$file"; done
    step "the path contract"
    RM_DIR="$ROOT/release_manager" bash -c 'source release_manager/lib/stacks.sh; source release_manager/lib/hosts.sh; source release_manager/lib/paths.sh; host_use beonedge; paths_validate strategy_space "$(stack_paths_file strategy_space)"'
    step "the env examples declare the same keys"
    diff <(grep -oE '^[A-Z_]+=' config/env.example | sort) <(grep -oE '^[A-Z_]+=' release_manager/stacks/strategy_space/.env.example | sort)
}

accept_lines() {
    case "$1" in
        app) printf 'configuration incomplete\nserving the dashboard from /app/ui/dist\n' ;;
        feed) printf 'feed configuration incomplete\nserving the market data API on 0.0.0.0:47451\n' ;;
        worker) printf 'worker configuration incomplete\nworker waiting for jobs\n' ;;
    esac
}

check_image() {
    local key="$1" tag="ssp-ci-$1:local-$RUN_ID" name="ssp-ci-$1-$RUN_ID" logs line
    local build_args=()
    [[ -n "${CARGO_BUILD_JOBS:-}" ]] && build_args=(--build-arg "CARGO_BUILD_JOBS=$CARGO_BUILD_JOBS")
    run docker build ${build_args[@]+"${build_args[@]}"} -f "docker/$key.Dockerfile" -t "$tag" .
    BUILT+=("$tag")
    step "$key: starts unconfigured under the compose hardening, runs as 10001"
    docker run -d --name "$name" --read-only --tmpfs /tmp --cap-drop ALL \
        --security-opt no-new-privileges:true "$tag" >/dev/null
    STARTED+=("$name")
    sleep 6
    logs="$(docker logs "$name" 2>&1)"
    while IFS= read -r line; do
        grep -qF "$line" <<<"$logs" || die "the $key image did not log '$line'; it logged: $logs"
    done < <(accept_lines "$key")
    [[ "$(docker inspect -f '{{.State.Status}}' "$name")" == running ]] || die "the $key image did not stay running"
    [[ "$(docker run --rm --name "$name-uid" --entrypoint id "$tag" -u)" == 10001 ]] || die "the $key image does not run as uid 10001"
    [[ "$(docker run --rm --name "$name-gid" --entrypoint id "$tag" -g)" == 10001 ]] || die "the $key image does not run as gid 10001"
    docker rm -f "$name" >/dev/null
}

job_images() {
    need docker images
    local key
    for key in app feed worker; do check_image "$key"; done
}

main() {
    parse "$@"
    if [[ "$(id -u)" -eq 0 && "$ALLOW_ROOT" != true ]]; then
        die "refusing to run as root or under sudo; run it as your own user, or pass --allow-root"
    fi
    cd "$ROOT"
    trap cleanup EXIT
    trap 'exit 130' INT TERM
    if [[ "$SERIAL" != true ]] || selected e2e; then ensure_logs; fi
    if selected rust || selected python || selected e2e; then start_postgres; fi
    local job ran=()
    if [[ "$SERIAL" != true ]]; then
        prepare
        side_by_side
        for job in "${SIDE_BY_SIDE[@]}"; do selected "$job" && ran+=("$job"); done
    fi
    for job in "${ORDER[@]}"; do
        selected "$job" || continue
        [[ "$SERIAL" != true && " ${SIDE_BY_SIDE[*]} " == *" $job "* ]] && continue
        printf '\n### %s\n' "$job"
        "job_$job"
        ran+=("$job")
    done
    printf '\nlocal.sh: every check passed: %s\n' "${ran[*]}"
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
    main "$@"
fi

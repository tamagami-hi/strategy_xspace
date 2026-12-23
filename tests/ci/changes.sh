#!/usr/bin/env bash
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
CHANGES="$ROOT/tools/ci/changes.sh"
FAILED=0

expect() {
    local name="$1" event="$2" paths="$3" want="$4" found
    found="$(printf '%s' "$paths" | "$CHANGES" "$event" | tr '\n' ' ')"
    if [[ "$found" == "$want" ]]; then
        printf 'ok    %s\n' "$name"
    else
        printf 'FAIL  %s\n      expected: %s\n      found:    %s\n' "$name" "$want" "$found"
        FAILED=1
    fi
}

ALL='rust=true python=true dashboard=true e2e=true image_app=true image_feed=true image_worker=true images=true '
NONE='rust=false python=false dashboard=false e2e=false image_app=false image_feed=false image_worker=false images=false '

expect 'nothing changed runs nothing' push '' "$NONE"
expect 'the plans and the top-level notes run nothing' push $'docs/plans/next/dashboard.md\nREADME.md\nCLAUDE.md\nRULES.md\n.gitignore\n' "$NONE"
expect 'the manuals are the dashboard'"'"'s docs page, the MCP server'"'"'s read_manual and the app image' push $'docs/manual/feed-api.md\n' \
    'rust=true python=false dashboard=true e2e=true image_app=true image_feed=false image_worker=false images=true '
expect 'a crate runs Rust, the journeys and the app and feed images' push $'crates/ssp-core/src/lib.rs\n' \
    'rust=true python=false dashboard=false e2e=true image_app=true image_feed=true image_worker=false images=true '
expect 'a Rust test runs Rust alone' push $'tests/unit/ssp-core/archive.rs\ntests/integration/ssp-app/http.rs\n' \
    'rust=true python=false dashboard=false e2e=false image_app=false image_feed=false image_worker=false images=false '
expect 'a migration runs every test job and the app image' push $'migrations/0015_x.sql\n' \
    'rust=true python=true dashboard=true e2e=true image_app=true image_feed=false image_worker=false images=true '
expect 'the worker runs Python, the journeys and its image' push $'python/ssp_worker/jobs.py\n' \
    'rust=false python=true dashboard=false e2e=true image_app=false image_feed=false image_worker=true images=true '
expect 'a worker test runs Python alone' push $'tests/python/ssp_worker/test_jobs.py\n' \
    'rust=false python=true dashboard=false e2e=false image_app=false image_feed=false image_worker=false images=false '
expect 'the dashboard runs its checks, the journeys and the app image' push $'ui/src/main.tsx\n' \
    'rust=false python=false dashboard=true e2e=true image_app=true image_feed=false image_worker=false images=true '
expect 'the release scripts run none of these' push $'release_manager/lib/stacks.sh\ntests/release/span_folder.sh\n' "$NONE"
expect 'a fixture runs every test job' push $'tests/fixtures/examples/example_b.json\n' \
    'rust=true python=true dashboard=true e2e=true image_app=false image_feed=false image_worker=false images=false '
expect 'an unlisted path runs every test job' push $'tools/fyers/cli.py\n' \
    'rust=true python=true dashboard=true e2e=true image_app=false image_feed=false image_worker=false images=false '
expect 'a Dockerfile runs its image alone' push $'docker/feed.Dockerfile\n' \
    'rust=false python=false dashboard=false e2e=false image_app=false image_feed=true image_worker=false images=true '
expect 'the workflow runs everything' push $'.github/workflows/ci.yml\n' "$ALL"
expect 'the CI tools run everything' push $'tools/ci/local.sh\n' "$ALL"
expect 'a pull request builds an image only when its Dockerfile changes' pull_request $'crates/ssp-core/src/lib.rs\nui/src/main.tsx\n' \
    'rust=true python=false dashboard=true e2e=true image_app=false image_feed=false image_worker=false images=false '
expect 'a pull request that changes the build context rules builds every image' pull_request $'.dockerignore\n' \
    'rust=false python=false dashboard=false e2e=false image_app=true image_feed=true image_worker=true images=true '
expect 'a pull request that changes the worker'"'"'s Dockerfile builds it' pull_request $'docker/worker.Dockerfile\n' \
    'rust=false python=false dashboard=false e2e=false image_app=false image_feed=false image_worker=true images=true '

found="$("$CHANGES" push --all </dev/null | tr '\n' ' ')"
if [[ "$found" == "$ALL" ]]; then printf 'ok    --all runs everything\n'; else printf 'FAIL  --all runs everything\n      found: %s\n' "$found"; FAILED=1; fi

if "$CHANGES" sideways </dev/null >/dev/null 2>&1; then printf 'FAIL  an unknown event is refused\n'; FAILED=1; else printf 'ok    an unknown event is refused\n'; fi

exit "$FAILED"

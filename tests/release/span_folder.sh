#!/usr/bin/env bash
# What the release scripts ask of the SPAN folder: a deploy refuses a missing one,
# a rollback never does, and a folder uid 10001 cannot read is a warning.
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SHARED="$ROOT/release_manager/stacks/_shared"
WORK="$(mktemp -d)"
trap 'chmod -R u+rwx "$WORK"; rm -rf "$WORK"' EXIT
FAILED=0

check() {
    if [[ "$2" == "$3" ]]; then
        printf 'ok    %s\n' "$1"
    else
        printf 'FAIL  %s\n      expected: %s\n      found:    %s\n' "$1" "$3" "$2"
        FAILED=1
    fi
}

holds() {
    if [[ "$2" == *"$3"* ]]; then
        printf 'ok    %s\n' "$1"
    else
        printf 'FAIL  %s\n      expected to hold: %s\n      found: %s\n' "$1" "$3" "$2"
        FAILED=1
    fi
}

# a fresh stack: the archive, the cache and the app data exist, the SPAN folder
# does not, and the compose file is the one of this release.
fresh() {
    rm -rf "$WORK/stack"
    mkdir -p "$WORK/stack/archive" "$WORK/stack/cache" "$WORK/stack/data"
    cp "$ROOT/release_manager/stacks/strategy_space/compose.strategy_space.yml" "$WORK/stack/compose.yml"
    grep -v SPAN "$WORK/stack/compose.yml" > "$WORK/stack/before.yml"
}

# run <function> [args…] — in a shell of its own, as the scripts run it.
run() {
    bash -c '
        set -euo pipefail
        source "$1/_ssp_lib.sh"
        P=([data_archive]="$2/archive" [data_span]="$2/span" [data_cache]="$2/cache"
           [data_app]="$2/data" [data_uid]="$(id -u)" [compose_file]="$2/compose.yml"
           [docker]="$2/docker" [image_prefix]=ssp)
        shift 2
        "$@"
    ' _ "$SHARED" "$WORK/stack" "$@" 2>&1
    printf 'status %s\n' "$?"
}

status_of() { sed -n 's/^status //p' <<<"$1"; }

fresh
found="$(run ssp_assert_data_mounts)"
check "the mounts a rollback asserts do not name the SPAN folder" "$(status_of "$found")" 0
found="$(run ssp_assert_span_folder)"
check "a deploy that mounts the SPAN folder refuses a missing one" "$(status_of "$found")" 1
holds "and says how to make it" "$found" "mkdir -p $WORK/stack/span"
mkdir "$WORK/stack/span"
found="$(run ssp_assert_span_folder)"
check "a deploy accepts the folder once it exists" "$(status_of "$found")" 0

fresh
cp "$WORK/stack/before.yml" "$WORK/stack/compose.yml"
found="$(run ssp_assert_span_folder)"
check "a reload of a release that mounts no SPAN folder asks for none" "$(status_of "$found")" 0

fresh
found="$(run ssp_warn_span_folder "$WORK/stack/before.yml")"
check "a rollback to a release that mounts none says nothing" "$found" "status 0"
found="$(run ssp_warn_span_folder "$WORK/stack/compose.yml")"
check "a rollback to one that mounts it is not refused" "$(status_of "$found")" 0
holds "but says the folder is missing" "$found" "SPAN folder missing"
found="$(run ssp_warn_span_folder "$WORK/stack/no-such-archive.yml")"
check "a rollback archive with no compose file is not refused either" "$(status_of "$found")" 0

calls() { grep -c "$2" "$SHARED/$1" || true; }
check "the rollback never asserts the SPAN folder" "$(calls _ssp_rollback.sh ssp_assert_span_folder)" 0
check "the rollback warns of it" "$(calls _ssp_rollback.sh ssp_warn_span_folder)" 1
check "the deploy and the reload assert it" "$(calls _ssp_deploy.sh ssp_assert_span_folder)" 2
check "the deploy asks whether it can be read" "$(calls _ssp_deploy.sh ssp_check_span_readable)" 1

# docker's stand-in records its arguments and answers as told.
docker_that() {
    printf '#!/usr/bin/env bash\nprintf "%%s\\n" "$@" > "%s/stack/docker.args"\nexit %s\n' "$WORK" "$1" > "$WORK/stack/docker"
    chmod +x "$WORK/stack/docker"
}

fresh
mkdir "$WORK/stack/span"
docker_that 0
found="$(run ssp_check_span_readable 1.2.3)"
check "a readable folder passes" "$(status_of "$found")" 0
holds "and is said to be" "$found" "can read the SPAN files"
args="$(cat "$WORK/stack/docker.args")"
holds "asked as the containers' uid" "$args" "$(id -u):$(id -u)"
holds "with the folder read-only" "$args" "$WORK/stack/span:/data/span:ro"
holds "with no network" "$args" "none"
docker_that 3
found="$(run ssp_check_span_readable 1.2.3)"
check "a folder with no file yet is no refusal" "$(status_of "$found")" 0
holds "and says there is none" "$found" "no SPAN file yet"
docker_that 1
found="$(run ssp_check_span_readable 1.2.3)"
check "a folder that cannot be read is a warning" "$(status_of "$found")" 0
holds "and says what it costs" "$found" "cannot read the SPAN files"

# the command itself, run here as this user over real folders.
inside() {
    local script
    script="$(bash -c 'source "$1/_ssp_lib.sh"; printf "%s" "$SSP_SPAN_READ"' _ "$SHARED")"
    sed "s#/data/span#$WORK/stack/span#g" <<<"$script" | sh
    printf '%s' "$?"
}
fresh
mkdir "$WORK/stack/span"
check "a folder with no exchange's folder has no file yet" "$(inside 2>/dev/null)" 3
mkdir -p "$WORK/stack/span/nse/2026-11-04"
check "a day with no file has none either" "$(inside 2>/dev/null)" 3
printf 'x' > "$WORK/stack/span/nse/2026-11-04/nsccl.20261104.i1.spn.zst"
check "one file that reads is enough" "$(inside 2>/dev/null)" 0
mkdir "$WORK/stack/span/nse/2026-11-05"
printf 'x' > "$WORK/stack/span/nse/2026-11-05/nsccl.20261105.i1.spn.zst"
if [[ "$(id -u)" != 0 ]]; then
    chmod 000 "$WORK/stack/span/nse/2026-11-05/nsccl.20261105.i1.spn.zst"
    check "a newest file that cannot be read is found" "$(inside 2>/dev/null)" 1
    chmod 000 "$WORK/stack/span/nse"
    check "a folder that cannot be listed is found" "$(inside 2>/dev/null)" 1
    chmod 755 "$WORK/stack/span/nse"
fi

# diagnose reads the modes, since it runs as the deploy user and changes nothing.
diagnosed() {
    bash -c '
        set -u
        source "$1/release_manager/lib/remote_state.sh"
        paths_get() { jq -r "$2 // \"\"" "$1"; }
        paths_get_opt() { paths_get "$@"; }
        ssp_ssh() { eval "$1"; }
        remote_state_fetch "$2"
        printf "%s\n" "$REMOTE_STATE" | sed -n "s/^SPAN_READABLE=//p"
    ' _ "$ROOT" "$WORK/stack/paths.json"
}
fresh
jq --arg span "$WORK/stack/span" '.data.span_root = $span | .data.uid = 10001' \
    "$ROOT/release_manager/stacks/strategy_space/paths.json" > "$WORK/stack/paths.json"
mkdir "$WORK/stack/span"
check "diagnose: a folder with no day yet" "$(diagnosed)" empty
mkdir -p "$WORK/stack/span/nse/2026-11-04"
printf 'x' > "$WORK/stack/span/nse/2026-11-04/nsccl.20261104.i1.spn.zst"
chmod 755 "$WORK/stack/span" "$WORK/stack/span/nse" "$WORK/stack/span/nse/2026-11-04"
chmod 644 "$WORK/stack/span/nse/2026-11-04/nsccl.20261104.i1.spn.zst"
check "diagnose: a day uid 10001 can read" "$(diagnosed)" yes
chmod 640 "$WORK/stack/span/nse/2026-11-04/nsccl.20261104.i1.spn.zst"
check "diagnose: a file it cannot read" "$(diagnosed)" no
chmod 644 "$WORK/stack/span/nse/2026-11-04/nsccl.20261104.i1.spn.zst"
chmod 750 "$WORK/stack/span/nse"
check "diagnose: a folder it cannot list" "$(diagnosed)" no

exit "$FAILED"

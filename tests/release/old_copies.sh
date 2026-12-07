#!/usr/bin/env bash
# The old copies DEP-12's move left in the app data (DEP-13, DEP-14): a deploy
# removes market/, registry/ and lots/ there, marked .ssp-moved, once every
# rollback release it keeps is D59 (0.1.1-dev.1187) or later, through the stack's
# own image as uid 10001; otherwise it leaves them and says why. The folder itself stays, since it
# is the running release's mount point, and a report says what would go.
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SHARED="$ROOT/release_manager/stacks/_shared"
STACK="$ROOT/release_manager/stacks/strategy_space"
TEST_STACK="$ROOT/release_manager/stacks/strategy_space_test"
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

lacks() {
    if [[ "$2" != *"$3"* ]]; then
        printf 'ok    %s\n' "$1"
    else
        printf 'FAIL  %s\n      expected not to hold: %s\n      found: %s\n' "$1" "$3" "$2"
        FAILED=1
    fi
}

status_of() { sed -n 's/^status //p' <<<"$1"; }

# ── the container's command, run here as this user over real folders ────────

moved_app_data() {
    rm -rf "${WORK:?}/old" "${WORK:?}/home"
    mkdir -p "$WORK/old/market/daily" "$WORK/old/registry" "$WORK/home/market" "$WORK/home/registry"
    printf 'nifty rows' > "$WORK/old/market/daily/NIFTY.parquet"
    printf 'records' > "$WORK/old/registry/registry.v1.log"
    touch -d '-1 minute' "$WORK/old/market/daily/NIFTY.parquet" "$WORK/old/registry/registry.v1.log"
    printf 'moved to the market data drive at then\n' > "$WORK/old/market/.ssp-moved"
    printf 'moved to the market data drive at then\n' > "$WORK/old/registry/.ssp-moved"
    printf 'moved 1 files, 10 bytes at then\n' > "$WORK/home/market/.ssp-whole"
    printf 'moved 1 files, 7 bytes at then\n' > "$WORK/home/registry/.ssp-whole"
}

clear_copy() {
    local script
    script="$(bash -c 'source "$1/_ssp_data_home.sh"; printf "%s" "$SSP_OLD_COPY_CLEAR"' _ "$SHARED")"
    sh -c "$script" sh "$@" 2>&1
    printf '\nstatus %s\n' "$?"
}

inspect() {
    local script
    script="$(bash -c 'source "$1/_ssp_data_home.sh"; printf "%s" "$SSP_DATA_HOME_CHECK"' _ "$SHARED")"
    sh -c "$script" sh "$@" 2>&1 | head -n 1
}

moved_app_data
found="$(clear_copy "$WORK/old" "$WORK/home" market market report)"
check "a report passes" "$(status_of "$found")" 0
holds "and says what would go, files and bytes" "$found" "would 1 10"
check "and removes nothing" "$(cat "$WORK/old/market/daily/NIFTY.parquet")" "nifty rows"
check "nor the mark" "$([[ -f "$WORK/old/market/.ssp-moved" ]] && echo kept)" kept

found="$(clear_copy "$WORK/old" "$WORK/home" market market remove)"
check "a marked old copy of a whole folder is removed" "$(status_of "$found")" 0
holds "and says what went, files and bytes" "$found" "removed 1 10"
check "everything in it goes, the mark too" "$(ls -A "$WORK/old/market")" ""
check "but the folder stays, the running release's mount point" "$([[ -d "$WORK/old/market" ]] && echo kept)" kept
check "the folder on the drive is untouched" "$(ls -A "$WORK/home/market")" ".ssp-whole"
check "and the next deploy finds the folder whole" "$(inspect "$WORK/old" "$WORK/home" market market)" whole
found="$(clear_copy "$WORK/old" "$WORK/home" market market remove)"
check "a second removal changes nothing" "$(status_of "$found")" 0
holds "and says the old copy is empty" "$found" "empty"

moved_app_data
rm "$WORK/home/registry/.ssp-whole"
found="$(clear_copy "$WORK/old" "$WORK/home" registry registry remove)"
holds "an old copy whose folder on the drive is not marked whole is left" "$found" "unwhole"
check "with nothing removed" "$(cat "$WORK/old/registry/registry.v1.log")" "records"

moved_app_data
rm "$WORK/old/registry/.ssp-moved"
found="$(clear_copy "$WORK/old" "$WORK/home" registry registry remove)"
holds "an old copy without the move's mark is left" "$found" "unmarked"
check "with nothing removed" "$(cat "$WORK/old/registry/registry.v1.log")" "records"

moved_app_data
printf 'a later day' > "$WORK/old/market/daily/BANKNIFTY.parquet"
touch -d '+1 minute' "$WORK/old/market/daily/BANKNIFTY.parquet"
found="$(clear_copy "$WORK/old" "$WORK/home" market market remove)"
holds "an old copy written after its move is left" "$found" "newer"
holds "naming what is newer" "$found" "daily/BANKNIFTY.parquet"
check "with nothing removed" "$(cat "$WORK/old/market/daily/NIFTY.parquet")" "nifty rows"

found="$(clear_copy "$WORK/no-app-data" "$WORK/home" market market remove)"
holds "no old copy is nothing to remove" "$found" "absent"

if [[ "$(id -u)" != 0 ]]; then
    moved_app_data
    chmod 555 "$WORK/old/market/daily"
    found="$(clear_copy "$WORK/old" "$WORK/home" market market remove)"
    check "a file uid 10001 cannot remove fails the removal" "$([[ "$(status_of "$found")" != 0 ]] && echo failed)" failed
    check "and the mark stays, so nothing left is taken as newer" "$([[ -f "$WORK/old/market/.ssp-moved" ]] && echo kept)" kept
    chmod 755 "$WORK/old/market/daily"
fi

# ── which releases are D59 or later ─────────────────────────────────────────

from_d59() {
    bash -c 'source "$1/_ssp_data_home.sh"; ssp_release_from_d59 "$2" && echo later || echo older' _ "$SHARED" "$1"
}

check "D59's own label" "$(from_d59 0.1.1-dev.1187.g3c1e2a9b0)" later
check "a later dev label" "$(from_d59 0.1.1-dev.1196.g626e890cd)" later
check "a later dev label built from a dirty tree" "$(from_d59 0.1.1-dev.1200.g626e890cd.dirty)" later
check "the label before D59" "$(from_d59 0.1.1-dev.1186.gabcdef012)" older
check "the first deploy's label" "$(from_d59 0.1.1-dev.852.g3bb63259c)" older
check "the release D59's dev labels lead to" "$(from_d59 0.1.1)" later
check "the release before" "$(from_d59 0.1.0)" older
check "a later minor's dev label" "$(from_d59 0.2.0-dev.3.gabcdef012)" later
check "a name that is no release label" "$(from_d59 before-d59)" older

# ── the deploy's side, with docker's stand-in ───────────────────────────────

fresh() {
    rm -rf "$WORK/stack"
    mkdir -p "$WORK/stack/data/market" "$WORK/stack/data/registry" "$WORK/stack/home"
}

# docker_that <status> [output] — records each container's arguments in
# docker.args.<name> and answers as told.
docker_that() {
    cat > "$WORK/stack/docker" <<EOF
#!/usr/bin/env bash
[[ "\$1" == run ]] || exit 0
name="\$(printf '%s\n' "\$@" | grep -A1 -x -- --name | tail -n 1)"
printf '%s\n' "\$@" > "$WORK/stack/docker.args.\$name"
printf '%s\n' "${2:-removed 3 1234}"
exit $1
EOF
    chmod +x "$WORK/stack/docker"
    rm -f "$WORK/stack/docker.args"*
}

containers() { find "$WORK/stack" -maxdepth 1 -name 'docker.args.*' -printf '%f\n' | sed 's/^docker\.args\.//' | LC_ALL=C sort | tr '\n' ' '; }

run() {
    bash -c '
        set -euo pipefail
        source "$1/_ssp_lib.sh"
        source "$1/_ssp_data_home.sh"
        P=([data_app]="$2/data" [data_uid]="$(id -u)" [docker]="$2/docker"
           [data_market]="$2/home/market" [data_registry]="$2/home/registry"
           [data_lots]="$2/home/lots")
        shift 2
        "$@"
    ' _ "$SHARED" "$WORK/stack" "$@" 2>&1
    printf 'status %s\n' "$?"
}

KEPT=(0.1.1-dev.1187.g3c1e2a9b0 0.1.1-dev.1190.gaaaaaaaaa 0.1.1-dev.1196.g626e890cd)

fresh
docker_that 0
found="$(run ssp_remove_old_copies ssp-app:1.2.3 ssp-old-copy remove "${KEPT[@]}")"
check "with every kept release D59 or later the old copies go" "$(status_of "$found")" 0
check "market, registry and lots, each in its own container" "$(containers)" "ssp-old-copy-lots ssp-old-copy-market ssp-old-copy-registry "
holds "and what went is said" "$found" "removed $WORK/stack/data/market: 3 files, 1234 bytes"
args="$(cat "$WORK/stack/docker.args.ssp-old-copy-market")"
holds "as the containers' uid" "$args" "$(id -u):$(id -u)"
holds "from the stack's own image" "$args" "ssp-app:1.2.3"
holds "with no image pulled" "$args" "never"
holds "with no network" "$args" "none"
holds "the app data writable" "$args" "type=bind,src=$WORK/stack/data,dst=/old
"
holds "the drive's parent read-only" "$args" "type=bind,src=$WORK/stack/home,dst=/parent,readonly"
holds "naming the folder in both places and the removal" "$args" "/old
/parent
market
market
remove"

fresh
docker_that 0 "would 3 1234"
found="$(run ssp_remove_old_copies ssp-app:1.2.3 ssp-old-copy report "${KEPT[@]}")"
check "a report passes" "$(status_of "$found")" 0
holds "and says what a deploy would remove" "$found" "would remove $WORK/stack/data/market: 3 files, 1234 bytes"
args="$(cat "$WORK/stack/docker.args.ssp-old-copy-registry")"
holds "reading the app data read-only" "$args" "type=bind,src=$WORK/stack/data,dst=/old,readonly"
holds "asking for a report" "$args" "registry
registry
report"

fresh
docker_that 0
found="$(run ssp_remove_old_copies ssp-app:1.2.3 ssp-old-copy remove 0.1.1-dev.1150.gabcdef012 "${KEPT[@]:1}")"
check "a kept release from before D59 leaves them" "$(status_of "$found")" 0
check "with no container run" "$(containers)" ""
holds "and says which release keeps them and why" "$found" "0.1.1-dev.1150.gabcdef012 is kept for a rollback and is older than D59 (0.1.1-dev.1187)"
holds "and where they stay" "$found" "$WORK/stack/data/market, $WORK/stack/data/registry and $WORK/stack/data/lots stay"

fresh
docker_that 0
found="$(run ssp_remove_old_copies ssp-app:1.2.3 ssp-old-copy remove)"
check "with no rollback release kept they go" "$(containers)" "ssp-old-copy-lots ssp-old-copy-market ssp-old-copy-registry "

fresh
docker_that 0 "newer
daily/BANKNIFTY.parquet"
found="$(run ssp_remove_old_copies ssp-app:1.2.3 ssp-old-copy remove "${KEPT[@]}")"
check "an old copy written after its move is left, the deploy going on" "$(status_of "$found")" 0
holds "naming what is newer" "$found" "$WORK/stack/data/market/daily/BANKNIFTY.parquet"

fresh
docker_that 0 unwhole
found="$(run ssp_remove_old_copies ssp-app:1.2.3 ssp-old-copy remove "${KEPT[@]}")"
holds "an old copy whose folder on the drive is not whole is left, saying why" "$found" "$WORK/stack/home/market is not marked whole"

fresh
docker_that 1 "rm: cannot remove"
found="$(run ssp_remove_old_copies ssp-app:1.2.3 ssp-old-copy remove "${KEPT[@]}")"
check "a removal that fails is said" "$(status_of "$found")" 1
holds "with the container's words" "$found" "rm: cannot remove"

# ── the old lots copy, the deploy's own command run here (DEP-14) ────────────

# docker_that_runs — runs each container's command here, as this user, over the
# folders its --mount options name.
docker_that_runs() {
    cat > "$WORK/stack/docker" <<'EOF'
#!/usr/bin/env bash
[[ "$1" == run ]] || exit 0
declare -A at=()
while [[ $# -gt 0 && "$1" != -c ]]; do
    if [[ "$1" == --mount ]]; then
        IFS=, read -r _ src dst _ <<<"$2"
        at[${dst#dst=}]="${src#src=}"
        shift
    fi
    shift
done
script="$2"
shift 2
args=()
for arg in "$@"; do args+=("${at[$arg]:-$arg}"); done
exec sh -c "$script" "${args[@]}"
EOF
    chmod +x "$WORK/stack/docker"
}

LOTS_FILE="$WORK/stack/data/lots/dhan/2026-12-02.csv.zst"

lots_moved() {
    fresh
    mkdir -p "$WORK/stack/data/lots/dhan" "$WORK/stack/home/lots/dhan"
    printf 'dhan master' > "$LOTS_FILE"
    touch -d '-1 minute' "$LOTS_FILE"
    printf 'moved to the market data drive at then\n' > "$WORK/stack/data/lots/.ssp-moved"
    printf 'moved 1 files, 11 bytes at then\n' > "$WORK/stack/home/lots/.ssp-whole"
    docker_that_runs
}

# lots_kept <output> <words> — whether the old lots copy is still there and the
# deploy said the words of it.
lots_kept() {
    [[ "$(cat "$LOTS_FILE" 2>/dev/null)" == "dhan master" ]] || { echo "the old lots copy was emptied"; return; }
    [[ "$1" == *"$2"* ]] || { printf 'kept, but the deploy said: %s' "$1"; return; }
    echo "kept, and said"
}

lots_moved
found="$(run ssp_remove_old_copies ssp-app:1.2.3 ssp-old-copy report "${KEPT[@]}")"
check "a report says what would go of the old lots copy, removing nothing" \
    "$(lots_kept "$found" "would remove $WORK/stack/data/lots: 1 files, 11 bytes")" "kept, and said"

found="$(run ssp_remove_old_copies ssp-app:1.2.3 ssp-old-copy remove "${KEPT[@]}")"
holds "a marked old lots copy of a whole folder is removed, saying what went" "$found" \
    "removed $WORK/stack/data/lots: 1 files, 11 bytes"
check "everything in it goes, the mark too, and the folder stays" \
    "$(find "$WORK/stack/data/lots" | sed "s#^$WORK/stack/##")" "data/lots"

lots_moved
rm "$WORK/stack/data/lots/.ssp-moved"
found="$(run ssp_remove_old_copies ssp-app:1.2.3 ssp-old-copy remove "${KEPT[@]}")"
check "an old lots copy without the move's mark is left, saying why" \
    "$(lots_kept "$found" "$WORK/stack/data/lots is left: it lacks the move's mark (.ssp-moved)")" "kept, and said"

lots_moved
rm "$WORK/stack/home/lots/.ssp-whole"
found="$(run ssp_remove_old_copies ssp-app:1.2.3 ssp-old-copy remove "${KEPT[@]}")"
check "an old lots copy whose folder on the drive is not marked whole is left, saying why" \
    "$(lots_kept "$found" "$WORK/stack/data/lots is left: $WORK/stack/home/lots is not marked whole (.ssp-whole)")" "kept, and said"

lots_moved
printf 'a later master' > "$WORK/stack/data/lots/dhan/2026-12-03.csv.zst"
touch -d '+1 minute' "$WORK/stack/data/lots/dhan/2026-12-03.csv.zst"
found="$(run ssp_remove_old_copies ssp-app:1.2.3 ssp-old-copy remove "${KEPT[@]}")"
check "an old lots copy written after its move is left, saying why" \
    "$(lots_kept "$found" "$WORK/stack/data/lots is left: it holds file(s) written after its move")" "kept, and said"
holds "naming what is newer" "$found" "$WORK/stack/data/lots/dhan/2026-12-03.csv.zst"

# ── what the next deploy keeps, for a report ────────────────────────────────

kept_after() {
    bash -c '
        source "$1/_ssp_lib.sh"
        source "$1/_ssp_data_home.sh"
        source "$1/_ssp_deploy.sh"
        P=([rollback_images]="$2" [keep_releases]="$3")
        ssp_kept_after_deploy "$4" | LC_ALL=C sort | tr "\n" " "
    ' _ "$SHARED" "$WORK/rollbacks" "$@"
}

rm -rf "$WORK/rollbacks"
mkdir -p "$WORK/rollbacks/0.1.1-dev.1150.ga" "$WORK/rollbacks/0.1.1-dev.1187.gb" "$WORK/rollbacks/0.1.1-dev.1190.gc"
touch -d '-3 days' "$WORK/rollbacks/0.1.1-dev.1150.ga"
touch -d '-2 days' "$WORK/rollbacks/0.1.1-dev.1187.gb"
touch -d '-1 day' "$WORK/rollbacks/0.1.1-dev.1190.gc"
check "the next deploy keeps the running release and the newest kept, keep_releases in all" \
    "$(kept_after 3 0.1.1-dev.1196.gd)" "0.1.1-dev.1187.gb 0.1.1-dev.1190.gc 0.1.1-dev.1196.gd "
check "with room for more it keeps the older too" \
    "$(kept_after 4 0.1.1-dev.1196.gd)" "0.1.1-dev.1150.ga 0.1.1-dev.1187.gb 0.1.1-dev.1190.gc 0.1.1-dev.1196.gd "
check "a running release archived already counts once" \
    "$(kept_after 3 0.1.1-dev.1190.gc)" "0.1.1-dev.1150.ga 0.1.1-dev.1187.gb 0.1.1-dev.1190.gc "

# ── where the release scripts ask for it ────────────────────────────────────

calls() { grep -c -- "$2" "$1" || true; }
order="$(awk '/ssp_prune_rollbacks "/{p=NR} /ssp_remove_old_copies .* remove /{r=NR} END{print (p && r && p < r) ? "after" : "before"}' "$SHARED/_ssp_deploy.sh")"
check "the deploy removes them once the releases are pruned" "$order" after
check "with the rollback releases it keeps" "$(calls "$SHARED/_ssp_deploy.sh" 'remove $(ssp_rollback_versions)')" 1
only_warns="$(awk '/ssp_remove_old_copies .* remove \$\(ssp_rollback_versions\)/{getline; print}' "$SHARED/_ssp_deploy.sh")"
holds "and a failure there only warns" "$only_warns" "|| warn"
check "the deploy reports them without deploying" "$(calls "$SHARED/_ssp_deploy.sh" '--old-copies)')" 1
check "the test stack reports or removes its own" "$(calls "$TEST_STACK/_ssp_test_ops.sh" 'ssp_remove_old_copies "ssp-app:')" 1
check "the live entry point loads the functions" "$(calls "$STACK/strategy_space_deploy.sh" 'source "$HERE/_ssp_data_home.sh"')" 1
lacks "never with sudo" "$(cat "$SHARED/_ssp_data_home.sh" "$SHARED/_ssp_deploy.sh" "$TEST_STACK"/*ssp_test*.sh | grep -v '^ *#')" "sudo "

exit "$FAILED"

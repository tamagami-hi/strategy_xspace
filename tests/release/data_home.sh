#!/usr/bin/env bash
# What the deploy does with the market data's own folders (DEP-12): each is made,
# or moved once from the app data and checked entry by entry, never copied over a
# folder that is already there; a reload or a rollback asks for them only when
# its compose file mounts them.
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

old_app_data() {
    rm -rf "${WORK:?}/old" "${WORK:?}/home" "${WORK:?}/bin"
    mkdir -p "$WORK/old/market/daily" "$WORK/old/market/minutes" "$WORK/old/market/span/nse" \
             "$WORK/old/registry" "$WORK/old/users/1" "$WORK/home" "$WORK/bin"
    printf 'nifty rows' > "$WORK/old/market/daily/NIFTY.parquet"
    printf 'a compact table' > "$WORK/old/market/span/nse/2026-11-04.bin"
    printf 'records' > "$WORK/old/registry/registry.v1.log"
    : > "$WORK/old/registry/registry.lock"
    printf 'a run' > "$WORK/old/users/1/run"
}

move() {
    local script
    script="$(bash -c 'source "$1/_ssp_data_home.sh"; printf "%s" "$SSP_DATA_HOME_MOVE"' _ "$SHARED")"
    PATH="$WORK/bin:$PATH" sh -c "$script" sh "$@" 2>&1
    printf '\nstatus %s\n' "$?"
}

old_app_data
found="$(move "$WORK/old" "$WORK/home" market market)"
check "a folder the app data holds is moved" "$(status_of "$found")" 0
holds "and its files and bytes are counted" "$found" "moved 2 25"
check "the copy holds what the app data holds" \
    "$(diff -r -x .ssp-whole -x .ssp-moved "$WORK/old/market" "$WORK/home/market" && echo same)" same
check "the old copy stays for a rollback" "$(cat "$WORK/old/market/daily/NIFTY.parquet")" "nifty rows"
check "nothing is left half-copied" "$(ls -A "$WORK/home")" market
check "the moved folder is marked whole" "$(sed -n '1s/ at .*//p' "$WORK/home/market/.ssp-whole")" "moved 2 files, 25 bytes"
check "and the old copy marked as moved" "$([[ -f "$WORK/old/market/.ssp-moved" ]] && echo marked)" marked
check "with the old copy's mark left out of the copy" "$([[ -e "$WORK/home/market/.ssp-moved" ]] && echo copied || echo left)" left
check "the old copy's files are no newer than its mark" \
    "$(find "$WORK/old/market" -type f -newer "$WORK/old/market/.ssp-moved" | wc -l)" 0

printf 'rows the rolled-back release wrote' > "$WORK/old/market/daily/NIFTY.parquet"
found="$(move "$WORK/old" "$WORK/home" market market)"
check "a second move changes nothing" "$(status_of "$found")" 0
holds "and says the folder was there" "$found" "present"
check "the folder already there is never copied over" "$(cat "$WORK/home/market/daily/NIFTY.parquet")" "nifty rows"

found="$(move "$WORK/old" "$WORK/home" lots lots)"
check "a folder the app data lacks is made" "$(status_of "$found")" 0
holds "and said to be made" "$found" "made"
check "empty but for its mark" "$(ls -A "$WORK/home/lots")" ".ssp-whole"
check "which says it was made" "$(sed -n '1s/ at .*//p' "$WORK/home/lots/.ssp-whole")" "made empty"
check "for its owner and group only" "$(stat -c %a "$WORK/home/lots")" 750

found="$(move "$WORK/no-app-data" "$WORK/home" registry registry)"
check "with no app data at all the folder is made" "$(status_of "$found")" 0
holds "and said to be made" "$found" "made"

old_app_data
mkdir -p "$WORK/home/.registry.moving"
printf 'a torn copy' > "$WORK/home/.registry.moving/junk"
found="$(move "$WORK/old" "$WORK/home" registry registry)"
check "a copy an earlier deploy left torn is begun again" "$(status_of "$found")" 0
check "and none of it is kept" "$(ls -A "$WORK/home/registry" | LC_ALL=C sort | tr '\n' ' ')" ".ssp-whole registry.lock registry.v1.log "
check "the folder is named as the root, not as the app data's" \
    "$(move "$WORK/old" "$WORK/home" registry ids | tail -n 1; ls -A "$WORK/home/ids" | wc -l)" "status 0
3"

old_app_data
printf '#!/bin/sh\n/bin/cp "$@" && rm -f "%s/home/.market.moving/daily/NIFTY.parquet"\n' "$WORK" > "$WORK/bin/cp"
chmod +x "$WORK/bin/cp"
found="$(move "$WORK/old" "$WORK/home" market market)"
check "a copy that lost a file is refused" "$([[ "$(status_of "$found")" != 0 ]] && echo refused)" refused
holds "and says so" "$found" "differs"
check "and the root is not made from it" "$(ls -A "$WORK/home")" ""

if [[ "$(id -u)" != 0 ]]; then
    old_app_data
    chmod 000 "$WORK/old/market/daily/NIFTY.parquet"
    found="$(move "$WORK/old" "$WORK/home" market market)"
    check "a file uid 10001 cannot read stops the move" "$([[ "$(status_of "$found")" != 0 ]] && echo stopped)" stopped
    check "and the root is not made" "$(ls -A "$WORK/home")" ""
    chmod 644 "$WORK/old/market/daily/NIFTY.parquet"
fi

# ── what a deploy finds of each folder, asked here as this user ─────────────

inspect() {
    local script
    script="$(bash -c 'source "$1/_ssp_data_home.sh"; printf "%s" "$SSP_DATA_HOME_CHECK"' _ "$SHARED")"
    sh -c "$script" sh "$@" 2>&1
    printf 'status %s\n' "$?"
}

old_app_data
check "a folder not there yet is to be moved" "$(inspect "$WORK/old" "$WORK/home" market market | head -n 1)" missing
mkdir "$WORK/home/market"
check "a folder there without the mark a move leaves is not taken as whole" \
    "$(inspect "$WORK/old" "$WORK/home" market market | head -n 1)" unmarked

old_app_data
move "$WORK/old" "$WORK/home" market market >/dev/null
check "a moved folder is whole" "$(inspect "$WORK/old" "$WORK/home" market market | head -n 1)" whole
touch -d '+1 minute' "$WORK/old/market/daily/NIFTY.parquet"
printf 'a new day' > "$WORK/old/market/daily/BANKNIFTY.parquet"
touch -d '+1 minute' "$WORK/old/market/daily/BANKNIFTY.parquet"
found="$(inspect "$WORK/old" "$WORK/home" market market)"
check "files written to the old copy after the move are found" "$(head -n 1 <<<"$found")" newer
check "and named, from the old copy" "$(sed -n '2,$p' <<<"$found" | grep -v '^status' | tr '\n' ' ')" \
    "daily/BANKNIFTY.parquet daily/NIFTY.parquet "
touch -d '+2 minutes' "$WORK/old/market/.ssp-moved"
check "marking the old copy again lets them go" "$(inspect "$WORK/old" "$WORK/home" market market | head -n 1)" whole

old_app_data
move "$WORK/no-app-data" "$WORK/home" lots lots >/dev/null
mkdir "$WORK/old/lots"
check "an old copy made empty after, as a mount point, holds nothing newer" \
    "$(inspect "$WORK/old" "$WORK/home" lots lots | head -n 1)" whole
printf 'a file' > "$WORK/old/lots/dhan.csv"
check "but any file in an old copy the move never marked is newer" \
    "$(inspect "$WORK/old" "$WORK/home" lots lots | head -n 1)" newer
check "a whole folder with no old copy is whole" "$(inspect "$WORK/no-app-data" "$WORK/home" lots lots | head -n 1)" whole

# ── the deploy's side, with docker's stand-in ───────────────────────────────

fresh() {
    rm -rf "$WORK/stack"
    mkdir -p "$WORK/stack/data" "$WORK/stack/home"
    : > "$WORK/stack/stopped"
}

# docker_that <status> [output] [keep] — records each container's arguments in
# docker.args.<name>. A check answers from check.<folder> when there is one, else
# whole or missing as the folder is there or not; a move answers as told, and a
# zero status makes the folder it was asked for, as the container would, unless
# keep is given.
docker_that() {
    cat > "$WORK/stack/docker" <<EOF
#!/usr/bin/env bash
printf '%s\n' "\$@" >> "$WORK/stack/docker.args"
env | grep '^SSP_' | sort > "$WORK/stack/docker.env"
[[ "\$1" == run ]] || exit 0
name="\$(printf '%s\n' "\$@" | grep -A1 -x -- --name | tail -n 1)"
printf '%s\n' "\$@" > "$WORK/stack/docker.args.\$name"
folder="\${@: -1}"
if [[ "\$name" == *-check-* ]]; then
    if [[ -f "$WORK/stack/check.\$folder" ]]; then cat "$WORK/stack/check.\$folder"
    elif [[ -d "$WORK/stack/home/\$folder" ]]; then echo whole
    else echo missing; fi
    exit 0
fi
[[ "$1" == 0 && -z "${3:-}" ]] && mkdir -p "$WORK/stack/home/\$folder"
printf '%s\n' "${2:-made}"
exit $1
EOF
    chmod +x "$WORK/stack/docker"
    rm -f "$WORK/stack/docker.args"*
}

stack_files() { find "$WORK/stack" -mindepth 1 -maxdepth 1 -printf '%f\n'; }
moves() { stack_files | grep -c '^docker.args.ssp-move-[a-z]*$' || true; }
checks() { stack_files | grep -c '^docker.args.ssp-move-check-' || true; }

run() {
    bash -c '
        set -euo pipefail
        source "$1/_ssp_lib.sh"
        source "$1/_ssp_data_home.sh"
        P=([data_app]="$2/data" [data_uid]="${UID_FOR_TEST:-$(id -u)}" [docker]="$2/docker"
           [data_market]="$2/home/market" [data_registry]="$2/home/registry"
           [data_lots]="$2/home/lots" [stack_dir]="$2" [compose_project]=strategy_space
           [compose_file]="$2/compose.yml" [data_archive]=/a [data_span]=/s [data_rates]=/rt [data_cache]=/c)
        stack="$2"
        stop() { printf "stopped\n" >> "$stack/stopped"; }
        shift 2
        "$@"
    ' _ "$SHARED" "$WORK/stack" "$@" 2>&1
    printf 'status %s\n' "$?"
}

fresh
mkdir "$WORK/stack/home/market" "$WORK/stack/home/registry" "$WORK/stack/home/lots"
docker_that 0
found="$(run ssp_prepare_data_home ssp-app:1.2.3 ssp-move stop)"
check "with every folder whole the deploy passes" "$(status_of "$found")" 0
check "asks once of each folder" "$(checks)" 3
check "moves none" "$(moves)" 0
check "and stops nothing" "$(cat "$WORK/stack/stopped")" ""
args="$(cat "$WORK/stack/docker.args.ssp-move-check-market")"
holds "the check reads the app data read-only" "$args" "type=bind,src=$WORK/stack/data,dst=/old,readonly"
holds "and the parent read-only" "$args" "type=bind,src=$WORK/stack/home,dst=/parent,readonly"
holds "with the parent's group, so it may enter it" "$args" "--group-add
$(stat -c %g "$WORK/stack/home")"
holds "with no network" "$args" "none"

fresh
mkdir "$WORK/stack/home/market" "$WORK/stack/home/registry" "$WORK/stack/home/lots"
printf 'unmarked\n' > "$WORK/stack/check.registry"
docker_that 0
found="$(run ssp_prepare_data_home ssp-app:1.2.3 ssp-move stop)"
check "a folder there but not marked whole stops the deploy" "$(status_of "$found")" 2
holds "and says which and why" "$found" "$WORK/stack/home/registry is there without the mark"
holds "and how to have it made again, never into a folder set aside before" "$found" "mv -T $WORK/stack/home/registry $WORK/stack/home/registry.aside-"
check "before anything is stopped" "$(cat "$WORK/stack/stopped")" ""
check "or moved" "$(moves)" 0

fresh
mkdir "$WORK/stack/home/market" "$WORK/stack/home/registry" "$WORK/stack/home/lots"
printf 'newer\nregistry.v1.log\n' > "$WORK/stack/check.registry"
printf 'newer\ndaily/NIFTY.parquet\ndaily/BANKNIFTY.parquet\n' > "$WORK/stack/check.market"
docker_that 0
found="$(run ssp_prepare_data_home ssp-app:1.2.3 ssp-move stop)"
check "an old copy written after its move stops the deploy" "$(status_of "$found")" 2
holds "and names what is newer" "$found" "$WORK/stack/data/registry/registry.v1.log"
holds "in every old copy" "$found" "$WORK/stack/data/market/daily/BANKNIFTY.parquet"
holds "and the way to keep it" "$found" "mv -T $WORK/stack/home/registry $WORK/stack/home/registry.aside-"
holds "and the way to let it go" "$found" "/old/registry/.ssp-moved"
check "before anything is stopped" "$(cat "$WORK/stack/stopped")" ""
check "or moved" "$(moves)" 0

fresh
mkdir "$WORK/stack/home/registry" "$WORK/stack/home/lots"
docker_that 0 "moved 3 1234"
found="$(run ssp_prepare_data_home ssp-app:1.2.3 ssp-move stop)"
check "a missing folder is moved" "$(status_of "$found")" 0
holds "and the count and size are said" "$found" "3 files, 1234 bytes"
check "with the app stopped first, once" "$(cat "$WORK/stack/stopped")" stopped
args="$(cat "$WORK/stack/docker.args")"
check "in one container, for the missing folder only" "$(moves)" 1
args="$(cat "$WORK/stack/docker.args.ssp-move-market")"
holds "named as asked" "$args" "ssp-move-market"
holds "as the containers' uid" "$args" "$(id -u):$(id -u)"
holds "with the parent's group, so it may make a folder there" "$args" "--group-add
$(stat -c %g "$WORK/stack/home")"
holds "the app data by --mount, never made by docker, writable for its mark" "$args" "type=bind,src=$WORK/stack/data,dst=/old
"
holds "the parent writable" "$args" "type=bind,src=$WORK/stack/home,dst=/parent
"
holds "with no network" "$args" "none"
holds "with no image pulled" "$args" "never"
holds "from the incoming image" "$args" "ssp-app:1.2.3"
holds "naming the folder in both places" "$args" "/old
/parent
market
market"

fresh
rmdir "$WORK/stack/data"
docker_that 0
found="$(run ssp_prepare_data_home ssp-app:1.2.3 ssp-move stop)"
check "with no app data the folders are made" "$(status_of "$found")" 0
lacks "and no app data is mounted" "$(cat "$WORK/stack/docker.args")" "dst=/old"
check "one container a folder" "$(moves)" 3

fresh
docker_that 1
found="$(run ssp_prepare_data_home ssp-app:1.2.3 ssp-move stop)"
check "a move that fails fails the deploy" "$(status_of "$found")" 1
check "and makes no folder" "$(ls -A "$WORK/stack/home")" ""

fresh
docker_that 0 made keep
found="$(run ssp_prepare_data_home ssp-app:1.2.3 ssp-move stop)"
check "a container that made no folder is found out" "$(status_of "$found")" 1
holds "and the folder named" "$found" "$WORK/stack/home/market"

fresh
mkdir "$WORK/stack/home/market" "$WORK/stack/home/registry" "$WORK/stack/home/lots"
found="$(UID_FOR_TEST=$(( $(id -u) + 1 )) run ssp_assert_data_home)"
check "a folder of another uid is refused" "$(status_of "$found")" 1
holds "and its owner said" "$found" "belongs to uid $(id -u)"

fresh
rmdir "$WORK/stack/home"
found="$(run ssp_assert_data_home_parents)"
check "a missing parent stops a deploy before it changes anything" "$(status_of "$found")" 1
holds "and says how to make it" "$found" "mkdir -p $WORK/stack/home"
mkdir "$WORK/stack/home"
found="$(run ssp_assert_data_home_parents)"
check "a parent that exists passes" "$(status_of "$found")" 0

fresh
grep -v 'SSP_MARKET_ROOT\|SSP_REGISTRY_ROOT\|SSP_LOTS_ROOT' "$STACK/compose.strategy_space.yml" > "$WORK/stack/before.yml"
found="$(run ssp_assert_data_home_for "$WORK/stack/before.yml")"
check "a rollback to a release that mounts none asks for none" "$found" "status 0"
found="$(run ssp_assert_data_home_for "$STACK/compose.strategy_space.yml")"
check "one that mounts them refuses missing folders" "$(status_of "$found")" 1
holds "and says the deploy makes them" "$found" "a deploy makes it"
found="$(run ssp_assert_data_home_for "$WORK/stack/no-such-archive.yml")"
check "an archive with no compose file asks for none" "$found" "status 0"

fresh
docker_that 0
run eval 'SSP_VERSION_FOR_COMPOSE=1.2.3; compose config' >/dev/null
envs="$(cat "$WORK/stack/docker.env")"
holds "compose is given the market folder" "$envs" "SSP_MARKET_ROOT=$WORK/stack/home/market"
holds "the registry folder" "$envs" "SSP_REGISTRY_ROOT=$WORK/stack/home/registry"
holds "and the lots folder" "$envs" "SSP_LOTS_ROOT=$WORK/stack/home/lots"

# ── where each release script asks for them ─────────────────────────────────

calls() { grep -c "$2" "$1" || true; }
check "the deploy checks the parents before it changes anything" "$(calls "$SHARED/_ssp_deploy.sh" ssp_assert_data_home_parents)" 1
check "the deploy makes or moves the folders once" "$(calls "$SHARED/_ssp_deploy.sh" 'ssp_prepare_data_home ')" 1
check "and stops on a folder that needs a decision, with nothing to roll back" "$(calls "$SHARED/_ssp_deploy.sh" '^ *2) die ')" 1
before_up="$(awk '/ssp_prepare_data_home /{p=NR} /compose up -d --remove-orphans \|\| ssp_deploy_fail/{u=NR} END{print (p && u && p < u) ? "before" : "after"}' "$SHARED/_ssp_deploy.sh")"
check "before the new release starts" "$before_up" before
check "the reload asks for them by its compose file" "$(calls "$SHARED/_ssp_deploy.sh" 'ssp_assert_data_home_for "${P\[compose_file\]}"')" 1
check "the rollback by the archive's" "$(calls "$SHARED/_ssp_rollback.sh" 'ssp_assert_data_home_for "$rb/${P\[compose_name\]}"')" 1
check "both entry points load the folders' functions" \
    "$(cat "$STACK/strategy_space_deploy.sh" "$STACK/strategy_space_rollback.sh" | grep -c 'source "$HERE/_ssp_data_home.sh"')" 2

# ── the compose files ───────────────────────────────────────────────────────

mounts() { grep -c "target: $2\$" "$1" || true; }
check "live: the app and the worker mount the market folder" "$(mounts "$STACK/compose.strategy_space.yml" /app/data/market)" 2
check "live: the app and the feed mount the registry" "$(mounts "$STACK/compose.strategy_space.yml" /app/data/registry)" 2
check "live: the app mounts the lots" "$(mounts "$STACK/compose.strategy_space.yml" /app/data/lots)" 1
check "live: the feed no longer reads the app data's registry" "$(calls "$STACK/compose.strategy_space.yml" 'SSP_APP_DATA_ROOT}/registry')" 0
check "test: the app and the worker mount the market folder" "$(mounts "$TEST_STACK/compose.ssp_test.yml" /app/data/market)" 2
check "test: the app mounts the registry" "$(mounts "$TEST_STACK/compose.ssp_test.yml" /app/data/registry)" 1
check "test: the app mounts the lots" "$(mounts "$TEST_STACK/compose.ssp_test.yml" /app/data/lots)" 1
for file in "$STACK/compose.strategy_space.yml" "$TEST_STACK/compose.ssp_test.yml"; do
    check "$(basename "$file"): docker never makes a folder of them" \
        "$(grep -A4 'source: ${SSP_\(MARKET\|REGISTRY\|LOTS\)_ROOT' "$file" | grep -c 'create_host_path: false')" \
        "$(grep -c 'source: ${SSP_\(MARKET\|REGISTRY\|LOTS\)_ROOT' "$file")"
done
worker_market="$(awk '/^  worker:/{w=1} /^  feed:/{w=0} w && /target: \/app\/data\/market/{getline; print}' "$STACK/compose.strategy_space.yml")"
holds "live: the worker reads the market folder only" "$worker_market" "read_only: true"

# ── the contract ────────────────────────────────────────────────────────────

validate() {
    RM_DIR="$ROOT/release_manager" bash -c '
        source "$RM_DIR/lib/paths.sh"
        paths_validate strategy_space "$1"
    ' _ "$1" 2>&1
    printf 'status %s\n' "$?"
}
with() { jq "$1" "$STACK/paths.json" > "$WORK/paths.json"; validate "$WORK/paths.json"; }

check "the live contract validates" "$(validate "$STACK/paths.json")" "status 0"
check "it names the market folder" "$(jq -r .data.market_root "$STACK/paths.json")" /srv/data/STRATEGY_SPACE/market
check "the registry folder" "$(jq -r .data.registry_root "$STACK/paths.json")" /srv/data/STRATEGY_SPACE/registry
check "and the lots folder" "$(jq -r .data.lots_root "$STACK/paths.json")" /srv/data/STRATEGY_SPACE/lots
found="$(with 'del(.data.lots_root)')"
check "a contract without one is refused" "$(status_of "$found")" 1
found="$(with '.data.market_root = .data.app_data + "/market"')"
check "a folder inside the app data is refused" "$(status_of "$found")" 1
found="$(with '.data.registry_root = .data.market_root')"
check "two folders in one place are refused" "$(status_of "$found")" 1
found="$(with '.data.lots_root = .data.market_root + "/lots"')"
check "a folder inside another is refused" "$(status_of "$found")" 1
found="$(with '.data.lots_root = .data.span_root + "/lots"')"
check "a folder inside the SPAN files is refused" "$(status_of "$found")" 1
found="$(with '.data.market_root = .vps.stack_dir + "/market"')"
check "a folder inside the stack directory is refused" "$(status_of "$found")" 1
found="$(with '.data.registry_root = .data.cache_root + "/registry"')"
check "a folder inside the replay store is refused" "$(status_of "$found")" 1
found="$(with '.data.market_root = "/srv/data/STRATEGY SPACE/market"')"
check "a folder with a space is refused" "$(status_of "$found")" 1

exit "$FAILED"
